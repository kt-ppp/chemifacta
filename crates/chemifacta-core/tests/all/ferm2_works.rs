//! FERM2-3: the pharmaceutical, solvent and refinery works' chemistry: every
//! product meets its standard, a day is the same twice (determinism), the vats
//! scale linearly, and the elements of a day balance against the merchants'
//! chemicals (docs/core/FERM2-3.md).

use chemifacta_core::{
    metallurgy::lot::{Component, Lot},
    pharma::{
        Tables,
        works::{self as w, PharmaMake, SolventMake},
    },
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
    // 1000 kg is five vats of 200 kg: ten times the product of 100 kg.
    let big = w::run_pharma(PharmaMake::Acetanilide, &acetic(1000.0), &t).unwrap();
    let ratio = kg(&big) / kg(&one);
    assert!((ratio - 10.0).abs() < 1e-6, "{ratio}");
    assert!(w::meets_spec(PharmaMake::Acetanilide.product(), &big.product, &t).unwrap());
}

/// The merchants' chemicals are the only thing a day takes from outside: the
/// elements of the product, the wastes and the kept water are the feed's, the
/// merchants' and the river's.
#[test]
fn the_elements_of_a_day_balance() {
    let t = t();
    let feed = acetic(100.0);
    let b = w::run_pharma(PharmaMake::Acetanilide, &feed, &t).unwrap();
    let out = |lot: &Lot| {
        let mut m = std::collections::BTreeMap::new();
        for (e, n) in lot.element_mol(&t.elements).unwrap() {
            *m.entry(e).or_insert(0.0) += n;
        }
        m
    };
    let mut outputs = out(&b.product);
    for o in &b.wastes {
        for (e, n) in out(&o.lot) {
            *outputs.entry(e).or_insert(0.0) += n;
        }
    }
    let inputs = out(&feed);
    // Carbon: nothing but the feed and the aniline brings it.
    let c_in = inputs.get("C").copied().unwrap_or(0.0);
    let c_out = outputs.get("C").copied().unwrap_or(0.0);
    let aniline_kg: f64 = b
        .merchants
        .iter()
        .filter(|(c, _)| *c == w::ANILINE_CODE)
        .map(|(_, k)| k)
        .sum();
    let c_aniline = aniline_kg / 0.093_13 * 6.0;
    assert!(
        (c_out - (c_in + c_aniline)).abs() / c_out < 1e-4, // the aniline's molar mass is rounded
        "C out {c_out} in {c_in} + aniline {c_aniline}"
    );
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
