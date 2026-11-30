//! POLY1b: latex, raw rubber, sulphur and the measured cures
//! (docs/core/POLY1b.md).

use std::collections::BTreeMap;

use chemifacta_core::{
    ledger::{Ledger, Permission},
    organic::OrganicLot,
    polymer::{Measure, Topology},
    rubber::{self as r, RubberError, Tables, data, view::observe},
    species::Phase,
};

fn t() -> Tables {
    Tables::builtin().unwrap()
}

fn close(a: f64, b: f64, tolerance: f64) {
    assert!((a - b).abs() <= tolerance, "{a} vs {b} (±{tolerance})");
}

fn code<T>(result: Result<T, RubberError>) -> &'static str {
    match result {
        Err(RubberError::Refused(c)) => c,
        Err(other) => panic!("not a refusal: {other}"),
        Ok(_) => panic!("not refused"),
    }
}

fn mass(lot: &OrganicLot) -> f64 {
    t().mass_kg(lot).unwrap()
}

fn unresolved(lot: &OrganicLot, label: &str) -> f64 {
    lot.unidentified
        .iter()
        .filter(|u| u.label == label)
        .map(|u| u.mass_kg)
        .sum()
}

fn same_totals(a: &[&OrganicLot], b: &[&OrganicLot]) {
    let (a, b) = (r::totals(a, &t()).unwrap(), r::totals(b, &t()).unwrap());
    let keys: std::collections::BTreeSet<_> = a.keys().chain(b.keys()).collect();
    for k in keys {
        let (x, y) = (
            a.get(k).copied().unwrap_or(0.0),
            b.get(k).copied().unwrap_or(0.0),
        );
        assert!((x - y).abs() <= 1e-9 * x.abs().max(1e-9), "{k}: {x} vs {y}");
    }
}

/// Raw rubber from 1 kg of latex coagulated with 5 g of acid.
fn raw_rubber() -> OrganicLot {
    let t = t();
    let latex = r::latex_lot(1.0, "test", &t).unwrap();
    let acid = r::acid_lot(0.01, "test", &t).unwrap();
    r::coagulate(&latex, 1.0, &acid, 0.005, &t).unwrap().rubber
}

/// `kg` of raw rubber milled with `parts` per hundred of sulphur.
fn mixed(kg: f64, parts: f64) -> OrganicLot {
    let t = t();
    let sulphur = r::sulphur_lot(1.0, "test", &t).unwrap();
    r::mix_sulphur(&raw_rubber(), kg, &sulphur, kg * parts / 100.0, &t)
        .unwrap()
        .mix
}

fn cure(mix: &OrganicLot, celsius: f64, minutes: f64) -> Result<r::Cured, RubberError> {
    r::cure(mix, celsius + 273.15, minutes, &t())
}

#[test]
fn the_ledger_holds_the_numbers_of_the_data_file() {
    let ledger = Ledger::builtin().unwrap();
    let data = data::sourced().unwrap();
    for id in &data.sources {
        let source = ledger.sources().find(|s| &s.id == id).unwrap();
        assert_eq!(source.permission, Permission::Cleared);
    }
    let values = |id: &str| ledger.property(id).unwrap().values.clone();
    let l = &data.latex;
    assert_eq!(
        values("poly1b.latex.composition"),
        [l.rubber, l.albumen, l.resins, l.sugar, l.mineral, l.water]
    );
    let curve: Vec<f64> = data
        .para_curve
        .series
        .iter()
        .flat_map(|s| s.points.iter().flat_map(|p| [s.temperature_c, p[0], p[1]]))
        .collect();
    assert_eq!(curve.len(), 43 * 3);
    assert_eq!(values("poly1b.vulcanization.para"), curve);
    assert_eq!(
        values("poly1b.vulcanization.conflicts"),
        data.para_curve.conflicts.concat()
    );
    let ebonite: Vec<f64> = data
        .ebonite
        .nodes
        .iter()
        .flat_map(|n| {
            [
                n.sulphur_parts,
                n.hours,
                n.temperature_c,
                n.combined_percent,
            ]
        })
        .collect();
    assert_eq!(values("poly1b.vulcanization.ebonite"), ebonite);
    let c = &data.para_curve;
    assert_eq!(
        values("poly1b.assay.method"),
        [
            c.sulphur_parts,
            c.time_error_minutes,
            c.extraction_days,
            c.sample_grams
        ]
    );
    // The time tolerance of a cure is the book's withdrawal error.
    assert_eq!(
        data::settings().unwrap().cure.time_tolerance_minutes,
        c.time_error_minutes
    );
}

