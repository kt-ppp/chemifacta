//! POLY1c-2 planet-layer tests: the six works of the resin chain, from the
//! tar distillery's cuts and from warehouse feeds put in the region's
//! warehouse, with the conservation of every element, their refusals, markets
//! and saves (docs/process/POLY1c.md).
use crate::cpu_time::CpuTimer;
use crate::elec2d_works::{audits, item_kg, works_of};
use crate::hp1f_coal_ammonia::{Chains, coal_supplies, deposit, step, wettest};
use chemifacta_core::resin::{Tables, works as plant};
use chemifacta_economy::{
    LedgerCategory, Ware,
    regional::{
        RegionalError,
        works::{self, PhenolicSetting, ResinState, ResinWorksSettings, WorksKind, WorksRefusal},
    },
};
use chemifacta_planet::*;
use chemifacta_planet::{ResinComparison, ResinEstimate, ResinUnestimated};
use chemifacta_world::Mineral;

fn refused(error: &PlanetError, why: WorksRefusal) -> bool {
    matches!(error, PlanetError::Regional(RegionalError::Works(r)) if *r == why)
}

fn tables() -> Tables {
    Tables::builtin().unwrap()
}

fn none() -> ResinState {
    ResinState { phenolic: None }
}

fn setup() -> (World, Chains) {
    let (mut world, chains) = coal_supplies();
    world
        .economy_mut()
        .credit(LedgerCategory::Sale, 800_000_000, "POLY1c-2 test capital")
        .unwrap();
    (world, chains)
}

/// Region 3's coke ovens and a tar distillery: the middle and light oil.
fn with_tar_cuts() -> (World, Chains) {
    let (mut world, chains) = setup();
    let ovens_at = deposit(&world, 3, Mineral::Coal).1;
    world
        .build_works(3, WorksKind::CokeOvens, ovens_at, 10_000_000, None, None)
        .unwrap();
    for _ in 0..8 {
        step(&mut world, &chains);
    }
    let site = wettest(&world, 3).1;
    world
        .build_dyestuff_works(3, WorksKind::TarDistillery, site, 1_000_000)
        .unwrap();
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    (world, chains)
}

#[test]
fn the_tar_cuts_hold_phenol_and_benzene() {
    let (world, _) = with_tar_cuts();
    let t = tables();
    let middle = &world.region(3).unwrap().industry().works_store()[works::TAR_MIDDLE_OIL];
    let light = &world.region(3).unwrap().industry().works_store()[works::TAR_LIGHT_OIL];
    let phenol = plant::lot_chemical_kg(middle, chemifacta_core::resin::PHENOL_RECORD, &t).unwrap();
    let benzene =
        plant::lot_chemical_kg(light, chemifacta_core::resin::BENZENE_RECORD, &t).unwrap();
    println!("middle oil phenol {phenol} kg, light oil benzene {benzene} kg");
    assert!(phenol > 0.0 && benzene > 0.0);
}

