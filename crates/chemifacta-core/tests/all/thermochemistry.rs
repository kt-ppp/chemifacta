use chemifacta_core::{
    element::ElementTable,
    energy::{
        EnergyError, ThermalStream, adiabatic_temperature, mixture_enthalpy, mixture_heat_capacity,
    },
    equilibrium::EquilibriumDatabase,
    mixture::Mixture,
    provenance::{Classification, Conditions, NumericDatum, ProvenanceError, Range, Validity},
    reaction::{Reaction, Term},
    species::{Phase, Species},
    thermo::{GAS_CONSTANT_J_PER_MOL_K, TemperatureModel, ThermoDatabase, ThermoError},
    units::{AmountOfSubstance, Energy, Pressure, Temperature},
};

fn at(t: f64) -> Conditions {
    Conditions {
        temperature: Temperature(t),
        ..Conditions::standard()
    }
}

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} != {expected}, tolerance {tolerance}"
    );
}

fn reaction(db: &ThermoDatabase, left: &[(&str, u32)], right: &[(&str, u32)]) -> Reaction {
    let side = |terms: &[(&str, u32)]| {
        terms
            .iter()
            .map(|(id, n)| Term::new(db.by_id(id).unwrap().species.clone(), *n))
            .collect()
    };
    Reaction::new(side(left), side(right)).unwrap()
}

fn mixture(db: &ThermoDatabase, amounts: &[(&str, f64)]) -> Mixture {
    let mut m = Mixture::new();
    for (id, n) in amounts {
        m.set_amount(db.by_id(id).unwrap().species.clone(), AmountOfSubstance(*n))
            .unwrap();
    }
    m
}

#[test]
fn all_requested_species_have_evaluated_h_s_and_explicit_missing_cp() {
    let db = ThermoDatabase::builtin().unwrap();
    assert_eq!(db.iter().count(), 45);
    // Keep the original M2 30-species contract independent of M3c additions.
    let requested = [
        "H2O(l)",
        "H2O(g)",
        "H+(aq)",
        "OH-(aq)",
        "Na+(aq)",
        "K+(aq)",
        "Ca2+(aq)",
        "Mg2+(aq)",
        "Ba2+(aq)",
        "Ag+(aq)",
        "Cl-(aq)",
        "SO4--(aq)",
        "CO3--(aq)",
        "HCO3-(aq)",
        "CO2(g)",
        "CO2(aq)",
        "NO3-(aq)",
        "NH3(aq)",
        "NH4+(aq)",
        "NaCl(s)",
        "AgCl(s)",
        "BaSO4(s)",
        "CaCO3(calcite)",
        "CaO(s)",
        "Ca(OH)2(s)",
        "CaCl2(s)",
        "Na2CO3(s)",
        "NaHCO3(s)",
        "Mg(OH)2(s)",
        "NH4Cl(s)",
    ];
    let missing = [
        "Ca2+(aq)",
        "Mg2+(aq)",
        "Ba2+(aq)",
        "CO3--(aq)",
        "HCO3-(aq)",
        "CO2(aq)",
        "NH3(aq)",
    ];
    for id in requested {
        let entry = db.by_id(id).expect("required M2 species");
        assert_eq!(
            entry.heat_capacity.is_none(),
            missing.contains(&entry.id.as_str())
        );
        for d in [&entry.enthalpy, &entry.entropy, &entry.heat_capacity]
            .into_iter()
            .flatten()
        {
            d.at(Conditions::standard()).unwrap();
            assert!(d.source.contains("https://doi.org/10.18434/M32124"));
            assert!(d.source.contains("CSV record"));
            assert!(d.uncertainty.is_none());
            assert_eq!(
                d.classification,
                if entry.id == "H+(aq)" {
                    Classification::Conventional
                } else {
                    Classification::Evaluated
                }
            );
        }
        assert!(entry.enthalpy.is_some() && entry.entropy.is_some());
    }
    // NBS corrected source records 41, 42, 35 and 845 (1989 nitrate erratum).
    close(
        db.by_id("H2O(l)").unwrap().enthalpy.as_ref().unwrap().value,
        -285_830.0,
        0.001,
    );
    close(
        db.by_id("H2O(g)").unwrap().entropy.as_ref().unwrap().value,
        188.825,
        1e-9,
    );
    close(
        db.by_id("OH-(aq)")
            .unwrap()
            .heat_capacity
            .as_ref()
            .unwrap()
            .value,
        -148.5,
        1e-9,
    );
    close(
        db.by_id("NO3-(aq)")
            .unwrap()
            .enthalpy
            .as_ref()
            .unwrap()
            .value,
        -207_360.0,
        0.001,
    );
    assert!(
        db.by_id("CaCO3(calcite)")
            .unwrap()
            .standard_state
            .contains("calcite")
    );
}

