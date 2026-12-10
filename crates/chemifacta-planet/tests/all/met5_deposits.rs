//! MET5: the tin ore of the coast and the cinnabar of the volcanic region lie clear of every
//! other deposit whatever the planet seed, the older deposits of the default seed stay where
//! they were, and the ore they give is what the works' cores take.
use chemifacta_core::metallurgy::{mercury::MercuryAmounts, tin::TinAmounts};
use chemifacta_economy::regional::mine::analysed_ore_lot;
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_world::{Geology, Mineral, SurveyTarget};

const PLACED: [(RegionNumber, Mineral, Geology); 2] = [
    // [simplification] No granite among the geology kinds: the tin lies in sandstone.
    (2, Mineral::Cassiterite, Geology::Sandstone),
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
            assert_eq!(truth.deposits().last().unwrap().id, new.id, "appended");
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

#[test]
fn the_older_deposits_do_not_depend_on_the_new_ones() {
    let config = PlanetConfig::bundled().unwrap();
    let mut before = config.clone();
    for slot in &mut before.slots {
        slot.resources
            .retain(|r| !matches!(r, ResourceKind::TinOre | ResourceKind::MercuryOre));
    }
    before.validate().unwrap();
    for seed in [8141, 0x4348_454d, 7] {
        for (number, mineral, _) in PLACED {
            let new = config.generate_region(seed, number).unwrap();
            let old = before.generate_region(seed, number).unwrap();
            let kept: Vec<_> = new
                .truth()
                .deposits()
                .iter()
                .filter(|d| d.mineral != mineral)
                .collect();
            assert_eq!(kept, old.truth().deposits().iter().collect::<Vec<_>>());
        }
    }
}

#[test]
fn the_dug_ore_is_what_the_cores_take() {
    let config = PlanetConfig::bundled().unwrap();
    for (number, mineral, _) in PLACED {
        let mut region = config.generate_region(8141, number).unwrap();
        for report in fully_surveyed_knowledge(&region).unwrap().reports() {
            region.apply_survey(report.clone()).unwrap();
        }
        let id = region
            .truth()
            .deposits()
            .iter()
            .find(|d| d.mineral == mineral)
            .unwrap()
            .id;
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
