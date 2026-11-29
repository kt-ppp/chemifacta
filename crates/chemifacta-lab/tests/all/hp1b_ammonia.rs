//! HP1b bench: synthesis gas from burnt electrolytic hydrogen, drying,
//! compression, the synthesis tube, the analyses, readings only, RT1 times,
//! replay, determinism and refusal codes.

use chemifacta_core::high_pressure::{ATM_PA, Gas, compression::Drive, purification::DryingAgent};
use chemifacta_lab::{
    ExperimentRecord, Lab, Measurement, ObservationKind, Operation, StepResult, Unit, Warning,
    high_pressure::{
        self, AIR, ALKALI_BURETTE, AMMONIA_FRACTION, CAUSTIC_SODA, ELECTROLYTIC_HYDROGEN,
        FUSED_CATALYST, HYDROGEN_FRACTION, HighPressureEvaluation, HighPressureObservation,
        OXYGEN_FRACTION, QUICKLIME, RECEIVER, REDUCED_IRON_CATALYST, RESIDUE_FRACTION, WATER,
        WATER_FRACTION, high_pressure_lab, operation_seconds, refusal_code,
    },
};

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let expected = operation_seconds(&op).expect("every operation has a duration");
    let before = lab.state().elapsed_s;
    let r = lab
        .execute(op.clone())
        .unwrap_or_else(|e| panic!("{op:?}: {e}"));
    assert!(
        (lab.state().elapsed_s - before - expected).abs() < 1e-6,
        "{op:?}"
    );
    r
}

fn refused(lab: &mut Lab, op: Operation) -> String {
    let before = serde_json::to_string(&lab.record()).unwrap();
    let error = lab.execute(op.clone()).expect_err("refused");
    // A refusal changes nothing.
    assert_eq!(
        before,
        serde_json::to_string(&lab.record()).unwrap(),
        "{op:?}"
    );
    refusal_code(&error).unwrap_or_else(|| panic!("{op:?}: {error}"))
}

fn moles(lab: &Lab, id: &str) -> f64 {
    lab.state().pressure_gases[id].amounts.total()
}

fn truth(r: &StepResult) -> &HighPressureEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::HighPressure(e) => Some(e.as_ref()),
            _ => None,
        })
        .expect("backend evaluation")
}

fn reading<'a>(r: &'a StepResult, instrument: &str) -> &'a Measurement {
    r.measurements
        .iter()
        .find(|m| m.instrument == instrument)
        .unwrap_or_else(|| panic!("no reading {instrument}: {:?}", r.measurements))
}

fn at<'a>(r: &'a StepResult, vessel: &str) -> &'a Measurement {
    r.measurements
        .iter()
        .find(|m| m.vessel == vessel)
        .unwrap_or_else(|| panic!("no reading at {vessel}"))
}

/// Synthesis gas 3 H2 : N2 from the electrolytic hydrogen and air,
/// freed of carbon dioxide and water, into "syngas".
fn synthesis_gas(lab: &mut Lab) {
    let h2 = lab.state().pressure_gases[ELECTROLYTIC_HYDROGEN]
        .amounts
        .fraction(Gas::Hydrogen);
    run(
        lab,
        Operation::HpBurnHydrogen {
            hydrogen: ELECTROLYTIC_HYDROGEN.into(),
            hydrogen_mol: 2.761 * 12.0 / h2,
            air: AIR.into(),
            air_mol: 12.0,
            cooling_temperature_k: 288.15,
            into: "burnt".into(),
            water_into: "burner-water".into(),
        },
    );
    let mol = moles(lab, "burnt");
    run(
        lab,
        Operation::HpDryGas {
            gas: "burnt".into(),
            gas_mol: mol,
            agent: DryingAgent::CausticSoda,
            stock: CAUSTIC_SODA.into(),
            agent_kg: 0.2,
            into: "syngas".into(),
            spent_into: "spent-soda".into(),
        },
    );
}

