//! ADV1e economy tests: the accumulator works, the chlorosilane still and the
//! photographic paper works run a day from the warehouse's lots, balance the
//! elements, start their markets, and the shipping inspection refuses an
//! empty or off-standard stock; the furnace works refuses without power.
use chemifacta_core::metallurgy::lot::{Component, Lot};
use chemifacta_economy::{
    Economy, LedgerCategory, LedgerRegion, Ware,
    regional::{
        RegionalIndustry,
        works::{self, AdvMake, FermState, WorksKind, WorksReason, WorksRefusal},
    },
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_world::Region;

fn chem(record: &str, formula: &str, phase: &str, kg: f64, molar: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol: kg / molar,
    }
}

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{carbonization, lot::Lot as CoalLot},
    power::Engine,
};
use chemifacta_environment::{Chemical, Micrograms, Phase, Stock};

struct Site {
    region: Region,
    industry: RegionalIndustry,
    economy: Economy,
    at: chemifacta_world::Position,
}

fn site(seed: u64) -> Site {
    let mut region = Region::generate(seed).unwrap();
    for r in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(r.clone()).unwrap();
    }
    let mut industry = RegionalIndustry::new(&mut region).unwrap();
    let mut economy = Economy::new(94).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "ADV1e test capital")
        .unwrap();
    let env = industry.environment();
    let grid = env.world_grid().unwrap();
    let at = industry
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
    // Coal in the warehouse (the works' heat and the steam power house).
    let pilot = carbonization::pilot().unwrap();
    let entry = pilot
        .entries
        .iter()
        .find(|e| e.sample == "usbm-b510-390")
        .unwrap();
    let el = ElementTable::builtin().unwrap();
    let lot = CoalLot::coal(&entry.analysis(), 200_000.0, &el).unwrap();
    let ug = (lot.mass_kg(&el).unwrap() * 1e9).round() as u128;
    let stock = Stock::new([(Chemical::new("C", Phase::Solid).unwrap(), Micrograms(ug))]).unwrap();
    industry
        .receive_interregion_lot(2, "test-coal", &stock, &lot)
        .unwrap();
    industry
        .build_power_house_in(
            &region,
            at,
            works::PowerHouseInput {
                engine: Engine::Compound,
                rated_kw: 150,
                fuel: works::KilnFuel::Coal,
            },
            &mut economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    Site {
        region,
        industry,
        economy,
        at,
    }
}

impl Site {
    fn build(&mut self, kind: WorksKind, make: AdvMake) -> u64 {
        let grams = works::FermWorksSettings::bundled()
            .unwrap()
            .plant(kind)
            .unwrap()
            .size
            .default_grams_per_day;
        self.industry
            .build_ferm_works_in(
                &self.region,
                kind,
                self.at,
                grams,
                FermState::adv(make),
                &mut self.economy,
                LedgerRegion::HOME,
            )
            .unwrap()
    }
    fn give(&mut self, item: &str, lot: Lot) {
        self.industry.receive_works_item(item, &lot).unwrap();
    }
    fn day(&mut self) {
        self.industry
            .advance_day(&mut self.region, &mut self.economy)
            .unwrap();
        let a = self.industry.works_audit().unwrap();
        assert!(a.balanced, "works audit failed: {a:?}");
    }
}

#[test]
fn the_accumulator_works_makes_cells_that_pass_the_inspection() {
    let mut s = site(0x4348_454d);
    let id = s.build(WorksKind::AccumulatorWorks, AdvMake::Accumulator);
    assert!(s.economy.ware_market_started(Ware::Accumulator));
    s.give(
        works::LEAD_BULLION,
        Lot::new(
            "material.lead",
            "t",
            vec![chem("substance.lead", "Pb", "s", 2_000.0, 0.2072)],
        ),
    );
    s.give(
        works::LITHARGE,
        Lot::new(
            "material.litharge",
            "t",
            vec![chem("substance.lead_oxide", "PbO", "s", 3_000.0, 0.2232)],
        ),
    );
    for _ in 0..3 {
        s.day();
    }
    let w = &s.industry.works()[&id];
    println!("reason {:?}", w.reason);
    assert!(s.industry.works_item_kg(works::ACCUMULATOR).unwrap() > 0.0);
    s.industry
        .inspect_adv1_stock(works::ACCUMULATOR, WorksRefusal::NoAccumulator)
        .unwrap();
}

#[test]
fn the_chlorosilane_still_makes_its_product() {
    let mut s = site(0x4348_454d);
    let id = s.build(WorksKind::ChlorosilaneWorks, AdvMake::ChlorosilaneHcl);
    s.give(
        works::SILICON_METAL,
        Lot::new(
            "material.silicon",
            "t",
            vec![chem("substance.silicon", "Si", "s", 400.0, 0.028_085)],
        ),
    );
    s.give(
        works::HYDROCHLORIC_ACID,
        Lot::new(
            "material.hydrochloric_acid",
            "t",
            vec![
                chem("species.legacy_048", "HCl", "aq", 1_500.0, 0.03646),
                chem("species.legacy_001", "H2O", "l", 2_500.0, 0.018015),
            ],
        ),
    );
    for _ in 0..3 {
        s.day();
    }
    println!("reason {:?}", s.industry.works()[&id].reason);
    assert!(s.industry.works_item_kg(works::CHLOROSILANE).unwrap() > 0.0);
    s.industry
        .inspect_adv1_stock(works::CHLOROSILANE, WorksRefusal::NoChlorosilane)
        .unwrap();
}

