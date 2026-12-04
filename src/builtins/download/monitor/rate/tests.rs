use super::RateTracker;
use crate::builtins::download::monitor::{Download, DownloadState};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

fn download(received: u64) -> Download {
    Download {
        id: "active-download".into(),
        browser: "Chrome",
        path: PathBuf::from("/tmp/file.zip"),
        received,
        bytes_per_second: 0.0,
        state: DownloadState::Active,
    }
}

#[test]
fn samples_real_download_speed_without_making_up_the_initial_rate() {
    let start = Instant::now();
    let mut tracker = RateTracker::default();
    let mut first = [download(200)];
    tracker.sample(&mut first, start);
    assert_eq!(first[0].bytes_per_second, 0.0);

    let mut next = [download(700)];
    tracker.sample(&mut next, start + Duration::from_secs(2));
    assert_eq!(next[0].bytes_per_second, 250.0);
}

#[test]
fn resets_speed_when_download_bytes_or_id_restart() {
    let start = Instant::now();
    let mut tracker = RateTracker::default();
    tracker.sample(&mut [download(700)], start);
    let mut restarted = [download(10)];
    tracker.sample(&mut restarted, start + Duration::from_secs(1));
    assert_eq!(restarted[0].bytes_per_second, 0.0);
    tracker.sample(&mut [], start + Duration::from_secs(2));
    let mut fresh = [download(900)];
    tracker.sample(&mut fresh, start + Duration::from_secs(3));
    assert_eq!(fresh[0].bytes_per_second, 0.0);
}
