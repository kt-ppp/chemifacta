//! W3 comparison: the same factory in regions 1, 2 and 3, sold at each
//! region's own city (docs/godot/W3.md「地域ごとの市場と採算」).
//!
//! `cargo run -p chemifacta-planet --release --example w3_markets [days] [design factor]`
//!
//! Same plant everywhere: ammonia process, PILOT size, design factor 0.25,
//! ammonia recovery 0.995 (BAL2/SX1 "after research"), built on the city's
//! node with every deposit and water body surveyed (the BAL2 public fixture
//! convention). Two selling rules per day: A = the whole day's warehouse to
//! the city market; B = up to the city's daily demand to the market and the
//! rest to the city's merchant (refused once its monthly cap is used up; the
//! lot then waits in the warehouse; BAL6: where the merchant does not buy at
//! all, the whole day goes to the market). Costs are the region's own ledger lines
//! (raw materials, freight, disposal; OPS1: and the upkeep) plus the crew's
//! wages on the days the crew was paid (OPS1: running and waiting days; the
//! economy books wages institution-wide, so they are counted from the day
//! reports). Construction and loans are reported apart; nothing is tuned to
//! a target. Every value is a provisional game setting (planet.toml, BAL2,
//! SX1, OPS1), not a historical result.
use chemifacta_economy::{
    Economy, EconomyError, LedgerCategory,
    regional::{FactorySize, RegionalError},
};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};

const SEED: u64 = 8141;
const REGIONS: [RegionNumber; 3] = [1, 2, 3];

#[derive(Default, Clone, Copy)]
struct Tally {
    produced_kg: f64,
    market_kg: f64,
    export_kg: f64,
    revenue: u64,
    costs: u64,
    days_running: u64,
    /// OPS1: days the crew drew wages, and the region's upkeep lines.
    wage_days: u64,
    upkeep: u64,
}

