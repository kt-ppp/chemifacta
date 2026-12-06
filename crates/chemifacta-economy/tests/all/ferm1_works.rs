//! FERM1-2 economy tests: the fermentation works' sizes, settings and
//! safeguards, the ethanol stock fire (ACID2e's mechanism), the shipping
//! inspection that refuses wood spirit, and the crop supply.
use chemifacta_core::fermentation::{
    ACETIC_ACID_RECORD, ETHANOL_RECORD, METHANOL_RECORD, Strain,
    works::{DistillBase, DistillSetting, SPIRIT_ITEM, Saccharify, VinegarSetting},
};
use chemifacta_core::metallurgy::lot::{Component, Lot};
use chemifacta_economy::{
    CROP_GRAIN, Economy, LedgerCategory, LedgerRegion,
    regional::{
        RegionalError, RegionalIndustry,
        works::{
            self, FermState, FermWorksSettings, IncidentKind, PreMethod, WorksKind, WorksReason,
            WorksRefusal, explosives::daily_uniform,
        },
    },
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_world::{Position, Region};

fn surveyed_region(seed: u64) -> Region {
    let mut region = Region::generate(seed).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    region
}

fn rich_economy() -> Economy {
    let mut economy = Economy::new(93).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "FERM1-2 test capital")
        .unwrap();
    economy
}

fn refused(error: &RegionalError, why: WorksRefusal) -> bool {
    matches!(error, RegionalError::Works(r) if *r == why)
}

fn mash() -> DistillSetting {
    DistillSetting {
        base: DistillBase::Grain,
        saccharify: Saccharify::Acid,
        strain: Strain::Brewing1,
    }
}

fn spirit_lot(ethanol_kg: f64, methanol_kg: f64) -> Lot {
    let mut components = vec![Component::Chemical {
        record: ETHANOL_RECORD.into(),
        formula: "C2H6O".into(),
        phase: "l".into(),
        mol: ethanol_kg / 0.046_068,
    }];
    if methanol_kg > 0.0 {
        components.push(Component::Chemical {
            record: METHANOL_RECORD.into(),
            formula: "CH4O".into(),
            phase: "l".into(),
            mol: methanol_kg / 0.032_042,
        });
    }
    Lot::new(SPIRIT_ITEM, "test", components)
}

fn land(industry: &RegionalIndustry) -> Position {
    industry
        .site_candidates(&surveyed_region(0x4645_524d))
        .map(|c| c[0].1)
        .unwrap()
}

struct Site {
    region: Region,
    industry: RegionalIndustry,
    economy: Economy,
    at: Position,
}

