use chemifacta_core::{
    brine::{self, ActivityModel, BrineInput, BrineOptions, GasBoundary},
    brine_data::BrineDatabase,
    brine_thermal::{AdiabaticError, adiabatic_equilibrate},
    element::ElementTable,
    pitzer::PitzerDatabase,
    species::{Phase, Species},
    thermo::ThermoDatabase,
    units::{AmountOfSubstance, Energy, Mass, Pressure, Temperature, Volume},
};

fn setup() -> (ElementTable, BrineDatabase, PitzerDatabase) {
    (
        ElementTable::builtin().unwrap(),
        BrineDatabase::builtin().unwrap(),
        PitzerDatabase::builtin().unwrap(),
    )
}
fn add(input: &mut BrineInput, e: &ElementTable, formula: &str, phase: Phase, n: f64) {
    input
        .inventory
        .set_amount(
            Species::parse(formula, phase, e).unwrap(),
            AmountOfSubstance(n),
        )
        .unwrap();
}
fn salt(e: &ElementTable, cation: &str, amount: f64) -> BrineInput {
    let mut input = BrineInput::water(Mass(1.0), e).unwrap();
    add(&mut input, e, cation, Phase::Aqueous, amount);
    add(&mut input, e, "Cl-", Phase::Aqueous, amount);
    input
}
fn conserved(input: &BrineInput, result: &brine::BrineResult, e: &ElementTable) {
    let before = input.inventory.element_amounts().unwrap();
    let after = result.inventory.element_amounts().unwrap();
    for key in before.keys().chain(after.keys()) {
        let mut expected = before.get(key).map_or(0.0, |n| n.0);
        for (f, n) in &result.reservoir_exchange_mol {
            expected += Species::parse(f, Phase::Gas, e)
                .unwrap()
                .formula()
                .composition()
                .get(key)
                .copied()
                .map_or(0.0, f64::from)
                * n;
        }
        let got = after.get(key).map_or(0.0, |n| n.0);
        assert!(
            (got - expected).abs() < 2e-9 + 2e-9 * expected.abs(),
            "{key}: {got} != {expected}"
        );
    }
    assert!(result.inventory.total_charge().unwrap().0.abs() < 2e-6);
    let mass_in = input.inventory.total_mass(e).unwrap().0;
    let mut expected = mass_in;
    for (f, n) in &result.reservoir_exchange_mol {
        expected += Species::parse(f, Phase::Gas, e)
            .unwrap()
            .formula()
            .molar_mass(e)
            .unwrap()
            .0
            * n;
    }
    assert!((result.inventory.total_mass(e).unwrap().0 - expected).abs() < 2e-9);
}

#[test]
fn halite_saturation_is_six_molal_and_volume_is_unknown() {
    let (e, db, p) = setup();
    let mut input = BrineInput::water(Mass(1.0), &e).unwrap();
    add(&mut input, &e, "NaCl", Phase::Solid, 8.0);
    let result = brine::equilibrate(&input, &db, &p, &e, &BrineOptions::default()).unwrap();
    eprintln!(
        "halite m={} aw={} pH={}",
        result.molalities["Na+"], result.water_activity, result.ph
    );
    // USGS pitzer.dat Halite + Pitzer parameters; customary 25 C NaCl
    // solubility ~6.1 mol/kg, tolerance 0.15 mol/kg (2.5%).
    assert!((result.molalities["Na+"] - 6.1).abs() < 0.15);
    // Independent official PHREEQC 3.9.0 run, same pinned pitzer.dat;
    // data/brine-reference.{pqi,tsv,out}: tolerance 0.002 mol/kg.
    assert!((result.molalities["Na+"] - 6.129227564788).abs() < 0.002);
    assert!(result.saturation_indices["halite"].abs() < 1e-8);
    assert!(
        result
            .inventory
            .amount(&Species::parse("NaCl", Phase::Solid, &e).unwrap())
            .0
            > 1.7
    );
    assert!(result.solution_volume.is_none());
    assert!((result.water_activity - 0.75).abs() < 0.03);
    conserved(&input, &result, &e);
}

