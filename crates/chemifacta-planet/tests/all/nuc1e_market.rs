//! NUC1e: the uraninite mined in the hills, the uranium works and the radium room, the yellow and the
//! radium chloride sold on their city markets, the residue put on the land, every audit balanced, and
//! the location comparison of the ore works. Comparing and quoting change nothing.
use chemifacta_core::nuclear::dose::{Shield, ShieldMaterial};
use chemifacta_economy::{
    Economy, LedgerCategory, Ware,
    regional::{
        mine::MineOutput,
        works::{self, NucSafeguard, NucStation, WorksKind},
    },
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_world::{DepositId, Mineral, Position};

const HILLS: RegionNumber = 3;

fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 900_000_000, "NUC1e test capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 0x4348_454d, economy).unwrap();
    world.send_expedition(HILLS).unwrap();
    while world.knowledge().region(HILLS).unwrap().report.is_none() {
        world.advance_day().unwrap();
    }
    world.establish(HILLS, BaseKind::FactorySite).unwrap();
    let fresh = world.config().generate_region(world.seed(), HILLS).unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(HILLS, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
    world
}

fn deposit(world: &World, mineral: Mineral) -> DepositId {
    world
        .region(HILLS)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == mineral)
        .unwrap()
        .id
}

fn city(world: &World) -> Position {
    world.region(HILLS).unwrap().region().truth().cities()[0].position
}

fn audits(world: &World) {
    assert!(world.conservation_audit().unwrap().balanced);
    for s in world.regions().values() {
        let audit = s.industry().works_audit().unwrap();
        assert!(audit.balanced, "works account {}", audit.max_relative_error);
    }
}

fn held(world: &World, item: &str) -> f64 {
    world
        .region(HILLS)
        .unwrap()
        .industry()
        .works_item_kg(item)
        .unwrap()
}

