//! ORG1d: dyeing tests of madder and alizarin on wool and cotton
//! (docs/core/ORG1d-1.md).

use std::collections::BTreeMap;

use chemifacta_core::{
    dyeing::{
        ALIZARIN, ClothSample, DyeError, Dyestuff, FIXED_ALUMINIUM, FIXED_IRON, FIXED_OIL, Fibre,
        Mordant, ROOT_MATTER, Reagent, Refusal, Totals,
        data::{self, LimeRule, Recipe},
        fastness::{self, StatementCode, TestKind},
        process::{self, Stores},
        totals,
        view::{self, Shade},
    },
    element::ElementTable,
    ledger::{Ledger, Permission},
    organic::OrganicLot,
    species::Phase,
};

fn els() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn ledger() -> Ledger {
    Ledger::builtin().unwrap()
}

/// The bench's stocks as the settings give them.
fn shelf() -> Stores {
    let settings = data::settings().unwrap();
    Reagent::ALL
        .iter()
        .map(|r| {
            let lot = process::reagent_lot(*r, settings.stocks.of(*r), &ledger(), &els()).unwrap();
            (r.stock_id().to_owned(), lot)
        })
        .collect()
}

/// Everything the test holds: stocks, cloths and liquors.
#[derive(Clone, PartialEq, Debug)]
struct Table {
    stores: Stores,
    wool: ClothSample,
    cotton: ClothSample,
    samples: Vec<ClothSample>,
    liquors: Vec<OrganicLot>,
}

impl Table {
    fn new() -> Self {
        let settings = data::settings().unwrap();
        let cloth = |fibre, kg| process::stock_cloth(fibre, kg, &ledger(), &els()).unwrap();
        Self {
            stores: shelf(),
            wool: cloth(Fibre::Wool, settings.stocks.wool_cloth),
            cotton: cloth(Fibre::Cotton, settings.stocks.cotton_cloth),
            samples: Vec::new(),
            liquors: Vec::new(),
        }
    }

    fn lots(&self) -> Vec<&OrganicLot> {
        self.stores
            .values()
            .chain([&self.wool.lot, &self.cotton.lot])
            .chain(self.samples.iter().map(|c| &c.lot))
            .chain(&self.liquors)
            .collect()
    }

    fn totals(&self) -> Totals {
        totals(self.lots(), &ledger(), &els()).unwrap()
    }

    fn alizarin_mol(&self) -> f64 {
        self.lots()
            .iter()
            .map(|l| l.mol_of(ALIZARIN, Phase::Solid))
            .sum()
    }

    fn cut(&mut self, fibre: Fibre, kg: f64) -> ClothSample {
        let stock = match fibre {
            Fibre::Wool => &mut self.wool,
            Fibre::Cotton => &mut self.cotton,
        };
        let (piece, rest) = process::cut_sample(stock, kg, &ledger(), &els()).unwrap();
        *stock = rest;
        piece
    }

    fn keep(&mut self, liquors: process::Liquors) {
        self.liquors.extend([liquors.spent, liquors.waste]);
    }

    /// A sample of a recipe taken up to dyeing.
    fn prepared(&mut self, recipe: &Recipe, kg: f64) -> ClothSample {
        let mut cloth = self.cut(recipe.fibre, kg);
        if recipe.oiled {
            let (next, liquors) =
                process::oil(&cloth, &mut self.stores, &ledger(), &els()).unwrap();
            self.keep(liquors);
            cloth = next;
        }
        if recipe.mordant != Mordant::None {
            let (next, liquors) = process::mordant(
                &cloth,
                recipe.mordant,
                mid(recipe.mordant_owf),
                mid(recipe.tartar_owf),
                &mut self.stores,
                &ledger(),
                &els(),
            )
            .unwrap();
            self.keep(liquors);
            cloth = next;
        }
        cloth
    }

    fn dye(&mut self, cloth: &ClothSample, recipe: &Recipe, lime: f64, low: bool) -> ClothSample {
        let (next, liquors) = process::dye(
            cloth,
            recipe.dyestuff,
            mid(recipe.dye_owf),
            lime,
            low,
            &mut self.stores,
            &ledger(),
            &els(),
        )
        .unwrap();
        self.keep(liquors);
        next
    }

    fn soap(&mut self, cloth: &ClothSample) -> ClothSample {
        let (next, liquors) = process::soap(cloth, &mut self.stores, &ledger(), &els()).unwrap();
        self.keep(liquors);
        next
    }

