//! FAT1b fats and soap (docs/process/FAT1b.md): USDA fat lots, causticizing
//! with the existing equilibrium, saponification at its stoichiometric bound,
//! salting out (provisional partition), hard water and Clark's soap test,
//! titrations; conservation, ranges, determinism; comparisons with the
//! sources (FAT1a 6, Koettstorfer, Clark) without fitting.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    ledger::{Ledger, Permission},
    metallurgy::{
        Error,
        lot::{Component, Lot},
        thermo::Species,
    },
    soap::{
        ACYL_RECORD, Amounts, Chain, FAT_PHASE, Ion, Level, MATERIAL_MIX, MATERIAL_SALTED,
        MATERIAL_SOAP, Solid,
        analysis::{self, Method},
        causticize::{CausticizeResult, CausticizeSettings, causticize},
        data, hardness,
        kettle::{self, Limit, SaltSettings, SaponifySettings},
        lots, view,
    },
};

fn e() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn molar(f: &str) -> f64 {
    chemifacta_core::metallurgy::lot::species_molar_mass_formula(f, &e()).unwrap()
}

fn mix(lots: &[&Lot]) -> Lot {
    let e = e();
    let mut a = Amounts::default();
    for l in lots {
        a = a.plus(&Amounts::of(l, &e).unwrap());
    }
    a.lot(MATERIAL_MIX, "test")
}

fn amounts(lot: &Lot) -> Amounts {
    Amounts::of(lot, &e()).unwrap()
}

fn mass(lot: &Lot) -> f64 {
    lot.mass_kg(&e()).unwrap()
}

/// A lye of `naoh` mol hydroxide (and its sodium) in `water_kg`.
fn lye(naoh: f64, water_kg: f64) -> Lot {
    let mut a = Amounts {
        water: water_kg / molar("H2O"),
        ..Amounts::default()
    };
    *a.ion_mut(Ion::Sodium) = naoh;
    *a.ion_mut(Ion::Hydroxide) = naoh;
    a.lot("material.caustic_lye", "test")
}

/// A pure triglyceride of `mol` of one chain.
fn triglyceride(chain: Chain, mol: f64) -> Lot {
    Amounts {
        acyl: BTreeMap::from([(chain, 3.0 * mol)]),
        glyceryl: mol,
        ..Amounts::default()
    }
    .lot("material.tallow", "test")
}

fn caustic(soda_g: f64, lime_g: f64, water_g: f64, c: f64) -> Result<CausticizeResult, Error> {
    let e = e();
    let pot = mix(&[
        &lots::soda_ash(soda_g * 1e-3, "t", &e).unwrap(),
        &lots::slaked_lime(lime_g * 1e-3, "t", &e).unwrap(),
        &lots::water(water_g * 1e-3, "t", &e).unwrap(),
    ]);
    causticize(
        &pot,
        CausticizeSettings {
            temperature_k: c + 273.15,
            stir_s: 3600.0,
        },
        &e,
    )
}

fn sv(lot: &Lot) -> f64 {
    let sample = lot.scaled(0.002 / mass(lot));
    analysis::titrate(&sample, Method::Saponification, &e())
        .unwrap()
        .value_mg_koh_per_g
}

#[test]
fn chains_formulas_and_lots_round_trip() {
    let e = e();
    let oleic = Chain::new(18, 1).unwrap();
    assert_eq!(oleic.acid_formula(), "C18H34O2");
    assert_eq!(oleic.acyl_formula(), "C18H33O");
    assert_eq!(oleic.soap_formula(), "C18H33NaO2");
    assert_eq!(oleic.metal_soap_formula("Ca"), "C36H66CaO4");
    assert!(Chain::new(2, 0).is_err() && Chain::new(18, 9).is_err());
    // A triglyceride is the backbone and three acyl groups (FAT1a 3.1).
    for (chain, g_per_mol) in [
        (Chain::new(12, 0).unwrap(), 639.00),
        (Chain::new(18, 0).unwrap(), 891.48),
        (oleic, 885.43),
    ] {
        assert!(
            (mass(&triglyceride(chain, 1.0)) * 1e3 - g_per_mol).abs() < 0.05,
            "{chain:?}"
        );
    }
    let (tallow, _) = lots::fat("tallow", 1.0, 0.01, "t", &e).unwrap();
    let back = Amounts::of(&tallow, &e)
        .unwrap()
        .lot(&tallow.material, &tallow.origin);
    assert_eq!(back, tallow);
    // A formula that is not the role's, a backbone without its chains, and
    // matter outside the model are refused.
    let wrong = Lot::new(
        "material.tallow",
        "t",
        vec![Component::Chemical {
            record: ACYL_RECORD.into(),
            formula: "C18H34O2".into(),
            phase: FAT_PHASE.into(),
            mol: 1.0,
        }],
    );
    assert!(Amounts::of(&wrong, &e).is_err());
    let mut broken = amounts(&triglyceride(oleic, 1.0));
    broken.glyceryl = 0.5;
    assert!(Amounts::of(&broken.lot("material.tallow", "t"), &e).is_err());
    let coal = Lot::new(
        "material.coke",
        "t",
        vec![Component::Phase {
            species: Species::Carbon,
            mol: 1.0,
        }],
    );
    assert!(Amounts::of(&coal, &e).is_err());
}

