//! HP1f-1 coal synthesis gas bench: coke to synthesis gas to ammonia on the
//! bench, the readings, the analysis, replay and refusal codes.

use chemifacta_core::high_pressure::{
    ATM_PA, Gas,
    coal_gas::{CopperLiquor, Generator},
    compression::Drive,
    purification::DryingAgent,
};
use chemifacta_lab::{
    Lab, LabError, Operation, StepResult,
    coal_gas::{
        BACK_ACID, BARYTA, CARBON_MONOXIDE_FRACTION, COKE, COPPER_LIQUOR, SCRUB_DRIVE, SHIFT_BED,
        TRACE_CARBON_MONOXIDE_FRACTION, coal_gas_lab,
    },
    high_pressure::{
        self, CARBON_DIOXIDE_FRACTION, CAUSTIC_SODA, FUSED_CATALYST, HYDROGEN_FRACTION,
        HighPressureEvaluation, RESIDUE_FRACTION, WATER, high_pressure_lab, refusal_code,
    },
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

fn derived(r: &StepResult, name: &str) -> f64 {
    r.measurements
        .iter()
        .rfind(|m| m.instrument == name)
        .unwrap_or_else(|| panic!("no value {name}"))
        .value
}

fn dry_mol(lab: &Lab, id: &str) -> f64 {
    let g = lab.state().pressure_gases[id].amounts;
    g.total() - g.water
}

fn generator(kind: Generator, kg: f64, name: &str) -> Operation {
    Operation::CoalRunGenerator {
        generator: kind,
        coke: COKE.into(),
        coke_kg: kg,
        water: WATER.into(),
        into: name.into(),
        water_into: format!("{name}-drain"),
        ash_into: format!("{name}-ash"),
    }
}

fn shift(gas: &str, mol: f64, inlet_c: f64, into: &str) -> Operation {
    Operation::CoalShiftGas {
        gas: gas.into(),
        gas_mol: mol,
        water: WATER.into(),
        steam_per_dry_gas: 3.0,
        inlet_temperature_k: inlet_c + 273.15,
        into: into.into(),
        water_into: format!("{into}-drain"),
    }
}

fn compress(gas: &str, mol: f64, atm: f64, into: &str) -> Operation {
    Operation::HpCompressGas {
        gas: gas.into(),
        gas_mol: mol,
        outlet_pressure_pa: atm * ATM_PA,
        stages: 3,
        cooling_temperature_k: 288.15,
        drive: Drive::Electric,
        into: into.into(),
        water_into: format!("{into}-drain"),
    }
}

fn copper(gas: &str, mol: f64, litres: f64, into: &str) -> Operation {
    Operation::CoalCopperWash {
        gas: gas.into(),
        gas_mol: mol,
        liquor: COPPER_LIQUOR.into(),
        liquor_l: litres,
        temperature_k: 283.15,
        into: into.into(),
        spent_into: format!("{into}-liquor"),
    }
}

fn tube(gas: &str, into: &str) -> Operation {
    Operation::HpRunSynthesisTube {
        gas: gas.into(),
        catalyst: FUSED_CATALYST.into(),
        catalyst_kg: 0.01,
        bed_temperature_k: 500.0 + 273.15,
        space_velocity_per_h: 20_000.0,
        duration_s: 3600.0,
        condenser_temperature_k: 253.15,
        liquid_into: format!("{into}-liquid"),
        off_gas_into: format!("{into}-off"),
    }
}

/// Water gas and producer gas, mixed so that about 3 H2 : 1 N2 follows.
fn mixed(lab: &mut Lab) -> f64 {
    run(lab, generator(Generator::WaterGas, 0.5, "water-gas"));
    run(lab, generator(Generator::ProducerGas, 0.3, "producer"));
    let water = lab.state().pressure_gases["water-gas"].amounts.total();
    let producer = lab.state().pressure_gases["producer"].amounts.total();
    // Water gas to producer gas about 1.8 : 1 (dry).
    let share = (dry_mol(lab, "water-gas") / 1.8) / dry_mol(lab, "producer");
    run(
        lab,
        Operation::HpMixGases {
            first: "water-gas".into(),
            first_mol: water,
            second: "producer".into(),
            second_mol: producer * share.min(1.0),
            into: "mixed".into(),
        },
    );
    lab.state().pressure_gases["mixed"].amounts.total()
}

#[test]
fn coke_to_ammonia_on_the_bench_and_replay() {
    let mut lab = coal_gas_lab(41).unwrap();
    let n = mixed(&mut lab);
    assert!(lab.state().pressure_gases["mixed"].amounts.carbon_monoxide > 0.0);
    let r = run(&mut lab, shift("mixed", n, 450.0, "shifted"));
    // The bed's exit thermometer shows it warming.
    assert!(value(&r, SHIFT_BED) > 500.0 + 273.15);
    // The burette sees the CO turned into CO2.
    let before = dry_mol(&lab, "shifted");
    let r = run(
        &mut lab,
        Operation::CoalAnalyseGas {
            gas: "shifted".into(),
        },
    );
    assert!(dry_mol(&lab, "shifted") < before);
    let (co2, co, h2, rest) = (
        derived(&r, CARBON_DIOXIDE_FRACTION),
        derived(&r, CARBON_MONOXIDE_FRACTION),
        derived(&r, HYDROGEN_FRACTION),
        derived(&r, RESIDUE_FRACTION),
    );
    assert!((0.25..0.33).contains(&co2), "CO2 {co2}");
    assert!((0.01..0.03).contains(&co), "CO {co}");
    assert!((co2 + co + h2 + rest - 1.0).abs() < 0.005);
    let shown = serde_json::to_string(&r.player_view()).unwrap();
    for word in ["methane", "carbon_monoxide\":", "drained"] {
        assert!(!shown.contains(word), "{word}: {shown}");
    }
    // The blank reads zero.
    let r = run(
        &mut lab,
        Operation::Blank {
            of: Box::new(Operation::CoalAnalyseGas {
                gas: "shifted".into(),
            }),
        },
    );
    assert!(derived(&r, CARBON_MONOXIDE_FRACTION).abs() < 0.002);
    // The wash: about 75 mol of water per mol at 25 atm and 15 C.
    let n = lab.state().pressure_gases["shifted"].amounts.total();
    let dry = dry_mol(&lab, "shifted");
    let water_kg = 76.0 * dry * 0.018_015;
    let r = run(
        &mut lab,
        Operation::CoalScrubGas {
            gas: "shifted".into(),
            gas_mol: n,
            pressure_pa: 25.0 * ATM_PA,
            water: WATER.into(),
            water_kg,
            water_temperature_k: 288.15,
            into: "washed".into(),
            water_into: "scrub-drain".into(),
        },
    );
    assert!(value(&r, SCRUB_DRIVE) > 0.0);
    let washed = lab.state().pressure_gases["washed"].amounts;
    assert!(washed.carbon_dioxide / washed.total() < 0.01);
    assert!(washed.carbon_monoxide > 0.0);
    // Compressed to 200 atm (CO in the equation of state).
    let n = washed.total();
    run(&mut lab, compress("washed", n, 200.0, "pressed"));
    // Not clean enough for the catalyst yet.
    let pressed = lab.state().pressure_gases["pressed"].amounts;
    assert!(pressed.fraction(Gas::CarbonMonoxide) > 2.0e-4);
    let code = refused(&mut lab, tube("pressed", "dirty"));
    assert!(
        code == "carbon_dioxide" || code == "carbon_monoxide",
        "{code}"
    );
    let n = pressed.total();
    // A litre of liquor cannot carry the mole of CO.
    assert_eq!(
        refused(&mut lab, copper("pressed", n, 1.0, "a")),
        "copper_liquor_short"
    );
    let r = run(&mut lab, copper("pressed", n, 3.0, "coppered"));
    let HighPressureEvaluation::CoalCopperWash { washed: w, .. } = truth(&r) else {
        panic!("copper truth");
    };
    assert!(w.absorbed.carbon_monoxide > 0.0);
    let out = lab.state().pressure_gases["coppered"].amounts;
    assert!(out.fraction(Gas::CarbonMonoxide) < 1.0e-4);
    // CO2 left: the tube still refuses until the caustic soda takes it.
    assert_eq!(refused(&mut lab, tube("coppered", "wet")), "carbon_dioxide");
    let n = out.total();
    run(
        &mut lab,
        Operation::HpDryGas {
            gas: "coppered".into(),
            gas_mol: n,
            agent: DryingAgent::CausticSoda,
            stock: CAUSTIC_SODA.into(),
            agent_kg: 0.1,
            into: "syngas".into(),
            spent_into: "spent-soda".into(),
        },
    );
    let g = lab.state().pressure_gases["syngas"].amounts;
    let ratio = g.hydrogen / g.nitrogen;
    assert!((2.5..3.5).contains(&ratio), "H2:N2 {ratio}");
    let r = run(&mut lab, tube("syngas", "run"));
    let HighPressureEvaluation::Synthesis { converted, .. } = truth(&r) else {
        panic!("synthesis truth");
    };
    assert!(converted.methane_from_monoxide_mol > 0.0);
    assert!(converted.outlet.fraction(Gas::Ammonia) > 0.05);
    // The liquor gives the CO back when warmed.
    let r = run(
        &mut lab,
        Operation::CoalRegenerateLiquor {
            liquor: "coppered-liquor".into(),
            temperature_k: 343.15,
            gas_into: "recovered".into(),
            liquor_into: "lean-again".into(),
        },
    );
    assert!(
        lab.state().pressure_gases["recovered"]
            .amounts
            .carbon_monoxide
            > 0.0
    );
    let lean = CopperLiquor::from_lot(&lab.state().lots["lean-again"]).unwrap();
    assert!((lean.loading() - 0.099).abs() < 0.002);
    assert!(
        r.measurements
            .iter()
            .any(|m| m.instrument == high_pressure::STEAM_METER && m.value > 0.0)
    );
    let r = run(
        &mut lab,
        Operation::HpObserve {
            target: "lean-again".into(),
        },
    );
    assert!(serde_json::to_string(&r).unwrap().contains("boils_off"));
    // Save, reload and replay: the same record, byte for byte.
    let record = lab.record();
    assert!(
        record
            .manifest
            .models
            .iter()
            .any(|m| m == chemifacta_lab::coal_gas::MODEL_TAG)
    );
    let text = serde_json::to_string(&record).unwrap();
    let back = serde_json::from_str(&text).unwrap();
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(serde_json::to_string(&replayed.record()).unwrap(), text);
    let prefix = Lab::replay_prefix(&back, 3).unwrap();
    assert_eq!(prefix.record().steps.len(), 3);
}

#[test]
fn coal_gas_refusals_and_the_bench_it_needs() {
    let mut lab = coal_gas_lab(42).unwrap();
    assert_eq!(
        refused(&mut lab, generator(Generator::WaterGas, 2.0, "a")),
        "coke_charge"
    );
    let n = mixed(&mut lab);
    assert_eq!(
        refused(&mut lab, shift("mixed", n, 380.0, "a")),
        "temperature_range"
    );
    let mut dry_steam = shift("mixed", n, 550.0, "a");
    if let Operation::CoalShiftGas {
        steam_per_dry_gas, ..
    } = &mut dry_steam
    {
        *steam_per_dry_gas = 0.8;
    }
    assert_eq!(refused(&mut lab, dry_steam), "shift_overheats");
    // The wash needs 10-30 atm.
    let scrub = |atm: f64, water_kg: f64| Operation::CoalScrubGas {
        gas: "mixed".into(),
        gas_mol: 2.0,
        pressure_pa: atm * ATM_PA,
        water: WATER.into(),
        water_kg,
        water_temperature_k: 288.15,
        into: "a".into(),
        water_into: "b".into(),
    };
    assert_eq!(refused(&mut lab, scrub(50.0, 1.0)), "pressure_range");
    assert_eq!(refused(&mut lab, scrub(25.0, 1.0e4)), "short");
    // The copper wash needs pressure, and enough liquor.
    assert_eq!(
        refused(&mut lab, copper("mixed", 2.0, 1.0, "a")),
        "pressure_range"
    );
    // With its CO2 and water the unwashed gas is outside the equation of
    // state above 2 atm.
    assert_eq!(
        refused(&mut lab, compress("mixed", 4.0, 150.0, "a")),
        "composition_range"
    );
    let mut washed = scrub(25.0, 10.0);
    if let Operation::CoalScrubGas { gas_mol, into, .. } = &mut washed {
        *gas_mol = 5.0;
        *into = "washed".into();
    }
    run(&mut lab, washed);
    run(&mut lab, compress("washed", 3.0, 150.0, "rich"));
    // Unshifted gas carries far too much CO for a little liquor.
    assert_eq!(
        refused(&mut lab, copper("rich", 2.0, 0.01, "a")),
        "copper_liquor_short"
    );
    assert_eq!(refused(&mut lab, copper("rich", 2.0, 100.0, "a")), "short");
    // A refused step changes nothing: the three runs of `mixed`, the wash
    // and the compression.
    assert_eq!(lab.record().steps.len(), 5);
    // The high-pressure bench has no coal operations.
    let mut plain = high_pressure_lab(43).unwrap();
    assert!(
        plain
            .execute(generator(Generator::WaterGas, 0.1, "a"))
            .is_err()
    );
}

fn measurement<'a>(r: &'a StepResult, name: &str) -> &'a chemifacta_lab::Measurement {
    r.measurements
        .iter()
        .rfind(|m| m.instrument == name)
        .unwrap_or_else(|| panic!("no value {name}"))
}

