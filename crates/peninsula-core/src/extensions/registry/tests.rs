use super::*;
use peninsula_contracts::NOTIFICATION_CENTER_ID;
#[test]
fn mixed_snapshots_are_atomic_and_cannot_steal_an_id() {
    let owner = ExtensionId::builtin("test.catalog");
    let mut registry = ExtensionRegistry::default();
    registry
        .register(ExtensionDescriptor::builtin(
            "test.catalog",
            "Catalog",
            "",
            vec![],
        ))
        .unwrap();
    registry
        .register(ExtensionDescriptor::builtin(
            "test.other",
            "Other",
            "",
            vec![],
        ))
        .unwrap();
    let make = |suffix, kind| {
        ContributionDescriptor::new(
            ExtensionId::new(format!("{owner}/{suffix}")).unwrap(),
            kind,
            suffix,
            "test",
            false,
            0,
        )
    };
    let entries = vec![
        make("first", ContributionKind::Capsule),
        make("second", ContributionKind::Widget),
        make("third", ContributionKind::Notification),
    ];
    assert!(registry.sync_dynamic(&owner, entries.clone()).unwrap());
    assert!(!registry.sync_dynamic(&owner, entries.clone()).unwrap());
    let mut duplicate = entries.clone();
    duplicate.push(entries[0].clone());
    assert!(registry.sync_dynamic(&owner, duplicate).is_err());
    assert!(registry
        .sync_dynamic(&ExtensionId::builtin("test.other"), entries.clone())
        .is_err());
    assert!(registry
        .sync_dynamic(&owner, vec![make("first", ContributionKind::Widget)])
        .is_err());
    assert_eq!(registry.dynamic_entries(&owner), entries);
    assert!(registry.sync_dynamic(&owner, vec![]).unwrap());
    assert!(entries
        .iter()
        .all(|entry| registry.owner(&entry.id).is_none()));
}

#[test]
fn duplicate_contributions_and_core_pages_are_rejected() {
    let c = ContributionDescriptor::builtin(
        "test/cpu",
        ContributionKind::Capsule,
        "CPU",
        "cpu",
        true,
        0,
    );
    let mut d = ExtensionDescriptor::builtin("test", "Test", "", vec![c.clone(), c.clone()]);
    let mut r = ExtensionRegistry::default();
    assert!(r.register(d.clone()).is_err());
    d.contributions.pop();
    r.register(d.clone()).unwrap();
    assert!(r.register(d).is_err());
    let fixed = ContributionDescriptor {
        id: ExtensionId::builtin(NOTIFICATION_CENTER_ID),
        ..c
    };
    assert!(r
        .register(ExtensionDescriptor::builtin("other", "", "", vec![fixed]))
        .is_err());
}
