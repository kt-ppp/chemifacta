//! BAL5: the merchant's freight out of the region and the early play paths
//! (docs/economy/BAL5.md). Analysis only: no game rule or value is changed;
//! the merchant price of each case is passed to the economy the way a
//! different setting would be.
//!
//! ```text
//! cargo run -p chemifacta-planet --release --example bal5_play -- prices [sea_km=1000] [freight_x=1]
//! cargo run -p chemifacta-planet --release --example bal5_play -- play key=value...
//! ```
//!
//! `prices`: the merchant's price per region under the three cases
//!   A = the fixed `export_freight_silver_per_kg` of planet.toml;
//!   B = the M11 freight (T1a rates) from the city along the planet's routes
//!       to the cheapest port (a region on a sea route), plus the sea leg
//!       beyond the port (`sea_km`, an estimate) at the same sea rate;
//!   C = B, after checking from the generated terrain whether the region's
//!       rivers or lake lead out of the region (M10 has no depth or width,
//!       so navigability itself is an assumption; a closed basin needs none).
//!   Price = remote 9 − freight − margin 1 silver/kg (SX1, unchanged).
//!
//! `play`: a new game (bundled economy: 180,000 silver, orders, loans, crew
//! wages, OPS1 upkeep, T1a freight) run day by day for `days` in the real
//! World. Keys (default first):
//!   case=A|B|C        merchant price as above (C = B; region 1 has no water way out)
//!   region=1|2        where the factory goes (2: survey party, factory site,
//!                     samples analysed at the central laboratory, then build)
//!   site=shore|city|limestone|node:<id>
//!   factor=1          design factor (PILOT size)
//!   sell=B|A          B: the city's daily demand at the market, the rest to
//!                     the merchant (all to the market when the merchant
//!                     pays nothing); A: everything to the market
//!   pipe=none|brine   a brine pipeline from the lake shore to the site, day 1
//!   loans=long        comma list of loan kinds taken on the build day, or none
//!   recovery=0.995|<x>|before|after|after8|after48   legacy scalar, or the
//!                     R2 conditions (before: sieve trays 2/2, the new-game
//!                     default; after: packing 4 m / 4 m, the R2 best case at
//!                     factor 1; after8: 8 m / 8 m, R2's best at 0.1 and
//!                     0.25; after48: 4 m / 8 m, R2's best at 0.5)
//!   lime=<ratio>      optional override of physical recovery conditions in
//!                     play, rank and inputs; sulfate/scalar rows are unchanged
//!   route=solvay|sulfate  SALT1b-3: the works' route (play)
//!   salt=brine|dissolve   SALT1b-3: an ammonia works takes the lake's brine,
//!                     or dissolves the city merchant's salt in fresh water
//!   works=none|shore  SALT1b-3: build the region's own saltworks (PILOT, the
//!                     works' design factor, solar 0.85 washed and dried) at
//!                     the lake shore's site on the build day
//!
//! SALT1b-3: `rank` methods take the suffixes `+salt` (an ammonia works
//! dissolving the merchant's salt) and `+works` (one own saltworks per works,
//! as above; its costs are in the totals, its salt is not product).
//!
//! `rank` and `inputs` also take `region=<n>` (default 1; PROC5b.1 analysis).
//! Outside region 1 the run first sends the expedition, waits for its report
//! and establishes a factory site (the W3.1 rule), as `play` does; then the
//! region is fully surveyed. Analysis only: no rule, price or value changes.
//!   orders=on|off     accept and deliver the city's generated soda-ash orders
//!   days=730 sea_km=1000 freight_x=1 (export price only; see BAL5.md)
//!   demand=1          multiplier on the factory region's soda-ash demand
//!   export_delta=0    silver/kg added to the merchant price
//!   monthly=on|off    print the month rows
//!
//! The run carries a comparison capital (100,000,000 silver) so no day is cut
//! short by the shared day budget; the player's cash is funds − that capital
//! (negative = money the player would have to find; the game itself would
//! stop buying feed). Post-processed variants scale one ledger category
//! (upkeep, wages, interest, order rewards, freight) after the run; they are
//! exact for categories that do not feed back into the day (BAL5.md 3).
//! Nothing is tuned to a target.
use std::collections::BTreeMap;

