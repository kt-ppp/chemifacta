//! NUC1f: shields and distance lower the workers' dose, the roster spreads it,
//! none of it passes the stated limit (the works stands instead), a spill or a
//! dust release lies on the floor until it is cleaned up, and every account
//! stays balanced and deterministic.
use crate::nuc1d_works::{Site, mass_numbers, site, uraninite_ore};
use chemifacta_core::nuclear::dose::{Shield, ShieldMaterial};
use chemifacta_economy::{
    LedgerRegion,
    regional::works::{
        IncidentKind, NucRecord, NucSafeguard, NucStation, RADIOACTIVE_RESIDUE, WorksKind,
        WorksReason, nuc_accident_rolls,
    },
};

const SEED: u64 = 0x4348_454d;
const LIMIT: f64 = 20.0;

/// A uranium works of 10 t a day with ore for `days`.
fn works(seed: u64, days: u64) -> (Site, u64) {
    let mut s = site(seed);
    let u = s.build(WorksKind::UraniumWorks, 10_000_000);
    s.give("ore-1", uraninite_ore(10_000.0 * days as f64));
    (s, u)
}

fn record(s: &Site, id: u64) -> NucRecord {
    s.industry.works()[&id]
        .last
        .as_ref()
        .unwrap()
        .nuc
        .clone()
        .unwrap()
}

fn lead(cm: f64) -> Option<Shield> {
    Some(Shield {
        material: ShieldMaterial::Lead,
        thickness_cm: cm,
    })
}

fn put(s: &mut Site, id: u64, station: NucStation, shield: Option<Shield>) -> u64 {
    s.industry
        .set_nuc_shield(id, station, shield, &mut s.economy, LedgerRegion::HOME)
        .unwrap()
}

#[test]
fn distance_and_shields_lower_the_dose_and_cost_hands_and_silver() {
    let (mut open, u) = works(SEED, 2);
    open.day();
    let base = record(&open, u);
    assert!(base.dose_msv > 0.0);
    assert_eq!(base.needed, base.roster);

    // Twice both distances: a quarter of the dose, half as many hands again.
    let (mut far, u) = works(SEED, 2);
    far.industry
        .set_nuc_distance(u, NucStation::Feed, 4.0)
        .unwrap();
    far.industry
        .set_nuc_distance(u, NucStation::Product, 2.0)
        .unwrap();
    assert!(
        far.industry
            .set_nuc_distance(u, NucStation::Feed, 1.0)
            .is_err()
    );
    assert!(
        far.industry
            .set_nuc_distance(u, NucStation::Feed, 11.0)
            .is_err()
    );
    far.day();
    let r = record(&far, u);
    assert!((r.dose_msv * 4.0 / base.dose_msv - 1.0).abs() < 1e-9);
    assert_eq!(r.needed, (base.needed * 3).div_ceil(2));

    let (mut behind, u) = works(SEED, 2);
    let first = put(&mut behind, u, NucStation::Feed, lead(5.0));
    // Thicker of the same material pays only the added lead.
    let more = put(&mut behind, u, NucStation::Feed, lead(10.0));
    assert!(first > 0 && first.abs_diff(more) <= 1);
    put(&mut behind, u, NucStation::Product, lead(5.0));
    for wrong in [lead(31.0), lead(0.0)] {
        assert!(
            behind
                .industry
                .quote_nuc_shield(u, NucStation::Feed, wrong)
                .is_err()
        );
    }
    behind.day();
    assert!(record(&behind, u).dose_msv < 0.1 * base.dose_msv);
}

#[test]
fn no_worker_passes_the_limit_and_the_works_stands_instead() {
    let (mut s, u) = works(SEED, 150);
    let mut stopped = None;
    for day in 1..=130 {
        s.day();
        if s.industry.works()[&u].reason == Some(WorksReason::DoseLimit) {
            stopped = Some(day);
            break;
        }
    }
    let day = stopped.expect("the works reaches the limit");
    // 1 % uraninite at 10 t a day is about 0.5 mSv a day a worker: some weeks.
    let a_day = record(&s, u).dose_msv;
    assert!(
        (day as f64 - LIMIT / a_day - 1.0).abs() < 3.0,
        "stopped on day {day}, {a_day} mSv a day"
    );
    let doses = s.industry.nuc_worker_doses(u).unwrap();
    assert!(doses.iter().all(|d| *d <= LIMIT && *d > 0.9 * LIMIT));

    // Fresh hands on the roster: it works again, and they are paid.
    let crew = s.industry.nuc_staffing(u).unwrap().needed;
    s.industry.set_nuc_roster(u, 2.0).unwrap();
    assert!(s.industry.set_nuc_roster(u, 0.5).is_err());
    assert!(s.industry.set_nuc_roster(u, 6.0).is_err());
    s.day();
    assert!(s.industry.works()[&u].reason.is_none());
    let r = record(&s, u);
    assert_eq!((r.needed, r.roster), (crew, 2 * crew));
    // The day's crew were the fresh ones.
    assert!(r.dose_year_msv < 1.0, "{}", r.dose_year_msv);
    assert!(
        s.industry
            .nuc_worker_doses(u)
            .unwrap()
            .iter()
            .all(|d| *d <= LIMIT)
    );
}

