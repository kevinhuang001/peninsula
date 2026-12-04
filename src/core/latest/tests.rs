#[test]
fn stalled_consumer_gets_latest_value_and_drop_stops_producer() {
    let (tx, rx) = super::channel();
    for i in 0..100 {
        assert!(tx.send(i));
    }
    assert_eq!(rx.take(), Some(99));
    assert_eq!(rx.take(), None);
    drop(rx);
    assert!(!tx.send(100));
}
