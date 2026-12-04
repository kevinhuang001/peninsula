use super::model::Download;
use std::{collections::HashMap, time::Instant};

#[derive(Default)]
pub struct RateTracker {
    previous: HashMap<String, (u64, Instant)>,
}

impl RateTracker {
    pub fn sample(&mut self, downloads: &mut [Download], now: Instant) {
        let mut current = HashMap::new();
        for item in downloads.iter_mut() {
            item.bytes_per_second = self
                .previous
                .get(&item.id)
                .and_then(|(bytes, sampled)| {
                    let elapsed = now.duration_since(*sampled).as_secs_f64();
                    if elapsed > 0.0 && item.received >= *bytes {
                        Some((item.received - bytes) as f64 / elapsed)
                    } else {
                        None
                    }
                })
                .unwrap_or(0.0);
            current.insert(item.id.clone(), (item.received, now));
        }
        self.previous = current;
    }
}

#[cfg(test)]
mod tests;
