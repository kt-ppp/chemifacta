//! SALT1b-2 (docs/process/SALT1b.md, SALT1b-2): the saltworks in the
//! regional economy, salt from own works before the city merchant, the
//! merchant's traditional salt, and the lake at the Environment/region
//! boundary (region 6's liquor and crust).
use chemifacta_economy::{Economy, LedgerCategory, regional::*};
use chemifacta_environment::{Chemical, Phase, Stock};
use chemifacta_industry::{
    Material, Origin, public::PublicScenario, saltworks::SaltworksConditions,
    scenario::fully_surveyed_knowledge,
};
use chemifacta_logistics::NodeId;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::{GenerationConfig, Region, RegionKind};

fn surveyed(region: Region) -> Region {
    let mut region = region;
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
fn account() -> Economy {
    let mut account = Economy::new(91).unwrap();
    account
        .credit(LedgerCategory::Sale, 100_000_000, "SALT1b-2 test capital")
        .unwrap();
    account
}
/// Region 6's generation (data/planet/planet.toml slot 6 differences).
fn plateau(seed: u64) -> Region {
    let config = GenerationConfig {
        kind: RegionKind::AridPlateau,
        floor_elevation_mm: 1_800_000,
        mean_temperature_millikelvin: 284_150,
        annual_precipitation_mm: 120,
        annual_evaporation_mm: 1_800,
        population: Some(12_000),
        ..GenerationConfig::bundled().unwrap()
    };
    surveyed(Region::generate_with(seed, &config).unwrap())
}
fn halite() -> Chemical {
    Chemical::new("NaCl", Phase::Solid).unwrap()
}
fn kg(stock: &Stock) -> f64 {
    stock.total().unwrap().0 as f64 / 1e9
}
fn salt_feed(factory: &Factory) -> &Feed {
    factory
        .feeds
        .iter()
        .find(|f| f.material == Material::Salt)
        .unwrap()
}
fn audit(runtime: &RegionalIndustry, region: &Region) {
    let audit = runtime.conservation_audit(region).unwrap();
    assert!(audit.balanced, "{audit:?}");
}

/// A pilot saltworks on region 1's lake: solar ponds with a washed, dried
/// product. The quote records the pond area and the provisional rating,
/// costs and crew; the works makes salt with its impurities into its
/// warehouse; the save round trip and a second run are identical.
#[test]
fn a_saltworks_makes_impure_salt_from_the_lake_into_its_warehouse() {
    let mut region = surveyed(Region::generate(0x4348454d).unwrap());
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = account();
    let candidate = city_candidate(&region);
    let design = FactoryDesign::Saltworks(SaltworksConditions::improved(0.85));
    let quote = runtime
        .quote_build_design(
            &region,
            candidate,
            design.clone(),
            FactorySize::Pilot,
            1.0,
            None,
            None,
        )
        .unwrap();
    assert_eq!(quote.method, FactoryMethod::Saltworks);
    assert_eq!(quote.method.product(), FactoryProduct::Salt);
    let works = quote.saltworks.clone().unwrap();
    // PILOT factor 1 takes 10 t of brine water a day (saltworks.toml).
    assert_eq!(works.feed_water_kg_per_day, 10_000.0);
    let installation = &works.installation;
    assert!(installation.pond_area_m2 > 1_000.0, "{installation:?}");
    assert!(installation.pan_area_m2 > 0.0 && installation.dryer_area_m2 > 0.0);
    // Ponds at 10 silver/m2 are part of the construction cost.
    assert!(installation.construction_silver as f64 > 10.0 * installation.pond_area_m2);
    assert_eq!(quote.crew_count, installation.crew);
    assert!(quote.crew_count >= 1);
    // The upkeep: 20 per mille of the construction + the floor's 1 silver/m2.
    let expected_upkeep = ((installation.construction_silver as u128 * 20
        + (installation.pond_area_m2 as u128) * 1000)
        / (1000 * 365)) as u64;
    assert_eq!(quote.upkeep_silver_per_day, expected_upkeep);
    // Halite a day, from the brine port's daily lot and its whole brine.
    assert!(
        quote.product_kg_per_day > 100.0,
        "{}",
        quote.product_kg_per_day
    );
    let brine = quote
        .feeds
        .iter()
        .find(|f| f.material == Material::Brine)
        .unwrap();
    assert!(matches!(brine.source.origin, Origin::Lake(_)));
    assert!(
        (brine.daily_stock.water_mass().0 as f64 / 1e9 - 10_000.0).abs() < 1e-3,
        "{}",
        brine.daily_stock.water_mass().0
    );
    assert!(quote.outputs.contains_key("bittern") && quote.outputs.contains_key("product-salt"));

    let start = (region.clone(), runtime.clone(), account.clone());
    let id = runtime
        .build_design_in(
            &mut region,
            candidate,
            design.clone(),
            FactorySize::Pilot,
            1.0,
            None,
            None,
            &mut account,
            chemifacta_economy::LedgerRegion::HOME,
        )
        .unwrap();
    audit(&runtime, &region);
    let exported = runtime.environment().ledger().water_exports.water_mass().0;
    for _ in 0..4 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        audit(&runtime, &region);
    }
    assert!(runtime.factories()[&id].produced_days >= 2);
    let warehouse = &runtime.warehouse()[&id];
    let salt = warehouse.mass(&halite()).0 as f64 / 1e9;
    assert!(salt > 100.0, "{salt}");
    // Impure: the dried product keeps its gypsum and adhering salts.
    assert!(kg(warehouse) > salt);
    // The brine came from the lake: its water left the environment's water
    // (at least two daily lots of 10 t).
    let drawn = runtime.environment().ledger().water_exports.water_mass().0 - exported;
    assert!(drawn as f64 / 1e9 >= 20_000.0, "{drawn}");
    // Save round trip; a second run from the same start is identical.
    let restored = RegionalIndustry::load_json(&runtime.save_json().unwrap(), &region).unwrap();
    assert_eq!(restored, runtime);
    let (mut region2, mut runtime2, mut account2) = start;
    runtime2
        .build_design_in(
            &mut region2,
            candidate,
            design,
            FactorySize::Pilot,
            1.0,
            None,
            None,
            &mut account2,
            chemifacta_economy::LedgerRegion::HOME,
        )
        .unwrap();
    for _ in 0..4 {
        runtime2.advance_day(&mut region2, &mut account2).unwrap();
    }
    assert_eq!(runtime2.save_json().unwrap(), runtime.save_json().unwrap());
    assert_eq!(
        serde_json::to_vec(&account2).unwrap(),
        serde_json::to_vec(&account).unwrap()
    );
}

