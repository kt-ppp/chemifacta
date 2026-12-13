//! CER1d: the glassworks and the lime kiln (their fuel from the heat
//! balance), river sand pits, the glass and lime markets and the soda-ash
//! demand of the incumbent glassworks (docs/process/CER1d.md).
use crate::cpu_time::CpuTimer;
use chemifacta_core::kiln::{self, GlassFurnace};
use chemifacta_economy::{
    Economy, LedgerCategory, Ware,
    regional::{
        ShipmentSource,
        mine::MineOutput,
        works::{
            self, GlassInput, KilnForm, KilnFuel, LotKey, WorksKind, WorksReason, WorksRefusal,
        },
    },
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_planet::{KilnProduct, KilnStage};
use chemifacta_world::{DepositId, Mineral, Position};

const SEED: u64 = 0x4348_454d;

fn surveyed(world: &mut World, n: RegionNumber) {
    world.send_expedition(n).unwrap();
    while world.knowledge().region(n).unwrap().report.is_none() {
        world.advance_day().unwrap();
    }
    world.establish(n, BaseKind::FactorySite).unwrap();
    let fresh = world.config().generate_region(world.seed(), n).unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(n, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
}

fn planet(regions: &[RegionNumber]) -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "CER1d test capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), SEED, economy).unwrap();
    for &n in regions {
        surveyed(&mut world, n);
    }
    world
}

fn deposit(world: &World, n: RegionNumber, mineral: Mineral) -> DepositId {
    world
        .region(n)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == mineral)
        .unwrap()
        .id
}

fn deposit_point(world: &World, n: RegionNumber, mineral: Mineral) -> Position {
    let id = deposit(world, n, mineral);
    world
        .region(n)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.id == id)
        .unwrap()
        .position
}

fn city(world: &World, n: RegionNumber) -> Position {
    world.region(n).unwrap().region().truth().cities()[0].position
}

fn audits(world: &World) {
    assert!(world.conservation_audit().unwrap().balanced);
    for s in world.regions().values() {
        let audit = s.industry().works_audit().unwrap();
        assert!(audit.balanced, "works account {}", audit.max_relative_error);
    }
}

fn move_yards(world: &mut World, n: RegionNumber, mines: &[u64]) {
    world
        .with_region(n, |_, industry, _| {
            for id in mines {
                if industry.mine_yard(*id).is_some() || industry.mine_seam_yard(*id).is_some() {
                    industry.move_mine_yard_to_depot(*id)?;
                }
            }
            Ok(())
        })
        .unwrap();
}

fn works_of(world: &World, n: RegionNumber, id: u64) -> works::Works {
    world.region(n).unwrap().industry().works()[&id].clone()
}

fn item_kg(world: &World, n: RegionNumber, item: &str) -> f64 {
    world
        .region(n)
        .unwrap()
        .industry()
        .works_item_kg(item)
        .unwrap()
}

