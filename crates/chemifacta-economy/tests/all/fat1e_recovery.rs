//! FAT1e: the soap works' glycerin recovery: the acid it draws, the salt it
//! gives back, the fuel of its pans, conservation, determinism, save and
//! load, refusals, and the glycerin market that follows the soapmakers.
//! (One region: the feeds are put in as goods received from elsewhere.)
use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    fertilizer::{CL_MINUS_RECORD, H_PLUS_RECORD},
    metallurgy::{
        carbonization,
        lot::{Component, Lot, WATER_RECORD, species_molar_mass_formula},
        thermo::Species,
    },
};
use chemifacta_economy::{
    Economy, LedgerCategory, LedgerRegion, Ware,
    regional::{
        RegionalError, RegionalIndustry,
        works::{
            self, GLYCERIN, HYDROCHLORIC_ACID, KilnFuel, QUICKLIME, SoapInput, TALLOW, WorksRefusal,
        },
    },
};
use chemifacta_environment::{Chemical, Micrograms, Phase, Stock};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_world::{Position, Region};

fn input() -> SoapInput {
    SoapInput {
        batch_fat_grams: 1_360_000,
        tallow_percent: 100,
        fuel: KilnFuel::Wood,
    }
}

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn mm(formula: &str) -> f64 {
    species_molar_mass_formula(formula, &elements()).unwrap()
}

struct Fixture {
    region: Region,
    industry: RegionalIndustry,
    economy: Economy,
    works: u64,
    at: Position,
}

/// The surveyed home region with a soap works on its wettest site.
fn fixture() -> Fixture {
    let mut region = Region::generate(0x4348454d).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    let mut industry = RegionalIndustry::new(&mut region).unwrap();
    let mut economy = Economy::new(93).unwrap();
    economy
        .credit(LedgerCategory::Sale, 200_000_000, "FAT1e test capital")
        .unwrap();
    let env = industry.environment();
    let grid = env.world_grid().unwrap();
    let mut sites: Vec<(u128, u32, Position)> = industry
        .site_candidates(&region)
        .unwrap()
        .into_iter()
        .filter_map(|(id, p)| {
            let node = grid.water_node_at(p)?;
            Some((env.water_nodes().get(&node)?.stock.water_mass().0, id.0, p))
        })
        .collect();
    sites.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let at = sites[0].2;
    assert!(sites[0].0 > 20_000 * 1_000_000_000, "a wet site");
    let works = industry
        .build_soap_works_in(&region, at, input(), &mut economy, LedgerRegion::HOME)
        .unwrap();
    assert!(economy.soap_market_started());
    Fixture {
        region,
        industry,
        economy,
        works,
        at,
    }
}

fn stock(entries: &[(&str, Phase, f64)]) -> Stock {
    Stock::new(entries.iter().map(|(f, p, kg)| {
        (
            Chemical::new(f, *p).unwrap(),
            Micrograms((kg * 1e9).round() as u128),
        )
    }))
    .unwrap()
}

fn chemical(record: &str, formula: &str, phase: &str, mol: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol,
    }
}

fn hcl_lot(h_mol: f64) -> Lot {
    Lot::new(
        "material.hydrochloric_acid",
        "test",
        vec![
            chemical(WATER_RECORD, "H2O", "l", h_mol * 0.15 / mm("H2O")),
            chemical(H_PLUS_RECORD, "H+", "aq", h_mol),
            chemical(CL_MINUS_RECORD, "Cl-", "aq", h_mol),
        ],
    )
}

impl Fixture {
    /// Tallow, quicklime and wood into the warehouse; soda ash and salt into
    /// the depot.
    fn supply(&mut self, batches: f64) {
        let e = elements();
        let fat = chemifacta_core::soap::lots::fat("tallow", 1_360.0 * batches, 0.0, "test", &e)
            .unwrap()
            .0;
        let lime = Lot::new(
            "material.quicklime",
            "test",
            vec![Component::Phase {
                species: Species::Lime,
                mol: 1_360.0 * 0.135 * batches * 1.001 / mm("CaO"),
            }],
        );
        let wood = Lot::wood(
            &carbonization::wood_data().unwrap().woods[0].analysis(),
            2_000.0 * batches,
            &e,
        )
        .unwrap();
        self.industry.receive_works_item(TALLOW, &fat).unwrap();
        self.industry.receive_works_item(QUICKLIME, &lime).unwrap();
        self.industry
            .receive_works_item(works::WOOD, &wood)
            .unwrap();
        self.industry
            .receive_interregion(
                "soda_ash",
                &stock(&[("Na2CO3", Phase::Solid, 1_360.0 * 0.240 * batches * 1.001)]),
            )
            .unwrap();
        self.industry
            .receive_interregion(
                "salt",
                &stock(&[("NaCl", Phase::Solid, 1_360.0 * 0.250 * batches * 1.001)]),
            )
            .unwrap();
    }

