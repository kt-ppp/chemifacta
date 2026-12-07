//! ELEC4-5 economy tests: the anode works bakes the warehouse's coke and pitch, the fluoride
//! works takes the region's acid, soda ash and alumina before the merchants', the potline
//! takes those anodes and fluorides first, and every day balances and repeats.
use chemifacta_core::{
    anode,
    element::ElementTable,
    metallurgy::{
        ash, carbonization,
        lot::{Component, Lot, Lot as CoalLot},
        retort::RetortSettings,
    },
    power::Engine,
};
use chemifacta_economy::{
    Economy, LedgerCategory, LedgerRegion,
    regional::{
        RegionalIndustry,
        works::{self, AdvMake, AnodeSetting, FermState, FluorideSetting, WorksKind, WorksReason},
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

fn arrive(industry: &mut RegionalIndustry, key: &str, formula: &str, lot: &Lot) {
    let e = ElementTable::builtin().unwrap();
    let ug = (lot.mass_kg(&e).unwrap() * 1e9).round() as u128;
    let stock = Stock::new([(
        Chemical::new(formula, Phase::Solid).unwrap(),
        Micrograms(ug),
    )])
    .unwrap();
    industry
        .receive_interregion_lot(2, key, &stock, lot)
        .unwrap();
}

/// A river site with coal and a power house.
fn site() -> Site {
    let mut region = Region::generate(0x4348_454d).unwrap();
    for r in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(r.clone()).unwrap();
    }
    let mut industry = RegionalIndustry::new(&mut region).unwrap();
    let mut economy = Economy::new(94).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "ELEC4e test capital")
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
    let el = ElementTable::builtin().unwrap();
    let pilot = carbonization::pilot().unwrap();
    let entry = pilot
        .entries
        .iter()
        .find(|e| e.sample == "usbm-b510-390")
        .unwrap();
    let coal = CoalLot::coal(&entry.analysis(), 400_000.0, &el).unwrap();
    arrive(&mut industry, "test-coal", "C", &coal);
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
    fn day(&mut self) {
        self.industry
            .advance_day(&mut self.region, &mut self.economy)
            .unwrap();
        let a = self.industry.works_audit().unwrap();
        assert!(a.balanced, "works audit failed: {a:?}");
    }
    fn record(&self, id: u64) -> works::FermRecord {
        let w = &self.industry.works()[&id];
        w.last
            .as_ref()
            .and_then(|l| l.ferm.clone())
            .unwrap_or_else(|| panic!("no day: {:?}", w.reason))
    }
}

fn matrix(record: &str, kg: f64, fractions: &[(&str, f64)]) -> Lot {
    Lot::new(
        record,
        "",
        vec![Component::Matrix {
            record: record.into(),
            mass_kg: kg,
            mass_fractions: fractions.iter().map(|(k, x)| ((*k).into(), *x)).collect(),
        }],
    )
}

fn petroleum_coke(kg: f64) -> Lot {
    matrix(anode::PETROLEUM_COKE, kg, &[("C", 0.95), ("H", 0.05)])
}

fn pitch(kg: f64) -> Lot {
    matrix(
        anode::PITCH,
        kg,
        &[
            ("C", 0.915),
            ("H", 0.047),
            ("O", 0.022),
            ("N", 0.010),
            ("S", 0.006),
        ],
    )
}

/// The coke of a pilot coking of an analysed coal, with its ash.
fn oven_coke(kg: f64) -> Lot {
    let e = ElementTable::builtin().unwrap();
    let entry = carbonization::pilot()
        .unwrap()
        .entries
        .iter()
        .find(|x| x.sample == "usbm-b510-390")
        .unwrap();
    let coal = Lot::coal(&entry.analysis(), 50.0, &e)
        .unwrap()
        .with_ash(&ash::for_sample("usbm-b510-390").unwrap().unwrap(), &e)
        .unwrap();
    let program = RetortSettings {
        heating_rate_k_per_min: 2.430_555_6,
        final_temperature_k: 1173.15,
        hold_minutes: 120.0,
        pressure_pa: 101_325.0,
    };
    let coke = carbonization::carbonize_pilot(&coal, &program, &e)
        .unwrap()
        .coke;
    let total = coke.mass_kg(&e).unwrap();
    coke.scaled(kg / total)
}

fn depot(s: &mut Site, cargo: &str, parts: &[(&str, Phase, u128)]) {
    let stock = Stock::new(parts.iter().map(|(f, p, kg)| {
        (
            Chemical::new(f, *p).unwrap(),
            Micrograms(kg * 1_000_000_000),
        )
    }))
    .unwrap();
    s.industry.receive_interregion(cargo, &stock).unwrap();
}

fn give(s: &mut Site, item: &str, lot: &Lot) {
    s.industry.receive_works_item(item, lot).unwrap();
}

