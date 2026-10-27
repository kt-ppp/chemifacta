use chemifacta_lab::Operation;
use chemifacta_research::*;
use std::collections::BTreeMap;

#[test]
fn public_wet_operations_keep_player_settings_and_redact_apparatus_coefficients() {
    let a = Operation::FilterWet {
        from: "a".into(),
        filtrate: "b".into(),
        paper: "p".into(),
        retained_liquid_fraction: 0.12345,
    };
    let b = Operation::FilterWet {
        from: "a".into(),
        filtrate: "b".into(),
        paper: "p".into(),
        retained_liquid_fraction: 0.9,
    };
    let first = PlayerOperation::from(&a);
    let second = PlayerOperation::from(&b);
    assert_eq!(first, second);
    assert!(!serde_json::to_string(&first).unwrap().contains("retained"));
    assert!(first.to_lab().is_err());
    assert_eq!(first.to_lab_with_separation_model(0.12345, 0.8).unwrap(), a);
    let a = Operation::WashCrystals {
        paper: "p".into(),
        wash: "w".into(),
        waste: "o".into(),
        wash_water_kg: 0.005,
        displacement_fraction: 0.87,
    };
    let op = PlayerOperation::from(&a);
    let text = serde_json::to_string(&op).unwrap();
    assert!(text.contains("wash_water_kg"));
    assert!(!text.contains("displacement"));
    assert_eq!(op.to_lab_with_separation_model(0.1, 0.87).unwrap(), a);
    assert!(op.to_lab_with_separation_model(f64::NAN, 0.8).is_err());
}

#[test]
fn m6_conditions_can_be_versioned_and_replayed_with_backend_model() {
    let operations = vec![
        PlayerOperation::FlameTest { vessel: "a".into() },
        PlayerOperation::EvaporateFor {
            vessel: "a".into(),
            seconds: 30.0,
            power_w: 500.0,
        },
        PlayerOperation::WashCrystals {
            paper: "p".into(),
            wash: "w".into(),
            waste: "o".into(),
            wash_water_kg: 0.004,
        },
    ];
    let original = Procedure::new(operations, BTreeMap::new()).unwrap();
    assert_eq!(original.conditions().len(), 3);
    assert!(original.conditions().contains_key("step.2.wash_water_kg"));
    let (derived, change) = original
        .with_condition(
            "step.1.seconds",
            Quantity::exact(60.0, QuantityUnit::Second),
        )
        .unwrap();
    assert_eq!(change.before.value, 30.0);
    assert_eq!(change.after.value, 60.0);
    assert!(original.lab_operations().is_err());
    let lab = derived
        .lab_operations_with_separation_model(0.005, 0.98)
        .unwrap();
    assert!(matches!(
        lab[1],
        Operation::EvaporateFor { seconds: 60.0, .. }
    ));
    assert!(
        derived
            .with_condition(
                "step.1.seconds",
                Quantity::exact(86401.0, QuantityUnit::Second)
            )
            .is_err()
    );
    assert!(
        derived
            .with_condition(
                "step.2.wash_water_kg",
                Quantity::exact(0.0, QuantityUnit::Kilogram)
            )
            .is_err()
    );
    let saved = serde_json::to_string(&derived).unwrap();
    let restored: Procedure = serde_json::from_str(&saved).unwrap();
    restored.validate().unwrap();
    assert_eq!(derived, restored);
}
