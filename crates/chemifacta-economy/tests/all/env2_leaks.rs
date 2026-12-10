//! ENV2: leaks of the chlorosilane works (from the warehouse's stock, hydrolysing in the
//! moist air) and of the fluoride works (the retort's gas before the absorber). A roll of
//! the seed, the day and the works' id says when; a works of an older save has no leak; the
//! accounts close and the same days repeat.
use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        carbonization,
        lot::{Component, Lot, Lot as CoalLot, species_molar_mass_formula},
    },
};
use chemifacta_economy::{
    Economy, LedgerCategory, LedgerRegion,
    regional::{
        RegionalIndustry,
        works::{
            self, AdvMake, DamageLevel, FermState, IncidentKind, LeakSafeguard, WorksKind,
            chlorosilane_leak_roll, fluoride_leak_roll,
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
    let mut industry = RegionalIndustry::new(&mut region).unwrap();
    let mut economy = Economy::new(94).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "ENV2 test capital")
        .unwrap();
    let at = industry
        .site_candidates(&region)
        .unwrap()
        .into_iter()
        .map(|(id, p)| (id.0, p))
        .min_by_key(|x| x.0)
        .unwrap()
        .1;
    let el = ElementTable::builtin().unwrap();
    let pilot = carbonization::pilot().unwrap();
    let entry = pilot
        .entries
        .iter()
        .find(|e| e.sample == "usbm-b510-390")
        .unwrap();
    let coal = CoalLot::coal(&entry.analysis(), 400_000.0, &el).unwrap();
    let ug = (coal.mass_kg(&el).unwrap() * 1e9).round() as u128;
    let stock = Stock::new([(Chemical::new("C", Phase::Solid).unwrap(), Micrograms(ug))]).unwrap();
    industry
        .receive_interregion_lot(2, "test-coal", &stock, &coal)
        .unwrap();
    Site {
        region,
        industry,
        economy,
        at,
    }
}

impl Site {
    fn build(&mut self, kind: WorksKind, grams: u64, state: FermState) -> u64 {
        self.industry
            .build_ferm_works_in(
                &self.region,
                kind,
                self.at,
                grams,
                state,
                &mut self.economy,
                LedgerRegion::HOME,
            )
            .unwrap()
    }
    fn day(&mut self) -> chemifacta_economy::regional::RegionalDayReport {
        let report = self
            .industry
            .advance_day(&mut self.region, &mut self.economy)
            .unwrap();
        let a = self.industry.works_audit().unwrap();
        assert!(a.balanced, "works audit failed: {a:?}");
        let m = self.industry.conservation_audit(&self.region).unwrap();
        assert!(m.balanced, "mass audit failed: {m:?}");
        report
    }
}

/// A warehouse stock of the chlorosilane cut: 90 % trichlorosilane, 10 % tetrachloride.
fn chlorosilane(kg: f64) -> Lot {
    let el = ElementTable::builtin().unwrap();
    let part = |f: &str, record: &str, share: f64| Component::Chemical {
        record: record.into(),
        formula: f.into(),
        phase: "l".into(),
        mol: kg * share / species_molar_mass_formula(f, &el).unwrap(),
    };
    Lot::new(
        "material.chlorosilane_cut",
        "test-chlorosilane",
        vec![
            part("SiHCl3", "substance.trichlorosilane", 0.9),
            part("SiCl4", "substance.silicon_tetrachloride", 0.1),
        ],
    )
}

fn give_chlorosilane(s: &mut Site, kg: f64) {
    s.industry
        .receive_works_item(works::CHLOROSILANE, &chlorosilane(kg))
        .unwrap();
}

const SEARCH: std::ops::Range<u64> = 1..400_000;

fn chlorosilane_works_id() -> u64 {
    let mut s = site(0x4348_454d);
    s.build(
        WorksKind::ChlorosilaneWorks,
        50_000,
        FermState::adv(AdvMake::ChlorosilaneHcl),
    )
}

fn fluoride_works_id() -> u64 {
    let mut s = site(0x4348_454d);
    s.build(
        WorksKind::FluorideWorks,
        50_000,
        FermState::adv(AdvMake::Cryolite),
    )
}

#[test]
fn a_chlorosilane_leak_hydrolyses_to_hydrogen_chloride_and_silica() {
    let id = chlorosilane_works_id();
    let safety = works::LeakSafety::default();
    let seed = SEARCH
        .clone()
        .find(|seed| {
            chlorosilane_leak_roll(*seed, 1, id, 20_000.0, safety)
                .unwrap()
                .is_some()
        })
        .expect("a seed with a leak on day 1");
    let event = chlorosilane_leak_roll(seed, 1, id, 20_000.0, safety)
        .unwrap()
        .unwrap();
    let mut s = site(seed);
    assert_eq!(
        s.build(
            WorksKind::ChlorosilaneWorks,
            50_000,
            FermState::adv(AdvMake::ChlorosilaneHcl)
        ),
        id
    );
    assert_eq!(
        s.industry.works()[&id].ferm.unwrap().leak,
        Some(works::LeakSafety::default())
    );
    give_chlorosilane(&mut s, 20_000.0);
    let report = s.day();
    assert_eq!(report.incidents.len(), 1, "{:?}", report.incidents);
    let inc = &report.incidents[0];
    assert_eq!(inc.kind, IncidentKind::ChlorosilaneLeak);
    assert_eq!(inc.facility_id, id);
    assert_eq!(inc.damage, event.damage);
    assert_eq!(inc.cause, event.cause);
    assert!(
        (inc.lost_kg - 0.30 * 20_000.0).abs() < 1.0,
        "{}",
        inc.lost_kg
    );
    // HCl and hydrogen up, silica and the unreacted liquid to the land: the leak's mass
    // and the air's water are all there (the audits of `day` closed).
    assert!(
        inc.air_emitted_kg > 3_000.0 && inc.land_emitted_kg > 1_000.0,
        "{inc:?}"
    );
    assert!(works_damaged(&s, id));
    let hcl = Chemical::new("HCl", Phase::Gas).unwrap();
    let up = s.industry.environment().ledger().air_exports.mass(&hcl).0;
    let deposited: u128 = {
        // What the plume did not carry out of the region fell on the region's surfaces.
        let air = s.industry.environment().ledger().emissions.mass(&hcl).0;
        air - up
    };
    assert!(up + deposited > 3_000_000_000_000, "{up} {deposited}");
    // The stock is smaller by the leak; the record is kept.
    let left = s.industry.works_item_kg(works::CHLOROSILANE).unwrap();
    assert!((left - 14_000.0).abs() < 1.0, "{left}");
    assert_eq!(s.industry.incident_log().len(), 1);
}

fn works_damaged(s: &Site, id: u64) -> bool {
    s.industry.works()[&id].damaged.is_some()
}

#[test]
fn a_hydrofluoric_leak_sends_the_retort_gas_to_the_air() {
    let id = fluoride_works_id();
    let safety = works::LeakSafety::default();
    let seed = SEARCH
        .clone()
        .find(|seed| fluoride_leak_roll(*seed, 1, id, safety).unwrap().is_some())
        .expect("a seed with a leak on day 1");
    let event = fluoride_leak_roll(seed, 1, id, safety).unwrap().unwrap();
    let mut s = site(seed);
    s.build(
        WorksKind::FluorideWorks,
        50_000,
        FermState::adv(AdvMake::Cryolite),
    );
    let report = s.day();
    let w = &s.industry.works()[&id];
    let r = w.last.as_ref().unwrap().ferm.clone().unwrap();
    let leaked = r.released_kg["fluoride-leak"];
    assert!(leaked > 1.0, "{r:?}");
    assert_eq!(report.incidents.len(), 1, "{:?}", report.incidents);
    let inc = &report.incidents[0];
    assert_eq!(inc.kind, IncidentKind::FluorideLeak);
    assert_eq!((inc.cause, inc.damage), (event.cause, event.damage));
    assert!((inc.air_emitted_kg - leaked).abs() < 1e-9);
    assert!(w.damaged.is_some());
    // Less cryolite than a day without the leak.
    let made = s.industry.works_item_kg(works::CRYOLITE).unwrap();
    let mut calm = site(0x4348_454d);
    calm.build(
        WorksKind::FluorideWorks,
        50_000,
        FermState::adv(AdvMake::Cryolite),
    );
    calm.day();
    let whole = calm.industry.works_item_kg(works::CRYOLITE).unwrap();
    assert!(made < whole, "{made} {whole}");
}

#[test]
fn a_works_of_an_older_save_has_no_leak() {
    let id = fluoride_works_id();
    let safety = works::LeakSafety::default();
    let seed = SEARCH
        .clone()
        .find(|seed| fluoride_leak_roll(*seed, 1, id, safety).unwrap().is_some())
        .unwrap();
    let mut s = site(seed);
    s.build(
        WorksKind::FluorideWorks,
        50_000,
        FermState::adv(AdvMake::Cryolite),
    );
    give_chlorosilane(&mut s, 20_000.0);
    let mut json = serde_json::to_value(&s.industry).unwrap();
    for w in json["works"].as_object_mut().unwrap().values_mut() {
        if let Some(ferm) = w.get_mut("ferm").and_then(|f| f.as_object_mut()) {
            assert!(ferm.remove("leak").is_some() || ferm.get("adv").is_some());
        }
    }
    s.industry = serde_json::from_value::<RegionalIndustry>(json).unwrap();
    assert!(s.industry.works()[&id].ferm.unwrap().leak.is_none());
    let report = s.day();
    assert!(report.incidents.is_empty());
    let r = s.industry.works()[&id]
        .last
        .as_ref()
        .unwrap()
        .ferm
        .clone()
        .unwrap();
    assert!(!r.released_kg.contains_key("fluoride-leak"));
}

#[test]
fn the_safeguards_cost_silver_and_lower_the_chance_and_the_loss() {
    let mut s = site(0x4348_454d);
    let id = s.build(
        WorksKind::ChlorosilaneWorks,
        50_000,
        FermState::adv(AdvMake::ChlorosilaneHcl),
    );
    let funds = s.economy.funds();
    let paid = s
        .industry
        .add_leak_safeguard(
            id,
            LeakSafeguard::Ventilation,
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    assert_eq!(paid, 3_000);
    assert_eq!(s.economy.funds(), funds - 3_000);
    assert!(
        s.industry
            .add_leak_safeguard(
                id,
                LeakSafeguard::Ventilation,
                &mut s.economy,
                LedgerRegion::HOME
            )
            .is_err()
    );
    s.industry
        .add_leak_safeguard(
            id,
            LeakSafeguard::Sealing,
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    let safe = s.industry.works()[&id].ferm.unwrap().leak.unwrap();
    assert!(safe.ventilation && safe.sealing);
    // A works without leak safeguards takes none.
    let mut t = site(0x4348_454d);
    let sugar = t.build(
        WorksKind::AnodeWorks,
        50_000,
        FermState::adv(AdvMake::AnodePetroleumCoke),
    );
    assert!(
        t.industry
            .add_leak_safeguard(
                sugar,
                LeakSafeguard::Sealing,
                &mut t.economy,
                LedgerRegion::HOME
            )
            .is_err()
    );
    // Over many days of draws: the chance follows the stock, sealing halves the
    // equipment and handling causes, and the ventilated loss is smaller.
    let plain = works::LeakSafety::default();
    let sealed = works::LeakSafety {
        sealing: true,
        ..plain
    };
    let count = |safety, stock| {
        (1..=200_000_u64)
            .filter(|d| {
                chlorosilane_leak_roll(7, *d, 3, stock, safety)
                    .unwrap()
                    .is_some()
            })
            .count() as f64
    };
    let base = count(plain, 5_000.0);
    // 0.00015 a day at the reference stock.
    assert!((base / 200_000.0 / 0.000_15 - 1.0).abs() < 0.25, "{base}");
    assert!(count(plain, 25_000.0) > 3.0 * base);
    assert!(count(sealed, 5_000.0) < 0.85 * base);
    assert!(count(plain, 0.0) == 0.0);
    let vented = works::LeakSafety {
        ventilation: true,
        ..plain
    };
    let loss = |safety| {
        (1..=2_000_000_u64)
            .find_map(|d| chlorosilane_leak_roll(7, d, 3, 25_000.0, safety).unwrap())
            .unwrap()
            .loss_share
    };
    assert!(loss(vented) < loss(plain));
    assert!(matches!(DamageLevel::Minor, DamageLevel::Minor));
}

#[test]
fn the_same_days_repeat_exactly() {
    let id = chlorosilane_works_id();
    let seed = SEARCH
        .clone()
        .find(|seed| {
            chlorosilane_leak_roll(*seed, 1, id, 20_000.0, works::LeakSafety::default())
                .unwrap()
                .is_some()
        })
        .unwrap();
    let run = || {
        let mut s = site(seed);
        s.build(
            WorksKind::ChlorosilaneWorks,
            50_000,
            FermState::adv(AdvMake::ChlorosilaneHcl),
        );
        give_chlorosilane(&mut s, 20_000.0);
        for _ in 0..3 {
            s.day();
        }
        (
            serde_json::to_string(&s.industry).unwrap(),
            serde_json::to_string(s.industry.incident_log()).unwrap(),
        )
    };
    assert_eq!(run(), run());
}
