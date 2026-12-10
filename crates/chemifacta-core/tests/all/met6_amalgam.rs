//! MET6: the patio heap and the distillation of the amalgam: every element and the mass close,
//! copper decides what is had and what mercury is lost, time and cold slow the heap, and the model
//! refuses beyond its ranges.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    ledger::Ledger,
    metallurgy::{
        Error,
        amalgam::{self, AmalgamValues, DistilSettings, PatioAmounts, PatioResult, PatioSettings},
        lot::{Lot, species_molar_mass_formula},
        silver::{balance_residual, lots_elements},
    },
};

fn setup() -> (ElementTable, AmalgamValues) {
    (
        ElementTable::builtin().unwrap(),
        AmalgamValues::bundled().unwrap(),
    )
}

fn m(formula: &str, e: &ElementTable) -> f64 {
    species_molar_mass_formula(formula, e).unwrap()
}

struct Heap {
    ore: Lot,
    salt: Lot,
    vitriol: Lot,
    mercury: Lot,
}

/// `ore_kg` of a sample with salt and blue vitriol as shares of the ore and quicksilver as a
/// multiple of the silver of the ore.
fn heap(sample: &str, ore_kg: f64, salt: f64, vitriol: f64, hg_per_ag: f64) -> Heap {
    let (e, v) = setup();
    let ore = amalgam::ore_lot(sample, ore_kg, &v, &e).unwrap();
    let (a, _) = PatioAmounts::of_lot(&ore).unwrap();
    let ag_kg = a.silver_mol() * m("Ag", &e);
    let lot = |a: PatioAmounts, rec: &str| a.lot(rec, "test");
    Heap {
        salt: lot(
            PatioAmounts {
                nacl: salt * ore_kg / m("NaCl", &e),
                ..PatioAmounts::default()
            },
            "material.salt",
        ),
        vitriol: lot(
            PatioAmounts {
                vitriol: vitriol * ore_kg / m("CuSO4·5H2O", &e),
                ..PatioAmounts::default()
            },
            "material.blue_vitriol",
        ),
        mercury: lot(
            PatioAmounts {
                hg: hg_per_ag * ag_kg / m("Hg", &e),
                ..PatioAmounts::default()
            },
            amalgam::QUICKSILVER_RECORD,
        ),
        ore,
    }
}

fn run(h: &Heap, days: f64, k: f64) -> Result<PatioResult, Error> {
    let (e, v) = setup();
    amalgam::patio(
        &h.ore,
        &h.salt,
        &h.vitriol,
        &h.mercury,
        &PatioSettings {
            days,
            temperature_k: k,
        },
        &v,
        &e,
    )
}

fn assert_closed(before: &[&Lot], after: &[&Lot]) {
    let e = ElementTable::builtin().unwrap();
    let charge = lots_elements(before, &e).unwrap();
    let products = lots_elements(after, &e).unwrap();
    let scale: f64 = charge.values().sum::<f64>().max(1.0);
    for (el, d) in balance_residual(&charge, &products, &BTreeMap::new()) {
        assert!(d.abs() < 1e-9 * scale, "{el} off by {d}");
    }
}

fn closed(h: &Heap, r: &PatioResult) {
    let a = r.amalgam_lot("t");
    let q = r.quicksilver_lot("t");
    let t = r.tailings_lot("t");
    assert_closed(&[&h.ore, &h.salt, &h.vitriol, &h.mercury], &[&a, &q, &t]);
}

#[test]
fn the_bundled_values_and_records_load() {
    let (_, v) = setup();
    assert!((v.progress_at(12.0) - 0.9279).abs() < 1e-12);
    assert!((v.progress_at(25.0) - 0.9755).abs() < 1e-12);
    assert!((v.progress_at(28.0) - 0.991).abs() < 1e-12);
    assert_eq!(v.progress_at(33.0), 1.0);
    assert_eq!(v.progress_at(90.0), 1.0);
    assert_eq!(v.progress_at(0.0), 0.0);
    assert!((v.progress_at(6.0) - 0.9279 / 2.0).abs() < 1e-12);
    assert!(amalgam::records_exist(&Ledger::builtin().unwrap()));
}

