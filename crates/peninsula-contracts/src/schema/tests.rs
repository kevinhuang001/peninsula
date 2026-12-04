use super::*;

#[test]
fn validates_strings_floats_colors_and_millisecond_durations() {
    let string = SettingSchema {
        constraints: Constraints {
            max_length: Some(2),
            ..Constraints::default()
        },
        ..SettingSchema::new("name", SettingValue::String("网络".into()), "")
    };
    let float = SettingSchema::new("ratio", SettingValue::Float(0.3), "").range(0.0, 1.0);
    let color = SettingSchema::new("color", SettingValue::Color([1, 2, 3, 4]), "");
    let duration =
        SettingSchema::new("interval", SettingValue::Duration(250), "").range(100.0, 500.0);
    assert!(validate_schema(&[
        string.clone(),
        float.clone(),
        color.clone(),
        duration.clone()
    ])
    .is_ok());
    assert!(string
        .validate(&SettingValue::String("网络速".into()))
        .is_err());
    assert!(float.validate(&SettingValue::Float(f64::INFINITY)).is_err());
    assert!(color
        .validate(&SettingValue::String("#01020304".into()))
        .is_err());
    assert!(duration.validate(&SettingValue::Duration(999)).is_err());
    assert!(validate_schema(&[color.clone(), color]).is_err());
}

#[test]
fn presentation_is_declarative_and_activation_is_independent_of_storage_validation() {
    let price = SettingSchema::new("threshold", SettingValue::Float(0.0), "目标价格")
        .range(0.0, 1_000_000.0)
        .number_text("例如 150.50")
        .activation_positive();
    assert!(validate_schema(std::slice::from_ref(&price)).is_ok());
    assert!(price.validate(&SettingValue::Float(0.0)).is_ok());
    assert!(!price.activation_ready(&SettingValue::Float(0.0)));
    assert!(price.activation_ready(&SettingValue::Float(150.5)));
    let bad =
        SettingSchema::new("name", SettingValue::String("".into()), "name").duration_minutes();
    assert!(validate_schema(&[bad]).is_err());
}
