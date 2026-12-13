//! W4 execution/archive invariants under the PROC5 chemical model. Historical
//! pre-W4 checksums remain in fixtures/w4; intentional new brine flows have a
//! separate PROC5 baseline. Both archive forms and parallel/display modes
//! must still agree byte for byte.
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
        serde_json::from_slice(include_bytes!("../fixtures/proc5/w4-6-regions.json")).unwrap();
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
fn six_regions_preserve_determinism_and_match_proc5_archive_parts() {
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
    // Explicit developer-only fixture output; normal checks never rewrite it.
    // FIX14 re-pin (base main 47833a2d): a new planet's configuration carries
    // `[town_water]`, so each town's intake is on a river large enough for it.
    // Only the config (the new `town_water` part) and each region's intake
    // node changed (8 parts); no water, salt, deposit or factory did. Old
    // saves have no `town_water` and keep their intake (docs/process/FIX14.md).
    // FIX10 re-pin (RES3b, base main 610899ef): a new planet's configuration carries
    // `[hard_water]`, so each region's rivers start with Ca(HCO3)2 and Mg(HCO3)2.
    // Only the config (the new `hard_water` part) and each region's environment
    // (chemicals, stocks, nodes, land, plumes, ledger), its initial mass inventory
    // and internal water changed (85 parts with their parents); the economy, the
    // regions' worlds and the factories are byte-identical. Old saves have no
    // `hard_water` and load and run byte for byte (docs/process/FIX10.md).
    // GEO1d-4 re-pin (pegmatite of region 2 added): a new planet adopts the new methods of
    // the basic chemicals, so the economy's command and state, the slot table (the
    // price link of the bleaching powder market) and each region's basic index
    // differ; an old save loads and runs byte for byte (docs/process/ECON4.md 10).
    // The deposits and knowledge of regions 2 and 4 (MET5) were not re-pinned then
    // and are re-pinned here.
    // GEO1 re-pin (base main 6b1b7370): the coast (region 2) has a granite massif in its
    // geology (the terrain's geology column), its tin lode lies in it at the same place (the
    // older deposits, the cities, the other regions and the economy are byte-identical) and the
    // stream tin is appended after the lode, so the deposits, the first survey reports and the
    // initial mass inventory of region 2 changed (4 parts).
    // MET6 re-pin (base main f4203a6f): the volcanic field (region 4) gained a silver
    // vein (id 4, appended on the own random stream after the cinnabar), so every
    // older deposit, the cities, the other regions and the economy are byte-identical.
    // Only the slot table, region 4's resource kinds, deposits, knowledge reports and
    // initial mass inventory changed (17 parts with their parents).
    // FIX6b re-pin (base main 1bdf9fb): the galena and the bauxite of region 3 lay
    // on the limestone's cell (29750,26250) at this seed and are now moved off it
    // (galena to 30250,25750; bauxite to 29750,26750), so the same two parts differ.
    // FIX6 re-pin (base main 1a8eb23): the zinc blende deposit (id 9 of region 3)
    // is now placed at least 500 m from every other deposit. Only its position
    // changed (this seed: 32000,18250 to 32500,18750), so two parts differ:
    // region 3's deposits and its knowledge reports. Saved deposits are untouched.
    // MET4 re-pin (base main e9f6c78): the coal-and-iron hills (region 3) gained a
    // zinc blende deposit (id 9, appended on the own random stream after the
    // bauxite). Five parts changed, all of region 3's deposits, resource kinds,
    // knowledge and mass inventory, or the slot table; an old save loads and
    // runs byte for byte (ledger hash aside).
    // ELEC4d re-pin (base main 38cfe5c, after the ADV1f re-pin): the
    // coal-and-iron hills (region 3) gained a bauxite deposit (id 8, appended on
    // the own random stream after the pyrolusite), so every older deposit, the
    // cities, the other regions and the economy are byte-identical. Only the
    // slot table, region 3's resource-kind list, its deposits, its knowledge
    // reports and its initial mass inventory changed.
    // ADV1f re-pin (base 2ceb0cb): region 3 gained a pyrolusite deposit (id 7)
    // and the arid plateau (region 6) a millerite deposit (id 5), appended on
    // the own random stream. Eight parts changed, all of regions 3 and 6 or the
    // slot table; older deposits are byte-identical (compared with the base).
    // NUC1d re-pin (base 8118def): the coal-and-iron hills (region 3) gained a
    // uraninite deposit (id 6, appended) and the coast (region 2) a monazite
    // deposit (id 2, appended), each on its own random stream, so every older
    // deposit, the cities, the other regions and the economy are byte-identical.
    // Nine parts changed: the slot table, both regions' deposits, their
    // knowledge reports and resource-kind lists, and their initial mass
    // inventories; checked against the base commit's fixture, and an old save
    // loads and runs byte for byte (ledger hash aside).
    // MET3a-2 re-pin (base 4ad423e): the coal-and-iron hills (region 3) gained
    // a galena deposit (id 5, appended; its own random stream, so the four
    // older deposits, the cities and every other region are byte-identical).
    // Only the parts that list region 3's deposits, its resource kinds
    // (slot, expedition report, region knowledge reports) and the initial
    // mass inventory changed; checked against the base commit's save, and an
    // old save loads and runs 33 days byte for byte (ledger hash aside).
    if let Some(path) = std::env::var_os("PROC5_W4_SNAPSHOT") {
        let manifest = serde_json::json!({"revision":"FIX14 re-pin (town intake rule)","scenario":"W4 six regions; same seed/config,33 measured days","economy":"legacy archive schema2","depth":support::archive_parts::DEPTH,"parts":parts(&legacy)});
        std::fs::write(path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
    }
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
