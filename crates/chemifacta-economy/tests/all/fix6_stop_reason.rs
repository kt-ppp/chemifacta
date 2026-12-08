//! FIX6 (docs/process/FIX6.md): the FERM1, resin and ADV1 works with their feeds on hand and
//! no coal say they lack fuel, whatever smaller day the search tried last. The works are of
//! the smallest size, so the search goes down to a day of 1 g.
use chemifacta_core::{
    anode,
    fermentation::{
        Strain,
        works::{self as ferm, DistillBase, DistillSetting, Saccharify},
    },
    metallurgy::lot::{Component, Lot},
    power::Engine,
    resin::{self, works as plant},
};
use chemifacta_economy::{
    CROP_GRAIN, CROP_ROOT, CROP_TUBER, Economy, LedgerCategory, LedgerRegion,
    regional::{
        RegionalIndustry,
        works::{
            self, AdvMake, FermState, FermWorksSettings, PhenolicSetting, PreMethod, ResinState,
            ResinWorksSettings, WorksKind, WorksReason,
        },
    },
};
use chemifacta_environment::{Chemical, Micrograms, Phase, Stock};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_world::{Position, Region};

struct Site {
    region: Region,
    industry: RegionalIndustry,
    economy: Economy,
    at: Position,
}

/// A site with water, funds and no coal at all.
fn site() -> Site {
    let mut region = Region::generate(0x4348_454d).unwrap();
    for r in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(r.clone()).unwrap();
    }
    let industry = RegionalIndustry::new(&mut region).unwrap();
    let mut economy = Economy::new(94).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "FIX6 test capital")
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
    Site {
        region,
        industry,
        economy,
        at,
    }
}

impl Site {
    fn ferm(&mut self, kind: WorksKind, state: FermState) -> u64 {
        let grams = FermWorksSettings::bundled()
            .unwrap()
            .plant(kind)
            .unwrap()
            .size
            .min_grams_per_day;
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
    fn resin(&mut self, kind: WorksKind, phenolic: Option<PhenolicSetting>) -> u64 {
        let grams = ResinWorksSettings::bundled()
            .unwrap()
            .plant(kind)
            .unwrap()
            .size
            .min_grams_per_day;
        self.industry
            .build_resin_works_in(
                &self.region,
                kind,
                self.at,
                grams,
                ResinState { phenolic },
                &mut self.economy,
                LedgerRegion::HOME,
            )
            .unwrap()
    }
    fn give(&mut self, item: &str, lot: Lot) {
        self.industry.receive_works_item(item, &lot).unwrap();
    }
    fn mine_lot(&mut self, key: &str, formula: &str, lot: Lot, kg: f64) {
        let stock = Stock::new([(
            Chemical::new(formula, Phase::Solid).unwrap(),
            Micrograms((kg * 1e9) as u128),
        )])
        .unwrap();
        self.industry
            .receive_interregion_lot(2, key, &stock, &lot)
            .unwrap();
    }
    fn reason_after_a_day(&mut self, id: u64) -> Option<WorksReason> {
        self.industry
            .advance_day(&mut self.region, &mut self.economy)
            .unwrap();
        let a = self.industry.works_audit().unwrap();
        assert!(a.balanced, "works audit failed: {a:?}");
        self.industry.works()[&id].reason
    }
}

fn chem(record: &str, formula: &str, phase: &str, kg: f64, molar: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol: kg / molar,
    }
}

fn matrix(record: &str, kg: f64, fractions: &[(&str, f64)]) -> Lot {
    one(
        record,
        Component::Matrix {
            record: record.into(),
            mass_kg: kg,
            mass_fractions: fractions.iter().map(|(k, x)| ((*k).into(), *x)).collect(),
        },
    )
}

fn one(material: &str, component: Component) -> Lot {
    Lot::new(material, "fix6", vec![component])
}