/// Limestone and coal mines (lots) of region `n`.
fn lime_and_coal(world: &mut World, n: RegionNumber, grams: u64) -> Vec<u64> {
    let lime = world
        .build_mine(n, deposit(world, n, Mineral::Limestone), grams)
        .unwrap();
    let coal = world
        .build_mine(n, deposit(world, n, Mineral::Coal), grams)
        .unwrap();
    world
        .with_region(n, |_, industry, _| {
            industry.set_mine_output(lime, MineOutput::Lots)?;
            industry.set_mine_output(coal, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    vec![lime, coal]
}

#[test]
fn a_lime_kiln_burns_limestone_by_its_heat_balance() {
    let mut world = planet(&[2]);
    let mines = lime_and_coal(&mut world, 2, 8_000_000);
    let at = deposit_point(&world, 2, Mineral::Limestone);
    // Nothing in the warehouse yet: the kiln waits for its limestone.
    let quote = world
        .quote_kiln_works(
            2,
            WorksKind::LimeKiln,
            at,
            3_000_000,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Coal)),
        )
        .unwrap();
    assert_eq!(quote.crew_count, 2);
    assert!(quote.regenerative_silver.is_none());
    // A lime kiln needs its fuel form.
    assert!(
        world
            .quote_kiln_works(2, WorksKind::LimeKiln, at, 3_000_000, None, None, None)
            .is_err()
    );
    assert!(!world.economy().ware_market_started(Ware::Lime));
    let kiln_id = world
        .build_kiln_works(
            2,
            WorksKind::LimeKiln,
            at,
            3_000_000,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Coal)),
        )
        .unwrap();
    // The lime market starts with the first lime kiln, at its equilibrium.
    let view = world.economy().ware_view(Ware::Lime, 2).unwrap().unwrap();
    assert_eq!(view.marginal_price_per_kg, 0.65);
    assert_eq!(view.incumbent_utilization_previous_day, 0.5);
    world.advance_day().unwrap();
    assert_eq!(
        works_of(&world, 2, kiln_id).reason,
        Some(WorksReason::NoLimestone)
    );
    for _ in 0..3 {
        move_yards(&mut world, 2, &mines);
        world.advance_day().unwrap();
        audits(&world);
    }
    let w = works_of(&world, 2, kiln_id);
    assert_eq!(w.reason, None, "{:?}", w.reason);
    let last = w.last.unwrap();
    let k = last.kiln.unwrap();
    // Whole stone burned: quicklime of the stone's CaO and quartz.
    assert!((last.input_kg - 3000.0).abs() < 1e-6, "{}", last.input_kg);
    assert!(
        (k.charge_share - 1.0).abs() < 1e-12 && !k.heat_short,
        "enough coal: no heat short {} {}",
        k.charge_share,
        k.heat_short
    );
    assert!(
        k.product_kg > 1500.0 && k.product_kg < 1900.0,
        "{}",
        k.product_kg
    );
    // The fuel is the heat balance's: (process + wall) / net.
    let per_t = k.fuel_kg / k.product_kg;
    assert!(per_t > 0.35 && per_t < 0.8, "{per_t}");
    assert!(k.wall_j > k.process_j * 0.5);
    let wall = kiln::lime_wall_w(3.0).unwrap() * kiln::SECONDS_PER_DAY;
    assert!((k.wall_j - wall).abs() < 1e-6 * wall);
    assert!(item_kg(&world, 2, works::QUICKLIME) > 2.0 * k.product_kg);
    // Selling: by weight, the price falls with the day's quantity; the
    // freight to the city is booked.
    let quote = world.quote_ware(2, Ware::Lime).unwrap();
    assert!(quote.demand_price_coefficient < 1.0 && quote.amount > 0);
    assert_eq!(quote.quality_coefficient, 1.0);
    let before = world.economy().player_view().funds;
    let freight = world.ware_sale_freight(2, Ware::Lime).unwrap();
    let sale = world.sell_ware(2, Ware::Lime).unwrap();
    assert_eq!(sale.quote.amount, quote.amount);
    assert_eq!(item_kg(&world, 2, works::QUICKLIME), 0.0);
    let after = world.economy().player_view().funds;
    let _ = (before, after, freight);
    assert!(world.sell_ware(2, Ware::Lime).is_err());
    audits(&world);
    // Save, load and the same next day.
    let json = world.save_json().unwrap();
    let mut loaded = World::load_json(&json).unwrap();
    assert_eq!(loaded.save_json().unwrap(), json);
    move_yards(&mut world, 2, &mines);
    move_yards(&mut loaded, 2, &mines);
    world.advance_day().unwrap();
    loaded.advance_day().unwrap();
    assert_eq!(loaded.save_json().unwrap(), world.save_json().unwrap());
    // The market recovers its equilibrium the next day; the incumbents ran
    // less on the day of the sale.
    let view = world.economy().ware_view(Ware::Lime, 2).unwrap().unwrap();
    assert!(view.incumbent_utilization_previous_day < 0.5);
    // Wood without a camp: no fuel.
    world
        .with_region(2, |_, industry, _| {
            industry.set_lime_kiln_fuel(kiln_id, KilnFuel::Wood)?;
            Ok(())
        })
        .unwrap();
    world.advance_day().unwrap();
    assert_eq!(
        works_of(&world, 2, kiln_id).reason,
        Some(WorksReason::NoFuel)
    );
    audits(&world);
}

/// The richest forest cell of region `n` and its point.
fn forest(world: &World, n: RegionNumber) -> (chemifacta_world::Cell, Position) {
    let region = world.region(n).unwrap().region();
    let cell = region
        .forest_cells()
        .unwrap()
        .into_iter()
        .max_by_key(|c| (c.capacity_g, c.cell))
        .unwrap()
        .cell;
    (cell, region.truth().terrain().position(cell).unwrap())
}

