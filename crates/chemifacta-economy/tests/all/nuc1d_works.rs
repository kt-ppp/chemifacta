//! NUC1d-2 economy tests: the uranium works, the monazite works and the radium
//! room run days from the warehouse's lots, keep the works' element account
//! (decay included) balanced, store the products and the radioactive residue,
//! record the doses and the radon, and are deterministic.
use chemifacta_core::element::ElementTable;
use chemifacta_core::metallurgy::lot::{Component, Lot, species_molar_mass_formula};
use chemifacta_core::nuclear::{NuclideTable, ore::OreSeries};
use chemifacta_economy::{
    Economy, LedgerCategory, LedgerRegion,
    regional::{
        RegionalIndustry,
        works::{
            ORE_MONAZITE, ORE_URANINITE, RADIOACTIVE_LIQUOR, RADIOACTIVE_RESIDUE, RADIUM_CHLORIDE,
            RARE_EARTH_OXALATE, THORIUM_NITRATE, URANIUM_YELLOW, WorksKind, WorksReason,
        },
    },
};
use chemifacta_environment::{Chemical, Micrograms, Phase, Stock};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_world::Region;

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
    let industry = RegionalIndustry::new(&mut region).unwrap();
    let mut economy = Economy::new(94).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "NUC1d test capital")
        .unwrap();
    let at = industry
        .site_candidates(&region)
        .unwrap()
        .into_iter()
        .map(|(id, p)| (id.0, p))
        .min_by_key(|x| x.0)
        .unwrap()
        .1;
    Site {
        region,
        industry,
        economy,
        at,
    }
}

fn chemical(formula: &str, kg: f64, el: &ElementTable) -> Component {
    Component::Chemical {
        record: format!("test.{formula}"),
        formula: formula.into(),
        phase: "s".into(),
        mol: kg / species_molar_mass_formula(formula, el).unwrap(),
    }
}

fn stock(parts: &[(&str, f64)]) -> Stock {
    Stock::new(parts.iter().map(|(f, kg)| {
        (
            Chemical::new(f, Phase::Solid).unwrap(),
            Micrograms((kg * 1e9).round() as u128),
        )
    }))
    .unwrap()
}

/// Uraninite ore as a mine lot keeps it: 1 % uraninite, a trace of anglesite, quartz.
fn uraninite_ore(kg: f64) -> (Stock, Lot) {
    let el = ElementTable::builtin().unwrap();
    let t = NuclideTable::builtin().unwrap();
    let parts = [
        ("UO2", 0.01 * kg),
        ("PbSO4", 0.002 * kg),
        ("SiO2", 0.988 * kg),
    ];
    let lot = Lot::new(
        ORE_URANINITE,
        "test-uraninite",
        parts.iter().map(|(f, k)| chemical(f, *k, &el)).collect(),
    )
    .with_series_nuclides(&t, OreSeries::Uranium, &el)
    .unwrap();
    (stock(&parts), lot)
}

/// Monazite sand: 3 % monazite (the parts of the deposit rule), quartz.
fn monazite_sand(kg: f64) -> (Stock, Lot) {
    let el = ElementTable::builtin().unwrap();
    let t = NuclideTable::builtin().unwrap();
    let m = 0.03 * kg;
    let parts = [
        ("CePO4", m * 0.478),
        ("LaPO4", m * 0.255),
        ("NdPO4", m * 0.181),
        ("ThSiO4", m * 0.086),
        ("SiO2", kg - m),
    ];
    let lot = Lot::new(
        ORE_MONAZITE,
        "test-monazite",
        parts.iter().map(|(f, k)| chemical(f, *k, &el)).collect(),
    )
    .with_series_nuclides(&t, OreSeries::Thorium, &el)
    .unwrap();
    (stock(&parts), lot)
}

impl Site {
    fn build(&mut self, kind: WorksKind, grams: u64) -> u64 {
        self.industry
            .build_works_in(
                &self.region,
                kind,
                self.at,
                grams,
                None,
                None,
                None,
                &mut self.economy,
                LedgerRegion::HOME,
            )
            .unwrap()
    }
    fn give(&mut self, key: &str, (stock, lot): (Stock, Lot)) {
        self.industry
            .receive_interregion_lot(2, key, &stock, &lot)
            .unwrap();
    }
    fn day(&mut self) {
        self.industry
            .advance_day(&mut self.region, &mut self.economy)
            .unwrap();
        let a = self.industry.works_audit().unwrap();
        assert!(a.balanced, "works audit failed: {a:?}");
    }
    fn kg(&self, item: &str) -> f64 {
        self.industry.works_item_kg(item).unwrap()
    }
}