#[test]
fn a_distillery_or_sugar_works_without_coal_asks_for_coal() {
    let mash = |base, saccharify| {
        FermState::distillery(DistillSetting {
            base,
            saccharify,
            strain: Strain::Brewing1,
        })
    };
    let mut seen = Vec::new();
    for (kind, crop, state) in [
        (
            WorksKind::AlcoholDistillery,
            CROP_GRAIN,
            mash(DistillBase::Grain, Saccharify::Malt),
        ),
        (
            WorksKind::AlcoholDistillery,
            CROP_GRAIN,
            mash(DistillBase::Grain, Saccharify::Acid),
        ),
        (
            WorksKind::StarchSugarWorks,
            CROP_GRAIN,
            FermState::pre(PreMethod::Malting),
        ),
        (
            WorksKind::StarchSugarWorks,
            CROP_ROOT,
            FermState::pre(PreMethod::SugarPress),
        ),
        (
            WorksKind::StarchSugarWorks,
            CROP_TUBER,
            FermState::pre(PreMethod::StarchExtraction),
        ),
    ] {
        // Less than a day's crop on hand, and far more than a day's.
        for micrograms in [20_000_000_000, 100_000_000_000_000] {
            let mut s = site();
            let id = s.ferm(kind, state);
            s.industry.receive_crop(crop, micrograms, 0).unwrap();
            let t = chemifacta_core::fermentation::Tables::builtin().unwrap();
            let malt = ferm::malt_works_lot(100_000.0, "fix6", &t).unwrap();
            s.give(works::MALT, malt);
            seen.push((state, micrograms, s.reason_after_a_day(id)));
        }
    }
    for (state, micrograms, reason) in &seen {
        assert_eq!(
            *reason,
            Some(WorksReason::NoFuel),
            "{state:?} {micrograms} ug: {seen:#?}"
        );
    }
}

#[test]
fn a_resin_works_without_coal_does_not_ask_for_its_feed() {
    let t = resin::Tables::builtin().unwrap();
    let oil = |record: &str, kg: f64| {
        let lot = resin::coal_tar_oil_lot(kg, "fix6", &t).unwrap();
        plant::organic_to_works_lot(&lot, record, "fix6", &t).unwrap()
    };
    let hexa = Some(PhenolicSetting {
        method: plant::PhenolicMethod::NovolakHexa,
        filled: false,
    });
    let resol = Some(PhenolicSetting {
        method: plant::PhenolicMethod::Resol,
        filled: false,
    });
    let benzene = resin::benzene_lot(100_000.0, "fix6", &t).unwrap();
    for (kind, phenolic) in [
        (WorksKind::FormalinWorks, None),
        (WorksKind::TarPhenolWorks, None),
        (WorksKind::SyntheticPhenolWorks, None),
        (WorksKind::PhenolicResinWorks, resol),
        (WorksKind::PhenolicResinWorks, hexa),
        (WorksKind::CaseinPlasticWorks, None),
    ] {
        let mut s = site();
        let id = s.resin(kind, phenolic);
        s.give(
            works::METHANOL,
            plant::methanol_works_lot(100_000.0, "fix6", &t).unwrap(),
        );
        s.give(
            works::FORMALIN,
            plant::formalin_works_lot(100_000.0, "fix6", &t).unwrap(),
        );
        s.give(
            works::PHENOL,
            plant::phenol_works_lot(100_000.0, "fix6", &t).unwrap(),
        );
        s.give(
            works::TAR_MIDDLE_OIL,
            oil(resin::COAL_TAR_OIL_RECORD, 100_000.0),
        );
        s.give(
            works::TAR_LIGHT_OIL,
            plant::organic_to_works_lot(&benzene, "material.tar_light_oil", "fix6", &t).unwrap(),
        );
        s.give(
            works::LIQUID_AMMONIA,
            one(
                "material.liquid_ammonia",
                chem("species.legacy_035", "NH3", "l", 10_000.0, 0.017_031),
            ),
        );
        s.industry
            .receive_skim_milk(100_000_000_000_000, 0)
            .unwrap();
        let reason = s.reason_after_a_day(id);
        // A works that needs no coal runs; the others are short of it.
        assert!(
            matches!(reason, None | Some(WorksReason::NoFuel)),
            "{kind:?} {phenolic:?}: {reason:?}"
        );
    }
}

