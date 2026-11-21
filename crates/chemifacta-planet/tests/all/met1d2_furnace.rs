//! MET1d-2: the blast furnace of region 3 (hematite ironstone, limestone and
//! coke of the region's own coal), the hot-blast stove, the slag held in
//! the hearth, the pig iron market (model A, two incumbent bands), the
//! element account, save and load, determinism.
use chemifacta_core::{
    element::ElementTable,
    metallurgy::{blast_furnace, thermo::Species},
};
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{
        RegionalError,
        mine::MineOutput,
        works::{self, FurnaceFuel, FurnaceInput, WorksKind, WorksReason, WorksRefusal},
    },
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_world::{DepositId, Mineral, Position};

fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "MET1d-2 test capital")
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

fn deposit(world: &World, mineral: Mineral) -> DepositId {
    world
        .region(3)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == mineral)
        .unwrap()
        .id
}

/// A land point next to the city (for the works).
fn site(world: &World) -> Position {
    world.region(3).unwrap().region().truth().cities()[0].position
}

fn audits(world: &World) {
    assert!(world.conservation_audit().unwrap().balanced);
    let audit = world.region(3).unwrap().industry().works_audit().unwrap();
    assert!(audit.balanced, "works account {}", audit.max_relative_error);
}

/// Mines (lots) for ore, limestone and coal, coke ovens, `days` days with
/// the yards moved to the warehouse each day.
fn supplied(days: u32) -> (World, Vec<u64>) {
    let mut world = planet();
    let ore = world
        .build_mine(3, deposit(&world, Mineral::Hematite), 12_000_000)
        .unwrap();
    // A hematite mine keeps whole-ore lots only (decision Q3 A).
    assert_eq!(
        world.region(3).unwrap().industry().mines()[&ore].output,
        MineOutput::Lots
    );
    let lime = world
        .build_mine(3, deposit(&world, Mineral::Limestone), 12_000_000)
        .unwrap();
    let coal = world
        .build_mine(3, deposit(&world, Mineral::Coal), 12_000_000)
        .unwrap();
    world
        .with_region(3, |_, industry, _| {
            industry.set_mine_output(lime, MineOutput::Lots)?;
            industry.set_mine_output(coal, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    let at = site(&world);
    world
        .build_works(3, WorksKind::CokeOvens, at, 10_000_000, None, None)
        .unwrap();
    let mines = vec![ore, lime, coal];
    for _ in 0..days {
        move_yards(&mut world, &mines);
        world.advance_day().unwrap();
    }
    move_yards(&mut world, &mines);
    (world, mines)
}

fn move_yards(world: &mut World, mines: &[u64]) {
    world
        .with_region(3, |_, industry, _| {
            for id in mines {
                if industry.mine_yard(*id).is_some() || industry.mine_seam_yard(*id).is_some() {
                    industry.move_mine_yard_to_depot(*id)?;
                }
            }
            Ok(())
        })
        .unwrap();
}

fn furnace_input(limestone: u32, stove: bool, blast_c: Option<u32>) -> FurnaceInput {
    FurnaceInput {
        fuel: FurnaceFuel::Coke,
        limestone_kg_per_t: limestone,
        stove,
        blast_c,
    }
}

fn build_furnace(world: &mut World, ore_g: u64, input: FurnaceInput) -> u64 {
    let at = site(world);
    world
        .build_works(3, WorksKind::BlastFurnace, at, ore_g, None, Some(input))
        .unwrap()
}

#[test]
fn hematite_mines_keep_lots_only() {
    let mut world = planet();
    let ore = world
        .build_mine(3, deposit(&world, Mineral::Hematite), 2_000_000)
        .unwrap();
    let refused = world.with_region(3, |_, industry, _| {
        Ok(industry.set_mine_output(ore, MineOutput::Separated)?)
    });
    assert!(refused.is_err());
    world.advance_day().unwrap();
    let industry = world.region(3).unwrap().industry();
    let yard = industry.mine_yard(ore).unwrap();
    assert_eq!(yard.lot.material, works::ORE_MATERIAL);
    assert!(yard.lot.phase_mol(Species::Hematite) > 0.0);
    audits(&world);
}

#[test]
fn the_blast_furnace_makes_pig_iron_and_keeps_every_element() {
    let e = ElementTable::builtin().unwrap();
    let (mut world, mines) = supplied(3);
    let at = site(&world);
    let quote = world
        .quote_works(
            3,
            WorksKind::BlastFurnace,
            at,
            4_000_000,
            None,
            Some(furnace_input(1000, false, None)),
        )
        .unwrap();
    // The stove's cost is shown, and added only when chosen.
    let stove = quote.stove_silver.unwrap();
    assert!(stove > 0);
    let with_stove = world
        .quote_works(
            3,
            WorksKind::BlastFurnace,
            at,
            4_000_000,
            None,
            Some(furnace_input(1000, true, None)),
        )
        .unwrap();
    assert_eq!(
        with_stove.construction_silver,
        quote.construction_silver + stove
    );
    assert_eq!(with_stove.furnace.unwrap().blast_c, Some(200));
    // Limestone above the form's range, a blast without a stove, a blast
    // beyond the stove: refused.
    for bad in [
        furnace_input(5000, false, None),
        furnace_input(1000, false, Some(300)),
        furnace_input(1000, true, Some(900)),
    ] {
        assert!(matches!(
            world.quote_works(3, WorksKind::BlastFurnace, at, 4_000_000, None, Some(bad)),
            Err(PlanetError::Regional(RegionalError::Works(_)))
        ));
    }
    assert!(world.economy().pig_iron_view(3).unwrap().is_none());
    let id = build_furnace(&mut world, 4_000_000, furnace_input(1000, false, None));
    // The pig iron market starts with the first furnace, at P0, the
    // incumbents at half their capacity.
    let view = world.economy().pig_iron_view(3).unwrap().unwrap();
    assert_eq!(view.marginal_price_per_kg, 6.40);
    assert_eq!(view.incumbent_utilization_previous_day, 0.5);
    for _ in 0..3 {
        move_yards(&mut world, &mines);
        world.advance_day().unwrap();
        audits(&world);
    }
    let industry = world.region(3).unwrap().industry();
    let furnace = &industry.works()[&id];
    assert_eq!(furnace.reason, None, "{:?}", furnace.reason);
    let last = furnace.last.as_ref().unwrap();
    let f = last.furnace.as_ref().unwrap();
    assert!(!f.slag_stiff && !f.heat_short && f.charge_share == 1.0);
    assert!((last.input_kg - 4000.0).abs() < 1e-3);
    assert!(f.pig_iron_kg > 0.0 && f.fuel_kg > 0.0 && f.limestone_kg > 0.0);
    // Cold blast: no stove gas; the top gas leaves at 100 C or more.
    assert_eq!(f.stove_gas_m3, 0.0);
    assert!(f.top_gas_m3 > 0.0 && f.top_gas_k >= 373.15 - 1e-6);
    assert!((f.blast_k - 298.15).abs() < 1e-12);
    let pig = industry.works_store().get(works::PIG_IRON).unwrap();
    let pig_kg = pig.mass_kg(&e).unwrap();
    assert!((pig_kg - 3.0 * f.pig_iron_kg).abs() < 1e-6 * pig_kg);
    let carbon = pig.phase_mol(Species::Carbon) * 0.012_011;
    assert!((carbon / pig_kg - 0.04).abs() < 1e-3);
    assert!(industry.works_item_kg(works::SLAG).unwrap() > 0.0);
    // The record matches the model: fuel per tonne within the model's
    // equilibrium bound and heat balance (reported in MET1d-2.md, not fitted).
    let per_t = f.fuel_kg / f.pig_iron_kg;
    assert!(per_t > 0.5 && per_t < 5.0, "{per_t}");
    // Save, load, the same bytes; the same next day from the loaded save.
    let bytes = world.save_json().unwrap();
    let mut loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    move_yards(&mut world, &mines);
    move_yards(&mut loaded, &mines);
    world.advance_day().unwrap();
    loaded.advance_day().unwrap();
    assert_eq!(world.save_json().unwrap(), loaded.save_json().unwrap());
    audits(&world);
    let _ = blast_furnace::data().unwrap();
}

#[test]
fn pig_iron_sells_by_weight_against_the_incumbents() {
    let (mut world, mines) = supplied(3);
    build_furnace(&mut world, 4_000_000, furnace_input(1000, false, None));
    for _ in 0..2 {
        move_yards(&mut world, &mines);
        world.advance_day().unwrap();
    }
    let kg = world.region(3).unwrap().industry().pig_iron_kg().unwrap();
    assert!(kg > 0.0);
    let view = world.economy().pig_iron_view(3).unwrap().unwrap();
    let quote = world.quote_pig_iron(3).unwrap();
    assert_eq!(quote.component, "pig_iron");
    assert_eq!(quote.mass_kg.value, kg);
    // Selling lowers the price within the lot: the mean is below P0.
    assert!(quote.demand_price_coefficient < 1.0 && quote.demand_price_coefficient > 0.0);
    assert_eq!(
        quote.amount,
        (6.40 * kg * quote.demand_price_coefficient).floor() as u64
    );
    let funds_before = world.economy().funds();
    let sale = world.sell_pig_iron(3).unwrap();
    assert_eq!(sale.quote, quote);
    let industry = world.region(3).unwrap().industry();
    assert_eq!(industry.pig_iron_kg().unwrap(), 0.0);
    assert!(!industry.works_account().sold.is_empty());
    audits(&world);
    let after = world.economy().pig_iron_view(3).unwrap().unwrap();
    assert_eq!(after.supplied_today_kg, kg);
    assert_eq!(after.consumed_kg, view.consumed_kg + kg);
    assert!(after.marginal_price_per_kg < view.marginal_price_per_kg);
    assert!(world.economy().funds() >= funds_before);
    // Nothing left to sell.
    assert!(world.sell_pig_iron(3).is_err());
    // Next day the price is back at P0; the incumbents ran less yesterday.
    move_yards(&mut world, &mines);
    world.advance_day().unwrap();
    let next = world.economy().pig_iron_view(3).unwrap().unwrap();
    assert_eq!(next.supplied_today_kg, 0.0);
    assert!(next.incumbent_utilization_previous_day < 0.5);
    assert!(
        (next.incumbent_supply_previous_day_kg
            - next.incumbent_utilization_previous_day * next.incumbent_capacity_kg_per_day)
            .abs()
            < 1e-9
    );
    // The buyers' demand of the day before: the incumbents and the sale.
    let bytes = world.save_json().unwrap();
    assert_eq!(
        World::load_json(&bytes).unwrap().save_json().unwrap(),
        bytes
    );
}

#[test]
fn missing_inputs_stiff_slag_and_the_hold_up() {
    let mut world = planet();
    let at = site(&world);
    let id = build_furnace(&mut world, 2_000_000, furnace_input(0, false, None));
    world.advance_day().unwrap();
    let reason = |w: &World| w.region(3).unwrap().industry().works()[&id].reason;
    assert_eq!(reason(&world), Some(WorksReason::NoOre));
    // Pyrite ore only: iron the model cannot take.
    let pyrite = world
        .build_mine(3, deposit(&world, Mineral::Pyrite), 2_000_000)
        .unwrap();
    world
        .with_region(3, |_, industry, _| {
            industry.set_mine_output(pyrite, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    world.advance_day().unwrap();
    move_yards(&mut world, &[pyrite]);
    world.advance_day().unwrap();
    assert_eq!(reason(&world), Some(WorksReason::OreOutOfRange));
    // Hematite now, no coke: no fuel.
    let ore = world
        .build_mine(3, deposit(&world, Mineral::Hematite), 6_000_000)
        .unwrap();
    world.advance_day().unwrap();
    move_yards(&mut world, &[ore]);
    world.advance_day().unwrap();
    assert_eq!(reason(&world), Some(WorksReason::NoFuel));
    // Coke: the furnace runs without limestone, its acid slag does not flow.
    let coal = world
        .build_mine(3, deposit(&world, Mineral::Coal), 12_000_000)
        .unwrap();
    world
        .with_region(3, |_, industry, _| {
            industry.set_mine_output(coal, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    world
        .build_works(3, WorksKind::CokeOvens, at, 10_000_000, None, None)
        .unwrap();
    let mines = [ore, coal];
    for _ in 0..3 {
        move_yards(&mut world, &mines);
        world.advance_day().unwrap();
    }
    audits(&world);
    let industry = world.region(3).unwrap().industry();
    let w = &industry.works()[&id];
    assert_eq!(w.reason, None);
    let f = w.last.as_ref().unwrap().furnace.as_ref().unwrap();
    // MET1d-2b: the acid slag lies outside the measured liquidus (the
    // tridymite side): treated as not flowing, with its own state.
    assert!(f.slag_out_of_range && !f.slag_stiff && f.liquidus_k.is_none());
    assert_eq!(f.hearth_k, Some(1600.0));
    assert!((f.charge_share - 0.5).abs() < 1e-12);
    assert!((w.last.as_ref().unwrap().input_kg - 1000.0).abs() < 1e-3);
    let held = w
        .furnace
        .as_ref()
        .unwrap()
        .hold_up
        .as_ref()
        .unwrap()
        .clone();
    assert_eq!(industry.works_item_kg(works::SLAG).unwrap(), 0.0);
    // Limestone asked for but none in the warehouse.
    world
        .set_furnace(3, id, FurnaceFuel::Coke, 1000, None)
        .unwrap();
    move_yards(&mut world, &mines);
    world.advance_day().unwrap();
    assert_eq!(reason(&world), Some(WorksReason::NoLimestone));
    // Limestone in: the slag flows and the hearth's slag is tapped with it.
    // MET1d-2b: the day's slag is judged with the acid slag held in the
    // hearth, so the first day takes more limestone (the form's maximum).
    world
        .set_furnace(3, id, FurnaceFuel::Coke, 2000, None)
        .unwrap();
    let lime = world
        .build_mine(3, deposit(&world, Mineral::Limestone), 12_000_000)
        .unwrap();
    world
        .with_region(3, |_, industry, _| {
            industry.set_mine_output(lime, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    world.advance_day().unwrap();
    move_yards(&mut world, &[ore, coal, lime]);
    world.advance_day().unwrap();
    audits(&world);
    let industry = world.region(3).unwrap().industry();
    let w = &industry.works()[&id];
    assert_eq!(w.reason, None);
    let last = w.last.as_ref().unwrap();
    let f = last.furnace.as_ref().unwrap();
    assert!(!f.slag_stiff && !f.slag_out_of_range);
    // The hearth follows the slag judged with the hearth's held slag.
    let liquidus = f.liquidus_k.unwrap();
    assert!(f.hearth_k.unwrap() >= 1600.0 && liquidus <= 1800.0);
    assert!(w.furnace.as_ref().unwrap().hold_up.is_none());
    let e = ElementTable::builtin().unwrap();
    let tapped = last.outputs_kg[works::SLAG];
    assert!((tapped - f.slag_made_kg - held.mass_kg(&e).unwrap()).abs() < 1e-6 * tapped);
    // A stiff day again, then the furnace is removed: the hearth's slag goes
    // to the warehouse.
    world
        .set_furnace(3, id, FurnaceFuel::Coke, 0, None)
        .unwrap();
    move_yards(&mut world, &[ore, coal, lime]);
    world.advance_day().unwrap();
    let slag_before = world
        .region(3)
        .unwrap()
        .industry()
        .works_item_kg(works::SLAG)
        .unwrap();
    let hold = world.region(3).unwrap().industry().works()[&id]
        .furnace
        .as_ref()
        .unwrap()
        .hold_up
        .as_ref()
        .unwrap()
        .mass_kg(&e)
        .unwrap();
    world.remove_works(3, id).unwrap();
    let slag_after = world
        .region(3)
        .unwrap()
        .industry()
        .works_item_kg(works::SLAG)
        .unwrap();
    assert!((slag_after - slag_before - hold).abs() < 1e-6 * slag_after);
    audits(&world);
}

#[test]
fn a_stove_heats_the_blast_and_saves_fuel_by_the_balance() {
    let (mut world, mines) = supplied(4);
    let id = build_furnace(&mut world, 3_000_000, furnace_input(1000, false, None));
    move_yards(&mut world, &mines);
    world.advance_day().unwrap();
    let per_t = |w: &World| {
        let f = w.region(3).unwrap().industry().works()[&id]
            .last
            .as_ref()
            .unwrap()
            .furnace
            .clone()
            .unwrap();
        (f.fuel_kg / f.pig_iron_kg, f)
    };
    let (cold, _) = per_t(&world);
    // A blast temperature needs a stove.
    assert!(matches!(
        world.set_furnace(3, id, FurnaceFuel::Coke, 1000, Some(500)),
        Err(PlanetError::Regional(RegionalError::Works(
            WorksRefusal::InvalidBlast
        )))
    ));
    let funds = world.economy().funds();
    let cost = world.add_stove(3, id).unwrap();
    assert!(cost > 0 && world.economy().funds() == funds - cost);
    assert!(world.add_stove(3, id).is_err(), "one stove");
    world
        .set_furnace(3, id, FurnaceFuel::Coke, 1000, Some(600))
        .unwrap();
    move_yards(&mut world, &mines);
    world.advance_day().unwrap();
    audits(&world);
    let (hot, f) = per_t(&world);
    assert!((f.blast_k - 873.15).abs() < 1e-9);
    assert!(f.stove_gas_m3 > 0.0 && f.stove_gas_m3 < f.top_gas_m3);
    // The fuel per tonne does not rise with a hotter blast; it falls unless
    // the preheating zone sets the fuel.
    assert!(hot <= cold * (1.0 + 1e-9), "{hot} vs {cold}");
    let bytes = world.save_json().unwrap();
    assert_eq!(
        World::load_json(&bytes).unwrap().save_json().unwrap(),
        bytes
    );
}

// ---------------------------------------------------------------- MET1d-2b

/// MET1d-2b (SLAG1a decision 3): a new world's region 3 ironstone has 12 %
/// of its quartz gangue as kaolinite (whole grams, the remainder in the
/// quartz); an old save keeps the deposit it saved, and its ore stays
/// clay-free.
#[test]
fn new_ironstone_carries_clay_and_an_old_save_keeps_its_deposit() {
    use chemifacta_world::{Grams, Substance};
    let world = planet();
    let truth = world.region(3).unwrap().region().truth().clone();
    let d = truth
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::Hematite)
        .unwrap();
    for stock in [&d.initial_stock, &d.stock] {
        let (q, k) = (
            stock.amount(Substance::SiO2).0,
            stock.amount(Substance::Kaolinite).0,
        );
        assert!(k > 0);
        assert_eq!(k, (q + k) * 120_000 / 1_000_000);
        let fe = stock.amount(Substance::Fe2O3).0;
        let grade = fe as f64 / (fe + q + k) as f64;
        assert!((0.35..=0.60).contains(&grade), "{grade}");
    }
    // An old save: the same deposit as MET1d-2 generated it (all quartz).
    let mut v: serde_json::Value = serde_json::from_slice(&world.save_json().unwrap()).unwrap();
    let mut edited = 0;
    fn visit(v: &mut serde_json::Value, edited: &mut u32) {
        match v {
            serde_json::Value::Object(map) => {
                if map.get("mineral").and_then(|m| m.as_str()) == Some("Hematite") {
                    for key in ["stock", "initial_stock"] {
                        let s = map[key].as_object_mut().unwrap();
                        let k = s.remove("Kaolinite").unwrap().as_u64().unwrap();
                        let q = s["SiO2"].as_u64().unwrap();
                        s.insert("SiO2".into(), (q + k).into());
                    }
                    *edited += 1;
                }
                for x in map.values_mut() {
                    visit(x, edited);
                }
            }
            serde_json::Value::Array(xs) => xs.iter_mut().for_each(|x| visit(x, edited)),
            _ => {}
        }
    }
    visit(&mut v, &mut edited);
    assert!(edited >= 1);
    let old_bytes = serde_json::to_vec(&v).unwrap();
    let mut old = World::load_json(&old_bytes).unwrap();
    let saved = old.save_json().unwrap();
    assert_eq!(
        World::load_json(&saved).unwrap().save_json().unwrap(),
        saved
    );
    let od = old.region(3).unwrap().region().truth().deposits()[d.id.0 as usize - 1].clone();
    assert_eq!(od.initial_stock.amount(Substance::Kaolinite), Grams(0));
    assert_eq!(
        od.initial_stock.total().unwrap(),
        d.initial_stock.total().unwrap()
    );
    // Its ore lots are clay-free; the new world's carry the clay.
    let mine = old.build_mine(3, od.id, 2_000_000).unwrap();
    old.advance_day().unwrap();
    let lot = &old
        .region(3)
        .unwrap()
        .industry()
        .mine_yard(mine)
        .unwrap()
        .lot;
    assert_eq!(lot.phase_mol(Species::Kaolinite), 0.0);
    let mut new = world.clone();
    let mine = new.build_mine(3, d.id, 2_000_000).unwrap();
    new.advance_day().unwrap();
    let lot = &new
        .region(3)
        .unwrap()
        .industry()
        .mine_yard(mine)
        .unwrap()
        .lot;
    assert!(lot.phase_mol(Species::Kaolinite) > 0.0);
}

/// MET1d-2b: region 3's coal and coke carry the ash analyses (the main
/// seam the provisional stand-in, the pyritic seam its COALQUAL row); the
/// furnace's slag gets the ash's alumina; the slag judged by the liquidus.
#[test]
fn coal_and_coke_carry_their_ash_into_the_slag() {
    let (mut world, mines) = supplied(3);
    let industry = world.region(3).unwrap().industry();
    let coal = mines[2];
    let seams = &industry.depot_seam_lots()[&coal];
    let main = &seams["main"].lot;
    let a = main.ash_analysis.as_ref().unwrap();
    assert!(a.proxy && a.sample == "usbm-b510-390");
    assert!(
        main.unresolved_kg()
            .contains_key("material.coal_ash_remainder")
    );
    let pyritic = &seams["pyritic_bench"].lot;
    assert!(!pyritic.ash_analysis.as_ref().unwrap().proxy);
    let coke = &industry.works_store()[works::COKE];
    let has = |lot: &chemifacta_core::metallurgy::lot::Lot, f: &str| {
        lot.components.iter().any(|c| {
            matches!(c, chemifacta_core::metallurgy::lot::Component::Chemical { formula, .. } if formula == f)
        })
    };
    assert!(has(coke, "Al2O3") && has(coke, "SiO2"));
    audits(&world);
    let id = build_furnace(&mut world, 4_000_000, furnace_input(1000, false, None));
    for _ in 0..2 {
        move_yards(&mut world, &mines);
        world.advance_day().unwrap();
    }
    audits(&world);
    let industry = world.region(3).unwrap().industry();
    let w = &industry.works()[&id];
    let f = w.last.as_ref().unwrap().furnace.as_ref().unwrap();
    assert!(!f.slag_stiff && !f.slag_out_of_range, "{f:?}");
    let liquidus = f.liquidus_k.unwrap();
    // A CaO-SiO2-like slag (little alumina): above 1600 K, so the hearth is
    // its liquidus.
    assert!(liquidus > 1600.0 && liquidus < 1800.0, "{liquidus}");
    assert!((f.hearth_k.unwrap() - liquidus).abs() < 30.0);
    let slag = &industry.works_store()[works::SLAG];
    assert!(slag.phase_mol(Species::Corundum) > 0.0);
}

/// MET1d-2b 「スラグを処分する（%s 銀）」: paid at the solid-waste price,
/// the slag is released on the ground at the warehouse, refused when there
/// is none; the hearth's slag is not touched; save and load.
#[test]
fn slag_disposal_pays_and_releases_the_warehouse_slag() {
    let (mut world, mines) = supplied(3);
    let id = build_furnace(&mut world, 4_000_000, furnace_input(1000, false, None));
    assert!(world.dispose_works_slag(3).is_err(), "no slag yet");
    for _ in 0..2 {
        move_yards(&mut world, &mines);
        world.advance_day().unwrap();
    }
    let industry = world.region(3).unwrap().industry();
    let kg = industry.works_item_kg(works::SLAG).unwrap();
    assert!(kg > 0.0);
    let cost = industry.slag_disposal_silver().unwrap();
    assert_eq!(cost, (kg * 0.015).ceil() as u64);
    let funds = world.economy().funds();
    assert_eq!(world.dispose_works_slag(3).unwrap(), cost);
    assert_eq!(world.economy().funds(), funds - cost);
    let industry = world.region(3).unwrap().industry();
    assert_eq!(industry.works_item_kg(works::SLAG).unwrap(), 0.0);
    assert!(industry.works_released().contains_key("0:disposal-slag"));
    assert!(industry.works().contains_key(&id));
    audits(&world);
    assert!(matches!(
        world.dispose_works_slag(3),
        Err(PlanetError::Regional(RegionalError::Works(
            WorksRefusal::NoSlag
        )))
    ));
    let bytes = world.save_json().unwrap();
    let mut loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    world.advance_day().unwrap();
    loaded.advance_day().unwrap();
    assert_eq!(loaded.save_json().unwrap(), world.save_json().unwrap());
    audits(&world);
}
