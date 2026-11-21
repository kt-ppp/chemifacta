//! MET1b-2 stage 3: composition-preserving mine lots (the deposit debited
//! once) and the pyrites cinder kept apart from the lead-chamber residue.
use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        carbonization,
        retort::{RetortSettings, carbonize},
        thermo::Species,
    },
};
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{
        CINDER_CARGO, FactoryDesign, FactorySize, LeadChamberPilotConditions, mine::MineOutput,
    },
};
use chemifacta_industry::{Material, public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_lab::sulfuric_acid::SulfurSource;
use chemifacta_logistics::NodeId;
use chemifacta_planet::*;
use chemifacta_world::{DepositId, Mineral};

fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 200_000_000, "MET1b-2 test capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 0x4348_454d, economy).unwrap();
    world.send_expedition(3).unwrap();
    while world.knowledge().region(3).unwrap().report.is_none() {
        world.advance_day().unwrap();
    }
    world.establish(3, BaseKind::FactorySite).unwrap();
    let fresh = world.config().generate_region(world.seed(), 3).unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(3, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
    world
}

fn deposit_in(world: &World, n: RegionNumber, mineral: Mineral) -> DepositId {
    world
        .region(n)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == mineral)
        .unwrap()
        .id
}

fn city(world: &World) -> NodeId {
    let state = world.region(3).unwrap();
    let topology = PublicScenario::build(state.region(), state.region().knowledge()).unwrap();
    let city = state.region().truth().cities()[0].position;
    topology
        .network
        .nodes()
        .values()
        .find(|node| node.position == city)
        .unwrap()
        .id
}