#[test]
fn kcl_solubility_increases_with_temperature() {
    let (e, db, p) = setup();
    let mut input = BrineInput::water(Mass(1.0), &e).unwrap();
    add(&mut input, &e, "KCl", Phase::Solid, 9.0);
    let mut values = Vec::new();
    // Pinned pitzer.dat Sylvite analytical law; customary solubilities at
    // 25 and 75 C roughly 4.8 and 6.7 mol/kg, comparison tolerance 0.5 mol/kg.
    for t in [298.15, 348.15] {
        input.temperature = Temperature(t);
        let result = brine::equilibrate(&input, &db, &p, &e, &BrineOptions::default()).unwrap();
        eprintln!("KCl T={t} m={}", result.molalities["K+"]);
        values.push(result.molalities["K+"]);
        conserved(&input, &result, &e);
    }
    assert!((values[0] - 4.8).abs() < 0.5);
    assert!((values[1] - 6.7).abs() < 0.5);
    assert!(values[1] > values[0] * 1.25);
}

#[test]
fn seawater_like_evaporation_precipitates_sulfate_before_halite() {
    let (e, db, p) = setup();
    let mut initial = BrineInput::water(Mass(1.0), &e).unwrap();
    // Synthetic electroneutral seawater-like Na K Mg Ca Cl SO4 subsystem,
    // mol/kg; deliberately excludes carbonate/biology and any kinetic claims.
    for (f, n) in [
        ("Na+", 0.485),
        ("K+", 0.0106),
        ("Mg^2+", 0.055),
        ("Ca^2+", 0.0108),
        ("SO4^2-", 0.0293),
        ("Cl-", 0.5686),
    ] {
        add(&mut initial, &e, f, Phase::Aqueous, n);
    }
    let mut first_sulfate = None;
    let mut first_halite = None;
    for (step, remaining) in [1.0, 0.8, 0.5, 0.3, 0.2, 0.15, 0.12, 0.10, 0.09, 0.08]
        .into_iter()
        .enumerate()
    {
        let evaporated = brine::evaporate_water(&initial, Mass(1.0 - remaining), &e).unwrap();
        let result =
            brine::equilibrate(&evaporated.remaining, &db, &p, &e, &BrineOptions::default())
                .unwrap();
        conserved(&evaporated.remaining, &result, &e);
        let gypsum = result
            .inventory
            .amount(&Species::parse("CaSO4·2H2O", Phase::Solid, &e).unwrap())
            .0;
        let anhydrite = result
            .inventory
            .amount(&Species::parse("CaSO4", Phase::Solid, &e).unwrap())
            .0;
        let halite = result
            .inventory
            .amount(&Species::parse("NaCl", Phase::Solid, &e).unwrap())
            .0;
        eprintln!("water={remaining} gypsum={gypsum} anhydrite={anhydrite} halite={halite}");
        if gypsum + anhydrite > 1e-7 {
            first_sulfate.get_or_insert(step);
        }
        if halite > 1e-7 {
            first_halite.get_or_insert(step);
        }
        // Removed solvent + closed residual remains equal to original mass.
        assert!(
            (result.inventory.total_mass(&e).unwrap().0
                + evaporated.removed_water.total_mass(&e).unwrap().0
                - initial.inventory.total_mass(&e).unwrap().0)
                .abs()
                < 1e-9
        );
    }
    assert!(first_sulfate.unwrap() < first_halite.unwrap());
}

