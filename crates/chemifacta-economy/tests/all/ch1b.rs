//! CH1b (docs/economy/CH1b.md): the lead-chamber works in the regional
//! economy: products by method, own acid before the merchant, the acid
//! market, the merchant's imported nitre, charging the bench and the pilot,
//! and the site comparison from the player's records only.
use chemifacta_economy::{Economy, EconomyConfig, LedgerCategory, regional::*};
use chemifacta_industry::{
    Material, Origin, lead_chamber::RecordedConversion, public::PublicScenario,
    scenario::fully_surveyed_knowledge,
};
use chemifacta_logistics::NodeId;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::Region;

fn surveyed() -> Region {
    let mut region = Region::generate(0x4348454d).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    region
}
fn city_candidate(region: &Region) -> NodeId {
    let topology = PublicScenario::build(region, region.knowledge()).unwrap();
    let city = region.truth().cities()[0].position;
    topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .unwrap()
        .id
}
/// Region 1's merchant freight (data/economy/exports.toml, BAL6 P9).
fn prices() -> MerchantPrices {
    MerchantPrices::with_import_freight(10.026).unwrap()
}
fn game() -> (Region, RegionalIndustry, Economy, NodeId) {
    let mut region = surveyed();
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = Economy::new(77).unwrap();
    account
        .credit(LedgerCategory::Sale, 100_000_000, "CH1b test capital")
        .unwrap();
    let candidate = city_candidate(&region);
    (region, runtime, account, candidate)
}
fn build_acid(
    region: &mut Region,
    runtime: &mut RegionalIndustry,
    account: &mut Economy,
    candidate: NodeId,
    factor: f64,
) -> u64 {
    runtime
        .build_design_in(
            region,
            candidate,
            FactoryDesign::LeadChamber(LeadChamberPilotConditions::default()),
            FactorySize::Pilot,
            factor,
            None,
            Some(prices()),
            account,
            chemifacta_economy::LedgerRegion::HOME,
        )
        .unwrap()
}
fn h2so4_kg(stock: &chemifacta_environment::Stock) -> f64 {
    stock
        .entries()
        .iter()
        .filter(|(c, _)| {
            c.formula()
                == chemifacta_environment::Chemical::new(
                    "H2SO4",
                    chemifacta_environment::Phase::Liquid,
                )
                .unwrap()
                .formula()
        })
        .map(|(_, m)| m.0 as f64 / 1e9)
        .sum()
}
fn total_kg(stock: &chemifacta_environment::Stock) -> f64 {
    stock.entries().values().map(|m| m.0 as f64 / 1e9).sum()
}

