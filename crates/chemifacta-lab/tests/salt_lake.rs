use chemifacta_core::{
    element::ElementTable,
    species::{Phase as CorePhase, Species},
};
use chemifacta_lab::*;

fn amount(f: &str, phase: Phase, mol: f64) -> ChemicalAmount {
    ChemicalAmount {
        formula: f.into(),
        phase,
        mol,
    }
}
fn transfer(lab: &mut Lab, from: &str, to: &str, fraction: f64) -> StepResult {
    lab.execute(Operation::Transfer {
        from: from.into(),
        to: to.into(),
        fraction,
        selection: Selection::Liquid,
    })
    .unwrap()
}
fn pure_bench() -> Bench {
    let mut b = salt_lake::bench().unwrap();
    b.vessels.get_mut("unknown-a").unwrap().inventory = vec![
        amount("H2O", Phase::Liquid, 1.0 / 0.018015),
        amount("Na+", Phase::Aqueous, 0.486),
        amount("Cl-", Phase::Aqueous, 0.486),
    ];
    b
}
fn conserved(before: &ConservedTotals, after: &ConservedTotals) {
    for (e, n) in &before.elements_mol {
        assert!(
            (n - after.elements_mol.get(e).unwrap_or(&0.0)).abs() < 2e-9 + 2e-9 * n.abs(),
            "{e}"
        );
    }
    assert!((before.charge_c - after.charge_c).abs() < 2e-7);
}
fn replay(lab: &Lab) {
    let bytes = serde_json::to_vec(&lab.record()).unwrap();
    let restored: ExperimentRecord = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        bytes,
        serde_json::to_vec(&Lab::replay(&restored).unwrap().record()).unwrap()
    );
}
fn white(r: &StepResult) -> bool {
    r.observations.iter().any(|o| {
        matches!(
            o.kind,
            ObservationKind::PrecipitateAppeared {
                color: Color::White
            }
        )
    })
}
fn mol(lab: &Lab, id: &str, formula: &str, phase: Phase) -> f64 {
    let elements = ElementTable::builtin().unwrap();
    let core_phase = if phase == Phase::Solid {
        CorePhase::Solid
    } else {
        CorePhase::Aqueous
    };
    let target = Species::parse(formula, core_phase, &elements).unwrap();
    lab.state().vessels[id]
        .inventory
        .iter()
        .filter(|a| a.phase == phase)
        .filter(|a| Species::parse(&a.formula, core_phase, &elements).unwrap() == target)
        .map(|a| a.mol)
        .sum()
}

#[test]
fn barium_and_hydroxide_precipitate_on_ordinary_addition_in_brine_but_not_nacl() {
    for stock in ["barium-chloride", "sodium-hydroxide"] {
        for brine in [false, true] {
            let b = if brine {
                salt_lake::bench().unwrap()
            } else {
                pure_bench()
            };
            let mut lab = Lab::new_brine(b, 55).unwrap();
            let before = lab.totals().unwrap();
            transfer(&mut lab, "unknown-a", "test-a", 0.001);
            transfer(&mut lab, "water", "test-a", 0.0045); // 10-fold aliquot dilution.
            let r = transfer(&mut lab, stock, "test-a", 0.01);
            assert_eq!(white(&r), brine, "{stock} {brine}: {:?}", r.warnings);
            if brine || stock == "barium-chloride" {
                assert!(
                    r.warnings
                        .iter()
                        .any(|w| matches!(w, Warning::M2DaviesFallback { .. }))
                );
            }
            if brine {
                let formula = if stock == "barium-chloride" {
                    "BaSO4"
                } else {
                    "Mg(OH)2"
                };
                assert!(mol(&lab, "test-a", formula, Phase::Solid) > 1e-6);
            }
            conserved(&before, &lab.totals().unwrap());
            replay(&lab);
        }
    }
}

#[test]
fn concentrated_qualitative_addition_reports_extrapolation() {
    let mut lab = Lab::new_brine(salt_lake::bench().unwrap(), 55).unwrap();
    let r = transfer(&mut lab, "barium-chloride", "unknown-a", 0.5);
    assert!(white(&r));
    assert!(
        r.player_view()
            .notices
            .contains(&PlayerNotice::ConcentratedSolutionExtrapolation)
    );
    let text = serde_json::to_string(&r.player_view()).unwrap();
    for hidden in ["BaSO4", "Mg", "ionic_strength", "inventory"] {
        assert!(!text.contains(hidden));
    }
    replay(&lab);
}

