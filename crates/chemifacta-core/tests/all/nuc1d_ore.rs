//! NUC1d: ore nuclides at secular equilibrium and lots that decay with their
//! chemical components (elements follow the nuclides; mass numbers, nuclei and
//! charge are kept).

use chemifacta_core::element::ElementTable;
use chemifacta_core::metallurgy::lot::{Component, Lot, species_molar_mass_formula};
use chemifacta_core::nuclear::ore::{
    OreSeries, SERIES_ELEMENTS, equilibrium_inventory, equilibrium_ratios,
};
use chemifacta_core::nuclear::{AVOGADRO, DecayPropagator, NuclideInventory, NuclideTable};

const DAY: f64 = 86_400.0;

fn rel(a: f64, b: f64) -> f64 {
    ((a - b) / b).abs()
}

fn chemical(formula: &str, mol: f64) -> Component {
    Component::Chemical {
        record: format!("test.{formula}"),
        formula: formula.into(),
        phase: "s".into(),
        mol,
    }
}

/// 1 t of uraninite ore at 1 % UO2 with quartz gangue, as a lot.
fn uranium_ore(elements: &ElementTable) -> Lot {
    let m_uo2 = species_molar_mass_formula("UO2", elements).unwrap();
    let m_sio2 = species_molar_mass_formula("SiO2", elements).unwrap();
    Lot::new(
        "material.test_uraninite_ore",
        "test",
        vec![
            chemical("UO2", 10.0 / m_uo2),
            chemical("SiO2", 990.0 / m_sio2),
        ],
    )
}

#[test]
fn the_products_stand_in_secular_equilibrium_with_the_parent() {
    let t = NuclideTable::builtin().unwrap();
    let ratios = equilibrium_ratios(&t, "U-238").unwrap();
    // Equal activities along the unbranched part of the chain.
    let lambda = |id: &str| t.get(id).unwrap().decay_constant().unwrap();
    for id in ["Th-234", "U-234", "Th-230", "Ra-226", "Rn-222", "Pb-210"] {
        let a = ratios[id] * lambda(id) / lambda("U-238");
        assert!(rel(a, 1.0) < 1e-12, "{id}");
    }
    // Branches share the activity (Po-218 99.98 %, Bi-214 99.979 %).
    let po218 = ratios["Po-218"] * lambda("Po-218") / lambda("U-238");
    assert!((po218 - 1.0).abs() < 1e-3, "{po218}");
    // No stable end product, no helium: an ore has no age.
    for stable in ["Pb-206", "He-4"] {
        assert!(!ratios.contains_key(stable));
    }
    // Radium per tonne of uranium: 0.340 g (NUC1.md).
    let inv = equilibrium_inventory(&t, OreSeries::Uranium, 1.0e6 / 238.0289).unwrap();
    let ra_g = inv.amount("Ra-226") * t.get("Ra-226").unwrap().molar_mass_g();
    assert!(rel(ra_g, 0.340) < 0.01, "{ra_g}");
    // The uranium is the natural composition.
    let u238 = inv.amount("U-238");
    let u235 = inv.amount("U-235");
    assert!(rel(u235 / (u238 + u235), 0.007204) < 5e-3);
    assert!(rel(inv.element_mol(&t, "U"), 1.0e6 / 238.0289) < 1e-12);
    inv.validate(&t).unwrap();
}

#[test]
fn thorium_ore_holds_the_thorium_series_only() {
    let t = NuclideTable::builtin().unwrap();
    let inv = equilibrium_inventory(&t, OreSeries::Thorium, 10.0).unwrap();
    for id in ["Ra-228", "Ac-228", "Th-228", "Ra-224", "Rn-220", "Pb-212"] {
        assert!(inv.amount(id) > 0.0, "{id}");
    }
    assert_eq!(inv.amount("Ra-226"), 0.0);
    assert_eq!(inv.amount("Pb-208"), 0.0);
    assert!(rel(inv.element_mol(&t, "Th"), 10.0) < 1e-12);
    // Ra-228 and Ra-224 stand at the activity of Th-232.
    let a = |id: &str| inv.activity_bq(&t, id).unwrap();
    assert!(rel(a("Ra-228"), a("Th-232")) < 1e-9);
    assert!(rel(a("Ra-224"), a("Th-232")) < 1e-9);
    // Bi-212 branches 64 % beta, 36 % alpha: Tl-208 holds 36 % of the activity.
    assert!(rel(a("Tl-208") / a("Th-232"), 0.3594) < 1e-3);
}

#[test]
fn an_ore_lot_carries_the_elements_of_its_nuclides() {
    let t = NuclideTable::builtin().unwrap();
    let el = ElementTable::builtin().unwrap();
    let lot = uranium_ore(&el)
        .with_series_nuclides(&t, OreSeries::Uranium, &el)
        .unwrap();
    let inv = lot.nuclides.as_ref().unwrap();
    let mol = lot.element_mol(&el).unwrap();
    for symbol in SERIES_ELEMENTS {
        let from_nuclides = inv.element_mol(&t, symbol);
        let from_lot = mol.get(symbol).copied().unwrap_or(0.0);
        assert!(
            from_nuclides == 0.0 && from_lot == 0.0 || rel(from_lot, from_nuclides) < 1e-12,
            "{symbol}: {from_lot} vs {from_nuclides}"
        );
    }
    assert!(mol["Ra"] > 0.0 && mol["Rn"] > 0.0);
    // A lot with no nuclides is saved without the field.
    let plain = uranium_ore(&el);
    assert!(!serde_json::to_string(&plain).unwrap().contains("nuclides"));
    assert!(serde_json::to_string(&lot).unwrap().contains("nuclides"));
    // It goes through save and load unchanged.
    let back: Lot = serde_json::from_str(&serde_json::to_string(&lot).unwrap()).unwrap();
    assert_eq!(back, lot);
}

