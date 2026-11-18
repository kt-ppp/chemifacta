//! SALT1b-3 (docs/process/SALT1b.md, SALT1b-3): both soda routes on salt as
//! it really comes. A sulfate works is designed for the city merchant's
//! impure salt (its chlorides take acid, its inert solids leave with the
//! residue) and re-solves when its own saltworks' salt arrives; an ammonia
//! works can dissolve bought salt in fresh water instead of taking brine.
use chemifacta_core::brine_purification::PurificationSettings;
use chemifacta_economy::{Economy, LedgerCategory, regional::*};
use chemifacta_environment::{Chemical, Phase, Stock};
use chemifacta_industry::{
    Material, Origin, public::PublicScenario, saltworks::SaltworksConditions,
    scenario::fully_surveyed_knowledge,
};
use chemifacta_logistics::NodeId;
use chemifacta_process::soda::{SaltFeedDesign, SodaRoute, SodaSettings};
use chemifacta_world::Region;
use std::collections::BTreeMap;

fn surveyed() -> Region {
    let mut region = Region::generate(0x4348454d).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    region
}
fn nodes(region: &Region) -> (NodeId, NodeId) {
    let topology = PublicScenario::build(region, region.knowledge()).unwrap();
    let city = region.truth().cities()[0].position;
    let city = topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .unwrap()
        .id;
    (city, *topology.shore_sites.values().next().unwrap())
}
fn account() -> Economy {
    let mut account = Economy::new(93).unwrap();
    account
        .credit(LedgerCategory::Sale, 100_000_000, "SALT1b-3 test capital")
        .unwrap();
    account
}
fn c(formula: &str, phase: Phase) -> Chemical {
    Chemical::new(formula, phase).unwrap()
}
fn audit(runtime: &RegionalIndustry, region: &Region) {
    let audit = runtime.conservation_audit(region).unwrap();
    assert!(audit.balanced, "{audit:?}");
}
fn feed<'a>(f: &'a Factory, port: &str) -> &'a Feed {
    f.feeds.iter().find(|p| p.port == port).unwrap()
}
fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * a.abs().max(b.abs()).max(1e-12)
}

