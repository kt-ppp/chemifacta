//! MET1d-2 day timing (docs/process/MET1d-2.md): a planet with region 3
//! (factory site, fully surveyed) whose hematite, limestone and coal mines
//! keep lots that are moved to the warehouse each day, coke ovens (10 t of
//! coal a day), and with or without a blast furnace (4 t of ore a day, coke,
//! 1 t of limestone a tonne of ore, cold blast). Run:
//! met1d2_day [days] [furnace|plain]. Prints the mean planet day (ms), the
//! pig iron made and the audits.
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{
        mine::MineOutput,
        works::{FurnaceFuel, FurnaceInput, PIG_IRON, WorksKind},
    },
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_world::Mineral;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let days: u32 = args.get(1).map(|s| s.parse()).transpose()?.unwrap_or(10);
    let furnace = args.get(2).is_none_or(|a| a == "furnace");
    let mut economy = Economy::new(12)?;
    economy.credit(LedgerCategory::Sale, 500_000_000, "MET1d-2 timing capital")?;
    let mut world = World::new(PlanetConfig::bundled()?, 0x4348_454d, economy)?;
    world.send_expedition(3)?;
    while world.knowledge().region(3)?.report.is_none() {
        world.advance_day()?;
    }
    world.establish(3, BaseKind::FactorySite)?;
    let fresh = world.config().generate_region(world.seed(), 3)?;
    let knowledge = fully_surveyed_knowledge(&fresh)?;
    world.with_region(3, |r, industry, _| {
        for report in knowledge.reports() {
            industry.apply_survey(r, report.clone())?;
        }
        Ok(())
    })?;
    let deposit =
        |world: &World, mineral: Mineral| -> std::result::Result<_, Box<dyn std::error::Error>> {
            Ok(world
                .region(3)?
                .region()
                .truth()
                .deposits()
                .iter()
                .find(|d| d.mineral == mineral)
                .ok_or("deposit")?
                .id)
        };
    let mut mines = Vec::new();
    for mineral in [Mineral::Hematite, Mineral::Limestone, Mineral::Coal] {
        let id = world.build_mine(3, deposit(&world, mineral)?, 12_000_000)?;
        if mineral != Mineral::Hematite {
            world.with_region(3, |_, industry, _| {
                industry.set_mine_output(id, MineOutput::Lots)?;
                Ok(())
            })?;
        }
        mines.push(id);
    }
    let at = world.region(3)?.region().truth().cities()[0].position;
    world.build_works(3, WorksKind::CokeOvens, at, 10_000_000, None, None)?;
    if furnace {
        world.build_works(
            3,
            WorksKind::BlastFurnace,
            at,
            4_000_000,
            None,
            Some(FurnaceInput {
                fuel: FurnaceFuel::Coke,
                limestone_kg_per_t: 1000,
                stove: false,
                blast_c: None,
            }),
        )?;
    }
    // Warm-up: three days, the yards moved to the warehouse each day.
    let mut timed = 0.0;
    for day in 0..3 + days {
        world.with_region(3, |_, industry, _| {
            for id in &mines {
                if industry.mine_yard(*id).is_some() || industry.mine_seam_yard(*id).is_some() {
                    industry.move_mine_yard_to_depot(*id)?;
                }
            }
            Ok(())
        })?;
        let started = std::time::Instant::now();
        world.advance_day()?;
        if day >= 3 {
            timed += started.elapsed().as_secs_f64() * 1000.0;
        }
    }
    let industry = world.region(3)?.industry();
    for w in industry.works().values() {
        if let Some(f) = w.last.as_ref().and_then(|r| r.furnace.as_ref()) {
            println!(
                "MET1D2_FURNACE ore_kg={:.1} pig_kg={:.1} fuel_per_t={:.3} limestone_per_t={:.3} slag_per_t={:.3} top_gas_c={:.0} indirect={:.3} omega={:.3} height_m={:.2} stiff={} short={}",
                w.last.as_ref().map_or(0.0, |r| r.input_kg),
                f.pig_iron_kg,
                f.fuel_kg / f.pig_iron_kg,
                f.limestone_kg / f.pig_iron_kg,
                f.slag_made_kg / f.pig_iron_kg,
                f.top_gas_k - 273.15,
                f.indirect_share,
                f.gas_utilization,
                f.height_m,
                f.slag_stiff,
                f.heat_short,
            );
        }
    }
    if let Some(pig) = industry.works_store().get(PIG_IRON) {
        let e = chemifacta_core::element::ElementTable::builtin()?;
        let kg = pig.mass_kg(&e)?;
        let mol = pig.element_mol(&e)?;
        let share = |el: &str, m: f64| mol.get(el).copied().unwrap_or(0.0) * m / kg * 100.0;
        println!(
            "MET1D2_PIG c_pct={:.2} si_pct={:.2} s_pct={:.3} p_pct={:.3}",
            share("C", 0.012011),
            share("Si", 0.0280855),
            share("S", 0.03206),
            share("P", 0.030974),
        );
    }
    println!(
        "MET1D2_DAY furnace={furnace} days={days} mean_ms={:.3} pig_iron_kg={:.1} conservation={} works_account={}",
        timed / f64::from(days),
        industry.works_item_kg(PIG_IRON)?,
        world.conservation_audit()?.balanced,
        industry.works_audit()?.balanced,
    );
    Ok(())
}
