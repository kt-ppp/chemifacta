use std::collections::BTreeMap;

use chemifacta_core::{
    pitzer::{InteractionKind, PitzerDatabase, PitzerError, TemperatureCoefficients, aphi},
    units::Temperature,
};

fn solution(rows: &[(&str, f64)]) -> BTreeMap<String, f64> {
    rows.iter().map(|&(s, m)| (s.to_owned(), m)).collect()
}

fn near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "actual={actual:.16e} expected={expected:.16e}"
    );
}

#[test]
fn nacl_mean_coefficients_and_water_benchmarks() {
    let db = PitzerDatabase::builtin().unwrap();
    // Rounded experimental scale acceptance values, not fitted by this module.
    for (molality, expected_gamma, tolerance, expected_aw) in
        [(1.0, 0.66, 0.01, 0.9668), (6.0, 1.00, 0.02, 0.7592)]
    {
        let result = db
            .evaluate_strict(
                &solution(&[("Na+", molality), ("Cl-", molality)]),
                Temperature(298.15),
            )
            .unwrap();
        let mean = 10_f64.powf((result.log10_gammas["Na+"] + result.log10_gammas["Cl-"]) / 2.0);
        near(mean, expected_gamma, tolerance);
        near(result.water_activity, expected_aw, 0.0001);
        near(result.ionic_strength, molality, 1e-14);
        near(
            result.log10_gammas["Na+"],
            result.log10_gammas["Cl-"],
            1e-14,
        );
        assert!(result.missing_interactions.is_empty());
    }
}

#[test]
fn primary_phreeqc_oracle_pure_salts_and_mixed_brines() {
    let db = PitzerDatabase::builtin().unwrap();
    let species = [
        "Na+", "K+", "Mg^2+", "Ca^2+", "H+", "Cl-", "SO4^2-", "OH-", "HCO3-", "CO3^2-", "CO2",
        "HSO4-", "MgOH+", "MgCO3",
    ];
    let fixture = include_str!("../../../../data/pitzer-oracle.tsv");
    let mut cases = 0;
    for line in fixture.lines().skip(1) {
        let row: Vec<f64> = line
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        // PHREEQC prints 1e-99 for species absent from the selected elemental
        // system and zero log gammas for them; these are not physical probes.
        let input = species
            .iter()
            .enumerate()
            .filter(|(i, _)| row[i + 3] > 1e-40)
            .map(|(i, s)| (s.to_string(), row[i + 3]))
            .collect();
        let actual = db.evaluate(&input, Temperature(row[0])).unwrap();
        near(actual.ionic_strength, row[1], 1e-10);
        near(actual.water_activity, row[2], 2e-6);
        for (i, &s) in species.iter().enumerate() {
            if input.contains_key(s) {
                // Recorded difference: source's legacy N_A=6.02252e23 versus
                // SI N_A here; source also lets a_w perturb water density.
                near(actual.log10_gammas[s], row[i + 17], 8e-5);
            }
        }
        cases += 1;
    }
    assert_eq!(cases, 4);
}

#[test]
fn pinned_parameters_and_six_term_temperature_correction() {
    let db = PitzerDatabase::builtin().unwrap();
    let row = db
        .parameter(InteractionKind::Beta0, &["Na+", "Cl-"])
        .unwrap();
    assert_eq!(row.0, [0.07534, 9598.4, 35.48, -0.058731, 1.798e-5, -5e5]);
    assert_eq!(
        row,
        db.parameter(InteractionKind::Beta0, &["Cl-", "Na+"])
            .unwrap()
    );
    assert_eq!(
        db.parameter_source_line(InteractionKind::Beta0, &["Na+", "Cl-"]),
        Some(543)
    );
    for t in [273.15_f64, 298.15, 323.15, 373.15] {
        let reference = 0.07534 + 9598.4 * (1.0 / t - 1.0 / 298.15) + 35.48 * (t / 298.15).ln()
            - 0.058731 * (t - 298.15)
            + 1.798e-5 * (t * t - 298.15 * 298.15)
            - 5e5 * (1.0 / (t * t) - 1.0 / (298.15 * 298.15));
        near(row.evaluate(Temperature(t)).unwrap(), reference, 1e-14);
    }
    assert!(
        db.parameter(InteractionKind::Beta0, &["Ca+2", "Cl-"])
            .is_none()
    );
    assert!(
        db.parameter(InteractionKind::Beta0, &["Ca^2+", "Cl-"])
            .is_some()
    );
    assert!(
        TemperatureCoefficients([f64::NAN; 6])
            .evaluate(Temperature(298.15))
            .is_err()
    );
}

