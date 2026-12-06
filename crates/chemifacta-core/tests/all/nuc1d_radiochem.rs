//! NUC1d: the radiochemistry of the uranium and thorium ores. Every step is
//! checked for the closure of the elements (input plus reagents charged equal
//! the three lots made), the conservation of the mass numbers and of the nuclei
//! in the nuclides, the agreement of each lot's components with its nuclides,
//! determinism, and the laws the steps use (Doerner-Hoskins, the acid-base
//! balance, the stoichiometry).

use std::collections::BTreeMap;

use chemifacta_core::element::ElementTable;
use chemifacta_core::metallurgy::lot::{Component, Lot, species_molar_mass_formula};
use chemifacta_core::nuclear::ore::{OreSeries, SERIES_ELEMENTS};
use chemifacta_core::nuclear::radiochem::{
    RadioSettings, Routed, convert_to_chloride, coprecipitate_radium, coprecipitated_share,
    crystallise_chloride, digest_monazite, dissolve_residue, leach_uranium, liquor_ph, mol_of,
    precipitate_diuranate, precipitate_rare_earths, precipitate_thorium, thorium_nitrate,
};
use chemifacta_core::nuclear::{NuclideInventory, NuclideTable};

struct Ctx {
    t: std::sync::Arc<NuclideTable>,
    el: ElementTable,
    s: std::sync::Arc<RadioSettings>,
}

fn ctx() -> Ctx {
    Ctx {
        t: NuclideTable::builtin().unwrap(),
        el: ElementTable::builtin().unwrap(),
        s: RadioSettings::builtin().unwrap(),
    }
}

