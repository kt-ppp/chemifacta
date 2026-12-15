//! PH3e/PH3f (docs/design/ph3e-recipe-cards.md): what each band's facility
//! takes and makes in a day, built at the build form's default size and
//! settings (game/scripts/works_panel.gd, location_study.gd), against the
//! [[recipes]] of
//! data/process/routes.toml. A written weight more than 5 % off fails.
//! `cargo test -p chemifacta-planet --test all ph3e_recipes:: -- --nocapture`
//! prints what was measured.
use chemifacta_core::ammonia_recovery::{ContactorDesign, RecoveryConditions};
use chemifacta_core::anode;
use chemifacta_core::electro::copper_refining::{AnodeGradeName, lots as cr};
use chemifacta_core::metallurgy::{
    carbonization, copper_sulfide as cu,
    lot::{Component, Lot, species_molar_mass_formula},
    thermo::Species,
};
use chemifacta_core::routes::RouteBook;
use chemifacta_core::{element::ElementTable, power::Engine, resin::works::PhenolicMethod};
use chemifacta_core::{
    nitric::plant::NitricMethod,
    provisions::works::{
        GlueRaw, GlueSetting, GlueTarget, PreserveFood, PreserveMethod, PreserveSetting,
    },
};
use chemifacta_economy::{
    Economy, FertilizerFeedstock, LedgerCategory, LedgerRegion, SUPPLY_HIDE,
    regional::{
        FactoryDesign, FactoryQuote, FactorySize, LeadChamberPilotConditions, MerchantPrices,
        RegionalIndustry,
        mine::MineOutput,
        works,
        works::{
            AdvMake, CrudeSource, FermState, FermWorksSettings, PreMethod, ShaleRetortInput,
            WorksKind,
        },
    },
};
use chemifacta_environment::{Chemical, Micrograms, Phase, Stock};
use chemifacta_industry::saltworks::SaltworksConditions;
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::HOME_REGION;
use chemifacta_world::{BedKind, Mineral, Position, Region};
use std::collections::BTreeMap;

fn ug(kg: f64) -> Micrograms {
    Micrograms((kg * 1e9).round() as u128)
}

fn lot_stock(lot: &Lot) -> Stock {
    let e = ElementTable::builtin().unwrap();
    let mut parts: std::collections::BTreeMap<Chemical, u128> = Default::default();
    for c in &lot.components {
        let (formula, phase, mol) = match c {
            Component::Chemical {
                formula,
                phase,
                mol,
                ..
            } => (
                formula.clone(),
                if phase == "s" {
                    Phase::Solid
                } else {
                    Phase::Liquid
                },
                *mol,
            ),
            Component::Phase { species, mol } => (
                match species {
                    Species::Quartz => "SiO2".into(),
                    Species::Calcite => "CaCO3".into(),
                    Species::Kaolinite => chemifacta_world::Substance::Kaolinite.formula().into(),
                    Species::Hematite => "Fe2O3".into(),
                    Species::Iron => "Fe".into(),
                    other => panic!("{other:?}"),
                },
                Phase::Solid,
                *mol,
            ),
            other => panic!("{other:?}"),
        };
        let kg = mol * species_molar_mass_formula(&formula, &e).unwrap();
        *parts
            .entry(Chemical::new(&formula, phase).unwrap())
            .or_default() += ug(kg).0;
    }
    Stock::new(parts.into_iter().map(|(c, m)| (c, Micrograms(m)))).unwrap()
}

/// The recipes this file measures (step, route).
const MEASURED: usize = 60;

