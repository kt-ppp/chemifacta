//! BAL2 explicit fully-surveyed benchmark fixture; never a player initialization.
//! Run: regional_day [count] [snapshot dir] [legacy]. With `legacy` (BAL3) the
//! economy is a legacy archive and the snapshot is written by the pre-W4
//! writers (M10 world version 2, environment version 2, economy schema 2):
//! the formats of `chemifacta-economy/tests/fixtures/perf1`.
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{FactorySize, RegionalIndustry},
};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::Region;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let count: usize = args.get(1).map(|s| s.parse()).transpose()?.unwrap_or(1);
    let mut region = Region::generate(0x4348454d)?;
    for report in fully_surveyed_knowledge(&region)?.reports() {
        region.apply_survey(report.clone())?;
    }
    let mut engine = RegionalIndustry::new(&mut region)?;
    let topology = PublicScenario::build(&region, region.knowledge())?;
    let city = region.truth().cities()[0].position;
    let node = topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .ok_or("city route")?
        .id;
    let legacy = args.get(3).is_some_and(|a| a == "legacy");
    let mut economy = if legacy {
        Economy::new_legacy_archive(12)?
    } else {
        Economy::new(12)?
    };
    economy.borrow("medium")?;
    if count > 1 {
        economy.credit(LedgerCategory::Sale, 100_000_000, "BAL2 benchmark capital")?;
    }
    for _ in 0..count {
        engine.build_scaled(
            &mut region,
            node,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            if count > 1 { 0.1 } else { 1.0 },
            &mut economy,
        )?;
    }
    for _ in 0..3 {
        engine.advance_day(&mut region, &mut economy)?;
    }
    let days = 10u32;
    let started = std::time::Instant::now();
    let mut produced = 0;
    for _ in 0..days {
        produced += engine
            .advance_day(&mut region, &mut economy)?
            .produced
            .len();
    }
    let mean = started.elapsed().as_secs_f64() * 1000.0 / f64::from(days);
    let balanced = engine.conservation_audit(&region)?.balanced;
    println!(
        "BAL2_PERF_JSON={}",
        serde_json::json!({"platform":format!("{} {}",std::env::consts::OS,std::env::consts::ARCH),"factories":count,"capacity_factor":if count>1 {0.1}else{1.0},"terrain_side":region.truth().terrain().side(),"warmup_days":3,"measured_days":days,"produced_factory_days":produced,"mean_ms":mean,"conservation_balanced":balanced})
    );
    if let Some(dir) = args.get(2) {
        std::fs::create_dir_all(dir)?;
        let (world, runtime) = if legacy {
            (region.save_json_legacy()?, engine.save_json_legacy()?)
        } else {
            (region.save_json()?, engine.save_json()?)
        };
        std::fs::write(format!("{dir}/world-{count}.json"), world)?;
        std::fs::write(format!("{dir}/runtime-{count}.json"), runtime)?;
        std::fs::write(
            format!("{dir}/economy-{count}.json"),
            serde_json::to_vec(&economy)?,
        )?;
    }
    assert_eq!(
        produced,
        count * days as usize,
        "stopped factories cannot count as a fast benchmark"
    );
    assert!(balanced);
    Ok(())
}
