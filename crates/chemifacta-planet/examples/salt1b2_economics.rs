//! SALT1b-2 (docs/process/SALT1b.md「SALT1b-2」): per planet region, the city
//! merchant's salt (traditional boiled salt, raked crust, or imported sea
//! salt), a PILOT saltworks at the city under three operating conditions,
//! and the salt cost of a sulfate works there.
//!
//! `cargo run -p chemifacta-planet --example salt1b2_economics [seed]`
//!
//! Each region is generated on its own from the planet seed, every deposit
//! and water body surveyed. Silver a day of a works = running cost + OPS1
//! upkeep (with the ponds' floor) + construction / 10 years; per kg of the
//! halite the true model makes (a design analysis). Nothing is tuned.
use chemifacta_economy::regional::{
    FactoryDesign, FactoryQuote, FactorySize, MerchantPrices, RegionalError, RegionalIndustry,
};
use chemifacta_environment::{Chemical, Phase, Stock};
use chemifacta_industry::{
    Material, public::PublicScenario, saltworks::SaltworksConditions,
    scenario::fully_surveyed_knowledge,
};
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::Region;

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

fn kg(stock: &Stock) -> f64 {
    stock.total().unwrap().0 as f64 / 1e9
}

fn daily(quote: &FactoryQuote) -> f64 {
    quote.operating_silver_per_day as f64
        + quote.upkeep_silver_per_day as f64
        + quote.construction_silver as f64 / 3650.0
}

fn main() {
    let seed: u64 = std::env::args()
        .nth(1)
        .map(|s| s.parse().unwrap())
        .unwrap_or(0x4348454d);
    let config = PlanetConfig::bundled().unwrap();
    let catalog = chemifacta_logistics::Catalog::bundled().unwrap();
    let halite = Chemical::new("NaCl", Phase::Solid).unwrap();
    let water = Chemical::new("H2O", Phase::Liquid).unwrap();
    println!("seed {seed:#x}");
    println!("## merchant salt (per kg of halite)");
    println!(
        "| region | salt | silver/kg | wet kg per kg halite | halite % | free water % | species |"
    );
    let mut regions = Vec::new();
    for number in 1..=6 {
        let mut region = surveyed(&config, seed, number);
        let runtime = RegionalIndustry::new(&mut region).unwrap();
        let freight = InterRegionNetwork::export_freight(&config, &catalog, number).unwrap();
        let prices = MerchantPrices::with_import_freight(freight.freight_per_kg).unwrap();
        let local = runtime.merchant_salt_lot(&region, None, 1.0).unwrap();
        let (lot, price, kind) = match local {
            Some((lot, price)) => (lot, price, "local"),
            None => {
                let (lot, price) = runtime
                    .merchant_salt_lot(&region, Some(prices), 1.0)
                    .unwrap()
                    .unwrap();
                (lot, price, "imported sea salt")
            }
        };
        let species: Vec<String> = lot
            .entries()
            .iter()
            .filter(|(_, m)| m.0 as f64 / 1e9 >= 0.001)
            .map(|(c, m)| format!("{}({:?}) {:.3}", c.formula(), c.phase(), m.0 as f64 / 1e9))
            .collect();
        println!(
            "| {number} | {kind} | {price:.4} | {:.4} | {:.2} | {:.2} | {} |",
            kg(&lot),
            100.0 * lot.mass(&halite).0 as f64 / 1e9 / kg(&lot),
            100.0 * lot.mass(&water).0 as f64 / 1e9 / kg(&lot),
            species.join(", ")
        );
        regions.push((number, region, runtime, prices));
    }
    println!();
    println!(
        "## PILOT saltworks (feed 10 t brine water a day) at the city and at the lake shore's site"
    );
    println!(
        "| region | site | conditions | halite kg/day | product kg/day | dry NaCl % | ponds m2 | pans m2 | dryer m2 | construction | crew | upkeep/day | running/day | of which freight | silver/kg halite |"
    );
    for (number, region, runtime, prices) in &regions {
        let topology = PublicScenario::build(region, region.knowledge()).unwrap();
        let shore = *topology.shore_sites.values().next().unwrap();
        for (site_name, site) in [("city", city_node(region)), ("shore", shore)] {
            for (name, conditions) in [
                ("traditional", SaltworksConditions::traditional()),
                (
                    "solar 0.85 washed dried",
                    SaltworksConditions::improved(0.85),
                ),
                (
                    "solar 1.0 no drying",
                    SaltworksConditions {
                        drying_fraction: 0.0,
                        ..SaltworksConditions::improved(1.0)
                    },
                ),
            ] {
                match runtime.quote_build_design(
                    region,
                    site,
                    FactoryDesign::Saltworks(conditions),
                    FactorySize::Pilot,
                    1.0,
                    None,
                    Some(*prices),
                ) {
                    Ok(q) => {
                        let d = q.saltworks.as_ref().unwrap();
                        let i = &d.installation;
                        let product = q.outputs.get("product-salt").unwrap();
                        let freight: u64 = q
                            .feeds
                            .iter()
                            .map(|f| f.route.cost_microcredits.div_ceil(1_000_000))
                            .sum();
                        let dry =
                            1.0 - product.mass(&water).0 as f64 / product.total().unwrap().0 as f64;
                        println!(
                            "| {number} | {site_name} | {name} | {:.1} | {:.1} | {:.1} | {:.0} | {:.1} | {:.1} | {} | {} | {} | {} | {} | {:.3} |",
                            q.product_kg_per_day,
                            kg(product),
                            100.0 * product.mass(&halite).0 as f64
                                / product.total().unwrap().0 as f64
                                / dry,
                            i.pond_area_m2,
                            i.pan_area_m2,
                            i.dryer_area_m2,
                            q.construction_silver,
                            q.crew_count,
                            q.upkeep_silver_per_day,
                            q.operating_silver_per_day,
                            freight,
                            daily(&q) / q.product_kg_per_day
                        );
                    }
                    Err(RegionalError::NoSalt) => {
                        println!(
                            "| {number} | {site_name} | {name} | refused: no salt | | | | | | | | | | | |"
                        )
                    }
                    Err(e) => println!(
                        "| {number} | {site_name} | {name} | refused: {e} | | | | | | | | | | | |"
                    ),
                }
            }
        }
    }
    println!();
    println!("## sulfate works at the city (PILOT 0.25): its salt feed a day");
    println!(
        "| region | halite kg/day | merchant lot kg/day | silver/day (merchant) | pure NaCl at 0.25 (before) |"
    );
    for (number, region, runtime, _) in &regions {
        let city = city_node(region);
        match runtime.quote_build_design(
            region,
            city,
            FactoryDesign::Soda {
                route: SodaRoute::Leblanc,
                settings: Box::new(SodaSettings::default()),
            },
            FactorySize::Pilot,
            0.25,
            None,
            None,
        ) {
            Ok(q) => {
                let f = q
                    .feeds
                    .iter()
                    .find(|f| f.material == Material::Salt)
                    .unwrap();
                let need = f.daily_stock.mass(&halite).0 as f64 / 1e9;
                let lot = f.merchant_lot.as_ref().map(kg).unwrap_or_default();
                println!(
                    "| {number} | {need:.2} | {lot:.2} | {:.1} | {:.1} |",
                    lot * f.silver_per_kg.unwrap_or_default(),
                    need * 0.25
                );
            }
            Err(e) => println!("| {number} | refused: {e} | | | |"),
        }
    }
}