#[test]
fn an_adv1_works_without_coal_does_not_ask_for_its_feed() {
    for (kind, make) in [
        (WorksKind::AccumulatorWorks, AdvMake::Accumulator),
        (WorksKind::PhotoWorks, AdvMake::PhotoPaper),
        (WorksKind::SiliconFurnaceWorks, AdvMake::SiliconMetal),
        (WorksKind::SiliconFurnaceWorks, AdvMake::SiliconCarbide),
        (WorksKind::ChlorosilaneWorks, AdvMake::ChlorosilaneHcl),
        (WorksKind::ChlorosilaneWorks, AdvMake::ChlorosilaneChlorine),
        (WorksKind::AnodeWorks, AdvMake::AnodePetroleumCoke),
        (WorksKind::FluorideWorks, AdvMake::Cryolite),
        (WorksKind::FluorideWorks, AdvMake::AluminiumFluoride),
        (WorksKind::AluminiumWorks, AdvMake::Aluminium),
    ] {
        let mut s = site();
        // The furnaces' and the potline's power house has no coal either.
        s.industry
            .build_power_house_in(
                &s.region,
                s.at,
                works::PowerHouseInput {
                    engine: Engine::Compound,
                    rated_kw: 150,
                    fuel: works::KilnFuel::Coal,
                },
                &mut s.economy,
                LedgerRegion::HOME,
            )
            .unwrap();
        let id = s.ferm(kind, FermState::adv(make));
        for (item, material, record, formula, phase, molar) in [
            (
                works::LEAD_BULLION,
                "material.lead",
                "substance.lead",
                "Pb",
                "s",
                0.2072,
            ),
            (
                works::LITHARGE,
                "material.litharge",
                "substance.lead_oxide",
                "PbO",
                "s",
                0.2232,
            ),
            (
                works::SILVER_BULLION,
                "material.silver",
                "substance.silver",
                "Ag",
                "s",
                0.10787,
            ),
            (
                works::SILICON_METAL,
                "material.silicon",
                "substance.silicon",
                "Si",
                "s",
                0.028_085,
            ),
            (
                works::COKE,
                "material.coke",
                "species.legacy_056",
                "C",
                "s",
                0.012011,
            ),
        ] {
            s.give(
                item,
                one(material, chem(record, formula, phase, 5_000.0, molar)),
            );
        }
        for (item, material, record, formula, molar) in [
            (
                works::NITRIC_ACID,
                "material.nitric_acid",
                "substance.nitric_acid",
                "HNO3",
                0.06301,
            ),
            (
                works::HYDROCHLORIC_ACID,
                "material.hydrochloric_acid",
                "species.legacy_048",
                "HCl",
                0.03646,
            ),
        ] {
            let phase = if formula == "HCl" { "aq" } else { "l" };
            s.give(
                item,
                Lot::new(
                    material,
                    "fix6",
                    vec![
                        chem(record, formula, phase, 3_000.0, molar),
                        chem("species.legacy_001", "H2O", "l", 5_000.0, 0.018015),
                    ],
                ),
            );
        }
        s.give(
            works::PETROLEUM_COKE,
            matrix(anode::PETROLEUM_COKE, 5_000.0, &[("C", 0.95), ("H", 0.05)]),
        );
        let binder = [
            ("C", 0.915),
            ("H", 0.047),
            ("O", 0.022),
            ("N", 0.010),
            ("S", 0.006),
        ];
        s.give(works::PITCH, matrix(anode::PITCH, 5_000.0, &binder));
        s.mine_lot(
            "fix6-sand",
            "SiO2",
            one(
                works::SAND_MATERIAL,
                chem("substance.quartz", "SiO2", "s", 100_000.0, 0.060_084_3),
            ),
            100_000.0,
        );
        let reason = s.reason_after_a_day(id);
        // The furnaces and the potline stop for power before any day is sized.
        assert!(
            matches!(
                reason,
                None | Some(WorksReason::NoFuel | WorksReason::NoPower)
            ),
            "{make:?}: {reason:?}"
        );
    }
}
