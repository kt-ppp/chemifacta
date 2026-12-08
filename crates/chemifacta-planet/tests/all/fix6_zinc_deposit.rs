//! FIX6 / FIX6b: no deposit of region 3 lies under another one, so the player can survey and
//! mine each from the map, whatever the planet seed.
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

#[test]
fn the_default_seed_keeps_every_deposit_of_the_hills() {
    use Mineral::*;
    let config = PlanetConfig::bundled().unwrap();
    let region = config.generate_region(8141, HILLS).unwrap();
    let placed: Vec<_> = region
        .truth()
        .deposits()
        .iter()
        .map(|d| (d.mineral, d.position.x_m, d.position.z_m))
        .collect();
    // The positions of main before FIX6b. The bauxite is 354 m from the limestone:
    // their circles do not meet, so it stays.
    assert_eq!(
        placed,
        [
            (Limestone, 28250, 25500),
            (Coal, 12500, 30000),
            (Hematite, 21250, 7500),
            (Pyrite, 7000, 25000),
            (Galena, 29750, 22500),
            (Uraninite, 30000, 19750),
            (Pyrolusite, 14250, 7750),
            (Bauxite, 28000, 25750),
            (Sphalerite, 30000, 20500),
        ]
    );
}

#[test]
fn no_deposit_of_the_hills_is_hidden_by_another() {
    let config = PlanetConfig::bundled().unwrap();
    let mut failed = Vec::new();
    for seed in (0..400).chain([8141, 0x4348_454d, u64::MAX]) {
        let region = config.generate_region(seed, HILLS).unwrap();
        let truth = region.truth();
        for (i, deposit) in truth.deposits().iter().enumerate() {
            let cell = truth.terrain().cell_at(deposit.position).unwrap();
            assert_eq!(
                truth.terrain().geology_at(cell),
                Some(deposit.mineral.host_geology()),
                "seed {seed} {:?}",
                deposit.mineral
            );
            // Surveying the centre finds the deposits of the carbonate hills: not
            // under water or a river. FIX6b leaves the others where they snap, and
            // an 8 m half-width river can cross the centre of one of those.
            if deposit.mineral.host_geology() == Geology::CarbonateHills
                && region.surface_target(deposit.position).unwrap()
                    != SurveyTarget::Deposit(deposit.id)
            {
                failed.push((seed, deposit.mineral, None));
            }
            for other in &truth.deposits()[i + 1..] {
                let dx = u64::from(other.position.x_m.abs_diff(deposit.position.x_m));
                let dz = u64::from(other.position.z_m.abs_diff(deposit.position.z_m));
                let reach = u64::from(other.surface_radius_m + deposit.surface_radius_m);
                if dx * dx + dz * dz <= reach * reach {
                    failed.push((seed, deposit.mineral, Some(other.mineral)));
                }
            }
        }
    }
    assert!(
        failed.is_empty(),
        "{} cases, first {:?}",
        failed.len(),
        &failed[..failed.len().min(10)]
    );
}
