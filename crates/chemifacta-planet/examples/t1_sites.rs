//! T1 / BAL4: how the site of a region-1 factory changes its operating
//! balance under the wage-based freight rates, before and after building a
//! pipeline or a wagonway (docs/design/transport-infrastructure.md 4,
//! docs/logistics/T1.md).
//!
//! `cargo run -p chemifacta-planet --release --example t1_sites [days] [factor] [case...]`
//!
//! Same plant as W3 (ammonia process, PILOT, recovery 0.995) in region 1 of
//! the standard seed 8141, every deposit and water body surveyed, comparison
//! capital (100,000,000 silver; not a playable balance). Sites: the city,
//! the salt lake's shore site (T1b.1: the nearest point 1 m above the water;
//! the intake stays at the shore point) and the candidate nearest the
//! limestone deposit.
//! Each day the whole warehouse goes to the city (the M11 trip on the
//! region's network is charged as in the game's market sale): rule B, up to
//! the city's demand to the market and the rest to the merchant. Costs are
//! the region's ledger lines (materials, freight, disposal, upkeep) plus the
//! crew's wages on the days it was paid, plus the product's freight to the
//! city. Cases:
//!   road            cart roads only;
//!   brine_pipe      a brine pipeline from the lake shore to the site;
//!   wagonway        wagonways from the limestone and the coal deposits to
//!                   the site.
//! Nothing is tuned to a target.
use chemifacta_economy::{
    Economy, EconomyError, LedgerCategory,
    regional::{FactorySize, LineKind, RegionalError},
};
use chemifacta_industry::{Material, public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_logistics::{FreightRequest, Grams, NodeId, RouteMetric};
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};

const SEED: u64 = 8141;

fn new_game() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 100_000_000, "T1 comparison capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), SEED, economy).unwrap();
    let population = world.region(1).unwrap().region().truth().cities()[0].population;
    world
        .economy_mut()
        .set_market_population(population)
        .unwrap();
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
    world
}

struct Sites {
    city: NodeId,
    shore: NodeId,
    shore_site: NodeId,
    limestone_site: NodeId,
    limestone: NodeId,
    coal: NodeId,
    brine: NodeId,
}

fn sites(world: &World) -> Sites {
    let state = world.region(1).unwrap();
    let topology = PublicScenario::build(state.region(), state.region().knowledge()).unwrap();
    let nodes = topology.network.nodes();
    let city = state.region().truth().cities()[0].position;
    let city = nodes.values().find(|n| n.position == city).unwrap().id;
    let terminal = |m: Material| {
        topology
            .terminals
            .iter()
            .find(|t| t.material == m && t.known(state.region().knowledge()))
            .unwrap()
            .node
    };
    let limestone = terminal(Material::Limestone);
    let at = nodes[&limestone].position;
    let limestone_site = *topology
        .candidates
        .iter()
        .min_by_key(|c| {
            let p = nodes[c].position;
            (
                u64::from(p.x_m.abs_diff(at.x_m)).pow(2) + u64::from(p.z_m.abs_diff(at.z_m)).pow(2),
                c.0,
            )
        })
        .unwrap();
    Sites {
        city,
        shore: *topology.shores.values().next().unwrap(),
        shore_site: *topology.shore_sites.values().next().unwrap(),
        limestone_site,
        limestone,
        coal: terminal(Material::FuelCarbon),
        brine: terminal(Material::Brine),
    }
}

fn stock_kg(world: &World, factory: u64) -> f64 {
    world.region(1).unwrap().industry().warehouse()[&factory]
        .total()
        .unwrap()
        .0 as f64
        / 1e9
}

fn demand_kg(world: &World) -> f64 {
    world
        .economy()
        .market_view_in(1)
        .unwrap()
        .into_iter()
        .find(|v| v.component == "Na2CO3")
        .unwrap()
        .demand_kg_per_day
}