#[test]
fn flame_colors_and_sodium_masking_are_observations_without_identity_or_consumption() {
    let mut lab = Lab::new_brine(salt_lake::bench().unwrap(), 1).unwrap();
    let before = lab.state().clone();
    let r = lab
        .execute(Operation::FlameTest {
            vessel: "unknown-a".into(),
        })
        .unwrap();
    assert!(r.observations.iter().any(|o| o.kind
        == ObservationKind::FlameColor {
            color: Color::Yellow
        }));
    assert!(
        r.observations
            .iter()
            .any(|o| o.kind == ObservationKind::FlameMasked)
    );
    assert_eq!(&before, lab.state());
    let player = serde_json::to_string(&r.player_view()).unwrap();
    for hidden in ["Na", "K+", "Ca", "Mg", "formula", "mol"] {
        assert!(!player.contains(hidden));
    }
    let mut pure = Lab::new_brine(pure_bench(), 1).unwrap();
    let r = pure
        .execute(Operation::FlameTest {
            vessel: "unknown-a".into(),
        })
        .unwrap();
    assert_eq!(r.observations.len(), 2);
    assert_eq!(r.observations[1].kind, ObservationKind::FlameMasked);
    assert_eq!(
        r.observations[0].kind,
        ObservationKind::FlameColor {
            color: Color::Yellow
        }
    );
    replay(&lab);
}

#[test]
fn isolated_flame_colors_and_provisional_detection_limits() {
    for (element, ions, color) in [
        (
            "K",
            vec![
                amount("K+", Phase::Aqueous, 0.01),
                amount("Cl-", Phase::Aqueous, 0.01),
            ],
            Color::Violet,
        ),
        (
            "Ca",
            vec![
                amount("Ca^2+", Phase::Aqueous, 0.01),
                amount("Cl-", Phase::Aqueous, 0.02),
            ],
            Color::OrangeRed,
        ),
        (
            "Ba",
            vec![
                amount("Ba^2+", Phase::Aqueous, 0.01),
                amount("Cl-", Phase::Aqueous, 0.02),
            ],
            Color::Green,
        ),
    ] {
        let mut b = pure_bench();
        let v = b.vessels.get_mut("unknown-a").unwrap();
        v.inventory = vec![amount("H2O", Phase::Liquid, 1.0 / 0.018015)];
        v.inventory.extend(ions);
        let mut lab = Lab::new_brine(b, 1).unwrap();
        let r = lab
            .execute(Operation::FlameTest {
                vessel: "unknown-a".into(),
            })
            .unwrap();
        assert_eq!(
            r.observations[0].kind,
            ObservationKind::FlameColor { color },
            "{element}"
        );
    }
    let mut b = pure_bench();
    for a in &mut b.vessels.get_mut("unknown-a").unwrap().inventory {
        if a.phase == Phase::Aqueous {
            a.mol = 1e-9;
        }
    }
    let mut lab = Lab::new_brine(b, 1).unwrap();
    let r = lab
        .execute(Operation::FlameTest {
            vessel: "unknown-a".into(),
        })
        .unwrap();
    assert_eq!(r.observations[0].kind, ObservationKind::NoVisibleChange);
}

fn crystal_lab() -> Lab {
    let mut b = pure_bench();
    let v = b.vessels.get_mut("unknown-a").unwrap();
    v.inventory = vec![
        amount("H2O", Phase::Liquid, 0.05 / 0.018015),
        amount("Na+", Phase::Aqueous, 0.30),
        amount("Cl-", Phase::Aqueous, 0.32),
        amount("Mg^2+", Phase::Aqueous, 0.01),
        amount("NaCl", Phase::Solid, 0.1),
    ];
    Lab::new_brine(b, 8).unwrap()
}

#[test]
fn wet_filter_and_wash_replace_finite_mother_liquor_and_conserve_all_elements() {
    let mut lab = crystal_lab();
    let before = lab.totals().unwrap();
    lab.execute(Operation::FilterWet {
        from: "unknown-a".into(),
        filtrate: "filtrate".into(),
        paper: "paper".into(),
        retained_liquid_fraction: 0.1,
    })
    .unwrap();
    let before_mg = mol(&lab, "paper", "Mg^2+", Phase::Aqueous);
    assert!(before_mg > 0.0);
    let r = lab
        .execute(Operation::WashCrystals {
            paper: "paper".into(),
            wash: "saturated-brine".into(),
            waste: "waste".into(),
            wash_water_kg: 0.005,
            displacement_fraction: 0.9,
        })
        .unwrap();
    assert!(mol(&lab, "paper", "Mg^2+", Phase::Aqueous) < before_mg * 0.11);
    assert!(
        r.player_view()
            .notices
            .contains(&PlayerNotice::WashDisplacementApproximation)
    );
    assert!(
        lab.state().vessels["waste"]
            .inventory
            .iter()
            .any(|a| a.mol > 0.0)
    );
    lab.execute(Operation::Dry {
        vessel: "paper".into(),
    })
    .unwrap();
    conserved(&before, &lab.totals().unwrap());
    replay(&lab);
}

