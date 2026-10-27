use chemifacta_challenge::*;
use chemifacta_lab::*;

fn evaporate_to(lab: &mut Lab, id: &str, kg: f64) {
    let water: f64 = lab.state().vessels[id]
        .inventory
        .iter()
        .filter(|a| a.phase == Phase::Liquid)
        .map(|a| a.mol * 0.018015)
        .sum();
    let r = lab
        .execute(Operation::Evaporate {
            vessel: id.into(),
            water_kg: water - kg,
        })
        .unwrap();
    assert!(
        r.warnings
            .iter()
            .any(|w| matches!(w,Warning::EquilibriumEvaluation(e) if e.evaluated))
    );
}
fn session() -> ChallengeSession {
    ChallengeSession::new(ChallengeDefinition::builtin_salt_lake().unwrap(), 123).unwrap()
}

#[test]
fn whole_brine_dried_residue_fails_client_assay() {
    let mut lab = salt_lake::laboratory(2).unwrap();
    lab.execute(Operation::Mix {
        vessel: "unknown-a".into(),
    })
    .unwrap();
    lab.execute(Operation::Dry {
        vessel: "unknown-a".into(),
    })
    .unwrap();
    let report = session().submit(&lab.state().vessels["unknown-a"]).unwrap();
    assert!(!report.passed);
    assert!(
        report
            .reasons
            .contains(&FailureReason::MeasuredNaclFractionBelowMinimum)
    );
    assert!(report.mass_kg.value > 0.03);
}

#[test]
fn fractionated_filtered_washed_dried_salt_passes_and_replays() {
    let mut lab = salt_lake::laboratory(2).unwrap();
    let before = lab.totals().unwrap();
    lab.execute(Operation::Mix {
        vessel: "unknown-a".into(),
    })
    .unwrap();
    evaporate_to(&mut lab, "unknown-a", 0.095);
    lab.execute(Operation::Filter {
        from: "unknown-a".into(),
        filtrate: "filtrate".into(),
        paper: "gypsum-paper".into(),
    })
    .unwrap();
    evaporate_to(&mut lab, "filtrate", 0.075);
    lab.execute(Operation::FilterWet {
        from: "filtrate".into(),
        filtrate: "beaker".into(),
        paper: "paper".into(),
        retained_liquid_fraction: 0.05,
    })
    .unwrap();
    let mut unwashed = Lab::replay(&lab.record()).unwrap();
    unwashed
        .execute(Operation::Dry {
            vessel: "paper".into(),
        })
        .unwrap();
    let unwashed_report = session()
        .submit(&unwashed.state().vessels["paper"])
        .unwrap();
    assert!(
        !unwashed_report.passed,
        "mother liquor should contaminate the unwashed cake: {unwashed_report:?}"
    );
    lab.execute(Operation::WashCrystals {
        paper: "paper".into(),
        wash: "saturated-brine".into(),
        waste: "waste".into(),
        wash_water_kg: 0.004,
        displacement_fraction: 0.98,
    })
    .unwrap();
    lab.execute(Operation::Dry {
        vessel: "paper".into(),
    })
    .unwrap();
    let mut client = session();
    let report = client.submit(&lab.state().vessels["paper"]).unwrap();
    assert!(report.passed, "{report:?}");
    assert!(report.nacl_mass_fraction.value >= 0.97);
    assert!(report.nacl_mass_fraction.value > unwashed_report.nacl_mass_fraction.value);
    for (e, n) in &before.elements_mol {
        assert!(
            (lab.totals().unwrap().elements_mol[e] - n).abs() < 2e-9 + 2e-9 * n.abs(),
            "{e}"
        );
    }
    assert!((lab.totals().unwrap().charge_c - before.charge_c).abs() < 2e-7);
    let saved = serde_json::to_vec(&lab.record()).unwrap();
    let restored: ExperimentRecord = serde_json::from_slice(&saved).unwrap();
    assert_eq!(
        saved,
        serde_json::to_vec(&Lab::replay(&restored).unwrap().record()).unwrap()
    );
    let saved = serde_json::to_vec(&client).unwrap();
    let restored: ChallengeSession = serde_json::from_slice(&saved).unwrap();
    assert_eq!(client.player_view(), restored.player_view());
}