/// Sell `kg` of the warehouse at the city's market or merchant after its M11
/// trip from the site to the city (charged first, as the game's sale does).
/// Returns (kg, revenue, freight); None when refused (merchant cap).
fn sell(
    world: &mut World,
    factory: u64,
    city: NodeId,
    kg: f64,
    exported: bool,
) -> Option<(f64, u64, u64)> {
    if kg <= 0.001 {
        return None;
    }
    world
        .with_region(1, |region, industry, economy| {
            let site = industry.factories()[&factory].site;
            let lot = industry.take_warehouse_amount(factory, "Na2CO3", kg)?;
            let (freight, days) = if site == city {
                (0, 1)
            } else {
                // T1b: the network a lot sent now routes over (today's
                // map, without the links under today's water).
                let quote = industry.freight_network(region)?.route(
                    industry.logistics().catalog(),
                    &FreightRequest {
                        from: site,
                        to: city,
                        cargo: "soda_ash".into(),
                        amount: Grams((kg * 1000.0).ceil() as u64),
                        metric: RouteMetric::Cost,
                    },
                )?;
                (
                    quote.cost_microcredits.div_ceil(1_000_000),
                    quote.duration_seconds.div_ceil(86400).max(1),
                )
            };
            if freight > 0 {
                economy
                    .expense_in(
                        LedgerCategory::Transport,
                        freight,
                        "輸送",
                        chemifacta_economy::LedgerRegion::HOME,
                    )
                    .map_err(|e| PlanetError::Regional(RegionalError::Economy(e)))?;
            }
            let sale = if exported {
                economy.sell_to_export_in(1, "Na2CO3", &lot, days)
            } else {
                economy.sell_to_market_in(1, "Na2CO3", &lot, days)
            }
            .map_err(|e| PlanetError::Regional(RegionalError::Economy(e)))?;
            Ok((sale.quote.mass_kg.value, sale.quote.amount, freight))
        })
        .map_err(|e| match e {
            PlanetError::Regional(RegionalError::Economy(EconomyError::ExportCapacity {
                ..
            })) => (),
            // T1b: no road from the site is open today (under the lake's
            // water): the lot stays in the warehouse.
            PlanetError::Logistics(chemifacta_logistics::LogisticsError::NoRoute) => (),
            other => panic!("sale: {other}"),
        })
        .ok()
}

#[derive(Default)]
struct Outcome {
    construction: u64,
    lines: u64,
    line_km: f64,
    running_days: u64,
    revenue: u64,
    materials: u64,
    feed_freight: u64,
    product_freight: u64,
    disposal: u64,
    upkeep: u64,
    crew: u64,
    note: String,
}