#[test]
fn m1_element_adapter_retains_values_categories_and_absence() {
    let e = ElementTable::builtin().unwrap();
    for symbol in ["H", "Na"] {
        let element = e.get(symbol).unwrap();
        let d = element.atomic_weight_datum().unwrap();
        assert_eq!(Some(d.value), element.atomic_weight);
        assert_eq!(d.source, element.source);
        assert_eq!(d.uncertainty, element.uncertainty);
        d.validate().unwrap();
    }
    assert_eq!(
        e.get("H")
            .unwrap()
            .atomic_weight_datum()
            .unwrap()
            .classification,
        Classification::Conventional
    );
    assert_eq!(
        e.get("Na")
            .unwrap()
            .atomic_weight_datum()
            .unwrap()
            .classification,
        Classification::Evaluated
    );
    assert!(e.get("Tc").unwrap().atomic_weight_datum().is_none());
}

#[test]
fn numeric_provenance_rejects_invalid_or_unspecified_conditions() {
    let mut datum = NumericDatum {
        value: -10.0,
        source: "test measured property".into(),
        classification: Classification::Empirical,
        uncertainty: Some(0.5),
        notes: None,
        validity: Validity {
            temperature_k: Some(Range {
                min: 290.0,
                max: 310.0,
            }),
            pressure_pa: Some(Range::point(100_000.0)),
            ionic_strength_mol_kg: Some(Range { min: 0.0, max: 0.1 }),
        },
    };
    for t in [290.0, 310.0] {
        assert_eq!(datum.at(at(t)).unwrap(), -10.0);
    }
    assert!(matches!(
        datum.at(at(310.001)),
        Err(ProvenanceError::OutsideValidity { .. })
    ));
    assert!(matches!(
        datum.at(Conditions {
            ionic_strength_mol_kg: None,
            ..at(298.15)
        }),
        Err(ProvenanceError::Unspecified(_))
    ));
    for t in [f64::NAN, f64::INFINITY, 0.0, -1.0] {
        assert!(datum.at(at(t)).is_err());
    }
    for p in [f64::NAN, f64::INFINITY, 0.0, -1.0] {
        assert!(
            datum
                .at(Conditions {
                    pressure: Pressure(p),
                    ..at(298.15)
                })
                .is_err()
        );
    }
    for i in [f64::NAN, f64::INFINITY, -1.0, 0.11] {
        assert!(
            datum
                .at(Conditions {
                    ionic_strength_mol_kg: Some(i),
                    ..at(298.15)
                })
                .is_err()
        );
    }
    datum.uncertainty = Some(-0.1);
    assert!(datum.validate().is_err());
    datum.uncertainty = None;
    datum.value = f64::NAN;
    assert!(datum.validate().is_err());
    datum.value = 1.0;
    datum.validity.temperature_k = Some(Range {
        min: 310.0,
        max: 290.0,
    });
    assert!(datum.validate().is_err());
}

#[test]
fn strong_acid_base_neutralization_releases_approximately_55_8_kj_per_mol() {
    let db = ThermoDatabase::builtin().unwrap();
    let r = reaction(&db, &[("H+(aq)", 1), ("OH-(aq)", 1)], &[("H2O(l)", 1)]);
    let result = db
        .reaction(&r, Conditions::standard(), TemperatureModel::Reference)
        .unwrap();
    close(result.delta_h_j_per_mol / 1000.0, -55.8, 0.05);
    close(result.delta_s_j_per_mol_k, 80.66, 1e-9);
    close(result.delta_g_j_per_mol, -79_884.779, 0.001);
    assert!(result.approximation_notes.is_none());
    let reverse = Reaction::new(r.products().to_vec(), r.reactants().to_vec()).unwrap();
    let reverse = db
        .reaction(
            &reverse,
            Conditions::standard(),
            TemperatureModel::Reference,
        )
        .unwrap();
    close(result.k * reverse.k, 1.0, 1e-14);
}

