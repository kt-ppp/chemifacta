//! ACID2b integration tests for `chemifacta_lab::fertilizer`:
//! - Full end-to-end bench workflows for HCl generation and water absorption,
//!   superphosphate mixing and curing, ammonium sulfate crystallization and
//!   mother-liquor recycle, gravimetric phosphorus assay (`Mg2P2O7`) and acid
//!   titration.
//! - RT1 `operation_seconds` consistency with bench `elapsed_s`.
//! - Strict element and charge conservation on every step.
//! - Redaction of backend truth from `StepResult::player_view`.
//! - Bit-identical replay via `Lab::replay` and `Lab::replay_prefix`.

use chemifacta_core::fertilizer::{
    ammonium_sulfate::AmmoniumSulfateSettings,
    analysis::ExtractionMode,
    hcl::{HclAbsorptionSettings, HclGeneratorSettings},
};
use chemifacta_lab::{
    Lab, Operation, Unit,
    fertilizer::{self, operation_seconds},
};

#[test]
fn fertilizer_bench_runs_all_workflows_advances_rt1_clock_and_replays() {
    let mut lab = fertilizer::fertilizer_lab(42).unwrap();
    let mut expected_clock = 0.0;

    let mut run_checked = |lab: &mut Lab, op: Operation| {
        let dt = operation_seconds(&op).expect("fertilizer operation_seconds");
        let step = lab.execute(op).unwrap();
        expected_clock += dt;
        assert!(
            (lab.state().elapsed_s - expected_clock).abs() < 1e-9,
            "clock {} != expected {}",
            lab.state().elapsed_s,
            expected_clock
        );
        // Player report never contains chemical formulas or backend truth.
        let player_json = serde_json::to_string(&step.player_view()).unwrap();
        for forbidden in [
            "Ca5(PO4)3F",
            "Ca3(PO4)2",
            "Ca(H2PO4)2",
            "CaHPO4",
            "Mg2P2O7",
            "(NH4)2SO4",
        ] {
            assert!(
                !player_json.contains(forbidden),
                "player_view leaked {forbidden}: {player_json}"
            );
        }
        step
    };

    // 1. HCl generation and water absorption tower, followed by acid titration.
    run_checked(
        &mut lab,
        Operation::GenerateHclGas {
            salt: fertilizer::SALT.into(),
            salt_kg: 0.120,
            acid: fertilizer::STRONG_ACID.into(),
            acid_kg: 0.130,
            residue: fertilizer::SALT_CAKE.into(),
            off_gas: fertilizer::HCL_GAS.into(),
            settings: HclGeneratorSettings {
                temperature_k: 823.15,
                hold_s: 3600.0,
            },
        },
    );
    run_checked(
        &mut lab,
        Operation::AbsorbHclGas {
            gas: fertilizer::HCL_GAS.into(),
            absorbent: fertilizer::WATER.into(),
            absorbent_kg: 0.200,
            recovered_acid: fertilizer::HYDROCHLORIC_ACID.into(),
            residual_gas: fertilizer::TAIL_GAS.into(),
            settings: HclAbsorptionSettings {
                inlet_temperature_k: 293.15,
                cooling_conductance_w_per_k: 100.0,
                contact_ntu: 5.0,
            },
        },
    );
    let titr_step = run_checked(
        &mut lab,
        Operation::TitrateFertilizerAcid {
            lot: fertilizer::HYDROCHLORIC_ACID.into(),
            sample_kg: 0.005,
        },
    );
    assert_eq!(titr_step.measurements.len(), 2);
    assert_eq!(titr_step.measurements[0].unit, Unit::Kilogram);
    assert_eq!(titr_step.measurements[1].unit, Unit::CubicMetre);
    assert!(titr_step.measurements[1].value > 0.0);

    // 2. Superphosphate mixing and 14-day curing, then gravimetric P2O5 assay.
    run_checked(
        &mut lab,
        Operation::MixSuperphosphate {
            phosphate: fertilizer::FL_PHOSPHATE_ROCK.into(),
            phosphate_kg: 0.250,
            acid: fertilizer::CHAMBER_ACID.into(),
            acid_kg: 0.250,
            product: fertilizer::SUPERPHOSPHATE.into(),
        },
    );
    run_checked(
        &mut lab,
        Operation::CureSuperphosphate {
            lot: fertilizer::SUPERPHOSPHATE.into(),
            days: 14.0,
        },
    );
    run_checked(
        &mut lab,
        Operation::ObserveFertilizer {
            lot: fertilizer::SUPERPHOSPHATE.into(),
        },
    );

    let ext_step = run_checked(
        &mut lab,
        Operation::ExtractPhosphorus {
            sample: fertilizer::SUPERPHOSPHATE.into(),
            sample_kg: 0.010,
            extract: fertilizer::EXTRACT.into(),
            mode: ExtractionMode::Citrate,
        },
    );
    let sample_reading_kg = ext_step.measurements[0].value;
    run_checked(
        &mut lab,
        Operation::PrecipitatePhosphorus {
            extract: fertilizer::EXTRACT.into(),
            precipitate: fertilizer::PRECIPITATE.into(),
            magnesia_mg_mol: 0.05,
            ammonia_nh3_mol: 0.10,
        },
    );
    let ign_step = run_checked(
        &mut lab,
        Operation::IgnitePyrophosphate {
            precipitate: fertilizer::PRECIPITATE.into(),
            ignited: fertilizer::IGNITED.into(),
            temperature_k: 973.15,
        },
    );
    let pyro_reading_kg = ign_step.measurements[0].value;
    let calc_step = run_checked(
        &mut lab,
        Operation::CalculatePhosphorusFraction {
            pyrophosphate_kg: pyro_reading_kg,
            sample_kg: sample_reading_kg,
            as_p2o5: true,
        },
    );
    let measured_avail_p2o5 = calc_step.measurements[0].value;
    assert!(
        (0.155..=0.180).contains(&measured_avail_p2o5),
        "measured available P2O5 = {measured_avail_p2o5}"
    );

    // 3. Ammonium sulfate crystallization and mother-liquor recycle.
    run_checked(
        &mut lab,
        Operation::CrystallizeAmmoniumSulfate {
            liquor: fertilizer::AMMONIA_LIQUOR.into(),
            liquor_kg: 0.800,
            acid: fertilizer::CHAMBER_ACID.into(),
            acid_kg: 0.095,
            crystals: fertilizer::AMMONIUM_SULFATE.into(),
            mother_liquor: fertilizer::MOTHER_LIQUOR.into(),
            settings: AmmoniumSulfateSettings {
                evaporate_water_share: 0.90,
                crystallization_temperature_k: 293.15,
                contact_ntu: 5.0,
            },
        },
    );
    assert!(lab.state().lots.contains_key(fertilizer::AMMONIUM_SULFATE));
    assert!(lab.state().lots.contains_key(fertilizer::MOTHER_LIQUOR));

    // Recycle part of the mother liquor back into the ammonia liquor stock.
    run_checked(
        &mut lab,
        Operation::CombineAmmoniaFeeds {
            from: fertilizer::MOTHER_LIQUOR.into(),
            into: fertilizer::AMMONIA_LIQUOR.into(),
            mass_kg: 0.050,
        },
    );

    // 4. Full record and prefix replay verification.
    let record = lab.record();
    let replayed = Lab::replay(&record).unwrap();
    assert_eq!(replayed.state(), lab.state());
    let prefix = Lab::replay_prefix(&record, 5).unwrap();
    assert_eq!(prefix.record().steps.len(), 5);
}