fn run(site: NodeId, factor: f64, case: &str, days: u64) -> std::result::Result<Outcome, String> {
    let mut world = new_game();
    let s = sites(&world);
    let mut out = Outcome::default();
    let mut build = |world: &mut World,
                     kind,
                     cargo: Option<&str>,
                     from,
                     to|
     -> std::result::Result<(), String> {
        if from == to {
            return Ok(());
        }
        let before = world.economy().funds();
        let quote = world
            .quote_line(1, kind, cargo, from, to)
            .map_err(|e| format!("{kind:?} {}->{}: {e}", from.0, to.0))?;
        world
            .build_line(1, kind, cargo, from, to)
            .map_err(|e| e.to_string())?;
        out.lines += before - world.economy().funds();
        out.line_km += quote.length_mm as f64 / 1e6;
        out.note += &format!(
            "{kind:?}{} {:.1} km {} silver (capacity {:.0} t/day); ",
            cargo.map(|c| format!("({c})")).unwrap_or_default(),
            quote.length_mm as f64 / 1e6,
            quote.construction_silver,
            quote.capacity_grams_per_day as f64 / 1e6
        );
        Ok(())
    };
    match case {
        "road" => {}
        "brine_pipe" => build(&mut world, LineKind::Pipeline, Some("brine"), s.shore, site)?,
        "wagonway" => {
            build(&mut world, LineKind::Wagonway, None, s.limestone, site)?;
            build(&mut world, LineKind::Wagonway, None, s.coal, site)?;
        }
        _ => return Err(format!("unknown case {case}")),
    }
    let before = world.economy().funds();
    let id = world
        .build_factory(
            1,
            site,
            SodaRoute::Solvay,
            SodaSettings {
                ammonia_recovery: 0.995,
                ..SodaSettings::default()
            },
            FactorySize::Pilot,
            factor,
        )
        .map_err(|e| e.to_string())?;
    out.construction = before - world.economy().funds();
    // Warm up: three producing days in a row (at most 30 days).
    let mut streak = 0;
    for _ in 0..30 {
        let report = world.advance_day().unwrap();
        streak = if report.regions[&1].produced.contains(&id) {
            streak + 1
        } else {
            0
        };
        let kg = stock_kg(&world, id);
        sell(&mut world, id, s.city, kg, false);
        if streak == 3 {
            break;
        }
    }
    let start = world.today();
    let wage = world.economy().labor_quote(1).unwrap();
    let crew = world.region(1).unwrap().industry().factories()[&id].crew_count;
    let mut short = std::collections::BTreeSet::new();
    for _ in 0..days {
        let report = world.advance_day().unwrap();
        let day = &report.regions[&1].factories[&id];
        if day.wages_paid {
            out.crew += crew * wage;
        }
        if report.regions[&1].produced.contains(&id) {
            out.running_days += 1;
        }
        for reason in day.reasons() {
            short.insert(serde_json::to_string(&reason).unwrap());
        }
        let kg = stock_kg(&world, id);
        // BAL6 P9: region 1's merchant does not buy; the whole day goes to
        // the market (BAL5's rule).
        let merchant = world
            .economy()
            .export_view()
            .iter()
            .any(|v| v.component == "Na2CO3" && v.export_price_per_kg > 0.0);
        let local = if merchant {
            kg.min(demand_kg(&world))
        } else {
            kg
        };
        if let Some((_, amount, freight)) = sell(&mut world, id, s.city, local, false) {
            out.revenue += amount;
            out.product_freight += freight;
        }
        let rest = stock_kg(&world, id);
        if merchant && let Some((_, amount, freight)) = sell(&mut world, id, s.city, rest, true) {
            out.revenue += amount;
            out.product_freight += freight;
        }
    }
    for e in world.economy().player_view().ledger {
        if e.day <= start || e.region.region != 1 {
            continue;
        }
        let a = e.amount.unsigned_abs();
        match e.category {
            LedgerCategory::FuelAndRawMaterial => out.materials += a,
            LedgerCategory::Transport => out.feed_freight += a,
            LedgerCategory::Disposal => out.disposal += a,
            LedgerCategory::Upkeep => out.upkeep += a,
            _ => {}
        }
    }
    // The ledger's freight lines include the product trips booked above.
    out.feed_freight -= out.product_freight;
    if !short.is_empty() {
        out.note += &format!("reasons {:?}", short);
    }
    Ok(out)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let days: u64 = args.get(1).map_or(60, |d| d.parse().unwrap());
    let factors: Vec<f64> = args
        .get(2)
        .map_or(vec![0.25, 1.0], |f| vec![f.parse().unwrap()]);
    let cases: Vec<String> = if args.len() > 3 {
        args[3..].to_vec()
    } else {
        vec!["road".into()]
    };
    let world = new_game();
    let s = sites(&world);
    println!(
        "# nodes: city {} shore {} shore-site {} limestone-site {} limestone {} coal {} brine {}",
        s.city.0, s.shore.0, s.shore_site.0, s.limestone_site.0, s.limestone.0, s.coal.0, s.brine.0
    );
    println!(
        "case,factor,site,construction,lines,line_km,running_days,revenue_day,materials_day,feed_freight_day,product_freight_day,disposal_day,upkeep_day,crew_day,net_day,payback_years,note"
    );
    for case in &cases {
        for &factor in &factors {
            for (name, site) in [
                ("city", s.city),
                ("lake_shore", s.shore_site),
                ("limestone", s.limestone_site),
            ] {
                match run(site, factor, case, days) {
                    Ok(o) => {
                        let d = days as f64;
                        let per = |v: u64| v as f64 / d;
                        let net = per(o.revenue)
                            - per(o.materials)
                            - per(o.feed_freight)
                            - per(o.product_freight)
                            - per(o.disposal)
                            - per(o.upkeep)
                            - per(o.crew);
                        let payback = if net > 0.0 {
                            format!("{:.2}", (o.construction + o.lines) as f64 / (net * 365.0))
                        } else {
                            "none".into()
                        };
                        println!(
                            "{case},{factor},{name},{},{},{:.1},{}/{days},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{net:.1},{payback},{}",
                            o.construction,
                            o.lines,
                            o.line_km,
                            o.running_days,
                            per(o.revenue),
                            per(o.materials),
                            per(o.feed_freight),
                            per(o.product_freight),
                            per(o.disposal),
                            per(o.upkeep),
                            per(o.crew),
                            o.note
                        );
                    }
                    Err(e) => println!("{case},{factor},{name},error,{e}"),
                }
            }
        }
    }
}
