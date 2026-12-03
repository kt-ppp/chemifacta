//! FERM1-1 core tests: the cleared tables against the ledger, the invented
//! crops, juice, malt and acid saccharification, Pasteur's balance, yeast
//! strains, acetic fermentation, the beer still and its hand-over to the
//! ORG1c still, the classical tests, and element conservation.

use std::collections::{BTreeMap, BTreeSet};

use chemifacta_core::{
    fermentation::{
        self as fx, AceticMethod, AceticStrain, Content, FermError, Parts, Strain, Tables, data,
        view::{self, Reading, Test, Verdict},
    },
    ledger::Ledger,
    organic::OrganicLot,
    organic_still::binary::{self, BinaryStillSettings, StillKind},
};

fn t() -> Tables {
    Tables::builtin().unwrap()
}

fn code<T>(res: Result<T, FermError>) -> &'static str {
    match res {
        Err(FermError::Refused(c)) => c,
        Err(other) => panic!("expected refusal, got {other}"),
        Ok(_) => panic!("expected refusal, succeeded"),
    }
}

fn conserved(
    inputs: &[&OrganicLot],
    added: &BTreeMap<String, f64>,
    outputs: &[&OrganicLot],
    t: &Tables,
) {
    let mut lhs = fx::totals(inputs, t).unwrap();
    for (el, mol) in added {
        *lhs.entry(el.clone()).or_default() += mol;
    }
    let rhs = fx::totals(outputs, t).unwrap();
    let keys: BTreeSet<_> = lhs.keys().chain(rhs.keys()).collect();
    for k in keys {
        let (a, b) = (
            lhs.get(k).copied().unwrap_or(0.0),
            rhs.get(k).copied().unwrap_or(0.0),
        );
        assert!(
            (a - b).abs() <= 1e-8 * a.abs().max(b.abs()).max(1e-8),
            "conservation mismatch on {k}: {a} vs {b}"
        );
    }
}

/// A clear solution: water and the named substances (mol).
fn solution(items: &[(&str, f64)], t: &Tables) -> OrganicLot {
    let mut p = Parts::default();
    for (record, mol) in items {
        p.put(record, *mol);
    }
    p.into_lot(fx::BEER_RECORD, "test", t).unwrap()
}

fn kg_to_mol(kg: f64, molar: f64) -> f64 {
    kg / molar
}

#[test]
fn tables_equal_the_ledger_and_every_source_is_cleared() {
    let ledger = Ledger::builtin().unwrap();
    let tables = data::sourced(&ledger).unwrap();
    assert_eq!(tables.fermentation.pasteur[1], 51.11);
    assert!(tables.sources.iter().all(|s| {
        ledger
            .sources()
            .any(|x| &x.id == s && x.permission == chemifacta_core::ledger::Permission::Cleared)
    }));
    // Pasteur's masses add up to the invert sugar.
    let p = &tables.fermentation.pasteur;
    assert!((p[1] + p[2] + p[3] + p[4] + p[5] - p[0]).abs() < 0.01);
    // The starch factor is the stoichiometric one: 162.14 / 180.16.
    let t = t();
    assert!((t.mm.unit / t.mm.hexose - tables.sugars.analysis_constants[3]).abs() < 0.001);
}

#[test]
fn crop_lots_have_the_measured_composition_and_conserve_mass() {
    let t = t();
    let grain = fx::grain_lot(10.0, "stock", &t).unwrap();
    let c = Content::of(&grain);
    assert!((t.mass_kg(&grain).unwrap() - 10.0).abs() < 1e-9);
    assert!((c.starch_units * t.mm.unit - 6.5).abs() < 1e-9);
    assert!((c.water * t.mm.water - 1.2).abs() < 1e-9);
    let malt = fx::malt_lot(10.0, "stock", &t).unwrap();
    let m = Content::of(&malt);
    assert!((t.mass_kg(&malt).unwrap() - 10.0).abs() < 1e-9);
    assert!((m.diastase_active_kg - 0.1).abs() < 1e-9);
    let root = fx::root_lot(10.0, "stock", &t).unwrap();
    assert!((Content::of(&root).sucrose * t.mm.disaccharide - 1.4).abs() < 1e-9);
    let tuber = fx::tuber_lot(10.0, "stock", &t).unwrap();
    assert!((Content::of(&tuber).starch_units * t.mm.unit - 1.8).abs() < 1e-9);
    // Grain and tuber lots roundtrip through save text.
    let text = grain.save_toml().unwrap();
    let back = OrganicLot::load_toml(&text, &t.ledger, &t.elements).unwrap();
    assert_eq!(back, grain);
}

