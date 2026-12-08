//! FIX6: the zinc blende deposit of region 3 never lies on another deposit, so the player can
//! survey it and mine it from the map, whatever the planet seed.
use chemifacta_planet::*;
use chemifacta_world::{Geology, Mineral, SurveyTarget};

const HILLS: RegionNumber = 3;

#[test]
fn the_zinc_blende_deposit_is_clear_of_every_other_deposit() {
    let config = PlanetConfig::bundled().unwrap();
    let mut hidden = Vec::new();
    // The screens' default seed, the seed of the planet tests and a run of others.
    for seed in (0..400).chain([8141, 0x4348_454d, u64::MAX]) {
        let region = config.generate_region(seed, HILLS).unwrap();
        let truth = region.truth();
        let zinc = truth
            .deposits()
            .iter()
            .find(|d| d.mineral == Mineral::Sphalerite)
            .unwrap();
        let cell = truth.terrain().cell_at(zinc.position).unwrap();
        assert_eq!(
            truth.terrain().geology_at(cell),
            Some(Geology::CarbonateHills),
            "seed {seed}"
        );
        let overlaps = truth.deposits().iter().any(|other| {
            let dx = u64::from(other.position.x_m.abs_diff(zinc.position.x_m));
            let dz = u64::from(other.position.z_m.abs_diff(zinc.position.z_m));
            let reach = u64::from(other.surface_radius_m + zinc.surface_radius_m);
            other.id != zinc.id && dx * dx + dz * dz <= reach * reach
        });
        // Not under water or a river either: sampling the point finds the blende.
        let found = region.surface_target(zinc.position).unwrap();
        if overlaps || found != SurveyTarget::Deposit(zinc.id) {
            hidden.push(seed);
        }
    }
    assert!(
        hidden.is_empty(),
        "{} seeds, first {:?}",
        hidden.len(),
        &hidden[..hidden.len().min(10)]
    );
}