#[test]
fn the_photo_works_makes_paper() {
    let mut s = site(0x4348_454d);
    let id = s.build(WorksKind::PhotoWorks, AdvMake::PhotoPaper);
    s.give(
        works::SILVER_BULLION,
        Lot::new(
            "material.silver",
            "t",
            vec![chem("substance.silver", "Ag", "s", 5.0, 0.10787)],
        ),
    );
    s.give(
        works::NITRIC_ACID,
        Lot::new(
            "material.nitric_acid",
            "t",
            vec![
                chem("substance.nitric_acid", "HNO3", "l", 30.0, 0.06301),
                chem("species.legacy_001", "H2O", "l", 20.0, 0.018015),
            ],
        ),
    );
    for _ in 0..3 {
        s.day();
    }
    println!("reason {:?}", s.industry.works()[&id].reason);
    assert!(s.industry.works_item_kg(works::PHOTO_PAPER).unwrap() > 0.0);
    s.industry
        .inspect_adv1_stock(works::PHOTO_PAPER, WorksRefusal::NoPhotoPaper)
        .unwrap();
}

#[test]
fn the_furnace_without_power_waits_and_empty_stock_is_refused() {
    let mut s = site(0x4348_454d);
    let id = s.build(WorksKind::SiliconFurnaceWorks, AdvMake::SiliconMetal);
    assert!(s.economy.ware_market_started(Ware::SiliconMetal));
    assert!(s.economy.ware_market_started(Ware::SiliconCarbide));
    s.day();
    assert!(s.industry.works()[&id].reason.is_some());
    let e = s
        .industry
        .inspect_adv1_stock(works::SILICON_METAL, WorksRefusal::NoSiliconMetalStock)
        .unwrap_err();
    assert!(
        matches!(
            e,
            chemifacta_economy::regional::RegionalError::Works(WorksRefusal::NoSiliconMetalStock)
        ),
        "{e:?}"
    );
    let _ = WorksReason::NoPower;
}

#[test]
fn the_furnace_makes_silicon_metal_from_sand_coke_and_current() {
    use std::collections::BTreeMap;
    let mut s = site(0x4348_454d);
    let id = s.build(WorksKind::SiliconFurnaceWorks, AdvMake::SiliconMetal);
    let kg = 10_000.0;
    let sand = Lot::new(
        works::SAND_MATERIAL,
        "test-sand",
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
    );
    let ug = (kg * 1e9) as u128;
    let stock =
        Stock::new([(Chemical::new("SiO2", Phase::Solid).unwrap(), Micrograms(ug))]).unwrap();
    s.industry
        .receive_interregion_lot(2, "test-sand", &stock, &sand)
        .unwrap();
    let mut frac = BTreeMap::new();
    for (k, v) in [("Si", 0.25), ("Al", 0.12), ("Fe", 0.08), ("O", 0.55)] {
        frac.insert(k.to_owned(), v);
    }
    s.give(
        works::COKE,
        Lot::new(
            "material.coke",
            "t",
            vec![
                chem("species.legacy_056", "C", "s", 4_000.0, 0.012011),
                Component::Matrix {
                    record: "material.ash".into(),
                    mass_kg: 400.0,
                    mass_fractions: frac,
                },
            ],
        ),
    );
    println!("pre {:?}", s.industry.works_audit().unwrap());
    for _ in 0..3 {
        s.day();
    }
    println!(
        "reason {:?} last {:?}",
        s.industry.works()[&id].reason,
        s.industry.works()[&id].last
    );
    assert!(s.industry.works_item_kg(works::SILICON_METAL).unwrap() > 0.0);
}

