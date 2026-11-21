//! CER1b-1: soda-lime glass liquidus (USGS PP440-L), viscosity (NBS: Lyon
//! 1974, Standard Sample 710), melting, forming and annealing.

use chemifacta_core::{
    element::ElementTable,
    glass::{
        Oxides,
        liquidus::{self, Liquidus, OutOfRange},
        lots,
        model::{self, Cooling, GlassColor, Level, MeltSettings, MeltState, Shape},
        viscosity::{self, Fulcher, Model, Viscosity},
    },
    metallurgy::{
        Error,
        lot::{Component, Lot},
        thermo::Species,
    },
};

fn k(c: f64) -> f64 {
    c + 273.15
}

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn within(l: &Liquidus) -> (f64, String) {
    match l {
        Liquidus::Within { kelvin, field } => (*kelvin, field.clone()),
        other => panic!("outside: {other:?}"),
    }
}

/// The batch of `glass_kg` of a Na2O/CaO/SiO2 glass from pure quartz, soda
/// ash and calcite (CER1a 6.1's stoichiometry).
fn pure_batch(glass_kg: f64, na2o: f64, cao: f64, sio2: f64, e: &ElementTable) -> Lot {
    let m = |f: &str| chemifacta_core::metallurgy::lot::species_molar_mass_formula(f, e).unwrap();
    let sand = lots::river_sand(glass_kg * sio2, [1.0, 0.0, 0.0], "t", e).unwrap();
    let soda = lots::soda_ash(glass_kg * na2o * m("Na2CO3") / m("Na2O"), "t", e).unwrap();
    let lime = lots::limestone(glass_kg * cao * m("CaCO3") / m("CaO"), 1.0, "t", e).unwrap();
    let b = lots::add_to_batch(None, sand).unwrap();
    let b = lots::add_to_batch(Some(b), soda).unwrap();
    lots::add_to_batch(Some(b), lime).unwrap()
}

#[test]
fn printed_liquidus_points_are_returned() {
    // PP440-L Table 13, Table 3, Table 8 (C) at their own compositions.
    for (na, ca, si, c) in [
        (18.8, 7.0, 74.2, 867.0),
        (13.6, 12.7, 73.7, 1030.0),
        (21.9, 5.0, 73.1, 725.0),
        (25.0, 5.0, 70.0, 760.0),
        (17.6, 15.0, 67.4, 1060.0),
        (18.8, 15.1, 66.1, 1060.0),
        (32.5, 3.0, 64.5, 862.0),
        (16.1, 33.0, 50.9, 1282.0),
        (17.49, 31.65, 50.86, 1284.0),
        (12.5, 39.5, 48.0, 1255.0),
        (8.2, 44.5, 47.3, 1270.0),
        (25.8, 0.0, 74.2, 789.0),
        (34.04, 0.0, 65.96, 874.0),
        (0.0, 36.1, 63.9, 1436.0),
        (0.0, 48.27, 51.73, 1544.0),
        (0.0, 0.0, 100.0, 1713.0),
        // Text p.L32: a mixture of devitrite's composition, 1325 C.
        (10.49, 28.48, 61.03, 1325.0),
    ] {
        let (kelvin, _) = within(&liquidus::liquidus(na, ca, si, 0.0).unwrap());
        assert!((kelvin - k(c)).abs() < 1e-6, "{na}/{ca}/{si}: {kelvin}");
    }
    // Q bounds three fields: all give 1030 C.
    let (kelvin, _) = within(&liquidus::liquidus(13.6, 12.7, 73.7, 0.0).unwrap());
    assert!((kelvin - k(1030.0)).abs() < 1e-6);
}

