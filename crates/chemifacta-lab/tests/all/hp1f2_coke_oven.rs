//! HP1f-2b coke-oven gas bench: water wash, 3 % ammonia water wash,
//! caustic soda drying, 3-stage cryogenic separation, trace CO analysis,
//! ammonia synthesis from the separated hydrogen, replay and refusals.

use chemifacta_core::high_pressure::{ATM_PA, Gas, purification::DryingAgent};
use chemifacta_lab::{
    Lab, LabError, Operation, StepResult,
    coal_gas::TRACE_CARBON_MONOXIDE_FRACTION,
    coke_oven::{
        AMMONIA_WATER, COKE_OVEN_GAS, ETHYLENE_OUT, HYDROGEN_OUT, LIQUID_NITROGEN, METHANE_OUT,
        TAIL_OUT, coke_oven_lab, operation_seconds,
    },
    high_pressure::{
        CAUSTIC_SODA, FUSED_CATALYST, HYDROGEN_FRACTION, HighPressureEvaluation, WATER,
        refusal_code,
    },
};

const C: f64 = 273.15;

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    match lab.execute(op.clone()) {
        Ok(r) => r,
        Err(e) => panic!("{op:?}: {e}"),
    }
}

fn refused(lab: &mut Lab, op: Operation) -> String {
    let error: LabError = lab.execute(op).unwrap_err();
    refusal_code(&error).unwrap_or_else(|| panic!("not a bench refusal: {error}"))
}

fn truth(r: &StepResult) -> &HighPressureEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            chemifacta_lab::Warning::HighPressure(e) => Some(e.as_ref()),
            _ => None,
        })
        .expect("high-pressure truth")
}

fn value(r: &StepResult, at: &str) -> f64 {
    r.measurements
        .iter()
        .rfind(|m| m.vessel == at || m.instrument == at)
        .unwrap_or_else(|| panic!("no reading {at}"))
        .value
}