fn compressed(lab: &mut Lab, atm: f64) {
    let mol = moles(lab, "syngas");
    run(
        lab,
        Operation::HpCompressGas {
            gas: "syngas".into(),
            gas_mol: mol,
            outlet_pressure_pa: atm * ATM_PA,
            stages: 5,
            cooling_temperature_k: 293.15,
            drive: Drive::Electric,
            into: "pressed".into(),
            water_into: "cooler-water".into(),
        },
    );
    let mol = moles(lab, "pressed");
    run(
        lab,
        Operation::HpDryGas {
            gas: "pressed".into(),
            gas_mol: mol,
            agent: DryingAgent::Quicklime,
            stock: QUICKLIME.into(),
            agent_kg: 0.05,
            into: "cylinder".into(),
            spent_into: "spent-lime".into(),
        },
    );
}

fn tube(catalyst: &str, hours: f64, off: &str, liquid: &str) -> Operation {
    Operation::HpRunSynthesisTube {
        gas: "cylinder".into(),
        catalyst: catalyst.into(),
        catalyst_kg: 0.02,
        bed_temperature_k: 723.15,
        space_velocity_per_h: 5_000.0,
        duration_s: hours * 3600.0,
        condenser_temperature_k: 253.15,
        liquid_into: liquid.into(),
        off_gas_into: off.into(),
    }
}

#[test]
fn ammonia_is_made_and_read_from_the_bench() {
    let mut lab = high_pressure_lab(7).unwrap();
    synthesis_gas(&mut lab);
    // Water in the burnt gas read by the drying tube (before drying).
    let mut wet = high_pressure_lab(7).unwrap();
    let h2 = wet.state().pressure_gases[ELECTROLYTIC_HYDROGEN]
        .amounts
        .fraction(Gas::Hydrogen);
    run(
        &mut wet,
        Operation::HpBurnHydrogen {
            hydrogen: ELECTROLYTIC_HYDROGEN.into(),
            hydrogen_mol: 2.761 * 12.0 / h2,
            air: AIR.into(),
            air_mol: 12.0,
            cooling_temperature_k: 288.15,
            into: "burnt".into(),
            water_into: "burner-water".into(),
        },
    );
    let expected_water = wet.state().pressure_gases["burnt"]
        .amounts
        .fraction(Gas::Water);
    let r = run(
        &mut wet,
        Operation::HpMeasureGasWater {
            gas: "burnt".into(),
            sample_m3: 0.005,
        },
    );
    let m = reading(&r, WATER_FRACTION);
    assert!(
        (m.value - expected_water).abs() <= m.maximum_error + 1e-4,
        "{m:?}"
    );
    // Hempel analysis of the synthesis gas.
    let r = run(
        &mut lab,
        Operation::HpAnalyseGas {
            gas: "syngas".into(),
        },
    );
    let h2 = reading(&r, HYDROGEN_FRACTION).value;
    let residue = reading(&r, RESIDUE_FRACTION).value;
    assert!((h2 - 0.747).abs() < 0.005, "{h2}");
    assert!((h2 / residue - 2.97).abs() < 0.1, "{h2} {residue}");
    assert!(reading(&r, OXYGEN_FRACTION).value.abs() < 0.002);
    compressed(&mut lab, 100.0);
    let r = run(&mut lab, tube(FUSED_CATALYST, 4.0, "off-gas", "receiver-1"));
    let HighPressureEvaluation::Synthesis {
        converted,
        condensed,
        ..
    } = truth(&r)
    else {
        panic!("synthesis truth");
    };
    assert!(converted.outlet.fraction(Gas::Ammonia) > 0.1);
    assert!(condensed.liquid_ammonia_mol > 0.0);
    // The receiver on the balance: about the condensed ammonia's mass.
    let liquid = at(&r, RECEIVER).value;
    assert!((liquid - condensed.liquid_ammonia_mol * 0.017_031).abs() < 1e-4);
    // Nothing in the player's report names a composition.
    let shown = serde_json::to_string(&r.player_view()).unwrap();
    for word in ["ammonia", "nitrogen", "converted", "extent", "poison"] {
        assert!(!shown.contains(word), "{word}: {shown}");
    }
    // The off-gas's ammonia from the titration and meter readings.
    let true_y = {
        let g = lab.state().pressure_gases["off-gas"].amounts;
        g.ammonia / (g.total() - g.water)
    };
    let r = run(
        &mut lab,
        Operation::HpTitrateAmmonia {
            gas: "off-gas".into(),
            sample_m3: 0.003,
            acid_m3: 1.0e-5,
        },
    );
    let m = reading(&r, AMMONIA_FRACTION);
    assert!(
        (m.value - true_y).abs() <= m.maximum_error,
        "{m:?} vs {true_y}"
    );
    assert!(at(&r, ALKALI_BURETTE).value > 0.0);
    assert!(m.maximum_error < 0.1 * true_y);
    let r = run(
        &mut lab,
        Operation::HpObserve {
            target: "off-gas".into(),
        },
    );
    assert_eq!(
        r.observations[0].kind,
        ObservationKind::HighPressure(HighPressureObservation::Gas {
            smells_of_ammonia: true
        })
    );
    let r = run(
        &mut lab,
        Operation::HpObserve {
            target: "receiver-1".into(),
        },
    );
    assert_eq!(
        r.observations[0].kind,
        ObservationKind::HighPressure(HighPressureObservation::Liquid { boils_off: true })
    );
    let r = run(
        &mut lab,
        Operation::HpWeighLot {
            lot: "receiver-1".into(),
        },
    );
    assert_eq!(r.measurements[0].unit, Unit::Kilogram);
    // Unpromoted iron makes less from the same cylinder.
    let fused_y = {
        let r = run(&mut lab, tube(FUSED_CATALYST, 1.0, "off-2", "receiver-2"));
        match truth(&r) {
            HighPressureEvaluation::Synthesis { converted, .. } => {
                converted.outlet.fraction(Gas::Ammonia)
            }
            _ => panic!("synthesis truth"),
        }
    };
    let r = run(
        &mut lab,
        tube(REDUCED_IRON_CATALYST, 1.0, "off-3", "receiver-3"),
    );
    match truth(&r) {
        HighPressureEvaluation::Synthesis { converted, .. } => {
            assert!(converted.outlet.fraction(Gas::Ammonia) < 0.8 * fused_y);
        }
        _ => panic!("synthesis truth"),
    }
    // Save, reload and replay: the same record, byte for byte.
    let record = lab.record();
    let text = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(back, record);
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(serde_json::to_string(&replayed.record()).unwrap(), text);
    let prefix = Lab::replay_prefix(&back, 3).unwrap();
    assert_eq!(prefix.record().steps.len(), 3);
}

