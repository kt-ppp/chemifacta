//! ELEC4-4 economy tests: the alumina works digests the yard's bauxite with the
//! warehouse's caustic soda first and the merchants' for the rest, sends the red mud to
//! the land with its record, balances every day, and the potline takes that alumina
//! before the merchants'.
use chemifacta_core::{
    bayer,
    element::ElementTable,
    metallurgy::{
        carbonization,
        lot::{Lot, Lot as CoalLot},
    },
    power::Engine,
};
use chemifacta_economy::{
    Economy, LedgerCategory, LedgerRegion,
    regional::{
        RegionalIndustry,
        works::{self, AdvMake, AluminaSetting, FermState, ReleaseTo, WorksKind, WorksReason},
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

/// A river site with coal, a power house, and (if asked) `ore_kg` of bauxite.
fn site(ore_kg: f64) -> Site {
    let mut region = Region::generate(0x4348_454d).unwrap();
    for r in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(r.clone()).unwrap();
    }
    let mut industry = RegionalIndustry::new(&mut region).unwrap();
    let mut economy = Economy::new(94).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "ELEC4d test capital")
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
    if ore_kg > 0.0 {
        let ore = bayer::works::reference_ore(&el)
            .unwrap()
            .scaled(ore_kg / 1000.0);
        arrive(&mut industry, "test-bauxite", "Al2O3", &ore);
    }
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
    fn alumina_works(&mut self) -> u64 {
        self.build(
            WorksKind::AluminaWorks,
            1_000_000,
            FermState::adv(AdvMake::Alumina),
        )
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

#[test]
fn the_alumina_works_makes_alumina_and_red_mud_with_the_merchants_soda() {
    let mut s = site(2_500.0);
    let id = s.alumina_works();
    s.day();
    let r = s.record(id);
    println!("{r:?}");
    assert!((r.feed_kg - 1000.0).abs() < 1e-6);
    assert!(r.used_kg["sodium_hydroxide"] > 20.0 && r.used_kg["sodium_hydroxide"] < 50.0);
    assert!(r.own_kg.is_empty());
    assert!(r.coal_kg > 100.0 && r.water_t > 20.0);
    assert!(r.released_kg["red-mud"] > 600.0);
    assert!(r.released_kg["alumina-vapour"] > 0.0);
    let kg = s.industry.works_item_kg(works::ALUMINA).unwrap();
    assert!((kg - 416.6).abs() < 1.0, "{kg}");
    // The mud's record: on the land, at the works.
    let mud = s
        .industry
        .works_released()
        .values()
        .find(|m| m.port == "red-mud")
        .expect("a record of the red mud");
    assert_eq!(mud.release, ReleaseTo::Land);
    assert_eq!(mud.position, s.at);

    // A day and a half of ore: the second runs on what is left, the third stands.
    s.day();
    s.day();
    assert!((s.record(id).feed_kg - 500.0).abs() < 0.01);
    s.day();
    assert_eq!(s.industry.works()[&id].reason, Some(WorksReason::NoBauxite));
}

#[test]
fn the_works_takes_its_own_caustic_first() {
    let e = ElementTable::builtin().unwrap();
    let mut s = site(10_000.0);
    // 10 kg of NaOH in a liquor: less than a day's need.
    let liquor = bayer::make_liquor(10.0, 40.0, &e).unwrap();
    s.industry
        .receive_works_item(works::CAUSTIC_LIQUOR, &liquor)
        .unwrap();
    let id = s.alumina_works();
    s.day();
    let r = s.record(id);
    assert!((r.own_kg["sodium_hydroxide"] - 10.0).abs() < 1e-6, "{r:?}");
    let bought = r.used_kg["sodium_hydroxide"];
    assert!(bought > 10.0 && bought < 40.0, "{bought}");
    assert!((r.used_kg[works::CAUSTIC_LIQUOR] - 50.0).abs() < 1e-6);
    assert!(s.industry.works_item_kg(works::CAUSTIC_LIQUOR).unwrap() < 1e-6);

    // Plenty: nothing bought, and only what is needed is taken.
    let plenty = bayer::make_liquor(500.0, 1_000.0, &e).unwrap();
    s.industry
        .receive_works_item(works::CAUSTIC_LIQUOR, &plenty)
        .unwrap();
    s.day();
    let r = s.record(id);
    assert!(!r.used_kg.contains_key("sodium_hydroxide"), "{r:?}");
    assert!(r.own_kg["sodium_hydroxide"] > 25.0 && r.own_kg["sodium_hydroxide"] < 40.0);
    assert!(s.industry.works_item_kg(works::CAUSTIC_LIQUOR).unwrap() > 1_000.0);
}

#[test]
fn the_potline_takes_the_works_alumina_before_the_merchants() {
    // 100 kg of ore: about 42 kg of alumina, three days of this power house's potline.
    let mut s = site(100.0);
    s.build(
        WorksKind::AluminaWorks,
        100_000,
        FermState::adv(AdvMake::Alumina),
    );
    s.day();
    let made = s.industry.works_item_kg(works::ALUMINA).unwrap();
    let potline = s.build(
        WorksKind::AluminiumWorks,
        200_000,
        FermState::adv(AdvMake::Aluminium),
    );
    let (mut taken, mut mixed, mut merchants_only) = (0.0, false, false);
    for day in 0..5 {
        s.day();
        let r = s.record(potline);
        let own = r.own_kg.get("alumina").copied().unwrap_or(0.0);
        let bought = r.used_kg.get("alumina").copied().unwrap_or(0.0);
        assert!((own + bought - r.feed_kg).abs() < 1e-6, "{r:?}");
        if day == 0 {
            assert!(own > 10.0 && bought == 0.0, "{r:?}");
        }
        mixed |= own > 0.0 && bought > 0.0;
        merchants_only |= own == 0.0 && bought > 0.0;
        taken += own;
    }
    assert!(mixed && merchants_only);
    assert!((taken - made).abs() < 1e-6, "{taken} of {made}");
    assert!(s.industry.works_item_kg(works::ALUMINA).unwrap() < 1e-6);
}

#[test]
fn the_setting_changes_what_comes_out_and_is_checked() {
    let run = |setting: AluminaSetting| {
        let mut s = site(1_000.0);
        let id = s.build(
            WorksKind::AluminaWorks,
            1_000_000,
            FermState {
                alumina: Some(setting),
                ..FermState::adv(AdvMake::Alumina)
            },
        );
        s.day();
        let r = s.record(id);
        (s.industry.works_item_kg(works::ALUMINA).unwrap(), r)
    };
    let base = run(AluminaSetting {
        digestion_celsius: 145,
        wash_stages: 3,
    });
    // Hotter digestion takes the boehmite.
    let hot = run(AluminaSetting {
        digestion_celsius: 240,
        wash_stages: 3,
    });
    assert!(hot.0 > base.0 + 30.0);
    // One washing only: more soda lost.
    let once = run(AluminaSetting {
        digestion_celsius: 145,
        wash_stages: 1,
    });
    assert!(once.1.used_kg["sodium_hydroxide"] > 2.0 * base.1.used_kg["sodium_hydroxide"]);

    let mut s = site(0.0);
    for bad in [
        AluminaSetting {
            digestion_celsius: 60,
            wash_stages: 3,
        },
        AluminaSetting {
            digestion_celsius: 145,
            wash_stages: 0,
        },
    ] {
        let state = FermState {
            alumina: Some(bad),
            ..FermState::adv(AdvMake::Alumina)
        };
        assert!(
            s.industry
                .build_ferm_works_in(
                    &s.region,
                    WorksKind::AluminaWorks,
                    s.at,
                    1_000_000,
                    state,
                    &mut s.economy,
                    LedgerRegion::HOME,
                )
                .is_err()
        );
    }
    // Without bauxite the works stands.
    let id = s.alumina_works();
    s.day();
    assert_eq!(s.industry.works()[&id].reason, Some(WorksReason::NoBauxite));
}

/// Thirty days of the whole chain balance every day and repeat exactly.
fn thirty_days() -> Vec<u8> {
    let mut s = site(40_000.0);
    s.alumina_works();
    s.build(
        WorksKind::AluminiumWorks,
        200_000,
        FermState::adv(AdvMake::Aluminium),
    );
    for _ in 0..30 {
        s.day();
    }
    assert!(s.industry.works_item_kg(works::ALUMINIUM).unwrap() > 0.0);
    assert!(s.industry.works_item_kg(works::ALUMINA).unwrap() > 0.0);
    serde_json::to_vec(&s.industry).unwrap()
}

#[test]
fn thirty_days_balance_and_repeat() {
    assert_eq!(thirty_days(), thirty_days());
}
