//! MET1d-1: region 3's coal dug seam by seam (the main seam is B510 coal
//! No. 390), logging camps, charcoal kilns and coke ovens, their element
//! account, the byproducts' disposal, save and load, determinism.
use chemifacta_core::{element::ElementTable, metallurgy::carbonization};
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{
        mine::MineOutput,
        works::{self, WorksKind, WorksReason},
    },
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_world::{Cell, DepositId, Mineral, Position};

fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 200_000_000, "MET1d-1 test capital")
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

fn coal(world: &World) -> DepositId {
    world
        .region(3)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::Coal)
        .unwrap()
        .id
}

/// The richest forest cell of region 3 and its point.
fn forest(world: &World) -> (Cell, Position) {
    let region = world.region(3).unwrap().region();
    let cell = region
        .forest_cells()
        .unwrap()
        .into_iter()
        .max_by_key(|c| (c.capacity_g, c.cell))
        .unwrap()
        .cell;
    (cell, region.truth().terrain().position(cell).unwrap())
}

fn audits(world: &World) {
    assert!(world.conservation_audit().unwrap().balanced);
    let industry = world.region(3).unwrap().industry();
    let audit = industry.works_audit().unwrap();
    assert!(audit.balanced, "works account {}", audit.max_relative_error);
    assert!(
        world
            .region(3)
            .unwrap()
            .region()
            .forest_audit()
            .unwrap()
            .balanced
    );
}