fn held(s: &Site, item: &str) -> f64 {
    s.industry.works_item_kg(item).unwrap()
}

#[test]
fn the_anode_works_bakes_the_warehouses_coke_and_pitch() {
    let mut s = site();
    let id = s.build(
        WorksKind::AnodeWorks,
        100_000,
        FermState::adv(AdvMake::AnodePetroleumCoke),
    );
    s.day();
    assert_eq!(
        s.industry.works()[&id].reason,
        Some(WorksReason::NoPetroleumCoke)
    );
    give(&mut s, works::PETROLEUM_COKE, &petroleum_coke(250.0));
    s.day();
    assert_eq!(s.industry.works()[&id].reason, Some(WorksReason::NoPitch));
    give(&mut s, works::PITCH, &pitch(100.0));
    s.day();
    let r = s.record(id);
    println!(
        "anode works: {r:?} anode {} kg",
        held(&s, works::CARBON_ANODE)
    );
    assert!((r.feed_kg - 100.0).abs() < 1e-6);
    assert!(
        r.used_kg["pitch"] > 10.0 && r.used_kg["pitch"] < 20.0,
        "{r:?}"
    );
    assert_eq!(r.reagent_silver, 0);
    assert!(r.coal_kg > 0.0 && r.released_kg["anode-flue"] > 0.0);
    let anode_kg = held(&s, works::CARBON_ANODE);
    assert!(anode_kg > 80.0 && anode_kg < 110.0, "{anode_kg}");
}

#[test]
fn the_anode_setting_is_checked_and_the_oven_coke_serves() {
    let mut s = site();
    let state = |setting| FermState {
        anode: Some(setting),
        ..FermState::adv(AdvMake::AnodeOvenCoke)
    };
    for (binder_percent, baking_celsius) in [(5, 1200), (30, 1200), (15, 700)] {
        let bad = state(AnodeSetting {
            binder_percent,
            baking_celsius,
        });
        assert!(
            s.industry
                .build_ferm_works_in(
                    &s.region,
                    WorksKind::AnodeWorks,
                    s.at,
                    100_000,
                    bad,
                    &mut s.economy,
                    LedgerRegion::HOME,
                )
                .is_err(),
            "{binder_percent} {baking_celsius}"
        );
    }
    give(&mut s, works::COKE, &oven_coke(100.0));
    give(&mut s, works::PITCH, &pitch(50.0));
    let id = s.build(
        WorksKind::AnodeWorks,
        100_000,
        state(AnodeSetting {
            binder_percent: 18,
            baking_celsius: 1100,
        }),
    );
    s.day();
    let r = s.record(id);
    assert!(r.used_kg["pitch"] > 18.0, "{r:?}");
    assert!(held(&s, works::CARBON_ANODE) > 80.0);
}

#[test]
fn the_fluoride_works_takes_the_regions_chemicals_first() {
    let mut s = site();
    let id = s.build(
        WorksKind::FluorideWorks,
        50_000,
        FermState::adv(AdvMake::Cryolite),
    );
    s.day();
    let bought = s.record(id);
    println!(
        "cryolite, all bought: {bought:?} product {} kg",
        held(&s, works::CRYOLITE)
    );
    assert!((bought.feed_kg - 50.0).abs() < 1e-6);
    assert!((bought.used_kg["fluorspar"] - 50.0).abs() < 1e-6);
    for code in ["sulfuric_acid", "soda_ash", "alumina"] {
        assert!(bought.used_kg[code] > 1.0, "{code} {bought:?}");
    }
    assert!(bought.own_kg.is_empty() && bought.coal_kg > 0.0);
    for port in ["fluoride-residue", "fluoride-liquor", "fluoride-vent"] {
        assert!(bought.released_kg[port] > 0.0, "{port}");
    }
    let made = held(&s, works::CRYOLITE);
    assert!(made > 20.0, "{made}");

    // The region's chamber acid, soda ash and alumina: nothing but the spar is bought.
    depot(
        &mut s,
        "sulfuric_acid",
        &[("H2SO4", Phase::Liquid, 500), ("H2O", Phase::Liquid, 300)],
    );
    depot(&mut s, "soda_ash", &[("Na2CO3", Phase::Solid, 500)]);
    let alumina = chemifacta_core::fluoride::works::merchant_alumina(
        200.0,
        &ElementTable::builtin().unwrap(),
    )
    .unwrap();
    give(&mut s, works::ALUMINA, &alumina);
    s.day();
    let own = s.record(id);
    println!("cryolite, own chemicals: {own:?}");
    assert_eq!(own.used_kg.keys().collect::<Vec<_>>(), ["fluorspar"]);
    for code in ["sulfuric_acid", "soda_ash", "alumina"] {
        assert!(
            (own.own_kg[code] - bought.used_kg[code]).abs() < 1e-3,
            "{code}: {own:?}"
        );
    }
    assert!(own.reagent_silver < bought.reagent_silver / 10);
    assert!((held(&s, works::CRYOLITE) - 2.0 * made).abs() < 0.1);
}

