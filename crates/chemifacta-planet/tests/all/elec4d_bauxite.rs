//! ELEC4-4 through the planet: bauxite mined in region 3 is dug as lots, an
//! alumina works makes alumina from it, its red mud is recorded on the land,
//! the alumina can be sent to a potline elsewhere, and every audit balances.
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{
        shippable_works_item,
        works::{self, AdvMake, FermState, ReleaseTo, WorksKind},
    },
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_world::{Mineral, Substance};

const HILLS: RegionNumber = 3;

fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 900_000_000, "ELEC4d test capital")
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

fn audits(world: &World) {
    assert!(world.conservation_audit().unwrap().balanced);
    for s in world.regions().values() {
        let audit = s.industry().works_audit().unwrap();
        assert!(audit.balanced, "works account {}", audit.max_relative_error);
    }
}

fn run() -> World {
    let mut world = planet();
    let truth = world.region(HILLS).unwrap().region().truth();
    let deposit = truth
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::Bauxite)
        .unwrap();
    // The bauxite: mostly gibbsite, with boehmite, iron oxide, clay and anatase.
    let grams: Vec<(Substance, u64)> = deposit
        .stock
        .components()
        .iter()
        .map(|(s, g)| (*s, g.0))
        .collect();
    let total: u64 = grams.iter().map(|g| g.1).sum();
    let share =
        |s: Substance| grams.iter().find(|g| g.0 == s).map_or(0.0, |g| g.1 as f64) / total as f64;
    assert!(share(Substance::Gibbsite) > 0.5);
    assert!(share(Substance::Boehmite) > 0.05);
    assert!(share(Substance::Kaolinite) > 0.02);
    assert!(share(Substance::Fe2O3) > 0.1);
    assert!(share(Substance::Anatase) > 0.01);
    let at = truth.cities()[0].position;
    let id = deposit.id;
    let mine = world.build_mine(HILLS, id, 12_000_000).unwrap();
    for _ in 0..2 {
        world.advance_day().unwrap();
    }
    world
        .with_region(HILLS, |_, industry, _| {
            industry.move_mine_yard_to_depot(mine)?;
            Ok(())
        })
        .unwrap();
    let coal = world
        .region(HILLS)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::Coal)
        .unwrap()
        .id;
    let coal_mine = world.build_mine(HILLS, coal, 12_000_000).unwrap();
    world
        .with_region(HILLS, |_, industry, _| {
            industry.set_mine_output(
                coal_mine,
                chemifacta_economy::regional::mine::MineOutput::Lots,
            )?;
            Ok(())
        })
        .unwrap();
    for _ in 0..2 {
        world.advance_day().unwrap();
    }
    world
        .with_region(HILLS, |_, industry, _| {
            industry.move_mine_yard_to_depot(coal_mine)?;
            Ok(())
        })
        .unwrap();
    world
        .with_region(HILLS, |region, industry, economy| {
            industry.build_ferm_works_in(
                region,
                WorksKind::AluminaWorks,
                at,
                1_000_000,
                FermState::adv(AdvMake::Alumina),
                economy,
                chemifacta_economy::LedgerRegion::HOME,
            )?;
            Ok(())
        })
        .unwrap();
    for _ in 0..4 {
        world.advance_day().unwrap();
        audits(&world);
    }
    world
}

#[test]
fn mined_bauxite_becomes_alumina_and_red_mud_and_the_planet_balances() {
    let world = run();
    let industry = world.region(HILLS).unwrap().industry();
    let works = industry
        .works()
        .values()
        .find(|w| w.kind == WorksKind::AluminaWorks)
        .unwrap();
    let kg = industry.works_item_kg(works::ALUMINA).unwrap();
    assert!(kg > 300.0, "{kg} kg, {:?}", works.reason);
    assert!(
        industry
            .works_released()
            .values()
            .any(|r| r.port == "red-mud" && r.release == ReleaseTo::Land)
    );
    assert!(shippable_works_item(works::ALUMINA));
    // The same days again give the same planet, and it reloads byte for byte.
    let save = world.save_json().unwrap();
    assert_eq!(run().save_json().unwrap(), save);
    assert_eq!(World::load_json(&save).unwrap().save_json().unwrap(), save);
}
