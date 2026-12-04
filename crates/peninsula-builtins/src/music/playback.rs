use super::*;

impl MusicExtension {
    pub(super) fn poll(&mut self, now: Instant) -> ExtensionOutput {
        let mut changed = false;
        while let Some(update) = self
            .media_updates
            .as_ref()
            .and_then(|rx| rx.try_recv().ok())
        {
            match update {
                MediaUpdate::Snapshot(playback) => changed |= self.set_playback(playback),
                MediaUpdate::ControlFailed(session) => {
                    if self
                        .playback
                        .as_ref()
                        .is_some_and(|playing| playing.session == session)
                    {
                        self.control_failed = true;
                        changed = true;
                    }
                }
            }
        }
        while let Some((track, result)) = self
            .lyric_updates
            .as_ref()
            .and_then(|rx| rx.try_recv().ok())
        {
            if let Ok(lyrics) = &result {
                self.lyric_cache
                    .retain(|(entry, _)| !same_song(entry, &track));
                self.lyric_cache.push_front((track.clone(), lyrics.clone()));
                self.lyric_cache.truncate(48);
            }
            if self
                .playback
                .as_ref()
                .is_some_and(|current| same_song(&current.track, &track))
            {
                self.lyric_result = Some(result);
                changed = true;
            }
        }

        let line = self.playback.as_ref().and_then(|playback| {
            self.lyric_result
                .as_ref()?
                .as_ref()
                .ok()?
                .as_ref()?
                .current_index(playback.position_at(now))
        });
        changed |= self.active_line != line;
        self.active_line = line;

        let mut output = if changed {
            invalidate()
        } else {
            ExtensionOutput::default()
        };
        let next = self
            .playback
            .as_ref()
            .filter(|p| p.playing && p.rate > 0.0)
            .and_then(|p| {
                let lyrics = self.lyric_result.as_ref()?.as_ref().ok()?.as_ref()?;
                let position = p.position_at(now);
                let at = lyrics.next_time(position)?;
                now.checked_add(Duration::try_from_secs_f64((at - position) / p.rate).ok()?)
            });
        if let Some(deadline) = next {
            output.schedule.push(peninsula_contracts::ScheduledTask {
                task_id: "music-lyric-boundary".into(),
                deadline,
            });
        } else {
            output.cancel_tasks.push("music-lyric-boundary".into());
        }
        output
    }

    pub(super) fn set_playback(&mut self, next: Option<Playback>) -> bool {
        let next = next.filter(|next| {
            next.playing
                || self
                    .playback
                    .as_ref()
                    .is_some_and(|old| old.session == next.session)
        });
        let song_changed = match (&self.playback, &next) {
            (Some(previous), Some(next)) => !same_song(&previous.track, &next.track),
            (None, None) => false,
            _ => true,
        };
        let amplitude_changed = match (&self.playback, &next) {
            (Some(previous), Some(next)) => previous.audio_level != next.audio_level,
            _ => false,
        };
        let presentation_changed = match (&self.playback, &next) {
            (Some(previous), Some(next)) => {
                previous.session != next.session
                    || previous.playing != next.playing
                    || previous.rate != next.rate
                    || previous.controls != next.controls
                    || previous.artwork != next.artwork
                    || (previous.position_at(next.observed) - next.position_at(next.observed)).abs()
                        > 1.25
            }
            _ => song_changed,
        };
        self.playback = next;
        if song_changed {
            self.active_line = None;
            self.plain_lyrics_open = false;
            self.lyric_result = self.playback.as_ref().and_then(|playback| {
                self.lyric_cache
                    .iter()
                    .find(|(track, _)| same_song(track, &playback.track))
                    .map(|(_, lyrics)| Ok(lyrics.clone()))
            });
            if self.lyric_result.is_none() {
                self.request_lyrics();
            }
        }
        if song_changed || presentation_changed {
            self.control_failed = false;
        }
        song_changed || presentation_changed || amplitude_changed
    }

    pub(super) fn request_lyrics(&mut self) {
        if let Some(playback) = &self.playback {
            if self
                .lyric_requests
                .as_ref()
                .is_none_or(|sender| sender.send(playback.track.clone()).is_err())
            {
                self.lyric_result = Some(Err(()));
            }
        }
    }
}

fn same_song(a: &Track, b: &Track) -> bool {
    a.title == b.title
        && a.artist == b.artist
        && a.album == b.album
        && a.file == b.file
        && match (a.duration, b.duration) {
            (Some(a), Some(b)) => (a - b).abs() < 2.0,
            _ => true,
        }
}

pub(super) fn watch_media(
    controls: mpsc::Receiver<ControlRequest>,
    output: mpsc::Sender<MediaUpdate>,
    cancel: peninsula_sdk::execution::tasks::CancellationToken,
    artwork: Arc<Mutex<Option<peninsula_sdk::execution::tasks::TaskScope>>>,
) {
    let mut backend = Backend::default();
    let mut session = None::<String>;
    let mut last_success = Instant::now();
    while !cancel.is_cancelled() {
        let scope = artwork.lock().ok().and_then(|scope| scope.clone());
        let snapshot = match backend.observe(session.as_deref(), scope.as_ref()) {
            Ok(snapshot) => {
                last_success = Instant::now();
                Some(snapshot)
            }
            Err(_) if last_success.elapsed() >= DISCONNECTED_AFTER => Some(None),
            Err(_) => None,
        };
        if let Some(snapshot) = snapshot {
            session = snapshot.as_ref().map(|playback| playback.session.clone());
            if output.send(MediaUpdate::Snapshot(snapshot)).is_err() {
                return;
            }
        }
        let interval = if session.is_some() {
            POLL_INTERVAL
        } else {
            IDLE_INTERVAL
        };
        match controls.recv_timeout(interval) {
            Ok((target, command)) => {
                if scope
                    .as_ref()
                    .is_none_or(|scope| scope.token().is_cancelled())
                {
                    continue;
                }
                let failed = session.as_deref() != Some(&target)
                    || backend.control(&target, command).is_err();
                if failed && output.send(MediaUpdate::ControlFailed(target)).is_err() {
                    return;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
    }
}

pub(super) fn fetch_lyrics(
    requests: mpsc::Receiver<Track>,
    output: mpsc::Sender<(Track, LyricsResult)>,
    cancel: peninsula_sdk::execution::tasks::CancellationToken,
) {
    while let Ok(first) = requests.recv() {
        let track = requests.try_iter().last().unwrap_or(first);
        let result =
            match peninsula_sdk::network::http::run_cancellable(&cancel, lyrics::lookup(&track)) {
                Ok(Some(result)) => result.map(|lyrics| lyrics.map(Arc::new)),
                Ok(None) => return,
                Err(_) => Err(()),
            };
        if output.send((track, result)).is_err() {
            return;
        }
    }
}