    fn give_hcl(&mut self, h_mol: f64) {
        self.industry
            .receive_works_item(HYDROCHLORIC_ACID, &hcl_lot(h_mol))
            .unwrap();
    }

    fn give_sulfuric(&mut self, h2so4_kg: f64) {
        let acid = stock(&[
            ("H2SO4", Phase::Liquid, h2so4_kg),
            ("H2O", Phase::Liquid, 0.6 * h2so4_kg),
        ]);
        self.industry
            .receive_interregion("sulfuric_acid", &acid)
            .unwrap();
    }

    fn add_recovery(&mut self) -> u64 {
        self.industry
            .add_glycerin_recovery(self.works, &mut self.economy, LedgerRegion::HOME)
            .unwrap()
    }

    fn audits(&self) {
        let m = self.industry.conservation_audit(&self.region).unwrap();
        assert!(m.balanced, "regional mass: {m:?}");
        let w = self.industry.works_audit().unwrap();
        assert!(w.balanced, "works elements: {}", w.max_relative_error);
    }

    fn days(&mut self, n: u64) {
        for _ in 0..n {
            self.industry
                .advance_day(&mut self.region, &mut self.economy)
                .unwrap();
            self.audits();
        }
    }

    fn state(&self) -> works::SoapWorksState {
        self.industry.works()[&self.works]
            .soapworks
            .clone()
            .unwrap()
    }

    fn record(&self) -> works::SoapRecord {
        self.industry.works()[&self.works]
            .last
            .clone()
            .unwrap()
            .soap
            .unwrap()
    }

    fn item_kg(&self, item: &str) -> f64 {
        self.industry.works_item_kg(item).unwrap()
    }

    fn salt_kg(&self) -> f64 {
        self.industry.soapworks_salt_kg().unwrap()
    }

    /// The glycerol in the river reach the works takes its water from.
    fn river_glycerol_ug(&self) -> u128 {
        let env = self.industry.environment();
        let node = env.world_grid().unwrap().water_node_at(self.at).unwrap();
        let glycerol = Chemical::new("C3H8O3", Phase::Aqueous).unwrap();
        env.water_nodes()[&node].stock.mass(&glycerol).0
    }

    /// The save of the region and the economy.
    fn save(&self) -> (String, String) {
        (
            serde_json::to_string(&self.industry).unwrap(),
            serde_json::to_string(&self.economy).unwrap(),
        )
    }
}

fn refused<T: std::fmt::Debug>(result: std::result::Result<T, RegionalError>, want: WorksRefusal) {
    match result {
        Err(RegionalError::Works(r)) => assert_eq!(r, want),
        other => panic!("expected {want:?}, got {other:?}"),
    }
}

