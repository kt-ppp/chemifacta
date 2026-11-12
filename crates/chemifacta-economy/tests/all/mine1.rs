//! MINE1 (docs/economy/MINE1.md): mines at surveyed deposits, the regional
//! warehouse, and the procurement order warehouse -> deposit -> merchant.
use chemifacta_economy::{Economy, LedgerCategory, LedgerRegion, regional::*};
use chemifacta_industry::{Material, public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_logistics::NodeId;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::{DepositId, Grams, Mineral, Region};

const SEED: u64 = 0x4348454d;

fn surveyed(region: &mut Region) {
    for report in fully_surveyed_knowledge(region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
}
fn deposit(region: &Region, mineral: Mineral) -> DepositId {
    region
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == mineral)
        .unwrap()
        .id
}
fn game() -> (Region, RegionalIndustry, Economy) {
    let mut region = Region::generate(SEED).unwrap();
    surveyed(&mut region);
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = Economy::new(77).unwrap();
    account
        .credit(LedgerCategory::Sale, 100_000_000, "MINE1 test capital")
        .unwrap();
    (region, runtime, account)
}
fn city(region: &Region) -> NodeId {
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
fn remaining(region: &Region, id: DepositId) -> u64 {
    region
        .truth()
        .deposits()
        .iter()
        .find(|d| d.id == id)
        .unwrap()
        .remaining()
        .unwrap()
        .0
}
fn depot_kg(runtime: &RegionalIndustry, cargo: &str) -> f64 {
    runtime.depot().get(cargo).map_or(0.0, |s| {
        s.entries().values().map(|m| m.0 as f64 / 1e9).sum()
    })
}
fn code(e: RegionalError) -> &'static str {
    match e {
        RegionalError::Mine(r) => r.code(),
        other => panic!("not a mine refusal: {other}"),
    }
}

#[test]
fn quotes_follow_the_mining_method_and_the_sources() {
    let (region, runtime, account) = game();
    let settings = MineSettings::bundled().unwrap();
    // Limestone (open): plant only; 10 t a day = 2 people at 5.506 t.
    let lime = deposit(&region, Mineral::Limestone);
    let q = runtime
        .quote_mine(&region, &account, lime, 10_000_000)
        .unwrap();
    assert_eq!(q.method, MiningMethod::Open);
    assert_eq!(q.material, Material::Limestone);
    assert_eq!(q.crew_count, 2);
    assert_eq!(
        q.construction_silver,
        10 * settings.construction.plant_silver_per_t_per_day
    );
    assert_eq!(q.power_per_day, 0);
    assert_eq!(q.wages_per_day, 200);
    assert!(q.surveyed_grade_ppm > 800_000 && q.product_grams_per_day > 8_000_000);
    // Coal (underground, 25 m): two shafts down to the seam plus the plant;
    // 1 t a day = 2 people at 0.8281 t.
    let coal = deposit(&region, Mineral::Coal);
    let q = runtime
        .quote_mine(&region, &account, coal, 1_000_000)
        .unwrap();
    assert_eq!(q.method, MiningMethod::Underground);
    assert_eq!(q.depth_mm, 25_000);
    assert_eq!(q.crew_count, 2);
    assert_eq!(
        q.construction_silver,
        25 * settings.construction.shaft_pair_silver_per_m
            + settings.construction.plant_silver_per_t_per_day
    );
    // Winding and pumping 25 m: a small but non-zero fuel heat.
    let heat = settings
        .power_heat_gj(MiningMethod::Underground, 25_000, 1_000_000)
        .unwrap();
    assert!(heat > 1e-4 && heat < 1e-1, "{heat}");
    assert_eq!(
        q.upkeep_per_day,
        q.construction_silver * settings.upkeep_per_mille_per_year / 1000 / 365
    );
    // Refusals are codes.
    assert_eq!(
        code(runtime.quote_mine(&region, &account, lime, 0).unwrap_err()),
        "invalid_rate"
    );
    assert_eq!(
        code(
            runtime
                .quote_mine(&region, &account, lime, settings.max_ore_grams_per_day + 1)
                .unwrap_err()
        ),
        "invalid_rate"
    );
    let mut fresh = Region::generate(SEED).unwrap();
    let blind = RegionalIndustry::new(&mut fresh).unwrap();
    assert_eq!(
        code(
            blind
                .quote_mine(&fresh, &account, lime, 1_000_000)
                .unwrap_err()
        ),
        "not_surveyed"
    );
}

#[test]
fn a_mine_digs_the_deposit_into_the_warehouse_and_conserves_mass() {
    let (mut region, mut runtime, mut account) = game();
    let lime = deposit(&region, Mineral::Limestone);
    let before = remaining(&region, lime);
    let funds = account.funds();
    let id = runtime
        .build_mine_in(&region, lime, 20_000_000, &mut account, LedgerRegion::HOME)
        .unwrap();
    let mine = runtime.mines()[&id].clone();
    assert!(id > MINE_ID_BASE);
    assert_eq!(funds - account.funds(), mine.construction_silver);
    assert_eq!(
        code(
            runtime
                .build_mine_in(&region, lime, 1_000_000, &mut account, LedgerRegion::HOME)
                .unwrap_err()
        ),
        "already_mined"
    );
    for _ in 0..12 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
    }
    let mine = &runtime.mines()[&id];
    assert_eq!(mine.mined_grams, 12 * 20_000_000);
    assert_eq!(before - remaining(&region, lime), mine.mined_grams);
    assert_eq!(mine.status(runtime.day() + 1), MineStatus::Running);
    // The CaCO3 of the ore reached the warehouse (some lots may still be on
    // their way, and the handling loss is released on arrival).
    let caco3 = depot_kg(&runtime, "limestone");
    assert!(caco3 > 0.0);
    assert!(caco3 <= 12.0 * 20_000.0);
    let ore = runtime.industrial_ore_extracted();
    assert_eq!(
        ore.total().unwrap().0,
        mine.mined_grams,
        "the mined ore is recorded once"
    );
    // Save and load keep the mine; a save of the same state is the same.
    let bytes = runtime.save_json().unwrap();
    let loaded = RegionalIndustry::load_json(&bytes, &region).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    assert_eq!(loaded.mines(), runtime.mines());
}

