//! R3a (docs/core/R3a.md): the still's pre-heater.
use chemifacta_core::{
    ammonia_recovery::{
        AmmoniaRecoveryModel, ContactorDesign, LimeChemistry, RecoveryConditions, RecoveryResult,
        ammonia_and_carbonate,
    },
    element::ElementTable,
    mixture::Mixture,
    species::{Phase, Species},
    units::AmountOfSubstance,
};

fn mixture(rows: &[(&str, Phase, f64)]) -> Mixture {
    let elements = ElementTable::builtin().unwrap();
    let mut m = Mixture::new();
    for (formula, phase, mol) in rows {
        let s = Species::parse(formula, *phase, &elements).unwrap();
        let n = m.amount(&s).0 + mol;
        m.set_amount(s, AmountOfSubstance(n)).unwrap();
    }
    m
}

/// The PROC3 factory mother liquor entering the still (mol/s, PROC3.md 2).
fn mother_liquor() -> Mixture {
    mixture(&[
        ("H2O", Phase::Liquid, 43.45),
        ("NH4+", Phase::Aqueous, 4.988),
        ("NH3", Phase::Aqueous, 0.011),
        ("Na+", Phase::Aqueous, 1.435),
        ("Cl-", Phase::Aqueous, 6.0),
        ("HCO3-", Phase::Aqueous, 0.373),
        ("CO3^2-", Phase::Aqueous, 0.025),
        ("CO2", Phase::Aqueous, 0.036),
    ])
}

fn lime_milk(lime: f64) -> Mixture {
    mixture(&[
        ("Ca(OH)2", Phase::Solid, lime),
        ("CaCO3", Phase::Solid, 0.1),
        ("H2O", Phase::Liquid, 2.3),
    ])
}

fn conditions(preheater: u32) -> RecoveryConditions {
    RecoveryConditions {
        preheater_stages: preheater,
        ..RecoveryConditions::improved()
    }
}

fn close(a: f64, b: f64) {
    assert!(
        (a - b).abs() <= 1e-9 * (1.0 + a.abs().max(b.abs())),
        "{a} != {b}"
    );
}

fn conserves(feed: &[&Mixture], r: &RecoveryResult) {
    let elements = ElementTable::builtin().unwrap();
    let mut ledger = std::collections::BTreeMap::<String, f64>::new();
    let (mut mass, mut charge) = (0.0, 0.0);
    let mut rows: Vec<(&Mixture, f64)> = feed.iter().map(|m| (*m, 1.0)).collect();
    rows.extend([
        (&r.steam_feed, 1.0),
        (&r.residual, -1.0),
        (&r.recovered, -1.0),
        (&r.vent, -1.0),
    ]);
    for (inventory, sign) in rows {
        for (e, n) in inventory.element_amounts().unwrap() {
            *ledger.entry(e).or_default() += sign * n.0;
        }
        mass += sign * inventory.total_mass(&elements).unwrap().0;
        charge += sign * inventory.total_charge().unwrap().0;
        assert!(inventory.amounts().values().all(|n| n.0 >= 0.0));
    }
    for n in ledger.values() {
        assert!(n.abs() < 1e-8, "element residual {n}");
    }
    assert!(mass.abs() < 1e-9 && charge.abs() < 1e-8);
    close(
        r.inlet_enthalpy_j + r.heat_required_j,
        r.outlet_enthalpy_j + r.rejected_heat_j,
    );
}

#[test]
fn zero_stages_is_the_proc3_still_bit_for_bit() {
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let mut feed = mother_liquor();
    for (s, n) in lime_milk(2.8).amounts() {
        feed.set_amount(s.clone(), AmountOfSubstance(feed.amount(s).0 + n.0))
            .unwrap();
    }
    let c = RecoveryConditions::improved();
    let a = model.recover(&feed, &c).unwrap();
    assert_eq!(a.preheater_co2_mol, 0.0);
    assert!(a.preheater_stages.is_empty());
    // A separate lime milk needs a pre-heater.
    assert!(
        model
            .recover_with_lime_milk(&mother_liquor(), &lime_milk(2.8), &c)
            .is_err()
    );
}

