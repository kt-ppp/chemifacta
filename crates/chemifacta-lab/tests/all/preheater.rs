//! R3a: free and fixed ammonia of the mother liquor on the bench; the
//! pre-heater pilot.
use chemifacta_lab::{
    ammonia_recovery::{FLASK, RecoveryConditions},
    preheater::*,
    *,
};

fn conditions() -> RecoveryConditions {
    RecoveryConditions {
        temperature_k: 373.15,
        steam_ratio_kg_per_kg_water: 1.0,
        contact_time_s: 1800.0,
        ..Default::default()
    }
}

fn amount(inventory: &[ChemicalAmount], formula: &str, phase: Phase) -> f64 {
    inventory
        .iter()
        .filter(|a| a.formula == formula && a.phase == phase)
        .map(|a| a.mol)
        .sum()
}

/// Backend truth: NH3 the distillations delivered to one bottle, mol.
fn delivered(lab: &Lab, bottle: &str) -> f64 {
    lab.record()
        .steps
        .iter()
        .filter(|s| match &s.operation {
            Operation::DistillWithoutLime { absorber, .. }
            | Operation::DistillWithLime { absorber, .. } => absorber == bottle,
            _ => false,
        })
        .flat_map(|s| &s.result.warnings)
        .filter_map(|w| match w {
            Warning::AmmoniaRecovery(e) => Some(e.recovered_nh3_mol),
            _ => None,
        })
        .sum()
}

/// Titrate with the pH readings only: large doses, then 0.01 mL.
fn titrate_to_endpoint(lab: &mut Lab, bottle: &str, start_m3: f64) -> f64 {
    let mut total = start_m3;
    titrate_bottle(lab, bottle, start_m3).unwrap();
    loop {
        let ph = lab
            .record()
            .steps
            .iter()
            .rev()
            .flat_map(|s| &s.result.measurements)
            .find(|m| m.vessel == bottle && m.unit == Unit::Ph)
            .unwrap()
            .value;
        if ph >= 3.8 {
            assert!(ph <= 5.5, "overshot: pH {ph}");
            return total;
        }
        titrate_bottle(lab, bottle, 1e-8).unwrap();
        total += 1e-8;
    }
}

#[test]
fn mother_liquor_sample_is_the_works_filtrate() {
    let per_kg = mother_liquor_per_kg_water().unwrap();
    let nh4 = amount(&per_kg, "NH4^1+", Phase::Aqueous) + amount(&per_kg, "H4N^1+", Phase::Aqueous);
    let lab = mother_liquor_lab(1).unwrap();
    let flask = &lab.state().vessels[FLASK];
    let water: f64 = amount(&flask.inventory, "H2O", Phase::Liquid) * 0.018015;
    assert!((water - 0.01).abs() < 1e-12, "{water}");
    // Fixed (chloride) ammonium about 4.6 of 5 mol NH3 per kg brine water;
    // free ammonia and carbonate about 1:1 (ammonium bicarbonate).
    let cl = amount(&per_kg, "Cl^1-", Phase::Aqueous);
    let na = amount(&per_kg, "Na^1+", Phase::Aqueous);
    assert!(cl > na && cl - na > 4.0, "{per_kg:?} {nh4}");
}