#[test]
fn saves_without_mines_keep_their_bytes_and_runs_are_deterministic() {
    let (mut region, mut runtime, mut account) = game();
    let empty = runtime.save_json().unwrap();
    assert!(!String::from_utf8_lossy(&empty).contains("\"mines\""));
    assert!(!String::from_utf8_lossy(&empty).contains("mine_transit"));
    let lime = deposit(&region, Mineral::Limestone);
    runtime
        .build_mine_in(&region, lime, 5_000_000, &mut account, LedgerRegion::HOME)
        .unwrap();
    let mut a = (region.clone(), runtime.clone(), account.clone());
    for _ in 0..5 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        a.1.advance_day(&mut a.0, &mut a.2).unwrap();
    }
    assert_eq!(runtime.save_json().unwrap(), a.1.save_json().unwrap());
    assert_eq!(region.save_json().unwrap(), a.0.save_json().unwrap());
}

#[test]
fn pause_resume_and_rate_change_follow_ops1() {
    let (mut region, mut runtime, mut account) = game();
    let lime = deposit(&region, Mineral::Limestone);
    let id = runtime
        .build_mine_in(&region, lime, 5_000_000, &mut account, LedgerRegion::HOME)
        .unwrap();
    runtime.advance_day(&mut region, &mut account).unwrap();
    assert_eq!(runtime.mines()[&id].mined_grams, 5_000_000);
    runtime.pause_mine(id).unwrap();
    runtime.advance_day(&mut region, &mut account).unwrap();
    assert_eq!(runtime.mines()[&id].mined_grams, 5_000_000);
    assert_eq!(
        runtime.mines()[&id].status(runtime.day() + 1),
        MineStatus::Paused
    );
    let ready = runtime.resume_mine(id).unwrap();
    assert_eq!(ready, runtime.day() + 1 + 3);
    for _ in 0..3 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        assert_eq!(runtime.mines()[&id].mined_grams, 5_000_000);
    }
    runtime.advance_day(&mut region, &mut account).unwrap();
    assert_eq!(runtime.mines()[&id].mined_grams, 10_000_000);
    // A new rate starts after the crew is re-formed; the old one until then.
    let from = runtime.set_mine_rate(id, 12_000_000).unwrap();
    assert_eq!(from, runtime.day() + 1 + 3);
    for _ in 0..3 {
        runtime.advance_day(&mut region, &mut account).unwrap();
    }
    assert_eq!(runtime.mines()[&id].mined_grams, 25_000_000);
    runtime.advance_day(&mut region, &mut account).unwrap();
    assert_eq!(runtime.mines()[&id].mined_grams, 37_000_000);
    assert_eq!(runtime.mines()[&id].crew_count, 3);
    runtime.remove_mine(id).unwrap();
    assert!(runtime.mines().is_empty());
    assert_eq!(code(runtime.pause_mine(id).unwrap_err()), "unknown_mine");
    runtime.advance_day(&mut region, &mut account).unwrap();
    assert!(runtime.conservation_audit(&region).unwrap().balanced);
}