#[test]
fn usda_lots_carry_every_measured_column() {
    let e = e();
    for (id, chains, remainder) in [
        ("tallow", 9, Some(2.946)),
        ("olive_oil", 11, None),
        ("coconut_oil", 18, Some(2.938)),
    ] {
        let (lot, build) = lots::fat(id, 1.0, 0.0, "t", &e).unwrap();
        let a = Amounts::of(&lot, &e).unwrap();
        assert!((mass(&lot) - 1.0).abs() < 1e-12);
        assert_eq!(a.acyl.len(), chains, "{id}");
        let unidentified = lot
            .unresolved_kg()
            .contains_key("material.fat_unidentified");
        match remainder {
            Some(g) => {
                assert!((build.remainder_g - g).abs() < 0.01, "{id} {build:?}");
                assert!(unidentified);
            }
            None => assert!(build.remainder_g < 0.0 && !unidentified, "{id} {build:?}"),
        }
        let elements: Vec<String> = lot.element_mol(&e).unwrap().into_keys().collect();
        assert_eq!(elements, ["C", "H", "O"], "{id}");
        // Every chain of the record is in the lot, in its own amount.
        let r = data::fat(id).unwrap();
        let food_kg = (build.identified_g + build.remainder_g.max(0.0)) * 1e-3;
        for (chain, g) in r.acids().unwrap() {
            let n = a.acyl[&chain] * food_kg;
            assert!((n * molar(&chain.acid_formula()) * 1e3 - g).abs() < 1e-9 * g.max(1.0));
        }
    }
    // The sources are cleared and recorded.
    let ledger = Ledger::builtin().unwrap();
    for s in ["usda-fdc-sr-legacy", "clark-1847"] {
        assert!(
            ledger
                .sources()
                .any(|x| x.id == s && x.permission == Permission::Cleared)
        );
    }
    for r in [
        "material.tallow",
        "material.fat_acyl",
        "material.sodium_soap",
        "substance.glycerol",
        "material.caustic_lye",
        "material.lime_mud",
        "material.soap",
        "material.spent_lye",
    ] {
        assert!(ledger.get(r).is_some(), "{r}");
    }
}

#[test]
fn saponification_values_compare_with_koettstorfer() {
    let e = e();
    // The model's value comes from the USDA chains only; the 1879 values
    // (tallow 196.5, olive oil 192 mg KOH/g, FAT1a 2.2) are a comparison.
    for (id, model, historical) in [
        ("tallow", 192.08, Some(196.5)),
        ("olive_oil", 192.02, Some(192.0)),
        ("coconut_oil", 246.75, None),
    ] {
        let (lot, _) = lots::fat(id, 1.0, 0.0, "t", &e).unwrap();
        let v = sv(&lot);
        assert!((v - model).abs() < 0.01, "{id} {v}");
        if let Some(h) = historical {
            assert!(((v - h) / h).abs() < 0.03, "{id} {v} vs {h}");
        }
    }
    // From the readings alone: (blank - titre) of the back acid.
    let (tallow, _) = lots::fat("tallow", 1.0, 0.01, "t", &e).unwrap();
    let sample = tallow.scaled(0.002 / mass(&tallow));
    let t = analysis::titrate(&sample, Method::Saponification, &e).unwrap();
    let from =
        analysis::saponification_value_from_readings(t.blank_m3.unwrap(), t.titre_m3, 0.002, &e)
            .unwrap();
    assert!((from - t.value_mg_koh_per_g).abs() < 1e-9);
    assert!(!t.at_once && t.blank_m3.unwrap() > t.titre_m3);
    // Acid value of the 1 % free acid: about 1 % of the chains' value.
    let a = analysis::titrate(&sample, Method::Acid, &e).unwrap();
    let av = analysis::acid_value_from_reading(a.titre_m3, 0.002, &e).unwrap();
    assert!(
        (av - a.value_mg_koh_per_g).abs() < 1e-9 && (1.8..2.1).contains(&av),
        "{av}"
    );
    // Too much sample for the potash: no alkali left after the boil.
    let big = tallow.scaled(0.009 / mass(&tallow));
    let t = analysis::titrate(&big, Method::Saponification, &e).unwrap();
    assert!(t.at_once && t.titre_m3 == 0.0);
    // Outside the measure.
    assert!(analysis::titrate(&tallow, Method::Acid, &e).is_err());
}

