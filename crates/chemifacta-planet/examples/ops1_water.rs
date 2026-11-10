//! OPS1: can choosing the water intake end the water shortage of large
//! factories in region 1? (docs/economy/OPS1.md「取水口と大きな工場」)
//!
//! `cargo run -p chemifacta-planet --release --example ops1_water [factories] [days]`
//!
//! A new game (seed 0x4348454d, as BAL3/W4) with the home region fully
//! surveyed and benchmark silver (100,000,000; nothing is sold). `factories`
//! PILOT plants of the sulfate process at design factor 1 (1,314 L of water a
//! day each) are built at the first city, all with the same intake: the
//! default one, or each of the other choices of the site in turn. Reports the
//! factory days that produced, the days a water lot was refused by the
//! environment, the water withdrawn and the freight paid for water. Nothing
//! is tuned to a target; every value is a provisional game setting.
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{FactorySize, IntakeOption, RefusalCause, Replenishment},
};
use chemifacta_industry::{Material, public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_logistics::NodeId;
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};

const SEED: u64 = 0x4348_454d;

fn new_game() -> (World, NodeId) {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 100_000_000, "OPS1 benchmark capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), SEED, economy).unwrap();
    let fresh = world
        .config()
        .generate_region(world.seed(), HOME_REGION)
        .unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(HOME_REGION, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
    let state = world.region(HOME_REGION).unwrap();
    let topology = PublicScenario::build(state.region(), state.region().knowledge()).unwrap();
    let city = state.region().truth().cities()[0].position;
    let node = topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .unwrap()
        .id;
    (world, node)
}

fn describe(o: &IntakeOption, withdrawal: u64) -> String {
    format!(
        "{:?} node {} ({:.2} km E, {:.2} km S), flow {} L/day ({:.1} x one plant), {:.2} km by road",
        o.kind,
        o.node.0,
        o.position.x_m as f64 / 1000.0,
        o.position.z_m as f64 / 1000.0,
        o.flow_liters_per_day,
        o.flow_liters_per_day as f64 / withdrawal as f64,
        o.distance_km
    )
}

fn run(
    count: usize,
    days: u64,
    intake: Option<NodeId>,
) -> (u64, u64, u64, u64, std::collections::BTreeMap<String, u64>) {
    let (mut world, node) = new_game();
    for _ in 0..count {
        world
            .build_factory_intake(
                HOME_REGION,
                node,
                SodaRoute::Leblanc,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
                intake,
            )
            .unwrap();
    }
    let start = world.today();
    let exported = |w: &World| {
        w.region(HOME_REGION)
            .unwrap()
            .industry()
            .environment()
            .ledger()
            .water_exports
            .water_mass()
            .0
    };
    let before = exported(&world);
    let (mut produced, mut refused_days) = (0, 0);
    let mut reasons = std::collections::BTreeMap::new();
    for _ in 0..days {
        let report = world.advance_day().unwrap();
        let region = &report.regions[&HOME_REGION];
        produced += region.produced.len() as u64;
        for day in region.factories.values() {
            for reason in day.reasons() {
                let text = serde_json::to_value(&reason).unwrap();
                let key = format!(
                    "{} {}",
                    text["kind"].as_str().unwrap(),
                    text["material"].as_str().unwrap_or("")
                );
                *reasons.entry(key).or_insert(0) += 1;
            }
        }
        refused_days += region
            .factories
            .values()
            .filter(|d| {
                d.feeds.iter().any(|f| {
                    f.material == Material::Water
                        && matches!(
                            f.replenishment,
                            Replenishment::Refused {
                                cause: RefusalCause::Environment,
                                ..
                            }
                        )
                })
            })
            .count() as u64;
        assert!(world.conservation_audit().unwrap().balanced);
    }
    let water_l = ((exported(&world) - before) / 1_000_000_000) as u64;
    // Freight of the water lots: the region's transport lines minus those of
    // the same plants drawing at the city (distance 0) are the water freight.
    let transport: u64 = world
        .economy()
        .player_view()
        .ledger
        .iter()
        .filter(|e| e.day > start && e.category == LedgerCategory::Transport)
        .map(|e| e.amount.unsigned_abs())
        .sum();
    (produced, refused_days, water_l, transport, reasons)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let count: usize = args.get(1).map_or(12, |a| a.parse().unwrap());
    let days: u64 = args.get(2).map_or(60, |a| a.parse().unwrap());
    let (world, node) = new_game();
    let quote = world
        .quote_factory(
            HOME_REGION,
            node,
            SodaRoute::Leblanc,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
        )
        .unwrap();
    let withdrawal = quote.water_liters_per_day;
    println!(
        "sulfate process, design factor 1: {withdrawal} L of water a day per plant; {count} plants = {} L/day; {days} days",
        withdrawal * count as u64
    );
    println!("intake choices at the city (default marked *):");
    for (i, o) in quote.intakes.iter().enumerate() {
        let mark = if Some(i) == quote.intake { "*" } else { " " };
        println!("  {mark} {}", describe(o, withdrawal));
    }
    println!(
        "intake,produced_factory_days,possible,water_refused_factory_days,water_withdrawn_l,transport_silver"
    );
    let mut choices = vec![(None, "default".to_string())];
    for o in &quote.intakes {
        if Some(o.node) != quote.intake.map(|i| quote.intakes[i].node) {
            choices.push((Some(o.node), format!("{:?} {}", o.kind, o.node.0)));
        }
    }
    for (intake, label) in choices {
        let (produced, refused, water, transport, reasons) = run(count, days, intake);
        println!(
            "{label},{produced},{},{refused},{water},{transport}",
            count as u64 * days
        );
        println!("#   reasons (factory days): {reasons:?}");
    }
}