#[test]
fn pasteur_split_closes_the_balance_and_matches_the_measured_shares() {
    let t = t();
    let s = fx::pasteur_split(300.65, &t).unwrap();
    let p = &t.sourced.fermentation.pasteur;
    let hexose_kg = t.mm.hexose;
    let ethanol_share = s.ethanol * t.mm.ethanol / hexose_kg;
    let co2_share = s.co2 * t.mm.co2 / hexose_kg;
    // Pasteur: 51.11 and 49.42 of 105.36 (the sucrose basis).
    assert!(
        (ethanol_share - p[1] / p[0]).abs() < 0.01,
        "{ethanol_share}"
    );
    assert!((co2_share - p[2] / p[0]).abs() < 0.01, "{co2_share}");
    // The water the balance makes or uses is a small part of a mole.
    assert!(s.water.abs() < 0.02, "{}", s.water);
    // Fusel oil is 0.1-0.7 % of the alcohol, rising with temperature.
    let cool = fx::pasteur_split(288.15, &t).unwrap();
    let warm = fx::pasteur_split(303.15, &t).unwrap();
    let share = |x: &fx::Split| x.fusel * t.mm.fusel / (x.ethanol * t.mm.ethanol);
    assert!(share(&cool) < share(&warm));
    assert!((0.001..=0.007).contains(&share(&warm)));
    // Of the ideal two moles of ethanol, about 94-96 % are made.
    assert!((0.93..=0.97).contains(&(s.ethanol / 2.0)), "{}", s.ethanol);
}

#[test]
fn juice_washes_more_sucrose_out_with_more_water_and_conserves() {
    let t = t();
    let roots = fx::root_lot(100.0, "stock", &t).unwrap();
    let dry = fx::extract_juice(&roots, 100.0, 0.0, &t).unwrap();
    let wet = fx::extract_juice(&roots, 100.0, 100.0, &t).unwrap();
    assert!(wet.sucrose_recovery > dry.sucrose_recovery);
    assert!((0.80..0.95).contains(&dry.sucrose_recovery));
    conserved(
        &[&roots],
        &wet.fed_reagent_elements,
        &[&wet.juice, &wet.pulp],
        &t,
    );
    assert_eq!(
        code(fx::extract_juice(&roots, 100.0, -1.0, &t)),
        "water_out_of_range"
    );
    let grain = fx::grain_lot(10.0, "stock", &t).unwrap();
    assert_eq!(
        code(fx::extract_juice(&grain, 5.0, 0.0, &t)),
        "wrong_material"
    );
}

#[test]
fn malt_mash_turns_starch_to_maltose_and_dextrin_and_heat_destroys_diastase() {
    let t = t();
    let grain = fx::grain_lot(20.0, "stock", &t).unwrap();
    let malt = fx::malt_lot(10.0, "stock", &t).unwrap();
    // 55 C rest after a 70 C liquefaction.
    let good =
        fx::saccharify_malt(&grain, 10.0, &malt, 2.0, 40.0, 343.15, 328.15, 2.0, &t).unwrap();
    assert!((good.gelatinised - 1.0).abs() < 1e-12);
    assert!(
        good.converted > 0.5 && good.converted <= 0.80 + 1e-9,
        "{}",
        good.converted
    );
    conserved(
        &[&grain_part(&grain, 10.0, &t), &grain_part(&malt, 2.0, &t)],
        &good.fed_reagent_elements,
        &[&good.mash],
        &t,
    );
    // Rest at 75 C: the diastase is gone and little sugar forms.
    let hot = fx::saccharify_malt(&grain, 10.0, &malt, 2.0, 40.0, 343.15, 348.15, 2.0, &t).unwrap();
    assert!(hot.converted < 0.05 * good.converted, "{}", hot.converted);
    assert!(hot.diastase_active_kg < 1e-3 * good.diastase_active_kg + 1e-12);
    // A liquefaction at 85 C already destroys the enzyme (80 C: complete).
    let scalded =
        fx::saccharify_malt(&grain, 10.0, &malt, 2.0, 40.0, 358.15, 328.15, 2.0, &t).unwrap();
    assert!(scalded.converted < 1e-6);
    // Too little water makes a mash that cannot be stirred.
    assert_eq!(
        code(fx::saccharify_malt(
            &grain, 10.0, &malt, 2.0, 1.0, 343.15, 328.15, 2.0, &t
        )),
        "too_thick"
    );
    // Cold starch is not gelatinised and is not converted.
    let cold =
        fx::saccharify_malt(&grain, 10.0, &malt, 2.0, 40.0, 318.15, 328.15, 2.0, &t).unwrap();
    assert!(cold.gelatinised == 0.0 && cold.maltose_mol == 0.0);
    // The iodine colour follows the chain length.
    let blue = view::run_test(&cold.mash, Test::Iodine, &t).unwrap();
    assert_eq!(blue.verdict, Some(Verdict::IodineBlue));
    let red = view::run_test(&good.mash, Test::Iodine, &t).unwrap();
    assert!(matches!(
        red.verdict,
        Some(Verdict::IodineRedBrown | Verdict::IodineViolet)
    ));
}

