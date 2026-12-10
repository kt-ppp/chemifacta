//! MET5: the tin ore of the coast and the cinnabar of the volcanic region lie clear of every
//! other deposit whatever the planet seed, the older deposits of the default seed stay where
//! they were, and the ore they give is what the works' cores take.
use chemifacta_core::metallurgy::{mercury::MercuryAmounts, tin::TinAmounts};
use chemifacta_economy::regional::mine::analysed_ore_lot;
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_world::{
    Estimate, Geology, Measurement, Mineral, Property, SurveyArea, SurveyId, SurveyMethod,
    SurveyReport, SurveyTarget,
};

const PLACED: [(RegionNumber, Mineral, Geology); 2] = [
    // GEO1b: the tin lode lies in the granite massif (before GEO1 it lay in sandstone).
    (2, Mineral::Cassiterite, Geology::Granite),
    (4, Mineral::Cinnabar, Geology::Volcanic),
];

#[test]
fn the_new_deposits_are_clear_of_every_other_deposit() {
    let config = PlanetConfig::bundled().unwrap();
    for (number, mineral, geology) in PLACED {
        let mut hidden = Vec::new();
        for seed in (0..400).chain([8141, 0x4348_454d, u64::MAX]) {
            let region = config.generate_region(seed, number).unwrap();
            let truth = region.truth();
            let new = truth
                .deposits()
                .iter()
                .find(|d| d.mineral == mineral)
                .unwrap();
            // Appended: only the later silver vein (MET6) and stream tin (GEO1c) come after it.
            let last = truth
                .deposits()
                .iter()
                .rfind(|d| {
                    !matches!(
                        d.mineral,
                        Mineral::Acanthite | Mineral::CassiteriteSand | Mineral::Pegmatite
                    )
                })
                .unwrap();
            assert_eq!(last.id, new.id, "appended");
            let cell = truth.terrain().cell_at(new.position).unwrap();
            assert_eq!(
                truth.terrain().geology_at(cell),
                Some(geology),
                "seed {seed}"
            );
            let overlaps = truth.deposits().iter().any(|other| {
                let dx = u64::from(other.position.x_m.abs_diff(new.position.x_m));
                let dz = u64::from(other.position.z_m.abs_diff(new.position.z_m));
                let reach = u64::from(other.surface_radius_m + new.surface_radius_m);
                other.id != new.id && dx * dx + dz * dz <= reach * reach
            });
            let found = region.surface_target(new.position).unwrap();
            if overlaps || found != SurveyTarget::Deposit(new.id) {
                hidden.push(seed);
            }
        }
        assert!(
            hidden.is_empty(),
            "{mineral:?}: {} seeds, first {:?}",
            hidden.len(),
            &hidden[..hidden.len().min(10)]
        );
    }
}

/// The deposits of the default seed before MET5 (every region, in order): FNV-1a 64 of their
/// debug lines, taken from the release before the tin ore and the cinnabar. A new deposit joins
/// the end of its region's list on its own random stream, so these must not move.
#[test]
fn the_older_deposits_of_the_default_seed_stay_where_they_were() {
    let config = PlanetConfig::bundled().unwrap();
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut lines = 0;
    for number in 1..=config.slots.len() as u8 {
        let region = config.generate_region(8141, number.into()).unwrap();
        for d in region.truth().deposits() {
            if matches!(
                d.mineral,
                Mineral::Cassiterite
                    | Mineral::CassiteriteSand
                    | Mineral::Cinnabar
                    | Mineral::Acanthite
                    | Mineral::Pegmatite
            ) {
                continue;
            }
            for byte in format!("8141 {number} {d:?}\n").bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
            }
            lines += 1;
        }
    }
    assert_eq!((lines, hash), (24, 0x853b_8f09_767a_c37c));
}

#[test]
fn the_dug_ore_is_what_the_cores_take() {
    let config = PlanetConfig::bundled().unwrap();
    for (number, mineral, _) in PLACED {
        let mut region = config.generate_region(8141, number).unwrap();
        for report in fully_surveyed_knowledge(&region).unwrap().reports() {
            region.apply_survey(report.clone()).unwrap();
        }
        let deposit = region
            .truth()
            .deposits()
            .iter()
            .find(|d| d.mineral == mineral)
            .unwrap()
            .clone();
        let id = deposit.id;
        // A sample analysis reports every component of the ore, as the sampling does.
        let resolution = 1000;
        let measurements = deposit
            .initial_stock
            .components()
            .keys()
            .map(|substance| {
                let ppm = u64::from(deposit.initial_stock.fraction_ppm(*substance).unwrap());
                Measurement {
                    property: Property::MassFractionPpm(*substance),
                    estimate: Estimate {
                        value: (ppm / resolution * resolution + resolution / 2).min(1_000_000),
                        absolute_uncertainty: resolution / 2 + 1,
                    },
                }
            })
            .collect();
        let survey = region.knowledge().reports().len() as u64 + 1;
        region
            .apply_survey(SurveyReport {
                id: SurveyId(survey),
                target: SurveyTarget::Deposit(id),
                area: SurveyArea {
                    center: deposit.position,
                    radius_m: 0,
                },
                day: 1,
                method: SurveyMethod::SampleAnalysis,
                surface: None,
                measurements,
            })
            .unwrap();
        let lot = analysed_ore_lot(&region, id).unwrap().unwrap();
        if mineral == Mineral::Cassiterite {
            let (a, inert) = TinAmounts::of_lot(&lot).unwrap();
            assert!(a.sno2 > 0.0 && a.feass > 0.0 && a.sio2 > 0.0 && inert.is_empty());
        } else {
            let (a, inert) = MercuryAmounts::of_lot(&lot).unwrap();
            assert!(a.cinnabar > 0.0 && a.fes2 > 0.0 && a.sio2 > 0.0 && inert.is_empty());
        }
    }
}
