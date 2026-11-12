use chemifacta_core::{brine_data::BrineDatabase, species::Phase, units::Temperature};
use chemifacta_process::{
    ProcessError, ProcessModel, SolveOptions,
    chemical_unit::ChemicalUnit,
    soda::{SodaPrices, SodaRoute, SodaSettings, make_reaction},
};
use std::collections::BTreeMap;
fn close(a: f64, b: f64, relative: f64) {
    assert!(
        (a - b).abs() <= 1e-7 + relative * a.abs().max(b.abs()),
        "{a} != {b}"
    );
}

#[test]
fn both_presets_converge_and_every_unit_and_boundary_conserves() {
    let m = ProcessModel::soda().unwrap();
    for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
        let (g, s, k) = SodaSettings::default().solve(&m, route).unwrap();
        assert!(s.residual <= 1.0 && s.balance.closes(1e-8, 1e-8));
        assert!(k.product_kg_s > 0.0);
        for node in &g.nodes {
            let inputs: Vec<_> = node.inputs.iter().map(|id| s.streams[id].clone()).collect();
            assert!(
                s.units[&node.id]
                    .balance(&m, &inputs)
                    .unwrap()
                    .closes(1e-8, 1e-8),
                "{}",
                node.id
            );
        }
        // Independent full transport mass sum, including fuel, O2, flue and water.
        let input: f64 = k
            .location_loads
            .iter()
            .filter(|p| p.incoming)
            .map(|p| p.mass_kg_per_t_product)
            .sum();
        let output: f64 = k
            .location_loads
            .iter()
            .filter(|p| !p.incoming)
            .map(|p| p.mass_kg_per_t_product)
            .sum();
        close(input, output, 1e-8);
        for p in &k.location_loads {
            close(
                p.mass_kg_per_t_product,
                p.species_kg_per_t_product.values().sum(),
                1e-12,
            );
        }
    }
}

#[test]
fn raw_materials_exceed_independently_computed_stoichiometric_minima() {
    let m = ProcessModel::soda().unwrap();
    let mol_product = 1000.0 / m.molar_mass("Na2CO3").unwrap();
    for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
        let (_, _, k) = SodaSettings::default().solve(&m, route).unwrap();
        assert!(
            k.raw_materials_kg_per_t["NaCl"] >= 2.0 * mol_product * m.molar_mass("NaCl").unwrap()
        );
        assert!(k.raw_materials_kg_per_t["CaCO3"] >= mol_product * m.molar_mass("CaCO3").unwrap());
        if route == SodaRoute::Leblanc {
            assert!(
                k.raw_materials_kg_per_t["H2SO4"] >= mol_product * m.molar_mass("H2SO4").unwrap()
            );
            assert!(
                k.raw_materials_kg_per_t["reducing-carbon"]
                    >= 2.0 * mol_product * m.molar_mass("C").unwrap()
            );
        }
        assert!(k.fuel_energy_gj_per_t > 0.0);
    }
}

#[test]
fn solvay_has_same_order_as_sourced_bref_consumptions() {
    // EC LVIC-S BREF 2007, printed pp100-101 (PDF144-145):
    // NaCl 1500..1700 kg/t, CaCO3 1100..1500, light soda 8.8..12.8 GJ/t.
    // Broad factor-two comparison: this is NOT plant calibration/validation.
    let m = ProcessModel::soda().unwrap();
    let (_, _, k) = SodaSettings::default()
        .solve(&m, SodaRoute::Solvay)
        .unwrap();
    assert!((750.0..3400.0).contains(&k.raw_materials_kg_per_t["NaCl"]));
    assert!((550.0..3000.0).contains(&k.raw_materials_kg_per_t["CaCO3"]));
    // PROC2: the fuel is 1870s-1900s practice (back-pressure engines, wet
    // cake), above the modern BREF; Schreib 1906 p.68 gives 90-110 kg coal
    // and coke per 100 kg for a well-run works, Solvay 1874 51.7 GJ/t (BAL6).
    assert!((4.4..51.7).contains(&k.fuel_energy_gj_per_t));
}

