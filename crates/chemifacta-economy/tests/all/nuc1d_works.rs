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

pub(crate) struct Site {
    pub(crate) region: Region,
    pub(crate) industry: RegionalIndustry,
    pub(crate) economy: Economy,
    pub(crate) at: chemifacta_world::Position,
}

pub(crate) fn site(seed: u64) -> Site {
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
pub(crate) fn uraninite_ore(kg: f64) -> (Stock, Lot) {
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
    pub(crate) fn build(&mut self, kind: WorksKind, grams: u64) -> u64 {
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
    pub(crate) fn give(&mut self, key: &str, (stock, lot): (Stock, Lot)) {
        self.industry
            .receive_interregion_lot(2, key, &stock, &lot)
            .unwrap();
    }
    pub(crate) fn day(&mut self) {
        self.industry
            .advance_day(&mut self.region, &mut self.economy)
            .unwrap();
        let a = self.industry.works_audit().unwrap();
        assert!(a.balanced, "works audit failed: {a:?}");
    }
    pub(crate) fn kg(&self, item: &str) -> f64 {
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

// ---- NUC1e: the buyers' standards, the disposal and the sites ----

/// The mass-number sum of every lot with nuclides in the stores and the released lots.
pub(crate) fn mass_numbers(s: &Site) -> f64 {
    let t = NuclideTable::builtin().unwrap();
    let held: f64 = ["radioactive_residue", "radioactive_liquor"]
        .iter()
        .filter_map(|i| s.industry.works_store().get(*i))
        .filter_map(|l| l.nuclides.as_deref().map(|n| n.mass_number_sum(&t)))
        .sum();
    let released: f64 = s
        .industry
        .works_released()
        .values()
        .filter_map(|r| r.lot.nuclides.as_deref().map(|n| n.mass_number_sum(&t)))
        .sum();
    held + released
}

#[test]
fn the_products_meet_the_buyers_standards_and_an_empty_stock_is_refused() {
    let mut s = site(0x4348_454d);
    s.build(WorksKind::UraniumWorks, 200_000);
    s.build(WorksKind::MonaziteWorks, 200_000);
    s.build(WorksKind::RadiumRoom, 50_000);
    s.give("ore-1", uraninite_ore(4_000.0));
    s.give("sand-1", monazite_sand(3_000.0));
    for _ in 0..3 {
        s.day();
    }
    for item in [
        URANIUM_YELLOW,
        THORIUM_NITRATE,
        RARE_EARTH_OXALATE,
        RADIUM_CHLORIDE,
    ] {
        assert!(s.kg(item) > 0.0, "{item}");
        assert!(s.industry.nuc1_stock_meets_spec(item).unwrap(), "{item}");
    }
    // The radium is sold by its own mass, far under the concentrate's.
    let ra = s.industry.nuc1_sale_kg(RADIUM_CHLORIDE).unwrap();
    assert!(ra > 0.0 && ra < s.kg(RADIUM_CHLORIDE) * 1e-3, "{ra}");
    assert!(
        s.industry
            .inspect_nuc1_stock(
                "uranium_yellow_none",
                chemifacta_economy::regional::works::WorksRefusal::NoUraniumYellow
            )
            .is_err()
    );
}

#[test]
fn radioactive_stores_are_put_on_the_land_with_their_records_and_everything_balances() {
    let mut s = site(0x4348_454d);
    s.build(WorksKind::UraniumWorks, 200_000);
    s.build(WorksKind::RadiumRoom, 5_000);
    s.give("ore-1", uraninite_ore(400.0));
    for _ in 0..4 {
        s.day();
    }
    assert!(s.kg(RADIOACTIVE_RESIDUE) + s.kg(RADIOACTIVE_LIQUOR) > 0.0);
    let held = s.kg(RADIOACTIVE_RESIDUE) + s.kg(RADIOACTIVE_LIQUOR);
    let before = mass_numbers(&s);
    let silver_before = s.economy.funds();
    let at = s.at;
    let paid = s
        .industry
        .dispose_radioactive_stores(&s.region, &mut s.economy, LedgerRegion::HOME, at)
        .unwrap();
    assert!(paid > 0 && s.economy.funds() < silver_before);
    assert_eq!(s.kg(RADIOACTIVE_RESIDUE), 0.0);
    assert_eq!(s.kg(RADIOACTIVE_LIQUOR), 0.0);
    let a = s.industry.works_audit().unwrap();
    assert!(a.balanced, "{a:?}");
    // The nuclei went from the stores to the ground, none lost.
    assert!(
        (mass_numbers(&s) - before).abs() <= 1e-9 * before,
        "{} {before}",
        mass_numbers(&s)
    );
    let sites = s.industry.radioactive_sites(&s.region).unwrap();
    assert_eq!(sites.len(), 1);
    let site_ = &sites[0];
    assert!(site_.kg > 0.0 && site_.kg <= held);
    assert!(site_.dose_msv_per_h > 0.0 && site_.bq.contains_key("Ra-226"));
    assert!(site_.radon_exhalation_bq_per_s > 0.0);
    // Nothing more to dispose.
    assert!(
        s.industry
            .dispose_radioactive_stores(&s.region, &mut s.economy, LedgerRegion::HOME, at)
            .is_err()
    );
    // A month of decay keeps the nuclei and the account.
    let sum0 = mass_numbers(&s);
    for _ in 0..30 {
        s.day();
    }
    assert!((mass_numbers(&s) - sum0).abs() <= 1e-9 * sum0);
    let later = s.industry.radioactive_sites(&s.region).unwrap();
    assert!(later[0].last_day >= site_.last_day);
}

#[test]
fn disposal_is_deterministic() {
    let run = || {
        let mut s = site(0x4348_454d);
        s.build(WorksKind::UraniumWorks, 200_000);
        s.give("ore-1", uraninite_ore(1_000.0));
        for _ in 0..3 {
            s.day();
        }
        let at = s.at;
        s.industry
            .dispose_radioactive_stores(&s.region, &mut s.economy, LedgerRegion::HOME, at)
            .unwrap();
        for _ in 0..5 {
            s.day();
        }
        serde_json::to_string(&s.industry).unwrap()
    };
    assert_eq!(run(), run());
}
