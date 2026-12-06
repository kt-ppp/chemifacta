//! MET3b-2: the silver works' core steps: the Pattinson pot for a share of crystals, the boil of
//! the anode slime in sulphuric acid, the cupellation of the rich lead with the boiled slime.
//! Every element and the mass close; the printed limits hold.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        lead::{Amounts, LeadThermo},
        lot::{Component, Lot},
        silver::{
            self, CupelSettings, PattinsonSettings, SilverValues, lots_elements, pattinson_step,
        },
        silver_works::{
            SilverWorksValues, boil_acid_kg, boil_slime, cupel_with_slime, pot_k_for_crystal_share,
        },
    },
};

fn kg_mol(formula: &str, e: &ElementTable) -> f64 {
    chemifacta_core::metallurgy::lot::species_molar_mass_formula(formula, e).unwrap()
}

fn chem(record: &str, formula: &str, phase: &str, mol: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol,
    }
}

fn bullion(kg: f64, ag_fraction: f64, e: &ElementTable) -> Lot {
    Amounts {
        pb: kg * (1.0 - ag_fraction) / kg_mol("Pb", e),
        ag: kg * ag_fraction / kg_mol("Ag", e),
        ..Amounts::default()
    }
    .lot("material.lead_bullion", "test")
}

/// A slime of `kg`: silver 25 %, gold 0.5 %, copper 20 %, cuprous oxide 10 %, lead sulphate 10 %,
/// antimony oxide 5 %, arsenious oxide 5 % (the rest to make 100 is silver).
fn slime(kg: f64, e: &ElementTable) -> Lot {
    let part = |f: f64, formula: &str| kg * f / kg_mol(formula, e);
    Lot::new(
        "material.anode_slime",
        "test",
        vec![
            chem("substance.copper", "Cu", "s", part(0.20, "Cu")),
            chem("substance.cuprite", "Cu2O", "s", part(0.10, "Cu2O")),
            chem("element.ag", "Ag", "s", part(0.495, "Ag")),
            chem("element.au", "Au", "s", part(0.005, "Au")),
            chem("substance.anglesite", "PbSO4", "s", part(0.10, "PbSO4")),
            chem(
                "substance.antimony_trioxide",
                "Sb2O3",
                "s",
                part(0.05, "Sb2O3"),
            ),
            chem(
                "substance.arsenic_trioxide",
                "As2O3",
                "s",
                part(0.05, "As2O3"),
            ),
        ],
    )
}

fn elements_total(lots: &[&Lot], e: &ElementTable) -> BTreeMap<String, f64> {
    lots_elements(lots, e).unwrap()
}

fn assert_same(a: &BTreeMap<String, f64>, b: &BTreeMap<String, f64>) {
    let scale: f64 = a.values().sum::<f64>().max(1.0);
    for key in a.keys().chain(b.keys()) {
        let (x, y) = (
            a.get(key).copied().unwrap_or(0.0),
            b.get(key).copied().unwrap_or(0.0),
        );
        assert!((x - y).abs() < 1e-9 * scale, "{key}: {x} vs {y}");
    }
}

#[test]
fn the_pot_takes_the_wanted_share_of_crystals() {
    let e = ElementTable::builtin().unwrap();
    let t = LeadThermo::builtin().unwrap();
    let v = SilverValues::bundled().unwrap();
    let melt = bullion(10_000.0, 0.003, &e);
    let (pot_k, limited) = pot_k_for_crystal_share(&melt, 2.0 / 3.0, &v, &t, &e).unwrap();
    assert!(!limited);
    let r = pattinson_step(
        &melt,
        &PattinsonSettings {
            start_k: 650.0,
            pot_k,
        },
        &v,
        &t,
        &e,
    )
    .unwrap();
    // The lead that crystallised, before the mother liquor, is the share of the lead after the
    // skimming (the share the step is asked for).
    let lead_after_skim = (melt_lead(&melt, &e)) * (1.0 - v.pattinson.skim_fraction_per_step);
    let share = r.crystallised_mol / lead_after_skim;
    assert!((share - 2.0 / 3.0).abs() < 1e-3, "{share}");
    // A richer melt cannot crystallise two thirds without passing the printed limit: the pot is
    // cut at the limit and says so.
    let rich = bullion(10_000.0, 0.012, &e);
    let (cut_k, limited) = pot_k_for_crystal_share(&rich, 2.0 / 3.0, &v, &t, &e).unwrap();
    assert!(limited);
    let (limit_k, _) = silver::pattinson_pot_window(&v, &t, &e).unwrap();
    assert!((cut_k - limit_k).abs() < 1e-9);
}

fn melt_lead(lot: &Lot, e: &ElementTable) -> f64 {
    lot.element_mol(e).unwrap()["Pb"]
}

