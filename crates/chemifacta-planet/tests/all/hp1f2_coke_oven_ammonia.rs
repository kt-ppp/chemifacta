//! HP1f-2.1 planet-layer tests:
//! - electrolytic ammonia + cryogenic air separation (`NitrogenSource::AirSeparation`);
//! - coke-oven gas ammonia + cryogenic air separation (`HydrogenSource::CokeOvenGas`);
//! - warehouse outputs (`liquid_ammonia`, `oxygen`, `ethylene_fraction`), returned flue gas;
//! - element conservation, range/source refusals, daily step timing, determinism;
//! - location comparison 「アンモニア（コークス炉ガス）」 favouring coke ovens near coal/river.

use crate::cpu_time::CpuTimer;

use crate::{
    elec2d_works::{audits, item_kg, step, supplies, wet_site, works_of},
    hp1f_coal_ammonia::{
        Chains as CoalChains, coal_supplies, deposit, planet, step as coal_step, wettest,
    },
};
use chemifacta_core::power::Engine;
use chemifacta_economy::regional::{
    RegionalError,
    works::{
        self, AmmoniaLimit, AmmoniaWorksInput, CausticFinish, ChlorAlkaliInput, CompressorDrive,
        HydrogenSource, KilnFuel, NitrogenSource, PowerHouseInput, WorksKind, WorksReason,
        WorksRefusal, power_house::terrain_cell,
    },
};
use chemifacta_planet::*;
use chemifacta_world::{Mineral, Position};

fn refused(error: &PlanetError, why: WorksRefusal) -> bool {
    matches!(error, PlanetError::Regional(RegionalError::Works(r)) if *r == why)
}

#[test]
fn electrolysis_with_air_separation_produces_ammonia_and_liquid_oxygen_deterministically() {
    let (mut world, chains) = supplies();
    let site = wet_site(&world, 2);
    // Larger power house so both the 150-cell hall and cryogenic air sep fit.
    world
        .build_power_house(
            2,
            site,
            PowerHouseInput {
                engine: Engine::Compound,
                rated_kw: 200,
                fuel: KilnFuel::Coal,
            },
        )
        .unwrap();
    let cells = world
        .build_chlor_alkali_works(
            2,
            site,
            ChlorAlkaliInput {
                cells: 150,
                anode: chemifacta_core::electro::chlor_alkali::AnodeMaterial::Magnetite,
                draw_centimol_per_l: 100,
                finish: CausticFinish::Liquor,
            },
        )
        .unwrap();
    world.add_bleach_chamber(2, cells, 200).unwrap();

    let air_input = AmmoniaWorksInput {
        pressure_atm: 200,
        bed_c: 500,
        drive: CompressorDrive::Electric,
        source: HydrogenSource::Electrolysis,
        nitrogen_source: NitrogenSource::AirSeparation,
    };
    // Invalid combination: Coal + AirSeparation must be refused.
    let bad = world
        .quote_ammonia_works(
            2,
            site,
            20_000,
            AmmoniaWorksInput {
                source: HydrogenSource::Coal,
                ..air_input
            },
        )
        .unwrap_err();
    assert!(refused(&bad, WorksRefusal::InvalidAmmoniaConditions));

    let plant = world
        .build_ammonia_works(2, site, 20_000, air_input)
        .unwrap();
    // Changing nitrogen source on an existing works must be refused.
    let err = world
        .set_ammonia_works(
            2,
            plant,
            AmmoniaWorksInput {
                nitrogen_source: NitrogenSource::HydrogenCombustion,
                ..air_input
            },
        )
        .unwrap_err();
    assert!(refused(&err, WorksRefusal::InvalidAmmoniaConditions));

    for _ in 0..8 {
        step(&mut world, &chains);
    }
    let w = works_of(&world, 2, plant);
    let a = w
        .last
        .as_ref()
        .and_then(|r| r.ammonia.as_ref())
        .expect("air-sep ammonia record");
    assert!(a.ammonia_kg > 15.0, "{a:?}");
    assert_eq!(a.burnt_hydrogen_kg, 0.0);
    assert!(a.coke_oven_gas.is_none());
    let air_sep = a.air_separation.as_ref().expect("air separation stats");
    assert!(air_sep.air_kg > 0.0 && air_sep.liquid_oxygen_kg > 0.0 && air_sep.separation_kw > 0.0);
    assert!(item_kg(&world, 2, works::LIQUID_AMMONIA) >= a.ammonia_kg - 1e-3);
    assert!(item_kg(&world, 2, works::OXYGEN) >= air_sep.liquid_oxygen_kg - 1e-3);
    audits(&world);

    // Determinism across save and load.
    let saved = world.save_json().unwrap();
    let mut again = World::load_json(&saved).unwrap();
    assert_eq!(again.save_json().unwrap(), saved);
    for _ in 0..3 {
        step(&mut world, &chains);
        step(&mut again, &chains);
    }
    assert_eq!(again.save_json().unwrap(), world.save_json().unwrap());
}