#[test]
fn a_lead_chamber_works_makes_acid_from_surveyed_sulfur_and_bought_nitre() {
    let (mut region, mut runtime, mut account, candidate) = game();
    let quote = runtime
        .quote_build_design(
            &region,
            candidate,
            FactoryDesign::LeadChamber(LeadChamberPilotConditions::default()),
            FactorySize::Pilot,
            1.0,
            None,
            Some(prices()),
        )
        .unwrap();
    assert_eq!(quote.method, FactoryMethod::LeadChamber);
    assert_eq!(quote.method.product(), FactoryProduct::SulfuricAcid);
    let design = quote.lead_chamber.unwrap();
    // PILOT factor 1 burns 1,000 kg sulfur a day in 1,200 m3 of chamber.
    assert_eq!(design.sulfur_kg_per_day, 1000.0);
    assert!((design.chamber_volume_m3() - 1200.0).abs() < 1e-9);
    // The default chamber turns all the sulfur into acid (CH1a): ~3,059 kg
    // H2SO4 a day; crew 2 a shift x 3 (BAL6 rule on the sulfur rating).
    assert!(
        (quote.product_kg_per_day - 3059.0).abs() < 1.0,
        "{}",
        quote.product_kg_per_day
    );
    assert_eq!((quote.crew_per_shift, quote.crew_count), (2, 6));
    let mut materials: Vec<_> = quote.feeds.iter().map(|f| f.material).collect();
    materials.sort();
    assert_eq!(
        materials,
        [
            Material::Water,
            Material::SulfuricAcid,
            Material::Sulfur,
            Material::Nitre
        ]
    );
    // Region 1 has no nitratine: the city merchant sells imported nitre at
    // the remote price + freight + margin; the sulfur is the surveyed deposit's.
    let nitre = quote
        .feeds
        .iter()
        .find(|f| f.material == Material::Nitre)
        .unwrap();
    assert_eq!(nitre.source.origin, Origin::Public);
    let price = nitre.silver_per_kg.unwrap();
    assert!((price - (9.8421 + 10.026 + 1.0)).abs() < 1e-9, "{price}");
    let sulfur = quote
        .feeds
        .iter()
        .find(|f| f.material == Material::Sulfur)
        .unwrap();
    assert!(matches!(sulfur.source.origin, Origin::Deposit(_)));
    // No acid of our own yet: the nitre pot's acid is the merchant's.
    assert_eq!(quote.acid_supply, Some(AcidSupply::Merchant));
    // OPS1: upkeep at the lead-chamber rate (67 per mille a year).
    assert_eq!(
        quote.upkeep_silver_per_day,
        quote.construction_silver * 67 / 1000 / 365
    );

    let id = build_acid(&mut region, &mut runtime, &mut account, candidate, 1.0);
    let factory = &runtime.factories()[&id];
    assert_eq!(factory.product(), FactoryProduct::SulfuricAcid);
    assert_eq!(
        factory.construction_silver().unwrap(),
        quote.construction_silver
    );
    let mut produced = 0;
    for _ in 0..12 {
        let report = runtime.advance_day(&mut region, &mut account).unwrap();
        produced += report.produced.len();
    }
    assert!(produced >= 8, "produced {produced} days");
    // The warehouse holds chamber acid (CH1a: ~64.5 % without towers).
    let stock = &runtime.warehouse()[&id];
    let fraction = h2so4_kg(stock) / total_kg(stock);
    assert!((fraction - 0.645).abs() < 0.01, "{fraction}");
    assert!(runtime.conservation_audit(&region).unwrap().balanced);
    // The exit gas reaches M13's air: NO2 downwind, against WHO's 24-hour
    // guideline (25 ug/m3); this default works burns all its SO2.
    let factory = &runtime.factories()[&id];
    let downwind = chemifacta_environment::Point {
        x_m: i64::from(factory.position.x_m) + 1000,
        z_m: i64::from(factory.position.z_m),
    };
    let no2 = runtime.environment().no2_air_indicator(downwind).unwrap();
    assert!(no2.value.unwrap() > 0.0, "{no2:?}");
    assert_eq!(no2.upper_reference, Some(25.0));
    let so2 = runtime.environment().so2_air_indicator(downwind).unwrap();
    assert_eq!(so2.upper_reference, Some(40.0));
    // Save and load keep the works (a soda save has no lead_chamber field).
    let saved = runtime.save_json().unwrap();
    let loaded = RegionalIndustry::load_json(&saved, &region).unwrap();
    assert_eq!(loaded, runtime);
    assert!(
        String::from_utf8(saved)
            .unwrap()
            .contains("\"lead_chamber\"")
    );
}

#[test]
fn acid_ports_take_own_acid_before_the_merchant() {
    let (mut region, mut runtime, mut account, candidate) = game();
    let acid = build_acid(&mut region, &mut runtime, &mut account, candidate, 0.25);
    let sulfate = runtime
        .build_intake_in(
            &mut region,
            candidate,
            SodaRoute::Leblanc,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
            None,
            &mut account,
            chemifacta_economy::LedgerRegion::HOME,
        )
        .unwrap();
    let mut sources = Vec::new();
    for _ in 0..10 {
        let report = runtime.advance_day(&mut region, &mut account).unwrap();
        for (id, day) in &report.factories {
            for feed in &day.feeds {
                if let Some(source) = feed.acid_supply {
                    sources.push((report.day, *id, source));
                }
            }
        }
    }
    // Before any acid is made both buy from the merchant; once the works'
    // warehouse holds a lot, the sulfate works and the nitre pot take it.
    assert!(
        sources.contains(&(2, sulfate, AcidSupply::Merchant))
            || sources.iter().any(|s| s.2 == AcidSupply::Merchant)
    );
    assert!(
        sources
            .iter()
            .any(|s| s.1 == sulfate && s.2 == AcidSupply::Warehouse { factory: acid }),
        "{sources:?}"
    );
    assert!(
        sources
            .iter()
            .any(|s| s.1 == acid && s.2 == AcidSupply::Warehouse { factory: acid }),
        "{sources:?}"
    );
    // The water of the weaker own acid is boiled off as vapour: the audit
    // closes every day (advance_day checks it) and here.
    assert!(runtime.conservation_audit(&region).unwrap().balanced);
    // The acid used is no longer bought: after the switch no 「硫酸」 purchase.
    let switched = sources
        .iter()
        .find(|s| s.1 == sulfate && s.2 != AcidSupply::Merchant)
        .unwrap()
        .0;
    let later_purchases = account
        .player_view()
        .ledger
        .iter()
        .filter(|e| {
            e.day > switched + 1
                && e.category == LedgerCategory::FuelAndRawMaterial
                && e.description == chemifacta_economy::saved::material(Material::SulfuricAcid)
        })
        .count();
    let merchant_after = sources
        .iter()
        .filter(|s| s.0 > switched && s.2 == AcidSupply::Merchant)
        .count();
    assert_eq!(later_purchases, merchant_after);
}