#[test]
fn latex_coagulates_into_rubber_and_serum() {
    let t = t();
    let latex = r::latex_lot(1.0, "tree", &t).unwrap();
    close(mass(&latex), 1.0, 1e-9);
    close(
        latex.mol_of(r::WATER_SPECIES, Phase::Liquid) * 0.018015,
        0.5232,
        1e-4,
    );
    close(
        r::rubber_part(&latex)
            .unwrap()
            .mass_kg(&t.ledger, &t.elements)
            .unwrap(),
        0.3713,
        1e-12,
    );
    let acid = r::acid_lot(0.01, "bench", &t).unwrap();
    let out = r::coagulate(&latex, 1.0, &acid, 0.005, &t).unwrap();
    assert!(out.latex_left.is_none());
    let (rubber, serum) = (&out.rubber, &out.serum);
    close(mass(rubber), 0.4328, 1e-9);
    close(unresolved(rubber, r::ALBUMEN), 0.0271, 1e-12);
    close(unresolved(rubber, r::RESIN), 0.0344, 1e-12);
    close(unresolved(serum, r::SUGAR), 0.0417, 1e-12);
    close(unresolved(serum, r::MINERAL), 0.0023, 1e-12);
    assert!(rubber.components.is_empty() && serum.polymers.is_empty());
    same_totals(
        &[&latex, &acid],
        &[rubber, serum, out.acid_left.as_ref().unwrap()],
    );
    // The molecules of the rubber are not measured.
    let part = r::rubber_part(rubber).unwrap();
    assert_eq!(part.topology, Topology::UNMEASURED_CHAINS);
    // Compared, not fitted: Weber's "about 5.6 %" proteids counts the sugar
    // and ash among the dry matter (2.71 of 47.68); here those go to the
    // serum and the protein is 6.3 % of the raw rubber.
    let book = data::sourced()
        .unwrap()
        .comparison
        .dry_rubber_protein_percent;
    close(100.0 * 2.71 / (100.0 - 52.32), book, 0.1);
    close(
        100.0 * unresolved(rubber, r::ALBUMEN) / mass(rubber),
        6.26,
        0.01,
    );

    assert_eq!(
        code(r::coagulate(&acid, 0.005, &acid, 0.001, &t)),
        "not_latex"
    );
    assert_eq!(
        code(r::coagulate(&latex, 1.0, &latex, 0.005, &t)),
        "not_acid"
    );
    for dose in [0.0015, 0.011] {
        assert_eq!(
            code(r::coagulate(&latex, 1.0, &acid, dose, &t)),
            "acid_dose"
        );
    }
    assert_eq!(
        code(r::coagulate(&latex, 0.01, &acid, 0.00005, &t)),
        "charge_range"
    );
    assert_eq!(code(r::coagulate(&latex, 1.5, &acid, 0.005, &t)), "short");
}

#[test]
fn sulphur_is_milled_into_raw_rubber_only() {
    let t = t();
    let raw = raw_rubber();
    let sulphur = r::sulphur_lot(0.1, "bench", &t).unwrap();
    let out = r::mix_sulphur(&raw, 0.2, &sulphur, 0.02, &t).unwrap();
    close(r::sulphur_parts(&out.mix, &t).unwrap(), 10.0, 1e-9);
    assert_eq!(out.mix.material, r::MIX_RECORD);
    same_totals(
        &[&raw, &sulphur],
        &[
            &out.mix,
            out.rubber_left.as_ref().unwrap(),
            out.sulphur_left.as_ref().unwrap(),
        ],
    );
    assert_eq!(
        code(r::mix_sulphur(&out.mix, 0.1, &sulphur, 0.01, &t)),
        "not_raw_rubber"
    );
    assert_eq!(
        code(r::mix_sulphur(&raw, 0.2, &raw, 0.02, &t)),
        "not_sulphur"
    );
    assert_eq!(
        code(r::mix_sulphur(&raw, 0.002, &sulphur, 0.0002, &t)),
        "charge_range"
    );
    assert_eq!(code(r::mix_sulphur(&raw, 0.2, &sulphur, 0.2, &t)), "short");
}

