//! PROC1 (docs/process/PROC1.md): sourced efficiencies, the empirical
//! mixing-coal excess and the engine house of the soda processes.
use chemifacta_core::{ammonia_recovery::RecoveryConditions, species::Phase};
use chemifacta_process::{
    ProcessModel, SteadyState, Unit,
    soda::{FuelData, FuelModel, SodaRoute, SodaSettings},
};

/// Energy units of the historical fuels, MJ/kg (data/process/fuel.toml).
const COAL: f64 = 25.8;
const COKE: f64 = 28.2;
/// Hundredweight per long ton.
const CWT_PER_TON: f64 = 20.0;

fn model() -> ProcessModel {
    ProcessModel::soda().unwrap()
}
fn carbon_mj_per_kg(m: &ProcessModel) -> f64 {
    // 393,509 J/mol C; molar masses are kg/mol.
    0.393_509 / m.molar_mass("C").unwrap()
}
/// Heat delivered by a fired unit, W: its fuel heat minus the rejected part
/// (the quantity the capacity model limits; independent of the efficiency).
fn delivered(state: &SteadyState, id: &str) -> f64 {
    let u = &state.units[id];
    u.combustion.as_ref().unwrap().lower_heating_power.0 - u.rejected_heat.0
}
fn fuel_heat(state: &SteadyState, id: &str) -> f64 {
    state.units[id]
        .combustion
        .as_ref()
        .unwrap()
        .lower_heating_power
        .0
}

#[test]
fn back_calculated_efficiencies_follow_from_the_sources_and_model_duties() {
    let m = model();
    let fuel = FuelData::builtin().unwrap();
    let (_, s, k) = SodaSettings::default()
        .solve(&m, SodaRoute::Leblanc)
        .unwrap();
    // Na2SO4 made per second: one per H2SO4 fed (complete salt-cake stages).
    let sulfate_kg_s = k.raw_materials_kg_per_t["H2SO4"] * k.product_kg_s
        / 1000.0
        / m.molar_mass("H2SO4").unwrap()
        * m.molar_mass("Na2SO4").unwrap();
    let per_t_sulfate = |w: f64| w / sulfate_kg_s / 1e6; // GJ per t Na2SO4
    // Salt cake: Lunge II p.126, 15.1 lb coal + 23 lb coke per 100 lb sulphate.
    let eta = fuel_heat(&s, "salt-cake-furnace") * fuel.leblanc.salt_cake_furnace_efficiency;
    let derived = per_t_sulfate(eta) / ((151.0 * COAL + 230.0 * COKE) / 1000.0);
    assert!(
        (derived - fuel.leblanc.salt_cake_furnace_efficiency).abs() < 1e-4,
        "{derived}"
    );
    // Black ash + boiling down: 13 cwt firing coal per ton sulphate (II p.402)
    // plus the burning part of Kolb's mixing carbon (II p.376), less the
    // carbon kept in black ash (Davis, II p.452) at 150 black ash per 100
    // sulphate (Schaffner, II p.579).
    let duty = (fuel_heat(&s, "black-ash-furnace") + fuel_heat(&s, "evaporator"))
        * fuel.leblanc.black_ash_and_boil_down_efficiency;
    let stoichiometric = 2.0 * m.molar_mass("C").unwrap() / m.molar_mass("Na2SO4").unwrap();
    let burnt = fuel.leblanc.mixing_carbon_kg_per_kg_sodium_sulfate
        - stoichiometric
        - fuel.leblanc.black_ash_retained_carbon_mass_fraction * 1.5;
    let historical = 13.0 / CWT_PER_TON * COAL + burnt * carbon_mj_per_kg(&m);
    let derived = per_t_sulfate(duty) / historical;
    assert!(
        (derived - fuel.leblanc.black_ash_and_boil_down_efficiency).abs() < 1e-4,
        "{derived}"
    );
    // Lime kiln: Solvay 1874 (III p.34), 250 kg coke for 2,155 kg limestone.
    let (_, s, k) = SodaSettings {
        ammonia_recovery_conditions: Some(RecoveryConditions::default()),
        ..SodaSettings::default()
    }
    .solve(&m, SodaRoute::Solvay)
    .unwrap();
    let limestone_kg_s = k.raw_materials_kg_per_t["CaCO3"] * k.product_kg_s / 1000.0;
    let duty = fuel_heat(&s, "lime-kiln") * fuel.ammonia.lime_kiln_efficiency;
    let derived = duty / limestone_kg_s / 1e6 / (250.0 / 2155.0 * COKE);
    assert!(
        (derived - fuel.ammonia.lime_kiln_efficiency).abs() < 1e-4,
        "{derived}"
    );
    // Boiler: 10 lb from and at 212 F per lb (Clark p.815) / theoretical 15.
    assert!((fuel.ammonia.boiler_efficiency - 10.0 / 15.0).abs() < 1e-4);
}