/// The sulfate works buys the merchant's salt: designed for its composition
/// (daily lots with MgCl2, CaSO4 and water), more acid than pure salt for
/// the same NaCl, the inert sulfates in the residue; it runs with the
/// material audit closed, and re-solves for its own saltworks' salt.
#[test]
fn a_sulfate_works_runs_on_the_merchants_salt_then_on_its_own() {
    let mut region = surveyed();
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = account();
    let (city, shore) = nodes(&region);
    let leblanc = |salt: Option<SaltFeedDesign>| FactoryDesign::Soda {
        route: SodaRoute::Leblanc,
        settings: Box::new(SodaSettings {
            salt_feed: salt,
            ..SodaSettings::default()
        }),
    };
    let quote = |runtime: &RegionalIndustry, salt| {
        runtime
            .quote_build_design(
                &region,
                city,
                leblanc(salt),
                FactorySize::Pilot,
                0.25,
                None,
                None,
            )
            .unwrap()
    };
    let merchant = quote(&runtime, None);
    let pure = quote(
        &runtime,
        Some(SaltFeedDesign {
            impurities_kg_per_kg_nacl: BTreeMap::new(),
            water_kg_per_kg_nacl: 0.0,
        }),
    );
    // The design is the merchant's salt's.
    let (lot, _) = runtime
        .merchant_salt_lot(&region, None, 1.0)
        .unwrap()
        .unwrap();
    let expected = sulfate_salt_design(&lot).unwrap();
    let design = merchant.settings.salt_feed.clone().unwrap();
    assert!(close(
        design.water_kg_per_kg_nacl,
        expected.water_kg_per_kg_nacl,
        1e-6
    ));
    for (k, v) in &expected.impurities_kg_per_kg_nacl {
        assert!(close(design.impurities_kg_per_kg_nacl[k], *v, 1e-6), "{k}");
    }
    assert!(design.impurities_kg_per_kg_nacl["MgCl2"] > 0.0);
    let salt = feed_of(&merchant.feeds, "salt-intake:feed");
    for f in ["MgCl2", "CaSO4"] {
        assert!(salt.daily_stock.mass(&c(f, Phase::Solid)).0 > 0, "{f}");
    }
    assert!(salt.daily_stock.mass(&c("H2O", Phase::Liquid)).0 > 0);
    // Same NaCl a day, more acid (its chlorides), sulfates in the residue.
    let halite = c("NaCl", Phase::Solid);
    let nacl = |q: &FactoryQuote| {
        feed_of(&q.feeds, "salt-intake:feed")
            .daily_stock
            .mass(&halite)
            .0
    };
    let acid = |q: &FactoryQuote| {
        feed_of(&q.feeds, "sulfuric-acid-intake:feed")
            .daily_stock
            .mass(&c("H2SO4", Phase::Liquid))
            .0
    };
    assert!(nacl(&merchant).abs_diff(nacl(&pure)) <= 2);
    assert!(acid(&merchant) > acid(&pure));
    let residue = &merchant.outputs["cas-residue"];
    assert!(residue.mass(&c("CaSO4", Phase::Solid)).0 > 0);
    assert!(residue.mass(&c("MgSO4", Phase::Solid)).0 > 0);
    assert!(
        pure.outputs["cas-residue"]
            .mass(&c("MgSO4", Phase::Solid))
            .0
            == 0
    );

    let works = runtime
        .build_design_in(
            &mut region,
            city,
            leblanc(None),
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
    // Every day after the first lots: the merchant's lots cover the whole
    // daily lot, so no trace re-solves the design (and leaves the other
    // ports short) with nothing changed.
    assert_eq!(
        runtime.factories()[&works].salt_feed.as_ref(),
        Some(&design)
    );
    assert!(runtime.factories()[&works].produced_days >= 3);
    // The salt port keeps the merchant's salt as neutral salts and water.
    let held = &feed(&runtime.factories()[&works], "salt-intake:feed").stock;
    assert!(held.mass(&c("Mg^2+", Phase::Aqueous)).0 == 0);
    // Its own saltworks (solar ponds at the shore, washed and dried).
    let saltworks = runtime
        .build_design_in(
            &mut region,
            shore,
            FactoryDesign::Saltworks(SaltworksConditions::improved(0.85)),
            FactorySize::Pilot,
            1.0,
            None,
            None,
            &mut account,
            chemifacta_economy::LedgerRegion::HOME,
        )
        .unwrap();
    let before = runtime.factories()[&works].salt_feed.clone();
    let mut own = false;
    let start = (region.clone(), runtime.clone(), account.clone());
    for _ in 0..10 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        audit(&runtime, &region);
        own |= runtime.factories()[&works].salt_feed != before;
    }
    assert!(own, "the works never re-solved for its own salt");
    assert!(runtime.factories()[&saltworks].produced_days >= 2);
    // The change to its own salt (a re-solve) costs no day.
    assert!(runtime.factories()[&works].produced_days >= 13);
    // Deterministic, and the save round trip is identical.
    let (mut r2, mut i2, mut a2) = start;
    for _ in 0..10 {
        i2.advance_day(&mut r2, &mut a2).unwrap();
    }
    assert_eq!(i2.save_json().unwrap(), runtime.save_json().unwrap());
    let restored = RegionalIndustry::load_json(&runtime.save_json().unwrap(), &region).unwrap();
    assert_eq!(restored, runtime);
}

fn feed_of<'a>(feeds: &'a [Feed], port: &str) -> &'a Feed {
    feeds.iter().find(|p| p.port == port).unwrap()
}