#[test]
fn the_tar_acid_and_synthetic_phenol_works_run_on_the_tar_cuts() {
    let (mut world, chains) = with_tar_cuts();
    let site = wettest(&world, 3).1;
    let settings = ResinWorksSettings::bundled().unwrap();
    // Out of range sizes and settings are refused.
    let range = &settings.tar_phenol_works.size;
    for grams in [range.min_grams_per_day - 1, range.max_grams_per_day + 1] {
        let e = world
            .quote_resin_works(3, WorksKind::TarPhenolWorks, site, grams, none())
            .unwrap_err();
        assert!(refused(&e, WorksRefusal::InvalidResinRate), "{e:?}");
    }
    let e = world
        .quote_resin_works(
            3,
            WorksKind::TarPhenolWorks,
            site,
            range.default_grams_per_day,
            ResinState {
                phenolic: Some(PhenolicSetting {
                    method: chemifacta_core::resin::works::PhenolicMethod::NovolakHexa,
                    filled: false,
                }),
            },
        )
        .unwrap_err();
    assert!(refused(&e, WorksRefusal::InvalidResinWorks), "{e:?}");

    let tar_acid = world
        .build_resin_works(
            3,
            WorksKind::TarPhenolWorks,
            site,
            range.default_grams_per_day,
            none(),
        )
        .unwrap();
    // Synthetic phenol is open to everyone: no research is asked.
    let synth = world
        .build_resin_works(
            3,
            WorksKind::SyntheticPhenolWorks,
            site,
            settings.synthetic_phenol_works.size.default_grams_per_day,
            none(),
        )
        .unwrap();
    let e = world
        .set_works_rate(3, tar_acid, range.min_grams_per_day)
        .unwrap_err();
    assert!(refused(&e, WorksRefusal::InvalidRate), "{e:?}");
    let before = item_kg(&world, 3, works::TAR_HEAVY_OIL);
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    for id in [tar_acid, synth] {
        let w = works_of(&world, 3, id);
        println!("{:?}: {:?} {:?}", w.kind, w.reason, w.last);
    }
    let w = works_of(&world, 3, tar_acid);
    assert_eq!(w.reason, None, "{:?}", w.reason);
    let r = w.last.unwrap().resin.unwrap();
    assert!(r.feed_kg > 0.0 && r.reagent_silver > 0, "{r:?}");
    assert!(item_kg(&world, 3, works::PHENOL) > 0.0);
    assert!(item_kg(&world, 3, works::TAR_HEAVY_OIL) > before);
    let w = works_of(&world, 3, synth);
    assert_eq!(w.reason, None, "{:?}", w.reason);
    audits(&world);

    // The merchants' chemicals the element account took are the masses the day
    // planned: what left (products and wastes) less what came in (the oil and
    // the water that stayed in the liquors) is their sum.
    let merchant = &settings.merchant;
    for (id, kept_water) in [(tar_acid, true), (synth, false)] {
        let record = works_of(&world, 3, id).last.unwrap();
        let r = record.resin.clone().unwrap();
        let out: f64 =
            record.outputs_kg.values().sum::<f64>() + r.released_kg.values().sum::<f64>();
        // POLY1c-2.1: what the works' own stock gave is not the merchants'.
        let bought: f64 = r.used_kg.values().sum::<f64>();
        let water = if kept_water {
            r.used_kg["caustic_soda"] * (1.0 / 0.15 - 1.0)
                + r.used_kg["sulfuric_acid"] * (1.0 / merchant.acid_solution_wt_fraction - 1.0)
        } else {
            0.0
        };
        let diff = out - record.input_kg - water;
        println!(
            "{:?}: out {out:.3} - oil {:.3} - water {water:.3} = {diff:.3}; bought {bought:.3}",
            record.resin.as_ref().map(|_| id),
            record.input_kg
        );
        assert!(
            (diff - bought).abs() < 1e-6 * out.max(1.0),
            "{diff} {bought}"
        );
    }
}

fn forest(world: &World) -> chemifacta_world::Position {
    let region = world.region(3).unwrap().region();
    let cell = region
        .forest_cells()
        .unwrap()
        .into_iter()
        .max_by_key(|c| (c.capacity_g, c.cell))
        .unwrap()
        .cell;
    region.truth().terrain().position(cell).unwrap()
}

fn record_of(world: &World, id: u64) -> works::ResinRecord {
    let w = works_of(world, 3, id);
    assert_eq!(w.reason, None, "{:?} {:?}", w.kind, w.reason);
    w.last.unwrap().resin.unwrap()
}

fn phenolic(method: plant::PhenolicMethod, filled: bool) -> ResinState {
    ResinState {
        phenolic: Some(PhenolicSetting { method, filled }),
    }
}