#[test]
fn recovery_takes_the_lye_returns_the_salt_and_conserves() {
    let mut f = fixture();
    // The quote follows the fat a day (0.34 t) at 5,000 silver per t.
    assert_eq!(f.industry.glycerin_recovery_quote(f.works).unwrap(), 1_700);
    let before = f.industry.works()[&f.works].construction_silver;
    let funds = f.economy.funds();
    assert!(!f.economy.ware_market_started(Ware::Glycerin));
    assert_eq!(f.add_recovery(), 1_700);
    assert_eq!(
        f.industry.works()[&f.works].construction_silver,
        before + 1_700
    );
    assert_eq!(f.economy.funds(), funds - 1_700);
    assert!(f.economy.ware_market_started(Ware::Glycerin));
    refused(
        f.industry.glycerin_recovery_quote(f.works),
        WorksRefusal::InvalidGlycerinRecovery,
    );
    refused(
        f.industry
            .add_glycerin_recovery(f.works, &mut f.economy, LedgerRegion::HOME),
        WorksRefusal::InvalidGlycerinRecovery,
    );
    refused(
        f.industry.glycerin_recovery_quote(f.works + 1),
        WorksRefusal::UnknownWorks,
    );

    // A twin without the recovery, for the fuel and the river.
    let mut plain = fixture();
    f.supply(3.0);
    plain.supply(3.0);
    f.give_hcl(2_000.0);
    let hcl_before = f.item_kg(HYDROCHLORIC_ACID);
    let salt_before = f.salt_kg();
    f.days(1);
    plain.days(1);
    // Day 1: the acid is drawn at once; the first batch has no salt back yet.
    let s = f.state();
    let batch = s.in_batch.as_ref().unwrap();
    let g = batch.glycerin.as_ref().expect("recovery runs");
    assert!(batch.effluent_stock.items_slice().is_empty());
    assert!(!s.recovery.as_ref().unwrap().acid_short);
    assert!(s.recovery.as_ref().unwrap().salt.is_none());
    let hcl_used = hcl_before - f.item_kg(HYDROCHLORIC_ACID);
    assert!((hcl_used - g.hydrochloric_kg).abs() < 1e-9 && g.sulfuric_kg == 0.0);
    assert!(g.purity > 0.75 && g.purity <= 0.8 + 1e-9, "{}", g.purity);
    let first_salt = salt_before - f.salt_kg();
    assert!((first_salt - 340.0).abs() < 1e-3, "{first_salt}");
    // The pans' fuel burns with the kettle's over the four days.
    let (with, without) = (f.record(), plain.record());
    assert!(
        (with.fuel_kg - without.fuel_kg - g.fuel_kg / 4.0).abs() < 1e-6,
        "{} {} {}",
        with.fuel_kg,
        without.fuel_kg,
        g.fuel_kg
    );
    assert!(g.fuel_kg > 0.3 * batch.batch_fuel_kg);

    // Days 2 to 4: the batch ends with the crude in the warehouse.
    f.days(3);
    plain.days(3);
    let r = f.record().glycerin.expect("recovery record");
    assert!((f.item_kg(GLYCERIN) - r.crude_kg).abs() < 1e-6);
    // About 7.6 kg of pure glycerol per 100 kg of tallow (SOAPMKT1a: 7.2).
    assert!(
        r.glycerol_kg > 90.0 && r.glycerol_kg < 115.0,
        "{}",
        r.glycerol_kg
    );
    assert!(r.salt_kg > 200.0, "{}", r.salt_kg);
    let held = f.state().recovery.unwrap().salt.unwrap();
    assert!((held.mass_kg(&elements()).unwrap() - r.salt_kg).abs() < 1e-6);
    // The recovered lye never reaches the river; without it the glycerol
    // does.
    assert_eq!(f.river_glycerol_ug(), 0);
    assert!(plain.river_glycerol_ug() > 0);
    assert!(plain.record().glycerin.is_none() && plain.item_kg(GLYCERIN) == 0.0);

    // The second batch salts with the salt back first.
    let salt_before = f.salt_kg();
    f.days(1);
    let drawn = salt_before - f.salt_kg();
    assert!(
        (drawn - (340.0 - r.salt_kg)).abs() < 1e-3,
        "drawn {drawn}, back {}",
        r.salt_kg
    );
    assert!(f.state().recovery.unwrap().salt.is_none());
    f.days(3);
    assert!(f.item_kg(GLYCERIN) > 1.9 * r.crude_kg);
    f.industry.validate(&f.region).unwrap();
}

/// The moles of `formula` in a lot.
fn lot_mol(lot: &Lot, formula: &str) -> f64 {
    lot.components
        .iter()
        .map(|c| match c {
            Component::Chemical {
                formula: f, mol, ..
            } if f == formula => *mol,
            _ => 0.0,
        })
        .sum()
}

