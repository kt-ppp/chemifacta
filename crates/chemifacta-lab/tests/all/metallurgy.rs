use chemifacta_core::metallurgy::{retort::RetortSettings, thermo::Species};
use chemifacta_lab::{
    Lab, Operation, Unit, Warning,
    metallurgy::{
        self as met, FurnaceAtmosphere, FurnaceHeating, FurnaceSettings, MetallurgyEvaluation,
        operation_seconds,
    },
};

fn run(lab: &mut Lab, op: Operation) -> chemifacta_lab::StepResult {
    let before = lab.state().elapsed_s;
    let expected = operation_seconds(&op);
    let r = lab.execute(op).unwrap();
    if let Some(s) = expected {
        assert!((lab.state().elapsed_s - before - s).abs() < 1e-9);
    }
    r
}

fn evaluation(r: &chemifacta_lab::StepResult) -> &MetallurgyEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Metallurgy(e) => Some(&**e),
            _ => None,
        })
        .unwrap()
}

#[test]
fn gravimetric_iron_assay_recovers_the_ore_iron() {
    let mut lab = met::metallurgy_lab(7).unwrap();
    let sample_kg = 0.0005;
    let r = run(
        &mut lab,
        Operation::SampleLot {
            from: met::ORE.into(),
            to: met::ASSAY_SAMPLE.into(),
            mass_kg: sample_kg,
        },
    );
    let weighed = r.measurements[0].value;
    let mut last = None;
    for op in met::assay_steps(1e-5, 6e-6) {
        last = Some(run(&mut lab, op));
    }
    let reading = last.unwrap().measurements[0].clone();
    assert_eq!(reading.unit, Unit::Kilogram);
    // 0.5 g of 40 % hematite ore -> 0.2 g Fe2O3 (reading includes tare noise).
    let tare = chemifacta_lab::VesselSpec::beaker(3e-5).tare_kg;
    let residue = reading.value;
    assert!((residue - 0.0002).abs() < 5e-7, "{residue} tare {tare}");
    let r = run(
        &mut lab,
        Operation::CalculateIronFraction {
            balance: met::BALANCE.into(),
            residue_kg: residue,
            sample_kg: weighed,
        },
    );
    let fe = &r.measurements[0];
    let truth = 0.4 * 2.0 * 55.845 / 159.687;
    assert!(
        (fe.value - truth).abs() <= fe.maximum_error + 1e-4,
        "{} {}",
        fe.value,
        truth
    );
    assert!(fe.standard_uncertainty > 0.0);
    // The quartz stayed on the first paper.
    let paper = &lab.state().vessels[met::RESIDUE_PAPER];
    assert!(paper.inventory.iter().any(|a| a.formula == "O2Si"));
    // Replay reproduces every step bit for bit.
    let replayed = Lab::replay(&lab.record()).unwrap();
    assert_eq!(replayed.state(), lab.state());
}

#[test]
fn too_little_ammonia_loses_iron() {
    let mut lab = met::metallurgy_lab(1).unwrap();
    run(
        &mut lab,
        Operation::SampleLot {
            from: met::ORE.into(),
            to: met::ASSAY_SAMPLE.into(),
            mass_kg: 0.0005,
        },
    );
    let steps = met::assay_steps(1e-5, 2e-6);
    for op in steps.into_iter().take(3) {
        run(&mut lab, op);
    }
    let filtrate = &lab.state().vessels[met::FILTRATE];
    let solid: f64 = filtrate
        .inventory
        .iter()
        .filter(|a| a.phase == chemifacta_lab::Phase::Solid)
        .map(|a| a.mol)
        .sum();
    assert!(solid < 0.0025 * 0.5, "{solid}");
    assert!(filtrate.equilibrium_ph.unwrap() < 3.0);
}

