//! GEO1d: the feldspars, the mica and the mullite (USGS B2131 rows), and the porcelain body.
use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        lot::species_molar_mass,
        thermo::{Species, Thermochemistry},
    },
};

fn h298(t: &Thermochemistry, s: Species) -> f64 {
    t.at(s, 298.15).unwrap().enthalpy_j_per_mol
}

#[test]
fn the_new_minerals_carry_the_printed_usgs_rows() {
    let t = Thermochemistry::builtin().unwrap();
    // 298.15 K formation enthalpies, kJ/mol (B2131 printed pp.366, 373, 386, 307).
    for (s, kj) in [
        (Species::Microcline, -3974.6),
        (Species::Albite, -3935.0),
        (Species::Muscovite, -5974.8),
        (Species::Mullite, -6819.2),
    ] {
        assert!((h298(&t, s) / 1000.0 - kj).abs() < 1e-6, "{s:?}");
    }
    // The printed table ranges.
    assert_eq!(t.range(Species::Microcline), (298.15, 1400.0));
    assert_eq!(t.range(Species::Albite), (298.15, 1400.0));
    assert_eq!(t.range(Species::Muscovite), (298.15, 1000.0));
    assert_eq!(t.range(Species::Mullite), (298.15, 1800.0));
    // Heat capacity and entropy at the first rows.
    let p = t.at(Species::Microcline, 298.15).unwrap();
    assert!((p.heat_capacity_j_per_mol_k - 202.13).abs() < 1e-9);
    assert!((p.entropy_j_per_mol_k - 214.2).abs() < 1e-9);
    // Beyond the table nothing is evaluated.
    assert!(t.at(Species::Muscovite, 1100.0).is_err());
    assert!(t.at(Species::Microcline, 1500.0).is_err());
}

#[test]
fn the_formula_masses_match_the_printed_formula_weights() {
    let e = ElementTable::builtin().unwrap();
    for (s, g) in [
        (Species::Microcline, 278.332),
        (Species::Albite, 262.223),
        (Species::Muscovite, 398.308),
        (Species::Mullite, 426.052),
    ] {
        let m = species_molar_mass(s, &e).unwrap() * 1000.0;
        assert!((m - g).abs() < 0.01, "{s:?}: {m}");
    }
}

/// Kaolinite -> metakaolin oxides (corundum, quartz silica, steam) and -> mullite: the heats of
/// the two steps from the printed formation enthalpies (a comparison, not a calibration: the
/// literature gives the dehydroxylation endotherm near 150 kJ/mol).
#[test]
fn the_kaolinite_firing_heats_come_from_the_formation_enthalpies() {
    let t = Thermochemistry::builtin().unwrap();
    let h = |s| h298(&t, s) / 1000.0;
    let steam = h(Species::Steam);
    let dehydroxylation = h(Species::Corundum) + 2.0 * h(Species::Quartz) + 2.0 * steam
        - h(Species::Kaolinite);
    assert!((dehydroxylation - 138.3).abs() < 0.5, "{dehydroxylation}");
    // 3 kaolinite -> mullite + 4 silica + 6 steam.
    let mullitization =
        h(Species::Mullite) + 4.0 * h(Species::Quartz) + 6.0 * steam - 3.0 * h(Species::Kaolinite);
    assert!((mullitization - 444.2).abs() < 1.0, "{mullitization}");
}
