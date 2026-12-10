//! ECON4a: the cost formulas of the later wares in the price ledger are
//! recomputed from their inputs, the census values and the core works models
//! (docs/process/ECON4.md).

use chemifacta_core::{
    bayer::works as bayer, element::ElementTable, fluoride::works as fluoride,
    metallurgy::lot::Lot, pharma,
};
use chemifacta_economy::regional::works::{FermWorksSettings, WorksKind};

use super::econ3_price_eras::load;

/// Coal's heat of combustion, J/kg (data/process/parameters.toml).
const COAL_J_PER_KG: f64 = 25.8e6;
const KG_PER_LB: f64 = 0.453_592_37;
const KG_PER_SHORT_TON: f64 = 907.184_74;

fn float(v: &toml::Value, key: &str) -> f64 {
    v[key]
        .as_float()
        .unwrap_or_else(|| panic!("{key}: not a float"))
}

fn costs(ledger: &toml::Value) -> &Vec<toml::Value> {
    ledger["costs"].as_array().unwrap()
}

fn cost<'a>(ledger: &'a toml::Value, id: &str) -> &'a toml::Value {
    costs(ledger)
        .iter()
        .find(|c| c["id"].as_str() == Some(id))
        .unwrap_or_else(|| panic!("no cost formula for {id}"))
}

fn row<'a>(ledger: &'a toml::Value, id: &str) -> &'a toml::Value {
    ledger["prices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"].as_str() == Some(id))
        .unwrap_or_else(|| panic!("no price row {id}"))
}

/// An input's price: its own formula's estimate, else its row's base-era value.
fn price(ledger: &toml::Value, id: &str) -> f64 {
    if let Some(c) = costs(ledger).iter().find(|c| c["id"].as_str() == Some(id)) {
        return float(c, "estimate");
    }
    let r = row(ledger, id);
    r.get("target")
        .and_then(toml::Value::as_float)
        .unwrap_or_else(|| float(r, "value"))
}