use chemifacta_economy::{
    Economy, EconomyError, ExportSettings, LedgerCategory, OrderState,
    regional::{FactoryDesign, FactorySize, LineKind, RegionalError, ShipmentSource},
};
use chemifacta_industry::{Material, public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_logistics::{FreightRequest, Grams, NodeId, RouteMetric};
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use serde_json::json;

const SEED: u64 = 8141;
const CAPITAL: u64 = 100_000_000;
const CAPITAL_TEXT: &str = "BAL5 comparison capital";
/// Samples a player needs at least to find brine, limestone, coal and water.
const SURVEYS: u64 = 4;
const REMOTE_PRICE: f64 = 9.0;
const MARGIN: f64 = 1.0;
/// Case A: the fixed merchant freights of planet.toml before BAL6 (regions
/// 1-6). BAL6 P9 made case B the game's rule; A is kept for comparison.
const CASE_A_FREIGHT: [f64; 6] = [2.0, 1.0, 2.0, 2.5, 1.5, 3.5];

type Args = BTreeMap<String, String>;

fn arg<'a>(args: &'a Args, key: &str, default: &'a str) -> &'a str {
    args.get(key).map_or(default, |s| s.as_str())
}
fn num(args: &Args, key: &str, default: f64) -> f64 {
    args.get(key).map_or(default, |s| s.parse().expect(key))
}

// ---------------------------------------------------------------- prices

/// Freight silver per kg of soda ash on one planet route (1 t quoted, the
/// M11 container and rate as `InterRegionNetwork::quote`).
fn route_per_kg(world: &World, from: RegionNumber, to: RegionNumber, kind: RouteKind) -> f64 {
    let catalog = world.region(1).unwrap().industry().logistics().catalog();
    let q = world
        .network()
        .quote(
            world.config(),
            catalog,
            from,
            to,
            kind,
            "soda_ash",
            1_000_000,
            world.today(),
        )
        .unwrap();
    q.cost_silver as f64 / 1000.0
}

/// Ports: regions at either end of a sea route.
fn ports(config: &PlanetConfig) -> Vec<RegionNumber> {
    let mut p: Vec<_> = config
        .routes
        .iter()
        .filter(|r| r.kind == RouteKind::Sea)
        .flat_map(|r| [r.a, r.b])
        .collect();
    p.sort_unstable();
    p.dedup();
    p
}

#[derive(Clone, Debug)]
struct CaseB {
    port: RegionNumber,
    path: Vec<RegionNumber>,
    road_km: u64,
    road_per_kg: f64,
    sea_per_kg: f64,
    freight: f64,
}

/// Cheapest road freight from `from` to a port (Dijkstra on silver/kg over
/// the road routes; ties by region number), plus the sea leg beyond it.
fn case_b(world: &World, from: RegionNumber, sea_km: f64, freight_x: f64) -> CaseB {
    let config = world.config();
    let sea_route = config
        .routes
        .iter()
        .find(|r| r.kind == RouteKind::Sea)
        .unwrap();
    let sea_rate = route_per_kg(world, sea_route.a, sea_route.b, RouteKind::Sea)
        / f64::from(sea_route.distance_km);
    let ports = ports(config);
    let mut best: BTreeMap<RegionNumber, (f64, u64, Vec<RegionNumber>)> =
        BTreeMap::from([(from, (0.0, 0, vec![from]))]);
    let mut done = Vec::new();
    loop {
        let Some((&node, (cost, km, path))) = best
            .iter()
            .filter(|(n, _)| !done.contains(*n))
            .min_by(|a, b| a.1.0.partial_cmp(&b.1.0).unwrap().then(a.0.cmp(b.0)))
            .map(|(n, v)| (n, v.clone()))
        else {
            panic!("no port reachable from region {from}");
        };
        if ports.contains(&node) {
            let sea = sea_rate * sea_km;
            return CaseB {
                port: node,
                path,
                road_km: km,
                road_per_kg: cost,
                sea_per_kg: sea,
                freight: (cost + sea) * freight_x,
            };
        }
        done.push(node);
        for r in config.routes.iter().filter(|r| r.kind == RouteKind::Road) {
            let other = if r.a == node {
                r.b
            } else if r.b == node {
                r.a
            } else {
                continue;
            };
            let c = cost + route_per_kg(world, node, other, RouteKind::Road);
            if best.get(&other).is_none_or(|old| c < old.0) {
                let mut p = path.clone();
                p.push(other);
                best.insert(other, (c, km + u64::from(r.distance_km), p));
            }
        }
    }
}

/// Case C: does any water body of the region lead out of it? Follows the
/// M10 flow directions of every cell to its end.
fn water_way_out(config: &PlanetConfig, n: RegionNumber) -> String {
    let region = config.generate_region(SEED, n).unwrap();
    let truth = region.truth();
    let terrain = truth.terrain();
    let side = terrain.side();
    let mut ends = std::collections::BTreeSet::new();
    for river in truth.rivers() {
        let mut cell = *river.path.last().unwrap();
        let mut steps = 0;
        while let Some(next) = terrain.downstream(cell) {
            cell = next;
            steps += 1;
            if steps > 100_000 {
                break;
            }
        }
        ends.insert((cell.x, cell.z));
    }
    let on_edge = ends
        .iter()
        .filter(|(x, z)| *x == 0 || *z == 0 || *x == side - 1 || *z == side - 1)
        .count();
    let lake_minima: Vec<_> = truth
        .lakes()
        .iter()
        .map(|l| (l.minimum.x, l.minimum.z))
        .collect();
    let into_lake = ends.iter().filter(|e| lake_minima.contains(e)).count();
    format!(
        "kind {:?}; sea level {}; open outlet {}; rivers {}; river ends {} (in a lake {}, on the region edge {})",
        truth.kind(),
        terrain
            .sea_level_mm()
            .map_or("none (closed basin)".into(), |s| format!("{s} mm")),
        truth.kind().has_open_outlet(),
        truth.rivers().len(),
        ends.len(),
        into_lake,
        on_edge
    )
}

fn prices(args: &Args) {
    let sea_km = num(args, "sea_km", 1000.0);
    let freight_x = num(args, "freight_x", 1.0);
    let config = PlanetConfig::bundled().unwrap();
    let world = World::new(config.clone(), SEED, Economy::new(SEED).unwrap()).unwrap();
    println!(
        "# ports (regions on a sea route): {:?}; sea leg beyond the port {sea_km} km",
        ports(&config)
    );
    println!(
        "region,A_freight,A_price,B_port,B_path,B_road_km,B_road_per_kg,B_sea_per_kg,B_freight,B_price,C_terrain"
    );
    for n in 1..=6 {
        let a = CASE_A_FREIGHT[n as usize - 1];
        let b = case_b(&world, n, sea_km, freight_x);
        println!(
            "{n},{a:.2},{:.2},{},{},{},{:.3},{:.3},{:.3},{:.3},{}",
            REMOTE_PRICE - a - MARGIN,
            b.port,
            b.path
                .iter()
                .map(|r| r.to_string())
                .collect::<Vec<_>>()
                .join("-"),
            b.road_km,
            b.road_per_kg,
            b.sea_per_kg,
            b.freight,
            REMOTE_PRICE - b.freight - MARGIN,
            water_way_out(&config, n)
        );
    }
}

// ---------------------------------------------------------------- play

struct Plan {
    case: String,
    region: RegionNumber,
    site: String,
    factor: f64,
    rule_b: bool,
    pipe: bool,
    loans: Vec<String>,
    settings: SodaSettings,
    orders: bool,
    days: u64,
    sea_km: f64,
    freight_x: f64,
    demand: f64,
    export_delta: f64,
    monthly: bool,
    route: SodaRoute,
    dissolve: bool,
    works: bool,
}

/// SALT1b-3: the saltworks a works may own (solar 0.85, washed and dried).
fn own_saltworks() -> FactoryDesign {
    FactoryDesign::Saltworks(chemifacta_industry::saltworks::SaltworksConditions::improved(0.85))
}

/// SALT1b-3: `settings` dissolving the city merchant's salt of `region`.
fn dissolving(world: &World, region: RegionNumber, settings: &SodaSettings) -> SodaSettings {
    let state = world.region(region).unwrap();
    let design = state
        .industry()
        .merchant_dissolved_salt_design(
            state.region(),
            chemifacta_core::brine_purification::PurificationSettings::bundled().unwrap(),
            Some(world.merchant_prices(region).unwrap()),
        )
        .unwrap();
    SodaSettings {
        brine_purification: Some(design),
        ..settings.clone()
    }
}

/// Soda settings for a `recovery` key: a legacy scalar, or recovery
/// conditions: `before` (R2 new-game default, sieve trays 2/2), `after` (R2
/// best, packing 4 m/4 m), `r1default` (`RecoveryConditions::default()`,
/// the M12UI demo's "before") and `improved` (`RecoveryConditions::improved()`,
/// the M12UI demo's "after", recovery about 0.907). R3c: a suffix `:p<N>`
/// (`after:p4`, `improved:p4`) gives the still `N` pre-heater trays
/// (docs/core/R3c.md 7 章).
fn soda_settings(recovery: &str, lime: Option<f64>) -> SodaSettings {
    if let Some((base, trays)) = recovery.split_once(":p") {
        let mut settings = soda_settings(base, lime);
        let conditions = settings
            .ammonia_recovery_conditions
            .as_mut()
            .expect("a pre-heater needs recovery conditions");
        conditions.preheater_stages = trays.parse().expect("pre-heater trays");
        return settings;
    }
    let mut settings = SodaSettings::default();
    let absorber = |stages: u32, contactor: serde_json::Value| {
        let mut a = json!({"temperature_k": 298.15, "stages": stages, "stage_efficiency": 0.9,
            "water_ratio_kg_per_kg_feed_water": 1.0});
        if !contactor.is_null() {
            a["contactor"] = contactor;
        }
        a
    };
    let towers = |contactor: serde_json::Value,
                  absorber_contactor: serde_json::Value,
                  lime: f64,
                  t: f64,
                  stages: u32,
                  steam: f64,
                  time: f64| {
        let mut c = json!({"lime_stoichiometric_ratio": lime, "temperature_k": t,
            "stages": stages, "stage_efficiency": 0.65,
            "steam_ratio_kg_per_kg_water": steam, "contact_time_s": time,
            "absorber": absorber(stages, absorber_contactor)});
        if !contactor.is_null() {
            c["contactor"] = contactor;
        }
        Some(serde_json::from_value(c).unwrap())
    };
    let conditions =
        |contactor: serde_json::Value, lime: f64, t: f64, stages: u32, steam: f64, time: f64| {
            towers(contactor.clone(), contactor, lime, t, stages, steam, time)
        };
    let packed = |m: f64| json!({"Packed": {"height_m": m}});
    match recovery {
        "before" => {
            settings.ammonia_recovery_conditions =
                conditions(json!("SieveTray"), 1.0, 353.15, 2, 0.08, 300.0)
        }
        "after" => {
            settings.ammonia_recovery_conditions = conditions(
                json!({"Packed": {"height_m": 4.0}}),
                1.1,
                373.15,
                0,
                0.3,
                1800.0,
            )
        }
        // T1c: R2's selected packed towers of the other scales
        // (docs/r2/R2.md: 8 m / 8 m at 0.1 and 0.25, 4 m / 8 m at 0.5).
        "after8" => {
            settings.ammonia_recovery_conditions =
                towers(packed(8.0), packed(8.0), 1.1, 373.15, 0, 0.3, 1800.0)
        }
        "after48" => {
            settings.ammonia_recovery_conditions =
                towers(packed(4.0), packed(8.0), 1.1, 373.15, 0, 0.3, 1800.0)
        }
        "r1default" => {
            settings.ammonia_recovery_conditions =
                conditions(serde_json::Value::Null, 1.0, 353.15, 2, 0.08, 300.0)
        }
        "improved" => {
            settings.ammonia_recovery_conditions =
                conditions(serde_json::Value::Null, 1.1, 373.15, 32, 0.3, 1800.0)
        }
        x => settings.ammonia_recovery = x.parse().expect("recovery"),
    }
    if let (Some(conditions), Some(ratio)) = (&mut settings.ammonia_recovery_conditions, lime) {
        conditions.lime_stoichiometric_ratio = ratio;
    }
    settings
}

fn lime_override(args: &Args) -> Option<f64> {
    args.get("lime").map(|text| {
        let ratio: f64 = text.parse().expect("lime ratio");
        assert!(
            ratio.is_finite() && ratio >= 0.0,
            "finite nonnegative lime ratio required"
        );
        ratio
    })
}

fn print_lime_override(args: &Args) {
    if let Some(ratio) = lime_override(args) {
        println!(
            "# lime override {ratio}; physical recovery conditions only; sulfate/scalar rows unchanged"
        );
    }
}

fn plan(args: &Args) -> Plan {
    let settings = soda_settings(arg(args, "recovery", "0.995"), lime_override(args));
    Plan {
        case: arg(args, "case", "A").to_uppercase(),
        region: arg(args, "region", "1").parse().unwrap(),
        site: arg(args, "site", "shore").into(),
        factor: num(args, "factor", 1.0),
        rule_b: arg(args, "sell", "B") == "B",
        pipe: arg(args, "pipe", "none") == "brine",
        loans: match arg(args, "loans", "long") {
            "none" => vec![],
            l => l.split(',').map(String::from).collect(),
        },
        settings,
        orders: arg(args, "orders", "on") == "on",
        days: num(args, "days", 730.0) as u64,
        sea_km: num(args, "sea_km", 1000.0),
        freight_x: num(args, "freight_x", 1.0),
        demand: num(args, "demand", 1.0),
        export_delta: num(args, "export_delta", 0.0),
        monthly: arg(args, "monthly", "on") == "on",
        route: match arg(args, "route", "solvay") {
            "sulfate" => SodaRoute::Leblanc,
            _ => SodaRoute::Solvay,
        },
        dissolve: arg(args, "salt", "brine") == "dissolve",
        works: arg(args, "works", "none") == "shore",
    }
}

struct Sites {
    city: NodeId,
    /// T1b.1: the factory site of the shore (1 m above the water).
    shore: Option<NodeId>,
    /// The water's-edge shore point (brine and salt intakes, pipe ends).
    shore_point: Option<NodeId>,
    limestone_site: Option<NodeId>,
    coal_site: Option<NodeId>,
    brine: Option<NodeId>,
}

fn sites(world: &World, n: RegionNumber) -> Sites {
    let state = world.region(n).unwrap();
    let topology = PublicScenario::build(state.region(), state.region().knowledge()).unwrap();
    let nodes = topology.network.nodes();
    let city = state.region().truth().cities()[0].position;
    let city = nodes.values().find(|x| x.position == city).unwrap().id;
    let terminal = |m: Material| {
        topology
            .terminals
            .iter()
            .find(|t| t.material == m && t.known(state.region().knowledge()))
            .map(|t| t.node)
    };
    let nearest = |at: NodeId| {
        let at = nodes[&at].position;
        *topology
            .candidates
            .iter()
            .min_by_key(|c| {
                let p = nodes[c].position;
                (
                    u64::from(p.x_m.abs_diff(at.x_m)).pow(2)
                        + u64::from(p.z_m.abs_diff(at.z_m)).pow(2),
                    c.0,
                )
            })
            .unwrap()
    };
    let brine = terminal(Material::Brine);
    Sites {
        city,
        shore: topology
            .shore_sites
            .values()
            .next()
            .copied()
            .or(brine.map(nearest)),
        shore_point: topology.shores.values().next().copied(),
        limestone_site: terminal(Material::Limestone).map(nearest),
        coal_site: terminal(Material::FuelCarbon).map(nearest),
        brine,
    }
}

fn survey(world: &mut World, n: RegionNumber) {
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
    let survey_fee = chemifacta_economy::EconomyConfig::bundled()
        .unwrap()
        .survey_fee;
    world
        .economy_mut()
        .expense_in(
            LedgerCategory::Survey,
            SURVEYS * survey_fee,
            "調査",
            ledger_region(n),
        )
        .unwrap();
}

fn stock_kg(world: &World, n: RegionNumber, factory: u64) -> f64 {
    world.region(n).unwrap().industry().warehouse()[&factory]
        .total()
        .unwrap()
        .0 as f64
        / 1e9
}

fn demand_kg(world: &World, n: RegionNumber) -> f64 {
    world
        .economy()
        .market_view_in(n)
        .unwrap()
        .into_iter()
        .find(|v| v.component == "Na2CO3")
        .unwrap()
        .demand_kg_per_day
}

/// Sell `kg` from the factory's warehouse at its region's city (the product
/// trip on the region's network is paid first, as the game's sale does).
/// Returns (kg, revenue, product freight); None when refused (merchant cap).
fn sell(
    world: &mut World,
    n: RegionNumber,
    factory: u64,
    city: NodeId,
    kg: f64,
    exported: bool,
) -> Option<(f64, u64, u64)> {
    if kg <= 0.001 {
        return None;
    }
    world
        .with_region(n, |_, industry, economy| {
            let site = industry.factories()[&factory].site;
            let lot = industry.take_warehouse_amount(factory, "Na2CO3", kg)?;
            let (freight, days) = if site == city {
                (0, 1)
            } else {
                let quote = industry.logistics().network().route(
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
                    .expense_in(LedgerCategory::Transport, freight, "輸送", ledger_region(n))
                    .map_err(|e| PlanetError::Regional(RegionalError::Economy(e)))?;
            }
            let sale = if exported {
                economy.sell_to_export_in(n, "Na2CO3", &lot, days)
            } else {
                economy.sell_to_market_in(n, "Na2CO3", &lot, days)
            }
            .map_err(|e| PlanetError::Regional(RegionalError::Economy(e)))?;
            Ok((sale.quote.mass_kg.value, sale.quote.amount, freight))
        })
        .map_err(|e| match e {
            PlanetError::Regional(RegionalError::Economy(EconomyError::ExportCapacity {
                ..
            })) => (),
            other => panic!("sale in region {n}: {other}"),
        })
        .ok()
}

/// Deliver `kg` of the warehouse to an order of the region's city. Rolled
/// back (Err) when the inspection fails. Returns the reward.
fn deliver(world: &mut World, n: RegionNumber, factory: u64, id: &str, kg: f64) -> Option<u64> {
    let id = id.to_string();
    world
        .with_region(n, |_, industry, economy| {
            let lot = industry.take_warehouse_amount(factory, "Na2CO3", kg)?;
            let report = economy
                .submit_order_in(&id, &lot, n)
                .map_err(|e| PlanetError::Regional(RegionalError::Economy(e)))?;
            if !report.inspection.passed {
                return Err(PlanetError::Missing("inspection failed"));
            }
            Ok(report.credited_funds)
        })
        .ok()
}

const CATEGORIES: [LedgerCategory; 14] = [
    LedgerCategory::Sale,
    LedgerCategory::Export,
    LedgerCategory::OrderReward,
    LedgerCategory::Construction,
    LedgerCategory::FuelAndRawMaterial,
    LedgerCategory::Labor,
    LedgerCategory::Reagent,
    LedgerCategory::Survey,
    LedgerCategory::Transport,
    LedgerCategory::Disposal,
    LedgerCategory::Loan,
    LedgerCategory::Repayment,
    LedgerCategory::Interest,
    LedgerCategory::Upkeep,
];
fn cat_index(c: LedgerCategory) -> usize {
    CATEGORIES.iter().position(|x| *x == c).unwrap()
}
const OPERATING: [usize; 10] = [0, 1, 2, 4, 5, 6, 7, 8, 9, 13];
const SHORT: [&str; 14] = [
    "market",
    "export",
    "orders",
    "build",
    "materials",
    "wages",
    "reagent",
    "survey",
    "freight",
    "disposal",
    "loan_in",
    "principal",
    "interest",
    "upkeep",
];

/// Steps of 30-day month `m` (0-based): (m·30, (m+1)·30], step 0 in month 0.
fn month_range(m: usize, n: usize) -> (usize, usize) {
    let lo = if m == 0 { 0 } else { m * 30 + 1 };
    (lo, ((m + 1) * 30 + 1).min(n))
}

fn play(args: &Args) {
    let p = plan(args);
    print_lime_override(args);
    let case = if p.case == "C" {
        "B".to_string()
    } else {
        p.case.clone()
    };
    let mut config = PlanetConfig::bundled().unwrap();
    // Merchant freight of the factory's region under the case.
    let probe = World::new(config.clone(), SEED, Economy::new(SEED).unwrap()).unwrap();
    let freight = match case.as_str() {
        "A" => CASE_A_FREIGHT[p.region as usize - 1],
        "B" => case_b(&probe, p.region, p.sea_km, p.freight_x).freight,
        c => panic!("case {c}"),
    } - p.export_delta;
    drop(probe);
    let price = REMOTE_PRICE - freight - MARGIN;
    let merchant = price > 0.0;
    // BAL6: a merchant whose price is zero or below does not buy (the
    // economy refuses); the setting keeps the freight as it is.
    let freight_setting = freight.max(0.01);
    if p.region != 1 {
        // BAL6 P9: other cities' merchants follow the planet's rule; only
        // its distance beyond the port can be varied here.
        assert!(
            case == "B" && p.export_delta == 0.0 && p.freight_x == 1.0,
            "since BAL6, regions 2-6 take case B only (sea_km may vary)"
        );
        config.exports = Some(ExportRule {
            sea_km_beyond_port: p.sea_km.round() as u32,
        });
        let slot = config
            .slots
            .iter_mut()
            .find(|s| s.number == p.region)
            .unwrap();
        let m = slot.market.as_mut().unwrap();
        m.soda_ash_demand_multiplier *= p.demand;
        config.validate().unwrap();
    }
    let mut economy = Economy::new(SEED).unwrap();
    economy
        .credit(LedgerCategory::Sale, CAPITAL, CAPITAL_TEXT)
        .unwrap();
    let mut world = World::new(config, SEED, economy).unwrap();
    let population = world.region(1).unwrap().region().truth().cities()[0].population;
    let factor_1 = if p.region == 1 { p.demand } else { 1.0 };
    world
        .economy_mut()
        .set_market_population((population as f64 * factor_1).round() as u64)
        .unwrap();
    if p.region == 1 {
        let mut exports = ExportSettings::bundled().unwrap();
        for product in &mut exports.products {
            if product.component == "Na2CO3" {
                product.remote_freight_per_kg = freight_setting;
            }
        }
        world.economy_mut().set_export_settings(exports).unwrap();
    }
    println!(
        "# case {} route {:?} salt {} works {} region {} site {} factor {} sell {} pipe {} loans {:?} recovery {} orders {} demand x{} sea_km {} freight_x {} export_delta {}",
        p.case,
        p.route,
        if p.dissolve { "dissolve" } else { "brine" },
        p.works,
        p.region,
        p.site,
        p.factor,
        if p.rule_b { "B" } else { "A" },
        p.pipe,
        p.loans,
        arg(args, "recovery", "0.995"),
        p.orders,
        p.demand,
        p.sea_km,
        p.freight_x,
        p.export_delta
    );
    println!(
        "# merchant freight {freight:.3} silver/kg -> price {price:.3}{}",
        if merchant {
            ""
        } else {
            " (the merchant does not buy)"
        }
    );
    // The salt order, made at the bench in the first days (BAL1 convention:
    // reward earned on day 1; lab reagents and bench wages not counted).
    let salt = serde_json::from_value(json!({
        "spec": {"kind": "Beaker", "material": "Borosilicate", "capacity_m3": 0.001,
            "maximum_temperature_k": 308.15, "tare_kg": 0.05,
            "heat_capacity_j_per_k": 40.0, "ambient_conductance_w_per_k": 0.2},
        "inventory": [{"formula": "NaCl", "phase": "Solid", "mol": 2.0}],
        "temperature_k": 298.15, "bath_k": null, "mixed": false, "equilibrium_ph": null
    }))
    .unwrap();
    world.economy_mut().accept_order("salt").unwrap();
    let r = world.economy_mut().submit_order("salt", &salt).unwrap();
    assert!(r.inspection.passed, "salt inspection");

    let mut factory: Option<(u64, NodeId)> = None;
    let mut build_day = if p.region == 1 {
        Some(world.today())
    } else {
        None
    };
    let mut note = String::new();
    if p.region != 1 {
        let e = world.send_expedition(p.region).unwrap();
        note += &format!(
            "expedition {} silver, report day {}; ",
            e.cost_silver, e.arrival_day
        );
    }
    let mut initial_order = false; // soda-ash order accepted
    let mut initial_done = false;
    let mut initial_sent = false;
    let mut failed: Vec<String> = Vec::new();
    let mut days: Vec<[i64; 14]> = Vec::new();
    let mut cash = Vec::new();
    let mut loan_left = Vec::new();
    let mut produced = Vec::new();
    let mut running = 0u64;
    let mut reasons = std::collections::BTreeSet::new();
    let mut order_log: Vec<(u64, String, f64, u64)> = Vec::new();
    let mut market_kg = 0.0;
    let mut export_kg = 0.0;
    let mut first_production = None;
    for d in 0..=p.days {
        if d > 0 {
            let report = world.advance_day().unwrap();
            if report.surveyed.contains(&p.region) && p.region != 1 {
                world.establish(p.region, BaseKind::FactorySite).unwrap();
                // Samples go to the central laboratory: 2 days + the route.
                let analysis = 2 + world.config().route_days_between(p.region, 1).unwrap();
                build_day = Some(world.today() + analysis);
                note += &format!(
                    "factory site day {}, analysis {analysis} days; ",
                    world.today()
                );
            }
            if let Some((id, _)) = factory {
                let r = &report.regions[&p.region];
                if r.produced.contains(&id) {
                    running += 1;
                    first_production.get_or_insert(world.today());
                    produced.push(
                        world.region(p.region).unwrap().industry().factories()[&id]
                            .product_kg_per_day,
                    );
                } else {
                    produced.push(0.0);
                    for reason in r.factories[&id].reasons() {
                        reasons.insert(serde_json::to_string(&reason).unwrap());
                    }
                }
            } else {
                produced.push(0.0);
            }
        }
        let today = world.today();
        if build_day == Some(today) && factory.is_none() {
            survey(&mut world, p.region);
            for loan in &p.loans {
                world.economy_mut().borrow(loan).unwrap();
            }
            let s = sites(&world, p.region);
            let site = match p.site.as_str() {
                "city" => s.city,
                "shore" => s.shore.expect("shore"),
                "limestone" => s.limestone_site.expect("limestone"),
                x => NodeId(x.strip_prefix("node:").expect("site").parse().unwrap()),
            };
            let funds = world.economy().funds();
            if p.pipe {
                let from = s.shore_point.or(s.brine).unwrap();
                let q = world
                    .quote_line(p.region, LineKind::Pipeline, Some("brine"), from, site)
                    .unwrap();
                world
                    .build_line(p.region, LineKind::Pipeline, Some("brine"), from, site)
                    .unwrap();
                note += &format!(
                    "brine pipeline {:.1} km {} silver; ",
                    q.length_mm as f64 / 1e6,
                    q.construction_silver
                );
            }
            if p.works {
                let before = world.economy().funds();
                let works = world
                    .build_factory_design(
                        p.region,
                        s.shore.expect("shore"),
                        own_saltworks(),
                        FactorySize::Pilot,
                        p.factor,
                        None,
                    )
                    .unwrap();
                let f = &world.region(p.region).unwrap().industry().factories()[&works];
                note += &format!(
                    "saltworks {works} at the shore ({:.1} kg halite/day, ponds {:.0} m2) {} silver; ",
                    f.product_kg_per_day,
                    f.saltworks.as_ref().unwrap().installation.pond_area_m2,
                    before - world.economy().funds()
                );
            }
            let settings = if p.dissolve {
                dissolving(&world, p.region, &p.settings)
            } else {
                p.settings.clone()
            };
            let id = world
                .build_factory(
                    p.region,
                    site,
                    p.route,
                    settings,
                    FactorySize::Pilot,
                    p.factor,
                )
                .unwrap();
            let construction = funds - world.economy().funds();
            let f = &world.region(p.region).unwrap().industry().factories()[&id];
            note += &format!(
                "factory day {today} at node {} ({:.1} kg/day design, crew {}); build+lines {construction} silver; ",
                site.0, f.product_kg_per_day, f.crew_count
            );
            factory = Some((id, s.city));
            if p.region == 1 {
                world.economy_mut().accept_order("soda_ash").unwrap();
                initial_order = true;
            }
        }
        if let Some((id, city)) = factory {
            let n = p.region;
            // 1. The founding glassworks order (region 1, 200 kg).
            if !initial_done {
                if n == 1 {
                    if stock_kg(&world, n, id) >= 202.0
                        && let Some(reward) = deliver(&mut world, n, id, "soda_ash", 202.0)
                    {
                        initial_done = true;
                        order_log.push((today, "soda_ash".into(), 202.0, reward));
                    }
                } else if !initial_sent && stock_kg(&world, n, id) >= 202.0 {
                    world
                        .send(
                            n,
                            1,
                            RouteKind::Road,
                            ShipmentSource::Warehouse { factory: id },
                            202.0,
                        )
                        .unwrap();
                    initial_sent = true;
                    if !initial_order {
                        world.economy_mut().accept_order("soda_ash").unwrap();
                        initial_order = true;
                    }
                } else if initial_sent {
                    let lot = world
                        .region(1)
                        .unwrap()
                        .industry()
                        .depot_product_vessel()
                        .unwrap();
                    if let Some(lot) = lot {
                        let rep = world.economy_mut().submit_order("soda_ash", &lot).unwrap();
                        assert!(rep.inspection.passed);
                        world
                            .with_region(1, |_, industry, _| Ok(industry.consume_depot_product()?))
                            .unwrap();
                        initial_done = true;
                        order_log.push((
                            today,
                            "soda_ash (via road)".into(),
                            202.0,
                            rep.credited_funds,
                        ));
                    }
                }
            }
            // 2. The city's generated soda-ash orders.
            let daily = world.region(n).unwrap().industry().factories()[&id].product_kg_per_day;
            let mut hold = n == 1 && !initial_done;
            if p.orders {
                let orders = world.economy().player_view().orders;
                let open: Vec<_> = orders
                    .into_iter()
                    .filter(|o| {
                        o.region == n
                            && o.component == "Na2CO3"
                            && o.id.starts_with("demand-")
                            && !failed.contains(&o.id)
                    })
                    .collect();
                for o in &open {
                    let kg = (o.minimum_mass_kg * 1.01).ceil();
                    match o.state {
                        OrderState::Offered
                            if kg <= 20.0 * daily
                                && (o.deadline_days as f64) >= kg / daily + 3.0 =>
                        {
                            world.economy_mut().accept_order(&o.id).unwrap();
                            hold = true;
                        }
                        OrderState::Accepted => {
                            if stock_kg(&world, n, id) >= kg {
                                match deliver(&mut world, n, id, &o.id, kg) {
                                    Some(reward) => {
                                        order_log.push((today, o.id.clone(), kg, reward))
                                    }
                                    None => failed.push(o.id.clone()),
                                }
                            } else {
                                hold = true;
                            }
                        }
                        _ => {}
                    }
                }
            }
            // 3. Sales.
            if !hold {
                let kg = stock_kg(&world, n, id);
                let local = if p.rule_b && merchant {
                    kg.min(demand_kg(&world, n))
                } else {
                    kg
                };
                if let Some((m, _, _)) = sell(&mut world, n, id, city, local, false) {
                    market_kg += m;
                }
                if p.rule_b && merchant {
                    // Offer what the merchant still takes this month (its cap
                    // counts the measured pure soda ash); the rest waits.
                    let left = world
                        .economy()
                        .export_view_in(n)
                        .unwrap()
                        .into_iter()
                        .find(|v| v.component == "Na2CO3")
                        .unwrap()
                        .remaining_kg;
                    let rest = stock_kg(&world, n, id).min(left * 0.99);
                    let rest = if rest >= 1.0 { rest } else { 0.0 };
                    if let Some((m, _, _)) = sell(&mut world, n, id, city, rest, true) {
                        export_kg += m;
                    }
                }
            }
        }
        // Today's ledger lines by category.
        let view = world.economy().player_view();
        let mut row = [0i64; 14];
        for e in view
            .ledger
            .iter()
            .filter(|e| e.day == today && e.summary.is_none())
        {
            if e.description == CAPITAL_TEXT {
                continue;
            }
            row[cat_index(e.category)] += e.amount;
        }
        days.push(row);
        cash.push(view.funds as i64 - CAPITAL as i64);
        loan_left.push(
            view.loans
                .iter()
                .map(|l| l.remaining_principal)
                .sum::<u64>(),
        );
    }
    // Row d = the ledger lines of step d (0 = the setup on the first date);
    // cash[d] = the player's cash at the end of step d.
    let n_days = days.len();
    let start = 180_000i64;
    let mut running_cash = start;
    let mut check = 0i64;
    for (row, c) in days.iter().zip(&cash) {
        running_cash += row.iter().sum::<i64>();
        check = check.max((running_cash - c).abs());
    }
    println!(
        "# {note}first production day {:?}; running {running}/{} days; market {:.0} kg, merchant {:.0} kg; ledger check (max |categories - funds|) {check}",
        first_production, p.days, market_kg, export_kg
    );
    if !reasons.is_empty() {
        println!(
            "# idle reasons: {}",
            reasons.into_iter().collect::<Vec<_>>().join(" ")
        );
    }
    let rewards: u64 = order_log.iter().map(|o| o.3).sum();
    println!(
        "# orders delivered {} (reward {rewards}): {}",
        order_log.len(),
        order_log
            .iter()
            .map(|o| format!("day {} {:.0} kg {}", o.0, o.2, o.3))
            .collect::<Vec<_>>()
            .join("; ")
    );
    // Cash path rebuilt from the categories (start + cumulative), so the
    // post-processed variants share one formula.
    let path = |scale: &[f64; 14]| -> Vec<i64> {
        let mut c = start as f64;
        let mut out = Vec::with_capacity(n_days);
        for row in &days {
            for (i, v) in row.iter().enumerate() {
                c += *v as f64 * scale[i];
            }
            out.push(c.round() as i64);
        }
        out
    };
    let one = [1.0; 14];
    let base = path(&one);
    if p.monthly {
        println!(
            "month,day,cash,loan_principal_left,operating_net,{}",
            SHORT.join(",")
        );
        let months = (n_days - 1).div_ceil(30);
        for m in 0..months {
            let (lo, hi) = month_range(m, n_days);
            let mut sum = [0i64; 14];
            for row in &days[lo..hi] {
                for (s, v) in sum.iter_mut().zip(row) {
                    *s += v;
                }
            }
            let op: i64 = OPERATING.iter().map(|&i| sum[i]).sum();
            println!(
                "{},{},{},{},{op},{}",
                m + 1,
                hi - 1,
                base[hi - 1],
                loan_left[hi - 1],
                sum.iter()
                    .map(|v| v.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            );
        }
    }
    let summary = |label: &str, c: &[i64]| {
        let (min_day, min) = c
            .iter()
            .enumerate()
            .min_by_key(|(_, v)| **v)
            .map(|(d, v)| (d, *v))
            .unwrap();
        let negative = c.iter().position(|v| *v < 0);
        // First 30-day month whose operating net is positive, and the first
        // after which every later month's whole cash change is positive.
        let months = (n_days - 1).div_ceil(30);
        let month_net = |m: usize, ops: bool| -> i64 {
            let (lo, hi) = month_range(m, n_days);
            days[lo..hi]
                .iter()
                .map(|row| {
                    if ops {
                        OPERATING.iter().map(|&i| row[i]).sum::<i64>()
                    } else {
                        row.iter().sum::<i64>()
                    }
                })
                .sum()
        };
        let op_month = (0..months).find(|&m| month_net(m, true) > 0).map(|m| m + 1);
        let cash_month = (0..months)
            .find(|&m| (m..months).all(|k| month_net(k, false) > 0))
            .map(|m| m + 1);
        let at = |day: usize| c[day.min(n_days - 1)];
        println!(
            "{label},{},{},{},{},{},{min},{min_day},{},{},{},{}",
            at(1),
            at(90),
            at(180),
            at(365),
            at(n_days - 1),
            negative.map_or("none".into(), |d| format!(
                "day {d} (month {})",
                d.max(1).div_ceil(30)
            )),
            op_month.map_or("none".into(), |m| m.to_string()),
            cash_month.map_or("none".into(), |m| m.to_string()),
            loan_left[n_days - 1],
        );
    };
    println!(
        "variant,cash_day1,cash90,cash180,cash365,cash_end,minimum,minimum_day,first_negative,first_operating_positive_month,cash_positive_from_month,loan_principal_left"
    );
    summary("base", &base);
    for (label, idx) in [
        ("upkeep", 13usize),
        ("wages", 5),
        ("interest", 12),
        ("orders", 2),
        ("freight", 8),
    ] {
        for x in [0.5, 1.5] {
            let mut s = one;
            s[idx] = x;
            summary(&format!("{label}x{x}"), &path(&s));
        }
    }
    if p.freight_x != 1.0 {
        let mut s = one;
        s[8] = p.freight_x;
        summary(&format!("freight_all_x{}", p.freight_x), &path(&s));
    }
}

// ---------------------------------------------------------------- rank

/// One measured combination of `rank`: silver per product tonne.
#[derive(Default)]
struct Cost {
    construction: u64,
    lines: u64,
    line_note: String,
    produced_kg: f64,
    running: u64,
    plant_days: u64,
    materials: i64,
    feed_freight: i64,
    product_freight: i64,
    disposal: i64,
    wages: i64,
    upkeep: i64,
    /// SALT1b-3 (`+works`): the own saltworks measured alone over the same
    /// days (all its costs with construction / 10 years, and the wet salt it
    /// made), and the wet salt the soda works drew from its warehouses.
    saltworks: Option<(f64, f64)>,
    own_salt_kg: f64,
}

/// SALT1b-3: `count` own saltworks (PILOT `factor`) at the shore's site of a
/// fresh game, alone: warm-up 3 days, then `days` measured. Returns all their
/// costs over the measured days (construction / 10 years included) and the
/// wet salt made. Ledger lines are not per factory, so the soda works'
/// share is charged per kg of the salt it draws (decision 6).
fn saltworks_alone(
    seed: u64,
    region: RegionNumber,
    factor: f64,
    count: usize,
    days: u64,
) -> std::result::Result<(f64, f64), String> {
    let mut economy = Economy::new(seed).unwrap();
    economy
        .credit(LedgerCategory::Sale, CAPITAL, CAPITAL_TEXT)
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), seed, economy).unwrap();
    let population = world.region(1).unwrap().region().truth().cities()[0].population;
    world
        .economy_mut()
        .set_market_population(population)
        .unwrap();
    open_region(&mut world, seed, region);
    let shore = sites(&world, region).shore.ok_or("shore")?;
    let mut ids = Vec::new();
    let mut construction = 0u64;
    for _ in 0..count {
        let before = world.economy().funds();
        ids.push(
            world
                .build_factory_design(
                    region,
                    shore,
                    own_saltworks(),
                    FactorySize::Pilot,
                    factor,
                    None,
                )
                .map_err(|e| format!("saltworks: {e}"))?,
        );
        construction += before - world.economy().funds();
    }
    for _ in 0..3 {
        world.advance_day().map_err(|e| e.to_string())?;
    }
    let (mut cost, mut made) = (0i64, 0.0);
    for _ in 0..days {
        let report = world.advance_day().map_err(|e| e.to_string())?;
        for id in &ids {
            if report.regions[&region].produced.contains(id) {
                let f = &world.region(region).unwrap().industry().factories()[id];
                made += f.outputs["product-salt"].total().unwrap().0 as f64 / 1e9;
            }
        }
        let today = world.today();
        for e in world.economy().player_view().ledger {
            if e.day == today && e.summary.is_none() && e.amount < 0 {
                cost -= e.amount;
            }
        }
    }
    Ok((
        cost as f64 + construction as f64 / 3650.0 * days as f64,
        made,
    ))
}

/// SALT1b-3: the wet salt held in the saltworks' warehouses.
fn saltworks_held(world: &World, region: RegionNumber, ids: &[u64]) -> f64 {
    let industry = world.region(region).unwrap().industry();
    ids.iter()
        .filter_map(|id| industry.warehouse().get(id))
        .map(|w| w.total().unwrap().0 as f64 / 1e9)
        .sum()
}

/// A fresh region-1 game (comparison capital, everything surveyed), lines
/// built first, then `count` factories at `site`; warm-up until every plant
/// produced 3 days running (at most 40 days), then `days` measured. All
/// product goes to the city's market each day (its trip paid; the revenue is
/// not used). Returns None when the plant cannot be built.
#[allow(clippy::too_many_arguments)]
/// PROC5b.1 analysis: make a region's factory sites available the way the
/// game does (region 1: home; others: expedition report, then a factory
/// site), then apply the fully surveyed knowledge without the survey fee.
fn open_region(world: &mut World, seed: u64, region: RegionNumber) {
    if region != 1 {
        world.send_expedition(region).unwrap();
        loop {
            let report = world.advance_day().unwrap();
            if report.surveyed.contains(&region) {
                break;
            }
        }
        world.establish(region, BaseKind::FactorySite).unwrap();
    }
    let fresh = world.config().generate_region(seed, region).unwrap();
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

#[allow(clippy::too_many_arguments)] // the rank case plus its region
fn measure_cost(
    seed: u64,
    region: RegionNumber,
    site_name: &str,
    route: SodaRoute,
    settings: SodaSettings,
    transport: &str,
    factor: f64,
    count: usize,
    days: u64,
    dissolve: bool,
    works: bool,
) -> std::result::Result<Cost, String> {
    let mut economy = Economy::new(seed).unwrap();
    economy
        .credit(LedgerCategory::Sale, CAPITAL, CAPITAL_TEXT)
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), seed, economy).unwrap();
    let population = world.region(1).unwrap().region().truth().cities()[0].population;
    world
        .economy_mut()
        .set_market_population(population)
        .unwrap();
    open_region(&mut world, seed, region);
    let s = sites(&world, region);
    let site = match site_name {
        "city" => s.city,
        "shore" => s.shore.ok_or("shore")?,
        "limestone" => s.limestone_site.ok_or("limestone")?,
        "coal" => s.coal_site.ok_or("coal")?,
        x => NodeId(x.strip_prefix("node:").ok_or("site")?.parse().unwrap()),
    };
    let settings = if dissolve {
        dissolving(&world, region, &settings)
    } else {
        settings
    };
    let quote = world
        .quote_factory(
            region,
            site,
            route,
            settings.clone(),
            FactorySize::Pilot,
            factor,
        )
        .map_err(|e| format!("quote: {e}"))?;
    let source = |m: Material| {
        quote
            .feeds
            .iter()
            .find(|f| f.material == m)
            .map(|f| f.source.node)
    };
    let mut out = Cost::default();
    // T1c: the ammonia recovery the conditions reach (the process model).
    if route == SodaRoute::Solvay {
        let plan = chemifacta_industry::ProcessPlan::solve(
            &chemifacta_process::ProcessModel::soda().unwrap(),
            route,
            quote.settings.clone(),
        )
        .map_err(|e| format!("plan: {e}"))?;
        if let Some(r) = plan.metrics.ammonia_recovery_fraction {
            out.line_note += &format!("recovery {r:.6}; ");
        }
    }
    let mut wanted: Vec<(LineKind, Option<&str>, Option<NodeId>)> = Vec::new();
    if transport.contains("brine") {
        wanted.push((LineKind::Pipeline, Some("brine"), source(Material::Brine)));
    }
    if transport.contains("water") {
        let intake = quote.intake.map(|i| quote.intakes[i].node);
        wanted.push((
            LineKind::Pipeline,
            Some("water"),
            intake.or(source(Material::Water)),
        ));
    }
    if transport.contains("wagon") {
        wanted.push((LineKind::Wagonway, None, source(Material::Limestone)));
    }
    for (kind, cargo, from) in wanted {
        let Some(from) = from else {
            out.line_note += &format!("{kind:?}{cargo:?}: no such feed; ");
            continue;
        };
        if from == site {
            out.line_note += &format!("{kind:?}{cargo:?}: at the site; ");
            continue;
        }
        match world.quote_line(region, kind, cargo, from, site) {
            Ok(q) => {
                let before = world.economy().funds();
                world
                    .build_line(region, kind, cargo, from, site)
                    .map_err(|e| e.to_string())?;
                out.lines += before - world.economy().funds();
                out.line_note += &format!(
                    "{kind:?}{} {:.2} km {} silver; ",
                    cargo.map(|c| format!("({c})")).unwrap_or_default(),
                    q.length_mm as f64 / 1e6,
                    q.construction_silver
                );
            }
            Err(e) => out.line_note += &format!("{kind:?}{cargo:?}: not built ({e}); "),
        }
    }
    let mut saltworks = Vec::new();
    if works {
        let shore = s.shore.ok_or("shore")?;
        for _ in 0..count {
            let before = world.economy().funds();
            saltworks.push(
                world
                    .build_factory_design(
                        region,
                        shore,
                        own_saltworks(),
                        FactorySize::Pilot,
                        factor,
                        None,
                    )
                    .map_err(|e| format!("saltworks: {e}"))?,
            );
            out.construction += before - world.economy().funds();
        }
        out.saltworks = Some(saltworks_alone(seed, region, factor, count, days)?);
    }
    let mut ids = Vec::new();
    for _ in 0..count {
        let before = world.economy().funds();
        let id = world
            .build_factory(
                region,
                site,
                route,
                settings.clone(),
                FactorySize::Pilot,
                factor,
            )
            .map_err(|e| format!("build: {e}"))?;
        out.construction += before - world.economy().funds();
        ids.push(id);
    }
    let sell_all = |world: &mut World| -> i64 {
        let mut freight = 0i64;
        for &id in &ids {
            let kg = stock_kg(world, region, id);
            if kg > 0.001 {
                freight += sell(world, region, id, s.city, kg, false).map_or(0, |x| x.2) as i64;
            }
        }
        freight
    };
    let mut streak = 0;
    for _ in 0..40 {
        let report = world.advance_day().map_err(|e| e.to_string())?;
        let all = ids
            .iter()
            .all(|id| report.regions[&region].produced.contains(id));
        streak = if all { streak + 1 } else { 0 };
        sell_all(&mut world);
        if streak == 3 {
            break;
        }
    }
    let mut freight = 0i64;
    for _ in 0..days {
        let held = saltworks_held(&world, region, &saltworks);
        let report = world.advance_day().map_err(|e| e.to_string())?;
        let mut made = 0.0;
        for id in &saltworks {
            if report.regions[&region].produced.contains(id) {
                let f = &world.region(region).unwrap().industry().factories()[id];
                made += f.outputs["product-salt"].total().unwrap().0 as f64 / 1e9;
            }
        }
        out.own_salt_kg += held + made - saltworks_held(&world, region, &saltworks);
        for &id in &ids {
            for reason in report.regions[&region].factories[&id].reasons() {
                let r = serde_json::to_string(&reason).unwrap();
                if !out.line_note.contains(&r) {
                    out.line_note += &format!("idle {r}; ");
                }
            }
            if report.regions[&region].produced.contains(&id) {
                out.running += 1;
                out.produced_kg +=
                    world.region(region).unwrap().industry().factories()[&id].product_kg_per_day;
            }
        }
        out.plant_days += ids.len() as u64;
        out.product_freight += sell_all(&mut world);
        // Today's ledger lines (read every day: lines older than 90 days are
        // merged into monthly rows, W4).
        let today = world.today();
        for e in world.economy().player_view().ledger {
            if e.day != today || e.summary.is_some() {
                continue;
            }
            let a = -e.amount;
            match e.category {
                LedgerCategory::FuelAndRawMaterial | LedgerCategory::Reagent => out.materials += a,
                LedgerCategory::Transport => freight += a,
                LedgerCategory::Disposal => out.disposal += a,
                LedgerCategory::Labor => out.wages += a,
                LedgerCategory::Upkeep => out.upkeep += a,
                _ => {}
            }
        }
    }
    out.feed_freight = freight - out.product_freight;
    Ok(out)
}

