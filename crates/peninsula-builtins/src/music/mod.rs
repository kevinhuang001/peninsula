mod playback;
use playback::fetch_lyrics;
use playback::watch_media;

mod lyrics;
mod platform;
mod view;

use lyrics::Lyrics;
use peninsula_contracts::view::{
    Overflow, ScrollAxes, WidgetBounds, WidgetView, MAX_CONTENT_WIDTH,
};
use peninsula_contracts::{
    Action, Capability, CapsuleView, CapsuleVisibility, ContributionDescriptor, ContributionKind,
    ExtensionId, ExtensionOutput, WidgetVisibility,
};
use peninsula_extension::{NotificationPresentationProvider, RuntimeExtension};
use peninsula_sdk::ExtensionContext;
use platform::{Backend, Command, Playback, Track};
use std::{
    collections::VecDeque,
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};

const WIDGET_ID: &str = "builtin.music/now-playing";
const SERVICE_ID: &str = "builtin.music/service.playback";
const CAPSULE_ID: &str = "builtin.music/lyrics";
const WIDGET_SIZE: [f32; 2] = [280.0, 188.0];
const CAPSULE_WIDTH: f32 = 176.0;
const CAPSULE_LYRIC_MIN_WIDTH: f32 = 360.0;
const POLL_INTERVAL: Duration = Duration::from_millis(250);
const IDLE_INTERVAL: Duration = Duration::from_millis(500);
const DISCONNECTED_AFTER: Duration = Duration::from_secs(4);

pub(super) fn descriptors() -> Vec<ContributionDescriptor> {
    vec![
        ContributionDescriptor::builtin(
            WIDGET_ID,
            ContributionKind::Widget,
            "音乐",
            "music",
            true,
            5,
        )
        .with_dependency(ExtensionId::builtin(SERVICE_ID))
        .with_size_hint(WIDGET_SIZE[0], WIDGET_SIZE[1])
        .with_widget_bounds(widget_bounds())
        .with_capabilities(vec![Capability::View, Capability::Action]),
        ContributionDescriptor::builtin(
            CAPSULE_ID,
            ContributionKind::Capsule,
            "歌词",
            "music",
            true,
            9,
        )
        .with_dependency(ExtensionId::builtin(SERVICE_ID))
        .with_size_hint(CAPSULE_WIDTH, 28.0),
        ContributionDescriptor::builtin(
            SERVICE_ID,
            ContributionKind::BackgroundService,
            "播放状态与歌词",
            "music",
            true,
            0,
        )
        .with_execution_policy(peninsula_contracts::ExecutionPolicy::Interval(
            Duration::from_millis(250),
        )),
    ]
}

fn widget_bounds() -> WidgetBounds {
    WidgetBounds {
        // Let Core apply the same resolution-dependent minimum as every Widget.
        min: [0.0, 0.0],
        max: [Some(MAX_CONTENT_WIDTH), None],
        fit_width: true,
        fit_height: true,
        overflow: Overflow::Scroll(ScrollAxes::Vertical),
        ..Default::default()
    }
}

enum MediaUpdate {
    Snapshot(Option<Playback>),
    ControlFailed(String),
}

type ControlRequest = (String, Command);
type LyricsResult = Result<Option<Arc<Lyrics>>, ()>;

#[derive(Default)]
pub(super) struct MusicExtension {
    artwork_scope: Arc<Mutex<Option<peninsula_sdk::tasks::TaskScope>>>,
    playback: Option<Playback>,
    controller: Option<mpsc::Sender<ControlRequest>>,
    media_updates: Option<mpsc::Receiver<MediaUpdate>>,
    lyric_requests: Option<mpsc::Sender<Track>>,
    lyric_updates: Option<mpsc::Receiver<(Track, LyricsResult)>>,
    lyric_result: Option<LyricsResult>,
    lyric_cache: VecDeque<(Track, Option<Arc<Lyrics>>)>,
    active_line: Option<usize>,
    plain_lyrics_open: bool,
    control_failed: bool,
}