    /// A finished sample of a recipe: dyed (with its lime) and soaped when
    /// the recipe has a soaping.
    fn finished(&mut self, recipe: &Recipe) -> ClothSample {
        let cloth = self.prepared(recipe, 0.005);
        let mut cloth = self.dye(&cloth, recipe, recipe_lime(recipe), false);
        if recipe.soaping.is_some() {
            cloth = self.soap(&cloth);
        }
        cloth
    }

    /// Light, washing and rubbing of three pieces of a dyed sample.
    fn test_all(&mut self, cloth: ClothSample) -> (ClothSample, [ClothSample; 3]) {
        let mut rest = cloth;
        let mut pieces = Vec::new();
        for kind in [TestKind::Light, TestKind::Washing, TestKind::Rubbing] {
            let (piece, left) = fastness::cut_test_piece(&rest, 0.0005, &ledger(), &els()).unwrap();
            rest = left;
            let tested = match kind {
                TestKind::Light => fastness::light(&piece, 4).unwrap(),
                TestKind::Washing => {
                    let (tested, waste) = fastness::washing(
                        &piece,
                        &mut self.wool,
                        &mut self.cotton,
                        &mut self.stores,
                        &ledger(),
                        &els(),
                    )
                    .unwrap();
                    self.liquors.push(waste);
                    tested
                }
                TestKind::Rubbing => {
                    let (tested, waste) =
                        fastness::rubbing(&piece, &mut self.cotton, &ledger(), &els()).unwrap();
                    self.liquors.push(waste);
                    tested
                }
            };
            pieces.push(tested);
        }
        (rest, pieces.try_into().unwrap())
    }
}

fn mid(range: [f64; 2]) -> f64 {
    (range[0] + range[1]) / 2.0
}

/// The lime share a recipe's documented colour is made with (0: none).
fn recipe_lime(recipe: &Recipe) -> f64 {
    match recipe.lime {
        LimeRule::None | LimeRule::Optional => 0.0,
        LimeRule::Required | LimeRule::RequiredForShade => mid(recipe.lime_owf.unwrap()),
    }
}

fn recipe(id: &str) -> &'static Recipe {
    data::recipes().unwrap().by_id(id).unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 + 1e-9 * a.abs().max(b.abs())
}

fn assert_same(a: &Totals, b: &Totals) {
    for (x, y) in [
        (&a.elements_mol, &b.elements_mol),
        (&a.unresolved_kg, &b.unresolved_kg),
    ] {
        for key in x.keys().chain(y.keys()) {
            let (p, q) = (
                x.get(key).copied().unwrap_or(0.0),
                y.get(key).copied().unwrap_or(0.0),
            );
            assert!(close(p, q), "{key}: {p} vs {q}");
        }
    }
    assert!(
        close(a.mass_kg, b.mass_kg),
        "{} vs {}",
        a.mass_kg,
        b.mass_kg
    );
    assert!((a.charge_mol - b.charge_mol).abs() < 1e-12);
}

fn flatten(values: impl IntoIterator<Item = f64>) -> Vec<f64> {
    values.into_iter().collect()
}