fn grain_part(lot: &OrganicLot, kg: f64, t: &Tables) -> OrganicLot {
    fx::take_kg(lot, kg, t).unwrap().0
}

#[test]
fn acid_saccharification_gives_the_measured_yield_and_neutralises() {
    let t = t();
    let grain = fx::grain_lot(20.0, "stock", &t).unwrap();
    // 0.5 % acid in the liquor at 140 C for 1.5 h, chalk equal to the acid.
    let water = 60.0;
    let liquid = 20.0 * 0.12 + water;
    let acid_kg = liquid * 0.005 / (1.0 - 0.005);
    let chalk_kg = acid_kg / t.mm.h2so4 * t.mm.caco3;
    let r = fx::saccharify_acid(&grain, 20.0, acid_kg, water, 413.15, 1.5, chalk_kg, &t).unwrap();
    let range = &t.sourced.acid_saccharification.practice;
    assert!(
        (range[2]..=range[3]).contains(&r.starch_per_100_glucose),
        "{}",
        r.starch_per_100_glucose
    );
    assert!(r.converted > 0.99);
    let sludge = r.sludge.as_ref().unwrap();
    let gas = r.gas.as_ref().unwrap();
    conserved(
        &[&grain_part(&grain, 20.0, &t)],
        &r.fed_reagent_elements,
        &[&r.mash, sludge, gas],
        &t,
    );
    // Neutralised: no sulfuric acid left; the barium test is clear.
    assert!(Content::of(&r.mash).h2so4 < 1e-9);
    assert_eq!(
        view::run_test(&r.mash, Test::MineralAcid, &t)
            .unwrap()
            .verdict,
        Some(Verdict::BariumClear)
    );
    // Without chalk the mash stays acid and the barium test turns.
    let sour = fx::saccharify_acid(&grain, 20.0, acid_kg, water, 413.15, 1.5, 0.0, &t).unwrap();
    assert!(sour.sludge.is_none() && sour.gas.is_none());
    assert_eq!(
        view::run_test(&sour.mash, Test::MineralAcid, &t)
            .unwrap()
            .verdict,
        Some(Verdict::BariumPrecipitate)
    );
    // Fixed acid shows in the titration but not in the volatile acidity.
    let total = view::run_test(&sour.mash, Test::TotalAcid, &t).unwrap();
    let volatile = view::run_test(&sour.mash, Test::VolatileAcid, &t).unwrap();
    assert!(total.readings[0].1 > 1.0);
    assert!(volatile.readings[0].1 < 1e-9);
    // No acid: nothing happens to the starch.
    let none = fx::saccharify_acid(&grain, 20.0, 0.0, water, 413.15, 1.5, 0.0, &t).unwrap();
    assert!(none.glucose_mol == 0.0);
    // Below the pressure cooker's temperatures the run is refused.
    assert_eq!(
        code(fx::saccharify_acid(
            &grain, 20.0, acid_kg, water, 350.0, 1.5, 0.0, &t
        )),
        "temperature_out_of_range"
    );
}

fn sugar_must(glucose_kg: f64, water_kg: f64, t: &Tables) -> OrganicLot {
    solution(
        &[
            (fx::GLUCOSE_RECORD, kg_to_mol(glucose_kg, t.mm.hexose)),
            (fx::WATER_SPECIES, kg_to_mol(water_kg, t.mm.water)),
        ],
        t,
    )
}

#[test]
fn yeast_follows_pasteurs_balance_and_gives_off_the_measured_heat() {
    let t = t();
    let must = solution(
        &[
            (fx::GLUCOSE_RECORD, kg_to_mol(12.0, t.mm.hexose)),
            (fx::WATER_SPECIES, kg_to_mol(88.0, t.mm.water)),
        ],
        &t,
    );
    let r = fx::ferment_alcohol(&must, 100.0, Strain::Brewing1, 300.65, 96.0, &t).unwrap();
    let c = Content::of(&r.beer);
    // Nearly all the sugar is gone and the ethanol is the Pasteur share.
    assert!(c.glucose * t.mm.hexose < 0.3, "{}", c.glucose * t.mm.hexose);
    let gas = Content::of(&r.gas);
    let ethanol_total_kg = (c.ethanol + gas.ethanol) * t.mm.ethanol;
    let share = ethanol_total_kg / (r.hexose_mol * t.mm.hexose);
    assert!((0.47..0.50).contains(&share), "{share}");
    // Alcohol of 5-12 % by mass (the practice range).
    assert!(
        r.ethanol_fraction > 0.05 && r.ethanol_fraction < 0.12,
        "{}",
        r.ethanol_fraction
    );
    assert!(!r.stopped_by_alcohol);
    // Heat: 23.5 kcal per mole of glucose.
    let per_mol = r.heat_kj / r.hexose_mol;
    assert!((per_mol - 23.5 * 4.184).abs() < 0.01);
    // Glycerol, succinic acid, fusel oil and cells are in the beer.
    assert!(c.glycerol > 0.0 && c.succinic > 0.0 && c.fusel > 0.0 && c.cells_kg > 0.0);
    assert!(c.methanol == 0.0, "fermentation makes no methanol");
    conserved(
        &[&grain_part(&must, 100.0, &t)],
        &r.fed_reagent_elements,
        &[&r.beer, &r.gas],
        &t,
    );
}

