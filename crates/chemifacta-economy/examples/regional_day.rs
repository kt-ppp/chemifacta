//! BAL2 explicit fully-surveyed benchmark fixture; never a player initialization.
//! Run: regional_day [count] [snapshot dir] [legacy]. With `legacy` (BAL3) the
//! economy is a legacy archive and the snapshot is written by the pre-W4
//! writers (M10 world version 2, environment version 2, economy schema 2):
//! the formats of `chemifacta-economy/tests/fixtures/perf1`.
//!
//! PERF3: `REGIONAL_DAY_RECOVERY=r1|r2|r3d|r2:p<N>` builds the works with
//! physical ammonia recovery instead of the scalar default (r1: the
//! `RecoveryConditions` default, 2 sieve stages; r2: packing 4 m / 4 m, lime
//! 1.1, 100 C, steam 0.3, the R2 best case at factor 1; r3d: r2 with 5
//! pre-heater trays, as measured in docs/perf/PERF3a.md 1.2). Unset: unchanged.
//! `REGIONAL_DAY_DAYS=<n>` measures n days instead of 10; the output counts
//! the measured days on which any works re-solved its daily recipe, and the
//! mean `advance_day` of those days and of the other days (PERF3c).
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{FactorySize, RegionalIndustry},
};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::Region;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // LEDGER1b: opt-in startup preload; excluded from the daily timer.
    if std::env::var_os("REGIONAL_DAY_LEDGER_PRELOAD").is_some() {
        let _ = chemifacta_core::ledger::Ledger::builtin()?;
    }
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
    let recovery = std::env::var("REGIONAL_DAY_RECOVERY").ok();
    if count > 1 || recovery.is_some() {
        economy.credit(LedgerCategory::Sale, 100_000_000, "BAL2 benchmark capital")?;
    }
    let settings = recovery_settings(recovery.as_deref())?;
    let build_started = std::time::Instant::now();
    for _ in 0..count {
        engine.build_scaled(
            &mut region,
            node,
            SodaRoute::Solvay,
            settings.clone(),
            FactorySize::Pilot,
            if count > 1 { 0.1 } else { 1.0 },
            &mut economy,
        )?;
    }
    let works = std::env::var_os("REGIONAL_DAY_WORKS").is_some();
    if works {
        use chemifacta_economy::regional::works::WorksKind;
        let cell = region
            .forest_cells()?
            .into_iter()
            .max_by_key(|c| (c.capacity_g, c.cell))
            .ok_or("forest")?
            .cell;
        let at = region
            .truth()
            .terrain()
            .position(cell)
            .ok_or("forest cell")?;
        for (kind, grams, temperature) in [
            (WorksKind::LoggingCamp, 2_000_000, None),
            (WorksKind::CharcoalKiln, 1_000_000, Some(400)),
            (WorksKind::CokeOvens, 1_000_000, None),
        ] {
            engine.build_works_in(
                &region,
                kind,
                at,
                grams,
                temperature,
                None,
                None,
                &mut economy,
                chemifacta_economy::LedgerRegion::HOME,
            )?;
        }
    }
    let build_ms = build_started.elapsed().as_secs_f64() * 1000.0;
    for _ in 0..3 {
        engine.advance_day(&mut region, &mut economy)?;
    }
    let days: u32 = std::env::var("REGIONAL_DAY_DAYS")
        .ok()
        .map(|d| d.parse())
        .transpose()?
        .unwrap_or(10);
    let recipe = |engine: &RegionalIndustry| {
        engine
            .factories()
            .values()
            .map(|f| {
                (
                    f.product_kg_per_day.to_bits(),
                    f.feeds
                        .iter()
                        .map(|p| p.daily_stock.clone())
                        .collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>()
    };
    let mut resolved_days = 0;
    // PERF3c: the days with a re-solved recipe and the other days, apart.
    let (mut resolve_ms, mut steady_ms) = (0.0, 0.0);
    let started = std::time::Instant::now();
    let mut produced = 0;
    for _ in 0..days {
        let before = recipe(&engine);
        let day_started = std::time::Instant::now();
        let report = engine.advance_day(&mut region, &mut economy)?;
        let day_ms = day_started.elapsed().as_secs_f64() * 1000.0;
        let resolved = recipe(&engine) != before;
        resolved_days += usize::from(resolved);
        if resolved {
            resolve_ms += day_ms;
        } else {
            steady_ms += day_ms;
        }
        if report.produced.len() < count {
            eprintln!("day {}: {:?}", report.day, report.factories);
        }
        produced += report.produced.len();
    }
    let mean = started.elapsed().as_secs_f64() * 1000.0 / f64::from(days);
    let balanced = engine.conservation_audit(&region)?.balanced;

    println!(
        "BAL2_PERF_JSON={}",
        serde_json::json!({"platform":format!("{} {}",std::env::consts::OS,std::env::consts::ARCH),"factories":count,"capacity_factor":if count>1 {0.1}else{1.0},"terrain_side":region.truth().terrain().side(),"warmup_days":3,"measured_days":days,"produced_factory_days":produced,"mean_ms":mean,"build_ms":build_ms,"resolved_days":resolved_days,"resolve_day_ms":if resolved_days > 0 {resolve_ms / resolved_days as f64} else {0.0},"steady_day_ms":steady_ms / (f64::from(days) - resolved_days as f64).max(1.0),"recovery":recovery.as_deref().unwrap_or("scalar"),"works":works,"works_balanced":engine.works_audit()?.balanced,"conservation_balanced":balanced})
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
    assert!(engine.works_audit()?.balanced);
    Ok(())
}

/// PERF3: the works' soda settings for `REGIONAL_DAY_RECOVERY` (module doc).
fn recovery_settings(recovery: Option<&str>) -> Result<SodaSettings, Box<dyn std::error::Error>> {
    let mut settings = SodaSettings::default();
    let Some(recovery) = recovery else {
        return Ok(settings);
    };
    let (base, trays) = match recovery {
        "r3d" => ("r2", Some(5)),
        r => match r.split_once(":p") {
            Some((b, t)) => (b, Some(t.parse::<u32>()?)),
            None => (r, None),
        },
    };
    let mut conditions: chemifacta_core::ammonia_recovery::RecoveryConditions = match base {
        "r1" => Default::default(),
        "r2" => {
            let packed = serde_json::json!({"Packed": {"height_m": 4.0}});
            serde_json::from_value(serde_json::json!({
                "lime_stoichiometric_ratio": 1.1, "temperature_k": 373.15, "stages": 0,
                "stage_efficiency": 0.65, "steam_ratio_kg_per_kg_water": 0.3,
                "contact_time_s": 1800.0, "contactor": packed,
                "absorber": {"temperature_k": 298.15, "stages": 0, "stage_efficiency": 0.9,
                    "water_ratio_kg_per_kg_feed_water": 1.0, "contactor": packed}
            }))?
        }
        other => return Err(format!("unknown REGIONAL_DAY_RECOVERY {other}").into()),
    };
    if let Some(trays) = trays {
        conditions.preheater_stages = trays;
    }
    settings.ammonia_recovery_conditions = Some(conditions);
    Ok(settings)
}