#[test]
fn causticizing_with_the_existing_equilibrium() {
    let e = e();
    let r = caustic(50.0, 40.0, 500.0, 25.0).unwrap();
    let conversion = r.calcite_formed_mol / r.carbonate_mol;
    assert!((0.95..1.0).contains(&conversion), "{conversion}");
    assert!((r.causticity - conversion).abs() < 0.01 && r.ph > 13.5);
    let mud = r.mud.as_ref().unwrap();
    assert!((mass(&r.lye) + mass(mud) - 0.59).abs() < 1e-9);
    assert!(r.lye.charge(&e).unwrap().abs() < 1e-9 && mud.charge(&e).unwrap().abs() < 1e-9);
    // The mud keeps calcite, the lime left and a share of the liquor.
    let m = amounts(mud);
    assert!(m.solid(Solid::Calcite) > 0.45 && m.solid(Solid::Portlandite) > 0.0);
    assert!(m.ion(Ion::Hydroxide) > 0.0 && r.liquor_in_mud > 0.1);
    // Deterministic.
    assert_eq!(caustic(50.0, 40.0, 500.0, 25.0).unwrap(), r);
    // A weaker liquor converts more (the direction FAT1a 4 gives).
    let dilute = caustic(10.0, 8.0, 500.0, 25.0).unwrap();
    assert!(dilute.calcite_formed_mol / dilute.carbonate_mol > conversion);
    // FAT1b.1/.2: 15 C to boiling (portlandite: PROC5 at 25 C with llnl.dat's
    // change; calcite of pitzer.dat); outside is refused. The conversion falls
    // a little with the temperature (the constants' direction).
    let mut last = 1.0;
    for c in [15.0, 35.0, 50.0, 75.0] {
        let r = caustic(50.0, 40.0, 500.0, c).unwrap();
        let conversion = r.calcite_formed_mol / r.carbonate_mol;
        assert!(conversion < last, "{c}");
        last = conversion;
    }
    let boiling = caustic(50.0, 40.0, 500.0, 100.0).unwrap();
    let hot = boiling.calcite_formed_mol / boiling.carbonate_mol;
    assert!(
        (0.985..0.987).contains(&hot) && (hot - last).abs() < 1e-3,
        "{hot}"
    );
    for c in [14.0, 101.0] {
        assert!(
            matches!(caustic(50.0, 40.0, 500.0, c), Err(Error::Range(_))),
            "{c}"
        );
    }
    assert!(matches!(
        caustic(70.0, 50.0, 500.0, 25.0),
        Err(Error::Range(_))
    ));
    // Quicklime slakes in the pot first.
    let quick = Lot::new(
        "material.quicklime",
        "t",
        vec![Component::Phase {
            species: Species::Lime,
            mol: 0.5,
        }],
    );
    let pot = mix(&[
        &lots::soda_ash(0.05, "t", &e).unwrap(),
        &quick,
        &lots::water(0.5, "t", &e).unwrap(),
    ]);
    let q = causticize(
        &pot,
        CausticizeSettings {
            temperature_k: 298.15,
            stir_s: 0.0,
        },
        &e,
    )
    .unwrap();
    assert!(q.calcite_formed_mol / q.carbonate_mol > 0.95);
    // Fat in the pot is refused.
    let (tallow, _) = lots::fat("tallow", 0.01, 0.0, "t", &e).unwrap();
    assert!(
        causticize(
            &mix(&[&pot, &tallow]),
            CausticizeSettings {
                temperature_k: 298.15,
                stir_s: 0.0
            },
            &e
        )
        .is_err()
    );
}

