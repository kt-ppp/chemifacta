//! MET4: the Parkes kettle, the retort of the crust, the dezincing and the cupellation of the
//! retort bullion: every element closes, the printed table and balance hold, and the model
//! refuses beyond them.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        Error,
        lead::{Amounts, LeadThermo},
        lot::{Component, Lot, species_molar_mass_formula},
        parkes::{self, ParkesAmounts, ParkesValues},
        silver::{
            CupelSettings, ReduceSettings, SilverValues, balance_residual, cupel, lots_elements,
            reduce_litharge,
        },
        thermo::Species,
        zinc::ZincThermo,
    },
};

fn els() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn m(formula: &str) -> f64 {
    species_molar_mass_formula(formula, &els()).unwrap()
}

/// Bullion of `kg` with `silver` mass fraction.
fn bullion(kg: f64, silver: f64) -> Lot {
    ParkesAmounts {
        pb: kg * (1.0 - silver) / m("Pb"),
        ag: kg * silver / m("Ag"),
        ..ParkesAmounts::default()
    }
    .lot("material.lead_bullion", "test")
}

fn zinc(kg: f64) -> Lot {
    ParkesAmounts {
        zn: kg / m("Zn"),
        ..ParkesAmounts::default()
    }
    .lot("material.spelter", "test")
}

fn assert_closed(before: &[&Lot], after: &[&Lot], from_room: &BTreeMap<String, f64>) {
    let e = els();
    let charge = lots_elements(before, &e).unwrap();
    let products = lots_elements(after, &e).unwrap();
    let scale: f64 = charge.values().sum::<f64>().max(1.0);
    for (el, d) in balance_residual(&charge, &products, from_room) {
        assert!(d.abs() < 1e-9 * scale, "{el} off by {d}");
    }
}

#[test]
fn the_table_gives_the_printed_zinc_and_refuses_outside() {
    let v = ParkesValues::bundled().unwrap();
    for (ag, zn) in [
        (0.000963, 0.0134),
        (0.003825, 0.0184),
        (0.005080, 0.0196),
        (0.008400, 0.0245),
    ] {
        assert!((v.zinc_needed(ag).unwrap() - zn).abs() < 1e-12);
    }
    let mid = v.zinc_needed(0.002394).unwrap();
    assert!((mid - 0.0159).abs() < 1e-4);
    assert!(matches!(v.zinc_needed(0.0005), Err(Error::Range(_))));
    assert!(matches!(v.zinc_needed(0.015), Err(Error::Range(_))));
}

#[test]
fn enough_zinc_leaves_the_printed_residual_silver_and_closes() {
    let (v, e) = (ParkesValues::bundled().unwrap(), els());
    let (charge, z) = (bullion(1000.0, 0.003), zinc(18.0));
    let r = parkes::desilver(&charge, &z, &v, &e).unwrap();
    let (crust, lead) = (r.crust_lot("t"), r.lead_lot("t"));
    assert_closed(&[&charge, &z], &[&crust, &lead], &r.atmosphere_exchange_mol);
    let lead_kg = lead.mass_kg(&e).unwrap();
    let g_per_t = r.lead.ag * m("Ag") / lead_kg * 1e6;
    assert!((4.0..7.0).contains(&g_per_t), "{g_per_t} g/t left");
    assert!(r.silver_to_crust > 0.99);
    // The lead keeps 0.7 % zinc; the rest is in the crust.
    let kept = r.lead.zn * m("Zn") / (charge.mass_kg(&e).unwrap() * 0.997);
    assert!((kept - 0.007).abs() < 1e-9, "{kept}");
    assert!((r.crust.pb * m("Pb") / (r.crust.zn * m("Zn")) - 2.8).abs() < 1e-9);
}

#[test]
fn too_little_zinc_takes_part_of_the_silver_or_none() {
    let (v, e) = (ParkesValues::bundled().unwrap(), els());
    let charge = bullion(1000.0, 0.003);
    let none = parkes::desilver(&charge, &zinc(6.0), &v, &e).unwrap();
    assert_eq!(none.silver_to_crust, 0.0);
    assert!(none.crust_lot("t").components.is_empty());
    let half = parkes::desilver(&charge, &zinc(12.0), &v, &e).unwrap();
    assert!((0.2..0.8).contains(&half.silver_to_crust));
    assert!(parkes::desilver(&charge, &zinc(60.0), &v, &e).is_err());
    assert!(parkes::desilver(&bullion(1000.0, 0.02), &zinc(18.0), &v, &e).is_err());
    assert!(parkes::desilver(&charge, &charge, &v, &e).is_err());
}