#[test]
fn strain_temperature_alcohol_limit_and_sugar_kinds_decide_the_result() {
    let t = t();
    let strong = sugar_must(30.0, 70.0, &t);
    let r = fx::ferment_alcohol(&strong, 100.0, Strain::Brewing1, 300.65, 192.0, &t).unwrap();
    // 30 % sugar would give about 15 % alcohol: the yeast stops at its limit.
    assert!(r.stopped_by_alcohol);
    assert!(Content::of(&r.beer).glucose > 0.0);
    assert!(r.ethanol_fraction < 0.135);
    // Above 41 C the zymase has stopped.
    let must = sugar_must(12.0, 88.0, &t);
    let hot = fx::ferment_alcohol(&must, 100.0, Strain::Brewing1, 316.15, 96.0, &t).unwrap();
    assert!(hot.hexose_mol == 0.0);
    // A cold run goes on, only slower.
    let cold = fx::ferment_alcohol(&must, 100.0, Strain::Brewing1, 285.15, 48.0, &t).unwrap();
    let warm = fx::ferment_alcohol(&must, 100.0, Strain::Brewing1, 300.65, 48.0, &t).unwrap();
    assert!(cold.hexose_mol > 0.0 && cold.hexose_mol < warm.hexose_mol);
    // The cold strain beats the standard one at low temperature.
    let cold_strain =
        fx::ferment_alcohol(&must, 100.0, Strain::Brewing2Cold, 285.15, 48.0, &t).unwrap();
    assert!(cold_strain.hexose_mol > cold.hexose_mol);
    // The wild strain ferments the monosaccharides but not sucrose or maltose.
    let sucrose = solution(
        &[
            (fx::SUCROSE_RECORD, kg_to_mol(12.0, t.mm.disaccharide)),
            (fx::WATER_SPECIES, kg_to_mol(88.0, t.mm.water)),
        ],
        &t,
    );
    let wild = fx::ferment_alcohol(
        &sucrose,
        100.0,
        Strain::WildMonosaccharide,
        300.15,
        96.0,
        &t,
    )
    .unwrap();
    assert!(wild.hexose_mol == 0.0);
    let wild_glucose =
        fx::ferment_alcohol(&must, 100.0, Strain::WildMonosaccharide, 300.15, 96.0, &t).unwrap();
    assert!(wild_glucose.hexose_mol > 0.0);
    // The standard strain splits sucrose with water and ferments it.
    let full = fx::ferment_alcohol(&sucrose, 100.0, Strain::Brewing1, 300.65, 120.0, &t).unwrap();
    assert!(full.hexose_mol > 0.0);
    conserved(
        &[&grain_part(&sucrose, 100.0, &t)],
        &full.fed_reagent_elements,
        &[&full.beer, &full.gas],
        &t,
    );
    // Wrong material and range checks.
    let grain = fx::grain_lot(10.0, "stock", &t).unwrap();
    assert_eq!(
        code(fx::ferment_alcohol(
            &grain,
            5.0,
            Strain::Brewing1,
            300.0,
            24.0,
            &t
        )),
        "wrong_material"
    );
    assert_eq!(
        code(fx::ferment_alcohol(
            &must,
            100.0,
            Strain::Brewing1,
            300.0,
            0.0,
            &t
        )),
        "hours_out_of_range"
    );
}

