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
    let dehydroxylation =
        h(Species::Corundum) + 2.0 * h(Species::Quartz) + 2.0 * steam - h(Species::Kaolinite);
    assert!((dehydroxylation - 138.3).abs() < 0.5, "{dehydroxylation}");
    // 3 kaolinite -> mullite + 4 silica + 6 steam.
    let mullitization =
        h(Species::Mullite) + 4.0 * h(Species::Quartz) + 6.0 * steam - 3.0 * h(Species::Kaolinite);
    assert!((mullitization - 444.2).abs() < 1.0, "{mullitization}");
}

// ---- the porcelain body ---------------------------------------------------------------------

use chemifacta_core::metallurgy::lot::Component;
use chemifacta_core::{
    metallurgy::{Error as CoreError, lot::Lot},
    porcelain::{
        self, AbsorptionClass, Condition, FireSettings, Gloss, MATERIAL_BODY, MATERIAL_GLAZE, Ring,
        fire, glaze,
    },
};

fn lot(material: &str, parts: &[(Species, f64)], water_kg: f64, e: &ElementTable) -> Lot {
    let mut c: Vec<Component> = parts
        .iter()
        .map(|(s, kg)| Component::Phase {
            species: *s,
            mol: kg / species_molar_mass(*s, e).unwrap(),
        })
        .collect();
    if water_kg > 0.0 {
        c.push(Component::Chemical {
            record: "species.legacy_001".into(),
            formula: "H2O".into(),
            phase: "l".into(),
            mol: water_kg / 0.018_015_28,
        });
    }
    Lot::new(material, "test", c)
}

/// A hard-paste porcelain body: kaolin 50, quartz 25, potash feldspar 25 (mass).
fn porcelain_body(e: &ElementTable) -> Lot {
    lot(
        MATERIAL_BODY,
        &[
            (Species::Kaolinite, 5.0),
            (Species::Quartz, 2.5),
            (Species::Microcline, 2.5),
        ],
        1.0,
        e,
    )
}

/// A leaner body for earthenware-like ware: little feldspar.
fn lean_body(e: &ElementTable) -> Lot {
    lot(
        MATERIAL_BODY,
        &[
            (Species::Kaolinite, 6.0),
            (Species::Quartz, 3.2),
            (Species::Microcline, 0.8),
        ],
        1.0,
        e,
    )
}

fn at(k: f64, h: f64) -> FireSettings {
    FireSettings {
        temperature_k: k,
        hold_s: h * 3600.0,
    }
}

fn absorption(body: &Lot, k: f64, h: f64, e: &ElementTable) -> f64 {
    fire(body, &at(k, h), e)
        .unwrap()
        .state
        .absorption_percent()
        .unwrap()
}

#[test]
fn a_firing_keeps_the_elements_and_the_mass_and_gives_back_only_steam_and_carbon_dioxide() {
    let e = ElementTable::builtin().unwrap();
    let mut glaze_body = porcelain_body(&e);
    glaze_body.components.push(Component::Phase {
        species: Species::Calcite,
        mol: 5.0,
    });
    for body in [porcelain_body(&e), lean_body(&e), glaze_body] {
        let before = body.mass_kg(&e).unwrap();
        for (k, h) in [
            (373.2, 1.0),
            (900.0, 0.0),
            (1273.15, 3.0),
            (1500.0, 3.0),
            (1700.0, 20.0),
        ] {
            let r = fire(&body, &at(k, h), &e).unwrap();
            let gas: f64 = r
                .released_mol
                .iter()
                .map(|(f, mol)| mol * species_molar_mass_formula_kg(f, &e))
                .sum();
            let after = r.lot.mass_kg(&e).unwrap();
            assert!((before - after - gas).abs() < 1e-9 * before, "{k} K {h} h");
            assert!(r.released_mol.keys().all(|f| f == "H2O" || f == "CO2"));
        }
    }
}