#[test]
fn excess_mixing_carbon_burns_and_black_ash_keeps_the_measured_carbon() {
    let m = model();
    let fuel = FuelData::builtin().unwrap();
    let (g, s, k) = SodaSettings::default()
        .solve(&m, SodaRoute::Leblanc)
        .unwrap();
    assert!(s.balance.closes(1e-8, 1e-8));
    // The whole mixing carbon is bought as mixing coal (Kolb, 0.44 kg/kg).
    let sulfate = k.raw_materials_kg_per_t["H2SO4"] / m.molar_mass("H2SO4").unwrap()
        * m.molar_mass("Na2SO4").unwrap();
    let mixing = k.raw_materials_kg_per_t["reducing-carbon"];
    assert!((mixing / sulfate - fuel.leblanc.mixing_carbon_kg_per_kg_sodium_sulfate).abs() < 1e-9);
    // Hot black ash keeps the measured carbon fraction of its solids.
    let ash = &s.streams["black-ash-hot"];
    let carbon = m.species("C", Phase::Solid).unwrap();
    let (mut solids, mut c) = (0.0, 0.0);
    for (sp, n) in ash.rates.amounts() {
        if sp.phase() == Phase::Solid {
            let kg = n.0 * sp.formula().molar_mass(&m.elements).unwrap().0;
            solids += kg;
            if *sp == carbon {
                c += kg;
            }
        }
    }
    assert!((c / solids - fuel.leblanc.black_ash_retained_carbon_mass_fraction).abs() < 1e-9);
    // Burnt charge carbon is fuel (CO2 in flue and O2 from air) but not bought.
    let burn = s.units["black-ash-furnace"].combustion.as_ref().unwrap();
    let bought = burn.reactants.rates.amount(&carbon).0;
    let o2 = burn
        .reactants
        .rates
        .amount(&m.species("O2", Phase::Gas).unwrap())
        .0;
    assert!(o2 > bought * 1.5, "charge carbon burns with air");
    assert!(g.nodes.iter().any(|n| n.id == "black-ash-furnace"));
}

