use chemifacta_core::{
    element::ElementTable,
    formula::Formula,
    mixture::Mixture,
    species::{Phase, Species},
    units::AmountOfSubstance,
};
use chemifacta_process::assay::{SaltAssay, salt_assay};

fn mixture(entries: &[(&str, Phase, f64)], elements: &ElementTable) -> Mixture {
    let mut mixture = Mixture::new();
    for &(formula, phase, mol) in entries {
        mixture
            .set_amount(
                Species::parse(formula, phase, elements).unwrap(),
                AmountOfSubstance(mol),
            )
            .unwrap();
    }
    mixture
}

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-12 * expected.abs().max(1.0),
        "actual={actual:.17e}, expected={expected:.17e}"
    );
}

#[test]
fn pure_solid_and_water_free_aqueous_residue_have_the_same_assay() {
    let elements = ElementTable::builtin().unwrap();
    let solid = mixture(&[("NaCl", Phase::Solid, 0.1)], &elements);
    let ions = mixture(
        &[("Na+", Phase::Aqueous, 0.1), ("Cl-", Phase::Aqueous, 0.1)],
        &elements,
    );
    let before = ions.clone();
    let solid_assay = salt_assay(&solid, &elements).unwrap();
    let ion_assay = salt_assay(&ions, &elements).unwrap();
    close(solid_assay.dry_mass_kg, 0.1 * (22.990 + 35.45) / 1000.0);
    close(solid_assay.dry_mass_kg, ion_assay.dry_mass_kg);
    for assay in [&solid_assay, &ion_assay] {
        assert_eq!(assay.purity, 1.0);
        assert_eq!(assay.nacl_equivalent_kg, assay.dry_mass_kg);
    }
    assert_eq!(ions, before); // The assay does not identify new solid phases.
    assert_eq!(ion_assay, salt_assay(&ions, &elements).unwrap());
}

#[test]
fn independent_m6_oracle_covers_sulfate_priority_hydrates_and_insolubles() {
    // Same independent atomic-weight expansion used by the M6 regression,
    // without importing challenge/LAB or using production conversion helpers.
    let salt = 0.1 * (22.990 + 35.45) / 1000.0;
    let gypsum = 0.001 * (40.078 + 32.06 + 4.0 * 15.999 + 2.0 * (2.0 * 1.008 + 15.999)) / 1000.0;
    let mg_sulfate = 0.002 * (24.305 + 32.06 + 4.0 * 15.999) / 1000.0;
    let mg_chloride = 0.003 * (24.305 + 2.0 * 35.45) / 1000.0;
    let potassium = 0.002 * (39.098 + 35.45) / 1000.0;
    let sodium_sulfate = 0.004 * (2.0 * 22.990 + 32.06 + 4.0 * 15.999) / 1000.0;
    let silica = 0.001 * (28.085 + 2.0 * 15.999) / 1000.0;
    let total = salt + gypsum + mg_sulfate + mg_chloride + potassium + sodium_sulfate + silica;
    // Extra sulfate pairs with all remaining Mg instead of preserving MgCl2
    // identity. The NaCl equivalent consequently differs from actual NaCl mass.
    let correction = 0.003
        * ((24.305 + 32.06 + 4.0 * 15.999)
            - (24.305 + 2.0 * 35.45)
            - (2.0 * 22.990 + 32.06 + 4.0 * 15.999))
        / 1000.0;
    let expected_purity = (salt - correction) / total;
    let elements = ElementTable::builtin().unwrap();
    let product = mixture(
        &[
            ("NaCl", Phase::Solid, 0.1),
            ("CaSO4·2H2O", Phase::Solid, 0.001),
            ("MgSO4", Phase::Solid, 0.002),
            ("MgCl2", Phase::Solid, 0.003),
            ("KCl", Phase::Solid, 0.002),
            ("Na2SO4", Phase::Solid, 0.004),
            ("SiO2", Phase::Solid, 0.001),
        ],
        &elements,
    );
    let assay = salt_assay(&product, &elements).unwrap();
    close(assay.dry_mass_kg, total);
    close(assay.purity, expected_purity);
    close(assay.nacl_equivalent_kg, salt - correction);
    assert!((assay.nacl_equivalent_kg - salt).abs() > 1e-5);
}

