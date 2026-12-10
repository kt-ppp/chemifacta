//! ECON4d old-save check. Built in the base revision (34c6872d) it writes a save at day N
//! and the save D days later; built in this revision it loads the day-N save, plays the same
//! D days and writes its own save, which must be the same bytes.
//!   econ4d_oldsave make  <variant> <N> <D> <dir>
//!   econ4d_oldsave check <variant> <D> <dir>
//! Variants: a (soda ash sold daily), b (a + a pulp mill, a carbon disulfide works and a
//! viscose works), c (a + the caustic soda and bleaching powder markets).
use chemifacta_core::cellulose::{Cs2Route, PulpMethod, works::ViscoseProduct};
use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_economy::{
    Economy, LedgerCategory, Ware,
    regional::works::{Cs2WorksInput, PulpMillState, ViscoseState},
};
use chemifacta_lab::{ChemicalAmount, Phase, Vessel, VesselSpec};
use chemifacta_planet::*;

fn soda(kg: f64) -> Vessel {
    let elements = ElementTable::builtin().unwrap();
    let mut vessel = Vessel::empty(VesselSpec::beaker(1.0));
    vessel.inventory = vec![ChemicalAmount {
        formula: "Na2CO3".into(),
        phase: Phase::Solid,
        mol: kg
            / Formula::parse("Na2CO3", &elements)
                .unwrap()
                .molar_mass(&elements)
                .unwrap()
                .0,
    }];
    vessel
}

fn start(variant: &str) -> World {
    let mut eco = Economy::new(12).unwrap();
    eco.credit(
        LedgerCategory::Sale,
        2_000_000_000,
        "ECON4d old-save capital",
    )
    .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 8141, eco).unwrap();
    let city = world.region(HOME_REGION).unwrap().region().truth().cities()[0].position;
    if variant == "b" {
        // A pulp mill, a carbon disulfide works and a viscose works: the cellulose
        // works read the merchants' price table every day.
        world
            .build_pulp_mill(
                HOME_REGION,
                city,
                500_000,
                PulpMillState {
                    method: PulpMethod::Sulfite,
                    dissolving: false,
                },
            )
            .unwrap();
        world
            .build_cs2_works(
                HOME_REGION,
                city,
                250_000,
                Cs2WorksInput {
                    route: Cs2Route::Retort,
                    water_seal_tank: true,
                    ventilation_isolation: true,
                    lightning_conductor: true,
                },
            )
            .unwrap();
        world
            .build_viscose_works(
                HOME_REGION,
                city,
                200_000,
                ViscoseState {
                    product: ViscoseProduct::Rayon,
                },
            )
            .unwrap();
    }
    if variant == "c" {
        // The caustic soda and bleaching powder markets, without any works.
        world
            .economy_mut()
            .ensure_ware_market(Ware::Caustic)
            .unwrap();
        world
            .economy_mut()
            .ensure_ware_market(Ware::BleachingPowder)
            .unwrap();
    }
    world
}

/// One day: the player sells the city's daily demand of soda ash, then the day.
fn day(world: &mut World) {
    let kg = world
        .economy()
        .market_view()
        .iter()
        .find(|v| v.component == "Na2CO3")
        .map(|v| v.demand_kg_per_day)
        .unwrap_or(0.0);
    if kg > 0.0 {
        world
            .economy_mut()
            .sell_to_market_with_transport_days("Na2CO3", &soda(kg), 0)
            .unwrap();
    }
    world.advance_day().unwrap();
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a[0].as_str() {
        "make" => {
            let (variant, n, d, dir) = (
                &a[1],
                a[2].parse::<u32>().unwrap(),
                a[3].parse::<u32>().unwrap(),
                &a[4],
            );
            let mut world = start(variant);
            for _ in 0..n {
                day(&mut world);
            }
            std::fs::write(
                format!("{dir}/{variant}-start.json"),
                world.save_json().unwrap(),
            )
            .unwrap();
            for _ in 0..d {
                day(&mut world);
            }
            std::fs::write(
                format!("{dir}/{variant}-end.json"),
                world.save_json().unwrap(),
            )
            .unwrap();
            println!("{variant}: wrote day {n} and day {}", n + d);
        }
        "check" => {
            let (variant, d, dir) = (&a[1], a[2].parse::<u32>().unwrap(), &a[3]);
            let bytes = std::fs::read(format!("{dir}/{variant}-start.json")).unwrap();
            let mut world = World::load_json(&bytes).unwrap();
            let same_load = world.save_json().unwrap() == bytes;
            for _ in 0..d {
                day(&mut world);
            }
            let end = world.save_json().unwrap();
            let base = std::fs::read(format!("{dir}/{variant}-end.json")).unwrap();
            let text = String::from_utf8_lossy(&end);
            println!(
                "{variant}: load-save equal {same_load}; after {d} days equal {} ({} bytes); new methods in the save: {}; started: {}",
                end == base,
                end.len(),
                text.contains("new_methods") || text.contains("adopt_new_methods"),
                world.economy().new_methods_started()
            );
            if end != base {
                std::fs::write(format!("{dir}/{variant}-now.json"), &end).unwrap();
                std::process::exit(1);
            }
        }
        _ => panic!("make|check"),
    }
}