fn species_molar_mass_formula_kg(f: &str, e: &ElementTable) -> f64 {
    chemifacta_core::metallurgy::lot::species_molar_mass_formula(f, e).unwrap()
}

#[test]
fn below_the_clays_dehydroxylation_the_body_is_dry_clay_not_ceramic() {
    let e = ElementTable::builtin().unwrap();
    let r = fire(&porcelain_body(&e), &at(700.0, 5.0), &e).unwrap();
    assert_eq!(r.state.condition, Condition::Raw);
    assert!(r.lot.phase_mol(Species::Kaolinite) > 0.0);
    assert_eq!(r.lot.phase_mol(Species::Mullite), 0.0);
    // Only the free water has left.
    assert!((r.released_mol["H2O"] - 1.0 / 0.018_015_28).abs() < 1e-9);
    assert!(r.state.absorption_percent().unwrap() > 10.0);
}

#[test]
fn a_hot_fired_clay_makes_mullite_by_its_stoichiometry() {
    let e = ElementTable::builtin().unwrap();
    let body = lot(MATERIAL_BODY, &[(Species::Kaolinite, 10.0)], 0.0, &e);
    let k = body.phase_mol(Species::Kaolinite);
    let r = fire(&body, &at(1600.0, 10.0), &e).unwrap();
    let share = r.state.mullite_share;
    assert!(share > 0.8 && share <= 1.0);
    // 3 kaolinite -> mullite + 4 SiO2 + 6 H2O at full conversion.
    assert!((r.lot.phase_mol(Species::Mullite) - share * k / 3.0).abs() < 1e-9);
    assert!((r.released_mol["H2O"] - 2.0 * k).abs() < 1e-9 * k);
    // A body without flux makes no glass, so no pores close.
    assert_eq!(r.state.melt_share, 0.0);
    assert!(r.state.absorption_percent().unwrap() > 10.0);
}

/// NIST T310 (vitreous china 11.8 % apparent porosity at cone 9, 0.35 % at cone 11; semiporcelain
/// 17.9 % at cone 9) shows the body closing over a few cones and a lean body staying open.
/// The model's settings are provisional and not fitted; only the order is compared.
#[test]
fn the_body_closes_with_heat_and_time_and_a_leaner_body_stays_open() {
    let e = ElementTable::builtin().unwrap();
    let body = porcelain_body(&e);
    let lean = lean_body(&e);
    let a: Vec<f64> = [1273.15, 1373.15, 1473.15, 1573.15, 1623.15]
        .iter()
        .map(|&k| absorption(&body, k, 3.0, &e))
        .collect();
    assert!(a.windows(2).all(|w| w[1] < w[0]), "{a:?}");
    assert!(a[0] > 10.0, "{a:?}");
    assert!(a[4] < 0.5, "{a:?}");
    // Longer holds close it further.
    assert!(absorption(&body, 1473.15, 12.0, &e) < absorption(&body, 1473.15, 1.0, &e));
    // Same firing, less feldspar: more open.
    for k in [1473.15, 1573.15, 1623.15] {
        assert!(absorption(&lean, k, 3.0, &e) > absorption(&body, k, 3.0, &e));
    }
    let porcelain = fire(&body, &at(1623.15, 3.0), &e).unwrap();
    assert_eq!(porcelain.state.condition, Condition::Mature);
    assert_eq!(
        porcelain.state.absorption_class().unwrap(),
        AbsorptionClass::Impervious
    );
    let lean_fired = fire(&lean, &at(1473.15, 3.0), &e).unwrap();
    assert_eq!(lean_fired.state.condition, Condition::Underfired);
    assert!(matches!(
        lean_fired.state.absorption_class().unwrap(),
        AbsorptionClass::Nonvitreous | AbsorptionClass::Semivitreous
    ));
    // The look: the porcelain rings and is translucent, the lean ware is dull.
    let look = porcelain::appearance(&porcelain.state).unwrap();
    assert_eq!(look.ring, Ring::Clear);
    assert!(look.translucent);
    assert_eq!(look.gloss, Gloss::Bare);
    assert_eq!(
        porcelain::appearance(&lean_fired.state).unwrap().ring,
        Ring::Dull
    );
}