#[test]
fn carbon_dioxide_open_reservoir_matches_henry_and_acid_equilibrium() {
    let (e, db, p) = setup();
    let mut input = BrineInput::water(Mass(1.0), &e).unwrap();
    input.gas = GasBoundary::Open {
        co2: Some(Pressure(101325.0 * 10_f64.powf(-3.5))),
        nh3: None,
    };
    let result = brine::equilibrate(&input, &db, &p, &e, &BrineOptions::default()).unwrap();
    // USGS pitzer.dat Henry + carbonic acid analytical expressions, logP=-3.5.
    // Independent dilute analytic limit pH=5.65 +/-0.03, DIC~1.3e-5 +/-8%.
    let dic = result.molalities["CO2"] + result.molalities["HCO3-"] + result.molalities["CO3^2-"];
    eprintln!("CO2 pH={} DIC={dic}", result.ph);
    assert!((result.ph - 5.65).abs() < 0.03);
    assert!((dic - 1.3e-5).abs() < 1.04e-6);
    // Actual PHREEQC 3.9.0 oracle, pinned pitzer.dat, archived in
    // data/brine-reference.{pqi,tsv,out}. pH tolerance 2e-6;
    // DIC tolerance 5e-11 mol/kg (~0.0004%). No exact-identity claim.
    assert!((result.ph - 5.652904635724).abs() < 2e-6);
    assert!((dic - 1.305602988363e-5).abs() < 5e-11);
    let expected = 10_f64.powf(db.log10_k("henry_co2", input.temperature).unwrap() - 3.5);
    assert!((result.activities["CO2"] / expected - 1.0).abs() < 1e-10);
    assert!(result.reservoir_exchange_mol["CO2"] > 0.0);
    conserved(&input, &result, &e);
}

#[test]
fn finite_gas_and_ammonia_partition_conserve_atoms() {
    let (e, db, p) = setup();
    for (f, n) in [("CO2", 0.001), ("NH3", 0.001)] {
        let mut input = BrineInput::water(Mass(0.5), &e).unwrap();
        input.gas = GasBoundary::Closed {
            volume: Volume(0.001),
        };
        add(&mut input, &e, f, Phase::Gas, n);
        let result = brine::equilibrate(&input, &db, &p, &e, &BrineOptions::default()).unwrap();
        let gas_n = result
            .inventory
            .amount(&Species::parse(f, Phase::Gas, &e).unwrap())
            .0;
        assert!(gas_n > 0.0 && gas_n < n);
        let id = if f == "CO2" { "henry_co2" } else { "henry_nh3" };
        let expected = 10_f64.powf(db.log10_k(id, input.temperature).unwrap())
            * result.gas_partial_pressures[f].0
            / 101325.0;
        assert!((result.activities[f] / expected - 1.0).abs() < 1e-10);
        assert!(result.reservoir_exchange_mol.is_empty());
        conserved(&input, &result, &e);
    }
}

#[test]
fn hydrates_exchange_real_solvent_water() {
    let (e, db, p) = setup();
    let mut input = BrineInput::water(Mass(1.0), &e).unwrap();
    add(&mut input, &e, "Na2SO4·10H2O", Phase::Solid, 0.01);
    let options = BrineOptions {
        enabled_solids: vec!["mirabilite".into()],
        ..BrineOptions::default()
    };
    let result = brine::equilibrate(&input, &db, &p, &e, &options).unwrap();
    assert!(result.solvent_mass.0 > 1.0017); // ~0.1 mol water is released.
    assert!(
        (result
            .inventory
            .amount(&Species::parse("Na2SO4·10H2O", Phase::Solid, &e).unwrap())
            .0)
            .abs()
            < 1e-10
    );
    conserved(&input, &result, &e);
}

