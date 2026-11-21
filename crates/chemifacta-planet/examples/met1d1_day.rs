//! MET1d-1 day timing (docs/process/MET1d-1.md): a planet with region 3
//! (factory site, fully surveyed, a coal mine keeping its coal seam by seam
//! in the warehouse) advanced for `days` days, without and with a logging
//! camp (2 t a day), a charcoal kiln (1 t a day, 400 C) and coke ovens (1 t
//! a day of B510 coal No. 390). Run: met1d1_day [days] [works|plain].
//! Prints the mean planet day (ms) and the audits.
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{mine::MineOutput, works::WorksKind},
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_world::Mineral;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let days: u32 = args.get(1).map(|s| s.parse()).transpose()?.unwrap_or(10);
    let works = args.get(2).is_none_or(|a| a == "works");
    let mut economy = Economy::new(12)?;
    economy.credit(LedgerCategory::Sale, 200_000_000, "MET1d-1 timing capital")?;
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
    let coal = world
        .region(3)?
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::Coal)
        .ok_or("coal")?
        .id;
    let mine = world.build_mine(3, coal, 3_000_000)?;
    world.with_region(3, |_, industry, _| {
        industry.set_mine_output(mine, MineOutput::Lots)?;
        Ok(())
    })?;
    if works {
        let region = world.region(3)?.region();
        let cell = region
            .forest_cells()?
            .into_iter()
            .max_by_key(|c| (c.capacity_g, c.cell))
            .ok_or("forest")?
            .cell;
        let at = region.truth().terrain().position(cell).ok_or("cell")?;
        world.build_works(3, WorksKind::LoggingCamp, at, 2_000_000, None, None)?;
        world.build_works(3, WorksKind::CharcoalKiln, at, 1_000_000, Some(400), None)?;
        world.build_works(3, WorksKind::CokeOvens, at, 1_000_000, None, None)?;
    }
    // Warm-up: three days, the yard moved to the warehouse each day.
    let mut timed = 0.0;
    for day in 0..3 + days {
        world.with_region(3, |_, industry, _| {
            let _ = industry.move_mine_yard_to_depot(mine);
            Ok(())
        })?;
        let started = std::time::Instant::now();
        world.advance_day()?;
        if day >= 3 {
            timed += started.elapsed().as_secs_f64() * 1000.0;
        }
    }
    let industry = world.region(3)?.industry();
    println!(
        "MET1D1_DAY works={works} days={days} mean_ms={:.3} coke_kg={:.1} conservation={} works_account={}",
        timed / f64::from(days),
        industry.works_item_kg(chemifacta_economy::regional::works::COKE)?,
        world.conservation_audit()?.balanced,
        industry.works_audit()?.balanced,
    );
    Ok(())
}