type Weights<'a> = &'a [(&'a str, f64)];

/// The measured day of the facility of `steps` against its recipe: the same
/// items, each within 5 %.
fn check(steps: &[&str], route: Option<&str>, inputs: Weights, fuel: Weights, outputs: Weights) {
    check_variant(steps, route, None, inputs, fuel, outputs);
}

/// PH3g: the same at one of the raw materials the build form lets the
/// facility take (`variant` names it in the data).
fn check_variant(
    steps: &[&str],
    route: Option<&str>,
    variant: Option<&str>,
    inputs: Weights,
    fuel: Weights,
    outputs: Weights,
) {
    let step = steps.join("+");
    let step = match variant {
        Some(v) => format!("{step} [{v}]"),
        None => step,
    };
    println!("== {step} {route:?}\n  in {inputs:?}\n  fuel {fuel:?}\n  out {outputs:?}");
    if std::env::var_os("PH3E_PRINT").is_some() {
        return;
    }
    let recipe = RouteBook::bundled()
        .recipes
        .iter()
        .find(|r| {
            r.steps == steps && r.route.as_deref() == route && r.variant.as_deref() == variant
        })
        .unwrap_or_else(|| panic!("no recipe for {step} {route:?}"));
    for (part, written, measured) in [
        ("inputs", &recipe.inputs, inputs),
        ("fuel", &recipe.fuel, fuel),
        ("outputs", &recipe.outputs, outputs),
    ] {
        let mut a: Vec<&str> = written.iter().map(|(k, _)| k.as_str()).collect();
        let mut b: Vec<&str> = measured.iter().map(|(k, _)| *k).collect();
        a.sort_unstable();
        b.sort_unstable();
        assert_eq!(a, b, "{step} {route:?} {part}");
        for (key, kg) in measured {
            let value = written.iter().find(|(k, _)| k == key).unwrap().1;
            assert!(
                (value - kg).abs() <= 0.05 * kg,
                "{step} {route:?} {part} {key}: written {value}, measured {kg}"
            );
        }
    }
}

#[test]
fn every_written_recipe_is_measured_here() {
    let book = RouteBook::bundled();
    let written = book
        .recipes
        .iter()
        .filter(|r| r.names_only.is_empty())
        .count();
    assert_eq!(written, MEASURED);
}

struct Site {
    region: Region,
    industry: RegionalIndustry,
    economy: Economy,
    pos: Position,
    lots: u32,
}

impl Site {
    /// Region `number` of the planet of seed 8141, fully surveyed.
    fn in_region(number: u32) -> Self {
        let config = chemifacta_planet::PlanetConfig::bundled().unwrap();
        let mut region = config.generate_region(8141, number).unwrap();
        for r in fully_surveyed_knowledge(&region).unwrap().reports() {
            region.apply_survey(r.clone()).unwrap();
        }
        let industry = RegionalIndustry::new(&mut region).unwrap();
        let mut economy = Economy::new(94).unwrap();
        economy
            .credit(LedgerCategory::Sale, 3_000_000_000, "PH3e test capital")
            .unwrap();
        let env = industry.environment();
        let grid = env.world_grid().unwrap();
        let pos = industry
            .site_candidates(&region)
            .unwrap()
            .into_iter()
            .filter_map(|(id, p)| {
                let wn = grid.water_node_at(p)?;
                let w = env.water_nodes().get(&wn)?.stock.water_mass().0;
                Some((w, std::cmp::Reverse(id.0), p))
            })
            .max_by_key(|x| (x.0, x.1))
            .unwrap()
            .2;
        Self {
            region,
            industry,
            economy,
            pos,
            lots: 0,
        }
    }

    /// Mines every deposit of `mineral` as lots and waits `days`.
    fn mine(&mut self, mineral: Mineral, grams: u64) {
        let ids: Vec<_> = self
            .region
            .truth()
            .deposits()
            .iter()
            .filter(|d| d.mineral == mineral)
            .map(|d| d.id)
            .take(1)
            .collect();
        assert!(!ids.is_empty(), "no {mineral:?} deposit");
        for deposit in ids {
            let mine = self
                .industry
                .build_mine_in(
                    &self.region,
                    deposit,
                    grams,
                    &mut self.economy,
                    LedgerRegion::HOME,
                )
                .unwrap();
            // Minerals without a lot form come out separated.
            let _ = self.industry.set_mine_output(mine, MineOutput::Lots);
        }
    }

    fn forest(&self) -> Position {
        let cell = self
            .region
            .forest_cells()
            .unwrap()
            .into_iter()
            .max_by_key(|c| (c.capacity_g, c.cell))
            .unwrap()
            .cell;
        self.region.truth().terrain().position(cell).unwrap()
    }

    fn received_stock(&mut self, stock: &Stock, lot: Lot) {
        self.lots += 1;
        let key = format!("ph3e-{}", self.lots);
        self.industry
            .receive_interregion_lot(2, &key, stock, &lot)
            .unwrap();
    }

    fn received(&mut self, lot: Lot) {
        let stock = lot_stock(&lot);
        self.received_stock(&stock, lot);
    }

    fn charcoal(&mut self, kg: f64) {
        let wood = &carbonization::wood_data().unwrap().chars[0].wood;
        let (lot, _) = works::charcoal_estimate(wood, 400).unwrap();
        self.item(works::CHARCOAL, &lot.scaled(kg));
    }

    fn item(&mut self, item: &str, lot: &Lot) {
        self.industry.receive_works_item(item, lot).unwrap();
    }

    fn acid(&mut self, kg: f64) {
        let stock = Stock::new([
            (
                Chemical::new("H2SO4", Phase::Liquid).unwrap(),
                ug(0.75 * kg),
            ),
            (Chemical::new("H2O", Phase::Liquid).unwrap(), ug(0.25 * kg)),
        ])
        .unwrap();
        self.industry
            .receive_interregion("sulfuric_acid", &stock)
            .unwrap();
    }

    fn soda_ash(&mut self, kg: f64) {
        let stock = Stock::new([(Chemical::new("Na2CO3", Phase::Solid).unwrap(), ug(kg))]).unwrap();
        self.industry
            .receive_interregion("soda_ash", &stock)
            .unwrap();
    }

    fn power(&mut self, kw: u32) {
        self.industry
            .build_power_house_in(
                &self.region,
                self.pos,
                works::PowerHouseInput {
                    engine: Engine::Compound,
                    rated_kw: kw,
                    fuel: works::KilnFuel::Coal,
                },
                &mut self.economy,
                LedgerRegion::HOME,
            )
            .unwrap();
    }

    fn works(
        &mut self,
        kind: WorksKind,
        grams: u64,
        temperature: Option<u32>,
        furnace: Option<works::FurnaceInput>,
        kiln: Option<works::KilnForm>,
        at: Position,
    ) -> u64 {
        self.industry
            .build_works_in(
                &self.region,
                kind,
                at,
                grams,
                temperature,
                furnace,
                kiln,
                &mut self.economy,
                LedgerRegion::HOME,
            )
            .unwrap()
    }

    fn days(&mut self, n: u32) {
        for _ in 0..n {
            self.industry
                .advance_day(&mut self.region, &mut self.economy)
                .unwrap();
            let mines: Vec<u64> = self.industry.mines().keys().copied().collect();
            for mine in mines {
                // Nothing to move on a day the yard is empty.
                let _ = self.industry.move_mine_yard_to_depot(mine);
            }
        }
    }

    /// The day's record of works `id` (it has to be working).
    fn record(&self, id: u64) -> works::WorksRecord {
        let w = &self.industry.works()[&id];
        assert!(w.reason.is_none(), "{:?}: {:?}", w.kind, w.reason);
        w.last
            .clone()
            .unwrap_or_else(|| panic!("{:?} has no record", w.kind))
    }
}

fn sand_lot(s: &mut Site, kg: f64) {
    let e = ElementTable::builtin().unwrap();
    let lot = cu::silica_flux_lot(kg, &e).unwrap();
    s.received(Lot::new(works::SAND_MATERIAL, "ph3e-sand", lot.components));
}

fn limestone_lot(s: &mut Site, kg: f64) {
    let e = ElementTable::builtin().unwrap();
    let lot = cu::limestone_lot(kg, &e).unwrap();
    s.received(Lot::new(
        works::LIMESTONE_MATERIAL,
        "ph3e-limestone",
        lot.components,
    ));
}

/// A rich iron ore (80 % hematite, 15 % quartz, 5 % kaolinite): the lead
/// blast furnace's iron flux.
fn iron_flux_lot(s: &mut Site, kg: f64) {
    let e = ElementTable::builtin().unwrap();
    let phase = |species: Species, f: &str, kg: f64| Component::Phase {
        species,
        mol: kg / species_molar_mass_formula(f, &e).unwrap(),
    };
    s.received(Lot::new(
        works::ORE_MATERIAL,
        "ph3e-iron",
        vec![
            phase(Species::Hematite, "Fe2O3", 0.8 * kg),
            phase(Species::Quartz, "SiO2", 0.15 * kg),
            phase(
                Species::Kaolinite,
                chemifacta_world::Substance::Kaolinite.formula(),
                0.05 * kg,
            ),
        ],
    ));
}

fn coal_lot(s: &mut Site, kg: f64) {
    let e = ElementTable::builtin().unwrap();
    let pilot = carbonization::pilot().unwrap();
    let entry = pilot
        .entries
        .iter()
        .find(|e| e.sample == "usbm-b510-390")
        .unwrap();
    let lot = Lot::coal(&entry.analysis(), kg, &e).unwrap();
    let stock = Stock::new([(
        Chemical::new("C", Phase::Solid).unwrap(),
        ug(lot.mass_kg(&e).unwrap()),
    )])
    .unwrap();
    s.received_stock(&stock, lot);
}

fn kg(map: &BTreeMap<String, f64>, key: &str) -> f64 {
    *map.get(key)
        .unwrap_or_else(|| panic!("{key} not in {map:?}"))
}

#[test]
fn measured_solid_fuels_and_kilns() {
    use works::{FurnaceFuel, FurnaceInput, GlassInput, KilnForm, KilnFuel};
    // Region 3 (coal, limestone, hematite); sand and soda ash sent in.
    let mut s = Site::in_region(3);
    s.mine(Mineral::Coal, 30_000_000);
    s.mine(Mineral::Limestone, 20_000_000);
    s.mine(Mineral::Hematite, 20_000_000);
    s.days(5);
    let at = s.pos;
    let forest = s.forest();
    s.works(WorksKind::LoggingCamp, 20_000_000, None, None, None, forest);
    s.days(3);
    s.soda_ash(50_000.0);
    sand_lot(&mut s, 50_000.0);
    let charcoal = s.works(
        WorksKind::CharcoalKiln,
        1_000_000,
        Some(400),
        None,
        None,
        at,
    );
    let coke = s.works(WorksKind::CokeOvens, 1_000_000, None, None, None, at);
    let lime = s.works(
        WorksKind::LimeKiln,
        4_000_000,
        None,
        None,
        Some(KilnForm::Lime(KilnFuel::Coal)),
        at,
    );
    let glass_form = KilnForm::Glass(GlassInput {
        sand_kg_per_t: 620,
        soda_ash_kg_per_t: 190,
        limestone_kg_per_t: 190,
        cullet_kg_per_t: 0,
        fuel: KilnFuel::Coal,
    });
    let glass = s.works(
        WorksKind::Glassworks,
        500_000,
        None,
        None,
        Some(glass_form),
        at,
    );
    let regen = s.works(
        WorksKind::Glassworks,
        500_000,
        None,
        None,
        Some(glass_form),
        at,
    );
    s.industry
        .make_regenerative(regen, &mut s.economy, LedgerRegion::HOME)
        .unwrap();
    s.days(15);
    let mut furnaces = Vec::new();
    for (name, code, fuel, stove) in [
        (
            "iron_smelt_charcoal",
            "charcoal",
            FurnaceFuel::Charcoal,
            false,
        ),
        ("iron_smelt_coke", "coke", FurnaceFuel::Coke, false),
        ("iron_smelt_hot", "coke", FurnaceFuel::Coke, true),
    ] {
        let input = FurnaceInput {
            fuel,
            limestone_kg_per_t: 1000,
            stove,
            blast_c: None,
        };
        furnaces.push((
            name,
            code,
            s.works(
                WorksKind::BlastFurnace,
                1_000_000,
                None,
                Some(input),
                None,
                at,
            ),
        ));
    }
    s.days(3);
    let r = s.record(charcoal);
    check(
        &["wood_carbonize"],
        None,
        &[("wood", r.input_kg)],
        &[],
        &[("charcoal", kg(&r.outputs_kg, "charcoal"))],
    );
    let r = s.record(coke);
    check(
        &["coke"],
        None,
        &[("coal", r.input_kg)],
        &[],
        &[
            ("coke", kg(&r.outputs_kg, "coke")),
            ("coal_tar", kg(&r.outputs_kg, "tar")),
            ("ammonia_liquor", kg(&r.outputs_kg, "ammonia_liquor")),
        ],
    );
    let r = s.record(lime);
    check(
        &["limestone_burn"],
        None,
        &[("limestone", r.input_kg)],
        &[("coal", r.kiln.as_ref().unwrap().fuel_kg)],
        &[("quicklime", kg(&r.outputs_kg, "quicklime"))],
    );
    for (step, id) in [("glass_melt", glass), ("glass_melt_regenerative", regen)] {
        let r = s.record(id);
        check(
            &[step],
            None,
            &[
                ("river_sand", 0.62 * r.input_kg),
                ("soda_ash", 0.19 * r.input_kg),
                ("limestone", 0.19 * r.input_kg),
            ],
            &[("coal", r.kiln.as_ref().unwrap().fuel_kg)],
            &[("glass", kg(&r.outputs_kg, "glass"))],
        );
    }
    for (step, fuel, id) in furnaces {
        let r = s.record(id);
        let f = r.furnace.as_ref().unwrap();
        check(
            &[step],
            None,
            &[("hematite", r.input_kg), ("limestone", f.limestone_kg)],
            &[(fuel, f.fuel_kg)],
            &[("pig_iron", f.pig_iron_kg), ("slag", f.slag_made_kg)],
        );
    }
}

#[test]
fn measured_lead_and_electrolytic_copper() {
    // Lead: a galena ore, limestone and iron flux as analysed lots sent in
    // (the furnace computes its flux from an assay), region 3's coal.
    let mut s = Site::in_region(3);
    s.mine(Mineral::Coal, 30_000_000);
    s.days(10);
    let e = ElementTable::builtin().unwrap();
    let galena = |kg: f64| {
        let mol = |f: &str, kg: f64| kg / species_molar_mass_formula(f, &e).unwrap();
        let chem = |record: &str, f: &str, kg: f64| Component::Chemical {
            record: record.into(),
            formula: f.into(),
            phase: "s".into(),
            mol: mol(f, kg),
        };
        Lot::new(
            works::ORE_GALENA,
            "ph3e-galena",
            vec![
                chem("substance.galena", "PbS", 0.25 * kg),
                chem("substance.silver_sulfide", "Ag2S", 0.0003 * kg),
                Component::Phase {
                    species: Species::Quartz,
                    mol: mol("SiO2", 0.7497 * kg),
                },
            ],
        )
    };
    s.received(galena(200_000.0));
    limestone_lot(&mut s, 200_000.0);
    iron_flux_lot(&mut s, 200_000.0);
    let at = s.pos;
    let reverb = s.works(
        WorksKind::LeadReverberatoryWorks,
        10_000_000,
        None,
        None,
        None,
        at,
    );
    s.works(WorksKind::CokeOvens, 20_000_000, None, None, None, at);
    s.days(10);
    let blast = s.works(
        WorksKind::LeadBlastFurnaceWorks,
        10_000_000,
        None,
        None,
        None,
        at,
    );
    s.days(3);
    let r = s.record(reverb);
    let l = r.lead_reverberatory.as_ref().unwrap();
    check(
        &["lead_reverb"],
        None,
        &[("lead_ore", l.ore_kg)],
        &[("coal", l.coal_kg)],
        &[("lead_bullion", l.bullion_kg)],
    );
    let r = s.record(blast);
    let l = r.lead_blast.as_ref().unwrap();
    check(
        &["lead_blast"],
        None,
        &[
            ("lead_ore", l.ore_kg),
            ("hematite", l.iron_flux_kg),
            ("limestone", l.limestone_kg),
        ],
        &[("coke", l.coke_kg)],
        &[("lead_bullion", l.bullion_kg), ("slag", l.slag_kg)],
    );

    let mut s = Site::in_region(3);
    coal_lot(&mut s, 200_000.0);
    s.power(150);
    s.power(150);
    s.item(
        works::ANODE_COPPER,
        &cr::crude_anode(AnodeGradeName::FireRefined, 100_000.0, &e).unwrap(),
    );
    s.acid(20_000.0);
    let at = s.pos;
    s.days(10);
    let electrolytic = s.works(
        WorksKind::ElectrolyticRefinery,
        10_000_000,
        None,
        None,
        None,
        at,
    );
    s.days(5);
    let r = s.record(electrolytic);
    let x = r.electrolytic.as_ref().unwrap();
    assert!(x.limit.is_none(), "{:?}", x.limit);
    check(
        &["copper_refine"],
        None,
        &[
            ("anode_copper", x.anode_kg - x.anode_returned_kg),
            ("sulfuric_acid", x.acid_kg),
        ],
        &[],
        &[
            ("refined_copper", x.refined_kg),
            ("anode_slime", x.slime_kg),
        ],
    );
}

#[test]
fn measured_copper_works() {
    use chemifacta_core::metallurgy::blast_furnace::PIG_IRON_RECORD;
    let e = ElementTable::builtin().unwrap();
    // The smelter: the copper bench's rich sulfide ore and its fluxes.
    let mut s = Site::in_region(3);
    coal_lot(&mut s, 200_000.0);
    s.received(cu::ore_lot("rich", 200_000.0, &e).unwrap());
    let flux = cu::iron_flux_lot(50_000.0, &e).unwrap();
    s.received(Lot::new(works::ORE_MATERIAL, "ph3e-flux", flux.components));
    sand_lot(&mut s, 100_000.0);
    limestone_lot(&mut s, 100_000.0);
    let at = s.pos;
    let smelter = s.works(
        WorksKind::CopperSmelterWorks,
        10_000_000,
        None,
        None,
        None,
        at,
    );
    s.days(5);
    let r = s.record(smelter);
    let c = r.copper_smelter.as_ref().unwrap();
    check(
        &["copper_roast_smelt"],
        None,
        &[
            ("copper_ore", c.ore_kg),
            ("hematite", c.iron_flux_kg),
            ("river_sand", c.silica_kg + c.converter_silica_kg),
            ("limestone", c.limestone_kg),
        ],
        &[("coal", c.roast_coal_kg + c.furnace_coal_kg)],
        &[
            ("blister_copper", c.blister_kg),
            ("slag", c.furnace_slag_kg),
        ],
    );

    // Wet copper on an atacamite ore, then its cement copper to the hearth.
    let mut s = Site::in_region(3);
    coal_lot(&mut s, 200_000.0);
    s.acid(100_000.0);
    let mol = |f: &str, kg: f64| kg / species_molar_mass_formula(f, &e).unwrap();
    s.received(Lot::new(
        works::ORE_ATACAMITE,
        "ph3e-atacamite",
        vec![
            Component::Chemical {
                record: "substance.atacamite".into(),
                formula: "Cu2Cl(OH)3".into(),
                phase: "s".into(),
                mol: mol("Cu2Cl(OH)3", 50_000.0),
            },
            Component::Phase {
                species: Species::Quartz,
                mol: mol("SiO2", 150_000.0),
            },
        ],
    ));
    s.item(
        works::PIG_IRON,
        &Lot::new(
            PIG_IRON_RECORD,
            "ph3e-pig",
            vec![Component::Phase {
                species: Species::Iron,
                mol: 1_000_000.0,
            }],
        ),
    );
    let at = s.pos;
    let wet = s.works(WorksKind::WetCopperWorks, 10_000_000, None, None, None, at);
    s.days(5);
    let r = s.record(wet);
    let w = r.wet_copper.as_ref().unwrap();
    check(
        &["copper_wet"],
        None,
        &[
            ("oxide_copper_ore", w.ore_kg),
            ("sulfuric_acid", w.h2so4_kg),
            ("pig_iron", w.pig_iron_kg),
        ],
        &[],
        &[("cement_copper", w.cement_kg)],
    );
    s.industry.pause_works(wet).unwrap();
    s.charcoal(20_000.0);
    let fire = s.works(WorksKind::FireRefinery, 1_000_000, None, None, None, at);
    s.days(5);
    let r = s.record(fire);
    let f = r.fire_refinery.as_ref().unwrap();
    check(
        &["copper_fire"],
        None,
        &[("cement_copper", f.charge_kg), ("charcoal", f.charcoal_kg)],
        &[("coal", f.coal_kg)],
        &[("anode_copper", f.anode_kg), ("slag", f.slag_kg)],
    );
}

#[test]
fn measured_chemicals() {
    // Superphosphate, ammonium sulfate, tar, alizarin.
    let mut s = Site::in_region(3);
    let city = s.region.truth().cities()[0].position;
    s.industry
        .receive_fertilizer_feedstock(FertilizerFeedstock::PhosphateRock, ug(100_000.0).0, city)
        .unwrap();
    s.industry
        .receive_fertilizer_feedstock(FertilizerFeedstock::BoneAsh, ug(100_000.0).0, city)
        .unwrap();
    s.acid(300_000.0);
    coal_lot(&mut s, 1_000_000.0);
    let at = s.pos;
    s.works(WorksKind::CokeOvens, 20_000_000, None, None, None, at);
    s.days(3);
    let lime = Lot::new(
        "material.quicklime",
        "ph3e-lime",
        vec![Component::Chemical {
            record: "species.legacy_024".into(),
            formula: "CaO".into(),
            phase: "s".into(),
            mol: 100_000.0,
        }],
    );
    s.item(works::QUICKLIME, &lime);
    let sp = s
        .industry
        .build_superphosphate_works_in(
            &s.region,
            at,
            3_600_000,
            works::SuperphosphateInput {
                feed: FertilizerFeedstock::PhosphateRock,
                curing_days: 14,
            },
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    let sp_bone = s
        .industry
        .build_superphosphate_works_in(
            &s.region,
            at,
            3_600_000,
            works::SuperphosphateInput {
                feed: FertilizerFeedstock::BoneAsh,
                curing_days: 14,
            },
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    let am = s
        .industry
        .build_ammonium_sulfate_works_in(
            &s.region,
            at,
            1_000_000,
            works::AmmoniumSulfateInput {
                fuel: works::KilnFuel::Coal,
                feed: works::AmmoniaFeed::default(),
            },
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    // PH3g: on the ammonia works' liquid ammonia (the synthetic route's feed).
    let e = ElementTable::builtin().unwrap();
    let ammonia = Lot::new(
        "substance.ammonia",
        "ph3e",
        vec![Component::Chemical {
            record: "substance.ammonia".into(),
            formula: "NH3".into(),
            phase: "l".into(),
            mol: 100_000.0 / species_molar_mass_formula("NH3", &e).unwrap(),
        }],
    );
    s.item(works::LIQUID_AMMONIA, &ammonia);
    let am_liquid = s
        .industry
        .build_ammonium_sulfate_works_in(
            &s.region,
            at,
            // The form's size in the liquid ammonia's own amount.
            works::grams_in_feed(1_000_000, works::AmmoniaFeed::LiquidAmmonia).unwrap(),
            works::AmmoniumSulfateInput {
                fuel: works::KilnFuel::Coal,
                feed: works::AmmoniaFeed::LiquidAmmonia,
            },
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    let tar = s
        .industry
        .build_dyestuff_works_in(
            &s.region,
            WorksKind::TarDistillery,
            at,
            10_000_000,
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    s.days(20);
    let r = s.record(sp);
    let x = r.superphosphate.as_ref().unwrap();
    check(
        &["superphosphate"],
        None,
        &[("phosphate_rock", x.feed_kg), ("sulfuric_acid", x.acid_kg)],
        &[],
        &[("superphosphate", x.released_kg)],
    );
    let r = s.record(sp_bone);
    let x = r.superphosphate.as_ref().unwrap();
    check_variant(
        &["superphosphate"],
        None,
        Some("bone_ash"),
        &[("bone_ash", x.feed_kg), ("sulfuric_acid", x.acid_kg)],
        &[],
        &[("superphosphate", x.released_kg)],
    );
    let r = s.record(am);
    let x = r.ammonium_sulfate.as_ref().unwrap();
    check(
        &["ammonium_sulfate"],
        None,
        &[
            ("ammonia_liquor", x.liquor_kg),
            ("sulfuric_acid", x.acid_kg),
            ("quicklime", x.quicklime_kg),
        ],
        &[("coal", x.fuel_kg)],
        &[("ammonium_sulfate", x.crystallized_kg)],
    );
    let r = s.record(am_liquid);
    let x = r.ammonium_sulfate.as_ref().unwrap();
    check(
        &["ammonium_sulfate"],
        Some("amsulfate_synthetic"),
        &[
            ("liquid_ammonia", x.liquor_kg),
            ("sulfuric_acid", x.acid_kg),
        ],
        &[],
        &[("ammonium_sulfate", x.crystallized_kg)],
    );
    let r = s.record(tar);
    let x = r.tar_distillery.as_ref().unwrap();
    let out = |key: &str| kg(&r.outputs_kg, key);
    check(
        &["tar_distill"],
        None,
        &[("coal_tar", x.tar_kg)],
        &[],
        &[
            ("crude_anthracene", out("crude_anthracene")),
            ("anthracene_mother_liquor", out("anthracene_mother_liquor")),
            ("tar_light_oil", out("tar_light_oil")),
            ("tar_middle_oil", out("tar_middle_oil")),
            ("tar_heavy_oil", out("tar_heavy_oil")),
            ("pitch", out("pitch")),
        ],
    );
}

#[test]
fn measured_resins_and_dyes() {
    use works::{PhenolicSetting, ResinState};
    let mut s = Site::in_region(3);
    s.mine(Mineral::Limestone, 30_000_000);
    s.days(5);
    coal_lot(&mut s, 20_000_000.0);
    s.acid(200_000.0);
    s.soda_ash(200_000.0);
    s.power(150);
    let forest = s.forest();
    s.works(WorksKind::LoggingCamp, 20_000_000, None, None, None, forest);
    s.days(3);
    let at = s.pos;
    s.works(WorksKind::CokeOvens, 36_000_000, None, None, None, at);
    s.days(3);
    s.industry
        .build_dyestuff_works_in(
            &s.region,
            WorksKind::TarDistillery,
            at,
            20_000_000,
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    let resin = |s: &mut Site, kind, grams, state| {
        s.industry
            .build_resin_works_in(
                &s.region,
                kind,
                at,
                grams,
                state,
                &mut s.economy,
                LedgerRegion::HOME,
            )
            .unwrap()
    };
    let plain = ResinState { phenolic: None };
    let wood = resin(&mut s, WorksKind::WoodDistillery, 1_000_000, plain);
    // Upstream stock first, so that the works downstream run at their size.
    s.days(100);
    let formalin = resin(&mut s, WorksKind::FormalinWorks, 200_000, plain);
    let tar_phenol = resin(&mut s, WorksKind::TarPhenolWorks, 1_200_000, plain);
    let synth = resin(&mut s, WorksKind::SyntheticPhenolWorks, 1_000_000, plain);
    s.days(1);
    let r = s.record(formalin);
    let x = r.resin.as_ref().unwrap();
    check(
        &["formalin"],
        None,
        &[("methanol", x.feed_kg)],
        &[("coal", x.coal_kg)],
        &[("formalin", kg(&r.outputs_kg, "formalin"))],
    );
    let r = s.record(tar_phenol);
    let x = r.resin.as_ref().unwrap();
    check(
        &["tar_phenol"],
        None,
        &[
            ("tar_middle_oil", x.feed_kg),
            ("caustic_soda", kg(&x.used_kg, "caustic_soda")),
            ("sulfuric_acid", kg(&x.used_kg, "sulfuric_acid")),
        ],
        &[("coal", x.coal_kg)],
        &[
            ("phenol", kg(&r.outputs_kg, "phenol")),
            ("tar_heavy_oil", kg(&r.outputs_kg, "tar_heavy_oil")),
        ],
    );
    let r = s.record(synth);
    let x = r.resin.as_ref().unwrap();
    check(
        &["synth_phenol"],
        None,
        &[
            (
                "tar_light_oil",
                x.feed_kg - kg(&r.outputs_kg, "tar_light_oil"),
            ),
            ("caustic_soda", kg(&x.used_kg, "caustic_soda")),
            ("slaked_lime", kg(&x.used_kg, "slaked_lime")),
            ("soda_ash", kg(&x.used_kg, "soda_ash")),
            ("sulfuric_acid", kg(&x.used_kg, "sulfuric_acid")),
        ],
        &[("coal", x.coal_kg)],
        &[("phenol", kg(&r.outputs_kg, "phenol"))],
    );
    let phenolic = resin(
        &mut s,
        WorksKind::PhenolicResinWorks,
        100_000,
        ResinState {
            phenolic: Some(PhenolicSetting {
                method: PhenolicMethod::Resol,
                filled: false,
            }),
        },
    );
    s.days(1);
    let r = s.record(phenolic);
    let x = r.resin.as_ref().unwrap();
    check(
        &["phenolic_cure"],
        None,
        &[
            ("phenol", x.feed_kg),
            ("formalin", kg(&x.used_kg, "formalin")),
        ],
        &[("coal", x.coal_kg)],
        &[("phenolic_resin", kg(&r.outputs_kg, "phenolic_resin"))],
    );
    let lime = Lot::new(
        "material.quicklime",
        "ph3e-lime",
        vec![Component::Chemical {
            record: "species.legacy_024".into(),
            formula: "CaO".into(),
            phase: "s".into(),
            mol: 100_000.0,
        }],
    );
    s.item(works::QUICKLIME, &lime);
    s.industry.pause_works(synth).unwrap();
    let alizarin = s
        .industry
        .build_dyestuff_works_in(
            &s.region,
            WorksKind::AlizarinWorks,
            at,
            5_000,
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    s.days(5);
    let rubber_cure = chemifacta_core::rubber::works::settings()
        .unwrap()
        .default_cure;
    s.industry
        .receive_crude_rubber(ug(1_000.0).0, s.industry.day())
        .unwrap();
    let rubber = s
        .industry
        .build_rubber_works_in(
            &s.region,
            at,
            50_000,
            rubber_cure,
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    s.days(5);
    let r = s.record(wood);
    let x = r.resin.as_ref().unwrap();
    let out = |key: &str| kg(&r.outputs_kg, key);
    check(
        &["wood_distill"],
        None,
        &[("wood", x.feed_kg)],
        &[("coal", x.coal_kg)],
        &[
            ("charcoal", out("charcoal")),
            ("methanol", out("methanol")),
            ("acetic_acid", out("acetic_acid")),
            ("wood_tar", out("wood_tar")),
        ],
    );
    let r = s.record(alizarin);
    let x = r.alizarin.as_ref().unwrap();
    check(
        &["alizarin_synth"],
        None,
        &[
            ("crude_anthracene", x.crude_anthracene_kg),
            ("potassium_dichromate", x.dichromate_kg),
            ("sulfuric_acid", x.acid_kg),
            ("fuming_sulfuric_acid", x.oleum_kg),
            (
                "soda_ash",
                x.causticizing_soda_ash_kg + x.neutralizing_soda_ash_kg,
            ),
            ("quicklime", x.quicklime_kg),
            ("limestone", x.limestone_kg),
            ("potassium_chlorate", x.chlorate_kg),
        ],
        &[("coal", x.coal_kg)],
        &[("alizarin_paste", x.paste_kg)],
    );
    let r = s.record(rubber);
    let x = r.rubber.as_ref().unwrap();
    check(
        &["rubber_cure"],
        None,
        &[("crude_rubber", x.crude_kg), ("sulfur", x.sulphur_kg)],
        &[("coal", x.coal_kg)],
        &[("rubber_goods", x.goods_kg)],
    );
}

fn ferm(s: &mut Site, kind: WorksKind, grams: u64, state: FermState) -> u64 {
    s.industry
        .build_ferm_works_in(
            &s.region,
            kind,
            s.pos,
            grams,
            state,
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap()
}

fn site_with_power() -> Site {
    let mut s = Site::in_region(3);
    s.mine(Mineral::Limestone, 30_000_000);
    s.days(5);
    coal_lot(&mut s, 2_000_000.0);
    s.power(150);
    s
}

#[test]
fn measured_ferm() {
    let mut s = site_with_power();
    let day = s.industry.day();
    s.industry
        .receive_crop("tuber", ug(100_000.0).0, day)
        .unwrap();
    s.industry
        .receive_animal(SUPPLY_HIDE, ug(500_000.0).0)
        .unwrap();
    let lime = Lot::new(
        "material.quicklime",
        "ph3e-lime",
        vec![Component::Chemical {
            record: "species.legacy_024".into(),
            formula: "CaO".into(),
            phase: "s".into(),
            mol: 1_000_000.0,
        }],
    );
    s.item(works::QUICKLIME, &lime);
    let starch = ferm(
        &mut s,
        WorksKind::StarchSugarWorks,
        1_000_000,
        FermState::pre(PreMethod::StarchExtraction),
    );
    let glue = ferm(
        &mut s,
        WorksKind::GlueWorks,
        2_000_000,
        FermState::glue(GlueSetting {
            raw: GlueRaw::Hide,
            target: GlueTarget::Glue,
        }),
    );
    // PH3g: the same works on bones (the form's other raw material).
    s.industry
        .receive_animal(chemifacta_economy::SUPPLY_BONE, ug(500_000.0).0)
        .unwrap();
    let bone_glue = ferm(
        &mut s,
        WorksKind::GlueWorks,
        2_000_000,
        FermState::glue(GlueSetting {
            raw: GlueRaw::Bone,
            target: GlueTarget::Glue,
        }),
    );
    s.days(3);
    let r = s.record(starch);
    let x = r.ferm.as_ref().unwrap();
    check(
        &["starch"],
        None,
        &[("tuber", x.feed_kg), ("water", x.water_t * 1000.0)],
        &[("coal", x.coal_kg)],
        &[("dried_starch", kg(&r.outputs_kg, "dried_starch"))],
    );
    for _ in 0..20 {
        s.days(1);
        if s.industry.works()[&glue]
            .last
            .as_ref()
            .is_some_and(|r| r.outputs_kg.contains_key("animal_glue"))
        {
            break;
        }
    }
    let r = s.record(glue);
    let x = r.ferm.as_ref().unwrap();
    check(
        &["glue_boil"],
        None,
        &[
            ("hide_pieces", x.feed_kg),
            ("quicklime", kg(&x.used_kg, "lime")),
            ("hydrochloric_acid", kg(&x.used_kg, "hydrochloric_acid")),
        ],
        &[("coal", x.coal_kg)],
        &[("animal_glue", kg(&r.outputs_kg, "animal_glue"))],
    );
    for _ in 0..20 {
        if s.industry.works()[&bone_glue]
            .last
            .as_ref()
            .is_some_and(|r| r.outputs_kg.contains_key("animal_glue"))
        {
            break;
        }
        s.days(1);
    }
    let r = s.record(bone_glue);
    let x = r.ferm.as_ref().unwrap();
    check_variant(
        &["glue_boil"],
        None,
        Some("bone"),
        &[
            ("bone", x.feed_kg),
            ("quicklime", kg(&x.used_kg, "lime")),
            ("hydrochloric_acid", kg(&x.used_kg, "hydrochloric_acid")),
        ],
        &[("coal", x.coal_kg)],
        &[("animal_glue", kg(&r.outputs_kg, "animal_glue"))],
    );
    s.industry.pause_works(bone_glue).unwrap();
    s.industry
        .receive_crop("tuber", ug(100_000.0).0, s.industry.day())
        .unwrap();
    let salted = ferm(
        &mut s,
        WorksKind::PreservingWorks,
        2_000_000,
        FermState::preserving(PreserveSetting {
            food: PreserveFood::Tuber,
            method: PreserveMethod::Salt,
        }),
    );
    s.days(1);
    let r = s.record(salted);
    let x = r.ferm.as_ref().unwrap();
    check(
        &["preserve_salt"],
        None,
        &[("tuber", x.feed_kg), ("salt", kg(&x.used_kg, "salt"))],
        &[],
        &[("preserved_food", kg(&r.outputs_kg, "preserved_food"))],
    );
    s.industry.pause_works(salted).unwrap();
    let e = ElementTable::builtin().unwrap();
    let vinegar = Lot::new(
        "substance.acetic_acid",
        "ph3e-vinegar",
        vec![Component::Chemical {
            record: "substance.acetic_acid".into(),
            formula: "C2H4O2".into(),
            phase: "aq".into(),
            mol: 5_000.0 / species_molar_mass_formula("C2H4O2", &e).unwrap(),
        }],
    );
    s.item(works::ACETIC_ACID, &vinegar);
    s.industry
        .receive_crop("tuber", ug(100_000.0).0, s.industry.day())
        .unwrap();
    let pickled = ferm(
        &mut s,
        WorksKind::PreservingWorks,
        2_000_000,
        FermState::preserving(PreserveSetting {
            food: PreserveFood::Tuber,
            method: PreserveMethod::Vinegar,
        }),
    );
    s.days(1);
    let r = s.record(pickled);
    let x = r.ferm.as_ref().unwrap();
    check(
        &["preserve_vinegar"],
        None,
        &[
            ("tuber", x.feed_kg),
            ("acetic_acid", kg(&x.used_kg, "acetic_acid")),
        ],
        &[],
        &[("preserved_food", kg(&r.outputs_kg, "preserved_food"))],
    );
    // PH3g: the other foods the form lays down (one works a day each).
    s.industry.pause_works(pickled).unwrap();
    let preserved = |s: &mut Site, food, method| {
        let id = ferm(
            s,
            WorksKind::PreservingWorks,
            2_000_000,
            FermState::preserving(PreserveSetting { food, method }),
        );
        s.days(1);
        let r = s.record(id);
        s.industry.pause_works(id).unwrap();
        r
    };
    s.industry
        .receive_animal(chemifacta_economy::SUPPLY_MEAT, ug(100_000.0).0)
        .unwrap();
    let r = preserved(&mut s, PreserveFood::Meat, PreserveMethod::Salt);
    let x = r.ferm.as_ref().unwrap();
    check_variant(
        &["preserve_salt"],
        None,
        Some("meat"),
        &[("meat", x.feed_kg), ("salt", kg(&x.used_kg, "salt"))],
        &[],
        &[("preserved_food", kg(&r.outputs_kg, "preserved_food"))],
    );
    s.industry
        .receive_crop("root", ug(100_000.0).0, s.industry.day())
        .unwrap();
    let r = preserved(&mut s, PreserveFood::SweetRoot, PreserveMethod::Salt);
    let x = r.ferm.as_ref().unwrap();
    check_variant(
        &["preserve_salt"],
        None,
        Some("sweet_root"),
        &[("sweet_root", x.feed_kg), ("salt", kg(&x.used_kg, "salt"))],
        &[],
        &[("preserved_food", kg(&r.outputs_kg, "preserved_food"))],
    );
    s.industry
        .receive_crop("root", ug(100_000.0).0, s.industry.day())
        .unwrap();
    let r = preserved(&mut s, PreserveFood::SweetRoot, PreserveMethod::Vinegar);
    let x = r.ferm.as_ref().unwrap();
    check_variant(
        &["preserve_vinegar"],
        None,
        Some("sweet_root"),
        &[
            ("sweet_root", x.feed_kg),
            ("acetic_acid", kg(&x.used_kg, "acetic_acid")),
        ],
        &[],
        &[("preserved_food", kg(&r.outputs_kg, "preserved_food"))],
    );
}

#[test]
fn measured_nitric_and_aluminium() {
    let mut s = Site::in_region(3);
    let e = ElementTable::builtin().unwrap();
    let chemical = |material: &str, f: &str, phase: &str, kg: f64| {
        Lot::new(
            material,
            "ph3e",
            vec![Component::Chemical {
                record: material.into(),
                formula: f.into(),
                phase: phase.into(),
                mol: kg / species_molar_mass_formula(f, &e).unwrap(),
            }],
        )
    };
    s.item(
        works::NITRE,
        &chemical("substance.sodium_nitrate", "NaNO3", "s", 20_000.0),
    );
    coal_lot(&mut s, 2_000_000.0);
    s.acid(200_000.0);
    let nitric = |s: &mut Site, method, grams| {
        s.industry
            .build_nitric_works_in(
                &s.region,
                s.pos,
                grams,
                works::NitricWorksInput {
                    method,
                    towers: 4,
                    water_c: 15,
                    soda_tower: false,
                },
                &mut s.economy,
                LedgerRegion::HOME,
            )
            .unwrap()
    };
    let retort = nitric(&mut s, NitricMethod::Retort, 200_000);
    s.days(3);
    let r = s.record(retort);
    let x = r.nitric.as_ref().unwrap();
    check(
        &["nitric_retort"],
        None,
        &[
            ("nitratine", x.nitre_kg),
            ("sulfuric_acid", x.sulfuric_acid_kg),
        ],
        &[("coal", x.furnace_coal_kg + x.concentration_coal_kg)],
        &[
            ("nitric_acid", kg(&r.outputs_kg, "nitric_acid")),
            ("nitre_cake", kg(&r.outputs_kg, "nitre_cake")),
        ],
    );
    s.item(
        works::LIQUID_AMMONIA,
        &chemical("substance.ammonia", "NH3", "l", 20_000.0),
    );
    s.power(150);
    let oxidation = nitric(&mut s, NitricMethod::Oxidation, 200_000);
    s.days(3);
    let r = s.record(oxidation);
    let x = r.nitric.as_ref().unwrap();
    check(
        &["ammonia_oxidize"],
        None,
        &[("liquid_ammonia", x.liquid_ammonia_kg)],
        &[],
        &[("nitric_acid", kg(&r.outputs_kg, "nitric_acid"))],
    );

    // Aluminium: region 3's bauxite; the rest the merchants' or sent in.
    let mut s = site_with_power();
    for _ in 0..3 {
        s.power(150);
    }
    s.mine(Mineral::Bauxite, 30_000_000);
    s.days(10);
    s.acid(100_000.0);
    s.soda_ash(100_000.0);
    let bayer = ferm(
        &mut s,
        WorksKind::AluminaWorks,
        1_000_000,
        FermState::adv(AdvMake::Alumina),
    );
    let coke = Lot::new(
        anode::PETROLEUM_COKE,
        "",
        vec![Component::Matrix {
            record: anode::PETROLEUM_COKE.into(),
            mass_kg: 10_000.0,
            mass_fractions: [("C".to_string(), 0.95), ("H".to_string(), 0.05)]
                .into_iter()
                .collect(),
        }],
    );
    s.item(works::PETROLEUM_COKE, &coke);
    // PH3g: the coke of the ovens, the anode works' other filler.
    let at = s.pos;
    s.works(WorksKind::CokeOvens, 1_000_000, None, None, None, at);
    s.days(5);
    let pitch = Lot::new(
        anode::PITCH,
        "",
        vec![Component::Matrix {
            record: anode::PITCH.into(),
            mass_kg: 50_000.0,
            mass_fractions: [
                ("C", 0.915),
                ("H", 0.047),
                ("O", 0.022),
                ("N", 0.01),
                ("S", 0.006),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
        }],
    );
    s.item(works::PITCH, &pitch);
    let settings = FermWorksSettings::bundled().unwrap();
    let default = |kind| settings.plant(kind).unwrap().size.default_grams_per_day;
    let anodes = ferm(
        &mut s,
        WorksKind::AnodeWorks,
        default(WorksKind::AnodeWorks),
        FermState::adv(AdvMake::AnodePetroleumCoke),
    );
    let oven_anodes = ferm(
        &mut s,
        WorksKind::AnodeWorks,
        default(WorksKind::AnodeWorks),
        FermState::adv(AdvMake::AnodeOvenCoke),
    );
    let cryolite = ferm(
        &mut s,
        WorksKind::FluorideWorks,
        default(WorksKind::FluorideWorks),
        FermState::adv(AdvMake::Cryolite),
    );
    let potline = ferm(
        &mut s,
        WorksKind::AluminiumWorks,
        default(WorksKind::AluminiumWorks),
        FermState::adv(AdvMake::Aluminium),
    );
    s.days(3);
    // What went in, whether from the warehouse or the merchants.
    let went = |x: &works::FermRecord, key: &str| {
        let of = |map: &BTreeMap<String, f64>| map.get(key).copied().unwrap_or(0.0);
        of(&x.used_kg).max(of(&x.own_kg))
    };
    let r = s.record(bayer);
    let x = r.ferm.as_ref().unwrap();
    check(
        &["bayer"],
        None,
        &[
            ("bauxite", x.feed_kg),
            ("caustic_soda", went(x, "sodium_hydroxide")),
        ],
        &[("coal", x.coal_kg)],
        &[("alumina", kg(&r.outputs_kg, "alumina"))],
    );
    let r = s.record(anodes);
    let x = r.ferm.as_ref().unwrap();
    check(
        &["anode"],
        None,
        &[("petroleum_coke", x.feed_kg), ("pitch", went(x, "pitch"))],
        &[("coal", x.coal_kg)],
        &[("carbon_anode", kg(&r.outputs_kg, "carbon_anode"))],
    );
    let r = s.record(oven_anodes);
    let x = r.ferm.as_ref().unwrap();
    check_variant(
        &["anode"],
        None,
        Some("oven_coke"),
        &[("coke", x.feed_kg), ("pitch", went(x, "pitch"))],
        &[("coal", x.coal_kg)],
        &[("carbon_anode", kg(&r.outputs_kg, "carbon_anode"))],
    );
    let r = s.record(cryolite);
    let x = r.ferm.as_ref().unwrap();
    check(
        &["fluoride"],
        None,
        &[
            ("fluorspar", x.feed_kg),
            ("sulfuric_acid", went(x, "sulfuric_acid")),
            ("soda_ash", went(x, "soda_ash")),
            ("alumina", went(x, "alumina")),
        ],
        &[("coal", x.coal_kg)],
        &[("cryolite", kg(&r.outputs_kg, "cryolite"))],
    );
    let r = s.record(potline);
    let x = r.ferm.as_ref().unwrap();
    assert!(x.limit.is_none(), "{:?}", x.limit);
    check(
        &["al_electrolysis"],
        None,
        &[
            ("alumina", went(x, "alumina")),
            ("cryolite", went(x, "cryolite")),
            ("aluminium_fluoride", went(x, "aluminium_fluoride")),
            ("carbon_anode", went(x, "carbon_anode")),
        ],
        &[],
        &[("aluminium", kg(&r.outputs_kg, "aluminium"))],
    );
}

fn refined(r: &works::RefineryRecord) -> [(&'static str, f64); 5] {
    [
        ("lamp_oil", r.lamp_oil_kg),
        ("paraffin_wax", r.wax_kg),
        ("naphtha", r.naphtha_kg),
        ("heavy_oil", r.heavy_kg),
        ("petroleum_coke", r.coke_kg),
    ]
}

#[test]
fn measured_petroleum() {
    use crate::elec2d_works::{step, supplies, wet_site, works_of};
    use crate::pet1d_refinery::{record, refinery_input, refinery_world};
    let (mut world, chains, well) = refinery_world();
    let site = wet_site(&world, 2);
    let mut input = refinery_input(CrudeSource::Tank(well));
    input.press_wax = true;
    let plant = world.build_refinery(2, site, 10_000_000, &input).unwrap();
    step(&mut world, &chains);
    step(&mut world, &chains);
    let r = record(&world, 2, plant);
    check(
        &["petroleum_refine"],
        None,
        &[
            ("crude_oil", r.crude_kg),
            ("sulfuric_acid", r.acid_kg),
            ("caustic_soda", r.caustic_kg),
        ],
        &[("coal", r.coal_kg + r.chiller_coal_kg)],
        &refined(&r),
    );

    let (mut world, mut chains) = supplies();
    world
        .economy_mut()
        .credit(LedgerCategory::Sale, 800_000_000, "PH3e test capital")
        .unwrap();
    let bed = world.petroleum_system(HOME_REGION).unwrap().beds[0].clone();
    world
        .observe_petroleum(HOME_REGION, bed.position, 2)
        .unwrap();
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    world.build_pit(HOME_REGION, bed.id, 80_000_000).unwrap();
    let coal = world
        .region(HOME_REGION)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::Coal)
        .unwrap()
        .id;
    let mine = world.build_mine(HOME_REGION, coal, 30_000_000).unwrap();
    world
        .with_region(HOME_REGION, |_, industry, _| {
            industry.set_mine_output(mine, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    chains.add_mine(HOME_REGION, mine);
    for _ in 0..20 {
        step(&mut world, &chains);
    }
    let site = wet_site(&world, HOME_REGION);
    let retort = world
        .build_shale_retort(
            HOME_REGION,
            site,
            50_000_000,
            ShaleRetortInput {
                rock: BedKind::OilShale,
            },
        )
        .unwrap();
    for _ in 0..20 {
        step(&mut world, &chains);
    }
    let w = works_of(&world, HOME_REGION, retort);
    assert_eq!(w.reason, None, "{:?}", w.reason);
    let r = w.last.unwrap().shale_retort.unwrap();
    check(
        &["shale_retort"],
        None,
        &[("oil_shale", r.rock_kg)],
        &[("coal", r.coal_kg)],
        &[
            ("shale_crude_oil", r.oil_kg),
            ("ammonia_liquor", r.liquor_kg),
        ],
    );
    // The retort's oil, refined on a site with acid and soda given.
    let crude =
        world.region(HOME_REGION).unwrap().industry().works_store()[works::SHALE_CRUDE].clone();
    let mut s = Site::in_region(3);
    s.item(works::SHALE_CRUDE, &crude);
    s.acid(50_000.0);
    let e = ElementTable::builtin().unwrap();
    let liquor = chemifacta_core::bayer::make_liquor(5_000.0, 10_000.0, &e).unwrap();
    s.item(works::CAUSTIC_LIQUOR, &liquor);
    coal_lot(&mut s, 100_000.0);
    let plant = s
        .industry
        .build_refinery_in(
            &s.region,
            s.pos,
            10_000_000,
            &refinery_input(CrudeSource::RetortOil),
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    s.days(1);
    let plant = &s.industry.works()[&plant];
    assert_eq!(plant.reason, None, "{:?}", plant.reason);
    let r = plant.last.as_ref().unwrap().refinery.clone().unwrap();
    check(
        &["petroleum_refine"],
        Some("lamp_shale"),
        &[
            ("shale_crude_oil", r.crude_kg),
            ("sulfuric_acid", r.acid_kg),
            ("caustic_soda", r.caustic_kg),
        ],
        &[("coal", r.coal_kg + r.chiller_coal_kg)],
        &refined(&r),
    );
}

#[test]
fn measured_factories() {
    let s = Site::in_region(1);
    // The saltworks starts at a quarter (location_study.gd
    // SALTWORKS_FIRST_FACTOR), the lead chamber and soda works at 1.
    let quote_in = |s: &Site, design: FactoryDesign, factor: f64| {
        s.industry
            .site_candidates(&s.region)
            .unwrap()
            .into_iter()
            .find_map(|(candidate, _)| {
                s.industry
                    .quote_build_design(
                        &s.region,
                        candidate,
                        design.clone(),
                        FactorySize::Pilot,
                        factor,
                        None,
                        Some(MerchantPrices::with_import_freight(10.026).unwrap()),
                    )
                    .ok()
            })
            .expect("a site for the factory")
    };
    let quote = |design: FactoryDesign, factor: f64| quote_in(&s, design, factor);
    let kg_of = |stock: &Stock| stock.total().unwrap().0 as f64 / 1e9;
    let feed = |q: &FactoryQuote, port: &str| {
        q.feeds
            .iter()
            .filter(|f| f.port == port)
            .map(|f| kg_of(&f.daily_stock))
            .sum::<f64>()
    };
    let q = quote(
        FactoryDesign::Saltworks(SaltworksConditions::traditional()),
        0.25,
    );
    check(
        &["salt_evaporate"],
        None,
        &[("brine", feed(&q, "saltworks-brine:feed"))],
        &[("coal", feed(&q, "saltworks-pans:fuel"))],
        &[("salt", q.product_kg_per_day)],
    );
    let q = quote(
        FactoryDesign::LeadChamber(LeadChamberPilotConditions::default()),
        1.0,
    );
    let pot_acid = feed(&q, "nitre-pot-acid:feed");
    check(
        &["lead_chamber"],
        None,
        &[
            ("sulfur", feed(&q, "sulfur-feed:feed")),
            ("nitre", feed(&q, "sulfur-feed:nitre")),
            ("water", feed(&q, "chamber:steam-water")),
        ],
        &[],
        &[(
            "sulfuric_acid",
            kg_of(&q.outputs["product-acid"]) - pot_acid,
        )],
    );
    // PH3g: the chamber's other sulfur source, roasted pyrites (region 3 has
    // the deposit).
    let hills = Site::in_region(3);
    let q = quote_in(
        &hills,
        FactoryDesign::LeadChamber(LeadChamberPilotConditions {
            source: chemifacta_core::sulfuric_acid::SulfurSource::Pyrite,
            ..LeadChamberPilotConditions::default()
        }),
        1.0,
    );
    let pot_acid = feed(&q, "nitre-pot-acid:feed");
    check_variant(
        &["lead_chamber"],
        None,
        Some("pyrite"),
        &[
            ("pyrite", feed(&q, "sulfur-feed:feed")),
            ("nitre", feed(&q, "sulfur-feed:nitre")),
            ("water", feed(&q, "chamber:steam-water")),
        ],
        &[],
        &[(
            "sulfuric_acid",
            kg_of(&q.outputs["product-acid"]) - pot_acid,
        )],
    );
}

#[test]
fn measured_soda_works() {
    use chemifacta_core::brine_purification::PurificationSettings;
    use chemifacta_process::soda::{SodaRoute, SodaSettings};
    // Region 1, where the institute starts: the location study's quote at the
    // default design factor, recovery apparatus and brine purification.
    let s = Site::in_region(1);
    let quote = |route: SodaRoute, dissolved: bool| {
        let mut settings = SodaSettings::default();
        let tower = || Some(ContactorDesign::SieveTray);
        let mut recovery = RecoveryConditions {
            contactor: tower(),
            ..Default::default()
        };
        recovery.absorber.contactor = tower();
        settings.ammonia_recovery_conditions = Some(recovery);
        if route == SodaRoute::Solvay {
            let form = PurificationSettings {
                lime_stoichiometric_ratio: 1.05,
                soda_stoichiometric_ratio: 1.05,
                settling_time_s: 21600.0,
                ..PurificationSettings::bundled().unwrap()
            };
            s.industry
                .apply_purification(&s.region, route, &mut settings, Some(form))
                .unwrap();
            if dissolved {
                // PH3g: the form's other raw salt, the merchant's salt
                // dissolved in the works' own water.
                settings.brine_purification = Some(
                    s.industry
                        .merchant_dissolved_salt_design(
                            &s.region,
                            form,
                            Some(MerchantPrices::with_import_freight(10.026).unwrap()),
                        )
                        .unwrap(),
                );
            }
        }
        s.industry
            .site_candidates(&s.region)
            .unwrap()
            .into_iter()
            .find_map(|(candidate, _)| {
                s.industry
                    .quote_build_design(
                        &s.region,
                        candidate,
                        FactoryDesign::Soda {
                            route,
                            settings: Box::new(settings.clone()),
                        },
                        FactorySize::Pilot,
                        1.0,
                        None,
                        Some(MerchantPrices::with_import_freight(10.026).unwrap()),
                    )
                    .ok()
            })
            .expect("a site for the soda works")
    };
    let feed = |q: &FactoryQuote, ports: &[&str]| {
        ports
            .iter()
            .map(|port| {
                let found: Vec<_> = q.feeds.iter().filter(|f| f.port == *port).collect();
                assert!(!found.is_empty(), "no feed {port}");
                found
                    .iter()
                    .map(|f| f.daily_stock.total().unwrap().0 as f64 / 1e9)
                    .sum::<f64>()
            })
            .sum::<f64>()
    };
    let product = |q: &FactoryQuote| q.outputs["product"].total().unwrap().0 as f64 / 1e9;
    let q = quote(SodaRoute::Leblanc, false);
    // The captured acid is 0 by default: the chloride goes up the chimney.
    check(
        &["hcl_saltcake", "black_ash"],
        None,
        &[
            ("salt", feed(&q, &["salt-intake:feed"])),
            ("sulfuric_acid", feed(&q, &["sulfuric-acid-intake:feed"])),
            ("limestone", feed(&q, &["limestone-intake:feed"])),
            ("coal", feed(&q, &["reducing-carbon-intake:feed"])),
        ],
        &[(
            "coal",
            feed(
                &q,
                &[
                    "salt-cake-furnace:fuel",
                    "black-ash-furnace:fuel",
                    "evaporator:fuel",
                ],
            ),
        )],
        &[("soda_ash", product(&q))],
    );
    let q = quote(SodaRoute::Solvay, false);
    check(
        &["ammonia_soda", "ammonia_recover"],
        None,
        &[
            (
                "brine",
                feed(&q, &["raw-brine-intake:feed", "brine-water-intake:feed"]),
            ),
            ("ammonia_gas", feed(&q, &["ammonia-makeup:feed"])),
            ("limestone", feed(&q, &["limestone-intake:feed"])),
        ],
        &[(
            "coal",
            feed(
                &q,
                &[
                    "bicarbonate-kiln:fuel",
                    "lime-kiln:fuel",
                    "ammonia-stripper:fuel",
                ],
            ),
        )],
        &[("soda_ash", product(&q))],
    );
    // PH3g: the form's other raw salt, the merchant's dissolved in the
    // works' own water.
    let q = quote(SodaRoute::Solvay, true);
    check_variant(
        &["ammonia_soda", "ammonia_recover"],
        None,
        Some("dissolved_salt"),
        &[
            ("salt", feed(&q, &["salt-dissolver:feed"])),
            ("water", feed(&q, &["dissolving-water-intake:feed"])),
            ("ammonia_gas", feed(&q, &["ammonia-makeup:feed"])),
            ("limestone", feed(&q, &["limestone-intake:feed"])),
        ],
        &[(
            "coal",
            feed(
                &q,
                &[
                    "bicarbonate-kiln:fuel",
                    "lime-kiln:fuel",
                    "ammonia-stripper:fuel",
                ],
            ),
        )],
        &[("soda_ash", product(&q))],
    );
}

/// Kilograms of a cargo in the depot.
fn depot_kg(s: &Site, cargo: &str) -> f64 {
    s.industry
        .depot()
        .get(cargo)
        .map_or(0.0, |x| x.total().unwrap().0 as f64 / 1e9)
}

#[test]
fn measured_soap() {
    // Fat, lime, soda ash and salt sent in; wood cut nearby (the form's fuel).
    // PH3g: the form's mix at 60 % tallow, and the two fats alone.
    for (percent, variant) in [
        (60, None),
        (100, Some("tallow_only")),
        (0, Some("coconut_only")),
    ] {
        soap_batch(percent, variant);
    }
}

fn soap_batch(percent: u32, variant: Option<&str>) {
    use chemifacta_economy::Feedstock;
    use works::{KilnFuel, SoapInput};
    let mut s = Site::in_region(3);
    let forest = s.forest();
    s.works(WorksKind::LoggingCamp, 20_000_000, None, None, None, forest);
    s.days(5);
    let day = s.industry.day();
    for fat in [Feedstock::Tallow, Feedstock::CoconutOil] {
        s.industry
            .receive_feedstock(fat, ug(3_000.0).0, day)
            .unwrap();
    }
    let lime = Lot::new(
        "material.quicklime",
        "ph3e-lime",
        vec![Component::Chemical {
            record: "species.legacy_024".into(),
            formula: "CaO".into(),
            phase: "s".into(),
            mol: 100_000.0,
        }],
    );
    s.item(works::QUICKLIME, &lime);
    s.soda_ash(5_000.0);
    let salt = Stock::new([(Chemical::new("NaCl", Phase::Solid).unwrap(), ug(5_000.0))]).unwrap();
    s.industry.receive_interregion("salt", &salt).unwrap();
    let held = |s: &Site| {
        [
            s.industry.works_item_kg(works::TALLOW).unwrap(),
            s.industry.works_item_kg(works::COCONUT_OIL).unwrap(),
            depot_kg(s, "soda_ash"),
            s.industry.works_item_kg(works::QUICKLIME).unwrap(),
            depot_kg(s, "salt"),
        ]
    };
    let before = held(&s);
    let soap = s
        .industry
        .build_soap_works_in(
            &s.region,
            s.pos,
            SoapInput {
                batch_fat_grams: 1_360_000,
                tallow_percent: percent,
                fuel: KilnFuel::Wood,
            },
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    // One batch of 4 days; a day is a quarter of it.
    let (mut days, mut wood_kg, mut made) = (0.0, 0.0, None);
    for _ in 0..4 {
        s.days(1);
        let r = s.record(soap);
        let x = r.soap.clone().unwrap();
        days += 1.0;
        wood_kg += x.fuel_kg;
        if x.batch_complete {
            made = Some((days, x, r.outputs_kg.clone()));
        }
    }
    let (days, x, outputs) = made.expect("a finished batch");
    assert_eq!(days, 4.0);
    let after = held(&s);
    let used = |i: usize| (before[i] - after[i]) / days;
    let inputs: Vec<(&str, f64)> = [
        ("tallow", used(0)),
        ("coconut_oil", used(1)),
        ("soda_ash", used(2)),
        ("quicklime", used(3)),
        ("salt", used(4)),
    ]
    .into_iter()
    .filter(|(_, kg)| *kg > 1e-9)
    .collect();
    check_variant(
        &["causticize", "saponify"],
        None,
        variant,
        &inputs,
        &[("wood", wood_kg / days)],
        &[
            ("soap", x.soap_kg / days),
            ("mud_scum", kg(&outputs, "mud_scum") / days),
        ],
    );
}

#[test]
fn measured_chlor_alkali_and_ammonia() {
    use chemifacta_core::electro::FARADAY_C_PER_MOL;
    use chemifacta_core::electro::chlor_alkali::{AnodeMaterial, works::cell_current_a};
    use chemifacta_economy::regional::works::{
        AmmoniaWorksInput, CausticFinish, ChlorAlkaliInput, ChlorAlkaliSettings, CompressorDrive,
        HydrogenSource, cell_house_plan,
    };
    // The form's cell house: 27 magnetite cells drawn at 1.5 mol/L, the liquor
    // not boiled down, the bleaching chamber that takes a day's powder.
    let input = ChlorAlkaliInput {
        cells: 27,
        anode: AnodeMaterial::Magnetite,
        draw_centimol_per_l: 150,
        finish: CausticFinish::Liquor,
    };
    let plan = cell_house_plan(input.anode, input.draw_mol_per_l(), input.finish).unwrap();
    let faradays = |hours: f64| {
        f64::from(input.cells) * cell_current_a().unwrap() * hours * 3600.0 / FARADAY_C_PER_MOL
    };
    let floor = (plan.bleach_kg * faradays(24.0) / 1000.0
        * ChlorAlkaliSettings::bundled()
            .unwrap()
            .chamber
            .floor_m2_per_t_bleach_per_day)
        .ceil() as u32;
    let mut s = site_with_power();
    let salt = Stock::new([(Chemical::new("NaCl", Phase::Solid).unwrap(), ug(100_000.0))]).unwrap();
    s.industry.receive_interregion("salt", &salt).unwrap();
    let lime = Lot::new(
        "material.quicklime",
        "ph3e-lime",
        vec![Component::Chemical {
            record: "species.legacy_024".into(),
            formula: "CaO".into(),
            phase: "s".into(),
            mol: 100_000.0,
        }],
    );
    s.item(works::QUICKLIME, &lime);
    let at = s.pos;
    let cells = s
        .industry
        .build_chlor_alkali_works_in(&s.region, at, input, &mut s.economy, LedgerRegion::HOME)
        .unwrap();
    s.industry
        .add_bleach_chamber(cells, floor, &mut s.economy, LedgerRegion::HOME)
        .unwrap();
    s.days(3);
    let r = s.record(cells);
    let c = r.chlor_alkali.clone().unwrap();
    assert!(c.limit.is_none(), "{c:?}");
    let salt_in = &[
        ("salt", c.salt_kg),
        ("water", c.water_t * 1000.0),
        ("quicklime", c.quicklime_kg),
    ];
    let made = &[
        ("caustic_liquor", kg(&r.outputs_kg, "caustic_liquor")),
        ("bleaching_powder", c.bleach_kg),
    ];
    check(&["salt_electrolysis", "bleach"], None, salt_in, &[], made);
    // With an ammonia works next to them the hydrogen (half a mole a faraday)
    // is kept, not sent up the pipe.
    let hydrogen = faradays(c.hours) * 0.5 * 0.002_016;
    check(
        &["salt_electrolysis", "hydrogen_electro"],
        None,
        salt_in,
        &[],
        &[("hydrogen", hydrogen), made[0], made[1]],
    );

    // The ammonia works at its form's defaults (20 kg a day, 200 atm, 500 C,
    // a steam drive) beside cells enough to feed it.
    let mut s = site_with_power();
    s.industry.receive_interregion("salt", &salt).unwrap();
    s.item(works::QUICKLIME, &lime);
    s.soda_ash(1_000.0);
    let at = s.pos;
    let cells = s
        .industry
        .build_chlor_alkali_works_in(
            &s.region,
            at,
            ChlorAlkaliInput {
                cells: 150,
                ..input
            },
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    s.industry
        .add_bleach_chamber(cells, 6 * floor, &mut s.economy, LedgerRegion::HOME)
        .unwrap();
    let nh3 = |source| AmmoniaWorksInput {
        pressure_atm: 200,
        bed_c: 500,
        drive: CompressorDrive::Steam,
        source,
        nitrogen_source: Default::default(),
    };
    let plant = s
        .industry
        .build_ammonia_works_in(
            &s.region,
            at,
            20_000,
            nh3(HydrogenSource::Electrolysis),
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    s.days(3);
    let r = s.record(plant);
    let x = r.ammonia.clone().unwrap();
    assert!(x.limit.is_none(), "{x:?}");
    for steps in [&["ammonia_synth"], &["ammonia_synth_electrolysis"]] {
        check(
            steps,
            None,
            &[("hydrogen", x.hydrogen_kg)],
            &[("coal", x.coal_kg)],
            &[
                ("liquid_ammonia", x.ammonia_kg),
                ("ammonia_liquor", x.ammonia_water_kg),
            ],
        );
    }

    // On coal: coke from its ovens, its soda ash and quicklime.
    let mut s = Site::in_region(3);
    s.mine(Mineral::Coal, 30_000_000);
    s.days(5);
    coal_lot(&mut s, 200_000.0);
    s.soda_ash(2_000.0);
    s.item(works::QUICKLIME, &lime);
    let at = s.pos;
    s.works(WorksKind::CokeOvens, 2_000_000, None, None, None, at);
    s.days(10);
    let plant = s
        .industry
        .build_ammonia_works_in(
            &s.region,
            at,
            20_000,
            nh3(HydrogenSource::Coal),
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    let mut x = None;
    for _ in 0..12 {
        s.days(1);
        let w = &s.industry.works()[&plant];
        if w.reason.is_none()
            && let Some(a) = w.last.as_ref().and_then(|r| r.ammonia.clone())
            && a.limit.is_none()
        {
            x = Some(a);
            break;
        }
    }
    let x = x.expect("a full day of the coal works");
    let gas = x.coal_gas.clone().unwrap();
    check(
        &["syngas_coal", "ammonia_synth_coal"],
        None,
        &[
            ("coke", gas.coke_kg),
            ("water", x.water_t * 1000.0),
            ("soda_ash", gas.soda_ash_kg),
            ("quicklime", gas.quicklime_kg),
        ],
        &[("coal", x.coal_kg)],
        &[("liquid_ammonia", x.ammonia_kg)],
    );
}

/// PH3g: the retort on cannel coal, the form's other rock (region 3 of the
/// default planet has the bed).
#[test]
fn measured_cannel_retort() {
    use works::ShaleRetortInput;
    let mut s = Site::in_region(3);
    s.mine(Mineral::Coal, 30_000_000);
    s.days(5);
    let config = chemifacta_planet::PlanetConfig::bundled().unwrap();
    let slots: Vec<_> = config.slots.iter().map(|x| (x.number, x.kind)).collect();
    let plan = chemifacta_world::petroleum_plan(8141, &slots)
        .unwrap()
        .remove(&3)
        .unwrap();
    let system = s.region.petroleum_system(8141, 3, &plan).unwrap();
    let bed = system
        .beds
        .iter()
        .find(|b| b.kind == BedKind::CannelCoal)
        .cloned()
        .expect("a cannel coal bed");
    s.region
        .observe_petroleum(&system, bed.position, 2)
        .unwrap();
    s.days(3);
    s.industry
        .build_pit_in(
            &s.region,
            bed.id,
            80_000_000,
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    s.days(3);
    let retort = s
        .industry
        .build_shale_retort_in(
            &s.region,
            s.pos,
            50_000_000,
            ShaleRetortInput {
                rock: BedKind::CannelCoal,
            },
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    s.days(5);
    let r = s.record(retort).shale_retort.unwrap();
    check_variant(
        &["shale_retort"],
        None,
        Some("cannel_coal"),
        &[("cannel_coal", r.rock_kg)],
        // The cannel's own gas heats the retort: no coal.
        &[],
        &[
            ("shale_crude_oil", r.oil_kg),
            ("ammonia_liquor", r.liquor_kg),
        ],
    );
}

/// PH3g: the stoved blast furnace on charcoal, the form's other fuel (its own
/// site: the charcoal is the kiln's, enough for a day's smelt).
#[test]
fn measured_hot_blast_on_charcoal() {
    use works::{FurnaceFuel, FurnaceInput};
    let mut s = Site::in_region(3);
    s.mine(Mineral::Limestone, 20_000_000);
    s.mine(Mineral::Hematite, 20_000_000);
    s.days(5);
    let at = s.pos;
    let forest = s.forest();
    s.works(WorksKind::LoggingCamp, 20_000_000, None, None, None, forest);
    s.days(3);
    s.works(
        WorksKind::CharcoalKiln,
        8_000_000,
        Some(400),
        None,
        None,
        at,
    );
    s.days(15);
    let furnace = s.works(
        WorksKind::BlastFurnace,
        1_000_000,
        None,
        Some(FurnaceInput {
            fuel: FurnaceFuel::Charcoal,
            limestone_kg_per_t: 1000,
            stove: true,
            blast_c: None,
        }),
        None,
        at,
    );
    s.days(3);
    let r = s.record(furnace);
    let f = r.furnace.as_ref().unwrap();
    check_variant(
        &["iron_smelt_hot"],
        None,
        Some("charcoal"),
        &[("hematite", r.input_kg), ("limestone", f.limestone_kg)],
        &[("charcoal", f.fuel_kg)],
        &[("pig_iron", f.pig_iron_kg), ("slag", f.slag_made_kg)],
    );
}
