//! PH3e/PH3f: the bands of the route cards from the [[recipes]] of
//! data/process/routes.toml (docs/design/ph3e-recipe-cards.md).
use chemifacta_core::routes::{Card, CardItem, RouteBook, band_keys, card_amount};

/// The card of the band of `route` that does `step`.
fn card(route: &str, step: &str) -> Card {
    let book = RouteBook::bundled();
    let route = book.route(route).unwrap();
    let index = book
        .bands(route)
        .iter()
        .position(|band| band_keys(band).contains(&step))
        .unwrap();
    book.card(route, index)
}

fn bands(route: &str) -> Vec<Vec<&'static str>> {
    let book = RouteBook::bundled();
    let route = book.route(route).unwrap();
    book.bands(route).iter().map(|b| band_keys(b)).collect()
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
fn tonnes_are_written_whole_or_one_decimal_and_two_below_one() {
    assert_eq!(card_amount(4.0), "4");
    assert_eq!(card_amount(2.531), "2.5");
    assert_eq!(card_amount(10.946), "10.9");
    assert_eq!(card_amount(0.9999), "1");
    assert_eq!(card_amount(0.5614), "0.56");
    assert_eq!(card_amount(0.4), "0.40");
    assert_eq!(card_amount(0.02), "0.02");
    // Never shown as 0.00.
    assert_eq!(card_amount(0.004), "0.004");
    assert_eq!(card_amount(0.001), "0.001");
}

#[test]
fn the_consecutive_steps_of_one_facility_are_one_band() {
    assert_eq!(bands("soda_leblanc"), [["hcl_saltcake", "black_ash"]]);
    assert_eq!(bands("soda_solvay"), [["ammonia_soda", "ammonia_recover"]]);
    assert_eq!(bands("soap_boiling"), [["causticize", "saponify"]]);
    assert_eq!(
        bands("bleach_electrolytic"),
        [["salt_electrolysis", "bleach"]]
    );
    assert_eq!(
        bands("ammonia_haber_electrolysis"),
        [
            vec!["salt_electrolysis", "hydrogen_electro"],
            vec!["ammonia_synth_electrolysis"]
        ]
    );
    assert_eq!(
        bands("ammonia_haber_coal"),
        [vec!["coke"], vec!["syngas_coal", "ammonia_synth_coal"]]
    );
    // No saltworks cleans brine: the cleaning stays a band of its own.
    assert_eq!(
        bands("salt_purified"),
        [["brine_purify"], ["salt_evaporate"]]
    );
}

#[test]
fn a_band_shows_a_days_tonnes_with_the_fuel_apart() {
    let lime = card("lime_kiln", "limestone_burn");
    assert_eq!(
        written(&lime.targets),
        [("quicklime", Some("2.5".to_owned()))]
    );
    assert_eq!(written(&lime.inputs), [("limestone", Some("4".to_owned()))]);
    assert_eq!(written(&lime.fuel), [("coal", Some("1".to_owned()))]);
    assert!(lime.byproducts.is_empty());
    let soda = card("soda_leblanc", "black_ash");
    assert_eq!(keys(&soda.targets), ["soda_ash"]);
    assert_eq!(
        keys(&soda.inputs),
        ["salt", "sulfuric_acid", "limestone", "coal"]
    );
    assert_eq!(keys(&soda.fuel), ["coal"]);
}

#[test]
fn a_targets_is_what_the_route_goes_on_with() {
    // The same coking: coke for iron, tar for alizarin, liquor for the sulfate.
    for (route, target) in [
        ("iron_coke", "coke"),
        ("alizarin_anthracene", "coal_tar"),
        ("amsulfate_gas_liquor", "ammonia_liquor"),
        ("coke_byproduct", "coke"),
    ] {
        let coke = card(route, "coke");
        assert_eq!(keys(&coke.targets), [target], "{route}");
        assert_eq!(coke.byproducts.len(), 2, "{route}");
    }
    // The tar's middle oil goes on to the phenol, its light oil to the other.
    let tar = card("resin_bakelite", "tar_distill");
    assert_eq!(keys(&tar.targets), ["tar_middle_oil"]);
    let tar = card("resin_synthetic_phenol", "tar_distill");
    assert_eq!(keys(&tar.targets), ["tar_light_oil"]);
    // The cells give the hydrogen to the ammonia works.
    let cells = card("ammonia_haber_electrolysis", "salt_electrolysis");
    assert_eq!(keys(&cells.targets), ["hydrogen"]);
    let cells = card("bleach_electrolytic", "bleach");
    assert_eq!(keys(&cells.targets), ["bleaching_powder"]);
}

#[test]
fn water_is_listed_only_as_an_ingredient_of_half_the_target_or_more() {
    assert!(keys(&card("starch_grating", "starch").inputs).contains(&"water"));
    // The chamber's steam is under half the weight of its acid.
    assert!(!keys(&card("superphosphate_sulfuric", "lead_chamber").inputs).contains(&"water"));
    // The coal works' river water is many times its ammonia.
    assert!(keys(&card("ammonia_haber_coal", "syngas_coal").inputs).contains(&"water"));
}

#[test]
fn a_band_no_facility_does_shows_its_names_only() {
    for (route, step) in [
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
    // The purified brine's works is not built; its boiling is the ordinary one.
    let boil = card("salt_purified", "salt_evaporate");
    assert!(boil.targets[0].amount.is_some());
}

#[test]
fn every_band_of_every_route_has_what_goes_in_and_comes_out() {
    let book = RouteBook::bundled();
    for route in &book.routes {
        for index in 0..book.bands(route).len() {
            let card = book.card(route, index);
            assert!(!card.inputs.is_empty(), "{}", route.key);
            assert!(!card.targets.is_empty(), "{}", route.key);
            let all = card.inputs.iter().chain(&card.fuel);
            for item in all.chain(&card.targets).chain(&card.byproducts) {
                assert!(item.amount.is_none_or(|v| v > 0.0));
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
