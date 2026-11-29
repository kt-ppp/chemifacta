//! PET1b: petroleum systems on the planet, from the first look to oil in the
//! tank, with the mass accounts and saves.
use chemifacta_core::element::ElementTable;
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{PetroleumReason, PetroleumRefusal, RegionalError},
};
use chemifacta_planet::*;
use chemifacta_world::*;

/// A planet whose founding region has both a bed and a conventional field.
fn home_seed() -> u64 {
    let config = PlanetConfig::bundled().unwrap();
    let slots: Vec<_> = config.slots.iter().map(|s| (s.number, s.kind)).collect();
    (0x4348_454d..)
        .find(|&seed| {
            let home = &petroleum_plan(seed, &slots).unwrap()[&HOME_REGION];
            home.bed.is_some() && home.conventional.is_some_and(|c| c.seep)
        })
        .unwrap()
}

fn planet(seed: u64) -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 200_000_000, "PET1b test capital")
        .unwrap();
    World::new(PlanetConfig::bundled().unwrap(), seed, economy).unwrap()
}

fn known(world: &World) -> PetroleumKnown {
    world
        .region(HOME_REGION)
        .unwrap()
        .region()
        .petroleum_known()
}

fn days(world: &mut World, n: u64) {
    for _ in 0..n {
        world.advance_day().unwrap();
    }
}

/// A point on the oil ring of the home field where a borehole may be set.
fn oil_point(world: &World) -> Position {
    let system = world.petroleum_system(HOME_REGION).unwrap();
    let field = system
        .structures
        .iter()
        .find(|s| s.charge == Charge::Oil)
        .unwrap();
    let ring = (field.gas_cap_radius_m + field.hydrocarbon_radius_m) / 2;
    [(1_i64, 0_i64), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| Position {
            x_m: (i64::from(field.position.x_m) + dx * i64::from(ring)).max(0) as u32,
            z_m: (i64::from(field.position.z_m) + dz * i64::from(ring)).max(0) as u32,
        })
        .find(|&p| world.quote_drill(HOME_REGION, p, 600_000).is_ok())
        .unwrap()
}

fn refused<T: std::fmt::Debug>(result: chemifacta_planet::Result<T>) -> PetroleumRefusal {
    match result {
        Err(PlanetError::Regional(RegionalError::Petroleum(r))) => r,
        other => panic!("not a petroleum refusal: {other:?}"),
    }
}

/// Drill the oil ring until the rig is gone. Returns the borehole's id.
fn drill(world: &mut World, position: Position) -> u32 {
    world
        .start_drill(HOME_REGION, position, 600_000, 2)
        .unwrap();
    let hole = known(world).holes.last().unwrap().id;
    for _ in 0..250 {
        if world
            .region(HOME_REGION)
            .unwrap()
            .industry()
            .petroleum_works()
            .rigs()
            .is_empty()
        {
            return hole;
        }
        world.advance_day().unwrap();
    }
    panic!("the rig never finished");
}

/// Observe, map, dig and pump; returns the world.
fn campaign(seed: u64) -> World {
    let mut world = planet(seed);
    let system = world.petroleum_system(HOME_REGION).unwrap();
    world
        .observe_petroleum(HOME_REGION, system.beds[0].position, 2)
        .unwrap();
    world
        .observe_petroleum(HOME_REGION, system.seeps[0].position, 2)
        .unwrap();
    world
        .map_petroleum(HOME_REGION, system.seeps[0].position, 2)
        .unwrap();
    days(&mut world, 2);
    world
        .build_pit(HOME_REGION, system.beds[0].id, 4_000_000)
        .unwrap();
    let position = oil_point(&world);
    let hole = drill(&mut world, position);
    days(&mut world, 2);
    world.build_well(HOME_REGION, hole).unwrap();
    days(&mut world, 40);
    world
}

