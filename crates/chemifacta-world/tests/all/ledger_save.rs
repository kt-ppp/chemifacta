use chemifacta_world::Region;
#[test]
fn ledger_header_is_small_legacy_compatible_and_accepts_a_different_dataset() {
    let region = Region::generate(7).unwrap();
    let bytes = region.save_json().unwrap();
    let mut json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["ledger"]["version"], "ledger-1");
    assert!(
        json["ledger"]["content_hash"]
            .as_str()
            .unwrap()
            .starts_with("fnv1a64:")
    );
    json.as_object_mut().unwrap().remove("ledger");
    let old = serde_json::to_vec(&json).unwrap();
    let restored = Region::load_json(&old).unwrap();
    assert_eq!(restored.save_json().unwrap(), bytes);
    json["ledger"] = serde_json::json!({"version":"ledger-1","content_hash":"wrong"});
    let restored = Region::load_json(&serde_json::to_vec(&json).unwrap()).unwrap();
    assert_eq!(restored.save_json().unwrap(), bytes);
    json["ledger"]["version"] = "ledger-2".into();
    assert!(matches!(
        Region::load_json(&serde_json::to_vec(&json).unwrap()),
        Err(chemifacta_world::WorldError::SaveVersion)
    ));
}

#[test]
fn provisional_id_based_save_rejects_missing_references_even_with_a_matching_hash() {
    use chemifacta_core::ledger::{Ledger, LedgerError, LedgerStamp};

    // No production save uses ledger IDs yet. Exercise the future loader boundary
    // without adding fictitious references to the actual archive format.
    #[derive(serde::Deserialize)]
    struct ProvisionalSave {
        ledger: LedgerStamp,
        references: Vec<String>,
    }
    impl ProvisionalSave {
        fn validate(&self) -> Result<(), LedgerError> {
            self.ledger.validate()?;
            Ledger::builtin()?.validate_references(self.references.iter().map(String::as_str))
        }
    }

    let ledger = Ledger::builtin().unwrap();
    let known_id = &ledger.records().next().unwrap().id;
    for stamp in [
        LedgerStamp::current(),
        LedgerStamp {
            version: "ledger-1".into(),
            content_hash: "previous-dataset".into(),
        },
    ] {
        let mut json = serde_json::json!({"ledger": stamp, "references": [known_id]});
        let saved: ProvisionalSave = serde_json::from_value(json.clone()).unwrap();
        saved.validate().unwrap();
        json["references"] = serde_json::json!([known_id, "missing.substance"]);
        let saved: ProvisionalSave = serde_json::from_value(json).unwrap();
        assert!(
            saved
                .validate()
                .unwrap_err()
                .to_string()
                .contains("missing.substance")
        );
    }
}