/// A sulfate works' salt: the city merchant's traditional salt (impure, an
/// external input, 0.25 silver/kg of the wet lot) until a saltworks of the
/// region holds a lot; then its own salt. Production keeps the halite and
/// sends the salt's moisture to the air and the rest to waste.
#[test]
fn a_salt_port_takes_own_salt_before_the_merchant() {
    let mut region = surveyed(Region::generate(0x4348454d).unwrap());
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = account();
    let candidate = city_candidate(&region);
    let sulfate = runtime
        .build_scaled_in(
            &mut region,
            candidate,
            SodaRoute::Leblanc,
            SodaSettings::default(),
            FactorySize::Pilot,
            0.25,
            &mut account,
            chemifacta_economy::LedgerRegion::HOME,
        )
        .unwrap();
    let feed = salt_feed(&runtime.factories()[&sulfate]).clone();
    // The merchant at the city: its lot holds the daily halite and more.
    let merchant = runtime.merchant_salt(&region, None).unwrap().unwrap();
    assert_eq!(merchant.provenance, MERCHANT_SALT_PROVENANCE);
    assert!((3.1..3.3).contains(&merchant.silver_per_kg), "{merchant:?}");
    assert_eq!(feed.source.origin, Origin::Public);
    assert_eq!(feed.silver_per_kg, Some(merchant.silver_per_kg));
    let lot = feed.merchant_lot.clone().unwrap();
    let need = feed.daily_stock.mass(&halite()).0;
    // SALT1b-3: the lot holds the daily NaCl once its adhering liquor's
    // Na+/Cl- count as salt (the sulfate works keeps salt that way).
    assert!(need > 0 && lot.mass(&halite()).0 > 0);
    assert!(kg(&lot) > need as f64 / 1e9 * 1.02, "{lot:?}");
    assert!(
        lot.entries()
            .keys()
            .any(|c| c.formula() != halite().formula()),
        "the traditional salt is impure"
    );
    let supplies = runtime.factory_feed_supplies(sulfate).unwrap();
    assert!(
        supplies
            .iter()
            .any(|(_, m, s)| *m == Material::Salt && *s == FeedSupply::Merchant)
    );
    for _ in 0..3 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        audit(&runtime, &region);
    }
    assert!(runtime.factories()[&sulfate].produced_days >= 1);
    // A saltworks of the region, then its salt is used first.
    let works = runtime
        .build_design_in(
            &mut region,
            candidate,
            FactoryDesign::Saltworks(SaltworksConditions::improved(0.85)),
            FactorySize::Pilot,
            1.0,
            None,
            None,
            &mut account,
            chemifacta_economy::LedgerRegion::HOME,
        )
        .unwrap();
    let mut own = false;
    for _ in 0..8 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        audit(&runtime, &region);
        let supplies = runtime.factory_feed_supplies(sulfate).unwrap();
        own |= supplies.iter().any(|(_, m, s)| {
            *m == Material::Salt && *s == FeedSupply::Warehouse { factory: works }
        });
    }
    assert!(own, "the sulfate works never saw the saltworks' salt");
    // The works' warehouse gave lots away (it holds less than it made).
    let produced = runtime.factories()[&works].produced_days as f64
        * runtime.factories()[&works].product_kg_per_day;
    let held = runtime.warehouse()[&works].mass(&halite()).0 as f64 / 1e9;
    assert!(held < produced - 1.0, "{held} {produced}");
}

