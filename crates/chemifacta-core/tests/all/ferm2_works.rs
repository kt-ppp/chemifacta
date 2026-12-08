//! FERM2-3: the pharmaceutical, solvent and refinery works' chemistry: every
//! product meets its standard, a day is the same twice (determinism), the vats
//! scale linearly, and the elements of a day balance against the merchants'
//! chemicals (docs/core/FERM2-3.md).

use chemifacta_core::{
    metallurgy::lot::{Component, Lot},
    pharma::{
        Tables,
        works::{self as w, PharmaMake, Practice, SolventMake},
    },
    works_bridge::Batch,
};

fn t() -> Tables {
    Tables::builtin().unwrap()
}

fn chem(record: &str, formula: &str, phase: &str, kg: f64, molar: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol: kg / molar,
    }
}

fn phenol(kg: f64) -> Lot {
    Lot::new(
        "material.phenol",
        "test",
        vec![chem("substance.phenol", "C6H5OH", "l", kg, 0.094_11)],
    )
}

fn acetic(kg: f64) -> Lot {
    Lot::new(
        "material.acetic",
        "test",
        vec![chem("substance.acetic_acid", "CH3COOH", "l", kg, 0.060_05)],
    )
}

fn ethanol(kg: f64) -> Lot {
    Lot::new(
        "material.ethanol",
        "test",
        vec![
            chem("substance.ethanol", "C2H5OH", "l", kg, 0.046_07),
            Component::Chemical {
                record: "species.legacy_001".into(),
                formula: "H2O".into(),
                phase: "l".into(),
                mol: kg * 0.1 / 0.018_015,
            },
        ],
    )
}

fn feed_of(make: PharmaMake, kg: f64, t: &Tables) -> Lot {
    match make {
        PharmaMake::SalicylicKolbe | PharmaMake::SalicylicSchmitt => phenol(kg),
        PharmaMake::Acetanilide => acetic(kg),
        PharmaMake::Aspirin => {
            w::run_pharma(PharmaMake::SalicylicSchmitt, &phenol(kg * 1.4), t)
                .unwrap()
                .product
        }
    }
}

fn syrup(kg: f64) -> Lot {
    use chemifacta_core::food;
    Lot::new(
        "material.sugar_syrup",
        "test",
        vec![
            chem("species.legacy_001", "H2O", "l", 0.6 * kg, 0.018_015),
            chem(food::SUCROSE, "C12H22O11", "aq", 0.4 * kg, 0.342_30),
        ],
    )
}

#[test]
fn every_pharma_and_solvent_product_meets_its_standard() {
    let t = t();
    for make in PharmaMake::ALL {
        let b = w::run_pharma(make, &feed_of(make, 100.0, &t), &t).unwrap();
        assert!(
            w::meets_spec(make.product(), &b.product, &t).unwrap(),
            "{make:?}: {:?}",
            w::spec_failures(make.product(), &b.product, &t)
        );
    }
    for make in SolventMake::ALL {
        let b = w::run_solvent(make, &ethanol(100.0), &t).unwrap();
        assert!(
            w::meets_spec(make.product(), &b.product, &t).unwrap(),
            "{make:?}: {:?}",
            w::spec_failures(make.product(), &b.product, &t)
        );
    }
}

#[test]
fn a_day_is_the_same_twice_and_many_vats_scale_linearly() {
    let t = t();
    let one = w::run_pharma(PharmaMake::Acetanilide, &acetic(100.0), &t).unwrap();
    let again = w::run_pharma(PharmaMake::Acetanilide, &acetic(100.0), &t).unwrap();
    let kg = |b: &chemifacta_core::works_bridge::Batch| b.product.mass_kg(&t.elements).unwrap();
    assert_eq!(kg(&one), kg(&again));
    assert_eq!(one.merchants, again.merchants);
    // 100 kg is two vats of 50 kg (FIX7), 1000 kg twenty: ten times the product.
    let big = w::run_pharma(PharmaMake::Acetanilide, &acetic(1000.0), &t).unwrap();
    let ratio = kg(&big) / kg(&one);
    assert!((ratio - 10.0).abs() < 1e-6, "{ratio}");
    assert!(w::meets_spec(PharmaMake::Acetanilide.product(), &big.product, &t).unwrap());
}

