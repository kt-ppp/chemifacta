//! FAT1e: glycerin recovery from the soap works' spent lye.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    fertilizer::{CL_MINUS_RECORD, H_PLUS_RECORD, SULFURIC_RECORD},
    kiln,
    metallurgy::{
        carbonization,
        lot::{Component, Lot, WATER_RECORD, species_molar_mass_formula},
        thermo::Species,
    },
    soap::{
        Amounts, Ion, MATERIAL_SPENT_LYE, lots,
        recovery::{
            MATERIAL_CRUDE_GLYCERIN, RECOVERY_SOURCE, RecoveryInput, RecoveryOutput,
            RecoverySettings, acid_demand_mol, glycerol_kg, hydrochloric_h_mol, run_recovery,
        },
        works::{SoapBatchInput, run_batch, works_settings},
    },
};

const FAT_KG: f64 = 1_360.0;

fn molar(formula: &str, e: &ElementTable) -> f64 {
    species_molar_mass_formula(formula, e).unwrap()
}

fn chemical(record: &str, formula: &str, phase: &str, mol: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol,
    }
}

/// The works' spent lye of one batch of `tallow_percent` tallow (the rest
/// coconut oil), as the factory runs it with soft water.
fn spent_lye(tallow_percent: u32, e: &ElementTable) -> Lot {
    let f = &works_settings().unwrap().formulation;
    let t = f64::from(tallow_percent) / 100.0;
    let mut parts = Vec::new();
    for (name, share) in [("tallow", t), ("coconut_oil", 1.0 - t)] {
        if share > 0.0 {
            parts.extend(
                lots::fat(name, FAT_KG * share, 0.0, "test", e)
                    .unwrap()
                    .0
                    .components,
            );
        }
    }
    let fat = Lot::new(chemifacta_core::soap::MATERIAL_MIX, "test", parts);
    let soda = lots::soda_ash(FAT_KG * f.soda_ash_per_fat_kg, "test", e).unwrap();
    let lime = Lot::new(
        chemifacta_core::soap::QUICKLIME_RECORD,
        "test",
        vec![Component::Phase {
            species: Species::Lime,
            mol: FAT_KG * f.quicklime_per_fat_kg / molar("CaO", e),
        }],
    );
    let salt = lots::salt(FAT_KG * f.salt_per_fat_kg, "test", e).unwrap();
    let water_c = lots::water(FAT_KG * f.causticize_water_per_fat_kg, "test", e).unwrap();
    let water_k = lots::water(FAT_KG * f.kettle_water_per_fat_kg, "test", e).unwrap();
    run_batch(
        SoapBatchInput {
            fat: &fat,
            soda_ash: &soda,
            quicklime: &lime,
            salt: &salt,
            water_causticize: &water_c,
            water_kettle: &water_k,
            caustic: None,
        },
        e,
    )
    .unwrap()
    .effluent_aq
    .lot(MATERIAL_SPENT_LYE, "test")
}

fn hydrochloric(h_mol: f64, water_kg: f64, e: &ElementTable) -> Lot {
    Lot::new(
        "material.hydrochloric_acid",
        "test",
        vec![
            chemical(WATER_RECORD, "H2O", "l", water_kg / molar("H2O", e)),
            chemical(H_PLUS_RECORD, "H+", "aq", h_mol),
            chemical(CL_MINUS_RECORD, "Cl-", "aq", h_mol),
        ],
    )
}

fn sulfuric(h2so4_mol: f64, e: &ElementTable) -> Lot {
    Lot::new(
        "material.sulfuric_acid",
        "test",
        vec![
            chemical(SULFURIC_RECORD, "H2SO4", "l", h2so4_mol),
            chemical(
                WATER_RECORD,
                "H2O",
                "l",
                h2so4_mol * molar("H2SO4", e) * 0.3 / molar("H2O", e),
            ),
            Component::Unresolved {
                record: "acid:test-impurity".into(),
                mass_kg: 0.05,
            },
        ],
    )
}

fn empty() -> Lot {
    Lot::new(chemifacta_core::soap::MATERIAL_MIX, "none", Vec::new())
}

fn mass(lot: &Lot, e: &ElementTable) -> f64 {
    lot.mass_kg(e).unwrap()
}

fn gas_kg(gas: &BTreeMap<String, f64>, e: &ElementTable) -> f64 {
    gas.iter().map(|(f, n)| n * molar(f, e)).sum()
}

