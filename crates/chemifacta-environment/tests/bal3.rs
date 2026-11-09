//! BAL3: a river reach restores the holdup that withdrawals took from its
//! arriving water before the rest flows on. Before BAL3 a reach discharged
//! its whole arriving volume, so every withdrawal lowered its holdup for good
//! and a factory intake ran dry once the withdrawals summed to one day of the
//! river's flow, however large the flow (docs/economy/BAL3.md).
use chemifacta_environment::*;
use chemifacta_world::Region;
use std::collections::BTreeMap;

fn forcing(day: u64, emissions: Vec<Emission>) -> DayForcing {
    DayForcing {
        day,
        emissions,
        rain_mm_day: 0.0,
        withdrawals_liters: BTreeMap::new(),
    }
}
fn region_environment() -> Environment {
    Environment::from_region(Region::generate(0x4348454d).unwrap().truth()).unwrap()
}
fn reach_day(report: &DayReport, node: u32) -> &WaterDay {
    report.water.iter().find(|w| w.id == node).unwrap()
}
/// One day of a reach's own natural water (the M13 calendar slices).
fn natural_slice(env: &Environment, node: u32, day: u64) -> u128 {
    let annual = env.water_nodes()[&node].annual_input.water_mass().0;
    let phase = u128::from((day - 1) % 365);
    annual * (phase + 1) / 365 - annual * phase / 365
}

#[test]
fn every_initial_reach_holds_exactly_its_holdup() {
    // So without withdrawals the BAL3 rule never keeps arriving water and
    // every M13 result stays as before.
    let env = region_environment();
    let mut reaches = 0;
    for (id, node) in env.water_nodes() {
        match node.kind {
            WaterKind::Reach => {
                assert_eq!(env.reach_holdup(*id), Some(node.stock.water_mass()), "{id}");
                reaches += 1;
            }
            WaterKind::Lake { .. } => assert_eq!(env.reach_holdup(*id), None),
        }
    }
    assert!(reaches > 1000);
}

#[test]
fn withdrawals_below_the_flow_are_restored_every_day_for_two_years() {
    let mut env = region_environment();
    let node = env.intakes()[0].water_node;
    let holdup = env.reach_holdup(node).unwrap().0;
    // A tenth of one day of the river's flow at the intake, every day: the
    // sum passes the holdup on day 11, when the intake ran dry before BAL3.
    let liters = u64::try_from(holdup / 10 / 1_000_000_000).unwrap();
    assert!(liters > 0);
    for day in 1..=730 {
        let parcel = env.extract_water(node, liters).unwrap();
        assert_eq!(parcel.water_mass().0, u128::from(liters) * 1_000_000_000);
        let report = env.advance_day(forcing(day, vec![])).unwrap();
        let w = reach_day(&report, node);
        // The arriving water first restores the withdrawn volume; only the
        // rest flows on, so the river below carries the flow less the intake.
        assert_eq!(
            w.before_water.0,
            holdup - u128::from(liters) * 1_000_000_000
        );
        assert_eq!(w.after_water.0, holdup);
        assert_eq!(
            w.discharged.water_mass().0,
            w.incoming_water.0 - u128::from(liters) * 1_000_000_000
        );
        assert!(env.conservation_audit().unwrap().balanced);
    }
    assert_eq!(
        env.water_nodes()[&node].stock.water_mass().0,
        holdup,
        "the intake reach holds its holdup after two years"
    );
}