#[test]
fn engine_house_work_is_physical_and_exhaust_steam_heats_the_still() {
    let m = model();
    let fuel = FuelData::builtin().unwrap();
    let improved = SodaSettings {
        ammonia_recovery_conditions: Some(RecoveryConditions::improved()),
        ..SodaSettings::default()
    };
    let (g, s, _) = improved.solve(&m, SodaRoute::Solvay).unwrap();
    assert!(s.balance.closes(1e-8, 1e-8));
    let node = g.nodes.iter().find(|n| n.id == "ammonia-stripper").unwrap();
    let Unit::Chemical(unit) = &node.unit else {
        panic!("chemical unit")
    };
    let ins: Vec<_> = node.inputs.iter().map(|id| s.streams[id].clone()).collect();
    let work = unit.indicated_work_w(&m, &ins).unwrap();
    assert!(work > 0.0);
    // Pass-through gases leave unchanged.
    for (i, o) in [
        ("lime-co2-cooled", "lime-co2-compressed"),
        ("calciner-co2", "calciner-co2-compressed"),
    ] {
        assert_eq!(s.streams[i], s.streams[o]);
    }
    // Without machines the boiler only heats the still; with them, the
    // exhaust covers part of the still and only the work is extra.
    let mut idle = fuel.clone();
    idle.ammonia.compression_pressure_ratio = 1.0;
    idle.ammonia.tower_liquor_head_m = 0.0;
    let (_, s0, _) = improved.solve_with(&m, SodaRoute::Solvay, &idle).unwrap();
    let eta = fuel.ammonia.boiler_efficiency;
    let with = fuel_heat(&s, "ammonia-stripper");
    let without = fuel_heat(&s0, "ammonia-stripper");
    let still = without * eta; // the still's own heat, no machines
    // Engine steam heat: boiler water 298.15 K liquid -> 373.15 K vapour.
    let db = m.thermochemistry.as_ref().unwrap();
    let h = |f: &str, p: Phase, t: f64| {
        db.state(
            &m.species(f, p).unwrap(),
            chemifacta_core::units::Temperature(t),
        )
        .unwrap()
        .h_j_per_mol
    };
    let steam_h = h("H2O", Phase::Gas, 373.15) - h("H2O", Phase::Liquid, 298.15);
    let steam_heat =
        |w: f64| w * fuel.steam_kg_per_indicated_j() / m.molar_mass("H2O").unwrap() * steam_h;
    // Improved conditions: the still needs more heat than the exhaust brings,
    // so the extra fuel is the work alone.
    assert!(steam_heat(work) < still + work);
    assert!((with - without - work / eta).abs() <= 1e-9 * with);
    // Little stripping steam (R1 default): the engines dominate the boiler.
    let r1 = SodaSettings {
        ammonia_recovery_conditions: Some(RecoveryConditions::default()),
        ..SodaSettings::default()
    };
    let (g1, s1, _) = r1.solve(&m, SodaRoute::Solvay).unwrap();
    let (_, s1_idle, _) = r1.solve_with(&m, SodaRoute::Solvay, &idle).unwrap();
    let n1 = g1
        .nodes
        .iter()
        .find(|n| n.id == "ammonia-stripper")
        .unwrap();
    let Unit::Chemical(u1) = &n1.unit else {
        panic!("chemical unit")
    };
    let ins1: Vec<_> = n1.inputs.iter().map(|id| s1.streams[id].clone()).collect();
    let w1 = u1.indicated_work_w(&m, &ins1).unwrap();
    let still1 = fuel_heat(&s1_idle, "ammonia-stripper") * eta;
    assert!(steam_heat(w1) > still1 + w1);
    let f1 = fuel_heat(&s1, "ammonia-stripper");
    assert!((f1 - steam_heat(w1) / eta).abs() <= 1e-9 * f1);
    // The delivered still heat (the capacity quantity) does not change.
    let (x, y) = (
        delivered(&s, "ammonia-stripper"),
        delivered(&s0, "ammonia-stripper"),
    );
    assert!((x - y).abs() <= 1e-9 * x.abs());
}

#[test]
fn efficiencies_change_fuel_but_not_the_delivered_heat_used_for_capacity() {
    let m = model();
    let base = FuelData::builtin().unwrap();
    let mut other = base.clone();
    other.leblanc.salt_cake_furnace_efficiency = 0.3;
    other.leblanc.black_ash_and_boil_down_efficiency = 0.6;
    other.ammonia.lime_kiln_efficiency = 0.5;
    other.ammonia.boiler_efficiency = 0.8;
    other.ammonia.bicarbonate_kiln_efficiency = 0.9;
    for (route, settings) in [
        (SodaRoute::Leblanc, SodaSettings::default()),
        (
            SodaRoute::Solvay,
            SodaSettings {
                ammonia_recovery_conditions: Some(RecoveryConditions::improved()),
                ..SodaSettings::default()
            },
        ),
        (SodaRoute::Solvay, SodaSettings::default()),
    ] {
        let (_, a, ka) = settings.solve_with(&m, route, &base).unwrap();
        let (_, b, kb) = settings.solve_with(&m, route, &other).unwrap();
        assert!(a.balance.closes(1e-8, 1e-8) && b.balance.closes(1e-8, 1e-8));
        assert!(ka.fuel_energy_gj_per_t != kb.fuel_energy_gj_per_t);
        assert_eq!(ka.product_kg_s.to_bits(), kb.product_kg_s.to_bits());
        for (id, u) in &a.units {
            if u.combustion.is_some() {
                let (x, y) = (delivered(&a, id), delivered(&b, id));
                assert!((x - y).abs() <= 1e-9 * x.abs().max(1.0), "{id}: {x} {y}");
            }
        }
    }
}