#[test]
fn phase_identity_changes_vaporization_enthalpy_and_entropy() {
    let db = ThermoDatabase::builtin().unwrap();
    let r = reaction(&db, &[("H2O(l)", 1)], &[("H2O(g)", 1)]);
    let a = db
        .reaction(&r, Conditions::standard(), TemperatureModel::Reference)
        .unwrap();
    close(a.delta_h_j_per_mol, 44_012.0, 0.001);
    close(a.delta_s_j_per_mol_k, 118.915, 1e-9);
    let twice = reaction(&db, &[("H2O(l)", 2)], &[("H2O(g)", 2)]);
    let b = db
        .reaction(&twice, Conditions::standard(), TemperatureModel::Reference)
        .unwrap();
    close(b.delta_h_j_per_mol, 2.0 * a.delta_h_j_per_mol, 0.001);
    close(b.ln_k, 2.0 * a.ln_k, 1e-12);
}

#[test]
fn thermochemical_kw_agcl_agree_and_cross_dataset_mineral_differences_are_retained() {
    let db = ThermoDatabase::builtin().unwrap();
    let equilibrium = EquilibriumDatabase::builtin().unwrap();
    let literature = |id: &str| {
        equilibrium
            .log10_k(id, Temperature(298.15), Pressure(100_000.0))
            .unwrap()
    };
    // Independent USGS MINTEQ/PHREEQC evaluated data, accessed 2026-10-27:
    // https://github.com/usgs-coupled-subtrees/phreeqc3-database/tree/a7414b402658942ec706e8f751ac0878229add67
    // minteq.v4.dat lines 534-541 (Kw), 11405-11408 (AgCl);
    // 11109-11112 (portlandite), 11093-11096 (brucite), acid reactions converted
    // to Ksp with the same evaluation's Kw. The 1 atm -> 1 bar approximation
    // is recorded by EquilibriumDatabase and is not a new pressure evaluation.
    // phreeqc.dat lines 964-968 (calcite), 1019-1023 (barite).
    // Tolerance is in log10 K, reflecting independent data/rounding, not solver residual.
    let cases = [
        (
            reaction(&db, &[("H2O(l)", 1)], &[("H+(aq)", 1), ("OH-(aq)", 1)]),
            "kw",
            0.003,
        ),
        (
            reaction(&db, &[("AgCl(s)", 1)], &[("Ag+(aq)", 1), ("Cl-(aq)", 1)]),
            "ksp_agcl",
            0.002,
        ),
    ];
    for (r, id, tolerance) in cases {
        let result = db
            .reaction(&r, Conditions::standard(), TemperatureModel::Reference)
            .unwrap();
        close(result.k.log10(), literature(id), tolerance);
    }
    // These independent evaluations differ materially. Assert the known signed
    // discrepancy explicitly instead of increasing an agreement tolerance or
    // modifying NBS values. Literature comes from the actual solver's dataset,
    // so changing that dataset requires revisiting this consistency check.
    let minerals = [
        (
            reaction(
                &db,
                &[("CaCO3(calcite)", 1)],
                &[("Ca2+(aq)", 1), ("CO3--(aq)", 1)],
            ),
            "ksp_calcite",
            0.138_059_563,
        ),
        (
            reaction(
                &db,
                &[("BaSO4(s)", 1)],
                &[("Ba2+(aq)", 1), ("SO4--(aq)", 1)],
            ),
            "ksp_baso4",
            -0.079_754_793,
        ),
        (
            reaction(
                &db,
                &[("Ca(OH)2(s)", 1)],
                &[("Ca2+(aq)", 1), ("OH-(aq)", 2)],
            ),
            "ksp_portlandite",
            -0.131_770_836,
        ),
        (
            reaction(
                &db,
                &[("Mg(OH)2(s)", 1)],
                &[("Mg2+(aq)", 1), ("OH-(aq)", 2)],
            ),
            "ksp_brucite",
            -0.084_013_709,
        ),
    ];
    for (r, id, expected_difference) in minerals {
        let result = db
            .reaction(&r, Conditions::standard(), TemperatureModel::Reference)
            .unwrap();
        let difference = result.k.log10() - literature(id);
        assert!(
            (difference - expected_difference).abs() < 1e-8,
            "{id}: expected NBS-minus-literature offset {expected_difference}, got {difference}"
        );
    }
}

