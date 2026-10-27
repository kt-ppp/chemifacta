use chemifacta_core::{
    aqueous::{
        ActivityModel, AqueousError, AqueousInput, AqueousResult, EquilibriumWarning,
        SolverOptions, davies_log10_gamma, equilibrate,
    },
    element::ElementTable,
    equilibrium::{EquilibriumDataError, EquilibriumDatabase},
    species::{Phase, Species},
    units::{AmountOfSubstance, Pressure, Temperature, Volume},
};

fn species(formula: &str, phase: Phase, e: &ElementTable) -> Species {
    Species::parse(formula, phase, e).unwrap()
}

fn add(input: &mut AqueousInput, e: &ElementTable, formula: &str, phase: Phase, mol: f64) {
    let s = species(formula, phase, e);
    let amount = input.inventory.amount(&s).0 + mol;
    input
        .inventory
        .set_amount(s, AmountOfSubstance(amount))
        .unwrap();
}

fn setup() -> (ElementTable, EquilibriumDatabase, AqueousInput) {
    let e = ElementTable::builtin().unwrap();
    let db = EquilibriumDatabase::builtin().unwrap();
    let input = AqueousInput::water(Volume(0.001), &e).unwrap();
    (e, db, input)
}

fn solve(input: &AqueousInput, db: &EquilibriumDatabase, e: &ElementTable) -> AqueousResult {
    equilibrate(input, db, e, &SolverOptions::default()).unwrap()
}

fn close(actual: f64, expected: f64, absolute: f64) {
    assert!(
        (actual - expected).abs() <= absolute,
        "{actual} vs {expected}, tolerance {absolute}"
    );
}

fn conserved(input: &AqueousInput, result: &AqueousResult) {
    let before = input.inventory.element_amounts().unwrap();
    let after = result.inventory.element_amounts().unwrap();
    for (element, amount) in before {
        close(after[&element].0, amount.0, 1e-10 + amount.0.abs() * 2e-10);
    }
    close(
        result.inventory.total_charge().unwrap().0,
        input.inventory.total_charge().unwrap().0,
        2e-7,
    );
}

#[test]
fn pure_water_and_strong_acid() {
    let (e, db, mut input) = setup();
    let result = solve(&input, &db, &e);
    close(result.ph, 7.0, 0.002);
    conserved(&input, &result);
    add(&mut input, &e, "H+", Phase::Aqueous, 0.010);
    add(&mut input, &e, "Cl-", Phase::Aqueous, 0.010);
    let result = solve(&input, &db, &e);
    close(result.ph, 2.0, 1e-6);
    conserved(&input, &result);
}

#[test]
fn acetic_acid_and_equal_buffer() {
    let (e, db, mut input) = setup();
    add(&mut input, &e, "C2H4O2", Phase::Aqueous, 0.10);
    let result = solve(&input, &db, &e);
    close(result.ph, 2.88, 0.01);
    conserved(&input, &result);
    add(&mut input, &e, "C2H3O2-", Phase::Aqueous, 0.10);
    add(&mut input, &e, "Na+", Phase::Aqueous, 0.10);
    let result = solve(&input, &db, &e);
    close(result.ph, 4.757, 0.001);
    conserved(&input, &result);
}

#[test]
fn ammonia_and_polyprotic_carbonate() {
    let (e, db, mut input) = setup();
    add(&mut input, &e, "NH3", Phase::Aqueous, 0.10);
    let result = solve(&input, &db, &e);
    close(result.ph, 11.1, 0.05);
    conserved(&input, &result);
    let mut input = AqueousInput::water(Volume(0.001), &e).unwrap();
    add(&mut input, &e, "Na+", Phase::Aqueous, 0.01);
    add(&mut input, &e, "HCO3-", Phase::Aqueous, 0.01);
    let result = solve(&input, &db, &e);
    close(result.ph, (6.352 + 10.329) / 2.0, 0.03);
    let a = |f| result.activities[&species(f, Phase::Aqueous, &e)];
    close((a("H+") * a("HCO3-") / a("CO2")).log10(), -6.352, 1e-10);
    close((a("H+") * a("CO3^2-") / a("HCO3-")).log10(), -10.329, 1e-10);
    conserved(&input, &result);
}