#[test]
fn stages_drive_off_carbonate_and_conserve() {
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let elements = ElementTable::builtin().unwrap();
    let ml = mother_liquor();
    let (n0, c0) = ammonia_and_carbonate(&ml, &elements).unwrap();
    let mut last_carbonate = c0;
    let mut last_lime = f64::INFINITY;
    let mut last_heat = 0.0;
    for stages in 0..=8 {
        let c = conditions(stages);
        let r = if stages == 0 {
            let mut feed = ml.clone();
            for (s, n) in lime_milk(2.8).amounts() {
                feed.set_amount(s.clone(), AmountOfSubstance(feed.amount(s).0 + n.0))
                    .unwrap();
            }
            let r = model.recover(&feed, &c).unwrap();
            conserves(&[&feed], &r);
            r
        } else {
            let r = model
                .recover_with_lime_milk(&ml, &lime_milk(2.8), &c)
                .unwrap();
            conserves(&[&ml, &lime_milk(2.8)], &r);
            assert_eq!(r.preheater_stages.len(), stages as usize);
            // Pre-heater profile: carbonate falls every tray.
            let mut prev = c0;
            for s in &r.preheater_stages {
                assert!(s.carbonate_mol < prev);
                prev = s.carbonate_mol;
            }
            close(r.lime_stage_carbonate_mol, prev);
            close(r.preheater_co2_mol, c0 - prev);
            r
        };
        assert!(r.lime_stage_carbonate_mol <= last_carbonate);
        last_carbonate = r.lime_stage_carbonate_mol;
        // Less carbonate at the lime: less calcite and less lime needed.
        let needed = r.carbonate_precipitated_mol + 0.5 * (r.lime_consumed_mol);
        assert!(needed <= last_lime + 1e-12);
        last_lime = needed;
        // The desorption heat of the driven-off ammonium carbonate.
        if stages > 0 {
            assert!(r.heat_required_j > last_heat);
        }
        last_heat = r.heat_required_j;
        // B2: steam_ratio defines net top steam G_top leaving in vent; boiler steam G_bot adds condensation.
        let steam = Species::parse("H2O", Phase::Gas, &elements).unwrap();
        let top_steam_kg = r.vent.amount(&steam).0 * 0.018015;
        close(
            top_steam_kg,
            (43.45 + 2.3) * 0.018015 * c.steam_ratio_kg_per_kg_water,
        );
        assert!(r.steam_kg > top_steam_kg);
        assert!(r.recovered_nh3_mol + r.residual_ammonia_mol + r.vent_nh3_mol - n0 < 1e-9);
    }
    // Eight trays leave a small fraction of the carbonate (stage efficiency).
    assert!(last_carbonate < 0.01 * c0, "{last_carbonate}");
}

#[test]
fn ammonium_chloride_alone_hardly_loses_ammonia_without_lime() {
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let liquor = mixture(&[
        ("H2O", Phase::Liquid, 0.1 / 0.018015),
        ("NH4+", Phase::Aqueous, 0.01),
        ("Cl-", Phase::Aqueous, 0.01),
    ]);
    let c = RecoveryConditions {
        stages: 1,
        ..conditions(1)
    };
    let r = model.strip_without_lime(&liquor, &c).unwrap();
    conserves(&[&liquor], &r);
    // Hydrolysis makes the liquor acid and stops itself.
    assert!(r.stripped_nh3_mol < 1e-3 * 0.01, "{}", r.stripped_nh3_mol);
    assert_eq!(r.preheater_co2_mol, 0.0);
}

#[test]
fn lab_distillation_without_lime_separates_free_ammonia() {
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let elements = ElementTable::builtin().unwrap();
    let scale = 1e-3;
    let mut liquor = Mixture::new();
    for (s, n) in mother_liquor().amounts() {
        liquor
            .set_amount(s.clone(), AmountOfSubstance(n.0 * scale))
            .unwrap();
    }
    let c = RecoveryConditions {
        stages: 1,
        ..conditions(1)
    };
    let fixed = (6.0 - 1.435) * scale;
    let (n_start, _) = ammonia_and_carbonate(&liquor, &elements).unwrap();
    let mut total = 0.0;
    for _ in 0..12 {
        let r = model.strip_without_lime(&liquor, &c).unwrap();
        conserves(&[&liquor], &r);
        total += r.stripped_nh3_mol;
        liquor = r.residual;
    }
    let (n, carbonate) = ammonia_and_carbonate(&liquor, &elements).unwrap();
    // Free ammonia goes, the fixed (chloride) ammonium stays.
    assert!(carbonate < 1e-5 * scale, "{carbonate}");
    assert!((n - fixed).abs() < 0.01 * fixed, "{n} {fixed}");
    assert!((total - (n_start - n)).abs() < 1e-12);
    // Adding lime then releases the fixed ammonium.
    let mut limed = liquor.clone();
    limed
        .set_amount(
            Species::parse("Ca(OH)2", Phase::Solid, &elements).unwrap(),
            AmountOfSubstance(fixed),
        )
        .unwrap();
    let r = model
        .strip(
            &limed,
            &RecoveryConditions {
                stages: 1,
                ..RecoveryConditions::improved()
            },
        )
        .unwrap();
    conserves(&[&limed], &r);
    assert!(r.stripped_nh3_mol > 0.3 * fixed);
}

#[test]
fn packed_stills_use_sieve_preheater_trays_and_legacy_lime_refuses() {
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let mut c = conditions(3);
    c.contactor = Some(ContactorDesign::Packed { height_m: 4.0 });
    c.stages = 0;
    let sieve = RecoveryConditions {
        contactor: Some(ContactorDesign::SieveTray),
        stages: 3,
        ..c
    };
    assert_eq!(
        c.preheater_stage_efficiency().unwrap(),
        sieve.preheater_stage_efficiency().unwrap()
    );
    let r = model
        .recover_with_lime_milk(&mother_liquor(), &lime_milk(2.8), &c)
        .unwrap();
    conserves(&[&mother_liquor(), &lime_milk(2.8)], &r);
    assert!(r.preheater_co2_mol > 0.0);
    let legacy = AmmoniaRecoveryModel::builtin()
        .unwrap()
        .with_lime_chemistry(LimeChemistry::Legacy);
    assert!(
        legacy
            .recover_with_lime_milk(&mother_liquor(), &lime_milk(2.8), &c)
            .is_err()
    );
    // Deterministic.
    assert_eq!(
        r,
        model
            .recover_with_lime_milk(&mother_liquor(), &lime_milk(2.8), &c)
            .unwrap()
    );
}