#[test]
fn the_crust_gives_back_its_zinc_in_the_printed_shares() {
    let (v, e) = (ParkesValues::bundled().unwrap(), els());
    let t = ZincThermo::builtin().unwrap();
    let r = parkes::desilver(&bullion(1000.0, 0.003), &zinc(18.0), &v, &e).unwrap();
    let crust = r.crust_lot("t");
    let d = parkes::retort_crust(&crust, &v, &t, &e).unwrap();
    assert_closed(
        &[&crust],
        &[
            &d.zinc_lot("t"),
            &d.blue_powder_lot("t"),
            &d.bullion_lot("t"),
            &d.dross_lot("t"),
        ],
        &d.atmosphere_exchange_mol,
    );
    assert!((d.zinc.zn / r.crust.zn - 0.79).abs() < 1e-12);
    assert!((d.blue_powder.zn / r.crust.zn - 0.10).abs() < 1e-12);
    let g_per_t = d.zinc.ag * m("Ag") / (d.zinc.zn * m("Zn")) * 1e6;
    assert!((g_per_t - 150.0).abs() < 1e-6);
    assert!(d.heat_j > 0.0);
}

#[test]
fn the_retort_bullion_cupels_with_its_zinc_burning_first() {
    let (v, e) = (ParkesValues::bundled().unwrap(), els());
    let t = ZincThermo::builtin().unwrap();
    let sv = SilverValues::bundled().unwrap();
    let r = parkes::desilver(&bullion(1000.0, 0.003), &zinc(18.0), &v, &e).unwrap();
    let d = parkes::retort_crust(&r.crust_lot("t"), &v, &t, &e).unwrap();
    let rich = d.bullion_lot("t");
    let c = cupel(
        &rich,
        &CupelSettings {
            hearth_k: 1223.15,
            oxygen_ratio: 1.05,
        },
        &sv,
        &e,
    )
    .unwrap();
    let (alloy, litharge, hearth) = (
        c.alloy_lot("t"),
        c.litharge_lot("t"),
        c.hearth_lot("t"),
    );
    assert_closed(
        &[&rich],
        &[&alloy, &litharge, &hearth],
        &c.atmosphere_exchange_mol,
    );
    assert!(c.fineness > 0.999 && c.silver_recovery > 0.98);
    assert!((c.litharge.zno + c.hearth.zno - d.bullion.zn).abs() < 1e-12);
    // With almost no air the zinc cannot burn off.
    assert!(
        cupel(
            &rich,
            &CupelSettings {
                hearth_k: 1223.15,
                oxygen_ratio: 1e-6,
            },
            &sv,
            &e,
        )
        .is_err()
    );
    // The litharge goes back to lead; its zinc oxide stays behind.
    let fuel = Lot::new(
        "material.charcoal",
        "t",
        vec![Component::Phase {
            species: Species::Carbon,
            mol: 100.0,
        }],
    );
    let back = reduce_litharge(
        &litharge,
        &fuel,
        &ReduceSettings { furnace_k: 900.0 },
        &sv,
        &LeadThermo::builtin().unwrap(),
        &e,
    )
    .unwrap();
    assert_closed(
        &[&litharge, &fuel],
        &[&back.metal_lot("t"), &back.residue_lot("t")],
        &back.atmosphere_exchange_mol,
    );
    let residue = Amounts {
        zno: c.litharge.zno,
        ..Amounts::default()
    };
    assert!(
        back.residue
            .iter()
            .any(|x| residue.lot("", "").components.contains(x))
    );
}

#[test]
fn dezincing_leaves_lead_without_zinc() {
    let (v, e) = (ParkesValues::bundled().unwrap(), els());
    let r = parkes::desilver(&bullion(1000.0, 0.003), &zinc(18.0), &v, &e).unwrap();
    let lead = r.lead_lot("t");
    let d = parkes::dezinc(&lead, &v, &e).unwrap();
    assert_closed(
        &[&lead],
        &[&d.lead_lot("t"), &d.skimmings_lot("t")],
        &d.atmosphere_exchange_mol,
    );
    assert_eq!(d.lead.zn, 0.0);
    // "About 5 % of skimmings" of the lead (Hofman p.553).
    let share = d.skimmings_lot("t").mass_kg(&e).unwrap() / lead.mass_kg(&e).unwrap();
    assert!((0.04..0.07).contains(&share), "{share}");
    assert!(parkes::dezinc(&d.lead_lot("t"), &v, &e).is_err());
}