/// Region 3's coke ovens, tar distillery, pine camp and the four works that
/// make methanol, formalin and the two phenols; returns the works' ids.
fn base_chain(world: &mut World) -> std::collections::BTreeMap<WorksKind, u64> {
    let settings = ResinWorksSettings::bundled().unwrap();
    let site = wettest(world, 3).1;
    let ovens_at = deposit(world, 3, Mineral::Coal).1;
    world
        .build_works(3, WorksKind::CokeOvens, ovens_at, 10_000_000, None, None)
        .unwrap();
    world
        .build_dyestuff_works(3, WorksKind::TarDistillery, site, 1_000_000)
        .unwrap();
    let camp_at = forest(world);
    world
        .build_works(3, WorksKind::LoggingCamp, camp_at, 3_000_000, None, None)
        .unwrap();
    let mut ids = std::collections::BTreeMap::new();
    for kind in [
        WorksKind::WoodDistillery,
        WorksKind::FormalinWorks,
        WorksKind::SyntheticPhenolWorks,
        WorksKind::TarPhenolWorks,
    ] {
        let size = settings.plant(kind).unwrap().size.default_grams_per_day;
        ids.insert(
            kind,
            world
                .build_resin_works(3, kind, site, size, none())
                .unwrap(),
        );
    }
    ids
}

fn show(world: &World, ids: &std::collections::BTreeMap<WorksKind, u64>) {
    for (kind, id) in ids {
        let w = works_of(world, 3, *id);
        println!(
            "{kind:?}: {:?} {:?}",
            w.reason,
            w.last.as_ref().and_then(|l| l.resin.clone())
        );
    }
}

/// The whole chain in region 3 from the forest (a pine camp) and the coal
/// (coke ovens, a tar distillery): the wood, tar and synthetic phenol works run
/// and every day conserves; out-of-range sizes are refused.
#[test]
fn the_resin_chain_runs_from_forest_and_coal_with_a_one_stage_resin() {
    let (mut world, chains) = setup();
    let settings = ResinWorksSettings::bundled().unwrap();
    let site = wettest(&world, 3).1;
    // Out of range sizes are refused for every works.
    for kind in WorksKind::RESIN {
        let size = &settings.plant(kind).unwrap().size;
        let setting = if kind == WorksKind::PhenolicResinWorks {
            phenolic(plant::PhenolicMethod::Resol, false)
        } else {
            none()
        };
        for grams in [size.min_grams_per_day - 1, size.max_grams_per_day + 1] {
            let e = world
                .quote_resin_works(3, kind, site, grams, setting)
                .unwrap_err();
            assert!(
                refused(&e, WorksRefusal::InvalidResinRate),
                "{kind:?} {e:?}"
            );
        }
    }
    assert!(!world.economy().ware_market_started(Ware::PhenolicResin));
    let ids = base_chain(&mut world);
    let resin = world
        .build_resin_works(
            3,
            WorksKind::PhenolicResinWorks,
            site,
            settings.phenolic_resin_works.size.default_grams_per_day,
            phenolic(plant::PhenolicMethod::Resol, false),
        )
        .unwrap();
    assert!(world.economy().ware_market_started(Ware::PhenolicResin));
    assert!(!world.economy().ware_market_started(Ware::CaseinPlastic));
    // A resin works' size does not change.
    let e = world
        .set_works_rate(
            3,
            resin,
            settings.phenolic_resin_works.size.min_grams_per_day,
        )
        .unwrap_err();
    assert!(refused(&e, WorksRefusal::InvalidRate), "{e:?}");
    for _ in 0..16 {
        step(&mut world, &chains);
    }
    show(&world, &ids);
    for kind in WorksKind::RESIN.into_iter().filter(|k| ids.contains_key(k)) {
        let r = record_of(&world, ids[&kind]);
        assert!(r.feed_kg > 0.0, "{kind:?} {r:?}");
    }
    assert!(item_kg(&world, 3, works::METHANOL) + item_kg(&world, 3, works::FORMALIN) > 0.0);
    assert!(item_kg(&world, 3, works::PHENOL) > 0.0);
    assert!(item_kg(&world, 3, works::ACETIC_ACID) > 0.0);
    assert!(item_kg(&world, 3, works::WOOD_TAR) > 0.0);
    audits(&world);
    // The resin works takes the formalin and the phenol.
    let r = record_of(&world, resin);
    assert!(r.feed_kg > 0.0);
    assert!(item_kg(&world, 3, works::PHENOLIC_RESIN) > 0.0);
    world.quote_ware(3, Ware::PhenolicResin).unwrap();
    world.sell_ware(3, Ware::PhenolicResin).unwrap();
    assert_eq!(item_kg(&world, 3, works::PHENOLIC_RESIN), 0.0);
    let e = world.quote_ware(3, Ware::PhenolicResin).unwrap_err();
    assert!(refused(&e, WorksRefusal::NoPhenolicResin), "{e:?}");
    audits(&world);
}

