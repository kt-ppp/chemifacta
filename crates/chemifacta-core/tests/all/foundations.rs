use std::collections::BTreeMap;

use chemifacta_core::{
    element::{ElementTable, WeightClassification},
    formula::{Formula, MolarMassError},
    mixture::{Mixture, MixtureError},
    reaction::{Reaction, ReactionError, Term},
    species::{Phase, Species},
    units::*,
};

type FormulaCase<'a> = (&'a str, &'a [(&'a str, u32)], i32);

fn table() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn species(formula: &str, phase: Phase, elements: &ElementTable) -> Species {
    Species::parse(formula, phase, elements).unwrap()
}

fn water_reaction(elements: &ElementTable) -> Reaction {
    Reaction::new(
        vec![
            Term::new(species("H2", Phase::Gas, elements), 2),
            Term::new(species("O2", Phase::Gas, elements), 1),
        ],
        vec![Term::new(species("H2O", Phase::Liquid, elements), 2)],
    )
    .unwrap()
}

#[test]
fn all_118_element_identities_are_complete_and_unique() {
    let table = table();
    let symbols = "H He Li Be B C N O F Ne Na Mg Al Si P S Cl Ar K Ca Sc Ti V Cr Mn Fe Co Ni Cu Zn Ga Ge As Se Br Kr Rb Sr Y Zr Nb Mo Tc Ru Rh Pd Ag Cd In Sn Sb Te I Xe Cs Ba La Ce Pr Nd Pm Sm Eu Gd Tb Dy Ho Er Tm Yb Lu Hf Ta W Re Os Ir Pt Au Hg Tl Pb Bi Po At Rn Fr Ra Ac Th Pa U Np Pu Am Cm Bk Cf Es Fm Md No Lr Rf Db Sg Bh Hs Mt Ds Rg Cn Nh Fl Mc Lv Ts Og";
    assert_eq!(table.iter().count(), 118);
    for (i, symbol) in symbols.split_whitespace().enumerate() {
        let e = table.get(symbol).unwrap();
        assert_eq!(usize::from(e.atomic_number), i + 1);
        assert_eq!(table.by_atomic_number(e.atomic_number), Some(e));
        assert!(!e.name.is_empty());
        assert!(e.source.starts_with("https://ciaaw.org/"));
    }
    assert!(table.by_atomic_number(0).is_none());
    assert!(table.get("Xx").is_none());
}

#[test]
fn ciaaw_categories_and_2024_revisions_are_preserved() {
    let table = table();
    let conventional = "H Li B C N O Mg Si S Cl Ar Br Tl Pb";
    for e in table.iter() {
        if conventional.split_whitespace().any(|s| s == e.symbol) {
            assert_eq!(e.classification, WeightClassification::Conventional);
            assert!(e.notes.as_ref().unwrap().contains("interval"));
        }
        match e.classification {
            WeightClassification::Undefined => {
                assert!(e.atomic_weight.is_none());
                assert!(e.uncertainty.is_none());
            }
            _ => {
                assert!(e.atomic_weight.unwrap() > 0.0);
                assert!(e.uncertainty.unwrap() > 0.0);
            }
        }
    }
    assert_eq!(
        table.iter().filter(|e| e.atomic_weight.is_some()).count(),
        84
    );
    assert_eq!(table.get("Zr").unwrap().atomic_weight, Some(91.222));
    assert_eq!(table.get("Gd").unwrap().atomic_weight, Some(157.25));
    assert_eq!(table.get("Lu").unwrap().atomic_weight, Some(174.97));
    for symbol in ["Bi", "Th", "Pa", "U"] {
        assert!(table.get(symbol).unwrap().atomic_weight.is_some());
    }
    for symbol in ["Tc", "Pm", "Po", "Og"] {
        assert_eq!(
            table.get(symbol).unwrap().classification,
            WeightClassification::Undefined
        );
    }
}

#[test]
fn malformed_element_data_is_rejected() {
    let builtin = include_str!("../../../../data/elements.toml");
    for input in [
        "not toml".to_owned(),
        builtin.replace("schema_version = 1", "schema_version = 999"),
        builtin.replacen("atomic_number = 2", "atomic_number = 1", 1),
        builtin.replacen("atomic_weight = 1.0080", "atomic_weight = nan", 1),
        builtin.replacen("uncertainty = 0.0002", "uncertainty = -1.0", 1),
        builtin.replacen("symbol = \"He\"", "symbol = \"H\"", 1),
        builtin.replacen(
            "classification = \"undefined\"",
            "classification = \"measured\"",
            1,
        ),
        builtin.replacen(
            "classification = \"conventional\"",
            "classification = \"invented\"",
            1,
        ),
        format!("{builtin}\nunexpected_key = true"),
    ] {
        assert!(ElementTable::from_toml(&input).is_err());
    }
    let truncated = builtin
        .split("[[elements]]")
        .take(118)
        .collect::<Vec<_>>()
        .join("[[elements]]");
    assert!(ElementTable::from_toml(&truncated).is_err());
}