#[test]
fn increasing_ammonia_recovery_strictly_reduces_makeup_and_cost() {
    let m = ProcessModel::soda().unwrap();
    let mut previous = (f64::INFINITY, f64::INFINITY);
    for recovery in [0.0, 0.8, 0.95, 0.98, 0.995, 1.0] {
        let settings = SodaSettings {
            ammonia_recovery: recovery,
            ..Default::default()
        };
        let (_, state, k) = settings.solve(&m, SodaRoute::Solvay).unwrap();
        let makeup = k.raw_materials_kg_per_t["NH3-makeup"];
        assert!(makeup < previous.0 && k.provisional_cost_per_t < previous.1);
        assert!(state.balance.closes(1e-8, 1e-8));
        close(makeup, k.byproducts_kg_per_t["NH3-lost"], 1e-7);
        previous = (makeup, k.provisional_cost_per_t);
    }
    assert!(previous.0 < 1e-6);
}

#[test]
fn carbonation_temperature_changes_equilibrium_yield_and_real_boundary_loads() {
    let m = ProcessModel::soda().unwrap();
    let mut products = Vec::new();
    for temperature in [288.15, 298.15, 308.15] {
        let settings = SodaSettings {
            carbonation_temperature_k: temperature,
            ..Default::default()
        };
        let (_, s, k) = settings.solve(&m, SodaRoute::Solvay).unwrap();
        assert!(s.balance.closes(1e-8, 1e-8));
        assert!(
            s.units["carbonation-tower"]
                .warnings
                .iter()
                .any(|w| w.contains("Estimated"))
        );
        products.push((
            k.product_kg_s,
            k.raw_materials_kg_per_t["NaCl"],
            k.fuel_energy_gj_per_t,
        ));
        eprintln!("T={temperature}, product/salt/energy={:?}", products.last());
    }
    assert!(products[0].0 > products[1].0 && products[1].0 > products[2].0);
    assert!(products[0].1 < products[1].1 && products[1].1 < products[2].1);
    assert!((products[0].2 - products[2].2).abs() > 0.01);
}

#[test]
fn hcl_capture_moves_atoms_from_emission_to_finite_acid_solution() {
    let m = ProcessModel::soda().unwrap();
    let (_, _, vented) = SodaSettings::default()
        .solve(&m, SodaRoute::Leblanc)
        .unwrap();
    for capture in [0.5, 1.0] {
        let settings = SodaSettings {
            hcl_capture_fraction: capture,
            ..Default::default()
        };
        let (_, state, k) = settings.solve(&m, SodaRoute::Leblanc).unwrap();
        assert!(state.balance.closes(1e-8, 1e-8));
        close(
            k.byproducts_kg_per_t["HCl-emitted"],
            vented.byproducts_kg_per_t["HCl-emitted"] * (1.0 - capture),
            1e-12,
        );
        close(
            k.byproducts_kg_per_t["HCl-recovered"],
            vented.byproducts_kg_per_t["HCl-emitted"] * capture,
            1e-12,
        );
        assert!(k.raw_materials_kg_per_t["water"] > vented.raw_materials_kg_per_t["water"]);
        assert!(k.provisional_cost_per_t < vented.provisional_cost_per_t);
        assert!(state.streams["hydrochloric-acid"].water_kg_s(&m).unwrap() > 0.0);
    }
}

#[test]
fn equipment_loss_and_furnace_efficiency_change_actual_consumptions() {
    let m = ProcessModel::soda().unwrap();
    let (_, _, base) = SodaSettings::default()
        .solve(&m, SodaRoute::Leblanc)
        .unwrap();
    let (_, _, lossy) = SodaSettings {
        leach_recovery: 0.8,
        ..Default::default()
    }
    .solve(&m, SodaRoute::Leblanc)
    .unwrap();
    assert!(lossy.raw_materials_kg_per_t["NaCl"] > base.raw_materials_kg_per_t["NaCl"]);
    // PROC1: furnace efficiencies are data (fuel.toml), not settings.
    let mut fuel = chemifacta_process::soda::FuelData::builtin().unwrap();
    fuel.leblanc.black_ash_and_boil_down_efficiency = 0.7;
    let (_, _, efficient) = SodaSettings::default()
        .solve_with(&m, SodaRoute::Leblanc, &fuel)
        .unwrap();
    close(efficient.product_kg_s, base.product_kg_s, 1e-12);
    assert!(efficient.fuel_energy_gj_per_t < base.fuel_energy_gj_per_t);
    assert!(efficient.byproducts_kg_per_t["CO2-total"] < base.byproducts_kg_per_t["CO2-total"]);
}