fn site(seed: u64) -> Site {
    let mut region = surveyed_region(seed);
    let industry = RegionalIndustry::new(&mut region).unwrap();
    let at = industry.site_candidates(&region).unwrap()[0].1;
    Site {
        region,
        industry,
        economy: rich_economy(),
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
    fn audit(&self) {
        let a = self.industry.works_audit().unwrap();
        assert!(a.balanced, "works audit failed: {a:?}");
    }
}

#[test]
fn sizes_and_settings_are_checked() {
    let _ = land;
    let mut s = site(0x4645_5231);
    let settings = FermWorksSettings::bundled().unwrap();
    let pre = FermState::pre(PreMethod::Malting);
    let size = &settings.starch_sugar_works.size;
    for grams in [size.min_grams_per_day - 1, size.max_grams_per_day + 1] {
        let e = s
            .industry
            .quote_ferm_works(&s.economy, WorksKind::StarchSugarWorks, s.at, grams, pre)
            .unwrap_err();
        assert!(refused(&e, WorksRefusal::InvalidFermRate), "{e:?}");
    }
    // A pre-treatment setting does not suit a distillery.
    let e = s
        .industry
        .quote_ferm_works(
            &s.economy,
            WorksKind::AlcoholDistillery,
            s.at,
            settings.alcohol_distillery.size.default_grams_per_day,
            pre,
        )
        .unwrap_err();
    assert!(refused(&e, WorksRefusal::InvalidFermWorks), "{e:?}");
    // Safeguards belong to the distillery alone.
    let still = s.build(
        WorksKind::AlcoholDistillery,
        settings.alcohol_distillery.size.default_grams_per_day,
        FermState::distillery(mash()),
    );
    let vinegar = s.build(
        WorksKind::VinegarWorks,
        settings.vinegar_works.size.default_grams_per_day,
        FermState::vinegar(VinegarSetting {
            strain: chemifacta_core::fermentation::AceticStrain::SlowCask,
            method: chemifacta_core::fermentation::AceticMethod::Cask,
        }),
    );
    let e = s
        .industry
        .add_distillery_bund(vinegar, &mut s.economy, LedgerRegion::HOME)
        .unwrap_err();
    assert!(refused(&e, WorksRefusal::InvalidFermSafeguard), "{e:?}");
    let silver = s.economy.funds();
    let bund = s
        .industry
        .add_distillery_bund(still, &mut s.economy, LedgerRegion::HOME)
        .unwrap();
    assert!(bund > 0 && s.economy.funds() == silver - bund);
    let e = s
        .industry
        .add_distillery_bund(still, &mut s.economy, LedgerRegion::HOME)
        .unwrap_err();
    assert!(refused(&e, WorksRefusal::InvalidFermSafeguard), "{e:?}");
    // A new setting keeps the safeguards.
    s.industry
        .set_ferm_works(
            still,
            FermState::distillery(DistillSetting {
                strain: Strain::Brewing2Cold,
                ..mash()
            }),
        )
        .unwrap();
    assert!(s.industry.works()[&still].ferm.unwrap().bund);
    // The ethanol and pressed yeast markets start with the first distillery.
    assert!(
        s.economy
            .ware_market_started(chemifacta_economy::Ware::Ethanol)
    );
    assert!(
        s.economy
            .ware_market_started(chemifacta_economy::Ware::PressedYeast)
    );
    assert!(
        s.economy
            .ware_market_started(chemifacta_economy::Ware::AceticAcid)
    );
}

/// A distillery holding strong spirit has a fire on a day the seed rolls it:
/// the stock burns in part, the works stops damaged, the day conserves; a
/// distillery with the bund loses less.
#[test]
fn a_distillery_with_strong_ethanol_can_burn() {
    let s0 = FermWorksSettings::bundled().unwrap();
    let ex = chemifacta_economy::regional::works::ExplosivesSettings::bundled().unwrap();
    // 250 t of spirit: factor 5 of the refinery's reference stock.
    let stock_kg = 250_000.0;
    let probability = (ex.accidents.refinery_base_daily_probability * 5.0).min(0.95);
    let first = works::WORKS_ID_BASE + 1;
    let seed = (1_u64..400_000)
        .find(|&sd| daily_uniform(sd, 1, 0x4645_524d_3102_0001, first) < probability * 0.9)
        .expect("a seed that rolls a fire on day 1");
    let mut s = site(seed);
    let still = s.build(
        WorksKind::AlcoholDistillery,
        s0.alcohol_distillery.size.default_grams_per_day,
        FermState::distillery(mash()),
    );
    assert_eq!(still, first);
    s.industry
        .receive_works_item(works::ETHANOL, &spirit_lot(stock_kg, 0.0))
        .unwrap();
    assert!(s.industry.strong_ethanol_kg().unwrap() > 249_000.0);
    let report = s
        .industry
        .advance_day(&mut s.region, &mut s.economy)
        .unwrap();
    assert_eq!(report.incidents.len(), 1, "{:?}", report.incidents);
    let inc = &report.incidents[0];
    assert_eq!(inc.kind, IncidentKind::Distillery);
    assert_eq!(inc.facility_id, still);
    assert!(inc.lost_kg > 0.0 && inc.air_emitted_kg > 0.0 && inc.land_emitted_kg > 0.0);
    assert!(s.industry.works()[&still].reason == Some(WorksReason::Damaged));
    assert!(s.industry.strong_ethanol_kg().unwrap() < stock_kg);
    s.audit();
    let a = s.industry.conservation_audit(&s.region).unwrap();
    assert!(a.balanced, "{a:?}");
}

/// Weak spirit (a beer) is not a fire object; wood spirit in the stock refuses
/// the shipping inspection and the vinegar works.
#[test]
fn wood_spirit_in_the_stock_is_refused_and_weak_spirit_does_not_burn() {
    let mut s = site(0x4645_5233);
    s.build(
        WorksKind::AlcoholDistillery,
        FermWorksSettings::bundled()
            .unwrap()
            .alcohol_distillery
            .size
            .default_grams_per_day,
        FermState::distillery(mash()),
    );
    // 10 wt% ethanol in water is no fire stock (BM503).
    let mut weak = spirit_lot(1_000.0, 0.0);
    weak.components.push(Component::Chemical {
        record: "substance.water".into(),
        formula: "H2O".into(),
        phase: "l".into(),
        mol: 9_000.0 / 0.018_015,
    });
    s.industry
        .receive_works_item(works::ETHANOL, &weak)
        .unwrap();
    assert_eq!(s.industry.strong_ethanol_kg().unwrap(), 0.0);
    s.industry.inspect_ethanol_stock().unwrap();
    // Wood spirit above the limit: refused.
    let tainted = spirit_lot(0.0, 5.0);
    s.industry
        .receive_works_item(works::ETHANOL, &tainted)
        .unwrap();
    let e = s.industry.inspect_ethanol_stock().unwrap_err();
    assert!(refused(&e, WorksRefusal::MethanolInSpirit), "{e:?}");
    // The vinegar works will not take it.
    let vinegar = s.build(
        WorksKind::VinegarWorks,
        200_000,
        FermState::vinegar(VinegarSetting {
            strain: chemifacta_core::fermentation::AceticStrain::FastTower,
            method: chemifacta_core::fermentation::AceticMethod::Tower,
        }),
    );
    s.industry
        .advance_day(&mut s.region, &mut s.economy)
        .unwrap();
    assert_eq!(
        s.industry.works()[&vinegar].reason,
        Some(WorksReason::MethanolInSpirit)
    );
    s.audit();
    let _ = ACETIC_ACID_RECORD;
}

/// The crop supply: a standing order buys by the region's climate, up to the
/// day's cap, and the crop arrives as a delivery to the region's city.
#[test]
fn the_crop_order_buys_within_the_cap() {
    let mut economy = rich_economy();
    economy
        .set_crop_order(1, CROP_GRAIN, 1_000.0, "humid")
        .unwrap();
    let view = economy.crop_supply_view(1, Some("humid")).unwrap().unwrap();
    let grain = view.crops.iter().find(|c| c.crop == CROP_GRAIN).unwrap();
    assert!(grain.daily_cap_kg > 0.0 && grain.price_silver_per_kg > 0.0);
    assert!((grain.order_kg_per_day - 1_000.0).abs() < 1e-9);
    assert!(
        economy
            .set_crop_order(1, CROP_GRAIN, -1.0, "humid")
            .is_err()
    );
}

/// FERM2-3: a solvent works holding a great stock of ether has a fire on a
/// day the seed rolls it (the ether weighs `ETHER_FIRE_WEIGHT` times the
/// ethanol); the day conserves, and a solvent works with no ether has none.
#[test]
fn a_solvent_works_with_ether_can_burn() {
    use chemifacta_core::pharma::works::SolventMake;
    let s0 = FermWorksSettings::bundled().unwrap();
    let ex = chemifacta_economy::regional::works::ExplosivesSettings::bundled().unwrap();
    let ether_kg = 25_000.0; // factor 5 at ten times the ethanol's weight
    let probability = (ex.accidents.refinery_base_daily_probability * 5.0).min(0.95);
    let first = works::WORKS_ID_BASE + 1;
    let seed = (1_u64..400_000)
        .find(|&sd| daily_uniform(sd, 1, 0x4645_524d_3102_0001, first) < probability * 0.9)
        .expect("a seed that rolls a fire on day 1");
    let mut s = site(seed);
    let works_id = s.build(
        WorksKind::SolventWorks,
        s0.solvent_works.size.min_grams_per_day,
        FermState::solvent(SolventMake::Ether),
    );
    assert_eq!(works_id, first);
    let lot = Lot::new(
        "material.ether",
        "test",
        vec![Component::Chemical {
            record: chemifacta_core::pharma::ETHER.into(),
            formula: "C4H10O".into(),
            phase: "l".into(),
            mol: ether_kg / 0.074_12,
        }],
    );
    s.industry.receive_works_item(works::ETHER, &lot).unwrap();
    let report = s
        .industry
        .advance_day(&mut s.region, &mut s.economy)
        .unwrap();
    assert_eq!(report.incidents.len(), 1, "{:?}", report.incidents);
    let inc = &report.incidents[0];
    assert_eq!(inc.kind, IncidentKind::SolventWorks);
    assert_eq!(inc.facility_id, works_id);
    assert!(inc.lost_kg > 0.0);
    assert!(s.industry.works()[&works_id].reason == Some(WorksReason::Damaged));
    s.audit();
    let a = s.industry.conservation_audit(&s.region).unwrap();
    assert!(a.balanced, "{a:?}");
}