fn rel(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        a.abs()
    } else {
        ((a - b) / b).abs()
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

/// 1 t of vein ore at `grade` UO2 with quartz gangue, with its nuclides.
fn uranium_ore(c: &Ctx, grade: f64) -> Lot {
    Lot::new(
        "material.uraninite_ore",
        "test",
        vec![
            chemical("UO2", kg_mol(c, "UO2", 1000.0 * grade)),
            chemical("SiO2", kg_mol(c, "SiO2", 1000.0 * (1.0 - grade))),
        ],
    )
    .with_series_nuclides(&c.t, OreSeries::Uranium, &c.el)
    .unwrap()
}

/// 1 t of monazite sand at `grade` monazite (the parts of the deposit rule).
fn monazite_sand(c: &Ctx, grade: f64) -> Lot {
    let monazite = 1000.0 * grade;
    let mut parts = vec![];
    for (formula, ppm) in [
        ("CePO4", 478_000.0),
        ("LaPO4", 255_000.0),
        ("NdPO4", 181_000.0),
        ("ThSiO4", 86_000.0),
    ] {
        parts.push(chemical(formula, kg_mol(c, formula, monazite * ppm / 1e6)));
    }
    parts.push(chemical("SiO2", kg_mol(c, "SiO2", 1000.0 - monazite)));
    Lot::new("material.monazite_sand", "test", parts)
        .with_series_nuclides(&c.t, OreSeries::Thorium, &c.el)
        .unwrap()
}

fn add(into: &mut BTreeMap<String, f64>, lot: &Lot, c: &Ctx) {
    for (e, n) in lot.element_mol(&c.el).unwrap() {
        *into.entry(e).or_insert(0.0) += n;
    }
}

/// The elements of `inputs` (and the reagents) equal those of the outputs.
fn assert_closed(c: &Ctx, inputs: &[&Lot], r: &Routed, what: &str) {
    let (mut before, mut after) = (BTreeMap::new(), BTreeMap::new());
    for l in inputs {
        add(&mut before, l, c);
    }
    add(&mut before, &r.charged, c);
    for l in [&r.liquid, &r.solid, &r.gas] {
        add(&mut after, l, c);
    }
    let scale: f64 = before.values().sum::<f64>().max(1.0);
    for e in before.keys().chain(after.keys()) {
        let (b, a) = (
            before.get(e).copied().unwrap_or(0.0),
            after.get(e).copied().unwrap_or(0.0),
        );
        assert!(
            (a - b).abs() <= 1e-9 * scale * 1e-3 + 1e-12 * b.abs(),
            "{what}: {e}: {b} -> {a}"
        );
    }
}

/// Mass numbers and nuclei of the nuclides are kept; every lot's components
/// carry the same elements as its nuclides.
fn assert_nuclear(c: &Ctx, inputs: &[&Lot], r: &Routed, what: &str) {
    let outs = [&r.liquid, &r.solid, &r.gas];
    let invs = |lots: &[&Lot]| -> Vec<NuclideInventory> {
        lots.iter()
            .filter_map(|l| l.nuclides.as_deref().cloned())
            .collect()
    };
    let (before, after) = (invs(inputs), invs(&outs));
    let sum = |v: &[NuclideInventory], which: u8| -> f64 {
        v.iter()
            .map(|i| match which {
                0 => i.mass_number_sum(&c.t),
                1 => i.nuclei_excluding_helium(&c.t),
                _ => i.charge_account(&c.t),
            })
            .sum()
    };
    for (which, name) in ["A", "nuclei", "charge"].iter().enumerate() {
        let (a, b) = (sum(&before, which as u8), sum(&after, which as u8));
        assert!(rel(b, a) < 1e-12, "{what}: {name}: {a} -> {b}");
    }
    for lot in outs {
        let Some(inv) = &lot.nuclides else { continue };
        let mol = lot.element_mol(&c.el).unwrap();
        for symbol in SERIES_ELEMENTS {
            let (n, m) = (
                inv.element_mol(&c.t, symbol),
                mol.get(symbol).copied().unwrap_or(0.0),
            );
            assert!(
                (n - m).abs() <= 1e-9 * n.max(m) + 1e-30,
                "{what}: {}: {symbol}: nuclides {n} vs components {m}",
                lot.material
            );
        }
    }
}

fn check(c: &Ctx, inputs: &[&Lot], r: &Routed, what: &str) {
    assert_closed(c, inputs, r, what);
    assert_nuclear(c, inputs, r, what);
}

fn element(c: &Ctx, lot: &Lot, symbol: &str) -> f64 {
    lot.element_mol(&c.el)
        .unwrap()
        .get(symbol)
        .copied()
        .unwrap_or(0.0)
}

#[test]
fn the_leach_dissolves_the_uranium_and_leaves_radium_lead_in_the_residue() {
    let c = ctx();
    let ore = uranium_ore(&c, 0.01);
    let uo2 = mol_of(&ore, "UO2");
    let r = leach_uranium(&ore, 3.0 * uo2, 1.2 * uo2, 50.0, &c.s, &c.t, &c.el).unwrap();
    check(&c, &[&ore], &r, "leach");
    let n = uo2 * c.s.leach.uranium_extraction;
    assert!(rel(mol_of(&r.liquid, "UO2SO4"), n) < 1e-12);
    assert!(rel(mol_of(&r.liquid, "MnSO4"), n) < 1e-12);
    assert!(rel(mol_of(&r.solid, "UO2"), uo2 - n) < 1e-9);
    // Radium stays in the residue as the least soluble sulfate; radon leaves.
    assert_eq!(element(&c, &r.liquid, "Ra"), 0.0);
    assert!(element(&c, &r.solid, "Ra") > 0.0);
    assert!(element(&c, &r.gas, "Rn") > 0.0 && element(&c, &r.solid, "Rn") == 0.0);
    // Half of the thorium of the series goes to the liquor.
    let th =
        element(&c, &r.liquid, "Th") / (element(&c, &r.liquid, "Th") + element(&c, &r.solid, "Th"));
    assert!((th - 0.5).abs() < 1e-9);
    // The uranium of the nuclides is split by the same share, natural composition kept.
    let l = r.liquid.nuclides.as_ref().unwrap();
    let ratio = l.amount("U-235") / (l.amount("U-238") + l.amount("U-235"));
    assert!(rel(ratio, 0.007204) < 5e-3, "{ratio}");
}

#[test]
fn the_leach_is_limited_by_the_oxidant_and_the_acid() {
    let c = ctx();
    let ore = uranium_ore(&c, 0.01);
    let uo2 = mol_of(&ore, "UO2");
    let short_oxidant = leach_uranium(&ore, 5.0 * uo2, 0.3 * uo2, 0.0, &c.s, &c.t, &c.el).unwrap();
    assert!(rel(mol_of(&short_oxidant.liquid, "UO2SO4"), 0.3 * uo2) < 1e-12);
    check(&c, &[&ore], &short_oxidant, "short oxidant");
    let short_acid = leach_uranium(&ore, 0.4 * uo2, 5.0 * uo2, 0.0, &c.s, &c.t, &c.el).unwrap();
    assert!(rel(mol_of(&short_acid.liquid, "UO2SO4"), 0.2 * uo2) < 1e-12);
    assert!(mol_of(&short_acid.liquid, "H2SO4") < 1e-12);
    check(&c, &[&ore], &short_acid, "short acid");
}

#[test]
fn the_yellow_precipitate_takes_the_uranium_the_base_allows() {
    let c = ctx();
    let ore = uranium_ore(&c, 0.01);
    let uo2 = mol_of(&ore, "UO2");
    let leach = leach_uranium(&ore, 3.0 * uo2, 1.2 * uo2, 50.0, &c.s, &c.t, &c.el).unwrap();
    let dissolved = mol_of(&leach.liquid, "UO2SO4");
    let free_acid = mol_of(&leach.liquid, "H2SO4");
    // Enough base: the settings' recovery of the dissolved uranium.
    let base = 2.0 * free_acid + 3.0 * dissolved * 1.2;
    let full = precipitate_diuranate(&leach.liquid, base, &c.s, &c.t, &c.el).unwrap();
    check(&c, &[&leach.liquid], &full, "yellow");
    assert!(
        rel(
            2.0 * mol_of(&full.solid, "Na2U2O7"),
            dissolved * c.s.diuranate.recovery
        ) < 1e-12
    );
    // Half the base the uranium needs: half the uranium comes out.
    let half = precipitate_diuranate(
        &leach.liquid,
        2.0 * free_acid + 1.5 * dissolved,
        &c.s,
        &c.t,
        &c.el,
    )
    .unwrap();
    check(&c, &[&leach.liquid], &half, "half base");
    assert!(rel(2.0 * mol_of(&half.solid, "Na2U2O7"), 0.5 * dissolved) < 1e-9);
    // Less base than the acid: no uranium comes out.
    let none = precipitate_diuranate(&leach.liquid, free_acid, &c.s, &c.t, &c.el).unwrap();
    assert_eq!(mol_of(&none.solid, "Na2U2O7"), 0.0);
    // The thorium goes with the yellow precipitate; radium stays in the filtrate.
    assert!(element(&c, &full.solid, "Th") > element(&c, &full.liquid, "Th"));
}

#[test]
fn the_digestion_attacks_the_monazite_by_its_acid() {
    let c = ctx();
    let sand = monazite_sand(&c, 0.03);
    let th = mol_of(&sand, "ThSiO4");
    let ree = mol_of(&sand, "CePO4") + mol_of(&sand, "LaPO4") + mol_of(&sand, "NdPO4");
    let ext = c.s.monazite.digest_extraction;
    let acid = 2.0 * (1.5 * ree + 2.0 * th);
    let r = digest_monazite(&sand, acid, 30.0, &c.s, &c.t, &c.el).unwrap();
    check(&c, &[&sand], &r, "digest");
    assert!(rel(mol_of(&r.liquid, "Th(SO4)2"), ext * th) < 1e-12);
    assert!(rel(mol_of(&r.liquid, "H3PO4"), ext * ree) < 1e-12);
    // Short of acid, the extent falls in proportion.
    let short = digest_monazite(
        &sand,
        0.5 * ext * (1.5 * ree + 2.0 * th),
        30.0,
        &c.s,
        &c.t,
        &c.el,
    )
    .unwrap();
    check(&c, &[&sand], &short, "short acid");
    assert!(rel(mol_of(&short.liquid, "Th(SO4)2"), 0.5 * ext * th) < 1e-9);
    assert!(mol_of(&short.liquid, "H2SO4") < 1e-9);
    // Radium of the series stays in the residue (90 %); the radon leaves.
    let ra_liquid = element(&c, &r.liquid, "Ra");
    let ra_solid = element(&c, &r.solid, "Ra");
    assert!(rel(ra_liquid / (ra_liquid + ra_solid), 0.1) < 1e-9);
    assert!(element(&c, &r.gas, "Rn") > 0.0);
    // The thorium series: Ra-228 and the thorium follow their elements.
    let inv = r.liquid.nuclides.as_ref().unwrap();
    assert!(inv.amount("Th-232") > 0.0 && inv.amount("Ra-228") > 0.0);
}

#[test]
fn the_ph_rises_with_the_base_and_the_thorium_comes_out_before_the_rare_earths() {
    let c = ctx();
    let sand = monazite_sand(&c, 0.05);
    let th = mol_of(&sand, "ThSiO4");
    let ree = mol_of(&sand, "CePO4") + mol_of(&sand, "LaPO4") + mol_of(&sand, "NdPO4");
    let acid = 1.5 * (1.5 * ree + 2.0 * th);
    let dig = digest_monazite(&sand, acid, 60.0, &c.s, &c.t, &c.el).unwrap();
    let free = mol_of(&dig.liquid, "H2SO4");
    let mut last = -10.0;
    for k in 0..12 {
        let base = f64::from(k) * free * 0.25;
        let ph = liquor_ph(&dig.liquid, base, &c.el).unwrap();
        assert!(ph > last, "the pH rises with the base: {last} -> {ph}");
        last = ph;
    }
    let sulfate = |routed: &Routed| mol_of(&routed.liquid, "Th(SO4)2");
    let mut thorium_left = f64::MAX;
    let mut rare_left = f64::MAX;
    let mut crossed = false;
    for k in 1..9 {
        let base = f64::from(k) * free * 0.4;
        let (r, ph) = precipitate_thorium(&dig.liquid, base, &c.s, &c.t, &c.el).unwrap();
        check(&c, &[&dig.liquid], &r, "thorium");
        let th_left = sulfate(&r);
        let re_left = mol_of(&r.liquid, "Ce2(SO4)3");
        assert!(th_left <= thorium_left + 1e-12 && re_left <= rare_left + 1e-12);
        thorium_left = th_left;
        rare_left = re_left;
        if ph > 1.8
            && th_left < 0.2 * mol_of(&dig.liquid, "Th(SO4)2")
            && re_left > 0.5 * mol_of(&dig.liquid, "Ce2(SO4)3")
        {
            crossed = true;
        }
    }
    assert!(
        crossed,
        "a pH exists where the thorium is out and the rare earths stay"
    );
}

#[test]
fn thorium_phosphate_becomes_nitrate_and_the_rare_earths_oxalate() {
    let c = ctx();
    let sand = monazite_sand(&c, 0.05);
    let th = mol_of(&sand, "ThSiO4");
    let ree = mol_of(&sand, "CePO4") + mol_of(&sand, "LaPO4") + mol_of(&sand, "NdPO4");
    let dig =
        digest_monazite(&sand, 2.0 * (1.5 * ree + 2.0 * th), 60.0, &c.s, &c.t, &c.el).unwrap();
    let free = mol_of(&dig.liquid, "H2SO4");
    let (p, ph) = precipitate_thorium(&dig.liquid, 1.2 * free, &c.s, &c.t, &c.el).unwrap();
    assert!((1.0..2.4).contains(&ph), "{ph}");
    check(&c, &[&dig.liquid], &p, "phosphate");
    let phosphate = mol_of(&p.solid, "Th3(PO4)4");
    assert!(phosphate > 0.0);
    let n = thorium_nitrate(
        &p.solid,
        20.0 * phosphate,
        20.0 * phosphate,
        5.0,
        &c.s,
        &c.t,
        &c.el,
    )
    .unwrap();
    check(&c, &[&p.solid], &n, "nitrate");
    assert!(
        rel(
            mol_of(&n.liquid, "Th(NO3)4"),
            3.0 * phosphate * c.s.thorium_nitrate.recovery
        ) < 1e-12
    );
    // Short of nitric acid, the nitrate is what the acid allows.
    let short = thorium_nitrate(
        &p.solid,
        20.0 * phosphate,
        2.0 * phosphate,
        5.0,
        &c.s,
        &c.t,
        &c.el,
    )
    .unwrap();
    assert!(rel(mol_of(&short.liquid, "Th(NO3)4"), 0.5 * phosphate) < 1e-9);
    check(&c, &[&p.solid], &short, "short nitric");
    let ox = precipitate_rare_earths(&p.liquid, 10.0 * ree, &c.s, &c.t, &c.el).unwrap();
    check(&c, &[&p.liquid], &ox, "oxalate");
    assert!(mol_of(&ox.solid, "Ce2(C2O4)3") > 0.0);
    // The rare earths come out at the settings' recovery of what the filtrate held.
    let ce = mol_of(&p.liquid, "Ce2(SO4)3");
    assert!(
        rel(
            mol_of(&ox.solid, "Ce2(C2O4)3"),
            ce * c.s.rare_earths.recovery
        ) < 1e-9
    );
}

#[test]
fn doerner_hoskins_gives_the_share_the_carrier_takes() {
    assert!(rel(coprecipitated_share(0.5, 1.7), 1.0 - 0.5f64.powf(1.7)) < 1e-15);
    assert_eq!(coprecipitated_share(0.0, 1.7), 0.0);
    assert_eq!(coprecipitated_share(1.0, 1.7), 1.0);
    // D = 1 is the homogeneous distribution: the trace follows the carrier.
    assert!(rel(coprecipitated_share(0.3, 1.0), 0.3) < 1e-15);
    // D above 1: the trace is enriched in the first crystals.
    assert!(coprecipitated_share(0.3, 1.7) > 0.3);
}

/// A residue from the leach of a uranium ore, then the radium in solution.
fn radium_solution(c: &Ctx) -> (Lot, Lot) {
    let ore = uranium_ore(c, 0.02);
    let uo2 = mol_of(&ore, "UO2");
    let leach = leach_uranium(&ore, 3.0 * uo2, 1.2 * uo2, 50.0, &c.s, &c.t, &c.el).unwrap();
    (ore, leach.solid)
}

#[test]
fn radium_is_taken_from_the_residue_with_barium_and_enriched_in_the_crystals() {
    let c = ctx();
    let (_, residue) = radium_solution(&c);
    let ra0 = element(&c, &residue, "Ra");
    assert!(ra0 > 0.0);
    // The soda conversion and the acid bring the radium into solution as the chloride.
    let d = dissolve_residue(&residue, 50.0, 100.0, &c.s, &c.t, &c.el).unwrap();
    check(&c, &[&residue], &d, "dissolve");
    assert!(
        rel(
            mol_of(&d.liquid, "RaCl2"),
            c.s.radium.residue_dissolve_radium * ra0
        ) < 1e-9
    );
    let pb0 = element(&c, &residue, "Pb");
    assert!(
        rel(
            mol_of(&d.liquid, "PbCl2"),
            c.s.radium.residue_dissolve_lead * pb0
        ) < 1e-9
    );
    // Barium carrier and sulfate: the radium goes with the barium sulfate.
    let ba = 2.0;
    let cp = coprecipitate_radium(&d.liquid, ba, 0.9 * ba, &c.s, &c.t, &c.el).unwrap();
    check(&c, &[&d.liquid], &cp, "coprecipitation");
    // The sulfate also goes to the trace sulfates, so a little less than 0.9 of
    // the barium comes out; the share follows the barium that did.
    let x = mol_of(&cp.solid, "BaSO4") / (ba + mol_of(&d.liquid, "BaCl2"));
    assert!((x - 0.9).abs() < 1e-4, "{x}");
    let share = coprecipitated_share(x, c.s.radium.doerner_hoskins);
    assert!(
        rel(
            mol_of(&cp.solid, "RaSO4"),
            share * mol_of(&d.liquid, "RaCl2")
        ) < 1e-9
    );
    let spent =
        mol_of(&cp.solid, "BaSO4") + mol_of(&cp.solid, "RaSO4") + mol_of(&cp.solid, "PbSO4");
    assert!(
        spent <= 0.9 * ba * (1.0 + 1e-9),
        "no more sulfate used than charged"
    );
    // All the barium and more of the sulfate: the share is capped by the floor.
    let all = coprecipitate_radium(&d.liquid, ba, 5.0 * ba, &c.s, &c.t, &c.el).unwrap();
    check(&c, &[&d.liquid], &all, "all barium");
    assert!(
        rel(
            mol_of(&all.solid, "BaSO4"),
            ba * (1.0 - c.s.radium.barium_floor)
        ) < 1e-9
    );
    // Back to the chloride, then stages of fractional crystallisation.
    let carbon = 8.0 * ba;
    let conv = convert_to_chloride(&all.solid, carbon, 4.0 * ba, 40.0, &c.t, &c.el).unwrap();
    check(&c, &[&all.solid], &conv, "conversion");
    assert!(
        rel(
            mol_of(&conv.liquid, "BaCl2"),
            ba * (1.0 - c.s.radium.barium_floor)
        ) < 1e-9
    );
    assert!(mol_of(&conv.gas, "H2S") > 0.0 && mol_of(&conv.gas, "CO") > 0.0);
    let mut salt = conv.liquid;
    let ratio = |l: &Lot| mol_of(l, "RaCl2") / (mol_of(l, "BaCl2") + mol_of(l, "RaCl2"));
    let mut r_prev = ratio(&salt);
    let mut kept = mol_of(&salt, "RaCl2");
    for _ in 0..5 {
        let cr = crystallise_chloride(&salt, 0.5, 0.0, 0.0, &c.s, &c.t, &c.el).unwrap();
        check(&c, &[&salt], &cr, "crystallise");
        let r_now = ratio(&cr.solid);
        // The crystals are richer in radium than the solution they came from,
        // by the stage factor (1 - (1 - c)^alpha) / c to the order of Ra / Ba.
        assert!(r_now > r_prev);
        let f = coprecipitated_share(0.5, c.s.radium.chloride_alpha);
        let (ba_in, ra_in) = (mol_of(&salt, "BaCl2"), mol_of(&salt, "RaCl2"));
        let expected = ra_in * f / (ba_in * 0.5 + ra_in * f);
        assert!(rel(r_now, expected) < 1e-9, "{r_now} vs {expected}");
        assert!(rel(r_now / r_prev, f / 0.5) < 1e-4);
        kept *= coprecipitated_share(0.5, c.s.radium.chloride_alpha);
        // Redissolve the crystals for the next stage (the same chemicals, now aqueous).
        let mut next = cr.solid.clone();
        for comp in &mut next.components {
            if let Component::Chemical { phase, .. } = comp {
                *phase = "aq".into();
            }
        }
        salt = next;
        r_prev = ratio(&salt);
    }
    assert!(rel(mol_of(&salt, "RaCl2"), kept) < 1e-9);
    // Five stages enrich the radium by the stage factor to the fifth.
    let stage = coprecipitated_share(0.5, c.s.radium.chloride_alpha) / 0.5;
    assert!(stage > 1.2);
}

#[test]
fn steps_are_deterministic_and_refuse_bad_input_without_touching_the_lot() {
    let c = ctx();
    let ore = uranium_ore(&c, 0.01);
    let uo2 = mol_of(&ore, "UO2");
    let a = leach_uranium(&ore, 3.0 * uo2, uo2, 10.0, &c.s, &c.t, &c.el).unwrap();
    let b = leach_uranium(&ore, 3.0 * uo2, uo2, 10.0, &c.s, &c.t, &c.el).unwrap();
    assert_eq!(a, b);
    assert_eq!(
        serde_json::to_string(&a.solid).unwrap(),
        serde_json::to_string(&b.solid).unwrap()
    );
    let before = ore.clone();
    for (acid, oxidant, water) in [
        (-1.0, 1.0, 1.0),
        (1.0, f64::NAN, 1.0),
        (1.0, 1.0, f64::INFINITY),
    ] {
        let e = leach_uranium(&ore, acid, oxidant, water, &c.s, &c.t, &c.el).unwrap_err();
        assert_eq!(e.key(), "radiochem.invalid_input");
    }
    // A lot without the mineral is refused with its key.
    let sand = monazite_sand(&c, 0.03);
    let e = leach_uranium(&sand, 1.0, 1.0, 1.0, &c.s, &c.t, &c.el).unwrap_err();
    assert_eq!(e.key(), "radiochem.missing_material");
    let e = digest_monazite(&ore, 1.0, 1.0, &c.s, &c.t, &c.el).unwrap_err();
    assert_eq!(e.key(), "radiochem.missing_material");
    assert_eq!(ore, before);
    // Settings that would change the isotopes or exceed 1 are not accepted.
    let mut bad = (*c.s).clone();
    bad.leach.uranium_extraction = 1.5;
    assert!(bad.validate().is_err());
}

#[test]
fn the_chain_decays_in_the_lots_it_makes_and_radium_grows_its_radon() {
    let c = ctx();
    let (_, residue) = radium_solution(&c);
    let d = dissolve_residue(&residue, 50.0, 100.0, &c.s, &c.t, &c.el).unwrap();
    let mut solution = d.liquid;
    // Pure radium chloride has no radon at first; a week of decay grows it.
    let inv = solution.nuclides.as_ref().unwrap().clone();
    assert!(inv.amount("Ra-226") > 0.0);
    let p = chemifacta_core::nuclear::DecayPropagator::new(&c.t, 7.0 * 86_400.0).unwrap();
    let change = solution.decay(&c.t, &p, &c.el).unwrap();
    assert!(change.get("Rn").copied().unwrap_or(0.0) >= 0.0);
    let after = solution.nuclides.as_ref().unwrap();
    assert!(after.amount("Rn-222") > 0.0);
    assert!(
        after.activity_bq(&c.t, "Rn-222").unwrap() < after.activity_bq(&c.t, "Ra-226").unwrap()
    );
}