impl NotificationPresentationProvider for MusicExtension {}

impl RuntimeExtension for MusicExtension {
    fn descriptor(&self) -> peninsula_contracts::ExtensionDescriptor {
        let mut descriptor = peninsula_contracts::ExtensionDescriptor::builtin(
            "builtin.music",
            "音乐",
            "播放控制与同步歌词",
            descriptors(),
        );
        descriptor.execution_policy = peninsula_contracts::ExecutionPolicy::EventDriven;
        descriptor
    }

    fn mascot_state(&self) -> std::collections::BTreeMap<String, String> {
        [(
            "playing".into(),
            self.playback
                .as_ref()
                .is_some_and(|p| p.playing)
                .to_string(),
        )]
        .into()
    }
    fn mascot_expressions(&self) -> Vec<peninsula_contracts::mascot::MascotExpression> {
        vec![peninsula_contracts::mascot::MascotExpression::state(
            "listening",
            "playing",
            "true",
            peninsula_contracts::mascot::MascotMotion::Listening,
        )]
    }
    fn on_contribution_start(
        &mut self,
        context: &ExtensionContext,
        id: &ExtensionId,
    ) -> Result<(), String> {
        if id.as_str() == WIDGET_ID {
            *self
                .artwork_scope
                .lock()
                .map_err(|error| error.to_string())? = Some(context.sdk().tasks());
            return Ok(());
        }
        if id.as_str() != SERVICE_ID {
            return Ok(());
        }

        let (controller, controls) = mpsc::channel();
        let (media_output, media_updates) = mpsc::channel();
        let (lyric_requests, requests) = mpsc::channel();
        let (lyric_output, lyric_updates) = mpsc::channel();
        let tasks = context.sdk().tasks();
        let artwork = self.artwork_scope.clone();
        tasks
            .spawn("music-session", move |cancel| {
                watch_media(controls, media_output, cancel, artwork)
            })
            .map_err(|error| error.to_string())?;
        tasks
            .spawn("music-lyrics", move |cancel| {
                fetch_lyrics(requests, lyric_output, cancel)
            })
            .map_err(|error| error.to_string())?;
        self.controller = Some(controller);
        self.media_updates = Some(media_updates);
        self.lyric_requests = Some(lyric_requests);
        self.lyric_updates = Some(lyric_updates);
        Ok(())
    }

    fn on_contribution_stop(
        &mut self,
        _: &ExtensionContext,
        id: &ExtensionId,
    ) -> Result<(), String> {
        if id.as_str() == WIDGET_ID {
            *self
                .artwork_scope
                .lock()
                .map_err(|error| error.to_string())? = None;
            self.plain_lyrics_open = false;
            if let Some(playback) = &mut self.playback {
                playback.artwork = None;
            }
            return Ok(());
        }
        if id.as_str() != SERVICE_ID {
            return Ok(());
        }

        self.controller = None;
        self.media_updates = None;
        self.lyric_requests = None;
        self.lyric_updates = None;
        self.set_playback(None);
        Ok(())
    }

    fn widget_visibility(&self, id: &ExtensionId) -> WidgetVisibility {
        if id.as_str() == WIDGET_ID && self.playback.is_some() {
            WidgetVisibility::Visible
        } else {
            WidgetVisibility::Hidden
        }
    }

    fn widget_view(&self, id: &ExtensionId) -> Option<WidgetView> {
        if id.as_str() != WIDGET_ID {
            return None;
        }
        let playback = self.playback.as_ref()?;
        Some(view::widget(
            playback,
            self.lyric_result.as_ref(),
            self.active_line,
            self.control_failed,
            self.plain_lyrics_open,
        ))
    }

