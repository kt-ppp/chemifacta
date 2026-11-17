//! Full PROC5 state baselines; authentic BAL2 fixtures remain for migration.
//! Generated with PROC5_PERF_SNAPSHOT_DIR and tools/pack-proc5-fixtures.py.
//! Retains full byte comparison and material/ledger audits.
//! Test-only lossless LZ keeps the original JSON (including all float digits)
//! reviewable/reproducible without adding a production compression dependency.
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{FactorySize, RegionalIndustry},
};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::Region;

pub(super) fn unpack(packed: &[u8], base: &[u8]) -> Vec<u8> {
    assert_eq!(&packed[..6], b"PF1LZ1");
    let size = usize::try_from(u64::from_le_bytes(packed[6..14].try_into().unwrap())).unwrap();
    assert!(size <= 128 * 1024 * 1024);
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
            assert!(offset > 0 && offset <= result.len());
            for _ in 0..count {
                result.push(result[result.len() - offset]);
            }
        }
        assert!(result.len() <= base.len() + size);
    }
    assert_eq!(result.len(), base.len() + size);
    result.drain(..base.len());
    result
}
pub(super) fn fixture(component: &str, count: usize) -> Vec<u8> {
    let (base, delta): (&[u8], &[u8]) = match component {
        "world" => (
            include_bytes!("../fixtures/perf1/world-1.json.pf1"),
            include_bytes!("../fixtures/perf1/world-10.json.pf1"),
        ),
        "runtime" => (
            include_bytes!("../fixtures/perf1/runtime-1.json.pf1"),
            include_bytes!("../fixtures/perf1/runtime-10.json.pf1"),
        ),
        "economy" => (
            include_bytes!("../fixtures/perf1/economy-1.json.pf1"),
            include_bytes!("../fixtures/perf1/economy-10.json.pf1"),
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
fn current_fixture(component: &str, count: usize) -> Vec<u8> {
    let (base, delta): (&[u8], &[u8]) = match component {
        "world" => (
            include_bytes!("../fixtures/proc5/world-1.json.pf1"),
            include_bytes!("../fixtures/proc5/world-10.json.pf1"),
        ),
        "runtime" => (
            include_bytes!("../fixtures/proc5/runtime-1.json.pf1"),
            include_bytes!("../fixtures/proc5/runtime-10.json.pf1"),
        ),
        "economy" => (
            include_bytes!("../fixtures/proc5/economy-1.json.pf1"),
            include_bytes!("../fixtures/proc5/economy-10.json.pf1"),
        ),
        _ => panic!("current fixture component"),
    };
    let first = unpack(base, &[]);
    if count == 1 {
        first
    } else {
        unpack(delta, &first)
    }
}
/// PROC5b.1 (`8061b5f`): flow-sized purification, before the A1 direct-heat
/// rule and the C1 residual guard. Kept byte for byte for migration tests.
pub(super) fn proc5b1_fixture(component: &str, count: usize) -> Vec<u8> {
    let (base, delta): (&[u8], &[u8]) = match component {
        "world" => (
            include_bytes!("../fixtures/proc5b1/world-1.json.pf1"),
            include_bytes!("../fixtures/proc5b1/world-10.json.pf1"),
        ),
        "runtime" => (
            include_bytes!("../fixtures/proc5b1/runtime-1.json.pf1"),
            include_bytes!("../fixtures/proc5b1/runtime-10.json.pf1"),
        ),
        "economy" => (
            include_bytes!("../fixtures/proc5b1/economy-1.json.pf1"),
            include_bytes!("../fixtures/proc5b1/economy-10.json.pf1"),
        ),
        _ => panic!("PROC5b.1 fixture component"),
    };
    let first = unpack(base, &[]);
    if count == 1 {
        first
    } else {
        unpack(delta, &first)
    }
}
pub(super) fn fixed_vessel_fixture(component: &str, count: usize) -> Vec<u8> {
    let (base, delta): (&[u8], &[u8]) = match component {
        "world" => (
            include_bytes!("../fixtures/proc5-fixed/world-1.json.pf1"),
            include_bytes!("../fixtures/proc5-fixed/world-10.json.pf1"),
        ),
        "runtime" => (
            include_bytes!("../fixtures/proc5-fixed/runtime-1.json.pf1"),
            include_bytes!("../fixtures/proc5-fixed/runtime-10.json.pf1"),
        ),
        "economy" => (
            include_bytes!("../fixtures/proc5-fixed/economy-1.json.pf1"),
            include_bytes!("../fixtures/proc5-fixed/economy-10.json.pf1"),
        ),
        _ => panic!("current fixture component"),
    };
    let first = unpack(base, &[]);
    if count == 1 {
        first
    } else {
        unpack(delta, &first)
    }
}
fn same_bytes(component: &str, actual: &[u8], expected: &[u8]) {
    if actual != expected {
        let first = actual.iter().zip(expected).position(|(a, b)| a != b);
        panic!(
            "{component} differs from PROC5 reference bytes: actual {}, expected {}, first {first:?}",
            actual.len(),
            expected.len()
        );
    }
}
fn run(count: usize) {
    run_with(count, false);
}
/// `legacy`: the economy keeps the pre-W4 meaning and writes schema 2, which
/// must equal the recorded fixture byte for byte (W4).
fn run_with(count: usize, legacy: bool) {
    let mut region = Region::generate(0x4348454d).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
    let city = region.truth().cities()[0].position;
    let node = topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .unwrap()
        .id;
    let mut account = if legacy {
        Economy::new_legacy_archive(12).unwrap()
    } else {
        Economy::new(12).unwrap()
    };
    account.borrow("medium").unwrap();
    if count > 1 {
        account
            .credit(LedgerCategory::Sale, 100_000_000, "BAL2 benchmark capital")
            .unwrap();
    }
    for _ in 0..count {
        runtime
            .build_scaled(
                &mut region,
                node,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                if count > 1 { 0.1 } else { 1.0 },
                &mut account,
            )
            .unwrap();
    }
    for day in 1..=13 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
        if count == 1 && day == 6 {
            // Cover an empty process cache after validated save/load, followed
            // by a cache miss and cache hits against the untouched reference.
            region = Region::load_json(&region.save_json().unwrap()).unwrap();
            runtime = RegionalIndustry::load_json(&runtime.save_json().unwrap(), &region).unwrap();
        }
    }
    if let Some(dir) = std::env::var_os("PROC5_PERF_SNAPSHOT_DIR") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let suffix = if legacy {
            format!("legacy-{count}")
        } else {
            count.to_string()
        };
        for (name, bytes) in [
            ("world", region.save_json().unwrap()),
            ("runtime", runtime.save_json().unwrap()),
            ("economy", serde_json::to_vec(&account).unwrap()),
        ] {
            std::fs::write(dir.join(format!("{name}-{suffix}.json")), bytes).unwrap();
        }
    }
    let expected_world = Region::load_json(&current_fixture("world", count)).unwrap();
    let expected_runtime =
        RegionalIndustry::load_json(&current_fixture("runtime", count), &expected_world).unwrap();
    if legacy {
        same_bytes(
            "legacy economy",
            &serde_json::to_vec(&account).unwrap(),
            &unpack(
                include_bytes!("../fixtures/proc5/economy-legacy-10.json.pf1"),
                &[],
            ),
        );
    }
    let expected_account: Economy =
        serde_json::from_slice(&current_fixture("economy", count)).unwrap();
    assert!(!expected_account.is_legacy_archive());
    // Validate both current-revision archives, then compare every saved byte,
    // including exact u128s and f64 bit strings; no rounded metric comparison.
    same_bytes(
        "world",
        &region.save_json().unwrap(),
        &expected_world.save_json().unwrap(),
    );
    same_bytes(
        "runtime",
        &runtime.save_json().unwrap(),
        &expected_runtime.save_json().unwrap(),
    );
    if !legacy {
        same_bytes(
            "economy",
            &serde_json::to_vec(&account).unwrap(),
            &serde_json::to_vec(&expected_account).unwrap(),
        );
    }
    assert_eq!(runtime, expected_runtime);
}
#[test]
fn one_factory_all_state_matches_proc5_reference_and_cold_restore() {
    run(1);
}
#[test]
fn ten_factories_all_state_matches_proc5_reference() {
    run(10);
}
#[test]
fn ten_factories_legacy_archive_writes_the_recorded_proc5_schema_2_bytes() {
    run_with(10, true);
}