#[test]
fn dry_ion_impurities_match_equivalent_anhydrous_salts() {
    let elements = ElementTable::builtin().unwrap();
    let salts = mixture(
        &[
            ("NaCl", Phase::Solid, 1.0),
            ("CaSO4", Phase::Solid, 0.001),
            ("MgSO4", Phase::Solid, 0.002),
            ("MgCl2", Phase::Solid, 0.003),
            ("KCl", Phase::Solid, 0.002),
            ("Na2SO4", Phase::Solid, 0.004),
        ],
        &elements,
    );
    let ions = mixture(
        &[
            ("Na+", Phase::Aqueous, 1.008),
            ("Cl-", Phase::Aqueous, 1.008),
            ("Ca^2+", Phase::Aqueous, 0.001),
            ("Mg^2+", Phase::Aqueous, 0.005),
            ("K+", Phase::Aqueous, 0.002),
            ("SO4^2-", Phase::Aqueous, 0.007),
        ],
        &elements,
    );
    let before = ions.clone();
    let expected = salt_assay(&salts, &elements).unwrap();
    let actual = salt_assay(&ions, &elements).unwrap();
    close(actual.dry_mass_kg, expected.dry_mass_kg);
    close(actual.nacl_equivalent_kg, expected.nacl_equivalent_kg);
    close(actual.purity, expected.purity);
    assert_eq!(ions, before);
}

#[test]
fn shared_toml_declares_the_conversion_used_for_calcium_and_sulfate() {
    let data: toml::Value =
        toml::from_str(include_str!("../../../../data/challenges/salt_lake.toml")).unwrap();
    let settings = &data["inspection"]["assay"];
    assert_eq!(settings["mode"].as_str(), Some("salt_convention"));
    let conversions = &settings["conversions"];
    let elements = ElementTable::builtin().unwrap();
    let conversion_mass = |name: &str| {
        Formula::parse(conversions[name].as_str().unwrap(), &elements)
            .unwrap()
            .molar_mass(&elements)
            .unwrap()
            .0
    };
    let calcium_mass = conversion_mass("calcium_salt");
    let potassium_mass = conversion_mass("potassium_salt");
    let remaining_sulfate_mass = conversion_mass("sulfate_remainder");
    let nacl = (22.990 + 35.45) / 1000.0;
    let cacl2 = (40.078 + 2.0 * 35.45) / 1000.0;
    let k2so4 = (2.0 * 39.098 + 32.06 + 4.0 * 15.999) / 1000.0;
    for (formula, contaminant_mass, impurity_mass) in [
        ("CaCl2", cacl2, calcium_mass),
        (
            "K2SO4",
            k2so4,
            2.0 * potassium_mass + remaining_sulfate_mass,
        ),
    ] {
        let product = mixture(
            &[("NaCl", Phase::Solid, 1.0), (formula, Phase::Solid, 0.01)],
            &elements,
        );
        let total = nacl + 0.01 * contaminant_mass;
        let assay = salt_assay(&product, &elements).unwrap();
        close(assay.dry_mass_kg, total);
        close(assay.nacl_equivalent_kg, total - 0.01 * impurity_mass);
        close(assay.purity, (total - 0.01 * impurity_mass) / total);
        assert!((assay.nacl_equivalent_kg - nacl).abs() > 1e-5);
    }
}

#[test]
fn registered_hydrates_include_all_crystal_water_as_impurity() {
    let elements = ElementTable::builtin().unwrap();
    let nacl = (22.990 + 35.45) / 1000.0;
    let water = (2.0 * 1.008 + 15.999) / 1000.0;
    for (formula, independently_expanded_mass) in [
        ("MgCl2·6H2O", (24.305 + 2.0 * 35.45) / 1000.0 + 6.0 * water),
        (
            "CaSO4·2H2O",
            (40.078 + 32.06 + 4.0 * 15.999) / 1000.0 + 2.0 * water,
        ),
        (
            "MgSO4·7H2O",
            (24.305 + 32.06 + 4.0 * 15.999) / 1000.0 + 7.0 * water,
        ),
        (
            "Na2SO4·10H2O",
            (2.0 * 22.990 + 32.06 + 4.0 * 15.999) / 1000.0 + 10.0 * water,
        ),
        (
            "KMgCl3·6H2O",
            (39.098 + 24.305 + 3.0 * 35.45) / 1000.0 + 6.0 * water,
        ),
    ] {
        let product = mixture(
            &[("NaCl", Phase::Solid, 1.0), (formula, Phase::Solid, 0.1)],
            &elements,
        );
        let assay = salt_assay(&product, &elements).unwrap();
        let total = nacl + 0.1 * independently_expanded_mass;
        close(assay.dry_mass_kg, total);
        close(assay.purity, nacl / total);
        close(assay.nacl_equivalent_kg, nacl);
    }
}

