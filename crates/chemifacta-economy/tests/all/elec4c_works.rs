//! ELEC4-3 economy tests: the aluminium works runs a day on the direct current of a power
//! house of its cell and the merchants' alumina, cryolite, aluminium fluoride and carbon
//! anodes, balances the elements and the energy, records the fume's fluorine, starts its
//! market, and the shipping inspection refuses an empty stock.
use chemifacta_core::metallurgy::lot::Lot;
use chemifacta_economy::{
    Economy, LedgerCategory, LedgerRegion, Ware,
    regional::{
        RegionalIndustry,
        works::{self, AdvMake, FermState, WorksKind, WorksRefusal},
    },
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_world::Region;

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{carbonization, lot::Lot as CoalLot},
    power::Engine,
};
use chemifacta_environment::{Chemical, Micrograms, Phase, Stock};

pub(crate) struct Site {
    pub(crate) region: Region,
    pub(crate) industry: RegionalIndustry,
    pub(crate) economy: Economy,
    at: chemifacta_world::Position,
}

pub(crate) fn site(seed: u64) -> Site {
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
    pub(crate) fn build(&mut self, kind: WorksKind, make: AdvMake) -> u64 {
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
    #[allow(dead_code)]
    pub(crate) fn give(&mut self, item: &str, lot: Lot) {
        self.industry.receive_works_item(item, &lot).unwrap();
    }
    pub(crate) fn day(&mut self) {
        self.industry
            .advance_day(&mut self.region, &mut self.economy)
            .unwrap();
        let a = self.industry.works_audit().unwrap();
        assert!(a.balanced, "works audit failed: {a:?}");
    }
}

#[test]
fn the_aluminium_works_runs_on_current_and_merchants_and_balances() {
    let mut s = site(0x4348_454d);
    let id = s.build(WorksKind::AluminiumWorks, AdvMake::Aluminium);
    assert!(s.economy.ware_market_started(Ware::Aluminium));
    for _ in 0..3 {
        s.day();
    }
    let last = s.industry.works()[&id].last.clone();
    println!("reason {:?} last {last:?}", s.industry.works()[&id].reason);
    let kg = s.industry.works_item_kg(works::ALUMINIUM).unwrap();
    assert!(kg > 0.0, "no metal was made");
    // The ingot meets the buyers' standard.
    s.industry
        .inspect_adv1_stock(works::ALUMINIUM, WorksRefusal::NoAluminium)
        .unwrap();
}

#[test]
fn an_empty_stock_is_refused_at_the_shipping_inspection() {
    let s = site(0x4348_454d);
    let e = s
        .industry
        .inspect_adv1_stock(works::ALUMINIUM, WorksRefusal::NoAluminium)
        .unwrap_err();
    assert!(
        matches!(
            e,
            chemifacta_economy::regional::RegionalError::Works(WorksRefusal::NoAluminium)
        ),
        "{e:?}"
    );
}

/// Thirty days balance every day (the works' audit) and repeat exactly.
fn thirty_days() -> String {
    let mut s = site(0x4348_454d);
    let a = s.build(WorksKind::AluminiumWorks, AdvMake::Aluminium);
    for _ in 0..30 {
        s.day();
    }
    format!(
        "{:?} {}",
        s.industry.works()[&a].last,
        s.industry.works_item_kg(works::ALUMINIUM).unwrap()
    )
}

#[test]
fn thirty_days_balance_and_repeat() {
    let first = thirty_days();
    assert_eq!(first, thirty_days());
    assert!(!first.starts_with("None"), "{first}");
}
