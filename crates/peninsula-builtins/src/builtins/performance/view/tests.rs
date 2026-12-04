use super::*;
#[test]
fn process_rows_include_app_icons_and_network_rates_have_direction_labels() {
    let icon = RasterImage {
        size: [1, 1],
        rgba: vec![255, 100, 0, 255],
    };
    let mut process = super::super::sampler::ApplicationSnapshot::default();
    process.name = "Example".into();
    process.icon = Some(icon);
    let snapshot = Snapshot {
        top_cpu: vec![process.clone()],
        top_memory: vec![process],
        ..Default::default()
    };
    for memory in [false, true] {
        let view = build(&snapshot, memory, &[], &[], true, true, None);
        let Node::Column(_, children) = &view.root.kind else {
            panic!("expected overview column")
        };
        let Node::Grid(_, tiles) = &children[1].kind else {
            panic!("network summary must be a horizontal grid")
        };
        assert_eq!(tiles.len(), 3);
        let serialized = serde_json::to_string(&view.root).unwrap();
        assert!(serialized.contains("RasterImage"));
        assert!(serialized.contains("Example"));
        assert!(serialized.contains("上行"));
        assert!(serialized.contains("下行"));
    }
}
