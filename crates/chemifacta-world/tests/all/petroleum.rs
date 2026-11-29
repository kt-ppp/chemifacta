//! PET1b: petroleum systems, their records and what is taken from them.
use chemifacta_core::element::ElementTable;
use chemifacta_world::*;

const ALL_KINDS: [(u32, RegionKind); 6] = [
    (1, RegionKind::SaltLakeBasin),
    (2, RegionKind::CoastalPort),
    (3, RegionKind::CoalIronHills),
    (4, RegionKind::VolcanicField),
    (5, RegionKind::AlluvialPlain),
    (6, RegionKind::AridPlateau),
];

/// A salt-lake region that surely holds a shale bed and an oil field with a
/// seep.
fn full_plan() -> RegionPlan {
    RegionPlan {
        bed: Some(BedKind::OilShale),
        conventional: Some(ConventionalPlan {
            family: CrudeFamily::Paraffinic,
            seep: true,
            guaranteed: true,
        }),
    }
}

fn region_and_system(seed: u64) -> (Region, RegionPetroleum) {
    let region = Region::generate(seed).unwrap();
    let system = region.petroleum_system(seed, 1, &full_plan()).unwrap();
    (region, system)
}

fn oil_field(system: &RegionPetroleum) -> &Structure {
    system
        .structures
        .iter()
        .find(|s| s.charge == Charge::Oil)
        .unwrap()
}

/// A land point `metres` from `from` that satisfies `wanted`.
fn land_point(
    region: &Region,
    system: &RegionPetroleum,
    from: Position,
    metres: u32,
    wanted: impl Fn(Position) -> bool,
) -> Position {
    let mut probe = region.clone();
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz): (i64, i64)| Position {
            x_m: (i64::from(from.x_m) + dx * i64::from(metres)).max(0) as u32,
            z_m: (i64::from(from.z_m) + dz * i64::from(metres)).max(0) as u32,
        })
        .find(|&p| wanted(p) && probe.observe_petroleum(system, p, 10).is_ok())
        .expect("a land point")
}

/// Drill to the end and return the outcome.
fn drill_to_end(
    region: &mut Region,
    system: &RegionPetroleum,
    position: Position,
    target_mm: u32,
) -> (u32, HoleOutcome) {
    let id = region
        .start_borehole(system, position, target_mm, 2)
        .unwrap();
    for day in 1..=1000 {
        if region.drill_borehole(id, 3000, day).unwrap() {
            let hole = region.petroleum().unwrap().hole(id).unwrap();
            return (id, hole.outcome.clone().unwrap());
        }
    }
    panic!("borehole never finished");
}

#[test]
fn every_planet_gets_a_bed_and_a_surface_visible_field_somewhere() {
    let mut bed_regions = std::collections::BTreeSet::new();
    let mut field_regions = std::collections::BTreeSet::new();
    for seed in 0..500_u64 {
        let plans = petroleum_plan(seed, &ALL_KINDS).unwrap();
        assert!(plans.values().any(|p| p.bed.is_some()), "seed {seed}");
        let guaranteed: Vec<_> = plans
            .iter()
            .filter(|(_, p)| p.conventional.is_some_and(|c| c.guaranteed))
            .collect();
        assert_eq!(guaranteed.len(), 1, "seed {seed}");
        let (&n, plan) = guaranteed[0];
        assert!(plan.conventional.unwrap().seep);
        field_regions.insert(n);
        bed_regions.extend(plans.iter().filter(|(_, p)| p.bed.is_some()).map(|p| *p.0));
        // The volcanic field never has petroleum.
        assert_eq!(plans[&4], RegionPlan::default());
        assert!(!plans[&4].has_surface_signs());
    }
    // Which region holds them is drawn, not fixed.
    assert!(field_regions.len() >= 4, "{field_regions:?}");
    assert!(bed_regions.len() >= 4, "{bed_regions:?}");
    // The order of the slots does not matter.
    let mut reversed = ALL_KINDS;
    reversed.reverse();
    assert_eq!(
        petroleum_plan(42, &ALL_KINDS).unwrap(),
        petroleum_plan(42, &reversed).unwrap()
    );
}