/// A shifted gas washed twice: CO2 mostly gone, CO a few percent.
fn washed_gas(lab: &mut Lab) {
    let n = mixed(lab);
    run(lab, shift("mixed", n, 450.0, "shifted"));
    let n = lab.state().pressure_gases["shifted"].amounts.total();
    let water_kg = 76.0 * dry_mol(lab, "shifted") * 0.018_015;
    run(
        lab,
        Operation::CoalScrubGas {
            gas: "shifted".into(),
            gas_mol: n,
            pressure_pa: 25.0 * ATM_PA,
            water: WATER.into(),
            water_kg,
            water_temperature_k: 288.15,
            into: "washed".into(),
            water_into: "scrub-drain".into(),
        },
    );
}

fn trace(gas: &str, sample_m3: f64) -> Operation {
    Operation::CoalMeasureCarbonMonoxide {
        gas: gas.into(),
        sample_m3,
    }
}

#[test]
fn a_little_carbon_monoxide_by_iodine_pentoxide() {
    let mut lab = coal_gas_lab(44).unwrap();
    washed_gas(&mut lab);
    let truth_of = |lab: &Lab, id: &str| {
        let g = lab.state().pressure_gases[id].amounts;
        g.carbon_monoxide / (g.total() - g.water)
    };
    // A sample whose CO would turn all the baryta to carbonate says nothing.
    assert_eq!(refused(&mut lab, trace("washed", 2.0e-3)), "sample_measure");
    // The washed gas, a few percent CO, in 200 mL.
    let truth = truth_of(&lab, "washed");
    assert!((0.02..0.06).contains(&truth), "{truth}");
    let r = run(&mut lab, trace("washed", 2.0e-4));
    let m = measurement(&r, TRACE_CARBON_MONOXIDE_FRACTION);
    assert!(
        (m.value - truth).abs() <= m.maximum_error,
        "{} {truth}",
        m.value
    );
    // On 200 mL the gas meter's 5 mL is 2.5 % of the value.
    assert!(m.maximum_error < 0.0015, "{}", m.maximum_error);
    // The copper liquor's residue, under the 0.02 % the synthesis takes: the
    // baryta's back titration sees it, the Hempel burette cannot.
    let n = lab.state().pressure_gases["washed"].amounts.total();
    run(&mut lab, compress("washed", n, 150.0, "pressed"));
    let n = lab.state().pressure_gases["pressed"].amounts.total();
    run(&mut lab, copper("pressed", n, 3.5, "coppered"));
    let truth = truth_of(&lab, "coppered");
    assert!(truth < 2.0e-4, "{truth}");
    let r = run(&mut lab, trace("coppered", 1.0e-3));
    let m = measurement(&r, TRACE_CARBON_MONOXIDE_FRACTION).clone();
    assert!(
        (m.value - truth).abs() <= m.maximum_error,
        "{} {truth}",
        m.value
    );
    // Greenwood: about 0.01 %.
    assert!(
        (1.0e-4..1.5e-4).contains(&m.maximum_error),
        "{}",
        m.maximum_error
    );
    let readings: Vec<&str> = r.measurements.iter().map(|m| m.vessel.as_str()).collect();
    for place in [BARYTA, BACK_ACID, high_pressure::SAMPLE_METER] {
        assert!(readings.contains(&place), "{place}: {readings:?}");
    }
    let r = run(
        &mut lab,
        Operation::CoalAnalyseGas {
            gas: "coppered".into(),
        },
    );
    let hempel = measurement(&r, CARBON_MONOXIDE_FRACTION);
    // Greenwood: the cuprous chloride's useful lower limit is about 0.25 %,
    // beside the burette's own 0.15 % here.
    assert!(
        (3.5e-3..4.5e-3).contains(&hempel.maximum_error),
        "{}",
        hempel.maximum_error
    );
    assert!(hempel.value.abs() <= hempel.maximum_error);
    // The blanks read nothing within their own errors.
    for of in [
        trace("coppered", 1.0e-3),
        Operation::CoalAnalyseGas {
            gas: "coppered".into(),
        },
    ] {
        let name = match of {
            Operation::CoalAnalyseGas { .. } => CARBON_MONOXIDE_FRACTION,
            _ => TRACE_CARBON_MONOXIDE_FRACTION,
        };
        let r = run(&mut lab, Operation::Blank { of: Box::new(of) });
        let blank = measurement(&r, name);
        assert!(blank.value.abs() <= blank.maximum_error, "{name} {blank:?}");
    }
    // Hidden amounts stay hidden.
    let shown = serde_json::to_string(&r.player_view()).unwrap();
    assert!(!shown.contains("drained"), "{shown}");
    // The record replays byte for byte.
    let text = serde_json::to_string(&lab.record()).unwrap();
    let replayed = Lab::replay(&serde_json::from_str(&text).unwrap()).unwrap();
    assert_eq!(serde_json::to_string(&replayed.record()).unwrap(), text);
}
