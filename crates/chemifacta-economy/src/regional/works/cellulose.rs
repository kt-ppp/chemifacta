//! POLY1d-2 (docs/design/pet1-petroleum-polymers.md 「POLY1d の方針」,
//! docs/process/POLY1d.md Q1-Q8 Option A, docs/core/POLY1d-1.md): the four works
//! of the regenerated-cellulose chain, run by `chemifacta_core::cellulose::works`.
//!
//! - **Pulp mill**: wood of the warehouse (broadleaf or conifer by its sample)
//!   cooked by `Sulfite` (sulfur + limestone) or `Soda` (NaOH with 90% black-liquor
//!   alkali recovery), optionally bleached & hot-alkali purified to `dissolving_pulp`.
//! - **Carbon disulfide works**: charcoal + sulfur by `Retort` (coal-fired) or
//!   `ElectricFurnace` (cell DC power from `PowerPool`), with ACID2e safety
//!   safeguards (`water_seal_tank`, `ventilation_isolation`, `lightning_conductor`).
//! - **Viscose works**: `dissolving_pulp` + `carbon_disulfide` -> `rayon_fiber`
//!   or `cellophane` (with glycerin bath), taking warehouse chemicals first.
//! - **Cuprammonium works**: `dissolving_pulp` -> `rayon_fiber` without CS2,
//!   copper & ammonia recovery controlled strictly by equipment (`extra_recovery_vats`)
//!   and operating temperature (`wash_temp_c`), never by research locks.

use super::power_house::{PowerPool, SupplyPart, terrain_cell};
use super::refining::PlantSizeSettings;
use super::resin::{CAUSTIC_SODA_REAGENT, SLAKED_LIME, SODA_ASH, SULFURIC_ACID};
use super::resin_own::{
    AMMONIA_REAGENT, BLEACHING_POWDER_REAGENT, GLYCERIN_REAGENT, LIMESTONE_REAGENT, OwnReagents,
    SULFUR_REAGENT,
};
use super::*;
use chemifacta_core::cellulose::{
    Cs2Route, PulpMethod, Tables,
    works::{
        self as plant, Cs2WorksBatch, CuprammoniumWorksBatch, PulpMillBatch, ViscoseProduct,
        ViscoseWorksBatch,
    },
};

const HEAT_TRACE_J: f64 = 1e-3;
pub const ZNSO4_REAGENT: &str = "znso4";
pub const NA2S_REAGENT: &str = "na2s";
pub const GLUCOSE_REAGENT: &str = "glucose";
pub const CUSO4_REAGENT: &str = "cuso4_5h2o";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PulpMillPlant {
    pub min_grams_per_day: u64,
    pub max_grams_per_day: u64,
    pub default_grams_per_day: u64,
    pub min_crew: u64,
    pub t_per_person_day: f64,
    pub construction_silver_per_t_per_day: u64,
    pub water_kg_per_kg_unbleached: f64,
    pub water_kg_per_kg_dissolving: f64,
}

