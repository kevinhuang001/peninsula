use super::*;

#[test]
fn insertion_and_removal_emit_only_after_baseline() {
    let old = Devices::from([("1-1".into(), "键盘".into())]);
    let new = Devices::from([("2-1".into(), "U 盘".into())]);
    let prompts = changes(&old, &new);
    assert_eq!(prompts.len(), 2);
    assert_eq!(prompts[0].accent, Some([239, 160, 94]));
    assert_eq!(prompts[1].accent, Some([70, 206, 193]));
    assert!(changes(&new, &new).is_empty());
    assert_eq!(prompts[0].layers.len(), 3);
}

#[test]
fn first_sample_sets_baseline_without_startup_prompts() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut extension = UsbExtension {
        updates: Some(Worker::from_receiver(rx)),
        previous: None,
    };
    tx.send(Some(Devices::from([("1-1".into(), "键盘".into())])))
        .unwrap();
    assert!(extension
        .update(std::time::Instant::now())
        .prompts
        .is_empty());
    tx.send(None).unwrap();
    assert!(extension
        .update(std::time::Instant::now())
        .prompts
        .is_empty());
    tx.send(Some(Devices::new())).unwrap();
    assert_eq!(extension.update(std::time::Instant::now()).prompts.len(), 1);
}

#[test]
fn linux_probe_skips_hubs_and_reads_product_name() {
    let root = tempfile::tempdir().unwrap();
    for (id, class, name) in [("1-0", "09", "Root Hub"), ("1-1", "00", "USB Disk")] {
        let path = root.path().join(id);
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("idVendor"), "1234").unwrap();
        std::fs::write(path.join("idProduct"), "5678").unwrap();
        std::fs::write(path.join("bDeviceClass"), class).unwrap();
        std::fs::write(path.join("product"), name).unwrap();
    }
    let devices = linux_devices(root.path()).unwrap();
    assert_eq!(devices.len(), 1);
    assert_eq!(devices["1-1"], "USB Disk");
}

#[test]
fn mac_probe_finds_nested_devices_without_hubs() {
    let tree = serde_json::json!({"SPUSBDataType": [{"_name": "Controller", "_items": [
        {"_name": "USB Hub", "vendor_id": "0x1234", "product_id": "0x0001", "location_id": "0x1"},
        {"_name": "Camera", "vendor_id": "0x1234", "product_id": "0x0002", "location_id": "0x2"}
    ]}]});
    let mut devices = Devices::new();
    collect_mac_devices(&tree, &mut devices);
    assert_eq!(devices.len(), 1);
    assert_eq!(devices["0x1234:0x0002:0x2"], "Camera");
}