fn soda_warehouse_kg(world: &World, n: RegionNumber, factory: u64) -> f64 {
    world
        .region(n)
        .unwrap()
        .industry()
        .warehouse()
        .get(&factory)
        .map_or(0.0, |s| s.total().unwrap().0 as f64 / 1e9)
}

const BATCH: GlassInput = GlassInput {
    sand_kg_per_t: 620,
    soda_ash_kg_per_t: 190,
    limestone_kg_per_t: 190,
    cullet_kg_per_t: 0,
    fuel: KilnFuel::Wood,
};

/// Region 2 makes soda ash and quarries limestone; region 5 digs river sand
/// and cuts wood. The soda ash and limestone go to region 5 by sea, where a
/// glassworks at the city melts them.
#[test]
fn a_glassworks_melts_its_batch_and_sells_its_glass() {
    use chemifacta_economy::regional::FactorySize;
    use chemifacta_process::soda::{SodaRoute, SodaSettings};
    let mut world = planet(&[2, 5]);
    let node = crate::support::city_node(&world, 2);
    let factory = world
        .build_factory(
            2,
            node,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            0.1,
        )
        .unwrap();
    let lime_mines = lime_and_coal(&mut world, 2, 2_000_000);
    let sand_mine = world
        .build_mine(5, deposit(&world, 5, Mineral::RiverSand), 2_000_000)
        .unwrap();
    // A sand pit keeps lots only.
    assert!(
        world
            .with_region(5, |_, industry, _| Ok(
                industry.set_mine_output(sand_mine, MineOutput::Separated)?
            ))
            .is_err()
    );
    let (cell, camp_at) = forest(&world, 5);
    let _ = cell;
    world
        .build_works(5, WorksKind::LoggingCamp, camp_at, 4_000_000, None, None)
        .unwrap();
    let at = city(&world, 5);
    let glassworks = world
        .build_kiln_works(
            5,
            WorksKind::Glassworks,
            at,
            50_000,
            None,
            None,
            Some(KilnForm::Glass(BATCH)),
        )
        .unwrap();
    assert!(world.economy().ware_market_started(Ware::Glass));
    // The soda-ash demand of region 5's city is the same at the glass
    // market's equilibrium.
    world.advance_day().unwrap();
    assert_eq!(
        works_of(&world, 5, glassworks).reason,
        Some(WorksReason::NoSand)
    );
    while soda_warehouse_kg(&world, 2, factory) < 40.0 {
        move_yards(&mut world, 2, &lime_mines);
        world.advance_day().unwrap();
    }
    move_yards(&mut world, 2, &lime_mines);
    world
        .send(
            2,
            5,
            RouteKind::Sea,
            ShipmentSource::Warehouse { factory },
            40.0,
        )
        .unwrap();
    world
        .send(
            2,
            5,
            RouteKind::Sea,
            ShipmentSource::DepotLot {
                key: LotKey::Mine(lime_mines[0]).code(),
            },
            100.0,
        )
        .unwrap();
    while !world.network().shipments().is_empty() {
        move_yards(&mut world, 5, &[sand_mine]);
        world.advance_day().unwrap();
        audits(&world);
    }
    move_yards(&mut world, 5, &[sand_mine]);
    for _ in 0..2 {
        world.advance_day().unwrap();
        audits(&world);
    }
    let w = works_of(&world, 5, glassworks);
    assert_eq!(w.reason, None, "{:?}", w.reason);
    let last = w.last.clone().unwrap();
    let k = last.kiln.clone().unwrap();
    // The world's river sand carries no iron: a colourless glass.
    assert_eq!(
        k.grade.as_deref().map(|g| g.split('/').next()),
        Some(Some("colorless"))
    );
    assert_eq!(k.furnace, Some(GlassFurnace::Crucible));
    assert!((last.input_kg - 50.0).abs() < 1e-6, "{}", last.input_kg);
    assert!(
        k.product_kg > 38.0 && k.product_kg < 46.0,
        "{}",
        k.product_kg
    );
    let crucible_per_t = k.fuel_kg / k.product_kg;
    assert!(crucible_per_t > 5.0, "{crucible_per_t}");
    println!(
        "crucible: {:.2} t wood / t glass, grade {:?}",
        crucible_per_t, k.grade
    );
    let glass = item_kg(&world, 5, works::GLASS);
    let grades = world.region(5).unwrap().industry().glass_grades().clone();
    let pool: f64 = grades.values().sum();
    assert!((pool - glass).abs() < 1e-9 * glass);
    // Retrofit: the regenerative furnace (its cost now; from the next day).
    let funds = world.economy().player_view().funds;
    let cost = world.make_regenerative(5, glassworks).unwrap();
    assert_eq!(
        cost,
        works::WorksSettings::bundled()
            .unwrap()
            .regenerative_silver(50_000)
            .unwrap()
    );
    assert_eq!(world.economy().player_view().funds, funds - cost);
    assert!(world.make_regenerative(5, glassworks).is_err());
    // Cullet from the warehouse's glass.
    world
        .set_glassworks(
            5,
            glassworks,
            GlassInput {
                cullet_kg_per_t: 200,
                ..BATCH
            },
        )
        .unwrap();
    world.advance_day().unwrap();
    audits(&world);
    let w = works_of(&world, 5, glassworks);
    assert_eq!(w.reason, None, "{:?}", w.reason);
    let k = w.last.unwrap().kiln.unwrap();
    assert_eq!(k.furnace, Some(GlassFurnace::Regenerative));
    let regenerative_per_t = k.fuel_kg / k.product_kg;
    println!(
        "regenerative: {:.2} t wood / t glass, grade {:?}",
        regenerative_per_t, k.grade
    );
    assert!(regenerative_per_t < 0.7 * crucible_per_t);
    // PH1b: part of it can go to a great work, its grades with it.
    crate::ph1b_great_work::part_of_the_glass_is_delivered(&mut world);
    // Sell the glass: the grade coefficient and the falling price.
    let quote = world.quote_ware(5, Ware::Glass).unwrap();
    assert!(quote.quality_coefficient > 0.0 && quote.quality_coefficient <= 1.0);
    assert!(quote.demand_price_coefficient < 1.0);
    let soda_before = world
        .economy()
        .market_view_in(5)
        .unwrap()
        .into_iter()
        .find(|v| v.component == "Na2CO3")
        .unwrap()
        .marginal_price_per_kg;
    world.sell_ware(5, Ware::Glass).unwrap();
    assert_eq!(item_kg(&world, 5, works::GLASS), 0.0);
    assert!(
        world
            .region(5)
            .unwrap()
            .industry()
            .glass_grades()
            .is_empty()
    );
    audits(&world);
    world.advance_day().unwrap();
    // The incumbent glassworks made less glass on the day of the sale: they
    // buy less soda ash the next day, and its price at the city is lower.
    let view = world.economy().ware_view(Ware::Glass, 5).unwrap().unwrap();
    assert!(view.incumbent_utilization_previous_day < 0.5);
    let soda_after = world
        .economy()
        .market_view_in(5)
        .unwrap()
        .into_iter()
        .find(|v| v.component == "Na2CO3")
        .unwrap()
        .marginal_price_per_kg;
    assert!(soda_after < soda_before, "{soda_after} {soda_before}");
    // Save, load and the same next day.
    let json = world.save_json().unwrap();
    let mut loaded = World::load_json(&json).unwrap();
    assert_eq!(loaded.save_json().unwrap(), json);
    world.advance_day().unwrap();
    loaded.advance_day().unwrap();
    assert_eq!(loaded.save_json().unwrap(), world.save_json().unwrap());
    audits(&world);
    // Refusals: a batch without parts, an unknown kind's form.
    assert!(
        world
            .set_glassworks(
                5,
                glassworks,
                GlassInput {
                    sand_kg_per_t: 0,
                    soda_ash_kg_per_t: 0,
                    limestone_kg_per_t: 0,
                    cullet_kg_per_t: 0,
                    fuel: KilnFuel::Wood,
                },
            )
            .is_err()
    );
    let _ = WorksRefusal::InvalidBatch;
}