#[test]
fn agcl_dissolution_precipitation_and_complete_disappearance() {
    let (e, db, mut input) = setup();
    add(&mut input, &e, "AgCl", Phase::Solid, 0.01);
    let result = solve(&input, &db, &e);
    let silver = species("Ag+", Phase::Aqueous, &e);
    close(result.concentrations_mol_per_litre[&silver], 1.3e-5, 5e-7);
    close(result.saturation_indices["ksp_agcl"], 0.0, 1e-9);
    conserved(&input, &result);
    let mut input = AqueousInput::water(Volume(0.001), &e).unwrap();
    add(&mut input, &e, "Ag+", Phase::Aqueous, 0.001);
    add(&mut input, &e, "NO3-", Phase::Aqueous, 0.001);
    add(&mut input, &e, "Na+", Phase::Aqueous, 0.002);
    add(&mut input, &e, "Cl-", Phase::Aqueous, 0.002);
    let result = solve(&input, &db, &e);
    let ksp = 10.0_f64.powf(-9.75);
    let dissolved = 2.0 * ksp / ((0.001_f64.powi(2) + 4.0 * ksp).sqrt() + 0.001);
    close(
        result
            .inventory
            .amount(&species("AgCl", Phase::Solid, &e))
            .0,
        0.001 - dissolved,
        1e-11,
    );
    conserved(&input, &result);
    let mut input = AqueousInput::water(Volume(0.001), &e).unwrap();
    add(&mut input, &e, "AgCl", Phase::Solid, 1e-8);
    let result = solve(&input, &db, &e);
    close(
        result
            .inventory
            .amount(&species("AgCl", Phase::Solid, &e))
            .0,
        0.0,
        0.0,
    );
    close(result.concentrations_mol_per_litre[&silver], 1e-8, 1e-18);
    assert!(result.saturation_indices["ksp_agcl"] < 0.0);
}

#[test]
fn barite_calcite_and_hydroxide_solid_equilibria() {
    let (e, db, mut input) = setup();
    for (f, n) in [
        ("Ba^2+", 0.001),
        ("Cl-", 0.002),
        ("Na+", 0.002),
        ("SO4^2-", 0.001),
    ] {
        add(&mut input, &e, f, Phase::Aqueous, n);
    }
    let result = solve(&input, &db, &e);
    close(
        result
            .inventory
            .amount(&species("BaSO4", Phase::Solid, &e))
            .0,
        0.001 - 10.0_f64.powf(db.get("ksp_baso4").unwrap().log10_k.value / 2.0),
        2e-8,
    );
    conserved(&input, &result);
    for (f, id) in [
        ("CaCO3", "ksp_calcite"),
        ("Ca(OH)2", "ksp_portlandite"),
        ("Mg(OH)2", "ksp_brucite"),
    ] {
        let mut input = AqueousInput::water(Volume(0.001), &e).unwrap();
        add(&mut input, &e, f, Phase::Solid, 0.1);
        let result = solve(&input, &db, &e);
        close(result.saturation_indices[id], 0.0, 1e-8);
        assert!(result.inventory.amount(&species(f, Phase::Solid, &e)).0 > 0.0);
        conserved(&input, &result);
    }
}

