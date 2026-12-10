//! MET5: the tin works: every element and the mass close, the printed rows give the heats,
//! the failures are visible and the model refuses beyond its ranges.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        Error,
        lot::{Component, Lot, species_molar_mass_formula},
        silver::{balance_residual, lots_elements},
        thermo::Species,
        tin::{
            self, BronzeClass, BronzeSettings, TinAmounts, TinCalcineSettings, TinRefineSettings,
            TinSmeltSettings, TinThermo, TinValues, TinplateSettings,
        },
    },
};

fn setup() -> (ElementTable, TinThermo, TinValues) {
    (
        ElementTable::builtin().unwrap(),
        TinThermo::builtin().unwrap(),
        TinValues::bundled().unwrap(),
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

fn iron(kg: f64, e: &ElementTable) -> Lot {
    TinAmounts {
        fe: kg / m("Fe", e),
        ..TinAmounts::default()
    }
    .lot("material.black_plate", "test")
}

fn metal(sn_kg: f64, fe_kg: f64, as_kg: f64, e: &ElementTable) -> Lot {
    TinAmounts {
        sn: sn_kg / m("Sn", e),
        fe: fe_kg / m("Fe", e),
        arsenic: as_kg / m("As", e),
        ..TinAmounts::default()
    }
    .lot(tin::CRUDE_RECORD, "test")
}

fn copper(kg: f64, e: &ElementTable) -> Lot {
    TinAmounts {
        cu: kg / m("Cu", e),
        ..TinAmounts::default()
    }
    .lot("material.crude_copper_anode", "test")
}

fn smelt_at(furnace_k: f64) -> TinSmeltSettings {
    TinSmeltSettings {
        furnace_k,
        hold_s: 6.0 * 3600.0,
    }
}

fn calcine_at(furnace_k: f64, air_ratio: f64) -> TinCalcineSettings {
    TinCalcineSettings {
        furnace_k,
        air_ratio,
        hold_s: 6.0 * 3600.0,
    }
}

#[test]
fn printed_rows_give_the_melting_points_and_the_fusion_of_tin() {
    let (_, t, _) = setup();
    assert!((t.tin_melting_k() - 505.1).abs() < 1e-9);
    assert!((t.copper_melting_k() - 1357.8).abs() < 1e-9);
    // 26.13 - 11.88 J/(mol K) at 505.1 K is the printed 7.195 kJ of fusion.
    let jump = t.tin_enthalpy(505.1).unwrap() - t.tin_enthalpy(505.099_999).unwrap();
    assert!((jump - 7195.0).abs() < 10.0, "{jump}");
    assert!((t.cassiterite_enthalpy(298.15).unwrap() + 577_600.0).abs() < 1e-6);
    // Cassiterite's rows end at 1500 K.
    assert!(t.cassiterite_enthalpy(1501.0).is_err());
}

#[test]
fn calcining_drives_off_nine_tenths_of_the_arsenic_and_closes() {
    let (e, t, v) = setup();
    let ore = tin::ore_lot("lode-concentrate", 100.0, &v, &e).unwrap();
    let r = tin::calcine(&ore, &calcine_at(973.15, 1.2), &v, &t, &e).unwrap();
    assert!((r.arsenic_removed - 0.9).abs() < 1e-12);
    assert!((r.so2_out_mol - 2.0 * r.as2o3_fume_mol).abs() < 1e-12);
    assert!(r.warming_heat_j.unwrap() > 0.0);
    assert_closed(&[&ore], &[&r.product_lot("x")], &r.atmosphere_exchange_mol);
    // Short of air, less arsenic leaves.
    let short = tin::calcine(&ore, &calcine_at(973.15, 0.3), &v, &t, &e).unwrap();
    assert!((short.arsenic_removed - 0.3).abs() < 1e-12);
    assert_closed(
        &[&ore],
        &[&short.product_lot("x")],
        &short.atmosphere_exchange_mol,
    );
    // Stream tin has nothing to drive off; the range is refused.
    let stream = tin::ore_lot("stream-tin", 10.0, &v, &e).unwrap();
    assert!(matches!(
        tin::calcine(&stream, &calcine_at(973.15, 1.0), &v, &t, &e),
        Err(Error::Input(_))
    ));
    for k in [800.0, 1100.0] {
        assert!(matches!(
            tin::calcine(&ore, &calcine_at(k, 1.0), &v, &t, &e),
            Err(Error::Range(_))
        ));
    }
}

#[test]
fn the_practice_charge_gives_the_printed_split_of_tin() {
    let (e, t, v) = setup();
    let ore = tin::ore_lot("lode-concentrate", 100.0, &v, &e).unwrap();
    let roasted = tin::calcine(&ore, &calcine_at(973.15, 1.3), &v, &t, &e)
        .unwrap()
        .product_lot("x");
    let fuel = carbon(15.0, &e);
    let r = tin::smelt(&roasted, &fuel, &smelt_at(1473.15), &v, &t, &e).unwrap();
    assert!((r.recovery - 0.83).abs() < 1e-9, "{}", r.recovery);
    assert!(
        (0.20..=0.40).contains(&r.slag_tin_fraction),
        "{}",
        r.slag_tin_fraction
    );
    assert!(
        (0.98..0.996).contains(&r.metal_tin_fraction),
        "{}",
        r.metal_tin_fraction
    );
    assert!(!r.carbon_short);
    assert_closed(
        &[&roasted, &fuel],
        &[&r.metal_lot("m"), &r.slag_lot("s")],
        &r.atmosphere_exchange_mol,
    );
    // The reduction takes heat.
    assert!(r.heat_j.unwrap() > 0.0);
    // Above the printed rows of cassiterite the heat is not given.
    let hot = tin::smelt(&roasted, &fuel, &smelt_at(1573.15), &v, &t, &e).unwrap();
    assert!(hot.heat_j.is_none());
    assert!((hot.recovery - r.recovery).abs() < 1e-12);
}

#[test]
fn the_heat_of_a_clean_reduction_is_the_printed_one() {
    let (e, t, v) = setup();
    // SnO2 alone with exactly its carbon: nothing can hold tin in a slag.
    let n = 10.0;
    let charge = TinAmounts {
        sno2: n,
        ..TinAmounts::default()
    }
    .lot(tin::STREAM_RECORD, "test");
    let fuel = carbon(2.0 * n * m("C", &e), &e);
    let r = tin::smelt(&charge, &fuel, &smelt_at(1423.15), &v, &t, &e).unwrap();
    assert!((r.metal.sn - n).abs() < 1e-9);
    let base = chemifacta_core::metallurgy::thermo::Thermochemistry::builtin().unwrap();
    let h = |s: Species, k: f64| base.at(s, k).unwrap().enthalpy_j_per_mol;
    let expected = n * t.tin_enthalpy(1423.15).unwrap()
        + 2.0 * n * h(Species::CarbonMonoxide, 1423.15)
        - n * t.cassiterite_enthalpy(298.15).unwrap()
        - 2.0 * n * h(Species::Carbon, 298.15);
    assert!((r.heat_j.unwrap() - expected).abs() < 1e-6 * expected.abs());
}

/// MET5S2: a dug seam's coal reports its ash resolved (quartz, hematite), not as one unresolved
/// lump. The furnace must take it, pass it to the slag untouched and close every element.
#[test]
fn coal_with_a_resolved_ash_goes_to_the_slag_and_closes() {
    let (e, t, v) = setup();
    let n = 10.0;
    let charge = TinAmounts {
        sno2: n,
        ..TinAmounts::default()
    }
    .lot(tin::STREAM_RECORD, "test");
    let mut fuel = carbon(2.0 * n * m("C", &e), &e);
    fuel.components.push(Component::Phase {
        species: Species::Quartz,
        mol: 0.4,
    });
    fuel.components.push(Component::Phase {
        species: Species::Hematite,
        mol: 0.1,
    });
    fuel.components.push(Component::Chemical {
        record: "substance.alumina".into(),
        formula: "Al2O3".into(),
        phase: "s".into(),
        mol: 0.3,
    });
    let r = tin::smelt(&charge, &fuel, &smelt_at(1473.15), &v, &t, &e).unwrap();
    for species in [Species::Quartz, Species::Hematite] {
        assert!(
            r.slag_extra
                .iter()
                .any(|c| matches!(c, Component::Phase { species: s, .. } if *s == species)),
            "{species:?} stays in the slag"
        );
    }
    let metal = r.metal_lot("test");
    let slag = r.slag_lot("test");
    assert_closed(
        &[&charge, &fuel],
        &[&metal, &slag],
        &r.atmosphere_exchange_mol,
    );
    // The slag, ash and all, goes back into the furnace with scrap iron (the refining of the slag).
    let (a, inert) = TinAmounts::of_lot(&slag).unwrap();
    assert!(
        a.sio2 > 0.0
            && inert
                .iter()
                .any(|c| matches!(c, Component::Chemical { formula, .. } if formula == "Al2O3"))
    );
}

#[test]
fn too_little_and_too_much_coal_both_show() {
    let (e, t, v) = setup();
    let ore = tin::ore_lot("lode-concentrate", 100.0, &v, &e).unwrap();
    let little = tin::smelt(&ore, &carbon(5.0, &e), &smelt_at(1473.15), &v, &t, &e).unwrap();
    assert!(little.carbon_short);
    assert!(little.recovery < 0.5);
    let much_fuel = carbon(40.0, &e);
    let much = tin::smelt(&ore, &much_fuel, &smelt_at(1473.15), &v, &t, &e).unwrap();
    assert!(much.metal_tin_fraction < little.metal_tin_fraction);
    assert!(much.slag.c > 0.0);
    // Uncalcined ore gives all its arsenic to the metal.
    assert!((much.metal.arsenic - TinAmounts::of_lot(&ore).unwrap().0.feass).abs() < 1e-12);
    for r in [&little, &much] {
        let fuel = if r.carbon_short {
            carbon(5.0, &e)
        } else {
            much_fuel.clone()
        };
        assert_closed(
            &[&ore, &fuel],
            &[&r.metal_lot("m"), &r.slag_lot("s")],
            &r.atmosphere_exchange_mol,
        );
    }
    for k in [1400.0, 1700.0] {
        assert!(matches!(
            tin::smelt(&ore, &much_fuel, &smelt_at(k), &v, &t, &e),
            Err(Error::Range(_))
        ));
    }
}

#[test]
fn the_slag_gives_back_most_of_its_tin_to_scrap_iron_and_coal() {
    let (e, t, v) = setup();
    let ore = tin::ore_lot("lode-concentrate", 100.0, &v, &e).unwrap();
    let first = tin::smelt(&ore, &carbon(15.0, &e), &smelt_at(1473.15), &v, &t, &e).unwrap();
    let slag = first.slag_lot("s");
    let scrap = iron(0.047 * first.metal.sn * m("Sn", &e), &e);
    let lime = TinAmounts {
        cao: 2.0 / m("CaO", &e),
        ..TinAmounts::default()
    }
    .lot("species.legacy_024", "test");
    let fuel = carbon(3.0, &e);
    let r = tin::smelt_slag(
        &slag,
        &scrap,
        Some(&lime),
        &fuel,
        &smelt_at(1473.15),
        &v,
        &t,
        &e,
    )
    .unwrap();
    assert!((r.recovery - 0.88).abs() < 1e-9);
    assert!(
        (r.metal_tin_fraction - 0.955).abs() < 0.02,
        "{}",
        r.metal_tin_fraction
    );
    assert!(
        (0.02..0.09).contains(&r.slag_tin_fraction),
        "{}",
        r.slag_tin_fraction
    );
    // About 2 % of the ore's tin is lost in all.
    let lost = r.slag.sno2 / TinAmounts::of_lot(&ore).unwrap().0.sno2;
    assert!((lost - 0.02).abs() < 0.005, "{lost}");
    assert_closed(
        &[&slag, &scrap, &lime, &fuel],
        &[&r.metal_lot("m"), &r.slag_lot("s2")],
        &r.atmosphere_exchange_mol,
    );
    // Scrap that is not iron is refused.
    assert!(matches!(
        tin::smelt_slag(&slag, &lime, None, &fuel, &smelt_at(1473.15), &v, &t, &e),
        Err(Error::Input(_))
    ));
}

#[test]
fn liquation_takes_the_iron_into_a_dross() {
    let (e, t, v) = setup();
    let crude = metal(99.0, 0.8, 0.2, &e);
    let s = TinRefineSettings {
        bath_k: 540.0,
        hold_s: 3600.0,
    };
    let r = tin::refine(&crude, &s, &v, &t, &e).unwrap();
    assert!(
        (r.iron_fraction - 0.0014).abs() < 2e-5,
        "{}",
        r.iron_fraction
    );
    assert!(r.recovery > 0.94 && r.recovery < 0.98, "{}", r.recovery);
    assert!(r.arsenic_fraction < 0.002);
    assert_closed(
        &[&crude],
        &[&r.refined_lot("r"), &r.dross_lot("d")],
        &r.atmosphere_exchange_mol,
    );
    // The dross goes back to the furnace.
    let back = tin::smelt(
        &r.dross_lot("d"),
        &carbon(1.0, &e),
        &smelt_at(1473.15),
        &v,
        &t,
        &e,
    );
    assert!(back.is_ok());
    for k in [500.0, 800.0] {
        let s = TinRefineSettings { bath_k: k, ..s };
        assert!(matches!(
            tin::refine(&crude, &s, &v, &t, &e),
            Err(Error::Range(_))
        ));
    }
}

#[test]
fn bronze_is_named_by_its_tin_and_refused_beyond_it() {
    let (e, t, v) = setup();
    let s = BronzeSettings {
        melt_k: 1450.0,
        hold_s: 0.0,
    };
    for (sn, class) in [
        (10.0, BronzeClass::Gunmetal),
        (20.5, BronzeClass::BellMetal),
        (33.0, BronzeClass::Speculum),
        (4.0, BronzeClass::Other),
    ] {
        let (cu, tin_lot) = (copper(100.0 - sn, &e), metal(sn, 0.0, 0.0, &e));
        let r = tin::bronze(&cu, &tin_lot, &s, &v, &t, &e).unwrap();
        assert_eq!(r.class, class, "{sn}");
        assert!(r.heat_j.unwrap() > 0.0);
        assert_closed(
            &[&cu, &tin_lot],
            &[&r.bronze_lot("b"), &r.skimmings_lot("s")],
            &r.atmosphere_exchange_mol,
        );
    }
    let (cu, tin_lot) = (copper(50.0, &e), metal(50.0, 0.0, 0.0, &e));
    assert!(matches!(
        tin::bronze(&cu, &tin_lot, &s, &v, &t, &e),
        Err(Error::Range(_))
    ));
    let cold = BronzeSettings {
        melt_k: 1300.0,
        ..s
    };
    assert!(matches!(
        tin::bronze(&cu, &tin_lot, &cold, &v, &t, &e),
        Err(Error::Range(_))
    ));
}

#[test]
fn a_box_of_plates_takes_the_printed_weight_of_tin() {
    let (e, t, v) = setup();
    // 112 lb of tinplate holds 43.9 kg of black plate.
    let plate = iron(43.9, &e);
    let pickle = Lot::new(
        "species.legacy_047",
        "test",
        vec![
            Component::Chemical {
                record: "species.legacy_047".into(),
                formula: "H2SO4".into(),
                phase: "l".into(),
                mol: 20.0,
            },
            Component::Chemical {
                record: "species.legacy_001".into(),
                formula: "H2O".into(),
                phase: "l".into(),
                mol: 500.0,
            },
        ],
    );
    let pot = metal(20.0, 0.0, 0.0, &e);
    let s = TinplateSettings {
        bath_k: 560.0,
        hold_s: 3600.0,
    };
    let r = tin::tinplate(&plate, &pickle, &pot, &s, &v, &t, &e).unwrap();
    assert!((r.coverage - 1.0).abs() < 1e-12);
    let used = r.plate.sn * m("Sn", &e);
    assert!((used - 6.9).abs() < 0.1, "{used}");
    assert!(r.warming_heat_j.unwrap() > 0.0);
    assert_closed(
        &[&plate, &pickle, &pot],
        &[&r.tinplate_lot("t"), &r.pot_lot("p"), &r.liquor_lot("l")],
        &r.atmosphere_exchange_mol,
    );
    let short = tin::tinplate(&plate, &pickle, &metal(3.0, 0.0, 0.0, &e), &s, &v, &t, &e).unwrap();
    assert!(short.coverage < 0.5);
    for k in [500.0, 650.0] {
        let s = TinplateSettings { bath_k: k, ..s };
        assert!(matches!(
            tin::tinplate(&plate, &pickle, &pot, &s, &v, &t, &e),
            Err(Error::Range(_))
        ));
    }
}

#[test]
fn the_assay_gives_back_the_tin_and_the_same_inputs_give_the_same_results() {
    let (e, t, v) = setup();
    let ore = tin::ore_lot("stream-tin", 0.001, &v, &e).unwrap();
    let a = tin::assay_tin(&ore, &e).unwrap();
    let f = tin::tin_fraction(a.sno2_kg, a.sample_kg, &e).unwrap();
    assert!((f - 0.95 * m("Sn", &e) / m("SnO2", &e)).abs() < 1e-9);
    let once = tin::smelt(&ore, &carbon(0.0002, &e), &smelt_at(1473.15), &v, &t, &e).unwrap();
    let again = tin::smelt(&ore, &carbon(0.0002, &e), &smelt_at(1473.15), &v, &t, &e).unwrap();
    assert_eq!(
        serde_json::to_string(&once).unwrap(),
        serde_json::to_string(&again).unwrap()
    );
}