#[test]
fn nacl_matches_independent_binary_equation_at_temperature() {
    let db = PitzerDatabase::builtin().unwrap();
    for t in [273.15, 298.15, 323.15, 373.15] {
        let temperature = Temperature(t);
        let parameter = |kind| {
            db.parameter(kind, &["Na+", "Cl-"])
                .unwrap()
                .evaluate(temperature)
                .unwrap()
        };
        let b0 = parameter(InteractionKind::Beta0);
        let b1 = parameter(InteractionKind::Beta1);
        let cphi = parameter(InteractionKind::Cphi);
        for m in [0.001_f64, 0.1, 1.0, 6.0] {
            let x = 2.0 * m.sqrt();
            let g = 2.0 * (1.0 - (1.0 + x) * (-x).exp()) / (x * x);
            let gp = -2.0 * (1.0 - (1.0 + x + x * x / 2.0) * (-x).exp()) / (x * x);
            let f = -aphi(temperature).unwrap()
                * (m.sqrt() / (1.0 + 1.2 * m.sqrt()) + 2.0 / 1.2 * (1.0 + 1.2 * m.sqrt()).ln());
            let expected_ln_gamma = f + m * b1 * gp + 2.0 * m * (b0 + b1 * g) + 1.5 * cphi * m * m;
            let phi = 1.0 - aphi(temperature).unwrap() * m.sqrt() / (1.0 + 1.2 * m.sqrt())
                + m * (b0 + b1 * (-x).exp())
                + cphi * m * m;
            let result = db
                .evaluate(&solution(&[("Na+", m), ("Cl-", m)]), temperature)
                .unwrap();
            near(
                result.log10_gammas["Na+"] * std::f64::consts::LN_10,
                expected_ln_gamma,
                1e-12,
            );
            near(result.osmotic_coefficient, phi, 1e-13);
            near(
                result.water_activity,
                (-2.0 * m * phi / 55.50837).exp(),
                1e-14,
            );
        }
    }
    let warm = db
        .evaluate(
            &solution(&[("Na+", 6.0), ("Cl-", 6.0)]),
            Temperature(373.15),
        )
        .unwrap();
    near(10_f64.powf(warm.log10_gammas["Na+"]), 0.86595, 0.0001);
    near(aphi(Temperature(298.15)).unwrap(), 0.39145, 0.00001);
}

#[test]
fn pure_water_zero_probes_and_dilute_limit() {
    let db = PitzerDatabase::builtin().unwrap();
    let empty = db.evaluate(&BTreeMap::new(), Temperature(298.15)).unwrap();
    assert_eq!(empty.water_activity, 1.0);
    assert_eq!(empty.osmotic_coefficient, 1.0);
    assert_eq!(empty.ionic_strength, 0.0);
    assert!(empty.log10_gammas.is_empty());
    let zeroes = db
        .supported_species()
        .map(|s| (s.to_owned(), 0.0))
        .collect();
    let all_zero = db.evaluate_strict(&zeroes, Temperature(298.15)).unwrap();
    assert_eq!(all_zero.water_activity, 1.0);
    assert!(all_zero.log10_gammas.values().all(|&g| g == 0.0));
    let with_probes = solution(&[("Na+", 1.0), ("Cl-", 1.0), ("H+", 0.0), ("OH-", 0.0)]);
    let result = db.evaluate(&with_probes, Temperature(298.15)).unwrap();
    assert!(result.log10_gammas["H+"].is_finite());
    assert!(result.log10_gammas["OH-"].is_finite());
    let dilute = db
        .evaluate_strict(
            &solution(&[("Na+", 1e-10), ("Cl-", 1e-10)]),
            Temperature(298.15),
        )
        .unwrap();
    near(dilute.log10_gammas["Na+"], 0.0, 1e-5);
    near(dilute.water_activity, 1.0, 1e-10);
}