#[test]
fn known_molar_masses_match_in_grams_per_mole() {
    let table = table();
    // Absolute tolerances in g/mol: rounding targets from the M1 specification.
    for (input, expected, tolerance) in [
        ("H2O", 18.015, 0.001),
        ("NaCl", 58.44, 0.01),
        ("CuSO4·5H2O", 249.68, 0.01),
    ] {
        let actual = Formula::parse(input, &table)
            .unwrap()
            .molar_mass(&table)
            .unwrap()
            .0
            * 1000.0;
        assert!((actual - expected).abs() < tolerance, "{input}: {actual}");
    }
}

#[test]
fn undefined_atomic_weights_are_not_isotope_mass_numbers() {
    let table = table();
    for input in ["Tc", "Pm2O3", "Og"] {
        assert!(matches!(
            Formula::parse(input, &table).unwrap().molar_mass(&table),
            Err(MolarMassError::UndefinedAtomicWeight(_))
        ));
    }
}

#[test]
fn formula_parser_handles_groups_hydrates_and_ions() {
    let table = table();
    let cases: &[FormulaCase<'_>] = &[
        ("H2O", &[("H", 2), ("O", 1)], 0),
        ("NaCl", &[("Na", 1), ("Cl", 1)], 0),
        ("Ca(OH)2", &[("Ca", 1), ("O", 2), ("H", 2)], 0),
        ("CuSO4·5H2O", &[("Cu", 1), ("S", 1), ("O", 9), ("H", 10)], 0),
        ("CuSO4.5H2O", &[("Cu", 1), ("S", 1), ("O", 9), ("H", 10)], 0),
        ("[Fe(CN)6]4-", &[("Fe", 1), ("C", 6), ("N", 6)], -4),
        ("SO4^2-", &[("S", 1), ("O", 4)], -2),
        ("Na+", &[("Na", 1)], 1),
        ("Fe^3+", &[("Fe", 1)], 3),
        ("NH4+", &[("N", 1), ("H", 4)], 1),
        (
            "K4[ON(SO3)2]2",
            &[("K", 4), ("O", 14), ("N", 2), ("S", 4)],
            0,
        ),
        (" H2O ", &[("H", 2), ("O", 1)], 0),
    ];
    for (input, counts, charge) in cases {
        let formula = Formula::parse(input, &table).unwrap();
        let expected: BTreeMap<_, _> = counts.iter().map(|(s, n)| (s.to_string(), *n)).collect();
        assert_eq!(formula.composition(), &expected, "{input}");
        assert_eq!(formula.charge_number(), *charge, "{input}");
    }
}

#[test]
fn invalid_formulas_return_useful_errors() {
    let table = table();
    for input in [
        "",
        " ",
        "2H2O",
        "h2O",
        "Xx2",
        "H0",
        "H01",
        "H-2",
        "H2 O",
        "H₂O",
        "Ca(OH",
        "Ca(OH]2",
        "Ca)OH(",
        "()",
        "[]",
        ".H2O",
        "H2O.",
        "H2O··H2O",
        "H2O·0H2O",
        "H2O·05H2O",
        "H2O·5",
        "H2O/",
        "H2O(g)",
        "Na++",
        "Na+-",
        "SO4^2",
        "SO4^0-",
        "SO4^02-",
        "SO4^^2-",
        "Fe^2147483648+",
        "[Fe]0-",
        "^+",
        "+",
        "H^²+",
        "D2O",
        "H2\0O",
        "Hé",
        "🧪",
    ] {
        let err = Formula::parse(input, &table).expect_err(input);
        assert!(!err.message.is_empty(), "{input}");
        assert!(err.position <= input.trim().len(), "{input}: {err}");
    }
}

#[test]
fn parser_checks_integer_overflow_and_resource_limits() {
    let table = table();
    for input in [
        "H4294967296".to_owned(),
        "H4294967295H".to_owned(),
        "(H4294967295)2".to_owned(),
        "H2O·4294967295H2O".to_owned(),
        format!("{}H{}", "(".repeat(33), ")".repeat(33)),
        "H".repeat(4097),
    ] {
        assert!(Formula::parse(&input, &table).is_err(), "{input}");
    }
    assert!(Formula::parse("H4294967295", &table).is_ok());
    assert!(Formula::parse(&format!("{}H{}", "(".repeat(32), ")".repeat(32)), &table).is_ok());
}

