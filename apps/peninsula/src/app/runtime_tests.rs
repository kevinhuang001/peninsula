use peninsula_contracts::{ExtensionId, SettingValue};
use peninsula_core::extension_manager::ExtensionManager;
use peninsula_sdk::HostContext;
use std::collections::BTreeMap;

#[test]
fn market_price_alert_persists_when_dynamic_defaults_remain_zero() {
    // Real Market contributions are dynamic; the catalog snapshot is restored
    // before MarketExtension loads its watchlist on the next launch.
    let dir = tempfile::tempdir().unwrap();
    let context = || HostContext::new(dir.path().join("data"), dir.path().join("config"));
    let lifecycle = || Some(dir.path().join("lifecycle.tsv"));
    let market = || {
        peninsula_builtins::runtimes()
            .into_iter()
            .find(|runtime| runtime.descriptor().id.as_str() == "builtin.market")
            .expect("built-in market extension")
    };
    let alert = ExtensionId::builtin("builtin.market/assets/stock/AAPL/price-alert");
    {
        let mut host =
            ExtensionManager::open(vec![market()], context(), lifecycle(), BTreeMap::new());
        assert_eq!(
            host.configured_contribution_settings(&alert)
                .and_then(|values| values.get("threshold")),
            Some(&SettingValue::Float(0.0))
        );
        host.update_contribution_settings(
            &alert,
            [
                ("condition".into(), SettingValue::Enum("高于".into())),
                ("threshold".into(), SettingValue::Float(120.0)),
            ]
            .into(),
        )
        .expect("price must save to contribution-settings.json");
        assert_eq!(
            host.configured_contribution_settings(&alert).unwrap()["threshold"],
            SettingValue::Float(120.0)
        );
    }
    let host = ExtensionManager::open(vec![market()], context(), lifecycle(), BTreeMap::new());
    assert_eq!(
        host.configured_contribution_settings(&alert)
            .and_then(|values| values.get("threshold")),
        Some(&SettingValue::Float(120.0)),
        "restart must restore the saved target, not a fresh dynamic default"
    );
}