#[test]
fn electrolytic_hydrogen_is_washed_and_deoxidized_on_the_bench() {
    let mut lab = high_pressure_lab(5).unwrap();
    let oxygen = lab.state().pressure_gases[ELECTROLYTIC_HYDROGEN]
        .amounts
        .oxygen;
    assert!(oxygen > 0.0);
    run(
        &mut lab,
        Operation::HpWashGas {
            gas: ELECTROLYTIC_HYDROGEN.into(),
            gas_mol: 50.0,
            water: WATER.into(),
            water_kg: 5.0,
            water_temperature_k: 288.15,
            into: "washed".into(),
            water_into: "wash-water".into(),
        },
    );
    let mol = moles(&lab, "washed");
    let r = run(
        &mut lab,
        Operation::HpDeoxidizeGas {
            gas: "washed".into(),
            gas_mol: mol,
            bed_temperature_k: 573.15,
            into: "clean".into(),
            water_into: "deox-water".into(),
        },
    );
    assert_eq!(lab.state().pressure_gases["clean"].amounts.oxygen, 0.0);
    let HighPressureEvaluation::Deoxidize { deoxidized, .. } = truth(&r) else {
        panic!("deoxidizer truth");
    };
    assert!(deoxidized.water_made_mol > 0.0);
    let r = run(
        &mut lab,
        Operation::HpAnalyseGas {
            gas: "clean".into(),
        },
    );
    assert!(reading(&r, OXYGEN_FRACTION).value.abs() < 0.002);
    assert!(reading(&r, HYDROGEN_FRACTION).value > 0.99);
}