#[test]
fn data_agrees_with_the_ledger_and_every_source_is_cleared() {
    let ledger = ledger();
    let recipes = data::recipes().unwrap();
    let references = data::references().unwrap();
    data::settings().unwrap();
    for id in recipes
        .sources
        .iter()
        .cloned()
        .chain(references.sources.iter().map(|s| s.id.clone()))
    {
        let source = ledger.sources().find(|s| s.id == id).unwrap();
        assert_eq!(source.permission, Permission::Cleared, "{id}");
    }
    // Licence lines of the papers agree with the ledger's terms.
    for paper in &references.sources {
        let source = ledger.sources().find(|s| s.id == paper.id).unwrap();
        assert_eq!(source.terms_url, paper.licence_url);
        assert!(source.url.ends_with(&paper.doi), "{}", paper.id);
    }
    let value = |id: &str| ledger.property(id).unwrap().values.clone();
    let wool = &recipes.fibres.wool;
    assert_eq!(
        value("org1d.wool.keratin_composition"),
        flatten(wool.percent().iter().map(|(_, p)| *p))
    );
    let pct = |x: [f64; 2]| [x[0] * 100.0, x[1] * 100.0];
    let same =
        |a: &[f64], b: &[f64]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| close(*x, *y));
    let madder = recipe("wool_alum_madder");
    assert!(same(
        &value("org1d.wool.alum_madder_ranges"),
        &[
            pct(madder.mordant_owf),
            pct(madder.tartar_owf),
            pct(madder.dye_owf)
        ]
        .concat()
    ));
    let paste = recipe("wool_alum_alizarin");
    let lime = pct(paste.lime_owf.unwrap());
    assert!(same(
        &value("org1d.wool.alum_alizarin_ranges"),
        &[
            pct(paste.mordant_owf)[0],
            pct(paste.mordant_owf)[1],
            pct(paste.tartar_owf)[0],
            pct(paste.tartar_owf)[1],
            paste.dye_owf[0] * 100.0,
            lime[0],
            lime[1],
        ]
    ));
    assert!(same(
        &value("org1d.wool.iron_alizarin_mordant"),
        &pct(recipe("wool_iron_alizarin").mordant_owf)
    ));
    // 150-180 g of 10 % paste a kilo = 15-18 g of alizarin, as 20 % paste,
    // or as root at 2 %.
    let turkey = value("org1d.cotton.turkey_red_paste");
    let settings = data::settings().unwrap();
    for (i, grams) in turkey.iter().enumerate() {
        let alizarin_owf = grams * 0.10 / 1000.0;
        assert!(close(
            recipe("cotton_alum_alizarin").dye_owf[i],
            alizarin_owf / settings.dyestuffs.paste_alizarin_fraction
        ));
        assert!(close(
            recipe("cotton_alum_madder").dye_owf[i],
            alizarin_owf / settings.dyestuffs.madder_alizarin_fraction
        ));
    }
    let iron = value("org1d.cotton.iron_alizarin_paste");
    for (i, percent) in iron.iter().enumerate() {
        let alizarin_owf = percent / 100.0 * 0.10;
        assert!(close(
            recipe("cotton_iron_alizarin").dye_owf[i],
            alizarin_owf / settings.dyestuffs.paste_alizarin_fraction
        ));
        assert!(close(
            recipe("cotton_iron_madder").dye_owf[i],
            alizarin_owf / settings.dyestuffs.madder_alizarin_fraction
        ));
    }
    let clearing = value("org1d.cotton.turkey_red_clearing");
    for id in ["cotton_alum_alizarin", "cotton_alum_madder"] {
        let s = recipe(id).soaping.as_ref().unwrap();
        assert!(close(s.soda_crystals_owf, clearing[0] / 1000.0));
        assert!(close(s.soap_owf, (clearing[1] + clearing[2]) / 1000.0));
    }
    let washing = &recipes.washing_test;
    assert_eq!(
        value("org1d.washing_test.conditions"),
        vec![
            washing.soap_g_per_l,
            washing.liquor_ml,
            washing.temperature_c,
            washing.seconds
        ]
    );
    // The reference colours and grades, in file order.
    let colours = |study: &str| -> Vec<f64> {
        references
            .colours
            .iter()
            .filter(|c| c.study == study)
            .flat_map(|c| {
                let mut v = c.lab.or(c.lch).unwrap().to_vec();
                v.extend(c.chroma_hue.into_iter().flatten());
                v
            })
            .collect()
    };
    for study in [
        "abouelmaaty_wool",
        "cai_cotton",
        "mesrar_wool",
        "sutlovic_wool",
    ] {
        assert_eq!(
            value(&format!("org1d.colour.{study}")),
            colours(study),
            "{study}"
        );
    }
    for study in ["abouelmaaty_wool", "cai_cotton"] {
        let grades: Vec<f64> = references
            .grades
            .iter()
            .filter(|g| g.study == study)
            .flat_map(|g| g.items.iter())
            .flat_map(|i| i.grade.map(f64::from))
            .collect();
        assert_eq!(value(&format!("org1d.fastness.{study}")), grades, "{study}");
    }
    // The stock cloths hold the analysed elements.
    let stock = process::stock_cloth(Fibre::Wool, 0.1, &ledger, &els()).unwrap();
    assert!(close(stock.lot.mass_kg(&ledger, &els()).unwrap(), 0.1));
    let sulphur = stock.lot.element_mol(&ledger, &els()).unwrap()["S"];
    let mm = chemifacta_core::dyeing::molar_mass_of("S", &els()).unwrap();
    assert!(close(sulphur * mm, 0.1 * 0.0366));
}