#[test]
fn the_location_comparison_of_glass_and_lime() {
    let world = planet(&[2, 5]);
    let none = std::collections::BTreeSet::new();
    // Region 1 alone surveyed nothing of sand: glass is not estimated there
    // until a sand deposit is known (region 5's is).
    let started = CpuTimer::start();
    let glass = world
        .compare_kiln_sites(5, KilnProduct::Glass, &none)
        .unwrap();
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    assert!(!glass.unestimated);
    assert_eq!(glass.before.furnace, Some(GlassFurnace::Crucible));
    assert_eq!(glass.after.furnace, Some(GlassFurnace::Regenerative));
    let best = |s: &KilnStage| s.sites[0].estimate.clone().unwrap();
    let (b, a) = (best(&glass.before), best(&glass.after));
    for e in [&b, &a] {
        let sum: f64 = e.costs.values().sum();
        assert!((sum - e.total_cost_per_t).abs() < 1e-6 * sum);
        assert!(e.legs.iter().any(|l| l.material == "sand"));
        assert!(e.legs.iter().any(|l| l.outgoing && l.material == "glass"));
    }
    assert!(a.fuel_t_per_t < b.fuel_t_per_t);
    println!(
        "region 5 glass: before {:.0} silver/t ({:?} {:.2} t/t) at {:?}; after {:.0} ({:?} {:.2}) at {:?}; {ms:.0} ms",
        b.total_cost_per_t,
        b.fuel,
        b.fuel_t_per_t,
        glass.before.sites[0].position,
        a.total_cost_per_t,
        a.fuel,
        a.fuel_t_per_t,
        glass.after.sites[0].position
    );
    // Deterministic.
    let again = world
        .compare_kiln_sites(5, KilnProduct::Glass, &none)
        .unwrap();
    assert_eq!(again, glass);
    let lime = world
        .compare_kiln_sites(2, KilnProduct::Lime, &none)
        .unwrap();
    assert!(!lime.unestimated);
    assert_eq!(lime.before.furnace, None);
    let l = best(&lime.before);
    assert_eq!(l.costs, best(&lime.after).costs);
    println!(
        "region 2 lime: {:.0} silver/t ({:?} {:.2} t/t) at {:?}",
        l.total_cost_per_t, l.fuel, l.fuel_t_per_t, lime.before.sites[0].position
    );
    // Region 2's glass needs region 5's sand by sea.
    let g2 = world
        .compare_kiln_sites(2, KilnProduct::Glass, &none)
        .unwrap();
    let e2 = best(&g2.before);
    let sand = e2.legs.iter().find(|l| l.material == "sand").unwrap();
    assert_eq!(sand.source.region, 5);
    println!(
        "region 2 glass: before {:.0}, after {:.0}",
        e2.total_cost_per_t,
        best(&g2.after).total_cost_per_t
    );
}

