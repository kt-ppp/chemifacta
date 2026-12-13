//! PH1c (docs/process/PH1c.md): the size and clients of special orders in a
//! game with phase limits. A game without them raises the same orders as
//! before, and phase 1 (factor 1) raises the same orders too.
use chemifacta_economy::{Economy, OrderState, OrderView, SocietyScale};

const HARBOUR: &str = "great_work.client.harbour_shipowners";

fn economy() -> Economy {
    let mut e = Economy::new(8141).unwrap();
    e.set_market_population(43_672).unwrap();
    e
}

fn scale(phase: u8, order_multiplier: u32) -> SocietyScale {
    SocietyScale {
        phase,
        order_multiplier,
    }
}

/// Every demand order raised in `days`, in the order they appeared. Each is
/// accepted at once, so that it expires and frees its place (an offered order
/// stays, and a city has only a few places).
fn raised(e: &mut Economy, days: u32) -> Vec<OrderView> {
    let mut all: Vec<OrderView> = Vec::new();
    for _ in 0..days {
        e.advance_day(0).unwrap();
        for order in e.player_view().orders {
            if order.id.starts_with("demand-") && !all.iter().any(|o| o.id == order.id) {
                if order.state == OrderState::Offered {
                    e.accept_order(&order.id).unwrap();
                }
                all.push(order);
            }
        }
    }
    all
}

#[test]
fn a_game_without_limits_and_phase_one_raise_the_same_orders() {
    let mut plain = economy();
    let mut first = economy();
    assert!(plain.society_scale().is_none());
    assert!(first.set_society_scale(scale(1, 1)).unwrap());
    // Recording the same scale again is no command at all.
    let bytes = serde_json::to_vec(&first).unwrap();
    assert!(!first.set_society_scale(scale(1, 1)).unwrap());
    assert_eq!(serde_json::to_vec(&first).unwrap(), bytes);
    let a = raised(&mut plain, 90);
    let b = raised(&mut first, 90);
    assert!(a.len() > 2, "demand orders were raised");
    assert_eq!(a, b);
    let text = String::from_utf8(serde_json::to_vec(&plain).unwrap()).unwrap();
    assert!(!text.contains("society"), "no new field without limits");
}

#[test]
fn a_later_phase_raises_larger_orders_from_more_clients() {
    let mut first = economy();
    first.set_society_scale(scale(1, 1)).unwrap();
    let mut second = economy();
    second.set_society_scale(scale(2, 3)).unwrap();
    // The first generated order (day 15) of the same market and seed.
    let small = raised(&mut first, 15);
    let large = raised(&mut second, 15);
    assert_eq!(small.len(), large.len());
    assert!(!small.is_empty());
    for (s, l) in small.iter().zip(&large) {
        assert_eq!(s.component, l.component);
        // Three times the need, rounded up to whole kg once.
        let difference = 3.0 * s.minimum_mass_kg - l.minimum_mass_kg;
        assert!((0.0..3.0).contains(&difference), "{difference}");
        assert!(l.deadline_days > s.deadline_days);
        assert!(l.reward > s.reward);
    }
    let many = raised(&mut second, 900);
    assert!(
        many.iter().any(|o| o.client == HARBOUR),
        "the harbour shipowners order in phase 2"
    );
    assert!(
        many.iter()
            .all(|o| !o.client.contains("capital") && !o.client.contains("granary"))
    );
    assert!(
        raised(&mut first, 900)
            .iter()
            .all(|o| !o.client.starts_with("great_work.")),
        "phase 1 keeps the first clients"
    );
    let mut last = economy();
    // Factor 1: its short deadlines free the places sooner.
    last.set_society_scale(scale(4, 1)).unwrap();
    let many = raised(&mut last, 900);
    for client in ["capital_offices", "state_granary"] {
        assert!(many.iter().any(|o| o.client.ends_with(client)), "{client}");
    }
    // The scale replays from the archive, and the phase never goes back.
    let bytes = serde_json::to_vec(&second).unwrap();
    let restored: Economy = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(serde_json::to_vec(&restored).unwrap(), bytes);
    assert_eq!(restored.society_scale(), Some(scale(2, 3)));
    let before = serde_json::to_vec(&second).unwrap();
    assert!(second.set_society_scale(scale(1, 1)).is_err());
    assert!(second.set_society_scale(scale(2, 0)).is_err());
    assert_eq!(serde_json::to_vec(&second).unwrap(), before);
}

#[test]
fn a_city_of_a_later_phase_names_its_region_in_the_client_key() {
    let mut e = economy();
    e.open_city_market(2, super::city_markets::port(42_000, 60_000.0))
        .unwrap();
    e.set_society_scale(scale(2, 3)).unwrap();
    let many = raised(&mut e, 900);
    assert!(
        many.iter()
            .any(|o| o.region == 2 && o.client == format!("{HARBOUR}@2"))
    );
}