#[test]
fn canonical_composition_and_charge_disambiguation_are_explicit() {
    let table = table();
    assert_eq!(
        Formula::parse("OH2", &table).unwrap(),
        Formula::parse("H2O", &table).unwrap()
    );
    assert_eq!(
        Formula::parse("CuSO4·5H2O", &table).unwrap(),
        Formula::parse("CuSO4.5H2O", &table).unwrap()
    );
    let subscript = Formula::parse("Fe3+", &table).unwrap();
    assert_eq!(subscript.composition()["Fe"], 3);
    assert_eq!(subscript.charge_number(), 1);
    let charged = Formula::parse("Fe^3+", &table).unwrap();
    assert_eq!(charged.composition()["Fe"], 1);
    assert_eq!(charged.charge_number(), 3);
}

#[test]
fn phase_identity_is_separate_from_composition() {
    let table = table();
    for (text, phase) in [
        ("s", Phase::Solid),
        ("l", Phase::Liquid),
        ("g", Phase::Gas),
        ("aq", Phase::Aqueous),
    ] {
        assert_eq!(text.parse::<Phase>().unwrap(), phase);
        assert_eq!(phase.to_string(), text);
    }
    assert!("plasma".parse::<Phase>().is_err());
    let liquid = species("H2O", Phase::Liquid, &table);
    let gas = species("H2O", Phase::Gas, &table);
    assert_ne!(liquid, gas);
    assert_eq!(liquid.phase(), Phase::Liquid);
}

#[test]
fn units_keep_si_values_and_explicit_dimension_changes() {
    macro_rules! check {
        ($($type:ident),*) => {$(
            assert_eq!(($type(2.0) + $type(3.0) - $type(1.0)).0, 4.0);
            assert_eq!((2.0 * $type(3.0) / 2.0).0, 3.0);
            let mut amount = $type(2.0);
            amount += $type(3.0);
            amount -= $type(1.0);
            assert_eq!(amount.0, 4.0);
        )*};
    }
    check!(
        AmountOfSubstance,
        Mass,
        Temperature,
        Pressure,
        Energy,
        Volume,
        Charge,
        MolarMass
    );
    assert_eq!(
        mass_from_amount(AmountOfSubstance(2.0), MolarMass(0.018)),
        Mass(0.036)
    );
    assert_eq!(
        charge_from_amount(AmountOfSubstance(1.0), -1),
        Charge(-FARADAY_CONSTANT_C_PER_MOL)
    );
}

#[test]
fn balanced_reactions_include_molecular_ionic_and_decomposition_cases() {
    let table = table();
    water_reaction(&table).validate_balance().unwrap();
    for (left, right) in [
        (
            vec![("Ag+", Phase::Aqueous), ("Cl-", Phase::Aqueous)],
            vec![("AgCl", Phase::Solid)],
        ),
        (
            vec![("CaCO3", Phase::Solid)],
            vec![("CaO", Phase::Solid), ("CO2", Phase::Gas)],
        ),
    ] {
        Reaction::new(
            left.into_iter()
                .map(|(f, p)| Term::new(species(f, p, &table), 1))
                .collect(),
            right
                .into_iter()
                .map(|(f, p)| Term::new(species(f, p, &table), 1))
                .collect(),
        )
        .unwrap()
        .validate_balance()
        .unwrap();
    }
}

#[test]
fn elemental_and_charge_imbalance_errors_have_exact_deltas() {
    let table = table();
    let bad = Reaction::new(
        vec![
            Term::new(species("H2", Phase::Gas, &table), 1),
            Term::new(species("O2", Phase::Gas, &table), 1),
        ],
        vec![Term::new(species("H2O", Phase::Liquid, &table), 1)],
    )
    .unwrap();
    assert_eq!(
        bad.validate_balance(),
        Err(ReactionError::Unbalanced {
            elements: BTreeMap::from([("O".to_owned(), -1)]),
            charge: 0,
        })
    );
    let charged = Reaction::new(
        vec![Term::new(species("Fe^3+", Phase::Aqueous, &table), 1)],
        vec![Term::new(species("Fe^2+", Phase::Aqueous, &table), 1)],
    )
    .unwrap();
    assert_eq!(
        charged.validate_balance(),
        Err(ReactionError::Unbalanced {
            elements: BTreeMap::new(),
            charge: -1,
        })
    );
}

