//! W4: the optimized day and the compact archives give exactly the pre-W4
//! results (docs/planet/W4.md). The fixture holds the part-by-part SHA-256 of
//! the six-region archive written by the pre-W4 revision; this test writes the
//! same state in the pre-W4 form (`World::save_json_legacy`) and compares
//! every part.
use crate::support;

use chemifacta_economy::Economy;
use chemifacta_planet::*;
use support::archive_parts::{Parts, differences, parts};

/// The economy whose archive is written in its pre-W4 form.
fn legacy_economy() -> Economy {
    Economy::new_legacy_archive(12).unwrap()
}

fn expected_parts() -> Parts {
    let manifest: serde_json::Value =
        serde_json::from_slice(include_bytes!("../fixtures/w4/pre-w4-6-regions.json")).unwrap();
    manifest["parts"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, v)| {
            (
                name.clone(),
                (
                    v[0].as_u64().unwrap() as usize,
                    v[1].as_str().unwrap().to_owned(),
                ),
            )
        })
        .collect()
}

fn assert_same_parts(expected: &Parts, archive: &[u8]) {
    let differing = differences(expected, &parts(archive));
    assert!(
        differing.is_empty(),
        "{} parts differ:\n{}",
        differing.len(),
        differing.join("\n")
    );
}

#[test]
fn six_regions_match_the_pre_w4_revision_part_by_part() {
    // The pre-W4.1 order rule (every city capped like the founding market);
    // tests/all/w4_1.rs compares the bundled per-city caps with it.
    let start = support::six_regions_with(support::config_before_w4_1(), legacy_economy());
    let mut parallel = start.clone();
    parallel.set_parallel(true);
    let mut sequential = start.clone();
    sequential.set_parallel(false);
    let mut shown = start.clone();
    shown.set_parallel(true);
    // The same planet migrated from its pre-W4 archive into the W4 economy.
    let mut migrated = World::load_json(&start.save_json_legacy().unwrap()).unwrap();
    let mut day10 = None;
    for day in 0..33_u32 {
        parallel.advance_day().unwrap();
        if day < 10 {
            sequential.advance_day().unwrap();
            // What the screen shows never changes a result.
            shown.set_displayed(Some(day % 6 + 1)).unwrap();
            shown.advance_day().unwrap();
            migrated.advance_day().unwrap();
        }
        if day == 9 {
            let reference = parallel.save_json_legacy().unwrap();
            assert_eq!(sequential.save_json_legacy().unwrap(), reference);
            shown.set_displayed(parallel.displayed()).unwrap();
            assert_eq!(shown.save_json_legacy().unwrap(), reference);
            let reference = World::load_json(&reference).unwrap();
            assert_eq!(
                migrated.save_json().unwrap(),
                reference.save_json().unwrap()
            );
            day10 = Some(reference);
        }
    }
    assert!(day10.is_some());
    // Every region produced on every measured day, as in the W1.2 measurement.
    let legacy = parallel.save_json_legacy().unwrap();
    assert_same_parts(&expected_parts(), &legacy);
    // Both archive forms load to the same planet; the W4 archive re-saves
    // byte for byte and is within the W4 size target.
    let from_legacy = World::load_json(&legacy).unwrap();
    let archive = from_legacy.save_json().unwrap();
    assert!(archive.len() <= 15_000_000, "{} bytes", archive.len());
    let reloaded = World::load_json(&archive).unwrap();
    assert_eq!(reloaded.save_json().unwrap(), archive);
    assert_eq!(
        reloaded.save_json_legacy().unwrap(),
        from_legacy.save_json_legacy().unwrap()
    );
}

/// A mismatch names the deepest differing parts (where to look first).
#[test]
fn fixture_differences_name_the_deepest_parts() {
    let archive = br#"{"version":1,"regions":[{"number":2,"world":{"a":1,"b":[1,2]}}],"economy":{"state":{"ledger":[]}}}"#;
    let changed = br#"{"version":1,"regions":[{"number":2,"world":{"a":1,"b":[1,3]}}],"economy":{"state":{"ledger":[]}}}"#;
    let expected = parts(archive);
    assert!(expected.contains_key("planet.regions.2.world.b"));
    assert!(differences(&expected, &parts(archive)).is_empty());
    let differing = differences(&expected, &parts(changed));
    assert_eq!(differing.len(), 1, "{differing:?}");
    assert!(differing[0].starts_with("planet.regions.2.world.b:"));
}