#[test]
fn without_acid_the_lye_goes_to_the_river_and_sulfuric_sends_sulfate_to_the_scum() {
    let mut f = fixture();
    f.add_recovery();
    f.supply(3.0);
    // Too little hydrochloric acid and no sulfuric: the batch runs, its lye
    // goes to the river, and the acid stays.
    f.give_hcl(5.0);
    let hcl = f.item_kg(HYDROCHLORIC_ACID);
    f.days(1);
    let s = f.state();
    assert!(s.in_batch.as_ref().unwrap().glycerin.is_none());
    assert!(s.recovery.as_ref().unwrap().acid_short);
    assert_eq!(f.item_kg(HYDROCHLORIC_ACID), hcl);
    f.days(3);
    assert!(f.record().glycerin.is_none());
    assert_eq!(f.item_kg(GLYCERIN), 0.0);
    assert!(f.river_glycerol_ug() > 0);

    // With sulfuric acid for the rest: the recovery runs; the sodium sulfate
    // the crude's water cannot hold goes to the scum with the soap's, and
    // only salt goes back (FAT1e.1).
    f.give_sulfuric(100.0);
    f.days(1);
    let s = f.state();
    assert!(!s.recovery.as_ref().unwrap().acid_short);
    let batch = s.in_batch.unwrap();
    let g = batch.glycerin.clone().unwrap();
    assert!(g.hydrochloric_kg > 0.0 && g.sulfuric_kg > 0.0, "{g:?}");
    assert_eq!(f.item_kg(HYDROCHLORIC_ACID), 0.0);
    let scum_sulfate = lot_mol(&batch.mud_scum, "Na2SO4");
    assert!(scum_sulfate > 0.0);
    assert!(lot_mol(&g.crude, "SO4^2-") > 0.0);
    assert_eq!(lot_mol(&g.salt, "Na2SO4"), 0.0);
    assert!(lot_mol(&g.salt, "NaCl") > 0.0);
    assert!(g.purity > 0.75 && g.purity < 0.80, "{}", g.purity);
    f.days(3);
    // The scum reaches the warehouse with its sulfate.
    let scum = f.industry.works_store().get(works::MUD_SCUM).unwrap();
    assert!((lot_mol(scum, "Na2SO4") - scum_sulfate).abs() < 1e-9 * scum_sulfate);
    f.industry.validate(&f.region).unwrap();
}

#[test]
fn a_save_in_the_kettle_replays_the_same_recovery() {
    let mut f = fixture();
    f.add_recovery();
    f.supply(3.0);
    f.give_hcl(2_000.0);
    f.days(5);
    let saved = f.save();
    let mut twin = fixture();
    twin.region = f.region.clone();
    twin.industry = serde_json::from_str(&saved.0).unwrap();
    twin.industry.validate(&twin.region).unwrap();
    twin.economy = serde_json::from_str(&saved.1).unwrap();
    twin.economy.validate().unwrap();
    assert_eq!(twin.save(), saved);
    f.days(5);
    twin.days(5);
    assert_eq!(twin.save(), f.save());
}