#[test]
fn nearly_the_whole_flow_can_be_taken_but_never_more_than_the_holdup() {
    let mut env = region_environment();
    let node = env.intakes()[0].water_node;
    let holdup = env.reach_holdup(node).unwrap().0;
    // The reach holds one day of its flow: more than that in one day is
    // refused (a physical limit of the model, not a rule).
    let all = u64::try_from(holdup / 1_000_000_000).unwrap();
    let error = env.clone().extract_water(node, all + 1).unwrap_err();
    assert!(error.to_string().contains("water withdrawal exceeds stock"));
    // 99% of it every day: the arriving water restores it each day and the
    // river below carries only the rest.
    let liters = all * 99 / 100;
    for day in 1..=60 {
        env.extract_water(node, liters).unwrap();
        let report = env.advance_day(forcing(day, vec![])).unwrap();
        let w = reach_day(&report, node);
        assert_eq!(w.after_water.0, holdup, "day {day}");
        assert_eq!(
            w.discharged.water_mass().0,
            w.incoming_water.0 - u128::from(liters) * 1_000_000_000
        );
    }
    // With the intake closed the reach passes its whole arriving volume again.
    let report = env.advance_day(forcing(61, vec![])).unwrap();
    let w = reach_day(&report, node);
    assert_eq!(w.discharged.water_mass(), w.incoming_water);
    assert_eq!(w.after_water.0, holdup);
    assert!(env.conservation_audit().unwrap().balanced);
}

#[test]
fn arriving_water_previews_the_next_update_exactly() {
    let mut env = region_environment();
    let lake = env.lake_node().unwrap();
    let intake = env.intakes()[0].water_node;
    // Deficits at several reaches, including two on the same river.
    let downstream = env.water_nodes()[&intake].downstream.unwrap();
    let mut reaches: Vec<u32> = vec![intake];
    if downstream != lake {
        reaches.push(downstream);
    }
    assert_eq!(reaches.len(), 2, "the intake is not next to the lake");
    let mut kept_days = 0;
    reaches.extend(
        env.water_nodes()
            .iter()
            .filter(|(_, n)| matches!(n.kind, WaterKind::Reach))
            .filter(|(_, n)| n.stock.water_mass().0 >= 2_000_000_000)
            .map(|(id, _)| *id)
            .step_by(997)
            .take(5),
    );
    for day in 1..=3 {
        // Nearly all of the intake and the reach below it (whose arrival is
        // then smaller than its deficit, so it keeps all of it), half of
        // the others.
        for (i, &node) in reaches.iter().enumerate() {
            let water = env.water_nodes()[&node].stock.water_mass().0;
            let share = if i < 2 { 99 } else { 50 };
            let liters = u64::try_from(water * share / 100 / 1_000_000_000).unwrap();
            env.extract_water(node, liters).unwrap();
        }
        // Wastewater into the intake reach and directly into the lake.
        let emissions = vec![
            Emission {
                day,
                facility_id: 7,
                port: "wastewater".into(),
                position: env.water_nodes()[&intake].position,
                release: Release::Water(intake),
                stock: Stock::water(1234),
            },
            Emission {
                day,
                facility_id: 7,
                port: "lake".into(),
                position: env.water_nodes()[&lake].position,
                release: Release::Water(lake),
                stock: Stock::water(5),
            },
        ];
        let previews: Vec<(u32, u128)> = reaches
            .iter()
            .chain([&lake])
            .map(|&n| (n, env.arriving_water(n, day, &emissions).unwrap().0))
            .collect();
        let kept_all = env.reach_holdup(downstream).is_some_and(|h| {
            let w = env.water_nodes()[&downstream].stock.water_mass().0;
            h.0 - w >= previews[1].1 + natural_slice(&env, downstream, day)
        });
        let report = env.advance_day(forcing(day, emissions)).unwrap();
        if kept_all {
            assert!(reach_day(&report, downstream).discharged.water_mass().0 == 0);
            kept_days += 1;
        }
        for (node, preview) in previews {
            let natural = natural_slice(&env, node, day);
            assert_eq!(
                reach_day(&report, node).incoming_water.0,
                preview + natural,
                "day {day} node {node}"
            );
        }
    }
    assert!(kept_days > 0, "a reach kept all of its arriving water");
    assert!(env.arriving_water(u32::MAX, 4, &[]).is_err());
}