#[test]
fn the_acid_market_prices_h2so4_and_raises_no_orders() {
    let (mut region, mut runtime, mut account, candidate) = game();
    let id = build_acid(&mut region, &mut runtime, &mut account, candidate, 0.25);
    for _ in 0..4 {
        runtime.advance_day(&mut region, &mut account).unwrap();
    }
    let view = account.market_view();
    let acid = view.iter().find(|v| v.component == "H2SO4").unwrap();
    // BAL7b: 0.20 kg a person a year.
    assert!((acid.demand_kg_per_day - acid.population as f64 * 0.2 / 365.0).abs() < 1e-9);
    let mut next = runtime.clone();
    let lot = next.take_warehouse_amount(id, "H2SO4", 100.0).unwrap();
    assert!(
        runtime
            .clone()
            .take_warehouse_amount(id, "Na2CO3", 1.0)
            .is_err()
    );
    let quote = account.market_quote("H2SO4", &lot).unwrap();
    // The buyer pays 84.56 silver per kg of the H2SO4 its assay reads (BAL7b).
    assert!(
        (quote.purity.value - 0.645).abs() < 0.02,
        "{:?}",
        quote.purity
    );
    assert!((quote.mass_kg.value - 100.0).abs() < 0.5);
    assert_eq!(quote.base_price_per_kg, 84.56);
    assert!(quote.amount > 0);
    let sale = account
        .sell_to_market_with_transport_days("H2SO4", &lot, 1)
        .unwrap();
    assert_eq!(sale.quote.amount, quote.amount);
    for _ in 0..60 {
        account.advance_day(0).unwrap();
    }
    assert!(
        account
            .player_view()
            .orders
            .iter()
            .all(|o| o.component != "H2SO4")
    );
    // Replay (load validation) gives the same economy.
    let bytes = serde_json::to_vec(&account).unwrap();
    let loaded: Economy = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(loaded, account);
}

#[test]
fn a_save_before_ch1b_trades_no_acid_but_charges_the_new_reagents() {
    let mut config = EconomyConfig::bundled().unwrap();
    config.market_prices.retain(|p| p.component != "H2SO4");
    config
        .market
        .as_mut()
        .unwrap()
        .products
        .retain(|p| p.component != "H2SO4");
    config
        .reagent_prices
        .retain(|p| p.formula != "S" && p.formula != "NaNO3");
    config
        .operating_prices
        .retain(|p| !["sulfur", "pyrite", "nitre", "sulfuric_acid"].contains(&p.item.as_str()));
    let mut old = Economy::with_config(5, config, Vec::new()).unwrap();
    assert_eq!(old.market_components(), ["NaCl", "Na2CO3"]);
    let vessel = chemifacta_lab::Vessel {
        spec: chemifacta_lab::VesselSpec::beaker(1.0),
        inventory: vec![chemifacta_lab::ChemicalAmount {
            formula: "H2SO4".into(),
            phase: chemifacta_lab::Phase::Liquid,
            mol: 10.0,
        }],
        ..chemifacta_lab::Vessel::empty(chemifacta_lab::VesselSpec::beaker(1.0))
    };
    assert!(old.market_quote("H2SO4", &vessel).is_err());
    // Bench reagents and pilot raw materials added after the save take the
    // bundled prices; the ledger books the amounts, so replay is unchanged.
    let before = old.funds();
    let entries = old
        .charge_sulfuric_reagents(&[
            ("S".into(), 1.0),
            ("NaNO3".into(), 2.0),
            ("NaOH".into(), 0.0),
        ])
        .unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(before - old.funds(), 2 + 9); // ceil(1.00989), ceil(8.36526)
    let pilot = old
        .charge_pilot_materials(&[
            ("S".into(), 311.9),
            ("NaNO3".into(), 9.41),
            ("H2SO4".into(), 3.0),
            ("H2O".into(), 100.0),
        ])
        .unwrap();
    assert_eq!(pilot.len(), 4);
    assert!(
        pilot
            .iter()
            .all(|e| e.category == LedgerCategory::FuelAndRawMaterial)
    );
    assert_eq!(pilot[0].description, "sulfur");
    assert!(
        old.charge_pilot_materials(&[("CaCO3".into(), 1.0)])
            .is_err()
    );
    let bytes = serde_json::to_vec(&old).unwrap();
    let loaded: Economy = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(loaded, old);
}