#[test]
fn from_the_first_look_to_oil_in_the_tank() {
    let seed = home_seed();
    let mut world = planet(seed);
    assert!(world.petroleum_signs(HOME_REGION).unwrap());
    assert!(
        !String::from_utf8_lossy(&world.save_json().unwrap()).contains("petroleum"),
        "nothing is saved before the first look"
    );
    let system = world.petroleum_system(HOME_REGION).unwrap();
    let bed = system.beds[0].clone();
    let funds = world.economy().funds();
    world
        .observe_petroleum(HOME_REGION, bed.position, 2)
        .unwrap();
    assert!(world.economy().funds() < funds, "an observation is paid");
    // Not found until the results are in.
    assert!(known(&world).beds.is_empty());
    assert_eq!(known(&world).notes[0].findings, None);
    assert_eq!(
        refused(world.quote_pit(HOME_REGION, bed.id, 1_000_000)),
        PetroleumRefusal::NotDiscovered
    );
    let funds = world.economy().funds();
    world
        .map_petroleum(HOME_REGION, system.seeps[0].position, 2)
        .unwrap();
    assert_eq!(funds - world.economy().funds(), 3000);
    days(&mut world, 2);
    assert!(known(&world).notes[0].findings.is_some());
    assert_eq!(known(&world).beds.len(), 1);
    assert!(
        known(&world).maps[0].result.is_none(),
        "the map takes longer"
    );
    days(&mut world, 20);
    assert!(known(&world).maps[0].result.is_some());

    // The pit.
    let quote = world.quote_pit(HOME_REGION, bed.id, 4_000_000).unwrap();
    assert_eq!(quote.crew_count, 1);
    assert_eq!(
        refused(world.quote_pit(HOME_REGION, bed.id, 0)),
        PetroleumRefusal::InvalidRate
    );
    let pit = world.build_pit(HOME_REGION, bed.id, 4_000_000).unwrap();
    assert_eq!(
        refused(world.quote_pit(HOME_REGION, bed.id, 1_000_000)),
        PetroleumRefusal::AlreadyWorking
    );

    // Drilling.
    assert_eq!(
        refused(world.quote_drill(HOME_REGION, oil_point(&world), 600_001)),
        PetroleumRefusal::InvalidDepth
    );
    let position = oil_point(&world);
    let quote = world.quote_drill(HOME_REGION, position, 600_000).unwrap();
    assert_eq!((quote.days, quote.metres_silver), (200, 24_000));
    world
        .start_drill(HOME_REGION, position, 600_000, 2)
        .unwrap();
    let hole = known(&world).holes[0].id;
    assert_eq!(
        refused(world.quote_well(HOME_REGION, hole)),
        PetroleumRefusal::ResultsPending
    );
    let mut waited = 0;
    while !world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .petroleum_works()
        .rigs()
        .is_empty()
    {
        world.advance_day().unwrap();
        waited += 1;
        assert!(waited <= 200);
    }
    assert!(matches!(
        known(&world).holes[0].state,
        KnownHoleState::Analysing { .. }
    ));
    assert_eq!(
        refused(world.quote_well(HOME_REGION, hole)),
        PetroleumRefusal::ResultsPending
    );
    days(&mut world, 2);
    let KnownHoleState::Reported {
        result: HoleResult::Oil,
        flow_test: Some(test),
        ..
    } = known(&world).holes[0].state
    else {
        panic!("{:?}", known(&world).holes[0].state);
    };
    assert!(test.value > 0);

    // Pumping: oil in the tank, brine in the environment, every gram held.
    let well = world.build_well(HOME_REGION, hole).unwrap();
    assert_eq!(
        refused(world.quote_well(HOME_REGION, hole)),
        PetroleumRefusal::AlreadyWorking
    );
    days(&mut world, 30);
    let state = world.region(HOME_REGION).unwrap();
    let works = state.industry().petroleum_works();
    let record = state.region().petroleum().unwrap();
    let produced: u64 = record.produced_oil_g.values().sum();
    assert_eq!(works.wells()[&well].produced_oil_g, produced);
    assert_eq!(works.tanks()[&well].grams, produced);
    assert!(produced > 30 * 500_000);
    let water: u64 = record.produced_water_g.values().sum();
    assert!(water > 0);
    let brine_mass: u128 = works
        .brine_released()
        .items_slice()
        .iter()
        .map(|(_, m)| m.0)
        .sum();
    assert_eq!(brine_mass, u128::from(water) * 1_050_000);
    assert!(state.industry().petroleum_balanced(state.region()));
    assert!(works.piles()[&pit].grams > 0);
    assert!(world.conservation_audit().unwrap().balanced);

    // Lots leave the account gram for gram.
    let table = ElementTable::builtin().unwrap();
    let (oil, rock) = world
        .with_region(HOME_REGION, |region, industry, _| {
            let oil = industry.issue_crude(region, well, 1_000_000)?;
            let rock = industry.issue_bed_rock(region, pit, 2_000_000)?;
            Ok((oil, rock))
        })
        .unwrap();
    assert!((oil.mass_kg(&table).unwrap() - 1000.0).abs() < 1e-6);
    assert!((rock.mass_kg(&table).unwrap() - 2000.0).abs() < 1e-6);
    assert!(
        world
            .with_region(HOME_REGION, |region, industry, _| {
                Ok(industry.issue_crude(region, well, u64::MAX)?)
            })
            .is_err()
    );
    assert!(world.conservation_audit().unwrap().balanced);

    // Pause, resume (the crew is reassembled), remove: the tank stays and the
    // hole keeps its age.
    let rate_before = world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .petroleum_works()
        .wells()[&well]
        .last_oil_g;
    world.pause_well(HOME_REGION, well).unwrap();
    let ready = world.resume_well(HOME_REGION, well).unwrap();
    assert!(ready > world.today());
    world.remove_well(HOME_REGION, well).unwrap();
    assert!(
        world
            .region(HOME_REGION)
            .unwrap()
            .industry()
            .petroleum_works()
            .tanks()
            .contains_key(&well)
    );
    let again = world.build_well(HOME_REGION, hole).unwrap();
    assert!(again > well, "ids are not reused");
    days(&mut world, 1);
    let state = world.region(HOME_REGION).unwrap();
    assert!(state.industry().petroleum_works().wells()[&again].last_oil_g <= rate_before);

    // The pit's rate changes after the crew is re-formed.
    let from = world.set_pit_rate(HOME_REGION, pit, 12_000_000).unwrap();
    while world.today() < from {
        world.advance_day().unwrap();
    }
    days(&mut world, 1);
    let state = world.region(HOME_REGION).unwrap();
    let after = &state.industry().petroleum_works().pits()[&pit];
    assert_eq!(
        (after.rock_grams_per_day, after.crew_count),
        (12_000_000, 3)
    );
    world.remove_pit(HOME_REGION, pit).unwrap();

    // A hole given up stays in the record.
    let rig = world
        .start_drill(HOME_REGION, position, 300_000, 2)
        .unwrap();
    days(&mut world, 3);
    world.cancel_drill(HOME_REGION, rig).unwrap();
    assert_eq!(
        known(&world).holes.last().unwrap().state,
        KnownHoleState::Abandoned
    );
    let abandoned = known(&world).holes.last().unwrap().id;
    assert_eq!(
        refused(world.quote_well(HOME_REGION, abandoned)),
        PetroleumRefusal::NoOil
    );

    // Saves keep all of it, byte for byte, and go on identically.
    assert!(world.conservation_audit().unwrap().balanced);
    let bytes = world.save_json().unwrap();
    let mut loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    days(&mut world, 5);
    days(&mut loaded, 5);
    assert_eq!(loaded.save_json().unwrap(), world.save_json().unwrap());
}