#[test]
fn a_seed_gives_one_system_and_reading_it_saves_nothing() {
    for seed in [1_u64, 7, 99, 0x4348_454d] {
        let region = Region::generate(seed).unwrap();
        let before = region.save_json().unwrap();
        let a = region.petroleum_system(seed, 1, &full_plan()).unwrap();
        let b = region.petroleum_system(seed, 1, &full_plan()).unwrap();
        assert_eq!(a, b);
        assert_ne!(
            a,
            region.petroleum_system(seed ^ 1, 1, &full_plan()).unwrap()
        );
        assert_eq!(region.save_json().unwrap(), before);
        assert!(!String::from_utf8_lossy(&before).contains("petroleum"));
        let extent = region.truth().terrain().extent_m();
        let field = oil_field(&a);
        assert!(field.recoverable_g >= 10_000 * 1_000_000);
        assert!(field.recoverable_g <= 1_000_000 * 1_000_000);
        assert!(field.crest_depth_mm <= 480_000);
        for p in a
            .structures
            .iter()
            .map(|s| s.position)
            .chain(a.beds.iter().map(|x| x.position))
            .chain(a.seeps.iter().map(|x| x.position))
        {
            assert!(p.x_m <= extent && p.z_m <= extent);
        }
        assert_eq!(a.beds.len(), 1);
        assert_eq!(a.seeps.len(), 1);
        assert_eq!(a.seeps[0].structure, field.id);
        assert_eq!(
            a.beds[0]
                .organic_ppm
                .values()
                .map(|&v| u64::from(v))
                .sum::<u64>(),
            1_000_000
        );
        // No two anticlines overlap.
        for x in &a.structures {
            for y in &a.structures {
                if x.id < y.id {
                    let reach = u64::from(x.radius_m + y.radius_m);
                    assert!(distance_squared(x.position, y.position) >= reach * reach);
                }
            }
        }
    }
}

#[test]
fn observation_keeps_the_first_copy_and_round_trips() {
    let (mut region, system) = region_and_system(11);
    let seep = &system.seeps[0];
    let id = region.observe_petroleum(&system, seep.position, 3).unwrap();
    let record = region.petroleum().unwrap();
    assert_eq!(record.system, system);
    let note = &record.notes[0];
    assert_eq!((note.id, note.due_day), (id, 3));
    assert!(
        note.findings
            .iter()
            .any(|f| matches!(f, Finding::Seep { seep: s, .. } if *s == seep.id))
    );
    // The bed found at its centre: the assay brackets the truth.
    let bed = system.beds[0].clone();
    region.observe_petroleum(&system, bed.position, 3).unwrap();
    let record = region.petroleum().unwrap();
    let assay = record.notes[1]
        .findings
        .iter()
        .find_map(|f| match f {
            Finding::Outcrop { assay, .. } => Some(assay.clone()),
            _ => None,
        })
        .unwrap();
    let oil = assay.oil_l_per_t;
    assert!(u64::from(bed.oil_l_per_t).abs_diff(oil.value) <= oil.uncertainty);
    // Not known before the results arrive.
    assert!(record.discovered_beds(2).is_empty());
    assert!(record.discovered_beds(3).contains_key(&bed.id));
    // A later call with another system keeps the first copy.
    let mut other = system.clone();
    other.beds.clear();
    region.observe_petroleum(&other, bed.position, 3).unwrap();
    assert_eq!(region.petroleum().unwrap().system, system);
    assert_eq!(
        region.petroleum_system(999, 1, &RegionPlan::default()),
        Ok(system.clone())
    );
    let bytes = region.save_json().unwrap();
    let loaded = Region::load_json(&bytes).unwrap();
    assert_eq!(loaded, region);
    assert_eq!(loaded.save_json().unwrap(), bytes);
}