#[test]
fn repeated_multisalt_and_gas_results_are_bit_reproducible() {
    let (e, db, p) = setup();
    for i in 1..=16 {
        let mut input = salt(&e, "Na+", f64::from(i) * 0.45);
        input.gas = if i % 3 == 0 {
            add(&mut input, &e, "CO2", Phase::Gas, 0.002);
            add(&mut input, &e, "NH3", Phase::Aqueous, 0.003);
            GasBoundary::Closed {
                volume: Volume(0.001),
            }
        } else {
            GasBoundary::Open {
                co2: Some(Pressure(30.0)),
                nh3: None,
            }
        };
        if i % 4 == 0 {
            add(&mut input, &e, "Mg^2+", Phase::Aqueous, 0.001);
            let cl = Species::parse("Cl-", Phase::Aqueous, &e).unwrap();
            let n = input.inventory.amount(&cl).0;
            add(&mut input, &e, "Cl-", Phase::Aqueous, n + 0.002);
        }
        let first = brine::equilibrate(&input, &db, &p, &e, &BrineOptions::default()).unwrap();
        let second = brine::equilibrate(&input, &db, &p, &e, &BrineOptions::default()).unwrap();
        assert_eq!(first.ph.to_bits(), second.ph.to_bits());
        assert_eq!(
            first.water_activity.to_bits(),
            second.water_activity.to_bits()
        );
        for (s, n) in first.inventory.amounts() {
            assert_eq!(n.0.to_bits(), second.inventory.amount(s).0.to_bits());
        }
        for (k, m) in &first.molalities {
            assert_eq!(m.to_bits(), second.molalities[k].to_bits());
        }
        for (left, right) in [
            (&first.activities, &second.activities),
            (&first.log10_gammas, &second.log10_gammas),
            (&first.saturation_indices, &second.saturation_indices),
            (
                &first.reservoir_exchange_mol,
                &second.reservoir_exchange_mol,
            ),
        ] {
            for (k, v) in left {
                assert_eq!(v.to_bits(), right[k].to_bits());
            }
        }
        for (k, p) in &first.gas_partial_pressures {
            assert_eq!(p.0.to_bits(), second.gas_partial_pressures[k].0.to_bits());
        }
        assert_eq!(
            first.solvent_mass.0.to_bits(),
            second.solvent_mass.0.to_bits()
        );
        assert_eq!(
            first.ionic_strength_mol_per_kg.to_bits(),
            second.ionic_strength_mol_per_kg.to_bits()
        );
        conserved(&input, &first, &e);
    }
}

#[test]
fn ranges_missing_data_and_invalid_boundaries_fail_without_mutation() {
    let (e, db, p) = setup();
    let mut input = salt(&e, "Na+", 0.1);
    let snapshot = input.inventory.clone();
    for t in [272.15, 374.15, f64::NAN] {
        input.temperature = Temperature(t);
        assert!(brine::equilibrate(&input, &db, &p, &e, &BrineOptions::default()).is_err());
    }
    input.temperature = Temperature(298.15);
    input.gas = GasBoundary::Closed {
        volume: Volume(0.0),
    };
    assert!(brine::equilibrate(&input, &db, &p, &e, &BrineOptions::default()).is_err());
    input.gas = GasBoundary::None;
    let options = BrineOptions {
        enabled_solids: vec!["ammonium_chloride".into()],
        ..BrineOptions::default()
    };
    assert!(brine::equilibrate(&input, &db, &p, &e, &options).is_err());
    assert!(brine::evaporate_water(&input, Mass(1.0), &e).is_err());
    assert_eq!(snapshot, input.inventory);
    let options = BrineOptions {
        max_iterations: 0,
        ..BrineOptions::default()
    };
    assert!(brine::equilibrate(&input, &db, &p, &e, &options).is_err());
    let high = salt(&e, "Na+", 13.0);
    let options = BrineOptions {
        enabled_solids: vec![],
        ..BrineOptions::default()
    };
    assert!(brine::equilibrate(&high, &db, &p, &e, &options).is_err());
}

