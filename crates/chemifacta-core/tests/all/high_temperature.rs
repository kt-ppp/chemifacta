use chemifacta_core::{
    gas_solid::{EquilibriumLimit, GasConstraint, GasSolidOptions, equilibrate},
    high_temperature::{HighTemperatureDatabase, HighTemperatureError, ShomateSegment},
    mixture::Mixture,
    provenance::Conditions,
    reaction::{Reaction, Term},
    species::Species,
    thermo::{TemperatureModel, ThermoDatabase},
    units::{AmountOfSubstance, Pressure, Temperature, Volume},
};

fn close(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} vs {b} (tol {tol})");
}
fn species(db: &HighTemperatureDatabase, id: &str) -> Species {
    db.by_id(id).unwrap().reference.species.clone()
}
fn reaction(db: &HighTemperatureDatabase, left: &[(&str, u32)], right: &[(&str, u32)]) -> Reaction {
    let side = |terms: &[(&str, u32)]| {
        terms
            .iter()
            .map(|(id, n)| Term::new(species(db, id), *n))
            .collect()
    };
    Reaction::new(side(left), side(right)).unwrap()
}
fn calcination(db: &HighTemperatureDatabase) -> Reaction {
    reaction(
        db,
        &[("CaCO3(calcite)", 1)],
        &[("CaO(s)", 1), ("CO2(g)", 1)],
    )
}
fn inventory(db: &HighTemperatureDatabase, amounts: &[(&str, f64)]) -> Mixture {
    let mut m = Mixture::new();
    for (id, n) in amounts {
        m.set_amount(species(db, id), AmountOfSubstance(*n))
            .unwrap();
    }
    m
}
fn co2_segment() -> ShomateSegment {
    // NIST WebBook SRD69 CO2, Chase 1998, 298–1200 K:
    // https://webbook.nist.gov/cgi/cbook.cgi?ID=C124389&Units=SI&Type=JANAFG&Table=on
    ShomateSegment {
        min_k: 298.0,
        max_k: 1200.0,
        coefficients: [
            24.99735, 55.18696, -33.69137, 7.948387, -0.136638, -403.6075, 228.2431, -393.5224,
        ],
    }
}

#[test]
fn shomate_matches_independent_nist_displayed_table() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    // Source table rounded to 0.01 kJ/mol, 0.01 J/(mol K), 0.1 J/(mol K).
    for (t, h, cp, s) in [
        (400.0, 4.00, 41.34, 225.3),
        (1000.0, 33.40, 54.30, 269.3),
        (1200.0, 44.47, 56.35, 279.4),
    ] {
        let a = db.by_id("CO2(g)").unwrap().raw(Temperature(t)).unwrap();
        close(a.h_increment_j_per_mol, h * 1000.0, 5.1);
        close(a.cp_j_per_mol_k, cp, 0.0051);
        close(a.s_j_per_mol_k, s, 0.051);
    }
}

#[test]
fn shomate_derivatives_have_correct_si_units() {
    let p = co2_segment();
    let x = p.evaluate(Temperature(900.0)).unwrap();
    let a = p.evaluate(Temperature(899.999)).unwrap();
    let b = p.evaluate(Temperature(900.001)).unwrap();
    close(
        (b.h_increment_j_per_mol - a.h_increment_j_per_mol) / 0.002,
        x.cp_j_per_mol_k,
        1e-6,
    );
    close(
        (b.s_j_per_mol_k - a.s_j_per_mol_k) / 0.002,
        x.cp_j_per_mol_k / 900.0,
        1e-9,
    );
}

#[test]
fn raw_shomate_rejects_extrapolation_and_invalid_coefficients() {
    let mut p = co2_segment();
    for t in [0.0, -1.0, f64::NAN, f64::INFINITY, 297.999, 1200.001] {
        assert!(p.evaluate(Temperature(t)).is_err());
    }
    p.coefficients[3] = f64::NAN;
    assert!(p.evaluate(Temperature(900.0)).is_err());
}