/// Region 6 (decision 4): the lake is a saturated liquor over a crust at
/// the boundary. A saltworks on the liquor makes no salt; the merchant sells
/// raked crust.
#[test]
fn region_six_refuses_a_saltworks_and_the_merchant_rakes_the_crust() {
    let mut region = plateau(0x504c4154);
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    let candidate = city_candidate(&region);
    let refused = runtime.quote_build_design(
        &region,
        candidate,
        FactoryDesign::Saltworks(SaltworksConditions::traditional()),
        FactorySize::Pilot,
        1.0,
        None,
        None,
    );
    assert!(matches!(refused, Err(RegionalError::NoSalt)), "{refused:?}");
    // The merchant's salt: raked crust, mostly halite with the crust's
    // sulfates and its adhering liquor (10 % of the crust's mass).
    let merchant = runtime.merchant_salt(&region, None).unwrap().unwrap();
    assert_eq!(merchant.provenance, CRUST_SALT_PROVENANCE);
    let (crust, price) = runtime
        .merchant_salt_lot(&region, None, 1.0)
        .unwrap()
        .unwrap();
    assert_eq!(price, 3.21);
    let total = crust.total().unwrap().0 as f64;
    let halite_share = crust.mass(&halite()).0 as f64 / total;
    assert!((0.5..0.95).contains(&halite_share), "{halite_share}");
    let water = crust.mass(&Chemical::new("H2O", Phase::Liquid).unwrap()).0 as f64 / total;
    assert!(water > 0.0 && water < 0.1, "{water}");
}

