//! PH3i (docs/design/ph3i-materials-and-tut3.md 2.4): the ways to get a good
//! (data/process/material-sources.toml and the routes) name real works, real
//! deposits and the merchant's real goods; and the materials of the diagrams
//! that have no way yet are listed (and so cannot grow unnoticed).

use chemifacta_core::{
    material_sources::{MaterialSources, Source, derive, sources_of, without_source},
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
                Source::Make { works, .. } => assert!(kind(works).is_some(), "{works}"),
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
    let known = [
        "saltworks",
        "soda_works",
        "sulfuric_works",
        "limestone_mine",
    ];
    for (key, found) in derive(RouteBook::bundled()) {
        for (works, _) in found.made_by {
            assert!(
                kind(&works).is_some() || known.contains(&works.as_str()),
                "{key}: {works}"
            );
        }
    }
}

/// The materials of the diagrams that have no way to be had in the data. A way
/// added (or a diagram that no longer shows one) changes this list on purpose.
///
/// - Bought from the farms or the port by a standing daily order (not the
///   merchant of the design's 「買う」 sentence): tuber, sweet_root, meat,
///   hide_pieces, bone, tallow (FERM1-2, FERM3), coconut_oil, crude_rubber
///   (POLY1e).
/// - The deposits and wells the game does not have yet: cannel_coal, oil_shale,
///   crude_oil, phosphate_rock, fluorspar.
/// - Wild plants (halophyte, seaweed, madder_root), the lake's brine.
/// - Chemicals the game's works take as an assumed input, made by no works of
///   it: caustic_soda, chlorine, hydrochloric_acid, hydrogen_chloride,
///   slaked_lime, nitre, ammonia_gas, fuming_sulfuric_acid, bone_ash,
///   aluminium_fluoride, sodium_metal, potassium_chlorate, potassium_dichromate,
///   catalyst, copper_catalyst.
const NO_WAY_YET: &[&str] = &[
    "aluminium_fluoride",
    "ammonia_gas",
    "bone",
    "bone_ash",
    "brine",
    "cannel_coal",
    "catalyst",
    "caustic_soda",
    "chlorine",
    "coconut_oil",
    "copper_catalyst",
    "crude_oil",
    "crude_rubber",
    "fluorspar",
    "fuming_sulfuric_acid",
    "halophyte",
    "hide_pieces",
    "hydrochloric_acid",
    "hydrogen_chloride",
    "madder_root",
    "meat",
    "nitre",
    "oil_shale",
    "phosphate_rock",
    "potassium_chlorate",
    "potassium_dichromate",
    "seaweed",
    "slaked_lime",
    "sodium_metal",
    "sweet_root",
    "tallow",
    "tuber",
];

#[test]
fn the_materials_without_a_way_are_the_listed_ones() {
    let book = RouteBook::bundled();
    let gaps = without_source(book);
    assert_eq!(gaps, NO_WAY_YET, "{gaps:?}");
    // sources_of is what the screen reads.
    let derived = derive(book);
    assert!(
        sources_of(MaterialSources::bundled(), &derived, "limestone")
            .iter()
            .any(|s| matches!(s, Source::Mine { .. }))
    );
}