#[test]
fn every_existing_reference_value_is_preserved_exactly() {
    let old = ThermoDatabase::builtin().unwrap();
    let db = HighTemperatureDatabase::builtin().unwrap();
    for a in old.iter() {
        let b = db.by_id(&a.id).unwrap();
        assert_eq!(a, &b.reference);
        if a.enthalpy.is_none() || a.entropy.is_none() {
            assert!(db.state(&a.species, Temperature(298.15)).is_err());
            continue;
        }
        let value = db.state(&a.species, Temperature(298.15)).unwrap();
        assert_eq!(
            Some(value.h_j_per_mol),
            a.enthalpy.as_ref().map(|v| v.value)
        );
        assert_eq!(
            Some(value.s_j_per_mol_k),
            a.entropy.as_ref().map(|v| v.value)
        );
        assert_eq!(
            value.cp_j_per_mol_k,
            a.heat_capacity.as_ref().map(|v| v.value)
        );
        assert_eq!(value.h_increment_j_per_mol, 0.0);
    }
}

#[test]
fn reference_reaction_agrees_with_m2() {
    let old = ThermoDatabase::builtin().unwrap();
    let db = HighTemperatureDatabase::builtin().unwrap();
    for r in [
        calcination(&db),
        reaction(&db, &[("H+(aq)", 1), ("OH-(aq)", 1)], &[("H2O(l)", 1)]),
    ] {
        let a = old
            .reaction(&r, Conditions::standard(), TemperatureModel::Reference)
            .unwrap();
        let b = db.reaction(&r, Temperature(298.15)).unwrap();
        assert_eq!(a.delta_h_j_per_mol, b.delta_h_j_per_mol);
        assert_eq!(a.delta_s_j_per_mol_k, b.delta_s_j_per_mol_k);
        assert_eq!(a.delta_g_j_per_mol, b.delta_g_j_per_mol);
        assert_eq!(a.ln_k, b.ln_k);
    }
}

#[test]
fn calcite_one_atmosphere_decomposition_temperature_matches_literature() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    let r = calcination(&db);
    let co2 = species(&db, "CO2(g)");
    let (mut lo, mut hi) = (1100.0, 1200.0);
    for _ in 0..48 {
        let mid = (lo + hi) / 2.0;
        if db
            .decomposition_pressure(&r, &co2, Temperature(mid))
            .unwrap()
            .0
            > 101325.0
        {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let t = (lo + hi) / 2.0;
    // NBS Monograph 53 part II, calcite decomposition table: K at 1100 K
    // 0.401 atm and 1200 K 1.84 atm (1 atm crossing about 1160 K).
    // https://www.govinfo.gov/content/pkg/GOVPUB-C13-4a8d27ce753ea2ad138e2876375a5566/pdf/GOVPUB-C13-4a8d27ce753ea2ad138e2876375a5566.pdf
    // Different evaluated datasets and calcite Cp interpolation justify a 25 K
    // model-comparison tolerance around the requested ~1170 K, not solver error.
    close(t, 1170.0, 25.0);
    close(
        db.decomposition_pressure(&r, &co2, Temperature(t))
            .unwrap()
            .0,
        101325.0,
        1e-6,
    );
    let p1100 = db
        .decomposition_pressure(&r, &co2, Temperature(1100.0))
        .unwrap()
        .0
        / 101325.0;
    let p1200 = db
        .decomposition_pressure(&r, &co2, Temperature(1200.0))
        .unwrap()
        .0
        / 101325.0;
    close(p1100, 0.401, 0.10);
    close(p1200, 1.84, 0.40);
    eprintln!("calcite 1 atm T={t:.6} K; p1100={p1100:.6}, p1200={p1200:.6} atm");
}

#[test]
fn calcination_closed_vessel_conserves_and_reaches_equilibrium_pressure() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    let r = calcination(&db);
    let input = inventory(&db, &[("CaCO3(calcite)", 1.0), ("N2(g)", 0.1)]);
    let before = input.clone();
    let out = equilibrate(
        &input,
        &r,
        &db,
        Temperature(1100.0),
        GasConstraint::Volume(Volume(0.01)),
        &GasSolidOptions::default(),
    )
    .unwrap();
    assert_eq!(input, before);
    assert_eq!(out.limit, EquilibriumLimit::Interior);
    close(
        out.partial_pressures[&species(&db, "CO2(g)")].0,
        db.decomposition_pressure(&r, &species(&db, "CO2(g)"), Temperature(1100.0))
            .unwrap()
            .0,
        1e-4,
    );
    close(
        out.inventory
            .total_mass(&chemifacta_core::element::ElementTable::builtin().unwrap())
            .unwrap()
            .0,
        input
            .total_mass(&chemifacta_core::element::ElementTable::builtin().unwrap())
            .unwrap()
            .0,
        1e-12,
    );
    for (e, n) in input.element_amounts().unwrap() {
        close(out.inventory.element_amounts().unwrap()[&e].0, n.0, 1e-12);
    }
    close(out.inventory.total_charge().unwrap().0, 0.0, 0.0);
    assert!(out.reaction_enthalpy_change_j > 0.0);
}

