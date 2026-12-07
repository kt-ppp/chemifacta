//! FERM3: glue and gelatin, tuber starch, salting and pickling.

use chemifacta_core::{
    fermentation::{Tables, works as ferm},
    ledger::Ledger,
    metallurgy::lot::Lot,
    provisions::{
        self as p, ProvisionError, Stock,
        gelatin::{self, Grade},
        preserve::{self, Outcome},
        starch,
        works::{
            GlueRaw, GlueSetting, GlueTarget, PreserveFood, PreserveMethod, PreserveSetting,
            glue_need, preserve_need, run_glue, run_preserving,
        },
    },
};

fn stock(kind: Stock, kg: f64) -> Lot {
    p::stock(kind, kg).unwrap()
}

fn kg(lot: &Lot) -> f64 {
    p::mass_kg(lot).unwrap()
}

fn glue_day(raw: GlueRaw, target: GlueTarget, raw_kg: f64) -> p::works::GlueDay {
    let need = glue_need(raw_kg, raw).unwrap();
    let input = match raw {
        GlueRaw::Hide => stock(Stock::Hide, raw_kg),
        GlueRaw::Bone => stock(Stock::Bone, raw_kg),
    };
    run_glue(
        &input,
        GlueSetting { raw, target },
        &stock(Stock::Lime, need.lime_kg),
        &stock(Stock::HydrochloricAcid, need.hcl_kg / 0.30),
        &stock(Stock::Water, need.water_kg),
    )
    .unwrap()
}

fn tubers(kg: f64) -> Lot {
    ferm::tuber_works_lot(kg, "test", &Tables::builtin().unwrap()).unwrap()
}

fn refused<T: std::fmt::Debug>(r: Result<T, ProvisionError>, code: &str) {
    match r {
        Err(ProvisionError::Refused(c)) => assert_eq!(c, code),
        other => panic!("expected {code}, got {other:?}"),
    }
}

/// Wash, lime, delime and wash again: the stock ready to boil.
fn prepared_hide(kg: f64, days: f64) -> Lot {
    let raw = stock(Stock::Hide, kg);
    let washed = gelatin::wash(&raw, &stock(Stock::Water, 20.0 * kg)).unwrap();
    let limed = gelatin::lime(
        &washed.kept,
        &stock(Stock::Lime, 0.1 * kg),
        &stock(Stock::Water, 3.0 * kg),
        283.15,
        days,
    )
    .unwrap();
    let delimed = gelatin::delime(
        &limed.split.kept,
        &stock(Stock::HydrochloricAcid, 0.2 * kg),
        &stock(Stock::Water, 20.0 * kg),
    )
    .unwrap();
    // A further washing takes out more of the lime salts.
    gelatin::wash(&delimed.kept, &stock(Stock::Water, 20.0 * kg))
        .unwrap()
        .kept
}

fn sheets(liquor: &Lot, filterings: usize) -> Lot {
    let mut clear = liquor.clone();
    for _ in 0..filterings {
        clear = gelatin::clarify(&clear, None).unwrap().kept;
    }
    let jelly = gelatin::evaporate(&clear, 0.30, 328.15).unwrap();
    gelatin::dry(&jelly.kept, 291.15).unwrap().kept
}