#[test]
fn causticizing_constants_of_the_pinned_phreeqc_files() {
    use chemifacta_core::{
        brine_data::{BrineDataWarning, BrineDatabase},
        provenance::Conditions,
        units::{Pressure, Temperature},
    };
    // FAT1b.2: portlandite is PROC5's constant at 298.15 K, changed with
    // temperature by llnl.dat's analytic laws (acid dissolution plus twice
    // llnl.dat water) [estimate]; calcite keeps pitzer.dat's law.
    let base = include_str!("../../../../data/brine-equilibria.toml");
    let supplement = chemifacta_core::soap::causticize::CAUSTICIZING_EQUILIBRIA;
    let db = BrineDatabase::with_purification(&format!("{base}\n{supplement}")).unwrap();
    let k = |id: &str, t: f64| db.log10_k(id, Temperature(t)).unwrap();
    let anchored = chemifacta_core::soap::causticize::PORTLANDITE_PHASE;
    // One constant for the substance at 298.15 K.
    assert!((k(anchored, 298.15) - k("portlandite", 298.15)).abs() < 1e-12);
    assert!((k(anchored, 298.15) + 5.19).abs() < 1e-9);
    // The change with temperature is llnl.dat's (its own 298.15 K value,
    // -5.4856, is not used).
    let llnl = |t: f64| {
        let a = |c: [f64; 5]| c[0] + c[1] * t + c[2] / t + c[3] * t.log10() + c[4] / (t * t);
        a([-83.848, -0.018373, 9315.4, 32.584, 145.38])
            + 2.0 * a([-67.506, -0.030619, -1990.1, 28.004, -31.033])
    };
    assert!((llnl(298.15) + 5.4856).abs() < 1e-4);
    for t in [288.15, 323.15, 348.15, 373.15] {
        assert!(
            (k(anchored, t) - k(anchored, 298.15) - (llnl(t) - llnl(298.15))).abs() < 1e-12,
            "{t}"
        );
    }
    assert!((k(anchored, 373.15) + 6.1246).abs() < 1e-4);
    // Over PROC5's own range it stays within 0.011 of PROC5's law.
    for t in [288.15, 298.15, 308.15] {
        assert!((k(anchored, t) - k("portlandite", t)).abs() < 0.011, "{t}");
    }
    // Retrograde: less soluble when hot.
    assert!(k(anchored, 373.15) < k(anchored, 288.15));
    let range = db.temperature_range(anchored).unwrap();
    assert!(range.min <= 288.15 && range.max >= 373.15);
    let calcite = db.temperature_range("calcite").unwrap();
    assert!(calcite.min <= 288.15 && calcite.max >= 373.15);
    // The compiled form gives the same values; the anchor is a warning.
    let compiled = db.compile_constant(anchored).unwrap();
    for t in [288.15, 298.15, 373.15] {
        assert_eq!(compiled.log10_k(Temperature(t)).unwrap(), k(anchored, t));
    }
    assert!(db.warnings(anchored).unwrap().contains(
        &BrineDataWarning::AnchoredAtReferenceTemperature {
            anchor_constant_id: "portlandite".into()
        }
    ));
    // The PROC5 constant itself is unchanged (minteq, 288.15-308.15 K), and
    // the bundled databases print as before (no anchor field).
    let proc5 = BrineDatabase::purification().unwrap();
    assert!((proc5.log10_k("portlandite", Temperature(298.15)).unwrap() + 5.19).abs() < 1e-9);
    assert!(proc5.log10_k("portlandite", Temperature(373.15)).is_err());
    assert!(!format!("{:?}", BrineDatabase::builtin().unwrap()).contains("anchored_to"));
    assert!(!format!("{proc5:?}").contains("anchored_to"));
    // An anchor to itself, to a missing constant or to an anchored constant
    // is refused.
    let row = |id: &str, to: &str| {
        format!(
            "[[constants]]\nid = \"{id}\"\nkind = \"phase_dissolution\"\nreaction = \"x\"\nnotes = \"x\"\nterms = [[\"fat1b_llnl_water\", 1.0]]\nanchored_to = \"{to}\"\n"
        )
    };
    for extra in [
        row("self_anchor", "self_anchor"),
        row("lost_anchor", "no_such_constant"),
        row("chain_anchor", anchored),
    ] {
        assert!(
            BrineDatabase::with_purification(&format!("{base}\n{supplement}\n{extra}")).is_err(),
            "{extra}"
        );
    }
    // The ledger records the law's values at its nodes.
    let ledger = Ledger::builtin().unwrap();
    let p = ledger
        .property("fat1b.portlandite.log10_solubility_product")
        .unwrap();
    for t in [288.15, 298.15, 323.15, 348.15, 373.15] {
        let v = p
            .tabulated_at(Conditions {
                temperature: Temperature(t),
                pressure: Pressure(101325.0),
                ionic_strength_mol_kg: None,
            })
            .unwrap()
            .unwrap();
        assert!((v - k(anchored, t)).abs() < 6e-5, "{t} {v}");
    }
}