#[test]
fn diastase_left_in_the_mash_finishes_the_dextrin_during_fermentation() {
    let t = t();
    let grain = fx::grain_lot(20.0, "stock", &t).unwrap();
    let malt = fx::malt_lot(10.0, "stock", &t).unwrap();
    // Saccharify cool (diastase kept) or hot (diastase lost), then ferment.
    let kept =
        fx::saccharify_malt(&grain, 10.0, &malt, 2.0, 40.0, 335.15, 326.15, 1.0, &t).unwrap();
    let lost =
        fx::saccharify_malt(&grain, 10.0, &malt, 2.0, 40.0, 335.15, 349.15, 1.0, &t).unwrap();
    let a = fx::ferment_alcohol(&kept.mash, 52.0, Strain::Brewing1, 300.65, 120.0, &t).unwrap();
    let b = fx::ferment_alcohol(&lost.mash, 52.0, Strain::Brewing1, 300.65, 120.0, &t).unwrap();
    assert!(a.hexose_mol > b.hexose_mol);
    assert!(a.ethanol_fraction > b.ethanol_fraction);
}

fn beer(ethanol_kg: f64, water_kg: f64, t: &Tables) -> OrganicLot {
    let mut p = Parts::default();
    p.put(fx::ETHANOL_RECORD, kg_to_mol(ethanol_kg, t.mm.ethanol));
    p.put(fx::WATER_SPECIES, kg_to_mol(water_kg, t.mm.water));
    p.put(fx::GLYCEROL_RECORD, kg_to_mol(0.3, t.mm.glycerol));
    p.into_lot(fx::BEER_RECORD, "test", t).unwrap()
}

#[test]
fn vinegar_by_cask_and_tower_with_loss_air_limits_and_tar() {
    let t = t();
    let liquor = beer(5.0, 95.0, &t);
    // The tower is fast and loses about 6 % of the alcohol as acetaldehyde.
    let tower = fx::ferment_acetic(
        &liquor,
        100.0,
        AceticStrain::FastTower,
        AceticMethod::Tower,
        310.15,
        24.0,
        &t,
    )
    .unwrap();
    assert!(tower.converted > 0.98, "{}", tower.converted);
    let acid = Content::of(&tower.vinegar).acetic * t.mm.acetic;
    let theory = 5.0 / t.mm.ethanol * t.mm.acetic; // 1.304 kg per kg ethanol
    assert!((theory / 5.0 - 1.304).abs() < 0.001);
    assert!((acid / theory - 0.94).abs() < 0.01, "{}", acid / theory);
    assert!(Content::of(&tower.gas).acetaldehyde > 0.0);
    conserved(
        &[&grain_part(&liquor, 100.0, &t)],
        &tower.fed_reagent_elements,
        &[&tower.vinegar, &tower.gas],
        &t,
    );
    assert!(tower.fed_reagent_elements["O"] > 0.0);
    // The cask is slow: after a day it has hardly begun, after two weeks done.
    let day = fx::ferment_acetic(
        &liquor,
        100.0,
        AceticStrain::SlowCask,
        AceticMethod::Cask,
        298.15,
        24.0,
        &t,
    )
    .unwrap();
    let weeks = fx::ferment_acetic(
        &liquor,
        100.0,
        AceticStrain::SlowCask,
        AceticMethod::Cask,
        298.15,
        336.0,
        &t,
    )
    .unwrap();
    assert!(
        day.converted < 0.4 && weeks.converted > 0.90,
        "{} {}",
        day.converted,
        weeks.converted
    );
    let weeks_acid = Content::of(&weeks.vinegar).acetic * t.mm.acetic;
    assert!(weeks_acid / theory > 0.85, "the cask loses little");
    // The slow strain stops at its acid limit (about 6.6 %).
    let strong = beer(9.0, 91.0, &t);
    let limit = fx::ferment_acetic(
        &strong,
        100.0,
        AceticStrain::SlowCask,
        AceticMethod::Cask,
        298.15,
        336.0,
        &t,
    )
    .unwrap();
    assert!(
        limit.acid_fraction < 0.075 && limit.converted < 0.9,
        "{}",
        limit.acid_fraction
    );
    // Too strong a liquor (over 14 %) does not turn at all.
    let too_strong = beer(15.0, 85.0, &t);
    let still = fx::ferment_acetic(
        &too_strong,
        100.0,
        AceticStrain::SlowCask,
        AceticMethod::Cask,
        298.15,
        100.0,
        &t,
    )
    .unwrap();
    assert!(still.converted == 0.0);
    // Wood tar poisons the bacteria even in a small amount.
    let mut p = Parts::of(&liquor);
    p.push_unid(
        chemifacta_core::organic::UnidentifiedComposition::from_unresolved_mass(
            fx::WOOD_TAR_LABEL,
            0.05,
        )
        .unwrap(),
    );
    let tarred = p.into_lot(fx::BEER_RECORD, "test", &t).unwrap();
    let poisoned = fx::ferment_acetic(
        &tarred,
        100.0,
        AceticStrain::FastTower,
        AceticMethod::Tower,
        310.15,
        48.0,
        &t,
    )
    .unwrap();
    assert!(poisoned.poisoned && poisoned.converted == 0.0);
    // A cool tower is slow, a hot one stops.
    let hot = fx::ferment_acetic(
        &liquor,
        100.0,
        AceticStrain::FastTower,
        AceticMethod::Tower,
        325.15,
        48.0,
        &t,
    )
    .unwrap();
    assert!(hot.converted == 0.0);
}