#[test]
fn two_stage_distillation_separates_free_and_fixed_ammonia() {
    let mut lab = mother_liquor_lab(7).unwrap();
    // The first lime-free distillation, gas through barium hydroxide.
    let first = distill_without_lime(&mut lab, ABSORBER_FREE, true, &conditions()).unwrap();
    assert!(
        first
            .observations
            .iter()
            .any(|o| o.vessel == BARIUM && o.kind == ObservationKind::WhitePrecipitateFormed)
    );
    let view = serde_json::to_string(&first.player_view()).unwrap();
    assert!(!view.contains("preheater_co2") && !view.contains("recovered_nh3"));
    for _ in 0..13 {
        distill_without_lime(&mut lab, ABSORBER_FREE, false, &conditions()).unwrap();
    }
    // The carbonate is gone: no precipitate any more.
    let last = distill_without_lime(&mut lab, ABSORBER_FREE, true, &conditions()).unwrap();
    assert!(
        last.observations
            .iter()
            .any(|o| o.kind == ObservationKind::NoPrecipitateFormed)
    );
    // Lime, then distillation continued into the second bottle.
    let mut limed =
        distill_with_lime(&mut lab, ABSORBER_FIXED, true, 0.004, &conditions()).unwrap();
    assert!(
        limed
            .observations
            .iter()
            .any(|o| o.kind == ObservationKind::NoPrecipitateFormed)
    );
    for _ in 0..16 {
        limed = distill_with_lime(&mut lab, ABSORBER_FIXED, false, 0.0, &conditions()).unwrap();
    }
    let _ = limed;
    // Free: acid 0.02 mol, the delivered NH3 neutralised part of it.
    let free_truth = delivered(&lab, ABSORBER_FREE);
    let fixed_truth = delivered(&lab, ABSORBER_FIXED);
    let start = (FREE_ACID_MOL - free_truth) / TITRANT_MOL_PER_M3 - 2e-7;
    let endpoint = titrate_to_endpoint(&mut lab, ABSORBER_FREE, (start * 1e8).round() / 1e8);
    let free = calculate_ammonia(&mut lab, ABSORBER_FREE, (endpoint * 1e8).round() / 1e8)
        .unwrap()
        .measurements
        .remove(0);
    assert_eq!(free.unit, Unit::KilogramPerCubicMetre);
    let free_truth_g_l = free_truth * 17.031 / 0.01;
    assert!(
        (free.value - free_truth_g_l).abs() <= free.maximum_error,
        "{} {free_truth_g_l} {}",
        free.value,
        free.maximum_error
    );
    let start = (FIXED_ACID_MOL - fixed_truth) / TITRANT_MOL_PER_M3 - 2e-7;
    let endpoint = titrate_to_endpoint(&mut lab, ABSORBER_FIXED, (start * 1e8).round() / 1e8);
    let fixed = calculate_ammonia(&mut lab, ABSORBER_FIXED, (endpoint * 1e8).round() / 1e8)
        .unwrap()
        .measurements
        .remove(0);
    let fixed_truth_g_l = fixed_truth * 17.031 / 0.01;
    assert!((fixed.value - fixed_truth_g_l).abs() <= fixed.maximum_error);
    // The sample: free about 9 g/L, fixed about 99 g/L (the works' liquor).
    let per_kg = mother_liquor_per_kg_water().unwrap();
    let sample_fixed = (amount(&per_kg, "Cl^1-", Phase::Aqueous)
        - amount(&per_kg, "Na^1+", Phase::Aqueous))
        * 0.01
        * 17.031
        / 0.01;
    assert!(fixed.value > free.value * 5.0);
    assert!(
        (fixed.value - sample_fixed).abs() < 0.02 * sample_fixed,
        "{} {sample_fixed}",
        fixed.value
    );
    eprintln!(
        "R3a bench: free {:.3} ± {:.3} g/L (truth {free_truth_g_l:.3}), fixed {:.3} ± {:.3} g/L (truth {fixed_truth_g_l:.3}, sample {sample_fixed:.3})",
        free.value, free.maximum_error, fixed.value, fixed.maximum_error
    );
    // A wrong endpoint is refused.
    assert!(calculate_ammonia(&mut lab, ABSORBER_FIXED, endpoint + 1e-6).is_err());
    // The barium carbonate on the filter weighs about CO2 x M(BaCO3).
    lab.execute(Operation::Filter {
        from: BARIUM.into(),
        filtrate: FILTRATE.into(),
        paper: FILTER.into(),
    })
    .unwrap();
    let weighed = lab
        .execute(Operation::Measure {
            vessel: FILTER.into(),
            instrument: BALANCE.into(),
            tare_kg: lab.state().vessels[FILTER].spec.tare_kg,
        })
        .unwrap()
        .measurements
        .remove(0);
    let co2_truth: f64 = lab
        .record()
        .steps
        .iter()
        .flat_map(|s| &s.result.warnings)
        .filter_map(|w| match w {
            Warning::AmmoniaRecovery(e) => Some(e.preheater_co2_mol),
            _ => None,
        })
        .take(1)
        .sum();
    assert!(
        (weighed.value - co2_truth * 0.197_336).abs() < 1e-6,
        "{} {}",
        weighed.value,
        co2_truth
    );
    eprintln!(
        "R3a bench: BaCO3 {:.4} g (CO2 of the first distillation {co2_truth:.6} mol)",
        weighed.value * 1000.0
    );
    // Exact replay and JSON round trip.
    let record = lab.record();
    let bytes = serde_json::to_vec(&record).unwrap();
    let restored: ExperimentRecord = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(Lab::replay(&restored).unwrap().record(), record);
}

