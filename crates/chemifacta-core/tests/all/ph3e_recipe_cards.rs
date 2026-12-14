//! PH3e: the rows of the route cards from the [[recipes]] of
//! data/process/routes.toml (docs/design/ph3e-recipe-cards.md 1).
use chemifacta_core::routes::{CARD_SMALLEST, Card, CardItem, RouteBook, card_amount};

fn card(route: &str, step: &str) -> Card {
    let book = RouteBook::bundled();
    let route = book.route(route).unwrap();
    let index = route.steps.iter().position(|k| k == step).unwrap();
    book.card(route, index)
}

fn keys(items: &[CardItem]) -> Vec<&str> {
    items.iter().map(|i| i.key.as_str()).collect()
}

fn written(items: &[CardItem]) -> Vec<(&str, Option<String>)> {
    items
        .iter()
        .map(|i| (i.key.as_str(), i.amount.map(card_amount)))
        .collect()
}

#[test]
fn a_weight_is_a_whole_number_or_one_decimal_below_one() {
    assert_eq!(card_amount(10.0), "10");
    assert_eq!(card_amount(2.4), "2");
    assert_eq!(card_amount(0.96), "1");
    assert_eq!(card_amount(0.94), "0.9");
    assert_eq!(card_amount(0.05), "0.1");
}

#[test]
fn the_target_is_ten_and_the_fuel_is_apart() {
    let lime = card("lime_kiln", "limestone_burn");
    assert_eq!(
        written(&lime.targets),
        [("quicklime", Some("10".to_owned()))]
    );
    assert_eq!(
        written(&lime.inputs),
        [("limestone", Some("16".to_owned()))]
    );
    assert_eq!(written(&lime.fuel), [("coal", Some("4".to_owned()))]);
    assert!(lime.byproducts.is_empty());
}

#[test]
fn a_step_is_scaled_to_what_the_route_goes_on_with() {
    // The same coking: coke for iron, tar for alizarin, liquor for the sulfate.
    for (route, target) in [
        ("iron_coke", "coke"),
        ("alizarin_anthracene", "coal_tar"),
        ("amsulfate_gas_liquor", "ammonia_liquor"),
        ("coke_byproduct", "coke"),
    ] {
        let coke = card(route, "coke");
        assert_eq!(keys(&coke.targets), [target], "{route}");
        assert_eq!(coke.targets[0].amount, Some(10.0));
        assert_eq!(coke.byproducts.len(), 2, "{route}");
    }
    // The tar's middle oil goes on to the phenol, its light oil to the other.
    let tar = card("resin_bakelite", "tar_distill");
    assert_eq!(keys(&tar.targets), ["tar_middle_oil"]);
    let tar = card("resin_synthetic_phenol", "tar_distill");
    assert_eq!(keys(&tar.targets), ["tar_light_oil"]);
}

#[test]
fn water_is_listed_only_as_an_ingredient_of_half_the_target_or_more() {
    assert!(keys(&card("starch_grating", "starch").inputs).contains(&"water"));
    // The chamber's steam is under half the weight of its acid.
    assert!(!keys(&card("superphosphate_sulfuric", "lead_chamber").inputs).contains(&"water"));
}

#[test]
fn a_step_no_facility_does_shows_its_names_only() {
    for (route, step) in [
        ("soda_leblanc", "black_ash"),
        ("salt_solar_pond", "salt_evaporate"),
        ("copper_smelt", "copper_fire"),
        ("amsulfate_synthetic", "ammonium_sulfate"),
        ("salt_purified", "brine_purify"),
    ] {
        let card = card(route, step);
        assert!(!card.targets.is_empty(), "{route} {step}");
        let all = card.inputs.iter().chain(&card.targets);
        assert!(
            all.chain(&card.byproducts).all(|i| i.amount.is_none()),
            "{route} {step}: {card:?}"
        );
        assert!(!keys(&card.inputs).contains(&"air"));
    }
    let synthetic = card("amsulfate_synthetic", "ammonium_sulfate");
    assert_eq!(keys(&synthetic.inputs), ["liquid_ammonia", "sulfuric_acid"]);
}

#[test]
fn every_row_of_every_route_has_what_goes_in_and_comes_out() {
    let book = RouteBook::bundled();
    for route in &book.routes {
        for index in 0..route.steps.len() {
            let card = book.card(route, index);
            assert!(!card.inputs.is_empty(), "{}", route.key);
            assert!(!card.targets.is_empty(), "{}", route.key);
            let all = card.inputs.iter().chain(&card.fuel);
            for item in all.chain(&card.targets).chain(&card.byproducts) {
                assert!(item.amount.is_none_or(|v| v >= CARD_SMALLEST));
            }
        }
    }
}

#[test]
fn a_route_without_a_facility_names_its_materials() {
    let book = RouteBook::bundled();
    let route = book.route("sulfuric_contact").unwrap();
    let card = book.card(route, 0);
    assert_eq!(keys(&card.inputs), ["sulfur", "water", "catalyst"]);
    assert_eq!(written(&card.targets), [("sulfuric_acid", None)]);
}