#[test]
fn mapping_shows_anticlines_without_their_filling() {
    let (mut region, system) = region_and_system(5);
    let field = oil_field(&system).clone();
    let center = field.position;
    let id = region.map_petroleum(&system, center, 25).unwrap();
    let map = region.petroleum().unwrap().maps[id as usize - 1].clone();
    let seen = map
        .anticlines
        .iter()
        .find(|a| a.structure == field.id)
        .unwrap();
    assert!(seen.depth_min_mm <= field.crest_depth_mm);
    assert!(seen.depth_max_mm >= field.crest_depth_mm);
    assert!(seen.position.x_m.abs_diff(field.position.x_m) <= 300);
    assert!(seen.position.z_m.abs_diff(field.position.z_m) <= 300);
    for a in &map.anticlines {
        let s = system.structure(a.structure).unwrap();
        assert!(distance_squared(center, s.position) <= 2000 * 2000);
    }
    // The map's order says nothing of what the structures hold.
    let order: Vec<_> = map
        .anticlines
        .iter()
        .map(|a| (a.position.z_m, a.position.x_m))
        .collect();
    assert!(order.windows(2).all(|w| w[0] <= w[1]));
    // Nothing is known until the map is drawn.
    assert!(region.petroleum_known().maps[0].result.is_none());
    for _ in 0..25 {
        region.advance_day().unwrap();
    }
    let known = region.petroleum_known();
    let (anticlines, outcrops) = known.maps[0].result.as_ref().unwrap();
    assert_eq!(anticlines.len(), map.anticlines.len());
    assert_eq!(outcrops, &map.outcrops);
    // The same map gives the same estimates.
    let again = region.map_petroleum(&system, center, 30).unwrap();
    let second = &region.petroleum().unwrap().maps[again as usize - 1];
    assert_eq!(second.anticlines, map.anticlines);
    assert_eq!(second.outcrops, map.outcrops);
}

#[test]
fn boreholes_strike_what_the_structure_holds() {
    let (mut region, system) = region_and_system(21);
    let field = oil_field(&system).clone();
    let (cap, oil) = (field.gas_cap_radius_m, field.hydrocarbon_radius_m);
    let ring = land_point(&region, &system, field.position, (cap + oil) / 2, |_| true);
    let (id, outcome) = drill_to_end(&mut region, &system, ring, 600_000);
    assert_eq!(outcome.result, HoleResult::Oil);
    let well = outcome.well.unwrap();
    assert_eq!(well.structure, field.id);
    assert!((650_000..=2_600_000).contains(&well.initial_grams_per_day));
    let test = outcome.flow_test.unwrap();
    assert!(test.value.abs_diff(well.initial_grams_per_day) <= test.uncertainty + 1);
    assert!(outcome.crude.is_some());
    assert_eq!(outcome.due_day, outcome.day + 2);
    assert!(outcome.depth_mm >= field.crest_depth_mm);
    assert_eq!(
        region.borehole_next_mm(id, 3000),
        Ok(0),
        "a finished hole goes no further"
    );
    // The same point gives the same strike.
    let (_, second) = drill_to_end(&mut region, &system, ring, 600_000);
    assert_eq!(second.well, outcome.well);
    // Too shallow: nothing.
    let (_, shallow) = drill_to_end(&mut region, &system, ring, 10_000);
    assert_eq!(
        (shallow.result, shallow.depth_mm),
        (HoleResult::Dry, 10_000)
    );
    // Away from every structure: dry to the target.
    let extent = region.truth().terrain().extent_m();
    let mut probe = region.clone();
    let away = region
        .truth()
        .terrain()
        .cells()
        .filter_map(|c| region.truth().terrain().position(c))
        .find(|&p| {
            p.x_m < extent
                && system
                    .structures
                    .iter()
                    .all(|s| distance_squared(p, s.position) > u64::from(s.radius_m).pow(2))
                && probe.observe_petroleum(&system, p, 10).is_ok()
        })
        .unwrap();
    let (_, dry) = drill_to_end(&mut region, &system, away, 30_000);
    assert_eq!((dry.result, dry.depth_mm), (HoleResult::Dry, 30_000));
    // Deeper than the equipment is refused.
    assert!(region.start_borehole(&system, ring, 600_001, 2).is_err());
    // An abandoned hole stays abandoned.
    let open = region.start_borehole(&system, ring, 600_000, 2).unwrap();
    region.drill_borehole(open, 3000, 1).unwrap();
    region.abandon_borehole(open).unwrap();
    assert!(region.abandon_borehole(open).is_err());
    assert!(region.drill_borehole(open, 3000, 2).is_err());
    let bytes = region.save_json().unwrap();
    assert_eq!(Region::load_json(&bytes).unwrap(), region);
}