#[test]
fn the_boil_dissolves_the_copper_and_two_thirds_of_the_arsenic_and_closes() {
    let e = ElementTable::builtin().unwrap();
    let w = SilverWorksValues::bundled().unwrap();
    let s = slime(100.0, &e);
    let acid_kg = boil_acid_kg(100.0, &w);
    // 75 kg of acid of 66 deg. Baume per 100 kg of slime: 69.9 kg of H2SO4.
    assert!((acid_kg - 69.9).abs() < 0.01, "{acid_kg}");
    let acid_mol = acid_kg / kg_mol("H2SO4", &e);
    let water_mol = (75.0 - acid_kg + 300.0) / kg_mol("H2O", &e);
    let b = boil_slime(&s, acid_mol, water_mol, &w, &e).unwrap();
    let before = elements_total(&[&s], &e);
    let after = elements_total(&[&b.cleaned], &e);
    // Gold, silver, antimony and lead stay (the boil does not touch them).
    for el in ["Au", "Ag", "Sb", "Pb"] {
        assert!(
            (before[el] - after[el]).abs() < 1e-9 * before[el],
            "{el} left the slime"
        );
    }
    // Most of the copper dissolves; the arsenic goes by two thirds.
    assert!(after["Cu"] < 0.06 * before["Cu"] + 1e-12, "{}", after["Cu"]);
    assert!((after["As"] / before["As"] - 0.34).abs() < 1e-9);
    // Bluestone was made from the dissolved copper.
    let blue = elements_total(&[&b.bluestone], &e);
    assert!((blue["Cu"] - 0.95 * b.copper_dissolved_mol).abs() < 1e-9 * blue["Cu"]);
    // The whole balance (slime + acid + water + air = the three lots).
    let mut inputs = elements_total(&[&s], &e);
    *inputs.entry("H".into()).or_default() += 2.0 * acid_mol + 2.0 * water_mol;
    *inputs.entry("S".into()).or_default() += acid_mol;
    *inputs.entry("O".into()).or_default() += 4.0 * acid_mol + water_mol + b.air_o_mol;
    let outputs = elements_total(&[&b.cleaned, &b.bluestone, &b.liquor], &e);
    assert_same(&inputs, &outputs);
}

#[test]
fn too_little_acid_dissolves_less_copper_and_still_closes() {
    let e = ElementTable::builtin().unwrap();
    let w = SilverWorksValues::bundled().unwrap();
    let s = slime(100.0, &e);
    let b_full = boil_slime(
        &s,
        boil_acid_kg(100.0, &w) / kg_mol("H2SO4", &e),
        500.0 / kg_mol("H2O", &e),
        &w,
        &e,
    )
    .unwrap();
    let b_low = boil_slime(&s, 5.0, 500.0 / kg_mol("H2O", &e), &w, &e).unwrap();
    assert!(b_low.copper_dissolved_mol < b_full.copper_dissolved_mol);
    assert!(
        (b_low.copper_dissolved_mol - 5.0).abs() < 1e-9,
        "the acid limits the copper"
    );
    assert!(b_low.acid_left_mol.abs() < 1e-9);
}

#[test]
fn a_slime_with_other_materials_is_refused() {
    let e = ElementTable::builtin().unwrap();
    let w = SilverWorksValues::bundled().unwrap();
    let odd = Lot::new(
        "material.anode_slime",
        "test",
        vec![chem("substance.galena", "PbS", "s", 1.0)],
    );
    assert!(boil_slime(&odd, 1.0, 10.0, &w, &e).is_err());
}

#[test]
fn the_cupellation_with_slime_keeps_the_gold_and_accounts_for_every_element() {
    let e = ElementTable::builtin().unwrap();
    let v = SilverValues::bundled().unwrap();
    let w = SilverWorksValues::bundled().unwrap();
    // The slime, boiled, then cupelled with 1 t of rich lead (1.5 % silver).
    let raw = slime(10.0, &e);
    let boil = boil_slime(
        &raw,
        boil_acid_kg(10.0, &w) / kg_mol("H2SO4", &e),
        100.0 / kg_mol("H2O", &e),
        &w,
        &e,
    )
    .unwrap();
    let rich = bullion(1000.0, 0.015, &e);
    let r = cupel_with_slime(
        &rich,
        &boil.cleaned,
        &CupelSettings {
            hearth_k: 1223.15,
            oxygen_ratio: 1.5,
        },
        &v,
        &e,
    )
    .unwrap();
    let gold_in = boil.cleaned.element_mol(&e).unwrap()["Au"];
    let gold_out = r.alloy.element_mol(&e).unwrap()["Au"];
    assert!((gold_in - gold_out).abs() < 1e-12 * gold_in);
    // Silver: the rich lead's and the slime's, nearly all in the alloy.
    let ag_in = elements_total(&[&rich, &boil.cleaned], &e)["Ag"];
    let ag_alloy = r.alloy.element_mol(&e).unwrap()["Ag"];
    assert!(ag_alloy / ag_in > 0.99);
    assert!((r.silver_recovery - ag_alloy / ag_in).abs() < 1e-9);
    // The arsenic went up as fume, the copper to the dross.
    assert!(r.fume.element_mol(&e).unwrap()["As"] > 0.0);
    assert!(r.dross.element_mol(&e).unwrap()["Cu"] > 0.0);
    // Every element: charge + air = the five lots.
    let mut inputs = elements_total(&[&rich, &boil.cleaned], &e);
    *inputs.entry("O".into()).or_default() += r.air_o_mol;
    let outputs = elements_total(&[&r.alloy, &r.litharge, &r.hearth, &r.dross, &r.fume], &e);
    assert_same(&inputs, &outputs);
}

#[test]
fn the_cupellation_without_slime_is_the_bench_cupellation() {
    let e = ElementTable::builtin().unwrap();
    let v = SilverValues::bundled().unwrap();
    let empty = Lot::new("material.anode_slime", "test", vec![]);
    let rich = bullion(500.0, 0.02, &e);
    let s = CupelSettings {
        hearth_k: 1223.15,
        oxygen_ratio: 1.5,
    };
    let r = cupel_with_slime(&rich, &empty, &s, &v, &e).unwrap();
    let bench = silver::cupel(&rich, &s, &v, &e).unwrap();
    assert_eq!(
        r.alloy.components.len(),
        bench.alloy_lot("").components.len()
    );
    assert!((r.lead_oxidised_mol - bench.lead_oxidised_mol).abs() < 1e-12);
    assert!(r.dross.components.is_empty() && r.fume.components.is_empty());
}