#[test]
fn region_three_coal_is_dug_seam_by_seam_and_its_main_seam_cokes() {
    let e = ElementTable::builtin().unwrap();
    let mut world = planet();
    let deposit = coal(&world);
    let seams = world
        .region(3)
        .unwrap()
        .region()
        .coal_seams(deposit)
        .unwrap();
    assert_eq!(seams.len(), 2);
    assert_eq!(seams[0].seam, "main");
    assert_eq!(seams[0].sample_id(), "usbm-b510-390");
    assert!(seams[0].row().is_none());
    let mine = world.build_mine(3, deposit, 2_000_000).unwrap();
    world
        .with_region(3, |_, industry, _| {
            industry.set_mine_output(mine, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    for _ in 0..2 {
        world.advance_day().unwrap();
    }
    let industry = world.region(3).unwrap().industry();
    assert!(industry.mine_yard(mine).is_none(), "no run-of-mine lot");
    let yard = industry.mine_seam_yard(mine).unwrap();
    assert_eq!(
        yard.keys().map(String::as_str).collect::<Vec<_>>(),
        ["main", "pyritic_bench"]
    );
    let ug = |y: &chemifacta_economy::regional::mine::MineYard| {
        y.stock.entries().values().map(|m| m.0).sum::<u128>()
    };
    let total: u128 = yard.values().map(ug).sum();
    assert_eq!(total, 4_000_000 * 1_000_000, "two days of 2 t");
    // The shares 85:15 (the main seam rounded down), each its seam's analysis.
    assert_eq!(ug(&yard["main"]), total * 85 / 100);
    let main = &yard["main"].lot;
    let entry = works::pilot_entry_for(main).unwrap().unwrap();
    assert_eq!(entry.sample, "usbm-b510-390");
    assert!(
        works::pilot_entry_for(&yard["pyritic_bench"].lot)
            .unwrap()
            .is_none()
    );
    assert!((main.mass_kg(&e).unwrap() - ug(&yard["main"]) as f64 / 1e9).abs() < 1e-6);
    audits(&world);
    // 「置き場から払い出す」: both seams go to the warehouse, each kept apart.
    world
        .with_region(3, |_, industry, _| {
            Ok(industry.move_mine_yard_to_depot(mine)?)
        })
        .unwrap();
    let held = &world.region(3).unwrap().industry().depot_seam_lots()[&mine];
    assert_eq!(held.len(), 2);
    audits(&world);
    let bytes = world.save_json().unwrap();
    assert_eq!(
        World::load_json(&bytes).unwrap().save_json().unwrap(),
        bytes
    );
}

#[test]
fn forest_to_charcoal_and_coal_to_coke_keep_every_element() {
    let e = ElementTable::builtin().unwrap();
    let mut world = planet();
    let deposit = coal(&world);
    let mine = world.build_mine(3, deposit, 4_000_000).unwrap();
    world
        .with_region(3, |_, industry, _| {
            industry.set_mine_output(mine, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    world.advance_day().unwrap();
    world
        .with_region(3, |_, industry, _| {
            Ok(industry.move_mine_yard_to_depot(mine)?)
        })
        .unwrap();
    let (cell, at) = forest(&world);
    let before = world.region(3).unwrap().region().forest_cell(cell).unwrap();
    // A camp where there is no forest is refused (the city has none).
    let city = world.region(3).unwrap().region().truth().cities()[0].position;
    assert!(matches!(
        world.quote_works(3, WorksKind::LoggingCamp, city, 1_000_000, None, None),
        Err(PlanetError::Regional(
            chemifacta_economy::regional::RegionalError::Works(works::WorksRefusal::NoForest)
        ))
    ));
    // A kiln temperature outside the USGS table is refused.
    assert!(
        world
            .quote_works(3, WorksKind::CharcoalKiln, at, 1_000_000, Some(450), None)
            .is_err()
    );
    let quote = world
        .quote_works(3, WorksKind::LoggingCamp, at, 2_000_000, None, None)
        .unwrap();
    assert_eq!(quote.crew_count, 1);
    assert!(quote.construction_silver > 0 && quote.daily_silver() >= quote.wages_per_day);
    let camp = world
        .build_works(3, WorksKind::LoggingCamp, at, 2_000_000, None, None)
        .unwrap();
    let kiln = world
        .build_works(3, WorksKind::CharcoalKiln, at, 1_000_000, Some(400), None)
        .unwrap();
    let ovens = world
        .build_works(3, WorksKind::CokeOvens, at, 1_000_000, None, None)
        .unwrap();
    world.advance_day().unwrap();
    audits(&world);
    let industry = world.region(3).unwrap().industry();
    // The camp cut 2 t of the cell's dry wood (pine in region 3).
    let after = world.region(3).unwrap().region().forest_cell(cell).unwrap();
    assert_eq!(before.stock_g - after.stock_g, 2_000_000);
    assert_eq!(industry.works_account().wood_cut_g, 2_000_000);
    let w = &industry.works()[&kiln];
    assert_eq!(w.reason, None);
    let record = w.last.as_ref().unwrap();
    assert!((record.input_kg - 1000.0).abs() < 1e-6);
    // Whole-kiln yield: 0.8 of the USGS laboratory yield (pine, 400 C: 22.5 %).
    let charcoal = record.outputs_kg["charcoal"];
    assert!(
        (charcoal / record.input_kg - 0.8 * 0.225).abs() < 1e-9,
        "{charcoal}"
    );
    assert!((industry.works_item_kg(works::WOOD_CONIFER).unwrap() - 1000.0).abs() < 1e-6);
    // The ovens took 1 t of the main seam (No. 390): the B510 yields.
    let o = &industry.works()[&ovens].last.as_ref().unwrap().clone();
    assert!((o.input_kg - 1000.0).abs() < 1e-6);
    let entry = carbonization::pilot()
        .unwrap()
        .entries
        .iter()
        .find(|x| x.sample == "usbm-b510-390")
        .unwrap();
    let coke = o.outputs_kg["coke"];
    assert!(
        (coke / 1000.0 - entry.yield_percent.coke / 100.0).abs() < 0.01,
        "{coke}"
    );
    assert!(o.outputs_kg["tar"] > 0.0 && o.outputs_kg["ammonia_liquor"] > 0.0);
    // The gas: about 10,350 ft3 a short ton saturated at 60 F (B510 Table 5)
    // is about 0.30 m3 a kg dry at 0 C; the ovens' heat takes about 46 %.
    let gas = o.gas_m3.unwrap();
    assert!((250.0..350.0).contains(&gas), "{gas}");
    let share = o.heating_gas_m3.unwrap() / gas;
    assert!((0.40..0.52).contains(&share), "{share}");
    // The camp keeps cutting; the store and the account follow.
    for _ in 0..3 {
        world.advance_day().unwrap();
    }
    audits(&world);
    let industry = world.region(3).unwrap().industry();
    assert_eq!(industry.works_account().wood_cut_g, 8_000_000);
    assert!(industry.works()[&camp].reason.is_none());
    let released = industry.works_released();
    assert!(released.contains_key(&format!("{kiln}:wood-volatiles")));
    assert!(released.contains_key(&format!("{kiln}:fuel-ash")));
    assert!(released.contains_key(&format!("{ovens}:unrecovered")));
    // Save, load and replay: the same bytes, the same days.
    let bytes = world.save_json().unwrap();
    let mut loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    world.advance_day().unwrap();
    loaded.advance_day().unwrap();
    assert_eq!(loaded.save_json().unwrap(), world.save_json().unwrap());
    // 「副産物を処分する」: paid now, the liquor reaches the environment on
    // the next day and the tar is recorded as released.
    let cost = world
        .region(3)
        .unwrap()
        .industry()
        .byproduct_disposal_silver()
        .unwrap();
    assert!(cost > 0);
    let funds = world.economy().funds();
    assert_eq!(world.dispose_works_byproducts(3).unwrap(), cost);
    assert_eq!(world.economy().funds(), funds - cost);
    let industry = world.region(3).unwrap().industry();
    assert_eq!(industry.works_item_kg(works::TAR).unwrap(), 0.0);
    assert_eq!(industry.works_item_kg(works::LIQUOR).unwrap(), 0.0);
    // MET1d-3 (Q1 B): the tar lay at the ovens and is released there.
    let at_ovens = industry.works()[&ovens].position;
    let tar = industry
        .works_released()
        .values()
        .find(|r| r.works == 0 && r.port.starts_with("disposal-tar"))
        .expect("disposed tar");
    assert_eq!(tar.position, at_ovens);
    audits(&world);
    assert!(world.dispose_works_byproducts(3).is_err(), "nothing left");
    world.advance_day().unwrap();
    audits(&world);
    let _ = e;
}

#[test]
fn works_stop_for_their_reasons_and_resume_after_the_crew() {
    let mut world = planet();
    let (cell, at) = forest(&world);
    let stock = world
        .region(3)
        .unwrap()
        .region()
        .forest_cell(cell)
        .unwrap()
        .stock_g;
    // Coke ovens with no coal and a kiln with no wood stop; a camp cutting
    // more than the cell holds stops: it would move on (FOR1), but no cell
    // within reach holds that cut either.
    let ovens = world
        .build_works(3, WorksKind::CokeOvens, at, 1_000_000, None, None)
        .unwrap();
    let kiln = world
        .build_works(3, WorksKind::CharcoalKiln, at, 1_000_000, Some(350), None)
        .unwrap();
    let big = (stock + 1).min(500_000_000);
    let camp = world
        .build_works(3, WorksKind::LoggingCamp, at, big, None, None)
        .unwrap();
    world.advance_day().unwrap();
    let industry = world.region(3).unwrap().industry();
    assert_eq!(
        industry.works()[&ovens].reason,
        Some(WorksReason::NoMaterial)
    );
    assert_eq!(
        industry.works()[&kiln].reason,
        Some(WorksReason::NoMaterial)
    );
    if stock < 500_000_000 {
        assert_eq!(
            industry.works()[&camp].reason,
            Some(WorksReason::NoForestNearby)
        );
    }
    // Coal with no 900 C test: only the pyritic bench in the warehouse.
    let deposit = coal(&world);
    let mine = world.build_mine(3, deposit, 2_000_000).unwrap();
    world
        .with_region(3, |_, industry, _| {
            industry.set_mine_output(mine, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    world.advance_day().unwrap();
    world
        .with_region(3, |_, industry, _| {
            industry.move_mine_yard_to_depot(mine)?;
            let main = industry.depot_seam_lots()[&mine]["main"]
                .stock
                .entries()
                .values()
                .map(|m| m.0)
                .sum::<u128>();
            industry.issue_depot_seam_lot(mine, "main", main)?;
            industry.pause_mine(mine)?;
            Ok(())
        })
        .unwrap();
    world.advance_day().unwrap();
    let industry = world.region(3).unwrap().industry();
    assert_eq!(
        industry.works()[&ovens].reason,
        Some(WorksReason::CoalOutOfRange)
    );
    audits(&world);
    // Pause and resume (OPS1): the crew is reassembled first.
    world.pause_works(3, kiln).unwrap();
    world.advance_day().unwrap();
    assert_eq!(
        world.region(3).unwrap().industry().works()[&kiln]
            .status(world.region(3).unwrap().industry().day() + 1)
            .code(),
        "paused"
    );
    let start = world.resume_works(3, kiln).unwrap();
    assert!(start > world.region(3).unwrap().industry().day() + 1);
    // MET1d-1.1: a rate change applies from the next day (「次の日から新しい
    // 量で動かします。」), crew and all.
    let next = world.region(3).unwrap().industry().day() + 1;
    let from = world.set_works_rate(3, camp, 1_000_000).unwrap();
    assert_eq!(from, next);
    world.advance_day().unwrap();
    let w = &world.region(3).unwrap().industry().works()[&camp];
    assert_eq!((w.grams_per_day, w.rate_change), (1_000_000, None));
    world.set_kiln_temperature(3, kiln, 500).unwrap();
    assert!(world.set_kiln_temperature(3, kiln, 450).is_err());
    // 「撤去する」: the works is gone; its released lots stay in the record.
    world.remove_works(3, ovens).unwrap();
    assert!(
        !world
            .region(3)
            .unwrap()
            .industry()
            .works()
            .contains_key(&ovens)
    );
    assert!(world.remove_works(3, ovens).is_err());
    audits(&world);
}

/// MET1d-1.1 (design 「追加 2」9): the warehouse's wood, charcoal and coke go
/// to the metallurgy bench in grams; they leave the works' account as issued.
#[test]
fn warehouse_wood_charcoal_and_coke_go_to_the_bench() {
    let e = ElementTable::builtin().unwrap();
    let mut world = planet();
    let (_, at) = forest(&world);
    world
        .build_works(3, WorksKind::LoggingCamp, at, 2_000_000, None, None)
        .unwrap();
    world
        .build_works(3, WorksKind::CharcoalKiln, at, 1_000_000, Some(400), None)
        .unwrap();
    world.advance_day().unwrap();
    let (wood, charcoal) = world
        .with_region(3, |_, industry, _| {
            Ok((
                industry.issue_works_item(works::WOOD_CONIFER, 20_000_000)?,
                industry.issue_works_item(works::CHARCOAL, 5_000_000)?,
            ))
        })
        .unwrap();
    assert!((wood.mass_kg(&e).unwrap() - 0.02).abs() < 1e-12);
    assert!(wood.wood_analysis.is_some());
    assert!((charcoal.mass_kg(&e).unwrap() - 0.005).abs() < 1e-12);
    // The wood at the bench carbonizes by the USGS branch.
    let program = chemifacta_core::metallurgy::retort::RetortSettings {
        heating_rate_k_per_min: 20.0,
        final_temperature_k: 673.15,
        hold_minutes: 60.0,
        pressure_pa: 101_325.0,
    };
    assert!(chemifacta_core::metallurgy::retort::carbonize(&wood, &program, &e).is_ok());
    audits(&world);
    let industry = world.region(3).unwrap().industry();
    assert!(!industry.works_account().issued.element_mol.is_empty());
    // Not tar, and not more than the warehouse holds.
    let held = (industry.works_item_kg(works::WOOD_CONIFER).unwrap() * 1e9) as u128;
    assert!(
        world
            .with_region(3, |_, industry, _| Ok(industry
                .issue_works_item(works::TAR, 1)
                .is_err()
                && industry
                    .issue_works_item(works::WOOD_CONIFER, held + 1_000)
                    .is_err()))
            .unwrap()
    );
    let bytes = world.save_json().unwrap();
    assert_eq!(
        World::load_json(&bytes).unwrap().save_json().unwrap(),
        bytes
    );
}

/// Old saves (decision Q2 A): the seams are derived, so a save from before
/// MET1d reads region 3's new main seam; a lot already dug keeps the
/// analysis it was dug with. Here a run-of-mine yard of the old form (one
/// mixed lot in `mine_yards`) is written into a save: it loads, moves to the
/// warehouse as it was, and the ovens do not take it (no 900 C test of a
/// mixed coal); the coal dug afterwards is kept seam by seam and cokes.
#[test]
fn an_old_run_of_mine_yard_keeps_its_analysis_and_new_coal_is_dug_by_seam() {
    use chemifacta_core::metallurgy::lot::Lot;
    let e = ElementTable::builtin().unwrap();
    let mut world = planet();
    let deposit = coal(&world);
    let mine = world.build_mine(3, deposit, 2_000_000).unwrap();
    world
        .with_region(3, |_, industry, _| {
            industry.set_mine_output(mine, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    world.advance_day().unwrap();
    // Rewrite the main seam's yard as an old run-of-mine yard: the same
    // mass, one lot of the deposit's mixed analysis.
    let mixed = world
        .region(3)
        .unwrap()
        .region()
        .coal_analysis(deposit, &e)
        .unwrap()
        .unwrap();
    let mut save: serde_json::Value = serde_json::from_slice(&world.save_json().unwrap()).unwrap();
    let region3 = save["regions"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["number"] == 3)
        .unwrap();
    let runtime = &mut region3["runtime"]["runtime"];
    let key = mine.to_string();
    let main = runtime["mine_seam_yards"][&key]["main"].take();
    let industry_before = world.region(3).unwrap().industry();
    let main_kg = industry_before.mine_seam_yard(mine).unwrap()["main"]
        .lot
        .mass_kg(&e)
        .unwrap();
    let reported =
        mixed.carbon + mixed.hydrogen + mixed.oxygen + mixed.nitrogen + mixed.sulfur + mixed.ash;
    let legacy = Lot::coal(&mixed, main_kg / reported, &e).unwrap();
    runtime["mine_seam_yards"][&key]
        .as_object_mut()
        .unwrap()
        .remove("main");
    runtime["mine_yards"] = serde_json::json!({ key.clone(): {
        "stock": main["stock"].clone(),
        "lot": serde_json::to_value(&legacy).unwrap(),
    }});
    let bytes = serde_json::to_vec(&save).unwrap();
    let mut world = World::load_json(&bytes).expect("an old-form yard loads");
    audits(&world);
    let (_, at) = forest(&world);
    let ovens = world
        .build_works(3, WorksKind::CokeOvens, at, 1_000_000, None, None)
        .unwrap();
    world
        .with_region(3, |_, industry, _| {
            industry.move_mine_yard_to_depot(mine)?;
            industry.pause_mine(mine)?;
            Ok(())
        })
        .unwrap();
    let industry = world.region(3).unwrap().industry();
    assert_eq!(
        industry.depot_lots()[&mine].lot.coal_analysis.as_ref(),
        Some(&mixed),
        "the old lot keeps its analysis"
    );
    world.advance_day().unwrap();
    assert_eq!(
        world.region(3).unwrap().industry().works()[&ovens].reason,
        Some(WorksReason::CoalOutOfRange)
    );
    // New coal, seam by seam: the main seam cokes; the old lot stays.
    world.resume_mine(3, mine).unwrap();
    for _ in 0..4 {
        world.advance_day().unwrap();
    }
    world
        .with_region(3, |_, industry, _| {
            Ok(industry.move_mine_yard_to_depot(mine)?)
        })
        .unwrap();
    world.advance_day().unwrap();
    let industry = world.region(3).unwrap().industry();
    assert_eq!(industry.works()[&ovens].reason, None);
    assert!(industry.works_item_kg(works::COKE).unwrap() > 0.0);
    assert!(industry.depot_lots().contains_key(&mine));
    audits(&world);
}

/// MET1d decision 1: the wood of the forests follows the climate rule and
/// gives the earlier per-kind assignment (poplar in regions 2 and 5).
#[test]
fn forest_wood_follows_the_climate() {
    let e = ElementTable::builtin().unwrap();
    for number in 1..=6 {
        let mut region = PlanetConfig::bundled()
            .unwrap()
            .generate_region(7, number)
            .unwrap();
        let wood = region.forest_wood_sample().unwrap();
        let expected = if matches!(number, 2 | 5) {
            "poplar"
        } else {
            "pine"
        };
        assert!(wood.ends_with(expected), "region {number}: {wood}");
        let cell = region
            .forest_cells()
            .unwrap()
            .into_iter()
            .max_by_key(|c| (c.capacity_g, c.cell))
            .unwrap()
            .cell;
        let h = region
            .harvest_wood(cell, chemifacta_world::Grams(5_000))
            .unwrap();
        let lot = h.lot(&e).unwrap();
        assert!((lot.mass_kg(&e).unwrap() - 5.0).abs() < 1e-9);
        assert_eq!(lot.wood_analysis.as_ref().unwrap().sample, wood);
    }
}
