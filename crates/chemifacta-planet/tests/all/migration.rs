//! Pre-W1 single-region archives load as "a planet with only region 1", and
//! advancing through World gives byte-identical results to the legacy API
//! (same full-archive comparison as crates/chemifacta-economy/tests/perf1.rs).
use chemifacta_economy::{Economy, regional::RegionalIndustry};
use chemifacta_planet::*;
use chemifacta_world::Region;

/// Test-only lossless LZ of the PERF1 fixtures (copy of perf1.rs's decoder).
fn unpack(packed: &[u8], base: &[u8]) -> Vec<u8> {
    assert_eq!(&packed[..6], b"PF1LZ1");
    let size = usize::try_from(u64::from_le_bytes(packed[6..14].try_into().unwrap())).unwrap();
    let mut result = Vec::with_capacity(base.len() + size);
    result.extend_from_slice(base);
    let mut cursor = 14;
    while cursor < packed.len() {
        let tag = packed[cursor];
        cursor += 1;
        if tag < 128 {
            let count = usize::from(tag) + 1;
            result.extend_from_slice(&packed[cursor..cursor + count]);
            cursor += count;
        } else {
            let count = usize::from(tag & 127) + 3;
            let offset =
                u32::from_le_bytes(packed[cursor..cursor + 4].try_into().unwrap()) as usize;
            cursor += 4;
            for _ in 0..count {
                result.push(result[result.len() - offset]);
            }
        }
    }
    assert_eq!(result.len(), base.len() + size);
    result.drain(..base.len());
    result
}
fn fixture(component: &str, count: usize) -> Vec<u8> {
    let (base, delta): (&[u8], &[u8]) = match component {
        "world" => (
            include_bytes!("../../../chemifacta-economy/tests/fixtures/perf1/world-1.json.pf1"),
            include_bytes!("../../../chemifacta-economy/tests/fixtures/perf1/world-10.json.pf1"),
        ),
        "runtime" => (
            include_bytes!("../../../chemifacta-economy/tests/fixtures/perf1/runtime-1.json.pf1"),
            include_bytes!("../../../chemifacta-economy/tests/fixtures/perf1/runtime-10.json.pf1"),
        ),
        "economy" => (
            include_bytes!("../../../chemifacta-economy/tests/fixtures/perf1/economy-1.json.pf1"),
            include_bytes!("../../../chemifacta-economy/tests/fixtures/perf1/economy-10.json.pf1"),
        ),
        _ => panic!("unknown fixture"),
    };
    let decoded = unpack(base, &[]);
    if count == 1 {
        decoded
    } else {
        unpack(delta, &decoded)
    }
}

/// Region 1 has sulfur: no acid freight (BAL7b F2).
fn home_freight() -> std::collections::BTreeMap<u32, f64> {
    std::collections::BTreeMap::from([(1, 0.0)])
}

fn legacy(count: usize, days: u64) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let mut region = Region::load_json(&fixture("world", count)).unwrap();
    let mut runtime = RegionalIndustry::load_json(&fixture("runtime", count), &region).unwrap();
    let mut account: Economy = serde_json::from_slice(&fixture("economy", count)).unwrap();
    // ECON1b: the planet's first day starts the soda-ash model in a save
    // that began with P7, before the day's region work.
    assert!(account.ensure_residual_market().unwrap());
    // ECON2b: and the merchant chemical markets (region 1: no acid freight).
    assert!(account.adopt_chemical_markets(&home_freight()).unwrap());
    for _ in 0..days {
        runtime.advance_day(&mut region, &mut account).unwrap();
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
    }
    (
        region.save_json().unwrap(),
        runtime.save_json().unwrap(),
        serde_json::to_vec(&account).unwrap(),
    )
}

