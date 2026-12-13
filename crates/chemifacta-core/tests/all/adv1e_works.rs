//! ADV1e: the chemistry of the four works (docs/process/ADV1e.md). Every element
//! of a day's feeds is in its products and wastes; what the outputs hold beyond
//! the feeds comes from the air or the electrodes (the economy books it).

use std::collections::BTreeMap;

use chemifacta_core::{
    adv1_works::{self as adv, AdvBatch, ChlorosilaneMake, FurnaceMake},
    element::ElementTable,
    metallurgy::{
        ash,
        carbonization::{self, carbonize_pilot, carbonize_wood},
        lot::{Component, Lot},
        retort::RetortSettings,
    },
};

fn e() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn chem(record: &str, formula: &str, phase: &str, kg: f64, molar: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol: kg / molar,
    }
}

fn lead(kg: f64) -> Lot {
    Lot::new(
        "material.lead",
        "t",
        vec![chem("substance.lead", "Pb", "s", kg, 0.2072)],
    )
}
fn litharge(kg: f64) -> Lot {
    Lot::new(
        "material.litharge",
        "t",
        vec![chem("substance.lead_oxide", "PbO", "s", kg, 0.2232)],
    )
}
fn silver(kg: f64) -> Lot {
    Lot::new(
        "material.silver",
        "t",
        vec![chem("substance.silver", "Ag", "s", kg, 0.10787)],
    )
}
fn nitric(kg: f64, w: f64) -> Lot {
    Lot::new(
        "material.nitric_acid",
        "t",
        vec![
            chem("substance.nitric_acid", "HNO3", "l", kg * w, 0.06301),
            chem("species.legacy_001", "H2O", "l", kg * (1.0 - w), 0.018015),
        ],
    )
}
fn hcl_acid(kg: f64, w: f64) -> Lot {
    Lot::new(
        "material.hydrochloric_acid",
        "t",
        vec![
            chem("species.legacy_048", "HCl", "aq", kg * w, 0.03646),
            chem("species.legacy_001", "H2O", "l", kg * (1.0 - w), 0.018015),
        ],
    )
}
fn sand(kg: f64) -> Lot {
    Lot::new(
        "material.river_sand",
        "t",
        vec![
            chem("substance.quartz", "SiO2", "s", kg * 0.93, 0.0600843),
            chem(
                "substance.kaolinite",
                "Al2Si2O5(OH)4",
                "s",
                kg * 0.05,
                0.25816,
            ),
            chem("species.legacy_072", "Fe2O3", "s", kg * 0.02, 0.15969),
        ],
    )
}
fn coke(kg: f64) -> Lot {
    let ash = kg * 0.1;
    let mut frac = BTreeMap::new();
    frac.insert("Si".to_owned(), 0.25);
    frac.insert("Al".to_owned(), 0.12);
    frac.insert("Fe".to_owned(), 0.08);
    frac.insert("O".to_owned(), 0.55);
    Lot::new(
        "material.coke",
        "t",
        vec![
            chem("species.legacy_056", "C", "s", kg * 0.9, 0.012011),
            Component::Matrix {
                record: "material.ash".into(),
                mass_kg: ash,
                mass_fractions: frac,
            },
        ],
    )
}
fn chlorine(kg: f64) -> Lot {
    Lot::new(
        "material.chlorine",
        "t",
        vec![chem("substance.chlorine", "Cl2", "g", kg, 0.070906)],
    )
}

fn totals(lots: &[&Lot], el: &ElementTable) -> BTreeMap<String, f64> {
    let mut m = BTreeMap::new();
    for l in lots {
        for (k, v) in l.element_mol(el).unwrap() {
            *m.entry(k).or_insert(0.0) += v;
        }
    }
    m
}

/// Outputs less feeds, per element, must not be negative (beyond rounding).
fn tol() -> f64 {
    1e-9
}