/// The two-stage novolak takes the coal ammonia works' liquid ammonia.
#[test]
fn the_two_stage_resin_takes_the_warehouse_ammonia() {
    let (mut world, chains) = setup();
    let settings = ResinWorksSettings::bundled().unwrap();
    let site = wettest(&world, 3).1;
    let ids = base_chain(&mut world);
    let two_stage = world
        .build_resin_works(
            3,
            WorksKind::PhenolicResinWorks,
            site,
            settings.phenolic_resin_works.size.min_grams_per_day,
            phenolic(plant::PhenolicMethod::NovolakHexa, false),
        )
        .unwrap();
    world
        .build_ammonia_works(
            3,
            site,
            100_000,
            works::AmmoniaWorksInput {
                pressure_atm: 200,
                bed_c: 500,
                drive: works::CompressorDrive::Steam,
                source: works::HydrogenSource::Coal,
                nitrogen_source: Default::default(),
            },
        )
        .unwrap();
    let mut done = false;
    for _ in 0..40 {
        step(&mut world, &chains);
        let w = works_of(&world, 3, two_stage);
        if w.reason.is_none() && w.last.as_ref().and_then(|l| l.resin.as_ref()).is_some() {
            done = true;
            break;
        }
    }
    show(&world, &ids);
    let w = works_of(&world, 3, two_stage);
    assert!(done, "{:?}", w.reason);
    let r = w.last.unwrap().resin.unwrap();
    println!("two-stage: {r:?}");
    assert!(r.used_kg.contains_key(works::LIQUID_AMMONIA), "{r:?}");
    assert!(item_kg(&world, 3, works::PHENOLIC_RESIN) > 0.0);
    audits(&world);
}

/// Skim milk is bought in the region (a standing order) and hardened in
/// formalin into casein plastic; it sells at the city.
#[test]
fn skim_milk_becomes_casein_plastic() {
    let (mut world, chains) = setup();
    let settings = ResinWorksSettings::bundled().unwrap();
    let site = wettest(&world, 3).1;
    let ids = base_chain(&mut world);
    assert!(!world.economy().milk_supply_started());
    let e = world.set_milk_order(HOME_REGION, -1.0);
    assert!(e.is_err());
    let casein = world
        .build_resin_works(
            3,
            WorksKind::CaseinPlasticWorks,
            site,
            settings.casein_plastic_works.size.default_grams_per_day,
            none(),
        )
        .unwrap();
    assert!(world.economy().milk_supply_started());
    assert!(world.economy().ware_market_started(Ware::CaseinPlastic));
    world.set_milk_order(3, 300.0).unwrap();
    let funds = world.economy().funds();
    step(&mut world, &chains);
    assert!(funds > world.economy().funds());
    let mut done = false;
    for _ in 0..40 {
        step(&mut world, &chains);
        let w = works_of(&world, 3, casein);
        if w.reason.is_none() && w.last.as_ref().and_then(|l| l.resin.as_ref()).is_some() {
            done = true;
            break;
        }
    }
    show(&world, &ids);
    assert!(done, "{:?}", works_of(&world, 3, casein).reason);
    println!("casein: {:?}", record_of(&world, casein));
    assert!(item_kg(&world, 3, works::CASEIN_PLASTIC) > 0.0);
    audits(&world);
    world.sell_ware(3, Ware::CaseinPlastic).unwrap();
    assert_eq!(item_kg(&world, 3, works::CASEIN_PLASTIC), 0.0);
    audits(&world);
}