#[test]
fn every_recipe_keeps_elements_mass_dye_and_mordant_metal() {
    let mut table = Table::new();
    let start = table.totals();
    let alizarin = table.alizarin_mol();
    let metal = |t: &Totals, e: &str| t.elements_mol.get(e).copied().unwrap_or(0.0);
    for r in &data::recipes().unwrap().recipes {
        let cloth = table.finished(r);
        let (rest, pieces) = table.test_all(cloth);
        table.samples.push(rest);
        table.samples.extend(pieces);
        let now = table.totals();
        assert_same(&start, &now);
        assert!(close(table.alizarin_mol(), alizarin), "{}", r.id);
        for e in ["Al", "Fe", "S", "Ca"] {
            assert!(close(metal(&start, e), metal(&now, e)), "{} {e}", r.id);
        }
    }
    // Nothing was made from nothing: every cloth and liquor validates.
    for lot in table.lots() {
        lot.validate(&ledger(), &els()).unwrap();
    }
}

#[test]
fn the_cloth_takes_the_set_shares_of_dye_mordant_and_oil() {
    let settings = data::settings().unwrap();
    let r = recipe("wool_alum_alizarin");
    // With and without lime.
    for (lime, share) in [
        (recipe_lime(r), settings.dye_uptake.mordanted),
        (0.0, settings.dye_uptake.without_lime),
    ] {
        let mut table = Table::new();
        let sample = table.cut(Fibre::Wool, 0.005);
        let (mordanted, liquors) = process::mordant(
            &sample,
            Mordant::Alum,
            0.08,
            0.07,
            &mut table.stores,
            &ledger(),
            &els(),
        )
        .unwrap();
        // Half the aluminium of the sulphate drawn goes onto the wool as
        // hydroxide; the rest stays in the spent bath or the waste.
        let al_mol = |lot: &OrganicLot| {
            lot.element_mol(&ledger(), &els())
                .unwrap()
                .get("Al")
                .copied()
                .unwrap_or(0.0)
        };
        let drawn = 2.0 * 0.08 * 0.005
            / chemifacta_core::dyeing::molar_mass_of("Al2(SO4)3·18H2O", &els()).unwrap();
        assert!(close(
            al_mol(&mordanted.lot),
            drawn * settings.baths.mordant_uptake
        ));
        assert!(close(
            al_mol(&liquors.spent) + al_mol(&liquors.waste),
            drawn * (1.0 - settings.baths.mordant_uptake)
        ));
        assert!(
            mordanted
                .lot
                .unidentified
                .iter()
                .any(|u| u.label == FIXED_ALUMINIUM)
        );
        let (dyed, liquors) = process::dye(
            &mordanted,
            Dyestuff::AlizarinPaste,
            0.10,
            lime,
            false,
            &mut table.stores,
            &ledger(),
            &els(),
        )
        .unwrap();
        let dye_drawn = 0.10 * 0.005 * settings.dyestuffs.paste_alizarin_fraction
            / chemifacta_core::dyeing::molar_mass_of("C14H8O4", &els()).unwrap();
        let on = dyed.lot.mol_of(ALIZARIN, Phase::Solid);
        assert!(close(on, dye_drawn * share), "{on} {dye_drawn}");
        let left = liquors.spent.mol_of(ALIZARIN, Phase::Solid)
            + liquors.waste.mol_of(ALIZARIN, Phase::Solid);
        assert!(close(left, dye_drawn * (1.0 - share)));
        // The spent bath keeps its colour only without lime.
        let seen = view::liquor_view(&liquors.spent, &ledger(), &els())
            .unwrap()
            .unwrap();
        assert_eq!(seen.coloured, lime == 0.0);
        assert!(!seen.root_residue);
    }
    // Madder: the root matter stays in the liquors, never on the cloth.
    let mut table = Table::new();
    let r = recipe("wool_alum_madder");
    let mordanted = table.prepared(r, 0.005);
    let (dyed, liquors) = process::dye(
        &mordanted,
        Dyestuff::Madder,
        0.70,
        0.015,
        false,
        &mut table.stores,
        &ledger(),
        &els(),
    )
    .unwrap();
    assert!(!dyed.lot.unidentified.iter().any(|u| u.label == ROOT_MATTER));
    let seen = view::liquor_view(&liquors.spent, &ledger(), &els())
        .unwrap()
        .unwrap();
    assert!(seen.root_residue);
    // Turkey red: the cotton keeps the set share of the oil, and iron
    // cotton holds iron(II) hydroxide.
    for (id, label) in [
        ("cotton_alum_alizarin", FIXED_ALUMINIUM),
        ("cotton_iron_alizarin", FIXED_IRON),
    ] {
        let mut table = Table::new();
        let cloth = table.prepared(recipe(id), 0.005);
        assert!(cloth.oiled);
        let oil = cloth
            .lot
            .unidentified
            .iter()
            .find(|u| u.label == FIXED_OIL)
            .unwrap();
        let drawn = data::recipes().unwrap().oiling.olive_oil_owf * 0.005;
        assert!(close(
            oil.mass_kg,
            drawn * settings.baths.oil_fixed_fraction
        ));
        assert!(cloth.lot.unidentified.iter().any(|u| u.label == label));
    }
}