fn through_world(count: usize, days: u64) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let mut world = World::migrate_single_region_json(
        PlanetConfig::bundled().unwrap(),
        &fixture("world", count),
        &fixture("runtime", count),
        &fixture("economy", count),
    )
    .unwrap();
    assert_eq!(world.regions().len(), 1);
    assert_eq!(world.seed(), 0x4348_454d);
    for day in 0..days {
        world.advance_day().unwrap();
        assert!(world.conservation_audit().unwrap().balanced);
        if day == 9 {
            // Cold planet save/restore in the middle of the comparison.
            world = World::load_json(&world.save_json().unwrap()).unwrap();
        }
    }
    let (region, runtime, account) = world.into_single_region().unwrap();
    (
        region.save_json().unwrap(),
        runtime.save_json().unwrap(),
        serde_json::to_vec(&account).unwrap(),
    )
}

fn same(component: &str, a: &[u8], b: &[u8]) {
    if a != b {
        let first = a.iter().zip(b).position(|(x, y)| x != y);
        panic!(
            "{component} differs: {} vs {} bytes, first {first:?}",
            a.len(),
            b.len()
        );
    }
}

#[test]
fn perf1_one_factory_archive_runs_identically_as_a_one_region_planet() {
    let a = legacy(1, 30);
    let b = through_world(1, 30);
    same("world", &a.0, &b.0);
    same("runtime", &a.1, &b.1);
    same("economy", &a.2, &b.2);
}

#[test]
fn perf1_ten_factory_archive_runs_identically_as_a_one_region_planet() {
    let a = legacy(10, 30);
    let b = through_world(10, 30);
    same("world", &a.0, &b.0);
    same("runtime", &a.1, &b.1);
    same("economy", &a.2, &b.2);
}

#[test]
fn a_new_planet_matches_the_legacy_single_region_start() {
    // New game: region 1 of a planet is the legacy region of the same seed.
    let economy = Economy::new(3).unwrap();
    let mut world = World::new(
        PlanetConfig::bundled().unwrap(),
        0x4348_454d,
        economy.clone(),
    )
    .unwrap();
    let mut region = Region::generate(0x4348_454d).unwrap();
    // RES3b: a new planet's rivers carry the bicarbonates of its configuration.
    let mut runtime = RegionalIndustry::new_with(
        &mut region,
        PlanetConfig::bundled().unwrap().hard_water.as_ref(),
        PlanetConfig::bundled().unwrap().town_water.as_ref(),
    )
    .unwrap();
    let mut account = economy;
    // ECON2b: a new planet starts the merchant chemical markets.
    assert!(account.adopt_chemical_markets(&home_freight()).unwrap());
    // ECON4d: and the new methods of the basic chemicals.
    assert!(account.adopt_new_methods().unwrap());
    for _ in 0..5 {
        world.advance_day().unwrap();
        runtime.advance_day(&mut region, &mut account).unwrap();
    }
    let (r, i, e) = world.into_single_region().unwrap();
    same(
        "world",
        &r.save_json().unwrap(),
        &region.save_json().unwrap(),
    );
    same(
        "runtime",
        &i.save_json().unwrap(),
        &runtime.save_json().unwrap(),
    );
    assert_eq!(e, account);
}

#[test]
fn migration_rejects_mismatched_archives() {
    let bad = World::migrate_single_region_json(
        PlanetConfig::bundled().unwrap(),
        &fixture("world", 1),
        &fixture("runtime", 10),
        &fixture("economy", 1),
    );
    assert!(bad.is_err());
}

#[test]
fn a_migrated_pre_w1_archive_keeps_rivers_without_bicarbonates() {
    // FIX10 (RES3b): the bundled configuration has `[hard_water]`; an archive
    // saved before it must not gain bicarbonates in regions established later.
    assert!(PlanetConfig::bundled().unwrap().hard_water.is_some());
    let world = World::migrate_single_region_json(
        PlanetConfig::bundled().unwrap(),
        &fixture("world", 1),
        &fixture("runtime", 1),
        &fixture("economy", 1),
    )
    .unwrap();
    assert!(world.config().hard_water.is_none());
    assert!(world.config().town_water.is_none());
    let reloaded = World::load_json(&world.save_json().unwrap()).unwrap();
    assert!(reloaded.config().hard_water.is_none());
}