#[test]
fn davies_activity_and_range_warning() {
    close(davies_log10_gamma(1, 0.1).unwrap(), -0.107018814, 1e-8);
    assert!(davies_log10_gamma(1, -0.1).is_err());
    let (e, db, mut input) = setup();
    add(&mut input, &e, "H+", Phase::Aqueous, 0.01);
    add(&mut input, &e, "Cl-", Phase::Aqueous, 0.01);
    let options = SolverOptions {
        activity_model: ActivityModel::Davies,
        ..SolverOptions::default()
    };
    let result = equilibrate(&input, &db, &e, &options).unwrap();
    close(result.ph, 2.0447, 0.001);
    conserved(&input, &result);
    add(&mut input, &e, "Na+", Phase::Aqueous, 0.75);
    add(&mut input, &e, "Cl-", Phase::Aqueous, 0.75);
    let result = equilibrate(&input, &db, &e, &options).unwrap();
    assert!(
        result
            .warnings
            .iter()
            .any(|w| matches!(w, EquilibriumWarning::DaviesOutsideRange { .. }))
    );
    conserved(&input, &result);
}

#[test]
fn data_missing_out_of_range_and_nonconvergence_are_errors() {
    let (e, db, mut input) = setup();
    input.temperature = Temperature(300.0);
    assert!(matches!(
        equilibrate(&input, &db, &e, &SolverOptions::default()),
        Err(AqueousError::OutsideRange)
    ));
    input.temperature = Temperature(298.15);
    assert!(matches!(
        equilibrate(
            &input,
            &db,
            &e,
            &SolverOptions {
                max_iterations: 0,
                ..SolverOptions::default()
            }
        ),
        Err(AqueousError::NonConvergence(_))
    ));
    let empty = EquilibriumDatabase::from_toml("schema_version=1\nconstants=[]").unwrap();
    assert!(matches!(
        equilibrate(&input, &empty, &e, &SolverOptions::default()),
        Err(AqueousError::MissingConstant(_))
    ));
    assert!(matches!(
        db.log10_k("missing", Temperature(298.15), Pressure(100000.0)),
        Err(EquilibriumDataError::Missing(_))
    ));
    assert!(
        db.log10_k("kw", Temperature(300.0), Pressure(100000.0))
            .is_err()
    );
    assert!(AqueousInput::water(Volume(f64::NAN), &e).is_err());
    add(&mut input, &e, "H+", Phase::Aqueous, 0.01);
    assert!(matches!(
        equilibrate(&input, &db, &e, &SolverOptions::default()),
        Err(AqueousError::InvalidInput(_))
    ));
    let mut input = AqueousInput::water(Volume(0.001), &e).unwrap();
    add(&mut input, &e, "H2", Phase::Gas, 0.01);
    assert!(matches!(
        equilibrate(&input, &db, &e, &SolverOptions::default()),
        Err(AqueousError::UnsupportedSpecies(_))
    ));
}

#[test]
fn fixed_seed_random_compositions_conserve_all_elements_and_charge() {
    let (e, db, _) = setup();
    let mut seed = 0x8e479ba1c052d763_u64;
    let mut next = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        10.0_f64.powf(-5.0 + 3.0 * ((seed >> 11) as f64 / (1_u64 << 53) as f64))
    };
    for case in 0..160 {
        let mut input = AqueousInput::water(Volume(0.001), &e).unwrap();
        for (cation, anion, zc, za) in [
            ("Na+", "Cl-", 1.0, 1.0),
            ("Ba^2+", "SO4^2-", 2.0, 2.0),
            ("Ag+", "NO3-", 1.0, 1.0),
            ("Ca^2+", "HCO3-", 2.0, 1.0),
        ] {
            let n = next();
            add(&mut input, &e, cation, Phase::Aqueous, n);
            add(&mut input, &e, anion, Phase::Aqueous, n * zc / za);
        }
        add(&mut input, &e, "C2H4O2", Phase::Aqueous, next());
        add(&mut input, &e, "NH3", Phase::Aqueous, next());
        if case % 2 == 0 {
            let n = next();
            add(&mut input, &e, "H+", Phase::Aqueous, n);
            add(&mut input, &e, "Cl-", Phase::Aqueous, n);
        } else {
            let n = next();
            add(&mut input, &e, "Na+", Phase::Aqueous, n);
            add(&mut input, &e, "OH-", Phase::Aqueous, n);
        }
        let result = equilibrate(&input, &db, &e, &SolverOptions::default())
            .unwrap_or_else(|err| panic!("case {case}: {err}"));
        conserved(&input, &result);
        assert!(
            result
                .inventory
                .amounts()
                .values()
                .all(|v| v.0 >= 0.0 && v.0.is_finite())
        );
    }
}

