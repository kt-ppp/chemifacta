//! GEO1: the granite massif of the coast, the tin lode in it and the stream tin below it. Only
//! newly generated worlds have the granite; every other deposit of every region stays where it
//! was, and the tin lode keeps the place MET5 gave it (only its host rock changes).
use chemifacta_planet::*;
use chemifacta_world::{Geology, Mineral, Position, Substance, SurveyTarget};

const SEEDS: [u64; 3] = [8141, 0x4348_454d, u64::MAX];

fn granite_cells(region: &chemifacta_world::Region) -> usize {
    region
        .truth()
        .terrain()
        .geology_grid()
        .iter()
        .filter(|&&g| g == Geology::Granite)
        .count()
}

#[test]
fn only_the_coast_has_granite_and_it_is_never_empty() {
    let config = PlanetConfig::bundled().unwrap();
    for seed in (0..400).chain(SEEDS) {
        for number in 1..=config.slots.len() as u32 {
            let region = config.generate_region(seed, number).unwrap();
            let cells = granite_cells(&region);
            if number == 2 {
                assert!(cells > 100, "seed {seed}: {cells} granite cells");
            } else {
                assert_eq!(cells, 0, "seed {seed} region {number}");
            }
        }
    }
}

#[test]
fn the_lode_lies_in_the_granite_where_met5_put_it() {
    let config = PlanetConfig::bundled().unwrap();
    for seed in (0..400).chain(SEEDS) {
        let region = config.generate_region(seed, 2).unwrap();
        let truth = region.truth();
        let lode = truth
            .deposits()
            .iter()
            .find(|d| d.mineral == Mineral::Cassiterite)
            .unwrap();
        let cell = truth.terrain().cell_at(lode.position).unwrap();
        assert_eq!(truth.terrain().geology_at(cell), Some(Geology::Granite));
    }
    // The default seed: the lode is where it was before GEO1.
    let region = config.generate_region(8141, 2).unwrap();
    let lode = region
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::Cassiterite)
        .unwrap();
    assert_eq!(
        lode.position,
        Position {
            x_m: 13_500,
            z_m: 25_000
        }
    );
}

#[test]
fn the_stream_tin_lies_on_the_plain_below_the_lode_and_is_clear_of_everything() {
    let config = PlanetConfig::bundled().unwrap();
    for seed in (0..400).chain(SEEDS) {
        let region = config.generate_region(seed, 2).unwrap();
        let truth = region.truth();
        let terrain = truth.terrain();
        let lode = truth
            .deposits()
            .iter()
            .find(|d| d.mineral == Mineral::Cassiterite)
            .unwrap();
        let sand = truth
            .deposits()
            .iter()
            .find(|d| d.mineral == Mineral::CassiteriteSand)
            .unwrap();
        assert!(sand.id > lode.id, "appended after the lode");
        let cell = terrain.cell_at(sand.position).unwrap();
        assert_eq!(terrain.geology_at(cell), Some(Geology::Alluvium));
        // Downstream: lower than the lode and not far from it.
        let lode_cell = terrain.cell_at(lode.position).unwrap();
        assert!(
            terrain.elevation_mm(cell) < terrain.elevation_mm(lode_cell),
            "seed {seed}"
        );
        let dx = u64::from(sand.position.x_m.abs_diff(lode.position.x_m));
        let dz = u64::from(sand.position.z_m.abs_diff(lode.position.z_m));
        assert!(
            dx * dx + dz * dz <= 12_000 * 12_000,
            "seed {seed}: {dx} {dz}"
        );
        // Grade: SnO2 0.3-1 %, iron oxide, quartz sand, no arsenopyrite (weathered away).
        let ppm = sand
            .initial_stock
            .fraction_ppm(Substance::Cassiterite)
            .unwrap();
        assert!((3_000..=10_000).contains(&ppm), "seed {seed}: {ppm}");
        assert_eq!(sand.initial_stock.amount(Substance::Arsenopyrite).0, 0);
        assert!(sand.initial_stock.amount(Substance::Fe2O3).0 > 0);
        assert!(sand.initial_stock.amount(Substance::SiO2).0 > 0);
        // Clear of every other deposit, and a survey of its centre finds it.
        for other in truth.deposits().iter().filter(|o| o.id != sand.id) {
            let dx = u64::from(other.position.x_m.abs_diff(sand.position.x_m));
            let dz = u64::from(other.position.z_m.abs_diff(sand.position.z_m));
            let reach = u64::from(other.surface_radius_m + sand.surface_radius_m);
            assert!(dx * dx + dz * dz > reach * reach, "seed {seed}");
        }
        assert_eq!(
            region.surface_target(sand.position).unwrap(),
            SurveyTarget::Deposit(sand.id)
        );
    }
}

/// A world made before GEO1 had the lode in sandstone; that still passes the host check, and a
/// tin lode in some other rock does not.
#[test]
fn the_lode_of_an_older_world_in_sandstone_is_still_accepted() {
    assert!(Mineral::Cassiterite.accepts_host(Geology::Sandstone));
    assert!(Mineral::Cassiterite.accepts_host(Geology::Granite));
    assert!(!Mineral::Cassiterite.accepts_host(Geology::Volcanic));
    assert!(!Mineral::CassiteriteSand.accepts_host(Geology::Sandstone));
    assert!(!Mineral::Hematite.accepts_host(Geology::Granite));
}