#[test]
fn missing_ammonium_interactions_are_explicit() {
    let db = PitzerDatabase::builtin().unwrap();
    let input = solution(&[("NH4+", 1.0), ("Cl-", 1.0), ("NH3", 0.01)]);
    let before = input.clone();
    let result = db.evaluate(&input, Temperature(298.15)).unwrap();
    assert!(
        result
            .missing_interactions
            .iter()
            .any(|s| s.contains("binary") && s.contains("NH4+"))
    );
    assert!(
        result
            .missing_interactions
            .iter()
            .any(|s| s.contains("lambda") && s.contains("NH3"))
    );
    assert!(matches!(
        db.evaluate_strict(&input, Temperature(298.15)),
        Err(PitzerError::MissingInteractions(_))
    ));
    assert_eq!(input, before);
    assert_eq!(result.log10_gammas["NH3"], 0.0); // Explicit zero-term approximation.
}

#[test]
fn explicit_zero_and_absent_mixing_parameters_are_distinct() {
    let db = PitzerDatabase::builtin().unwrap();
    assert_eq!(
        db.parameter(InteractionKind::Psi, &["Cl-", "Na+", "SO4^2-"])
            .unwrap()
            .0[0],
        0.0
    );
    let input = solution(&[("Na+", 1.0), ("Cl-", 0.8), ("SO4^2-", 0.1)]);
    let result = db.evaluate_strict(&input, Temperature(298.15)).unwrap();
    assert!(result.missing_interactions.is_empty());
    let missing_theta = solution(&[("K+", 1.0), ("Mg^2+", 0.1), ("Cl-", 1.2)]);
    let result = db.evaluate(&missing_theta, Temperature(298.15)).unwrap();
    assert!(
        result
            .missing_interactions
            .iter()
            .any(|s| s.contains("theta") && s.contains("K+") && s.contains("Mg^2+"))
    );
}

#[test]
fn mixed_electrolyte_water_and_ions_satisfy_gibbs_duhem() {
    let db = PitzerDatabase::builtin().unwrap();
    // Charge-balanced mixture, intentionally no speciation solve. Contains
    // unequal-charge mixing, beta2, theta, psi, lambda and CO2 self interaction.
    let base = solution(&[
        ("Na+", 0.5),
        ("K+", 0.1),
        ("Mg^2+", 0.08),
        ("Ca^2+", 0.02),
        ("Cl-", 0.69),
        ("SO4^2-", 0.05),
        ("HSO4-", 0.01),
        ("CO2", 0.02),
    ]);
    for temperature in [
        Temperature(273.15),
        Temperature(298.15),
        Temperature(348.15),
    ] {
        let h = 1e-5;
        let scale = |s: f64| base.iter().map(|(k, v)| (k.clone(), v * s)).collect();
        let left = db.evaluate(&scale(1.0 - h), temperature).unwrap();
        let right = db.evaluate(&scale(1.0 + h), temperature).unwrap();
        let dlnaw = (right.water_activity.ln() - left.water_activity.ln()) / (2.0 * h);
        let solutes: f64 = base
            .iter()
            .map(|(s, m)| {
                m * (1.0
                    + std::f64::consts::LN_10 * (right.log10_gammas[s] - left.log10_gammas[s])
                        / (2.0 * h))
            })
            .sum();
        near(55.50837 * dlnaw + solutes, 0.0, 1e-8);
    }
}

#[test]
fn mixing_terms_and_charge_asymmetry_are_present() {
    let full = PitzerDatabase::builtin().unwrap();
    let minimal = PitzerDatabase::from_phreeqc(
        "PITZER\n-B0\nNa+ Cl- 0.07534\n-B1\nNa+ Cl- 0.2769\n-C0\nNa+ Cl- 0.00148\n",
    )
    .unwrap();
    let input = solution(&[("Na+", 0.5), ("K+", 0.3), ("Cl-", 0.8)]);
    let rich = full.evaluate(&input, Temperature(298.15)).unwrap();
    let small = minimal.evaluate(&input, Temperature(298.15)).unwrap();
    assert!((rich.log10_gammas["K+"] - small.log10_gammas["K+"]).abs() > 0.01);
    let electrostatic_input = solution(&[("Na+", 0.5), ("Ca^2+", 0.2), ("Cl-", 0.9)]);
    let asymmetric = minimal
        .evaluate(&electrostatic_input, Temperature(298.15))
        .unwrap();
    let dh_ratio = 4.0 * asymmetric.log10_gammas["Na+"];
    assert!((asymmetric.log10_gammas["Ca^2+"] - dh_ratio).abs() > 0.01);
}