#[test]
fn a_coal_mine_keeps_whole_ore_lots_with_the_measured_coal() {
    // MET1d: region 3's coal is dug seam by seam now (met1d1_works); the
    // single run-of-mine lot is region 1's (one seam).
    const N: RegionNumber = 1;
    let e = ElementTable::builtin().unwrap();
    let mut world = planet();
    let fresh = world.config().generate_region(world.seed(), N).unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(N, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
    let coal = deposit_in(&world, N, Mineral::Coal);
    let remaining = |w: &World| {
        w.region(N)
            .unwrap()
            .region()
            .truth()
            .deposits()
            .iter()
            .find(|d| d.id == coal)
            .unwrap()
            .remaining()
            .unwrap()
            .0
    };
    let before = remaining(&world);
    let mine = world.build_mine(N, coal, 2_000_000).unwrap();
    world
        .with_region(N, |_, industry, _| {
            industry.set_mine_output(mine, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    for _ in 0..3 {
        world.advance_day().unwrap();
    }
    let industry = world.region(N).unwrap().industry();
    let mined = industry.mines()[&mine].mined_grams;
    assert!(mined > 0);
    assert_eq!(
        before - remaining(&world),
        mined,
        "the deposit is debited once"
    );
    let yard = industry.mine_yard(mine).unwrap();
    let yard_g: u128 = yard.stock.entries().values().map(|m| m.0).sum::<u128>() / 1_000_000;
    assert_eq!(yard_g, u128::from(mined));
    assert!((yard.lot.mass_kg(&e).unwrap() - mined as f64 / 1000.0).abs() < 1e-6 * mined as f64);
    // Nothing went to the depot as separated carbon.
    assert!(industry.depot().get(Material::FuelCarbon.cargo()).is_none());
    let analysis = world
        .region(N)
        .unwrap()
        .region()
        .coal_analysis(coal, &e)
        .unwrap()
        .unwrap();
    assert_eq!(yard.lot.coal_analysis.as_ref(), Some(&analysis));
    assert!(world.conservation_audit().unwrap().balanced);
    // Save and load keep the yard.
    let bytes = world.save_json().unwrap();
    let loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    // Issue a bench sample: it carbonizes in the 500 C assay.
    let sample = world
        .with_region(N, |_, industry, _| Ok(industry.issue_mine_lot(mine, 50)?))
        .unwrap();
    assert!((sample.mass_kg(&e).unwrap() - 0.05).abs() < 1e-9);
    let program = RetortSettings {
        heating_rate_k_per_min: carbonization::rate_for(773.15, 50.0),
        final_temperature_k: 773.15,
        hold_minutes: 120.0,
        pressure_pa: 101_325.0,
    };
    assert!(carbonize(&sample, &program, &e).is_ok());
    assert!(world.conservation_audit().unwrap().balanced);
    // MET1c 「置き場から払い出す」: the whole yard goes to the warehouse as a
    // lot (the place changes, not the account); a second move mixes into
    // the same lot; the bench takes grams from it (they leave the account).
    let yard_ug = |w: &World| {
        w.region(N)
            .unwrap()
            .industry()
            .mine_yard(mine)
            .map_or(0, |y| y.stock.entries().values().map(|m| m.0).sum::<u128>())
    };
    let moved = world
        .with_region(N, |_, industry, _| {
            Ok(industry.move_mine_yard_to_depot(mine)?)
        })
        .unwrap();
    assert!(moved > 0 && yard_ug(&world) == 0);
    assert!(world.conservation_audit().unwrap().balanced);
    world.advance_day().unwrap();
    let second = yard_ug(&world);
    assert!(second > 0, "the mine kept digging into its yard");
    world
        .with_region(N, |_, industry, _| {
            Ok(industry.move_mine_yard_to_depot(mine)?)
        })
        .unwrap();
    let held = &world.region(N).unwrap().industry().depot_lots()[&mine];
    let held_ug: u128 = held.stock.entries().values().map(|m| m.0).sum();
    assert_eq!(held_ug, moved + second);
    assert!(
        (held.lot.mass_kg(&e).unwrap() - held_ug as f64 / 1e9).abs() < 1e-6 * held_ug as f64 / 1e9
    );
    assert_eq!(held.lot.coal_analysis.as_ref(), Some(&analysis));
    assert!(world.conservation_audit().unwrap().balanced);
    let bytes = world.save_json().unwrap();
    assert_eq!(
        World::load_json(&bytes).unwrap().save_json().unwrap(),
        bytes
    );
    let bench = world
        .with_region(N, |_, industry, _| {
            Ok(industry.issue_depot_lot(mine, 25_500_000)?)
        })
        .unwrap();
    assert!((bench.mass_kg(&e).unwrap() - 0.0255).abs() < 1e-9);
    assert!(world.conservation_audit().unwrap().balanced);
    assert!(
        world
            .with_region(N, |_, industry, _| Ok(industry
                .issue_depot_lot(mine, held_ug)
                .is_err()))
            .unwrap(),
        "more than the warehouse holds"
    );
    // An unknown mine is refused.
    assert!(
        world
            .with_region(N, |_, industry, _| Ok(industry
                .set_mine_output(mine + 1000, MineOutput::Lots)
                .is_err()))
            .unwrap()
    );
}

#[test]
fn the_pyrites_cinder_is_kept_for_ironmaking() {
    let mut world = planet();
    let works = world
        .build_factory_design(
            3,
            city(&world),
            FactoryDesign::LeadChamber(LeadChamberPilotConditions {
                source: SulfurSource::Pyrite,
                ..LeadChamberPilotConditions::default()
            }),
            FactorySize::Pilot,
            0.1,
            None,
        )
        .unwrap();
    world
        .with_region(3, |_, industry, _| {
            industry.set_keep_cinder(works, true)?;
            Ok(())
        })
        .unwrap();
    for _ in 0..6 {
        world.advance_day().unwrap();
    }
    let cinder = world.region(3).unwrap().industry().cinder_grams().unwrap();
    assert!(cinder > 0, "the works ran and kept its cinder");
    let kept = &world.region(3).unwrap().industry().depot()[CINDER_CARGO];
    assert!(
        kept.entries()
            .keys()
            .all(|c| c.formula() == "Fe2O3" || c.formula() == "FeS2")
    );
    assert!(world.conservation_audit().unwrap().balanced);
    let lot = world
        .with_region(3, |_, industry, _| {
            Ok(industry.issue_cinder_lot(cinder / 2)?)
        })
        .unwrap();
    assert!(lot.phase_mol(Species::Hematite) > 0.0);
    assert!(world.conservation_audit().unwrap().balanced);
    let bytes = world.save_json().unwrap();
    assert_eq!(
        World::load_json(&bytes).unwrap().save_json().unwrap(),
        bytes
    );
}