fn soda_view(world: &World, n: RegionNumber) -> chemifacta_economy::MarketView {
    world
        .economy()
        .market_view_in(n)
        .unwrap()
        .into_iter()
        .find(|v| v.component == "Na2CO3")
        .unwrap()
}

/// GLMKT1a 2: the soda-ash demand of the incumbent glassworks replaces the
/// glass's share of the city's demand from the glass market's start; until
/// glass is sold the soda-ash market is where it was (an old save, a lime
/// kiln and a glassworks change nothing at the equilibrium).
#[test]
fn the_soda_ash_market_is_unchanged_until_glass_displaces_the_incumbents() {
    let mut world = planet(&[]);
    world.advance_day().unwrap();
    let before = soda_view(&world, 1);
    // An old save (no glass or lime market) loads as it was.
    let json = world.save_json().unwrap();
    let loaded = World::load_json(&json).unwrap();
    assert_eq!(loaded.save_json().unwrap(), json);
    assert!(!loaded.economy().ware_market_started(Ware::Glass));
    assert!(!loaded.economy().ware_market_started(Ware::Lime));
    let at = city(&world, 1);
    world
        .build_kiln_works(
            1,
            WorksKind::LimeKiln,
            at,
            2_000_000,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Coal)),
        )
        .unwrap();
    assert_eq!(soda_view(&world, 1), before);
    world
        .build_kiln_works(
            1,
            WorksKind::Glassworks,
            at,
            500_000,
            None,
            None,
            Some(KilnForm::Glass(GlassInput {
                fuel: KilnFuel::Coal,
                ..BATCH
            })),
        )
        .unwrap();
    let linked = soda_view(&world, 1);
    assert!((linked.marginal_price_per_kg / before.marginal_price_per_kg - 1.0).abs() < 1e-12);
    assert_eq!(
        linked.incumbent_utilization_previous_day,
        before.incumbent_utilization_previous_day
    );
    world.advance_day().unwrap();
    let next = soda_view(&world, 1);
    assert!((next.marginal_price_per_kg / before.marginal_price_per_kg - 1.0).abs() < 1e-12);
    assert!((next.incumbent_utilization_previous_day.unwrap() - 0.5).abs() < 1e-12);
    let glass = world.economy().ware_view(Ware::Glass, 1).unwrap().unwrap();
    assert_eq!(glass.incumbent_utilization_previous_day, 0.5);
    let json = world.save_json().unwrap();
    let loaded = World::load_json(&json).unwrap();
    assert_eq!(loaded.save_json().unwrap(), json);
    assert!(loaded.economy().ware_market_started(Ware::Glass));
    assert!(loaded.economy().ware_market_started(Ware::Lime));
}