#[test]
fn lime_present_refuses_the_lime_free_distillation_and_stocks_are_finite() {
    let mut lab = mother_liquor_lab(3).unwrap();
    distill_with_lime(&mut lab, ABSORBER_FIXED, false, 0.006, &conditions()).unwrap();
    // Lime in the flask is refused, but it is not a short stock.
    let refused = distill_without_lime(&mut lab, ABSORBER_FREE, false, &conditions());
    assert!(matches!(&refused, Err(e) if !matches!(e, LabError::InsufficientStock(_))));
    // R3b.1: a finite stock running out has its own error type.
    assert!(matches!(
        distill_with_lime(&mut lab, ABSORBER_FIXED, false, 1.0, &conditions()),
        Err(LabError::InsufficientStock(Stock::Lime))
    ));
    let mut lab = mother_liquor_lab(4).unwrap();
    let steamy = RecoveryConditions {
        steam_ratio_kg_per_kg_water: 100.0,
        ..conditions()
    };
    let mut result = Ok(());
    for _ in 0..6 {
        result = distill_without_lime(&mut lab, ABSORBER_FREE, false, &steamy).map(|_| ());
        if result.is_err() {
            break;
        }
    }
    assert_eq!(result, Err(LabError::InsufficientStock(Stock::BoilerWater)));
}

#[test]
fn pilot_readings_follow_the_preheater() {
    let base = RecoveryConditions {
        lime_stoichiometric_ratio: 1.0,
        ..RecoveryConditions::improved()
    };
    let mut last: Option<(f64, f64, f64)> = None;
    for stages in [0, 1, 3, 6] {
        let c = RecoveryConditions {
            preheater_stages: stages,
            ..base
        };
        let pilot = run_preheater_pilot(&c, 100.0, 11).unwrap();
        pilot.validate().unwrap();
        assert_eq!(pilot.conditions(), Some(&c));
        let read = |id: &str| {
            pilot
                .readings()
                .iter()
                .find(|m| m.instrument == id)
                .unwrap()
                .value
        };
        let co2 = read(PILOT_PREHEATER_CO2);
        let carbonate = read(PILOT_LIME_STAGE_CARBONATE);
        let limestone = read(PILOT_LIMESTONE);
        eprintln!(
            "R3a pilot: trays {stages}: CO2 {co2:.3} kg/day, lime-stage carbonate {carbonate:.2} g/L, limestone {limestone:.1} kg/t"
        );
        if stages == 0 {
            assert!(co2.abs() <= 0.01);
        }
        if let Some((c0, k0, l0)) = last {
            // kg/day is per the batch's run time (R1 rule): more trays run
            // longer, so the rate need not grow; the carbonate and the
            // limestone fall.
            assert!(
                co2 > 0.0 && c0 >= -0.01 && carbonate < k0 && limestone < l0,
                "{stages}"
            );
        }
        last = Some((co2, carbonate, limestone));
        // Deterministic.
        assert_eq!(
            run_preheater_pilot(&c, 100.0, 11).unwrap().readings(),
            pilot.readings()
        );
    }
    // The R1 conditions JSON keeps no pre-heater field when 0.
    let json = serde_json::to_string(&base).unwrap();
    assert!(!json.contains("preheater"));
    let three = RecoveryConditions {
        preheater_stages: 3,
        ..base
    };
    let back: RecoveryConditions =
        serde_json::from_str(&serde_json::to_string(&three).unwrap()).unwrap();
    assert_eq!(back, three);
}

