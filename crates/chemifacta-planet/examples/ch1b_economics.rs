//! CH1b (docs/economy/CH1b.md「採算の確認」): the cost of a tonne of H2SO4
//! from a lead-chamber works at the city of Tal plateau (6), Gram hills (3)
//! and Seran basin (1), before and after the nitre-recovery towers, and the
//! cost of soda ash from the sulfate works with its own acid instead of the
//! merchant's.
//!
//! `cargo run -p chemifacta-planet --release --example ch1b_economics [seed]`
//!
//! Each region is generated on its own from the planet seed, every deposit
//! and water body surveyed, the works on the city's node (PILOT, design
//! factor 1: 1,000 kg sulfur a day). The cost is the quote's: daily running
//! cost (crew, raw materials at the source or the merchant, freight, waste,
//! external heat) + OPS1 upkeep + construction / 10 years, over the acid the
//! true model makes (a design analysis, not the player's estimate). Nothing is
//! tuned: every price and rule is the game's (BAL2, BAL6, CH1b). The merchant's
//! acid is bought from the city's untouched market (ECON2b), as the works'
//! quote does: a planet of the same seed with Gram and Tal opened supplies it.
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{
        AcidSupply, FactoryDesign, FactoryQuote, FactorySize, LeadChamberPilotConditions,
        MerchantPrices, RegionalIndustry,
    },
};
use chemifacta_industry::{Material, public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_lab::sulfuric_acid::{AbsorberDesign, ContactorDesign, SulfurSource};
use chemifacta_planet::*;
use chemifacta_process::soda::SodaRoute;
use chemifacta_world::Region;

const REGIONS: [(RegionNumber, &str); 3] = [(6, "Tal"), (3, "Gram"), (1, "Seran")];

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

/// A planet of `seed` with Gram and Tal opened and nothing built: its cities'
/// merchant chemical markets.
fn markets(config: &PlanetConfig, seed: u64) -> World {
    let mut economy = Economy::new(seed).unwrap();
    economy
        .credit(LedgerCategory::Sale, 100_000_000, "example capital")
        .unwrap();
    let mut world = World::new(config.clone(), seed, economy).unwrap();
    for (number, _) in REGIONS.into_iter().filter(|r| r.0 != HOME_REGION) {
        world.send_expedition(number).unwrap();
        while world.knowledge().region(number).unwrap().stage != KnowledgeStage::Surveyed {
            world.advance_day().unwrap();
        }
        world.establish(number, BaseKind::FactorySite).unwrap();
    }
    world
}

/// Silver a day: running + upkeep + construction over 10 years.
fn daily(quote: &FactoryQuote) -> f64 {
    quote.operating_silver_per_day as f64
        + quote.upkeep_silver_per_day as f64
        + quote.construction_silver as f64 / 3650.0
}

/// The silver a day of the nitre feed (purchase + freight) and its kg a day.
fn nitre(quote: &FactoryQuote) -> (f64, f64, bool) {
    quote
        .feeds
        .iter()
        .find(|f| f.material == Material::Nitre)
        .map(|f| {
            let kg = f.daily_stock.total().unwrap().0 as f64 / 1e9;
            let price = f
                .silver_per_kg
                .unwrap_or_else(|| chemifacta_industry::Costs::bundled().unwrap().nitre_per_kg);
            (
                kg * price + f.route.cost_microcredits as f64 / 1e6,
                kg,
                f.silver_per_kg.is_some(),
            )
        })
        .unwrap_or((0.0, 0.0, false))
}

fn conditions(source: SulfurSource, towers: bool) -> LeadChamberPilotConditions {
    LeadChamberPilotConditions {
        source,
        // CH1a's defaults: 8 kg nitre per 100 kg S without towers; 4 with a
        // Glover tower and a 10 m packed absorber.
        nitre_per_100_sulfur: if towers { 4.0 } else { 8.0 },
        glover: towers,
        absorber: towers.then_some(AbsorberDesign {
            contactor: ContactorDesign::Packed { height_m: 10.0 },
            stages: 0,
        }),
        ..LeadChamberPilotConditions::default()
    }
}

fn main() {
    let seed: u64 = std::env::args()
        .nth(1)
        .map(|s| s.parse().unwrap())
        .unwrap_or(0x4348454d);
    let config = PlanetConfig::bundled().unwrap();
    let catalog = chemifacta_logistics::Catalog::bundled().unwrap();
    let planet = markets(&config, seed);
    println!("seed {seed:#x}");
    println!(
        "| region | source | towers | merchant nitre silver/kg | acid t/day | H2SO4 % | construction | silver/t H2SO4 | of which nitre | nitre from | nitre at the deposit price: silver/t |"
    );
    let costs = chemifacta_industry::Costs::bundled().unwrap();
    let mut own_acid = Vec::new();
    for (number, name) in REGIONS {
        let freight = InterRegionNetwork::export_freight(&config, &catalog, number).unwrap();
        let mut prices = MerchantPrices::with_import_freight(freight.freight_per_kg).unwrap();
        let city_prices = planet.merchant_prices(number).unwrap();
        prices.sulfuric_acid_per_kg = city_prices.sulfuric_acid_per_kg;
        prices.sulfuric_acid_freight_per_kg = city_prices.sulfuric_acid_freight_per_kg;
        prices.market = city_prices.market;
        let mut region = surveyed(&config, seed, number);
        let runtime = RegionalIndustry::new(&mut region).unwrap();
        let city = city_node(&region);
        for source in [SulfurSource::Sulfur, SulfurSource::Pyrite] {
            for towers in [false, true] {
                let quote = runtime.quote_build_design(
                    &region,
                    city,
                    FactoryDesign::LeadChamber(conditions(source, towers)),
                    FactorySize::Pilot,
                    1.0,
                    None,
                    Some(prices.clone()),
                );
                let quote = match quote {
                    Ok(q) => q,
                    Err(e) => {
                        println!(
                            "| {name} ({number}) | {source:?} | {towers} | {:.2} | - | - | - | refused: {e} | | | |",
                            prices.nitre_per_kg
                        );
                        continue;
                    }
                };
                let t = quote.product_kg_per_day / 1000.0;
                let per_t = daily(&quote) / t;
                let (nitre_day, nitre_kg, merchant) = nitre(&quote);
                // The same works with its nitre at the deposit price and no
                // freight (a works beside a nitratine deposit).
                let beside = per_t - (nitre_day - nitre_kg * costs.nitre_per_kg) / t;
                let strength = quote
                    .outputs
                    .get("product-acid")
                    .map(|s| {
                        let h2so4 = chemifacta_environment::Chemical::new(
                            "H2SO4",
                            chemifacta_environment::Phase::Liquid,
                        )
                        .unwrap();
                        s.mass(&h2so4).0 as f64 / s.total().unwrap().0 as f64
                    })
                    .unwrap_or(0.0);
                println!(
                    "| {name} ({number}) | {source:?} | {towers} | {:.2} | {t:.3} | {:.1} | {} | {per_t:.0} | {:.0} | {} | {beside:.0} |",
                    prices.nitre_per_kg,
                    strength * 100.0,
                    quote.construction_silver,
                    nitre_day / t,
                    if merchant { "merchant" } else { "deposit" },
                );
                // Breakdown per tonne: crew, upkeep, construction / 10 years,
                // each feed's purchase and freight, the rest (waste, heat).
                let crew = quote.crew_count as f64 * 100.0 / t;
                let upkeep = quote.upkeep_silver_per_day as f64 / t;
                let capital = quote.construction_silver as f64 / 3650.0 / t;
                let mut parts = format!(
                    "  breakdown silver/t: crew {crew:.0}, upkeep {upkeep:.0}, construction/10y {capital:.0}"
                );
                let mut accounted = quote.crew_count as f64 * 100.0;
                for f in &quote.feeds {
                    let kg = f.daily_stock.total().unwrap().0 as f64 / 1e9;
                    let price = f.silver_per_kg.unwrap_or(match f.material {
                        Material::Sulfur => costs.sulfur_per_kg,
                        Material::Pyrite => costs.pyrite_per_kg,
                        Material::Nitre => costs.nitre_per_kg,
                        Material::SulfuricAcid => prices.sulfuric_acid_per_kg,
                        _ => 0.001,
                    });
                    let freight = f.route.cost_microcredits as f64 / 1e6;
                    accounted += kg * price + freight;
                    parts += &format!(
                        ", {:?} {:.1} kg/t {:.0}+freight {:.0}",
                        f.material,
                        kg / t,
                        kg * price / t,
                        freight / t
                    );
                }
                parts += &format!(
                    ", waste+heat {:.0}",
                    (quote.operating_silver_per_day as f64 - accounted) / t
                );
                println!("{parts}");
                if towers {
                    own_acid.push((number, name, source, per_t / 1000.0, strength));
                }
            }
        }
        // The sulfate works at the same city: the merchant's acid, and the
        // works' own (the cheapest towers works of this region above).
        let sulfate = runtime.quote_build_design(
            &region,
            city,
            FactoryDesign::Soda {
                route: SodaRoute::Leblanc,
                settings: Box::default(),
            },
            FactorySize::Pilot,
            1.0,
            None,
            Some(prices.clone()),
        );
        match sulfate {
            Ok(q) => {
                let t = q.product_kg_per_day / 1000.0;
                let feed = q
                    .feeds
                    .iter()
                    .find(|f| f.material == Material::SulfuricAcid)
                    .unwrap();
                let acid = feed.daily_stock.total().unwrap().0 as f64 / 1e9 / t;
                // The market's mean price over the works' day of acid.
                let paid = feed.silver_per_kg.unwrap_or(prices.sulfuric_acid_per_kg);
                assert_eq!(q.acid_supply, Some(AcidSupply::Merchant));
                let merchant = daily(&q) / t;
                for &(n, _, source, own_per_kg, strength) in
                    own_acid.iter().filter(|o| o.0 == number)
                {
                    // Own acid replaces the merchant's (same node: no
                    // freight); its water is boiled off at the works.
                    let vent = acid * (1.0 - strength) / strength * 2.4426e-3 * 10.0;
                    let own = merchant - acid * paid + acid * own_per_kg + vent;
                    println!(
                        "SULFATE {name} ({n}): {acid:.1} kg H2SO4/t at {paid:.2} silver/kg; merchant acid {merchant:.0} silver/t Na2CO3; own acid ({source:?}, towers, {:.0} silver/t H2SO4) {own:.0} silver/t (change {:+.0})",
                        own_per_kg * 1000.0,
                        own - merchant
                    );
                }
            }
            Err(e) => println!("SULFATE {name} ({number}): refused: {e}"),
        }
    }
}