#[test]
fn settings_repeat_the_ledger() {
    let ledger = Ledger::builtin().unwrap();
    let s = p::settings().unwrap();
    let values = |id: &str| -> Vec<f64> {
        let property = ledger
            .properties()
            .find(|x| x.id == id)
            .unwrap_or_else(|| panic!("{id}"));
        property.values.clone()
    };
    let x = &s.sourced;
    assert_eq!(values("ferm3.gelatin_analysis"), x.gelatin_analysis);
    assert_eq!(
        values("ferm3.liming"),
        [x.lime_per_stock, x.liming_days[0], x.liming_days[1]]
    );
    assert_eq!(values("ferm3.boil_runs"), x.boil_runs_k);
    assert_eq!(
        values("ferm3.degradation"),
        [x.degradation_per_hour, x.degradation_at_k].concat()
    );
    assert_eq!(values("ferm3.ossein_acid"), x.ossein_acid);
    assert_eq!(values("ferm3.moisture"), x.gelatin_moisture);
    assert_eq!(values("ferm3.jelly_grades"), x.jelly_grades_g);
    assert_eq!(values("ferm3.edible_ash"), [x.edible_ash_max]);
    assert_eq!(values("ferm3.starch_ash"), [x.starch_ash_max]);
    assert_eq!(
        values("ferm3.penetration"),
        [x.penetration_calcium, x.penetration_magnesium]
    );
    assert_eq!(values("ferm3.brine_slowness"), [x.brine_slowness]);
    assert_eq!(values("ferm3.salt_keeps"), x.salt_keeps);
    assert_eq!(values("ferm3.acid_keeps"), [x.acid_keeps]);
}

#[test]
fn heating_destroys_the_jelly_as_the_source_found() {
    // 67 % lost in 12 h at 80 C.
    let k = gelatin::degradation_per_hour(353.15).unwrap();
    assert!((1.0 - (-12.0 * k).exp() - 0.67).abs() < 0.01);
    let cool = gelatin::degradation_per_hour(338.65).unwrap();
    let lost = 1.0 - (-20.0 * cool).exp();
    assert!((0.30..=0.45).contains(&lost), "{lost}");
}

#[test]
fn a_gentle_first_run_of_well_limed_hide_makes_the_best_grade() {
    let ready = prepared_hide(100.0, 60.0);
    let run = gelatin::boil(&ready, &stock(Stock::Water, 250.0), 333.15, 6.0).unwrap();
    assert!(run.heat_j > 0.0);
    let good = gelatin::quality(&sheets(&run.drawn, 2)).unwrap();
    assert_eq!(
        gelatin::grade(&good).unwrap(),
        Grade::Photographic,
        "{good:?}"
    );
    // A hot long run of the same stock gives a weaker glue, but more of it.
    let hot = gelatin::boil(&ready, &stock(Stock::Water, 250.0), 373.15, 2.0).unwrap();
    let glue = gelatin::quality(&sheets(&hot.drawn, 1)).unwrap();
    assert!(glue.jelly_g < good.jelly_g);
    assert_eq!(gelatin::grade(&glue).unwrap(), Grade::Glue, "{glue:?}");
    assert!(kg(&sheets(&hot.drawn, 1)) > kg(&sheets(&run.drawn, 2)));
    // Short liming leaves more mucin in the product.
    let green = gelatin::boil(
        &prepared_hide(100.0, 10.0),
        &stock(Stock::Water, 250.0),
        333.15,
        6.0,
    )
    .unwrap();
    assert!(gelatin::quality(&sheets(&green.drawn, 2)).unwrap().impurity > good.impurity);
}

#[test]
fn bones_give_ossein_and_a_phosphate_manure() {
    let bone = stock(Stock::Bone, 10.0);
    let out = gelatin::demineralise(
        &bone,
        &stock(Stock::HydrochloricAcid, 10.5),
        &stock(Stock::Water, 65.0),
        288.15,
        21.0,
    )
    .unwrap();
    assert!(out.dissolved > 0.9, "{}", out.dissolved);
    assert!(kg(&out.gas) > 0.0);
    let manure = gelatin::precipitate_phosphate(&out.leach, &stock(Stock::Lime, 1.5)).unwrap();
    assert!(kg(&manure.kept) > 2.0);
    refused(
        gelatin::demineralise(
            &bone,
            &stock(Stock::HydrochloricAcid, 10.0),
            &stock(Stock::Water, 1.0),
            288.15,
            10.0,
        ),
        "acid_out_of_range",
    );
}

