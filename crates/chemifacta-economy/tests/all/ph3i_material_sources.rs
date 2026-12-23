//! PH3i (docs/design/ph3i-materials-and-tut3.md 2.4): the ways to get a good
//! (data/process/material-sources.toml and the routes) name real works, real
//! deposits and the merchant's real goods; and the materials of the diagrams
//! that have no way yet are listed (and so cannot grow unnoticed).

use chemifacta_core::{
    material_sources::{
        MaterialSources, Source, derive, material_pages, sources_of, unbuilt_only, without_source,
    },
    routes::RouteBook,
};
use chemifacta_economy::{
    MerchantChemical,
    regional::{mine::mining_method, works::WorksKind},
};
use chemifacta_world::Mineral;

/// `native_sulfur` → `NativeSulfur` (the world's names for its minerals).
fn pascal(snake: &str) -> String {
    snake
        .split('_')
        .map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
                .unwrap_or_default()
        })
        .collect()
}

/// Facilities of the game that are not a `WorksKind` (a factory of the salt
/// and the chamber models, the mine).
const OTHER_FACILITIES: [&str; 4] = [
    "saltworks",
    "soda_works",
    "sulfuric_works",
    "limestone_mine",
];

fn is_facility(name: &str) -> bool {
    kind(name).is_some() || OTHER_FACILITIES.contains(&name)
}

fn kind(name: &str) -> Option<WorksKind> {
    serde_json::from_value(serde_json::json!(name)).ok()
}

#[test]
fn every_written_way_names_a_real_thing() {
    let written = MaterialSources::bundled();
    let book = RouteBook::bundled();
    let derived = derive(book);
    for item in &written.item {
        assert!(
            derived.contains_key(&item.key),
            "{} is in no diagram",
            item.key
        );
        assert!(!item.source.is_empty(), "{} has no way", item.key);
        for source in &item.source {
            match source {
                Source::Mine { deposit } => {
                    let mineral: Mineral =
                        serde_json::from_value(serde_json::json!(pascal(deposit)))
                            .unwrap_or_else(|_| panic!("{} is not a mineral", deposit));
                    assert!(
                        mining_method(mineral).is_some(),
                        "{deposit} cannot be mined"
                    );
                }
                Source::Gather { works, place } => {
                    assert!(kind(works).is_some(), "{works} is not a works");
                    assert!(
                        place
                            .as_deref()
                            .is_none_or(|p| p == "forest" && works == "logging_camp"),
                        "{works}: place"
                    );
                }
                Source::Make { works, from } => {
                    assert!(kind(works).is_some(), "{works}");
                    assert!(!from.is_empty());
                }
                Source::Feed { works } | Source::Auto { works } => {
                    assert!(is_facility(works), "{}: {works} is no works", item.key);
                }
                Source::Inside { works, from } => {
                    assert!(is_facility(works), "{}: {works}", item.key);
                    assert!(!from.is_empty());
                }
                Source::Pump { works } => assert_eq!(works, "saltworks"),
                Source::Recover { works, device } => {
                    // The absorber is added to the Leblanc soda factory.
                    assert_eq!(
                        (works.as_str(), device.as_str()),
                        ("soda_works", "hcl_absorber")
                    );
                }
                Source::Order | Source::Well | Source::Rock => {}
                Source::Buy { chemical } => {
                    assert!(
                        MerchantChemical::ALL
                            .iter()
                            .any(|c| c.component() == "H2SO4" && chemical == "sulfuric_acid"),
                        "{chemical} is not sold by the merchant"
                    );
                }
                Source::Water => assert_eq!(item.key, "water"),
                Source::Byproduct { .. } => panic!("by-products are derived"),
            }
        }
    }
}

#[test]
fn the_facilities_that_make_a_good_are_works_or_known_facilities() {
    let known = OTHER_FACILITIES;
    for (key, found) in derive(RouteBook::bundled()) {
        for (works, _) in found.made_by {
            assert!(
                kind(&works).is_some() || known.contains(&works.as_str()),
                "{key}: {works}"
            );
        }
    }
}

/// PH3i.1: every material with a page has a way to be had (the page is never
/// empty), and the ways are in the order the page shows them.
#[test]
fn no_material_page_is_empty() {
    let book = RouteBook::bundled();
    let gaps = without_source(book);
    assert!(gaps.is_empty(), "{gaps:?}");
    let derived = derive(book);
    let written = MaterialSources::bundled();
    for key in material_pages(book) {
        let ways = sources_of(book, written, &derived, &key);
        assert!(!ways.is_empty(), "{key}");
        assert!(ways.windows(2).all(|w| w[0].rank() <= w[1].rank()), "{key}");
    }
    assert!(
        sources_of(book, written, &derived, "limestone")
            .iter()
            .any(|s| matches!(s, Source::Mine { .. }))
    );
}

/// The materials that only appear in routes of facilities the game does not
/// have yet: their rows are not pressable and the list does not show them. A
/// route that becomes buildable changes this list on purpose.
const UNBUILT_ONLY: &[&str] = &[
    "catalyst",
    "chlorine",
    "copper_catalyst",
    "halophyte",
    "hydrogen_chloride",
    "madder_root",
    "manganese_ore",
    "seaweed",
    "sodium_metal",
];

#[test]
fn the_materials_of_routes_not_built_yet_are_the_listed_ones() {
    let book = RouteBook::bundled();
    let found: Vec<String> = unbuilt_only(book).into_iter().collect();
    assert_eq!(found, UNBUILT_ONLY, "{found:?}");
    let pages = material_pages(book);
    // The manganese ore can be dug, so it keeps its page; the others have no way.
    for key in UNBUILT_ONLY {
        assert_eq!(pages.contains(*key), *key == "manganese_ore", "{key}");
    }
}

/// What a way says is what the game does: the by-product of a good is said
/// with the works that makes it, and not shown on a page that already has that
/// works' route.
#[test]
fn a_byproduct_names_the_works_and_is_not_repeated() {
    let book = RouteBook::bundled();
    let derived = derive(book);
    let written = MaterialSources::bundled();
    for (key, found) in &derived {
        for (works, of) in &found.byproduct_of {
            assert_ne!(key, of);
            let listed = sources_of(book, written, &derived, key).into_iter().any(
                |s| matches!(&s, Source::Byproduct { works: w, of: o } if w == works && o == of),
            );
            let own = works.as_ref().is_some_and(|works| {
                book.routes_of(key).any(|route| {
                    book.bands(route)
                        .iter()
                        .any(|band| band.first().is_some_and(|s| &s.facility.kind == works))
                })
            });
            assert_eq!(listed, !own, "{key} of {of}");
        }
    }
}