#[test]
fn exhausted_solid_does_not_create_inventory_to_reach_saturation() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    let r = calcination(&db);
    let input = inventory(&db, &[("CaCO3(calcite)", 0.001)]);
    let out = equilibrate(
        &input,
        &r,
        &db,
        Temperature(1100.0),
        GasConstraint::Volume(Volume(0.01)),
        &GasSolidOptions::default(),
    )
    .unwrap();
    assert_eq!(out.limit, EquilibriumLimit::UpperBound);
    close(out.extent_mol, 0.001, 0.0);
    close(
        out.inventory.amount(&species(&db, "CaCO3(calcite)")).0,
        0.0,
        0.0,
    );
    assert!(out.ln_q_minus_ln_k.unwrap() < 0.0);
}

#[test]
fn reverse_carbonation_can_form_absent_calcite() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    let r = calcination(&db);
    let input = inventory(&db, &[("CaO(s)", 1.0), ("CO2(g)", 0.5)]);
    let out = equilibrate(
        &input,
        &r,
        &db,
        Temperature(1100.0),
        GasConstraint::Volume(Volume(0.01)),
        &GasSolidOptions::default(),
    )
    .unwrap();
    assert!(out.extent_mol < 0.0);
    assert!(out.inventory.amount(&species(&db, "CaCO3(calcite)")).0 > 0.0);
    assert_eq!(out.limit, EquilibriumLimit::Interior);
}

#[test]
fn absent_reactant_prevents_forward_reaction_even_at_favorable_g() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    let input = inventory(&db, &[("CaO(s)", 1.0)]);
    let out = equilibrate(
        &input,
        &calcination(&db),
        &db,
        Temperature(1100.0),
        GasConstraint::Volume(Volume(0.01)),
        &GasSolidOptions::default(),
    )
    .unwrap();
    assert_eq!(out.limit, EquilibriumLimit::FixedInventory);
    assert_eq!(out.inventory, input);
}

#[test]
fn fixed_pressure_with_inert_gas_has_interior_equilibrium() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    let input = inventory(&db, &[("CaCO3(calcite)", 10.0), ("N2(g)", 1.0)]);
    let out = equilibrate(
        &input,
        &calcination(&db),
        &db,
        Temperature(1100.0),
        GasConstraint::Pressure(Pressure(101325.0)),
        &GasSolidOptions::default(),
    )
    .unwrap();
    assert_eq!(out.limit, EquilibriumLimit::Interior);
    close(out.total_pressure.0, 101325.0, 1e-8);
    close(out.ln_q_minus_ln_k.unwrap(), 0.0, 1e-10);
}

#[test]
fn fixed_pressure_zero_initial_gas_uses_mole_fraction_limit() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    let input = inventory(&db, &[("CaCO3(calcite)", 1.0)]);
    let out = equilibrate(
        &input,
        &calcination(&db),
        &db,
        Temperature(1100.0),
        GasConstraint::Pressure(Pressure(101325.0)),
        &GasSolidOptions::default(),
    )
    .unwrap();
    assert_eq!(out.limit, EquilibriumLimit::LowerBound);
    assert_eq!(out.extent_mol, 0.0);
}

#[test]
fn unbalanced_reactions_and_aqueous_inventories_are_rejected() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    let unbalanced = reaction(&db, &[("CaCO3(calcite)", 1)], &[("CaO(s)", 1)]);
    assert!(db.reaction(&unbalanced, Temperature(1100.0)).is_err());
    let uncharged = reaction(&db, &[("H+(aq)", 1)], &[("H2O(l)", 1)]);
    assert!(db.reaction(&uncharged, Temperature(298.15)).is_err());
    let input = inventory(&db, &[("CaCO3(calcite)", 1.0), ("H2O(l)", 1.0)]);
    assert!(
        equilibrate(
            &input,
            &calcination(&db),
            &db,
            Temperature(1100.0),
            GasConstraint::Volume(Volume(0.01)),
            &GasSolidOptions::default()
        )
        .is_err()
    );
}