#[test]
fn works_days_conserve_and_grade() {
    for raw in [GlueRaw::Hide, GlueRaw::Bone] {
        // The works' own audit checks the elements.
        let split = glue_day(raw, GlueTarget::Gelatin, 1000.0);
        assert_eq!(split.products.len(), 2);
        assert_eq!(split.products[0].grade, Grade::Edible, "{raw:?}");
        assert_eq!(split.products[1].grade, Grade::Glue);
        let all = glue_day(raw, GlueTarget::Glue, 1000.0);
        assert_eq!(all.products.len(), 1);
        assert_eq!(all.products[0].grade, Grade::Glue);
        // The hotter glue schedule gets more out of the stock.
        let yielded = |d: &chemifacta_core::provisions::works::GlueDay| -> f64 {
            d.products.iter().map(|x| kg(&x.lot)).sum()
        };
        assert!(yielded(&all) > yielded(&split));
        assert_eq!(all.phosphate.is_some(), raw == GlueRaw::Bone);
        assert!(all.heat_j > 0.0);
        // Twice the charge, twice the product.
        let twice = glue_day(raw, GlueTarget::Glue, 2000.0);
        let ratio = kg(&twice.products[0].lot) / kg(&all.products[0].lot);
        assert!((ratio - 2.0).abs() < 1e-9);
        // Deterministic.
        assert_eq!(all, glue_day(raw, GlueTarget::Glue, 1000.0));
    }
}

#[test]
fn starch_washes_cleaner_with_more_water() {
    let tuber = tubers(100.0);
    let milk = starch::rasp(&tuber, &stock(Stock::Water, 200.0), 0.7).unwrap();
    let make = |washings: u8| {
        let cake =
            starch::settle(&milk.kept, Some(&stock(Stock::Water, 400.0)), 4.0, washings).unwrap();
        starch::dry(&cake.kept, 313.15).unwrap().kept
    };
    let (once, twice) = (make(1), make(2));
    let q = starch::quality(&twice).unwrap();
    assert!(q.remainder < starch::quality(&once).unwrap().remainder);
    assert!(kg(&twice) < kg(&once));
    assert!(!starch::passes(&starch::quality(&once).unwrap()).unwrap());
    assert!(starch::passes(&q).unwrap(), "{q:?}");
    // About 16 % of the tubers as commercial starch (Wiley).
    assert!((14.0..=19.0).contains(&kg(&twice)), "{}", kg(&twice));
    let cake = starch::settle(&milk.kept, None, 4.0, 0).unwrap();
    refused(starch::dry(&cake.kept, 340.0), "starch_pastes");
    refused(starch::settle(&milk.kept, None, 4.0, 2), "not_enough_water");
}

#[test]
fn salting_is_a_race_against_the_decay() {
    let meat = stock(Stock::Meat, 10.0);
    let salt = stock(Stock::CommonSalt, 5.0);
    let water = stock(Stock::Water, 8.0);
    let at = |kind: &Lot, brine: bool, t: f64| {
        preserve::cure(&meat, Some(kind), brine.then_some(&water), 0.05, t, 20.0)
            .unwrap()
            .outcome
    };
    // Taylor's table: brine serves at 73 F but not at 80 F; dry salt at 80 F but not 87 F.
    assert_ne!(at(&salt, true, 296.2), Outcome::Spoiled);
    assert_eq!(at(&salt, true, 299.8), Outcome::Spoiled);
    assert_ne!(at(&salt, false, 299.8), Outcome::Spoiled);
    assert_eq!(at(&salt, false, 303.7), Outcome::Spoiled);
    // Purer salt goes in faster and still serves.
    let pure = stock(Stock::PureSalt, 5.0);
    assert_ne!(at(&pure, false, 303.7), Outcome::Spoiled);
    // Thick pieces spoil at the centre.
    let thick = preserve::cure(&meat, Some(&salt), None, 0.15, 288.15, 40.0).unwrap();
    assert_eq!(thick.outcome, Outcome::Spoiled);
    assert_eq!(thick.food.material, p::SPOILED_MATERIAL);
    // Too little salt, not long enough to tell.
    let weak = preserve::cure(
        &meat,
        Some(&stock(Stock::PureSalt, 0.3)),
        None,
        0.05,
        278.15,
        2.0,
    )
    .unwrap();
    assert_eq!(weak.outcome, Outcome::NotCured);
}

