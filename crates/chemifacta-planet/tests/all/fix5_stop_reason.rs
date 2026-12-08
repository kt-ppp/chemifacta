//! FIX5 (docs/process/FIX5.md): a FERM2 works that makes nothing gives the reason that is
//! really short, not the one the search for a smaller day happened to try last.
use crate::elec2d_works::{audits, item_kg, works_of};
use crate::ferm2_works;
use crate::hp1f_coal_ammonia::{planet, step, wettest};
use chemifacta_core::provisions::works::{GlueRaw, GlueSetting, GlueTarget};
use chemifacta_economy::{
    LedgerCategory, SUPPLY_BONE, SUPPLY_HIDE,
    regional::works::{self, FermState, WorksKind, WorksReason},
};
use chemifacta_planet::World;

#[test]
fn a_glue_works_without_coal_asks_for_coal() {
    for (supply, raw) in [(SUPPLY_HIDE, GlueRaw::Hide), (SUPPLY_BONE, GlueRaw::Bone)] {
        let mut world = planet();
        world
            .economy_mut()
            .credit(LedgerCategory::Sale, 800_000_000, "FIX5 test capital")
            .unwrap();
        let site = wettest(&world, 3).1;
        // More than a day's stock, and less: coal is what is missing either way.
        for (order, kg) in [(400.0, 200_000), (20.0, 200_000)] {
            world.set_animal_order(3, supply, order).unwrap();
            let id = world
                .build_ferm_works(
                    3,
                    WorksKind::GlueWorks,
                    site,
                    kg,
                    FermState::glue(GlueSetting {
                        raw,
                        target: GlueTarget::Gelatin,
                    }),
                )
                .unwrap();
            world
                .with_region(3, |_, industry, _| {
                    industry.receive_animal(supply, (order * 1e9) as u128)?;
                    Ok(())
                })
                .unwrap();
            world.advance_day().unwrap();
            audits(&world);
            let reason = works_of(&world, 3, id).reason;
            assert_eq!(reason, Some(WorksReason::NoFuel), "{raw:?} {order} kg");
        }
    }
}

/// The reasons of the works with its wages just covered and little more: find
/// the least silver that pays the wages, then look a few silver above it.
fn reasons_short_of_silver(
    world: &mut World,
    region: u32,
    id: u64,
    mut advance: impl FnMut(&mut World),
) -> Vec<Option<WorksReason>> {
    let save = world.save_json().unwrap();
    let mut reason_with = |left: u64| {
        let mut trial = World::load_json(&save).unwrap();
        let all = trial.economy().funds();
        trial
            .economy_mut()
            .expense(LedgerCategory::Reagent, all - left, "FIX5 drain")
            .unwrap();
        advance(&mut trial);
        works_of(&trial, region, id).reason
    };
    let (mut low, mut high) = (0, 100_000);
    while high - low > 1 {
        let mid = low + (high - low) / 2;
        if reason_with(mid) == Some(WorksReason::OperatingFunds) {
            low = mid;
        } else {
            high = mid;
        }
    }
    let seen: Vec<_> = [0, 1, 2, 4].map(|over| reason_with(high + over)).into();
    seen
}

/// The solvent works takes the same search: its spirit on hand, silver for the
/// wages and none for any charge's reagents.
#[test]
fn a_solvent_works_short_of_silver_does_not_ask_for_spirit() {
    let (mut world, chains) = ferm2_works::setup();
    let ids = ferm2_works::build_all(&mut world);
    for _ in 0..30 {
        step(&mut world, &chains);
    }
    let id = *ids
        .iter()
        .find(|&&id| works_of(&world, 3, id).kind == WorksKind::SolventWorks)
        .unwrap();
    for &other in ids.iter().filter(|&&other| other != id) {
        world.pause_works(3, other).unwrap();
    }
    assert!(item_kg(&world, 3, works::ETHANOL) > 1_000.0);
    let seen = reasons_short_of_silver(&mut world, 3, id, |w| step(w, &chains));
    assert_eq!(seen[0], Some(WorksReason::NoReagentFunds), "{seen:?}");
    assert!(!seen.contains(&Some(WorksReason::NoSpirit)), "{seen:?}");
}