fn best(study: &ResinComparison) -> ResinEstimate {
    study.sites[0].estimate.clone().expect("an estimate")
}

/// The wood distillery lies where the hardwood is: the same works costs about
/// a third as much a tonne of methanol in the poplar region 2 as in the pine
/// region 3.
#[test]
fn the_wood_distillery_comparison_favours_the_hardwood_region() {
    let (world, _) = setup();
    let hard = world.compare_wood_distillery_sites(2).unwrap();
    let soft = world.compare_wood_distillery_sites(3).unwrap();
    let (h, s) = (best(&hard), best(&soft));
    println!(
        "methanol per t: hardwood region 2 {:.0} ({} kg/day) {:?}; softwood region 3 {:.0} ({} kg/day) {:?}",
        h.total_cost_per_t,
        h.product_kg_per_day,
        h.costs,
        s.total_cost_per_t,
        s.product_kg_per_day,
        s.costs
    );
    assert!(h.product_kg_per_day > 2.5 * s.product_kg_per_day);
    assert!(h.total_cost_per_t < 0.6 * s.total_cost_per_t);
    assert!(h.costs.contains_key("raw:wood") && h.costs.contains_key("transport:methanol"));
}

/// Without a tar distillery or coke ovens there is no benzene to cost; with the
/// coke ovens the comparison reads the merchants' chemicals and the benzene.
#[test]
fn the_phenol_comparison_needs_the_tar_and_reads_the_benzene() {
    let (mut world, chains) = setup();
    let study = world.compare_phenol_sites(3).unwrap();
    assert_eq!(study.unestimated, Some(ResinUnestimated::NoTarSource));
    let ovens_at = deposit(&world, 3, Mineral::Coal).1;
    world
        .build_works(3, WorksKind::CokeOvens, ovens_at, 10_000_000, None, None)
        .unwrap();
    let site = wettest(&world, 3).1;
    world
        .build_dyestuff_works(3, WorksKind::TarDistillery, site, 1_000_000)
        .unwrap();
    for _ in 0..5 {
        step(&mut world, &chains);
    }
    let study = world.compare_phenol_sites(3).unwrap();
    let e = best(&study);
    println!("phenol per t: {:.0} {:?}", e.total_cost_per_t, e.costs);
    for key in [
        "raw:sulfuric_acid",
        "raw:caustic_soda",
        "raw:soda_ash",
        "raw:slaked_lime",
        "fuel:coal",
        "wages",
        "upkeep",
        "capital",
    ] {
        assert!(e.costs.contains_key(key), "{key}");
    }
    assert!(e.total_cost_per_t > 0.0 && e.total_cost_per_t.is_finite());
}

/// The milk region: a humid city sells milk cheaper than an arid one, and the
/// formalin works' site is needed.
#[test]
fn the_casein_comparison_follows_the_milk_of_the_city() {
    let (mut world, chains) = setup();
    let study = world.compare_casein_sites(3).unwrap();
    assert_eq!(study.unestimated, Some(ResinUnestimated::NoFormalinSource));
    base_chain(&mut world);
    for _ in 0..2 {
        step(&mut world, &chains);
    }
    let here = world.compare_casein_sites(3).unwrap();
    let e = best(&here);
    println!(
        "casein per t, region 3: {:.0} {:?}",
        e.total_cost_per_t, e.costs
    );
    assert!(e.costs.contains_key("raw:skim_milk") && e.costs.contains_key("raw:formalin"));
    let humid = world.milk_profile(2).unwrap().climate_zone;
    let dry = world.milk_profile(3).unwrap().climate_zone;
    println!("climates: region 2 {humid}, region 3 {dry}");
}