#[test]
fn every_measured_point_cures_to_its_sulphur_and_the_disputed_ones_are_refused() {
    let t = t();
    let mix = mixed(0.1, 10.0);
    let data = data::sourced().unwrap();
    let mut cured = 0;
    for series in &data.para_curve.series {
        for [minutes, percent] in series.points.iter().copied() {
            let disputed = data
                .para_curve
                .conflicts
                .iter()
                .any(|c| c[0] == series.temperature_c && c[1] == minutes);
            let result = cure(&mix, series.temperature_c, minutes);
            if disputed {
                assert_eq!(code(result), "source_conflict");
                continue;
            }
            let out = result.unwrap();
            cured += 1;
            let product = &out.product;
            assert_eq!(product.material, r::SOFT_RECORD);
            same_totals(&[&mix], &[product]);
            close(mass(product), mass(&mix), 1e-12);
            let part = r::rubber_part(product).unwrap();
            let sulphur_kg = part.added_element_mol("S") * t.molar_kg("S").unwrap();
            let rubber_kg = part.unit_mass_kg(&t.ledger, &t.elements).unwrap();
            close(100.0 * sulphur_kg / (sulphur_kg + rubber_kg), percent, 1e-9);
            // What did not combine stays free.
            close(
                r::free_sulphur_kg(product, &t).unwrap() + sulphur_kg,
                r::free_sulphur_kg(&mix, &t).unwrap(),
                1e-12,
            );
            // Addition: no hydrogen taken; the bridges are not counted, so
            // no crosslink density is claimed.
            assert!(matches!(part.topology, Topology::Network { .. }));
            assert_eq!(part.links.len(), 1);
            assert_eq!(part.links[0].hydrogen_removed_mol, 0.0);
            let x = part.crosslinking(&t.ledger, &t.elements).unwrap();
            assert_eq!(x.bridges_per_kg, Measure::Unmeasured);
            assert_eq!(observe(product), "soft_rubber");
        }
    }
    assert_eq!(cured, 41);
}

#[test]
fn a_cure_runs_only_at_a_measured_point() {
    let mix = mixed(0.1, 10.0);
    // Within a degree, four minutes and half a part of a point.
    cure(&mix, 134.0, 94.0).unwrap();
    cure(&mix, 136.0, 86.0).unwrap();
    cure(&mixed(0.1, 10.5), 135.0, 90.0).unwrap();
    cure(&mixed(0.1, 9.5), 135.0, 90.0).unwrap();
    for (celsius, minutes, why) in [
        (137.5, 90.0, "temperature_unmeasured"),
        (110.0, 90.0, "temperature_unmeasured"),
        (150.0, 90.0, "temperature_unmeasured"),
        (135.0, 95.0, "time_unmeasured"),
        (135.0, 105.0, "time_unmeasured"),
        (135.0, 600.0, "time_unmeasured"),
        // Blank in the table.
        (140.0, 30.0, "time_unmeasured"),
        (120.0, 150.0, "time_unmeasured"),
        (135.0, 300.0, "source_conflict"),
        (135.0, 360.0, "source_conflict"),
        (f64::NAN, 90.0, "temperature_unmeasured"),
    ] {
        assert_eq!(
            code(cure(&mix, celsius, minutes)),
            why,
            "{celsius} {minutes}"
        );
    }
    for parts in [8.0, 10.6, 30.0, 60.0, 120.0] {
        assert_eq!(
            code(cure(&mixed(0.1, parts), 135.0, 90.0)),
            "recipe_unmeasured",
            "{parts}"
        );
    }
    // Hard rubber only as the three were made.
    assert_eq!(
        code(cure(&mixed(0.1, 50.0), 140.0, 720.0)),
        "temperature_unmeasured"
    );
    assert_eq!(
        code(cure(&mixed(0.1, 50.0), 138.0, 660.0)),
        "time_unmeasured"
    );
    assert_eq!(code(cure(&raw_rubber(), 135.0, 90.0)), "not_mix");
    let soft = cure(&mix, 135.0, 90.0).unwrap().product;
    assert_eq!(code(cure(&soft, 135.0, 90.0)), "already_cured");
    assert_eq!(
        code(cure(&mixed(0.4328, 20.0), 135.0, 90.0)),
        "charge_range"
    );
}