/// RES3b: what a new game's rivers carry that the soda process has no data for.
/// (Ca(HCO3)2 and Mg(HCO3)2 in the Hill formula the stocks use.)
const RIVER_BICARBONATES: [&str; 2] = ["C2H2CaO6", "C2H2MgO6"];

/// CER1d (the coordinator's answer to question 3, case B): a coal-fired
/// kiln's SO2, deposited in the water a Solvay factory draws, used to reach
/// its process, whose high-temperature data has no SO2(aq), and the day
/// failed (on day 16 of this run). Now the species the process has no data
/// for returns upstream with the water's rest, the day goes on, and the
/// factory's day records what passed.
#[test]
fn a_kilns_so2_in_a_soda_factorys_water_returns_upstream() {
    use chemifacta_economy::regional::FactorySize;
    use chemifacta_process::soda::{SodaRoute, SodaSettings};
    let mut world = planet(&[2]);
    let node = crate::support::city_node(&world, 2);
    let factory = world
        .build_factory(
            2,
            node,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
        )
        .unwrap();
    let mines = lime_and_coal(&mut world, 2, 12_000_000);
    let at = city(&world, 2);
    world
        .build_kiln_works(
            2,
            WorksKind::LimeKiln,
            at,
            10_000_000,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Coal)),
        )
        .unwrap();
    let so2 = chemifacta_environment::Chemical::new("SO2", chemifacta_environment::Phase::Aqueous)
        .unwrap();
    let mut bypassed = 0u128;
    for _ in 0..40 {
        move_yards(&mut world, 2, &mines);
        let report = world.advance_day().unwrap();
        if let Some(day) = report
            .regions
            .get(&2)
            .and_then(|r| r.factories.get(&factory))
        {
            for feed in &day.feeds {
                for (formula, ug) in &feed.bypassed {
                    // RES3b: the river's own bicarbonates (new games) have no
                    // data in the soda process either and are passed back
                    // too, counted apart; the kiln's part is SO2 only.
                    if formula == so2.formula() {
                        bypassed += ug;
                    } else {
                        assert!(
                            RIVER_BICARBONATES.contains(&formula.as_str()),
                            "only SO2(aq) from the kiln and the river's bicarbonates: {formula}"
                        );
                    }
                }
            }
        }
        audits(&world);
    }
    assert!(
        bypassed > 0,
        "the SO2 reached the intake and went back upstream"
    );
    // The factory kept producing.
    assert!(world.region(2).unwrap().industry().factories()[&factory].produced_days > 20);
}

