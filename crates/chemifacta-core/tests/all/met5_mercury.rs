//! MET5: the roast of cinnabar and its condensers, the lime assay and vermilion: every element
//! and the mass close, the energy closes over furnace and condenser, a hot condenser loses
//! mercury and the model refuses beyond its ranges.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        Error,
        lot::{Component, Lot, species_molar_mass_formula},
        mercury::{
            self, MercuryAmounts, MercuryRoastSettings, MercuryThermo, MercuryValues,
            SublimeSettings,
        },
        silver::{balance_residual, lots_elements},
    },
};

fn setup() -> (ElementTable, MercuryThermo, MercuryValues) {
    (
        ElementTable::builtin().unwrap(),
        MercuryThermo::builtin().unwrap(),
        MercuryValues::bundled().unwrap(),
    )
}

fn m(formula: &str, e: &ElementTable) -> f64 {
    species_molar_mass_formula(formula, e).unwrap()
}

fn assert_closed(before: &[&Lot], after: &[&Lot], from_room: &BTreeMap<String, f64>) {
    let e = ElementTable::builtin().unwrap();
    let charge = lots_elements(before, &e).unwrap();
    let products = lots_elements(after, &e).unwrap();
    let scale: f64 = charge.values().sum::<f64>().max(1.0);
    for (el, d) in balance_residual(&charge, &products, from_room) {
        assert!(d.abs() < 1e-9 * scale, "{el} off by {d}");
    }
}

fn roast_at(furnace_k: f64, condenser_k: f64, air_ratio: f64) -> MercuryRoastSettings {
    MercuryRoastSettings {
        furnace_k,
        condenser_k,
        air_ratio,
        hold_s: 3600.0,
    }
}

#[test]
fn the_printed_rows_give_the_vapour_pressure_of_mercury() {
    let (_, t, _) = setup();
    assert!((t.boiling_k() - 629.0).abs() < 1e-9);
    // About 0.26 Pa at room temperature and 1 bar at the boiling point.
    let room = t.vapour_pressure_bar(298.15).unwrap() * 1.0e5;
    assert!((room - 0.26).abs() < 0.03, "{room}");
    let boil = t.vapour_pressure_bar(629.0).unwrap();
    assert!((boil - 1.0).abs() < 0.02, "{boil}");
}

#[test]
fn a_good_roast_draws_nine_tenths_of_the_mercury_and_closes() {
    let (e, t, v) = setup();
    let ore = mercury::ore_lot("cinnabar-rich", 1000.0, &v, &e).unwrap();
    let r = mercury::roast(&ore, &roast_at(973.15, 313.15, 1.3), &v, &t, &e).unwrap();
    // Practice loses 6 to 8 %.
    assert!((0.91..0.94).contains(&r.recovery), "{}", r.recovery);
    assert!(r.vapour_to_air_mol > 0.0);
    assert_closed(
        &[&ore],
        &[
            &r.quicksilver_lot("q"),
            &r.soot_lot("s"),
            &r.residue_lot("r"),
        ],
        &r.atmosphere_exchange_mol,
    );
    // The furnace takes in the sulfide and gives off heat or takes it; the condenser gives
    // heat back.
    assert!(r.furnace_heat_j.is_some());
    assert!(r.condenser_heat_j.unwrap() < 0.0);
}

#[test]
fn the_heats_of_furnace_and_condenser_add_up_to_the_whole() {
    let (e, t, v) = setup();
    let ore = MercuryAmounts {
        cinnabar: 10.0,
        ..MercuryAmounts::default()
    }
    .lot(mercury::ORE_RECORD, "test");
    // Condenser at room temperature, all rows at 298.15 K: the sum is the reaction heat at
    // 298.15 K but for the vapour that stays a gas.
    let r = mercury::roast(&ore, &roast_at(973.15, 298.15, 1.0), &v, &t, &e).unwrap();
    let burnt = 10.0 * (1.0 - v.roast.residue);
    let so2_h = -296_813.0;
    let whole = r.furnace_heat_j.unwrap() + r.condenser_heat_j.unwrap();
    let expected = burnt * (so2_h - t.cinnabar_h298())
        + r.vapour_to_air_mol * t.vapour_enthalpy(298.15).unwrap();
    assert!(
        (whole - expected).abs() < 2.0e-4 * expected.abs(),
        "{whole} {expected}"
    );
}

