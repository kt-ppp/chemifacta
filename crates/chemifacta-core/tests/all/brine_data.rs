use std::collections::BTreeMap;

use chemifacta_core::{
    brine_data::{BrineDataError, BrineDataWarning, BrineDatabase},
    element::ElementTable,
    formula::Formula,
    units::Temperature,
};

fn near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "actual={actual:.16e}, expected={expected:.16e}, tolerance={tolerance}"
    );
}

#[test]
fn kcl_temperature_law_overrides_reference_log_k_and_retains_sixth_term() {
    let db = BrineDatabase::builtin().unwrap();
    // Independently evaluated using 60-digit decimal arithmetic from the
    // pinned six coefficients. These are activity products, not molalities.
    for (t, expected) in [
        (273.15, 0.557_165_086_409_831_4),
        (298.15, 0.901_346_537_958_864_2),
        (323.15, 1.116_558_140_416_351),
        (373.15, 1.330_214_232_321_997_4),
    ] {
        near(
            db.log10_k("sylvite", Temperature(t)).unwrap(),
            expected,
            3e-13,
        );
    }
    assert!((db.log10_k("sylvite", Temperature(298.15)).unwrap() - 0.9).abs() > 0.001);
    assert!(
        db.log10_k("sylvite", Temperature(373.15)).unwrap()
            > db.log10_k("sylvite", Temperature(273.15)).unwrap()
    );
}

#[test]
fn henry_constants_use_molality_activity_and_gas_fugacity_in_atm() {
    let db = BrineDatabase::builtin().unwrap();
    for (gas, t, expected) in [
        ("co2", 273.15, 0.078_929_520_366_379_52),
        ("co2", 298.15, 0.034_256_823_199_925_85),
        ("co2", 373.15, 0.010_381_748_417_635_58),
        ("nh3", 273.15, 236.528_480_114_806_84),
        ("nh3", 298.15, 62.549_535_016_788_5),
        ("nh3", 373.15, 4.000_944_618_000_916),
    ] {
        near(
            db.henry_mol_kg_atm(gas, Temperature(t)).unwrap(),
            expected,
            2e-11,
        );
        let id = format!("henry_{gas}");
        near(
            10.0_f64.powf(db.log10_k(&id, Temperature(t)).unwrap()),
            expected,
            2e-11,
        );
        assert!(
            db.warnings(&id)
                .unwrap()
                .contains(&BrineDataWarning::IdealGasFugacityApproximation)
        );
    }
    // An equilibrium model must use gamma*m=H*f; gamma and acid/base
    // speciation are applied by that model, not hidden in this coefficient.
    let h = db.henry_mol_kg_atm("co2", Temperature(298.15)).unwrap();
    let (gamma, fugacity_atm) = (1.7, 0.0004);
    let molality = h * fugacity_atm / gamma;
    near(gamma * molality / fugacity_atm, h, 1e-16);
}

#[test]
fn carbonate_and_bisulfate_reaction_reversals_are_temperature_consistent() {
    let db = BrineDatabase::builtin().unwrap();
    for (t, ka1, ka2, sulfate) in [
        (
            273.15,
            -6.568_161_712_394,
            -10.638_971_680_511,
            -1.778_090_763_630,
        ),
        (
            298.15,
            -6.341_464_150_163,
            -10.339_254_378_506,
            -1.987_775_297_512,
        ),
        (
            373.15,
            -6.416_218_857_803,
            -10.165_635_357_886,
            -2.855_272_013_286,
        ),
    ] {
        near(
            db.log10_k("ka_carbonic_1", Temperature(t)).unwrap(),
            ka1,
            1e-11,
        );
        near(
            db.log10_k("ka_carbonic_2", Temperature(t)).unwrap(),
            ka2,
            1e-11,
        );
        near(
            db.log10_k("ka_bisulfate", Temperature(t)).unwrap(),
            sulfate,
            1e-11,
        );
    }
    // Nahcolite source produces CO3^2- + H+; add protonation to use HCO3-.
    let t = Temperature(298.15);
    near(
        db.log10_k("nahcolite", t).unwrap(),
        -10.742 - db.log10_k("ka_carbonic_2", t).unwrap(),
        1e-14,
    );
    assert_eq!(
        db.phase("nahcolite").unwrap().products,
        vec![("Na+".into(), 1.0), ("HCO3-".into(), 1.0)]
    );
    near(db.log10_k("kw", t).unwrap(), -13.994_751_542_208, 2e-11);
    near(
        db.log10_k("ka_ammonium", t).unwrap(),
        -9.244_219_394_810,
        1e-11,
    );
}

