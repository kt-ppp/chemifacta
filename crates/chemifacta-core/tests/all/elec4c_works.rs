//! ELEC4-3: the potline of the aluminium works. The pot is steady, its day balances
//! (elements, charge, energy), the line scales with the metal tapped, and the numbers are
//! compared with the historical range, not fitted to it.

use std::collections::BTreeMap;

use chemifacta_core::{
    electro::aluminium::{
        lots,
        params::params,
        works::{
            ALUMINA_CODE, ALUMINIUM, ALUMINIUM_FLUORIDE_CODE, CARBON_ANODE_CODE, CRYOLITE_CODE,
            INGOT_AL_MIN, ingot_aluminium_share, pot_day, pot_reference, run_potline,
        },
    },
    element::ElementTable,
    metallurgy::lot::Lot,
};

fn e() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn elements_of(lot: &Lot, el: &ElementTable) -> BTreeMap<String, f64> {
    chemifacta_core::adv1_works::elements_of(lot, el).unwrap()
}

#[test]
fn the_reference_pot_is_steady_and_in_the_historical_range() {
    let el = e();
    let d = pot_day(&el).unwrap();
    let p = params().unwrap();
    // Steady: the pot ends the day at the temperature it started at.
    assert!(d.drift_k.abs() <= p.works.max_drift_k, "{}", d.drift_k);
    // The energy balance of the cell closes (work + furnace - loss - enthalpy change).
    assert!(
        d.energy_residual_j.abs() < 1e-6 * d.electric_j,
        "{}",
        d.energy_residual_j
    );
    // Not fitted: the specific work lies between the modern cell (13.5 kWh/kg) and the
    // 1890 works (about 30 kWh/kg, Richards 1896 / ELEC4.md), and the efficiency is a result.
    let k = d.kwh_per_kg();
    assert!((13.0..40.0).contains(&k), "{k}");
    assert!(
        (0.80..1.0).contains(&d.current_efficiency),
        "{}",
        d.current_efficiency
    );
    // Faraday: the metal tapped cannot exceed the charge's.
    let ideal_kg = d.current_a * 86_400.0 / (3.0 * 96_485.332_12) * 0.026_981_5;
    assert!(d.metal_kg < ideal_kg && d.metal_kg > 0.8 * ideal_kg);
    println!(
        "pot: {:.2} A, {:.3} kg/day, {:.1} kWh/kg, eff {:.3}, {:.2} V, drift {:.2} K",
        d.current_a, d.metal_kg, k, d.current_efficiency, d.end_voltage_v, d.drift_k
    );
}

#[test]
fn the_potline_conserves_elements_and_is_proportional() {
    let el = e();
    let b = run_potline(100.0, &el).unwrap();
    assert_eq!(b.products.len(), 1);
    assert_eq!(b.products[0].0, ALUMINIUM);
    let ingot = &b.products[0].1;
    assert!((ingot.mass_kg(&el).unwrap() - 100.0).abs() < 1e-9);
    assert!(ingot_aluminium_share(ingot, &el).unwrap() >= INGOT_AL_MIN);
    // What the merchants sell, as lots.
    let kg = |code: &str| {
        b.merchants
            .iter()
            .find(|(c, _)| *c == code)
            .map(|(_, kg)| *kg)
            .unwrap()
    };
    let inputs = [
        lots::alumina_powder(kg(ALUMINA_CODE), &el).unwrap(),
        lots::cryolite_powder(kg(CRYOLITE_CODE), &el).unwrap(),
        lots::aluminium_fluoride_powder(kg(ALUMINIUM_FLUORIDE_CODE), &el).unwrap(),
        lots::carbon_anode(kg(CARBON_ANODE_CODE), &el).unwrap(),
    ];
    let mut inn: BTreeMap<String, f64> = BTreeMap::new();
    for l in &inputs {
        for (k, v) in elements_of(l, &el) {
            *inn.entry(k).or_default() += v;
        }
    }
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for l in b
        .products
        .iter()
        .map(|p| &p.1)
        .chain(b.wastes.iter().map(|w| &w.lot))
    {
        for (k, v) in elements_of(l, &el) {
            *out.entry(k).or_default() += v;
        }
    }
    for k in ["Al", "F", "Na", "C"] {
        let (x, y) = (inn[k], out[k]);
        assert!((x - y).abs() < 1e-9 * x.max(1.0), "{k}: {x} against {y}");
    }
    // Only the oxygen differs: the carbon monoxide burns under the hood, taking the air's
    // oxygen (an input of the works, not of the merchants).
    let extra_o = out["O"] - inn["O"];
    assert!(extra_o >= -1e-9 * inn["O"], "{extra_o}");
    let day = pot_day(&el).unwrap();
    let expect = day.co_mol * b.pots; // one O atom for each CO
    assert!(
        (extra_o - expect).abs() < 1e-6 * inn["O"],
        "{extra_o} against {expect}"
    );
    // Proportional: twice the metal is twice of everything.
    let b2 = run_potline(200.0, &el).unwrap();
    assert!((b2.electric_j - 2.0 * b.electric_j).abs() < 1e-9 * b2.electric_j);
    for ((c1, k1), (c2, k2)) in b.merchants.iter().zip(&b2.merchants) {
        assert_eq!(c1, c2);
        assert!((k2 - 2.0 * k1).abs() < 1e-9 * k2.max(1.0));
    }
    // Deterministic.
    let again = run_potline(100.0, &el).unwrap();
    assert_eq!(again.electric_j.to_bits(), b.electric_j.to_bits());
    // The fume is a fluorine record: the fluorine of the day is what the merchants put in less
    // nothing (the pot keeps no fluorine), the fume carrying 4 F for each NaAlF4.
    assert!(b.fume_fluorine_kg > 0.0);
    assert!(run_potline(0.0, &el).is_err());
}

#[test]
fn the_reference_numbers_are_per_pot() {
    let el = e();
    let r = pot_reference(&el).unwrap();
    let d = pot_day(&el).unwrap();
    assert_eq!(r.metal_kg.to_bits(), d.metal_kg.to_bits());
    // 1.9 kg of alumina for a kilogram of metal (2 Al2O3 -> 4 Al: 101.96 / 53.96), a little over
    // for the metal lost to the anode gas does not change it: the alumina follows the metal made.
    let ratio = r.alumina_kg / r.metal_kg;
    assert!((1.80..2.05).contains(&ratio), "{ratio}");
    // Carbon: 0.334 kg (all CO2) to 0.667 (all CO) a kilogram of metal.
    let c = r.carbon_kg / r.metal_kg;
    assert!((0.30..0.70).contains(&c), "{c}");
}
