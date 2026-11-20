use chemifacta_world::Region;
#[test]
fn ledger_header_is_small_legacy_compatible_and_rejects_a_different_dataset() {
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
    assert!(Region::load_json(&serde_json::to_vec(&json).unwrap()).is_err());
}