#[test]
fn coke_oven_gas_ammonia_runs_conserves_elements_and_reports_timings() {
    let (mut world, chains) = coal_supplies();
    let site = wettest(&world, 3).1;

    // Power house at the same terrain cell (separation is always electric).
    world
        .build_power_house(
            3,
            site,
            PowerHouseInput {
                engine: Engine::Compound,
                rated_kw: 200,
                fuel: KilnFuel::Coal,
            },
        )
        .unwrap();

    let oven_nh3_input = AmmoniaWorksInput {
        pressure_atm: 200,
        bed_c: 500,
        drive: CompressorDrive::Electric,
        source: HydrogenSource::CokeOvenGas,
        nitrogen_source: NitrogenSource::AirSeparation,
    };
    // Invalid combination: CokeOvenGas + HydrogenCombustion must be refused.
    let bad = world
        .quote_ammonia_works(
            3,
            site,
            100_000,
            AmmoniaWorksInput {
                nitrogen_source: NitrogenSource::HydrogenCombustion,
                ..oven_nh3_input
            },
        )
        .unwrap_err();
    assert!(refused(&bad, WorksRefusal::InvalidAmmoniaConditions));

    let plant = world
        .build_ammonia_works(3, site, 100_000, oven_nh3_input)
        .unwrap();

    // Without coke ovens in the same terrain cell -> NoCokeOvens.
    coal_step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 3, plant).reason,
        Some(WorksReason::NoCokeOvens)
    );

    // Build coke ovens in the SAME terrain cell (3 t/day coal charge -> ~900 Nm3/day gas > ~415 Nm3 needed).
    let ovens = world
        .build_works(3, WorksKind::CokeOvens, site, 3_000_000, None, None)
        .unwrap();

    let mut full_record = None;
    let mut step_us = Vec::new();
    for _ in 0..10 {
        let t0 = CpuTimer::start();
        coal_step(&mut world, &chains);
        step_us.push(t0.elapsed().as_micros());
        let w = works_of(&world, 3, plant);
        if let Some(last) = &w.last
            && let Some(a) = &last.ammonia
            && a.limit.is_none()
            && w.reason.is_none()
        {
            full_record = Some(a.clone());
            break;
        }
    }
    let record = full_record
        .unwrap_or_else(|| panic!("expected full day: {:?}", works_of(&world, 3, plant)));
    let air_sep = record
        .air_separation
        .as_ref()
        .expect("air separation record");
    let cog = record.coke_oven_gas.as_ref().expect("coke-oven gas record");
    let per_t = 1000.0 / record.ammonia_kg;
    let sep_kwh_per_1000m3 = air_sep.separation_kw * 24.0 / (cog.gas_m3 / 1000.0);
    println!(
        "HP1f-2.1 coke-oven NH3 per t: gas {:.0} m3/t, returned {:.0} m3/t, air {:.0} kg/t, LO2 {:.1} kg/t, ethylene {:.1} kg/t, sep_kw {:.2} ({:.0} kWh/1000m3), synth {:.0} kWh/t, step {:?} us",
        cog.gas_m3 * per_t,
        cog.returned_gas_m3 * per_t,
        air_sep.air_kg * per_t,
        air_sep.liquid_oxygen_kg * per_t,
        cog.ethylene_kg * per_t,
        air_sep.separation_kw,
        sep_kwh_per_1000m3,
        record.electric_kwh * per_t,
        step_us,
    );

    assert!((record.ammonia_kg - 100.0).abs() < 0.5, "{record:?}");
    assert!((3500.0..5000.0).contains(&(cog.gas_m3 * per_t)));
    assert!(cog.returned_gas_m3 > 0.0 && cog.ethylene_kg > 0.0);
    assert!(air_sep.liquid_oxygen_kg > 0.0 && air_sep.separation_kw > 0.0);
    assert!(item_kg(&world, 3, works::LIQUID_AMMONIA) >= record.ammonia_kg - 1e-3);
    assert!(item_kg(&world, 3, works::OXYGEN) >= air_sep.liquid_oxygen_kg - 1e-3);
    assert!(item_kg(&world, 3, works::ETHYLENE_FRACTION) >= cog.ethylene_kg - 1e-3);
    audits(&world);

    // Daily step cost once the templates are cached, against the coal works'
    // steady day in the same world (debug build; recorded in HP1f-2 §11).
    let mut steady = Vec::new();
    for _ in 0..4 {
        let t0 = CpuTimer::start();
        coal_step(&mut world, &chains);
        steady.push(t0.elapsed().as_micros());
    }
    println!("HP1f-2.1 steady day steps (us): {steady:?}");
    assert!(
        steady.iter().all(|us| *us < 15_000_000),
        "a day of the coke-oven works costs too much: {steady:?}"
    );

    // Pause coke ovens -> ammonia works stops with NoCokeOvenGas.
    world.pause_works(3, ovens).unwrap();
    coal_step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 3, plant).reason,
        Some(WorksReason::NoCokeOvenGas)
    );

    // Save/load determinism across resume.
    let saved = world.save_json().unwrap();
    let mut again = World::load_json(&saved).unwrap();
    assert_eq!(again.save_json().unwrap(), saved);
    world.resume_works(3, ovens).unwrap();
    again.resume_works(3, ovens).unwrap();
    for _ in 0..3 {
        coal_step(&mut world, &chains);
        coal_step(&mut again, &chains);
    }
    assert_eq!(again.save_json().unwrap(), world.save_json().unwrap());
    let _ = AmmoniaLimit::CokeOvenGas;
    let _: fn(&mut World, &CoalChains) = coal_step;
}