#[test]
fn same_input_is_bit_reproducible_including_davies_and_solids() {
    let (e, db, mut input) = setup();
    for (f, n) in [
        ("Na+", 0.01),
        ("Cl-", 0.01),
        ("Ag+", 0.001),
        ("NO3-", 0.001),
        ("NH3", 0.01),
    ] {
        add(&mut input, &e, f, Phase::Aqueous, n);
    }
    let options = SolverOptions {
        activity_model: ActivityModel::Davies,
        ..SolverOptions::default()
    };
    let a = equilibrate(&input, &db, &e, &options).unwrap();
    let b = equilibrate(&input, &db, &e, &options).unwrap();
    assert_eq!(a.ph.to_bits(), b.ph.to_bits());
    assert_eq!(
        a.ionic_strength_mol_per_kg.to_bits(),
        b.ionic_strength_mol_per_kg.to_bits()
    );
    for (s, v) in a.inventory.amounts() {
        assert_eq!(v.0.to_bits(), b.inventory.amount(s).0.to_bits());
    }
    for (s, v) in &a.activities {
        assert_eq!(v.to_bits(), b.activities[s].to_bits());
    }
    assert_eq!(a, b);
}

#[test]
fn neutralization_speciation_inventory_feeds_adiabatic_energy_balance() {
    use chemifacta_core::{
        energy::{ThermalStream, adiabatic_temperature, mixture_enthalpy},
        provenance::Conditions,
        thermo::ThermoDatabase,
        units::Energy,
    };
    let (e, db, _) = setup();
    let mut acid = AqueousInput::water(Volume(0.0005), &e).unwrap();
    let mut base = AqueousInput::water(Volume(0.0005), &e).unwrap();
    for (input, ions) in [(&mut acid, ["H+", "Cl-"]), (&mut base, ["Na+", "OH-"])] {
        for f in ions {
            add(input, &e, f, Phase::Aqueous, 0.005);
        }
    }
    let mut mixed = acid.clone();
    mixed.volume = Volume(0.001);
    for (s, n) in base.inventory.amounts() {
        let total = mixed.inventory.amount(s).0 + n.0;
        mixed
            .inventory
            .set_amount(s.clone(), AmountOfSubstance(total))
            .unwrap();
    }
    let result = solve(&mixed, &db, &e);
    conserved(&mixed, &result);
    close(result.ph, 6.9985, 1e-6);
    let thermo = ThermoDatabase::builtin().unwrap();
    let standard = Conditions::standard();
    let streams = [
        ThermalStream {
            mixture: &acid.inventory,
            conditions: standard,
        },
        ThermalStream {
            mixture: &base.inventory,
            conditions: standard,
        },
    ];
    // This tests the explicitly ideal standard-state enthalpy approximation:
    // fixed 25 C speciation then the separately calculated outlet temperature.
    let temperature =
        adiabatic_temperature(&thermo, &streams, &result.inventory, Energy(0.0)).unwrap();
    close(temperature.0 - 298.15, 0.0668, 0.0002);
    let incoming = streams
        .iter()
        .map(|s| mixture_enthalpy(&thermo, s.mixture, standard).unwrap().0)
        .sum::<f64>();
    let outgoing = mixture_enthalpy(
        &thermo,
        &result.inventory,
        Conditions {
            temperature,
            ..standard
        },
    )
    .unwrap()
    .0;
    close(incoming, outgoing, 1e-7);
}
