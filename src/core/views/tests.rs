use super::*;
use std::cell::Cell;

#[test]
fn rebuilding_is_limited_to_expiry_and_invalidated_sources() {
    let mut cache = ViewCache::default();
    let start = Instant::now();
    let calls = Cell::new(0);
    let build = || {
        calls.set(calls.get() + 1);
        (Some(calls.get()), Some(Duration::from_secs(1)))
    };
    assert_eq!(*cache.get_or_build("timer", start, build), Some(1));
    assert_eq!(
        *cache.get_or_build("timer", start + Duration::from_millis(999), build),
        Some(1)
    );
    assert_eq!(*cache.get_or_build("absent", start, || (None, None)), None);
    assert_eq!(
        *cache.get_or_build("timer", start + Duration::from_secs(1), build),
        Some(2)
    );
    assert_eq!(
        *cache.get_or_build("absent", start + Duration::from_secs(300), build),
        None
    );
    cache.invalidate(&"timer");
    assert_eq!(
        *cache.get_or_build("timer", start + Duration::from_secs(1), build),
        Some(3)
    );
    assert_eq!(calls.get(), 3);
}