#[test]
fn temperature_ranges_and_invalid_solver_parameters_fail_explicitly() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    assert!(matches!(
        db.state(&species(&db, "CaCO3(calcite)"), Temperature(1200.001)),
        Err(HighTemperatureError::OutsideRange { .. })
    ));
    let input = inventory(&db, &[("CaCO3(calcite)", 1.0)]);
    for v in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(
            equilibrate(
                &input,
                &calcination(&db),
                &db,
                Temperature(1100.0),
                GasConstraint::Volume(Volume(v)),
                &GasSolidOptions::default()
            )
            .is_err()
        );
    }
    for options in [
        GasSolidOptions {
            max_iterations: 0,
            ..Default::default()
        },
        GasSolidOptions {
            ln_q_tolerance: f64::NAN,
            ..Default::default()
        },
        GasSolidOptions {
            max_iterations: 1,
            ..Default::default()
        },
    ] {
        assert!(
            equilibrate(
                &input,
                &calcination(&db),
                &db,
                Temperature(1100.0),
                GasConstraint::Volume(Volume(0.01)),
                &options
            )
            .is_err()
        );
    }
}

#[test]
fn reactions_scale_and_reverse_thermodynamically() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    let r = calcination(&db);
    let reverse = Reaction::new(r.products().to_vec(), r.reactants().to_vec()).unwrap();
    let twice = reaction(
        &db,
        &[("CaCO3(calcite)", 2)],
        &[("CaO(s)", 2), ("CO2(g)", 2)],
    );
    let a = db.reaction(&r, Temperature(1100.0)).unwrap();
    let b = db.reaction(&reverse, Temperature(1100.0)).unwrap();
    let c = db.reaction(&twice, Temperature(1100.0)).unwrap();
    close(a.delta_g_j_per_mol, -b.delta_g_j_per_mol, 1e-9);
    close(c.ln_k, 2.0 * a.ln_k, 1e-12);
    close(a.k().unwrap() * b.k().unwrap(), 1.0, 1e-12);
}

#[test]
fn gas_solid_equilibrium_is_deterministic_under_insertion_order() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    let a = inventory(&db, &[("CaCO3(calcite)", 1.0), ("N2(g)", 0.5)]);
    let b = inventory(&db, &[("N2(g)", 0.5), ("CaCO3(calcite)", 1.0)]);
    let run = |input: &Mixture| {
        equilibrate(
            input,
            &calcination(&db),
            &db,
            Temperature(1100.0),
            GasConstraint::Volume(Volume(0.01)),
            &GasSolidOptions::default(),
        )
        .unwrap()
    };
    assert_eq!(run(&a), run(&b));
    assert_eq!(run(&a), run(&a));
}

#[test]
fn invalid_data_schema_and_reference_replacement_are_rejected() {
    let reference = ThermoDatabase::builtin().unwrap();
    assert!(HighTemperatureDatabase::from_toml("schema_version=99", &reference).is_err());
    let data = include_str!("../../../../data/m12a-thermo.toml");
    assert!(
        HighTemperatureDatabase::from_toml(
            &data.replacen("h_ref = -1387080.0", "h_ref = -1387081.0", 1),
            &reference
        )
        .is_err()
    );
    assert!(
        HighTemperatureDatabase::from_toml(
            &data.replacen("min_k = 298.0", "min_k = 1001.0", 1),
            &reference
        )
        .is_err()
    );
    assert!(
        HighTemperatureDatabase::from_toml(
            &data.replacen("schema_version = 1", "schema_version = 2", 1),
            &reference
        )
        .is_err()
    );
}

#[test]
fn logarithmic_constant_remains_usable_when_k_overflows() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    let r = reaction(&db, &[("CO(g)", 20), ("O2(g)", 10)], &[("CO2(g)", 20)]);
    let result = db.reaction(&r, Temperature(298.15)).unwrap();
    assert!(result.ln_k.is_finite() && result.ln_k > 709.0);
    assert!(result.k().is_err());
    let reverse = Reaction::new(r.products().to_vec(), r.reactants().to_vec()).unwrap();
    let result = db.reaction(&reverse, Temperature(298.15)).unwrap();
    assert!(result.ln_k.is_finite() && result.ln_k < -745.0);
    assert!(result.k().is_err());
}

#[test]
fn high_temperature_profiles_join_reference_without_h_s_jump() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    for id in ["CO2(g)", "CaO(s)", "Na2SO4(s)", "C(graphite)"] {
        let s = species(&db, id);
        let a = db.state(&s, Temperature(298.15)).unwrap();
        let b = db.state(&s, Temperature(298.1500001)).unwrap();
        close(a.h_j_per_mol, b.h_j_per_mol, 0.0001);
        close(a.s_j_per_mol_k, b.s_j_per_mol_k, 0.000001);
    }
}