fn assert_nothing_lost(
    b: &AdvBatch,
    feeds: &[&Lot],
    water_kg: f64,
    el: &ElementTable,
) -> BTreeMap<String, f64> {
    let mut outs: Vec<&Lot> = b.products.iter().map(|p| &p.1).collect();
    outs.extend(b.wastes.iter().map(|w| &w.lot));
    let out = totals(&outs, el);
    let mut inn = totals(feeds, el);
    *inn.entry("H".into()).or_default() += 2.0 * water_kg / 0.018015;
    *inn.entry("O".into()).or_default() += water_kg / 0.018015;
    let mut extra = BTreeMap::new();
    for k in out.keys().chain(inn.keys()) {
        let (x, y) = (
            out.get(k).copied().unwrap_or(0.0),
            inn.get(k).copied().unwrap_or(0.0),
        );
        let d = x - y;
        assert!(d >= -tol() * x.max(y).max(1.0), "{k} lost: {y} -> {x}");
        if d > 1e-9 {
            extra.insert(k.clone(), d);
        }
    }
    extra
}

#[test]
fn accumulator_day_forms_cells_and_loses_nothing() {
    let el = e();
    let l = lead(30.0);
    let kg = adv::accumulator_litharge_kg(&l, &litharge(1.0), &el).unwrap();
    let li = litharge(kg);
    let b = adv::run_accumulator(&l, &li, &el).unwrap();
    println!(
        "vats {} electric kWh {} merchants {:?}",
        b.vats,
        b.electric_j / 3.6e6,
        b.merchants
    );
    let oil = b.merchants[0].1;
    // The merchant's oil of vitriol is a feed of the day.
    let acid = chemifacta_core::electro::lead_acid::lots::oil_of_vitriol(oil, &el).unwrap();
    let extra = assert_nothing_lost(&b, &[&l, &li, &acid], b.kept_water_kg, &el);
    println!("extra {extra:?}");
    let cell = &b.products[0].1;
    let share = adv::accumulator_formed_share(cell).unwrap();
    println!("formed share {share}");
    assert!(adv::accumulator_meets_spec(cell).unwrap(), "{share}");
    assert!(b.electric_j > 0.0);
}

#[test]
fn photo_day_makes_paper_that_meets_the_standard() {
    let el = e();
    let s = silver(2.5);
    let mol = adv::silver_mol_of(&s, &el).unwrap();
    let acid_kg = adv::photo_nitric_kg(mol, &nitric(1.0, 0.68), &el).unwrap();
    let a = nitric(acid_kg, 0.68);
    let b = adv::run_photo(&s, &a, &el).unwrap();
    let salt = Lot::new(
        "material.salt",
        "t",
        vec![chem("species.legacy_005", "Na+", "aq", 0.0, 0.0229898)],
    );
    let _ = salt;
    println!("merchants {:?} water {}", b.merchants, b.kept_water_kg);
    let salt_kg = b.merchants[0].1;
    let nacl = Lot::new(
        "material.salt",
        "t",
        vec![chem("substance.halite", "NaCl", "s", salt_kg, 0.05844)],
    );
    let paper_kg = b.merchants[1].1;
    let paper = Lot::new(
        "material.blank_paper",
        "t",
        vec![chem(
            "substance.cellulose",
            "C6H10O5",
            "s",
            paper_kg,
            chemifacta_core::metallurgy::lot::species_molar_mass_formula("C6H10O5", &el).unwrap(),
        )],
    );
    let extra = assert_nothing_lost(&b, &[&s, &a, &nacl, &paper], b.kept_water_kg, &el);
    println!("extra {extra:?}");
    let (g, share) = adv::photo_coverage(&b.products[0].1, &el).unwrap();
    println!("agcl g/m2 {g} share {share}");
    assert!(adv::photo_meets_spec(&b.products[0].1, &el).unwrap());
}

#[test]
fn furnace_day_makes_metal_or_carbide() {
    let el = e();
    for make in [FurnaceMake::Metal, FurnaceMake::Carbide] {
        let sd = sand(180.0);
        let ck = adv::furnace_carbon_kg(&sd, &coke(1.0), make, &el).unwrap();
        let c = coke(ck);
        let b = adv::run_furnace(&sd, &c, make, &el).unwrap();
        println!(
            "{make:?} vats {} kWh {} products {:?}",
            b.vats,
            b.electric_j / 3.6e6,
            b.products
                .iter()
                .map(|p| (p.0, p.1.mass_kg(&el).unwrap()))
                .collect::<Vec<_>>()
        );
        let extra = assert_nothing_lost(&b, &[&sd, &c], 0.0, &el);
        println!("extra {extra:?}");
        for (item, lot) in &b.products {
            if *item == "silicon_metal" {
                println!("si share {}", adv::metal_silicon_share(lot, &el).unwrap());
            } else {
                println!("sic share {}", adv::carbide_share(lot, &el).unwrap());
            }
        }
    }
}