#[test]
fn too_much_flux_bloats_and_then_slumps_the_body() {
    let e = ElementTable::builtin().unwrap();
    let fluxy = lot(
        MATERIAL_BODY,
        &[
            (Species::Kaolinite, 3.0),
            (Species::Quartz, 1.5),
            (Species::Microcline, 3.0),
            (Species::Albite, 2.5),
        ],
        0.0,
        &e,
    );
    let r = fire(&fluxy, &at(1700.0, 20.0), &e).unwrap();
    assert_eq!(r.state.condition, Condition::Slumped, "{:?}", r.state);
    let mid = fire(&fluxy, &at(1573.15, 3.0), &e).unwrap();
    assert!(matches!(
        mid.state.condition,
        Condition::Mature | Condition::Bloated
    ));
    assert!(r.state.sealed_porosity > mid.state.sealed_porosity);
}

#[test]
fn the_kiln_refuses_what_the_model_does_not_cover() {
    let e = ElementTable::builtin().unwrap();
    let body = porcelain_body(&e);
    for bad in [
        at(298.15, 1.0),
        at(1800.1, 1.0),
        at(1500.0, 73.0),
        at(f64::NAN, 1.0),
    ] {
        assert!(fire(&body, &bad, &e).is_err());
    }
    // A fired piece is not a body; iron, soda ash and an empty body are refused.
    let fired = fire(&body, &at(1500.0, 3.0), &e).unwrap();
    assert!(matches!(
        fire(&fired.lot, &at(1500.0, 3.0), &e),
        Err(CoreError::Input(_))
    ));
    let iron = lot(MATERIAL_BODY, &[(Species::Hematite, 1.0)], 0.0, &e);
    assert!(fire(&iron, &at(1500.0, 3.0), &e).is_err());
    assert!(fire(&Lot::new(MATERIAL_BODY, "x", vec![]), &at(1500.0, 3.0), &e).is_err());
}

#[test]
fn a_feldspar_glaze_seals_the_biscuit_when_it_melts_and_lime_lowers_its_range() {
    let e = ElementTable::builtin().unwrap();
    let biscuit = fire(&porcelain_body(&e), &at(1273.15, 3.0), &e).unwrap();
    assert_eq!(biscuit.state.condition, Condition::Underfired);
    let total = biscuit.lot.mass_kg(&e).unwrap();
    let make = |lime: f64| {
        lot(
            MATERIAL_GLAZE,
            &[
                (Species::Microcline, 0.55 * 0.09 * total),
                (Species::Quartz, 0.25 * 0.09 * total),
                (Species::Calcite, lime * 0.09 * total),
                (Species::Kaolinite, 0.05 * 0.09 * total),
            ],
            0.0,
            &e,
        )
    };
    // The same glaze at three temperatures: the film closes with the melt.
    let glaze_lot = make(0.15);
    let seals: Vec<f64> = [1373.15, 1473.15, 1623.15]
        .iter()
        .map(|&k| {
            glaze(&biscuit, &glaze_lot, &at(k, 3.0), &e)
                .unwrap()
                .state
                .glaze
                .unwrap()
                .seal
        })
        .collect();
    assert!(seals[0] <= seals[1] && seals[1] < seals[2], "{seals:?}");
    assert_eq!(seals[0], 0.0);
    let hot = glaze(&biscuit, &glaze_lot, &at(1623.15, 3.0), &e).unwrap();
    assert!(hot.state.glaze.unwrap().seal > 0.9);
    assert!(
        hot.state.absorption_percent().unwrap() < 0.1 * biscuit.state.absorption_percent().unwrap()
    );
    assert_eq!(
        porcelain::appearance(&hot.state).unwrap().gloss,
        Gloss::Glossy
    );
    // The glaze carries its lime and silica into the piece, and the elements balance.
    let before = biscuit.lot.mass_kg(&e).unwrap() + glaze_lot.mass_kg(&e).unwrap();
    let gas: f64 = hot
        .released_mol
        .iter()
        .map(|(f, mol)| mol * species_molar_mass_formula_kg(f, &e))
        .sum();
    let gas_biscuit: f64 = biscuit
        .released_mol
        .iter()
        .map(|(f, mol)| mol * species_molar_mass_formula_kg(f, &e))
        .sum();
    // (the biscuit's own gas is counted once in the piece's history).
    assert!((hot.lot.mass_kg(&e).unwrap() - (before - (gas - gas_biscuit))).abs() < 1e-9 * before);
    // Lime is the flux of this glaze: with it the film is made at a lower temperature than
    // without it.
    let with = glaze(&biscuit, &make(0.2), &at(1473.15, 3.0), &e)
        .unwrap()
        .state
        .glaze
        .unwrap();
    let without = glaze(&biscuit, &make(0.0), &at(1473.15, 3.0), &e)
        .unwrap()
        .state
        .glaze
        .unwrap();
    assert!(with.melt_share > without.melt_share);
}