#[test]
fn invalid_reaction_structure_is_rejected() {
    let table = table();
    let h = species("H2", Phase::Gas, &table);
    assert_eq!(
        Reaction::new(vec![], vec![Term::new(h.clone(), 1)]),
        Err(ReactionError::EmptySide)
    );
    assert_eq!(
        Reaction::new(vec![Term::new(h.clone(), 0)], vec![Term::new(h, 1)]),
        Err(ReactionError::ZeroCoefficient {
            side: "reactants",
            index: 0
        })
    );
}

#[test]
fn limiting_reagent_and_exact_maximum_extent() {
    let table = table();
    let reaction = water_reaction(&table);
    let h = species("H2", Phase::Gas, &table);
    let o = species("O2", Phase::Gas, &table);
    let water = species("H2O", Phase::Liquid, &table);
    let mut mixture = Mixture::new();
    mixture
        .set_amount(h.clone(), AmountOfSubstance(3.0))
        .unwrap();
    mixture
        .set_amount(o.clone(), AmountOfSubstance(2.0))
        .unwrap();
    assert_eq!(
        mixture.max_extent(&reaction).unwrap(),
        Some(AmountOfSubstance(1.5))
    );
    mixture
        .apply_extent(&reaction, AmountOfSubstance(1.5))
        .unwrap();
    assert_eq!(mixture.amount(&h), AmountOfSubstance(0.0));
    assert_eq!(mixture.amount(&o), AmountOfSubstance(0.5));
    assert_eq!(mixture.amount(&water), AmountOfSubstance(3.0));
    assert!(!mixture.amounts().contains_key(&h));
}

#[test]
fn missing_reactants_give_zero_maximum() {
    let table = table();
    let reaction = water_reaction(&table);
    let mut mixture = Mixture::new();
    assert_eq!(
        mixture.max_extent(&reaction).unwrap(),
        Some(AmountOfSubstance(0.0))
    );
    assert!(matches!(
        mixture.apply_extent(&reaction, AmountOfSubstance(0.1)),
        Err(MixtureError::ExtentExceeded { .. })
    ));
    mixture
        .apply_extent(&reaction, AmountOfSubstance(0.0))
        .unwrap();
    assert!(mixture.amounts().is_empty());
}

#[test]
fn invalid_amounts_extents_and_overdraw_are_transactional() {
    let table = table();
    let reaction = water_reaction(&table);
    let h = species("H2", Phase::Gas, &table);
    let mut mixture = Mixture::new();
    mixture
        .set_amount(h.clone(), AmountOfSubstance(1.0))
        .unwrap();
    let before = mixture.clone();
    for value in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(
            mixture
                .set_amount(h.clone(), AmountOfSubstance(value))
                .is_err()
        );
        assert!(matches!(
            mixture.apply_extent(&reaction, AmountOfSubstance(value)),
            Err(MixtureError::InvalidExtent(_))
        ));
        assert_eq!(mixture, before);
    }
    assert!(matches!(
        mixture.apply_extent(&reaction, AmountOfSubstance(0.6)),
        Err(MixtureError::ExtentExceeded { .. })
    ));
    assert_eq!(mixture, before);
}

#[test]
fn unbalanced_reaction_cannot_modify_a_mixture() {
    let table = table();
    let h = species("H2", Phase::Gas, &table);
    let bad = Reaction::new(
        vec![Term::new(h.clone(), 1)],
        vec![Term::new(species("H2O", Phase::Liquid, &table), 1)],
    )
    .unwrap();
    let mut mixture = Mixture::new();
    mixture.set_amount(h, AmountOfSubstance(1.0)).unwrap();
    let before = mixture.clone();
    assert!(matches!(
        mixture.max_extent(&bad),
        Err(MixtureError::Reaction(_))
    ));
    assert!(matches!(
        mixture.apply_extent(&bad, AmountOfSubstance(0.5)),
        Err(MixtureError::Reaction(_))
    ));
    assert_eq!(mixture, before);
}

#[test]
fn totals_use_atom_moles_kg_and_coulombs() {
    let table = table();
    let mut mixture = Mixture::new();
    mixture
        .set_amount(
            species("H2O", Phase::Liquid, &table),
            AmountOfSubstance(2.0),
        )
        .unwrap();
    mixture
        .set_amount(
            species("Na+", Phase::Aqueous, &table),
            AmountOfSubstance(0.5),
        )
        .unwrap();
    assert_eq!(
        mixture.element_amounts().unwrap(),
        BTreeMap::from([
            ("H".to_owned(), AmountOfSubstance(4.0)),
            ("O".to_owned(), AmountOfSubstance(2.0)),
            ("Na".to_owned(), AmountOfSubstance(0.5)),
        ])
    );
    assert!((mixture.total_mass(&table).unwrap().0 - 0.047525).abs() < 1e-14);
    assert_eq!(
        mixture.total_charge().unwrap(),
        Charge(0.5 * FARADAY_CONSTANT_C_PER_MOL)
    );
}