/// An ammonia works can dissolve the merchant's salt in fresh water (the
/// same purification) instead of taking the lake's brine: its salt comes
/// from the city merchant, its water from an intake; it runs with the
/// material audit closed, holding the dissolved ions at the dissolver.
#[test]
fn an_ammonia_works_dissolves_the_merchants_salt() {
    let mut region = surveyed();
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = account();
    let (city, _) = nodes(&region);
    let conditions = PurificationSettings::bundled().unwrap();
    let design = runtime
        .merchant_dissolved_salt_design(&region, conditions, None)
        .unwrap();
    assert!(design.dissolved_salt);
    // Read as a neutral raw brine: Mg and Ca as chlorides, no unpaired ions
    // (the lot's Cl from electroneutrality).
    assert!(design.impurities_kg_per_kg_nacl["MgCl2"] > 0.0);
    assert!(design.impurities_kg_per_kg_nacl["CaCl2"] > 0.0);
    assert!(design.extra_components_kg_per_kg_nacl.is_empty());
    let solvay = |design| FactoryDesign::Soda {
        route: SodaRoute::Solvay,
        settings: Box::new(SodaSettings {
            brine_purification: design,
            ..SodaSettings::default()
        }),
    };
    let dissolving = runtime
        .quote_build_design(
            &region,
            city,
            solvay(Some(design.clone())),
            FactorySize::Pilot,
            0.25,
            None,
            None,
        )
        .unwrap();
    let brine = runtime
        .quote_build_design(
            &region,
            city,
            solvay(None),
            FactorySize::Pilot,
            0.25,
            None,
            None,
        )
        .unwrap();
    assert!(brine.feeds.iter().any(|f| f.material == Material::Brine));
    assert!(
        !dissolving
            .feeds
            .iter()
            .any(|f| f.material == Material::Brine)
    );
    let salt = feed_of(&dissolving.feeds, "salt-dissolver:feed");
    assert_eq!(salt.material, Material::Salt);
    assert_eq!(salt.source.origin, Origin::Public);
    assert!(salt.merchant_lot.is_some());
    let water = feed_of(&dissolving.feeds, "dissolving-water-intake:feed");
    assert_eq!(water.material, Material::Water);
    // The merchant's salt is cleaner than region 1's lake brine.
    let brine_design = brine.settings.brine_purification.clone().unwrap();
    assert!(
        design.impurities_kg_per_kg_nacl["MgCl2"]
            < brine_design.impurities_kg_per_kg_nacl["MgCl2"] / 2.0
    );
    let id = runtime
        .build_design_in(
            &mut region,
            city,
            solvay(Some(design.clone())),
            FactorySize::Pilot,
            0.25,
            None,
            None,
            &mut account,
            chemifacta_economy::LedgerRegion::HOME,
        )
        .unwrap();
    let external = runtime.conservation_audit(&region).unwrap().external_inputs;
    for _ in 0..6 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        audit(&runtime, &region);
    }
    let f = &runtime.factories()[&id];
    // Every day after the first lots, the design kept (the merchant's lots
    // cover the whole daily lot).
    assert_eq!(f.brine_purification.as_ref(), Some(&design));
    assert!(f.produced_days >= 3, "{}", f.produced_days);
    assert!(f.brine_purification.as_ref().unwrap().dissolved_salt);
    // The dissolver holds ions; the merchant's salt came from outside.
    let held = &feed(f, "salt-dissolver:feed").stock;
    assert!(held.mass(&c("NaCl", Phase::Solid)).0 == 0);
    assert!(
        runtime
            .conservation_audit(&region)
            .unwrap()
            .external_inputs
            .0
            > external.0
    );
    let restored = RegionalIndustry::load_json(&runtime.save_json().unwrap(), &region).unwrap();
    assert_eq!(restored, runtime);
}

#[allow(dead_code)]
fn kg(stock: &Stock) -> f64 {
    stock.total().unwrap().0 as f64 / 1e9
}

fn pre_salt1b3(component: &str) -> Vec<u8> {
    super::perf1::unpack(
        match component {
            "world" => include_bytes!("../fixtures/salt1b3-pre/world-salt1b2.json.pf1"),
            "runtime" => include_bytes!("../fixtures/salt1b3-pre/runtime-salt1b2.json.pf1"),
            "economy" => include_bytes!("../fixtures/salt1b3-pre/economy-salt1b2.json.pf1"),
            _ => panic!("unknown fixture"),
        },
        &[],
    )
}