#[test]
fn a_hot_condenser_and_a_poor_draught_lose_mercury() {
    let (e, t, v) = setup();
    let ore = mercury::ore_lot("cinnabar-poor", 1000.0, &v, &e).unwrap();
    let cool = mercury::roast(&ore, &roast_at(973.15, 313.15, 1.3), &v, &t, &e).unwrap();
    let hot = mercury::roast(&ore, &roast_at(973.15, 473.15, 1.3), &v, &t, &e).unwrap();
    assert!(hot.vapour_to_air_mol > 20.0 * cool.vapour_to_air_mol);
    assert!(hot.recovery < cool.recovery - 0.05);
    let choked = mercury::roast(&ore, &roast_at(973.15, 313.15, 0.5), &v, &t, &e).unwrap();
    assert!(choked.recovery < 0.5);
    assert!(choked.residue.cinnabar > cool.residue.cinnabar);
    for r in [&hot, &choked] {
        assert_closed(
            &[&ore],
            &[
                &r.quicksilver_lot("q"),
                &r.soot_lot("s"),
                &r.residue_lot("r"),
            ],
            &r.atmosphere_exchange_mol,
        );
    }
    for (f, c) in [
        (700.0, 313.15),
        (1100.0, 313.15),
        (973.15, 280.0),
        (973.15, 500.0),
    ] {
        assert!(matches!(
            mercury::roast(&ore, &roast_at(f, c, 1.0), &v, &t, &e),
            Err(Error::Range(_))
        ));
    }
}

#[test]
fn the_lime_retort_gives_all_the_mercury() {
    let (e, _, v) = setup();
    let ore = mercury::ore_lot("cinnabar-rich", 0.01, &v, &e).unwrap();
    let a = mercury::assay_mercury(&ore, &e).unwrap();
    let f = mercury::mercury_fraction(a.hg_kg, a.sample_kg).unwrap();
    assert!((f - 0.12 * m("Hg", &e) / m("HgS", &e)).abs() < 1e-9);
    assert!((a.lime_mol - a.hg_mol).abs() < 1e-15);
}

#[test]
fn vermilion_is_ground_black_and_sublimed_red() {
    let (e, t, v) = setup();
    let hg = MercuryAmounts {
        hg: 0.84 / m("Hg", &e),
        ..MercuryAmounts::default()
    }
    .lot(mercury::QUICKSILVER_RECORD, "test");
    let s = Lot::new(
        "species.legacy_063",
        "test",
        vec![Component::Chemical {
            record: "species.legacy_063".into(),
            formula: "S".into(),
            phase: "s".into(),
            mol: 0.16 / m("S", &e),
        }],
    );
    let black = mercury::grind(&hg, &s, &t, &e).unwrap();
    assert!(black.ethiops.hg == 0.0 && black.ethiops.sulfur > 0.0);
    assert!(black.heat_298_j < 0.0);
    let ethiops = black.ethiops_lot("b");
    assert_closed(&[&hg, &s], &[&ethiops], &BTreeMap::new());
    let settings = SublimeSettings {
        retort_k: 873.15,
        hold_s: 4.0 * 3600.0,
    };
    let r = mercury::sublime(&ethiops, &settings, &v, &t, &e).unwrap();
    assert!(r.vermilion.cinnabar > 0.98 * black.ethiops.metacinnabar);
    assert!((r.so2_out_mol - black.ethiops.sulfur).abs() < 1e-15);
    assert_closed(
        &[&ethiops],
        &[
            &r.vermilion_lot("v"),
            &r.quicksilver_lot("q"),
            &r.residue_lot("r"),
        ],
        // The sulfur dioxide takes its oxygen from the air.
        &r.atmosphere_exchange_mol,
    );
    let cold = SublimeSettings {
        retort_k: 600.0,
        ..settings
    };
    assert!(matches!(
        mercury::sublime(&ethiops, &cold, &v, &t, &e),
        Err(Error::Range(_))
    ));
    // The same inputs give the same results.
    let again = mercury::sublime(&ethiops, &settings, &v, &t, &e).unwrap();
    assert_eq!(
        serde_json::to_string(&r).unwrap(),
        serde_json::to_string(&again).unwrap()
    );
}
