//! GEO1d-4: the pegmatite of the granite massif, a deposit of feldspar, quartz and white mica.
//! Only newly generated worlds have it; every older deposit stays where it was (the default
//! seed's older deposits are fixed by `met5_deposits`, which skips the newcomers).
use chemifacta_planet::*;
use chemifacta_world::{Geology, Mineral, Substance, SurveyTarget};

const SEEDS: [u64; 3] = [8141, 0x4348_454d, u64::MAX];

#[test]
fn the_pegmatite_lies_in_the_granite_clear_of_everything_and_is_found_by_a_survey() {
    let config = PlanetConfig::bundled().unwrap();
    for seed in (0..300).chain(SEEDS) {
        let region = config.generate_region(seed, 2).unwrap();
        let truth = region.truth();
        let terrain = truth.terrain();
        let sand = truth
            .deposits()
            .iter()
            .find(|d| d.mineral == Mineral::CassiteriteSand)
            .unwrap();
        let pegmatite: Vec<_> = truth
            .deposits()
            .iter()
            .filter(|d| d.mineral == Mineral::Pegmatite)
            .collect();
        assert_eq!(pegmatite.len(), 1, "seed {seed}");
        let p = pegmatite[0];
        assert!(p.id > sand.id, "appended after the stream tin");
        let cell = terrain.cell_at(p.position).unwrap();
        assert_eq!(
            terrain.geology_at(cell),
            Some(Geology::Granite),
            "seed {seed}"
        );
        // Feldspar 55-75 % (potash three to one with soda), quartz and a quarter of the rest mica.
        let k = p.initial_stock.fraction_ppm(Substance::Microcline).unwrap();
        let na = p.initial_stock.fraction_ppm(Substance::Albite).unwrap();
        let mica = p.initial_stock.fraction_ppm(Substance::Muscovite).unwrap();
        let quartz = p.initial_stock.fraction_ppm(Substance::SiO2).unwrap();
        assert!(
            (550_000..=750_000).contains(&(k + na)),
            "seed {seed}: {k} {na}"
        );
        assert!(k > 2 * na && k < 4 * na, "seed {seed}: {k} {na}");
        assert!(
            mica > 0 && quartz > 0 && mica < quartz,
            "seed {seed}: {mica} {quartz}"
        );
        assert!(p.initial_stock.total().unwrap().0 >= 200_000_000_000);
        for other in truth.deposits().iter().filter(|o| o.id != p.id) {
            let dx = u64::from(other.position.x_m.abs_diff(p.position.x_m));
            let dz = u64::from(other.position.z_m.abs_diff(p.position.z_m));
            let reach = u64::from(other.surface_radius_m + p.surface_radius_m);
            assert!(dx * dx + dz * dz > reach * reach, "seed {seed}");
        }
        assert_eq!(
            region.surface_target(p.position).unwrap(),
            SurveyTarget::Deposit(p.id)
        );
    }
}

/// No other region has one, and the resource list of the coast names it.
#[test]
fn only_the_coast_has_it_and_its_resource_is_listed() {
    let config = PlanetConfig::bundled().unwrap();
    for number in [1u32, 3, 4, 5, 6] {
        let region = config.generate_region(8141, number).unwrap();
        assert!(
            region
                .truth()
                .deposits()
                .iter()
                .all(|d| d.mineral != Mineral::Pegmatite),
            "region {number}"
        );
    }
    assert!(
        config
            .slot(2)
            .unwrap()
            .resources
            .contains(&ResourceKind::FeldsparOre)
    );
}
