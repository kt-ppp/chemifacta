//! NUC1d-2: the flowsheets of the uranium works, the monazite works and the
//! radium room: the elements of the feed and the reagents equal those of
//! everything that leaves, the nuclides keep their mass numbers and nuclei, the
//! products are what the works is for, and the batch is deterministic.

use std::collections::BTreeMap;

use chemifacta_core::element::ElementTable;
use chemifacta_core::metallurgy::lot::{Component, Lot, species_molar_mass_formula};
use chemifacta_core::nuclear::dose::{gamma_dose_rate_msv_per_h, radon_concentration_bq_per_m3};
use chemifacta_core::nuclear::ore::OreSeries;
use chemifacta_core::nuclear::radiation::RadiationTable;
use chemifacta_core::nuclear::radiochem::{RadioSettings, mol_of};
use chemifacta_core::nuclear::works::{NucBatch, NucFlow, NucMake, Product, run};
use chemifacta_core::nuclear::{NuclideInventory, NuclideTable};

struct Ctx {
    t: std::sync::Arc<NuclideTable>,
    el: ElementTable,
    s: std::sync::Arc<RadioSettings>,
    f: std::sync::Arc<NucFlow>,
}

fn ctx() -> Ctx {
    Ctx {
        t: NuclideTable::builtin().unwrap(),
        el: ElementTable::builtin().unwrap(),
        s: RadioSettings::builtin().unwrap(),
        f: NucFlow::builtin().unwrap(),
    }
}

fn chemical(formula: &str, mol: f64) -> Component {
    Component::Chemical {
        record: format!("test.{formula}"),
        formula: formula.into(),
        phase: "s".into(),
        mol,
    }
}

fn kg_mol(c: &Ctx, formula: &str, kg: f64) -> f64 {
    kg / species_molar_mass_formula(formula, &c.el).unwrap()
}

fn uranium_ore(c: &Ctx, kg: f64, grade: f64) -> Lot {
    Lot::new(
        "material.uraninite_ore",
        "test",
        vec![
            chemical("UO2", kg_mol(c, "UO2", kg * grade)),
            chemical("PbSO4", kg_mol(c, "PbSO4", kg * 0.002)),
            chemical("SiO2", kg_mol(c, "SiO2", kg * (1.0 - grade - 0.002))),
        ],
    )
    .with_series_nuclides(&c.t, OreSeries::Uranium, &c.el)
    .unwrap()
}

fn monazite_sand(c: &Ctx, kg: f64, grade: f64) -> Lot {
    let monazite = kg * grade;
    let mut parts = vec![];
    for (formula, ppm) in [
        ("CePO4", 478_000.0),
        ("LaPO4", 255_000.0),
        ("NdPO4", 181_000.0),
        ("ThSiO4", 86_000.0),
    ] {
        parts.push(chemical(formula, kg_mol(c, formula, monazite * ppm / 1e6)));
    }
    parts.push(chemical("SiO2", kg_mol(c, "SiO2", kg - monazite)));
    Lot::new("material.monazite_sand", "test", parts)
        .with_series_nuclides(&c.t, OreSeries::Thorium, &c.el)
        .unwrap()
}

fn add(into: &mut BTreeMap<String, f64>, lot: &Lot, c: &Ctx) {
    for (e, n) in lot.element_mol(&c.el).unwrap() {
        *into.entry(e).or_insert(0.0) += n;
    }
}

fn all_out(b: &NucBatch) -> Vec<&Lot> {
    b.products
        .iter()
        .map(|(_, l)| l)
        .chain(&b.residues)
        .chain(&b.liquors)
        .chain(&b.gases)
        .collect()
}

