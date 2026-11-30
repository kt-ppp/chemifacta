//! ORG1f: the tar works' cuts and the alizarin works' recipe
//! (docs/process/ORG1f.md section 2.2).

use std::collections::BTreeMap;

use chemifacta_core::{
    alizarin_works::{self as az, ChainFeed, ChainResult, molar_mass},
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
};

fn elements() -> &'static ElementTable {
    static E: std::sync::OnceLock<ElementTable> = std::sync::OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().unwrap())
}

fn kg(mol: f64, formula: &str) -> f64 {
    mol * molar_mass(formula, elements()).unwrap()
}

fn close(a: f64, b: f64, relative: f64) -> bool {
    (a - b).abs() <= relative * a.abs().max(b.abs()).max(1e-12)
}

/// The per-kg-alizarin table of the research (docs/process/ORG1f.md 2.2):
/// the records and the recipe give the same amounts.
#[test]
fn recipe_matches_the_research_balance_per_kg_of_alizarin() {
    let r = az::requirements(elements()).unwrap();
    let alizarin_kg = kg(r.alizarin_mol, "C14H8O4");
    let per = |kg_of_it: f64| kg_of_it / alizarin_kg;
    let table = [
        ("anthracene", per(kg(1.0, "C14H10")), 1.206),
        ("dichromate", per(kg(r.dichromate_mol, "K2Cr2O7")), 2.41),
        (
            "oxidation acid",
            per(kg(r.oxidation_h2so4_mol, "H2SO4")),
            3.62,
        ),
        (
            "fuming acid",
            per(kg(r.oleum_so3_mol, "SO3") + kg(r.oleum_h2so4_mol, "H2SO4")),
            1.515,
        ),
        ("chalk", per(kg(r.chalk_mol, "CaCO3")), 1.089),
        ("soda ash", per(kg(r.soda_mol, "Na2CO3")), 0.244),
        (
            "silver salt",
            per(kg(r.silver_salt_mol, "C14H7NaO5S")),
            1.429,
        ),
        ("caustic soda", per(kg(r.naoh_mol, "NaOH")), 1.429),
        ("chlorate", per(kg(r.chlorate_mol, "KClO3")), 0.200),
        (
            "precipitation acid",
            per(kg(r.precipitation_h2so4_mol, "H2SO4")),
            1.96,
        ),
    ];
    for (name, got, expected) in table {
        assert!(close(got, expected, 0.01), "{name}: {got} vs {expected}");
    }
    assert!(close(per(r.water_kg), 110.0, 1e-12));
}

fn feed(anthracene_mol: f64) -> ChainFeed {
    let r = az::requirements(elements()).unwrap().times(anthracene_mol);
    ChainFeed {
        anthracene_mol,
        dichromate_mol: r.dichromate_mol,
        oxidation_h2so4_mol: r.oxidation_h2so4_mol,
        oleum_so3_mol: r.oleum_so3_mol,
        oleum_h2so4_mol: r.oleum_h2so4_mol,
        chalk_mol: r.chalk_mol,
        soda_mol: r.soda_mol,
        naoh_mol: r.naoh_mol,
        chlorate_mol: r.chlorate_mol,
        precipitation_h2so4_mol: r.precipitation_h2so4_mol,
        water_kg: r.water_kg,
    }
}

fn input_elements(f: &ChainFeed) -> BTreeMap<String, f64> {
    let water_mol = f.water_kg / molar_mass("H2O", elements()).unwrap();
    let parts: [(&str, f64); 10] = [
        ("C14H10", f.anthracene_mol),
        ("K2Cr2O7", f.dichromate_mol),
        (
            "H2SO4",
            f.oxidation_h2so4_mol + f.oleum_h2so4_mol + f.precipitation_h2so4_mol,
        ),
        ("SO3", f.oleum_so3_mol),
        ("CaCO3", f.chalk_mol),
        ("Na2CO3", f.soda_mol),
        ("NaOH", f.naoh_mol),
        ("KClO3", f.chlorate_mol),
        ("H2O", water_mol),
        ("H2O", 0.0),
    ];
    let mut out = BTreeMap::new();
    for (formula, mol) in parts {
        let lot = Lot::new(
            "material.test",
            "test",
            vec![Component::Chemical {
                record: "test".into(),
                formula: formula.into(),
                phase: "l".into(),
                mol,
            }],
        );
        for (e, n) in lot.element_mol(elements()).unwrap() {
            *out.entry(e).or_insert(0.0) += n;
        }
    }
    out
}

fn output_elements(r: &ChainResult) -> BTreeMap<String, f64> {
    let mut out: BTreeMap<String, f64> = r.residue.clone();
    let mut lots = vec![r.paste("test").unwrap()];
    for pool in [&r.gas, &r.mud, &r.chrome_liquor, &r.liquor, &r.unused] {
        lots.push(az::pool_lot(pool, "material.test", "test"));
    }
    for lot in lots {
        lot.validate(elements()).unwrap();
        for (e, n) in lot.element_mol(elements()).unwrap() {
            *out.entry(e).or_insert(0.0) += n;
        }
    }
    out
}

