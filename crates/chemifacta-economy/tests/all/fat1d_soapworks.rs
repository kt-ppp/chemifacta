use std::collections::BTreeMap;

use chemifacta_economy::{
    Economy, FeedBuyOutcome, Feedstock,
    regional::{
        RegionalIndustry, ShipmentSource,
        works::{COCONUT_OIL, KilnFuel, MUD_SCUM, SOAP, SoapInput, TALLOW, WorksKind, WorksReason},
    },
};
use chemifacta_world::Region;

fn test_economy() -> Economy {
    Economy::new(1).unwrap()
}

fn kiln_fuel() -> KilnFuel {
    KilnFuel::Coal
}

#[test]
fn soap_market_wash_demand_active_content_and_soda_replacement() {
    let mut econ = test_economy();
    econ.set_market_population(30_000).unwrap();
    let base_soda = econ
        .market_view()
        .into_iter()
        .find(|v| v.component == "Na2CO3")
        .unwrap();
    assert_eq!(base_soda.population, 30_000);

    // Start soap market with baseline 40 mg/L hardness in region 1.
    assert!(
        econ.ensure_soap_market(BTreeMap::from([(1, 40.0)]))
            .unwrap()
    );
    let view = econ.soap_market_view(1, 40.0).unwrap().unwrap();
    assert!(view.started);
    // SOAPMKT1a 6 check case: pop 30k -> D0 = 60 t/yr = 164.3836 kg/day; tallow cap = 54 t/yr.
    assert!((view.baseline_wet_kg_per_day * 365.0 - 60_000.0).abs() < 1e-6);
    assert!((view.tallow_annual_cap_kg - 54_000.0).abs() < 1e-6);
    assert!((view.marginal_price_per_kg - 36.0).abs() < 1e-6);

    // Soda ash still clears at P0 in equilibrium.
    let soda_eq = econ
        .market_view()
        .into_iter()
        .find(|v| v.component == "Na2CO3")
        .unwrap();
    assert!((soda_eq.marginal_price_per_kg / base_soda.marginal_price_per_kg - 1.0).abs() < 1e-12);

    // Higher active-content soap fetches higher silver/kg per wash equivalence.
    let q70 = econ.soap_quote_in(1, 50.0, 0.70, 0.304443, 0.0).unwrap();
    let q84 = econ.soap_quote_in(1, 50.0, 0.84, 0.304443, 0.0).unwrap();
    assert!(q84.effective_price_per_kg > q70.effective_price_per_kg * 1.15);
    assert!(q84.marginal_price_per_kg > q70.marginal_price_per_kg * 1.19);

    // Free alkali is recorded without changing sell price (Decision 11).
    let q_alk = econ.soap_quote_in(1, 50.0, 0.70, 0.304443, 0.25).unwrap();
    assert_eq!(q_alk.silver, q70.silver);

    // Hard water raises wet soap needed per wash -> higher demand in kg/day when river hardens,
    // and higher active-content or lighter-chain soap fares better.
    econ.update_soap_hardness(BTreeMap::from([(1, 200.0)]))
        .unwrap();
    let hard_q70 = econ.soap_quote_in(1, 50.0, 0.70, 0.304443, 0.0).unwrap();
    assert!(hard_q70.washes < q70.washes);

    // Selling displaces incumbent soap makers on the next day -> lowers incumbent soda ash purchase!
    econ.sell_soap_in(1, 800.0, 0.70, 0.304443, 0.0, 0).unwrap();
    econ.advance_day(0).unwrap();
    let after_view = econ.soap_market_view(1, 200.0).unwrap().unwrap();
    assert!(after_view.incumbent_utilization_previous_day < 0.5);
    econ.advance_day(0).unwrap();
    let soda_after = econ
        .market_view()
        .into_iter()
        .find(|v| v.component == "Na2CO3")
        .unwrap();
    assert!(
        soda_after.marginal_price_per_kg < soda_eq.marginal_price_per_kg,
        "{} vs {}",
        soda_after.marginal_price_per_kg,
        soda_eq.marginal_price_per_kg
    );
    econ.validate().unwrap();
}