/// A world with resin works saves, loads and goes on day by day exactly as the
/// original (determinism and the save round trip), the milk order and the
/// resin settings kept; and a day with every works running stays quick.
#[test]
fn resin_works_save_load_and_replay_identically_and_stay_quick() {
    let (mut world, chains) = setup();
    let settings = ResinWorksSettings::bundled().unwrap();
    let site = wettest(&world, 3).1;
    base_chain(&mut world);
    world
        .build_resin_works(
            3,
            WorksKind::PhenolicResinWorks,
            site,
            settings.phenolic_resin_works.size.default_grams_per_day,
            phenolic(plant::PhenolicMethod::NovolakHexa, true),
        )
        .unwrap();
    world
        .build_resin_works(
            3,
            WorksKind::CaseinPlasticWorks,
            site,
            settings.casein_plastic_works.size.default_grams_per_day,
            none(),
        )
        .unwrap();
    world.set_milk_order(3, 150.0).unwrap();
    for _ in 0..8 {
        step(&mut world, &chains);
    }
    let saved = world.save_json().unwrap();
    let mut copy = World::load_json(&saved).unwrap();
    assert!(copy.save_json().unwrap() == saved, "the round trip differs");
    let started = CpuTimer::start();
    for _ in 0..6 {
        step(&mut world, &chains);
        step(&mut copy, &chains);
    }
    let per_day = started.elapsed().as_secs_f64() / 12.0;
    println!("a day with all resin works: {per_day:.3} s (debug build, two worlds)");
    assert!(world.save_json().unwrap() == copy.save_json().unwrap());
    assert!(
        copy.economy().milk_supply_started()
            && matches!(
                copy.region(3).unwrap().industry().works().values().find(|w| w.kind
                    == WorksKind::PhenolicResinWorks),
                Some(w) if w.resin.as_ref().and_then(|r| r.phenolic).is_some_and(|p| p.filled)
            )
    );
    audits(&copy);
    assert!(per_day < 5.0, "{per_day}");
}

/// The six works' share of a day, release build excepted: the same world a day
/// without and with them (debug build).
#[test]
fn the_resin_works_add_little_to_a_day() {
    let (mut world, chains) = setup();
    let ovens_at = deposit(&world, 3, Mineral::Coal).1;
    let site = wettest(&world, 3).1;
    world
        .build_works(3, WorksKind::CokeOvens, ovens_at, 10_000_000, None, None)
        .unwrap();
    world
        .build_dyestuff_works(3, WorksKind::TarDistillery, site, 1_000_000)
        .unwrap();
    world
        .build_works(
            3,
            WorksKind::LoggingCamp,
            forest(&world),
            3_000_000,
            None,
            None,
        )
        .unwrap();
    for _ in 0..10 {
        step(&mut world, &chains);
    }
    let time = |world: &mut World, days: u32| {
        let started = CpuTimer::start();
        for _ in 0..days {
            step(world, &chains);
        }
        started.elapsed().as_secs_f64() / f64::from(days)
    };
    let without = time(&mut world, 6);
    base_chain_resin_only(&mut world);
    let with = time(&mut world, 6);
    println!("a day without the resin works {without:.3} s, with the six {with:.3} s (debug)");
    assert!(with - without < 1.0, "{without} -> {with}");
}

fn base_chain_resin_only(world: &mut World) {
    let settings = ResinWorksSettings::bundled().unwrap();
    let site = wettest(world, 3).1;
    for kind in WorksKind::RESIN {
        let size = settings.plant(kind).unwrap().size.default_grams_per_day;
        let state = if kind == WorksKind::PhenolicResinWorks {
            phenolic(plant::PhenolicMethod::Resol, false)
        } else {
            none()
        };
        world.build_resin_works(3, kind, site, size, state).unwrap();
    }
}