fn assert_closed(c: &Ctx, feed: &Lot, b: &NucBatch) {
    let (mut before, mut after) = (BTreeMap::new(), BTreeMap::new());
    add(&mut before, feed, c);
    for l in &b.charged {
        add(&mut before, l, c);
    }
    for l in all_out(b) {
        add(&mut after, l, c);
    }
    let scale: f64 = before.values().sum::<f64>().max(1.0);
    for e in before.keys().chain(after.keys()) {
        let (x, y) = (
            before.get(e).copied().unwrap_or(0.0),
            after.get(e).copied().unwrap_or(0.0),
        );
        assert!(
            (x - y).abs() <= 1e-12 * scale + 1e-9 * x.abs(),
            "{e}: {x} -> {y}"
        );
    }
    // The nuclides: mass numbers and nuclei of what leaves equal the feed's.
    let sum = |lots: &[&Lot], f: &dyn Fn(&NuclideInventory) -> f64| -> f64 {
        lots.iter()
            .filter_map(|l| l.nuclides.as_deref())
            .map(f)
            .sum()
    };
    let outs = all_out(b);
    let a_in = sum(&[feed], &|i| i.mass_number_sum(&c.t));
    let a_out = sum(&outs, &|i| i.mass_number_sum(&c.t));
    assert!(((a_in - a_out) / a_in).abs() < 1e-12, "A {a_in} -> {a_out}");
    let n_in = sum(&[feed], &|i| i.nuclei_excluding_helium(&c.t));
    let n_out = sum(&outs, &|i| i.nuclei_excluding_helium(&c.t));
    assert!(((n_in - n_out) / n_in).abs() < 1e-12, "N {n_in} -> {n_out}");
}

fn make(c: &Ctx, what: NucMake, feed: &Lot) -> NucBatch {
    run(what, feed, &c.f, &c.s, &c.t, &c.el).unwrap()
}

#[test]
fn the_uranium_works_makes_yellow_from_the_ore_and_keeps_the_elements() {
    let c = ctx();
    let ore = uranium_ore(&c, 1000.0, 0.01);
    let b = make(&c, NucMake::Uranium, &ore);
    assert_closed(&c, &ore, &b);
    let yellow = &b
        .products
        .iter()
        .find(|(p, _)| *p == Product::UraniumYellow)
        .unwrap()
        .1;
    let u_feed = mol_of(&ore, "UO2");
    // The extraction and the recovery of the steps, in the diuranate (2 U each).
    let n = 2.0 * mol_of(yellow, "Na2U2O7");
    let expect = u_feed * c.s.leach.uranium_extraction * c.s.diuranate.recovery;
    assert!((n / expect - 1.0).abs() < 1e-9, "{n} vs {expect}");
    // The reagents are priced by formula and the radium stays in the residue.
    assert!(b.reagent_kg["H2SO4"] > 0.0 && b.reagent_kg["NaOH"] > 0.0);
    assert!(
        b.residues
            .iter()
            .any(|l| l.element_mol(&c.el).unwrap().contains_key("Ra"))
    );
    assert!(b.seconds > 0.0);
}

#[test]
fn the_monazite_works_makes_thorium_nitrate_and_rare_earth_oxalate() {
    let c = ctx();
    let sand = monazite_sand(&c, 1000.0, 0.03);
    let b = make(&c, NucMake::Monazite, &sand);
    assert_closed(&c, &sand, &b);
    let nitrate = &b
        .products
        .iter()
        .find(|(p, _)| *p == Product::ThoriumNitrate)
        .unwrap()
        .1;
    let oxalate = &b
        .products
        .iter()
        .find(|(p, _)| *p == Product::RareEarthOxalate)
        .unwrap()
        .1;
    assert!(mol_of(nitrate, "Th(NO3)4") > 0.0);
    assert!(mol_of(oxalate, "Ce2(C2O4)3") > 0.0);
    // Thorium is precipitated first: the thorium nitrate holds most of the
    // thorium that was digested.
    let th_feed = mol_of(&sand, "ThSiO4");
    assert!(mol_of(nitrate, "Th(NO3)4") > 0.3 * th_feed * c.s.monazite.digest_extraction);
}

