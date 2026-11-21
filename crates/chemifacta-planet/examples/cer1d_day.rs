//! CER1d day timing (docs/process/CER1d.md): a planet with region 2
//! (factory site, fully surveyed, a limestone and a coal mine keeping their
//! ore as lots in the warehouse) advanced for `days` days, without and with
//! a lime kiln (4 t of limestone a day, coal) and a glassworks (0.5 t of
//! batch a day, coal; it waits for sand, which region 2 lacks). Run:
//! cer1d_day [days] [kilns|plain]. Prints the mean planet day (ms) and the
//! audits.
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{
        mine::MineOutput,
        works::{GlassInput, KilnForm, KilnFuel, WorksKind},
    },
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_world::Mineral;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let days: u32 = args.get(1).map(|s| s.parse()).transpose()?.unwrap_or(10);
    let kilns = args.get(2).is_none_or(|a| a == "kilns");
    let mut economy = Economy::new(12)?;
    economy.credit(LedgerCategory::Sale, 200_000_000, "CER1d timing capital")?;
    let mut world = World::new(PlanetConfig::bundled()?, 0x4348_454d, economy)?;
    world.send_expedition(2)?;
    while world.knowledge().region(2)?.report.is_none() {
        world.advance_day()?;
    }
    world.establish(2, BaseKind::FactorySite)?;
    let fresh = world.config().generate_region(world.seed(), 2)?;
    let knowledge = fully_surveyed_knowledge(&fresh)?;
    world.with_region(2, |r, industry, _| {
        for report in knowledge.reports() {
            industry.apply_survey(r, report.clone())?;
        }
        Ok(())
    })?;
    let deposit = |world: &World, mineral: Mineral| {
        world
            .region(2)
            .ok()
            .and_then(|s| {
                s.region()
                    .truth()
                    .deposits()
                    .iter()
                    .find(|d| d.mineral == mineral)
                    .map(|d| (d.id, d.position))
            })
            .ok_or("deposit")
    };
    let (lime_id, lime_at) = deposit(&world, Mineral::Limestone)?;
    let (coal_id, _) = deposit(&world, Mineral::Coal)?;
    let mut mines = Vec::new();
    for (id, grams) in [(lime_id, 6_000_000), (coal_id, 4_000_000)] {
        let mine = world.build_mine(2, id, grams)?;
        world.with_region(2, |_, industry, _| {
            industry.set_mine_output(mine, MineOutput::Lots)?;
            Ok(())
        })?;
        mines.push(mine);
    }
    if kilns {
        world.build_kiln_works(
            2,
            WorksKind::LimeKiln,
            lime_at,
            4_000_000,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Coal)),
        )?;
        let city = world.region(2)?.region().truth().cities()[0].position;
        world.build_kiln_works(
            2,
            WorksKind::Glassworks,
            city,
            500_000,
            None,
            None,
            Some(KilnForm::Glass(GlassInput {
                sand_kg_per_t: 620,
                soda_ash_kg_per_t: 190,
                limestone_kg_per_t: 190,
                cullet_kg_per_t: 0,
                fuel: KilnFuel::Coal,
            })),
        )?;
    }
    // Warm-up: three days, the yards moved to the warehouse each day.
    let mut timed = 0.0;
    for day in 0..3 + days {
        world.with_region(2, |_, industry, _| {
            for id in &mines {
                let _ = industry.move_mine_yard_to_depot(*id);
            }
            Ok(())
        })?;
        let started = std::time::Instant::now();
        world.advance_day()?;
        if day >= 3 {
            timed += started.elapsed().as_secs_f64() * 1000.0;
        }
    }
    let industry = world.region(2)?.industry();
    println!(
        "CER1D_DAY kilns={kilns} days={days} mean_ms={:.3} quicklime_kg={:.1} conservation={} works_account={}",
        timed / f64::from(days),
        industry.works_item_kg(chemifacta_economy::regional::works::QUICKLIME)?,
        world.conservation_audit()?.balanced,
        industry.works_audit()?.balanced,
    );
    Ok(())
}