/// Regions whose lake gives no traditional salt: no merchant salt without
/// the planet's prices; imported traditional sea salt at the salt price +
/// the merchant's freight with them (decision 3).
#[test]
fn a_fresh_lake_imports_sea_salt_at_the_merchant_freight() {
    let config = GenerationConfig {
        kind: RegionKind::AlluvialPlain,
        floor_elevation_mm: 30_000,
        initial_lake_depth_mm: 8_000,
        mean_temperature_millikelvin: 289_150,
        annual_precipitation_mm: 900,
        annual_evaporation_mm: 1_000,
        runoff_per_mille: 250,
        population: Some(260_000),
        ..GenerationConfig::bundled().unwrap()
    };
    let mut region = surveyed(Region::generate_with(0x41_4c4c, &config).unwrap());
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    assert!(
        runtime
            .merchant_salt_lot(&region, None, 1.0)
            .unwrap()
            .is_none()
    );
    let prices = MerchantPrices::with_import_freight(4.0).unwrap();
    let (lot, price) = runtime
        .merchant_salt_lot(&region, Some(prices), 1.0)
        .unwrap()
        .unwrap();
    assert!((price - 7.21).abs() < 1e-12);
    assert!((lot.mass(&halite()).0 as f64 / 1e9 - 1.0).abs() < 1e-6);
}

fn pre_salt1b2(component: &str) -> Vec<u8> {
    super::perf1::unpack(
        match component {
            "world" => include_bytes!("../fixtures/salt1b2-pre/world-sulfate.json.pf1"),
            "runtime" => include_bytes!("../fixtures/salt1b2-pre/runtime-sulfate.json.pf1"),
            "economy" => include_bytes!("../fixtures/salt1b2-pre/economy-sulfate.json.pf1"),
            _ => panic!("unknown fixture"),
        },
        &[],
    )
}