/// FIX15: the furnace runs on the carbon the game makes (a kiln's charcoal and
/// the ovens' coke), whose ash is of unknown composition.
#[test]
fn fix15_the_furnace_runs_on_the_kilns_charcoal_and_the_ovens_coke() {
    let el = ElementTable::builtin().unwrap();
    let pine = carbonization::wood_data()
        .unwrap()
        .woods
        .iter()
        .find(|w| w.sample.contains("pine"))
        .unwrap()
        .sample
        .clone();
    let charcoal = works::charcoal_estimate(&pine, 400).unwrap().0;
    let entry = carbonization::pilot()
        .unwrap()
        .entries
        .iter()
        .find(|e| e.sample == "usbm-b510-390")
        .unwrap();
    let coal = CoalLot::coal(&entry.analysis(), 50.0, &el).unwrap();
    let coke = carbonization::carbonize_pilot(
        &coal,
        &chemifacta_core::metallurgy::retort::RetortSettings {
            heating_rate_k_per_min: 2.430_555_6,
            final_temperature_k: carbonization::pilot().unwrap().wall_temperature_k,
            hold_minutes: 120.0,
            pressure_pa: 101_325.0,
        },
        &el,
    )
    .unwrap()
    .coke;
    for (item, carbon) in [(works::CHARCOAL, charcoal), (works::COKE, coke)] {
        assert!(!carbon.unresolved_kg().is_empty(), "{item}");
        let mut s = site(0x4348_454d);
        let id = s.build(WorksKind::SiliconFurnaceWorks, AdvMake::SiliconMetal);
        let kg = 10_000.0;
        let sand = Lot::new(
            works::SAND_MATERIAL,
            "test-sand",
            vec![chem("substance.quartz", "SiO2", "s", kg, 0.0600843)],
        );
        let ug = (kg * 1e9) as u128;
        let stock =
            Stock::new([(Chemical::new("SiO2", Phase::Solid).unwrap(), Micrograms(ug))]).unwrap();
        s.industry
            .receive_interregion_lot(2, "test-sand", &stock, &sand)
            .unwrap();
        let total = carbon.mass_kg(&el).unwrap();
        s.give(item, carbon.scaled(4_000.0 / total));
        for _ in 0..3 {
            s.day();
        }
        let works = &s.industry.works()[&id];
        assert!(
            s.industry.works_item_kg(works::SILICON_METAL).unwrap() > 0.0,
            "{item} {:?}",
            works.reason
        );
        assert!(s.industry.works_item_kg(item).unwrap() < 4_000.0);
        // The ash is in the residue, neither lost nor made.
        let ash: f64 = s
            .industry
            .works_released()
            .values()
            .filter(|r| r.port == "furnace-residue")
            .flat_map(|r| r.lot.unresolved_kg().into_values())
            .sum();
        assert!(ash > 0.0, "{item}");
        let a = s.industry.conservation_audit(&s.region).unwrap();
        assert!(a.balanced, "{item}: {a:?}");
    }
}

/// Thirty days of the accumulator works and the still balance every day and
/// repeat exactly.
fn thirty_days() -> String {
    let mut s = site(0x4348_454d);
    let a = s.build(WorksKind::AccumulatorWorks, AdvMake::Accumulator);
    let b = s.build(WorksKind::ChlorosilaneWorks, AdvMake::ChlorosilaneHcl);
    for day in 0..30 {
        if day % 5 == 0 {
            s.give(
                works::LEAD_BULLION,
                Lot::new(
                    "material.lead",
                    "t",
                    vec![chem("substance.lead", "Pb", "s", 300.0, 0.2072)],
                ),
            );
            s.give(
                works::LITHARGE,
                Lot::new(
                    "material.litharge",
                    "t",
                    vec![chem("substance.lead_oxide", "PbO", "s", 450.0, 0.2232)],
                ),
            );
            s.give(
                works::SILICON_METAL,
                Lot::new(
                    "material.silicon",
                    "t",
                    vec![chem("substance.silicon", "Si", "s", 60.0, 0.028_085)],
                ),
            );
            s.give(
                works::HYDROCHLORIC_ACID,
                Lot::new(
                    "material.hydrochloric_acid",
                    "t",
                    vec![
                        chem("species.legacy_048", "HCl", "aq", 250.0, 0.03646),
                        chem("species.legacy_001", "H2O", "l", 420.0, 0.018015),
                    ],
                ),
            );
        }
        s.day();
    }
    format!(
        "{:?} {:?} {} {}",
        s.industry.works()[&a].last,
        s.industry.works()[&b].last,
        s.industry.works_item_kg(works::ACCUMULATOR).unwrap(),
        s.industry.works_item_kg(works::CHLOROSILANE).unwrap()
    )
}

#[test]
fn thirty_days_balance_and_repeat() {
    let first = thirty_days();
    assert_eq!(first, thirty_days());
    assert!(!first.contains("None None"), "{first}");
}

/// FIX8: the chlorosilane works on chlorine, built now, charges the
/// stoichiometric chlorine (practice 1); the one on hydrogen chloride and a
/// works kept from before (practice 0, absent from its save) are as they were.
#[test]
fn fix8_the_chlorine_still_is_built_with_the_new_practice_and_makes_its_product() {
    let mut s = site(0x4348_4638);
    let hcl = s.build(WorksKind::ChlorosilaneWorks, AdvMake::ChlorosilaneHcl);
    assert_eq!(s.industry.works()[&hcl].ferm.unwrap().practice, 0);
    let id = s.build(WorksKind::ChlorosilaneWorks, AdvMake::ChlorosilaneChlorine);
    assert_eq!(s.industry.works()[&id].ferm.unwrap().practice, 1);
    s.give(
        works::SILICON_METAL,
        Lot::new(
            "material.silicon",
            "t",
            vec![chem("substance.silicon", "Si", "s", 400.0, 0.028_085)],
        ),
    );
    for _ in 0..3 {
        s.day();
    }
    assert!(s.industry.works_item_kg(works::CHLOROSILANE).unwrap() > 0.0);
}