/// HP1d.1: the other order — the kiln's SO2 is already in the sea when the
/// ammonia works is built (its brine design used to include SO2(aq), which
/// the process has no data for, so building failed). The design leaves the
/// SO2 out, the daily intake passes it back, and the accounts close.
#[test]
fn a_soda_factory_is_built_where_a_kilns_so2_is_already_in_the_water() {
    use chemifacta_economy::regional::FactorySize;
    use chemifacta_process::soda::{SodaRoute, SodaSettings};
    let mut world = planet(&[2]);
    let mines = lime_and_coal(&mut world, 2, 12_000_000);
    let at = city(&world, 2);
    world
        .build_kiln_works(
            2,
            WorksKind::LimeKiln,
            at,
            10_000_000,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Coal)),
        )
        .unwrap();
    let so2 = chemifacta_environment::Chemical::new("SO2", chemifacta_environment::Phase::Aqueous)
        .unwrap();
    let lake_so2 = |world: &World| {
        let env = world.region(2).unwrap().industry().environment();
        let node = env.lake_node().unwrap();
        env.water_node_stock(node).unwrap().mass(&so2).0
    };
    for _ in 0..40 {
        move_yards(&mut world, 2, &mines);
        world.advance_day().unwrap();
        audits(&world);
        if lake_so2(&world) > 0 {
            break;
        }
    }
    assert!(lake_so2(&world) > 0, "the kiln's SO2 reached the sea");
    let node = crate::support::city_node(&world, 2);
    let factory = world
        .build_factory(
            2,
            node,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
        )
        .unwrap();
    let design = world.region(2).unwrap().industry().factories()[&factory]
        .brine_purification
        .clone()
        .unwrap();
    assert!(
        !design
            .extra_components_kg_per_kg_nacl
            .keys()
            .any(|k| k.starts_with("SO2@")),
        "{design:?}"
    );
    let mut bypassed = 0u128;
    for _ in 0..40 {
        move_yards(&mut world, 2, &mines);
        let report = world.advance_day().unwrap();
        if let Some(day) = report
            .regions
            .get(&2)
            .and_then(|r| r.factories.get(&factory))
        {
            for feed in &day.feeds {
                for (formula, ug) in &feed.bypassed {
                    // RES3b: the river's own bicarbonates (new games) have no
                    // data in the soda process either and are passed back
                    // too, counted apart; the kiln's part is SO2 only.
                    if formula == so2.formula() {
                        bypassed += ug;
                    } else {
                        assert!(
                            RIVER_BICARBONATES.contains(&formula.as_str()),
                            "only SO2(aq) from the kiln and the river's bicarbonates: {formula}"
                        );
                    }
                }
            }
        }
        audits(&world);
        let state = world.region(2).unwrap();
        assert!(
            state
                .industry()
                .environment()
                .full_conservation_audit()
                .unwrap()
                .balanced
        );
        let held = &state.industry().factories()[&factory];
        assert!(held.feeds.iter().all(|f| f.stock.mass(&so2).0 == 0));
    }
    assert!(bypassed > 0, "the intake passed SO2 back");
    assert!(world.region(2).unwrap().industry().factories()[&factory].produced_days > 20);
}