#[test]
fn wet_filter_and_wash_invalid_parameters_roll_back_atomically() {
    let mut lab = crystal_lab();
    let before = lab.record();
    for retained in [f64::NAN, -0.1, 1.1] {
        assert!(
            lab.execute(Operation::FilterWet {
                from: "unknown-a".into(),
                filtrate: "filtrate".into(),
                paper: "paper".into(),
                retained_liquid_fraction: retained
            })
            .is_err()
        );
        assert_eq!(before, lab.record());
    }
    assert!(
        lab.execute(Operation::WashCrystals {
            paper: "paper".into(),
            wash: "saturated-brine".into(),
            waste: "waste".into(),
            wash_water_kg: 0.005,
            displacement_fraction: 0.9
        })
        .is_err()
    );
    assert_eq!(before, lab.record());
}

#[test]
fn timed_evaporation_stops_and_advances_other_vessels_and_preserves_replay() {
    let mut b = pure_bench();
    b.vessels.get_mut("beaker").unwrap().temperature_k = 303.15;
    b.vessels.get_mut("beaker").unwrap().bath_k = None;
    let mut lab = Lab::new_brine(b, 5).unwrap();
    let before = lab.totals().unwrap();
    let initial_water = lab.state().vessels["unknown-a"]
        .inventory
        .iter()
        .find(|a| a.phase == Phase::Liquid)
        .unwrap()
        .mol;
    lab.execute(Operation::EvaporateFor {
        vessel: "unknown-a".into(),
        seconds: 2.5,
        power_w: 500.0,
    })
    .unwrap();
    assert_eq!(lab.state().elapsed_s, 2.5);
    assert_eq!(lab.state().heaters.len(), 1);
    assert!(lab.state().vessels["beaker"].temperature_k < 303.15);
    let final_water = lab.state().vessels["unknown-a"]
        .inventory
        .iter()
        .find(|a| a.phase == Phase::Liquid)
        .unwrap()
        .mol;
    assert!((initial_water - final_water - 1250.0 / 44004.0).abs() < 1e-5);
    conserved(&before, &lab.totals().unwrap());
    replay(&lab);
    let before = lab.record();
    assert!(
        lab.execute(Operation::EvaporateFor {
            vessel: "unknown-a".into(),
            seconds: f64::NAN,
            power_w: 500.0
        })
        .is_err()
    );
    assert_eq!(before, lab.record());
}

#[test]
fn scenario_is_finite_reproducible_and_reagent_ions_are_charge_balanced() {
    let first = salt_lake::laboratory(1).unwrap();
    let second = salt_lake::laboratory(1).unwrap();
    assert_eq!(first.record(), second.record());
    replay(&first);
    for kind in [
        salt_lake::Reagent::BariumChloride,
        salt_lake::Reagent::SodiumCarbonate,
        salt_lake::Reagent::SaturatedBrine,
    ] {
        let v = salt_lake::reagent(kind, 0.1).unwrap();
        let mut b = Bench::default();
        b.vessels.insert("stock".into(), v);
        assert!(
            Lab::new_brine(b, 1)
                .unwrap()
                .totals()
                .unwrap()
                .charge_c
                .abs()
                < 1e-8
        );
    }
}

#[test]
fn carbonate_reagent_forms_white_calcium_precipitate_without_a_special_test_action() {
    for brine in [false, true] {
        let b = if brine {
            salt_lake::bench().unwrap()
        } else {
            pure_bench()
        };
        let mut lab = Lab::new_brine(b, 5).unwrap();
        lab.execute(Operation::ConfigureEquilibrium {
            vessel: "test-a".into(),
            settings: EquilibriumSettings {
                enabled_solids: vec!["calcite".into()],
                ..Default::default()
            },
        })
        .unwrap();
        transfer(&mut lab, "unknown-a", "test-a", 0.001);
        transfer(&mut lab, "water", "test-a", 0.0045);
        let r = transfer(&mut lab, "sodium-carbonate", "test-a", 0.01);
        assert_eq!(white(&r), brine);
        if brine {
            assert!(mol(&lab, "test-a", "CaCO3", Phase::Solid) > 1e-6);
        }
        replay(&lab);
    }
}

#[test]
fn dry_residue_proxy_preserves_model_heat_at_nonreference_temperature() {
    let mut b = pure_bench();
    let v = b.vessels.get_mut("unknown-a").unwrap();
    v.temperature_k = 303.15;
    v.bath_k = Some(303.15);
    let mut lab = Lab::new_brine(b, 3).unwrap();
    let before = lab.totals().unwrap();
    let result = lab
        .execute(Operation::Dry {
            vessel: "unknown-a".into(),
        })
        .unwrap();
    assert!(result.warnings.contains(&Warning::DryResidueCaloricProxy));
    assert!(result.heat.residual_j.abs() < 1e-6);
    let r = lab
        .execute(Operation::Measure {
            vessel: "unknown-a".into(),
            instrument: "balance".into(),
            tare_kg: 0.05,
        })
        .unwrap();
    assert!(r.warnings.contains(&Warning::DryResidueCaloricProxy));
    assert!(
        r.player_view()
            .notices
            .contains(&PlayerNotice::DryResidueUnidentified)
    );
    conserved(&before, &lab.totals().unwrap());
    replay(&lab);
}