/// A real save of commit 5e8b516 (SALT1b-2: a sulfate works on merchant
/// lots with its own saltworks, 8 days) loads without a compatibility
/// version: the sulfate works adopts the impure-salt design of its merchant
/// lot, keeps its held salt (in the port's form, same mass), its lots on
/// their way and the ledger; the audit closes at once and the next days are
/// deterministic (cold restore included).
#[test]
fn a_salt1b2_save_adopts_the_salt_design_and_keeps_its_stock() {
    let old: serde_json::Value = serde_json::from_slice(&pre_salt1b3("runtime")).unwrap();
    let region = Region::load_json(&pre_salt1b3("world")).unwrap();
    let account: Economy = serde_json::from_slice(&pre_salt1b3("economy")).unwrap();
    let runtime = RegionalIndustry::load_json(&pre_salt1b3("runtime"), &region).unwrap();
    audit(&runtime, &region);
    let saved: serde_json::Value = serde_json::from_slice(&runtime.save_json().unwrap()).unwrap();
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
    let (id, works) = runtime
        .factories()
        .iter()
        .find(|(_, f)| f.method == FactoryMethod::Sulfate)
        .map(|(id, f)| (*id, f.clone()))
        .unwrap();
    let id = &id;
    assert!(old["runtime"]["factories"][id.to_string()]["salt_feed"].is_null());
    let design = works.salt_feed.clone().unwrap();
    let salt = feed(&works, "salt-intake:feed");
    let lot = salt.merchant_lot.clone().unwrap();
    let expected = sulfate_salt_design(&lot).unwrap();
    assert!(close(
        design.water_kg_per_kg_nacl,
        expected.water_kg_per_kg_nacl,
        1e-9
    ));
    let before = old["runtime"]["factories"][id.to_string()]["feeds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["port"] == "salt-intake:feed")
        .unwrap();
    let old_stock: Stock = serde_json::from_value(before["stock"].clone()).unwrap();
    assert_eq!(salt.stock.total().unwrap(), old_stock.total().unwrap());
    assert_eq!(before["silver_per_kg"].as_f64(), Some(0.25));
    let expected_price = runtime
        .merchant_salt(&region, None)
        .unwrap()
        .unwrap()
        .silver_per_kg;
    assert!((3.1..3.3).contains(&expected_price));
    assert_eq!(salt.silver_per_kg, Some(expected_price));
    // The saltworks is as it was saved.
    let (sw, saltworks) = runtime
        .factories()
        .iter()
        .find(|(_, f)| f.method == FactoryMethod::Saltworks)
        .unwrap();
    assert_eq!(
        serde_json::to_value(saltworks).unwrap(),
        old["runtime"]["factories"][sw.to_string()]
    );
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
    let (r1, i1, e1) = run(region.clone(), runtime.clone(), account.clone(), false);
    let (r2, i2, e2) = run(region, runtime, account.clone(), true);
    assert_eq!(r1.save_json().unwrap(), r2.save_json().unwrap());
    assert_eq!(i1.save_json().unwrap(), i2.save_json().unwrap());
    assert_eq!(
        serde_json::to_vec(&e1).unwrap(),
        serde_json::to_vec(&e2).unwrap()
    );
    assert!(
        i1.factories()[id].produced_days
            >= old["runtime"]["factories"][id.to_string()]["produced_days"]
                .as_u64()
                .unwrap()
                + 4
    );
    let commands = |v: &serde_json::Value| v["commands"].as_array().unwrap().clone();
    let (b, a) = (
        commands(&serde_json::to_value(&account).unwrap()),
        commands(&serde_json::to_value(&e1).unwrap()),
    );
    assert!(a.len() > b.len());
    assert_eq!(a[..b.len()], b[..]);
}

/// Decision 1 (A): the site study reads the merchant's salt design. Before a
/// base the region's own lake gives it; once the lake belongs to the runtime
/// (the region's lake is then empty), the runtime's live lake gives the same
/// design on day 0, and the sulfate works' quote takes exactly that design.
#[test]
fn the_site_study_reads_the_merchants_salt_from_the_live_lake() {
    let mut region = surveyed();
    let environment = chemifacta_environment::Environment::from_region(region.truth()).unwrap();
    let before = merchant_salt_feed_design(&environment, &region)
        .unwrap()
        .unwrap();
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    assert!(region.water_is_delegated());
    let live = runtime.merchant_salt_feed_design_now(&region).unwrap();
    assert_eq!(live.as_ref(), Some(&before));
    let (city, _) = nodes(&region);
    let quote = runtime
        .quote_build_design(
            &region,
            city,
            FactoryDesign::Soda {
                route: SodaRoute::Leblanc,
                settings: Box::new(SodaSettings::default()),
            },
            FactorySize::Pilot,
            0.25,
            None,
            None,
        )
        .unwrap();
    assert_eq!(quote.settings.salt_feed, live);
}

/// D1: after a saltworks discharges bittern into the lake, lake water holds
/// trace `MgOH+(aq)`. Building and running an ammonia-soda works on lake brine
/// succeeds with exact material conservation (`audit`).
#[test]
fn d1_ammonia_works_on_lake_brine_succeeds_after_saltworks_runs() {
    let mut region = surveyed();
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = account();
    let (_, shore) = nodes(&region);

    let saltworks = runtime
        .build_design_in(
            &mut region,
            shore,
            FactoryDesign::Saltworks(SaltworksConditions::improved(0.85)),
            FactorySize::Pilot,
            1.0,
            None,
            None,
            &mut account,
            chemifacta_economy::LedgerRegion::HOME,
        )
        .unwrap();
    for _ in 0..90 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        audit(&runtime, &region);
    }
    assert!(runtime.factories()[&saltworks].produced_days > 0);

    let solvay = FactoryDesign::Soda {
        route: SodaRoute::Solvay,
        settings: Box::new(SodaSettings::default()),
    };
    let quote = runtime
        .quote_build_design(
            &region,
            shore,
            solvay.clone(),
            FactorySize::Pilot,
            0.25,
            None,
            None,
        )
        .unwrap();
    let design = quote.settings.brine_purification.clone().unwrap();
    assert!(
        design
            .extra_components_kg_per_kg_nacl
            .keys()
            .any(|k| k == "HMgO^+@aq" || k.contains("MgOH+")),
        "expected MgOH+ trace in lake brine design: {:?}",
        design.extra_components_kg_per_kg_nacl
    );

    let works = runtime
        .build_design_in(
            &mut region,
            shore,
            solvay,
            FactorySize::Pilot,
            0.25,
            None,
            None,
            &mut account,
            chemifacta_economy::LedgerRegion::HOME,
        )
        .unwrap();
    for _ in 0..10 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        audit(&runtime, &region);
    }
    assert!(runtime.factories()[&works].produced_days >= 5);
}