/// Elements in = elements out (crude, salt and gas).
fn assert_balanced(before: &[&Lot], out: &RecoveryOutput, e: &ElementTable) {
    let mut a: BTreeMap<String, f64> = BTreeMap::new();
    for lot in before {
        for (el, n) in lot.element_mol(e).unwrap() {
            *a.entry(el).or_default() += n;
        }
    }
    let mut b: BTreeMap<String, f64> = BTreeMap::new();
    for lot in [&out.crude, &out.salt] {
        for (el, n) in lot.element_mol(e).unwrap() {
            *b.entry(el).or_default() += n;
        }
    }
    for (formula, n) in &out.off_gas_mol {
        let counts = chemifacta_core::formula::Formula::parse(formula, e).unwrap();
        for (el, k) in counts.composition() {
            *b.entry(el.clone()).or_default() += f64::from(*k) * n;
        }
    }
    assert_eq!(
        a.keys().collect::<Vec<_>>(),
        b.keys().collect::<Vec<_>>(),
        "elements"
    );
    for (el, n) in &a {
        assert!(
            (n - b[el]).abs() <= 1e-9 * n.abs().max(1e-9),
            "{el}: {n} in, {} out",
            b[el]
        );
    }
    let in_kg: f64 = before.iter().map(|l| mass(l, e)).sum();
    let out_kg = mass(&out.crude, e) + mass(&out.salt, e) + gas_kg(&out.off_gas_mol, e);
    assert!((in_kg - out_kg).abs() < 1e-6 * in_kg, "{in_kg} {out_kg}");
}

#[test]
fn the_crude_conserves_everything_and_comes_near_80_percent() {
    let e = ElementTable::builtin().unwrap();
    let s = chemifacta_core::soap::recovery::recovery_settings().unwrap();
    for tallow in [100u32, 60, 0] {
        let lye = spent_lye(tallow, &e);
        let demand = acid_demand_mol(&lye, &e).unwrap();
        assert!(demand > 0.0);
        let amounts = Amounts::of(&lye, &e).unwrap();
        let expected = amounts.ion(Ion::Hydroxide)
            + 2.0 * amounts.ion(Ion::Carbonate)
            + amounts.ion(Ion::Bicarbonate)
            - amounts.ion(Ion::Hydrogen);
        assert!((demand - expected).abs() < 1e-9 * demand);
        let acid = hydrochloric(demand, demand * 0.15, &e);
        assert_eq!(hydrochloric_h_mol(&acid).unwrap(), demand);
        let nothing = empty();
        let input = RecoveryInput {
            lye: &lye,
            carried: &nothing,
            hydrochloric: Some(&acid),
            sulfuric: None,
        };
        let out = run_recovery(input, &e).unwrap();
        assert_balanced(&[&lye, &nothing, &acid], &out, &e);
        assert_eq!(out.crude.material, MATERIAL_CRUDE_GLYCERIN);
        // With only salt saturated in its water, the crude is at the target.
        assert!(
            (out.purity - s.crude.glycerol_mass_fraction).abs() < 1e-9,
            "purity {}",
            out.purity
        );
        assert!((glycerol_kg(&out.crude, &e).unwrap() - out.glycerol_kg).abs() < 1e-9);
        assert!((out.glycerol_kg / out.crude_kg - out.purity).abs() < 1e-12);
        assert!((out.neutralized_h_mol - demand).abs() < 1e-9 * demand);
        // Most of the salt of the lye comes back.
        let chloride = amounts.ion(Ion::Chloride) + demand;
        let back = out.recovered_salt_kg / (chloride * molar("NaCl", &e));
        assert!(back > 0.9 && back < 1.0, "salt back {back}");
        assert!((mass(&out.salt, &e) - out.recovered_salt_kg).abs() < 1e-9);
        // The carbonate leaves as carbon dioxide.
        assert!(out.off_gas_mol["CO2"] > 0.0 && out.off_gas_mol["H2O"] > 0.0);
        // The heat: the lye's water boils off.
        assert!(out.heat.evap_j > out.heat.sensible_j && out.heat.wall_j > 0.0);
        assert!(
            (out.heat.total_j - out.heat.sensible_j - out.heat.evap_j - out.heat.wall_j).abs()
                < 1.0
        );
        // The same input gives the same output.
        let again = run_recovery(input, &e).unwrap();
        assert_eq!(again.crude, out.crude);
        assert_eq!(again.salt, out.salt);
    }
}

#[test]
fn the_yield_is_of_the_size_the_old_works_report() {
    // SOAPMKT1a 5 (1908): 100 kg of tallow give 9 kg of 80 % crude (7.2 kg
    // pure), of coconut oil 12 kg (9.6 kg). Not fitted: only the size.
    let e = ElementTable::builtin().unwrap();
    for (tallow, reported) in [(100u32, 7.2), (0, 9.6)] {
        let lye = spent_lye(tallow, &e);
        let acid = hydrochloric(acid_demand_mol(&lye, &e).unwrap(), 5.0, &e);
        let nothing = empty();
        let out = run_recovery(
            RecoveryInput {
                lye: &lye,
                carried: &nothing,
                hydrochloric: Some(&acid),
                sulfuric: None,
            },
            &e,
        )
        .unwrap();
        let per_100 = out.glycerol_kg / FAT_KG * 100.0;
        assert!(
            (per_100 / reported - 1.0).abs() < 0.2,
            "tallow {tallow}: {per_100:.2} kg pure per 100 kg fat, reported {reported}"
        );
    }
}