#[test]
fn causticizing_at_25_c_is_the_fat1b_equilibrium() {
    use chemifacta_core::{
        brine::{self, BrineInput, BrineOptions, GasBoundary},
        brine_data::BrineDatabase,
        brine_purification::chained_charge_bound,
        mixture::Mixture,
        pitzer::PitzerDatabase,
        species::{Phase, Species},
        units::{AmountOfSubstance, Temperature},
    };
    // FAT1b.2: at 25 C the soap bench's pot is the equilibrium of FAT1b with
    // PROC5's portlandite: 98.81 % at 50 g soda ash, 40 g slaked lime, 500 g
    // water.
    let e = e();
    let soda = 0.05 / molar("Na2CO3");
    let lime = 0.04 / molar("Ca(OH)2");
    let mut m = Mixture::new();
    for (f, p, n) in [
        ("H2O", Phase::Liquid, 0.5 / molar("H2O")),
        ("Na+", Phase::Aqueous, 2.0 * soda),
        ("CO3^2-", Phase::Aqueous, soda),
        ("Ca(OH)2", Phase::Solid, lime),
    ] {
        m.set_amount(Species::parse(f, p, &e).unwrap(), AmountOfSubstance(n))
            .unwrap();
    }
    let bound = chained_charge_bound(&m).unwrap();
    let proc5 = brine::equilibrate(
        &BrineInput {
            inventory: m,
            temperature: Temperature(298.15),
            gas: GasBoundary::None,
        },
        &BrineDatabase::purification().unwrap(),
        &PitzerDatabase::builtin().unwrap(),
        &e,
        &BrineOptions {
            enabled_solids: ["calcite", "portlandite", "halite"]
                .map(str::to_owned)
                .to_vec(),
            tolerance: 1e-13,
            reuse_activity_state: true,
            input_charge_tolerance_c: bound,
            ..BrineOptions::default()
        },
    )
    .unwrap();
    let calcite = Species::parse("CaCO3", Phase::Solid, &e).unwrap();
    let reference = proc5.inventory.amount(&calcite).0 / soda;
    let r = caustic(50.0, 40.0, 500.0, 25.0).unwrap();
    let conversion = r.calcite_formed_mol / r.carbonate_mol;
    assert!(
        (conversion - reference).abs() < 1e-9,
        "{conversion} {reference}"
    );
    assert!((conversion - 0.9881).abs() < 1e-4, "{conversion}");
}

fn boil(kettle: &Lot, c: f64, hours: f64) -> Result<kettle::SaponifyResult, Error> {
    kettle::saponify(
        kettle,
        SaponifySettings {
            temperature_k: c + 273.15,
            hold_s: hours * 3600.0,
        },
        &e(),
    )
}

#[test]
fn saponification_is_the_stoichiometric_bound() {
    let oleic = Chain::new(18, 1).unwrap();
    // 1 mol triolein, 3.3 mol hydroxide: all saponified, 1 mol glycerol.
    let r = boil(
        &mix(&[&triglyceride(oleic, 1.0), &lye(3.3, 1.0)]),
        100.0,
        2.0,
    )
    .unwrap();
    let a = amounts(&r.product);
    assert_eq!(r.limit, Limit::Fat);
    assert!((a.soap[&oleic] - 3.0).abs() < 1e-12 && (a.glycerol - 1.0).abs() < 1e-12);
    assert!((a.ion(Ion::Hydroxide) - 0.3).abs() < 1e-12 && a.glyceryl == 0.0);
    assert!(!r.kinetics_evaluated);
    // The hold does not change the bound.
    let r0 = boil(
        &mix(&[&triglyceride(oleic, 1.0), &lye(3.3, 1.0)]),
        100.0,
        0.0,
    )
    .unwrap();
    assert_eq!(r0.product, r.product);
    // Short of alkali: two chains of three; the backbone of the rest stays.
    let r = boil(
        &mix(&[&triglyceride(oleic, 1.0), &lye(2.0, 1.0)]),
        100.0,
        2.0,
    )
    .unwrap();
    let a = amounts(&r.product);
    assert_eq!(r.limit, Limit::Alkali);
    assert!((a.acyl[&oleic] - 1.0).abs() < 1e-12 && (a.glyceryl - 1.0 / 3.0).abs() < 1e-12);
    // Free acid on carbonate, then on bicarbonate: carbon dioxide off.
    let mut carbonate = Amounts {
        water: 1.0 / molar("H2O"),
        acid: BTreeMap::from([(oleic, 2.0)]),
        ..Amounts::default()
    };
    *carbonate.ion_mut(Ion::Sodium) = 2.0;
    *carbonate.ion_mut(Ion::Carbonate) = 1.0;
    let r = boil(&carbonate.lot(MATERIAL_MIX, "t"), 100.0, 1.0).unwrap();
    assert!((r.reaction.neutralized_mol - 2.0).abs() < 1e-12);
    assert!((r.off_gas_mol["CO2"] - 1.0).abs() < 1e-12);
    // Calcium in the liquor takes the soap 1:2.
    let mut hard = amounts(&mix(&[&triglyceride(oleic, 1.0), &lye(3.3, 1.0)]));
    *hard.ion_mut(Ion::Calcium) = 0.1;
    *hard.ion_mut(Ion::Chloride) = 0.2;
    let r = boil(&hard.lot(MATERIAL_MIX, "t"), 100.0, 1.0).unwrap();
    let a = amounts(&r.product);
    assert!((a.calcium_soap[&oleic] - 0.1).abs() < 1e-12 && a.ion(Ion::Calcium) == 0.0);
    // Outside the liquid lye.
    let k = mix(&[&triglyceride(oleic, 1.0), &lye(3.3, 1.0)]);
    for c in [10.0, 120.0] {
        assert!(matches!(boil(&k, c, 1.0), Err(Error::Range(_))), "{c}");
    }
}