/// Element moles of a lot.
fn elements_of(
    lot: &Lot,
    t: &Tables,
    into: &mut std::collections::BTreeMap<String, f64>,
    sign: f64,
) {
    for (e, n) in lot.element_mol(&t.elements).unwrap() {
        *into.entry(e).or_insert(0.0) += sign * n;
    }
}

fn bought(b: &Batch, code: &str) -> f64 {
    b.merchants
        .iter()
        .filter(|(c, _)| *c == code)
        .map(|(_, kg)| kg)
        .sum()
}

fn day(practice: Practice, make: &str, t: &Tables) -> (Lot, Batch) {
    match make {
        "acetanilide" => {
            let feed = acetic(100.0);
            let b = w::run_pharma_as(PharmaMake::Acetanilide, &feed, practice, t).unwrap();
            (feed, b)
        }
        "aspirin" => {
            let feed = feed_of(PharmaMake::Aspirin, 100.0, t);
            let b = w::run_pharma_as(PharmaMake::Aspirin, &feed, practice, t).unwrap();
            (feed, b)
        }
        _ => {
            let feed = ethanol(100.0);
            let b = w::run_solvent_as(SolventMake::Chloroform, &feed, practice, t).unwrap();
            (feed, b)
        }
    }
}

/// The merchants' chemicals are the only thing a day takes from outside: no
/// element of the product and the wastes is short of what the feed and the
/// river's water bring (returned streams are not counted twice), and what the
/// merchants must then have brought is not more than they sold.
#[test]
fn the_elements_of_a_day_balance() {
    let t = t();
    // Elements only the merchants bring, with the kg of them in a kg sold.
    let of = [
        ("acetanilide", "N", w::ANILINE_CODE, 14.007 / 93.13),
        // 35 % of available chlorine, as bound chlorine and chloride.
        ("chloroform", "Cl", w::BLEACHING_POWDER, 0.35),
    ];
    for practice in [Practice::Ferm2, Practice::Fix7] {
        for make in ["acetanilide", "aspirin", "chloroform"] {
            let (feed, b) = day(practice, make, &t);
            let mut left = std::collections::BTreeMap::new();
            elements_of(&b.product, &t, &mut left, 1.0);
            for o in &b.wastes {
                elements_of(&o.lot, &t, &mut left, 1.0);
            }
            elements_of(&feed, &t, &mut left, -1.0);
            let water = b.kept_water_kg / 0.018_015;
            *left.entry("H".into()).or_insert(0.0) -= 2.0 * water;
            *left.entry("O".into()).or_insert(0.0) -= water;
            for (element, mol) in &left {
                assert!(
                    *mol > -1e-5 * water.max(1.0),
                    "{make} {practice:?} {element} {mol}"
                );
            }
            for (_, element, code, share) in of.iter().filter(|x| x.0 == make) {
                let molar = if *element == "N" { 0.014_007 } else { 0.035_45 };
                let got = left.get(*element).copied().unwrap_or(0.0) * molar;
                let sold = bought(&b, code) * share;
                assert!(
                    got > 0.0 && got <= sold * 1.05,
                    "{make} {practice:?} {element}: {got} kg of {sold}"
                );
            }
            let ports: std::collections::BTreeSet<_> = b.wastes.iter().map(|o| &o.port).collect();
            assert_eq!(ports.len(), b.wastes.len(), "{make}: a port releases once");
        }
    }
}

/// The region adds up releases by port, so a works built before FIX7 and one
/// built after it must release the same material at the same port.
#[test]
fn both_practices_release_the_same_material_at_a_port() {
    let t = t();
    for make in ["acetanilide", "aspirin", "chloroform"] {
        let ports = |practice| -> std::collections::BTreeMap<String, String> {
            let (_, b) = day(practice, make, &t);
            b.wastes
                .iter()
                .map(|o| (o.port.clone(), o.lot.material.clone()))
                .collect()
        };
        let before = ports(Practice::Ferm2);
        for (port, material) in ports(Practice::Fix7) {
            if let Some(old) = before.get(&port) {
                assert_eq!(old, &material, "{make} {port}");
            }
        }
    }
}

