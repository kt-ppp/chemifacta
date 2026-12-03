//! FERM1-2 core tests: the three works' batches on warehouse lots, their
//! element balances, the yields against the sources (compared, not fitted),
//! the shipping inspection and determinism.

use chemifacta_core::{
    fermentation::{
        AceticMethod, AceticStrain, ETHANOL_RECORD, FermError, Strain, Tables,
        works::{
            self as w, DistillBase, DistillSetting, Saccharify, VinegarSetting, chemical_kg, lot_kg,
        },
    },
    metallurgy::lot::{Component, Lot},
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

#[test]
fn warehouse_lots_round_trip_with_their_starch_and_mass() {
    let t = t();
    let grain = w::grain_works_lot(1000.0, "test", &t).unwrap();
    assert!((lot_kg(&grain, &t).unwrap() - 1000.0).abs() < 1e-6);
    let back = w::from_works(&grain, "material.starchy_grain", &t).unwrap();
    let c = chemifacta_core::fermentation::Content::of(&back);
    assert!((c.starch_units * t.mm.unit - 650.0).abs() < 1e-6);
    assert!((c.starch_dp - 1500.0).abs() < 1e-6);
    let again = w::to_works(&back, "material.starchy_grain", "test", &t).unwrap();
    assert!((lot_kg(&again, &t).unwrap() - 1000.0).abs() < 1e-6);
}

#[test]
fn malting_respires_part_of_the_starch_and_matches_the_ledgered_malt() {
    let t = t();
    let grain = w::grain_works_lot(1000.0, "test", &t).unwrap();
    let b = w::run_malting(&grain, &t).unwrap();
    let malt_kg = lot_kg(&b.malt, &t).unwrap();
    // 100 kg of grain give 76-78 kg of dry malt (Wiley 1910).
    assert!(malt_kg > 740.0 && malt_kg < 800.0, "malt {malt_kg}");
    let org = w::from_works(&b.malt, "material.malted_grain", &t).unwrap();
    let c = chemifacta_core::fermentation::Content::of(&org);
    assert!((c.diastase_active_kg / malt_kg - 0.010).abs() < 1e-6);
    assert!(b.heat_j > 0.0);
    // The fresh malt lot of FERM1-1 has the same starch share.
    let fresh = chemifacta_core::fermentation::malt_lot(1.0, "x", &t).unwrap();
    let fc = chemifacta_core::fermentation::Content::of(&fresh);
    let share = c.starch_units * t.mm.unit / malt_kg;
    let fresh_share = fc.starch_units * t.mm.unit;
    assert!((share - fresh_share).abs() < 0.01, "{share} {fresh_share}");
}

#[test]
fn the_press_and_the_starch_works_conserve_and_save_freight() {
    let t = t();
    let root = w::root_works_lot(1000.0, "test", &t).unwrap();
    let p = w::run_sugar_press(&root, &t).unwrap();
    let syrup_kg = lot_kg(&p.syrup, &t).unwrap();
    // 140 kg of sucrose, most of it into a 55 % syrup.
    assert!(p.recovery > 0.8 && p.recovery < 1.0);
    assert!(syrup_kg < 400.0 && syrup_kg > 150.0, "syrup {syrup_kg}");
    assert!(p.heat_j > 0.0);
    let tuber = w::tuber_works_lot(1000.0, "test", &t).unwrap();
    let s = w::run_starch_works(&tuber, &t).unwrap();
    let starch_kg = lot_kg(&s.starch, &t).unwrap();
    // 180 kg of starch x 0.85 at 13 % moisture.
    assert!(
        (starch_kg - 180.0 * 0.85 / 0.87).abs() < 1e-6,
        "{starch_kg}"
    );
    assert!(starch_kg < 1000.0 / 4.0);
}

fn setting(base: DistillBase, sacc: Saccharify) -> DistillSetting {
    DistillSetting {
        base,
        saccharify: sacc,
        strain: Strain::Brewing1,
    }
}

#[test]
fn the_distillery_makes_spirit_yeast_and_closes_the_balance() {
    let t = t();
    let grain = w::grain_works_lot(1000.0, "test", &t).unwrap();
    let malt = w::malt_works_lot(100.0, "test", &t).unwrap();
    let s = setting(DistillBase::Grain, Saccharify::Malt);
    let need = w::distill_need(&grain, s, &t).unwrap();
    assert!((need.malt_kg - 100.0).abs() < 1e-6);
    let b = w::run_distillery(&grain, Some(&malt), s, &need, &t).unwrap();
    let ethanol = chemical_kg(&b.spirit, ETHANOL_RECORD, &t).unwrap();
    // 650 kg starch (+ malt's 65) -> about 0.72 kg glucose-equivalent per kg
    // starch x 0.5111: close to 0.34 kg ethanol per kg starch with the
    // dextrin and the by-products left behind.
    let starch = 650.0 + 64.9;
    let yield_ = ethanol / starch;
    assert!(
        yield_ > 0.28 && yield_ < 0.58,
        "ethanol per starch {yield_}"
    );
    assert!(
        b.strength > 0.2 && b.strength < 0.9,
        "strength {}",
        b.strength
    );
    assert!(lot_kg(&b.yeast, &t).unwrap() > 0.0);
    // The pressed yeast is 70 % water.
    let yeast_org = w::from_works(&b.yeast, "material.fermentation_stillage", &t).unwrap();
    let c = chemifacta_core::fermentation::Content::of(&yeast_org);
    let share = c.water * t.mm.water / lot_kg(&b.yeast, &t).unwrap();
    assert!((share - 0.70).abs() < 1e-6);
    assert!(b.heat_j > 0.0 && b.ferment_heat_kj > 0.0);
    assert!(!b.stopped_by_alcohol);
    // Determinism.
    let again = w::run_distillery(&grain, Some(&malt), s, &need, &t).unwrap();
    assert_eq!(b, again);
}

#[test]
fn acid_and_syrup_methods_run_and_the_acid_needs_its_reagents() {
    let t = t();
    let tuber_starch = {
        let tuber = w::tuber_works_lot(1000.0, "test", &t).unwrap();
        w::run_starch_works(&tuber, &t).unwrap().starch
    };
    let s = setting(DistillBase::DriedStarch, Saccharify::Acid);
    let need = w::distill_need(&tuber_starch, s, &t).unwrap();
    assert!(need.h2so4_kg > 0.0 && need.chalk_kg > 0.0 && need.malt_kg == 0.0);
    let b = w::run_distillery(&tuber_starch, None, s, &need, &t).unwrap();
    assert!(b.sludge.is_some());
    assert!(chemical_kg(&b.spirit, ETHANOL_RECORD, &t).unwrap() > 20.0);
    let root = w::root_works_lot(2000.0, "test", &t).unwrap();
    let syrup = w::run_sugar_press(&root, &t).unwrap().syrup;
    let s = setting(DistillBase::Syrup, Saccharify::Malt);
    let need = w::distill_need(&syrup, s, &t).unwrap();
    let b = w::run_distillery(&syrup, None, s, &need, &t).unwrap();
    // Sucrose gives 0.538 kg ethanol per kg in theory; 0.95 of it is made.
    let sugar_kg = 2000.0 * 0.14 * 0.95;
    let ethanol = chemical_kg(&b.spirit, ETHANOL_RECORD, &t).unwrap();
    assert!(
        ethanol > 0.35 * sugar_kg && ethanol < 0.54 * sugar_kg,
        "{ethanol}"
    );
    // No malt, no malt mash.
    let grain = w::grain_works_lot(10.0, "test", &t).unwrap();
    let s = setting(DistillBase::Grain, Saccharify::Malt);
    let need = w::distill_need(&grain, s, &t).unwrap();
    assert_eq!(
        code(w::run_distillery(&grain, None, s, &need, &t)),
        "insufficient_material"
    );
}

#[test]
fn vinegar_comes_from_spirit_and_wood_spirit_is_refused() {
    let t = t();
    let grain = w::grain_works_lot(1000.0, "test", &t).unwrap();
    let malt = w::malt_works_lot(100.0, "test", &t).unwrap();
    let s = setting(DistillBase::Grain, Saccharify::Malt);
    let need = w::distill_need(&grain, s, &t).unwrap();
    let spirit = w::run_distillery(&grain, Some(&malt), s, &need, &t)
        .unwrap()
        .spirit;
    for (strain, method) in [
        (AceticStrain::SlowCask, AceticMethod::Cask),
        (AceticStrain::FastTower, AceticMethod::Tower),
    ] {
        let v = VinegarSetting { strain, method };
        let water = w::vinegar_water(&spirit, v, &t).unwrap();
        let b = w::run_vinegar_works(&spirit, water, v, &t).unwrap();
        assert!(b.converted > 0.9, "{method:?} {}", b.converted);
        assert!(b.acid_fraction > 0.03 && b.acid_fraction < 0.13);
        let acid = chemical_kg(
            &b.vinegar,
            chemifacta_core::fermentation::ACETIC_ACID_RECORD,
            &t,
        )
        .unwrap();
        let ethanol = chemical_kg(&spirit, ETHANOL_RECORD, &t).unwrap();
        // Theory 1.304 kg acid per kg ethanol; the loss is 2 % or 6 %.
        assert!(
            acid / ethanol > 1.0 && acid / ethanol < 1.304,
            "{method:?} acid per ethanol {} converted {}",
            acid / ethanol,
            b.converted
        );
    }
    // Wood spirit mixed in is refused at the inspection and the works.
    let mut dirty = spirit.clone();
    dirty.components.push(Component::Chemical {
        record: chemifacta_core::fermentation::METHANOL_RECORD.into(),
        formula: "CH4O".into(),
        phase: "l".into(),
        mol: 5.0,
    });
    assert_eq!(code(w::inspect_spirit(&dirty, &t)), "methanol_present");
    assert!(w::inspect_spirit(&spirit, &t).is_ok());
    let v = VinegarSetting {
        strain: AceticStrain::FastTower,
        method: AceticMethod::Tower,
    };
    assert_eq!(
        code(w::run_vinegar_works(&dirty, 100.0, v, &t)),
        "methanol_present"
    );
}

#[test]
fn only_strong_spirit_is_a_fire_stock() {
    let t = t();
    let strong = chemifacta_core::organic_still::binary::spirit_lot(
        chemifacta_core::fermentation::SPIRIT_RECORD,
        "x",
        chemifacta_core::organic_still::binary::Spirit {
            ethanol_kg: 40.0,
            water_kg: 60.0,
        },
        &t.ledger,
        &t.elements,
    )
    .unwrap()
    .unwrap();
    let weak = chemifacta_core::organic_still::binary::spirit_lot(
        chemifacta_core::fermentation::SPIRIT_RECORD,
        "x",
        chemifacta_core::organic_still::binary::Spirit {
            ethanol_kg: 10.0,
            water_kg: 90.0,
        },
        &t.ledger,
        &t.elements,
    )
    .unwrap()
    .unwrap();
    let strong = w::to_works(&strong, w::SPIRIT_ITEM, "x", &t).unwrap();
    let weak = w::to_works(&weak, w::SPIRIT_ITEM, "x", &t).unwrap();
    assert!(w::is_fire_stock(&strong, &t).unwrap());
    assert!(!w::is_fire_stock(&weak, &t).unwrap());
    let _: Lot = strong;
}

/// The malt a malting works made (not the ledger's) feeds the distillery, and
/// a day above one bench charge still closes every balance.
#[test]
fn a_works_made_malt_feeds_a_large_distillery_day() {
    let t = t();
    let grain_kg = 20_000.0;
    let sacks = w::grain_works_lot(grain_kg, "test", &t).unwrap();
    assert!((lot_kg(&sacks, &t).unwrap() - grain_kg).abs() < 1e-6);
    let made = w::run_malting(&w::grain_works_lot(2_500.0, "test", &t).unwrap(), &t).unwrap();
    let s = setting(DistillBase::Grain, Saccharify::Malt);
    let need = w::distill_need(&sacks, s, &t).unwrap();
    assert!((need.malt_kg - 2_000.0).abs() < 1e-6, "{need:?}");
    let malt = made
        .malt
        .scaled(need.malt_kg / lot_kg(&made.malt, &t).unwrap());
    let b = w::run_distillery(&sacks, Some(&malt), s, &need, &t).unwrap();
    assert!(chemical_kg(&b.spirit, ETHANOL_RECORD, &t).unwrap() > 1_000.0);
    // The acid method, as the economy runs it.
    let a = setting(DistillBase::Grain, Saccharify::Acid);
    let need = w::distill_need(&sacks, a, &t).unwrap();
    assert!(need.h2so4_kg > 0.0 && need.chalk_kg > 0.0);
    w::run_distillery(&sacks, None, a, &need, &t).unwrap();
}