#[test]
fn repeat_is_bit_deterministic_and_scale_preserves_specific_requirements() {
    let m = ProcessModel::soda().unwrap();
    for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
        let (g, state, k) = SodaSettings::default().solve(&m, route).unwrap();
        assert_eq!(state, g.solve(&m, SolveOptions::default()).unwrap());
        assert_eq!(k, SodaSettings::default().solve(&m, route).unwrap().2);
        let (_, scaled, ks) = SodaSettings {
            flow_scale: 0.01,
            ..Default::default()
        }
        .solve(&m, route)
        .unwrap();
        assert!(scaled.balance.closes(1e-8, 1e-8));
        close(ks.product_kg_s, k.product_kg_s * 0.01, 1e-8);
        for (key, value) in &k.raw_materials_kg_per_t {
            close(ks.raw_materials_kg_per_t[key], *value, 1e-7);
        }
    }
}

#[test]
fn missing_data_and_outside_ranges_are_errors_not_fabricated_values() {
    let m = ProcessModel::soda().unwrap();
    let db = m.thermochemistry.as_ref().unwrap();
    assert!(
        db.state(
            &m.species("NaHSO4", Phase::Solid).unwrap(),
            Temperature(800.0)
        )
        .is_err()
    );
    assert!(
        db.state(
            &m.species("NH3", Phase::Aqueous).unwrap(),
            Temperature(308.15)
        )
        .is_err()
    );
    for temperature in [288.149, 308.151, 333.15, f64::NAN] {
        assert!(
            SodaSettings {
                carbonation_temperature_k: temperature,
                ..Default::default()
            }
            .flowsheet(&m, SodaRoute::Solvay)
            .is_err()
        );
    }
    for recovery in [-0.1, 1.1, f64::NAN] {
        assert!(
            SodaSettings {
                ammonia_recovery: recovery,
                ..Default::default()
            }
            .flowsheet(&m, SodaRoute::Solvay)
            .is_err()
        );
    }
    assert!(
        SodaSettings::default()
            .flowsheet(&ProcessModel::builtin().unwrap(), SodaRoute::Solvay)
            .is_err()
    );
}

#[test]
fn process_local_nahcolite_estimate_preserves_reference_and_uses_source_enthalpy() {
    let m = ProcessModel::soda().unwrap();
    let data =
        BrineDatabase::from_toml(include_str!("../../../../data/process/soda-brine.toml")).unwrap();
    let original = BrineDatabase::builtin().unwrap();
    close(
        data.log10_k("nahcolite", Temperature(298.15)).unwrap(),
        original.log10_k("nahcolite", Temperature(298.15)).unwrap(),
        1e-14,
    );
    assert!(original.log10_k("nahcolite", Temperature(308.15)).is_err());
    let db = m.thermochemistry.as_ref().unwrap();
    let reaction = make_reaction(
        &m,
        &[("NaHCO3", Phase::Solid, 1)],
        &[
            ("Na+", Phase::Aqueous, 1),
            ("H+", Phase::Aqueous, 1),
            ("CO3^2-", Phase::Aqueous, 1),
        ],
    )
    .unwrap();
    close(
        db.reaction(&reaction, Temperature(298.15))
            .unwrap()
            .delta_h_j_per_mol,
        33550.0,
        1e-12,
    );
}

#[test]
fn failed_recycle_and_invalid_generic_units_do_not_return_a_false_solution() {
    let m = ProcessModel::soda().unwrap();
    let graph = SodaSettings::default()
        .flowsheet(&m, SodaRoute::Solvay)
        .unwrap();
    assert!(matches!(
        graph.solve(
            &m,
            SolveOptions {
                max_iterations: 1,
                ..Default::default()
            }
        ),
        Err(ProcessError::NonConvergence { .. })
    ));
    let mut stream = m.empty_stream();
    stream
        .set_flow(
            m.species("NH3", Phase::Gas).unwrap(),
            chemifacta_process::MolarFlow(1.0),
        )
        .unwrap();
    let unit = ChemicalUnit::Makeup {
        species: m.species("CO2", Phase::Gas).unwrap(),
        target_mol_s: 1.0,
    };
    assert!(unit.evaluate(&m, &[stream.clone()]).is_err());
    let select = ChemicalUnit::Select {
        fractions: BTreeMap::new(),
        otherwise: 1.1,
    };
    assert!(select.evaluate(&m, &[stream]).is_err());
    let mut prices = SodaPrices::builtin().unwrap();
    prices.ammonia_price_per_kg = f64::NAN;
    assert!(prices.validate().is_err());
}