#[test]
fn coke_oven_location_comparison_requires_same_cell_ovens_and_favours_near_coal() {
    let mut world = planet();

    // Without any coke ovens in region 3 -> unestimated & coke_ovens_missing.
    let empty = world
        .compare_coke_oven_ammonia_sites(3, PowerMode::Steam)
        .unwrap();
    assert!(empty.unestimated && empty.coke_ovens_missing);
    assert!(empty.sites.iter().all(|s| {
        s.estimate.is_none() && s.shortage == Some(CokeOvenSiteShortage::NoCokeOvens)
    }));

    // Pick two land+river candidates with ample river water (>300 t/day):
    // nearest to the coal mine vs farthest from the coal mine.
    let coal_at = deposit(&world, 3, Mineral::Coal).1;
    let dist_m = |p: Position| {
        let (dx, dz) = (
            f64::from(p.x_m) - f64::from(coal_at.x_m),
            f64::from(p.z_m) - f64::from(coal_at.z_m),
        );
        (dx * dx + dz * dz).sqrt()
    };
    let wet_points: Vec<Position> = {
        let s = world.region(3).unwrap();
        let r = s.region();
        let env = s.industry().environment();
        let grid = env.world_grid().unwrap();
        let mut seen = std::collections::BTreeSet::new();
        let mut pts = Vec::new();
        for (_, p) in s.industry().site_candidates(r).unwrap() {
            if let Some(wn) = grid.water_node_at(p)
                && let Some(st) = env.water_nodes().get(&wn)
                && (st.stock.water_mass().0 as f64 / 1e9) > 500_000.0
                && seen.insert(terrain_cell(r, p).unwrap())
            {
                pts.push(p);
            }
        }
        pts.sort_by(|a, b| dist_m(*a).total_cmp(&dist_m(*b)));
        pts
    };
    assert!(
        wet_points.len() >= 2,
        "need 2 wet cells: {}",
        wet_points.len()
    );
    let near_site = wet_points[0];
    let far_site = *wet_points.last().unwrap();

    world
        .build_works(3, WorksKind::CokeOvens, near_site, 3_000_000, None, None)
        .unwrap();
    world
        .build_works(3, WorksKind::CokeOvens, far_site, 3_000_000, None, None)
        .unwrap();

    let t0 = CpuTimer::start();
    let cmp = world
        .compare_coke_oven_ammonia_sites(3, PowerMode::Steam)
        .unwrap();
    let elapsed = t0.elapsed();
    let t1 = CpuTimer::start();
    let lab: std::collections::BTreeSet<String> = ["coal:usbm-b510-390".to_owned()].into();
    let coal_cmp = world
        .compare_coal_ammonia_sites(3, PowerMode::Steam, &lab)
        .unwrap();
    println!(
        "coke-oven ammonia comparison in {elapsed:?} (coal comparison {:?}, {} points)",
        t1.elapsed(),
        coal_cmp.sites.len()
    );
    assert!(!cmp.unestimated && !cmp.coke_ovens_missing);

    let costed: Vec<&CokeOvenAmmoniaSite> =
        cmp.sites.iter().filter(|s| s.estimate.is_some()).collect();
    assert_eq!(costed.len(), 2, "{:?}", cmp.sites);
    for s in &cmp.sites {
        assert!(s.estimate.is_some() != s.shortage.is_some(), "{s:?}");
    }
    let best = costed[0].estimate.as_ref().unwrap();
    let second = costed[1].estimate.as_ref().unwrap();
    assert!(dist_m(costed[0].position) < dist_m(costed[1].position));
    assert!(best.total_cost_per_t < second.total_cost_per_t);
    let sum: f64 = best.costs.values().sum();
    assert!((sum - best.total_cost_per_t).abs() < 1e-6);
    assert!(
        best.gas_m3_per_t > 0.0
            && best.liquid_oxygen_kg_per_t > 0.0
            && best.ethylene_kg_per_t > 0.0
    );

    // Determinism (and the cost with the templates already solved).
    let t2 = CpuTimer::start();
    let again = world
        .compare_coke_oven_ammonia_sites(3, PowerMode::Steam)
        .unwrap();
    println!(
        "coke-oven ammonia comparison, second call {:?}",
        t2.elapsed()
    );
    assert_eq!(again, cmp);
}