#[test]
fn unit_consumption_of_a_tonne_of_soap() {
    // FAT1a 6.1: 1 t of wet soap = 700 kg sodium soap + 300 kg water, pure
    // triglycerides, complete conversion. The chain formulas give the
    // table's numbers (a stoichiometric check, not a fit).
    for (chain, fat, naoh, glycerol) in [
        (Chain::new(18, 1).unwrap(), 678.62, 91.96, 70.58),
        (Chain::new(18, 0).unwrap(), 678.76, 91.36, 70.12),
        (Chain::new(12, 0).unwrap(), 670.72, 125.95, 96.67),
    ] {
        let chains = 700.0 / molar(&chain.soap_formula()) / 1e3; // kmol
        let tg = mass(&triglyceride(chain, chains / 3.0)) * 1e3;
        assert!((tg - fat).abs() < 0.05, "{chain:?} fat {tg}");
        assert!((chains * molar("NaOH") * 1e3 - naoh).abs() < 0.05);
        assert!((chains / 3.0 * molar("C3H8O3") * 1e3 - glycerol).abs() < 0.05);
    }
    // The same through the kettle with a USDA tallow and lye in excess: the
    // fat a tonne needs is near the table's (comparison; the tallow carries
    // unidentified lipid and its own chains).
    let e = e();
    let (tallow, _) = lots::fat("tallow", 1.0, 0.0, "t", &e).unwrap();
    let chains = amounts(&tallow).chains();
    let r = boil(&mix(&[&tallow, &lye(chains * 1.1, 2.0)]), 100.0, 2.0).unwrap();
    let a = amounts(&r.product);
    let per_tonne = 700.0 / a.soap_kg(&e).unwrap();
    assert!((660.0..710.0).contains(&per_tonne), "{per_tonne}");
    let glycerol = a.glycerol * molar("C3H8O3") * per_tonne;
    assert!((65.0..76.0).contains(&glycerol), "{glycerol}");
}

fn salted(kettle: &Lot, salt_g: f64) -> kettle::SaltResult {
    kettle::salt_out(
        kettle,
        &lots::salt(salt_g * 1e-3, "t", &e()).unwrap(),
        SaltSettings { rest_s: 3600.0 },
        &e(),
    )
    .unwrap()
}

#[test]
fn salting_out_parts_the_curd_from_the_lye() {
    let e = e();
    let (tallow, _) = lots::fat("tallow", 0.1, 0.0, "t", &e).unwrap();
    let chains = amounts(&tallow).chains();
    // Just enough hydroxide: little sodium left in the lye.
    let k = boil(&mix(&[&tallow, &lye(chains, 0.3)]), 100.0, 2.0)
        .unwrap()
        .product;
    let weak = salted(&k, 1.0);
    assert!(!weak.graining.grained);
    let whole = kettle::take_out(&weak.boil.product, &e).unwrap();
    assert!(whole.spent_lye.is_none());
    let strong = salted(&k, 40.0);
    assert!(strong.graining.grained && strong.boil.product.material == MATERIAL_SALTED);
    let t = kettle::take_out(&strong.boil.product, &e).unwrap();
    let (soap, spent) = (amounts(&t.soap), amounts(t.spent_lye.as_ref().unwrap()));
    let kettle_soap = amounts(&strong.boil.product).soap.values().sum::<f64>();
    assert!((soap.soap.values().sum::<f64>() / kettle_soap - 0.99).abs() < 1e-9);
    assert!(
        spent.glycerol > 2.0 * soap.glycerol,
        "{} {}",
        spent.glycerol,
        soap.glycerol
    );
    assert!(t.soap.material == MATERIAL_SOAP);
    assert!(
        (mass(&t.soap) + mass(t.spent_lye.as_ref().unwrap()) - mass(&strong.boil.product)).abs()
            < 1e-12
    );
    // Coconut soap needs more salt than tallow soap at the same lye.
    let (coconut, _) = lots::fat("coconut_oil", 0.1, 0.0, "t", &e).unwrap();
    let cc = amounts(&coconut).chains();
    let kc = boil(&mix(&[&coconut, &lye(cc, 0.3)]), 100.0, 2.0)
        .unwrap()
        .product;
    let kt = boil(&mix(&[&tallow, &lye(chains, 0.3)]), 100.0, 2.0)
        .unwrap()
        .product;
    let (sc, st) = (salted(&kc, 25.0), salted(&kt, 25.0));
    assert!(st.graining.grained && !sc.graining.grained, "{sc:?}");
    // A soap taken out unsalted keeps all its glycerol (FAT1a 6.1 cold soap).
    let cold = kettle::take_out(&k, &e).unwrap();
    assert!((amounts(&cold.soap).glycerol - amounts(&k).glycerol).abs() < 1e-15);
    assert!(kettle::take_out(&mix(&[&tallow, &lye(0.1, 0.3)]), &e).is_err());
}