#[test]
fn sulfuric_acid_leaves_sodium_sulfate_in_the_crude() {
    let e = ElementTable::builtin().unwrap();
    let lye = spent_lye(100, &e);
    let demand = acid_demand_mol(&lye, &e).unwrap();
    // Hydrochloric acid for half, sulfuric acid for the rest.
    let hcl = hydrochloric(0.5 * demand, 10.0, &e);
    let sulf = sulfuric(0.25 * demand, &e);
    let carried = chemifacta_core::soap::lots::salt(0.4, "river", &e).unwrap();
    let out = run_recovery(
        RecoveryInput {
            lye: &lye,
            carried: &carried,
            hydrochloric: Some(&hcl),
            sulfuric: Some(&sulf),
        },
        &e,
    )
    .unwrap();
    assert_balanced(&[&lye, &carried, &hcl, &sulf], &out, &e);
    assert!(out.purity < 0.75, "purity {}", out.purity);
    let sulfate: f64 = out
        .crude
        .components
        .iter()
        .map(|c| match c {
            Component::Chemical { formula, mol, .. } if formula == "SO4^2-" => *mol,
            _ => 0.0,
        })
        .sum();
    assert!((sulfate - 0.25 * demand).abs() < 1e-9 * demand);
    assert!(out.crude.unresolved_kg().contains_key("acid:test-impurity"));
}

#[test]
fn recovery_refuses_what_it_cannot_take() {
    let e = ElementTable::builtin().unwrap();
    let lye = spent_lye(60, &e);
    let demand = acid_demand_mol(&lye, &e).unwrap();
    let nothing = empty();
    let run = |lye: &Lot, hcl: Option<&Lot>, sulf: Option<&Lot>| {
        run_recovery(
            RecoveryInput {
                lye,
                carried: &nothing,
                hydrochloric: hcl,
                sulfuric: sulf,
            },
            &e,
        )
    };
    // Not enough acid.
    assert!(run(&lye, None, None).is_err());
    let short = hydrochloric(0.99 * demand, 1.0, &e);
    assert!(run(&lye, Some(&short), None).is_err());
    // The wrong acid lots.
    let enough = hydrochloric(demand, 1.0, &e);
    assert!(run(&lye, Some(&sulfuric(demand, &e)), None).is_err());
    assert!(run(&lye, None, Some(&enough)).is_err());
    // A lye without glycerol, or not a liquor.
    let mut no_glycerol = Amounts::of(&lye, &e).unwrap();
    no_glycerol.glycerol = 0.0;
    assert!(
        run(
            &no_glycerol.lot(MATERIAL_SPENT_LYE, "test"),
            Some(&enough),
            None
        )
        .is_err()
    );
    let mut with_salt = lye.clone();
    with_salt
        .components
        .extend(lots::salt(1.0, "test", &e).unwrap().components);
    assert!(run(&with_salt, Some(&enough), None).is_err());
    assert!(acid_demand_mol(&with_salt, &e).is_err());
    // Settings outside their ranges.
    let bad = RECOVERY_SOURCE.replace(
        "glycerol_mass_fraction = 0.80",
        "glycerol_mass_fraction = 1.2",
    );
    assert!(RecoverySettings::from_toml(&bad).is_err());
}

#[test]
#[ignore]
fn report_recovery_numbers() {
    let e = ElementTable::builtin().unwrap();
    let coal_lot = Lot::coal(
        &carbonization::pilot().unwrap().entries[0].analysis(),
        1.0,
        &e,
    )
    .unwrap();
    let coal = kiln::fuel(&coal_lot, &e).unwrap();
    for tallow in [100u32, 60, 0] {
        let lye = spent_lye(tallow, &e);
        let demand = acid_demand_mol(&lye, &e).unwrap();
        let acid = hydrochloric(demand, 0.0, &e);
        let nothing = empty();
        let out = run_recovery(
            RecoveryInput {
                lye: &lye,
                carried: &nothing,
                hydrochloric: Some(&acid),
                sulfuric: None,
            },
            &e,
        )
        .unwrap();
        eprintln!(
            "tallow {tallow}: crude {:.2} kg ({:.2} per 100 kg fat), pure {:.2} ({:.2}), purity {:.4}, HCl {:.2} kg (H2SO4 {:.2} kg), salt back {:.1} kg, water off {:.1} kg, CO2 {:.2} kg, heat {:.2} GJ, coal {:.1} kg",
            out.crude_kg,
            out.crude_kg / FAT_KG * 100.0,
            out.glycerol_kg,
            out.glycerol_kg / FAT_KG * 100.0,
            out.purity,
            demand * molar("HCl", &e),
            0.5 * demand * molar("H2SO4", &e),
            out.recovered_salt_kg,
            out.evaporated_water_kg,
            out.off_gas_mol.get("CO2").copied().unwrap_or(0.0) * molar("CO2", &e),
            out.heat.total_j / 1e9,
            out.heat.fuel_kg(&coal).unwrap()
        );
    }
}