fn survey(world: &mut World, region: RegionNumber) {
    let fresh = world
        .config()
        .generate_region(world.seed(), region)
        .unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(region, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
}

fn city_node(world: &World, region: RegionNumber) -> chemifacta_logistics::NodeId {
    let state = world.region(region).unwrap();
    let topology = PublicScenario::build(state.region(), state.region().knowledge()).unwrap();
    let city = state.region().truth().cities()[0].position;
    topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .unwrap()
        .id
}

fn stock_kg(world: &World, region: RegionNumber, factory: u64) -> f64 {
    world.region(region).unwrap().industry().warehouse()[&factory]
        .total()
        .unwrap()
        .0 as f64
        / 1e9
}

fn demand_kg(world: &World, region: RegionNumber) -> f64 {
    world
        .economy()
        .market_view_in(region)
        .unwrap()
        .into_iter()
        .find(|v| v.component == "Na2CO3")
        .unwrap()
        .demand_kg_per_day
}

/// BAL6 P9: whether the region's merchant buys soda ash (its price, the
/// remote price less the routes' freight and its margin, is above zero).
fn merchant_buys(world: &World, region: RegionNumber) -> bool {
    world
        .economy()
        .export_view_in(region)
        .unwrap()
        .iter()
        .any(|v| v.component == "Na2CO3" && v.export_price_per_kg > 0.0)
}

/// Sell `kg` of the factory's warehouse at the region's market or merchant.
/// Atomic; a refused sale (merchant cap) leaves the lot in the warehouse.
fn sell(
    world: &mut World,
    region: RegionNumber,
    factory: u64,
    kg: f64,
    exported: bool,
) -> Option<(f64, u64)> {
    if kg <= 0.001 {
        return None;
    }
    world
        .with_region(region, |_, industry, economy| {
            let lot = industry.take_warehouse_amount(factory, "Na2CO3", kg)?;
            let sale = if exported {
                economy.sell_to_export_in(region, "Na2CO3", &lot, 1)
            } else {
                economy.sell_to_market_in(region, "Na2CO3", &lot, 1)
            }
            .map_err(|e| PlanetError::Regional(RegionalError::Economy(e)))?;
            Ok((sale.quote.mass_kg.value, sale.quote.amount))
        })
        .map_err(|e| match e {
            PlanetError::Regional(RegionalError::Economy(EconomyError::ExportCapacity {
                ..
            })) => (),
            other => panic!("sale in region {region}: {other}"),
        })
        .ok()
}

fn run(days: u64, factor: f64, rule_b: bool) -> Vec<(RegionNumber, u64, u64, Tally, f64, f64)> {
    let mut economy = Economy::new(12).unwrap();
    // Comparison capital, not a playable balance (as the W1 measurement).
    economy
        .credit(LedgerCategory::Sale, 100_000_000, "W3 comparison capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), SEED, economy).unwrap();
    let population = world.region(1).unwrap().region().truth().cities()[0].population;
    // The game binds region 1's market to its actual city (configure_transport).
    world
        .economy_mut()
        .set_market_population(population)
        .unwrap();
    for n in [2, 3] {
        world.send_expedition(n).unwrap();
    }
    while [2, 3]
        .iter()
        .any(|&n| world.knowledge().region(n).unwrap().report.is_none())
    {
        world.advance_day().unwrap();
    }
    for n in [2, 3] {
        world.establish(n, BaseKind::FactorySite).unwrap();
    }
    let mut factories = Vec::new();
    for n in REGIONS {
        survey(&mut world, n);
        let node = city_node(&world, n);
        let before = world.economy().funds();
        let id = world
            .build_factory(
                n,
                node,
                SodaRoute::Solvay,
                SodaSettings {
                    ammonia_recovery: 0.995,
                    ..SodaSettings::default()
                },
                FactorySize::Pilot,
                factor,
            )
            .unwrap();
        factories.push((n, id, before - world.economy().funds()));
    }
    // Warm up until every plant has produced on 3 consecutive days.
    let mut streak = 0;
    let mut produced_before = [0u64; 3];
    while streak < 3 {
        world.advance_day().unwrap();
        let produced: Vec<u64> = factories
            .iter()
            .map(|(n, id, _)| world.region(*n).unwrap().industry().factories()[id].produced_days)
            .collect();
        streak = if produced
            .iter()
            .zip(produced_before)
            .all(|(now, before)| *now > before)
        {
            streak + 1
        } else {
            0
        };
        produced_before.copy_from_slice(&produced);
        // Clear the warm-up stock so the window starts empty.
        for (n, id, _) in &factories {
            let kg = stock_kg(&world, *n, *id);
            sell(&mut world, *n, *id, kg, false);
        }
    }
    let start = world.today();
    let mut tally = [Tally::default(); 3];
    let mut short_feeds: [Vec<String>; 3] = Default::default();
    for _ in 0..days {
        let report = world.advance_day().unwrap();
        for (i, (n, id, _)) in factories.iter().enumerate() {
            let t = &mut tally[i];
            let factory = &world.region(*n).unwrap().industry().factories()[id];
            if report.regions[n].factories[id].wages_paid {
                t.wage_days += 1;
            }
            // Only days the plant really produced (it waits without feed).
            if report.regions[n].produced.contains(id) {
                t.produced_kg += factory.product_kg_per_day;
                t.days_running += 1;
            } else {
                for feed in &factory.feeds {
                    let short = feed
                        .daily_stock
                        .entries()
                        .iter()
                        .any(|(c, m)| feed.stock.mass(c).0 < m.0);
                    let name = format!("{:?}", feed.material);
                    if short && !short_feeds[i].contains(&name) {
                        short_feeds[i].push(name);
                    }
                }
            }
            let kg = stock_kg(&world, *n, *id);
            // BAL6 P9: where the merchant does not buy, rule B sells the
            // whole day at the market (BAL5's rule).
            let merchant = rule_b && merchant_buys(&world, *n);
            let local = if merchant {
                kg.min(demand_kg(&world, *n))
            } else {
                kg
            };
            if let Some((mass, amount)) = sell(&mut world, *n, *id, local, false) {
                t.market_kg += mass;
                t.revenue += amount;
            }
            if merchant {
                let rest = stock_kg(&world, *n, *id);
                if let Some((mass, amount)) = sell(&mut world, *n, *id, rest, true) {
                    t.export_kg += mass;
                    t.revenue += amount;
                }
            }
        }
    }
    for (i, (n, _, _)) in factories.iter().enumerate() {
        if !short_feeds[i].is_empty() {
            println!(
                "# region {n}: waiting days were short of {}",
                short_feeds[i].join(", ")
            );
        }
    }
    let ledger = world.economy().player_view().ledger;
    // W4 merges entries older than 90 days into monthly rows dated their last
    // day: a merged row reaching back before `start` would count days outside
    // the measured window. Refuse such a window instead of mixing it in.
    let straddling = ledger
        .iter()
        .filter(|e| {
            e.summary
                .is_some_and(|s| s.first_day <= start && e.day > start)
        })
        .count();
    assert_eq!(
        straddling, 0,
        "a merged ledger row straddles the measured window"
    );
    let wage = world.economy().labor_quote(1).unwrap();
    factories
        .iter()
        .enumerate()
        .map(|(i, (n, id, construction))| {
            let mut t = tally[i];
            t.costs = ledger
                .iter()
                .filter(|e| {
                    e.day > start
                        && e.region.region == *n
                        && matches!(
                            e.category,
                            LedgerCategory::FuelAndRawMaterial
                                | LedgerCategory::Transport
                                | LedgerCategory::Disposal
                        )
                })
                .map(|e| e.amount.unsigned_abs())
                .sum();
            t.upkeep = ledger
                .iter()
                .filter(|e| {
                    e.day > start && e.region.region == *n && e.category == LedgerCategory::Upkeep
                })
                .map(|e| e.amount.unsigned_abs())
                .sum();
            let crew = world.region(*n).unwrap().industry().factories()[id].crew_count;
            let pop = world.region(*n).unwrap().region().truth().cities()[0].population;
            (
                *n,
                *construction,
                crew * wage * t.wage_days,
                t,
                demand_kg(&world, *n),
                pop as f64,
            )
        })
        .collect()
}

fn main() {
    let days: u64 = std::env::args()
        .nth(1)
        .map(|d| d.parse().unwrap())
        .unwrap_or(60);
    let factor: f64 = std::env::args()
        .nth(2)
        .map(|f| f.parse().unwrap())
        .unwrap_or(0.25);
    for (label, rule_b) in [
        ("A: all to the city market", false),
        ("B: market up to demand, rest to the merchant", true),
    ] {
        println!("rule {label}; design factor {factor}; {days} days after warm-up");
        println!(
            "region,population,demand_kg_day,construction,running_days,produced_kg_day,market_kg_day,export_kg_day,revenue_day,materials_freight_disposal_day,crew_day,upkeep_day,operating_net_day,payback_years"
        );
        for (n, construction, wages, t, demand, population) in run(days, factor, rule_b) {
            let d = days as f64;
            let crew_day = wages as f64 / d;
            let upkeep_day = t.upkeep as f64 / d;
            let net = (t.revenue as f64 - t.costs as f64) / d - crew_day - upkeep_day;
            let payback = if net > 0.0 {
                format!("{:.2}", construction as f64 / (net * 365.0))
            } else {
                "none".into()
            };
            println!(
                "{n},{population:.0},{demand:.1},{construction},{},{:.1},{:.1},{:.1},{:.1},{:.1},{crew_day:.1},{upkeep_day:.1},{net:.1},{payback}",
                t.days_running,
                t.produced_kg / d,
                t.market_kg / d,
                t.export_kg / d,
                t.revenue as f64 / d,
                t.costs as f64 / d,
            );
        }
    }
}