fn bottle(ca_degrees: f64, mg_degrees: f64) -> Lot {
    let e = e();
    let d = data::clark(&e).unwrap().degree_mol_per_kg;
    lots::hard_water(0.1, ca_degrees * d, mg_degrees * d, "t", &e).unwrap()
}

/// Soap test measures (per 100 of water: grams per 100 g) to a lasting
/// lather, dosing `step` g at a time.
fn soap_test_measures(mut b: Lot, step: f64) -> (f64, bool) {
    let e = e();
    let test = lots::soap_test(0.1, "t", &e).unwrap();
    let mut used = 0.0;
    let mut curd = false;
    loop {
        let dose = test.scaled(step * 1e-3 / mass(&test));
        let r = hardness::dose(&b, &dose, &e).unwrap();
        used += step;
        curd |= r.curd;
        b = r.bottle;
        if r.lather == hardness::Lather::Persists {
            return (used, curd);
        }
        assert!(used < 60.0);
    }
}

#[test]
fn hard_water_and_clarks_soap_test() {
    let e = e();
    let c = data::clark(&e).unwrap();
    // The two reagent rows define the test; every row is compared.
    for p in &c.points {
        let d = (c.model_measures(p[0]) - p[1]).abs();
        if c.reagent_degrees.contains(&p[0]) {
            assert!(d < 1e-9, "{p:?}");
        }
        assert!(d < 0.85, "{p:?} {d}");
    }
    // On the bench, a dose at a time (0.1 g = 0.1 measure).
    let (distilled, curd) = soap_test_measures(bottle(0.0, 0.0), 0.1);
    assert!((distilled - 1.5).abs() < 0.11 && !curd, "{distilled}");
    let (calcium, curd) = soap_test_measures(bottle(16.0, 0.0), 0.1);
    assert!((calcium - 32.0).abs() < 0.2 && curd, "{calcium}");
    // Magnesium counts as calcium (Clark p.2).
    let (magnesium, _) = soap_test_measures(bottle(0.0, 16.0), 0.1);
    assert!((magnesium - calcium).abs() < 1e-9);
    // Clark's worked example: 25.8 measures are 12.5 degrees.
    assert!((hardness::clark_degrees(25.8, &e).unwrap().unwrap() - 12.5).abs() < 1e-9);
    assert!(hardness::clark_degrees(40.0, &e).unwrap().is_none());
    // A bottle outside the measure, a dose that is not a soap solution.
    let big = lots::hard_water(2.0, 0.0, 0.0, "t", &e).unwrap();
    let test = lots::soap_test(0.01, "t", &e).unwrap();
    assert!(hardness::dose(&big, &test, &e).is_err());
    assert!(hardness::dose(&bottle(1.0, 0.0), &bottle(1.0, 0.0), &e).is_err());
}

#[test]
fn what_is_seen() {
    let e = e();
    let (tallow, _) = lots::fat("tallow", 0.1, 0.0, "t", &e).unwrap();
    let chains = amounts(&tallow).chains();
    let v = view::view(&tallow, &e).unwrap();
    assert_eq!(v.oil, Level::Many);
    assert!(!v.soap && !v.two_layers);
    let half = boil(&mix(&[&tallow, &lye(chains * 0.95, 0.3)]), 100.0, 1.0)
        .unwrap()
        .product;
    assert_eq!(view::view(&half, &e).unwrap().oil, Level::Few);
    let full = boil(&mix(&[&tallow, &lye(chains * 1.1, 0.3)]), 100.0, 1.0)
        .unwrap()
        .product;
    let v = view::view(&full, &e).unwrap();
    assert!(v.oil == Level::None && v.soap);
    let s = salted(&full, 40.0);
    assert!(view::view(&s.boil.product, &e).unwrap().two_layers);
    let r = caustic(50.0, 40.0, 500.0, 25.0).unwrap();
    assert!(view::view(r.mud.as_ref().unwrap(), &e).unwrap().sediment);
    assert!(!view::view(&r.lye, &e).unwrap().sediment);
}