#[test]
fn a_glaze_is_applied_to_a_fired_piece_in_a_film_of_sensible_weight() {
    let e = ElementTable::builtin().unwrap();
    let raw = fire(&porcelain_body(&e), &at(700.0, 1.0), &e).unwrap();
    let biscuit = fire(&porcelain_body(&e), &at(1273.15, 3.0), &e).unwrap();
    let total = biscuit.lot.mass_kg(&e).unwrap();
    let make = |share: f64| {
        lot(
            MATERIAL_GLAZE,
            &[
                (Species::Microcline, share * total),
                (Species::Quartz, 0.2 * share * total),
            ],
            0.0,
            &e,
        )
    };
    let ok = make(0.05);
    // A raw piece cannot be glazed; a body lot is not a glaze; too much runs off; a film that is
    // too thin never closes.
    assert!(glaze(&raw, &ok, &at(1573.15, 3.0), &e).is_err());
    let not_a_glaze = lot(
        MATERIAL_BODY,
        &[(Species::Microcline, 0.05 * total)],
        0.0,
        &e,
    );
    assert!(glaze(&biscuit, &not_a_glaze, &at(1573.15, 3.0), &e).is_err());
    assert!(matches!(
        glaze(&biscuit, &make(0.2), &at(1573.15, 3.0), &e),
        Err(CoreError::Range(_))
    ));
    let thin = glaze(&biscuit, &make(0.002), &at(1623.15, 3.0), &e).unwrap();
    assert!(thin.state.glaze.unwrap().seal < 0.25);
    // One glaze only.
    let glazed = glaze(&biscuit, &ok, &at(1623.15, 3.0), &e).unwrap();
    assert!(glaze(&glazed, &ok, &at(1623.15, 3.0), &e).is_err());
}

#[test]
fn the_firing_is_deterministic_and_takes_time_from_its_inputs() {
    let e = ElementTable::builtin().unwrap();
    let body = porcelain_body(&e);
    let a = fire(&body, &at(1573.15, 3.0), &e).unwrap();
    let b = fire(&body, &at(1573.15, 3.0), &e).unwrap();
    assert_eq!(a, b);
    let t1 = porcelain::fire_seconds(&at(1573.15, 3.0)).unwrap();
    let t2 = porcelain::fire_seconds(&at(1573.15, 6.0)).unwrap();
    assert!((t2 - t1 - 3.0 * 3600.0).abs() < 1e-6);
    assert!(t1 > 3.0 * 3600.0);
    assert!(porcelain::fire_seconds(&at(1900.0, 1.0)).is_err());
}