#[test]
fn unregistered_residue_counts_in_full_without_double_counting_its_metals() {
    let elements = ElementTable::builtin().unwrap();
    let nacl = (22.990 + 35.45) / 1000.0;
    for (formula, mass) in [
        ("CaCO3", (40.078 + 12.011 + 3.0 * 15.999) / 1000.0),
        ("SiO2", (28.085 + 2.0 * 15.999) / 1000.0),
        ("NaHCO3", (22.990 + 1.008 + 12.011 + 3.0 * 15.999) / 1000.0),
    ] {
        let product = mixture(
            &[("NaCl", Phase::Solid, 1.0), (formula, Phase::Solid, 0.1)],
            &elements,
        );
        let assay = salt_assay(&product, &elements).unwrap();
        close(assay.dry_mass_kg, nacl + 0.1 * mass);
        close(assay.nacl_equivalent_kg, nacl);
        close(assay.purity, nacl / (nacl + 0.1 * mass));
    }
}

#[test]
fn equivalent_formulas_and_insertion_order_are_deterministic_and_scale_extensively() {
    let elements = ElementTable::builtin().unwrap();
    let entries = [
        ("NaCl", Phase::Solid, 0.1),
        ("MgCl2·6H2O", Phase::Solid, 0.001),
        ("SiO2", Phase::Solid, 0.002),
        ("K+", Phase::Aqueous, 0.003),
        ("Cl-", Phase::Aqueous, 0.003),
    ];
    let product = mixture(&entries, &elements);
    let expected = salt_assay(&product, &elements).unwrap();
    let reversed = entries.into_iter().rev().collect::<Vec<_>>();
    assert_eq!(
        expected,
        salt_assay(&mixture(&reversed, &elements), &elements).unwrap()
    );
    let mut aliases = entries;
    aliases[0].0 = "ClNa";
    aliases[1].0 = "H12Cl2MgO6";
    assert_eq!(
        expected,
        salt_assay(&mixture(&aliases, &elements), &elements).unwrap()
    );
    for factor in [0.001, 10.0, 1000.0] {
        let scaled = entries.map(|(f, p, amount)| (f, p, amount * factor));
        let assay: SaltAssay = salt_assay(&mixture(&scaled, &elements), &elements).unwrap();
        close(assay.purity, expected.purity);
        close(assay.dry_mass_kg, expected.dry_mass_kg * factor);
        close(
            assay.nacl_equivalent_kg,
            expected.nacl_equivalent_kg * factor,
        );
    }
    assert_eq!(product, mixture(&entries, &elements));
}

#[test]
fn free_water_liquids_and_gases_are_rejected_even_at_trace_amounts() {
    let elements = ElementTable::builtin().unwrap();
    for (formula, phase) in [
        ("H2O", Phase::Liquid),
        ("H2O", Phase::Aqueous),
        ("OH2", Phase::Solid),
        ("H2O", Phase::Gas),
        ("NaCl", Phase::Liquid),
        ("CO2", Phase::Gas),
    ] {
        let product = mixture(
            &[("NaCl", Phase::Solid, 1.0), (formula, phase, 1e-30)],
            &elements,
        );
        let before = product.clone();
        assert!(
            salt_assay(&product, &elements).is_err(),
            "{formula} {phase}"
        );
        assert_eq!(product, before);
    }
    let product = mixture(
        &[("NaCl", Phase::Solid, 1.0), ("H2O", Phase::Liquid, 0.0)],
        &elements,
    );
    assert_eq!(salt_assay(&product, &elements).unwrap().purity, 1.0);
}

#[test]
fn empty_invalid_mass_and_charged_solids_fail_and_purity_clips_at_zero() {
    let elements = ElementTable::builtin().unwrap();
    assert!(salt_assay(&Mixture::new(), &elements).is_err());
    for (formula, amount) in [
        ("Na+", 1.0),
        ("Og", 1.0),
        ("NaCl100", f64::MAX),
        ("NaCl", f64::from_bits(1)),
    ] {
        let product = mixture(&[(formula, Phase::Solid, amount)], &elements);
        assert!(
            salt_assay(&product, &elements).is_err(),
            "{formula} {amount}"
        );
    }
    for formula in ["CaCl2", "SiO2"] {
        let product = mixture(&[(formula, Phase::Solid, 1.0)], &elements);
        let assay = salt_assay(&product, &elements).unwrap();
        assert_eq!(assay.purity, 0.0);
        assert_eq!(assay.nacl_equivalent_kg, 0.0);
        assert!(assay.dry_mass_kg > 0.0);
    }
}