#[test]
fn ranges_are_inclusive_and_reference_only_data_reject_extrapolation() {
    let db = BrineDatabase::builtin().unwrap();
    for t in [273.15, 373.15] {
        db.log10_k("kw", Temperature(t)).unwrap();
    }
    for t in [
        273.15 - 1e-10,
        373.15 + 1e-10,
        0.0,
        -1.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert!(matches!(
            db.log10_k("kw", Temperature(t)),
            Err(BrineDataError::OutsideTemperatureRange { .. })
        ));
    }
    for id in ["nahcolite", "natron"] {
        db.log10_k(id, Temperature(298.15)).unwrap();
        assert_eq!(db.temperature_range(id).unwrap().min, 298.15);
        assert_eq!(db.temperature_range(id).unwrap().max, 298.15);
        for t in [273.15, 298.15 - 1e-10, 298.15 + 1e-10, 373.15] {
            assert!(matches!(
                db.log10_k(id, Temperature(t)),
                Err(BrineDataError::OutsideTemperatureRange { .. })
            ));
        }
        assert!(
            db.warnings(id)
                .unwrap()
                .iter()
                .any(|w| matches!(w, BrineDataWarning::ReferenceTemperatureOnly { .. }))
        );
    }
}

#[test]
fn unavailable_phases_and_unknown_constants_are_explicit_errors() {
    let db = BrineDatabase::builtin().unwrap();
    for id in ["thermonatrite", "ammonium_chloride", "made_up_phase"] {
        assert!(matches!(
            db.log10_k(id, Temperature(298.15)),
            Err(BrineDataError::Missing(_))
        ));
        assert!(db.phase(id).is_none());
        assert!(db.warnings(id).is_err());
        assert!(db.temperature_range(id).is_err());
    }
    assert!(
        db.missing_reason("thermonatrite")
            .unwrap()
            .contains("Absent")
    );
    assert!(db.missing_reason("ammonium_chloride").is_some());
    assert!(db.henry_mol_kg_atm("other", Temperature(298.15)).is_err());
}

#[test]
fn phase_products_preserve_every_element_charge_and_hydration_water() {
    let db = BrineDatabase::builtin().unwrap();
    let elements = ElementTable::builtin().unwrap();
    assert_eq!(db.phases().count(), 11);
    for phase in db.phases() {
        let solid = Formula::parse(&phase.formula, &elements).unwrap();
        let mut atoms: BTreeMap<String, f64> = solid
            .composition()
            .iter()
            .map(|(e, n)| (e.clone(), -f64::from(*n)))
            .collect();
        let mut charge = 0.0;
        for (formula, n) in &phase.products {
            let product = Formula::parse(formula, &elements).unwrap();
            charge += f64::from(product.charge_number()) * n;
            for (e, count) in product.composition() {
                *atoms.entry(e.clone()).or_default() += f64::from(*count) * n;
            }
        }
        *atoms.entry("H".into()).or_default() += 2.0 * phase.water_coefficient;
        *atoms.entry("O".into()).or_default() += phase.water_coefficient;
        assert!(atoms.values().all(|n| *n == 0.0), "{}: {atoms:?}", phase.id);
        assert_eq!(charge, 0.0);
        assert!(
            db.log10_k(&phase.id, Temperature(298.15))
                .unwrap()
                .is_finite()
        );
    }
    for (id, waters) in [
        ("gypsum", 2.0),
        ("mirabilite", 10.0),
        ("epsomite", 7.0),
        ("carnallite", 6.0),
        ("natron", 10.0),
        ("halite", 0.0),
    ] {
        assert_eq!(db.phase(id).unwrap().water_coefficient, waters);
    }
}