/// Decision 7, on a real save of commit 112495e (two sulfate works taking
/// pure NaCl at the lake shore, 5 days): the salt ports keep their names,
/// daily halite and held stock, and buy from the city merchant; the lots on
/// their way, the ledger and the material audit hold right after loading;
/// the next days are deterministic (cold restore included).
#[test]
fn a_pre_salt1b2_save_buys_merchant_salt_and_keeps_its_stock() {
    let old: serde_json::Value = serde_json::from_slice(&pre_salt1b2("runtime")).unwrap();
    let region = Region::load_json(&pre_salt1b2("world")).unwrap();
    let account: Economy = serde_json::from_slice(&pre_salt1b2("economy")).unwrap();
    let runtime = RegionalIndustry::load_json(&pre_salt1b2("runtime"), &region).unwrap();
    audit(&runtime, &region);
    let saved: serde_json::Value = serde_json::from_slice(&runtime.save_json().unwrap()).unwrap();
    // Lots on their way and everything owned stay as saved.
    for key in [
        "transit",
        "warehouse",
        "external_inputs",
        "internal_water",
        "process_rounding_ug",
        "initial_mass",
        "environment",
    ] {
        assert_eq!(saved["runtime"][key], old["runtime"][key], "{key}");
    }
    let merchant = city_candidate(&region);
    for (id, f) in runtime.factories() {
        let feed = salt_feed(f);
        let before = old["runtime"]["factories"][id.to_string()]["feeds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["material"] == "Salt")
            .unwrap();
        assert_eq!(feed.port, before["port"].as_str().unwrap());
        // SALT1b-3: the same daily NaCl, now with the merchant salt's
        // impurities and water (its design); the held pure NaCl is kept.
        let old_daily: Stock = serde_json::from_value(before["daily_stock"].clone()).unwrap();
        assert_eq!(
            feed.daily_stock.mass(&halite()).0,
            old_daily.mass(&halite()).0
        );
        assert!(f.salt_feed.is_some());
        let old_stock: Stock = serde_json::from_value(before["stock"].clone()).unwrap();
        assert_eq!(feed.stock.total().unwrap(), old_stock.total().unwrap());
        assert!(matches!(
            before["source"]["origin"],
            serde_json::Value::Object(_)
        ));
        assert_eq!(feed.source.origin, Origin::Public);
        assert_eq!(feed.source.node, merchant);
        let expected_price = runtime
            .merchant_salt(&region, None)
            .unwrap()
            .unwrap()
            .silver_per_kg;
        assert!((3.1..3.3).contains(&expected_price));
        assert_eq!(feed.silver_per_kg, Some(expected_price));
        assert!(kg(feed.merchant_lot.as_ref().unwrap()) > kg(&feed.daily_stock) * 0.99);
        // The other feeds keep their ports, sources and held stock (their
        // daily lots follow the salt's design: SALT1b-3).
        for (other, was) in f
            .feeds
            .iter()
            .zip(
                old["runtime"]["factories"][id.to_string()]["feeds"]
                    .as_array()
                    .unwrap(),
            )
            .filter(|(p, _)| p.material != Material::Salt)
        {
            assert_eq!(other.port, was["port"].as_str().unwrap());
            assert_eq!(serde_json::to_value(&other.source).unwrap(), was["source"]);
            assert_eq!(serde_json::to_value(&other.stock).unwrap(), was["stock"]);
        }
    }
    // The account's commands (its ledger is their replay) are kept.
    let ledger_before = serde_json::to_value(&account).unwrap();
    let run =
        |mut region: Region, mut runtime: RegionalIndustry, mut account: Economy, cold: bool| {
            for day in 0..6 {
                runtime.advance_day(&mut region, &mut account).unwrap();
                audit(&runtime, &region);
                if cold && day == 2 {
                    region = Region::load_json(&region.save_json().unwrap()).unwrap();
                    runtime = RegionalIndustry::load_json(&runtime.save_json().unwrap(), &region)
                        .unwrap();
                }
            }
            (region, runtime, account)
        };
    let (r1, a1, e1) = run(region.clone(), runtime.clone(), account.clone(), false);
    let (r2, a2, e2) = run(region, runtime, account, true);
    assert_eq!(r1.save_json().unwrap(), r2.save_json().unwrap());
    assert_eq!(a1.save_json().unwrap(), a2.save_json().unwrap());
    assert_eq!(
        serde_json::to_vec(&e1).unwrap(),
        serde_json::to_vec(&e2).unwrap()
    );
    // The works kept running; the older commands (the ledger replays them)
    // are untouched and nothing was booked retroactively.
    for f in a1.factories().values() {
        assert!(f.produced_days >= 8, "{}", f.produced_days);
    }
    let after = serde_json::to_value(&e1).unwrap();
    let commands = |v: &serde_json::Value| v["commands"].as_array().unwrap().clone();
    let (b, a) = (commands(&ledger_before), commands(&after));
    assert!(a.len() > b.len());
    assert_eq!(a[..b.len()], b[..]);
}

#[test]
fn wet_traditional_and_dry_saltworks_sell_at_city_market_while_orders_stay_dry() {
    let mut region = surveyed(Region::generate(0x4348454d).unwrap());
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = account();
    let candidate = city_candidate(&region);

    let wet_id = runtime
        .build_design_in(
            &mut region,
            candidate,
            FactoryDesign::Saltworks(SaltworksConditions::traditional()),
            FactorySize::Pilot,
            0.25,
            None,
            None,
            &mut account,
            chemifacta_economy::LedgerRegion::HOME,
        )
        .unwrap();
    let dry_id = runtime
        .build_design_in(
            &mut region,
            candidate,
            FactoryDesign::Saltworks(SaltworksConditions::improved(0.85)),
            FactorySize::Pilot,
            0.25,
            None,
            None,
            &mut account,
            chemifacta_economy::LedgerRegion::HOME,
        )
        .unwrap();
    for _ in 0..4 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        audit(&runtime, &region);
    }

    let wet_lot = runtime.warehouse_vessel(wet_id).unwrap();
    let dry_lot = runtime.warehouse_vessel(dry_id).unwrap();
    assert!(
        wet_lot
            .inventory
            .iter()
            .any(|a| a.formula == "H2O" && a.phase == chemifacta_lab::Phase::Liquid && a.mol > 0.0)
    );
    assert!(
        !dry_lot
            .inventory
            .iter()
            .any(|a| a.formula == "H2O" && a.mol > 0.0)
    );

    let wet_quote = account.market_quote("NaCl", &wet_lot).unwrap();
    let dry_quote = account.market_quote("NaCl", &dry_lot).unwrap();
    assert!(wet_quote.mass_kg.standard_uncertainty > 0.0);
    assert!(wet_quote.purity.standard_uncertainty > 0.0);
    assert!(wet_quote.amount > 0 && dry_quote.amount > 0);

    // Extra liquid water adds zero payment (halite only is valued).
    let mut diluted = wet_lot.clone();
    diluted.inventory.push(chemifacta_lab::ChemicalAmount {
        formula: "H2O".into(),
        phase: chemifacta_lab::Phase::Liquid,
        mol: 5_000.0,
    });
    let diluted_quote = account.market_quote("NaCl", &diluted).unwrap();
    let paid_kg_wet = wet_quote.mass_kg.value * wet_quote.quality_coefficient;
    let paid_kg_diluted = diluted_quote.mass_kg.value * diluted_quote.quality_coefficient;
    assert!((paid_kg_wet - paid_kg_diluted).abs() < wet_quote.mass_kg.maximum_error * 2.0 + 1.0);

    // Pure liquid water without solid NaCl still fails.
    let mut water_only = chemifacta_lab::Vessel::empty(wet_lot.spec.clone());
    water_only.inventory.push(chemifacta_lab::ChemicalAmount {
        formula: "H2O".into(),
        phase: chemifacta_lab::Phase::Liquid,
        mol: 100.0,
    });
    assert!(matches!(
        account.market_quote("NaCl", &water_only),
        Err(chemifacta_economy::EconomyError::Inspection(
            chemifacta_challenge::ChallengeError::NotDrySolid
        ))
    ));

    // Order submission ("bitterness-free salt" challenge / M6) stays strictly dry.
    account.accept_order("salt").unwrap();
    assert!(matches!(
        account.submit_order("salt", &wet_lot),
        Err(chemifacta_economy::EconomyError::Inspection(
            chemifacta_challenge::ChallengeError::NotDrySolid
        ))
    ));

    // Selling both lots and saving/reloading is bit-exact deterministic.
    let mut e1 = account.clone();
    let mut r1 = runtime.clone();
    let wet_sale = e1
        .sell_to_market_with_transport_days("NaCl", &wet_lot, 1)
        .unwrap();
    assert_eq!(wet_sale.quote, wet_quote);
    r1.consume_warehouse(wet_id).unwrap();
    let dry_quote_after = e1.market_quote("NaCl", &dry_lot).unwrap();
    let dry_sale = e1
        .sell_to_market_with_transport_days("NaCl", &dry_lot, 1)
        .unwrap();
    assert_eq!(dry_sale.quote, dry_quote_after);
    r1.consume_warehouse(dry_id).unwrap();
    audit(&r1, &region);

    let saved_e = serde_json::to_vec(&account).unwrap();
    let mut e2: Economy = serde_json::from_slice(&saved_e).unwrap();
    let wet_sale_2 = e2
        .sell_to_market_with_transport_days("NaCl", &wet_lot, 1)
        .unwrap();
    let dry_sale_2 = e2
        .sell_to_market_with_transport_days("NaCl", &dry_lot, 1)
        .unwrap();
    assert_eq!(wet_sale, wet_sale_2);
    assert_eq!(dry_sale, dry_sale_2);
    assert_eq!(
        serde_json::to_vec(&e1).unwrap(),
        serde_json::to_vec(&e2).unwrap()
    );
}