#[test]
fn coke_oven_bench_separates_hydrogen_synthesizes_ammonia_and_replays() {
    let mut lab = coke_oven_lab(19).unwrap();
    assert!(lab.state().pressure_gases.contains_key(COKE_OVEN_GAS));
    assert!(lab.state().lots.contains_key(AMMONIA_WATER));
    assert!(lab.state().lots.contains_key(LIQUID_NITROGEN));

    let t0 = lab.state().elapsed_s;
    let ww = Operation::CokeWaterWash {
        gas: COKE_OVEN_GAS.into(),
        gas_mol: 100.0,
        pressure_pa: 25.0 * ATM_PA,
        water: WATER.into(),
        water_kg: 150.0,
        water_temperature_k: C + 15.0,
        into: "ww-gas".into(),
        water_into: "ww-drain".into(),
    };
    let dt_ww = operation_seconds(&ww).unwrap();
    let r = run(&mut lab, ww);
    assert!(matches!(
        truth(&r),
        HighPressureEvaluation::CokeWaterWash { .. }
    ));
    assert!((lab.state().elapsed_s - t0 - dt_ww).abs() < 1e-6);

    let ww_mol = lab.state().pressure_gases["ww-gas"].amounts.total();
    let r = run(
        &mut lab,
        Operation::CokeAmmoniaWash {
            gas: "ww-gas".into(),
            gas_mol: ww_mol,
            liquor: AMMONIA_WATER.into(),
            liquor_kg: 5.0,
            temperature_k: C + 20.0,
            into: "aw-gas".into(),
            spent_into: "aw-spent".into(),
        },
    );
    assert!(matches!(
        truth(&r),
        HighPressureEvaluation::CokeAmmoniaWash { .. }
    ));

    let aw_mol = lab.state().pressure_gases["aw-gas"].amounts.total();
    run(
        &mut lab,
        Operation::HpDryGas {
            gas: "aw-gas".into(),
            gas_mol: aw_mol,
            agent: DryingAgent::CausticSoda,
            stock: CAUSTIC_SODA.into(),
            agent_kg: 0.2,
            into: "dry-gas".into(),
            spent_into: "dry-spent".into(),
        },
    );

    let dry_mol = lab.state().pressure_gases["dry-gas"].amounts.total();
    let r = run(
        &mut lab,
        Operation::CokeSeparate {
            gas: "dry-gas".into(),
            gas_mol: dry_mol,
            flow_mol_s: 10.0,
            ethylene_k: C - 110.0,
            methane_k: C - 180.0,
            liquid_nitrogen: LIQUID_NITROGEN.into(),
            liquid_nitrogen_mol: 4.0,
            wash_k: C - 205.0,
            wash_stages: 8,
            expand_hydrogen: true,
            precool: false,
            hydrogen_into: "h2-cut".into(),
            ethylene_into: "c2h4-cut".into(),
            methane_into: "ch4-cut".into(),
            tail_into: "tail-cut".into(),
        },
    );
    let HighPressureEvaluation::CokeSeparate { separated, .. } = truth(&r) else {
        panic!("separate");
    };
    assert!(separated.hydrogen_purity > 0.96);
    assert!(value(&r, HYDROGEN_OUT) > 0.0);
    assert!(value(&r, ETHYLENE_OUT) > 0.0);
    assert!(value(&r, METHANE_OUT) > 0.0);
    assert!(value(&r, TAIL_OUT) > 0.0);
    assert!(
        lab.state().pressure_gases["c2h4-cut"]
            .amounts
            .fraction(Gas::Ethylene)
            > 0.40
    );

    // Trace CO (< 0.02 %) and H2 (> 95 %) measured with bench instruments.
    let r = run(
        &mut lab,
        Operation::CoalMeasureCarbonMonoxide {
            gas: "h2-cut".into(),
            sample_m3: 1.0e-3,
        },
    );
    assert!(value(&r, TRACE_CARBON_MONOXIDE_FRACTION) < 2.0e-4);

    let r = run(
        &mut lab,
        Operation::CoalAnalyseGas {
            gas: "h2-cut".into(),
        },
    );
    assert!(value(&r, HYDROGEN_FRACTION) > 0.94);

    // Purified hydrogen + nitrogen makes ammonia in the synthesis tube.
    run(
        &mut lab,
        Operation::AirRunPlant {
            machine: chemifacta_core::high_pressure::air_separation::Machine::Linde,
            columns: chemifacta_core::high_pressure::air_separation::Columns::Double,
            air_mol: 50.0,
            high_pressure_pa: 80.0 * ATM_PA,
            flow_mol_s: 1.2,
            stages_first: 20,
            stages_second: 30,
            engine_fraction: 0.0,
            engine_inlet_k: 0.0,
            precool: true,
            single_boil_up: 0.0,
            nitrogen_into: "air-n2".into(),
            oxygen_into: "air-o2".into(),
            waste_into: "air-waste".into(),
            carbonate_into: "air-carb".into(),
        },
    );
    let h2_mol = lab.state().pressure_gases["h2-cut"].amounts.hydrogen;
    let n2_in_h2 = lab.state().pressure_gases["h2-cut"].amounts.nitrogen;
    let n2_need = (h2_mol / 3.0 - n2_in_h2).max(1.0);
    let h2_cut_mol = lab.state().pressure_gases["h2-cut"].amounts.total();
    run(
        &mut lab,
        Operation::HpMixGases {
            first: "h2-cut".into(),
            first_mol: h2_cut_mol,
            second: "air-n2".into(),
            second_mol: n2_need,
            into: "synth-mix".into(),
        },
    );
    let synth_mol = lab.state().pressure_gases["synth-mix"].amounts.total();
    run(
        &mut lab,
        Operation::HpCompressGas {
            gas: "synth-mix".into(),
            gas_mol: synth_mol,
            outlet_pressure_pa: 200.0 * ATM_PA,
            stages: 4,
            cooling_temperature_k: C + 15.0,
            drive: chemifacta_core::high_pressure::compression::Drive::Electric,
            into: "synth-hp".into(),
            water_into: "synth-drain".into(),
        },
    );
    let r = run(
        &mut lab,
        Operation::HpRunSynthesisTube {
            gas: "synth-hp".into(),
            catalyst: FUSED_CATALYST.into(),
            catalyst_kg: 0.01,
            bed_temperature_k: C + 475.0,
            space_velocity_per_h: 10_000.0,
            duration_s: 3600.0,
            condenser_temperature_k: C - 20.0,
            liquid_into: "nh3-liq".into(),
            off_gas_into: "nh3-off".into(),
        },
    );
    let HighPressureEvaluation::Synthesis { converted, .. } = truth(&r) else {
        panic!("synthesis");
    };
    assert!(converted.outlet.fraction(Gas::Ammonia) > 0.08);

    // Save, reload and replay: identical record byte-for-byte.
    let record = lab.record();
    assert!(
        record
            .manifest
            .models
            .iter()
            .any(|m| m == chemifacta_lab::coke_oven::MODEL_TAG)
    );
    let text = serde_json::to_string(&record).unwrap();
    let back = serde_json::from_str(&text).unwrap();
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(serde_json::to_string(&replayed.record()).unwrap(), text);
}

#[test]
fn coke_oven_bench_refusals_and_redaction() {
    let mut lab = coke_oven_lab(7).unwrap();
    // Unwashed gas into cold box -> carbon_dioxide.
    assert_eq!(
        refused(
            &mut lab,
            Operation::CokeSeparate {
                gas: COKE_OVEN_GAS.into(),
                gas_mol: 20.0,
                flow_mol_s: 5.0,
                ethylene_k: C - 110.0,
                methane_k: C - 180.0,
                liquid_nitrogen: LIQUID_NITROGEN.into(),
                liquid_nitrogen_mol: 1.0,
                wash_k: C - 205.0,
                wash_stages: 8,
                expand_hydrogen: true,
                precool: false,
                hydrogen_into: "h".into(),
                ethylene_into: "e".into(),
                methane_into: "m".into(),
                tail_into: "t".into(),
            }
        ),
        "carbon_dioxide"
    );
    // Distinct output IDs required.
    assert_eq!(
        refused(
            &mut lab,
            Operation::CokeWaterWash {
                gas: COKE_OVEN_GAS.into(),
                gas_mol: 20.0,
                pressure_pa: 25.0 * ATM_PA,
                water: WATER.into(),
                water_kg: 30.0,
                water_temperature_k: C + 15.0,
                into: "same".into(),
                water_into: "same".into(),
            }
        ),
        "occupied"
    );
}