#[test]
fn furnace_fuel_is_paid_for_once_in_the_standard_enthalpy_coordinate() {
    let m = ProcessModel::soda().unwrap();
    let (graph, state, _) = SodaSettings::default()
        .solve(&m, SodaRoute::Solvay)
        .unwrap();
    let carbon = m.species("C", Phase::Solid).unwrap();
    let co2 = m.species("CO2", Phase::Gas).unwrap();
    for node in &graph.nodes {
        let unit = &state.units[&node.id];
        if let Some(burn) = &unit.combustion {
            let n = burn.reactants.rates.amount(&carbon).0;
            close(burn.flue.rates.amount(&co2).0, n, 1e-12);
            // NBS reference CO2 formation H, independent of the unit heat ledger.
            close(burn.lower_heating_power.0, n * 393509.0, 1e-12);
            assert_eq!(burn.chemical_power.0.to_bits(), 0.0f64.to_bits());
            assert!(unit.rejected_heat.0 >= 0.0);
            let delivered = burn.lower_heating_power.0 - unit.rejected_heat.0;
            match &node.unit {
                chemifacta_process::Unit::Chemical(ChemicalUnit::Fired { efficiency, .. }) => {
                    close(delivered, burn.lower_heating_power.0 * efficiency, 1e-12)
                }
                // PROC1: the engine work and any surplus exhaust are rejected.
                chemifacta_process::Unit::Chemical(ChemicalUnit::EngineHouse {
                    boiler_efficiency,
                    ..
                }) => assert!(delivered <= burn.lower_heating_power.0 * boiler_efficiency),
                other => panic!("unexpected fired unit {other:?}"),
            }
        }
    }
}

#[test]
fn transportation_manifest_keeps_wet_effluent_but_excludes_air_and_vents() {
    let m = ProcessModel::soda().unwrap();
    let (_, _, k) = SodaSettings::default()
        .solve(&m, SodaRoute::Solvay)
        .unwrap();
    let effluent = k
        .location_loads
        .iter()
        .find(|p| p.port == "cacl2-effluent")
        .unwrap();
    assert!(effluent.transport_required);
    assert!(effluent.mass_kg_per_t_product > k.byproducts_kg_per_t["CaCl2-equivalent"] * 4.0);
    assert!(
        k.location_loads
            .iter()
            .any(|p| p.port.ends_with(":air") && !p.transport_required)
    );
    for p in &k.location_loads {
        if p.port.ends_with(":flue") || p.port.ends_with("emission") {
            assert!(!p.transport_required);
        }
    }
    let (_, _, captured) = SodaSettings {
        hcl_capture_fraction: 1.0,
        ..Default::default()
    }
    .solve(&m, SodaRoute::Leblanc)
    .unwrap();
    let acid = captured
        .location_loads
        .iter()
        .find(|p| p.port == "hydrochloric-acid")
        .unwrap();
    assert!(
        acid.transport_required
            && acid.mass_kg_per_t_product > captured.byproducts_kg_per_t["HCl-recovered"]
    );
}

#[test]
fn local_temperature_law_matches_vant_hoff_without_changing_core_data() {
    let data =
        BrineDatabase::from_toml(include_str!("../../../../data/process/soda-brine.toml")).unwrap();
    let reference = data.log10_k("nahcolite", Temperature(298.15)).unwrap()
        + data.log10_k("ka_carbonic_2", Temperature(298.15)).unwrap();
    for t in [288.15, 308.15] {
        let raw = data.log10_k("nahcolite", Temperature(t)).unwrap()
            + data.log10_k("ka_carbonic_2", Temperature(t)).unwrap();
        let expected =
            -33550.0 / (8.314_462_618_153_24 * std::f64::consts::LN_10) * (1.0 / t - 1.0 / 298.15);
        close(raw - reference, expected, 1e-12);
    }
}
