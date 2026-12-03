//! HP1f-2a air separation bench: liquid air, the still, the separation
//! plants, the readings, the analysis of the gas, replay and refusal codes.

use chemifacta_core::high_pressure::{
    ATM_PA,
    air_separation::{Columns, Machine},
};
use chemifacta_lab::{
    Lab, LabError, Operation, StepResult,
    air_separation::{LIQUID_TEMPERATURE, NITROGEN_OUT, OXYGEN_OUT, air_lab, operation_seconds},
    high_pressure::{CAUSTIC_SODA, HighPressureEvaluation, OXYGEN_FRACTION, refusal_code},
};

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

fn liquefy(atm: f64, liquid: &str, gas: &str, carbonate: &str) -> Operation {
    Operation::AirLiquefy {
        machine: Machine::Linde,
        air_mol: 100.0,
        high_pressure_pa: atm * ATM_PA,
        flow_mol_s: 1.2,
        engine_fraction: 0.0,
        engine_inlet_k: 0.0,
        precool: true,
        liquid_into: liquid.into(),
        gas_into: gas.into(),
        carbonate_into: carbonate.into(),
    }
}

fn plant(columns: Columns, atm: f64, tag: &str) -> Operation {
    Operation::AirRunPlant {
        machine: Machine::Linde,
        columns,
        air_mol: 100.0,
        high_pressure_pa: atm * ATM_PA,
        flow_mol_s: 1.2,
        stages_first: 20,
        stages_second: 30,
        engine_fraction: 0.0,
        engine_inlet_k: 0.0,
        precool: true,
        single_boil_up: 0.0,
        nitrogen_into: format!("{tag}-n2"),
        oxygen_into: format!("{tag}-o2"),
        waste_into: format!("{tag}-waste"),
        carbonate_into: format!("{tag}-carbonate"),
    }
}

#[test]
fn liquid_air_boiled_in_the_still_and_the_oxygen_analysed_then_replayed() {
    let mut lab = air_lab(7).unwrap();
    let caustic_before = lab.state().lots[CAUSTIC_SODA].components.len();
    assert!(caustic_before > 0);
    let t0 = lab.state().elapsed_s;
    let r = run(&mut lab, liquefy(200.0, "dewar", "back", "soda"));
    let first = truth(&r).clone();
    assert!(lab.state().lots.contains_key("dewar"));
    assert!(lab.state().lots.contains_key("soda"));
    assert!(
        (lab.state().elapsed_s - t0 - operation_seconds(&liquefy(200.0, "", "", "")).unwrap())
            .abs()
            < 1e-6
    );
    let t_liquid = value(&r, LIQUID_TEMPERATURE);
    assert!((t_liquid - 81.0).abs() < 5.0, "liquid at {t_liquid} K");
    assert!(matches!(
        truth(&r),
        HighPressureEvaluation::AirLiquefied { .. }
    ));
    // Boil half of it off at 1 atm: the nitrogen goes first.
    let r = run(
        &mut lab,
        Operation::AirBoilOff {
            liquid: "dewar".into(),
            fraction: 0.5,
            pressure_pa: ATM_PA,
            vapour_into: "vapour".into(),
            liquid_into: "rest".into(),
        },
    );
    let HighPressureEvaluation::AirBoiledOff { boiled, .. } = truth(&r) else {
        panic!("still");
    };
    let before = {
        let HighPressureEvaluation::AirLiquefied { liquefied, .. } = &first else {
            panic!("liquefier");
        };
        liquefied.liquid
    };
    assert!(
        boiled.vapour[0] / boiled.vapour.iter().sum::<f64>()
            > before[0] / before.iter().sum::<f64>() + 0.1
    );
    assert!(lab.state().pressure_gases.contains_key("vapour"));
    assert!(lab.state().lots.contains_key("rest"));
    assert!(!lab.state().lots.contains_key("dewar"));
    // The Hempel burette of the bench reads the vapour's oxygen.
    let r = run(
        &mut lab,
        Operation::HpAnalyseGas {
            gas: "vapour".into(),
        },
    );
    let truth_o2 = boiled.vapour[1] / boiled.vapour.iter().sum::<f64>();
    assert!(
        (value(&r, OXYGEN_FRACTION) - truth_o2).abs() < 0.03,
        "read {} true {truth_o2}",
        value(&r, OXYGEN_FRACTION)
    );
    // Save, reload and replay: the same record, byte for byte.
    let record = lab.record();
    assert!(
        record
            .manifest
            .models
            .iter()
            .any(|m| m == chemifacta_lab::air_separation::MODEL_TAG)
    );
    let text = serde_json::to_string(&record).unwrap();
    let back = serde_json::from_str(&text).unwrap();
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(serde_json::to_string(&replayed.record()).unwrap(), text);
}

#[test]
fn the_double_column_plant_gives_oxygen_and_nitrogen_holders() {
    let mut lab = air_lab(11).unwrap();
    let r = run(&mut lab, plant(Columns::Double, 80.0, "p"));
    let HighPressureEvaluation::AirPlant { plant: made, .. } = truth(&r) else {
        panic!("plant");
    };
    assert!(made.oxygen_purity > 0.95);
    assert!(value(&r, OXYGEN_OUT) > 0.0 && value(&r, NITROGEN_OUT) > 0.0);
    let o2 = lab.state().pressure_gases["p-o2"].amounts;
    assert!(o2.oxygen / o2.total() > 0.95);
    // The Hempel burette finds the same oxygen (to its reading error).
    let r = run(&mut lab, Operation::HpAnalyseGas { gas: "p-o2".into() });
    assert!(value(&r, OXYGEN_FRACTION) > 0.9);
    // The single column leaves waste gas in a third holder.
    let mut lab = air_lab(11).unwrap();
    run(&mut lab, plant(Columns::Single, 150.0, "s"));
    assert!(lab.state().pressure_gases.contains_key("s-waste"));
}

#[test]
fn air_separation_refusals_and_the_stocks_it_needs() {
    let mut lab = air_lab(3).unwrap();
    // Too little pressure: the plant cannot keep itself cold.
    assert_eq!(refused(&mut lab, liquefy(1.6, "a", "b", "c")), "cold_short");
    // The names must be distinct and free.
    assert_eq!(refused(&mut lab, liquefy(200.0, "a", "a", "c")), "occupied");
    run(&mut lab, liquefy(200.0, "dewar", "back", "soda"));
    assert_eq!(
        refused(&mut lab, liquefy(200.0, "dewar", "back2", "soda2")),
        "occupied"
    );
    // The bench takes a limited amount of air.
    let mut big = liquefy(200.0, "d2", "g2", "c2");
    if let Operation::AirLiquefy { air_mol, .. } = &mut big {
        *air_mol = 401.0;
    }
    assert_eq!(refused(&mut lab, big), "air_charge");
    // A holder that is not there.
    assert!(
        lab.execute(Operation::AirBoilOff {
            liquid: "nothing".into(),
            fraction: 0.5,
            pressure_pa: ATM_PA,
            vapour_into: "v".into(),
            liquid_into: "l".into(),
        })
        .is_err()
    );
    // The Claude engine needs the double column.
    let mut op = plant(Columns::Single, 60.0, "c");
    if let Operation::AirRunPlant {
        machine,
        engine_fraction,
        engine_inlet_k,
        ..
    } = &mut op
    {
        *machine = Machine::Claude;
        *engine_fraction = 0.3;
        *engine_inlet_k = 230.0;
    }
    assert_eq!(refused(&mut lab, op), "input");
}