#[test]
fn the_roster_takes_turns() {
    let (mut s, u) = works(SEED, 12);
    s.industry.set_nuc_roster(u, 2.0).unwrap();
    for _ in 0..10 {
        s.day();
    }
    let doses = s.industry.nuc_worker_doses(u).unwrap();
    let a_day = record(&s, u).dose_msv;
    let (low, high) = doses
        .iter()
        .fold((f64::MAX, 0.0_f64), |(l, h), d| (l.min(*d), h.max(*d)));
    // Ten days over twice the crew: five days each.
    assert!((high / (5.0 * a_day) - 1.0).abs() < 0.01, "{high} {a_day}");
    assert!(low > 0.99 * high);
}

/// A seed whose first day rolls an accident for the first works built, with the
/// roll between `from` and `to`.
fn seed_with(id: u64, dust: bool, from: f64, to: f64) -> u64 {
    (1..2_000_000)
        .find(|seed| {
            let (s, d) = nuc_accident_rolls(*seed, 1, id);
            let (hit, other) = if dust { (d, s) } else { (s, d) };
            hit >= from && hit < to && other >= 0.0001
        })
        .expect("a seed with the accident")
}

#[test]
fn a_spill_and_dust_lie_on_the_floor_until_cleaned_up() {
    let id = works(SEED, 1).1;
    for (dust, kind, guard) in [
        (
            false,
            IncidentKind::RadioactiveSpill,
            NucSafeguard::DripTray,
        ),
        (
            true,
            IncidentKind::RadioactiveDust,
            NucSafeguard::DustEnclosure,
        ),
    ] {
        let seed = seed_with(id, dust, 0.0, 0.0001);
        let (mut s, u) = works(seed, 40);
        assert_eq!(u, id);
        s.day();
        let r = record(&s, u);
        assert_eq!(r.accidents.len(), 1);
        assert_eq!(r.accidents[0].kind, kind);
        assert!(r.accidents[0].floor_kg > 0.0 && r.accidents[0].floor_bq > 0.0);
        assert_eq!(r.accidents[0].air_kg > 0.0, dust);
        assert_eq!(r.floor_msv, 0.0);
        let log = s.industry.incidents();
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].activity_bq, Some(r.accidents[0].floor_bq));
        assert_eq!(s.industry.outstanding_advice(&log[0]).len(), 1);
        let floor = s.industry.nuc_contamination().unwrap();
        assert_eq!(floor.len(), 1);
        assert!(floor[0].kg > 0.0 && floor[0].dose_msv_per_h > 0.0);
        // It adds to the dose, and a month keeps the account balanced.
        for _ in 0..30 {
            s.day();
        }
        assert!(record(&s, u).floor_msv > 0.0);
        let nuclei = mass_numbers(&s);
        let held = s.kg(RADIOACTIVE_RESIDUE);
        let paid = s
            .industry
            .clean_nuc_floor(&s.region, u, &mut s.economy, LedgerRegion::HOME)
            .unwrap();
        assert!(paid > 0 && s.kg(RADIOACTIVE_RESIDUE) > held);
        assert!(s.industry.nuc_contamination().unwrap().is_empty());
        assert!(s.industry.works_audit().unwrap().balanced);
        assert!((mass_numbers(&s) / nuclei - 1.0).abs() < 1e-9);
        assert!(
            s.industry
                .clean_nuc_floor(&s.region, u, &mut s.economy, LedgerRegion::HOME)
                .is_err()
        );
        s.day();
        assert_eq!(record(&s, u).floor_msv, 0.0);

        // The safeguard halves the chance: a roll in the upper half no longer happens.
        let seed = seed_with(id, dust, 0.00005, 0.0001);
        let (mut s, u) = works(seed, 2);
        let cost = s
            .industry
            .add_nuc_safeguard(u, guard, &mut s.economy, LedgerRegion::HOME)
            .unwrap();
        assert!(cost > 0);
        assert!(
            s.industry
                .add_nuc_safeguard(u, guard, &mut s.economy, LedgerRegion::HOME)
                .is_err()
        );
        s.day();
        assert!(record(&s, u).accidents.is_empty());
    }
}

#[test]
fn the_same_settings_and_days_give_the_same_state_and_it_reads_back() {
    let id = works(SEED, 1).1;
    let seed = seed_with(id, false, 0.0, 0.0001);
    let run = || {
        let (mut s, u) = works(seed, 20);
        put(&mut s, u, NucStation::Feed, lead(2.0));
        s.industry
            .set_nuc_distance(u, NucStation::Product, 3.0)
            .unwrap();
        s.industry.set_nuc_roster(u, 1.5).unwrap();
        for _ in 0..15 {
            s.day();
        }
        serde_json::to_string(&s.industry).unwrap()
    };
    let one = run();
    assert_eq!(one, run());
    let back: chemifacta_economy::regional::RegionalIndustry = serde_json::from_str(&one).unwrap();
    assert_eq!(one, serde_json::to_string(&back).unwrap());
}