impl PulpMillPlant {
    pub fn size(&self) -> PlantSizeSettings {
        PlantSizeSettings {
            min_grams_per_day: self.min_grams_per_day,
            max_grams_per_day: self.max_grams_per_day,
            default_grams_per_day: self.default_grams_per_day,
            min_crew: self.min_crew,
            t_per_person_day: self.t_per_person_day,
            construction_silver_per_t_per_day: self.construction_silver_per_t_per_day,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cs2Plant {
    pub min_grams_per_day: u64,
    pub max_grams_per_day: u64,
    pub default_grams_per_day: u64,
    pub min_crew: u64,
    pub t_per_person_day: f64,
    pub construction_silver_per_t_per_day: u64,
    pub electric_construction_silver_per_t_per_day: u64,
    pub water_kg_per_kg: f64,
}

impl Cs2Plant {
    pub fn size(&self, route: Cs2Route) -> PlantSizeSettings {
        PlantSizeSettings {
            min_grams_per_day: self.min_grams_per_day,
            max_grams_per_day: self.max_grams_per_day,
            default_grams_per_day: self.default_grams_per_day,
            min_crew: self.min_crew,
            t_per_person_day: self.t_per_person_day,
            construction_silver_per_t_per_day: match route {
                Cs2Route::Retort => self.construction_silver_per_t_per_day,
                Cs2Route::ElectricFurnace => self.electric_construction_silver_per_t_per_day,
            },
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViscosePlant {
    pub min_grams_per_day: u64,
    pub max_grams_per_day: u64,
    pub default_grams_per_day: u64,
    pub min_crew: u64,
    pub t_per_person_day: f64,
    pub construction_silver_per_t_per_day: u64,
    pub water_kg_per_kg: f64,
}

impl ViscosePlant {
    pub fn size(&self) -> PlantSizeSettings {
        PlantSizeSettings {
            min_grams_per_day: self.min_grams_per_day,
            max_grams_per_day: self.max_grams_per_day,
            default_grams_per_day: self.default_grams_per_day,
            min_crew: self.min_crew,
            t_per_person_day: self.t_per_person_day,
            construction_silver_per_t_per_day: self.construction_silver_per_t_per_day,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CuprammoniumPlant {
    pub min_grams_per_day: u64,
    pub max_grams_per_day: u64,
    pub default_grams_per_day: u64,
    pub min_crew: u64,
    pub t_per_person_day: f64,
    pub construction_silver_per_t_per_day: u64,
    pub extra_vat_construction_silver_per_t_per_day: u64,
    pub water_kg_per_kg: f64,
}

impl CuprammoniumPlant {
    pub fn size(&self, extra_vats: bool) -> PlantSizeSettings {
        let per_t = if extra_vats {
            self.construction_silver_per_t_per_day
                .saturating_add(self.extra_vat_construction_silver_per_t_per_day)
        } else {
            self.construction_silver_per_t_per_day
        };
        PlantSizeSettings {
            min_grams_per_day: self.min_grams_per_day,
            max_grams_per_day: self.max_grams_per_day,
            default_grams_per_day: self.default_grams_per_day,
            min_crew: self.min_crew,
            t_per_person_day: self.t_per_person_day,
            construction_silver_per_t_per_day: per_t,
        }
    }

    pub fn extra_vat_silver(&self, grams_per_day: u64) -> Result<u64> {
        charge_value(
            grams_per_day as f64 / 1_000_000.0
                * self.extra_vat_construction_silver_per_t_per_day as f64,
        )
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CelluloseMerchantSettings {
    pub sulfuric_acid_silver_per_kg: f64,
    pub soda_ash_silver_per_kg: f64,
    pub caustic_soda_silver_per_kg: f64,
    pub slaked_lime_silver_per_kg: f64,
    pub sulfur_silver_per_kg: f64,
    pub limestone_silver_per_kg: f64,
    pub bleaching_powder_silver_per_kg: f64,
    pub znso4_silver_per_kg: f64,
    pub na2s_silver_per_kg: f64,
    pub glucose_silver_per_kg: f64,
    pub glycerin_silver_per_kg: f64,
    pub cuso4_5h2o_silver_per_kg: f64,
    pub ammonia_silver_per_kg: f64,
    pub acid_solution_wt_fraction: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cs2SafetySettings {
    pub water_seal_tank_silver: u64,
    pub ventilation_isolation_silver: u64,
    pub lightning_conductor_silver: u64,
    pub base_daily_probability: f64,
    pub reference_stock_kg: f64,
    pub max_stock_factor: f64,
    pub water_seal_prob_factor: f64,
    pub ventilation_prob_factor: f64,
    pub lightning_prob_factor: f64,
    pub minor_share_protected: f64,
    pub minor_share_plain: f64,
    pub loss_share_protected: f64,
    pub loss_share_plain: f64,
    pub burn_share_fire: f64,
    pub burn_share_leak: f64,
    pub spread_m_unprotected: u32,
    pub spread_m_protected: u32,
    pub city_radius_m: u32,
    pub city_compensation_base_silver: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CelluloseLocationSettings {
    pub water_treatment_silver_per_t: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CelluloseWorksSettings {
    schema_version: u32,
    classification: String,
    pub pulp_mill: PulpMillPlant,
    pub cs2_works: Cs2Plant,
    pub viscose_works: ViscosePlant,
    pub cuprammonium_works: CuprammoniumPlant,
    pub merchant: CelluloseMerchantSettings,
    pub cs2_safety: Cs2SafetySettings,
    pub location_study: CelluloseLocationSettings,
}

impl CelluloseWorksSettings {
    pub fn bundled() -> Result<&'static Self> {
        static S: OnceLock<std::result::Result<CelluloseWorksSettings, String>> = OnceLock::new();
        S.get_or_init(|| {
            let s: CelluloseWorksSettings = toml::from_str(include_str!(
                "../../../../../data/economy/cellulose-works.toml"
            ))
            .map_err(|e| e.to_string())?;
            let pos = |x: f64| x.is_finite() && x > 0.0;
            let prob = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
            let m = &s.merchant;
            let cs = &s.cs2_safety;
            if s.schema_version != 1
                || s.classification != "provisional"
                || !s.pulp_mill.size().valid()
                || !s.cs2_works.size(Cs2Route::Retort).valid()
                || !s.cs2_works.size(Cs2Route::ElectricFurnace).valid()
                || !s.viscose_works.size().valid()
                || !s.cuprammonium_works.size(false).valid()
                || !s.cuprammonium_works.size(true).valid()
                || ![
                    s.pulp_mill.water_kg_per_kg_unbleached,
                    s.pulp_mill.water_kg_per_kg_dissolving,
                    s.cs2_works.water_kg_per_kg,
                    s.viscose_works.water_kg_per_kg,
                    s.cuprammonium_works.water_kg_per_kg,
                    m.sulfuric_acid_silver_per_kg,
                    m.soda_ash_silver_per_kg,
                    m.caustic_soda_silver_per_kg,
                    m.slaked_lime_silver_per_kg,
                    m.sulfur_silver_per_kg,
                    m.limestone_silver_per_kg,
                    m.bleaching_powder_silver_per_kg,
                    m.znso4_silver_per_kg,
                    m.na2s_silver_per_kg,
                    m.glucose_silver_per_kg,
                    m.glycerin_silver_per_kg,
                    m.cuso4_5h2o_silver_per_kg,
                    m.ammonia_silver_per_kg,
                    cs.reference_stock_kg,
                    cs.max_stock_factor,
                ]
                .iter()
                .all(|x| pos(*x))
                || !(0.01..1.0).contains(&m.acid_solution_wt_fraction)
                || ![
                    cs.base_daily_probability,
                    cs.water_seal_prob_factor,
                    cs.ventilation_prob_factor,
                    cs.lightning_prob_factor,
                    cs.minor_share_protected,
                    cs.minor_share_plain,
                    cs.loss_share_protected,
                    cs.loss_share_plain,
                    cs.burn_share_fire,
                    cs.burn_share_leak,
                ]
                .iter()
                .all(|x| prob(*x))
                || !s.location_study.water_treatment_silver_per_t.is_finite()
                || s.location_study.water_treatment_silver_per_t < 0.0
            {
                return Err("invalid cellulose works settings".into());
            }
            Ok(s)
        })
        .as_ref()
        .map_err(|e| error(e.clone()))
    }

    pub fn price(&self, reagent: &str) -> f64 {
        let m = &self.merchant;
        match reagent {
            SULFURIC_ACID => m.sulfuric_acid_silver_per_kg,
            SODA_ASH => m.soda_ash_silver_per_kg,
            CAUSTIC_SODA_REAGENT => m.caustic_soda_silver_per_kg,
            SLAKED_LIME => m.slaked_lime_silver_per_kg,
            SULFUR_REAGENT => m.sulfur_silver_per_kg,
            LIMESTONE_REAGENT => m.limestone_silver_per_kg,
            BLEACHING_POWDER_REAGENT => m.bleaching_powder_silver_per_kg,
            ZNSO4_REAGENT => m.znso4_silver_per_kg,
            NA2S_REAGENT => m.na2s_silver_per_kg,
            GLUCOSE_REAGENT => m.glucose_silver_per_kg,
            GLYCERIN_REAGENT => m.glycerin_silver_per_kg,
            CUSO4_REAGENT => m.cuso4_5h2o_silver_per_kg,
            AMMONIA_REAGENT => m.ammonia_silver_per_kg,
            _ => 0.0,
        }
    }
}

impl WorksKind {
    pub const CELLULOSE: [Self; 4] = [
        Self::PulpMill,
        Self::CarbonDisulfideWorks,
        Self::ViscoseWorks,
        Self::CuprammoniumWorks,
    ];
    pub fn is_cellulose(self) -> bool {
        Self::CELLULOSE.contains(&self)
    }
}

fn tables() -> Result<&'static Tables> {
    static T: OnceLock<std::result::Result<Tables, String>> = OnceLock::new();
    T.get_or_init(|| Tables::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PulpMillState {
    pub method: PulpMethod,
    pub dissolving: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cs2WorksInput {
    pub route: Cs2Route,
    pub water_seal_tank: bool,
    pub ventilation_isolation: bool,
    pub lightning_conductor: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cs2WorksState {
    pub route: Cs2Route,
    pub water_seal_tank: bool,
    pub ventilation_isolation: bool,
    pub lightning_conductor: bool,
}

impl From<Cs2WorksInput> for Cs2WorksState {
    fn from(i: Cs2WorksInput) -> Self {
        Self {
            route: i.route,
            water_seal_tank: i.water_seal_tank,
            ventilation_isolation: i.ventilation_isolation,
            lightning_conductor: i.lightning_conductor,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViscoseState {
    pub product: ViscoseProduct,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CuprammoniumState {
    pub extra_recovery_vats: bool,
    pub wash_temp_c: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CelluloseLimit {
    Wood,
    WoodKind,
    Charcoal,
    DissolvingPulp,
    CarbonDisulfide,
    Power,
    Fuel,
    Water,
    ReagentRoad,
    ReagentFunds,
    Funds,
}

impl CelluloseLimit {
    pub fn code(self) -> &'static str {
        match self {
            Self::Wood => "wood",
            Self::WoodKind => "wood_kind",
            Self::Charcoal => "charcoal",
            Self::DissolvingPulp => "dissolving_pulp",
            Self::CarbonDisulfide => "carbon_disulfide",
            Self::Power => "power",
            Self::Fuel => "fuel",
            Self::Water => "water",
            Self::ReagentRoad => "reagent_road",
            Self::ReagentFunds => "reagent_funds",
            Self::Funds => "funds",
        }
    }

    fn reason(self) -> WorksReason {
        match self {
            Self::Wood => WorksReason::NoMaterial,
            Self::WoodKind => WorksReason::WoodKindUnknown,
            Self::Charcoal => WorksReason::NoCharcoal,
            Self::DissolvingPulp => WorksReason::NoDissolvingPulp,
            Self::CarbonDisulfide => WorksReason::NoCarbonDisulfide,
            Self::Power => WorksReason::NoPower,
            Self::Fuel => WorksReason::NoFuel,
            Self::Water => WorksReason::NoWater,
            Self::ReagentRoad => WorksReason::NoReagentRoad,
            Self::ReagentFunds => WorksReason::NoReagentFunds,
            Self::Funds => WorksReason::OperatingFunds,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CelluloseRecord {
    pub feed_kg: f64,
    pub used_kg: BTreeMap<String, f64>,
    #[serde(default)]
    pub own_kg: BTreeMap<String, f64>,
    pub coal_kg: f64,
    #[serde(default)]
    pub electric_kwh: f64,
    pub water_t: f64,
    pub released_kg: BTreeMap<String, f64>,
    pub reagent_silver: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cu_recovery_fraction: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nh3_recovery_fraction: Option<f64>,
    pub limit: Option<CelluloseLimit>,
}

pub fn cellulose_crew(works: &Works) -> Result<u64> {
    let s = CelluloseWorksSettings::bundled()?;
    Ok(match works.kind {
        WorksKind::PulpMill => s.pulp_mill.size().crew(works.grams_per_day),
        WorksKind::CarbonDisulfideWorks => {
            let route = works
                .cs2_works
                .as_ref()
                .ok_or_else(|| refusal(WorksRefusal::InvalidCelluloseWorks))?
                .route;
            s.cs2_works.size(route).crew(works.grams_per_day)
        }
        WorksKind::ViscoseWorks => s.viscose_works.size().crew(works.grams_per_day),
        WorksKind::CuprammoniumWorks => {
            let vats = works
                .cuprammonium
                .as_ref()
                .ok_or_else(|| refusal(WorksRefusal::InvalidCelluloseWorks))?
                .extra_recovery_vats;
            s.cuprammonium_works.size(vats).crew(works.grams_per_day)
        }
        _ => return Err(refusal(WorksRefusal::InvalidCelluloseWorks)),
    })
}

pub fn checked_cupra_temp(wash_temp_c: u32) -> Result<()> {
    if !(15..=90).contains(&wash_temp_c) {
        return Err(refusal(WorksRefusal::InvalidCelluloseConditions));
    }
    Ok(())
}

pub(super) fn checked_cellulose_works(works: &Works) -> Result<()> {
    let s = CelluloseWorksSettings::bundled()?;
    match works.kind {
        WorksKind::PulpMill => {
            if !s.pulp_mill.size().in_range(works.grams_per_day) {
                return Err(refusal(WorksRefusal::InvalidCelluloseRate));
            }
            if works.pulp_mill.is_none() {
                return Err(refusal(WorksRefusal::InvalidCelluloseWorks));
            }
        }
        WorksKind::CarbonDisulfideWorks => {
            let st = works
                .cs2_works
                .as_ref()
                .ok_or_else(|| refusal(WorksRefusal::InvalidCelluloseWorks))?;
            if !s.cs2_works.size(st.route).in_range(works.grams_per_day) {
                return Err(refusal(WorksRefusal::InvalidCelluloseRate));
            }
        }
        WorksKind::ViscoseWorks => {
            if !s.viscose_works.size().in_range(works.grams_per_day) {
                return Err(refusal(WorksRefusal::InvalidCelluloseRate));
            }
            if works.viscose.is_none() {
                return Err(refusal(WorksRefusal::InvalidCelluloseWorks));
            }
        }
        WorksKind::CuprammoniumWorks => {
            let st = works
                .cuprammonium
                .as_ref()
                .ok_or_else(|| refusal(WorksRefusal::InvalidCelluloseWorks))?;
            if !s
                .cuprammonium_works
                .size(st.extra_recovery_vats)
                .in_range(works.grams_per_day)
            {
                return Err(refusal(WorksRefusal::InvalidCelluloseRate));
            }
            checked_cupra_temp(st.wash_temp_c)?;
        }
        _ => return Err(refusal(WorksRefusal::InvalidCelluloseWorks)),
    }
    Ok(())
}

struct Need {
    feeds: Vec<(&'static str, ItemPlan)>,
    heat_j: f64,
    electric_kwh: f64,
    water_kg: f64,
    reagents: Vec<(&'static str, f64)>,
}

struct CellulosePlan {
    grams: u64,
    feeds: Vec<(&'static str, ItemPlan)>,
    heat_j: f64,
    electric_kwh: f64,
    coal_kg: f64,
    power_parts: Vec<(SupplyPart, f64)>,
    own: OwnReagents,
    reagent_silver: u64,
    freight: f64,
}

#[derive(Default)]
struct Made {
    feed_kg: f64,
    used_kg: BTreeMap<String, f64>,
    outputs_kg: BTreeMap<String, f64>,
    released_kg: BTreeMap<String, f64>,
    heat_j: f64,
    electric_kwh: f64,
    water_kg: f64,
    kept_water_kg: f64,
    cu_rec: Option<f64>,
    nh3_rec: Option<f64>,
}

impl RegionalIndustry {
    fn pulp_wood_item(&self, method: PulpMethod) -> Option<&'static str> {
        let preferred = match method {
            PulpMethod::Sulfite => [WOOD_CONIFER, WOOD_BROADLEAF],
            PulpMethod::Soda => [WOOD_BROADLEAF, WOOD_CONIFER],
        };
        preferred
            .into_iter()
            .find(|item| self.works_item_kg(item).is_ok_and(|k| k > 0.0))
    }

    pub(super) fn cellulose_works_ready(
        &self,
        works: &Works,
        region: &Region,
        pool: &PowerPool,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let held = |item: &str| -> Result<bool> { Ok(self.works_item_kg(item)? > 0.0) };
        Ok(match works.kind {
            WorksKind::PulpMill => {
                let st = works
                    .pulp_mill
                    .ok_or_else(|| error("pulp mill without state"))?;
                if self.pulp_wood_item(st.method).is_none() {
                    if self.wood_item(false).is_some() {
                        Err(WorksReason::WoodKindUnknown)
                    } else {
                        Err(WorksReason::NoMaterial)
                    }
                } else {
                    Ok(())
                }
            }
            WorksKind::CarbonDisulfideWorks => {
                let st = works
                    .cs2_works
                    .ok_or_else(|| error("cs2 works without state"))?;
                if !held(CHARCOAL)? {
                    Err(WorksReason::NoCharcoal)
                } else if st.route == Cs2Route::ElectricFurnace {
                    let cell = terrain_cell(region, works.position)?;
                    let plan = pool.plan(cell, 0.1, 24.0)?;
                    if plan.hours <= 0.0 {
                        Err(WorksReason::NoPower)
                    } else {
                        Ok(())
                    }
                } else {
                    Ok(())
                }
            }
            WorksKind::ViscoseWorks => {
                if !held(DISSOLVING_PULP)? {
                    Err(WorksReason::NoDissolvingPulp)
                } else if !held(CARBON_DISULFIDE)? {
                    Err(WorksReason::NoCarbonDisulfide)
                } else {
                    Ok(())
                }
            }
            WorksKind::CuprammoniumWorks => {
                if !held(DISSOLVING_PULP)? {
                    Err(WorksReason::NoDissolvingPulp)
                } else {
                    Ok(())
                }
            }
            _ => Ok(()),
        })
    }

    fn cellulose_need(
        &self,
        works: &Works,
        grams: u64,
        road: &mut Haul,
        region: &Region,
    ) -> Result<std::result::Result<Need, CelluloseLimit>> {
        let t = tables()?;
        let s = CelluloseWorksSettings::bundled()?;
        let to = works.position;
        let target_kg = grams as f64 / 1000.0;
        Ok(match works.kind {
            WorksKind::PulpMill => {
                let st = works
                    .pulp_mill
                    .ok_or_else(|| error("pulp mill without state"))?;
                let Some(item) = self.pulp_wood_item(st.method) else {
                    return Ok(Err(if self.wood_item(false).is_some() {
                        CelluloseLimit::WoodKind
                    } else {
                        CelluloseLimit::Wood
                    }));
                };
                let broadleaf = item == WOOD_BROADLEAF;
                let req = plant::pulp_mill_requirements(
                    broadleaf,
                    target_kg,
                    st.method,
                    st.dissolving,
                    t,
                )
                .map_err(error)?;
                let Some((plan, preview)) =
                    self.preview_feed(item, req.dry_wood_kg, road, region, to)?
                else {
                    return Ok(Err(CelluloseLimit::Wood));
                };
                let batch = plant::run_pulp_mill(
                    &preview,
                    st.method,
                    st.dissolving,
                    req.sulfur_kg,
                    req.limestone_caco3_kg,
                    req.naoh_kg,
                    req.bleach_powder_kg,
                    t,
                )
                .map_err(error)?;
                let cooling = target_kg
                    * if st.dissolving {
                        s.pulp_mill.water_kg_per_kg_dissolving
                    } else {
                        s.pulp_mill.water_kg_per_kg_unbleached
                    };
                let mut reagents = Vec::new();
                if req.sulfur_kg > 0.0 {
                    reagents.push((SULFUR_REAGENT, req.sulfur_kg));
                }
                if req.limestone_caco3_kg > 0.0 {
                    reagents.push((LIMESTONE_REAGENT, req.limestone_caco3_kg));
                }
                if req.naoh_kg > 0.0 {
                    reagents.push((CAUSTIC_SODA_REAGENT, req.naoh_kg));
                }
                if req.bleach_powder_kg > 0.0 {
                    reagents.push((BLEACHING_POWDER_REAGENT, req.bleach_powder_kg));
                }
                Ok(Need {
                    feeds: vec![(item, plan)],
                    heat_j: batch.fuel_heat_j,
                    electric_kwh: 0.0,
                    water_kg: cooling + req.water_kg,
                    reagents,
                })
            }
            WorksKind::CarbonDisulfideWorks => {
                let st = works
                    .cs2_works
                    .ok_or_else(|| error("cs2 works without state"))?;
                let Some(held_char) = self.works_store.get(CHARCOAL) else {
                    return Ok(Err(CelluloseLimit::Charcoal));
                };
                let req = match plant::cs2_works_requirements(held_char, target_kg, st.route, t) {
                    Ok(r) => r,
                    Err(_) => return Ok(Err(CelluloseLimit::Charcoal)),
                };
                let Some((plan, preview)) =
                    self.preview_feed(CHARCOAL, req.charcoal_kg, road, region, to)?
                else {
                    return Ok(Err(CelluloseLimit::Charcoal));
                };
                let batch =
                    plant::run_cs2_works(&preview, req.sulfur_kg, st.route, t).map_err(error)?;
                Ok(Need {
                    feeds: vec![(CHARCOAL, plan)],
                    heat_j: batch.fuel_heat_j,
                    electric_kwh: batch.electric_kwh,
                    water_kg: target_kg * s.cs2_works.water_kg_per_kg,
                    reagents: vec![(SULFUR_REAGENT, req.sulfur_kg)],
                })
            }
            WorksKind::ViscoseWorks => {
                let st = works
                    .viscose
                    .ok_or_else(|| error("viscose works without state"))?;
                let Some(held_pulp) = self.works_store.get(DISSOLVING_PULP) else {
                    return Ok(Err(CelluloseLimit::DissolvingPulp));
                };
                let unit_req = plant::viscose_works_requirements(
                    &held_pulp.scaled(1.0 / lot_kg(held_pulp)?),
                    st.product,
                    t,
                )
                .map_err(error)?;
                let pulp_need_kg = target_kg / unit_req.expected_product_kg;
                let Some((pulp_plan, pulp_preview)) =
                    self.preview_feed(DISSOLVING_PULP, pulp_need_kg, road, region, to)?
                else {
                    return Ok(Err(CelluloseLimit::DissolvingPulp));
                };
                let req = plant::viscose_works_requirements(&pulp_preview, st.product, t)
                    .map_err(error)?;
                let Some((cs2_plan, cs2_preview)) =
                    self.preview_feed(CARBON_DISULFIDE, req.cs2_kg, road, region, to)?
                else {
                    return Ok(Err(CelluloseLimit::CarbonDisulfide));
                };
                let batch = plant::run_viscose_works(&pulp_preview, &cs2_preview, st.product, t)
                    .map_err(error)?;
                let mut reagents = vec![
                    (CAUSTIC_SODA_REAGENT, req.naoh_kg),
                    (SULFURIC_ACID, req.h2so4_kg),
                    (ZNSO4_REAGENT, req.znso4_kg),
                    (GLUCOSE_REAGENT, req.glucose_kg),
                    (NA2S_REAGENT, req.na2s_kg),
                ];
                if req.glycerol_kg > 0.0 {
                    reagents.push((GLYCERIN_REAGENT, req.glycerol_kg));
                }
                Ok(Need {
                    feeds: vec![(DISSOLVING_PULP, pulp_plan), (CARBON_DISULFIDE, cs2_plan)],
                    heat_j: batch.fuel_heat_j,
                    electric_kwh: 0.0,
                    water_kg: target_kg * s.viscose_works.water_kg_per_kg + req.process_water_kg,
                    reagents,
                })
            }
            WorksKind::CuprammoniumWorks => {
                let st = works
                    .cuprammonium
                    .ok_or_else(|| error("cuprammonium works without state"))?;
                let wash_temp_k = f64::from(st.wash_temp_c) + 273.15;
                let Some(held_pulp) = self.works_store.get(DISSOLVING_PULP) else {
                    return Ok(Err(CelluloseLimit::DissolvingPulp));
                };
                let unit_req = plant::cuprammonium_works_requirements(
                    &held_pulp.scaled(1.0 / lot_kg(held_pulp)?),
                    st.extra_recovery_vats,
                    wash_temp_k,
                    t,
                )
                .map_err(error)?;
                let pulp_need_kg = target_kg / unit_req.expected_rayon_kg;
                let Some((pulp_plan, pulp_preview)) =
                    self.preview_feed(DISSOLVING_PULP, pulp_need_kg, road, region, to)?
                else {
                    return Ok(Err(CelluloseLimit::DissolvingPulp));
                };
                let req = plant::cuprammonium_works_requirements(
                    &pulp_preview,
                    st.extra_recovery_vats,
                    wash_temp_k,
                    t,
                )
                .map_err(error)?;
                let batch = plant::run_cuprammonium_works(
                    &pulp_preview,
                    st.extra_recovery_vats,
                    wash_temp_k,
                    t,
                )
                .map_err(error)?;
                Ok(Need {
                    feeds: vec![(DISSOLVING_PULP, pulp_plan)],
                    heat_j: batch.fuel_heat_j,
                    electric_kwh: 0.0,
                    water_kg: target_kg * s.cuprammonium_works.water_kg_per_kg
                        + req.process_water_kg,
                    reagents: vec![
                        (CUSO4_REAGENT, req.cuso4_5h2o_kg),
                        (CAUSTIC_SODA_REAGENT, req.naoh_kg),
                        (AMMONIA_REAGENT, req.nh3_kg),
                        (SULFURIC_ACID, req.h2so4_kg),
                    ],
                })
            }
            _ => return Err(error("not a cellulose works")),
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn cellulose_day(
        &self,
        works: &Works,
        grams: u64,
        road: &mut Haul,
        region: &Region,
        node: u32,
        available: u64,
        pool: &PowerPool,
    ) -> Result<std::result::Result<CellulosePlan, CelluloseLimit>> {
        let s = CelluloseWorksSettings::bundled()?;
        let pos = works.position;
        let need = match self.cellulose_need(works, grams, road, region)? {
            Ok(n) => n,
            Err(lim) => return Ok(Err(lim)),
        };
        let mut freight: f64 = need.feeds.iter().map(|(_, p)| p.freight).sum();
        let own = self.plan_own_reagents(&need.reagents, road, region, pos)?;
        freight += own.freight;
        let merchant = own.merchant(&need.reagents);
        let merchant_kg: f64 = merchant.iter().map(|(_, kg)| kg).sum();
        let mut reagent_silver = 0u64;
        if merchant_kg > 0.0 {
            let city = road.city;
            let Some(rate) = road.per_kg(region, city, pos)? else {
                return Ok(Err(CelluloseLimit::ReagentRoad));
            };
            freight += merchant_kg * rate;
            let prices = self.input_prices()?;
            for (code, kg) in &merchant {
                reagent_silver += charge_value(kg * prices.cellulose_price(s, code))?;
            }
        }
        let mut coal_kg = 0.0;
        if need.heat_j > HEAT_TRACE_J {
            let Some((combustion, reach)) = self.fuel_supply(KilnFuel::Coal, road, region, pos)?
            else {
                return Ok(Err(CelluloseLimit::Fuel));
            };
            coal_kg = need.heat_j / combustion;
            if coal_kg > reach + 1e-6 {
                return Ok(Err(CelluloseLimit::Fuel));
            }
            freight += self
                .fuel_take(KilnFuel::Coal, coal_kg, road, region, pos)?
                .freight();
        }

        let mut power_parts = Vec::new();
        if need.electric_kwh > 1e-9 {
            let cell = terrain_cell(region, pos)?;
            let plan = pool.plan(cell, need.electric_kwh / 24.0, 24.0)?;
            if plan.hours + 1e-6 < 24.0 {
                return Ok(Err(CelluloseLimit::Power));
            }
            for part in plan.parts {
                let supply = &pool.supplies[part.index];
                let mut fuel_kg = 0.0;
                if part.steam_kg > 0.0 {
                    let ph_pos = self.works[&supply.id].position;
                    let Some((comb, reach)) =
                        self.fuel_supply(supply.fuel, road, region, ph_pos)?
                    else {
                        return Ok(Err(CelluloseLimit::Fuel));
                    };
                    fuel_kg = Self::steam_fuel_kg(part.steam_kg, comb)?;
                    if fuel_kg > reach + 1e-6 {
                        return Ok(Err(CelluloseLimit::Fuel));
                    }
                    freight += self
                        .fuel_take(supply.fuel, fuel_kg, road, region, ph_pos)?
                        .freight();
                }
                power_parts.push((part, fuel_kg));
            }
        }

        let water_kg = need.water_kg + own.water_kg;
        if water_kg > 0.0 && water_kg + 1.0 > self.river_kg(node) {
            return Ok(Err(CelluloseLimit::Water));
        }
        if !power_parts.is_empty()
            && !self.day_water_fits(pool, &power_parts, (node, water_kg.ceil().max(1.0) as u64))?
        {
            return Ok(Err(CelluloseLimit::Water));
        }
        if reagent_silver > available {
            return Ok(Err(CelluloseLimit::ReagentFunds));
        }
        if reagent_silver + charge_value(freight)? > available {
            return Ok(Err(CelluloseLimit::Funds));
        }
        Ok(Ok(CellulosePlan {
            grams,
            feeds: need.feeds,
            heat_j: need.heat_j,
            electric_kwh: need.electric_kwh,
            coal_kg,
            power_parts,
            own,
            reagent_silver,
            freight,
        }))
    }

    pub(super) fn step_cellulose_works(
        &mut self,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
        pool: &mut PowerPool,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let t = tables()?;
        let pos = works.position;
        let node = self.water_node_at_works(pos)?;
        let full = works.grams_per_day;
        let (plan, limit) = {
            let mut try_day = |grams: u64| {
                self.cellulose_day(works, grams, at.road, at.region, node, at.available, pool)
            };
            match try_day(full)? {
                Ok(p) => (p, None),
                Err(mut short) => {
                    let (mut low, mut high) = (0, full);
                    let mut best: Option<CellulosePlan> = None;
                    while high - low > (full / 1_000_000).max(1) {
                        let mid = low + (high - low) / 2;
                        match try_day(mid)? {
                            Ok(p) => {
                                low = p.grams;
                                best = Some(p);
                            }
                            Err(s) => {
                                high = mid;
                                short = s;
                            }
                        }
                    }
                    match best {
                        Some(p) => (p, Some(short)),
                        None => return Ok(Err(short.reason())),
                    }
                }
            }
        };

        let mut lots: BTreeMap<&'static str, Lot> = BTreeMap::new();
        for (item, item_plan) in &plan.feeds {
            let lot = self
                .store_take_parts(item, &item_plan.parts)?
                .ok_or_else(|| error(format!("cellulose works {item}")))?;
            lots.insert(item, lot);
        }

        let s = CelluloseWorksSettings::bundled()?;
        let target_kg = plan.grams as f64 / 1000.0;
        let mut made = Made {
            electric_kwh: plan.electric_kwh,
            ..Made::default()
        };

        let reagents = actual_cellulose_reagents(works, &lots, target_kg, t)?;
        for (code, r_kg) in &reagents {
            made.used_kg.insert((*code).to_owned(), *r_kg);
        }
        let taken = self.take_own_reagents(works, &plan.own, &reagents, day)?;
        made.water_kg += taken.slaking_kg;
        let with_own = |base: &[&Lot]| -> Vec<Lot> {
            base.iter()
                .map(|l| (*l).clone())
                .chain(taken.pure.iter().cloned())
                .collect()
        };

        match works.kind {
            WorksKind::PulpMill => {
                let st = works.pulp_mill.ok_or_else(|| error("pulp mill state"))?;
                let (item, wood_lot) = lots
                    .iter()
                    .find(|(k, _)| is_wood_item(k))
                    .ok_or_else(|| error("pulp wood missing"))?;
                let _ = item;
                let broadleaf = *item == WOOD_BROADLEAF;
                let req = plant::pulp_mill_requirements(
                    broadleaf,
                    target_kg,
                    st.method,
                    st.dissolving,
                    t,
                )
                .map_err(error)?;
                let batch: PulpMillBatch = plant::run_pulp_mill(
                    wood_lot,
                    st.method,
                    st.dissolving,
                    req.sulfur_kg,
                    req.limestone_caco3_kg,
                    req.naoh_kg,
                    req.bleach_powder_kg,
                    t,
                )
                .map_err(error)?;
                made.feed_kg = batch.wood_kg;
                made.heat_j = batch.fuel_heat_j;
                let cooling = target_kg
                    * if st.dissolving {
                        s.pulp_mill.water_kg_per_kg_dissolving
                    } else {
                        s.pulp_mill.water_kg_per_kg_unbleached
                    };
                made.water_kg += cooling + req.water_kg;
                made.kept_water_kg = batch.kept_water_kg;
                self.works_account.inputs.add_lot(&batch.o2_in)?;

                let PulpMillBatch {
                    pulp,
                    spent_liquor,
                    offgas,
                    o2_in,
                    ..
                } = batch;
                let feeds = with_own(&[wood_lot]);
                let mut outputs: Vec<&Lot> = vec![&pulp, &spent_liquor];
                if let Some(g) = &offgas {
                    outputs.push(g);
                }
                self.resin_external_inputs(
                    &feeds.iter().collect::<Vec<_>>(),
                    &outputs,
                    &[&o2_in],
                    made.kept_water_kg,
                    "pulp mill",
                    taken.pure.as_ref().map(|_| (works, day)),
                )?;
                let liq_kg = self.resin_waste(
                    works,
                    node,
                    "pulp-spent-liquor",
                    super::resin::Medium::River,
                    spent_liquor,
                    day,
                    emissions,
                )?;
                made.released_kg.insert("pulp-spent-liquor".into(), liq_kg);
                if let Some(g) = offgas {
                    let g_kg = self.resin_waste(
                        works,
                        node,
                        "pulp-offgas",
                        super::resin::Medium::Air,
                        g,
                        day,
                        emissions,
                    )?;
                    made.released_kg.insert("pulp-offgas".into(), g_kg);
                }
                let out_item = if st.dissolving {
                    DISSOLVING_PULP
                } else {
                    UNBLEACHED_PULP
                };
                made.outputs_kg.insert(out_item.to_owned(), lot_kg(&pulp)?);
                self.store_add_at(out_item, pulp, Some(pos))?;
            }
            WorksKind::CarbonDisulfideWorks => {
                let st = works.cs2_works.ok_or_else(|| error("cs2 works state"))?;
                let char_lot = &lots[CHARCOAL];
                let req = plant::cs2_works_requirements(char_lot, target_kg, st.route, t)
                    .map_err(error)?;
                let batch: Cs2WorksBatch =
                    plant::run_cs2_works(char_lot, req.sulfur_kg, st.route, t).map_err(error)?;
                made.feed_kg = batch.charcoal_kg;
                made.heat_j = batch.fuel_heat_j;
                made.water_kg += target_kg * s.cs2_works.water_kg_per_kg;
                let Cs2WorksBatch { cs2, residue, .. } = batch;
                let feeds = with_own(&[char_lot]);
                self.resin_external_inputs(
                    &feeds.iter().collect::<Vec<_>>(),
                    &[&cs2, &residue],
                    &[],
                    0.0,
                    "cs2 works",
                    taken.pure.as_ref().map(|_| (works, day)),
                )?;
                let res_kg = self.resin_waste(
                    works,
                    node,
                    "cs2-retort-residue",
                    super::resin::Medium::Land,
                    residue,
                    day,
                    emissions,
                )?;
                made.released_kg.insert("cs2-retort-residue".into(), res_kg);
                made.outputs_kg
                    .insert(CARBON_DISULFIDE.to_owned(), lot_kg(&cs2)?);
                self.store_add_at(CARBON_DISULFIDE, cs2, Some(pos))?;
            }
            WorksKind::ViscoseWorks => {
                let st = works.viscose.ok_or_else(|| error("viscose works state"))?;
                let pulp_lot = &lots[DISSOLVING_PULP];
                let cs2_lot = &lots[CARBON_DISULFIDE];
                let req =
                    plant::viscose_works_requirements(pulp_lot, st.product, t).map_err(error)?;
                let batch: ViscoseWorksBatch =
                    plant::run_viscose_works(pulp_lot, cs2_lot, st.product, t).map_err(error)?;
                made.feed_kg = batch.pulp_kg;
                made.used_kg
                    .insert(CARBON_DISULFIDE.to_owned(), batch.cs2_kg);
                made.heat_j = batch.fuel_heat_j;
                made.water_kg += target_kg * s.viscose_works.water_kg_per_kg + req.process_water_kg;
                made.kept_water_kg = batch.kept_water_kg;
                let ViscoseWorksBatch {
                    product,
                    offgas,
                    spent_bath,
                    ..
                } = batch;
                let feeds = with_own(&[pulp_lot, cs2_lot]);
                self.resin_external_inputs(
                    &feeds.iter().collect::<Vec<_>>(),
                    &[&product, &offgas, &spent_bath],
                    &[],
                    made.kept_water_kg,
                    "viscose works",
                    taken.pure.as_ref().map(|_| (works, day)),
                )?;
                let og_kg = self.resin_waste(
                    works,
                    node,
                    "viscose-offgas",
                    super::resin::Medium::Air,
                    offgas,
                    day,
                    emissions,
                )?;
                made.released_kg.insert("viscose-offgas".into(), og_kg);
                let bath_kg = self.resin_waste(
                    works,
                    node,
                    "viscose-spent-bath",
                    super::resin::Medium::River,
                    spent_bath,
                    day,
                    emissions,
                )?;
                made.released_kg
                    .insert("viscose-spent-bath".into(), bath_kg);
                let out_item = match st.product {
                    ViscoseProduct::Rayon => RAYON_FIBER,
                    ViscoseProduct::Cellophane => CELLOPHANE,
                };
                made.outputs_kg
                    .insert(out_item.to_owned(), lot_kg(&product)?);
                self.store_add_at(out_item, product, Some(pos))?;
            }
            WorksKind::CuprammoniumWorks => {
                let st = works
                    .cuprammonium
                    .ok_or_else(|| error("cuprammonium works state"))?;
                let wash_temp_k = f64::from(st.wash_temp_c) + 273.15;
                let pulp_lot = &lots[DISSOLVING_PULP];
                let req = plant::cuprammonium_works_requirements(
                    pulp_lot,
                    st.extra_recovery_vats,
                    wash_temp_k,
                    t,
                )
                .map_err(error)?;
                let batch: CuprammoniumWorksBatch =
                    plant::run_cuprammonium_works(pulp_lot, st.extra_recovery_vats, wash_temp_k, t)
                        .map_err(error)?;
                made.feed_kg = batch.pulp_kg;
                made.heat_j = batch.fuel_heat_j;
                made.water_kg +=
                    target_kg * s.cuprammonium_works.water_kg_per_kg + req.process_water_kg;
                made.kept_water_kg = batch.kept_water_kg;
                made.cu_rec = Some(batch.cu_recovery_fraction);
                made.nh3_rec = Some(batch.nh3_recovery_fraction);
                let CuprammoniumWorksBatch {
                    rayon,
                    waste_effluent,
                    ..
                } = batch;
                let feeds = with_own(&[pulp_lot]);
                self.resin_external_inputs(
                    &feeds.iter().collect::<Vec<_>>(),
                    &[&rayon, &waste_effluent],
                    &[],
                    made.kept_water_kg,
                    "cuprammonium works",
                    taken.pure.as_ref().map(|_| (works, day)),
                )?;
                let eff_kg = self.resin_waste(
                    works,
                    node,
                    "cupra-effluent",
                    super::resin::Medium::River,
                    waste_effluent,
                    day,
                    emissions,
                )?;
                made.released_kg.insert("cupra-effluent".into(), eff_kg);
                made.outputs_kg
                    .insert(RAYON_FIBER.to_owned(), lot_kg(&rayon)?);
                self.store_add_at(RAYON_FIBER, rayon, Some(pos))?;
            }
            _ => return Err(error("not a cellulose works")),
        }

        for (part, fuel_kg) in &plan.power_parts {
            self.run_supply(pool, part, *fuel_kg, at.road, at.region)?;
        }
        let mut coal_kg = 0.0;
        if plan.coal_kg > 0.0 {
            let draw = self.fuel_take(KilnFuel::Coal, plan.coal_kg, at.road, at.region, pos)?;
            let coal = self
                .take_fuel(&draw)?
                .ok_or_else(|| error("cellulose works coal"))?;
            coal_kg = lot_kg(&coal)?;
            self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;
        }
        debug_assert!((made.heat_j - plan.heat_j).abs() <= 1e-6 * plan.heat_j.max(1.0));
        let parcel = self.draw_river(node, made.water_kg)?;
        let water_t = self.return_river(
            works,
            node,
            parcel,
            made.kept_water_kg + taken.slaking_kg,
            "cellulose-works-water",
            day,
            emissions,
        )?;
        let record = CelluloseRecord {
            feed_kg: made.feed_kg,
            used_kg: made.used_kg,
            own_kg: taken.used_kg,
            coal_kg,
            electric_kwh: made.electric_kwh,
            water_t,
            released_kg: made.released_kg,
            reagent_silver: plan.reagent_silver,
            cu_recovery_fraction: made.cu_rec,
            nh3_recovery_fraction: made.nh3_rec,
            limit,
        };
        Ok(Ok((
            WorksRecord {
                input_kg: made.feed_kg,
                outputs_kg: made.outputs_kg,
                cellulose: Some(record),
                ..WorksRecord::empty(day)
            },
            charge_value(plan.freight)?,
        )))
    }

    // ------------------------------------------------------- player API

    pub fn quote_pulp_mill(
        &self,
        economy: &crate::Economy,
        position: Position,
        grams_per_day: u64,
        setting: PulpMillState,
    ) -> Result<WorksQuote> {
        let s = CelluloseWorksSettings::bundled()?;
        if !s.pulp_mill.size().in_range(grams_per_day) {
            return Err(refusal(WorksRefusal::InvalidCelluloseRate));
        }
        self.check_land(position)?;
        let mut quote = self.electric_quote(
            economy,
            WorksKind::PulpMill,
            position,
            s.pulp_mill.size().construction_silver(grams_per_day)?,
            s.pulp_mill.size().crew(grams_per_day),
        )?;
        quote.grams_per_day = grams_per_day;
        quote.pulp_mill = Some(setting);
        Ok(quote)
    }

    pub fn build_pulp_mill_in(
        &mut self,
        region: &Region,
        position: Position,
        grams_per_day: u64,
        setting: PulpMillState,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_pulp_mill(economy, position, grams_per_day, setting)?;
        self.insert_quoted_works(region, economy, ledger_region, false, quote)
    }

    pub fn set_pulp_mill(&mut self, id: u64, setting: PulpMillState) -> Result<()> {
        let w = self.works_mut(id)?;
        if w.kind != WorksKind::PulpMill {
            return Err(refusal(WorksRefusal::InvalidCelluloseWorks));
        }
        w.pulp_mill = Some(setting);
        Ok(())
    }

    pub fn quote_cs2_works(
        &self,
        economy: &crate::Economy,
        position: Position,
        grams_per_day: u64,
        input: Cs2WorksInput,
    ) -> Result<WorksQuote> {
        let s = CelluloseWorksSettings::bundled()?;
        if !s.cs2_works.size(input.route).in_range(grams_per_day) {
            return Err(refusal(WorksRefusal::InvalidCelluloseRate));
        }
        self.check_land(position)?;
        let mut cost = s
            .cs2_works
            .size(input.route)
            .construction_silver(grams_per_day)?;
        if input.water_seal_tank {
            cost = cost.saturating_add(s.cs2_safety.water_seal_tank_silver);
        }
        if input.ventilation_isolation {
            cost = cost.saturating_add(s.cs2_safety.ventilation_isolation_silver);
        }
        if input.lightning_conductor {
            cost = cost.saturating_add(s.cs2_safety.lightning_conductor_silver);
        }
        let mut quote = self.electric_quote(
            economy,
            WorksKind::CarbonDisulfideWorks,
            position,
            cost,
            s.cs2_works.size(input.route).crew(grams_per_day),
        )?;
        quote.grams_per_day = grams_per_day;
        quote.cs2_works = Some(input);
        Ok(quote)
    }

    pub fn build_cs2_works_in(
        &mut self,
        region: &Region,
        position: Position,
        grams_per_day: u64,
        input: Cs2WorksInput,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_cs2_works(economy, position, grams_per_day, input)?;
        self.insert_quoted_works(region, economy, ledger_region, false, quote)
    }

    fn add_cs2_safeguard(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
        apply: impl FnOnce(&mut Cs2WorksState, &Cs2SafetySettings) -> Option<u64>,
    ) -> Result<u64> {
        let s = CelluloseWorksSettings::bundled()?;
        let mut next = self.clone();
        let w = next.works_mut(id)?;
        let st = w
            .cs2_works
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidCelluloseSafeguard))?;
        let cost = apply(st, &s.cs2_safety)
            .ok_or_else(|| refusal(WorksRefusal::InvalidCelluloseSafeguard))?;
        w.construction_silver = w
            .construction_silver
            .checked_add(cost)
            .ok_or_else(|| error("construction overflow"))?;
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Construction,
            cost,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        *self = next;
        *economy = account;
        Ok(cost)
    }

    pub fn add_cs2_water_seal(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        self.add_cs2_safeguard(id, economy, ledger_region, |st, cs| {
            (!st.water_seal_tank).then(|| {
                st.water_seal_tank = true;
                cs.water_seal_tank_silver
            })
        })
    }

    pub fn add_cs2_ventilation(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        self.add_cs2_safeguard(id, economy, ledger_region, |st, cs| {
            (!st.ventilation_isolation).then(|| {
                st.ventilation_isolation = true;
                cs.ventilation_isolation_silver
            })
        })
    }

    pub fn add_cs2_lightning(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        self.add_cs2_safeguard(id, economy, ledger_region, |st, cs| {
            (!st.lightning_conductor).then(|| {
                st.lightning_conductor = true;
                cs.lightning_conductor_silver
            })
        })
    }

    pub fn quote_viscose_works(
        &self,
        economy: &crate::Economy,
        position: Position,
        grams_per_day: u64,
        setting: ViscoseState,
    ) -> Result<WorksQuote> {
        let s = CelluloseWorksSettings::bundled()?;
        if !s.viscose_works.size().in_range(grams_per_day) {
            return Err(refusal(WorksRefusal::InvalidCelluloseRate));
        }
        self.check_land(position)?;
        let mut quote = self.electric_quote(
            economy,
            WorksKind::ViscoseWorks,
            position,
            s.viscose_works.size().construction_silver(grams_per_day)?,
            s.viscose_works.size().crew(grams_per_day),
        )?;
        quote.grams_per_day = grams_per_day;
        quote.viscose = Some(setting);
        Ok(quote)
    }

    pub fn build_viscose_works_in(
        &mut self,
        region: &Region,
        position: Position,
        grams_per_day: u64,
        setting: ViscoseState,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_viscose_works(economy, position, grams_per_day, setting)?;
        self.insert_quoted_works(region, economy, ledger_region, false, quote)
    }

    pub fn set_viscose_works(&mut self, id: u64, setting: ViscoseState) -> Result<()> {
        let w = self.works_mut(id)?;
        if w.kind != WorksKind::ViscoseWorks {
            return Err(refusal(WorksRefusal::InvalidCelluloseWorks));
        }
        w.viscose = Some(setting);
        Ok(())
    }

    pub fn quote_cuprammonium_works(
        &self,
        economy: &crate::Economy,
        position: Position,
        grams_per_day: u64,
        setting: CuprammoniumState,
    ) -> Result<WorksQuote> {
        let s = CelluloseWorksSettings::bundled()?;
        if !s
            .cuprammonium_works
            .size(setting.extra_recovery_vats)
            .in_range(grams_per_day)
        {
            return Err(refusal(WorksRefusal::InvalidCelluloseRate));
        }
        checked_cupra_temp(setting.wash_temp_c)?;
        self.check_land(position)?;
        let size = s.cuprammonium_works.size(setting.extra_recovery_vats);
        let mut quote = self.electric_quote(
            economy,
            WorksKind::CuprammoniumWorks,
            position,
            size.construction_silver(grams_per_day)?,
            size.crew(grams_per_day),
        )?;
        quote.grams_per_day = grams_per_day;
        quote.cuprammonium = Some(setting);
        Ok(quote)
    }

    pub fn build_cuprammonium_works_in(
        &mut self,
        region: &Region,
        position: Position,
        grams_per_day: u64,
        setting: CuprammoniumState,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_cuprammonium_works(economy, position, grams_per_day, setting)?;
        self.insert_quoted_works(region, economy, ledger_region, false, quote)
    }

    pub fn set_cuprammonium_works(&mut self, id: u64, wash_temp_c: u32) -> Result<()> {
        checked_cupra_temp(wash_temp_c)?;
        let w = self.works_mut(id)?;
        let st = w
            .cuprammonium
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidCelluloseWorks))?;
        st.wash_temp_c = wash_temp_c;
        Ok(())
    }

    pub fn add_cuprammonium_recovery_vats(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let s = CelluloseWorksSettings::bundled()?;
        let mut next = self.clone();
        let w = next.works_mut(id)?;
        let st = w
            .cuprammonium
            .as_mut()
            .filter(|c| !c.extra_recovery_vats)
            .ok_or_else(|| refusal(WorksRefusal::InvalidCelluloseWorks))?;
        st.extra_recovery_vats = true;
        let cost = s.cuprammonium_works.extra_vat_silver(w.grams_per_day)?;
        w.construction_silver = w
            .construction_silver
            .checked_add(cost)
            .ok_or_else(|| error("construction overflow"))?;
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Construction,
            cost,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        *self = next;
        *economy = account;
        Ok(cost)
    }
}

fn actual_cellulose_reagents(
    works: &Works,
    lots: &BTreeMap<&'static str, Lot>,
    target_kg: f64,
    t: &Tables,
) -> Result<Vec<(&'static str, f64)>> {
    Ok(match works.kind {
        WorksKind::PulpMill => {
            let st = works.pulp_mill.ok_or_else(|| error("pulp mill state"))?;
            let (item, _) = lots
                .iter()
                .find(|(k, _)| is_wood_item(k))
                .ok_or_else(|| error("pulp wood"))?;
            let req = plant::pulp_mill_requirements(
                *item == WOOD_BROADLEAF,
                target_kg,
                st.method,
                st.dissolving,
                t,
            )
            .map_err(error)?;
            let mut out = Vec::new();
            if req.sulfur_kg > 0.0 {
                out.push((SULFUR_REAGENT, req.sulfur_kg));
            }
            if req.limestone_caco3_kg > 0.0 {
                out.push((LIMESTONE_REAGENT, req.limestone_caco3_kg));
            }
            if req.naoh_kg > 0.0 {
                out.push((CAUSTIC_SODA_REAGENT, req.naoh_kg));
            }
            if req.bleach_powder_kg > 0.0 {
                out.push((BLEACHING_POWDER_REAGENT, req.bleach_powder_kg));
            }
            out
        }
        WorksKind::CarbonDisulfideWorks => {
            let st = works.cs2_works.ok_or_else(|| error("cs2 works state"))?;
            let req = plant::cs2_works_requirements(&lots[CHARCOAL], target_kg, st.route, t)
                .map_err(error)?;
            vec![(SULFUR_REAGENT, req.sulfur_kg)]
        }
        WorksKind::ViscoseWorks => {
            let st = works.viscose.ok_or_else(|| error("viscose works state"))?;
            let req = plant::viscose_works_requirements(&lots[DISSOLVING_PULP], st.product, t)
                .map_err(error)?;
            let mut out = vec![
                (CAUSTIC_SODA_REAGENT, req.naoh_kg),
                (SULFURIC_ACID, req.h2so4_kg),
                (ZNSO4_REAGENT, req.znso4_kg),
                (GLUCOSE_REAGENT, req.glucose_kg),
                (NA2S_REAGENT, req.na2s_kg),
            ];
            if req.glycerol_kg > 0.0 {
                out.push((GLYCERIN_REAGENT, req.glycerol_kg));
            }
            out
        }
        WorksKind::CuprammoniumWorks => {
            let st = works
                .cuprammonium
                .ok_or_else(|| error("cuprammonium works state"))?;
            let req = plant::cuprammonium_works_requirements(
                &lots[DISSOLVING_PULP],
                st.extra_recovery_vats,
                f64::from(st.wash_temp_c) + 273.15,
                t,
            )
            .map_err(error)?;
            vec![
                (CUSO4_REAGENT, req.cuso4_5h2o_kg),
                (CAUSTIC_SODA_REAGENT, req.naoh_kg),
                (AMMONIA_REAGENT, req.nh3_kg),
                (SULFURIC_ACID, req.h2so4_kg),
            ]
        }
        _ => Vec::new(),
    })
}