#[test]
fn bicarbonate_calcination_estimate_is_classified_bounded_and_conservative() {
    use chemifacta_core::provenance::Classification;
    let db = HighTemperatureDatabase::builtin().unwrap();
    let bicarbonate = species(&db, "NaHCO3(s)");
    let t = Temperature(450.0);
    let state = db.state(&bicarbonate, t).unwrap();
    assert_eq!(state.classification, Classification::Estimated);
    close(state.h_increment_j_per_mol, 87.61 * (450.0 - 298.15), 1e-9);
    assert!(state.warnings.iter().any(|v| v.contains("constant-Cp")));
    assert!(db.state(&bicarbonate, Temperature(500.0)).is_ok());
    for t in [298.149, 500.001, 600.0] {
        assert!(db.state(&bicarbonate, Temperature(t)).is_err());
    }
    assert!(
        db.state(&species(&db, "NH4HCO3(s)"), Temperature(350.0))
            .is_err()
    );
    let r = reaction(
        &db,
        &[("NaHCO3(s)", 2)],
        &[("Na2CO3(s)", 1), ("CO2(g)", 1), ("H2O(g)", 1)],
    );
    let thermo = db.reaction(&r, t).unwrap();
    assert_eq!(thermo.classification, Classification::Estimated);
    assert!(thermo.delta_h_j_per_mol > 0.0);
    let input = inventory(&db, &[("NaHCO3(s)", 1.0)]);
    let out = equilibrate(
        &input,
        &r,
        &db,
        t,
        GasConstraint::Volume(Volume(0.01)),
        &GasSolidOptions::default(),
    )
    .unwrap();
    for (e, n) in input.element_amounts().unwrap() {
        close(out.inventory.element_amounts().unwrap()[&e].0, n.0, 1e-12);
    }
    assert_eq!(out.thermodynamics.classification, Classification::Estimated);
}

#[test]
fn water_vapor_low_temperature_profile_uses_janaf_table_without_extrapolating() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    let entry = db.by_id("H2O(g)").unwrap();
    let p = entry.raw(Temperature(400.0)).unwrap();
    close(p.h_increment_j_per_mol, 3452.0, 1e-9);
    close(p.s_j_per_mol_k, 198.788, 1e-9);
    close(p.cp_j_per_mol_k, 34.262, 1e-9);
    assert!(entry.shomate.iter().all(|s| s.min_k >= 500.0));
    assert!(entry.raw(Temperature(298.149)).is_err());
}

#[test]
fn pure_solid_reaction_selects_a_finite_inventory_boundary() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    let r = reaction(
        &db,
        &[("Na2SO4(s)", 1), ("CaCO3(calcite)", 1)],
        &[("Na2CO3(s)", 1), ("CaSO4(s)", 1)],
    );
    let input = inventory(
        &db,
        &[
            ("Na2SO4(s)", 1.0),
            ("CaCO3(calcite)", 1.0),
            ("Na2CO3(s)", 1.0),
            ("CaSO4(s)", 1.0),
        ],
    );
    let out = equilibrate(
        &input,
        &r,
        &db,
        Temperature(298.15),
        GasConstraint::Volume(Volume(0.01)),
        &GasSolidOptions::default(),
    )
    .unwrap();
    assert_eq!(out.limit, EquilibriumLimit::LowerBound);
    close(out.extent_mol, -1.0, 0.0);
    close(out.total_pressure.0, 0.0, 0.0);
    for (e, n) in input.element_amounts().unwrap() {
        close(out.inventory.element_amounts().unwrap()[&e].0, n.0, 1e-12);
    }
    assert!(out.thermodynamics.delta_g_j_per_mol > 0.0);
}

#[test]
fn alkali_process_reaction_catalogue_preserves_elements_and_charge() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    let cases = [
        reaction(
            &db,
            &[("NaCl(s)", 1), ("H2SO4(l)", 1)],
            &[("NaHSO4(s)", 1), ("HCl(g)", 1)],
        ),
        reaction(
            &db,
            &[("NaCl(s)", 1), ("NaHSO4(s)", 1)],
            &[("Na2SO4(s)", 1), ("HCl(g)", 1)],
        ),
        reaction(
            &db,
            &[("Na2SO4(s)", 1), ("CaCO3(calcite)", 1), ("C(graphite)", 2)],
            &[("Na2CO3(s)", 1), ("CaS(s)", 1), ("CO2(g)", 2)],
        ),
        reaction(
            &db,
            &[("NaHCO3(s)", 2)],
            &[("Na2CO3(s)", 1), ("CO2(g)", 1), ("H2O(g)", 1)],
        ),
        reaction(&db, &[("CaO(s)", 1), ("H2O(l)", 1)], &[("Ca(OH)2(s)", 1)]),
        reaction(
            &db,
            &[("NH4Cl(s)", 2), ("Ca(OH)2(s)", 1)],
            &[("NH3(g)", 2), ("CaCl2(s)", 1), ("H2O(l)", 2)],
        ),
    ];
    for r in cases {
        r.validate_balance().unwrap();
        db.reaction(&r, Temperature(298.15)).unwrap();
    }
}