#[test]
fn historical_glasses_and_the_range() {
    // 1880 census plate glass SiO2 74 / Na2O 13 / CaO 13 (CER1a 2.1): just
    // on the silica side of Q, about 1057 C.
    let (kelvin, field) = within(&liquidus::liquidus(13.0, 13.0, 74.0, 0.0).unwrap());
    assert_eq!(field, "tr");
    assert!((kelvin - k(1057.0)).abs() < 1.0, "{kelvin}");
    // Saint-Gobain 73 / 11.5 / 15.5: the CaO.SiO2 field, higher.
    let (sg, field) = within(&liquidus::liquidus(11.5, 15.5, 73.0, 0.0).unwrap());
    assert_eq!(field, "cs");
    assert!(sg > kelvin);
    // More sand raises the liquidus (silica fields).
    let (high, _) = within(&liquidus::liquidus(10.0, 10.0, 80.0, 0.0).unwrap());
    assert!(high > k(1250.0) && high < k(1470.0), "{high}");
    // Continuity across a boundary: the two fields agree on Q-T.
    let (a, _) = within(&liquidus::liquidus(11.84, 14.96, 73.2, 0.0).unwrap());
    let (b, _) = within(&liquidus::liquidus(11.83, 14.95, 73.22, 0.0).unwrap());
    assert!((a - b).abs() < 1.0);
    // Outside: soda-rich, silica-poor, and too much of the other oxides.
    assert_eq!(
        liquidus::liquidus(45.0, 10.0, 45.0, 0.0).unwrap(),
        Liquidus::Outside(OutOfRange::Composition)
    );
    assert_eq!(
        liquidus::liquidus(0.0, 0.0, 0.0, 1.0).unwrap(),
        Liquidus::Outside(OutOfRange::NoGlass)
    );
    assert_eq!(
        liquidus::liquidus(13.0, 13.0, 74.0, 6.0).unwrap(),
        Liquidus::Outside(OutOfRange::OtherOxides)
    );
    // Up to the provisional 5 % the ternary value is used as it is.
    let (with_other, _) = within(&liquidus::liquidus(13.0, 13.0, 74.0, 5.0).unwrap());
    assert_eq!(with_other, kelvin);
    assert!(liquidus::liquidus(-1.0, 13.0, 74.0, 0.0).is_err());
}

#[test]
fn lyon_factors_reproduce_his_appendix_b() {
    // Appendix B: the component values printed (3 decimals) times the 900 C
    // factors sum to the printed 5.0407 (checks the transcription).
    let d = viscosity::data().unwrap();
    let f = &d.factors;
    let m = &d.minor;
    let i = 3;
    let printed = f.intercept[i]
        + 1.248 * f.na2o[i]
        + 0.039 * f.k2o[i]
        + 1.081 * f.cao[i]
        + 0.292 * f.mgo[i]
        + 0.147 * f.al2o3[i]
        + 0.254 * f.sqrt_na2o_k2o[i]
        + 1.349 * f.na2o_cao[i]
        + 0.364 * f.na2o_mgo[i]
        + 0.042 * f.k2o_cao[i]
        + 0.011 * f.k2o_mgo[i]
        + 0.316 * f.cao_mgo[i]
        + 1.169 * f.cao_squared[i]
        + 0.085 * f.mgo_squared[i]
        + 0.095 * m.bao_ro[i - 1]
        + 0.013 * m.li2o[i - 1]
        + 0.019 * m.li2o_ro[i - 1]
        + 0.042 * m.b2o3[i - 1]
        + 0.061 * m.b2o3_ro[i - 1]
        + 0.008 * m.f2[i - 1];
    assert!((printed - 5.0407).abs() < 2e-4, "{printed}");
    // From the composition itself (unrounded) within the rounding.
    let c = Oxides {
        sio2: 70.61,
        al2o3: 1.47,
        cao: 10.81,
        mgo: 2.92,
        bao: 0.69,
        b2o3: 0.42,
        na2o: 12.48,
        k2o: 0.39,
        li2o: 0.13,
        f2: 0.08,
        ..Oxides::default()
    };
    for (index, value) in [
        (1, 8.2028),
        (2, 6.3175),
        (3, 5.0407),
        (4, 4.1234),
        (5, 3.4189),
        (6, 2.8745),
        (7, 2.4382),
    ] {
        let ours = viscosity::lyon_at_node(&c, index).unwrap();
        assert!((ours - value).abs() < 0.002, "{index}: {ours}");
    }
    // His three-point Fulcher fit (printed: T0 280.3, A -1.594, B 4111.7).
    let fit = Fulcher::through([(700.0, 8.2028), (900.0, 5.0407), (1300.0, 2.4382)]).unwrap();
    assert!((fit.t0_c - 280.3).abs() < 0.5, "{fit:?}");
    assert!((fit.a + 1.594).abs() < 0.003);
    assert!((fit.b - 4111.7).abs() < 3.0);
}