#[test]
fn same_formula_at_laboratory_pilot_and_works_flows() {
    let m = model();
    for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
        let per_t = |scale: f64| {
            let (_, _, k) = SodaSettings {
                flow_scale: scale,
                ammonia_recovery_conditions: (route == SodaRoute::Solvay)
                    .then(RecoveryConditions::improved),
                ..SodaSettings::default()
            }
            .solve(&m, route)
            .unwrap();
            (
                k.raw_materials_kg_per_t["fuel-carbon"],
                k.raw_materials_kg_per_t["reducing-carbon"],
                k.fuel_energy_gj_per_t,
            )
        };
        let reference = per_t(1.0);
        for scale in [0.001, 100.0] {
            let other = per_t(scale);
            for (a, b) in [
                (reference.0, other.0),
                (reference.1, other.1),
                (reference.2, other.2),
            ] {
                assert!((a - b).abs() <= 1e-6 * a.abs().max(1.0), "{scale}: {a} {b}");
            }
        }
    }
}

#[test]
fn invalid_fuel_data_is_rejected() {
    let m = model();
    let base = FuelData::builtin().unwrap();
    for change in [
        |f: &mut FuelData| f.leblanc.salt_cake_furnace_efficiency = 0.0,
        |f: &mut FuelData| f.leblanc.black_ash_retained_carbon_mass_fraction = 1.0,
        |f: &mut FuelData| f.ammonia.boiler_efficiency = 1.5,
        |f: &mut FuelData| f.ammonia.compression_pressure_ratio = 0.5,
        |f: &mut FuelData| f.ammonia.kiln_gas_co2_mole_fraction = 0.0,
        |f: &mut FuelData| f.engine.steam_lb_per_indicated_horsepower_hour = f64::NAN,
    ] {
        let mut bad = base.clone();
        change(&mut bad);
        assert!(bad.validate().is_err());
        assert!(
            SodaSettings::default()
                .flowsheet_with(&m, SodaRoute::Solvay, &bad)
                .is_err()
        );
    }
}

#[test]
fn new_trains_use_proc1_and_old_saves_keep_the_pre_proc1_compatibility_mode() {
    let m = model();
    assert_eq!(SodaSettings::default().fuel_model(), FuelModel::Proc1);
    let old = SodaSettings {
        leblanc_furnace_efficiency: 0.45,
        solvay_furnace_efficiency: 0.65,
        ..SodaSettings::default()
    };
    assert_eq!(
        old.fuel_model(),
        FuelModel::PreProc1 {
            leblanc: 0.45,
            solvay: 0.65
        }
    );
    // Published M12b table (docs/process/M12b.md), three decimals.
    let (g, _, k) = old.solve(&m, SodaRoute::Leblanc).unwrap();
    assert!((k.raw_materials_kg_per_t["fuel-carbon"] - 992.239).abs() < 5e-4);
    assert!((k.raw_materials_kg_per_t["reducing-carbon"] - 268.171).abs() < 5e-4);
    assert!(g.nodes.iter().all(|n| !matches!(
        n.unit,
        Unit::Chemical(chemifacta_process::chemical_unit::ChemicalUnit::EngineHouse { .. })
    )));
    let (g, _, _) = old.solve(&m, SodaRoute::Solvay).unwrap();
    let stripper = g.nodes.iter().find(|n| n.id == "ammonia-stripper").unwrap();
    assert_eq!(stripper.inputs, ["basified-liquor"]);
    // Same node count (construction cost) in both modes.
    for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
        assert_eq!(
            old.flowsheet(&m, route).unwrap().nodes.len(),
            SodaSettings::default()
                .flowsheet(&m, route)
                .unwrap()
                .nodes
                .len()
        );
    }
    // Mixed modes are invalid.
    let mixed = SodaSettings {
        leblanc_furnace_efficiency: 0.45,
        ..SodaSettings::default()
    };
    assert!(mixed.solve(&m, SodaRoute::Leblanc).is_err());
}
