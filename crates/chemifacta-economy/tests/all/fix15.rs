//! FIX15: a fire or a magazine accident whose stock holds two materials loses
//! each of them separately (a `Lot` merges one material only), and the day
//! goes on.
use std::collections::BTreeMap;

use chemifacta_core::metallurgy::lot::{Component, Lot};
use chemifacta_economy::{
    Economy, LedgerCategory, LedgerRegion,
    regional::{
        RegionalIndustry,
        works::{
            self, CrudeSource, ExplosiveKind, ExplosivesSettings, IncidentKind, MagazineInput,
            MagazineSize, RefineryInput, explosives::daily_uniform,
        },
    },
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_world::{Position, Region};

const NAPHTHA_MATERIAL: &str = "material.petroleum_naphtha";
const LAMP_MATERIAL: &str = "material.petroleum_burning_oil";

struct Site {
    region: Region,
    industry: RegionalIndustry,
    economy: Economy,
}

fn site(seed: u64) -> Site {
    let mut region = Region::generate(seed).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    let industry = RegionalIndustry::new(&mut region).unwrap();
    let mut economy = Economy::new(93).unwrap();
    economy
        .credit(LedgerCategory::Sale, 800_000_000, "FIX15 test capital")
        .unwrap();
    Site {
        region,
        industry,
        economy,
    }
}

/// A seed that rolls under `probability` on day 1 for the first works.
fn fire_seed(salt: u64, probability: f64) -> u64 {
    let first = works::WORKS_ID_BASE + 1;
    (1_u64..2_000_000)
        .find(|&sd| daily_uniform(sd, 1, salt, first) < probability * 0.9)
        .expect("a seed that rolls on day 1")
}

fn oil(material: &str, kg: f64) -> Lot {
    Lot::new(
        material,
        "test",
        vec![Component::Matrix {
            record: material.into(),
            mass_kg: kg,
            mass_fractions: BTreeMap::from([("C".to_owned(), 0.85), ("H".to_owned(), 0.15)]),
        }],
    )
}

fn refinery_fire_day() -> String {
    let ex = ExplosivesSettings::bundled().unwrap();
    let naphtha_kg = 100_000.0;
    let lamp_kg = 150_000.0;
    // The stock is far above the reference: the factor is at its cap.
    let probability = (ex.accidents.refinery_base_daily_probability
        * ex.accidents.refinery_max_stock_factor)
        .min(0.95);
    let seed = fire_seed(0x4143_4944_3265_0201, probability);
    let mut s = site(seed);
    let at = s.industry.site_candidates(&s.region).unwrap()[0].1;
    let refinery = s
        .industry
        .build_refinery_in(
            &s.region,
            at,
            2_000_000,
            &RefineryInput {
                source: CrudeSource::Tank(1),
                cuts: vec![works::Cut::Naphtha, works::Cut::Kerosene, works::Cut::Heavy],
                naphtha_blend_percent: 0,
                burn_naphtha: false,
                press_wax: false,
                recover_acid: false,
                cracking: false,
            },
            &mut s.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    assert_eq!(refinery, works::WORKS_ID_BASE + 1);
    s.industry
        .receive_works_item(works::NAPHTHA, &oil(NAPHTHA_MATERIAL, naphtha_kg))
        .unwrap();
    s.industry
        .receive_works_item(works::LAMP_OIL, &oil(LAMP_MATERIAL, lamp_kg))
        .unwrap();

    let report = s
        .industry
        .advance_day(&mut s.region, &mut s.economy)
        .unwrap();

    assert_eq!(report.incidents.len(), 1, "{:?}", report.incidents);
    let inc = &report.incidents[0];
    assert_eq!(inc.kind, IncidentKind::Refinery);
    // Both oils lose the same share; the burnt and the spilled are recorded.
    let left_naphtha = s.industry.works_item_kg(works::NAPHTHA).unwrap();
    let left_lamp = s.industry.works_item_kg(works::LAMP_OIL).unwrap();
    let lost = naphtha_kg - left_naphtha + lamp_kg - left_lamp;
    assert!((inc.lost_kg - lost).abs() < 1e-6, "{} {lost}", inc.lost_kg);
    assert!((left_naphtha / naphtha_kg - left_lamp / lamp_kg).abs() < 1e-9);
    assert!(inc.air_emitted_kg > 0.0 && inc.land_emitted_kg > 0.0);
    // The spill of each material stays in the record.
    let spilled: Vec<_> = s
        .industry
        .works_released()
        .values()
        .filter(|r| r.port == "refinery-fire-spill")
        .collect();
    assert_eq!(spilled.len(), 2);
    let spilled_kg: f64 = spilled
        .iter()
        .map(|r| {
            r.lot
                .mass_kg(&chemifacta_core::element::ElementTable::builtin().unwrap())
                .unwrap()
        })
        .sum();
    assert!((spilled_kg - inc.land_emitted_kg).abs() < 1e-6);
    let a = s.industry.works_audit().unwrap();
    assert!(a.balanced, "{a:?}");
    let a = s.industry.conservation_audit(&s.region).unwrap();
    assert!(a.balanced, "{a:?}");
    format!(
        "{}{}",
        serde_json::to_string(&s.industry).unwrap(),
        serde_json::to_string(&s.economy).unwrap()
    )
}

#[test]
fn a_refinery_fire_with_naphtha_and_lamp_oil_burns_each_and_the_day_goes_on() {
    // The same start gives the same day.
    assert_eq!(refinery_fire_day(), refinery_fire_day());
}

/// A magazine holding both black powder and dynamite has an accident.
#[test]
fn a_magazine_accident_with_both_explosives_releases_each() {
    let ex = ExplosivesSettings::bundled().unwrap();
    let seed = fire_seed(
        0x4143_4944_3265_0101,
        ex.accidents.magazine_base_daily_probability,
    );
    let mut s = site(seed);
    let input = MagazineInput {
        size: MagazineSize::Standard,
        masonry: true,
        lightning_conductor: false,
        earth_mound: false,
        separate_storage: false,
    };
    let at = magazine_site(&s, input);
    let magazine = s
        .industry
        .build_magazine_in(&s.region, at, input, &mut s.economy, LedgerRegion::HOME)
        .unwrap();
    assert_eq!(magazine, works::WORKS_ID_BASE + 1);
    for (item, kind) in [
        (works::BLACK_POWDER, ExplosiveKind::BlackPowder),
        (works::DYNAMITE, ExplosiveKind::Dynamite),
    ] {
        s.industry
            .receive_works_item(item, &kind.lot(200.0))
            .unwrap();
    }

    let report = s
        .industry
        .advance_day(&mut s.region, &mut s.economy)
        .unwrap();

    assert_eq!(report.incidents.len(), 1, "{:?}", report.incidents);
    let inc = &report.incidents[0];
    assert_eq!(inc.kind, IncidentKind::Magazine);
    let left = s.industry.works_item_kg(works::BLACK_POWDER).unwrap()
        + s.industry.works_item_kg(works::DYNAMITE).unwrap();
    assert!((inc.lost_kg - (400.0 - left)).abs() < 1e-9);
    assert!((inc.air_emitted_kg + inc.land_emitted_kg - inc.lost_kg).abs() < 1e-9);
    for port in ["magazine-accident-air", "magazine-accident-land"] {
        let records: Vec<_> = s
            .industry
            .works_released()
            .values()
            .filter(|r| r.port == port)
            .collect();
        assert_eq!(records.len(), 2, "{port}");
    }
    let a = s.industry.works_audit().unwrap();
    assert!(a.balanced, "{a:?}");
}

fn magazine_site(s: &Site, input: MagazineInput) -> Position {
    let city = s.region.truth().cities()[0].position;
    let mut last = None;
    for dz in -40_i64..=40 {
        for dx in -40_i64..=40 {
            let x = i64::from(city.x_m) + dx * 250;
            let z = i64::from(city.z_m) + dz * 250;
            if x < 0 || z < 0 {
                continue;
            }
            let at = Position {
                x_m: x as u32,
                z_m: z as u32,
            };
            match s.industry.quote_magazine(&s.region, &s.economy, at, input) {
                Ok(_) => return at,
                Err(e) => last = Some(e),
            }
        }
    }
    panic!("no magazine site: {last:?}");
}