#[test]
fn the_same_commands_give_the_same_oil() {
    let seed = home_seed();
    let a = campaign(seed);
    let mut b = campaign(seed);
    assert_eq!(a.save_json().unwrap(), b.save_json().unwrap());
    // The displayed region never changes a result.
    let mut shown = a.clone();
    shown.set_displayed(Some(HOME_REGION)).unwrap();
    b.set_displayed(None).unwrap();
    days(&mut shown, 3);
    days(&mut b, 3);
    shown.set_displayed(None).unwrap();
    assert_eq!(shown.save_json().unwrap(), b.save_json().unwrap());
}

#[test]
fn rigs_wells_and_pits_stop_without_silver() {
    let seed = home_seed();
    let mut world = campaign(seed);
    let spare = world.economy().funds();
    world
        .economy_mut()
        .expense(LedgerCategory::FuelAndRawMaterial, spare, "炭")
        .unwrap();
    let before = world.region(HOME_REGION).unwrap().clone();
    world.advance_day().unwrap();
    let state = world.region(HOME_REGION).unwrap();
    let works = state.industry().petroleum_works();
    assert!(
        works
            .wells()
            .values()
            .all(|w| w.reason == Some(PetroleumReason::OperatingFunds))
    );
    assert!(
        works
            .pits()
            .values()
            .all(|p| p.reason == Some(PetroleumReason::OperatingFunds))
    );
    // Nothing left the ground.
    assert_eq!(state.region().petroleum(), before.region().petroleum());
    assert!(world.conservation_audit().unwrap().balanced);
}

#[test]
fn every_region_kind_places_what_the_plan_gives_it() {
    let config = PlanetConfig::bundled().unwrap();
    let slots: Vec<_> = config.slots.iter().map(|s| (s.number, s.kind)).collect();
    let mut realized = 0;
    for seed in [1_u64, 2, 3] {
        let plans = petroleum_plan(seed, &slots).unwrap();
        for &(n, kind) in &slots {
            let region = config.generate_region(seed, n).unwrap();
            let before = region.save_json().unwrap();
            let system = region.petroleum_system(seed, n, &plans[&n]).unwrap();
            assert_eq!(
                system,
                region.petroleum_system(seed, n, &plans[&n]).unwrap()
            );
            // Reading the system leaves generation untouched.
            assert_eq!(region.save_json().unwrap(), before);
            assert_eq!(system.beds.len(), usize::from(plans[&n].bed.is_some()));
            let charged = system
                .structures
                .iter()
                .filter(|s| s.charge != Charge::Barren)
                .count();
            assert_eq!(
                charged,
                usize::from(plans[&n].conventional.is_some()),
                "{kind:?}"
            );
            if plans[&n].conventional.is_some_and(|c| c.guaranteed) {
                assert!(system.structures.iter().any(|s| s.charge == Charge::Oil));
                assert!(
                    system
                        .structures
                        .iter()
                        .all(|s| s.crest_depth_mm <= 480_000)
                );
                assert_eq!(system.seeps.len(), 1);
            }
            for p in system
                .beds
                .iter()
                .map(|b| b.position)
                .chain(system.seeps.iter().map(|s| s.position))
                .chain(system.structures.iter().map(|s| s.position))
            {
                assert!(region.petroleum_land(p), "{kind:?} {p:?}");
            }
            realized += system.beds.len() + system.structures.len();
        }
    }
    assert!(realized > 6);
}