#[test]
fn a_day_conserves_every_element_and_gives_the_paste() {
    let f = feed(100.0);
    let r = az::run_chain(&f, elements()).unwrap();
    let nominal = az::requirements(elements()).unwrap().times(100.0);
    assert!(close(r.alizarin_mol, nominal.alizarin_mol, 1e-9));
    // 61.5 % on the anthracene, through the four records.
    assert!(close(r.alizarin_mol / 100.0, 0.907 * 0.75 * 0.904, 1e-9));
    let paste = r.paste("test").unwrap();
    let paste_kg = paste.mass_kg(elements()).unwrap();
    assert!(close(kg(r.alizarin_mol, "C14H8O4") / paste_kg, 0.20, 1e-12));
    let (inputs, outputs) = (input_elements(&f), output_elements(&r));
    for key in inputs.keys().chain(outputs.keys()) {
        let a = inputs.get(key).copied().unwrap_or(0.0);
        let b = outputs.get(key).copied().unwrap_or(0.0);
        assert!(close(a, b, 1e-10) || (a - b).abs() < 1e-8, "{key}: {a} {b}");
    }
    // The chromium all ends in the oxidation's liquor, as chromium(III) but
    // for a trace of dichromate.
    let chrome = |formula: &str| {
        r.chrome_liquor
            .iter()
            .filter(|(s, _)| s.formula == formula)
            .map(|(_, mol)| *mol)
            .sum::<f64>()
    };
    let cr3 = 2.0 * chrome("Cr2(SO4)3");
    let cr6 = 2.0 * chrome("K2Cr2O7");
    assert!(close(cr3 + cr6, 2.0 * f.dichromate_mol, 1e-10));
    assert!(cr6 < 1e-3 * cr3, "{cr6} {cr3}");
    // Chalk and soda are used up; nothing is left over of the quinone.
    assert!(r.unused.values().sum::<f64>() < 1e-6, "{:?}", r.unused);
}

#[test]
fn a_day_short_of_reagents_still_closes() {
    let mut f = feed(10.0);
    f.chalk_mol *= 0.5;
    f.soda_mol *= 0.9;
    f.precipitation_h2so4_mol *= 1.2;
    let r = az::run_chain(&f, elements()).unwrap();
    let (inputs, outputs) = (input_elements(&f), output_elements(&r));
    for key in inputs.keys().chain(outputs.keys()) {
        let a = inputs.get(key).copied().unwrap_or(0.0);
        let b = outputs.get(key).copied().unwrap_or(0.0);
        assert!(close(a, b, 1e-10) || (a - b).abs() < 1e-8, "{key}: {a} {b}");
    }
    // A short of the precipitation acid keeps the dye in solution: refused.
    let mut f = feed(10.0);
    f.precipitation_h2so4_mol = 0.0;
    assert!(az::run_chain(&f, elements()).is_err());
}

fn tar_lot(kg: f64) -> Lot {
    // A 900 C coke tar's elements, mass fractions.
    Lot::new(
        "material.coal_tar",
        "test",
        vec![
            Component::Matrix {
                record: "material.coal_tar".into(),
                mass_kg: 0.75 * kg,
                mass_fractions: BTreeMap::from([
                    ("C".into(), 0.90),
                    ("H".into(), 0.06),
                    ("O".into(), 0.025),
                    ("N".into(), 0.01),
                    ("S".into(), 0.005),
                ]),
            },
            // A second matrix of the same tar (merged lots).
            Component::Matrix {
                record: "material.coal_tar".into(),
                mass_kg: 0.25 * kg,
                mass_fractions: BTreeMap::from([("C".into(), 0.92), ("H".into(), 0.08)]),
            },
            Component::Chemical {
                record: "substance.benzene".into(),
                formula: "C6H6".into(),
                phase: "l".into(),
                mol: 0.5,
            },
        ],
    )
}

#[test]
fn the_tar_works_cuts_conserve_elements_and_press_the_cake() {
    let tar = tar_lot(1_000.0);
    let cuts = az::distill_tar(&tar, elements()).unwrap();
    let products = [
        &cuts.crude,
        &cuts.mother_liquor,
        &cuts.light_oil,
        &cuts.middle_oil,
        &cuts.heavy_oil,
        &cuts.pitch,
        &cuts.vent,
    ];
    let mut out = BTreeMap::new();
    let mut mass = 0.0;
    for lot in products {
        lot.validate(elements()).unwrap();
        mass += lot.mass_kg(elements()).unwrap();
        for (e, n) in lot.element_mol(elements()).unwrap() {
            *out.entry(e).or_insert(0.0) += n;
        }
    }
    let tar_kg = tar.mass_kg(elements()).unwrap();
    assert!(close(mass, tar_kg, 1e-9), "{mass} {tar_kg}");
    for (e, n) in tar.element_mol(elements()).unwrap() {
        assert!(close(out[&e], n, 1e-9), "{e}");
    }
    // ORG1c: anthracene 0.330 % of the tar matrix; the cake 40 %.
    let (anthracene_mol, _) = az::crude_parts(&cuts.crude, elements()).unwrap();
    let anthracene_kg = kg(anthracene_mol, "C14H10");
    assert!(
        close(anthracene_kg / 1_000.0, 0.00330, 0.01),
        "{anthracene_kg}"
    );
    let cake = cuts.crude.mass_kg(elements()).unwrap();
    assert!(close(anthracene_kg / cake, 0.40, 1e-12));
    // The pitch is the largest product (about 57 % of dry tar).
    let pitch = cuts.pitch.mass_kg(elements()).unwrap();
    assert!(close(pitch / 1_000.0, 0.568, 0.01), "{pitch}");
    assert!(cuts.heat_j > 0.0 && cuts.condenser_j > 0.0);
    // The aggregate is linear in mass.
    let twice = az::distill_tar(&tar_lot(2_000.0), elements()).unwrap();
    let double = twice.mother_liquor.mass_kg(elements()).unwrap();
    // The benzene of the gas side is not doubled in this test lot.
    assert!(close(
        double,
        2.0 * cuts.mother_liquor.mass_kg(elements()).unwrap(),
        1e-9
    ));
    println!(
        "per kg tar: heat {:.0} kJ, condenser {:.0} kJ",
        cuts.heat_j / 1_000.0 / 1_000.0,
        cuts.condenser_j / 1_000.0 / 1_000.0
    );
}