#[test]
fn water_and_gas_strikes_give_no_well() {
    let (mut region, mut system) = region_and_system(21);
    let field = oil_field(&system).clone();
    // Make sure there is a gas cap at the crest.
    let cap = field.gas_cap_radius_m.max(100);
    system
        .structures
        .iter_mut()
        .find(|s| s.id == field.id)
        .unwrap()
        .gas_cap_radius_m = cap;
    let (_, gas) = drill_to_end(&mut region, &system, field.position, 600_000);
    assert_eq!((gas.result, gas.well), (HoleResult::Gas, None));
    assert_eq!((gas.flow_test, gas.crude), (None, None));
    // Under the trap but outside the oil: the reservoir's water.
    let edge = (field.hydrocarbon_radius_m + field.radius_m) / 2;
    let wet = land_point(&region, &system, field.position, edge, |_| true);
    let (_, water) = drill_to_end(&mut region, &system, wet, 600_000);
    assert_eq!((water.result, water.well), (HoleResult::Water, None));
    // A barren anticline holds water too.
    let barren = system
        .structures
        .iter()
        .find(|s| s.charge == Charge::Barren)
        .unwrap()
        .clone();
    let (_, empty) = drill_to_end(&mut region, &system, barren.position, 600_000);
    assert_eq!((empty.result, empty.well), (HoleResult::Water, None));
    assert_eq!(empty.depth_mm, barren.crest_depth_mm);
    let bytes = region.save_json().unwrap();
    assert_eq!(Region::load_json(&bytes).unwrap(), region);
}

#[test]
fn pumping_never_takes_more_than_the_reservoir_holds() {
    let (mut region, system) = region_and_system(21);
    let field = oil_field(&system).clone();
    let (cap, oil) = (field.gas_cap_radius_m, field.hydrocarbon_radius_m);
    let ring = land_point(&region, &system, field.position, (cap + oil) / 2, |_| true);
    let (id, _) = drill_to_end(&mut region, &system, ring, 600_000);
    let (mut oil_total, mut water_total, mut last_ratio) = (0_u64, 0_u64, 0.0);
    let mut asked = field.recoverable_g / 7;
    loop {
        let (oil_g, water_g) = region.pump_oil(id, asked).unwrap();
        if oil_g == 0 {
            assert_eq!(water_g, 0);
            break;
        }
        let ratio = water_g as f64 / oil_g as f64;
        // Whole grams: flooring may leave the first ratio a hair under 0.1.
        assert!(ratio >= last_ratio - 1e-9 && (0.099_999..=2.0).contains(&ratio));
        last_ratio = ratio;
        oil_total += oil_g;
        water_total += water_g;
        asked = field.recoverable_g / 7 + 1;
    }
    assert_eq!(oil_total, field.recoverable_g);
    let record = region.petroleum().unwrap();
    assert_eq!(record.produced_oil_g[&field.id], oil_total);
    assert_eq!(record.produced_water_g[&field.id], water_total);
    assert_eq!(record.oil_remaining_g(field.id), 0);
    // Bed rock likewise.
    let bed = system.beds[0].clone();
    assert_eq!(region.quarry_bed(bed.id, 1000), Ok(1000));
    assert_eq!(
        region.quarry_bed(bed.id, u64::MAX),
        Ok(bed.reserve_g - 1000)
    );
    assert_eq!(region.quarry_bed(bed.id, 1), Ok(0));
    assert!(region.quarry_bed(77, 1).is_err());
    let bytes = region.save_json().unwrap();
    assert_eq!(Region::load_json(&bytes).unwrap(), region);
}

#[test]
fn a_save_cannot_take_more_than_there_is() {
    let (mut region, system) = region_and_system(3);
    region
        .observe_petroleum(&system, system.beds[0].position, 1)
        .unwrap();
    region.quarry_bed(system.beds[0].id, 5).unwrap();
    let mut save: serde_json::Value = serde_json::from_slice(&region.save_json().unwrap()).unwrap();
    save["region"]["petroleum"]["quarried_g"]["1"] =
        serde_json::json!(system.beds[0].reserve_g + 1);
    assert!(Region::load_json(&serde_json::to_vec(&save).unwrap()).is_err());
}

