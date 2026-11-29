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
            solubilities_at_boil,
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
    for lot in [&out.crude, &out.salt, &out.sulfate] {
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
    let out_kg = mass(&out.crude, e)
        + mass(&out.salt, e)
        + mass(&out.sulfate, e)
        + gas_kg(&out.off_gas_mol, e);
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

/// The moles of `formula` in a lot.
fn lot_mol(lot: &Lot, formula: &str) -> f64 {
    lot.components
        .iter()
        .map(|c| match c {
            Component::Chemical {
                formula: f, mol, ..
            } if f == formula => *mol,
            _ => 0.0,
        })
        .sum()
}

/// The crude's dissolved sodium chloride and sulfate, mol per kg of its water.
fn dissolved(out: &RecoveryOutput, e: &ElementTable) -> (f64, f64) {
    let water_kg = lot_mol(&out.crude, "H2O") * molar("H2O", e);
    (
        lot_mol(&out.crude, "Cl-") / water_kg,
        lot_mol(&out.crude, "SO4^2-") / water_kg,
    )
}

#[test]
fn the_sodium_sulfate_the_water_cannot_hold_leaves_with_the_salt() {
    let e = ElementTable::builtin().unwrap();
    let lye = spent_lye(100, &e);
    let demand = acid_demand_mol(&lye, &e).unwrap();
    let (nacl_alone, sulfate_alone) = solubilities_at_boil(&e).unwrap();
    // The NaCl-water and Na2SO4-water solubilities at 100 C.
    assert!((6.0..7.5).contains(&nacl_alone), "{nacl_alone}");
    assert!((2.5..3.5).contains(&sulfate_alone), "{sulfate_alone}");
    let nothing = empty();
    let carried = chemifacta_core::soap::lots::salt(0.4, "river", &e).unwrap();
    let run = |hcl: Option<&Lot>, sulf: &Lot, carried: &Lot| {
        let out = run_recovery(
            RecoveryInput {
                lye: &lye,
                carried,
                hydrochloric: hcl,
                sulfuric: Some(sulf),
            },
            &e,
        )
        .unwrap();
        let mut before = vec![&lye, carried, sulf];
        before.extend(hcl);
        assert_balanced(&before, &out, &e);
        out
    };
    // All with sulfuric acid, then half of it with hydrochloric acid.
    let all = run(None, &sulfuric(0.5 * demand, &e), &nothing);
    let half = hydrochloric(0.5 * demand, 10.0, &e);
    let some = run(Some(&half), &sulfuric(0.25 * demand, &e), &carried);
    for (out, sulfate_in) in [(&all, 0.5 * demand), (&some, 0.25 * demand)] {
        assert!(out.recovered_sulfate_kg > 0.0 && out.recovered_salt_kg > 0.0);
        assert!((mass(&out.sulfate, &e) - out.recovered_sulfate_kg).abs() < 1e-9);
        // What does not crystallize stays dissolved in the crude.
        let left = lot_mol(&out.crude, "SO4^2-") + lot_mol(&out.sulfate, "Na2SO4");
        assert!((left - sulfate_in).abs() < 1e-9 * sulfate_in);
        // The two crystals part: the salt for the next batch is NaCl alone.
        assert_eq!(lot_mol(&out.salt, "Na2SO4"), 0.0);
        assert!(lot_mol(&out.salt, "NaCl") > 0.0);
        assert_eq!(lot_mol(&out.sulfate, "NaCl"), 0.0);
        // Each salt dissolves less than alone; the crude keeps only what
        // dissolves, and comes near the target.
        let (cl, so4) = dissolved(out, &e);
        assert!(cl < nacl_alone && so4 < 0.5 * sulfate_alone, "{cl} {so4}");
        assert!(out.purity > 0.77 && out.purity < 0.80, "{}", out.purity);
    }
    // With both solids present at one temperature the liquor is fixed (the
    // phase rule), however much of each crystallized.
    let (a, b) = (dissolved(&all, &e), dissolved(&some, &e));
    assert!((a.0 - b.0).abs() < 1e-3 * a.0, "{a:?} {b:?}");
    assert!((a.1 - b.1).abs() < 1e-3 * a.1, "{a:?} {b:?}");
    assert!(
        some.crude
            .unresolved_kg()
            .contains_key("acid:test-impurity")
    );
    // A little sulfuric acid: its sulfate stays dissolved.
    let most = hydrochloric(0.97 * demand, 10.0, &e);
    let little = run(Some(&most), &sulfuric(0.015 * demand, &e), &nothing);
    assert_eq!(little.recovered_sulfate_kg, 0.0);
    assert!(little.sulfate.components.is_empty());
    assert!((lot_mol(&little.crude, "SO4^2-") - 0.015 * demand).abs() < 1e-9 * demand);
    assert!(little.purity < 0.80 && little.purity > all.purity - 0.02);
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
        let sulf = sulfuric(0.5 * demand, &e);
        let s = run_recovery(
            RecoveryInput {
                lye: &lye,
                carried: &nothing,
                hydrochloric: None,
                sulfuric: Some(&sulf),
            },
            &e,
        )
        .unwrap();
        let (cl, so4) = dissolved(&s, &e);
        eprintln!(
            "tallow {tallow} with H2SO4: crude {:.2} kg, purity {:.4}, salt back {:.1} kg, Na2SO4 to scum {:.2} kg, dissolved Na2SO4 {:.2} kg, NaCl {cl:.3} and Na2SO4 {so4:.3} mol/kg water, coal {:.1} kg",
            s.crude_kg,
            s.purity,
            s.recovered_salt_kg,
            s.recovered_sulfate_kg,
            lot_mol(&s.crude, "SO4^2-") * molar("Na2SO4", &e),
            s.heat.fuel_kg(&coal).unwrap()
        );
    }
    let (nacl, sulfate) = solubilities_at_boil(&e).unwrap();
    eprintln!("alone at 100 C: NaCl {nacl:.3}, Na2SO4 {sulfate:.3} mol/kg water");
}