#[test]
fn the_fluoride_works_makes_aluminium_fluoride_and_checks_its_tubes() {
    let mut s = site();
    let state = |tube_celsius| FermState {
        fluoride: Some(FluorideSetting { tube_celsius }),
        ..FermState::adv(AdvMake::AluminiumFluoride)
    };
    for (kind, bad) in [
        (WorksKind::FluorideWorks, state(300)),
        (
            WorksKind::FluorideWorks,
            FermState {
                fluoride: Some(FluorideSetting { tube_celsius: 600 }),
                ..FermState::adv(AdvMake::Cryolite)
            },
        ),
        (WorksKind::AnodeWorks, state(600)),
    ] {
        assert!(
            s.industry
                .build_ferm_works_in(
                    &s.region,
                    kind,
                    s.at,
                    50_000,
                    bad,
                    &mut s.economy,
                    LedgerRegion::HOME,
                )
                .is_err()
        );
    }
    let id = s.build(WorksKind::FluorideWorks, 50_000, state(600));
    s.day();
    let r = s.record(id);
    let made = held(&s, works::ALUMINIUM_FLUORIDE);
    println!("aluminium fluoride, all bought: {r:?} product {made} kg");
    assert!(!r.used_kg.contains_key("soda_ash"));
    assert!(made > 20.0, "{made}");
}

#[test]
fn the_potline_takes_its_own_anodes_and_fluorides_first() {
    let mut s = site();
    let potline = s.build(
        WorksKind::AluminiumWorks,
        200_000,
        FermState::adv(AdvMake::Aluminium),
    );
    s.day();
    let bought = s.record(potline);
    println!("potline, all bought: {bought:?}");
    // Anodes and fluorides of our own works.
    give(&mut s, works::COKE, &oven_coke(400.0));
    give(&mut s, works::PITCH, &pitch(100.0));
    let anodes = s.build(
        WorksKind::AnodeWorks,
        400_000,
        FermState::adv(AdvMake::AnodeOvenCoke),
    );
    let cryolite = s.build(
        WorksKind::FluorideWorks,
        50_000,
        FermState::adv(AdvMake::Cryolite),
    );
    let fluoride = s.build(
        WorksKind::FluorideWorks,
        50_000,
        FermState::adv(AdvMake::AluminiumFluoride),
    );
    s.day();
    s.day();
    assert!(s.industry.works()[&anodes].last.is_some());
    assert!(s.industry.works()[&cryolite].last.is_some());
    assert!(s.industry.works()[&fluoride].last.is_some());
    let own = s.record(potline);
    println!("potline, own goods: {own:?}");
    for code in ["carbon_anode", "cryolite", "aluminium_fluoride"] {
        assert!(own.own_kg[code] > 0.0, "{code}: {own:?}");
        let rest = own.used_kg.get(code).copied().unwrap_or(0.0);
        assert!(
            own.own_kg[code] + rest > 0.8 * bought.used_kg[code],
            "{code}: {own:?}"
        );
        assert!(rest < bought.used_kg[code], "{code}: {own:?}");
    }
    assert!(held(&s, works::ALUMINIUM) > 0.0);
}

/// Thirty days of the whole chain balance every day and repeat exactly.
fn thirty_days() -> Vec<u8> {
    let mut s = site();
    give(&mut s, works::PETROLEUM_COKE, &petroleum_coke(2_000.0));
    give(&mut s, works::PITCH, &pitch(400.0));
    depot(
        &mut s,
        "sulfuric_acid",
        &[("H2SO4", Phase::Liquid, 400), ("H2O", Phase::Liquid, 240)],
    );
    depot(&mut s, "soda_ash", &[("Na2CO3", Phase::Solid, 200)]);
    s.build(
        WorksKind::AnodeWorks,
        100_000,
        FermState::adv(AdvMake::AnodePetroleumCoke),
    );
    s.build(
        WorksKind::FluorideWorks,
        20_000,
        FermState::adv(AdvMake::Cryolite),
    );
    s.build(
        WorksKind::FluorideWorks,
        20_000,
        FermState::adv(AdvMake::AluminiumFluoride),
    );
    s.build(
        WorksKind::AluminiumWorks,
        200_000,
        FermState::adv(AdvMake::Aluminium),
    );
    for _ in 0..30 {
        s.day();
    }
    assert!(held(&s, works::ALUMINIUM) > 0.0);
    serde_json::to_vec(&s.industry).unwrap()
}

#[test]
fn thirty_days_balance_and_repeat() {
    assert_eq!(thirty_days(), thirty_days());
}