#[test]
fn colours_are_the_old_books_words_for_the_recipe_followed() {
    let expected = [
        ("wool_none_madder", Shade::PaleBrownDrabStain),
        ("wool_none_alizarin", Shade::FugitiveOrangeBrown),
        ("wool_alum_madder", Shade::BrownishRed),
        ("wool_alum_alizarin", Shade::VeryBluishRed),
        ("wool_iron_madder", Shade::DarkBrown),
        ("wool_iron_alizarin", Shade::PurplishBrown),
        ("cotton_none_madder", Shade::NotDescribed),
        ("cotton_none_alizarin", Shade::HardlyDyed),
        ("cotton_alum_madder", Shade::TurkeyRed),
        ("cotton_alum_alizarin", Shade::TurkeyRedBrilliant),
        ("cotton_iron_madder", Shade::NotDescribed),
        ("cotton_iron_alizarin", Shade::PurpleOrLilac),
    ];
    assert_eq!(expected.len(), data::recipes().unwrap().recipes.len());
    for (id, shade) in expected {
        let mut table = Table::new();
        let cloth = table.finished(recipe(id));
        let note = view::shade(&cloth).unwrap().unwrap();
        assert_eq!(note.shade, shade, "{id}");
        assert_eq!(note.source.is_some(), shade != Shade::NotDescribed, "{id}");
        assert_eq!(note.brightened, id == "wool_alum_madder", "{id}");
    }
    let mut table = Table::new();
    // Alizarin on alum wool without lime: the documented poor colour.
    let r = recipe("wool_alum_alizarin");
    let cloth = table.prepared(r, 0.005);
    let poor = table.dye(&cloth, r, 0.0, false);
    assert_eq!(
        view::shade(&poor).unwrap().unwrap().shade,
        Shade::PoorDullRed
    );
    // Madder at the lower temperature.
    let r = recipe("wool_alum_madder");
    let cloth = table.prepared(r, 0.005);
    let low = table.dye(&cloth, r, 0.0, true);
    assert_eq!(
        view::shade(&low).unwrap().unwrap().shade,
        Shade::BrighterBrownishRed
    );
    // Turkey red before the clearings.
    let r = recipe("cotton_alum_madder");
    let cloth = table.prepared(r, 0.005);
    let dyed = table.dye(&cloth, r, recipe_lime(r), false);
    assert_eq!(
        view::shade(&dyed).unwrap().unwrap().shade,
        Shade::RedBeforeClearing
    );
    let cleared = table.soap(&dyed);
    assert_eq!(
        view::shade(&cleared).unwrap().unwrap().shade,
        Shade::TurkeyRed
    );
    // Undyed cloth has no colour word.
    assert_eq!(view::shade(&cloth).unwrap(), None);
    assert_eq!(
        view::cloth_view(&cloth).unwrap().mordant,
        Some(Mordant::Alum)
    );
}

fn codes(piece: &ClothSample) -> Vec<StatementCode> {
    piece
        .test
        .as_ref()
        .unwrap()
        .statements
        .iter()
        .map(|s| s.code)
        .collect()
}