#[test]
fn the_three_ebonites_are_hard() {
    let t = t();
    let data = data::sourced().unwrap();
    for node in &data.ebonite.nodes {
        let mix = mixed(0.1, node.sulphur_parts);
        let out = cure(&mix, node.temperature_c, node.hours * 60.0).unwrap();
        assert_eq!(out.product.material, r::EBONITE_RECORD);
        same_totals(&[&mix], &[&out.product]);
        let (_, coefficient) = r::combined_shares(&out.product, &t).unwrap();
        close(
            coefficient,
            100.0 * node.combined_percent / (100.0 - node.combined_percent),
            1e-9,
        );
        assert_eq!(r::stretch(&out.product, &t).unwrap(), "hard");
        assert_eq!(r::swelling(&out.product, &t).unwrap(), "hardly_swells");
        // Compared, not fitted: near C10H16S2 (32.00 %).
        close(node.combined_percent, data.ebonite.disulphide_percent, 1.2);
    }
}

#[test]
fn the_determination_reads_the_sulphur_left_after_acetone() {
    let t = t();
    let soft = cure(&mixed(0.1, 10.0), 135.0, 90.0).unwrap().product;
    let out = r::assay(&soft, 0.001, &t).unwrap();
    let rest = out.rest.clone().unwrap();
    same_totals(&[&soft], &[&rest, &out.extract, &out.burnt]);
    close(mass(&out.extract) + mass(&out.burnt), 0.001, 1e-12);
    // Acetone takes the free sulphur and the resins; the protein stays.
    assert!(out.extract.mol_of(r::SULPHUR_SPECIES, Phase::Solid) > 0.0);
    assert!(unresolved(&out.extract, r::RESIN) > 0.0);
    assert_eq!(unresolved(&out.burnt, r::RESIN), 0.0);
    assert!(unresolved(&out.burnt, r::ALBUMEN) > 0.0);
    assert!(out.burnt.components.is_empty());
    // The protein left in the extracted matter dilutes the sulphur: this
    // bench reads 2.20 % where the table (on Weber's Para) has 2.36 %.
    close(out.combined_percent, 2.20, 0.01);
    assert!(out.combined_percent < 2.36);
    // The share is the same for any sample of the lot, and nil before a cure.
    close(
        r::assay(&rest, 0.0012, &t).unwrap().combined_percent,
        out.combined_percent,
        1e-9,
    );
    for raw in [raw_rubber(), mixed(0.1, 10.0)] {
        assert_eq!(r::assay(&raw, 0.001, &t).unwrap().combined_percent, 0.0);
    }
    for sample in [0.0005, 0.002] {
        assert_eq!(code(r::assay(&soft, sample, &t)), "sample_range");
    }
    assert_eq!(
        code(r::assay(&r::sulphur_lot(0.1, "x", &t).unwrap(), 0.001, &t)),
        "not_rubber"
    );
    close(r::assay_seconds().unwrap(), 4.0 * 86_400.0, 1e-9);
    // Compared, not fitted: Weber's ebonites gave under 2 % organic matter to
    // acetone; the latex tree's rubber holds more resin than his Para.
    let hard = cure(&mixed(0.1, 50.0), 138.0, 720.0).unwrap().product;
    let taken = r::assay(&hard, 0.001, &t).unwrap().extract;
    let organic = unresolved(&taken, r::RESIN) / 0.001 * 100.0;
    let limit = data::sourced()
        .unwrap()
        .comparison
        .ebonite_extract_organic_percent_max;
    assert!(organic > limit && organic < 3.0 * limit, "{organic}");
}