#[test]
fn both_temperature_approximations_obey_vant_hoff_identity_locally() {
    let db = ThermoDatabase::builtin().unwrap();
    let r = reaction(&db, &[("AgCl(s)", 1)], &[("Ag+(aq)", 1), ("Cl-(aq)", 1)]);
    let reference = db
        .reaction(&r, at(298.15), TemperatureModel::Reference)
        .unwrap();
    let h = db
        .reaction(&r, at(303.15), TemperatureModel::ConstantEnthalpy)
        .unwrap();
    close(
        h.ln_k - reference.ln_k,
        -reference.delta_h_j_per_mol / GAS_CONSTANT_J_PER_MOL_K * (1.0 / 303.15 - 1.0 / 298.15),
        1e-12,
    );
    let cp = db
        .reaction(&r, at(303.15), TemperatureModel::ConstantHeatCapacity)
        .unwrap();
    // Independent component Cp sum: 21.8 - 136.4 - 50.79 = -165.39 J/(mol K).
    close(
        cp.delta_h_j_per_mol - reference.delta_h_j_per_mol,
        -165.39 * 5.0,
        1e-8,
    );
    close(
        cp.delta_s_j_per_mol_k - reference.delta_s_j_per_mol_k,
        -165.39 * (303.15_f64 / 298.15).ln(),
        1e-10,
    );
    for model in [
        TemperatureModel::ConstantEnthalpy,
        TemperatureModel::ConstantHeatCapacity,
    ] {
        let plus = db.reaction(&r, at(303.151), model).unwrap();
        let minus = db.reaction(&r, at(303.149), model).unwrap();
        let center = db.reaction(&r, at(303.15), model).unwrap();
        close(
            (plus.ln_k - minus.ln_k) / 0.002,
            center.delta_h_j_per_mol / (GAS_CONSTANT_J_PER_MOL_K * 303.15_f64.powi(2)),
            1e-9,
        );
        assert!(
            center
                .approximation_notes
                .as_ref()
                .unwrap()
                .contains("simplification")
        );
    }
}

#[test]
fn missing_properties_unbalanced_reactions_and_unsupported_states_are_errors() {
    let db = ThermoDatabase::builtin().unwrap();
    let r = reaction(
        &db,
        &[("CaCO3(calcite)", 1)],
        &[("Ca2+(aq)", 1), ("CO3--(aq)", 1)],
    );
    assert!(matches!(
        db.reaction(&r, at(303.15), TemperatureModel::ConstantHeatCapacity),
        Err(ThermoError::MissingProperty {
            property: "heat capacity",
            ..
        })
    ));
    db.reaction(&r, at(303.15), TemperatureModel::ConstantEnthalpy)
        .unwrap();
    for t in [288.149, 308.151, f64::NAN, f64::INFINITY, -1.0] {
        assert!(
            db.reaction(&r, at(t), TemperatureModel::ConstantEnthalpy)
                .is_err()
        );
    }
    assert!(
        db.reaction(&r, at(303.15), TemperatureModel::Reference)
            .is_err()
    );
    assert!(
        db.reaction(
            &r,
            Conditions {
                pressure: Pressure(101_325.0),
                ..at(298.15)
            },
            TemperatureModel::Reference
        )
        .is_err()
    );
    assert!(
        db.reaction(
            &r,
            Conditions {
                ionic_strength_mol_kg: Some(0.1),
                ..at(298.15)
            },
            TemperatureModel::Reference
        )
        .is_err()
    );
    let bad = reaction(&db, &[("H+(aq)", 1)], &[("H2O(l)", 1)]);
    assert!(matches!(
        db.reaction(&bad, at(298.15), TemperatureModel::Reference),
        Err(ThermoError::Reaction(_))
    ));
    let e = ElementTable::builtin().unwrap();
    let oxygen = Species::parse("O2", Phase::Gas, &e).unwrap();
    let hydrogen = Species::parse("H2", Phase::Gas, &e).unwrap();
    let missing = Reaction::new(
        vec![Term::new(hydrogen, 2), Term::new(oxygen, 1)],
        vec![Term::new(db.by_id("H2O(l)").unwrap().species.clone(), 2)],
    )
    .unwrap();
    assert!(matches!(
        db.reaction(&missing, at(298.15), TemperatureModel::Reference),
        Err(ThermoError::MissingSpecies(_))
    ));
}