#[test]
fn feedstock_pools_accumulate_after_incumbent_and_standing_buy_orders_execute() {
    let mut econ = test_economy();
    let city2 = chemifacta_economy::CityMarketSettings {
        population: 42_000,
        demand_multipliers: vec![
            chemifacta_economy::DemandMultiplier {
                component: "NaCl".into(),
                multiplier: 1.0,
            },
            chemifacta_economy::DemandMultiplier {
                component: "Na2CO3".into(),
                multiplier: 1.0,
            },
        ],
        maximum_active_orders: None,
        exports: chemifacta_economy::ExportSettings::bundled().unwrap(),
        salt_price_per_kg: Some(2.0),
        sulfuric_acid_price_per_kg: None,
    };
    econ.open_city_market(2, city2).unwrap();
    econ.ensure_soap_market(BTreeMap::from([(1, 30.0), (2, 20.0)]))
        .unwrap();

    // Coconut oil only at port R2 (refused at region 1)
    assert!(
        econ.set_soap_feed_order(1, Feedstock::CoconutOil, 100.0)
            .is_err()
    );
    econ.set_soap_feed_order(2, Feedstock::CoconutOil, 1000.0)
        .unwrap();
    econ.set_soap_feed_order(1, Feedstock::Tallow, 50.0)
        .unwrap();

    // Day 1: R2 net coconut oil < 1000 -> ShortSupply; R1 net tallow ~81 kg -> Bought 50 kg!
    let rep1 = econ.advance_day(0).unwrap();
    assert_eq!(rep1.feedstock_deliveries.len(), 2);
    let r1_v = econ.soap_market_view(1, 30.0).unwrap().unwrap();
    let r2_v = econ.soap_market_view(2, 20.0).unwrap().unwrap();
    assert!(matches!(
        r1_v.last_tallow_buy,
        Some(FeedBuyOutcome::Bought { .. })
    ));
    assert!(matches!(
        r2_v.last_coconut_buy,
        Some(FeedBuyOutcome::ShortSupply { .. })
    ));
    // Verify R2 cap (100 t/yr) - incumbent (40% of ~84 t/yr = ~22.8 t/yr -> ~77.2 t/yr net = ~211 kg/day)
    let r2_coco_bought_kg = rep1
        .feedstock_deliveries
        .iter()
        .find(|d| d.region == 2 && d.feedstock == Feedstock::CoconutOil)
        .unwrap()
        .micrograms as f64
        / 1e9;
    assert!(
        (180.0..=230.0).contains(&r2_coco_bought_kg),
        "{r2_coco_bought_kg}"
    );

    // Save/load round-trip preserves pools and replay determinism
    let json = serde_json::to_string(&econ).unwrap();
    let loaded: Economy = serde_json::from_str(&json).unwrap();
    loaded.validate().unwrap();
    assert_eq!(loaded, econ);
}

#[test]
fn soap_works_quotes_builds_and_reports_missing_materials() {
    let mut region = Region::generate(17).unwrap();
    let mut industry = RegionalIndustry::new(&mut region).unwrap();
    let mut econ = test_economy();

    let pos = chemifacta_industry::public::PublicScenario::build(&region, region.knowledge())
        .map(|s| s.network.nodes()[&s.candidates[0]].position)
        .unwrap();
    let input = SoapInput {
        batch_fat_grams: 1_360_000,
        tallow_percent: 60,
        fuel: kiln_fuel(),
    };
    let q = industry
        .quote_soap_works(&region, &econ, pos, input)
        .unwrap();
    assert_eq!(q.crew_count, 4);
    assert_eq!(q.grams_per_day, 340_000);

    let soap_id = industry
        .build_soap_works_in(&region, pos, input, &mut econ, Default::default())
        .unwrap();
    industry.advance_day(&mut region, &mut econ).unwrap();
    assert_eq!(industry.works()[&soap_id].reason, Some(WorksReason::NoFuel));
    assert!(
        industry
            .shipment_stock(&ShipmentSource::WorksItem { item: SOAP.into() })
            .is_ok()
    );
    let _ = (WorksKind::SoapWorks, TALLOW, COCONUT_OIL, MUD_SCUM);
}

#[test]
fn hard_water_is_named_only_when_it_leaves_no_tallow() {
    let mut econ = test_economy();
    econ.set_market_population(30_000).unwrap();
    econ.ensure_soap_market(BTreeMap::from([(1, 50.0)]))
        .unwrap();
    for _ in 0..10 {
        econ.advance_day(0).unwrap();
    }
    assert_eq!(econ.soap_hard_water_mg_l(1), None);
    // PH1f: a soda works in the town left the river this hard.
    econ.update_soap_hardness(BTreeMap::from([(1, 4700.0)]))
        .unwrap();
    for _ in 0..400 {
        econ.advance_day(0).unwrap();
    }
    assert_eq!(econ.soap_hard_water_mg_l(1), Some(4700.0));
}