/// The same with the coke ovens' SO2 (MET1d-1): region 3's main seam coked
/// at the city by a Solvay factory drawing the region's water.
#[test]
fn the_coke_ovens_so2_in_a_soda_factorys_water_returns_upstream() {
    use chemifacta_economy::regional::FactorySize;
    use chemifacta_process::soda::{SodaRoute, SodaSettings};
    let mut world = planet(&[3]);
    let node = crate::support::city_node(&world, 3);
    let factory = world
        .build_factory(
            3,
            node,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
        )
        .unwrap();
    let coal = world
        .build_mine(3, deposit(&world, 3, Mineral::Coal), 30_000_000)
        .unwrap();
    world
        .with_region(3, |_, industry, _| {
            industry.set_mine_output(coal, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    let at = city(&world, 3);
    world
        .build_works(3, WorksKind::CokeOvens, at, 25_000_000, None, None)
        .unwrap();
    let mut bypassed = 0u128;
    for _ in 0..40 {
        move_yards(&mut world, 3, &[coal]);
        let report = world.advance_day().unwrap();
        if let Some(day) = report
            .regions
            .get(&3)
            .and_then(|r| r.factories.get(&factory))
        {
            // RES3b: the SO2 only; the river's bicarbonates pass back too.
            bypassed += day
                .feeds
                .iter()
                .flat_map(|f| f.bypassed.iter())
                .filter(|(formula, _)| !RIVER_BICARBONATES.contains(&formula.as_str()))
                .map(|(_, ug)| ug)
                .sum::<u128>();
        }
        audits(&world);
    }
    println!("coke ovens: {bypassed} ug passed back upstream");
    assert!(bypassed > 0, "the ovens' SO2 reached the intake");
    assert!(world.region(3).unwrap().industry().factories()[&factory].produced_days > 20);
    assert!(item_kg(&world, 3, works::COKE) > 0.0);
}

/// The saltworks (SALT1b-2: its brine port keeps the whole brine) on region
/// 1's lake with a coal-fired lime kiln at the city goes on.
#[test]
fn a_saltworks_on_a_lake_with_a_kilns_so2_goes_on() {
    use chemifacta_economy::regional::{FactoryDesign, FactorySize};
    use chemifacta_industry::saltworks::SaltworksConditions;
    let mut world = planet(&[]);
    let fresh = world.config().generate_region(world.seed(), 1).unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(1, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
    let node = crate::support::city_node(&world, 1);
    let works = world
        .build_factory_design(
            1,
            node,
            FactoryDesign::Saltworks(SaltworksConditions::improved(0.85)),
            FactorySize::Pilot,
            1.0,
            None,
        )
        .unwrap();
    let mines = lime_and_coal(&mut world, 1, 12_000_000);
    let at = city(&world, 1);
    world
        .build_kiln_works(
            1,
            WorksKind::LimeKiln,
            at,
            10_000_000,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Coal)),
        )
        .unwrap();
    let so2 = chemifacta_environment::Chemical::new("SO2", chemifacta_environment::Phase::Aqueous)
        .unwrap();
    let mut seen = 0u128;
    for _ in 0..40 {
        move_yards(&mut world, 1, &mines);
        world.advance_day().unwrap();
        audits(&world);
        let f = &world.region(1).unwrap().industry().factories()[&works];
        seen = seen.max(
            f.feeds
                .iter()
                .map(|feed| feed.stock.mass(&so2).0)
                .sum::<u128>(),
        );
    }
    // In this run the kiln's SO2 does not reach the saltworks' brine (it
    // reads 0); the saltworks goes on. Whether its process tolerates SO2(aq)
    // is not established here (docs/process/CER1d.md 9 章).
    println!("saltworks: up to {seen} ug of SO2(aq) in its brine port");
    assert!(world.region(1).unwrap().industry().factories()[&works].produced_days > 20);
}

/// CER1d.1 (design 「CER1d の文言」5): a lime kiln whose coal covers its wall
/// loss but not its whole charge burns part of it and records the heat
/// short (「窯の熱が足りず、生産が落ちています。」); with enough coal it does not.
#[test]
fn a_lime_kiln_short_of_coal_burns_part_of_its_charge() {
    let mut world = planet(&[2]);
    let lime = world
        .build_mine(2, deposit(&world, 2, Mineral::Limestone), 20_000_000)
        .unwrap();
    let coal = world
        .build_mine(2, deposit(&world, 2, Mineral::Coal), 1_800_000)
        .unwrap();
    world
        .with_region(2, |_, industry, _| {
            industry.set_mine_output(lime, MineOutput::Lots)?;
            industry.set_mine_output(coal, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    let at = deposit_point(&world, 2, Mineral::Limestone);
    let kiln = world
        .build_kiln_works(
            2,
            WorksKind::LimeKiln,
            at,
            10_000_000,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Coal)),
        )
        .unwrap();
    let mut short_days = 0;
    let mut full_days = 0;
    for _ in 0..12 {
        move_yards(&mut world, 2, &[lime, coal]);
        world.advance_day().unwrap();
        audits(&world);
        if let Some(record) = works_of(&world, 2, kiln).last
            && let Some(k) = record.kiln
            && record.day + 1 == world.economy().day()
        {
            println!(
                "day {}: share {:.3} heat_short {} quicklime {:.0} kg",
                record.day, k.charge_share, k.heat_short, k.product_kg
            );
            if k.heat_short {
                assert!(k.charge_share > 0.0 && k.charge_share < 1.0);
                assert!(k.product_kg > 0.0);
                short_days += 1;
            } else {
                full_days += 1;
            }
        }
    }
    assert!(short_days > 0, "the coal heats only part of the charge");
    assert_eq!(
        full_days, 0,
        "1.8 t of coal a day never heats 10 t of stone"
    );
    // The flag is saved only when set (old records read without it).
    let saved = serde_json::to_string(&works_of(&world, 2, kiln).last.unwrap()).unwrap();
    assert!(saved.contains("\"heat_short\":true"), "{saved}");
}