#[test]
fn chlorosilane_day_rectifies() {
    let el = e();
    let sd = sand(180.0);
    let ck = adv::furnace_carbon_kg(&sd, &coke(1.0), FurnaceMake::Metal, &el).unwrap();
    let f = adv::run_furnace(&sd, &coke(ck), FurnaceMake::Metal, &el).unwrap();
    let metal = f
        .products
        .iter()
        .find(|p| p.0 == "silicon_metal")
        .unwrap()
        .1
        .clone();
    for make in [ChlorosilaneMake::Hcl, ChlorosilaneMake::Chlorine] {
        let acid_sample = hcl_acid(1.0, 0.35);
        let kg = adv::chlorosilane_reagent_kg(&metal, Some(&acid_sample), make, &el).unwrap();
        let reagent = match make {
            ChlorosilaneMake::Hcl => hcl_acid(kg, 0.35),
            ChlorosilaneMake::Chlorine => chlorine(kg),
        };
        let b = adv::run_chlorosilane(&metal, &reagent, make, &el).unwrap();
        println!(
            "{make:?} vats {} products {:?} heat {}",
            b.vats,
            b.products
                .iter()
                .map(|p| (p.0, p.1.mass_kg(&el).unwrap()))
                .collect::<Vec<_>>(),
            b.heat_j
        );
        let extra = assert_nothing_lost(&b, &[&metal, &reagent], 0.0, &el);
        println!("extra {extra:?}");
        println!(
            "impurity {}",
            adv::chlorosilane_impurity_share(&b.products[0].1, &el).unwrap()
        );
    }
}

/// FIX8: the chlorine route charges what Si + 2 Cl2 = SiCl4 takes (with the
/// excess), so the silicon of the metal all reacts. Before FIX8 it charged 1.1
/// mol of Cl2 to a mol of silicon: about half the silicon was left unreacted in
/// the chlorination residue.
#[test]
fn chlorosilane_chlorine_charges_the_stoichiometric_chlorine() {
    let el = e();
    let sd = sand(180.0);
    let ck = adv::furnace_carbon_kg(&sd, &coke(1.0), FurnaceMake::Metal, &el).unwrap();
    let f = adv::run_furnace(&sd, &coke(ck), FurnaceMake::Metal, &el).unwrap();
    let metal = f
        .products
        .iter()
        .find(|p| p.0 == "silicon_metal")
        .unwrap()
        .1
        .clone();
    let si_in = metal.element_mol(&el).unwrap()["Si"];
    let cl2_molar = 0.070906;
    let mut left = Vec::new();
    for before_fix8 in [false, true] {
        let kg = adv::chlorosilane_reagent_kg_as(
            &metal,
            None,
            ChlorosilaneMake::Chlorine,
            before_fix8,
            &el,
        )
        .unwrap();
        let reagent = chlorine(kg);
        let cl2_per_si = kg / cl2_molar / si_in;
        let b = adv::run_chlorosilane(&metal, &reagent, ChlorosilaneMake::Chlorine, &el).unwrap();
        // Every element of the feeds is in the outputs, as for the other route.
        assert_nothing_lost(&b, &[&metal, &reagent], 0.0, &el);
        let residue = b
            .wastes
            .iter()
            .find(|w| w.port == "chlorination-residue")
            .unwrap();
        let si_left = residue
            .lot
            .element_mol(&el)
            .unwrap()
            .get("Si")
            .copied()
            .unwrap_or(0.0);
        if before_fix8 {
            assert!((cl2_per_si - 1.1).abs() < 0.01, "{cl2_per_si}");
        } else {
            // 2 mol for the reaction and a tenth more.
            assert!((cl2_per_si - 2.2).abs() < 0.01, "{cl2_per_si}");
        }
        left.push(si_left / si_in);
    }
    assert!(left[0] < 1e-3, "the silicon reacts: {} left", left[0]);
    assert!(left[1] > 0.4, "before FIX8 half was left: {}", left[1]);
}