#[test]
fn a_replaced_well_does_not_start_young_again() {
    let (mut region, system) = region_and_system(21);
    let field = oil_field(&system).clone();
    let (cap, oil) = (field.gas_cap_radius_m, field.hydrocarbon_radius_m);
    let ring = land_point(&region, &system, field.position, (cap + oil) / 2, |_| true);
    let (id, outcome) = drill_to_end(&mut region, &system, ring, 600_000);
    let behaviour = outcome.well.unwrap();
    let mut rates = Vec::new();
    for day in 0..30 {
        assert_eq!(
            region.well_next_oil_g(id).unwrap(),
            well_rate_g(&behaviour, day)
        );
        rates.push(region.pump_well_day(id).unwrap().0);
    }
    assert!(rates.windows(2).all(|w| w[1] <= w[0]));
    assert_eq!(
        region.petroleum().unwrap().hole(id).unwrap().pumped_days,
        30
    );
    assert_eq!(
        region.petroleum().unwrap().produced_oil_g[&field.id],
        rates.iter().sum::<u64>()
    );
    // The result was not yet reported to the player: day 0 of the region.
    assert!(matches!(
        region.petroleum_known().holes[0].state,
        KnownHoleState::Analysing { .. }
    ));
}

#[test]
fn a_beds_yields_stay_within_what_the_rock_holds() {
    let region = Region::generate(0).unwrap();
    let table = ElementTable::builtin().unwrap();
    for kind in [BedKind::OilShale, BedKind::CannelCoal] {
        let range = match kind {
            BedKind::OilShale => (80, 180),
            BedKind::CannelCoal => (150, 300),
        };
        for seed in 0..300_u64 {
            let plan = RegionPlan {
                bed: Some(kind),
                conventional: None,
            };
            let system = region.petroleum_system(seed, 1, &plan).unwrap();
            assert!(system.origin.is_none() && system.structures.is_empty());
            let bed = &system.beds[0];
            let moles = bed_lot(&system, bed.id, 1_000_000)
                .unwrap()
                .element_mol(&table)
                .unwrap();
            // Ammonium sulfate takes two nitrogen per 132.14 g.
            let nitrogen_needed = f64::from(bed.ammonium_sulfate_g_per_t) / 132.14 * 2.0;
            assert!(nitrogen_needed <= 0.75 * moles["N"], "{bed:?}");
            // The oil carries (at 900 g/L, 85 % carbon) well under the carbon.
            let oil_carbon_mol = f64::from(bed.oil_l_per_t) * 900.0 * 0.85 / 12.011;
            assert!(oil_carbon_mol <= 0.8 * moles["C"], "{bed:?}");
            // About the sourced yields (whole-number rounding at the ends).
            assert!(
                (range.0 - 1..=range.1 + 2).contains(&bed.oil_l_per_t),
                "{kind:?} {}",
                bed.oil_l_per_t
            );
            assert!(bed.ammonium_sulfate_g_per_t <= 42_000);
            assert!(bed.ro_hundredths < 65);
        }
    }
    let (_, system) = region_and_system(4);
    let origin = system.origin.unwrap();
    assert!((60..=120).contains(&origin.source_ro_hundredths));
}

#[test]
fn well_decline_follows_the_integer_exponential() {
    let behaviour = WellBehaviour {
        structure: 1,
        initial_grams_per_day: 2_000_000,
        decline_days: 500,
    };
    let mut last = u64::MAX;
    for n in [0_u64, 1, 2, 10, 100, 365, 1000, 5000, 100_000] {
        let rate = well_rate_g(&behaviour, n);
        let expected = 2_000_000.0 * (1.0 - 1.0 / 500.0_f64).powf(n as f64);
        assert!((rate as f64 - expected).abs() <= 1.0 + expected * 1e-9);
        assert!(rate <= last);
        last = rate;
    }
    assert_eq!(well_rate_g(&behaviour, 0), 2_000_000);
}

#[test]
fn lots_carry_every_gram() {
    let (_, system) = region_and_system(8);
    let table = ElementTable::builtin().unwrap();
    let field = oil_field(&system);
    let crude = crude_lot(&system, field.id, 1_234_567).unwrap();
    crude.validate(&table).unwrap();
    assert!((crude.mass_kg(&table).unwrap() - 1234.567).abs() < 1e-9);
    let bed = &system.beds[0];
    let rock = bed_lot(&system, bed.id, 1_000_000).unwrap();
    assert!((rock.mass_kg(&table).unwrap() - 1000.0).abs() < 1e-9);
    let mineral: f64 = rock.unresolved_kg().values().sum();
    assert!((mineral - f64::from(bed.mineral_ppm) / 1000.0).abs() < 1e-9);
    assert!(rock.element_mol(&table).unwrap()["C"] > 0.0);
    assert!(crude_lot(&system, 99, 1).is_err());
    assert!(bed_lot(&system, 99, 1).is_err());
}