#[test]
fn fastness_is_told_only_for_documented_dyeings() {
    use StatementCode::*;
    let mut table = Table::new();
    let cases: [(&str, [&[StatementCode]; 3]); 4] = [
        (
            "wool_alum_alizarin",
            [
                &[LightFast],
                &[FastToBoilingSoap, FastToMillingWithSoap, BluerByMilling],
                &[ProneToRub],
            ],
        ),
        ("wool_none_alizarin", [&[LightFugitive], &[], &[]]),
        (
            "cotton_alum_alizarin",
            [&[LightFast], &[FastToBoilingAlkali, FastToBoilingSoap], &[]],
        ),
        ("cotton_none_madder", [&[], &[], &[]]),
    ];
    for (id, expected) in cases {
        let cloth = table.finished(recipe(id));
        let (_, pieces) = table.test_all(cloth);
        for (piece, want) in pieces.iter().zip(expected) {
            assert_eq!(codes(piece), want, "{id}");
            assert!(piece.test.as_ref().unwrap().documented_conditions);
            for s in &piece.test.as_ref().unwrap().statements {
                assert!(!s.source.is_empty() && !s.locator.is_empty());
            }
        }
    }
    // Without the lime the colour needs, or before the clearing that is part
    // of Turkey red, nothing is told.
    let r = recipe("wool_alum_alizarin");
    let cloth = table.prepared(r, 0.005);
    let poor = table.dye(&cloth, r, 0.0, false);
    let (_, pieces) = table.test_all(poor);
    for piece in &pieces {
        assert!(codes(piece).is_empty());
        assert!(!piece.test.as_ref().unwrap().documented_conditions);
    }
    let r = recipe("cotton_alum_alizarin");
    let cloth = table.prepared(r, 0.005);
    let uncleared = table.dye(&cloth, r, recipe_lime(r), false);
    let (_, pieces) = table.test_all(uncleared);
    assert!(pieces.iter().all(|p| codes(p).is_empty()));
    // Optional brightening is not a condition.
    let r = recipe("wool_alum_madder");
    let cloth = table.prepared(r, 0.005);
    let dyed = table.dye(&cloth, r, 0.0, false);
    let (_, pieces) = table.test_all(dyed);
    assert_eq!(codes(&pieces[0]), vec![LightFast]);
}

#[test]
fn colour_numbers_exist_only_where_measured() {
    let refs = data::references().unwrap();
    for fibre in [Fibre::Wool, Fibre::Cotton] {
        for mordant in [Mordant::None, Mordant::Alum, Mordant::Iron] {
            // Nothing for the synthetic paste.
            assert!(
                refs.colours_for(fibre, mordant, Dyestuff::AlizarinPaste, false)
                    .is_empty()
            );
            assert!(
                refs.grades_for(fibre, mordant, Dyestuff::AlizarinPaste, false)
                    .is_empty()
            );
            // No paper measured oiled cloth: nothing is carried over to a
            // Turkey red.
            assert!(
                refs.colours_for(fibre, mordant, Dyestuff::Madder, true)
                    .is_empty()
            );
            assert!(
                refs.grades_for(fibre, mordant, Dyestuff::Madder, true)
                    .is_empty()
            );
            let colours = refs.colours_for(fibre, mordant, Dyestuff::Madder, false);
            let measured = !(fibre == Fibre::Cotton && mordant == Mordant::Iron);
            assert_eq!(!colours.is_empty(), measured, "{fibre:?} {mordant:?}");
            for (study, colour) in &colours {
                assert_eq!(study.fibre, fibre);
                assert_eq!(colour.mordant, mordant);
                // A swatch only for a stated D65 / 10 degree measurement.
                assert_eq!(
                    study.swatch_allowed(),
                    matches!(study.source.as_str(), "cai-2021" | "mesrar-2023")
                );
                if study.swatch_allowed() {
                    assert!(colour.lab.is_some());
                }
            }
            // Grades exist for fewer combinations than colours.
            let grades = refs.grades_for(fibre, mordant, Dyestuff::Madder, false);
            assert_eq!(
                !grades.is_empty(),
                measured && mordant != Mordant::Iron,
                "{fibre:?} {mordant:?}"
            );
        }
    }
    // The unoiled alum cotton a Turkey red's note names: its paper only.
    let named: Vec<&str> = refs
        .unoiled_papers(Fibre::Cotton, Mordant::Alum, Dyestuff::Madder)
        .iter()
        .map(|p| p.id.as_str())
        .collect();
    assert_eq!(named, vec!["cai-2021"]);
    assert!(
        refs.unoiled_papers(Fibre::Cotton, Mordant::Alum, Dyestuff::AlizarinPaste)
            .is_empty()
    );
    assert!(
        refs.unoiled_papers(Fibre::Cotton, Mordant::Iron, Dyestuff::Madder)
            .is_empty()
    );
    // The standards are the papers' own words.
    let standards = |study: &str| -> Vec<&str> {
        refs.study(study)
            .unwrap()
            .standards
            .iter()
            .map(|s| s.name.as_str())
            .collect()
    };
    assert_eq!(
        standards("cai_cotton"),
        vec!["AATCC-61-2007", "AATCC-8-2007", "AATCC-163-2014"]
    );
    assert!(standards("mesrar_wool").is_empty());
    // The rejected no-mordant row of Mesrar is not here.
    assert!(
        refs.colours
            .iter()
            .all(|c| !(c.study == "mesrar_wool" && c.mordant == Mordant::None))
    );
}