#[test]
fn a_lot_decays_with_its_components_and_keeps_the_conserved_numbers() {
    let t = NuclideTable::builtin().unwrap();
    let el = ElementTable::builtin().unwrap();
    // Radium chloride freshly separated: its radon and products grow, the
    // radium shrinks, and the elements move from the chemical to free atoms.
    let ra_mol = 0.5;
    let mut inv = NuclideInventory::new();
    inv.add(&t, "Ra-226", ra_mol).unwrap();
    let mut lot = Lot::new(
        "material.test_radium",
        "test",
        vec![chemical("RaCl2", ra_mol)],
    );
    lot.nuclides = Some(Box::new(inv));
    let a0 = lot.nuclides.as_ref().unwrap().mass_number_sum(&t);
    let n0 = lot.nuclides.as_ref().unwrap().nuclei_excluding_helium(&t);
    let c0 = lot.nuclides.as_ref().unwrap().charge_account(&t);
    let before = lot.element_mol(&el).unwrap();
    let p = DecayPropagator::new(&t, 30.0 * DAY).unwrap();
    let change = lot.decay(&t, &p, &el).unwrap();
    let after = lot.element_mol(&el).unwrap();
    // Every element's change in the components equals the reported change.
    for symbol in before.keys().chain(after.keys()) {
        let d =
            after.get(symbol).copied().unwrap_or(0.0) - before.get(symbol).copied().unwrap_or(0.0);
        let c = change.get(symbol.as_str()).copied().unwrap_or(0.0);
        if SERIES_ELEMENTS.contains(&symbol.as_str()) {
            assert!((d - c).abs() <= 1e-12 * ra_mol, "{symbol}: {d} vs {c}");
        } else {
            // Chlorine stays (as free atoms once its radium is gone).
            assert!(d.abs() <= 1e-12 * ra_mol, "{symbol}: {d}");
        }
    }
    assert!(change["Ra"] < 0.0 && change["Rn"] > 0.0 && change["He"] > 0.0);
    let inv = lot.nuclides.as_ref().unwrap();
    assert!(rel(inv.mass_number_sum(&t), a0) < 1e-12);
    assert!(rel(inv.nuclei_excluding_helium(&t), n0) < 1e-12);
    assert!(rel(inv.charge_account(&t), c0) < 1e-12);
    // Radon grows toward equilibrium with the radium (3.82 d half-life).
    let ratio = inv.activity_bq(&t, "Rn-222").unwrap() / inv.activity_bq(&t, "Ra-226").unwrap();
    assert!((0.99..1.0).contains(&ratio), "{ratio}");
    // Mass number of the whole lot's atoms: components and nuclides agree.
    let atoms: f64 = SERIES_ELEMENTS
        .iter()
        .map(|s| after.get(*s).copied().unwrap_or(0.0))
        .sum();
    assert!(rel(atoms, inv.nuclei_excluding_helium(&t) + inv.amount("He-4")) < 1e-9);
    let _ = AVOGADRO;
}

#[test]
fn a_day_at_a_time_equals_the_whole_period_and_scaling_splitting_merging_keep_nuclides() {
    let t = NuclideTable::builtin().unwrap();
    let el = ElementTable::builtin().unwrap();
    let mut a = uranium_ore(&el)
        .with_series_nuclides(&t, OreSeries::Thorium, &el)
        .err();
    assert!(a.take().is_some(), "an ore lot without thorium is refused");
    let lot = uranium_ore(&el)
        .with_series_nuclides(&t, OreSeries::Uranium, &el)
        .unwrap();
    let day = DecayPropagator::new(&t, DAY).unwrap();
    let month = DecayPropagator::new(&t, 30.0 * DAY).unwrap();
    let mut daily = lot.clone();
    for _ in 0..30 {
        daily.decay(&t, &day, &el).unwrap();
    }
    let mut once = lot.clone();
    once.decay(&t, &month, &el).unwrap();
    let (d, o) = (
        daily.nuclides.as_ref().unwrap(),
        once.nuclides.as_ref().unwrap(),
    );
    for (id, v) in o.iter() {
        assert!(rel(d.amount(id), v) < 1e-9 || v < 1e-30, "{id}");
    }
    // Split and merge give the whole back.
    let (x, y) = lot.split(0.3).unwrap();
    let merged = x.merged(&y).unwrap();
    let inv = lot.nuclides.as_ref().unwrap();
    let m = merged.nuclides.as_ref().unwrap();
    for (id, v) in inv.iter() {
        assert!(rel(m.amount(id), v) < 1e-12, "{id}");
    }
    assert!(
        rel(
            x.nuclides.as_ref().unwrap().amount("Ra-226"),
            0.3 * inv.amount("Ra-226")
        ) < 1e-12
    );
    // An old-style lot decays to itself.
    let mut plain = uranium_ore(&el);
    let change = plain.decay(&t, &day, &el).unwrap();
    assert!(change.is_empty());
    assert_eq!(plain, uranium_ore(&el));
}
