//! ENV2: the radon of the nuclear works' stacks and of the radioactive lots
//! lying on the land goes to the region's air (the environment's radon ledger),
//! in whole atoms, and the works' element account stays balanced. A save made
//! before it keeps the radon in its lots.
use crate::nuc1d_works::{Site, mass_numbers, site, uraninite_ore};
use chemifacta_core::nuclear::NuclideTable;
use chemifacta_economy::{
    LedgerRegion,
    regional::{RegionalIndustry, works::WorksKind},
};

const SEED: u64 = 0x4348_454d;
const AVOGADRO: f64 = 6.022_140_76e23;

fn running() -> Site {
    let mut s = site(SEED);
    s.build(WorksKind::UraniumWorks, 200_000);
    s.build(WorksKind::RadiumRoom, 50_000);
    s.give("ore-1", uraninite_ore(4_000.0));
    s
}

fn radon_mol_of_account(s: &Site) -> f64 {
    s.industry
        .works_audit()
        .unwrap()
        .emitted
        .element_mol
        .get("Rn")
        .copied()
        .unwrap_or(0.0)
}

#[test]
fn the_stack_radon_reaches_the_environment_and_every_account_closes() {
    let mut s = running();
    let mut received_by_day = Vec::new();
    for _ in 0..4 {
        s.day();
        let ledger = s.industry.environment().radon_ledger().clone();
        assert!(ledger.balanced());
        received_by_day.push(ledger.received);
    }
    let ledger = s.industry.environment().radon_ledger();
    assert!(ledger.received > 0, "no radon reached the environment");
    assert!(ledger.decayed > 0 && ledger.exported > ledger.decayed);
    // The works' account holds exactly the atoms the environment received.
    let account = radon_mol_of_account(&s) * AVOGADRO;
    assert!(
        (account - ledger.received as f64).abs() <= 1e-9 * account.max(1.0),
        "{account} {}",
        ledger.received
    );
    // The radon's atoms left the lots: some nuclei are still held (the radium goes on).
    assert!(mass_numbers(&s) > 0.0);
    // Today's sources are on record, with the port and the position.
    let last = s.industry.environment().last_radon();
    assert!(
        last.iter()
            .all(|r| r.port.starts_with("radon:") && r.atoms > 0)
    );
    let _ = received_by_day;
}

#[test]
fn radon_from_the_ground_leaves_at_the_emanation() {
    let mut s = running();
    for _ in 0..4 {
        s.day();
    }
    let at = s.at;
    s.industry
        .dispose_radioactive_stores(&s.region, &mut s.economy, LedgerRegion::HOME, at)
        .unwrap();
    // Radium decays on for years; after 60 days the radon is at its balance:
    // the ground gives `emanation` of what its radium makes.
    for _ in 0..60 {
        s.day();
    }
    let sites = s.industry.radioactive_sites(&s.region).unwrap();
    let ra: f64 = sites.iter().map(|x| x.bq["Ra-226"]).sum();
    let last = s.industry.environment().last_radon();
    let from_ground: f64 = last
        .iter()
        .filter(|r| r.port.starts_with("radon:disposal-radioactive-"))
        .map(|r| r.atoms as f64)
        .sum();
    let t = NuclideTable::builtin().unwrap();
    let _ = &t;
    let expected = 0.2 * ra * 86_400.0;
    assert!(
        (from_ground / expected - 1.0).abs() < 0.03,
        "{from_ground} {expected}"
    );
    assert!(s.industry.environment().radon_ledger().balanced());
}

#[test]
fn a_game_without_the_flag_keeps_its_radon_in_the_lots() {
    let mut s = running();
    s.day();
    let mut json = serde_json::to_value(&s.industry).unwrap();
    assert_eq!(json["radon_to_air"], true);
    json.as_object_mut().unwrap().remove("radon_to_air");
    s.industry = serde_json::from_value::<RegionalIndustry>(json).unwrap();
    let received = s.industry.environment().radon_ledger().received;
    for _ in 0..3 {
        s.day();
    }
    assert_eq!(s.industry.environment().radon_ledger().received, received);
    assert!(s.industry.environment().last_radon().is_empty());
}

#[test]
fn the_radon_is_deterministic() {
    let run = || {
        let mut s = running();
        for _ in 0..5 {
            s.day();
        }
        (
            serde_json::to_string(&s.industry).unwrap(),
            s.industry.environment().radon_ledger().clone(),
        )
    };
    assert_eq!(run(), run());
}