#[test]
fn the_same_seed_and_steps_give_the_same_record() {
    let make = || {
        let mut lab = high_pressure_lab(11).unwrap();
        synthesis_gas(&mut lab);
        compressed(&mut lab, 150.0);
        run(&mut lab, tube(FUSED_CATALYST, 2.0, "off", "liquid"));
        serde_json::to_string(&lab.record()).unwrap()
    };
    assert_eq!(make(), make());
}

#[test]
fn refusals_have_codes_and_change_nothing() {
    let mut lab = high_pressure_lab(3).unwrap();
    // Compressing the wet, oxygen-bearing electrolytic hydrogen in one
    // stage overheats.
    assert_eq!(
        refused(
            &mut lab,
            Operation::HpCompressGas {
                gas: ELECTROLYTIC_HYDROGEN.into(),
                gas_mol: 10.0,
                outlet_pressure_pa: 50.0 * ATM_PA,
                stages: 1,
                cooling_temperature_k: 293.15,
                drive: Drive::Steam,
                into: "a".into(),
                water_into: "b".into(),
            }
        ),
        "discharge_too_hot"
    );
    assert_eq!(
        refused(
            &mut lab,
            Operation::HpCompressGas {
                gas: ELECTROLYTIC_HYDROGEN.into(),
                gas_mol: 10.0,
                outlet_pressure_pa: 500.0 * ATM_PA,
                stages: 8,
                cooling_temperature_k: 293.15,
                drive: Drive::Steam,
                into: "a".into(),
                water_into: "b".into(),
            }
        ),
        "rig_pressure"
    );
    for (op, code) in [
        (
            Operation::HpDeoxidizeGas {
                gas: AIR.into(),
                gas_mol: 1.0,
                bed_temperature_k: 573.15,
                into: "a".into(),
                water_into: "b".into(),
            },
            "deoxidizer_overheats",
        ),
        (
            Operation::HpMixGases {
                first: ELECTROLYTIC_HYDROGEN.into(),
                first_mol: 5.0,
                second: AIR.into(),
                second_mol: 5.0,
                into: "a".into(),
            },
            "explosive_mixture",
        ),
        (
            Operation::HpBurnHydrogen {
                hydrogen: ELECTROLYTIC_HYDROGEN.into(),
                hydrogen_mol: 5.0,
                air: AIR.into(),
                air_mol: 20.0,
                cooling_temperature_k: 293.15,
                into: "a".into(),
                water_into: "b".into(),
            },
            "oxygen_left",
        ),
        (
            Operation::HpDryGas {
                gas: ELECTROLYTIC_HYDROGEN.into(),
                gas_mol: 300.0,
                agent: DryingAgent::Quicklime,
                stock: QUICKLIME.into(),
                agent_kg: 0.01,
                into: "a".into(),
                spent_into: "b".into(),
            },
            "desiccant_short",
        ),
        (
            Operation::HpDryGas {
                gas: ELECTROLYTIC_HYDROGEN.into(),
                gas_mol: 1.0,
                agent: DryingAgent::Quicklime,
                stock: CAUSTIC_SODA.into(),
                agent_kg: 0.01,
                into: "a".into(),
                spent_into: "b".into(),
            },
            "wrong_stock",
        ),
        (
            Operation::HpWashGas {
                gas: ELECTROLYTIC_HYDROGEN.into(),
                gas_mol: 1000.0,
                water: WATER.into(),
                water_kg: 1.0,
                water_temperature_k: 288.15,
                into: "a".into(),
                water_into: "b".into(),
            },
            "short",
        ),
        (
            Operation::HpDeoxidizeGas {
                gas: ELECTROLYTIC_HYDROGEN.into(),
                gas_mol: 1.0,
                bed_temperature_k: 573.15,
                into: AIR.into(),
                water_into: "b".into(),
            },
            "occupied",
        ),
        (
            Operation::HpTitrateAmmonia {
                gas: AIR.into(),
                sample_m3: 1.0,
                acid_m3: 1.0e-5,
            },
            "sample_measure",
        ),
        (
            Operation::HpRunSynthesisTube {
                gas: ELECTROLYTIC_HYDROGEN.into(),
                catalyst: WATER.into(),
                catalyst_kg: 0.01,
                bed_temperature_k: 723.15,
                space_velocity_per_h: 5_000.0,
                duration_s: 3600.0,
                condenser_temperature_k: 253.15,
                liquid_into: "a".into(),
                off_gas_into: "b".into(),
            },
            "not_catalyst",
        ),
        (
            // At atmospheric pressure the rate law does not reach.
            Operation::HpRunSynthesisTube {
                gas: ELECTROLYTIC_HYDROGEN.into(),
                catalyst: FUSED_CATALYST.into(),
                catalyst_kg: 0.01,
                bed_temperature_k: 723.15,
                space_velocity_per_h: 5_000.0,
                duration_s: 3600.0,
                condenser_temperature_k: 253.15,
                liquid_into: "a".into(),
                off_gas_into: "b".into(),
            },
            "pressure_range",
        ),
    ] {
        assert_eq!(refused(&mut lab, op), code);
    }
    // An ammonia-bearing gas may not go through the drying tube or Hempel.
    synthesis_gas(&mut lab);
    compressed(&mut lab, 100.0);
    run(&mut lab, tube(FUSED_CATALYST, 1.0, "off", "liquid"));
    assert_eq!(
        refused(&mut lab, Operation::HpAnalyseGas { gas: "off".into() }),
        "ammonia_in_sample"
    );
    assert_eq!(
        refused(
            &mut lab,
            Operation::HpTitrateAmmonia {
                gas: "off".into(),
                sample_m3: 0.003,
                acid_m3: 1.0e-7,
            }
        ),
        "acid_short"
    );
    // The bench is only for its own laboratory.
    let mut other = chemifacta_lab::electro::electro_lab(1).unwrap();
    assert!(
        other
            .execute(Operation::HpObserve { target: "x".into() })
            .is_err()
    );
}