#[test]
fn beer_still_hands_a_clean_spirit_to_the_org1c_still() {
    let t = t();
    let wine = beer(0.4, 3.6, &t);
    let r = fx::strip_beer(&wine, 4.0, &t).unwrap();
    assert!(r.strength > 0.15 && r.strength < 0.45, "{}", r.strength);
    assert_eq!(r.spirit.material, "material.ethanol_water_mixture");
    // Ethanol and water only, and the ORG1c still takes it.
    let c = Content::of(&r.spirit);
    assert!(c.glycerol == 0.0);
    let eq_run = binary::distill(
        &r.spirit,
        &BinaryStillSettings {
            still: StillKind::FractionatingColumn,
            cut_temperatures_k: vec![353.0, 360.0],
            pressure_pa: 101_325.0,
        },
        &t.ledger,
        &t.elements,
    )
    .unwrap();
    assert!(eq_run.receivers.iter().any(|r| r.lot.is_some()));
    // All but a trace of the ethanol went over; the stillage holds the rest.
    let still_c = Content::of(&r.stillage);
    assert!(still_c.ethanol * t.mm.ethanol / t.mass_kg(&r.stillage).unwrap() < 0.001);
    assert!(still_c.glycerol > 0.0);
    conserved(
        &[&grain_part(&wine, 4.0, &t)],
        &BTreeMap::new(),
        &[&r.spirit, &r.stillage],
        &t,
    );
    // Methanol cannot go to the bench still: refused.
    let mut p = Parts::of(&wine);
    p.put(fx::METHANOL_RECORD, 0.5);
    let spoiled = p.into_lot(fx::BEER_RECORD, "test", &t).unwrap();
    assert_eq!(code(fx::strip_beer(&spoiled, 4.0, &t)), "methanol_present");
    let water = beer(0.0, 4.0, &t);
    assert_eq!(code(fx::strip_beer(&water, 4.0, &t)), "no_alcohol");
}

#[test]
fn polarimeter_clerget_and_fehling_find_sucrose_and_invert_sugar() {
    let t = t();
    // 26 g of sucrose in 100 mL gives the normal rotation +66.502 deg (200 mm).
    let kg = 0.026;
    // Make a solution with a known sucrose and read it.
    let must = solution(
        &[
            (fx::SUCROSE_RECORD, kg_to_mol(kg, t.mm.disaccharide)),
            (fx::WATER_SPECIES, kg_to_mol(0.080, t.mm.water)),
        ],
        &t,
    );
    let direct = view::run_test(&must, Test::Polarimeter { inverted: false }, &t).unwrap();
    let alpha = direct.readings[0].1;
    let c = Content::of(&must);
    let ml = 1.0 / 0.0; // placeholder removed below
    let _ = (c, ml);
    // Rotation per g/mL times the tube: sucrose only.
    assert!(alpha > 30.0 && alpha < 45.0, "{alpha}");
    let inv = view::run_test(&must, Test::Polarimeter { inverted: true }, &t).unwrap();
    let alpha_inv = inv.readings[0].1;
    assert!(
        alpha_inv < 0.0,
        "inverted sugar turns the light to the left"
    );
    // Clerget (AO12): S = 100 (P - I) / (142.66 - T/2) in Ventzke degrees; it
    // gives the sucrose of the solution within a few per cent.
    let normal = t.sourced.sugars.rotation[0] * 2.0 * 0.26;
    let to_v = |a: f64| 100.0 * a / normal;
    let clerget = &t.sourced.sugars.analysis_constants;
    let s_v = 100.0 * (to_v(alpha) - to_v(alpha_inv)) / (clerget[0] - clerget[1] * 20.0);
    let g_per_100ml = s_v * 0.26;
    let true_per_100ml = kg * 1000.0 / view_volume_ml(&must, &t) * 100.0;
    assert!(
        (g_per_100ml / true_per_100ml - 1.0).abs() < 0.04,
        "{g_per_100ml} vs {true_per_100ml}"
    );
    // Fehling: sucrose does not reduce; inverted sugar does.
    let none = view::run_test(&must, Test::Fehling { dilution: 1.0 }, &t).unwrap();
    assert_eq!(none.verdict, Some(Verdict::NoReduction));
    // A 2 % glucose solution needs a few mL, a 10x dilution is too weak.
    let glucose = sugar_must(2.0, 98.0, &t);
    let titre = view::run_test(&glucose, Test::Fehling { dilution: 1.0 }, &t)
        .unwrap()
        .readings[0]
        .1;
    assert!((titre - 0.0475 / 0.02).abs() < 0.2, "{titre}");
    assert_eq!(
        code(view::run_test(
            &glucose,
            Test::Fehling { dilution: 100.0 },
            &t
        )),
        "titre_out_of_range"
    );
    // Fructose reduces less per gram, maltose about 0.62 of glucose.
    let fruct = solution(
        &[
            (fx::FRUCTOSE_RECORD, kg_to_mol(2.0, t.mm.hexose)),
            (fx::WATER_SPECIES, kg_to_mol(98.0, t.mm.water)),
        ],
        &t,
    );
    let tf = view::run_test(&fruct, Test::Fehling { dilution: 1.0 }, &t)
        .unwrap()
        .readings[0]
        .1;
    assert!(tf > titre);
    let maltose = solution(
        &[
            (fx::MALTOSE_RECORD, kg_to_mol(2.0, t.mm.disaccharide)),
            (fx::WATER_SPECIES, kg_to_mol(98.0, t.mm.water)),
        ],
        &t,
    );
    let tm = view::run_test(&maltose, Test::Fehling { dilution: 1.0 }, &t)
        .unwrap()
        .readings[0]
        .1;
    assert!((titre / tm - 0.622).abs() < 0.02, "{}", titre / tm);
    // Barfoed: glucose at once, maltose only after long heating, sucrose not.
    assert_eq!(
        view::run_test(&glucose, Test::Barfoed, &t).unwrap().verdict,
        Some(Verdict::BarfoedQuickRed)
    );
    assert_eq!(
        view::run_test(&maltose, Test::Barfoed, &t).unwrap().verdict,
        Some(Verdict::BarfoedSlowRed)
    );
    assert_eq!(
        view::run_test(&must, Test::Barfoed, &t).unwrap().verdict,
        Some(Verdict::BarfoedNone)
    );
}