fn inputs_silver(ledger: &toml::Value, formula: &toml::Value) -> f64 {
    formula["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| float(i, "kg") * price(ledger, i["row"].as_str().unwrap()))
        .sum()
}

fn near(a: f64, b: f64, share: f64, what: &str) {
    assert!((a - b).abs() <= share * b.abs(), "{what}: {a} against {b}");
}

#[test]
fn every_estimate_follows_its_formula() {
    let ledger = load("price-eras.toml");
    for c in costs(&ledger) {
        let id = c["id"].as_str().unwrap();
        row(&ledger, id);
        let expected = match c["basis"].as_str().unwrap() {
            "works_model" | "stoichiometry" | "site_study" => {
                let works = c.get("works").map_or(0.0, |w| {
                    float(w, "silver_per_day") / float(w, "product_kg_per_day")
                });
                let other = c
                    .get("other_silver_per_kg")
                    .and_then(toml::Value::as_float)
                    .unwrap_or(0.0);
                inputs_silver(&ledger, c) + works + other
            }
            "joint_product" => {
                let j = &c["joint"];
                let product = float(j, "product_dollars")
                    / (float(j, "product_lb") * float(j, "product_content") * KG_PER_LB);
                let other =
                    float(j, "other_dollars") / (float(j, "other_short_tons") * KG_PER_SHORT_TON);
                let share = product / (product + float(j, "other_kg_per_kg") * other);
                share * inputs_silver(&ledger, c)
            }
            "market_ratio" => {
                let r = &c["ratio"];
                price(&ledger, r["row"].as_str().unwrap()) * (float(r, "dollars") / float(r, "lb"))
                    / (float(r, "other_dollars") / float(r, "other_lb"))
            }
            other => panic!("{id}: unknown basis {other}"),
        };
        assert!(
            (float(c, "estimate") - expected).abs() < 0.011,
            "{id}: ledger {}, recomputed {expected}",
            float(c, "estimate")
        );
    }
}

fn input_kg(ledger: &toml::Value, id: &str, input: &str) -> f64 {
    cost(ledger, id)["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["row"].as_str() == Some(input))
        .map_or_else(|| panic!("{id}: no input {input}"), |i| float(i, "kg"))
}

/// The works' day at its default size, over `product_kg` made that day.
fn check_works_day(ledger: &toml::Value, id: &str, kind: WorksKind, product_kg: f64) {
    let size = &FermWorksSettings::bundled()
        .unwrap()
        .plant(kind)
        .unwrap()
        .size;
    let grams = size.default_grams_per_day;
    let construction = size.construction_silver(grams).unwrap() as f64;
    // 100 coins a person-day, 20 per mille upkeep a year, 3650 days of capital.
    let day =
        size.crew(grams) as f64 * 100.0 + construction * 0.020 / 365.0 + construction / 3650.0;
    let works = &cost(ledger, id)["works"];
    near(float(works, "silver_per_day"), day, 1e-4, id);
    near(float(works, "product_kg_per_day"), product_kg, 1e-3, id);
}

#[test]
fn the_alumina_formula_repeats_the_bayer_works() {
    let ledger = load("price-eras.toml");
    let e = ElementTable::builtin().unwrap();
    let ore = bayer::reference_ore(&e).unwrap();
    let day = bayer::run_day(&ore, &[], bayer::Setting::standard().unwrap(), &e).unwrap();
    let made = day.alumina.mass_kg(&e).unwrap();
    let id = "merchant_alumina";
    near(
        input_kg(&ledger, id, "caustic"),
        day.merchant_naoh_kg / made,
        1e-3,
        "caustic",
    );
    near(
        input_kg(&ledger, id, "coal"),
        day.report.energy.fuel_j / COAL_J_PER_KG / made,
        1e-3,
        "coal",
    );
    let size = &FermWorksSettings::bundled()
        .unwrap()
        .plant(WorksKind::AluminaWorks)
        .unwrap()
        .size;
    let of_the_size = size.default_grams_per_day as f64 / 1000.0 / ore.mass_kg(&e).unwrap();
    check_works_day(&ledger, id, WorksKind::AluminaWorks, made * of_the_size);
}

#[test]
fn the_fluoride_formulas_repeat_the_fluoride_works() {
    let ledger = load("price-eras.toml");
    let e = ElementTable::builtin().unwrap();
    let spar = FermWorksSettings::bundled()
        .unwrap()
        .plant(WorksKind::FluorideWorks)
        .unwrap()
        .size
        .default_grams_per_day as f64
        / 1000.0;
    for (id, product) in [
        ("merchant_cryolite", fluoride::Product::Cryolite),
        (
            "merchant_aluminium_fluoride",
            fluoride::Product::AluminiumFluoride,
        ),
    ] {
        let setting = fluoride::Setting::standard(product).unwrap();
        let need = fluoride::needs(spar, setting, &e).unwrap();
        let soda: Option<Lot> =
            (need.soda_kg > 0.0).then(|| fluoride::merchant_soda(need.soda_kg, &e).unwrap());
        let day = fluoride::run_day(
            spar,
            &fluoride::merchant_acid(need.sulfuric_acid_kg, &e).unwrap(),
            &fluoride::merchant_alumina(need.alumina_kg, &e).unwrap(),
            soda.as_ref(),
            setting,
            &e,
        )
        .unwrap();
        let made = day.product.mass_kg(&e).unwrap();
        for (input, kg) in [
            ("h2so4_market", need.sulfuric_acid_kg),
            ("merchant_alumina", need.alumina_kg),
            ("merchant_fluorspar", spar),
            ("coal", day.fuel_j / COAL_J_PER_KG),
        ] {
            near(input_kg(&ledger, id, input), kg / made, 1e-3, input);
        }
        if need.soda_kg > 0.0 {
            near(
                input_kg(&ledger, id, "na2co3"),
                need.soda_kg / made,
                1e-3,
                "soda",
            );
        }
        check_works_day(&ledger, id, WorksKind::FluorideWorks, made);
    }
}

#[test]
fn the_acetanilide_formula_uses_the_pharmaceutical_works_day() {
    use chemifacta_core::metallurgy::lot::Component;
    let ledger = load("price-eras.toml");
    let tables = pharma::Tables::builtin().unwrap();
    let feed_kg = FermWorksSettings::bundled()
        .unwrap()
        .plant(WorksKind::PharmaWorks)
        .unwrap()
        .size
        .default_grams_per_day as f64
        / 1000.0;
    let acetic = Lot::new(
        "material.acetic",
        "test",
        vec![Component::Chemical {
            record: "substance.acetic_acid".into(),
            formula: "CH3COOH".into(),
            phase: "l".into(),
            mol: feed_kg / 0.060_05,
        }],
    );
    // The works as a new one runs (ECON4c; since FIX7).
    let batch = pharma::works::run_pharma(pharma::works::PharmaMake::Acetanilide, &acetic, &tables)
        .unwrap();
    let made = batch.product.mass_kg(&tables.elements).unwrap();
    check_works_day(&ledger, "acetanilide", WorksKind::PharmaWorks, made);
}

/// FIX9: the chlorosilane still's day on the chlorine route at its default size: the silicon
/// and chlorine it takes, the product it makes and the works' day (`probe` prints them).
fn chlorosilane_day() -> (f64, f64, f64) {
    use chemifacta_core::{
        adv1_works::{self as adv, ChlorosilaneMake},
        element::ElementTable,
        metallurgy::lot::Component,
    };
    let e = ElementTable::builtin().unwrap();
    let silicon_kg = FermWorksSettings::bundled()
        .unwrap()
        .plant(WorksKind::ChlorosilaneWorks)
        .unwrap()
        .size
        .default_grams_per_day as f64
        / 1000.0;
    let chem =
        |record: &str, formula: &str, phase: &str, kg: f64, molar: f64| Component::Chemical {
            record: record.into(),
            formula: formula.into(),
            phase: phase.into(),
            mol: kg / molar,
        };
    let metal = Lot::new(
        "material.silicon",
        "test",
        vec![chem("substance.silicon", "Si", "s", silicon_kg, 0.028_085)],
    );
    let chlorine_kg =
        adv::chlorosilane_reagent_kg(&metal, None, ChlorosilaneMake::Chlorine, &e).unwrap();
    let chlorine = Lot::new(
        "material.chlorine",
        "test",
        vec![chem(
            "substance.chlorine",
            "Cl2",
            "g",
            chlorine_kg,
            0.070_906,
        )],
    );
    let batch = adv::run_chlorosilane(&metal, &chlorine, ChlorosilaneMake::Chlorine, &e).unwrap();
    let made: f64 = batch
        .products
        .iter()
        .filter(|p| p.0 == "chlorosilane")
        .map(|p| p.1.mass_kg(&e).unwrap())
        .sum();
    (silicon_kg, chlorine_kg, made)
}

#[test]
fn the_chlorosilane_formula_repeats_the_still_on_chlorine() {
    let ledger = load("price-eras.toml");
    let (silicon_kg, chlorine_kg, made) = chlorosilane_day();
    near(
        input_kg(&ledger, "chlorosilane", "ferm_chlorine"),
        chlorine_kg / made,
        1e-4,
        "chlorine",
    );
    near(
        input_kg(&ledger, "chlorosilane", "silicon"),
        silicon_kg / made,
        1e-4,
        "silicon",
    );
    check_works_day(&ledger, "chlorosilane", WorksKind::ChlorosilaneWorks, made);
}
