//! MET4: the roast, the retort and the zinc assay: every element and the mass close, the
//! printed thermochemistry gives the known temperatures, the failures are visible and the
//! model refuses beyond its ranges.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        Error, carbonization,
        lot::{Component, Lot, species_molar_mass_formula},
        silver::{balance_residual, lots_elements},
        thermo::Species,
        zinc::{self, ZincAmounts, ZincRetortSettings, ZincRoastSettings, ZincThermo, ZincValues},
    },
};

fn setup() -> (ElementTable, ZincThermo, ZincValues) {
    (
        ElementTable::builtin().unwrap(),
        ZincThermo::builtin().unwrap(),
        ZincValues::bundled().unwrap(),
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

fn carbon(kg: f64, e: &ElementTable) -> Lot {
    Lot::new(
        "material.charcoal",
        "test",
        vec![Component::Phase {
            species: Species::Carbon,
            mol: kg / m("C", e),
        }],
    )
}

fn roast_settings(furnace_k: f64, air_ratio: f64) -> ZincRoastSettings {
    ZincRoastSettings {
        furnace_k,
        air_ratio,
        hold_s: 4.0 * 3600.0,
    }
}

fn retort_settings(charge_k: f64, condenser_k: f64) -> ZincRetortSettings {
    ZincRetortSettings {
        charge_k,
        condenser_k,
        hold_s: 20.0 * 3600.0,
    }
}

fn roasted(sample: &str, kg: f64) -> (Lot, Lot) {
    let (e, t, v) = setup();
    let ore = zinc::ore_lot(sample, kg, &v, &e).unwrap();
    let kelvin = if sample == "calamine" {
        1150.0
    } else {
        1173.15
    };
    let r = zinc::roast(&ore, &roast_settings(kelvin, 1.3), &v, &t, &e).unwrap();
    let product = r.product_lot("test");
    (ore, product)
}

#[test]
fn printed_rows_give_the_melting_boiling_and_vapour_pressure_of_zinc() {
    let (_, t, _) = setup();
    assert!((t.zinc_melting_k() - 692.7).abs() < 1e-9);
    assert!((t.zinc_boiling_k() - 1180.2).abs() < 1e-9);
    for (k, bar) in [
        (700.0, 0.00026),
        (800.0, 0.0034),
        (900.0, 0.0245),
        (1000.0, 0.118),
    ] {
        let p = t.vapour_pressure_bar(k).unwrap();
        assert!((p / bar - 1.0).abs() < 0.06, "{k} K: {p} bar");
    }
    // One atmosphere (1 bar) at the printed boiling point.
    assert!((t.vapour_pressure_bar(1180.0).unwrap() - 1.0).abs() < 0.02);
    // The ideal gas carried down to 298.15 K agrees with the NBS value (130.73 kJ/mol).
    assert!((t.vapour_enthalpy(298.15).unwrap() - 130_730.0).abs() < 500.0);
    assert!(t.vapour_enthalpy(250.0).is_err());
    assert!(t.vapour_enthalpy(1900.0).is_err());
}

#[test]
fn the_retort_gas_reaches_one_bar_near_the_boiling_point() {
    let (_, t, _) = setup();
    let cold = t.retort_gas(1100.0).unwrap();
    let hot = t.retort_gas(1200.0).unwrap();
    assert!(
        (cold.total_bar() - 0.279).abs() < 0.02,
        "{}",
        cold.total_bar()
    );
    assert!((hot.total_bar() - 1.43).abs() < 0.1, "{}", hot.total_bar());
    // Carbon dioxide is a small part of the gas over hot carbon, and the oxygen balances.
    for g in [cold, hot] {
        assert!(g.co2_bar / g.total_bar() < 0.02);
        assert!((g.zinc_bar - g.co_bar - 2.0 * g.co2_bar).abs() < 1e-9 * g.zinc_bar);
    }
}

#[test]
fn the_roast_closes_and_leaves_the_printed_sulfur() {
    let (e, t, v) = setup();
    let ore = zinc::ore_lot("blende", 100.0, &v, &e).unwrap();
    let r = zinc::roast(&ore, &roast_settings(1173.15, 1.3), &v, &t, &e).unwrap();
    let product = r.product_lot("test");
    assert_closed(&[&ore], &[&product], &r.atmosphere_exchange_mol);
    assert!(
        (r.sulfur_fraction - 0.01).abs() < 1e-6,
        "{}",
        r.sulfur_fraction
    );
    assert!(r.product.fes2 == 0.0 && r.product.fe2o3 > 0.0);
    assert!(r.zinc_to_oxide > 0.95 && r.zinc_to_oxide < 1.0);
    assert!(r.heat_j.unwrap() < 0.0, "the roast gives heat");
    // The mass: ore + oxygen taken = roasted ore + sulfur and oxygen given off.
    let gas: f64 = r
        .atmosphere_exchange_mol
        .iter()
        .map(|(el, n)| n * m(el, &e))
        .sum();
    assert!((ore.mass_kg(&e).unwrap() + gas - product.mass_kg(&e).unwrap()).abs() < 1e-9);
}

#[test]
fn too_little_air_leaves_sulfide_in_the_roasted_ore() {
    let (e, t, v) = setup();
    let ore = zinc::ore_lot("blende", 100.0, &v, &e).unwrap();
    let r = zinc::roast(&ore, &roast_settings(1173.15, 0.5), &v, &t, &e).unwrap();
    assert!(r.zinc_to_oxide < 0.6);
    assert!(r.sulfur_fraction > 0.08);
    assert!(r.o2_out_mol.abs() < 1e-9);
    assert_closed(
        &[&ore],
        &[&r.product_lot("test")],
        &r.atmosphere_exchange_mol,
    );
}

#[test]
fn calamine_calcines_only_where_its_gas_passes_the_atmosphere() {
    let (e, t, v) = setup();
    let ore = zinc::ore_lot("calamine", 100.0, &v, &e).unwrap();
    let cold_k = 673.15;
    let hot_k = 1100.0;
    assert!(t.smithsonite_co2_bar(hot_k).unwrap() > 1.0);
    let hot = zinc::roast(&ore, &roast_settings(hot_k, 0.0), &v, &t, &e).unwrap();
    assert!(hot.product.znco3 == 0.0 && hot.co2_out_mol > 0.0);
    assert!(hot.heat_j.unwrap() > 0.0, "calcination takes heat");
    assert_closed(
        &[&ore],
        &[&hot.product_lot("test")],
        &hot.atmosphere_exchange_mol,
    );
    let cold = zinc::roast(&ore, &roast_settings(cold_k, 0.0), &v, &t, &e).unwrap();
    if t.smithsonite_co2_bar(cold_k).unwrap() < 1.0 {
        assert!(cold.co2_out_mol == 0.0 && cold.product.znco3 > 0.0);
    }
}

#[test]
fn the_roast_refuses_out_of_range_settings() {
    let (e, t, v) = setup();
    let ore = zinc::ore_lot("blende", 10.0, &v, &e).unwrap();
    for s in [
        roast_settings(900.0, 1.0),
        roast_settings(1350.0, 1.0),
        roast_settings(1173.15, 1.6),
        roast_settings(1173.15, -0.1),
        roast_settings(f64::NAN, 1.0),
    ] {
        assert!(zinc::roast(&ore, &s, &v, &t, &e).is_err(), "{s:?}");
    }
    assert!(zinc::ore_lot("gold", 1.0, &v, &e).is_err());
    assert!(zinc::roast(&carbon(1.0, &e), &roast_settings(1173.15, 1.0), &v, &t, &e).is_err());
}

#[test]
fn the_retort_distils_zinc_and_closes() {
    let (e, t, v) = setup();
    let (_, charge) = roasted("blende", 130.0);
    let fuel = carbon(35.0, &e);
    let r = zinc::retort(
        &charge,
        &fuel,
        &retort_settings(1373.15, 773.15),
        &v,
        &t,
        &e,
    )
    .unwrap();
    assert!(r.distils && !r.carbon_short);
    assert_closed(
        &[&charge, &fuel],
        &[
            &r.spelter_lot("t"),
            &r.blue_powder_lot("t"),
            &r.residue_lot("t"),
        ],
        &r.atmosphere_exchange_mol,
    );
    // Belgian practice lost 10 to 25 % of the zinc (Ingalls ch. XII): what is not in the
    // spelter or the blue powder is that loss.
    let in_charge = r.zinc_in_charge_mol;
    let recovered = r.spelter.zn + r.blue_powder.zn + r.blue_powder.zno;
    let lost = 1.0 - recovered / in_charge;
    assert!((0.10..0.25).contains(&lost), "loss {lost}");
    assert!(r.recovery > 0.65 && r.recovery < 0.85, "{}", r.recovery);
    // Blue powder: 5 to 10 % of the condensed zinc, a little more with the reoxidation.
    let powder = r.blue_powder.zinc_mol() / (r.spelter.zn + r.blue_powder.zinc_mol());
    assert!((0.05..0.10).contains(&powder), "{powder}");
    assert!(r.co_out_mol > 0.0 && r.heat_j.unwrap() > 0.0);
    let zns_left = r.residue.zns;
    assert!(zns_left > 0.0, "zinc sulfide is not reduced");
}

#[test]
fn a_cold_retort_gives_no_zinc() {
    let (e, t, v) = setup();
    let (_, charge) = roasted("blende", 130.0);
    let r = zinc::retort(
        &charge,
        &carbon(35.0, &e),
        &retort_settings(1100.0, 773.15),
        &v,
        &t,
        &e,
    )
    .unwrap();
    assert!(!r.distils && r.spelter.zn == 0.0 && r.reduced_mol == 0.0);
    assert!(r.gas.total_bar() < 1.0);
    assert!(r.residue.zno > 0.0);
}

#[test]
fn the_condenser_temperature_decides_where_the_zinc_ends() {
    let (e, t, v) = setup();
    let (_, charge) = roasted("blende", 130.0);
    let fuel = carbon(35.0, &e);
    let run =
        |k: f64| zinc::retort(&charge, &fuel, &retort_settings(1373.15, k), &v, &t, &e).unwrap();
    let good = run(773.15);
    let cold = run(650.0);
    let hot = run(1050.0);
    // Below the melting point everything condenses as dust.
    assert!(cold.spelter.zn == 0.0 && cold.blue_powder.zn > good.spelter.zn);
    // A hot condenser lets the vapour out with the gas.
    assert!(hot.uncondensed_mol > 10.0 * good.uncondensed_mol);
    assert!(hot.spelter.zn < good.spelter.zn);
    for r in [good, cold, hot] {
        assert_closed(
            &[&charge, &fuel],
            &[
                &r.spelter_lot("t"),
                &r.blue_powder_lot("t"),
                &r.residue_lot("t"),
            ],
            &r.atmosphere_exchange_mol,
        );
    }
}

#[test]
fn blue_powder_goes_round_again_and_short_carbon_is_visible() {
    let (e, t, v) = setup();
    let (_, charge) = roasted("blende", 130.0);
    let s = retort_settings(1373.15, 773.15);
    let short = zinc::retort(&charge, &carbon(5.0, &e), &s, &v, &t, &e).unwrap();
    assert!(short.carbon_short && short.residue.zno > 0.0);
    let first = zinc::retort(&charge, &carbon(35.0, &e), &s, &v, &t, &e).unwrap();
    let powder = first.blue_powder_lot("t");
    let fuel = carbon(1.0, &e);
    let again = zinc::retort(&powder, &fuel, &s, &v, &t, &e).unwrap();
    assert!(again.spelter.zn > 0.5 * powder_zinc(&powder));
    assert_closed(
        &[&powder, &fuel],
        &[
            &again.spelter_lot("t"),
            &again.blue_powder_lot("t"),
            &again.residue_lot("t"),
        ],
        &again.atmosphere_exchange_mol,
    );
}

fn powder_zinc(lot: &Lot) -> f64 {
    ZincAmounts::of_lot(lot).unwrap().0.zinc_mol()
}

#[test]
fn coal_gives_its_fixed_carbon_and_its_volatile_matter_leaves() {
    let (e, t, v) = setup();
    let entry = &carbonization::pilot().unwrap().entries[0];
    let analysis = entry.analysis();
    let coal = Lot::coal(&analysis, 70.0, &e).unwrap();
    let parts = zinc::reducing_fuel(&coal, &e).unwrap();
    let fixed = analysis.fixed_carbon * 70.0 / m("C", &e);
    assert!((parts.carbon_mol - fixed).abs() < 1e-9 * fixed);
    let (_, charge) = roasted("blende", 130.0);
    let r = zinc::retort(
        &charge,
        &coal,
        &retort_settings(1373.15, 773.15),
        &v,
        &t,
        &e,
    )
    .unwrap();
    assert!(r.atmosphere_exchange_mol["H"] < 0.0);
    assert_closed(
        &[&charge, &coal],
        &[
            &r.spelter_lot("t"),
            &r.blue_powder_lot("t"),
            &r.residue_lot("t"),
        ],
        &r.atmosphere_exchange_mol,
    );
}

#[test]
fn the_retort_refuses_what_it_does_not_model() {
    let (e, t, v) = setup();
    let (ore, charge) = roasted("blende", 10.0);
    let fuel = carbon(5.0, &e);
    for s in [
        retort_settings(1000.0, 773.15),
        retort_settings(1600.0, 773.15),
        retort_settings(1373.15, 500.0),
        retort_settings(1373.15, 1150.0),
    ] {
        assert!(matches!(
            zinc::retort(&charge, &fuel, &s, &v, &t, &e),
            Err(Error::Range(_))
        ));
    }
    let s = retort_settings(1373.15, 773.15);
    // Raw ore and raw calamine must be roasted first.
    assert!(zinc::retort(&ore, &fuel, &s, &v, &t, &e).is_err());
    let calamine = zinc::ore_lot("calamine", 10.0, &v, &e).unwrap();
    assert!(zinc::retort(&calamine, &fuel, &s, &v, &t, &e).is_err());
    // No carbon.
    assert!(zinc::retort(&charge, &charge, &s, &v, &t, &e).is_err());
}

#[test]
fn the_zinc_assay_weighs_all_the_zinc() {
    let (e, _, v) = setup();
    let ore = zinc::ore_lot("blende", 0.001, &v, &e).unwrap();
    let a = zinc::assay_zinc(&ore, &e).unwrap();
    let fraction = zinc::zinc_fraction(a.zno_kg, a.sample_kg, &e).unwrap();
    assert!((fraction - 0.80 * m("Zn", &e) / m("ZnS", &e)).abs() < 1e-9);
}

#[test]
fn the_same_inputs_give_the_same_bytes() {
    let (e, t, v) = setup();
    let (_, charge) = roasted("blende-poor", 50.0);
    let fuel = carbon(20.0, &e);
    let s = retort_settings(1373.15, 773.15);
    let a = zinc::retort(&charge, &fuel, &s, &v, &t, &e).unwrap();
    let b = zinc::retort(&charge, &fuel, &s, &v, &t, &e).unwrap();
    assert_eq!(
        serde_json::to_string(&a).unwrap(),
        serde_json::to_string(&b).unwrap()
    );
}
