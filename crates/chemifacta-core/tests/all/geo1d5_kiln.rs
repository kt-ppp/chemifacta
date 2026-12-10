//! GEO1d-5: the porcelain kiln's heat balance (docs/process/GEO1d5.md).
use chemifacta_core::{
    element::ElementTable,
    kiln::{self, SECONDS_PER_DAY},
    metallurgy::{
        carbonization,
        lot::{Component, Lot, species_molar_mass},
        thermo::Species,
    },
    porcelain::MATERIAL_BODY,
};

fn e() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn coal() -> Lot {
    let entry = carbonization::pilot()
        .unwrap()
        .entries
        .iter()
        .find(|x| x.sample == "usbm-b510-390")
        .unwrap();
    Lot::coal(&entry.analysis(), 1.0, &e()).unwrap()
}

fn body(parts: &[(Species, f64)]) -> Lot {
    let e = e();
    Lot::new(
        MATERIAL_BODY,
        "test",
        parts
            .iter()
            .map(|(s, kg)| Component::Phase {
                species: *s,
                mol: kg / species_molar_mass(*s, &e).unwrap(),
            })
            .collect(),
    )
}

fn hard_paste(kg: f64) -> Lot {
    body(&[
        (Species::Kaolinite, 0.5 * kg),
        (Species::Quartz, 0.25 * kg),
        (Species::Microcline, 0.25 * kg),
    ])
}

/// The day closes: fuel x net heat = process heat + wall loss, and the wall loss is the lime
/// kiln's calibration scaled to the body's size and the kiln's temperature.
#[test]
fn the_porcelain_days_fuel_closes_its_heat_balance() {
    let fuel = kiln::fuel(&coal(), &e()).unwrap();
    let (fired, heat) =
        kiln::porcelain_day(&hard_paste(500.0), 1300.0, 8.0, 0.5, &fuel, &e()).unwrap();
    assert!(
        (heat.fuel_kg * heat.net_j_per_kg - heat.process_j - heat.wall_j).abs()
            < 1e-6 * heat.wall_j
    );
    let wall = kiln::porcelain_wall_w(0.5, 1300.0).unwrap() * SECONDS_PER_DAY;
    assert!((heat.wall_j - wall).abs() < 1e-9 * wall);
    // A bigger kiln loses more, but less per tonne (2/3 power); a hotter one loses more.
    let big = kiln::porcelain_wall_w(5.0, 1300.0).unwrap();
    let small = kiln::porcelain_wall_w(0.5, 1300.0).unwrap();
    assert!(big > small && big < 10.0 * small);
    assert!(kiln::porcelain_wall_w(0.5, 1400.0).unwrap() > small);
    // The process heat is the dehydroxylation of the kaolinite, to the order of 150 kJ/mol
    // (138 kJ/mol to the oxides, 148 to mullite), and the steam's sensible heat.
    let kaolinite_mol = 250.0 / species_molar_mass(Species::Kaolinite, &e()).unwrap();
    let per_mol = heat.process_j / kaolinite_mol / 1000.0;
    assert!(per_mol > 130.0 && per_mol < 260.0, "{per_mol}");
    assert!(fired.state.absorption_percent().unwrap() >= 0.0);
}

/// The kiln's range is the data's: a firing outside it is refused, and the same body fired
/// hotter is not heated more cheaply.
#[test]
fn the_porcelain_kiln_refuses_a_firing_outside_its_range() {
    let fuel = kiln::fuel(&coal(), &e()).unwrap();
    for (c, h) in [(900.0, 8.0), (1600.0, 8.0), (1300.0, 0.0), (1300.0, 100.0)] {
        assert!(
            kiln::porcelain_day(&hard_paste(500.0), c, h, 0.5, &fuel, &e()).is_err(),
            "{c} {h}"
        );
    }
    let at = |c| {
        kiln::porcelain_day(&hard_paste(500.0), c, 8.0, 0.5, &fuel, &e())
            .unwrap()
            .1
            .fuel_kg
    };
    assert!(at(1400.0) > at(1200.0));
}