#[test]
fn the_glycerin_market_opens_at_its_price_and_follows_the_soapmakers() {
    let mut f = fixture();
    f.add_recovery();
    let view = |f: &Fixture| f.economy.ware_view(Ware::Glycerin, 1).unwrap().unwrap();
    let soap_view = |f: &Fixture| f.economy.soap_market_view(1, 0.0).unwrap().unwrap();
    let first = view(&f);
    // Half of what the city's soap could give: 0.025 kg per kg of its soap.
    assert!(
        (first.demand_kg_per_day - 0.025 * soap_view(&f).baseline_wet_kg_per_day).abs()
            < 1e-9 * first.demand_kg_per_day
    );
    assert!((first.reference_price_per_kg - 10.46).abs() < 1e-12);
    assert!(
        (first.marginal_price_per_kg - 10.46).abs() < 1e-6,
        "{first:?}"
    );
    assert!(
        (first.incumbent_capacity_kg_per_day - 2.0 * first.demand_kg_per_day).abs()
            < 1e-6 * first.demand_kg_per_day,
        "{first:?}"
    );
    assert!((first.incumbent_utilization_previous_day - 0.5).abs() < 1e-9);

    // A lot of crude is paid by its pure glycerol.
    f.supply(2.0);
    f.give_hcl(2_000.0);
    f.days(4);
    let pure = f.industry.crude_glycerin_pure_kg().unwrap();
    assert!(pure > 90.0);
    let grades = BTreeMap::new();
    let quote = f
        .economy
        .ware_quote_in(Ware::Glycerin, 1, pure, &grades)
        .unwrap();
    assert!((quote.mass_kg.value - pure).abs() < 1e-12);
    // A hundred days of the city's demand in one lot: well below P0.
    assert!(
        f64::from(u32::try_from(quote.amount).unwrap()) < 0.5 * 10.46 * pure,
        "{quote:?}"
    );
    f.economy
        .sell_ware_in(Ware::Glycerin, 1, pure, &grades, 0)
        .unwrap();
    f.industry
        .take_item_for_sale(GLYCERIN, WorksRefusal::NoGlycerin)
        .unwrap();
    refused(
        f.industry
            .take_item_for_sale(GLYCERIN, WorksRefusal::NoGlycerin),
        WorksRefusal::NoGlycerin,
    );
    f.audits();
    assert!(view(&f).marginal_price_per_kg < 10.46);
    f.days(1);
    assert!(view(&f).incumbent_utilization_previous_day < 0.5);

    // When the player's soap takes the whole soap market, the soapmakers
    // stop boiling; glycerin then costs at most what comes from outside.
    let (_, active, mean, alkali) = f.industry.soap_sale_properties().unwrap();
    let soap_kg = f.item_kg(works::SOAP);
    f.economy
        .sell_soap_in(1, soap_kg, active, mean, alkali, 0)
        .unwrap();
    f.industry.take_soap_for_sale().unwrap();
    f.days(1);
    assert!(
        soap_view(&f).incumbent_utilization_previous_day < 1e-9,
        "{:?}",
        soap_view(&f)
    );
    // The next day they make no soap, so no glycerin the day after.
    f.days(1);
    let dry = view(&f);
    assert!(dry.incumbent_capacity_kg_per_day < 1e-9, "{dry:?}");
    assert!(
        dry.marginal_price_per_kg > 10.46 && dry.marginal_price_per_kg < 10.46 * 1.32,
        "{dry:?}"
    );
}

#[test]
fn removing_a_soap_works_mid_batch_keeps_every_element() {
    // At the end of the first batch the recovery holds its salt; on day 5
    // the second batch is in the kettle with its own recovery. Without a
    // recovery too (FAT1d).
    for (recovery, run) in [(true, 4), (true, 5), (false, 5)] {
        let mut f = fixture();
        if recovery {
            f.add_recovery();
        }
        f.supply(3.0);
        if recovery {
            f.give_hcl(2_000.0);
        }
        f.days(run);
        let s = f.state();
        if run == 4 {
            assert!(s.in_batch.is_none());
            assert!(s.recovery.as_ref().unwrap().salt.is_some());
        } else {
            assert_eq!(s.in_batch.as_ref().unwrap().glycerin.is_some(), recovery);
        }
        f.industry.remove_works(f.works).unwrap();
        f.audits();
        // The lye and the gases leave on the next day.
        f.days(2);
        f.industry.validate(&f.region).unwrap();
        if !recovery {
            // FAT1d: the glycerol of the poured-out lye reaches the river.
            assert!(f.river_glycerol_ug() > 0);
        }
    }
}

