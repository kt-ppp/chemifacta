//! MET2b-3: the furnace gases of the dry copper works: the SO2 share is the
//! mole balance of the day (never set), the sourced ranges, the finished
//! blister, determinism.

use chemifacta_core::{
    electro::copper_refining::species::Inv,
    element::ElementTable,
    metallurgy::{
        copper_smelter::{
            converter_gas, finished_blister, furnace_gas, roast_coal_kg_per_kg_ore, roaster_gas,
        },
        copper_sulfide::{self as cu, CopperThermo, MatteSettings, RoastSettings, Values},
        lot::species_molar_mass_formula,
    },
};

fn route(
    sample: &str,
) -> (
    ElementTable,
    Values,
    cu::RoastResult,
    cu::MatteResult,
    cu::ConverterResult,
) {
    let e = ElementTable::builtin().unwrap();
    let t = CopperThermo::builtin().unwrap();
    let v = Values::bundled().unwrap();
    let ore = cu::ore_lot(sample, 100.0, &e).unwrap();
    let settings = RoastSettings {
        temperature_k: 790.0,
        air_ratio: 0.5,
        hold_s: 3600.0,
    };
    let r = cu::roast(&ore, &settings, &t, &v, &e).unwrap();
    let plan = cu::matte_flux_plan(
        Some(&r.calcine),
        Some(&cu::iron_flux_lot(1.0, &e).unwrap()),
        Some(&cu::silica_flux_lot(1.0, &e).unwrap()),
        Some(&cu::limestone_lot(1.0, &e).unwrap()),
        &v,
        &e,
    )
    .unwrap();
    let mass = r.calcine.mass_kg(&e).unwrap();
    let iron = cu::iron_flux_lot(plan.iron_flux_kg_per_kg_calcine * mass + 1e-12, &e).unwrap();
    let silica = cu::silica_flux_lot(plan.silica_kg_per_kg_calcine * mass + 1e-12, &e).unwrap();
    let lime = cu::limestone_lot(plan.limestone_kg_per_kg_calcine * mass + 1e-12, &e).unwrap();
    let m = cu::matte_smelt(
        &r.calcine,
        &[&iron, &silica, &lime],
        &MatteSettings { hold_s: 1800.0 },
        &v,
        &e,
    )
    .unwrap();
    let quartz = cu::silica_flux_lot(m.matte.mass_kg(&e).unwrap() * 0.5, &e).unwrap();
    let c = cu::convert(&m.matte, &[&quartz], &v, &e).unwrap();
    (e, v, r, m, c)
}

#[test]
fn the_gas_shares_come_from_the_mole_balance_and_fall_in_the_printed_ranges() {
    let (e, v, r, m, c) = route("rich");
    let roaster = roaster_gas(&r, &v.gas);
    // H p.70: the printed roaster gases hold 2.25 to 7.91 % SO2.
    assert!(
        (0.0225..=0.0791).contains(&roaster.so2_fraction()),
        "{}",
        roaster.so2_fraction()
    );
    let (blister, so2) = finished_blister(&c, &e).unwrap();
    let converter = converter_gas(&c, so2, &v.gas);
    // H: the converter gases hold 2.8 % (flue) to 11 % (pots).
    assert!(
        (0.028..=0.11).contains(&converter.so2_fraction()),
        "{}",
        converter.so2_fraction()
    );
    // The fuel-fired furnace gas is far leaner than a chamber's floor.
    // Coal at the printed ratio of the charge, 75 % carbon, burnt to CO2.
    let charge_kg = r.calcine.mass_kg(&e).unwrap() * 2.0;
    let carbon_mol = 0.75 * v.fuel.furnace_coal_kg_per_kg_charge * charge_kg / 0.012011;
    let furnace = furnace_gas(
        &m.gas_mol,
        m.air_o2_mol,
        &std::collections::BTreeMap::from([("CO2".to_owned(), carbon_mol)]),
        carbon_mol,
        &v.gas,
    );
    assert!(furnace.so2_fraction() < 0.01, "{}", furnace.so2_fraction());
    // A leakier roaster gives a leaner gas (nothing is set).
    let mut leaky = v.gas.clone();
    leaky.roaster_leak_air_ratio = 4.0;
    assert!(roaster_gas(&r, &leaky).so2_fraction() < roaster.so2_fraction());
    // Deterministic.
    assert_eq!(roaster_gas(&r, &v.gas), roaster);
    // The finished blister is in the refining cell's species.
    assert!(Inv::from_lot(&blister).is_ok());
}

#[test]
fn the_finished_blister_keeps_every_element_but_the_sulfur() {
    let (e, _, _, _, c) = route("rich");
    let (blister, so2) = finished_blister(&c, &e).unwrap();
    let before = c.blister.element_mol(&e).unwrap();
    let after = blister.element_mol(&e).unwrap();
    for el in ["Cu", "Ag", "Fe"] {
        let (a, b) = (
            before.get(el).copied().unwrap_or(0.0),
            after.get(el).copied().unwrap_or(0.0),
        );
        assert!((a - b).abs() <= 1e-12 * (1.0 + a), "{el}: {a} vs {b}");
    }
    assert!(!after.contains_key("S"));
    assert!((so2 - before["S"]).abs() <= 1e-12 * (1.0 + before["S"]));
    // The mass of the blister and of the SO2 less the oxygen is the converter's.
    let mm = |f: &str| species_molar_mass_formula(f, &e).unwrap();
    let lhs = blister.mass_kg(&e).unwrap() + so2 * mm("SO2");
    let rhs = c.blister.mass_kg(&e).unwrap() + so2 * mm("O2");
    assert!((lhs - rhs).abs() < 1e-9, "{lhs} vs {rhs}");
}

#[test]
fn the_roast_coal_follows_the_ore_sulfur_between_the_two_printed_points() {
    let v = Values::bundled().unwrap();
    assert_eq!(roast_coal_kg_per_kg_ore(0.28, &v.fuel), 0.0);
    assert_eq!(roast_coal_kg_per_kg_ore(0.15, &v.fuel), 0.09);
    let mid = roast_coal_kg_per_kg_ore(0.215, &v.fuel);
    assert!(mid > 0.0 && mid < 0.09);
}