#[test]
fn crucible_furnace_reduces_ore_in_charcoal_and_reports_heat_and_time() {
    let mut lab = met::metallurgy_lab(3).unwrap();
    run(
        &mut lab,
        Operation::SampleLot {
            from: met::ORE.into(),
            to: met::CHARGE.into(),
            mass_kg: 0.002,
        },
    );
    run(
        &mut lab,
        Operation::SampleLot {
            from: met::CHARCOAL.into(),
            to: met::PACK.into(),
            mass_kg: 0.01,
        },
    );
    let settings = FurnaceSettings {
        heating: FurnaceHeating::Temperature { kelvin: 1300.0 },
        atmosphere: FurnaceAtmosphere::Charcoal,
        hold_s: 3600.0,
    };
    let r = met::fire(&mut lab, settings).unwrap();
    let MetallurgyEvaluation::Furnace {
        result, duration_s, ..
    } = evaluation(&r)
    else {
        panic!()
    };
    assert!(result.equilibrium_bound);
    assert!(result.external_heat_j > 0.0);
    assert_eq!(
        *duration_s,
        operation_seconds(&met_fire_op(settings)).unwrap()
    );
    let product = &lab.state().lots[met::PRODUCT];
    assert!(product.phase_mol(Species::Iron) > 0.0);
    assert_eq!(product.phase_mol(Species::Hematite), 0.0);
    // Player view never shows the model truth.
    let view = r.player_view();
    assert!(view.measurements.is_empty());
    assert!(!format!("{view:?}").contains("Iron"));
    let replayed = Lab::replay(&lab.record()).unwrap();
    assert_eq!(replayed.state(), lab.state());
}

fn met_fire_op(settings: FurnaceSettings) -> Operation {
    Operation::FireCrucible {
        charge: met::CHARGE.into(),
        pack: Some(met::PACK.into()),
        product: met::PRODUCT.into(),
        pack_residue: Some(met::PACK_RESIDUE.into()),
        settings,
        flux: None,
    }
}

#[test]
fn retort_catches_coke_tar_liquor_and_gas() {
    let mut lab = met::metallurgy_lab(5).unwrap();
    run(
        &mut lab,
        Operation::SampleLot {
            from: met::COAL.into(),
            to: met::RETORT_CHARGE.into(),
            mass_kg: 0.001,
        },
    );
    let settings = RetortSettings {
        heating_rate_k_per_min: (1323.15 - 298.15) / 60.0,
        final_temperature_k: 1323.15,
        hold_minutes: 0.0,
        pressure_pa: 3000.0,
    };
    let before = lab.state().elapsed_s;
    met::carbonize(&mut lab, settings).unwrap();
    assert!((lab.state().elapsed_s - before - (3600.0 + met::COOLING_S)).abs() < 1e-6);
    for id in [met::COKE, met::TAR, met::LIQUOR, met::GAS] {
        assert!(lab.state().lots.contains_key(id), "{id}");
    }
    // A program outside the table is refused and nothing changes.
    let mut lab = met::metallurgy_lab(5).unwrap();
    run(
        &mut lab,
        Operation::SampleLot {
            from: met::COAL.into(),
            to: met::RETORT_CHARGE.into(),
            mass_kg: 0.001,
        },
    );
    let state = lab.state().clone();
    let hot = RetortSettings {
        final_temperature_k: 900.0,
        ..settings
    };
    assert!(met::carbonize(&mut lab, hot).is_err());
    assert_eq!(lab.state(), &state);
}

/// MET1b-2: a coal lot received from outside (a survey's 1 kg land sample)
/// is sampled and assayed at 500 C in the same retort; the record replays.
#[test]
fn received_coal_is_assayed_at_500_c() {
    use chemifacta_core::{
        element::ElementTable,
        metallurgy::{lot::Lot, retort::table},
    };
    let e = ElementTable::builtin().unwrap();
    let a = table().unwrap()[0].analysis("usbm-tp140");
    let mut lab = met::metallurgy_lab(7).unwrap();
    let r = run(
        &mut lab,
        Operation::ReceiveLot {
            to: "met-field-sample".into(),
            lot: Lot::coal(&a, 1.0, &e).unwrap(),
        },
    );
    assert!(matches!(
        evaluation(&r),
        MetallurgyEvaluation::Received { mass_kg, .. } if (mass_kg - 1.0).abs() < 1e-9
    ));
    // The container must be empty.
    assert!(
        lab.execute(Operation::ReceiveLot {
            to: "met-field-sample".into(),
            lot: Lot::coal(&a, 1.0, &e).unwrap(),
        })
        .is_err()
    );
    run(
        &mut lab,
        Operation::SampleLot {
            from: "met-field-sample".into(),
            to: met::RETORT_CHARGE.into(),
            mass_kg: 0.05,
        },
    );
    let assay = RetortSettings {
        heating_rate_k_per_min: (773.15 - 298.15) / 50.0,
        final_temperature_k: 773.15,
        hold_minutes: 120.0,
        pressure_pa: 101_325.0,
    };
    met::carbonize(&mut lab, assay).unwrap();
    for id in [met::COKE, met::TAR, met::LIQUOR, met::GAS] {
        assert!(lab.state().lots.contains_key(id), "{id}");
    }
    let replayed = Lab::replay(&lab.record()).unwrap();
    assert_eq!(replayed.state(), lab.state());
}