fn rank(args: &Args) {
    print_lime_override(args);
    let seed: u64 = num(args, "seed", SEED as f64) as u64;
    let region: RegionNumber = arg(args, "region", "1").parse().expect("region");
    let days = num(args, "days", 30.0) as u64;
    let list = |key: &str, default: &str| -> Vec<String> {
        arg(args, key, default)
            .split(',')
            .map(String::from)
            .collect()
    };
    let sites_ = list("sites", "city,shore,limestone,coal");
    let methods = list("methods", "sulfate,r1default,improved,r2best,0.995");
    let transports = list("transports", "none,brine,brine+water,brine+water+wagon");
    let factors = list("factors", "0.25,1");
    let counts = list("counts", "1,3");
    println!(
        "# rank: seed {seed}, region {region}, {days} measured days; silver per product t; capital = (factories + lines) / 10 years"
    );
    println!(
        "factor,count,method,transport,site,kg_day,running,total_t,materials_t,feed_freight_t,product_freight_t,disposal_t,wages_t,upkeep_t,capital_t,construction,lines,saltworks_silver_per_kg,own_salt_kg_t,allocated_total_t,note"
    );
    println!(
        "# SALT1b-3 `+works`: total_t holds every cost of the own saltworks; allocated_total_t takes them out (the saltworks measured alone over the same days) and charges the salt drawn at the saltworks' silver per wet kg"
    );
    for factor in &factors {
        for count in &counts {
            for method in &methods {
                // T1c: `r2best` is R2's selected conditions for the scale
                // (shortest simple payback, docs/r2/R2.md): packed 8 m / 8 m
                // up to 0.25, 4 m / 8 m at 0.5, 4 m / 4 m at 1.
                let factor_value: f64 = factor.parse().unwrap();
                // SALT1b-3: `+salt` dissolves the merchant's salt, `+works`
                // adds the works' own saltworks.
                let dissolve = method.contains("+salt");
                let works = method.contains("+works");
                let bare = method.split('+').next().unwrap();
                // R3c: `<method>:p<N>` adds N pre-heater trays.
                let (name, trays) = bare
                    .split_once(":p")
                    .map_or((bare, None), |(n, t)| (n, Some(t)));
                let (route, base) = match name {
                    "sulfate" => (SodaRoute::Leblanc, "0.995"),
                    "r2best" if factor_value <= 0.25 => (SodaRoute::Solvay, "after8"),
                    "r2best" if factor_value <= 0.5 => (SodaRoute::Solvay, "after48"),
                    "r2best" => (SodaRoute::Solvay, "after"),
                    r => (SodaRoute::Solvay, r),
                };
                let recovery = trays.map_or_else(|| base.to_string(), |t| format!("{base}:p{t}"));
                let recovery = recovery.as_str();
                for transport in &transports {
                    for site in &sites_ {
                        let f: f64 = factor.parse().unwrap();
                        let c: usize = count.parse().unwrap();
                        match measure_cost(
                            seed,
                            region,
                            site,
                            route,
                            soda_settings(recovery, lime_override(args)),
                            transport,
                            f,
                            c,
                            days,
                            dissolve,
                            works,
                        ) {
                            Ok(o) => {
                                let t = o.produced_kg / 1000.0;
                                let per = |v: i64| v as f64 / t;
                                let capital =
                                    (o.construction + o.lines) as f64 / 3650.0 * days as f64 / t;
                                let total = per(o.materials)
                                    + per(o.feed_freight)
                                    + per(o.product_freight)
                                    + per(o.disposal)
                                    + per(o.wages)
                                    + per(o.upkeep)
                                    + capital;
                                let (sw_per_kg, allocated) = match o.saltworks {
                                    Some((cost, made)) if made > 0.0 => {
                                        let per_kg = cost / made;
                                        (
                                            format!("{per_kg:.3}"),
                                            total - cost / t + o.own_salt_kg * per_kg / t,
                                        )
                                    }
                                    Some(_) => ("none made".into(), f64::NAN),
                                    None => (String::new(), total),
                                };
                                println!(
                                    "{factor},{count},{method},{transport},{site},{:.1},{}/{},{total:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{capital:.1},{},{},{sw_per_kg},{:.1},{allocated:.1},\"{}\"",
                                    o.produced_kg / days as f64,
                                    o.running,
                                    o.plant_days,
                                    per(o.materials),
                                    per(o.feed_freight),
                                    per(o.product_freight),
                                    per(o.disposal),
                                    per(o.wages),
                                    per(o.upkeep),
                                    o.construction,
                                    o.lines,
                                    o.own_salt_kg / t,
                                    o.line_note.replace('"', "\"\"")
                                );
                            }
                            Err(e) => {
                                println!("{factor},{count},{method},{transport},{site},error,{e}")
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- inputs

/// BAL6: the quoted day of one plant, input by input (kg per product t and
/// silver per product t at the bundled prices; the quoted trip's freight per
/// product t), with crew, construction and upkeep. A quote only: no day is
/// run. `size=pilot|industry`.
fn inputs(args: &Args) {
    print_lime_override(args);
    let seed: u64 = num(args, "seed", SEED as f64) as u64;
    let costs = chemifacta_industry::Costs::bundled().unwrap();
    let list = |key: &str, default: &str| -> Vec<String> {
        arg(args, key, default)
            .split(',')
            .map(String::from)
            .collect()
    };
    let size = match arg(args, "size", "pilot") {
        "industry" => FactorySize::Industry,
        _ => FactorySize::Pilot,
    };
    let mut economy = Economy::new(seed).unwrap();
    economy
        .credit(LedgerCategory::Sale, CAPITAL, CAPITAL_TEXT)
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), seed, economy).unwrap();
    let region: RegionNumber = arg(args, "region", "1").parse().expect("region");
    open_region(&mut world, seed, region);
    let s = sites(&world, region);
    if region != 1 {
        println!("# region {region}, quoted on day {}", world.today());
    }
    println!(
        "site,method,factor,size,port,material,chemical,kg_day,kg_per_t,price,silver_per_t,route_km,trip_silver_per_t"
    );
    for site_name in list("sites", "city,shore") {
        let site = match site_name.as_str() {
            "city" => s.city,
            "limestone" => s.limestone_site.expect("limestone"),
            "coal" => s.coal_site.expect("coal"),
            _ => s.shore.unwrap(),
        };
        for method in list("methods", "sulfate,r2best") {
            for factor in list("factors", "0.25,1") {
                let f: f64 = factor.parse().unwrap();
                let (route, recovery) = match method.as_str() {
                    "sulfate" => (SodaRoute::Leblanc, "0.995"),
                    "r2best" if f <= 0.25 => (SodaRoute::Solvay, "after8"),
                    "r2best" if f <= 0.5 => (SodaRoute::Solvay, "after48"),
                    "r2best" => (SodaRoute::Solvay, "after"),
                    r => (SodaRoute::Solvay, r),
                };
                let q = match world.quote_factory(
                    region,
                    site,
                    route,
                    soda_settings(recovery, lime_override(args)),
                    size,
                    f,
                ) {
                    Ok(q) => q,
                    Err(e) => {
                        println!("{site_name},{method},{factor},{size:?},error,{e}");
                        continue;
                    }
                };
                let t = q.product_kg_per_day / 1000.0;
                println!(
                    "{site_name},{method},{factor},{size:?},plant,product {:.3} kg/day; crew {}; construction {}; upkeep {}/day; operating {}/day",
                    q.product_kg_per_day,
                    q.crew_count,
                    q.construction_silver,
                    q.upkeep_silver_per_day,
                    q.operating_silver_per_day
                );
                // PROC5b.1 analysis: the capacity limits behind the quote.
                let c = &q.capacity;
                println!(
                    "{site_name},{method},{factor},{size:?},capacity,product {:.3} kg/day; wet {:.3} ({}); heat {:.3} ({}); recovery contact {}; design {:.3}",
                    c.product_kg_per_day,
                    c.volume_limit_kg_per_day,
                    c.wet_bottleneck,
                    c.heat_limit_kg_per_day,
                    c.thermal_bottleneck,
                    c.recovery_volume_limit_kg_per_day
                        .map_or_else(|| "none".to_string(), |v| format!("{v:.3}")),
                    c.design_limit_kg_per_day
                );
                for u in &c.unit_heat_limits {
                    println!(
                        "{site_name},{method},{factor},{size:?},heat:{},required {:.1} W of available {:.1} W at the reference flow; limit {:.3} kg/day",
                        u.unit,
                        u.required_watts_at_reference_flow,
                        u.available_watts,
                        u.product_kg_per_day
                    );
                }
                for feed in &q.feeds {
                    let price = |m: Material, formula: &str| match (m, formula) {
                        (Material::Brine, "H2O") => costs.water_per_kg,
                        (Material::Brine, _) => costs.brine_salt_per_kg,
                        (Material::Salt, _) => costs.salt_per_kg,
                        (Material::Limestone, _) => costs.limestone_per_kg,
                        (Material::ReducingCarbon | Material::FuelCarbon, _) => costs.carbon_per_kg,
                        (Material::Water, _) => costs.water_per_kg,
                        (Material::SulfuricAcid, _) => costs.sulfuric_acid_per_kg,
                        (Material::Sulfur, _) => costs.sulfur_per_kg,
                        (Material::Ammonia, _) => costs.ammonia_per_kg,
                        (Material::CarbonDioxide, _) => costs.co2_per_kg,
                        _ => 0.0,
                    };
                    let km = feed.route.length_mm as f64 / 1e6;
                    let trip = feed.route.cost_microcredits as f64 / 1e6 / t;
                    for (chemical, m) in feed.daily_stock.entries() {
                        let kg = m.0 as f64 / 1e9;
                        let p = price(feed.material, chemical.formula());
                        println!(
                            "{site_name},{method},{factor},{size:?},{},{:?},{},{kg:.3},{:.2},{p},{:.1},{km:.2},{trip:.1}",
                            feed.port,
                            feed.material,
                            chemical.formula(),
                            kg / t,
                            kg / t * p,
                        );
                    }
                }
                for (port, stock) in &q.outputs {
                    for (chemical, m) in stock.entries() {
                        println!(
                            "{site_name},{method},{factor},{size:?},out:{port},,{},{:.3},{:.2},,,,",
                            chemical.formula(),
                            m.0 as f64 / 1e9,
                            m.0 as f64 / 1e9 / t
                        );
                    }
                }
            }
        }
    }
}

fn main() {
    let mut argv = std::env::args().skip(1);
    let mode = argv.next().unwrap_or_else(|| "prices".into());
    let args: Args = argv
        .map(|a| {
            let (k, v) = a.split_once('=').expect("key=value");
            (k.to_string(), v.to_string())
        })
        .collect();
    match mode.as_str() {
        "prices" => prices(&args),
        "play" => play(&args),
        "rank" => rank(&args),
        "inputs" => inputs(&args),
        m => panic!("mode {m}: prices or play"),
    }
}