#[test]
fn pickles_need_three_per_cent_acid() {
    let roots = tubers(10.0);
    let run = |vinegar: f64| {
        preserve::cure(
            &roots,
            None,
            Some(&stock(Stock::Vinegar, vinegar)),
            0.03,
            288.15,
            60.0,
        )
        .unwrap()
    };
    assert_eq!(run(2.0).outcome, Outcome::Spoiled);
    assert_eq!(run(30.0).outcome, Outcome::KeepsLong);
    // Water activity of the brines (about 0.93 at 10 % and 0.89 at 15 %).
    assert!((preserve::water_activity(0.10).unwrap() - 0.935).abs() < 0.005);
    assert!((preserve::water_activity(0.15).unwrap() - 0.892).abs() < 0.005);
}

#[test]
fn preserving_works_days_keep() {
    let t = Tables::builtin().unwrap();
    for food in [
        PreserveFood::Meat,
        PreserveFood::Tuber,
        PreserveFood::SweetRoot,
    ] {
        for method in [PreserveMethod::Salt, PreserveMethod::Vinegar] {
            let setting = PreserveSetting { food, method };
            let Ok(need) = preserve_need(100.0, setting) else {
                assert_eq!(food, PreserveFood::Meat);
                continue;
            };
            let input = match food {
                PreserveFood::Meat => stock(Stock::Meat, 100.0),
                PreserveFood::Tuber => tubers(100.0),
                PreserveFood::SweetRoot => ferm::root_works_lot(100.0, "t", &t).unwrap(),
            };
            let salt = (need.salt_kg > 0.0).then(|| stock(Stock::PureSalt, need.salt_kg));
            let liquor = match method {
                PreserveMethod::Salt => {
                    (need.water_kg > 0.0).then(|| stock(Stock::Water, need.water_kg))
                }
                PreserveMethod::Vinegar => Some(stock(Stock::Vinegar, need.acid_kg / 0.06)),
            };
            let day = run_preserving(&input, setting, salt.as_ref(), liquor.as_ref()).unwrap();
            assert_eq!(day.outcome, Outcome::KeepsLong, "{setting:?}");
        }
    }
}

#[test]
fn out_of_range_is_refused() {
    let water = stock(Stock::Water, 10.0);
    let hide = stock(Stock::Hide, 1.0);
    refused(
        gelatin::boil(&hide, &water, 400.0, 1.0),
        "temperature_out_of_range",
    );
    refused(
        gelatin::boil(&hide, &water, f64::NAN, 1.0),
        "temperature_out_of_range",
    );
    refused(
        gelatin::boil(&hide, &water, 350.0, 100.0),
        "hours_out_of_range",
    );
    refused(
        gelatin::lime(&hide, &stock(Stock::Lime, 0.1), &water, 320.0, 30.0),
        "temperature_out_of_range",
    );
    refused(gelatin::boil(&water, &water, 350.0, 1.0), "wrong_material");
    refused(p::stock(Stock::Meat, -1.0), "charge_out_of_range");
    refused(
        preserve::cure(&stock(Stock::Meat, 1.0), None, None, 0.05, 288.15, 10.0),
        "no_preservative",
    );
    refused(
        starch::rasp(&tubers(10.0), &water, 2.0),
        "fineness_out_of_range",
    );
    // A weak, hot-boiled liquor melts in warm air.
    let run = gelatin::boil(&prepared_hide(10.0, 45.0), &water, 373.15, 24.0).unwrap();
    let jelly = gelatin::evaporate(&run.drawn, 0.30, 343.15).unwrap();
    assert!(matches!(
        gelatin::dry(&jelly.kept, 303.15),
        Err(ProvisionError::Refused("jelly_melts" | "will_not_set"))
    ));
}