#[test]
fn other_benches_do_not_carry_gas_holders() {
    let lab = chemifacta_lab::chlor_alkali::chlor_alkali_lab(1).unwrap();
    let text = serde_json::to_string(&lab.record()).unwrap();
    assert!(!text.contains("pressure_gases"));
    assert!(
        high_pressure::standard_bench()
            .unwrap()
            .pressure_gases
            .len()
            == 2
    );
}

#[test]
fn the_compressors_meters_read_its_drive() {
    use chemifacta_lab::high_pressure::{ELECTRICITY_METER, STEAM_METER};
    let mut lab = high_pressure_lab(9).unwrap();
    synthesis_gas(&mut lab);
    for (drive, meter, unit, other, into) in [
        (
            Drive::Electric,
            ELECTRICITY_METER,
            Unit::KilowattHour,
            STEAM_METER,
            "a",
        ),
        (
            Drive::Steam,
            STEAM_METER,
            Unit::Kilogram,
            ELECTRICITY_METER,
            "b",
        ),
    ] {
        let r = run(
            &mut lab,
            Operation::HpCompressGas {
                gas: "syngas".into(),
                gas_mol: 10.0,
                outlet_pressure_pa: 30.0 * ATM_PA,
                stages: 4,
                cooling_temperature_k: 293.15,
                drive,
                into: into.into(),
                water_into: format!("{into}-water"),
            },
        );
        let m = reading(&r, meter);
        assert_eq!(m.unit, unit);
        let HighPressureEvaluation::Compress { energy, .. } = truth(&r) else {
            panic!("compressor truth");
        };
        let value = match drive {
            Drive::Electric => energy.electric_j / 3.6e6,
            Drive::Steam => energy.steam_kg,
        };
        assert!((m.value - value).abs() <= m.maximum_error, "{m:?} {value}");
        assert!(value > 0.0);
        assert!(r.measurements.iter().all(|m| m.instrument != other));
    }
}