#[test]
fn coconut_only_grains_with_extra_salt_and_flags_when_short() {
    // Impure quicklime (~57 % CaO + larnite) matching a limestone-kiln region
    // after BUG2: base salt (0.250 kg/kg) is short of graining a 100 % coconut
    // batch.
    let mut f = fixture();
    f.industry
        .set_soapworks(
            f.works,
            SoapInput {
                batch_fat_grams: 500_000,
                tallow_percent: 0,
                fuel: KilnFuel::Wood,
            },
        )
        .unwrap();
    f.add_recovery();
    let e = elements();
    let coconut = chemifacta_core::soap::lots::fat("coconut_oil", 1_000.0, 0.0, "test", &e)
        .unwrap()
        .0;
    let cao_kg = 500.0 * 0.135 * 2.01;
    let lime = Lot::new(
        "material.quicklime",
        "test",
        vec![
            Component::Phase {
                species: Species::Lime,
                mol: cao_kg / mm("CaO"),
            },
            Component::Phase {
                species: Species::Quartz,
                mol: (cao_kg * 0.75)
                    / chemifacta_core::metallurgy::lot::species_molar_mass(Species::Quartz, &e)
                        .unwrap(),
            },
        ],
    );
    let wood = Lot::wood(
        &carbonization::wood_data().unwrap().woods[0].analysis(),
        4_000.0,
        &e,
    )
    .unwrap();
    f.industry
        .receive_works_item(works::COCONUT_OIL, &coconut)
        .unwrap();
    f.industry.receive_works_item(QUICKLIME, &lime).unwrap();
    f.industry.receive_works_item(works::WOOD, &wood).unwrap();
    f.industry
        .receive_interregion(
            "soda_ash",
            &stock(&[("Na2CO3", Phase::Solid, 500.0 * 0.240 * 2.01)]),
        )
        .unwrap();
    f.give_hcl(1_000.0);

    // 1. Supply only the base salt (0.250 * 500 = 125 kg of wet solar salt:
    //    85 % NaCl, 15 % H2O): batch runs without graining, flags `salt_short`,
    //    consumes no acid, yields no glycerin.
    f.industry
        .receive_interregion(
            "salt",
            &stock(&[
                ("NaCl", Phase::Solid, 125.0 * 0.85),
                ("H2O", Phase::Liquid, 125.0 * 0.15),
            ]),
        )
        .unwrap();
    let hcl_before = f.item_kg(HYDROCHLORIC_ACID);
    f.days(1);
    assert_eq!(f.salt_kg(), 0.0);
    assert_eq!(f.item_kg(HYDROCHLORIC_ACID), hcl_before);
    let s1 = f.state();
    assert!(s1.in_batch.as_ref().unwrap().salt_short);
    assert!(s1.in_batch.as_ref().unwrap().glycerin.is_none());
    assert!(!s1.recovery.as_ref().unwrap().acid_short);
    assert!(f.record().salt_short);
    assert!(f.record().glycerin.is_none());

    // Determinism across save/load during a salt-short batch.
    let saved_short = f.save();
    let mut twin_short = fixture();
    twin_short.region = f.region.clone();
    twin_short.industry = serde_json::from_str(&saved_short.0).unwrap();
    twin_short.economy = serde_json::from_str(&saved_short.1).unwrap();
    f.days(3);
    twin_short.days(3);
    assert_eq!(f.save(), twin_short.save());
    assert!(f.record().salt_short);
    assert_eq!(f.item_kg(GLYCERIN), 0.0);
    assert_eq!(f.river_glycerol_ug(), 0);
    assert!(f.item_kg(works::SOAP) > 1_000.0);

    // 2. Supply ample wet salt (200 kg for 500 kg coconut): draws > 125 kg,
    //    grains (`!salt_short`), and recovers glycerin.
    f.industry
        .receive_interregion(
            "salt",
            &stock(&[
                ("NaCl", Phase::Solid, 200.0 * 0.85),
                ("H2O", Phase::Liquid, 200.0 * 0.15),
            ]),
        )
        .unwrap();
    let soap_before = f.item_kg(works::SOAP);
    let salt_before = f.salt_kg();
    f.days(1);
    let salt_drawn = salt_before - f.salt_kg();
    assert!(salt_drawn > 125.0 + 1.0, "salt_drawn={salt_drawn}");
    assert!(!f.state().in_batch.as_ref().unwrap().salt_short);
    assert!(f.state().in_batch.as_ref().unwrap().glycerin.is_some());
    assert!(!f.record().salt_short);

    let saved_grain = f.save();
    let mut twin_grain = fixture();
    twin_grain.region = f.region.clone();
    twin_grain.industry = serde_json::from_str(&saved_grain.0).unwrap();
    twin_grain.economy = serde_json::from_str(&saved_grain.1).unwrap();
    f.days(3);
    twin_grain.days(3);
    assert_eq!(f.save(), twin_grain.save());
    let g_rec = f.record().glycerin.expect("coconut glycerin recovered");
    assert!(g_rec.crude_kg > 20.0 && g_rec.salt_kg > 50.0);
    assert!((f.item_kg(GLYCERIN) - g_rec.crude_kg).abs() < 1e-6);
    // Grained soap weighs much less than ungrained soap (spent lye separated).
    let grained_soap = f.item_kg(works::SOAP) - soap_before;
    assert!(
        grained_soap > 500.0 && grained_soap < 1_000.0,
        "{grained_soap}"
    );
    f.industry.validate(&f.region).unwrap();
}
