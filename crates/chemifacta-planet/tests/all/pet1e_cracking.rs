//! PET1e planet-layer tests: a refinery distilling the paraffinic crude
//! slowly (its yields, cracked gas, lamp oil standard, saves), a crude
//! without the record run straight, and the cracked lamp oil comparison.
use crate::elec2d_works::{audits, item_kg, step, supplies, wet_site};
use crate::pet1d_refinery::{chamber_acid, record, refinery_input, refinery_world, well};
use chemifacta_economy::regional::{
    ShipmentSource,
    works::{self, CrudeSource, RefineryInput, RefineryRecord, ShaleRetortInput},
};
use chemifacta_planet::*;
use chemifacta_world::{BedKind, Mineral};

const STANDARD_F: f64 = 110.0;

fn kelvin(f: f64) -> f64 {
    (f - 32.0) * 5.0 / 9.0 + 273.15
}

fn cracking(input: RefineryInput) -> RefineryInput {
    RefineryInput {
        cracking: true,
        ..input
    }
}

/// kg of each thing a day took and made per kg of crude, for the report.
fn per_crude(r: &RefineryRecord) -> [f64; 6] {
    [
        r.lamp_oil_kg,
        r.naphtha_kg,
        r.heavy_kg,
        r.acid_kg,
        r.own_fuel_kg + r.cracked_gas_burnt_kg,
        r.coal_kg + r.chiller_coal_kg,
    ]
    .map(|x| x / r.crude_kg)
}

#[test]
fn a_cracking_refinery_makes_three_quarters_lamp_oil_and_burns_its_gas() {
    let (mut world, chains, w) = refinery_world();
    let site = wet_site(&world, 2);
    let straight = refinery_input(CrudeSource::Tank(w));
    let plant = world.build_refinery(2, site, 2_000_000, &straight).unwrap();
    step(&mut world, &chains);
    let before = record(&world, 2, plant);
    assert!(!before.cracked && before.cracked_gas_burnt_kg == 0.0);

    world
        .set_refinery(2, plant, &cracking(straight.clone()))
        .unwrap();
    step(&mut world, &chains);
    audits(&world);
    let r = record(&world, 2, plant);
    println!("straight per kg crude {:?}", per_crude(&before));
    println!("cracking per kg crude {:?}", per_crude(&r));
    println!("cracking day: {r:?}");
    assert!(r.cracked && !r.no_cracking_record);
    assert!((0.74..0.76).contains(&(r.lamp_oil_kg / r.crude_kg)));
    assert!(r.wax_kg == 0.0 && r.chiller_coal_kg == 0.0 && r.naphtha_kg > 0.0);
    // The gas fires the still and pans first; any left burns to the air. It
    // is about 2.9 % of the crude.
    assert!(r.cracked_gas_burnt_kg > 0.0);
    let gas = (r.cracked_gas_burnt_kg + r.cracked_gas_flared_kg) / r.crude_kg;
    assert!((gas - 0.0287).abs() < 5e-4, "{gas}");
    let point = r.burning_point_k.unwrap();
    assert!((point - kelvin(STANDARD_F)).abs() < 1e-6, "{point}");
    assert!(r.lamp_passes);
    assert!(
        world
            .region(2)
            .unwrap()
            .industry()
            .petroleum_balanced(world.region(2).unwrap().region())
    );

    // Determinism and saves, byte for byte.
    let bytes = world.save_json().unwrap();
    let mut loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    for _ in 0..3 {
        step(&mut world, &chains);
        step(&mut loaded, &chains);
    }
    assert_eq!(loaded.save_json().unwrap(), world.save_json().unwrap());
    audits(&world);

    // Any naphtha in the cracked kerosene takes it below the standard.
    world
        .set_refinery(
            2,
            plant,
            &RefineryInput {
                naphtha_blend_percent: 5,
                ..cracking(straight.clone())
            },
        )
        .unwrap();
    step(&mut world, &chains);
    let r = record(&world, 2, plant);
    assert!(r.cracked && !r.lamp_passes, "{r:?}");
    assert!(item_kg(&world, 2, works::OFF_SPEC_LAMP_OIL) > 0.0);
    audits(&world);

    // Back to straight.
    world.set_refinery(2, plant, &straight).unwrap();
    step(&mut world, &chains);
    let r = record(&world, 2, plant);
    assert!(!r.cracked && r.lamp_passes && r.wax_kg > 0.0);
    audits(&world);

    // The warehouse's heavy oil takes the residue, the pressed and the
    // unpressed oil alike.
    world
        .set_refinery(
            2,
            plant,
            &RefineryInput {
                press_wax: false,
                ..straight.clone()
            },
        )
        .unwrap();
    let held = item_kg(&world, 2, works::HEAVY_OIL);
    step(&mut world, &chains);
    let r = record(&world, 2, plant);
    assert!(r.heavy_kg > 0.0 && r.wax_kg == 0.0);
    assert!((item_kg(&world, 2, works::HEAVY_OIL) - held - r.heavy_kg).abs() < 1e-6);
    audits(&world);
}