/// The coke the ovens make of the B510 coal (its ash unresolved, or split by
/// the stand-in analysis with a remainder left unresolved).
fn oven_coke(kg: f64, analysed_ash: bool) -> Lot {
    let el = e();
    let entry = carbonization::pilot()
        .unwrap()
        .entries
        .iter()
        .find(|x| x.sample == "usbm-b510-390")
        .unwrap();
    let mut coal = Lot::coal(&entry.analysis(), 50.0, &el).unwrap();
    if analysed_ash {
        let a = ash::for_sample("usbm-b510-390").unwrap().unwrap();
        coal = coal.with_ash(&a, &el).unwrap();
    }
    let program = RetortSettings {
        heating_rate_k_per_min: 2.430_555_6,
        final_temperature_k: 1173.15,
        hold_minutes: 120.0,
        pressure_pa: 101_325.0,
    };
    let coke = carbonize_pilot(&coal, &program, &el).unwrap().coke;
    let total = coke.mass_kg(&el).unwrap();
    coke.scaled(kg / total)
}

/// The charcoal a kiln makes of the pine, with its wood ash.
fn kiln_charcoal(kg: f64, analysed_ash: bool) -> Lot {
    let el = e();
    let wood = carbonization::wood_data()
        .unwrap()
        .woods
        .iter()
        .find(|w| w.sample.contains("pine"))
        .unwrap()
        .analysis();
    let mut charge = Lot::wood(&wood, 0.02, &el).unwrap();
    if analysed_ash {
        let a = ash::for_sample(&wood.sample).unwrap().unwrap();
        charge = charge.with_ash(&a, &el).unwrap();
    }
    let program = RetortSettings {
        heating_rate_k_per_min: 20.0,
        final_temperature_k: 673.15,
        hold_minutes: 60.0,
        pressure_pa: 101_325.0,
    };
    let char = carbonize_wood(&charge, &program, &el).unwrap().coke;
    let total = char.mass_kg(&el).unwrap();
    char.scaled(kg / total)
}

/// FIX15: the carbon the works make (charcoal, oven coke) carries ash of
/// unknown composition; the furnace takes it and the ash leaves unchanged
/// in the furnace's residue.
#[test]
fn fix15_the_furnace_takes_charcoal_and_oven_coke_with_their_ash() {
    let el = e();
    let sd = sand(18.0);
    for (name, carbon) in [
        ("coke", oven_coke(1.0, false)),
        ("coke, analysed ash", oven_coke(1.0, true)),
        ("charcoal", kiln_charcoal(1.0, false)),
        ("charcoal, analysed ash", kiln_charcoal(1.0, true)),
    ] {
        assert!(!carbon.unresolved_kg().is_empty(), "{name}");
        for make in [FurnaceMake::Metal, FurnaceMake::Carbide] {
            let ck = adv::furnace_carbon_kg(&sd, &carbon, make, &el).unwrap();
            let c = carbon.scaled(ck);
            let b = adv::run_furnace(&sd, &c, make, &el).unwrap();
            let item = match make {
                FurnaceMake::Metal => "silicon_metal",
                FurnaceMake::Carbide => "silicon_carbide",
            };
            assert!(
                b.products
                    .iter()
                    .any(|(i, l)| *i == item && !l.components.is_empty()),
                "{name} {make:?}"
            );
            assert_nothing_lost(&b, &[&sd, &c], 0.0, &el);
            // Every gram of the unknown ash leaves as it came, to the land.
            let mut out = BTreeMap::new();
            for w in &b.wastes {
                for (r, kg) in w.lot.unresolved_kg() {
                    assert_eq!(w.port, "furnace-residue", "{name} {make:?}");
                    *out.entry(r).or_insert(0.0) += kg;
                }
            }
            let given = c.unresolved_kg();
            assert_eq!(out.len(), given.len(), "{name} {make:?}");
            for (r, kg) in &given {
                assert!((out[r] - kg).abs() <= 1e-12 * kg, "{name} {make:?} {r}");
            }
        }
    }
}

/// An unknown part that is not ash is still not a feed the model takes.
#[test]
fn fix15_the_furnace_refuses_an_unknown_part_that_is_not_ash() {
    let el = e();
    let mut carbon = coke(10.0);
    carbon.components.push(Component::Unresolved {
        record: "material.coal_organic_matter".into(),
        mass_kg: 1.0,
    });
    assert!(adv::furnace_carbon_kg(&sand(18.0), &carbon, FurnaceMake::Metal, &el).is_err());
}