#[test]
fn every_element_and_the_mass_close_for_each_ore() {
    for sample in ["silver-sulfide", "silver-horn", "silver-mixed"] {
        for (salt, vitriol, hg) in [
            (0.04, 0.0025, 7.0),
            (0.04, 0.0, 7.0),
            (0.01, 0.005, 3.0),
            (0.06, 0.01, 2.0),
        ] {
            let h = heap(sample, 1000.0, salt, vitriol, hg);
            let r = run(&h, 30.0, 293.15).unwrap();
            closed(&h, &r);
            assert!(r.recovery >= 0.0 && r.recovery <= 0.78 + 1e-12);
        }
    }
}

#[test]
fn blue_vitriol_and_time_give_the_silver_the_copper_route_stops_short_without_it() {
    let with = run(
        &heap("silver-sulfide", 1000.0, 0.04, 0.0025, 7.0),
        40.0,
        293.15,
    )
    .unwrap();
    let without = run(
        &heap("silver-sulfide", 1000.0, 0.04, 0.0, 7.0),
        40.0,
        293.15,
    )
    .unwrap();
    // With the printed 0.25 % of vitriol the sulfide is worked to the printed 75 to 80 %.
    assert!((with.recovery - 0.78).abs() < 1e-9, "{}", with.recovery);
    assert!(with.silver_by_copper > 0.0);
    // Mercury alone takes only the settled share of the sulfide silver.
    assert!(without.recovery <= 0.30 + 1e-9 && without.recovery > 0.25);
    assert_eq!(without.silver_by_copper, 0.0);
}

#[test]
fn too_much_blue_vitriol_turns_quicksilver_to_calomel() {
    let ok = run(
        &heap("silver-sulfide", 1000.0, 0.04, 0.0025, 20.0),
        40.0,
        293.15,
    )
    .unwrap();
    let hot = run(
        &heap("silver-sulfide", 1000.0, 0.04, 0.01, 20.0),
        40.0,
        293.15,
    )
    .unwrap();
    assert!((hot.recovery - ok.recovery).abs() < 1e-9);
    assert!(hot.mercury_lost_per_silver.unwrap() > ok.mercury_lost_per_silver.unwrap() * 1.5);
}

#[test]
fn the_mercury_lost_follows_the_ore_and_stays_in_the_printed_range() {
    // Printed: from 0.87 to 4.00 of the silver, 1.5 on average, 1.43 to 1.65 at four works.
    let sulfide = run(
        &heap("silver-sulfide", 1000.0, 0.04, 0.0025, 7.0),
        40.0,
        293.15,
    )
    .unwrap();
    let horn = run(
        &heap("silver-horn", 1000.0, 0.04, 0.0025, 7.0),
        40.0,
        293.15,
    )
    .unwrap();
    let mixed = run(
        &heap("silver-mixed", 1000.0, 0.04, 0.0025, 7.0),
        40.0,
        293.15,
    )
    .unwrap();
    for r in [&sulfide, &horn, &mixed] {
        let x = r.mercury_lost_per_silver.unwrap();
        assert!((0.87..=4.0).contains(&x), "{x}");
    }
    // Native silver costs the least mercury, silver chloride the most (the chemical loss is the
    // smaller the more silver is native).
    assert!(mixed.mercury_lost_per_silver.unwrap() < horn.mercury_lost_per_silver.unwrap());
    assert!(mixed.silver_native > 0.0);
}

#[test]
fn time_and_cold_slow_the_heap() {
    let h = heap("silver-sulfide", 1000.0, 0.04, 0.0025, 7.0);
    let short = run(&h, 6.0, 293.15).unwrap().recovery;
    let long = run(&h, 33.0, 293.15).unwrap().recovery;
    let cold = run(&h, 33.0, 283.15).unwrap().recovery;
    let frozen = run(&h, 33.0, 273.15).unwrap();
    assert!(short < long && cold < long);
    assert_eq!(frozen.recovery, 0.0);
    closed(&h, &frozen);
    // 12 days at the reference temperature give 92.79 % of what is finally had.
    let twelve = run(&h, 12.0, 293.15).unwrap().recovery;
    assert!((twelve / long - 0.9279).abs() < 1e-9);
}

