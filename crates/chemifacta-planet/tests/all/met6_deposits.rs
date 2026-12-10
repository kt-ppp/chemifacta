//! MET6: the silver vein of the volcanic region lies clear of every other deposit whatever the
//! planet seed, the older deposits of the default seed (the cinnabar included) stay where they
//! were, and the ore it gives is what the patio core takes.
use chemifacta_core::metallurgy::amalgam::PatioAmounts;
use chemifacta_economy::regional::mine::analysed_ore_lot;
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_world::{
    Estimate, Geology, Measurement, Mineral, Property, SurveyArea, SurveyId, SurveyMethod,
    SurveyReport, SurveyTarget,
};

const PLACED: [(RegionNumber, Mineral, Geology); 1] = [(4, Mineral::Acanthite, Geology::Volcanic)];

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

fn lot_mass(lot: &chemifacta_core::metallurgy::lot::Lot) -> f64 {
    lot.mass_kg(&chemifacta_core::element::ElementTable::builtin().unwrap())
        .unwrap()
        * 1000.0
}

/// The cinnabar of the default seed (FNV-1a 64 of its debug line) is where it was before MET6.
#[test]
fn the_cinnabar_of_the_default_seed_is_where_it_was() {
    let config = PlanetConfig::bundled().unwrap();
    let region = config.generate_region(8141, 4).unwrap();
    let d = region
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::Cinnabar)
        .unwrap();
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in format!("8141 4 {d:?}\n").bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    assert_eq!(hash, CINNABAR_HASH);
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
        let (a, inert) = PatioAmounts::of_lot(&lot).unwrap();
        assert!(a.ag2s > 0.0 && a.agcl > 0.0 && a.fes2 > 0.0 && a.sio2 > 0.0 && inert.is_empty());
        // Silver 0.09 to 0.3 % of the ore, as the ores of the patio process.
        let ag = a.silver_mol() * 107.8682;
        let mass = lot_mass(&lot);
        assert!((0.0008..0.0035).contains(&(ag / mass)), "{}", ag / mass);
    }
}
const CINNABAR_HASH: u64 = 14470298218520076243;
