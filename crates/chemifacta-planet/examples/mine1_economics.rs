//! MINE1 (docs/economy/MINE1.md「採算の例」): what a mine's ore costs where it
//! is used, against the existing sources.
//!
//! `cargo run -p chemifacta-planet --release --example mine1_economics [seed] [scale]`
//!
//! 1. Soda nitre for a lead-chamber works at the city of Gram hills (3)
//!    (pyrite, Glover tower and 10 m absorber, 4 kg nitre per 100 kg S;
//!    PILOT factor 1): from the city merchant (CH1b), or from a mine on Tal
//!    plateau's (6) nitratine deposit, hauled to Tal's warehouse and sent by
//!    road (or sea, where a route exists) to Gram's warehouse. `scale` mines
//!    for that many works (default 1).
//! 2. Limestone for an ammonia-soda works at the city of Gram hills (3)
//!    (CH1b's default conditions, PILOT factor 1): straight from Gram's own
//!    deposit (the existing rule), from a Gram limestone mine, or from a
//!    limestone mine in Seran basin (1) sent to Gram.
//!
//! Each region is generated on its own from the planet seed, every deposit
//! and water body surveyed. A cost a day is the quote's running cost +
//! upkeep + construction / 10 years (CH1b's convention); per kg of the
//! principal component the mine's grade is the player's survey. The
//! inter-region freight is the planet route's for one lot of `days` days of
//! the works' need (1 and 30). Nothing is tuned: every value is the game's.
use chemifacta_economy::{
    Economy,
    regional::{
        FactoryDesign, FactoryQuote, FactorySize, LeadChamberPilotConditions, MerchantPrices,
        RegionalIndustry,
    },
};
use chemifacta_industry::{Material, public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_lab::sulfuric_acid::{AbsorberDesign, ContactorDesign, SulfurSource};
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::{Mineral, Region};

fn surveyed(config: &PlanetConfig, seed: u64, number: RegionNumber) -> Region {
    let mut region = config.generate_region(seed, number).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    region
}
fn city_node(region: &Region) -> chemifacta_logistics::NodeId {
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
/// Silver a day: running + upkeep + construction over 10 years.
fn daily(quote: &FactoryQuote) -> f64 {
    quote.operating_silver_per_day as f64
        + quote.upkeep_silver_per_day as f64
        + quote.construction_silver as f64 / 3650.0
}
/// (silver a day of the feed: price + freight, kg a day).
fn feed(quote: &FactoryQuote, material: Material, price: f64) -> (f64, f64) {
    quote
        .feeds
        .iter()
        .filter(|f| f.material == material)
        .map(|f| {
            let kg = f.daily_stock.total().unwrap().0 as f64 / 1e9;
            (
                kg * f.silver_per_kg.unwrap_or(price) + f.route.cost_microcredits as f64 / 1e6,
                kg,
            )
        })
        .fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1))
}
struct MineCost {
    ore_t: f64,
    crew: u64,
    construction: u64,
    product_kg: f64,
    per_kg: f64,
    parts: String,
}
/// A mine digging enough ore for `need_kg` of the principal component a day
/// (by the surveyed grade, ore rounded up to 10 kg), its cost per kg at its
/// region's warehouse.
fn mine_cost(
    runtime: &RegionalIndustry,
    region: &Region,
    economy: &Economy,
    mineral: Mineral,
    need_kg: f64,
) -> std::result::Result<MineCost, String> {
    let deposit = region
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == mineral)
        .ok_or("no deposit")?
        .id;
    let probe = runtime
        .quote_mine(region, economy, deposit, 1_000_000)
        .map_err(|e| e.to_string())?;
    let grade = probe.surveyed_grade_ppm as f64 / 1e6;
    let ore_g = ((need_kg / grade * 1000.0) / 10_000.0).ceil() as u64 * 10_000;
    let q = runtime
        .quote_mine(region, economy, deposit, ore_g)
        .map_err(|e| e.to_string())?;
    let product_kg = q.product_grams_per_day as f64 / 1000.0;
    let day = q.daily_silver() as f64 + q.construction_silver as f64 / 3650.0;
    Ok(MineCost {
        ore_t: ore_g as f64 / 1e6,
        crew: q.crew_count,
        construction: q.construction_silver,
        product_kg,
        per_kg: day / product_kg,
        parts: format!(
            "grade {:.1} %, depth {} m; a day: wages {}, upkeep {}, power {}, haul to the warehouse {} ({} d), residue {}, construction/10y {:.0}",
            grade * 100.0,
            q.depth_mm / 1000,
            q.wages_per_day,
            q.upkeep_per_day,
            q.power_per_day,
            q.freight_per_day,
            q.freight_days,
            q.disposal_per_day,
            q.construction_silver as f64 / 3650.0
        ),
    })
}
/// The cheapest planet route's freight per kg for a lot of `kg` (None: no
/// route).
fn interregion(
    config: &PlanetConfig,
    catalog: &chemifacta_logistics::Catalog,
    from: RegionNumber,
    to: RegionNumber,
    cargo: &str,
    kg: f64,
) -> Option<(f64, u64, RouteKind)> {
    [RouteKind::Road, RouteKind::Sea]
        .into_iter()
        .filter_map(|kind| {
            InterRegionNetwork::default()
                .quote(
                    config,
                    catalog,
                    from,
                    to,
                    kind,
                    cargo,
                    (kg * 1000.0).ceil() as u64,
                    1,
                )
                .ok()
                .map(|q| (q.cost_silver as f64 / kg, q.days, kind))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let seed: u64 = args
        .next()
        .map(|s| s.parse().unwrap())
        .unwrap_or(0x4348454d);
    let scale: f64 = args.next().map(|s| s.parse().unwrap()).unwrap_or(1.0);
    let config = PlanetConfig::bundled().unwrap();
    let catalog = chemifacta_industry::public::PublicScenario::catalog().unwrap();
    let economy = Economy::new(1).unwrap();
    println!("seed {seed:#x}, scale {scale}");

    // 1. Nitre for Gram's lead-chamber works.
    let mut gram = surveyed(&config, seed, 3);
    let gram_runtime = RegionalIndustry::new(&mut gram).unwrap();
    let freight = InterRegionNetwork::export_freight(
        &config,
        &chemifacta_logistics::Catalog::bundled().unwrap(),
        3,
    )
    .unwrap();
    let prices = MerchantPrices::with_import_freight(freight.freight_per_kg).unwrap();
    let conditions = LeadChamberPilotConditions {
        source: SulfurSource::Pyrite,
        nitre_per_100_sulfur: 4.0,
        glover: true,
        absorber: Some(AbsorberDesign {
            contactor: ContactorDesign::Packed { height_m: 10.0 },
            stages: 0,
        }),
        ..LeadChamberPilotConditions::default()
    };
    let works = gram_runtime
        .quote_build_design(
            &gram,
            city_node(&gram),
            FactoryDesign::LeadChamber(conditions),
            FactorySize::Pilot,
            1.0,
            None,
            Some(prices),
        )
        .unwrap();
    let acid_t = works.product_kg_per_day / 1000.0;
    let (merchant_day, nitre_kg) = feed(&works, Material::Nitre, 0.0);
    let per_t = daily(&works) / acid_t;
    println!("\n## 1. Soda nitre for a lead-chamber works at Gram (3)");
    println!(
        "works: {:.3} t H2SO4/day, nitre {:.1} kg NaNO3/day; merchant {:.2} silver/kg + freight in the region = {:.2} silver/kg",
        acid_t,
        nitre_kg,
        prices.nitre_per_kg,
        merchant_day / nitre_kg
    );
    let mut tal = surveyed(&config, seed, 6);
    let tal_runtime = RegionalIndustry::new(&mut tal).unwrap();
    let mine = mine_cost(
        &tal_runtime,
        &tal,
        &economy,
        Mineral::Nitratine,
        nitre_kg * scale,
    )
    .unwrap();
    println!(
        "Tal nitratine mine: {:.2} t ore/day, crew {}, construction {} silver, {:.1} kg NaNO3/day at Tal's warehouse: {:.2} silver/kg ({})",
        mine.ore_t, mine.crew, mine.construction, mine.product_kg, mine.per_kg, mine.parts
    );
    println!(
        "| lot (days of need) | Tal -> Gram freight silver/kg | route | days | mine + freight silver/kg | merchant silver/kg | H2SO4 silver/t (mine) | H2SO4 silver/t (merchant) |"
    );
    for days in [1.0, 30.0] {
        let lot = nitre_kg * scale * days;
        match interregion(&config, &catalog, 6, 3, Material::Nitre.cargo(), lot) {
            Some((per_kg, trip, kind)) => {
                let delivered = mine.per_kg + per_kg;
                let mine_t = per_t + (nitre_kg * delivered - merchant_day) / acid_t;
                println!(
                    "| {days} | {per_kg:.2} | {kind:?} | {trip} | {delivered:.2} | {:.2} | {mine_t:.0} | {per_t:.0} |",
                    merchant_day / nitre_kg
                );
            }
            None => println!("| {days} | no route | | | | | | |"),
        }
    }

    // 2. Limestone for an ammonia-soda works at Gram.
    println!("\n## 2. Limestone for an ammonia-soda works at Gram (3)");
    let soda = gram_runtime
        .quote_build_design(
            &gram,
            city_node(&gram),
            FactoryDesign::Soda {
                route: SodaRoute::Solvay,
                settings: SodaSettings::default(),
            },
            FactorySize::Pilot,
            1.0,
            None,
            Some(prices),
        )
        .unwrap();
    let costs = chemifacta_industry::Costs::bundled().unwrap();
    let (deposit_day, lime_kg) = feed(&soda, Material::Limestone, costs.limestone_per_kg);
    let soda_t = soda.product_kg_per_day / 1000.0;
    println!(
        "works: {:.3} t Na2CO3/day, limestone {:.1} kg CaCO3/day; from Gram's deposit (0.08 silver/kg at the source + freight): {:.3} silver/kg = {:.0} silver/t Na2CO3",
        soda_t,
        lime_kg,
        deposit_day / lime_kg,
        deposit_day / soda_t
    );
    println!(
        "| source | mine | silver/kg CaCO3 at the warehouse | freight to Gram silver/kg | delivered silver/kg | silver/t Na2CO3 (limestone) |"
    );
    let gram_mine = mine_cost(
        &gram_runtime,
        &gram,
        &economy,
        Mineral::Limestone,
        lime_kg * scale,
    )
    .unwrap();
    println!(
        "| Gram deposit (existing) | - | - | - | {:.3} | {:.0} |",
        deposit_day / lime_kg,
        deposit_day / soda_t
    );
    println!(
        "| Gram mine | {:.2} t/day, crew {}, {} silver | {:.3} | 0 | {:.3} | {:.0} |",
        gram_mine.ore_t,
        gram_mine.crew,
        gram_mine.construction,
        gram_mine.per_kg,
        gram_mine.per_kg,
        gram_mine.per_kg * lime_kg / soda_t
    );
    let mut seran = surveyed(&config, seed, 1);
    let seran_runtime = RegionalIndustry::new(&mut seran).unwrap();
    let seran_mine = mine_cost(
        &seran_runtime,
        &seran,
        &economy,
        Mineral::Limestone,
        lime_kg * scale,
    )
    .unwrap();
    for days in [1.0, 30.0] {
        let lot = lime_kg * scale * days;
        match interregion(&config, &catalog, 1, 3, Material::Limestone.cargo(), lot) {
            Some((per_kg, trip, kind)) => {
                let delivered = seran_mine.per_kg + per_kg;
                println!(
                    "| Seran mine, lot of {days} d ({kind:?}, {trip} d) | {:.2} t/day, crew {}, {} silver | {:.3} | {per_kg:.3} | {delivered:.3} | {:.0} |",
                    seran_mine.ore_t,
                    seran_mine.crew,
                    seran_mine.construction,
                    seran_mine.per_kg,
                    delivered * lime_kg / soda_t
                );
            }
            None => println!("| Seran mine, lot of {days} d | no route | | | | |"),
        }
    }
    println!("Gram mine: {}", gram_mine.parts);
    println!("Seran mine: {}", seran_mine.parts);
}
