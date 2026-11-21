//! MET1b-2: regional raw coal (COALQUAL rows, seams) and forests per cell.
use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        carbonization,
        lot::Lot,
        retort::{RetortSettings, carbonize},
    },
};
use chemifacta_planet::*;
use chemifacta_world::{Cell, Grams, Mineral, Region, RegionKind};

fn generate(seed: u64, number: RegionNumber) -> Region {
    PlanetConfig::bundled()
        .unwrap()
        .generate_region(seed, number)
        .unwrap()
}

fn coal_deposit(region: &Region) -> Option<chemifacta_world::DepositId> {
    region
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::Coal)
        .map(|d| d.id)
}

#[test]
fn coal_regions_carry_measured_coalqual_seams() {
    let e = ElementTable::builtin().unwrap();
    for number in 1..=6 {
        for seed in [1, 2, 0x4348_454d] {
            let region = generate(seed, number);
            let Some(id) = coal_deposit(&region) else {
                // Regions 4-6 get no coal (MET1b-2a decision 2).
                assert!(number >= 4, "region {number}");
                continue;
            };
            let seams = region.coal_seams(id).unwrap();
            let expected = match region.truth().kind() {
                RegionKind::CoalIronHills => 2,
                _ => 1,
            };
            assert_eq!(seams.len(), expected);
            assert_eq!(
                seams.iter().map(|s| u64::from(s.share_ppm)).sum::<u64>(),
                1_000_000
            );
            match region.truth().kind() {
                RegionKind::SaltLakeBasin => {
                    assert_eq!(seams[0].row().unwrap().apparent_rank, "Subbituminous B")
                }
                RegionKind::CoastalPort => assert_eq!(
                    seams[0].row().unwrap().apparent_rank,
                    "High volatile B bituminous"
                ),
                RegionKind::CoalIronHills => {
                    // MET1d decision 2: the main seam is B510 coal No. 390.
                    assert_eq!(seams[0].sample_id(), "usbm-b510-390");
                    assert!(seams[0].row().is_none());
                    let bench = seams[1].row().unwrap();
                    assert_eq!(bench.apparent_rank, "Medium volatile bituminous");
                    assert!(bench.pyritic_sulfur.unwrap() >= 1.9);
                }
                _ => unreachable!(),
            }
            for s in seams.iter().filter_map(|s| s.row()) {
                assert!(s.collector.starts_with("USGS"));
            }
            let a = region.coal_analysis(id, &e).unwrap().unwrap();
            a.validate().unwrap();
            // Deterministic in seed; the 500 C assay applies to every region
            // coal (inside the RI 7561 construction samples).
            assert_eq!(
                a,
                generate(seed, number)
                    .coal_analysis(id, &e)
                    .unwrap()
                    .unwrap()
            );
            let lot = Lot::coal(&a, 0.05, &e).unwrap();
            let program = RetortSettings {
                heating_rate_k_per_min: carbonization::rate_for(773.15, 50.0),
                final_temperature_k: 773.15,
                hold_minutes: 120.0,
                pressure_pa: 101_325.0,
            };
            let r = carbonize(&lot, &program, &e).unwrap();
            assert!(r.coke.mass_kg(&e).unwrap() > 0.0);
        }
    }
}

#[test]
fn forests_follow_the_generation_rule_and_regrow_after_cutting() {
    for number in 1..=6 {
        let mut region = generate(5, number);
        let cells = region.forest_cells().unwrap();
        let woodland: u64 = cells.iter().map(|c| c.woodland_m2).sum();
        assert!(woodland > 0, "region {number} has woodland");
        let audit = region.forest_audit().unwrap();
        assert!(audit.balanced && audit.stock_g == audit.capacity_g);
        // The city cell carries no woodland.
        let city = region
            .truth()
            .terrain()
            .cell_at(region.truth().cities()[0].position)
            .unwrap();
        assert_eq!(region.forest_cell(city).unwrap().woodland_m2, 0);
        // Cut most of the richest cell, then regrow for a year.
        let rich = *cells.iter().max_by_key(|c| (c.capacity_g, c.cell)).unwrap();
        let before = region.save_json().unwrap();
        assert!(
            region
                .harvest_wood(rich.cell, Grams(rich.stock_g + 1))
                .is_err()
        );
        assert_eq!(
            region.save_json().unwrap(),
            before,
            "refusal changes nothing"
        );
        let cut = rich.stock_g / 2;
        let h = region.harvest_wood(rich.cell, Grams(cut)).unwrap();
        assert_eq!(h.dry_wood, Grams(cut));
        assert!(h.wood_sample.starts_with("usgs-sir2004-5292-"));
        assert_eq!(
            region.forest_cell(rich.cell).unwrap().stock_g,
            rich.stock_g - cut
        );
        for _ in 0..30 {
            region.advance_day().unwrap();
        }
        let grown = region.forest_cell(rich.cell).unwrap().stock_g;
        assert_eq!(
            grown,
            rich.stock_g - cut + rich.growth_g_per_year * 30 / 365
        );
        assert!(region.forest_audit().unwrap().balanced);
        // Save and load keep the cut; growth continues from the record.
        let saved = region.save_json().unwrap();
        let mut loaded = Region::load_json(&saved).unwrap();
        assert_eq!(loaded.save_json().unwrap(), saved);
        assert_eq!(loaded.forest_cell(rich.cell).unwrap().stock_g, grown);
        // A second cut realizes the regrowth as a boundary inflow.
        loaded.harvest_wood(rich.cell, Grams(1)).unwrap();
        assert_eq!(
            loaded.truth().ledger().forest_growth_g,
            rich.growth_g_per_year * 30 / 365
        );
        assert!(loaded.forest_audit().unwrap().balanced);
    }
}

#[test]
fn dry_regions_have_only_riparian_woods_and_saves_without_cuts_keep_their_bytes() {
    for number in [1, 6] {
        let region = generate(3, number);
        let channels: std::collections::BTreeSet<Cell> = region
            .truth()
            .rivers()
            .iter()
            .flat_map(|r| r.path.iter().copied())
            .collect();
        for c in region.forest_cells().unwrap() {
            if c.woodland_m2 > 0 {
                let near = channels.contains(&c.cell)
                    || channels
                        .iter()
                        .any(|k| k.x.abs_diff(c.cell.x) + k.z.abs_diff(c.cell.z) == 1);
                assert!(near, "region {number} woodland off the channels");
            }
        }
        // No forest data is written until a cut is made.
        let json = String::from_utf8(region.save_json().unwrap()).unwrap();
        assert!(!json.contains("forest"));
        assert!(!json.contains("wood_harvested"));
    }
}