#[test]
fn sulfate_carbon_reduction_has_source_bounded_high_temperature_api() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    // Single net reaction, V-Na2SO4 metastable above its transition; not an
    // assertion of full stable-phase industrial equilibrium or reaction rate.
    let r = reaction(
        &db,
        &[("Na2SO4(s)", 1), ("CaCO3(calcite)", 1), ("C(graphite)", 2)],
        &[("Na2CO3(s)", 1), ("CaS(s)", 1), ("CO2(g)", 2)],
    );
    let result = db.reaction(&r, Temperature(900.0)).unwrap();
    assert!(result.delta_h_j_per_mol.is_finite() && result.ln_k.is_finite());
    assert!(!result.warnings.is_empty());
    let input = inventory(
        &db,
        &[
            ("Na2SO4(s)", 1.0),
            ("CaCO3(calcite)", 1.0),
            ("C(graphite)", 2.0),
        ],
    );
    let out = equilibrate(
        &input,
        &r,
        &db,
        Temperature(900.0),
        GasConstraint::Volume(Volume(0.01)),
        &GasSolidOptions::default(),
    )
    .unwrap();
    for (e, n) in input.element_amounts().unwrap() {
        close(out.inventory.element_amounts().unwrap()[&e].0, n.0, 1e-12);
    }
}

#[test]
fn d1_mgoh_plus_and_mgco3_aq_have_verified_298k_data_without_extrapolation() {
    let db = HighTemperatureDatabase::builtin().unwrap();
    let mgoh = species(&db, "MgOH+(aq)");
    let state = db.state(&mgoh, Temperature(298.15)).unwrap();
    close(state.h_j_per_mol, -690_018.0, 1e-6);
    close(state.s_j_per_mol_k, -79.9144, 1e-6);
    close(state.cp_j_per_mol_k.unwrap(), 129.228, 1e-6);

    let mgco3 = species(&db, "MgCO3(aq)");
    let pair = db.state(&mgco3, Temperature(298.15)).unwrap();
    close(pair.h_j_per_mol, -1_132_116.0, 1e-6);
    close(pair.s_j_per_mol_k, -100.42, 1e-6);
    close(pair.cp_j_per_mol_k.unwrap(), -116.5, 1e-6);

    // 298.15 K-only entries must never extrapolate to higher temperatures.
    assert!(matches!(
        db.state(&mgoh, Temperature(350.0)),
        Err(HighTemperatureError::OutsideRange { .. })
    ));
    assert!(matches!(
        db.state(&mgco3, Temperature(350.0)),
        Err(HighTemperatureError::OutsideRange { .. })
    ));

    // Verify hydrolysis reaction Mg^2+(aq) + H2O(l) = MgOH+(aq) + H+(aq) at 298.15 K.
    let base = ThermoDatabase::builtin().unwrap();
    let mg2 = base.by_id("Mg2+(aq)").unwrap();
    let h_plus = base.by_id("H+(aq)").unwrap();
    let h2o = db
        .state(&species(&db, "H2O(l)"), Temperature(298.15))
        .unwrap();
    let dg = |h: f64, s: f64| h - 298.15 * s;
    let dg_r = dg(state.h_j_per_mol, state.s_j_per_mol_k)
        + dg(
            h_plus.enthalpy.as_ref().unwrap().value,
            h_plus.entropy.as_ref().unwrap().value,
        )
        - (dg(
            mg2.enthalpy.as_ref().unwrap().value,
            mg2.entropy.as_ref().unwrap().value,
        ) + dg(h2o.h_j_per_mol, h2o.s_j_per_mol_k));
    let log_k = -dg_r / (std::f64::consts::LN_10 * 8.314_462_618 * 298.15);
    close(log_k, -11.59, 0.02);
}