#[test]
fn a_swatch_maps_the_measured_white_black_and_grey_to_srgb() {
    let close = |a: [f64; 3], b: [f64; 3]| {
        assert!(
            a.iter().zip(b).all(|(a, b)| (a - b).abs() < 2e-3),
            "{a:?} {b:?}"
        );
    };
    close(data::lab_to_srgb([100.0, 0.0, 0.0]), [1.0, 1.0, 1.0]);
    close(data::lab_to_srgb([0.0, 0.0, 0.0]), [0.0, 0.0, 0.0]);
    // L* 50 is a relative luminance of 0.1842: sRGB 0.4663.
    close(
        data::lab_to_srgb([50.0, 0.0, 0.0]),
        [0.4663, 0.4663, 0.4663],
    );
    // A red stays red; a colour outside the gamut is clipped into it.
    let red = data::lab_to_srgb([29.48, 37.0, 22.64]);
    assert!(red[0] > red[1] && red[0] > red[2]);
    assert!(
        data::lab_to_srgb([60.0, 120.0, -120.0])
            .iter()
            .all(|c| (0.0..=1.0).contains(c))
    );
}

fn refused<T: std::fmt::Debug>(result: Result<T, DyeError>, want: Refusal) {
    match result {
        Err(DyeError::Refused(r)) => assert_eq!(r, want),
        other => panic!("expected {want:?}, got {other:?}"),
    }
}

