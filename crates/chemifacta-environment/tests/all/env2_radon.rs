//! ENV2 (docs/process/ENV2.md): radon-222 in the region's air.
use chemifacta_environment::*;
use std::collections::BTreeMap;

fn env() -> Environment {
    Environment::new(
        0,
        vec![WaterNode {
            id: 1,
            position: Point { x_m: 0, z_m: 0 },
            downstream: None,
            kind: WaterKind::Reach,
            stock: Stock::water(1000),
            annual_input: Stock::water(365),
        }],
        vec![],
        vec![],
        vec![],
        AirModel::bundled().unwrap(),
    )
    .unwrap()
}
fn day(env: &mut Environment, n: u64) {
    env.advance_day(DayForcing {
        day: n,
        emissions: vec![],
        rain_mm_day: 0.0,
        withdrawals_liters: BTreeMap::new(),
    })
    .unwrap();
}
fn source(day: u64, id: u64, atoms: u128) -> RadonEmission {
    RadonEmission {
        day,
        facility_id: id,
        port: "stack".into(),
        position: Point { x_m: 0, z_m: 0 },
        atoms,
    }
}

#[test]
fn a_day_of_radon_is_decayed_or_exported_in_whole_atoms() {
    let mut e = env();
    day(&mut e, 1);
    e.receive_radon(1, vec![source(1, 7, 1_000_000_000_007), source(1, 8, 3)])
        .unwrap();
    let l = e.radon_ledger();
    assert_eq!(l.received, 1_000_000_000_010);
    assert!(l.balanced());
    // 1 - exp(-lambda * 50 km / 2 m/s) = 5.1 %, rounded down per source.
    let f = e.air_model().radon_range_decay_fraction().unwrap();
    assert!((f - 0.0511).abs() < 5e-4, "{f}");
    assert!(
        l.decayed >= (1_000_000_000_007.0 * f) as u128 - 1
            && l.decayed <= (1_000_000_000_010.0 * f) as u128
    );
    assert!(e.validate().is_ok());
    // The next day starts with no sources; the ledger keeps its totals.
    day(&mut e, 2);
    assert!(e.last_radon().is_empty());
    assert_eq!(e.radon_ledger().received, 1_000_000_000_010);
}

#[test]
fn a_few_atoms_leave_whole() {
    let mut e = env();
    day(&mut e, 1);
    e.receive_radon(1, vec![source(1, 1, 3)]).unwrap();
    assert_eq!(e.radon_ledger().decayed, 0);
    assert_eq!(e.radon_ledger().exported, 3);
}

#[test]
fn bad_radon_changes_nothing() {
    let mut e = env();
    day(&mut e, 1);
    let before = e.clone();
    assert!(e.receive_radon(2, vec![source(2, 1, 5)]).is_err());
    assert!(e.receive_radon(1, vec![source(1, 1, 0)]).is_err());
    assert!(
        e.receive_radon(1, vec![source(1, 1, 5), source(1, 1, 5)])
            .is_err()
    );
    assert_eq!(e, before);
}

#[test]
fn radon_is_saved_and_a_save_without_it_is_unchanged() {
    let mut a = env();
    day(&mut a, 1);
    let plain = a.save_json().unwrap();
    assert!(!String::from_utf8_lossy(&plain).contains("radon"));
    let mut b = a.clone();
    b.receive_radon(1, vec![source(1, 9, 123_456_789_012_345_678_901)])
        .unwrap();
    for bytes in [b.save_json().unwrap(), b.save_json_v2().unwrap()] {
        let back = Environment::load_json(&bytes).unwrap();
        assert_eq!(back, b);
        assert_eq!(back.radon_ledger(), b.radon_ledger());
        assert_eq!(back.last_radon(), b.last_radon());
    }
    assert_eq!(Environment::load_json(&plain).unwrap(), a);
}

#[test]
fn ground_concentration_falls_with_the_decay_of_the_way() {
    let mut e = env();
    day(&mut e, 1);
    let atoms = 10u128.pow(18);
    e.receive_radon(1, vec![source(1, 1, atoms)]).unwrap();
    let near = e
        .radon_ground_bq_m3(Point { x_m: 100, z_m: 0 })
        .unwrap()
        .unwrap();
    let far = e
        .radon_ground_bq_m3(Point {
            x_m: 40_000,
            z_m: 0,
        })
        .unwrap()
        .unwrap();
    assert!(near > far && far > 0.0);
    // Upwind and out of range: no figure.
    assert!(
        e.radon_ground_bq_m3(Point { x_m: -100, z_m: 0 })
            .unwrap()
            .is_none()
    );
    assert!(
        e.radon_ground_bq_m3(Point {
            x_m: 60_000,
            z_m: 0
        })
        .unwrap()
        .is_none()
    );
    // Without the decay the plume would give lambda * atoms/s / (pi u sy sz).
    let a = e.air_model();
    let x = 40_000.0;
    let (sy, sz) = (
        a.sigma_y_intercept_m + a.sigma_y_slope * x,
        a.sigma_z_intercept_m + a.sigma_z_slope * x,
    );
    let lambda = radon_decay_constant().unwrap();
    let plain = lambda * (atoms as f64 / 86_400.0) / (std::f64::consts::PI * a.speed() * sy * sz);
    let decayed = plain * (-lambda * x / a.speed()).exp();
    assert!((far - decayed).abs() < 1e-9 * decayed, "{far} {decayed}");
}