#[test]
fn magnesium_models_and_approximation_warnings_are_exposed() {
    let db = BrineDatabase::builtin().unwrap();
    let cold = db.log10_k("mg_hydrolysis", Temperature(273.15)).unwrap();
    let warm = db.log10_k("mg_hydrolysis", Temperature(373.15)).unwrap();
    assert!(warm > cold);
    near(
        db.log10_k("mg_hydrolysis", Temperature(298.15)).unwrap(),
        -11.809,
        1e-14,
    );
    near(
        db.log10_k("mg_carbonate", Temperature(298.15)).unwrap(),
        2.928_095_147_868,
        1e-11,
    );
    assert!(
        db.warnings("mg_hydrolysis")
            .unwrap()
            .iter()
            .any(|w| matches!(w, BrineDataWarning::ConstantEnthalpyApproximation { .. }))
    );
    let result = db.evaluate("sylvite", Temperature(298.15)).unwrap();
    assert!(result.warnings.iter().any(|w| matches!(
        w,
        BrineDataWarning::UnspecifiedSourceTemperatureRange { .. }
    )));
    assert!(
        result
            .warnings
            .contains(&BrineDataWarning::StandardPressureOnly)
    );
}

#[test]
fn source_reactions_match_pinned_original_coefficients_and_reference_values() {
    let db = BrineDatabase::builtin().unwrap();
    let source_texts = [
        (
            "pitzer",
            String::from_utf8_lossy(include_bytes!("../../../../data/pitzer.dat")),
        ),
        (
            "phreeqc",
            String::from_utf8_lossy(include_bytes!("../../../../data/brine-phreeqc.dat")),
        ),
    ];
    for row in db.source_reactions() {
        let (_, source) = source_texts
            .iter()
            .find(|(id, _)| *id == row.source_id)
            .unwrap();
        let block: Vec<_> = source
            .lines()
            .skip(row.first_line - 1)
            .take(row.last_line - row.first_line + 1)
            .collect();
        assert!(block.iter().any(|l| l.trim() == row.reaction));
        if let Some(a) = &row.analytical {
            let line = block
                .iter()
                .find(|l| l.trim_start().starts_with("-analytic"))
                .unwrap();
            let actual: Vec<f64> = line
                .split('#')
                .next()
                .unwrap()
                .split_whitespace()
                .skip(1)
                .map(|s| s.parse().unwrap())
                .collect();
            assert_eq!(&actual, a, "{}", row.id);
        }
        if let Some(expected) = row.explicit_log10_k_25 {
            let actual = block
                .iter()
                .flat_map(|l| l.split('#').next().unwrap().split(';'))
                .find_map(|clause| {
                    let mut tokens = clause.split_whitespace();
                    let key = tokens.next()?.trim_start_matches('-');
                    if key == "log_k" {
                        tokens.next()?.parse::<f64>().ok()
                    } else {
                        None
                    }
                })
                .unwrap();
            assert_eq!(actual, expected, "{}", row.id);
        }
    }
    let sources: Vec<_> = db.sources().collect();
    assert_eq!(sources.len(), 2);
    assert!(
        sources
            .iter()
            .all(|s| s.commit == "875716e9163a34d00bfcfdfbe80b44145e67fa3f")
    );
}

#[test]
fn malformed_missing_and_unbalanced_data_are_rejected() {
    let source = include_str!("../../../../data/brine-equilibria.toml");
    for invalid in [
        source.replacen("schema_version = 1", "schema_version = 2", 1),
        source.replacen(
            "terms = [[\"water\", 1.0]]",
            "terms = [[\"absent\", 1.0]]",
            1,
        ),
        source.replacen("formula = \"NaCl\"", "formula = \"NaCl2\"", 1),
        source.replacen("water_coefficient = 2.0", "water_coefficient = 3.0", 1),
        source.replacen("explicit_log10_k_25 = -0.825", "", 1),
        source.replacen("analytical = [293.29227", "analytical = [nan", 1),
    ] {
        assert!(BrineDatabase::from_toml(&invalid).is_err());
    }
    assert!(BrineDatabase::from_toml("not valid TOML").is_err());
}