/// The numbers of docs/process/FAT1b.md (run with --ignored --nocapture).
#[test]
#[ignore]
fn report_numbers() {
    let e = e();
    println!("== fats (per 100 g food): chains mol, identified g, remainder g, SV");
    for id in ["tallow", "olive_oil", "coconut_oil"] {
        let (lot, b) = lots::fat(id, 1.0, 0.0, "t", &e).unwrap();
        println!(
            "{id}: {:.5} {:.3} {:.3} SV {:.2}",
            b.chains_mol,
            b.identified_g,
            b.remainder_g,
            sv(&lot)
        );
    }
    println!("== causticizing, soda ash g / slaked lime g / water g");
    for (s, l, w) in [(10.0, 8.0, 500.0), (25.0, 20.0, 500.0), (50.0, 40.0, 500.0)] {
        for c in [15.0, 25.0, 35.0, 50.0, 75.0, 100.0] {
            let r = caustic(s, l, w, c).unwrap();
            println!(
                "{s}/{l}/{w} {c} C: conversion {:.4} causticity {:.4} pH {:.2} I {:.3} mud liquor {:.3} lye g {:.1}",
                r.calcite_formed_mol / r.carbonate_mol,
                r.causticity,
                r.ph,
                r.ionic_strength_mol_per_kg,
                r.liquor_in_mud,
                mass(&r.lye) * 1e3
            );
        }
    }
    println!("== per tonne of wet soap (700 kg sodium soap), lye in excess");
    for id in ["tallow", "olive_oil", "coconut_oil"] {
        let (fat, _) = lots::fat(id, 1.0, 0.0, "t", &e).unwrap();
        let chains = amounts(&fat).chains();
        let r = boil(&mix(&[&fat, &lye(chains * 1.1, 2.0)]), 100.0, 2.0).unwrap();
        let a = amounts(&r.product);
        let k = 700.0 / a.soap_kg(&e).unwrap();
        let naoh = r.reaction.saponified_mol * molar("NaOH") * k;
        println!(
            "{id}: fat {:.2} kg, NaOH {:.2} kg, soda ash {:.2} kg, slaked lime {:.2} kg, CaCO3 {:.2} kg, glycerol {:.2} kg",
            k,
            naoh,
            naoh / molar("NaOH") / 2.0 * molar("Na2CO3"),
            naoh / molar("NaOH") / 2.0 * molar("Ca(OH)2"),
            naoh / molar("NaOH") / 2.0 * molar("CaCO3"),
            a.glycerol * molar("C3H8O3") * k
        );
    }
    println!("== bench flow: 100 g fat, soda ash for 1.05 x chains at 0.9 mol/kg, 30 g salt");
    for id in ["tallow", "olive_oil", "coconut_oil"] {
        let (fat, _) = lots::fat(id, 0.1, 0.01, "t", &e).unwrap();
        let chains = amounts(&fat).chains();
        let soda = chains * 1.05 / 2.0;
        let r = caustic(
            soda * molar("Na2CO3") * 1e3,
            soda * 1.1 * molar("Ca(OH)2") * 1e3,
            soda / 0.9 * 1e3,
            25.0,
        )
        .unwrap();
        let k = boil(&mix(&[&fat, &r.lye]), 100.0, 2.0).unwrap();
        let s = salted(&k.product, 30.0);
        let t = kettle::take_out(&s.boil.product, &e).unwrap();
        let a = amounts(&t.soap);
        let m = mass(&t.soap);
        let spent = t.spent_lye.as_ref().map(amounts).unwrap_or_default();
        println!(
            "{id}: lye OH {:.4} mol for {:.4} chains, limit {:?}, fat left {:.1} %, grained {:?}, soap {:.1} g: water {:.1} %, sodium soap {:.1} %, NaCl {:.1} %, glycerol {:.1} %, rest (fat, salt, other) {:.1} %; glycerol to lye {:.1} %",
            amounts(&r.lye).ion(Ion::Hydroxide),
            chains,
            k.limit,
            100.0 * a.fat_chains() / a.chains(),
            s.graining,
            m * 1e3,
            100.0 * a.water_kg(&e).unwrap() / m,
            100.0 * a.soap_kg(&e).unwrap() / m,
            100.0 * a.ion(Ion::Chloride) * molar("NaCl") / m,
            100.0 * a.glycerol * molar("C3H8O3") / m,
            100.0 * (mass(&t.soap) - a.water_kg(&e).unwrap() - a.soap_kg(&e).unwrap()) / m,
            100.0 * spent.glycerol / (spent.glycerol + a.glycerol)
        );
    }
    println!("== Clark: degree, table, model, bench (0.1 measure doses)");
    let c = data::clark(&e).unwrap();
    println!(
        "degree {:.6e} mol/kg, soap test {:.6e} mol/kg of solution (water {:.6}), lather {:.6e} mol/kg",
        c.degree_mol_per_kg,
        c.soap_mol_per_kg_solution,
        c.water_per_kg_solution,
        c.lather_mol_per_kg
    );
    for p in &c.points {
        let (bench, _) = soap_test_measures(bottle(p[0], 0.0), 0.1);
        println!(
            "{:>4} {:>5.1} {:>6.2} {:>5.1}",
            p[0],
            p[1],
            c.model_measures(p[0]),
            bench
        );
    }
    println!(
        "halite {:.4} mol/kg",
        kettle::halite_solubility_mol_per_kg(&e).unwrap()
    );
}