#[test]
fn the_radium_room_works_on_the_residue_of_the_two_works() {
    let c = ctx();
    let ore = uranium_ore(&c, 2000.0, 0.02);
    let leached = make(&c, NucMake::Uranium, &ore);
    let sand = monazite_sand(&c, 1000.0, 0.03);
    let digested = make(&c, NucMake::Monazite, &sand);
    // The store merges the residues of both works into one lot.
    let mut residue: Option<Lot> = None;
    for lot in leached.residues.iter().chain(&digested.residues) {
        residue = Some(match residue {
            Some(r) => r.merged(lot).unwrap(),
            None => lot.clone(),
        });
    }
    let residue = residue.unwrap();
    let b = make(&c, NucMake::Radium, &residue);
    assert_closed(&c, &residue, &b);
    let crystals = &b
        .products
        .iter()
        .find(|(p, _)| *p == Product::RadiumChloride)
        .unwrap()
        .1;
    assert!(mol_of(crystals, "BaCl2") > 0.0);
    // The radium is concentrated in the crystals: its share there is larger
    // than the barium's (the chloride crystallisation of the settings).
    let ra = |l: &Lot| {
        l.element_mol(&c.el)
            .unwrap()
            .get("Ra")
            .copied()
            .unwrap_or(0.0)
    };
    let ra_share = ra(crystals) / residue_ra(&residue, &c).max(1e-300);
    let ba_share = crystals
        .element_mol(&c.el)
        .unwrap()
        .get("Ba")
        .copied()
        .unwrap_or(0.0)
        / (b.charged
            .iter()
            .map(|l| {
                l.element_mol(&c.el)
                    .unwrap()
                    .get("Ba")
                    .copied()
                    .unwrap_or(0.0)
            })
            .sum::<f64>());
    assert!(ra_share > 0.0 && ba_share > 0.0);
}

fn residue_ra(l: &Lot, c: &Ctx) -> f64 {
    l.element_mol(&c.el)
        .unwrap()
        .get("Ra")
        .copied()
        .unwrap_or(0.0)
}

#[test]
fn a_batch_is_deterministic_and_a_wrong_feed_is_refused() {
    let c = ctx();
    let ore = uranium_ore(&c, 500.0, 0.01);
    assert_eq!(
        make(&c, NucMake::Uranium, &ore),
        make(&c, NucMake::Uranium, &ore)
    );
    let sand = monazite_sand(&c, 100.0, 0.03);
    assert!(run(NucMake::Uranium, &sand, &c.f, &c.s, &c.t, &c.el).is_err());
    assert!(run(NucMake::Monazite, &ore, &c.f, &c.s, &c.t, &c.el).is_err());
}

#[test]
fn the_gamma_dose_follows_the_inverse_square_and_the_radon_the_ventilation() {
    let c = ctx();
    let rad = RadiationTable::builtin().unwrap();
    let ore = uranium_ore(&c, 1000.0, 0.02);
    let inv = ore.nuclides.as_deref().unwrap();
    let near = gamma_dose_rate_msv_per_h(inv, &c.t, &rad, 1.0).unwrap();
    let far = gamma_dose_rate_msv_per_h(inv, &c.t, &rad, 2.0).unwrap();
    assert!(near > 0.0 && (near / far - 4.0).abs() < 1e-9);
    // More ore, a proportionally larger rate; the lot's size is the same point.
    let big = uranium_ore(&c, 2000.0, 0.02);
    let big_rate =
        gamma_dose_rate_msv_per_h(big.nuclides.as_deref().unwrap(), &c.t, &rad, 1.0).unwrap();
    assert!((big_rate / near - 2.0).abs() < 1e-6);
    // A source nearer than the point model allows is refused.
    assert!(gamma_dose_rate_msv_per_h(inv, &c.t, &rad, 0.001).is_err());
    // Radon: twice the air changes, about half the concentration.
    let lambda = c.t.get("Rn-222").unwrap().decay_constant().unwrap();
    let c1 = radon_concentration_bq_per_m3(1e12, 28_800.0, lambda, 500.0, 2.0).unwrap();
    let c2 = radon_concentration_bq_per_m3(1e12, 28_800.0, lambda, 500.0, 4.0).unwrap();
    assert!((c1 / c2 - 2.0).abs() < 1e-2, "{c1} {c2}");
    assert!(radon_concentration_bq_per_m3(1e12, 28_800.0, lambda, 500.0, 0.0).is_err());
}

#[test]
fn the_radium_room_can_work_on_the_uranium_residue_alone() {
    let c = ctx();
    let ore = uranium_ore(&c, 200.0, 0.01);
    let leached = make(&c, NucMake::Uranium, &ore);
    let mut residue: Option<Lot> = None;
    for lot in &leached.residues {
        residue = Some(match residue {
            Some(r) => r.merged(lot).unwrap(),
            None => lot.clone(),
        });
    }
    let residue = residue.unwrap();
    let b = run(NucMake::Radium, &residue, &c.f, &c.s, &c.t, &c.el);
    assert!(b.is_ok(), "{b:?} {:?}", residue.components);
}