#[test]
fn too_little_quicksilver_or_salt_gives_less_silver() {
    let full = run(
        &heap("silver-sulfide", 1000.0, 0.04, 0.0025, 7.0),
        40.0,
        293.15,
    )
    .unwrap();
    let thin = run(
        &heap("silver-sulfide", 1000.0, 0.04, 0.0025, 1.0),
        40.0,
        293.15,
    )
    .unwrap();
    let little_salt = run(
        &heap("silver-sulfide", 1000.0, 0.01, 0.0025, 7.0),
        40.0,
        293.15,
    )
    .unwrap();
    assert!(thin.recovery < full.recovery);
    assert!((little_salt.recovery - full.recovery * 0.5).abs() < 1e-9);
    let h = heap("silver-sulfide", 1000.0, 0.04, 0.0025, 1.0);
    closed(&h, &thin);
}

#[test]
fn the_amalgam_holds_seven_of_mercury_to_one_of_silver() {
    let (e, _) = setup();
    let r = run(
        &heap("silver-mixed", 1000.0, 0.04, 0.0025, 20.0),
        40.0,
        293.15,
    )
    .unwrap();
    let ratio = r.amalgam.hg * m("Hg", &e) / (r.amalgam.ag * m("Ag", &e));
    assert!((ratio - 7.0).abs() < 1e-9, "{ratio}");
}

#[test]
fn the_retort_gives_back_the_mercury_and_keeps_the_silver() {
    let (e, v) = setup();
    let h = heap("silver-mixed", 1000.0, 0.04, 0.0025, 7.0);
    let r = run(&h, 40.0, 293.15).unwrap();
    let amalgam_lot = r.amalgam_lot("t");
    let d = amalgam::distil(&amalgam_lot, &DistilSettings { retort_k: 873.15 }, &v, &e).unwrap();
    let q = d.quicksilver_lot("t");
    let s = d.silver_lot("t");
    let before = lots_elements(&[&amalgam_lot], &e).unwrap();
    let after = lots_elements(&[&q, &s], &e).unwrap();
    let hg_after = after["Hg"] + d.vapour_to_air_mol;
    assert!((before["Hg"] - hg_after).abs() < 1e-9 * before["Hg"]);
    assert_eq!(before["Ag"], after["Ag"]);
    assert_eq!(d.atmosphere_exchange_mol["Hg"], -d.vapour_to_air_mol);
    assert!(d.vapour_to_air_mol > 0.0 && d.silver.hg > 0.0);
}

#[test]
fn the_model_refuses_beyond_its_ranges() {
    let (e, v) = setup();
    let h = heap("silver-sulfide", 1000.0, 0.04, 0.0025, 7.0);
    assert!(matches!(run(&h, 0.5, 293.15), Err(Error::Range(_))));
    assert!(matches!(run(&h, 120.0, 293.15), Err(Error::Range(_))));
    assert!(matches!(run(&h, 30.0, 250.0), Err(Error::Range(_))));
    assert!(matches!(run(&h, 30.0, 330.0), Err(Error::Range(_))));
    let salty = heap("silver-sulfide", 1000.0, 0.2, 0.0025, 7.0);
    assert!(matches!(run(&salty, 30.0, 293.15), Err(Error::Range(_))));
    let blue = heap("silver-sulfide", 1000.0, 0.04, 0.05, 7.0);
    assert!(matches!(run(&blue, 30.0, 293.15), Err(Error::Range(_))));
    // A heap of the wrong things.
    let wrong = amalgam::patio(
        &h.salt,
        &h.salt,
        &h.vitriol,
        &h.mercury,
        &PatioSettings {
            days: 30.0,
            temperature_k: 293.15,
        },
        &v,
        &e,
    );
    assert!(wrong.is_err());
    let r = run(&h, 30.0, 293.15).unwrap();
    assert!(
        amalgam::distil(
            &r.amalgam_lot("t"),
            &DistilSettings { retort_k: 400.0 },
            &v,
            &e
        )
        .is_err()
    );
    assert!(amalgam::distil(&h.ore, &DistilSettings { retort_k: 873.15 }, &v, &e).is_err());
}

#[test]
fn the_heap_is_deterministic() {
    let h = heap("silver-mixed", 1000.0, 0.04, 0.0025, 7.0);
    assert_eq!(run(&h, 30.0, 290.0).unwrap(), run(&h, 30.0, 290.0).unwrap());
}