#[test]
fn the_uranium_works_makes_yellow_and_the_radium_room_works_the_residue() {
    let mut s = site(0x4348_454d);
    let u = s.build(WorksKind::UraniumWorks, 200_000);
    let r = s.build(WorksKind::RadiumRoom, 50_000);
    s.give("ore-1", uraninite_ore(4_000.0));
    for _ in 0..3 {
        s.day();
    }
    let works = &s.industry.works()[&u];
    let record = works.last.as_ref().unwrap();
    assert!(works.reason.is_none(), "{:?}", works.reason);
    let n = record.nuc.as_ref().unwrap();
    // The lot adds the series elements to the stock's mass (a few parts in 1e7).
    assert!((n.feed_kg - 200.0).abs() < 1e-3, "{}", n.feed_kg);
    assert!(n.reagent_silver > 0 && n.reagent_kg["H2SO4"] > 0.0);
    assert!(n.feed_msv_per_h > 0.0 && n.dose_msv > 0.0);
    assert!(n.dose_year_msv >= n.dose_msv && !n.over_limit);
    assert!(n.radon_bq_per_m3 > 0.0);
    assert!(s.kg(URANIUM_YELLOW) > 0.0);
    assert!(s.kg(RADIOACTIVE_LIQUOR) > 0.0);
    // The radium room took the residue the works left.
    let room = &s.industry.works()[&r];
    assert!(room.reason.is_none(), "{:?}", room.reason);
    assert!(room.last.as_ref().unwrap().nuc.is_some());
    assert!(s.kg(RADIUM_CHLORIDE) > 0.0);
    // The stores keep decaying and the account stays balanced.
    for _ in 0..30 {
        s.day();
    }
    assert!(!s.industry.works_account().decayed.is_empty());
}

#[test]
fn the_monazite_works_makes_thorium_nitrate_and_rare_earths() {
    let mut s = site(0x4348_454d);
    let m = s.build(WorksKind::MonaziteWorks, 200_000);
    s.give("sand-1", monazite_sand(3_000.0));
    for _ in 0..3 {
        s.day();
    }
    assert!(s.industry.works()[&m].reason.is_none());
    assert!(s.kg(THORIUM_NITRATE) > 0.0);
    assert!(s.kg(RARE_EARTH_OXALATE) > 0.0);
    assert!(s.kg(RADIOACTIVE_RESIDUE) > 0.0);
}

#[test]
fn works_without_their_feed_stop_with_a_reason() {
    let mut s = site(7);
    let u = s.build(WorksKind::UraniumWorks, 100_000);
    let r = s.build(WorksKind::RadiumRoom, 10_000);
    s.day();
    assert_eq!(s.industry.works()[&u].reason, Some(WorksReason::NoOre));
    assert_eq!(
        s.industry.works()[&r].reason,
        Some(WorksReason::NoRadioactiveResidue)
    );
}

#[test]
fn the_ventilation_setting_is_checked_and_changes_the_radon() {
    let mut s = site(11);
    let u = s.build(WorksKind::UraniumWorks, 100_000);
    s.give("ore-1", uraninite_ore(2_000.0));
    s.day();
    let before = s.industry.works()[&u]
        .last
        .as_ref()
        .unwrap()
        .nuc
        .as_ref()
        .unwrap()
        .radon_bq_per_m3;
    assert!(s.industry.set_nuc_ventilation(u, 0.0).is_err());
    assert!(s.industry.set_nuc_ventilation(u, 1.0e6).is_err());
    s.industry.set_nuc_ventilation(u, 20.0).unwrap();
    s.day();
    let after = s.industry.works()[&u]
        .last
        .as_ref()
        .unwrap()
        .nuc
        .as_ref()
        .unwrap()
        .radon_bq_per_m3;
    assert!(after < before, "{after} {before}");
}

#[test]
fn the_same_days_give_the_same_state() {
    let run = || {
        let mut s = site(0x4348_454d);
        s.build(WorksKind::UraniumWorks, 200_000);
        s.build(WorksKind::RadiumRoom, 50_000);
        s.give("ore-1", uraninite_ore(4_000.0));
        for _ in 0..8 {
            s.day();
        }
        serde_json::to_string(&s.industry).unwrap()
    };
    assert_eq!(run(), run());
}