#[test]
fn mass_error_does_not_prevent_composition_and_charge_totals() {
    let table = table();
    let mut mixture = Mixture::new();
    mixture
        .set_amount(
            species("Tc+", Phase::Aqueous, &table),
            AmountOfSubstance(1.0),
        )
        .unwrap();
    assert!(matches!(
        mixture.total_mass(&table),
        Err(MixtureError::MolarMass(
            MolarMassError::UndefinedAtomicWeight(_)
        ))
    ));
    assert_eq!(
        mixture.element_amounts().unwrap()["Tc"],
        AmountOfSubstance(1.0)
    );
    assert_eq!(
        mixture.total_charge().unwrap(),
        Charge(FARADAY_CONSTANT_C_PER_MOL)
    );
}

#[test]
fn repeated_terms_and_spectators_are_aggregated_as_net_coefficients() {
    let table = table();
    let h = species("H2", Phase::Gas, &table);
    let o = species("O2", Phase::Gas, &table);
    let water = species("H2O", Phase::Liquid, &table);
    let catalyst = species("Pt", Phase::Solid, &table);
    let reaction = Reaction::new(
        vec![
            Term::new(h.clone(), 1),
            Term::new(h.clone(), 1),
            Term::new(o.clone(), 1),
            Term::new(catalyst.clone(), 1),
        ],
        vec![Term::new(water.clone(), 2), Term::new(catalyst, 1)],
    )
    .unwrap();
    assert_eq!(
        reaction.net_stoichiometry().unwrap(),
        BTreeMap::from([(h.clone(), -2), (o.clone(), -1), (water, 2)])
    );
    let mut mixture = Mixture::new();
    mixture.set_amount(h, AmountOfSubstance(1.0)).unwrap();
    mixture.set_amount(o, AmountOfSubstance(1.0)).unwrap();
    assert_eq!(
        mixture.max_extent(&reaction).unwrap(),
        Some(AmountOfSubstance(0.5))
    );
    mixture
        .apply_extent(&reaction, AmountOfSubstance(0.5))
        .unwrap();
}

#[test]
fn identity_reaction_has_no_net_consumption() {
    let table = table();
    let water = species("H2O", Phase::Liquid, &table);
    let reaction =
        Reaction::new(vec![Term::new(water.clone(), 1)], vec![Term::new(water, 1)]).unwrap();
    let mut mixture = Mixture::new();
    assert_eq!(mixture.max_extent(&reaction).unwrap(), None);
    mixture
        .apply_extent(&reaction, AmountOfSubstance(f64::MAX))
        .unwrap();
    assert!(mixture.amounts().is_empty());
}

#[test]
fn overflow_in_any_update_leaves_all_inventory_unchanged() {
    let table = table();
    let reaction = water_reaction(&table);
    let mut mixture = Mixture::new();
    for (formula, phase) in [
        ("H2", Phase::Gas),
        ("O2", Phase::Gas),
        ("H2O", Phase::Liquid),
    ] {
        mixture
            .set_amount(species(formula, phase, &table), AmountOfSubstance(f64::MAX))
            .unwrap();
    }
    let before = mixture.clone();
    assert!(matches!(
        mixture.apply_extent(&reaction, AmountOfSubstance(f64::MAX / 2.0)),
        Err(MixtureError::NumericRange(_))
    ));
    assert_eq!(mixture, before);
    assert!(mixture.element_amounts().is_err());
}

#[test]
fn maximum_roundoff_never_leaves_negative_amounts_and_overdraw_is_strict() {
    let table = table();
    let water = species("H2O", Phase::Liquid, &table);
    let vapor = species("H2O", Phase::Gas, &table);
    let reaction =
        Reaction::new(vec![Term::new(water.clone(), 3)], vec![Term::new(vapor, 3)]).unwrap();
    for amount in [0.1, 0.3, 1e-200, 1e200] {
        let mut mixture = Mixture::new();
        mixture
            .set_amount(water.clone(), AmountOfSubstance(amount))
            .unwrap();
        let maximum = mixture.max_extent(&reaction).unwrap().unwrap();
        let above = f64::from_bits(maximum.0.to_bits() + 1);
        assert!(
            mixture
                .apply_extent(&reaction, AmountOfSubstance(above))
                .is_err()
        );
        mixture.apply_extent(&reaction, maximum).unwrap();
        assert!(mixture.amounts().values().all(|n| n.0 >= 0.0));
    }
}