#[test]
fn outside_the_recipes_is_refused_and_changes_nothing() {
    let mut table = Table::new();
    let wool = table.cut(Fibre::Wool, 0.005);
    let cotton = table.cut(Fibre::Cotton, 0.005);
    let before = table.clone();
    let (l, e) = (ledger(), els());
    let mordant =
        |c: &ClothSample, m, a, t, s: &mut Stores| process::mordant(c, m, a, t, s, &l, &e);
    let s = &mut table.stores;
    refused(
        process::cut_sample(&before.wool, 0.05, &l, &e),
        Refusal::PieceSize,
    );
    refused(
        process::cut_sample(&before.wool, 0.0005, &l, &e),
        Refusal::PieceSize,
    );
    refused(process::oil(&wool, s, &l, &e), Refusal::OilOnlyCotton);
    refused(
        mordant(&wool, Mordant::Alum, 0.20, 0.07, s),
        Refusal::MordantRange,
    );
    refused(
        mordant(&wool, Mordant::Alum, 0.08, 0.0, s),
        Refusal::MordantRange,
    );
    refused(
        mordant(&wool, Mordant::None, 0.08, 0.0, s),
        Refusal::NotARecipe,
    );
    // Unoiled cotton takes no mordant in these recipes.
    refused(
        mordant(&cotton, Mordant::Iron, 0.10, 0.0, s),
        Refusal::NotARecipe,
    );
    let dye = |c: &ClothSample, d, o, lime, low, s: &mut Stores| {
        process::dye(c, d, o, lime, low, s, &l, &e)
    };
    refused(
        dye(&wool, Dyestuff::Madder, 0.9, 0.0, false, s),
        Refusal::DyeRange,
    );
    refused(
        dye(&wool, Dyestuff::Madder, f64::NAN, 0.0, false, s),
        Refusal::DyeRange,
    );
    refused(
        dye(&wool, Dyestuff::Madder, 0.7, 0.015, false, s),
        Refusal::LimeRange,
    );
    refused(
        dye(&wool, Dyestuff::Madder, 0.7, 0.0, true, s),
        Refusal::TemperatureVariant,
    );
    refused(process::soap(&wool, s, &l, &e), Refusal::NotDyed);
    refused(
        fastness::cut_test_piece(&wool, 0.0005, &l, &e),
        Refusal::NotDyed,
    );
    assert_eq!(table, before, "refusals leave the shelf alone");

    // Orders and the rest.
    let (mordanted, liquors) = process::mordant(
        &wool,
        Mordant::Alum,
        0.095,
        0.075,
        &mut table.stores,
        &l,
        &e,
    )
    .unwrap();
    table.keep(liquors);
    // 9.5 % of mordant is within the alizarin recipe, not the madder one.
    let before = table.clone();
    let s = &mut table.stores;
    refused(
        dye(&mordanted, Dyestuff::Madder, 0.7, 0.0, false, s),
        Refusal::MordantNotForThisDye,
    );
    refused(
        mordant(&mordanted, Mordant::Iron, 0.07, 0.0, s),
        Refusal::AlreadyMordanted,
    );
    refused(
        dye(&mordanted, Dyestuff::AlizarinPaste, 0.1, 0.06, false, s),
        Refusal::LimeRange,
    );
    assert_eq!(table, before);
    let (dyed, liquors) = process::dye(
        &mordanted,
        Dyestuff::AlizarinPaste,
        0.10,
        0.045,
        false,
        &mut table.stores,
        &l,
        &e,
    )
    .unwrap();
    table.keep(liquors);
    let s = &mut table.stores;
    refused(
        dye(&dyed, Dyestuff::AlizarinPaste, 0.10, 0.045, false, s),
        Refusal::AlreadyDyed,
    );
    refused(
        mordant(&dyed, Mordant::Iron, 0.07, 0.0, s),
        Refusal::AlreadyDyed,
    );
    refused(process::soap(&dyed, s, &l, &e), Refusal::SoapNotInRecipe);
    refused(
        fastness::cut_test_piece(&dyed, 0.02, &l, &e),
        Refusal::PieceSize,
    );
    refused(
        fastness::cut_test_piece(&dyed, 0.000_1, &l, &e),
        Refusal::PieceSize,
    );
    let (piece, _) = fastness::cut_test_piece(&dyed, 0.001, &l, &e).unwrap();
    refused(fastness::light(&piece, 3), Refusal::Weeks);
    let tested = fastness::light(&piece, 2).unwrap();
    refused(
        fastness::cut_test_piece(&tested, 0.0005, &l, &e),
        Refusal::Tested,
    );
    refused(process::soap(&tested, s, &l, &e), Refusal::Tested);

    // Cotton: oil first, and only once; the recipe needs its lime.
    let (oiled, liquors) = process::oil(&cotton, &mut table.stores, &l, &e).unwrap();
    table.keep(liquors);
    let s = &mut table.stores;
    refused(process::oil(&oiled, s, &l, &e), Refusal::AlreadyOiled);
    refused(
        dye(&oiled, Dyestuff::AlizarinPaste, 0.1, 0.0, false, s),
        Refusal::NotARecipe,
    );
    let (iron, liquors) =
        process::mordant(&oiled, Mordant::Iron, 0.10, 0.0, &mut table.stores, &l, &e).unwrap();
    table.keep(liquors);
    let s = &mut table.stores;
    refused(
        dye(&iron, Dyestuff::AlizarinPaste, 0.05, 0.0, false, s),
        Refusal::LimeRequired,
    );
    refused(process::oil(&iron, s, &l, &e), Refusal::AlreadyOiled);
    let (red, liquors) = process::dye(
        &iron,
        Dyestuff::AlizarinPaste,
        0.05,
        0.015,
        false,
        &mut table.stores,
        &l,
        &e,
    )
    .unwrap();
    table.keep(liquors);
    let soaped = table.soap(&red);
    refused(
        process::soap(&soaped, &mut table.stores, &l, &e),
        Refusal::AlreadySoaped,
    );

    // A stock that has run out: nothing is taken from the shelf, not even
    // what was drawn before the missing water.
    let mut empty = table.stores.clone();
    empty.remove(Reagent::Water.stock_id());
    let before = empty.clone();
    let fresh = table.cut(Fibre::Wool, 0.005);
    refused(
        process::mordant(&fresh, Mordant::Alum, 0.08, 0.07, &mut empty, &l, &e),
        Refusal::Short,
    );
    assert_eq!(empty, before);
}

#[test]
fn the_same_steps_give_the_same_table_and_save_and_load_it() {
    let run = || {
        let mut table = Table::new();
        for id in [
            "wool_alum_madder",
            "cotton_iron_alizarin",
            "cotton_alum_madder",
        ] {
            let cloth = table.finished(recipe(id));
            let (rest, pieces) = table.test_all(cloth);
            table.samples.push(rest);
            table.samples.extend(pieces);
        }
        table
    };
    let (a, b) = (run(), run());
    assert_eq!(a, b);
    for cloth in &a.samples {
        cloth.validate(&ledger(), &els()).unwrap();
    }
    for lot in &a.liquors {
        let text = lot.save_toml().unwrap();
        let back = OrganicLot::load_toml(&text, &ledger(), &els()).unwrap();
        assert_eq!(&back, lot);
    }
    let by_material: BTreeMap<&str, usize> =
        a.liquors.iter().fold(BTreeMap::new(), |mut map, l| {
            *map.entry(l.material.as_str()).or_default() += 1;
            map
        });
    assert!(by_material.contains_key("material.dye_waste_liquor"));
}