    fn capsule_views(&self) -> Vec<CapsuleView> {
        let Some(playback) = self.playback.as_ref() else {
            return Vec::new();
        };
        let lyric = self
            .lyric_result
            .as_ref()
            .and_then(|result| result.as_ref().ok())
            .and_then(Option::as_deref)
            .and_then(|lyrics| lyrics.current_line(self.active_line));
        let title = &playback.track.title;
        let mut tooltip = title.clone();
        if !playback.track.artist.is_empty() {
            tooltip.push_str(" · ");
            tooltip.push_str(&playback.track.artist);
        }
        if let Some(lyric) = lyric {
            tooltip = format!("{lyric}\n{tooltip}");
        }
        let min_width = if lyric.is_some() {
            CAPSULE_LYRIC_MIN_WIDTH
        } else {
            84.0
        };
        vec![CapsuleView {
            id: ExtensionId::builtin(CAPSULE_ID),
            source_extension_id: ExtensionId::builtin(WIDGET_ID),
            content: view::capsule(
                lyric.unwrap_or(title),
                lyric.is_some(),
                playback.playing,
                playback.audio_level,
            ),
            visibility: CapsuleVisibility::Visible,
            min_width,
            preferred_width: CAPSULE_WIDTH.max(min_width),
            fit_width: true,
            priority: 0,
            tooltip: Some(tooltip),
        }]
    }

    fn on_contribution_update(
        &mut self,
        _: &ExtensionContext,
        id: &ExtensionId,
        now: Instant,
    ) -> ExtensionOutput {
        if id.as_str() == SERVICE_ID {
            self.poll(now)
        } else {
            ExtensionOutput::default()
        }
    }
    fn on_contribution_event(
        &mut self,
        _: &ExtensionContext,
        id: &ExtensionId,
        event: &peninsula_contracts::Event,
        now: Instant,
    ) -> ExtensionOutput {
        if id.as_str() == SERVICE_ID
            && matches!(event, peninsula_contracts::Event::Custom(task) if task == "music-lyric-boundary")
        {
            self.poll(now)
        } else {
            ExtensionOutput::default()
        }
    }

    fn on_action(&mut self, action: Action, now: Instant) -> ExtensionOutput {
        let Some(playback) = &self.playback else {
            return ExtensionOutput::default();
        };
        let command = match action {
            Action::Toggle => Command::Toggle,
            Action::SetProgress {
                ref key,
                basis_points,
            } if key == "seek" => {
                let Some(duration) = playback.track.duration else {
                    return ExtensionOutput::default();
                };
                Command::Seek(
                    (duration * 1000.0 * f64::from(basis_points.min(10_000)) / 10_000.0).round()
                        as u64,
                )
            }
            Action::Custom(ref name) if name == "previous" => Command::Previous,
            Action::Advance => Command::Next,
            Action::Custom(ref name) if name == "lyrics-retry" => {
                self.lyric_result = None;
                self.request_lyrics();
                return invalidate();
            }
            Action::Custom(ref name) if name == "lyrics-plain" => {
                self.plain_lyrics_open = !self.plain_lyrics_open;
                return invalidate();
            }
            _ => return ExtensionOutput::default(),
        };
        if !playback.controls.allows(command) {
            return ExtensionOutput::default();
        }
        self.control_failed = self
            .controller
            .as_ref()
            .is_none_or(|sender| sender.send((playback.session.clone(), command)).is_err());
        if !self.control_failed {
            if let Command::Seek(milliseconds) = command {
                if let Some(playback) = self.playback.as_mut() {
                    playback.position = milliseconds as f64 / 1000.0;
                    playback.observed = now;
                }
                self.active_line = self
                    .lyric_result
                    .as_ref()
                    .and_then(|r| r.as_ref().ok())
                    .and_then(Option::as_deref)
                    .and_then(|lyrics| lyrics.current_index(milliseconds as f64 / 1000.0));
            }
        }
        invalidate()
    }
}

impl MusicExtension {}

fn invalidate() -> ExtensionOutput {
    ExtensionOutput {
        invalidated: vec![
            ExtensionId::builtin(WIDGET_ID),
            ExtensionId::builtin(CAPSULE_ID),
        ],
        ..Default::default()
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod timing_tests;

#[cfg(test)]
mod seek_tests;