fn view_volume_ml(lot: &OrganicLot, t: &Tables) -> f64 {
    // The gravity reading and the mass give the volume.
    let sg = view::run_test(lot, Test::Gravity, t).unwrap().readings[0].1;
    t.mass_kg(lot).unwrap() * 1000.0 / (sg * 0.99910)
}

#[test]
fn hydrometer_acid_titration_and_methanol_tests() {
    let t = t();
    // 10 g of glucose in 100 g of solution has the measured gravity 1.0385.
    let glucose = sugar_must(10.0, 90.0, &t);
    let sg = view::run_test(&glucose, Test::Gravity, &t)
        .unwrap()
        .readings[0]
        .1;
    assert!((sg - 1.0385).abs() < 0.0002, "{sg}");
    // The Balling degree of a sucrose-like solution is near its mass percent.
    let balling = view::run_test(&glucose, Test::Gravity, &t)
        .unwrap()
        .readings[1]
        .1;
    assert!((balling - 0.10).abs() < 0.01, "{balling}");
    // Acid: 6 % acetic acid; 2 g of sample: titre 0.06 * 2 / 0.0060 = 20 mL.
    let vinegar = solution(
        &[
            (fx::ACETIC_ACID_RECORD, kg_to_mol(6.0, t.mm.acetic)),
            (fx::WATER_SPECIES, kg_to_mol(94.0, t.mm.water)),
        ],
        &t,
    );
    let total = view::run_test(&vinegar, Test::TotalAcid, &t)
        .unwrap()
        .readings[0]
        .1;
    let expect = 0.06 * 2.0 / t.sourced.sugars.analysis_constants[4];
    assert!((total - expect).abs() < 0.05, "{total} vs {expect}");
    let volatile = view::run_test(&vinegar, Test::VolatileAcid, &t)
        .unwrap()
        .readings[0]
        .1;
    assert!((volatile - total).abs() < 1e-9);
    // Succinic acid is fixed: it counts in the total but not the volatile.
    let mixed = solution(
        &[
            (fx::ACETIC_ACID_RECORD, kg_to_mol(3.0, t.mm.acetic)),
            (fx::SUCCINIC_RECORD, kg_to_mol(1.0, t.mm.succinic)),
            (fx::WATER_SPECIES, kg_to_mol(96.0, t.mm.water)),
        ],
        &t,
    );
    let tot = view::run_test(&mixed, Test::TotalAcid, &t)
        .unwrap()
        .readings[0]
        .1;
    let vol = view::run_test(&mixed, Test::VolatileAcid, &t)
        .unwrap()
        .readings[0]
        .1;
    assert!(tot > vol);
    // The vinegar needs stronger acid than 50 mL of titre: concentrated acid refused.
    let strong = solution(
        &[
            (fx::ACETIC_ACID_RECORD, kg_to_mol(60.0, t.mm.acetic)),
            (fx::WATER_SPECIES, kg_to_mol(40.0, t.mm.water)),
        ],
        &t,
    );
    assert_eq!(
        code(view::run_test(&strong, Test::TotalAcid, &t)),
        "titre_out_of_range"
    );
    // Methanol: clean spirit red, 1 % violet; the refractometer reads lower.
    let spirit = |eth_kg: f64, meth_kg: f64| {
        solution(
            &[
                (fx::ETHANOL_RECORD, kg_to_mol(eth_kg, t.mm.ethanol)),
                (fx::METHANOL_RECORD, kg_to_mol(meth_kg, t.mm.methanol)),
                (fx::WATER_SPECIES, kg_to_mol(80.0, t.mm.water)),
            ],
            &t,
        )
    };
    let clean = spirit(20.0, 0.0);
    assert_eq!(
        view::run_test(&clean, Test::MethanolColour, &t)
            .unwrap()
            .verdict,
        Some(Verdict::MethanolRed)
    );
    assert_eq!(
        view::run_test(&spirit(19.8, 0.2), Test::MethanolColour, &t)
            .unwrap()
            .verdict,
        Some(Verdict::MethanolViolet)
    );
    assert_eq!(
        view::run_test(&spirit(19.98, 0.02), Test::MethanolColour, &t)
            .unwrap()
            .verdict,
        Some(Verdict::MethanolRed)
    );
    // At the measured point (18.38 wt% ethanol) the scale reads 47.2.
    let measured = solution(
        &[
            (fx::ETHANOL_RECORD, kg_to_mol(18.38, t.mm.ethanol)),
            (fx::WATER_SPECIES, kg_to_mol(81.62, t.mm.water)),
        ],
        &t,
    );
    let r = view::run_test(&measured, Test::MethanolRefractometer, &t)
        .unwrap()
        .readings[0];
    assert_eq!(r.0, Reading::RefractometerScale);
    assert!((r.1 - 47.2).abs() < 0.05, "{}", r.1);
    // Methanol of the same strength reads lower: 25.4.
    let meth = solution(
        &[
            (fx::METHANOL_RECORD, kg_to_mol(18.38, t.mm.methanol)),
            (fx::WATER_SPECIES, kg_to_mol(81.62, t.mm.water)),
        ],
        &t,
    );
    let rm = view::run_test(&meth, Test::MethanolRefractometer, &t)
        .unwrap()
        .readings[0]
        .1;
    assert!((rm - 25.4).abs() < 0.05, "{rm}");
    // Tests need a solution: grain is refused.
    let grain = fx::grain_lot(1.0, "stock", &t).unwrap();
    assert_eq!(
        code(view::run_test(&grain, Test::Gravity, &t)),
        "not_a_solution"
    );
}