#[test]
fn coupled_adiabatic_equilibrium_solves_temperature_and_rejects_missing_heat_data() {
    let (e, db, p) = setup();
    let thermo = ThermoDatabase::builtin().unwrap();
    let mut input = BrineInput::water(Mass(0.2), &e).unwrap();
    add(&mut input, &e, "H+", Phase::Aqueous, 0.01);
    add(&mut input, &e, "OH-", Phase::Aqueous, 0.01);
    let options = BrineOptions {
        activity_model: ActivityModel::Ideal,
        ..BrineOptions::default()
    };
    let result =
        adiabatic_equilibrate(&input, &db, &p, &thermo, &e, &options, Energy(0.0)).unwrap();
    eprintln!(
        "adiabatic T={} residual={}",
        result.temperature.0, result.residual.0
    );
    assert!(result.temperature.0 > 298.7 && result.temperature.0 < 299.0);
    assert!(result.residual.0.abs() < 1e-5);
    let repeated =
        adiabatic_equilibrate(&input, &db, &p, &thermo, &e, &options, Energy(0.0)).unwrap();
    assert_eq!(
        result.temperature.0.to_bits(),
        repeated.temperature.0.to_bits()
    );
    assert_eq!(
        result.outlet_enthalpy.0.to_bits(),
        repeated.outlet_enthalpy.0.to_bits()
    );
    let mut trial = input.clone();
    trial.temperature = result.temperature;
    let again = brine::equilibrate(&trial, &db, &p, &e, &options).unwrap();
    assert_eq!(again.ph.to_bits(), result.equilibrium.ph.to_bits());
    conserved(&input, &result.equilibrium, &e);
    let mut carbonate = BrineInput::water(Mass(1.0), &e).unwrap();
    add(&mut carbonate, &e, "CO2", Phase::Aqueous, 0.001);
    assert!(matches!(
        adiabatic_equilibrate(&carbonate, &db, &p, &thermo, &e, &options, Energy(0.0)),
        Err(AdiabaticError::ThermalData(_))
    ));
}

#[test]
fn carbonate_ammonia_brine_exposes_missing_pitzer_interactions() {
    let (e, db, p) = setup();
    let mut input = salt(&e, "Na+", 6.0);
    add(&mut input, &e, "NH3", Phase::Aqueous, 0.5);
    add(&mut input, &e, "CO2", Phase::Aqueous, 0.5);
    let mut options = BrineOptions::default();
    options.enabled_solids.push("nahcolite".into());
    let result = brine::equilibrate(&input, &db, &p, &e, &options).unwrap();
    eprintln!(
        "carbonated ammonia brine pH={} NaHCO3(s)={}",
        result.ph,
        result
            .inventory
            .amount(&Species::parse("NaHCO3", Phase::Solid, &e).unwrap())
            .0
    );
    assert!(
        result
            .warnings
            .iter()
            .any(|w| w.contains("NH4+") || w.contains("NH3"))
    );
    assert!(
        result
            .inventory
            .amount(&Species::parse("NaHCO3", Phase::Solid, &e).unwrap())
            .0
            > 0.0
    );
    assert!(result.saturation_indices["nahcolite"].abs() < 1e-8);
    conserved(&input, &result, &e);
}

#[test]
fn selectable_reference_activity_models_and_temperature_endpoints() {
    let (e, db, p) = setup();
    for activity_model in [
        ActivityModel::Ideal,
        ActivityModel::Davies,
        ActivityModel::Pitzer,
    ] {
        let input = salt(&e, "Na+", 0.1);
        let options = BrineOptions {
            activity_model,
            ..BrineOptions::default()
        };
        let result = brine::equilibrate(&input, &db, &p, &e, &options).unwrap();
        conserved(&input, &result, &e);
    }
    let mut input = salt(&e, "Na+", 0.5);
    for t in [273.15, 373.15] {
        input.temperature = Temperature(t);
        let result = brine::equilibrate(&input, &db, &p, &e, &BrineOptions::default()).unwrap();
        conserved(&input, &result, &e);
        assert!(!result.data_warnings.is_empty());
    }
    // Reference-only nahcolite is deliberately rejected away from 25 C.
    add(&mut input, &e, "NaHCO3", Phase::Solid, 0.1);
    let options = BrineOptions {
        enabled_solids: vec!["nahcolite".into()],
        ..BrineOptions::default()
    };
    assert!(brine::equilibrate(&input, &db, &p, &e, &options).is_err());
}