#[test]
fn adiabatic_water_stream_mixing_conserves_enthalpy_and_has_expected_temperature() {
    let db = ThermoDatabase::builtin().unwrap();
    let cold = mixture(&db, &[("H2O(l)", 1.0)]);
    let warm = mixture(&db, &[("H2O(l)", 3.0)]);
    let output = mixture(&db, &[("H2O(l)", 4.0)]);
    let streams = [
        ThermalStream {
            mixture: &cold,
            conditions: at(293.15),
        },
        ThermalStream {
            mixture: &warm,
            conditions: at(303.15),
        },
    ];
    let t = adiabatic_temperature(&db, &streams, &output, Energy(0.0)).unwrap();
    close(t.0, 300.65, 1e-10);
    let incoming = mixture_enthalpy(&db, &cold, streams[0].conditions)
        .unwrap()
        .0
        + mixture_enthalpy(&db, &warm, streams[1].conditions)
            .unwrap()
            .0;
    let outgoing = mixture_enthalpy(&db, &output, at(t.0)).unwrap().0;
    close(outgoing, incoming, 1e-8);
    let heated = adiabatic_temperature(&db, &streams, &output, Energy(4.0 * 75.291)).unwrap();
    close(heated.0, t.0 + 1.0, 1e-10);
}

#[test]
fn adiabatic_neutralization_accounts_for_formation_and_sensible_enthalpy() {
    let db = ThermoDatabase::builtin().unwrap();
    // Standard partial-molar additivity is an explicit ideal-solution approximation.
    let initial = mixture(&db, &[("H2O(l)", 100.0), ("H+(aq)", 1.0), ("OH-(aq)", 1.0)]);
    let mut final_mix = initial.clone();
    let r = reaction(&db, &[("H+(aq)", 1), ("OH-(aq)", 1)], &[("H2O(l)", 1)]);
    final_mix.apply_extent(&r, AmountOfSubstance(1.0)).unwrap();
    let inlet = [ThermalStream {
        mixture: &initial,
        conditions: at(298.15),
    }];
    let t = adiabatic_temperature(&db, &inlet, &final_mix, Energy(0.0)).unwrap();
    close(t.0, 298.15 + 55_836.0 / (101.0 * 75.291), 1e-10);
    close(
        mixture_enthalpy(&db, &initial, at(298.15)).unwrap().0,
        mixture_enthalpy(&db, &final_mix, at(t.0)).unwrap().0,
        1e-7,
    );
    let before = initial.clone();
    adiabatic_temperature(&db, &inlet, &final_mix, Energy(0.0)).unwrap();
    assert_eq!(initial, before);
}

#[test]
fn energy_errors_do_not_hide_absent_cp_nonphysical_capacity_or_inventory_changes() {
    let db = ThermoDatabase::builtin().unwrap();
    let calcium = mixture(&db, &[("Ca2+(aq)", 1.0)]);
    mixture_enthalpy(&db, &calcium, at(298.15)).unwrap();
    assert!(matches!(
        mixture_enthalpy(&db, &calcium, at(299.15)),
        Err(ThermoError::MissingProperty { .. })
    ));
    assert!(mixture_heat_capacity(&db, &calcium, at(298.15)).is_err());
    let water = mixture(&db, &[("H2O(l)", 1.0)]);
    let stream = [ThermalStream {
        mixture: &water,
        conditions: at(298.15),
    }];
    assert!(matches!(
        adiabatic_temperature(&db, &[], &water, Energy(0.0)),
        Err(EnergyError::NoStreams)
    ));
    assert!(matches!(
        adiabatic_temperature(&db, &stream, &calcium, Energy(0.0)),
        Err(EnergyError::InventoryMismatch)
    ));
    assert!(adiabatic_temperature(&db, &stream, &water, Energy(f64::NAN)).is_err());
    assert!(adiabatic_temperature(&db, &stream, &water, Energy(1e9)).is_err());
    let salt = mixture(&db, &[("H+(aq)", 1.0), ("Cl-(aq)", 1.0)]);
    let stream = [ThermalStream {
        mixture: &salt,
        conditions: at(298.15),
    }];
    assert!(matches!(
        adiabatic_temperature(&db, &stream, &salt, Energy(0.0)),
        Err(EnergyError::NonpositiveHeatCapacity(_))
    ));
}

