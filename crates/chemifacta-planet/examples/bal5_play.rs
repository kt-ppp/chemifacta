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
    Economy, EconomyConfig, EconomyError, ExportSettings, LedgerCategory, OrderState,
    regional::{
        FactoryDesign, FactoryProduct, FactorySize, LeadChamberPilotConditions, LineKind,
        RegionalError, ShipmentSource,
    },
};
use chemifacta_industry::{
    Costs, Material, public::PublicScenario, saltworks::SaltworksConditions,
    scenario::fully_surveyed_knowledge,
};
use chemifacta_lab::sulfuric_acid::{AbsorberDesign, ContactorDesign, SulfurSource};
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
            let settings = if p.dissolve {
                dissolving(&world, p.region, &p.settings)
            } else {
                p.settings.clone()
            };
            if p.pipe {
                let from = s.shore_point.or(s.brine).unwrap();
                let fq = world
                    .quote_factory(
                        p.region,
                        site,
                        p.route,
                        settings.clone(),
                        FactorySize::Pilot,
                        p.factor,
                    )
                    .unwrap();
                let brine_flow: u64 = fq
                    .feeds
                    .iter()
                    .filter(|f| f.material == Material::Brine)
                    .map(|f| f.route.request.amount.0)
                    .sum();
                let q = world
                    .quote_pipeline_for_flow(p.region, "brine", from, site, brine_flow)
                    .unwrap();
                world
                    .build_pipeline_for_flow(p.region, "brine", from, site, brine_flow)
                    .unwrap();
                note += &format!(
                    "brine pipeline ({} mm) {:.1} km {} silver; ",
                    q.diameter_mm.unwrap_or(150),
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
    /// PERF3b: measured days on which a soda works' (or own saltworks')
    /// daily recipe changed (the re-solves), the limestone of the produced
    /// days' lots (kg), and the produced lots' Na2CO3 and total mass (kg)
    /// (and the own saltworks' NaCl and total salt, kg).
    resolved_days: u64,
    saltworks_resolved_days: u64,
    limestone_kg: f64,
    product_na2co3_kg: f64,
    product_lot_kg: f64,
    salt_nacl_kg: f64,
    salt_lot_kg: f64,
}

type Stock = chemifacta_environment::Stock;

/// PERF3b: a works' daily recipe (its rated product and every daily lot).
fn recipe_of(world: &World, region: RegionNumber, id: u64) -> (u64, Vec<Stock>) {
    let f = &world.region(region).unwrap().industry().factories()[&id];
    (
        f.product_kg_per_day.to_bits(),
        f.feeds
            .iter()
            .map(|p| p.daily_stock.clone())
            .chain(f.outputs.values().cloned())
            .collect(),
    )
}

/// PERF3b: the mass (kg) of `formula` (any phase) and the total mass (kg)
/// of a stock.
fn share_kg(stock: &Stock, formula: &str) -> (f64, f64) {
    let canonical =
        chemifacta_environment::Chemical::new(formula, chemifacta_environment::Phase::Solid)
            .unwrap();
    let part = stock
        .entries()
        .iter()
        .filter(|(c, _)| c.formula() == canonical.formula())
        .map(|(_, m)| m.0 as f64 / 1e9)
        .sum();
    (part, stock.total().unwrap().0 as f64 / 1e9)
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
        let result = if kind == LineKind::Pipeline {
            let id = cargo.expect("pipeline cargo");
            let flow: u64 = quote
                .feeds
                .iter()
                .filter(|f| f.material.cargo() == id)
                .map(|f| f.route.request.amount.0)
                .sum();
            world
                .quote_pipeline_for_flow(region, id, from, site, flow)
                .and_then(|q| {
                    let before = world.economy().funds();
                    world.build_pipeline_for_flow(region, id, from, site, flow)?;
                    Ok((q, before - world.economy().funds()))
                })
        } else {
            world
                .quote_line(region, kind, cargo, from, site)
                .and_then(|q| {
                    let before = world.economy().funds();
                    world.build_line(region, kind, cargo, from, site)?;
                    Ok((q, before - world.economy().funds()))
                })
        };
        match result {
            Ok((q, paid)) => {
                out.lines += paid;
                out.line_note += &format!(
                    "{kind:?}{} {:.2} km {} silver; ",
                    cargo
                        .map(|c| match q.diameter_mm {
                            Some(d) => format!("({c} {d}mm)"),
                            None => format!("({c})"),
                        })
                        .unwrap_or_default(),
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
        let recipes: Vec<_> = ids
            .iter()
            .map(|&id| recipe_of(&world, region, id))
            .collect();
        let salt_recipes: Vec<_> = saltworks
            .iter()
            .map(|&id| recipe_of(&world, region, id))
            .collect();
        let report = world.advance_day().map_err(|e| e.to_string())?;
        if ids
            .iter()
            .zip(&recipes)
            .any(|(&id, r)| recipe_of(&world, region, id) != *r)
        {
            out.resolved_days += 1;
        }
        if saltworks
            .iter()
            .zip(&salt_recipes)
            .any(|(&id, r)| recipe_of(&world, region, id) != *r)
        {
            out.saltworks_resolved_days += 1;
        }
        let mut made = 0.0;
        for id in &saltworks {
            if report.regions[&region].produced.contains(id) {
                let f = &world.region(region).unwrap().industry().factories()[id];
                made += f.outputs["product-salt"].total().unwrap().0 as f64 / 1e9;
                let (nacl, total) = share_kg(&f.outputs["product-salt"], "NaCl");
                out.salt_nacl_kg += nacl;
                out.salt_lot_kg += total;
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
                let f = &world.region(region).unwrap().industry().factories()[&id];
                out.produced_kg += f.product_kg_per_day;
                out.limestone_kg += f
                    .feeds
                    .iter()
                    .filter(|p| p.material == Material::Limestone)
                    .map(|p| p.daily_stock.total().unwrap().0 as f64 / 1e9)
                    .sum::<f64>();
                if let Some(product) = f.outputs.get("product") {
                    let (na2co3, total) = share_kg(product, "Na2CO3");
                    out.product_na2co3_kg += na2co3;
                    out.product_lot_kg += total;
                }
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
        "factor,count,method,transport,site,kg_day,running,total_t,materials_t,feed_freight_t,product_freight_t,disposal_t,wages_t,upkeep_t,capital_t,construction,lines,saltworks_silver_per_kg,own_salt_kg_t,allocated_total_t,note,resolved_days,limestone_kg_t,product_purity,saltworks_resolved_days,salt_purity"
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
                                    "{factor},{count},{method},{transport},{site},{:.1},{}/{},{total:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{capital:.1},{},{},{sw_per_kg},{:.1},{allocated:.1},\"{}\",{},{:.3},{:.6},{},{:.6}",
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
                                    o.line_note.replace('"', "\"\""),
                                    o.resolved_days,
                                    o.limestone_kg / t,
                                    o.product_na2co3_kg / o.product_lot_kg,
                                    o.saltworks_resolved_days,
                                    o.salt_nacl_kg / o.salt_lot_kg,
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
                        let p = feed
                            .silver_per_kg
                            .unwrap_or_else(|| price(feed.material, chemical.formula()));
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

// ---------------------------------------------------------------- bal7_audit

fn make_audit_world(capital: u64, demand: f64) -> World {
    let config = PlanetConfig::bundled().unwrap();
    let mut economy = Economy::new(SEED).unwrap();
    if capital > 0 {
        economy
            .credit(LedgerCategory::Sale, capital, CAPITAL_TEXT)
            .unwrap();
    }
    let mut world = World::new(config, SEED, economy).unwrap();
    let population = world.region(1).unwrap().region().truth().cities()[0].population;
    world
        .economy_mut()
        .set_market_population((population as f64 * demand).round() as u64)
        .unwrap();
    world
}

fn lead_conditions(source: SulfurSource, towers: bool) -> LeadChamberPilotConditions {
    LeadChamberPilotConditions {
        source,
        nitre_per_100_sulfur: if towers { 4.0 } else { 8.0 },
        glover: towers,
        absorber: towers.then_some(AbsorberDesign {
            contactor: ContactorDesign::Packed { height_m: 10.0 },
            stages: 0,
        }),
        ..LeadChamberPilotConditions::default()
    }
}

fn quote_feed_breakdown(
    q: &chemifacta_economy::regional::FactoryQuote,
    costs: &Costs,
    prices: &chemifacta_economy::regional::MerchantPrices,
) -> (f64, f64, f64) {
    let wages = q.crew_count as f64 * 100.0;
    let mut materials = 0.0;
    let mut freight = 0.0;
    let salt_price = prices
        .salt
        .as_ref()
        .map_or(prices.imported_salt_per_kg, |s| s.silver_per_kg);
    for f in &q.feeds {
        let kg = f.daily_stock.total().unwrap().0 as f64 / 1e9;
        let p = f.silver_per_kg.unwrap_or(match f.material {
            Material::Brine => 0.0,
            Material::Water => costs.water_per_kg,
            Material::Salt => salt_price,
            Material::Limestone => costs.limestone_per_kg,
            Material::ReducingCarbon | Material::FuelCarbon => costs.carbon_per_kg,
            Material::SulfuricAcid => prices.sulfuric_acid_per_kg,
            Material::Sulfur => costs.sulfur_per_kg,
            Material::Pyrite => costs.pyrite_per_kg,
            Material::Nitre => prices.nitre_per_kg,
            Material::Ammonia => costs.ammonia_per_kg,
            Material::CarbonDioxide => costs.co2_per_kg,
            _ => 0.0,
        });
        let m_cost = if f.material == Material::Brine {
            f.daily_stock
                .entries()
                .iter()
                .map(|(chem, m)| {
                    let ckg = m.0 as f64 / 1e9;
                    let rate = if chem.formula() == "H2O" {
                        costs.water_per_kg
                    } else {
                        costs.brine_salt_per_kg
                    };
                    ckg * rate
                })
                .sum()
        } else {
            kg * p
        };
        materials += m_cost;
        freight += f.route.cost_microcredits as f64 / 1e6;
    }
    let other = q.operating_silver_per_day as f64 - wages - materials - freight;
    (materials, freight, other)
}

fn quotes(args: &Args) {
    let _ = args;
    let mut world = make_audit_world(CAPITAL, 1.0);
    let costs = Costs::bundled().unwrap();

    println!("# LOANS");
    println!(
        "kind,principal,annual_percent,years,term_days,day1_payment,day1_principal,day1_interest,total_interest,total_repayment"
    );
    for q in world.economy().loan_quotes() {
        println!(
            "{},{},{},{},{},{},{},{},{},{}",
            q.kind,
            q.principal,
            q.annual_interest_percent,
            q.repayment_years,
            q.term_days,
            q.daily_payment,
            q.daily_principal,
            q.daily_interest,
            q.total_interest,
            q.total_repayment
        );
    }

    for n in 2..=6u32 {
        open_region(&mut world, SEED, n);
    }
    survey(&mut world, 1);

    println!("# EXPEDITIONS");
    println!("region,cost_silver,route_days,arrival_day");
    {
        let probe = make_audit_world(CAPITAL, 1.0);
        for n in 2..=6u32 {
            let ex = probe.quote_expedition(n).unwrap();
            let route_days = probe.config().route_days_between(n, 1).unwrap();
            println!("{n},{},{},{},", ex.cost_silver, route_days, ex.arrival_day);
        }
    }

    println!("# MARKETS_EXPORTS");
    println!(
        "region,component,population,demand_kg_day,marginal_price_zero_supply,merchant_salt_silver_kg,export_price_per_kg,export_monthly_cap_kg"
    );
    for n in 1..=6u32 {
        let mp = world.merchant_prices(n).unwrap();
        let salt_p = mp
            .salt
            .as_ref()
            .map_or(mp.imported_salt_per_kg, |s| s.silver_per_kg);
        let mviews = world.economy().market_view_in(n).unwrap();
        let eviews = world.economy().export_view_in(n).unwrap();
        for mv in mviews {
            let ev = eviews.iter().find(|e| e.component == mv.component);
            let (ep, ecap) = ev.map_or((0.0, 0.0), |e| (e.export_price_per_kg, e.monthly_cap_kg));
            println!(
                "{n},{},{},{:.2},{:.4},{salt_p:.4},{ep:.4},{ecap:.1}",
                mv.component, mv.population, mv.demand_kg_per_day, mv.marginal_price_per_kg
            );
        }
    }

    println!("# LAB_REAGENTS");
    println!("formula,silver_per_mol,per_100ml_1m_silver");
    for rp in &EconomyConfig::bundled().unwrap().reagent_prices {
        println!(
            "{},{},{:.4}",
            rp.formula,
            rp.silver_per_mol,
            rp.silver_per_mol * 0.1
        );
    }

    println!("# BUILD_QUOTES");
    println!(
        "region,site,route,size,factor,component,product_kg_day,crew,construction,upkeep_day,operating_day,wages_day,materials_day,freight_day,other_op_day,quote_silver_per_t"
    );
    for n in [1u32, 2u32] {
        let s = sites(&world, n);
        let mp = world.merchant_prices(n).unwrap();
        for (site_name, site) in [("city", s.city), ("shore", s.shore.expect("shore"))] {
            for factor in [0.1, 0.25, 0.5, 1.0] {
                let mut designs: Vec<(&str, FactoryDesign)> = vec![
                    (
                        "saltworks_trad",
                        FactoryDesign::Saltworks(SaltworksConditions::traditional()),
                    ),
                    ("saltworks_solar085", own_saltworks()),
                    (
                        "saltworks_solar100_nodry",
                        FactoryDesign::Saltworks(SaltworksConditions {
                            drying_fraction: 0.0,
                            ..SaltworksConditions::improved(1.0)
                        }),
                    ),
                    (
                        "lead_sulfur_notower",
                        FactoryDesign::LeadChamber(lead_conditions(SulfurSource::Sulfur, false)),
                    ),
                    (
                        "lead_sulfur_towers",
                        FactoryDesign::LeadChamber(lead_conditions(SulfurSource::Sulfur, true)),
                    ),
                    (
                        "lead_pyrite_towers",
                        FactoryDesign::LeadChamber(lead_conditions(SulfurSource::Pyrite, true)),
                    ),
                    (
                        "sulfate",
                        FactoryDesign::Soda {
                            route: SodaRoute::Leblanc,
                            settings: Box::new(soda_settings("0.995", None)),
                        },
                    ),
                    (
                        "ammonia_before",
                        FactoryDesign::Soda {
                            route: SodaRoute::Solvay,
                            settings: Box::new(soda_settings("before", None)),
                        },
                    ),
                    (
                        "ammonia_after_p4_lime12",
                        FactoryDesign::Soda {
                            route: SodaRoute::Solvay,
                            settings: Box::new(soda_settings("after:p4", Some(1.2))),
                        },
                    ),
                ];
                let diss = dissolving(&world, n, &soda_settings("after:p4", Some(1.2)));
                designs.push((
                    "ammonia_dissolve_after_p4_lime12",
                    FactoryDesign::Soda {
                        route: SodaRoute::Solvay,
                        settings: Box::new(diss),
                    },
                ));
                for (rname, design) in designs {
                    let comp = match &design {
                        FactoryDesign::Saltworks(_) => "NaCl",
                        FactoryDesign::LeadChamber(_) => "H2SO4",
                        FactoryDesign::Soda { .. } => "Na2CO3",
                    };
                    match world.quote_factory_design(
                        n,
                        site,
                        design,
                        FactorySize::Pilot,
                        factor,
                        None,
                    ) {
                        Ok(q) => {
                            let (mat, fr, oth) = quote_feed_breakdown(&q, &costs, &mp);
                            let wages = q.crew_count as f64 * 100.0;
                            let daily = q.operating_silver_per_day as f64
                                + q.upkeep_silver_per_day as f64
                                + q.construction_silver as f64 / 3650.0;
                            let per_t = daily / (q.product_kg_per_day / 1000.0);
                            println!(
                                "{n},{site_name},{rname},Pilot,{factor},{comp},{:.3},{},{},{},{},{:.0},{:.1},{:.1},{:.1},{per_t:.1}",
                                q.product_kg_per_day,
                                q.crew_count,
                                q.construction_silver,
                                q.upkeep_silver_per_day,
                                q.operating_silver_per_day,
                                wages,
                                mat,
                                fr,
                                oth
                            );
                        }
                        Err(e) => println!(
                            "{n},{site_name},{rname},Pilot,{factor},{comp},error,{e},,,,,,,,,"
                        ),
                    }
                }
            }
        }
    }

    println!("# LINES");
    println!("region,name,kind,cargo,km,construction,upkeep_day,capacity_kg_day");
    for n in [1u32, 2u32] {
        let s = sites(&world, n);
        let shore = s.shore.expect("shore");
        let shore_pt = s.shore_point.or(s.brine).expect("shore_pt");
        let water_node = world
            .quote_factory_design(
                n,
                shore,
                FactoryDesign::Soda {
                    route: SodaRoute::Solvay,
                    settings: Box::new(soda_settings("after:p4", Some(1.2))),
                },
                FactorySize::Pilot,
                0.25,
                None,
            )
            .ok()
            .and_then(|q| q.intake.map(|i| q.intakes[i].node));
        let mut line_specs = vec![
            (
                "brine_shore_to_city",
                LineKind::Pipeline,
                Some("brine"),
                shore_pt,
                s.city,
            ),
            (
                "brine_shore_pt_to_shore",
                LineKind::Pipeline,
                Some("brine"),
                shore_pt,
                shore,
            ),
        ];
        if let Some(wn) = water_node {
            line_specs.push((
                "water_to_shore",
                LineKind::Pipeline,
                Some("water"),
                wn,
                shore,
            ));
            line_specs.push((
                "water_to_city",
                LineKind::Pipeline,
                Some("water"),
                wn,
                s.city,
            ));
        }
        if let Some(ls) = s.limestone_site {
            line_specs.push(("wagon_lime_city", LineKind::Wagonway, None, ls, s.city));
            line_specs.push(("wagon_lime_shore", LineKind::Wagonway, None, ls, shore));
        }
        if let Some(cs) = s.coal_site {
            line_specs.push(("wagon_coal_city", LineKind::Wagonway, None, cs, s.city));
            line_specs.push(("wagon_coal_shore", LineKind::Wagonway, None, cs, shore));
        }
        for (lname, kind, cargo, from, to) in line_specs {
            if from == to {
                continue;
            }
            match world.quote_line(n, kind, cargo, from, to) {
                Ok(q) => println!(
                    "{n},{lname},{kind:?},{},{:.2},{},{},{:.1}",
                    cargo.unwrap_or("none"),
                    q.length_mm as f64 / 1e6,
                    q.construction_silver,
                    q.upkeep_silver_per_day,
                    q.cargo_capacity_grams_per_day as f64 / 1000.0
                ),
                Err(e) => println!(
                    "{n},{lname},{kind:?},{},error,{e},,",
                    cargo.unwrap_or("none")
                ),
            }
        }
    }
}

#[derive(Clone)]
enum AuditAction {
    Borrow(&'static str),
    Survey(u32),
    Expedition(u32),
    BuildSaltworks {
        region: u32,
        site: &'static str,
        solar: f64,
        drying: bool,
        factor: f64,
    },
    BuildLeadChamber {
        region: u32,
        site: &'static str,
        source: SulfurSource,
        towers: bool,
        factor: f64,
    },
    BuildSoda {
        region: u32,
        site: &'static str,
        route: SodaRoute,
        recovery: &'static str,
        lime: Option<f64>,
        dissolve: bool,
        factor: f64,
        pipe_brine: bool,
        pipe_water: bool,
    },
}

struct ScheduledAction {
    day: u64,
    wait_region_ready: Option<u32>,
    action: AuditAction,
    done: bool,
}

impl ScheduledAction {
    fn at(day: u64, action: AuditAction) -> Self {
        Self {
            day,
            wait_region_ready: None,
            action,
            done: false,
        }
    }
    fn when_ready(region: u32, min_day: u64, action: AuditAction) -> Self {
        Self {
            day: min_day,
            wait_region_ready: Some(region),
            action,
            done: false,
        }
    }
}

fn pick_site(world: &World, region: u32, site: &str) -> NodeId {
    let s = sites(world, region);
    match site {
        "city" => s.city,
        "shore" => s.shore.expect("shore"),
        "limestone" => s.limestone_site.expect("limestone"),
        x => NodeId(x.strip_prefix("node:").expect("site").parse().unwrap()),
    }
}

fn maybe_build_pipe(
    world: &mut World,
    region: u32,
    cargo: &str,
    from: NodeId,
    to: NodeId,
) -> Option<u64> {
    if from == to {
        return None;
    }
    let exists = world
        .region(region)
        .unwrap()
        .industry()
        .lines()
        .values()
        .any(|l| {
            l.kind == LineKind::Pipeline
                && l.cargo.as_deref() == Some(cargo)
                && (l.to == to || l.from == to)
        });
    if exists {
        return None;
    }
    let flow = world
        .suggested_pipeline_flow(region, cargo, from, to)
        .unwrap_or(0);
    let q = world
        .quote_pipeline_for_flow(region, cargo, from, to, flow)
        .ok()?;
    match world.build_pipeline_for_flow(region, cargo, from, to, flow) {
        Ok(_) => Some(q.construction_silver),
        Err(_) => None,
    }
}

struct AuditFactory {
    region: u32,
    id: u64,
    city: NodeId,
    product: FactoryProduct,
    daily_product_kg: f64,
    purity_est: f64,
    salt_feed_kg: f64,
    acid_feed_kg: f64,
}

fn factory_purity_est(world: &World, region: u32, id: u64) -> f64 {
    let f = &world.region(region).unwrap().industry().factories()[&id];
    let port = f.product().port();
    let comp = f.product().component();
    if let Some(stock) = f.outputs.get(port) {
        let total = stock.total().map_or(0, |g| g.0) as f64;
        if total > 0.0 {
            let pure: f64 = stock
                .entries()
                .iter()
                .filter(|(c, _)| {
                    (comp == "NaCl" && c.formula() == "ClNa")
                        || (comp == "H2SO4" && c.formula() == "H2O4S")
                        || (comp == "Na2CO3" && c.formula() == "CNa2O3")
                })
                .map(|(_, g)| g.0 as f64)
                .sum();
            return (pure / total).clamp(0.1, 1.0);
        }
    }
    1.0
}

fn sell_factory_product(
    world: &mut World,
    af: &AuditFactory,
    kg: f64,
    exported: bool,
) -> Option<(f64, u64, u64)> {
    if kg <= 0.001 {
        return None;
    }
    let component = af.product.component();
    let cargo = af.product.cargo();
    world
        .with_region(af.region, |_, industry, economy| {
            let site = industry.factories()[&af.id].site;
            let lot = industry.take_warehouse_amount(af.id, component, kg)?;
            let (freight, days) = if site == af.city {
                (0, 1)
            } else {
                let quote = industry.logistics().network().route(
                    industry.logistics().catalog(),
                    &FreightRequest {
                        from: site,
                        to: af.city,
                        cargo: cargo.into(),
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
                        ledger_region(af.region),
                    )
                    .map_err(|e| PlanetError::Regional(RegionalError::Economy(e)))?;
            }
            let sale = if exported {
                economy.sell_to_export_in(af.region, component, &lot, days)
            } else {
                economy.sell_to_market_in(af.region, component, &lot, days)
            }
            .map_err(|e| PlanetError::Regional(RegionalError::Economy(e)))?;
            Ok((sale.quote.mass_kg.value, sale.quote.amount, freight))
        })
        .map_err(|e| match e {
            PlanetError::Regional(RegionalError::Economy(EconomyError::ExportCapacity {
                ..
            })) => (),
            other => panic!("sale in region {}: {other}", af.region),
        })
        .ok()
}

fn deliver_component(
    world: &mut World,
    region: u32,
    factory: u64,
    component: &str,
    id: &str,
    kg: f64,
) -> Option<u64> {
    let id = id.to_string();
    world
        .with_region(region, |_, industry, economy| {
            let lot = industry.take_warehouse_amount(factory, component, kg)?;
            let report = economy
                .submit_order_in(&id, &lot, region)
                .map_err(|e| PlanetError::Regional(RegionalError::Economy(e)))?;
            if !report.inspection.passed {
                return Err(PlanetError::Missing("inspection failed"));
            }
            Ok(report.credited_funds)
        })
        .ok()
}

fn scenario_actions(name: &str, args: &Args) -> Vec<ScheduledAction> {
    let pipe_str = arg(args, "pipe", "none");
    let lime = lime_override(args);
    match name {
        // Path 1a: Saltworks solar 0.85 factor=0.25, NO LOAN, selling NaCl on R1 market
        "p1_salt_solo_025" => vec![
            ScheduledAction::at(1, AuditAction::Survey(1)),
            ScheduledAction::at(
                1,
                AuditAction::BuildSaltworks {
                    region: 1,
                    site: "shore",
                    solar: 0.85,
                    drying: true,
                    factor: 0.25,
                },
            ),
        ],
        // Path 1b: Saltworks solar 0.85 factor=0.5, NO LOAN (test affordability / survival)
        "p1b_salt_solo_05" => vec![
            ScheduledAction::at(1, AuditAction::Survey(1)),
            ScheduledAction::at(
                1,
                AuditAction::BuildSaltworks {
                    region: 1,
                    site: "shore",
                    solar: 0.85,
                    drying: true,
                    factor: 0.5,
                },
            ),
        ],
        // Path 1c: Saltworks factor=0.25 Day 1 (no loan) -> Day 90 (post-research) small loan + Ammonia after:p4 lime=1.2 factor=0.25
        "p1c_salt_to_ammonia" => vec![
            ScheduledAction::at(1, AuditAction::Survey(1)),
            ScheduledAction::at(
                1,
                AuditAction::BuildSaltworks {
                    region: 1,
                    site: "shore",
                    solar: 0.85,
                    drying: true,
                    factor: 0.25,
                },
            ),
            ScheduledAction::at(90, AuditAction::Borrow("small")),
            ScheduledAction::at(
                90,
                AuditAction::BuildSoda {
                    region: 1,
                    site: "city",
                    route: SodaRoute::Solvay,
                    recovery: "after:p4",
                    lime: Some(1.2),
                    dissolve: true,
                    factor: 0.25,
                    pipe_brine: false,
                    pipe_water: false,
                },
            ),
        ],
        // Path 1d: Day 1 Saltworks 0.5 (NO LOAN) -> Day 510 Ammonia dissolve 0.1 (NO LOAN)
        "p1d_noloan_salt05_dissolve_01" => vec![
            ScheduledAction::at(1, AuditAction::Survey(1)),
            ScheduledAction::at(
                1,
                AuditAction::BuildSaltworks {
                    region: 1,
                    site: "shore",
                    solar: 0.85,
                    drying: true,
                    factor: 0.5,
                },
            ),
            ScheduledAction::at(
                510,
                AuditAction::BuildSoda {
                    region: 1,
                    site: "city",
                    route: SodaRoute::Solvay,
                    recovery: "after:p4",
                    lime: Some(1.2),
                    dissolve: true,
                    factor: 0.1,
                    pipe_brine: false,
                    pipe_water: false,
                },
            ),
        ],
        // Path 1e: Day 1 Saltworks 0.5 (NO LOAN) -> Day 840 Ammonia dissolve 0.25 (NO LOAN)
        "p1e_noloan_salt05_dissolve_025" => vec![
            ScheduledAction::at(1, AuditAction::Survey(1)),
            ScheduledAction::at(
                1,
                AuditAction::BuildSaltworks {
                    region: 1,
                    site: "shore",
                    solar: 0.85,
                    drying: true,
                    factor: 0.5,
                },
            ),
            ScheduledAction::at(
                840,
                AuditAction::BuildSoda {
                    region: 1,
                    site: "city",
                    route: SodaRoute::Solvay,
                    recovery: "after:p4",
                    lime: Some(1.2),
                    dissolve: true,
                    factor: 0.25,
                    pipe_brine: false,
                    pipe_water: false,
                },
            ),
        ],
        // Path 1f: Day 1 Saltworks 0.5 (NO LOAN) -> Day 780 LeadChamber 0.1 -> Day 930 Sulfate 0.25 (NO LOAN)
        "p1f_noloan_salt05_lead01_sulfate025" => vec![
            ScheduledAction::at(1, AuditAction::Survey(1)),
            ScheduledAction::at(
                1,
                AuditAction::BuildSaltworks {
                    region: 1,
                    site: "shore",
                    solar: 0.85,
                    drying: true,
                    factor: 0.5,
                },
            ),
            ScheduledAction::at(
                780,
                AuditAction::BuildLeadChamber {
                    region: 1,
                    site: "city",
                    source: SulfurSource::Sulfur,
                    towers: true,
                    factor: 0.1,
                },
            ),
            ScheduledAction::at(
                930,
                AuditAction::BuildSoda {
                    region: 1,
                    site: "city",
                    route: SodaRoute::Leblanc,
                    recovery: "0.995",
                    lime: None,
                    dissolve: false,
                    factor: 0.25,
                    pipe_brine: false,
                    pipe_water: false,
                },
            ),
        ],
        // Path 1g: Day 1 Saltworks 0.25 (NO LOAN) -> Day 780 Ammonia dissolve 0.1 (NO LOAN)
        "p1g_noloan_salt025_dissolve_01" => vec![
            ScheduledAction::at(1, AuditAction::Survey(1)),
            ScheduledAction::at(
                1,
                AuditAction::BuildSaltworks {
                    region: 1,
                    site: "shore",
                    solar: 0.85,
                    drying: true,
                    factor: 0.25,
                },
            ),
            ScheduledAction::at(
                780,
                AuditAction::BuildSoda {
                    region: 1,
                    site: "city",
                    route: SodaRoute::Solvay,
                    recovery: "after:p4",
                    lime: Some(1.2),
                    dissolve: true,
                    factor: 0.1,
                    pipe_brine: false,
                    pipe_water: false,
                },
            ),
        ],
        // Path 2a: Sulfate only (factor=0.25, small loan) over 2yr term
        "p2_sulfate_only_small" => vec![
            ScheduledAction::at(1, AuditAction::Survey(1)),
            ScheduledAction::at(1, AuditAction::Borrow("small")),
            ScheduledAction::at(
                1,
                AuditAction::BuildSoda {
                    region: 1,
                    site: "city",
                    route: SodaRoute::Leblanc,
                    recovery: "0.995",
                    lime: None,
                    dissolve: false,
                    factor: 0.25,
                    pipe_brine: false,
                    pipe_water: false,
                },
            ),
        ],
        // Path 2b: Sulfate Day 1 (small loan) -> Day 90 add small loan + Ammonia after:p4 lime=1.2 factor=0.25
        "p2b_sulfate_then_ammonia" => vec![
            ScheduledAction::at(1, AuditAction::Survey(1)),
            ScheduledAction::at(1, AuditAction::Borrow("small")),
            ScheduledAction::at(
                1,
                AuditAction::BuildSoda {
                    region: 1,
                    site: "city",
                    route: SodaRoute::Leblanc,
                    recovery: "0.995",
                    lime: None,
                    dissolve: false,
                    factor: 0.25,
                    pipe_brine: false,
                    pipe_water: false,
                },
            ),
            ScheduledAction::at(90, AuditAction::Borrow("long")),
            ScheduledAction::at(
                90,
                AuditAction::BuildSoda {
                    region: 1,
                    site: "shore",
                    route: SodaRoute::Solvay,
                    recovery: "after:p4",
                    lime: Some(1.2),
                    dissolve: false,
                    factor: 0.25,
                    pipe_brine: false,
                    pipe_water: false,
                },
            ),
        ],
        // Path 3c: LeadChamber(Sulfur, towers, 0.1) solo with small loan
        "p3c_lead_01_solo_small" => vec![
            ScheduledAction::at(1, AuditAction::Survey(1)),
            ScheduledAction::at(1, AuditAction::Borrow("small")),
            ScheduledAction::at(
                1,
                AuditAction::BuildLeadChamber {
                    region: 1,
                    site: "city",
                    source: SulfurSource::Sulfur,
                    towers: true,
                    factor: 0.1,
                },
            ),
        ],
        // Path 3a: LeadChamber(Sulfur, towers, 0.1) + Sulfate(0.25) with long loan
        "p3_lead_01_sulfate_025_long" => vec![
            ScheduledAction::at(1, AuditAction::Survey(1)),
            ScheduledAction::at(1, AuditAction::Borrow("long")),
            ScheduledAction::at(
                1,
                AuditAction::BuildLeadChamber {
                    region: 1,
                    site: "city",
                    source: SulfurSource::Sulfur,
                    towers: true,
                    factor: 0.1,
                },
            ),
            ScheduledAction::at(
                1,
                AuditAction::BuildSoda {
                    region: 1,
                    site: "city",
                    route: SodaRoute::Leblanc,
                    recovery: "0.995",
                    lime: None,
                    dissolve: false,
                    factor: 0.25,
                    pipe_brine: false,
                    pipe_water: false,
                },
            ),
        ],
        // Path 3b: LeadChamber(Sulfur, towers, 0.25) + Sulfate(0.5) with long loan
        "p3b_lead_025_sulfate_05_long" => vec![
            ScheduledAction::at(1, AuditAction::Survey(1)),
            ScheduledAction::at(1, AuditAction::Borrow("long")),
            ScheduledAction::at(
                1,
                AuditAction::BuildLeadChamber {
                    region: 1,
                    site: "city",
                    source: SulfurSource::Sulfur,
                    towers: true,
                    factor: 0.25,
                },
            ),
            ScheduledAction::at(
                1,
                AuditAction::BuildSoda {
                    region: 1,
                    site: "city",
                    route: SodaRoute::Leblanc,
                    recovery: "0.995",
                    lime: None,
                    dissolve: false,
                    factor: 0.5,
                    pipe_brine: false,
                    pipe_water: false,
                },
            ),
        ],
        // Path 4a: Unresearched Ammonia before factor=0.25 city+brine pipe, long loan
        "p4a_r1_before_025_long" => vec![
            ScheduledAction::at(1, AuditAction::Survey(1)),
            ScheduledAction::at(1, AuditAction::Borrow("long")),
            ScheduledAction::at(
                1,
                AuditAction::BuildSoda {
                    region: 1,
                    site: "city",
                    route: SodaRoute::Solvay,
                    recovery: "before",
                    lime: None,
                    dissolve: false,
                    factor: 0.25,
                    pipe_brine: true,
                    pipe_water: false,
                },
            ),
        ],
        // Path 4b: Wait 90d research -> Day 90 long loan + Ammonia after:p4 lime=1.2 0.25 -> Day 365 add +0.75 (total scale 1.0)
        "p4b_r1_after_p4_025_to_1" => vec![
            ScheduledAction::at(1, AuditAction::Survey(1)),
            ScheduledAction::at(90, AuditAction::Borrow("long")),
            ScheduledAction::at(
                90,
                AuditAction::BuildSoda {
                    region: 1,
                    site: "city",
                    route: SodaRoute::Solvay,
                    recovery: "after:p4",
                    lime: Some(1.2),
                    dissolve: false,
                    factor: 0.25,
                    pipe_brine: true,
                    pipe_water: false,
                },
            ),
            ScheduledAction::at(
                365,
                AuditAction::BuildSoda {
                    region: 1,
                    site: "city",
                    route: SodaRoute::Solvay,
                    recovery: "after:p4",
                    lime: Some(1.2),
                    dissolve: false,
                    factor: 1.0,
                    pipe_brine: false,
                    pipe_water: false,
                },
            ),
        ],
        // Path 4c: Ammonia after:p4 lime=1.2 factor=0.25 at shore WITH water pipe vs brine pipe
        "p4c_r1_shore_waterpipe_025" => vec![
            ScheduledAction::at(1, AuditAction::Survey(1)),
            ScheduledAction::at(1, AuditAction::Borrow("long")),
            ScheduledAction::at(
                1,
                AuditAction::BuildSoda {
                    region: 1,
                    site: "shore",
                    route: SodaRoute::Solvay,
                    recovery: "after:p4",
                    lime: Some(1.2),
                    dissolve: false,
                    factor: 0.25,
                    pipe_brine: true,
                    pipe_water: true,
                },
            ),
        ],
        // Path 5: Own Saltworks(shore solar 0.85, 0.25) + Ammonia(city, dissolve, after:p4 lime=1.2, 0.25), long loan
        "p5_own_salt_dissolve_025" => vec![
            ScheduledAction::at(1, AuditAction::Survey(1)),
            ScheduledAction::at(1, AuditAction::Borrow("long")),
            ScheduledAction::at(
                1,
                AuditAction::BuildSaltworks {
                    region: 1,
                    site: "shore",
                    solar: 0.85,
                    drying: true,
                    factor: 0.25,
                },
            ),
            ScheduledAction::at(
                1,
                AuditAction::BuildSoda {
                    region: 1,
                    site: "city",
                    route: SodaRoute::Solvay,
                    recovery: "after:p4",
                    lime: Some(1.2),
                    dissolve: true,
                    factor: 0.25,
                    pipe_brine: false,
                    pipe_water: false,
                },
            ),
        ],
        // Path 6a: Direct R2 coastal expansion (Day 1 expedition -> R2 ready -> long loan + Ammonia after:p4 lime=1.2 f=1.0, sell=B)
        "p6a_r2_direct_after_f1" => vec![
            ScheduledAction::at(1, AuditAction::Expedition(2)),
            ScheduledAction::when_ready(2, 1, AuditAction::Borrow("long")),
            ScheduledAction::when_ready(
                2,
                1,
                AuditAction::BuildSoda {
                    region: 2,
                    site: "city",
                    route: SodaRoute::Solvay,
                    recovery: "after:p4",
                    lime: Some(1.2),
                    dissolve: false,
                    factor: 1.0,
                    pipe_brine: true,
                    pipe_water: false,
                },
            ),
        ],
        // Path 6b: R2 with 2x factor=1.0 (1069 kg/d > 805 kg/d R2 demand -> uses 6.80/kg export merchant!), sell=B
        "p6b_r2_direct_after_f2" => vec![
            ScheduledAction::at(1, AuditAction::Expedition(2)),
            ScheduledAction::when_ready(2, 1, AuditAction::Borrow("long")),
            ScheduledAction::when_ready(
                2,
                1,
                AuditAction::BuildSoda {
                    region: 2,
                    site: "city",
                    route: SodaRoute::Solvay,
                    recovery: "after:p4",
                    lime: Some(1.2),
                    dissolve: false,
                    factor: 1.0,
                    pipe_brine: true,
                    pipe_water: false,
                },
            ),
            ScheduledAction::when_ready(
                2,
                1,
                AuditAction::BuildSoda {
                    region: 2,
                    site: "city",
                    route: SodaRoute::Solvay,
                    recovery: "after:p4",
                    lime: Some(1.2),
                    dissolve: false,
                    factor: 1.0,
                    pipe_brine: false,
                    pipe_water: false,
                },
            ),
        ],
        // Path 6c: Staged R1 Saltworks -> Day 90 R1 Ammonia 0.25 (small loan) -> Day 270 Expedition R2 -> R2 Ammonia 1.0 (long loan)
        "p6c_staged_r1_to_r2" => vec![
            ScheduledAction::at(1, AuditAction::Survey(1)),
            ScheduledAction::at(
                1,
                AuditAction::BuildSaltworks {
                    region: 1,
                    site: "shore",
                    solar: 0.85,
                    drying: true,
                    factor: 0.25,
                },
            ),
            ScheduledAction::at(90, AuditAction::Borrow("small")),
            ScheduledAction::at(
                90,
                AuditAction::BuildSoda {
                    region: 1,
                    site: "city",
                    route: SodaRoute::Solvay,
                    recovery: "after:p4",
                    lime: Some(1.2),
                    dissolve: true,
                    factor: 0.25,
                    pipe_brine: false,
                    pipe_water: false,
                },
            ),
            ScheduledAction::at(270, AuditAction::Expedition(2)),
            ScheduledAction::when_ready(2, 270, AuditAction::Borrow("long")),
            ScheduledAction::when_ready(
                2,
                270,
                AuditAction::BuildSoda {
                    region: 2,
                    site: "shore",
                    route: SodaRoute::Solvay,
                    recovery: "after:p4",
                    lime: Some(1.2),
                    dissolve: false,
                    factor: 1.0,
                    pipe_brine: false,
                    pipe_water: false,
                },
            ),
        ],
        // Single parameterized scenario (great for scale matrix sweeps)
        "single" => {
            let region: u32 = arg(args, "region", "1").parse().unwrap();
            let factor = num(args, "factor", 0.25);
            let loans = arg(args, "loans", "long");
            let route_s = arg(args, "route", "after_p4");
            let site_str = match arg(args, "site", "city") {
                "shore" => "shore",
                "limestone" => "limestone",
                _ => "city",
            };
            let pb = pipe_str == "brine" || pipe_str == "both";
            let pw = pipe_str == "water" || pipe_str == "both";
            let mut v = Vec::new();
            if region == 1 {
                v.push(ScheduledAction::at(1, AuditAction::Survey(1)));
            } else {
                v.push(ScheduledAction::at(1, AuditAction::Expedition(region)));
            }
            if loans != "none" {
                for l in loans.split(',') {
                    let kind = match l {
                        "small" => "small",
                        "medium" => "medium",
                        "large" => "large",
                        _ => "long",
                    };
                    if region == 1 {
                        v.push(ScheduledAction::at(1, AuditAction::Borrow(kind)));
                    } else {
                        v.push(ScheduledAction::when_ready(
                            region,
                            1,
                            AuditAction::Borrow(kind),
                        ));
                    }
                }
            }
            let build = match route_s {
                "sulfate" => AuditAction::BuildSoda {
                    region,
                    site: site_str,
                    route: SodaRoute::Leblanc,
                    recovery: "0.995",
                    lime: None,
                    dissolve: false,
                    factor,
                    pipe_brine: false,
                    pipe_water: pw,
                },
                "before" => AuditAction::BuildSoda {
                    region,
                    site: site_str,
                    route: SodaRoute::Solvay,
                    recovery: "before",
                    lime: lime.or(None),
                    dissolve: false,
                    factor,
                    pipe_brine: pb,
                    pipe_water: pw,
                },
                "after_p4_dissolve" => AuditAction::BuildSoda {
                    region,
                    site: site_str,
                    route: SodaRoute::Solvay,
                    recovery: "after:p4",
                    lime: Some(lime.unwrap_or(1.2)),
                    dissolve: true,
                    factor,
                    pipe_brine: pb,
                    pipe_water: pw,
                },
                "saltworks" => AuditAction::BuildSaltworks {
                    region,
                    site: site_str,
                    solar: 0.85,
                    drying: true,
                    factor,
                },
                _ => AuditAction::BuildSoda {
                    region,
                    site: site_str,
                    route: SodaRoute::Solvay,
                    recovery: "after:p4",
                    lime: Some(lime.unwrap_or(1.2)),
                    dissolve: false,
                    factor,
                    pipe_brine: pb,
                    pipe_water: pw,
                },
            };
            if region == 1 {
                v.push(ScheduledAction::at(1, build));
            } else {
                v.push(ScheduledAction::when_ready(region, 1, build));
            }
            v
        }
        other => panic!("unknown audit scenario: {other}"),
    }
}

fn audit(args: &Args) {
    let scenario = arg(args, "scenario", "p4a_r1_before_025_long");
    let total_days = num(args, "days", 730.0) as u64;
    let capital = arg(args, "capital", "100000000")
        .parse::<u64>()
        .expect("capital");
    let rule_b = arg(args, "sell", "B") == "B";
    let orders_on = arg(args, "orders", "on") == "on";
    let market_cap = arg(args, "market_cap", "all");
    let sea_km = num(args, "sea_km", 1000.0);
    let demand_x = num(args, "demand", 1.0);
    let monthly = arg(args, "monthly", "off") == "on";

    let mut config = PlanetConfig::bundled().unwrap();
    config.exports = Some(ExportRule {
        sea_km_beyond_port: sea_km.round() as u32,
    });
    for slot in &mut config.slots {
        if let Some(m) = slot.market.as_mut() {
            m.soda_ash_demand_multiplier *= demand_x;
        }
    }
    config.validate().unwrap();

    let mut economy = Economy::new(SEED).unwrap();
    if capital > 0 {
        economy
            .credit(LedgerCategory::Sale, capital, CAPITAL_TEXT)
            .unwrap();
    }
    let mut world = World::new(config, SEED, economy).unwrap();
    let pop1 = world.region(1).unwrap().region().truth().cities()[0].population;
    world
        .economy_mut()
        .set_market_population((pop1 as f64 * demand_x).round() as u64)
        .unwrap();

    // Salt order (Day 1 bench)
    let salt_beaker = serde_json::from_value(json!({
        "spec": {"kind": "Beaker", "material": "Borosilicate", "capacity_m3": 0.001,
            "maximum_temperature_k": 308.15, "tare_kg": 0.05,
            "heat_capacity_j_per_k": 40.0, "ambient_conductance_w_per_k": 0.2},
        "inventory": [{"formula": "NaCl", "phase": "Solid", "mol": 2.0}],
        "temperature_k": 298.15, "bath_k": null, "mixed": false, "equilibrium_ph": null
    }))
    .unwrap();
    world.economy_mut().accept_order("salt").unwrap();
    let salt_rep = world
        .economy_mut()
        .submit_order("salt", &salt_beaker)
        .unwrap();
    assert!(salt_rep.inspection.passed);

    let mut actions = scenario_actions(scenario, args);
    let mut ready_day: BTreeMap<u32, u64> = BTreeMap::from([(1, 1)]);
    let mut factories: Vec<AuditFactory> = Vec::new();
    let mut active_regions: BTreeMap<u32, ()> = BTreeMap::from([(1, ())]);
    let mut initial_order = false;
    let mut initial_sent: Option<(u32, u64)> = None;
    let mut initial_done = false;
    let mut failed: Vec<String> = Vec::new();

    let mut min_real_cash_before_build = (world.economy().funds() as i64) - (capital as i64);
    let mut real_affordable = true;

    let mut daily_cats: Vec<[i64; 14]> = Vec::new();
    let mut cash_series: Vec<i64> = Vec::new();
    // ECON1b: the planet day of every cash value, and the first soda works.
    let mut day_series: Vec<u64> = Vec::new();
    let mut first_soda: Option<(u64, usize)> = None;
    let mut loan_left_series: Vec<u64> = Vec::new();
    let mut arrears_series: Vec<u64> = Vec::new();
    let mut paid_off_day: Option<u64> = None;
    let mut had_loan = false;

    let mut soda_prod_kg = 0.0;
    let mut soda_market_kg = 0.0;
    let mut soda_market_silver = 0u64;
    let mut soda_export_kg = 0.0;
    let mut soda_export_silver = 0u64;
    let mut salt_market_kg = 0.0;
    let mut salt_market_silver = 0u64;
    let mut acid_market_kg = 0.0;
    let mut acid_market_silver = 0u64;
    let mut reasons = std::collections::BTreeSet::new();

    for d in 0..=total_days {
        if d > 0 {
            let report = world.advance_day().unwrap();
            let t = world.today();
            for &r in &report.surveyed {
                world.establish(r, BaseKind::FactorySite).unwrap();
                survey(&mut world, r);
                active_regions.insert(r, ());
                let analysis = 2 + world.config().route_days_between(r, 1).unwrap();
                ready_day.insert(r, t + analysis);
                println!(
                    "# day {t}: R{r} expedition report -> factory site established + surveyed, analysis ready day {}",
                    t + analysis
                );
            }
            for af in &factories {
                if let Some(rr) = report.regions.get(&af.region) {
                    if rr.produced.contains(&af.id) {
                        if af.product == FactoryProduct::SodaAsh {
                            soda_prod_kg += af.daily_product_kg;
                        }
                    } else if let Some(fd) = rr.factories.get(&af.id) {
                        for reason in fd.reasons() {
                            reasons.insert(format!(
                                "R{}:{}:{}",
                                af.region,
                                af.id,
                                serde_json::to_string(&reason).unwrap()
                            ));
                        }
                    }
                }
            }
        }
        let today = world.today();

        for act in &mut actions {
            if act.done || today < act.day {
                continue;
            }
            if let Some(wr) = act.wait_region_ready
                && ready_day.get(&wr).is_none_or(|&rd| today < rd)
            {
                continue;
            }
            act.done = true;
            match &act.action {
                AuditAction::Borrow(kind) => {
                    world.economy_mut().borrow(kind).unwrap();
                    had_loan = true;
                    println!(
                        "# day {today}: borrow {kind} (real_cash_after={})",
                        world.economy().funds() as i64 - capital as i64
                    );
                }
                AuditAction::Survey(r) => {
                    survey(&mut world, *r);
                    active_regions.insert(*r, ());
                    println!(
                        "# day {today}: survey R{r} (real_cash_after={})",
                        world.economy().funds() as i64 - capital as i64
                    );
                }
                AuditAction::Expedition(r) => {
                    let e = world.send_expedition(*r).unwrap();
                    println!(
                        "# day {today}: send expedition R{r} cost={} arrival={}",
                        e.cost_silver, e.arrival_day
                    );
                }
                AuditAction::BuildSaltworks {
                    region,
                    site,
                    solar,
                    drying,
                    factor,
                } => {
                    let node = pick_site(&world, *region, site);
                    let conds = if *drying {
                        SaltworksConditions::improved(*solar)
                    } else {
                        SaltworksConditions {
                            drying_fraction: 0.0,
                            ..SaltworksConditions::improved(*solar)
                        }
                    };
                    let before = world.economy().funds();
                    let real_before = before as i64 - capital as i64;
                    let id = world
                        .build_factory_design(
                            *region,
                            node,
                            FactoryDesign::Saltworks(conds),
                            FactorySize::Pilot,
                            *factor,
                            None,
                        )
                        .unwrap();
                    let spent = before - world.economy().funds();
                    let real_after = world.economy().funds() as i64 - capital as i64;
                    min_real_cash_before_build = min_real_cash_before_build.min(real_after);
                    if real_after < 0 {
                        real_affordable = false;
                    }
                    let f = &world.region(*region).unwrap().industry().factories()[&id];
                    let daily_kg = f.outputs["product-salt"].total().unwrap().0 as f64 / 1e9;
                    let purity_est = factory_purity_est(&world, *region, id);
                    println!(
                        "# day {today}: build Saltworks#{id} R{region} {site} f={factor} cost={spent} real_cash {real_before}->{real_after} wet_kg/d={daily_kg:.1}"
                    );
                    let city = sites(&world, *region).city;
                    factories.push(AuditFactory {
                        region: *region,
                        id,
                        city,
                        product: FactoryProduct::Salt,
                        daily_product_kg: daily_kg,
                        purity_est,
                        salt_feed_kg: 0.0,
                        acid_feed_kg: 0.0,
                    });
                }
                AuditAction::BuildLeadChamber {
                    region,
                    site,
                    source,
                    towers,
                    factor,
                } => {
                    let node = pick_site(&world, *region, site);
                    let conds = lead_conditions(*source, *towers);
                    let before = world.economy().funds();
                    let real_before = before as i64 - capital as i64;
                    let id = world
                        .build_factory_design(
                            *region,
                            node,
                            FactoryDesign::LeadChamber(conds),
                            FactorySize::Pilot,
                            *factor,
                            None,
                        )
                        .unwrap();
                    let spent = before - world.economy().funds();
                    let real_after = world.economy().funds() as i64 - capital as i64;
                    min_real_cash_before_build = min_real_cash_before_build.min(real_after);
                    if real_after < 0 {
                        real_affordable = false;
                    }
                    let f = &world.region(*region).unwrap().industry().factories()[&id];
                    let wet_kg = f.outputs[FactoryProduct::SulfuricAcid.port()]
                        .total()
                        .unwrap()
                        .0 as f64
                        / 1e9;
                    let acid_feed = f
                        .feeds
                        .iter()
                        .filter(|fd| fd.material == Material::SulfuricAcid)
                        .map(|fd| fd.daily_stock.total().unwrap().0 as f64 / 1e9)
                        .sum();
                    let purity_est = factory_purity_est(&world, *region, id);
                    println!(
                        "# day {today}: build LeadChamber#{id} R{region} {site} f={factor} cost={spent} real_cash {real_before}->{real_after} wet_kg/d={wet_kg:.1} pure_H2SO4={:.1}%",
                        purity_est * 100.0
                    );
                    let city = sites(&world, *region).city;
                    factories.push(AuditFactory {
                        region: *region,
                        id,
                        city,
                        product: FactoryProduct::SulfuricAcid,
                        daily_product_kg: f.product_kg_per_day,
                        purity_est,
                        salt_feed_kg: 0.0,
                        acid_feed_kg: acid_feed,
                    });
                }
                AuditAction::BuildSoda {
                    region,
                    site,
                    route,
                    recovery,
                    lime,
                    dissolve,
                    factor,
                    pipe_brine,
                    pipe_water,
                } => {
                    let s = sites(&world, *region);
                    let node = pick_site(&world, *region, site);
                    let base = soda_settings(recovery, *lime);
                    let settings = if *dissolve {
                        dissolving(&world, *region, &base)
                    } else {
                        base
                    };
                    let before = world.economy().funds();
                    let real_before = before as i64 - capital as i64;
                    if *pipe_brine {
                        let from = s.shore_point.or(s.brine).expect("brine source");
                        if let Some(c) = maybe_build_pipe(&mut world, *region, "brine", from, node)
                        {
                            println!("# day {today}: build brine pipe R{region} cost={c}");
                        }
                    }
                    if *pipe_water
                        && let Ok(q) = world.quote_factory_design(
                            *region,
                            node,
                            FactoryDesign::Soda {
                                route: *route,
                                settings: Box::new(settings.clone()),
                            },
                            FactorySize::Pilot,
                            *factor,
                            None,
                        )
                        && let Some(idx) = q.intake
                    {
                        let wn = q.intakes[idx].node;
                        if let Some(c) = maybe_build_pipe(&mut world, *region, "water", wn, node) {
                            println!("# day {today}: build water pipe R{region} cost={c}");
                        }
                    }
                    let id = world
                        .build_factory(*region, node, *route, settings, FactorySize::Pilot, *factor)
                        .unwrap();
                    let spent = before - world.economy().funds();
                    let real_after = world.economy().funds() as i64 - capital as i64;
                    min_real_cash_before_build = min_real_cash_before_build.min(real_after);
                    if real_after < 0 {
                        real_affordable = false;
                    }
                    let (daily_product_kg, salt_feed, acid_feed) = {
                        let f = &world.region(*region).unwrap().industry().factories()[&id];
                        let salt_feed = f
                            .feeds
                            .iter()
                            .filter(|fd| fd.material == Material::Salt)
                            .map(|fd| fd.daily_stock.total().unwrap().0 as f64 / 1e9)
                            .sum();
                        let acid_feed = f
                            .feeds
                            .iter()
                            .filter(|fd| fd.material == Material::SulfuricAcid)
                            .map(|fd| fd.daily_stock.total().unwrap().0 as f64 / 1e9)
                            .sum();
                        (f.product_kg_per_day, salt_feed, acid_feed)
                    };
                    if *region == 1 && !initial_order {
                        world.economy_mut().accept_order("soda_ash").unwrap();
                        initial_order = true;
                    }
                    println!(
                        "# day {today}: build Soda#{id}({route:?}) R{region} {site} f={factor} cost+lines={spent} real_cash {real_before}->{real_after} prod={daily_product_kg:.1} kg/d",
                    );
                    first_soda.get_or_insert((today, cash_series.len()));
                    factories.push(AuditFactory {
                        region: *region,
                        id,
                        city: s.city,
                        product: FactoryProduct::SodaAsh,
                        daily_product_kg,
                        purity_est: factory_purity_est(&world, *region, id),
                        salt_feed_kg: salt_feed,
                        acid_feed_kg: acid_feed,
                    });
                }
            }
        }

        // Handle Order 2 (soda_ash) across regions
        if !initial_done {
            if let Some((_r, _id)) = initial_sent {
                if let Some(lot) = world
                    .region(1)
                    .unwrap()
                    .industry()
                    .depot_product_vessel()
                    .unwrap()
                {
                    let rep = world.economy_mut().submit_order("soda_ash", &lot).unwrap();
                    assert!(rep.inspection.passed);
                    world
                        .with_region(1, |_, industry, _| Ok(industry.consume_depot_product()?))
                        .unwrap();
                    initial_done = true;
                    println!(
                        "# day {today}: soda_ash order delivered via road reward={}",
                        rep.credited_funds
                    );
                }
            } else if let Some(af) = factories.iter().find(|af| {
                af.product == FactoryProduct::SodaAsh && stock_kg(&world, af.region, af.id) >= 202.0
            }) {
                if af.region == 1 {
                    if !initial_order {
                        world.economy_mut().accept_order("soda_ash").unwrap();
                        initial_order = true;
                    }
                    if let Some(rw) =
                        deliver_component(&mut world, 1, af.id, "Na2CO3", "soda_ash", 202.0)
                    {
                        initial_done = true;
                        println!("# day {today}: soda_ash order delivered R1 reward={rw}");
                    }
                } else {
                    world
                        .send(
                            af.region,
                            1,
                            RouteKind::Road,
                            ShipmentSource::Warehouse { factory: af.id },
                            202.0,
                        )
                        .unwrap();
                    if !initial_order {
                        world.economy_mut().accept_order("soda_ash").unwrap();
                        initial_order = true;
                    }
                    initial_sent = Some((af.region, af.id));
                }
            }
        }

        // Compute internal raw feed reserve per region so Saltworks/LeadChamber keep 2 days stock
        let mut salt_reserve: BTreeMap<u32, f64> = BTreeMap::new();
        let mut acid_reserve: BTreeMap<u32, f64> = BTreeMap::new();
        for af in &factories {
            *salt_reserve.entry(af.region).or_default() += af.salt_feed_kg * 2.0;
            *acid_reserve.entry(af.region).or_default() += af.acid_feed_kg * 2.0;
        }

        let open_orders = world.economy().player_view().orders;
        let mut handled_orders = std::collections::BTreeSet::new();
        for af in &factories {
            let comp = af.product.component();
            let reserve = match af.product {
                FactoryProduct::Salt => salt_reserve.get(&af.region).copied().unwrap_or(0.0),
                FactoryProduct::SulfuricAcid => {
                    acid_reserve.get(&af.region).copied().unwrap_or(0.0)
                }
                FactoryProduct::SodaAsh => 0.0,
            };
            let mut hold = af.product == FactoryProduct::SodaAsh && af.region == 1 && !initial_done;
            if orders_on && af.product == FactoryProduct::SodaAsh {
                let open_comp: Vec<_> = open_orders
                    .iter()
                    .filter(|o| {
                        o.region == af.region
                            && o.component == comp
                            && o.id.starts_with("demand-")
                            && !failed.contains(&o.id)
                            && !handled_orders.contains(&o.id)
                    })
                    .cloned()
                    .collect();
                for o in &open_comp {
                    let kg = (o.minimum_mass_kg * 1.01).ceil();
                    match o.state {
                        OrderState::Offered
                            if kg <= 20.0 * af.daily_product_kg
                                && (o.deadline_days as f64)
                                    >= kg / af.daily_product_kg.max(1.0) + 3.0 =>
                        {
                            world.economy_mut().accept_order(&o.id).unwrap();
                            handled_orders.insert(o.id.clone());
                            hold = true;
                        }
                        OrderState::Accepted => {
                            let avail = (stock_kg(&world, af.region, af.id) - reserve).max(0.0);
                            if avail >= kg {
                                if deliver_component(&mut world, af.region, af.id, comp, &o.id, kg)
                                    .is_none()
                                {
                                    failed.push(o.id.clone());
                                }
                                handled_orders.insert(o.id.clone());
                            } else {
                                handled_orders.insert(o.id.clone());
                                hold = true;
                            }
                        }
                        _ => {}
                    }
                }
            }

            if !hold {
                let avail = (stock_kg(&world, af.region, af.id) - reserve).max(0.0);
                if avail > 0.01 {
                    let mviews = world.economy().market_view_in(af.region).unwrap();
                    let m_rem = mviews
                        .iter()
                        .find(|v| v.component == comp)
                        .map_or(0.0, |v| {
                            (v.demand_kg_per_day - v.supplied_today_kg).max(0.0)
                        });
                    let eviews = world.economy().export_view_in(af.region).unwrap();
                    let ev = eviews.iter().find(|v| v.component == comp);
                    let can_export = rule_b && ev.is_some_and(|e| e.export_price_per_kg > 0.0);
                    let local_limit = if (af.product == FactoryProduct::SodaAsh && can_export)
                        || market_cap == "demand"
                    {
                        avail.min(m_rem / af.purity_est)
                    } else {
                        avail
                    };
                    if let Some((sold, rev, _)) =
                        sell_factory_product(&mut world, af, local_limit, false)
                    {
                        match af.product {
                            FactoryProduct::SodaAsh => {
                                soda_market_kg += sold;
                                soda_market_silver += rev;
                            }
                            FactoryProduct::Salt => {
                                salt_market_kg += sold;
                                salt_market_silver += rev;
                            }
                            FactoryProduct::SulfuricAcid => {
                                acid_market_kg += sold;
                                acid_market_silver += rev;
                            }
                        }
                    }
                    if af.product == FactoryProduct::SodaAsh && can_export {
                        let left_cap = world
                            .economy()
                            .export_view_in(af.region)
                            .unwrap()
                            .into_iter()
                            .find(|v| v.component == comp)
                            .map_or(0.0, |v| v.remaining_kg);
                        let rest_avail = (stock_kg(&world, af.region, af.id) - reserve).max(0.0);
                        let rest = rest_avail.min(left_cap * 0.99);
                        if rest >= 1.0
                            && let Some((sold, rev, _)) =
                                sell_factory_product(&mut world, af, rest, true)
                        {
                            soda_export_kg += sold;
                            soda_export_silver += rev;
                        }
                    }
                }
            }
        }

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
        daily_cats.push(row);
        cash_series.push(view.funds as i64 - capital as i64);
        day_series.push(today);
        let lp: u64 = view.loans.iter().map(|l| l.remaining_principal).sum();
        loan_left_series.push(lp);
        arrears_series.push(view.arrears_total);
        if had_loan && paid_off_day.is_none() && d > 0 && lp == 0 && view.arrears_total == 0 {
            paid_off_day = Some(today);
        }
    }

    let n_days = daily_cats.len();
    let mut totals = [0i64; 14];
    for row in &daily_cats {
        for (t, v) in totals.iter_mut().zip(row) {
            *t += *v;
        }
    }
    let at = |d: usize| cash_series[d.min(n_days - 1)];
    let (min_day, min_cash) = cash_series
        .iter()
        .enumerate()
        .min_by_key(|(_, v)| **v)
        .map(|(d, v)| (d, *v))
        .unwrap();
    let first_neg = cash_series.iter().position(|v| *v < 0);
    let r1_marg_end = world
        .economy()
        .market_view_in(1)
        .unwrap()
        .into_iter()
        .find(|v| v.component == "Na2CO3")
        .map_or(0.0, |v| v.marginal_price_per_kg);
    let r2_marg_end = if active_regions.contains_key(&2) {
        world
            .economy()
            .market_view_in(2)
            .unwrap()
            .into_iter()
            .find(|v| v.component == "Na2CO3")
            .map_or(0.0, |v| v.marginal_price_per_kg)
    } else {
        0.0
    };
    let avg_soda_market_p = if soda_market_kg > 0.0 {
        soda_market_silver as f64 / soda_market_kg
    } else {
        0.0
    };

    if monthly {
        println!(
            "month,day,cash,loan_principal_left,arrears,operating_net,{}",
            SHORT.join(",")
        );
        let months = (n_days - 1).div_ceil(30);
        for m in 0..months {
            let (lo, hi) = month_range(m, n_days);
            let mut sum = [0i64; 14];
            for row in &daily_cats[lo..hi] {
                for (s, v) in sum.iter_mut().zip(row) {
                    *s += *v;
                }
            }
            let op: i64 = OPERATING.iter().map(|&i| sum[i]).sum();
            println!(
                "{},{},{},{},{},{op},{}",
                m + 1,
                hi - 1,
                cash_series[hi - 1],
                loan_left_series[hi - 1],
                arrears_series[hi - 1],
                sum.iter()
                    .map(|v| v.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            );
        }
    }

    if !reasons.is_empty() {
        println!(
            "# idle_reasons: {}",
            reasons.into_iter().collect::<Vec<_>>().join(" ")
        );
    }

    // ECON1b: the first soda works' day and the lowest cash from that day on.
    if let Some((day, index)) = first_soda {
        let (low_index, low) = cash_series[index..]
            .iter()
            .enumerate()
            .min_by_key(|(_, v)| **v)
            .map(|(i, v)| (index + i, *v))
            .unwrap();
        let avg_export = if soda_export_kg > 0.0 {
            soda_export_silver as f64 / soda_export_kg
        } else {
            0.0
        };
        println!(
            "SODA_SUMMARY,{scenario},first_soda_day={day},min_cash_from_soda={low},min_day_from_soda={},avg_soda_market={avg_soda_market_p:.4},avg_soda_export={avg_export:.4}",
            day_series[low_index]
        );
    }
    println!(
        "SCENARIO_HEADER,scenario,days,real_affordable,min_real_cash_after_build,cash_d1,cash_d30,cash_d90,cash_d180,cash_d365,cash_d540,cash_d730,cash_end,min_cash,min_day,first_negative,loan_borrowed,loan_principal_paid,loan_interest_paid,loan_principal_left,arrears_left,loan_paid_off_day,market_silver,export_silver,orders_silver,build_silver,materials_silver,wages_silver,reagent_silver,survey_silver,freight_silver,disposal_silver,upkeep_silver,soda_prod_kg,soda_market_kg,soda_market_silver,soda_export_kg,soda_export_silver,salt_market_kg,salt_market_silver,acid_market_kg,acid_market_silver,avg_soda_market_price,r1_soda_marginal_end,r2_soda_marginal_end"
    );
    println!(
        "SCENARIO_CSV,{scenario},{total_days},{real_affordable},{min_real_cash_before_build},{},{},{},{},{},{},{},{},{min_cash},{min_day},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{soda_prod_kg:.1},{soda_market_kg:.1},{soda_market_silver},{soda_export_kg:.1},{soda_export_silver},{salt_market_kg:.1},{salt_market_silver},{acid_market_kg:.1},{acid_market_silver},{avg_soda_market_p:.4},{r1_marg_end:.4},{r2_marg_end:.4}",
        at(1),
        at(30),
        at(90),
        at(180),
        at(365),
        at(540),
        at(730),
        cash_series[n_days - 1],
        first_neg.map_or("none".to_string(), |d| format!("day_{d}")),
        totals[10],
        -totals[11],
        -totals[12],
        loan_left_series[n_days - 1],
        arrears_series[n_days - 1],
        paid_off_day.map_or("none".to_string(), |d| d.to_string()),
        totals[0],
        totals[1],
        totals[2],
        -totals[3],
        -totals[4],
        -totals[5],
        -totals[6],
        -totals[7],
        -totals[8],
        -totals[9],
        -totals[13],
    );
}

// ---------------------------------------------------------------- iron

/// MET1d-3 (decision 4): a planet with regions 2 and 3 established and
/// fully surveyed (the iron rank's start).
fn iron_world(seed: u64) -> World {
    let mut economy = Economy::new(seed).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, CAPITAL_TEXT)
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), seed, economy).unwrap();
    for n in [2, 3] {
        world.send_expedition(n).unwrap();
    }
    while [2, 3]
        .iter()
        .any(|n| world.knowledge().region(*n).unwrap().report.is_none())
    {
        world.advance_day().unwrap();
    }
    for n in [2, 3] {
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
    world
}

fn iron_deposit(
    world: &World,
    n: RegionNumber,
    mineral: chemifacta_world::Mineral,
) -> Option<(chemifacta_world::DepositId, chemifacta_world::Position)> {
    world
        .region(n)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == mineral)
        .map(|d| (d.id, d.position))
}

/// The forest cell with the most standing wood, and its point.
fn iron_forest(world: &World, n: RegionNumber) -> chemifacta_world::Position {
    let region = world.region(n).unwrap().region();
    let best = region
        .forest_cells()
        .unwrap()
        .into_iter()
        .max_by_key(|f| (f.stock_g, std::cmp::Reverse((f.cell.z, f.cell.x))))
        .unwrap();
    region.truth().terrain().position(best.cell).unwrap()
}

struct IronRun {
    pig_kg: f64,
    fuel_kg: f64,
    ore_kg: f64,
    limestone_kg: f64,
    slag_kg: f64,
    days: u64,
    running: u64,
    by_category: BTreeMap<String, f64>,
    capital: f64,
    note: String,
}

/// One row of the iron rank: the furnace of region `n` at `at` with its
/// own chain (region 3's ore, limestone and coal; the fuel's works at its
/// source; region 2 receives what it has not by the inter-region road
/// every day), run `days` days after a warm-up; the ledger's costs of the
/// window per tonne of pig iron.
#[allow(clippy::too_many_arguments)]
fn iron_run(
    seed: u64,
    n: RegionNumber,
    site: &str,
    fuel: chemifacta_economy::regional::works::FurnaceFuel,
    hot_c: Option<u32>,
    days: u64,
    sizes: (f64, f64, f64),
) -> std::result::Result<IronRun, String> {
    use chemifacta_economy::regional::works::{self, FurnaceFuel, FurnaceInput, WorksKind};
    use chemifacta_world::Mineral;
    let mut world = iron_world(seed);
    let e = |x: PlanetError| x.to_string();
    let (ore_t, lime_t, fuel_t) = sizes;
    let g = |t: f64| (t * 1e6).ceil() as u64;
    let (ore_id, ore_at) = iron_deposit(&world, 3, Mineral::Hematite).ok_or("no hematite")?;
    let lime_region = if iron_deposit(&world, n, Mineral::Limestone).is_some() {
        n
    } else {
        3
    };
    let (lime_id, lime_at) =
        iron_deposit(&world, lime_region, Mineral::Limestone).ok_or("no limestone")?;
    let mut region3_mines = vec![world.build_mine(3, ore_id, g(ore_t)).map_err(e)?];
    let lime_mine = world
        .build_mine(lime_region, lime_id, g(lime_t))
        .map_err(e)?;
    world
        .with_region(lime_region, |_, industry, _| {
            industry.set_mine_output(
                lime_mine,
                chemifacta_economy::regional::mine::MineOutput::Lots,
            )?;
            Ok(())
        })
        .map_err(e)?;
    let lime_mines = vec![(lime_region, lime_mine)];
    let (coal_id, coal_at) = iron_deposit(&world, 3, Mineral::Coal).ok_or("no coal")?;
    match fuel {
        FurnaceFuel::Coke => {
            // Coke of the main seam (85 % of the dug coal), 76.7 % yield.
            let coal = world
                .build_mine(3, coal_id, g(fuel_t / 0.767 / 0.85))
                .map_err(e)?;
            world
                .with_region(3, |_, industry, _| {
                    industry.set_mine_output(
                        coal,
                        chemifacta_economy::regional::mine::MineOutput::Lots,
                    )?;
                    Ok(())
                })
                .map_err(e)?;
            region3_mines.push(coal);
            world
                .build_works(
                    3,
                    WorksKind::CokeOvens,
                    coal_at,
                    g(fuel_t / 0.767),
                    None,
                    None,
                )
                .map_err(e)?;
        }
        FurnaceFuel::Charcoal => {
            let forest = iron_forest(&world, n);
            let sample = world
                .region(n)
                .unwrap()
                .region()
                .forest_wood_sample()
                .unwrap();
            let (_, wood_per_kg) =
                works::charcoal_estimate(&sample, 400).map_err(|x| x.to_string())?;
            let wood = g(fuel_t * wood_per_kg);
            world
                .build_works(n, WorksKind::LoggingCamp, forest, wood, None, None)
                .map_err(e)?;
            world
                .build_works(n, WorksKind::CharcoalKiln, forest, wood, Some(400), None)
                .map_err(e)?;
        }
    }
    let at = match site {
        "city" => world.region(n).unwrap().region().truth().cities()[0].position,
        "ore" => ore_at,
        "coal" => coal_at,
        "limestone" => lime_at,
        "forest" => iron_forest(&world, n),
        s => return Err(format!("site {s}")),
    };
    let furnace = world
        .build_works(
            n,
            WorksKind::BlastFurnace,
            at,
            1_000_000,
            None,
            Some(FurnaceInput {
                fuel,
                limestone_kg_per_t: 1000,
                stove: hot_c.is_some(),
                blast_c: hot_c,
            }),
        )
        .map_err(e)?;
    let construction: u64 = world
        .regions()
        .values()
        .map(|s| {
            s.industry()
                .mines()
                .values()
                .map(|m| m.construction_silver)
                .sum::<u64>()
                + s.industry()
                    .works()
                    .values()
                    .map(|w| w.construction_silver)
                    .sum::<u64>()
        })
        .sum();
    // Each day: the yards to the warehouse; region 2's inputs sent from 3.
    let day = |world: &mut World| -> std::result::Result<(), String> {
        for id in &region3_mines {
            world
                .with_region(3, |_, industry, _| {
                    if industry.mine_yard(*id).is_some() || industry.mine_seam_yard(*id).is_some() {
                        industry.move_mine_yard_to_depot(*id)?;
                    }
                    Ok(())
                })
                .map_err(e)?;
        }
        for (r, id) in &lime_mines {
            world
                .with_region(*r, |_, industry, _| {
                    if industry.mine_yard(*id).is_some() {
                        industry.move_mine_yard_to_depot(*id)?;
                    }
                    Ok(())
                })
                .map_err(e)?;
        }
        if n != 3 {
            let industry = world.region(3).unwrap().industry();
            let mut sources: Vec<ShipmentSource> = industry
                .warehouse_lots()
                .iter()
                .filter(|(_, y)| {
                    y.lot.material == works::ORE_MATERIAL
                        || (lime_region == 3 && y.lot.material == works::LIMESTONE_MATERIAL)
                })
                .map(|(k, _)| ShipmentSource::DepotLot { key: k.code() })
                .collect();
            if fuel == FurnaceFuel::Coke && industry.works_item_kg(works::COKE).unwrap() > 0.0 {
                sources.push(ShipmentSource::WorksItem {
                    item: works::COKE.into(),
                });
            }
            for source in sources {
                world.send(3, n, RouteKind::Road, source, 1e12).map_err(e)?;
            }
        }
        world.advance_day().map_err(e)?;
        Ok(())
    };
    let warm = if n == 3 { 3 } else { 30 };
    for _ in 0..warm {
        day(&mut world)?;
    }
    let start = world.economy().player_view().day;
    let mut run = IronRun {
        pig_kg: 0.0,
        fuel_kg: 0.0,
        ore_kg: 0.0,
        limestone_kg: 0.0,
        slag_kg: 0.0,
        days,
        running: 0,
        by_category: BTreeMap::new(),
        capital: construction as f64 / 3650.0 * days as f64,
        note: String::new(),
    };
    let mut seen = 0;
    let mut reasons = BTreeMap::<String, u64>::new();
    for _ in 0..days {
        day(&mut world)?;
        let w = &world.region(n).unwrap().industry().works()[&furnace];
        if let Some(r) = w.reason {
            *reasons.entry(r.code().to_string()).or_default() += 1;
        }
        if let Some(last) = &w.last
            && last.day > seen
            && let Some(f) = &last.furnace
        {
            seen = last.day;
            if f.pig_iron_kg > 0.0 {
                run.running += 1;
            }
            run.pig_kg += f.pig_iron_kg;
            run.fuel_kg += f.fuel_kg;
            run.ore_kg += last.input_kg;
            run.limestone_kg += f.limestone_kg;
            run.slag_kg += f.slag_made_kg;
        }
    }
    assert!(world.conservation_audit().unwrap().balanced, "planet audit");
    let end = world.economy().player_view().day;
    for entry in world.economy().player_view().ledger {
        if entry.day > start
            && entry.day <= end
            && entry.amount < 0
            && entry.category != LedgerCategory::Construction
        {
            *run.by_category
                .entry(format!("{:?}", entry.category))
                .or_default() += -(entry.amount as f64);
        }
    }
    *run.by_category.entry("SlagDisposal".into()).or_default() +=
        run.slag_kg * works::slag_price_per_kg().map_err(|x| x.to_string())?;
    run.note = reasons
        .iter()
        .map(|(k, v)| format!("{k}:{v}"))
        .collect::<Vec<_>>()
        .join(" ");
    Ok(run)
}

/// MET1d-3 (decision 4): `bal5_play iron days=<n> hot=<C>`: the rank of the
/// furnace's sites in regions 3 and 2, charcoal and coke, cold and hot
/// blast, in actual operation; with the location comparison's estimate of
/// the same site for reference.
fn iron(args: &Args) {
    use chemifacta_economy::regional::works::FurnaceFuel;
    let seed: u64 = num(args, "seed", SEED as f64) as u64;
    let days = num(args, "days", 20.0) as u64;
    let hot = num(args, "hot", 400.0) as u32;
    let only_region: Option<RegionNumber> = args.get("region").map(|r| r.parse().unwrap());
    println!(
        "# iron rank: seed {seed}, {days} measured days, hot blast {hot} C; silver per tonne of pig iron; capital = construction / 10 years"
    );
    println!(
        "region,fuel,blast,site,x_km,z_km,pig_t_day,running_days,total_t,fuel_t_t,ore_t_t,limestone_t_t,slag_t_t,labor_t,upkeep_t,transport_t,power_t,disposal_t,capital_t,estimate_total_t,estimate_fuel_t_t,note"
    );
    let base = iron_world(seed);
    for n in [3u32, 2] {
        if only_region.is_some_and(|r| r != n) {
            continue;
        }
        let sites: &[&str] = if n == 3 {
            &["city", "ore", "coal", "limestone", "forest"]
        } else {
            &["city", "forest"]
        };
        for fuel in [FurnaceFuel::Charcoal, FurnaceFuel::Coke] {
            // The comparison (all fuels carbonized, as after the player's
            // kilns and ovens ran): the chain's sizes and the reference.
            let mut lab = std::collections::BTreeSet::new();
            for r in [2, 3] {
                lab.insert(format!(
                    "wood:{}",
                    base.region(r)
                        .unwrap()
                        .region()
                        .forest_wood_sample()
                        .unwrap()
                ));
            }
            lab.insert("coal:usbm-b510-390".to_string());
            let c = base
                .compare_iron_sites(
                    n,
                    IronConditions {
                        fuel,
                        limestone_kg_per_t: 1000,
                        hot_blast_c: hot,
                    },
                    &lab,
                )
                .unwrap();
            for blast in [None, Some(hot)] {
                let stage = if blast.is_some() { &c.after } else { &c.before };
                for site in sites {
                    let at = match *site {
                        "city" => base.region(n).unwrap().region().truth().cities()[0].position,
                        "forest" => iron_forest(&base, n),
                        "ore" => {
                            iron_deposit(&base, 3, chemifacta_world::Mineral::Hematite)
                                .unwrap()
                                .1
                        }
                        "coal" => {
                            iron_deposit(&base, 3, chemifacta_world::Mineral::Coal)
                                .unwrap()
                                .1
                        }
                        _ => iron_deposit(&base, n, chemifacta_world::Mineral::Limestone)
                            .map_or(chemifacta_world::Position { x_m: 0, z_m: 0 }, |d| d.1),
                    };
                    // The comparison's nearest candidate (its estimate).
                    let near = stage
                        .sites
                        .iter()
                        .filter(|s| s.estimate.is_some())
                        .min_by_key(|s| {
                            let dx = i64::from(s.position.x_m) - i64::from(at.x_m);
                            let dz = i64::from(s.position.z_m) - i64::from(at.z_m);
                            (dx * dx + dz * dz, s.site)
                        })
                        .and_then(|s| s.estimate.clone());
                    let Some(est) = near else {
                        println!(
                            "{n},{},{},{site},,,error,no estimate",
                            fuel.code(),
                            blast.map_or("cold".into(), |b| format!("{b}C"))
                        );
                        continue;
                    };
                    let pig_t = est.pig_iron_t_per_day;
                    let sizes = (
                        est.ore_t_per_t * pig_t * 1.05,
                        (est.limestone_t_per_t * pig_t * 1.05).max(0.01),
                        est.fuel_t_per_t * pig_t * 1.05,
                    );
                    match iron_run(seed, n, site, fuel, blast, days, sizes) {
                        Ok(r) if r.pig_kg > 0.0 => {
                            let t = r.pig_kg / 1000.0;
                            let cat = |k: &str| r.by_category.get(k).copied().unwrap_or(0.0) / t;
                            let total: f64 =
                                r.by_category.values().sum::<f64>() / t + r.capital / t;
                            println!(
                                "{n},{},{},{site},{:.2},{:.2},{:.3},{}/{},{total:.0},{:.2},{:.2},{:.2},{:.2},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.2},\"{}\"",
                                fuel.code(),
                                blast.map_or("cold".into(), |b| format!("{b}C")),
                                at.x_m as f64 / 1000.0,
                                at.z_m as f64 / 1000.0,
                                t / r.days as f64,
                                r.running,
                                r.days,
                                r.fuel_kg / r.pig_kg,
                                r.ore_kg / r.pig_kg,
                                r.limestone_kg / r.pig_kg,
                                r.slag_kg / r.pig_kg,
                                cat("Labor"),
                                cat("Upkeep"),
                                cat("Transport"),
                                cat("FuelAndRawMaterial"),
                                cat("SlagDisposal") + cat("Disposal"),
                                r.capital / t,
                                est.total_cost_per_t,
                                est.fuel_t_per_t,
                                r.note,
                            );
                        }
                        Ok(r) => println!(
                            "{n},{},{},{site},,,error,no pig iron {}",
                            fuel.code(),
                            blast.map_or("cold".into(), |b| format!("{b}C")),
                            r.note
                        ),
                        Err(err) => println!(
                            "{n},{},{},{site},,,error,{err}",
                            fuel.code(),
                            blast.map_or("cold".into(), |b| format!("{b}C"))
                        ),
                    }
                }
            }
        }
    }
}

/// MET1d-3: `bal5_play iron_compare hot=<C>`: the location comparison's own
/// order (the three cheapest candidates of each region, fuel and blast,
/// every fuel carbonized), with the time it took.
fn iron_compare(args: &Args) {
    use chemifacta_economy::regional::works::FurnaceFuel;
    let seed: u64 = num(args, "seed", SEED as f64) as u64;
    let hot = num(args, "hot", 400.0) as u32;
    let world = iron_world(seed);
    let mut lab = std::collections::BTreeSet::new();
    for r in [2, 3] {
        lab.insert(format!(
            "wood:{}",
            world
                .region(r)
                .unwrap()
                .region()
                .forest_wood_sample()
                .unwrap()
        ));
    }
    lab.insert("coal:usbm-b510-390".to_string());
    println!(
        "region,fuel,blast,rank,candidate,x_km,z_km,total_t,raw_t,fuel_t,transport_t,fixed_t,fuel_t_t,slag_t_t,ms"
    );
    for n in [3u32, 2] {
        for fuel in [FurnaceFuel::Charcoal, FurnaceFuel::Coke] {
            let started = std::time::Instant::now();
            let c = world
                .compare_iron_sites(
                    n,
                    IronConditions {
                        fuel,
                        limestone_kg_per_t: 1000,
                        hot_blast_c: hot,
                    },
                    &lab,
                )
                .unwrap();
            let ms = started.elapsed().as_secs_f64() * 1000.0;
            for (stage, blast) in [
                (&c.before, "cold".to_string()),
                (&c.after, format!("{hot}C")),
            ] {
                for (i, s) in stage
                    .sites
                    .iter()
                    .filter(|s| s.estimate.is_some())
                    .take(3)
                    .enumerate()
                {
                    let e = s.estimate.as_ref().unwrap();
                    let g = |p: &str| {
                        e.costs
                            .iter()
                            .filter(|(k, _)| k.split(':').next() == Some(p))
                            .map(|(_, v)| v)
                            .sum::<f64>()
                    };
                    println!(
                        "{n},{},{blast},{},{},{:.2},{:.2},{:.0},{:.0},{:.0},{:.0},{:.0},{:.2},{:.2},{ms:.1}",
                        fuel.code(),
                        i + 1,
                        s.site.0,
                        s.position.x_m as f64 / 1000.0,
                        s.position.z_m as f64 / 1000.0,
                        e.total_cost_per_t,
                        g("raw"),
                        g("fuel"),
                        g("transport"),
                        g("wages") + g("upkeep") + g("capital") + g("waste"),
                        e.fuel_t_per_t,
                        e.slag_t_per_t,
                    );
                    if args.contains_key("legs") {
                        for l in &e.legs {
                            println!(
                                "#   {} {:.0} kg/t from region {} ({:.2}, {:.2}) {:.1} km {:.0}/t",
                                l.material,
                                l.kg_per_t,
                                l.source.region,
                                l.source.position.x_m as f64 / 1000.0,
                                l.source.position.z_m as f64 / 1000.0,
                                l.km,
                                l.cost_per_t
                            );
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- glass

/// CER1d (decision 3): a planet with regions 2 and 5 established and fully
/// surveyed (the glass and lime rank's start).
fn kiln_world(seed: u64) -> World {
    let mut economy = Economy::new(seed).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, CAPITAL_TEXT)
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), seed, economy).unwrap();
    for n in [2, 5] {
        world.send_expedition(n).unwrap();
    }
    while [2, 5]
        .iter()
        .any(|n| world.knowledge().region(*n).unwrap().report.is_none())
    {
        world.advance_day().unwrap();
    }
    for n in [2, 5] {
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
    world
}

struct KilnRun {
    product_kg: f64,
    fuel_kg: f64,
    days: u64,
    running: u64,
    by_category: BTreeMap<String, f64>,
    capital: f64,
    sale_haul: f64,
    note: String,
}

/// One row of the glass rank (CER1d decision 3): the glassworks of region
/// `n` at `site` (`city`, `sand`, `forest`, `coal`, `limestone`) with its
/// chain (region 2's soda factory, limestone and coal; region 5's sand pit;
/// a logging camp in the works' region for wood), the region's missing
/// inputs sent by sea every day; `days` measured days after a warm-up; the
/// ledger's costs of the window per tonne of glass (every facility's: the
/// soda factory's are alike in every row; its construction is left out of
/// the capital, the mines' and works' is in).
fn glass_run(
    seed: u64,
    n: RegionNumber,
    site: &str,
    fuel: chemifacta_economy::regional::works::KilnFuel,
    regenerative: bool,
    days: u64,
) -> std::result::Result<KilnRun, String> {
    use chemifacta_economy::regional::{
        mine::MineOutput,
        works::{self, GlassInput, KilnForm, KilnFuel, WorksKind},
    };
    use chemifacta_world::Mineral;
    let mut world = kiln_world(seed);
    let e = |x: PlanetError| x.to_string();
    let g = |t: f64| (t * 1e6).ceil() as u64;
    let node = world
        .region(2)
        .unwrap()
        .industry()
        .site_candidates(world.region(2).unwrap().region())
        .map_err(|x| x.to_string())?
        .into_iter()
        .find(|(_, p)| *p == world.region(2).unwrap().region().truth().cities()[0].position)
        .map(|(id, _)| id)
        .ok_or("no city node")?;
    let factory = world
        .build_factory(
            2,
            node,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
        )
        .map_err(e)?;
    let lots = |world: &mut World, r: RegionNumber, mineral: Mineral, t: f64| {
        let (id, _) = iron_deposit(world, r, mineral).ok_or("no deposit")?;
        let mine = world.build_mine(r, id, g(t)).map_err(e)?;
        world
            .with_region(r, |_, industry, _| {
                if !chemifacta_economy::regional::mine::lots_only(mineral) {
                    industry.set_mine_output(mine, MineOutput::Lots)?;
                }
                Ok(())
            })
            .map_err(e)?;
        Ok::<_, String>((r, mine))
    };
    let mut mines = vec![
        lots(&mut world, 2, Mineral::Limestone, 0.1)?,
        lots(&mut world, 5, Mineral::RiverSand, 0.3)?,
    ];
    if fuel == KilnFuel::Coal {
        mines.push(lots(&mut world, 2, Mineral::Coal, 4.0)?);
    } else {
        let forest = iron_forest(&world, n);
        world
            .build_works(n, WorksKind::LoggingCamp, forest, g(4.0), None, None)
            .map_err(e)?;
    }
    let city = world.region(n).unwrap().region().truth().cities()[0].position;
    let at = match site {
        "city" => city,
        "forest" => iron_forest(&world, n),
        "sand" => {
            iron_deposit(&world, n, Mineral::RiverSand)
                .ok_or("no sand")?
                .1
        }
        "coal" => iron_deposit(&world, n, Mineral::Coal).ok_or("no coal")?.1,
        "limestone" => {
            iron_deposit(&world, n, Mineral::Limestone)
                .ok_or("no limestone")?
                .1
        }
        s => return Err(format!("site {s}")),
    };
    let glassworks = world
        .build_kiln_works(
            n,
            WorksKind::Glassworks,
            at,
            200_000,
            None,
            None,
            Some(KilnForm::Glass(GlassInput {
                sand_kg_per_t: 620,
                soda_ash_kg_per_t: 190,
                limestone_kg_per_t: 190,
                cullet_kg_per_t: 0,
                fuel,
            })),
        )
        .map_err(e)?;
    if regenerative {
        world.make_regenerative(n, glassworks).map_err(e)?;
    }
    let construction: u64 = world
        .regions()
        .values()
        .map(|s| {
            s.industry()
                .mines()
                .values()
                .map(|m| m.construction_silver)
                .sum::<u64>()
                + s.industry()
                    .works()
                    .values()
                    .map(|w| w.construction_silver)
                    .sum::<u64>()
        })
        .sum();
    // Each day: the yards to the warehouse; the works' region receives what
    // it has not by sea.
    let day = |world: &mut World| -> std::result::Result<(), String> {
        for (r, id) in &mines {
            world
                .with_region(*r, |_, industry, _| {
                    if industry.mine_yard(*id).is_some() || industry.mine_seam_yard(*id).is_some() {
                        industry.move_mine_yard_to_depot(*id)?;
                    }
                    Ok(())
                })
                .map_err(e)?;
        }
        let from = if n == 5 { 2 } else { 5 };
        let industry = world.region(from).unwrap().industry();
        let mut sources: Vec<ShipmentSource> = industry
            .warehouse_lots()
            .iter()
            .filter(|(_, y)| {
                if n == 5 {
                    y.lot.material == works::LIMESTONE_MATERIAL || y.lot.material == "material.coal"
                } else {
                    y.lot.material == works::SAND_MATERIAL
                }
            })
            .map(|(k, _)| ShipmentSource::DepotLot { key: k.code() })
            .collect();
        if n == 5
            && industry
                .warehouse()
                .get(&factory)
                .is_some_and(|s| s.total().is_ok_and(|m| m.0 > 1_000_000_000))
        {
            sources.push(ShipmentSource::Warehouse { factory });
        }
        for source in sources {
            world
                .send(from, n, RouteKind::Sea, source, 1e12)
                .map_err(e)?;
        }
        world.advance_day().map_err(e)?;
        Ok(())
    };
    for _ in 0..12 {
        day(&mut world)?;
    }
    let start = world.economy().player_view().day;
    let mut run = KilnRun {
        product_kg: 0.0,
        fuel_kg: 0.0,
        days,
        running: 0,
        by_category: BTreeMap::new(),
        capital: construction as f64 / 3650.0 * days as f64,
        sale_haul: 0.0,
        note: String::new(),
    };
    let mut seen = 0;
    let mut reasons = BTreeMap::<String, u64>::new();
    for _ in 0..days {
        day(&mut world)?;
        let w = &world.region(n).unwrap().industry().works()[&glassworks];
        if let Some(r) = w.reason {
            *reasons.entry(r.code().to_string()).or_default() += 1;
        }
        if let Some(last) = &w.last
            && last.day > seen
            && let Some(k) = &last.kiln
        {
            seen = last.day;
            if k.product_kg > 0.0 {
                run.running += 1;
            }
            run.product_kg += k.product_kg;
            run.fuel_kg += k.fuel_kg;
        }
    }
    assert!(world.conservation_audit().unwrap().balanced, "planet audit");
    let end = world.economy().player_view().day;
    for entry in world.economy().player_view().ledger {
        if entry.day > start
            && entry.day <= end
            && entry.amount < 0
            && entry.category != LedgerCategory::Construction
        {
            *run.by_category
                .entry(format!("{:?}", entry.category))
                .or_default() += -(entry.amount as f64);
        }
    }
    let state = world.region(n).unwrap();
    let held = state
        .industry()
        .works_item_kg(works::GLASS)
        .map_err(|x| x.to_string())?;
    if held > 0.0 {
        run.sale_haul = state
            .industry()
            .item_sale_freight(state.region(), works::GLASS)
            .map_err(|x| x.to_string())? as f64
            / held;
    }
    run.note = reasons
        .iter()
        .map(|(k, v)| format!("{k}:{v}"))
        .collect::<Vec<_>>()
        .join(" ");
    Ok(run)
}

/// CER1d (decision 3): `bal5_play glass days=<n>`: the rank of the
/// glassworks' sites in regions 5 (sand) and 2 (coal, limestone, soda ash),
/// wood and coal, crucible and regenerative furnaces, in actual operation;
/// with the comparison's best estimate of the nearest candidate.
fn glass(args: &Args) {
    use chemifacta_economy::regional::works::KilnFuel;
    let seed: u64 = num(args, "seed", SEED as f64) as u64;
    let days = num(args, "days", 20.0) as u64;
    let only_region: Option<RegionNumber> = args.get("region").map(|r| r.parse().unwrap());
    println!(
        "# glass rank: seed {seed}, {days} measured days; silver per tonne of glass (every facility of the chain, the soda factory's included); capital = construction / 10 years"
    );
    println!(
        "region,fuel,furnace,site,x_km,z_km,glass_t_day,running_days,total_t,fuel_t_t,labor_t,upkeep_t,transport_t,fuel_raw_t,sale_haul_t,capital_t,estimate_total_t,estimate_fuel,note"
    );
    let base = kiln_world(seed);
    let none = std::collections::BTreeSet::new();
    for n in [5u32, 2] {
        if only_region.is_some_and(|r| r != n) {
            continue;
        }
        let sites: &[&str] = if n == 5 {
            &["city", "sand", "forest"]
        } else {
            &["city", "coal", "limestone"]
        };
        let c = base
            .compare_kiln_sites(n, KilnProduct::Glass, &none)
            .unwrap();
        for fuel in [KilnFuel::Wood, KilnFuel::Coal] {
            for regenerative in [false, true] {
                let stage = if regenerative { &c.after } else { &c.before };
                for site in sites {
                    let at = match *site {
                        "city" => base.region(n).unwrap().region().truth().cities()[0].position,
                        "forest" => iron_forest(&base, n),
                        "sand" => {
                            iron_deposit(&base, n, chemifacta_world::Mineral::RiverSand)
                                .unwrap()
                                .1
                        }
                        "coal" => {
                            iron_deposit(&base, n, chemifacta_world::Mineral::Coal)
                                .unwrap()
                                .1
                        }
                        _ => {
                            iron_deposit(&base, n, chemifacta_world::Mineral::Limestone)
                                .unwrap()
                                .1
                        }
                    };
                    let near = stage
                        .sites
                        .iter()
                        .filter(|s| s.estimate.is_some())
                        .min_by_key(|s| {
                            let dx = i64::from(s.position.x_m) - i64::from(at.x_m);
                            let dz = i64::from(s.position.z_m) - i64::from(at.z_m);
                            (dx * dx + dz * dz, s.site)
                        })
                        .and_then(|s| s.estimate.clone());
                    let furnace = if regenerative {
                        "regenerative"
                    } else {
                        "crucible"
                    };
                    match glass_run(seed, n, site, fuel, regenerative, days) {
                        Ok(r) if r.product_kg > 0.0 => {
                            let t = r.product_kg / 1000.0;
                            let cat = |k: &str| r.by_category.get(k).copied().unwrap_or(0.0) / t;
                            let total: f64 = r.by_category.values().sum::<f64>() / t
                                + r.capital / t
                                + r.sale_haul * 1000.0;
                            println!(
                                "{n},{},{furnace},{site},{:.2},{:.2},{:.3},{}/{},{total:.0},{:.2},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{},{},\"{}\"",
                                fuel.code(),
                                at.x_m as f64 / 1000.0,
                                at.z_m as f64 / 1000.0,
                                t / r.days as f64,
                                r.running,
                                r.days,
                                r.fuel_kg / r.product_kg,
                                cat("Labor"),
                                cat("Upkeep"),
                                cat("Transport"),
                                cat("FuelAndRawMaterial"),
                                r.sale_haul * 1000.0,
                                r.capital / t,
                                near.as_ref()
                                    .map_or("".into(), |e| format!("{:.0}", e.total_cost_per_t)),
                                near.as_ref()
                                    .map_or("".into(), |e| e.fuel.code().to_string()),
                                r.note,
                            );
                        }
                        Ok(r) => println!(
                            "{n},{},{furnace},{site},,,error,no glass {}",
                            fuel.code(),
                            r.note
                        ),
                        Err(err) => println!("{n},{},{furnace},{site},,,error,{err}", fuel.code()),
                    }
                }
            }
        }
    }
}

/// CER1d: `bal5_play kiln_compare`: the comparison's own order (the three
/// cheapest candidates of glass in regions 5 and 2 before and after
/// research, and of lime in region 2), with the time it took.
fn kiln_compare(args: &Args) {
    let seed: u64 = num(args, "seed", SEED as f64) as u64;
    let world = kiln_world(seed);
    let none = std::collections::BTreeSet::new();
    println!(
        "product,region,stage,rank,candidate,x_km,z_km,total_t,raw_t,fuel_t,transport_t,fixed_t,fuel,fuel_t_t,ms"
    );
    for (product, n) in [
        (KilnProduct::Glass, 5u32),
        (KilnProduct::Glass, 2),
        (KilnProduct::Lime, 2),
        (KilnProduct::Lime, 5),
    ] {
        let started = std::time::Instant::now();
        let c = world.compare_kiln_sites(n, product, &none).unwrap();
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        for (stage, name) in [(&c.before, "before"), (&c.after, "after")] {
            for (i, s) in stage
                .sites
                .iter()
                .filter(|s| s.estimate.is_some())
                .take(3)
                .enumerate()
            {
                let e = s.estimate.as_ref().unwrap();
                let g = |p: &str| {
                    e.costs
                        .iter()
                        .filter(|(k, _)| k.split(':').next() == Some(p))
                        .map(|(_, v)| v)
                        .sum::<f64>()
                };
                println!(
                    "{},{n},{name},{},{},{:.2},{:.2},{:.0},{:.0},{:.0},{:.0},{:.0},{},{:.2},{ms:.1}",
                    product.code(),
                    i + 1,
                    s.site.0,
                    s.position.x_m as f64 / 1000.0,
                    s.position.z_m as f64 / 1000.0,
                    e.total_cost_per_t,
                    g("raw"),
                    g("fuel"),
                    g("transport"),
                    g("wages") + g("upkeep") + g("capital"),
                    e.fuel.code(),
                    e.fuel_t_per_t,
                );
                if args.contains_key("legs") {
                    for l in &e.legs {
                        println!(
                            "#   {} {:.0} kg/t from region {} ({:.2}, {:.2}) {:.1} km {:.0}/t{}",
                            l.material,
                            l.kg_per_t,
                            l.source.region,
                            l.source.position.x_m as f64 / 1000.0,
                            l.source.position.z_m as f64 / 1000.0,
                            l.km,
                            l.cost_per_t,
                            if l.outgoing { " (out)" } else { "" }
                        );
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- soap (FAT1d)

fn soap_compare(args: &Args) {
    let seed: u64 = arg(args, "seed", &SEED.to_string()).parse().unwrap();
    let world = setup_soap_survey_world(seed);
    println!("# soap_compare: seed {seed}; compare_soap_sites per candidate (silver per t soap)");
    println!(
        "region,site,water_mg_l,tallow_pct,fuel,active,loss_kg,soap_t_day,total_t,raw_t,fuel_t,transport_t,waste_t,fixed_t"
    );
    let none = std::collections::BTreeSet::new();
    for n in 1..=6 {
        let Ok(cmp) = world.compare_soap_sites(n, &none) else {
            continue;
        };
        for s in cmp.sites {
            let Some(e) = s.estimate else {
                println!("{n},{},unanalyzed,,,,,,,,,,", s.site.0);
                continue;
            };
            let raw: f64 = e
                .costs
                .iter()
                .filter(|(k, _)| k.starts_with("raw:"))
                .map(|(_, v)| *v)
                .sum();
            let fuel: f64 = e
                .costs
                .iter()
                .filter(|(k, _)| k.starts_with("fuel:"))
                .map(|(_, v)| *v)
                .sum();
            let transport: f64 = e
                .costs
                .iter()
                .filter(|(k, _)| k.starts_with("transport:"))
                .map(|(_, v)| *v)
                .sum();
            let waste = e.costs.get("waste:mud_scum").copied().unwrap_or(0.0);
            let fixed = e.costs.get("wages").copied().unwrap_or(0.0)
                + e.costs.get("upkeep").copied().unwrap_or(0.0)
                + e.costs.get("capital").copied().unwrap_or(0.0);
            println!(
                "{n},{},{:.2},{},{},{:.4},{:.4},{:.4},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2}",
                s.site.0,
                e.water_hardness_mg_l,
                e.tallow_percent,
                e.fuel.code(),
                e.active_fraction,
                e.hardness_loss_kg_per_batch,
                e.soap_t_per_day,
                e.total_cost_per_t,
                raw,
                fuel,
                transport,
                waste,
                fixed
            );
        }
    }
}

fn setup_soap_survey_world(seed: u64) -> World {
    use chemifacta_world::{AssayProtocol, Grams, SurveyId, WaterLiters};
    let mut econ = Economy::new(seed).unwrap();
    econ.credit(LedgerCategory::Sale, 500_000_000, CAPITAL_TEXT)
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), seed, econ).unwrap();
    for n in 2..=6 {
        let _ = world.send_expedition(n);
    }
    while (2..=6).any(|n| world.knowledge().region(n).unwrap().report.is_none()) {
        world.advance_day().unwrap();
    }
    let proto = AssayProtocol {
        grade_resolution_ppm: 1000,
        salinity_resolution_mg_per_water_liter: 100,
    };
    for n in 1..=6 {
        if n > 1 {
            let _ = world.establish(n, BaseKind::FactorySite);
        }
        let mut fresh = world.config().generate_region(world.seed(), n).unwrap();
        let day = world.day();
        for _ in 0..day {
            fresh.advance_day().unwrap();
        }
        let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
        let mut next_id = knowledge
            .reports()
            .iter()
            .map(|rep| rep.id.0)
            .max()
            .unwrap_or(0)
            + 1;
        let terrain = fresh.truth().terrain().clone();
        let mut pts = Vec::new();
        for rv in fresh.truth().rivers() {
            if let Some(pos) = rv
                .path
                .iter()
                .filter_map(|c| terrain.position(*c))
                .find(|p| {
                    fresh
                        .surface_target(*p)
                        .is_ok_and(|t| t == chemifacta_world::SurveyTarget::River(rv.id))
                })
            {
                pts.push(pos);
            }
        }
        if let Some(lp) = fresh
            .truth()
            .lakes()
            .first()
            .and_then(|l| terrain.position(l.minimum))
        {
            pts.push(lp);
        }
        let mut water_reports = Vec::new();
        for p in pts {
            if let Ok(sample) = fresh.sample_surface(p, Grams(1000), WaterLiters(10))
                && let Ok(report) = sample.analyse(SurveyId(next_id), proto)
            {
                next_id += 1;
                water_reports.push(report);
            }
        }
        world
            .with_region(n, |r, industry, _| {
                for rep in knowledge.reports() {
                    industry.apply_survey(r, rep.clone())?;
                }
                for rep in water_reports {
                    industry.apply_survey(r, rep)?;
                }
                Ok(())
            })
            .unwrap();
    }
    world
}

fn soap(args: &Args) {
    use chemifacta_economy::Feedstock;
    use chemifacta_economy::regional::{
        mine::MineOutput,
        works::{self, KilnForm, KilnFuel, SoapInput, WorksKind},
    };
    use chemifacta_world::Mineral;
    let seed: u64 = arg(args, "seed", &SEED.to_string()).parse().unwrap();
    let days: u64 = arg(args, "days", "28").parse().unwrap();
    let tallow_pct: u32 = arg(args, "tallow", "60").parse().unwrap();
    println!("# soap rank: seed {seed}, {days} days after first batch start, tallow={tallow_pct}%");
    println!(
        "region,site,fuel,water_mg_l,active,loss_kg_batch,batches,soap_t,feed_t,fuel_t_t,feed_silver_t,labor_upkeep_t,freight_t,total_silver_t,est_total_t"
    );
    let base = setup_soap_survey_world(seed);
    let none = std::collections::BTreeSet::new();
    for n in 1..=6 {
        let Ok(cmp) = base.compare_soap_sites(n, &none) else {
            continue;
        };
        let Some(best) = cmp
            .sites
            .iter()
            .filter_map(|s| s.estimate.as_ref().map(|e| (s, e)))
            .min_by(|a, b| a.1.total_cost_per_t.total_cmp(&b.1.total_cost_per_t))
        else {
            continue;
        };
        let mut world = setup_soap_survey_world(seed);
        let mut mines = Vec::new();
        let r1 = world.region(1).unwrap().region();
        let r1_shore = PublicScenario::build(r1, r1.knowledge())
            .ok()
            .and_then(|t| t.shore_sites.values().next().copied())
            .or_else(|| {
                world
                    .region(1)
                    .unwrap()
                    .industry()
                    .site_candidates(r1)
                    .ok()
                    .and_then(|v| v.first().map(|(id, _)| *id))
            });
        let r1_salt = r1_shore.and_then(|site| {
            world
                .build_factory_design(
                    1,
                    site,
                    FactoryDesign::Saltworks(SaltworksConditions::improved(0.85)),
                    FactorySize::Pilot,
                    1.0,
                    None,
                )
                .ok()
        });
        for dep_n in [1, 2, n] {
            if world.region(dep_n).is_err() {
                continue;
            }
            for min in [Mineral::Coal, Mineral::Limestone] {
                if let Some((id, pos)) = iron_deposit(&world, dep_n, min)
                    && let Ok(m_id) = world.build_mine(dep_n, id, 6_000_000)
                {
                    let _ = world.with_region(dep_n, |_, ind, _| {
                        if !chemifacta_economy::regional::mine::lots_only(min) {
                            ind.set_mine_output(m_id, MineOutput::Lots)?;
                        }
                        Ok(())
                    });
                    mines.push((dep_n, m_id));
                    if min == Mineral::Limestone && dep_n == n {
                        let _ = world.build_kiln_works(
                            n,
                            WorksKind::LimeKiln,
                            pos,
                            2_000_000,
                            None,
                            None,
                            Some(KilnForm::Lime(best.1.fuel)),
                        );
                    }
                }
            }
        }
        let n_reg = world.region(n).unwrap().region();
        let n_cand = world
            .region(n)
            .unwrap()
            .industry()
            .site_candidates(n_reg)
            .unwrap()[0]
            .0;
        let _ = world.build_factory(
            n,
            n_cand,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
        );
        if best.1.fuel == KilnFuel::Wood {
            let forest = iron_forest(&world, n);
            let _ = world.build_works(n, WorksKind::LoggingCamp, forest, 2_000_000, None, None);
        }
        if tallow_pct > 0 {
            let _ = world.set_soap_feed_order(n, Feedstock::Tallow, 400.0);
        }
        if tallow_pct < 100 {
            let _ = world.set_soap_feed_order(2, Feedstock::CoconutOil, 400.0);
        }
        let move_all = |w: &mut World, ms: &[(RegionNumber, u64)]| {
            for &(rn, mid) in ms {
                let _ = w.with_region(rn, |_, ind, _| {
                    if ind.mine_yard(mid).is_some() || ind.mine_seam_yard(mid).is_some() {
                        ind.move_mine_yard_to_depot(mid)?;
                    }
                    Ok(())
                });
            }
        };
        for _ in 0..25 {
            move_all(&mut world, &mines);
            world.advance_day().unwrap();
        }
        if n != 1
            && let Some(salt_f) = r1_salt
        {
            let src = ShipmentSource::Warehouse { factory: salt_f };
            for k in [RouteKind::Road, RouteKind::Sea] {
                if world.quote_shipment(1, n, k, &src, 2000.0).is_ok() {
                    let _ = world.send(1, n, k, src, 2000.0);
                    break;
                }
            }
        }
        if n != 2 && tallow_pct < 100 {
            let src = ShipmentSource::WorksItem {
                item: works::COCONUT_OIL.into(),
            };
            for k in [RouteKind::Road, RouteKind::Sea] {
                if world.quote_shipment(2, n, k, &src, 4000.0).is_ok() {
                    let _ = world.send(2, n, k, src, 4000.0);
                    break;
                }
            }
        }
        for _ in 0..15 {
            move_all(&mut world, &mines);
            world.advance_day().unwrap();
        }
        let day_before = world.economy().player_view().day;
        let soap_id = world
            .build_soap_works(
                n,
                best.0.position,
                SoapInput {
                    batch_fat_grams: 1_360_000,
                    tallow_percent: tallow_pct,
                    fuel: best.1.fuel,
                },
            )
            .unwrap();
        let mut batches = 0u64;
        let mut fuel_burned = 0.0_f64;
        let mut last_active = 0.0_f64;
        let mut last_loss = 0.0_f64;
        for _ in 0..days {
            move_all(&mut world, &mines);
            world.advance_day().unwrap();
            let today = world.day();
            let w = &world.region(n).unwrap().industry().works()[&soap_id];
            if let Some(last) = w.last.as_ref()
                && last.day == today
                && let Some(sr) = last.soap.as_ref()
            {
                fuel_burned += sr.fuel_kg;
                if sr.batch_complete {
                    batches += 1;
                    last_active = sr.active_fraction;
                    last_loss = sr.hardness_loss_soap_kg;
                }
            }
        }
        let soap_kg = world
            .region(n)
            .unwrap()
            .industry()
            .works_item_kg(works::SOAP)
            .unwrap_or(0.0);
        let soap_t = soap_kg / 1000.0;
        let view = world.economy().player_view();
        let day_after = view.day;
        let mut feed_silver = 0u64;
        let mut labor_upkeep = 0u64;
        let mut freight = 0u64;
        for entry in view
            .ledger
            .into_iter()
            .filter(|e| e.day > day_before && e.day <= day_after && e.amount < 0)
        {
            let neg = (-entry.amount) as u64;
            match entry.category {
                LedgerCategory::FuelAndRawMaterial => feed_silver += neg,
                LedgerCategory::Labor | LedgerCategory::Upkeep => labor_upkeep += neg,
                LedgerCategory::Transport => freight += neg,
                _ => {}
            }
        }
        let total = feed_silver + labor_upkeep + freight;
        if soap_t > 0.0 {
            println!(
                "{n},{},{},{:.2},{:.4},{:.4},{batches},{soap_t:.3},{:.3},{:.3},{:.2},{:.2},{:.2},{:.2},{:.2}",
                best.0.site.0,
                best.1.fuel.code(),
                best.1.water_hardness_mg_l,
                last_active,
                last_loss,
                f64::from(batches as u32) * 1.36,
                (fuel_burned / 1000.0) / soap_t,
                feed_silver as f64 / soap_t,
                labor_upkeep as f64 / soap_t,
                freight as f64 / soap_t,
                total as f64 / soap_t,
                best.1.total_cost_per_t
            );
        } else {
            println!(
                "{n},{},{},{:.2},0,0,{batches},0,0,0,0,0,0,0,{:.2}",
                best.0.site.0,
                best.1.fuel.code(),
                best.1.water_hardness_mg_l,
                best.1.total_cost_per_t
            );
        }
    }
}

fn fert_compare(args: &Args) {
    let seed: u64 = arg(args, "seed", &SEED.to_string()).parse().unwrap();
    let mut world = setup_soap_survey_world(seed);
    let mut analyzed = std::collections::BTreeSet::new();
    analyzed.insert("phosphate_rock".to_string());
    analyzed.insert("bone_ash".to_string());
    analyzed.insert("ammonia_liquor".to_string());
    let none = std::collections::BTreeSet::new();
    // Place coke ovens in each region at a non-city candidate site so AS comparison evaluates.
    for n in 1..=6 {
        let Ok(st) = world.region(n) else { continue };
        let city = st.region().truth().cities()[0].position;
        if let Ok(cands) = st.industry().site_candidates(st.region())
            && let Some(&(_, pos)) = cands.iter().max_by(|(_, a), (_, b)| {
                let da = (f64::from(a.x_m) - f64::from(city.x_m))
                    .hypot(f64::from(a.z_m) - f64::from(city.z_m));
                let db = (f64::from(b.x_m) - f64::from(city.x_m))
                    .hypot(f64::from(b.z_m) - f64::from(city.z_m));
                da.total_cmp(&db)
            })
        {
            let _ = world.build_works(
                n,
                chemifacta_economy::regional::works::WorksKind::CokeOvens,
                pos,
                20_000_000,
                None,
                None,
            );
        }
    }
    println!("# fertilizer compare: seed {seed}");
    println!(
        "product,region,best_site,x_km,z_km,total_silver_t,raw_acid_t,fuel_t,transport_t,fixed_t,runner_up_site,runner_up_silver_t,ms"
    );
    for n in 1..=6 {
        let t0 = std::time::Instant::now();
        if let Ok(cmp) = world.compare_superphosphate_sites(n, &analyzed)
            && let Some(e) = cmp.sites.first().and_then(|s| s.estimate.as_ref())
        {
            let s0 = &cmp.sites[0];
            let (s1_id, s1_cost) = cmp
                .sites
                .get(1)
                .and_then(|s| {
                    s.estimate
                        .as_ref()
                        .map(|e2| (s.site.0, e2.total_cost_per_t))
                })
                .unwrap_or((0, 0.0));
            let raw = e.costs.get("raw:phosphate_rock").copied().unwrap_or(0.0)
                + e.costs.get("raw:bone_ash").copied().unwrap_or(0.0)
                + e.costs.get("raw:sulfuric_acid").copied().unwrap_or(0.0);
            let tr: f64 = e
                .costs
                .iter()
                .filter(|(k, _)| k.starts_with("transport:"))
                .map(|(_, v)| *v)
                .sum();
            let fx = e.costs.get("wages").copied().unwrap_or(0.0)
                + e.costs.get("upkeep").copied().unwrap_or(0.0)
                + e.costs.get("capital").copied().unwrap_or(0.0);
            println!(
                "superphosphate,{n},{},{:.1},{:.1},{:.2},{raw:.2},0.00,{tr:.2},{fx:.2},{s1_id},{s1_cost:.2},{:.2}",
                s0.site.0,
                f64::from(s0.position.x_m) / 1000.0,
                f64::from(s0.position.z_m) / 1000.0,
                e.total_cost_per_t,
                t0.elapsed().as_secs_f64() * 1000.0
            );
        }
        let t1 = std::time::Instant::now();
        if let Ok(cmp) = world.compare_ammonium_sulfate_sites(n, &analyzed, &none)
            && let Some(e) = cmp.sites.first().and_then(|s| s.estimate.as_ref())
        {
            let s0 = &cmp.sites[0];
            let (s1_id, s1_cost) = cmp
                .sites
                .get(1)
                .and_then(|s| {
                    s.estimate
                        .as_ref()
                        .map(|e2| (s.site.0, e2.total_cost_per_t))
                })
                .unwrap_or((0, 0.0));
            let raw = e.costs.get("raw:sulfuric_acid").copied().unwrap_or(0.0)
                + e.costs.get("raw:quicklime").copied().unwrap_or(0.0);
            let fuel: f64 = e
                .costs
                .iter()
                .filter(|(k, _)| k.starts_with("fuel:"))
                .map(|(_, v)| *v)
                .sum();
            let tr: f64 = e
                .costs
                .iter()
                .filter(|(k, _)| k.starts_with("transport:"))
                .map(|(_, v)| *v)
                .sum();
            let fx = e.costs.get("wages").copied().unwrap_or(0.0)
                + e.costs.get("upkeep").copied().unwrap_or(0.0)
                + e.costs.get("capital").copied().unwrap_or(0.0);
            println!(
                "ammonium_sulfate,{n},{},{:.1},{:.1},{:.2},{raw:.2},{fuel:.2},{tr:.2},{fx:.2},{s1_id},{s1_cost:.2},{:.2}",
                s0.site.0,
                f64::from(s0.position.x_m) / 1000.0,
                f64::from(s0.position.z_m) / 1000.0,
                e.total_cost_per_t,
                t1.elapsed().as_secs_f64() * 1000.0
            );
        }
    }
    // Performance measurement: 30 single-region vs full-planet day ticks (including AS + Leblanc HCl absorber).
    let (r1_city, _) = world
        .region(1)
        .map(|s| {
            let m = chemifacta_industry::public::PublicScenario::build(
                s.region(),
                s.region().knowledge(),
            )
            .unwrap();
            let c = s.region().truth().cities()[0].position;
            let id = m
                .network
                .nodes()
                .values()
                .find(|nd| nd.position == c)
                .unwrap()
                .id;
            (id, c)
        })
        .unwrap();
    if let Ok(fid) = world.build_factory_design(
        1,
        r1_city,
        chemifacta_economy::regional::FactoryDesign::Soda {
            route: chemifacta_process::soda::SodaRoute::Leblanc,
            settings: Box::new(chemifacta_process::soda::SodaSettings {
                fuel_model_revision: 3,
                ..Default::default()
            }),
        },
        FactorySize::Pilot,
        1.0,
        None,
    ) {
        let _ = world.add_hcl_absorber(1, fid);
    }
    if let Ok(as_pos) = world
        .region(3)
        .map(|s| s.region().truth().cities()[0].position)
    {
        let _ = world.build_ammonium_sulfate_works(
            3,
            as_pos,
            500_000,
            chemifacta_economy::regional::works::AmmoniumSulfateInput {
                fuel: chemifacta_economy::regional::works::KilnFuel::Coal,
                feed: Default::default(),
            },
        );
    }
    let tp = std::time::Instant::now();
    for _ in 0..30 {
        world.advance_day().unwrap();
    }
    let planet_ms = tp.elapsed().as_secs_f64() * 1000.0 / 30.0;
    let mut r1_econ = Economy::new(12).unwrap();
    r1_econ
        .credit(LedgerCategory::Sale, 50_000_000, "perf")
        .unwrap();
    let mut r1 = world.config().generate_region(seed, 1).unwrap();
    let mut ind = chemifacta_economy::regional::RegionalIndustry::new(&mut r1).unwrap();
    let tr = std::time::Instant::now();
    for _ in 0..30 {
        ind.advance_day(&mut r1, &mut r1_econ).unwrap();
    }
    let region_ms = tr.elapsed().as_secs_f64() * 1000.0 / 30.0;
    println!("perf,single_region_ms={region_ms:.3},planet_ms={planet_ms:.3}");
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
        "quotes" => quotes(&args),
        "audit" => audit(&args),
        "iron" => iron(&args),
        "iron_compare" => iron_compare(&args),
        "glass" => glass(&args),
        "kiln_compare" => kiln_compare(&args),
        "soap" => soap(&args),
        "soap_compare" => soap_compare(&args),
        "fert_compare" => fert_compare(&args),
        m => panic!("mode {m}: prices or play"),
    }
}