#[test]
fn a_crude_without_the_record_runs_straight_and_says_so() {
    let (mut world, mut chains, _) = refinery_world();
    // Retort oil at home, with the home chamber's acid and region 2's
    // caustic soda.
    let bed = world.petroleum_system(HOME_REGION).unwrap().beds[0].clone();
    world
        .observe_petroleum(HOME_REGION, bed.position, 2)
        .unwrap();
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    assert_eq!(bed.kind, BedKind::OilShale);
    world.build_pit(HOME_REGION, bed.id, 40_000_000).unwrap();
    let coal = world
        .region(HOME_REGION)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::Coal)
        .unwrap()
        .id;
    let mine = world.build_mine(HOME_REGION, coal, 8_000_000).unwrap();
    world
        .with_region(HOME_REGION, |_, industry, _| {
            industry.set_mine_output(mine, chemifacta_economy::regional::mine::MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    chains.add_mine(HOME_REGION, mine);
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    let site = wet_site(&world, HOME_REGION);
    world
        .build_shale_retort(
            HOME_REGION,
            site,
            20_000_000,
            ShaleRetortInput {
                rock: BedKind::OilShale,
            },
        )
        .unwrap();
    let caustic = ShipmentSource::WorksItem {
        item: works::CAUSTIC_SODA.into(),
    };
    let kg = item_kg(&world, 2, works::CAUSTIC_SODA).min(40.0);
    let kind = [RouteKind::Road, RouteKind::Sea]
        .into_iter()
        .find(|&k| {
            world
                .quote_shipment(2, HOME_REGION, k, &caustic, kg)
                .is_ok()
        })
        .unwrap();
    let days = world
        .quote_shipment(2, HOME_REGION, kind, &caustic, kg)
        .unwrap()
        .days;
    world.send(2, HOME_REGION, kind, caustic, kg).unwrap();
    chamber_acid(&mut world, &chains, true, 100.0);
    for _ in 0..days + 15 {
        step(&mut world, &chains);
    }
    assert!(item_kg(&world, HOME_REGION, works::SHALE_CRUDE) > 1000.0);
    let input = cracking(refinery_input(CrudeSource::RetortOil));
    let plant = world
        .build_refinery(
            HOME_REGION,
            wet_site(&world, HOME_REGION),
            1_000_000,
            &input,
        )
        .unwrap();
    step(&mut world, &chains);
    audits(&world);
    let r = record(&world, HOME_REGION, plant);
    println!("retort oil with cracking chosen: {r:?}");
    assert!(r.no_cracking_record && !r.cracked);
    assert!(r.cracked_gas_burnt_kg == 0.0 && r.cracked_gas_flared_kg == 0.0);
    assert!(r.crude_kg > 0.0 && r.lamp_oil_kg > 0.0 && r.wax_kg > 0.0);
}

#[test]
fn the_cracked_comparison_takes_only_crude_with_the_record() {
    let (mut world, chains) = supplies();
    let nothing = world.compare_cracked_lamp_oil_sites(2).unwrap();
    assert_eq!(nothing.study, PetroleumStudy::LampOilCracking);
    assert_eq!(
        nothing.unestimated,
        Some(PetroleumUnestimated::NoCrudeAssay)
    );

    well(&mut world, &chains, 2);
    let straight = world.compare_lamp_oil_sites(2).unwrap();
    let cracked = world.compare_cracked_lamp_oil_sites(2).unwrap();
    assert_eq!(cracked.unestimated, None);
    let best = |c: &PetroleumComparison| c.sites[0].estimate.clone().unwrap();
    let (s, c) = (best(&straight), best(&cracked));
    println!("straight best {s:?}");
    println!("cracked best {c:?}");
    // 1.33 kg of crude a kg of lamp oil slowly, 1.85 straight.
    let crude_per_t = |e: &PetroleumEstimate| {
        e.legs
            .iter()
            .find(|l| l.material == "crude_oil" && !l.outgoing)
            .unwrap()
            .kg_per_t
    };
    println!(
        "crude per t lamp oil: straight {} slowly {}",
        crude_per_t(&s),
        crude_per_t(&c)
    );
    assert!((crude_per_t(&c) - 1000.0 / 0.750).abs() < 2.0);
    assert!(crude_per_t(&s) > 1_800.0);
}

#[test]
fn a_planet_with_only_sour_crude_cannot_cost_cracking() {
    let (mut world, chains) = supplies();
    world.send_expedition(6).unwrap();
    while world.knowledge().region(6).unwrap().report.is_none() {
        step(&mut world, &chains);
    }
    world.establish(6, BaseKind::FactorySite).unwrap();
    well(&mut world, &chains, 6);
    assert_eq!(world.compare_lamp_oil_sites(6).unwrap().unestimated, None);
    let cracked = world.compare_cracked_lamp_oil_sites(6).unwrap();
    assert_eq!(
        cracked.unestimated,
        Some(PetroleumUnestimated::NoCrackingRecord)
    );
    assert!(cracked.sites.iter().all(|s| s.estimate.is_none()));
}