#[test]
fn hand_and_benzene_tell_only_stages() {
    let t = t();
    // Only a solid piece is stretched, soaked or determined.
    let latex = r::latex_lot(0.1, "x", &t).unwrap();
    assert_eq!(code(r::stretch(&latex, &t)), "not_rubber");
    assert_eq!(code(r::swelling(&latex, &t)), "not_rubber");
    assert_eq!(code(r::assay(&latex, 0.001, &t)), "not_rubber");
    let stage = |lot: &OrganicLot| (r::swelling(lot, &t).unwrap(), r::stretch(lot, &t).unwrap());
    for raw in [raw_rubber(), mixed(0.1, 10.0)] {
        assert_eq!(stage(&raw), ("swells_and_dissolves", "plastic_tacky"));
    }
    let soft =
        |celsius: f64, minutes: f64| cure(&mixed(0.1, 10.0), celsius, minutes).unwrap().product;
    // Coefficients 0.7, 1.8, 2.4, 3.1 and 7.7.
    for (celsius, minutes, feel) in [
        (120.0, 30.0, "weak_stretchy"),
        (120.0, 180.0, "weak_stretchy"),
        (135.0, 90.0, "elastic"),
        (130.0, 180.0, "elastic"),
        (135.0, 480.0, "stiffer"),
    ] {
        assert_eq!(stage(&soft(celsius, minutes)), ("swells_undissolved", feel));
    }
    // Compared: the stage bounds against Weber's tyre covers (Fig. 26;
    // another compound): 1.78 under-cured, 2.87 good, 4.44 over-cured.
    let [a, _, c, d] = data::sourced().unwrap().comparison.tyre_coefficients;
    let bounds = &data::settings().unwrap().stages;
    assert!(a < bounds.elastic_coefficient);
    assert!(c >= bounds.elastic_coefficient && c < bounds.stiffer_coefficient);
    assert!(d >= bounds.stiffer_coefficient);
    // C100H160S, which Weber prints as 2.35 %, is 2.30 % (PET1a).
    close(100.0 * 32.06 / (1201.07 + 161.28 + 32.06), 2.30, 0.01);
}

#[test]
fn rubber_lots_pour_only_as_liquids_and_save_exactly() {
    let t = t();
    let latex = r::latex_lot(0.5, "a", &t).unwrap();
    let more = r::latex_lot(0.2, "b", &t).unwrap();
    assert!(r::pours_together(&latex, &more));
    let (some, rest) = r::take_kg(&latex, 0.1, &t).unwrap();
    same_totals(&[&latex], &[&some, rest.as_ref().unwrap()]);
    let raw = raw_rubber();
    assert!(!r::pours_together(&raw, &raw));
    assert!(!r::pours_together(&latex, &raw));
    let soft = cure(&mixed(0.1, 10.0), 130.0, 120.0).unwrap().product;
    let hard = cure(&mixed(0.1, 100.0), 140.0, 480.0).unwrap().product;
    for lot in [&latex, &raw, &soft, &hard] {
        let text = lot.save_toml().unwrap();
        let loaded = OrganicLot::load_toml(&text, &t.ledger, &t.elements).unwrap();
        assert_eq!(&loaded, lot);
        assert_eq!(loaded.save_toml().unwrap(), text);
        let json = serde_json::to_string(lot).unwrap();
        assert_eq!(&serde_json::from_str::<OrganicLot>(&json).unwrap(), lot);
    }
    // Determinism: the same cure gives the same bytes.
    let again = cure(&mixed(0.1, 10.0), 130.0, 120.0).unwrap().product;
    assert_eq!(again.save_toml().unwrap(), soft.save_toml().unwrap());
    let sulphur: BTreeMap<_, _> = r::totals(&[&soft], &t).unwrap();
    assert!(sulphur.contains_key("S"));
    assert!(sulphur.contains_key("unresolved:latex_albumen"));
}