#[test]
fn an_exhausted_deposit_stops_the_mine() {
    let mut region = Region::generate(SEED).unwrap();
    surveyed(&mut region);
    let sulfur = deposit(&region, Mineral::NativeSulfur);
    // Leave 30 t in the deposit before the regional runtime starts.
    let left = remaining(&region, sulfur);
    region
        .extract_ore(sulfur, Grams(left - 30_000_000))
        .unwrap();
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = Economy::new(77).unwrap();
    account
        .credit(LedgerCategory::Sale, 100_000_000, "MINE1 test capital")
        .unwrap();
    let id = runtime
        .build_mine_in(
            &region,
            sulfur,
            20_000_000,
            &mut account,
            LedgerRegion::HOME,
        )
        .unwrap();
    for _ in 0..3 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
    }
    let mine = &runtime.mines()[&id];
    assert_eq!(mine.mined_grams, 30_000_000);
    assert_eq!(remaining(&region, sulfur), 0);
    assert_eq!(mine.reason, Some(MineReason::Exhausted));
    assert_eq!(
        mine.status(runtime.day() + 1),
        MineStatus::Stopped(MineReason::Exhausted)
    );
    assert_eq!(MineReason::Exhausted.code(), "exhausted");
}

#[test]
fn factories_take_the_warehouse_before_the_deposit() {
    let (mut region, mut runtime, mut account) = game();
    let site = city(&region);
    let lime = deposit(&region, Mineral::Limestone);
    let factory = runtime
        .build_design_in(
            &mut region,
            site,
            FactoryDesign::Soda {
                route: SodaRoute::Leblanc,
                settings: SodaSettings::default(),
            },
            FactorySize::Pilot,
            0.25,
            None,
            None,
            &mut account,
            LedgerRegion::HOME,
        )
        .unwrap();
    let supply = |runtime: &RegionalIndustry| {
        runtime
            .factory_feed_supplies(factory)
            .unwrap()
            .into_iter()
            .find(|(_, m, _)| *m == Material::Limestone)
            .unwrap()
            .2
    };
    assert_eq!(supply(&runtime), FeedSupply::Deposit);
    runtime
        .build_mine_in(&region, lime, 50_000_000, &mut account, LedgerRegion::HOME)
        .unwrap();
    let (mut from_depot, mut from_deposit) = (false, false);
    for _ in 0..10 {
        let before = remaining(&region, lime);
        let mined = runtime.mines().values().map(|m| m.mined_grams).sum::<u64>();
        let report = runtime.advance_day(&mut region, &mut account).unwrap();
        let dug = runtime.mines().values().map(|m| m.mined_grams).sum::<u64>() - mined;
        let ordered = report.factories[&factory]
            .feeds
            .iter()
            .find(|f| f.material == Material::Limestone)
            .unwrap()
            .replenishment
            == Replenishment::Procured;
        let drawn = before - remaining(&region, lime);
        // A lot from the deposit draws more than the mine dug; a lot from the
        // warehouse draws nothing from the deposit.
        if ordered && drawn == dug {
            from_depot = true;
        }
        if ordered && drawn > dug {
            assert!(!from_depot, "the deposit served after the warehouse did");
            from_deposit = true;
        }
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
    }
    assert!(
        from_depot,
        "the factory never took the warehouse's limestone"
    );
    let _ = from_deposit;
    assert_eq!(FeedSupply::Depot.code(), "depot");
}