// ---- R3a: no pre-heater is the pre-R3a still, bit for bit ----------------
//
// Reference values computed with the pre-R3a code (main 79b4019) in the dev
// profile of `tools/test-rust.sh` (lab at opt-level 0, core/process at 1).
// The pre-heater must not change a single bit when `preheater_stages` is 0
// (docs/core/R3a.md 8 and 12).

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn r1_evaluation(
    record: &ExperimentRecord,
) -> chemifacta_lab::ammonia_recovery::RecoveryEvaluation {
    record
        .steps
        .iter()
        .flat_map(|s| &s.result.warnings)
        .find_map(|w| match w {
            Warning::AmmoniaRecovery(e) => Some(e.clone()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn zero_trays_lab_matches_pre_r3a_bits() {
    use chemifacta_lab::ammonia_recovery::*;
    let c = RecoveryConditions {
        lime_stoichiometric_ratio: 1.1,
        temperature_k: 373.15,
        stages: 12,
        steam_ratio_kg_per_kg_water: 1.0,
        contact_time_s: 1800.0,
        ..Default::default()
    };
    let mut lab = recovery_lab(10).unwrap();
    distill(&mut lab, &c).unwrap();
    let e = r1_evaluation(&lab.record());
    let dose = (INITIAL_ACID_MOL - e.recovery_fraction * INITIAL_AMMONIUM_MOL - 1e-5)
        / chemifacta_lab::ammonia_recovery::TITRANT_MOL_PER_M3;
    titrate(&mut lab, dose).unwrap();
    let m = calculate_recovery(&mut lab, (dose * 1e8).round() / 1e8)
        .unwrap()
        .measurements
        .remove(0);
    assert_eq!(e.recovery_fraction.to_bits(), 0x3fe3_5a74_a0ab_e102);
    assert_eq!(e.heat_required_j.to_bits(), 0x4111_b20b_917c_6e97);
    assert_eq!(e.steam_kg.to_bits(), 0x3fb9_9999_9999_999a);
    assert_eq!(e.residual_ammonia_mol.to_bits(), 0x3f70_300e_8e80_27ab);
    assert_eq!(m.value.to_bits(), 0x3fe3_62b6_ae7d_566e);
    // The whole record (operations, results, final bench) as before R3a.
    assert_eq!(
        fnv(&serde_json::to_vec(&lab.record()).unwrap()),
        0x2377_5f27_eae9_0eb9
    );
}

#[test]
fn zero_trays_pilot_matches_pre_r3a_bits() {
    use chemifacta_lab::ammonia_recovery::{ContactorDesign, run_pilot};
    let mut packed = RecoveryConditions::improved();
    packed.contactor = Some(ContactorDesign::Packed { height_m: 4.0 });
    packed.absorber.contactor = Some(ContactorDesign::Packed { height_m: 4.0 });
    for (conditions, digest, recovery, heat) in [
        (
            RecoveryConditions::improved(),
            0x0e31_1321_6bdc_3d84_u64,
            0x3fec_22f7_d410_a4b2_u64,
            0x4164_d10f_47ce_7710_u64,
        ),
        (
            packed,
            0x38e0_0785_3a8c_d49e,
            0x3fee_52f1_3a76_c17a,
            0x4164_d20f_9de2_34d0,
        ),
    ] {
        let pilot = run_pilot(&conditions, 100.0, 7).unwrap();
        let e = pilot.evaluation().unwrap();
        assert_eq!(e.recovery_fraction.to_bits(), recovery);
        assert_eq!(e.heat_required_j.to_bits(), heat);
        assert_eq!(e.steam_kg.to_bits(), 0x4008_0000_0000_0001);
        assert_eq!(fnv(&serde_json::to_vec(pilot.record()).unwrap()), digest);
    }
}

#[test]
fn zero_trays_factory_matches_pre_r3a_bits() {
    use chemifacta_lab::ammonia_recovery::{AbsorberConditions, ContactorDesign};
    use chemifacta_process::{
        ProcessModel,
        soda::{SodaRoute, SodaSettings},
    };
    let model = ProcessModel::soda().unwrap();
    let packed = Some(ContactorDesign::Packed { height_m: 4.0 });
    let sieve = RecoveryConditions {
        contactor: Some(ContactorDesign::SieveTray),
        absorber: AbsorberConditions {
            contactor: Some(ContactorDesign::SieveTray),
            ..Default::default()
        },
        ..RecoveryConditions::default()
    };
    let r2_best = RecoveryConditions {
        contactor: packed,
        lime_stoichiometric_ratio: 1.1,
        temperature_k: 373.15,
        stages: 0,
        stage_efficiency: 0.65,
        steam_ratio_kg_per_kg_water: 0.3,
        contact_time_s: 1800.0,
        absorber: AbsorberConditions {
            contactor: packed,
            stages: 0,
            ..AbsorberConditions::default()
        },
        ..RecoveryConditions::default()
    };
    // (recovery, limestone kg/t, fuel GJ/t, fuel carbon kg/t, cost/t)
    // R3c.1: up to ratio 1.0 the metered limestone is the CO2 shortfall, as
    // before R3a, bit for bit (the screen's default still).
    let solved = |conditions: RecoveryConditions| {
        SodaSettings {
            ammonia_recovery_conditions: Some(conditions),
            ..SodaSettings::default()
        }
        .solve(&model, SodaRoute::Solvay)
        .unwrap()
    };
    let (_, _, k) = solved(sieve);
    let actual = [
        k.ammonia_recovery_fraction.unwrap(),
        k.raw_materials_kg_per_t["CaCO3"],
        k.fuel_energy_gj_per_t,
        k.raw_materials_kg_per_t["fuel-carbon"],
        k.provisional_cost_per_t,
    ]
    .map(f64::to_bits);
    assert_eq!(
        actual,
        [
            0x3fc3_4eda_8b19_89ff_u64,
            0x4092_33ff_e8fe_be99,
            0x403c_68d6_a7c0_a3d8,
            0x408b_191b_ad00_532c,
            0x4074_236e_973d_fab8,
        ]
    );
    assert_eq!(k.preheater_co2_kg_per_t, None);
    // R3c.1: at ratio 1.1 (R2's best still and R1's improved one) the
    // ratio is over the liquor's stoichiometric lime (all ammonia freed, all
    // carbonate calcite): the lime term wins with a 10 % surplus, which frees
    // nothing more than ratio 1.0 (the recovery moves only by the lime milk's
    // water). Before R3c.1 these rows were the pre-R3a bits of a ratio over
    // NH4+/2 (about 1.01 x the need).
    let decomposed = chemifacta_process::soda::FuelData::builtin()
        .unwrap()
        .proc2
        .lime_kiln_decomposed_fraction;
    for conditions in [r2_best, RecoveryConditions::improved()] {
        let (_, s, k) = solved(conditions);
        let (_, _, at_1) = solved(RecoveryConditions {
            lime_stoichiometric_ratio: 1.0,
            ..conditions
        });
        let liquor = &s.streams["mother-liquor"].rates;
        let stoichiometric =
            chemifacta_core::ammonia_recovery::lime_stoichiometric_mol(liquor, &model.elements)
                .unwrap();
        let caco3 = model
            .species("CaCO3", chemifacta_core::species::Phase::Solid)
            .unwrap();
        let lime = s.streams["limestone"].rates.amount(&caco3).0 * decomposed;
        assert!((lime - 1.1 * stoichiometric).abs() < 1e-12 * stoichiometric);
        assert!(k.raw_materials_kg_per_t["CaCO3"] > 1.09 * at_1.raw_materials_kg_per_t["CaCO3"]);
        assert!(
            (k.ammonia_recovery_fraction.unwrap() - at_1.ammonia_recovery_fraction.unwrap()).abs()
                < 1e-4
        );
        assert_eq!(k.preheater_co2_kg_per_t, None);
    }
}