/// FIX7: the works use their materials as the works of the time did, within
/// reach of the equations; the FERM2 practice is kept as it was.
#[test]
fn the_works_use_what_the_equations_and_the_old_works_say() {
    let t = t();
    let per_kg = |practice, make: &str, code: &str| {
        let (_, b) = day(practice, make, &t);
        bought(&b, code) / b.product.mass_kg(&t.elements).unwrap()
    };
    let within = |value: f64, low: f64, high: f64| {
        assert!(
            (low..=high).contains(&value),
            "{value} not in {low}..{high}"
        );
    };
    // Aniline: 0.689 kg a kg by the equation.
    within(
        per_kg(Practice::Fix7, "acetanilide", w::ANILINE_CODE),
        0.689,
        0.78,
    );
    within(
        per_kg(Practice::Ferm2, "acetanilide", w::ANILINE_CODE),
        7.4,
        7.7,
    );
    // Anhydride: 0.567 by the equation, 0.667 by Ullmann's charge.
    within(
        per_kg(Practice::Fix7, "aspirin", w::ACETIC_ANHYDRIDE),
        0.8,
        1.05,
    );
    within(
        per_kg(Practice::Ferm2, "aspirin", w::ACETIC_ANHYDRIDE),
        3.1,
        3.5,
    );
    within(per_kg(Practice::Fix7, "aspirin", w::ETHANOL_90), 0.0, 1.0);
    within(
        per_kg(Practice::Ferm2, "aspirin", w::ETHANOL_90),
        10.0,
        11.0,
    );
    // Bleaching powder: Molinari's works used 13 kg a kg of chloroform.
    within(
        per_kg(Practice::Fix7, "chloroform", w::BLEACHING_POWDER),
        6.6,
        13.0,
    );
    within(
        per_kg(Practice::Ferm2, "chloroform", w::BLEACHING_POWDER),
        27.0,
        28.0,
    );
    // Alcohol: Molinari used 100 kg for 100 kg of chloroform.
    let (feed, b) = day(Practice::Fix7, "chloroform", &t);
    let alcohol = feed.mass_kg(&t.elements).unwrap() * 0.9;
    within(alcohol / b.product.mass_kg(&t.elements).unwrap(), 0.9, 1.15);
    for make in ["acetanilide", "aspirin", "chloroform"] {
        let (_, b) = day(Practice::Fix7, make, &t);
        let product = match make {
            "acetanilide" => PharmaMake::Acetanilide.product(),
            "aspirin" => PharmaMake::Aspirin.product(),
            _ => SolventMake::Chloroform.product(),
        };
        assert!(w::meets_spec(product, &b.product, &t).unwrap(), "{make}");
        assert_eq!(day(Practice::Fix7, make, &t).1.merchants, b.merchants);
    }
    // Salicylic acid of either route makes standard aspirin.
    let kolbe = w::run_pharma(PharmaMake::SalicylicKolbe, &phenol(140.0), &t)
        .unwrap()
        .product;
    let b = w::run_pharma(PharmaMake::Aspirin, &kolbe, &t).unwrap();
    assert!(w::meets_spec(PharmaMake::Aspirin.product(), &b.product, &t).unwrap());
}

#[test]
fn the_refinery_makes_standard_sugar_and_keeps_its_black() {
    use chemifacta_core::food::{self, works as fw};
    let t = food::Tables::builtin().unwrap();
    let day1 = fw::run_refinery(&syrup(1000.0), None, &t).unwrap();
    assert!(
        fw::meets_spec(
            food::view::Product::GranulatedSugar,
            &day1.batch.product,
            &t
        )
        .unwrap()
    );
    assert!(day1.sucrose_out_kg > 0.4 * day1.sucrose_in_kg);
    // The black of the first day makes up the second's: less is bought.
    let day2 = fw::run_refinery(&syrup(1000.0), Some(&day1.char_back), &t).unwrap();
    let bought = |b: &fw::RefineryBatch| -> f64 {
        b.batch
            .merchants
            .iter()
            .filter(|(c, _)| *c == fw::FRESH_BONE_CHAR)
            .map(|(_, k)| k)
            .sum()
    };
    assert!(
        bought(&day2) < bought(&day1),
        "{} {}",
        bought(&day2),
        bought(&day1)
    );
    let again = fw::run_refinery(&syrup(1000.0), Some(&day1.char_back), &t).unwrap();
    assert_eq!(bought(&day2), bought(&again));
}
