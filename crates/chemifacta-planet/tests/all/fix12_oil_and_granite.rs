//! FIX12: no oil trap or organic bed stands on the granite of the coast, and a new world's oil
//! on the coast lies where it did before the granite was added (the granite is counted in the
//! list the position is drawn from, and only a draw that falls on it is drawn again).
use chemifacta_planet::*;
use chemifacta_world::{Geology, Position, RegionKind, petroleum_plan};

fn plans(
    config: &PlanetConfig,
    seed: u64,
) -> std::collections::BTreeMap<u32, chemifacta_world::RegionPlan> {
    let slots: Vec<_> = config.slots.iter().map(|s| (s.number, s.kind)).collect();
    petroleum_plan(seed, &slots).unwrap()
}

fn coast(config: &PlanetConfig) -> u32 {
    config
        .slots
        .iter()
        .find(|s| s.kind == RegionKind::CoastalPort)
        .unwrap()
        .number
}

#[test]
fn nothing_of_the_oil_system_stands_on_the_granite() {
    let config = PlanetConfig::bundled().unwrap();
    let number = coast(&config);
    for seed in (0..300).chain([8141, 0x4348_454d, u64::MAX]) {
        let region = config.generate_region(seed, number).unwrap();
        let mut plan = plans(&config, seed).remove(&number).unwrap_or_default();
        // Whatever the planet rules gave, test a bed and a guaranteed field too.
        plan.bed = Some(chemifacta_world::BedKind::OilShale);
        plan.conventional
            .get_or_insert(chemifacta_world::ConventionalPlan {
                family: chemifacta_world::CrudeFamily::Paraffinic,
                seep: false,
                guaranteed: true,
            });
        let system = region.petroleum_system(seed, number, &plan).unwrap();
        let terrain = region.truth().terrain();
        let geology = |p: Position| terrain.geology_at(terrain.cell_at(p).unwrap());
        assert!(!system.structures.is_empty());
        for s in &system.structures {
            assert_ne!(geology(s.position), Some(Geology::Granite), "seed {seed}");
        }
        for b in &system.beds {
            assert_ne!(geology(b.position), Some(Geology::Granite), "seed {seed}");
        }
    }
}

#[test]
fn the_default_planets_coastal_field_is_where_it_was_before_the_granite() {
    let config = PlanetConfig::bundled().unwrap();
    let number = coast(&config);
    let region = config.generate_region(8141, number).unwrap();
    let plan = plans(&config, 8141).remove(&number).unwrap();
    let system = region.petroleum_system(8141, number, &plan).unwrap();
    let oil = system
        .structures
        .iter()
        .find(|s| s.charge == chemifacta_world::Charge::Oil)
        .unwrap();
    // The PET1d tests drill the port's field at (33153, 25000), inside this trap's closure.
    assert_eq!(
        oil.position,
        Position {
            x_m: 32_750,
            z_m: 25_000
        }
    );
}