/// `kg` of a home lead chamber's acid shipped to region 3.
fn chamber_acid_to_3(world: &mut World, chains: &Chains, kg: f64) {
    use chemifacta_economy::regional::{FactoryDesign, FactorySize, LeadChamberPilotConditions};
    let site = crate::support::city_node(world, HOME_REGION);
    let chamber = world
        .build_factory_design(
            HOME_REGION,
            site,
            FactoryDesign::LeadChamber(LeadChamberPilotConditions {
                glover: true,
                ..Default::default()
            }),
            FactorySize::Pilot,
            0.5,
            None,
        )
        .unwrap();
    for _ in 0..12 {
        step(world, chains);
    }
    let source = chemifacta_economy::regional::ShipmentSource::Warehouse { factory: chamber };
    crate::hp1f_coal_ammonia::send(world, chains, HOME_REGION as u8, 3, source, kg);
    world.pause_factory(HOME_REGION, chamber).unwrap();
}

/// POLY1c-2.1: the lead chambers' acid in the warehouse goes into the tar acid and
/// the synthetic phenol works first; the merchants bring the rest. The day's
/// element account stays closed and the silver of the day is the less.
#[test]
fn the_works_take_their_own_acid_before_the_merchants() {
    let run = |own_acid: bool| {
        let (mut world, chains) = with_tar_cuts();
        let site = wettest(&world, 3).1;
        let settings = ResinWorksSettings::bundled().unwrap();
        if own_acid {
            chamber_acid_to_3(&mut world, &chains, 300.0);
        }
        let tar_acid = world
            .build_resin_works(
                3,
                WorksKind::TarPhenolWorks,
                site,
                settings.tar_phenol_works.size.default_grams_per_day,
                none(),
            )
            .unwrap();
        let synth = world
            .build_resin_works(
                3,
                WorksKind::SyntheticPhenolWorks,
                site,
                settings.synthetic_phenol_works.size.default_grams_per_day,
                none(),
            )
            .unwrap();
        // The first day each works ran (the warehouse's acid is for the first days).
        let mut first: [Option<works::ResinRecord>; 2] = [None, None];
        for _ in 0..3 {
            step(&mut world, &chains);
            for (slot, id) in first.iter_mut().zip([tar_acid, synth]) {
                if slot.is_none() {
                    *slot = works_of(&world, 3, id).last.and_then(|r| r.resin);
                }
            }
        }
        audits(&world);
        first.map(|r| r.expect("the works ran"))
    };
    let own = run(true);
    let buy = run(false);
    let mut own_acid = 0.0;
    for (a, b) in own.iter().zip(&buy) {
        println!(
            "own {:?} kg, {} silver for {:.1} kg; all merchants {} silver for {:.1} kg",
            a.own_kg, a.reagent_silver, a.feed_kg, b.reagent_silver, b.feed_kg
        );
        own_acid += a.own_kg.get("sulfuric_acid").copied().unwrap_or(0.0);
        // The pure chemical the works used is the same per kg of feed either way.
        let (ua, ub) = (a.used_kg["sulfuric_acid"], b.used_kg["sulfuric_acid"]);
        assert!((ua / a.feed_kg - ub / b.feed_kg).abs() < 1e-6 * ua / a.feed_kg);
        // What the warehouse gave is not bought: the silver per kg of feed is less
        // or equal.
        assert!(
            (a.reagent_silver as f64) / a.feed_kg <= (b.reagent_silver as f64) / b.feed_kg + 1e-9
        );
    }
    assert!(own_acid > 0.0, "the warehouse's acid was not taken");
}

/// POLY1c-2.1: a cut of broadleaf or conifer wood is kept as its own item; the
/// distillery runs on the kinds it knows.
#[test]
fn the_logging_camp_keeps_the_wood_by_its_kind() {
    let (mut world, chains) = setup();
    let ids = base_chain(&mut world);
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    show(&world, &ids);
    let broadleaf = item_kg(&world, 3, works::WOOD_BROADLEAF);
    let conifer = item_kg(&world, 3, works::WOOD_CONIFER);
    let unsorted = item_kg(&world, 3, works::WOOD);
    println!("wood: broadleaf {broadleaf} conifer {conifer} unsorted {unsorted}");
    assert!(broadleaf + conifer > 0.0 && unsorted == 0.0);
    audits(&world);
}