#[test]
fn identity_reaction_and_empty_inventory_still_enforce_model_validity() {
    let db = ThermoDatabase::builtin().unwrap();
    let identity = reaction(&db, &[("H2O(l)", 1)], &[("H2O(l)", 1)]);
    let empty = Mixture::new();
    close(
        db.reaction(&identity, at(298.15), TemperatureModel::Reference)
            .unwrap()
            .k,
        1.0,
        0.0,
    );
    close(
        mixture_enthalpy(&db, &empty, at(298.15)).unwrap().0,
        0.0,
        0.0,
    );
    for invalid in [
        Conditions {
            pressure: Pressure(200_000.0),
            ..at(298.15)
        },
        Conditions {
            ionic_strength_mol_kg: Some(0.1),
            ..at(298.15)
        },
        Conditions {
            ionic_strength_mol_kg: None,
            ..at(298.15)
        },
        at(308.151),
    ] {
        assert!(
            db.reaction(&identity, invalid, TemperatureModel::Reference)
                .is_err()
        );
        assert!(
            db.reaction(&identity, invalid, TemperatureModel::ConstantHeatCapacity)
                .is_err()
        );
        assert!(mixture_enthalpy(&db, &empty, invalid).is_err());
        assert!(mixture_heat_capacity(&db, &empty, invalid).is_err());
    }
}

#[test]
fn species_insertion_order_does_not_change_energy_bits() {
    let db = ThermoDatabase::builtin().unwrap();
    let a = mixture(
        &db,
        &[("H2O(l)", 1000.0), ("Na+(aq)", 1.0), ("Cl-(aq)", 1.0)],
    );
    let b = mixture(
        &db,
        &[("Cl-(aq)", 1.0), ("Na+(aq)", 1.0), ("H2O(l)", 1000.0)],
    );
    assert_eq!(
        mixture_enthalpy(&db, &a, at(299.15)).unwrap().0.to_bits(),
        mixture_enthalpy(&db, &b, at(299.15)).unwrap().0.to_bits()
    );
    assert_eq!(
        mixture_heat_capacity(&db, &a, at(299.15))
            .unwrap()
            .to_bits(),
        mixture_heat_capacity(&db, &b, at(299.15))
            .unwrap()
            .to_bits()
    );
}

#[test]
fn malformed_dataset_and_missing_h_s_are_explicit_errors() {
    let builtin = include_str!("../../../../data/thermo.toml");
    for bad in [
        builtin.replace("schema_version = 1", "schema_version = 99"),
        builtin.replacen("value = -285830.000", "value = nan", 1),
        builtin.replacen(
            "classification = \"evaluated\"",
            "classification = \"unknown\"",
            1,
        ),
        builtin.replacen("id = \"H2O(g)\"", "id = \"H2O(l)\"", 1),
        builtin.replacen("phase = \"l\"", "phase = \"plasma\"", 1),
    ] {
        assert!(ThermoDatabase::from_toml(&bad).is_err());
    }
    // Removing an absent property is legal schema, but cannot yield invented H/S.
    for (header, next, property) in [
        (
            "[species.enthalpy]",
            "[species.entropy]",
            "formation enthalpy",
        ),
        ("[species.entropy]", "[species.heat_capacity]", "entropy"),
    ] {
        let start = builtin.find(header).unwrap();
        let end = start + builtin[start..].find(next).unwrap();
        let changed = format!("{}{}", &builtin[..start], &builtin[end..]);
        let db = ThermoDatabase::from_toml(&changed).unwrap();
        let r = reaction(&db, &[("H2O(l)", 1)], &[("H2O(g)", 1)]);
        assert!(
            matches!(db.reaction(&r, at(298.15), TemperatureModel::Reference), Err(ThermoError::MissingProperty { property: p, .. }) if p == property)
        );
    }
}