#[test]
fn input_range_errors_are_finite_and_do_not_mutate_input() {
    let db = PitzerDatabase::builtin().unwrap();
    for name in ["X+", "Ca+2", "SO4-2", "H2O", "Na⁺"] {
        assert!(matches!(
            db.evaluate(&solution(&[(name, 1.0)]), Temperature(298.15)),
            Err(PitzerError::UnsupportedSpecies(_))
        ));
    }
    for value in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(matches!(
            db.evaluate(&solution(&[("Na+", value)]), Temperature(298.15)),
            Err(PitzerError::InvalidMolality { .. })
        ));
    }
    for t in [0.0, 273.149, 373.151, f64::NAN, f64::INFINITY] {
        assert!(matches!(
            db.evaluate(&BTreeMap::new(), Temperature(t)),
            Err(PitzerError::TemperatureOutOfRange(_))
        ));
    }
    for m in [13.0, f64::MAX, 1e-20] {
        assert!(matches!(
            db.evaluate(&solution(&[("Na+", m), ("Cl-", m)]), Temperature(298.15)),
            Err(PitzerError::IonicStrengthOutOfRange(_))
        ));
    }
    assert!(matches!(
        db.evaluate(&solution(&[("NH3", 25.0)]), Temperature(298.15)),
        Err(PitzerError::TotalMolalityOutOfRange(_))
    ));
    let bad = PitzerDatabase::from_phreeqc("PITZER\n-LAMBDA\nNH3 NH3 -100\n").unwrap();
    assert!(matches!(
        bad.evaluate(&solution(&[("NH3", 1.0)]), Temperature(298.15)),
        Err(PitzerError::NonphysicalWaterActivity(_))
    ));
}

#[test]
fn malformed_databases_fail_without_panicking() {
    for raw in [
        "",
        "PITZER\n",
        "PITZER\n-B0\nNa+ Cl-\n",
        "PITZER\n-B0\nNa+ Cl- NaN\n",
        "PITZER\n-B0\nNa+ K+ 1\n",
        "PITZER\n-ZETA\nNa+ K+ Cl- 1\n",
        "PITZER\n-B0\nNa+ Cl- 1 2 3 4 5 6 7\n",
        "PITZER\n-MU\nNH3 NH3 NH3 1\n",
        "PITZER\n-THETA\nNa+ Na+ 1\n",
        "PITZER\n-alphas\nNa+ Cl- -1 2\n",
    ] {
        assert!(PitzerDatabase::from_phreeqc(raw).is_err(), "{raw}");
    }
    let duplicate =
        PitzerDatabase::from_phreeqc("PITZER\n-B0\nNa+ Cl- 0.1\nCl- Na+ 0.2\n").unwrap();
    near(
        duplicate
            .parameter(InteractionKind::Beta0, &["Na+", "Cl-"])
            .unwrap()
            .0[0],
        0.2,
        0.0,
    );
}

#[test]
fn deterministic_mixed_brine_with_all_supported_species() {
    let db = PitzerDatabase::builtin().unwrap();
    let input = solution(&[
        ("Na+", 0.5),
        ("K+", 0.03),
        ("Mg^2+", 0.04),
        ("Ca^2+", 0.01),
        ("H+", 1e-7),
        ("Cl-", 0.5),
        ("SO4^2-", 0.04),
        ("OH-", 1e-7),
        ("HCO3-", 0.02),
        ("CO3^2-", 0.0001),
        ("NH4+", 0.01),
        ("NH3", 0.001),
        ("CO2", 0.001),
        ("HSO4-", 1e-5),
        ("MgOH+", 1e-5),
        ("MgCO3", 1e-5),
    ]);
    let original = input.clone();
    let reverse = input.iter().rev().map(|(k, v)| (k.clone(), *v)).collect();
    let first = db.evaluate(&input, Temperature(298.15)).unwrap();
    let second = db.evaluate(&reverse, Temperature(298.15)).unwrap();
    assert_eq!(first, second);
    assert_eq!(
        first.water_activity.to_bits(),
        second.water_activity.to_bits()
    );
    for (name, gamma) in &first.log10_gammas {
        assert!(gamma.is_finite());
        assert_eq!(gamma.to_bits(), second.log10_gammas[name].to_bits());
    }
    assert_eq!(input, original);
    assert_eq!(first.log10_gammas.len(), 16);
    assert!(!first.missing_interactions.is_empty());
}