#[test]
fn uranium_yellow_and_radium_chloride_sell_and_the_residue_is_put_on_the_land() {
    let mut world = planet();
    let id = world
        .build_mine(HILLS, deposit(&world, Mineral::Uraninite), 12_000_000)
        .unwrap();
    world
        .with_region(HILLS, |_, industry, _| {
            industry.set_mine_output(id, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    for _ in 0..2 {
        world.advance_day().unwrap();
    }
    world
        .with_region(HILLS, |_, industry, _| {
            if industry.mine_yard(id).is_some() || industry.mine_seam_yard(id).is_some() {
                industry.move_mine_yard_to_depot(id)?;
            }
            Ok(())
        })
        .unwrap();
    let at = city(&world);
    world
        .build_works(HILLS, WorksKind::UraniumWorks, at, 2_000_000, None, None)
        .unwrap();
    world
        .build_works(HILLS, WorksKind::RadiumRoom, at, 200_000, None, None)
        .unwrap();
    assert!(world.economy().ware_market_started(Ware::UraniumYellow));
    assert!(world.economy().ware_market_started(Ware::RadiumChloride));
    let before = world.save_json().unwrap();
    let quote = world.quote_ware(HILLS, Ware::UraniumYellow);
    assert_eq!(
        before,
        world.save_json().unwrap(),
        "a quote changes nothing"
    );
    drop(quote);
    for _ in 0..6 {
        world.advance_day().unwrap();
        audits(&world);
    }
    assert!(held(&world, works::URANIUM_YELLOW) > 0.0, "yellow made");
    let sale = world.sell_ware(HILLS, Ware::UraniumYellow).unwrap();
    assert!(sale.quote.amount > 0);
    assert_eq!(held(&world, works::URANIUM_YELLOW), 0.0);
    assert!(
        held(&world, works::RADIUM_CHLORIDE) > 0.0,
        "radium chloride made"
    );
    let ra = world.sell_ware(HILLS, Ware::RadiumChloride).unwrap();
    // Sold by its radium, a few grams at most.
    assert!(ra.quote.mass_kg.value > 0.0 && ra.quote.mass_kg.value < 0.01);
    audits(&world);
    // The residue and the liquor go onto the land of the hills.
    assert!(
        held(&world, works::RADIOACTIVE_LIQUOR) + held(&world, works::RADIOACTIVE_RESIDUE) > 0.0
    );
    let paid = world
        .dispose_radioactive_stores(HILLS, at.x_m, at.z_m)
        .unwrap();
    assert!(paid > 0);
    audits(&world);
    let sites = world.radioactive_sites(HILLS).unwrap();
    assert_eq!(sites.len(), 1);
    assert!(sites[0].dose_msv_per_h > 0.0);
    for _ in 0..30 {
        world.advance_day().unwrap();
        audits(&world);
    }
    let later = world.radioactive_sites(HILLS).unwrap();
    assert!(later[0].kg > 0.0);
}

#[test]
fn the_ore_works_comparison_breaks_down_the_cost_and_changes_nothing() {
    let world = planet();
    let before = world.save_json().unwrap();
    let c = world.compare_nuc_sites(HILLS).unwrap();
    assert_eq!(before, world.save_json().unwrap());
    assert!(c.sites.iter().any(|s| s.works == NucWorks::Uranium));
    assert!(c.sites.iter().any(|s| s.works == NucWorks::Radium));
    let best = |s: &NucSite| {
        [&s.at_deposit, &s.at_city]
            .iter()
            .filter_map(|e| e.as_ref().map(|e| e.total_cost_per_t))
            .fold(f64::INFINITY, f64::min)
    };
    assert!(c.sites.windows(2).all(|w| best(&w[0]) <= best(&w[1])));
    for s in &c.sites {
        for e in [&s.at_deposit, &s.at_city].into_iter().flatten() {
            let sum: f64 = e.costs.values().sum();
            assert!((sum - e.total_cost_per_t).abs() <= 1e-9 * sum.max(1.0));
            assert!(e.feed_kg_per_t > 0.0 && e.dose_msv_per_year > 0.0);
            println!(
                "{:?} deposit {} at_deposit={} {:?}",
                s.works,
                s.deposit,
                s.at_deposit.is_some(),
                e.costs
            );
        }
    }
    // A poorer ore needs more ore for a tonne: the ore of a tonne is the grade's.
    let u = c
        .sites
        .iter()
        .find(|s| s.works == NucWorks::Uranium)
        .unwrap();
    let est = u.at_deposit.as_ref().or(u.at_city.as_ref()).unwrap();
    assert!(est.feed_kg_per_t > 1000.0, "{}", est.feed_kg_per_t);
}

/// NUC1f: the safety commands through the planet, then thirty days with every
/// audit balanced.
#[test]
fn a_shielded_uranium_works_runs_thirty_days_with_every_audit_balanced() {
    let mut world = planet();
    let id = world
        .build_mine(HILLS, deposit(&world, Mineral::Uraninite), 12_000_000)
        .unwrap();
    world
        .with_region(HILLS, |_, industry, _| {
            industry.set_mine_output(id, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    for _ in 0..4 {
        world.advance_day().unwrap();
    }
    world
        .with_region(HILLS, |_, industry, _| {
            if industry.mine_yard(id).is_some() || industry.mine_seam_yard(id).is_some() {
                industry.move_mine_yard_to_depot(id)?;
            }
            Ok(())
        })
        .unwrap();
    let at = city(&world);
    let u = world
        .build_works(HILLS, WorksKind::UraniumWorks, at, 1_000_000, None, None)
        .unwrap();
    let concrete = Shield {
        material: ShieldMaterial::Concrete,
        thickness_cm: 50.0,
    };
    assert!(
        world
            .set_nuc_shield(HILLS, u, NucStation::Feed, Some(concrete))
            .unwrap()
            > 0
    );
    world
        .set_nuc_distance(HILLS, u, NucStation::Product, 2.0)
        .unwrap();
    world.set_nuc_roster(HILLS, u, 1.5).unwrap();
    world
        .add_nuc_safeguard(HILLS, u, NucSafeguard::DripTray)
        .unwrap();
    assert!(world.clean_nuc_floor(HILLS, u).is_err());
    for _ in 0..30 {
        world.advance_day().unwrap();
        audits(&world);
    }
    let industry = world.region(HILLS).unwrap().industry();
    assert!(held(&world, works::URANIUM_YELLOW) > 0.0);
    assert!(
        industry
            .nuc_worker_doses(u)
            .unwrap()
            .iter()
            .all(|d| *d <= 20.0)
    );
    let saved = world.save_json().unwrap();
    assert_eq!(
        saved,
        World::load_json(&saved).unwrap().save_json().unwrap()
    );
}
