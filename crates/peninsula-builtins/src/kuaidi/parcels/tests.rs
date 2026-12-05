use super::*;
use peninsula_sdk::storage::{AreaKind, StorageArea};

fn parcel(status: &str, time: &str, detail: &str) -> Parcel {
    Parcel {
        order_id: "001".into(),
        order_time: String::new(),
        product_name: "数据线".into(),
        carrier: "快递".into(),
        tracking_no: "ABC".into(),
        current_status: status.into(),
        latest_time: time.into(),
        latest_detail: detail.into(),
    }
}

fn snapshot(parcels: Vec<Parcel>) -> Snapshot {
    Snapshot {
        checked_at: SystemTime::now(),
        parcels,
    }
}

#[test]
fn compares_saved_logistics_and_detects_a_new_node_in_the_same_status() {
    let dir = tempfile::tempdir().unwrap();
    let storage = StorageArea::from_root(AreaKind::Data, dir.path());
    let mut first = snapshot(vec![parcel("运输中", "10:00", "已离开网点")]);
    assert!(first.changes(None).is_empty());
    storage.write_json("taobao.json", &first).unwrap();
    let previous: Snapshot = storage.read_json("taobao.json").unwrap().unwrap();
    assert!(first.changes(Some(&previous)).is_empty());
    let mut renamed = first.clone();
    renamed.parcels[0].product_name = "新名称".into();
    assert!(renamed.changes(Some(&previous)).is_empty());
    let mut new_node = snapshot(vec![parcel("运输中", "11:00", "已到达分拨中心")]);
    assert_eq!(
        new_node.changes(Some(&previous)),
        vec![ShipmentChange::Updated(0)]
    );
    let mut corrected_detail = snapshot(vec![parcel("运输中", "11:00", "已到达中转站")]);
    assert_eq!(
        corrected_detail.changes(Some(&new_node)),
        vec![ShipmentChange::Updated(0)]
    );
    let mut signed = snapshot(vec![parcel("已签收", "", "已取件")]);
    assert_eq!(
        signed.changes(Some(&previous)),
        vec![ShipmentChange::Updated(0)]
    );
}

#[test]
fn handles_new_shipments_and_never_assumes_a_disappearing_order_was_delivered() {
    let mut before = snapshot(vec![parcel("运输中", "10:00", "已离开网点")]);
    let mut fallback = snapshot(vec![parcel("卖家已发货", "", "")]);
    fallback.parcels[0].tracking_no.clear();
    assert!(fallback.changes(Some(&before)).is_empty());
    assert_eq!(fallback.parcels[0].current_status, "运输中");
    assert_eq!(fallback.parcels[0].tracking_no, "ABC");

    let mut empty = snapshot(vec![]);
    assert!(empty.changes(Some(&before)).is_empty());
    before.parcels[0].order_id = "002".into();
    assert_eq!(
        before.changes(Some(&empty)),
        vec![ShipmentChange::Updated(0)]
    );
}

#[test]
fn matches_two_packages_in_one_order_by_tracking_number() {
    let first = parcel("运输中", "10:00", "已离开网点");
    let mut second = first.clone();
    second.tracking_no = "DEF".into();
    second.current_status = "待取件".into();
    let previous = snapshot(vec![first.clone(), second.clone()]);
    second.current_status = "已签收".into();
    let mut updated = snapshot(vec![second, first]);
    assert_eq!(
        updated.changes(Some(&previous)),
        vec![ShipmentChange::Updated(0)]
    );
}