#[test]
fn site_costs_come_from_the_recorded_conversion_only() {
    let (region, runtime, _account, _candidate) = game();
    let conditions = LeadChamberPilotConditions::default();
    let none = runtime
        .compare_lead_chamber_sites(&region, conditions, FactorySize::Pilot, 1.0, prices(), None)
        .unwrap();
    assert!(!none.sites.is_empty());
    assert!(none.sites.iter().all(|s| s.estimate.is_none()));
    assert!(none.recorded.is_none());
    // A lower recorded conversion costs more sulfur per tonne of acid.
    let at = |c: f64| {
        runtime
            .compare_lead_chamber_sites(
                &region,
                conditions,
                FactorySize::Pilot,
                1.0,
                prices(),
                Some(c),
            )
            .unwrap()
    };
    let full = at(1.0);
    let low = at(0.8);
    assert_eq!(full.recorded.unwrap().1, RecordedConversion::Reproduced);
    assert_eq!(low.recorded.unwrap().1, RecordedConversion::Reproduced);
    let cost = |c: &LeadChamberComparison| {
        let best = c.sites[0].estimate.as_ref().unwrap();
        (
            best.costs["raw:sulfur"],
            best.total_cost_per_t,
            best.nitre_from_merchant,
        )
    };
    let (sulfur_full, total_full, merchant) = cost(&full);
    let (sulfur_low, total_low, _) = cost(&low);
    assert!(merchant, "region 1 buys its nitre");
    assert!(
        (sulfur_low / sulfur_full - 1.0 / 0.8).abs() < 0.01,
        "{sulfur_low} {sulfur_full}"
    );
    assert!(total_low > total_full);
}

#[test]
fn h2so4_reagent_price_matches_formula_weight_and_absent_config_falls_back_to_bundled() {
    let mut config = EconomyConfig::bundled().unwrap();
    let expected = 84.56 * 0.098072 * 5.0;
    let entry = config
        .reagent_prices
        .iter()
        .find(|p| p.formula == "H2SO4")
        .expect("bundled H2SO4 reagent price");
    assert!((entry.silver_per_mol - expected).abs() < 1e-9);

    let mut current = Economy::new(9).unwrap();
    let before = current.funds();
    current.charge_reagent("H2SO4", 1.0).unwrap();
    assert_eq!(before - current.funds(), expected.ceil() as u64);

    // Pre-BAL7b saves lack H2SO4 in saved `config.reagent_prices`: load and fall back cleanly.
    config.reagent_prices.retain(|p| p.formula != "H2SO4");
    let mut legacy_cfg = Economy::with_config(9, config, Vec::new()).unwrap();
    let legacy_before = legacy_cfg.funds();
    legacy_cfg.charge_reagent("H2SO4", 1.0).unwrap();
    assert_eq!(legacy_before - legacy_cfg.funds(), expected.ceil() as u64);
    let saved = serde_json::to_vec(&legacy_cfg).unwrap();
    let reloaded: Economy = serde_json::from_slice(&saved).unwrap();
    assert_eq!(reloaded, legacy_cfg);
}
