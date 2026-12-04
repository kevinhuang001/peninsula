use super::*;
use std::time::Duration;

#[test]
fn result_is_ready_before_the_host_wakes() {
    let mut searches = SettingSearches::default();
    let scope = TaskScope::default();
    let (wake, woke) = mpsc::channel();
    let key = (ExtensionId::builtin("test.weather"), "city".to_owned());
    searches
        .start(
            key.clone(),
            " Paris ".into(),
            scope,
            Box::new(|_| Ok(vec![])),
            move || wake.send(()).unwrap(),
        )
        .unwrap();
    woke.recv_timeout(Duration::from_secs(2)).unwrap();
    let result = searches.drain().pop().unwrap();
    assert_eq!(result.extension_id, key.0);
    assert_eq!(result.setting_key, key.1);
    assert_eq!(result.query, " Paris ");
    assert!(result.result.is_ok());
    assert!(searches.drain().is_empty());
}