#[test]
fn pouring_mixes_liquids_but_not_solids_and_wood_spirit_stays_visible() {
    let t = t();
    let wine = beer(0.4, 3.6, &t);
    let spirit = fx::wood_spirit_lot(0.2, "stock", &t).unwrap();
    let mixed = fx::pour_onto(Some(&wine), spirit.clone(), &t).unwrap();
    assert_eq!(mixed.material, fx::BEER_RECORD);
    assert!(Content::of(&mixed).methanol > 0.0);
    // The mixed beer cannot go to the still.
    assert_eq!(code(fx::strip_beer(&mixed, 4.0, &t)), "methanol_present");
    let grain = fx::grain_lot(1.0, "stock", &t).unwrap();
    assert_eq!(code(fx::pour_onto(Some(&wine), grain, &t)), "pour");
    let vinegar = fx::wood_vinegar_lot(1.0, "stock", &t).unwrap();
    assert!(Content::of(&vinegar).tar_kg > 0.0);
    // Wood vinegar and a fermented liquor: the tar stays with it.
    let blend = fx::pour_onto(Some(&wine), vinegar, &t).unwrap();
    assert!(Content::of(&blend).tar_kg > 0.0);
}

#[test]
fn runs_are_deterministic() {
    let t = t();
    let must = sugar_must(12.0, 88.0, &t);
    let a = fx::ferment_alcohol(&must, 100.0, Strain::Brewing1, 300.65, 72.0, &t).unwrap();
    let b = fx::ferment_alcohol(&must, 100.0, Strain::Brewing1, 300.65, 72.0, &t).unwrap();
    assert_eq!(a, b);
    assert_eq!(
        a.beer.save_toml().unwrap(),
        b.beer.save_toml().unwrap(),
        "the same inputs give the same bytes"
    );
}