#[test]
fn nbs_710_checks_lyon_and_takes_its_own_curve() {
    let d = viscosity::data().unwrap();
    let nbs = d.nbs710;
    // Table 6 of the NBS report (combined laboratories A-E).
    assert!((nbs.log10_poise(1300.0) - d.nbs710_check_1300[0]).abs() < d.nbs710_check_1300[1]);
    assert!((nbs.log10_poise(600.0) - d.nbs710_check_600[0]).abs() < d.nbs710_check_600[1]);
    // The measured softening point 724 C lies at 10^7.6 on the curve.
    assert!((nbs.log10_poise(d.nbs710_points_c[0]) - 7.6).abs() < 0.05);
    // Lyon's own Table 2 prediction for glass 710 (his "Predict." column).
    let g710 = Oxides {
        sio2: 70.5,
        na2o: 8.7,
        k2o: 7.7,
        cao: 11.6,
        other: 1.5,
        ..Oxides::default()
    };
    for (index, printed) in [
        (0, 11.319),
        (1, 8.219),
        (2, 6.382),
        (3, 5.118),
        (4, 4.201),
        (5, 3.488),
        (6, 2.933),
        (7, 2.484),
    ] {
        let ours = viscosity::lyon_at_node(&g710, index).unwrap();
        assert!((ours - printed).abs() < 0.002, "{index}: {ours}");
        // Lyon against the measured curve: within 0.1 (0.3 at 600 C).
        let t = d.temperatures_c[index];
        let gap = (ours - nbs.log10_poise(t)).abs();
        assert!(gap < if index == 0 { 0.3 } else { 0.1 }, "{t}: {gap}");
    }
    // A glass of 710's analysis takes the measured curve (560-1450 C).
    match viscosity::viscosity(&g710, k(1400.0)).unwrap() {
        Viscosity::Within {
            model, log10_poise, ..
        } => {
            assert_eq!(model, Model::Nbs710);
            assert!((log10_poise - nbs.log10_poise(1400.0)).abs() < 1e-12);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        viscosity::viscosity(&g710, k(1500.0)).unwrap(),
        Viscosity::Outside(viscosity::OutOfRange::Temperature)
    );
}

/// CER1b-1.1: Lyon 1974 is on hold in the ledger, so the game's viscosity
/// never uses his factors; only the NBS 710 curve gives values.
#[test]
fn lyon_on_hold_is_not_used_by_the_game() {
    let ledger = chemifacta_core::ledger::Ledger::builtin().unwrap();
    let lyon = ledger.sources().find(|s| s.id == "nbs-lyon-1974").unwrap();
    assert_eq!(lyon.permission, chemifacta_core::ledger::Permission::OnHold);
    assert!(!viscosity::lyon_cleared().unwrap());
    let census = Oxides {
        sio2: 74.0,
        na2o: 13.0,
        cao: 13.0,
        ..Oxides::default()
    };
    // Inside Lyon's limits and temperatures, his factors evaluate (raw) ...
    assert!(viscosity::within_lyon(&census).unwrap());
    assert!(viscosity::lyon_fulcher(&census).is_ok());
    // ... but the game's viscosity gives no value at any temperature.
    for c in [600.0, 700.0, 1000.0, 1300.0] {
        assert_eq!(
            viscosity::viscosity(&census, k(c)).unwrap(),
            Viscosity::Outside(viscosity::OutOfRange::Composition),
            "{c}"
        );
    }
    // A glass just outside 710's composition (0.4 % more soda) has none.
    let near = Oxides {
        sio2: 70.1,
        na2o: 9.1,
        k2o: 7.7,
        cao: 11.6,
        other: 1.5,
        ..Oxides::default()
    };
    assert!(matches!(
        viscosity::viscosity(&near, k(1000.0)).unwrap(),
        Viscosity::Outside(_)
    ));
}

/// Lyon's factors as transcribed, for when his source is cleared: the
/// working and softening points of the census glass and his limits (raw
/// functions, not the game's path).
#[test]
fn lyon_raw_range_and_working_points() {
    let census = Oxides {
        sio2: 74.0,
        na2o: 13.0,
        cao: 13.0,
        ..Oxides::default()
    };
    let fulcher = viscosity::lyon_fulcher(&census).unwrap();
    let (v700, v1000, v1300) = (
        fulcher.log10_poise(700.0),
        fulcher.log10_poise(1000.0),
        fulcher.log10_poise(1300.0),
    );
    assert!(v700 > v1000 && v1000 > v1300);
    let working = fulcher.celsius_at(4.0);
    let softening = fulcher.celsius_at(7.6);
    assert!(working > 980.0 && working < 1060.0, "{working}");
    assert!(softening > 700.0 && softening < 780.0, "{softening}");
    // Table 3: too little soda, too much lime, too much uncovered iron.
    let within = |c: Oxides| viscosity::within_lyon(&c).unwrap();
    assert!(!within(Oxides {
        sio2: 79.0,
        na2o: 9.0,
        cao: 12.0,
        ..Oxides::default()
    }));
    assert!(!within(Oxides {
        sio2: 70.0,
        na2o: 14.0,
        cao: 16.0,
        ..Oxides::default()
    }));
    assert!(!within(Oxides {
        sio2: 72.0,
        na2o: 13.0,
        cao: 13.0,
        fe2o3: 2.0,
        ..Oxides::default()
    }));
    // A little iron (counted as silica) is inside.
    assert!(within(Oxides {
        sio2: 73.8,
        na2o: 13.0,
        cao: 13.0,
        fe2o3: 0.2,
        ..Oxides::default()
    }));
}

#[test]
fn melting_conserves_and_judges() {
    let e = elements();
    // 100 g of the census glass from pure materials (CER1a 6.1).
    let batch = pure_batch(0.1, 0.13, 0.13, 0.74, &e);
    let r = model::melt(
        &batch,
        MeltSettings {
            temperature_k: k(1450.0),
            hold_s: 86_400.0,
        },
        &e,
    )
    .unwrap();
    // Glass 0.1 kg and CO2 194.33 kg per t of glass (CER1a 6.1).
    let glass_kg = r.product.mass_kg(&e).unwrap();
    assert!((glass_kg - 0.1).abs() < 1e-12, "{glass_kg}");
    let co2_kg = r.off_gas_mol["CO2"] * 0.0440095;
    assert!(
        (co2_kg / glass_kg * 1000.0 - 194.33).abs() < 0.05,
        "{co2_kg}"
    );
    assert_eq!(
        batch.mass_kg(&e).unwrap() - glass_kg,
        batch.mass_kg(&e).unwrap() - r.product.mass_kg(&e).unwrap()
    );
    let g = r.product.glass.as_ref().unwrap();
    assert_eq!(g.melt.state, MeltState::Melted);
    assert_eq!(g.melt.stones, Some(Level::None));
    assert_eq!(g.melt.color, Some(GlassColor::Colorless));
    // The reaction temperature is calcite's 1 bar point (MET1b-1: 1161 K).
    assert!((r.reaction_k - 1161.0).abs() < 2.0, "{}", r.reaction_k);
    // Heat: Na2CO3 -> Na2O + CO2 and CaCO3 -> CaO + CO2 at 298.15 K (USGS).
    let soda = 0.1 * 0.13 / 0.0619789;
    let lime = 0.1 * 0.13 / 0.0560774;
    let expected = soda * (-414_800.0 - 393_510.0 + 1_129_200.0) + lime * 178_000.0;
    assert!(
        (r.heat.decomposition_298_j - expected).abs() < 0.01 * expected,
        "{}",
        r.heat.decomposition_298_j
    );
    assert!(r.heat.off_gas_sensible_j > 0.0 && !r.heat.condensed_heat_evaluated);
    // Deterministic (bit for bit).
    let again = model::melt(
        &batch,
        MeltSettings {
            temperature_k: k(1450.0),
            hold_s: 86_400.0,
        },
        &e,
    )
    .unwrap();
    assert_eq!(r, again);
    assert_eq!(r.product.glass, again.product.glass);
    // A lot without glass history has none (its saved form is unchanged:
    // the field is skipped when absent; checked in the lab's record test).
    assert!(batch.glass.is_none());
}

#[test]
fn temperature_and_hold_decide_what_is_seen() {
    let e = elements();
    let batch = pure_batch(0.1, 0.13, 0.13, 0.74, &e);
    let run = |c: f64, hold_h: f64| {
        model::melt(
            &batch,
            MeltSettings {
                temperature_k: k(c),
                hold_s: hold_h * 3600.0,
            },
            &e,
        )
        .unwrap()
    };
    // Below the reaction temperature: nothing reacts, the batch is as it was.
    let cold = run(800.0, 1.0);
    assert!(cold.off_gas_mol.is_empty());
    assert_eq!(
        cold.product.glass.as_ref().unwrap().melt.state,
        MeltState::NotReacted
    );
    assert_eq!(cold.product.components, batch.components);
    // Reacted but below the liquidus (about 1057 C): partly melted.
    let warm = run(1000.0, 4.0);
    let g = warm.product.glass.as_ref().unwrap();
    assert_eq!(g.melt.state, MeltState::PartlyMelted);
    assert_eq!(g.melt.stones, Some(Level::Many));
    // Melted: longer and hotter clears the grains, then the bubbles.
    let short = run(1300.0, 2.0);
    let long = run(1450.0, 48.0);
    let (s, l) = (
        short.product.glass.as_ref().unwrap(),
        long.product.glass.as_ref().unwrap(),
    );
    assert_eq!(s.melt.state, MeltState::Melted);
    assert!(s.melt.stones_left.unwrap() > l.melt.stones_left.unwrap());
    assert!(s.melt.bubbles_left.unwrap() > l.melt.bubbles_left.unwrap());
    assert_eq!(l.melt.bubbles, Some(Level::None));
    assert_eq!(s.melt.bubbles, Some(Level::Many));
    // Refused: above the USGS rows, moisture, organic matter.
    let refused = model::melt(
        &batch,
        MeltSettings {
            temperature_k: 1850.0,
            hold_s: 0.0,
        },
        &e,
    );
    assert!(matches!(refused, Err(Error::Range(_))));
    let mut wet = batch.clone();
    wet.components.push(Component::Chemical {
        record: "species.legacy_001".into(),
        formula: "H2O".into(),
        phase: "l".into(),
        mol: 0.01,
    });
    assert!(matches!(
        model::melt(
            &wet,
            MeltSettings {
                temperature_k: 1700.0,
                hold_s: 0.0
            },
            &e
        ),
        Err(Error::Input(_))
    ));
}

#[test]
fn iron_greens_the_glass_and_clay_gives_steam() {
    let e = elements();
    let m = |f: &str| chemifacta_core::metallurgy::lot::species_molar_mass_formula(f, &e).unwrap();
    for (hematite, color) in [
        (0.0, GlassColor::Colorless),
        (0.002, GlassColor::PaleGreen),
        (0.01, GlassColor::Green),
        (0.03, GlassColor::DarkGreen),
    ] {
        let sand = lots::river_sand(0.074, [0.96 - hematite, 0.04, hematite], "t", &e).unwrap();
        let soda = lots::soda_ash(0.013 * m("Na2CO3") / m("Na2O"), "t", &e).unwrap();
        let lime = lots::limestone(0.013 * m("CaCO3") / m("CaO"), 1.0, "t", &e).unwrap();
        let b = lots::add_to_batch(None, sand).unwrap();
        let b = lots::add_to_batch(Some(b), soda).unwrap();
        let b = lots::add_to_batch(Some(b), lime).unwrap();
        let r = model::melt(
            &b,
            MeltSettings {
                temperature_k: k(1450.0),
                hold_s: 86_400.0,
            },
            &e,
        )
        .unwrap();
        assert_eq!(r.product.glass.as_ref().unwrap().melt.color, Some(color));
        // Kaolinite Al2Si2O5(OH)4 leaves 2 H2O per formula unit as steam.
        let kaolinite = 0.074 * 0.04
            / chemifacta_core::metallurgy::lot::species_molar_mass(Species::Kaolinite, &e).unwrap();
        assert!((r.off_gas_mol["H2O"] - 2.0 * kaolinite).abs() < 1e-15);
    }
}

/// A melt of NBS 710's analysis carrying `melted`'s history (the furnace at
/// `furnace_k`). It cannot be made on the bench now: its K2O puts it outside
/// the liquidus data. It exercises forming on the one cleared curve.
fn nbs710_melt(melted: &Lot, furnace_k: f64, e: &ElementTable) -> Lot {
    let mut lot = lots::glass(
        0.1,
        &[
            ("SiO2", 0.705),
            ("Na2O", 0.087),
            ("K2O", 0.077),
            ("CaO", 0.116),
            // Sb2O3, SO3 and R2O3 (1.5 %) as one other oxide.
            ("Al2O3", 0.015),
        ],
        "test-710",
        e,
    )
    .unwrap();
    let mut state = melted.glass.clone().unwrap();
    state.melt.temperature_k = furnace_k;
    lot.glass = Some(state);
    lot
}

#[test]
fn forming_and_annealing() {
    let e = elements();
    let batch = pure_batch(0.1, 0.13, 0.13, 0.74, &e);
    let melt = model::melt(
        &batch,
        MeltSettings {
            temperature_k: k(1450.0),
            hold_s: 86_400.0,
        },
        &e,
    )
    .unwrap()
    .product;
    // The game's path (CER1b-1.1): the census glass has no viscosity while
    // Lyon is on hold, so forming it is refused at any temperature.
    for c in [650.0, 1000.0, 1250.0] {
        assert!(
            matches!(model::form(&melt, k(c), &e), Err(Error::Range(_))),
            "{c}"
        );
    }
    assert!(matches!(
        model::form(&melt, k(1500.0), &e),
        Err(Error::Input(_))
    ));
    // The melt left in the crucible: annealed it does not crack (no
    // viscosity at the hold, no slump); cooled in the air it cracks, seen
    // only once cooled.
    assert!(!model::appearance(&melt).unwrap().cooled);
    let (annealed, r) = model::anneal(
        &melt,
        Cooling::Annealed {
            hold_k: k(540.0),
            hold_s: 3600.0,
        },
        &e,
    )
    .unwrap();
    assert!(!r.cracked && !r.slumped);
    assert!(matches!(r.hold_viscosity, Some(Viscosity::Outside(_))));
    let a = model::appearance(&annealed).unwrap();
    assert_eq!(a.shape, Shape::Lump);
    assert!(a.cooled && !a.cracked);
    let (aired, r) = model::anneal(&melt, Cooling::InAir, &e).unwrap();
    assert!(r.cracked && model::appearance(&aired).unwrap().cracked);
    assert!(model::anneal(&annealed, Cooling::InAir, &e).is_err());
    // Forming on the 710 curve: formed, too fluid, too stiff; outside the
    // curve's 560-1450 C refused; above the furnace refused.
    let g710 = nbs710_melt(&melt, 1800.0, &e);
    let shape = |c: f64| model::form(&g710, k(c), &e).map(|(_, r)| r.shape);
    assert_eq!(shape(1000.0).unwrap(), Shape::Formed);
    assert_eq!(shape(1300.0).unwrap(), Shape::TooFluid);
    assert_eq!(shape(650.0).unwrap(), Shape::TooStiff);
    assert!(matches!(shape(1500.0), Err(Error::Range(_))));
    assert!(matches!(shape(550.0), Err(Error::Range(_))));
    assert!(matches!(
        model::form(&nbs710_melt(&melt, k(1200.0), &e), k(1300.0), &e),
        Err(Error::Input(_))
    ));
    let (piece, r) = model::form(&g710, k(1000.0), &e).unwrap();
    assert!(matches!(
        r.viscosity,
        Viscosity::Within {
            model: Model::Nbs710,
            ..
        }
    ));
    assert!(model::form(&piece, k(900.0), &e).is_err());
    // Annealed below the curve's 560 C: no slump; held at 800 C, where 710
    // is softer than its softening point, it slumps.
    let (_, r) = model::anneal(
        &piece,
        Cooling::Annealed {
            hold_k: k(540.0),
            hold_s: 3600.0,
        },
        &e,
    )
    .unwrap();
    assert!(!r.cracked && !r.slumped);
    let (_, r) = model::anneal(
        &piece,
        Cooling::Annealed {
            hold_k: k(800.0),
            hold_s: 600.0,
        },
        &e,
    )
    .unwrap();
    assert!(r.slumped);
    // Times: hold plus cooling at the provisional rate.
    let s = model::anneal_seconds(Cooling::Annealed {
        hold_k: k(540.0),
        hold_s: 3600.0,
    })
    .unwrap();
    assert!((s - (3600.0 + (k(540.0) - 298.15) / 0.05)).abs() < 1e-9);
    // A partly melted batch is not worked; an unjudged one is refused.
    let warm = model::melt(
        &batch,
        MeltSettings {
            temperature_k: k(1000.0),
            hold_s: 3600.0,
        },
        &e,
    )
    .unwrap()
    .product;
    assert!(matches!(
        model::form(&warm, k(950.0), &e),
        Err(Error::Input(_))
    ));
    let soda_rich = pure_batch(0.1, 0.45, 0.10, 0.45, &e);
    let unjudged = model::melt(
        &soda_rich,
        MeltSettings {
            temperature_k: k(1300.0),
            hold_s: 3600.0,
        },
        &e,
    )
    .unwrap()
    .product;
    assert_eq!(
        unjudged.glass.as_ref().unwrap().melt.state,
        MeltState::Unjudged
    );
    assert!(matches!(
        model::form(&unjudged, k(1000.0), &e),
        Err(Error::Range(_))
    ));
    // 710's own melt is not judged either (its K2O is an "other" oxide).
    let b710 = lots::add_to_batch(None, nbs710_melt(&melt, 1800.0, &e)).unwrap();
    let r = model::melt(
        &b710,
        MeltSettings {
            temperature_k: k(1450.0),
            hold_s: 3600.0,
        },
        &e,
    )
    .unwrap();
    assert_eq!(
        r.product.glass.as_ref().unwrap().melt.state,
        MeltState::Unjudged
    );
}

#[test]
fn cullet_remelts_and_the_standard_stocks() {
    let e = elements();
    let [sand, soda, lime, cullet] = lots::standard_stocks(&e).unwrap();
    assert!((sand.mass_kg(&e).unwrap() - 0.5).abs() < 1e-12);
    assert!((cullet.mass_kg(&e).unwrap() - 0.1).abs() < 1e-12);
    // Cullet alone: no gas, and it melts like the census glass.
    let b = lots::add_to_batch(None, cullet.clone()).unwrap();
    let r = model::melt(
        &b,
        MeltSettings {
            temperature_k: k(1200.0),
            hold_s: 3600.0,
        },
        &e,
    )
    .unwrap();
    assert!(r.off_gas_mol.is_empty());
    assert_eq!(
        r.product.glass.as_ref().unwrap().melt.state,
        MeltState::Melted
    );
    assert!((r.product.mass_kg(&e).unwrap() - 0.1).abs() < 1e-12);
    // A batch of all four: the elements of the parts are the batch's.
    let (s, _) = sand.split(0.5).unwrap();
    let (n, _) = soda.split(0.5).unwrap();
    let (l, _) = lime.split(0.5).unwrap();
    let mut b = None;
    for part in [s.clone(), n.clone(), l.clone(), cullet.clone()] {
        b = Some(lots::add_to_batch(b, part).unwrap());
    }
    let b = b.unwrap();
    let mut parts = std::collections::BTreeMap::new();
    for part in [&s, &n, &l, &cullet] {
        for (el, x) in part.element_mol(&e).unwrap() {
            *parts.entry(el).or_insert(0.0) += x;
        }
    }
    for (el, x) in b.element_mol(&e).unwrap() {
        assert!((x - parts[&el]).abs() < 1e-12 * x.max(1.0), "{el}");
    }
    let r = model::melt(
        &b,
        MeltSettings {
            temperature_k: k(1450.0),
            hold_s: 86_400.0,
        },
        &e,
    )
    .unwrap();
    // The standard sand's iron gives a pale green glass.
    assert_eq!(
        r.product.glass.as_ref().unwrap().melt.color,
        Some(GlassColor::PaleGreen)
    );
}

/// Numbers for docs/process/CER1b-1.md (run with --ignored --nocapture).
#[test]
#[ignore]
fn report_numbers() {
    let e = elements();
    for (name, na, ca, si) in [
        ("census plate 1880", 13.0, 13.0, 74.0),
        ("Saint-Gobain", 11.5, 15.5, 73.0),
        ("72/16/12", 16.0, 12.0, 72.0),
        ("78/12/10", 12.0, 10.0, 78.0),
        ("80/10/10", 10.0, 10.0, 80.0),
        ("70/20/10", 20.0, 10.0, 70.0),
        ("75/10/15", 10.0, 15.0, 75.0),
    ] {
        let l = liquidus::liquidus(na, ca, si, 0.0).unwrap();
        let c = Oxides {
            sio2: si,
            na2o: na,
            cao: ca,
            ..Oxides::default()
        };
        // Lyon raw (on hold: not the game's value).
        let range = if viscosity::within_lyon(&c).unwrap() {
            let fulcher = viscosity::lyon_fulcher(&c).unwrap();
            format!(
                "Lyon (on hold) working {:.0} C softening {:.0} C 10^2.5 {:.0} C",
                fulcher.celsius_at(4.0),
                fulcher.celsius_at(7.6),
                fulcher.celsius_at(2.5)
            )
        } else {
            "outside Lyon's limits".to_owned()
        };
        println!("{name}: liquidus {l:?}; {range}");
    }
    let batch = pure_batch(1000.0, 0.13, 0.13, 0.74, &e);
    for (c, h) in [
        (800.0, 1.0),
        (1000.0, 4.0),
        (1100.0, 4.0),
        (1300.0, 2.0),
        (1300.0, 12.0),
        (1400.0, 6.0),
        (1400.0, 24.0),
        (1450.0, 24.0),
        (1450.0, 48.0),
        (1500.0, 24.0),
    ] {
        let r = model::melt(
            &batch,
            MeltSettings {
                temperature_k: k(c),
                hold_s: h * 3600.0,
            },
            &e,
        )
        .unwrap();
        let g = r.product.glass.as_ref().unwrap();
        println!(
            "{c} C {h} h: {:?} stones {:?} ({:?}) bubbles {:?} ({:?}) heat {:.3} GJ/t (decomp {:.3}, gas {:.3})",
            g.melt.state,
            g.melt.stones,
            g.melt.stones_left,
            g.melt.bubbles,
            g.melt.bubbles_left,
            r.heat.evaluated_j / 1e9,
            r.heat.decomposition_298_j / 1e9,
            r.heat.off_gas_sensible_j / 1e9
        );
    }
    println!("reaction temperature {:.1} K", model::reaction_k().unwrap());
}