/// R3c (docs/core/R3c.md): the equivalent pre-heater of an estimate from
/// records. The apparatus correlation's own efficiency gives the same bits;
/// another efficiency drives off another amount, conserving everything.
#[test]
fn equivalent_pre_heater_efficiency() {
    let elements = ElementTable::builtin().unwrap();
    let c = conditions(4);
    let base = AmmoniaRecoveryModel::builtin().unwrap();
    let liquor = mother_liquor();
    let milk = lime_milk(2.6);
    let own = base.recover_with_lime_milk(&liquor, &milk, &c).unwrap();
    let same = base
        .clone()
        .with_equivalent_preheater(Some(c.preheater_stage_efficiency().unwrap()))
        .unwrap()
        .recover_with_lime_milk(&liquor, &milk, &c)
        .unwrap();
    assert_eq!(own, same);
    let none = base.clone().with_equivalent_preheater(None).unwrap();
    assert_eq!(
        none.recover_with_lime_milk(&liquor, &milk, &c).unwrap(),
        own
    );
    let mut previous = f64::INFINITY;
    for efficiency in [0.0, 0.2, 0.5, 1.0] {
        let model = base
            .clone()
            .with_equivalent_preheater(Some(efficiency))
            .unwrap();
        let p = model.preheat(&liquor, &c).unwrap();
        let demand =
            chemifacta_core::ammonia_recovery::lime_stoichiometric_mol(&p.liquor, &elements)
                .unwrap()
                * c.lime_stoichiometric_ratio;
        let coupled_milk = mixture(&[
            ("Ca(OH)2", Phase::Solid, demand),
            (
                "H2O",
                Phase::Liquid,
                c.lime_stage.milk_water_kg(demand) / 0.018015,
            ),
        ]);
        let r = model
            .recover_with_lime_milk(&liquor, &coupled_milk, &c)
            .unwrap();
        conserves(&[&liquor, &coupled_milk], &r);
        assert!(r.lime_stage_carbonate_mol < previous, "{efficiency}");
        previous = r.lime_stage_carbonate_mol;
        close(p.stripped_co2_mol, r.preheater_co2_mol);
        if efficiency == 0.0 {
            assert_eq!(p.stripped_co2_mol, 0.0);
        }
    }
    for bad in [-0.1, 1.1, f64::NAN] {
        assert!(base.clone().with_equivalent_preheater(Some(bad)).is_err());
    }
}

#[test]
fn r3d_countercurrent_convergence_stages_and_edges() {
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let ml = mother_liquor();
    let milk = lime_milk(2.7);
    let base = RecoveryConditions::improved();
    for stages in [0_u32, 1, 32, 128] {
        for pre in [0_u32, 4] {
            let c = RecoveryConditions {
                stages,
                preheater_stages: pre,
                ..base
            };
            let r = if pre > 0 {
                model.recover_with_lime_milk(&ml, &milk, &c).unwrap()
            } else {
                let mut f = ml.clone();
                for (s, n) in milk.amounts() {
                    f.set_amount(s.clone(), AmountOfSubstance(f.amount(s).0 + n.0))
                        .unwrap();
                }
                model.recover(&f, &c).unwrap()
            };
            conserves(&[&ml, &milk], &r);
            assert!(r.energy_residual_j.abs() < 1e-8);
            if stages == 0 {
                assert_eq!(r.recovered_nh3_mol, 0.0);
            } else {
                assert!(r.recovery_fraction > 0.0 && r.recovery_fraction < 1.0);
            }
            // Deterministic across repeated runs.
            let repeat = if pre > 0 {
                model.recover_with_lime_milk(&ml, &milk, &c).unwrap()
            } else {
                let mut f = ml.clone();
                for (s, n) in milk.amounts() {
                    f.set_amount(s.clone(), AmountOfSubstance(f.amount(s).0 + n.0))
                        .unwrap();
                }
                model.recover(&f, &c).unwrap()
            };
            assert_eq!(r, repeat);
        }
    }
    // Temperature and steam_ratio edge envelopes (including cold 298.15 K, default 353.15 K / 0.08, high steam 2.0).
    for (temp_k, steam) in [
        (298.15, 0.0),
        (298.15, 0.30),
        (353.15, 0.08),
        (373.15, 0.005),
        (373.15, 2.0),
    ] {
        let c = RecoveryConditions {
            temperature_k: temp_k,
            steam_ratio_kg_per_kg_water: steam,
            stages: 8,
            preheater_stages: 4,
            ..base
        };
        let r = model.recover_with_lime_milk(&ml, &milk, &c).unwrap();
        conserves(&[&ml, &milk], &r);
        assert!(r.energy_residual_j.abs() < 1e-8);
    }
}
