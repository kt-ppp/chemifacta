//! POLY1c-2 (docs/design/pet1-petroleum-polymers.md 「POLY1c の方針」,
//! docs/process/POLY1c.md Q4-Q8 Option A, docs/core/POLY1c-1.md): the six works
//! of the resin chain, run by `chemifacta_core::resin::works`.
//!
//! - **Wood distillery**: dry wood of the warehouse (its own sample says whether
//!   it is a hardwood or a softwood) is retorted to charcoal, methanol, acetic
//!   acid and wood tar. The retort water goes to the river; the wood gas and the
//!   trace acetone fire the retorts, and coal makes up the rest of the heat.
//! - **Formalin works**: warehouse methanol over copper gauze with the air's
//!   oxygen; the scrubber's river water stays in the formalin; the off-gas goes
//!   to the air.
//! - **Tar acid works**: the tar distillery's middle oil washed with caustic soda
//!   (the city merchants') and the phenol freed with oil of vitriol (the
//!   merchants'); the phenol-free oil goes back to the warehouse as heavy oil
//!   [simplification]; the spent liquor goes to the river.
//! - **Synthetic phenol works**: the benzene of the tar distillery's light oil by
//!   sulphonation, lime, soda ash, caustic fusion and acid (all bought from the
//!   merchants). **It is open to everyone: no research is needed** (AGENTS.md
//!   3.2). The gypsum cake goes to a dump, the liquor to the river.
//! - **Phenolic resin works**: warehouse phenol and formalin (and, for the
//!   two-stage method, the warehouse's liquid ammonia; for filled moulding
//!   powder, the warehouse's wood) cured under pressure; the condensate to the
//!   river, the off-gas to the air.
//! - **Casein plastic works**: skim milk bought in the region, curdled with
//!   oil of vitriol, washed, dried and hardened in a 20 % formalin bath.
//!
//! Every works takes the merchants' chemicals at the game's reference prices
//! (`data/economy/resin-works.toml`) and the road freight from the city, coal for
//! what heat its own wastes do not give, and river water for cooling and for what
//! stays in the product. Each works does the most of its size that the feeds,
//! the fuel, the river and the day's funds allow [simplification: a short day is
//! the same works at a smaller flow]. The element account is kept by taking the
//! merchants' chemicals as the difference between the day's outputs and its
//! feeds and checking that the difference is never negative.

use super::refining::{PlantSizeSettings, short_of};
use super::resin_own::OwnReagents;
use super::*;
use chemifacta_core::resin::{
    ResinError, Tables,
    works::{
        self as plant, CaseinPlasticWorksBatch, FormalinWorksBatch, PhenolicMethod,
        PhenolicResinBatch, SyntheticPhenolWorksBatch, TarPhenolBatch, WoodDistilleryBatch,
    },
};

/// Relative tolerance of a day's element balance.
pub(super) const BALANCE_TOLERANCE: f64 = 1e-9;
/// What a day's own chemicals may exceed its use by, relative.
const SURPLUS_TOLERANCE: f64 = 1e-6;
/// Heat below which no coal is drawn, J.
const HEAT_TRACE_J: f64 = 1e-3;

/// The merchants' chemicals (codes of the day's record).
pub const SULFURIC_ACID: &str = "sulfuric_acid";
pub const SODA_ASH: &str = "soda_ash";
pub const CAUSTIC_SODA_REAGENT: &str = "caustic_soda";
pub const SLAKED_LIME: &str = "slaked_lime";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPlant {
    min_grams_per_day: u64,
    max_grams_per_day: u64,
    default_grams_per_day: u64,
    min_crew: u64,
    t_per_person_day: f64,
    construction_silver_per_t_per_day: u64,
    water_kg_per_kg: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResinMerchantSettings {
    pub sulfuric_acid_silver_per_kg: f64,
    pub soda_ash_silver_per_kg: f64,
    pub caustic_soda_silver_per_kg: f64,
    pub slaked_lime_silver_per_kg: f64,
    pub acid_solution_wt_fraction: f64,
}

#[derive(Debug, Clone, Deserialize)]
struct RawFile {
    schema_version: u32,
    classification: String,
    wood_distillery: RawPlant,
    formalin_works: RawPlant,
    tar_phenol_works: RawPlant,
    synthetic_phenol_works: RawPlant,
    phenolic_resin_works: RawPlant,
    casein_plastic_works: RawPlant,
    merchant: ResinMerchantSettings,
}

/// A resin works' size, crew and construction, and its water a kg of feed.
#[derive(Debug, Clone)]
pub struct ResinPlant {
    pub size: PlantSizeSettings,
    pub water_kg_per_kg: f64,
}

impl From<RawPlant> for ResinPlant {
    fn from(r: RawPlant) -> Self {
        Self {
            size: PlantSizeSettings {
                min_grams_per_day: r.min_grams_per_day,
                max_grams_per_day: r.max_grams_per_day,
                default_grams_per_day: r.default_grams_per_day,
                min_crew: r.min_crew,
                t_per_person_day: r.t_per_person_day,
                construction_silver_per_t_per_day: r.construction_silver_per_t_per_day,
            },
            water_kg_per_kg: r.water_kg_per_kg,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ResinWorksSettings {
    pub wood_distillery: ResinPlant,
    pub formalin_works: ResinPlant,
    pub tar_phenol_works: ResinPlant,
    pub synthetic_phenol_works: ResinPlant,
    pub phenolic_resin_works: ResinPlant,
    pub casein_plastic_works: ResinPlant,
    pub merchant: ResinMerchantSettings,
}

impl ResinWorksSettings {
    pub fn bundled() -> Result<&'static Self> {
        static S: OnceLock<std::result::Result<ResinWorksSettings, String>> = OnceLock::new();
        S.get_or_init(|| {
            let raw: RawFile =
                toml::from_str(include_str!("../../../../../data/economy/resin-works.toml"))
                    .map_err(|e| e.to_string())?;
            let s = Self {
                wood_distillery: raw.wood_distillery.into(),
                formalin_works: raw.formalin_works.into(),
                tar_phenol_works: raw.tar_phenol_works.into(),
                synthetic_phenol_works: raw.synthetic_phenol_works.into(),
                phenolic_resin_works: raw.phenolic_resin_works.into(),
                casein_plastic_works: raw.casein_plastic_works.into(),
                merchant: raw.merchant,
            };
            let m = &s.merchant;
            let positive = |x: f64| x.is_finite() && x > 0.0;
            if raw.schema_version != 1
                || raw.classification != "provisional"
                || !WorksKind::RESIN.iter().all(|k| {
                    s.plant(*k)
                        .is_some_and(|p| p.size.valid() && positive(p.water_kg_per_kg))
                })
                || ![
                    m.sulfuric_acid_silver_per_kg,
                    m.soda_ash_silver_per_kg,
                    m.caustic_soda_silver_per_kg,
                    m.slaked_lime_silver_per_kg,
                ]
                .iter()
                .all(|p| positive(*p))
                || !(0.01..1.0).contains(&m.acid_solution_wt_fraction)
            {
                return Err("invalid resin works settings".into());
            }
            Ok(s)
        })
        .as_ref()
        .map_err(|e| error(e.clone()))
    }

    pub fn plant(&self, kind: WorksKind) -> Option<&ResinPlant> {
        Some(match kind {
            WorksKind::WoodDistillery => &self.wood_distillery,
            WorksKind::FormalinWorks => &self.formalin_works,
            WorksKind::TarPhenolWorks => &self.tar_phenol_works,
            WorksKind::SyntheticPhenolWorks => &self.synthetic_phenol_works,
            WorksKind::PhenolicResinWorks => &self.phenolic_resin_works,
            WorksKind::CaseinPlasticWorks => &self.casein_plastic_works,
            _ => return None,
        })
    }

    fn price(&self, reagent: &str) -> f64 {
        match reagent {
            SULFURIC_ACID => self.merchant.sulfuric_acid_silver_per_kg,
            SODA_ASH => self.merchant.soda_ash_silver_per_kg,
            CAUSTIC_SODA_REAGENT => self.merchant.caustic_soda_silver_per_kg,
            _ => self.merchant.slaked_lime_silver_per_kg,
        }
    }
}

impl WorksKind {
    /// The six works of the resin chain (POLY1c-2).
    pub const RESIN: [Self; 6] = [
        Self::WoodDistillery,
        Self::FormalinWorks,
        Self::TarPhenolWorks,
        Self::SyntheticPhenolWorks,
        Self::PhenolicResinWorks,
        Self::CaseinPlasticWorks,
    ];
    pub fn is_resin(self) -> bool {
        Self::RESIN.contains(&self)
    }
}

/// The chemistry tables of the resin chain, read once.
fn tables() -> Result<&'static Tables> {
    static T: OnceLock<std::result::Result<Tables, String>> = OnceLock::new();
    T.get_or_init(|| Tables::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

pub(super) fn molar_kg(formula: &str) -> Result<f64> {
    tables()?.molar_kg(formula).map_err(error)
}

/// The crew of a resin works of `grams_per_day`.
pub fn resin_crew(kind: WorksKind, grams_per_day: u64) -> Result<u64> {
    Ok(ResinWorksSettings::bundled()?
        .plant(kind)
        .ok_or_else(|| refusal(WorksRefusal::InvalidResinWorks))?
        .size
        .crew(grams_per_day))
}

/// A size of a resin works within what it can do, and a setting that suits
/// its kind.
pub(super) fn checked_resin(kind: WorksKind, grams_per_day: u64, state: &ResinState) -> Result<()> {
    let plant = ResinWorksSettings::bundled()?
        .plant(kind)
        .ok_or_else(|| refusal(WorksRefusal::InvalidResinWorks))?;
    if !plant.size.in_range(grams_per_day) {
        return Err(refusal(WorksRefusal::InvalidResinRate));
    }
    if (kind == WorksKind::PhenolicResinWorks) != state.phenolic.is_some() {
        return Err(refusal(WorksRefusal::InvalidResinWorks));
    }
    Ok(())
}

/// The method and the filling of a phenolic resin works (from the next day
/// when changed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhenolicSetting {
    pub method: PhenolicMethod,
    /// Wood flour filler (the warehouse's wood), about 45 % of the powder.
    pub filled: bool,
}

/// A resin works' setting: only the phenolic resin works has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResinState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phenolic: Option<PhenolicSetting>,
}

/// What kept a day short of the size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResinLimit {
    Wood,
    /// The warehouse's wood is of mixed or unknown kind.
    WoodKind,
    Methanol,
    MiddleOil,
    LightOil,
    Phenol,
    Formalin,
    LiquidAmmonia,
    SkimMilk,
    Fuel,
    Water,
    /// No road brings the merchants' chemicals from the city.
    ReagentRoad,
    /// The day's silver does not pay the merchants' chemicals.
    ReagentFunds,
    /// The day's silver does not pay the freight.
    Funds,
}

impl ResinLimit {
    pub fn code(self) -> &'static str {
        match self {
            Self::Wood => "wood",
            Self::WoodKind => "wood_kind",
            Self::Methanol => "methanol",
            Self::MiddleOil => "middle_oil",
            Self::LightOil => "light_oil",
            Self::Phenol => "phenol",
            Self::Formalin => "formalin",
            Self::LiquidAmmonia => "liquid_ammonia",
            Self::SkimMilk => "skim_milk",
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
            Self::Methanol => WorksReason::NoMethanol,
            Self::MiddleOil => WorksReason::NoMiddleOil,
            Self::LightOil => WorksReason::NoLightOil,
            Self::Phenol => WorksReason::NoPhenol,
            Self::Formalin => WorksReason::NoFormalin,
            Self::LiquidAmmonia => WorksReason::NoLiquidAmmonia,
            Self::SkimMilk => WorksReason::NoSkimMilk,
            Self::Fuel => WorksReason::NoFuel,
            Self::Water => WorksReason::NoWater,
            Self::ReagentRoad => WorksReason::NoReagentRoad,
            Self::ReagentFunds => WorksReason::NoReagentFunds,
            Self::Funds => WorksReason::OperatingFunds,
        }
    }
}

/// A resin works' running day, kg (water: t; money: silver).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResinRecord {
    /// The main feed taken (wood, methanol, middle oil, light oil's benzene,
    /// phenol, skim milk).
    pub feed_kg: f64,
    /// The other warehouse items taken and the merchants' chemicals bought,
    /// kg by code.
    pub used_kg: BTreeMap<String, f64>,
    pub coal_kg: f64,
    pub water_t: f64,
    /// What went to the river, the air and the dumps, kg by port.
    pub released_kg: BTreeMap<String, f64>,
    /// The merchants' chemicals, silver (the freight is the works' own).
    pub reagent_silver: u64,
    /// POLY1c-2.1: the pure chemical kg the works' own stock gave toward the
    /// day's chemicals, by code (the rest of `used_kg` was the merchants').
    #[serde(default)]
    pub own_kg: BTreeMap<String, f64>,
    pub limit: Option<ResinLimit>,
}

/// The warehouse's liquid ammonia as the hexamine's ammonia: the NH3 as aqueous
/// ammonia with the water it carries (every element kept).
fn hexa_ammonia_lot(lot: &Lot) -> Result<Lot> {
    let mut components = Vec::new();
    for c in &lot.components {
        match c {
            Component::Chemical { formula, mol, .. } if formula == "NH3" => {
                components.push(Component::Chemical {
                    record: chemifacta_core::resin::AMMONIA_AQ_SPECIES.into(),
                    formula: "NH3".into(),
                    phase: "aq".into(),
                    mol: *mol,
                });
            }
            Component::Chemical { formula, mol, .. } if formula == "H2O" => {
                components.push(Component::Chemical {
                    record: chemifacta_core::resin::WATER_SPECIES.into(),
                    formula: "H2O".into(),
                    phase: "l".into(),
                    mol: *mol,
                });
            }
            _ => return Err(error("the liquid ammonia is not ammonia and water")),
        }
    }
    let origin = if lot.origin.is_empty() {
        "warehouse-ammonia"
    } else {
        &lot.origin
    };
    Ok(Lot::new(
        chemifacta_core::resin::AMMONIA_AQ_RECORD,
        origin,
        components,
    ))
}

/// Elements (mol) and unanalysed masses (kg) of lots together.
pub(super) fn balance_of(lots: &[&Lot]) -> Result<BTreeMap<String, f64>> {
    let mut out = BTreeMap::new();
    for lot in lots {
        for (e, n) in lot.element_mol(elements()?).map_err(error)? {
            *out.entry(e).or_default() += n;
        }
        for (r, kg) in lot.unresolved_kg() {
            *out.entry(format!("unresolved:{r}")).or_default() += kg;
        }
    }
    Ok(out)
}

/// The definite chemicals of a lot as environmental amounts, kg, and the rest of
/// the lot.
type Chemicals = Vec<(Chemical, f64)>;
pub(super) fn chemicals_and_rest(lot: &Lot) -> Result<(Chemicals, Lot)> {
    let mut chemicals: BTreeMap<String, (Chemical, f64)> = BTreeMap::new();
    let mut rest = Vec::new();
    for c in &lot.components {
        match c {
            Component::Chemical {
                formula,
                phase,
                mol,
                ..
            } if *mol > 0.0 => {
                let phase = match phase.as_str() {
                    "g" => Phase::Gas,
                    "l" => Phase::Liquid,
                    "aq" => Phase::Aqueous,
                    "s" => Phase::Solid,
                    _ => {
                        rest.push(c.clone());
                        continue;
                    }
                };
                let chemical = Chemical::new(formula, phase)?;
                let kg = mol * molar_kg(formula)?;
                chemicals
                    .entry(format!("{formula}|{phase:?}"))
                    .and_modify(|e| e.1 += kg)
                    .or_insert((chemical, kg));
            }
            other => rest.push(other.clone()),
        }
    }
    Ok((
        chemicals.into_values().collect(),
        Lot::new(&lot.material, &lot.origin, rest),
    ))
}

/// Where a lot of waste goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Medium {
    River,
    Air,
    Land,
}

/// The draws of a day.
struct ResinPlan {
    grams: u64,
    /// The main feed and the other warehouse items, by item.
    feeds: Vec<(&'static str, ItemPlan)>,
    heat_j: f64,
    coal_kg: f64,
    /// What the warehouse gives toward the day's chemicals (the merchants' rest
    /// is bought at the price, silver).
    own: OwnReagents,
    reagent_silver: u64,
    freight: f64,
}

/// What a kind's day needs, worked out from the feeds' previews.
struct Need {
    feeds: Vec<(&'static str, ItemPlan)>,
    heat_j: f64,
    water_kg: f64,
    reagents: Vec<(&'static str, f64)>,
}

/// What a day made, to the record.
#[derive(Default)]
struct Made {
    feed_kg: f64,
    used_kg: BTreeMap<String, f64>,
    outputs_kg: BTreeMap<String, f64>,
    released_kg: BTreeMap<String, f64>,
    heat_j: f64,
    /// Water drawn from the river, kg, and what of it stays in the products.
    water_kg: f64,
    kept_water_kg: f64,
}

impl RegionalIndustry {
    /// The port of milk: the day's skim milk bought in the region arrives in
    /// the warehouse (its city).
    pub fn receive_skim_milk(&mut self, micrograms: u128, day: u64) -> Result<()> {
        if micrograms == 0 {
            return Ok(());
        }
        let kg = micrograms as f64 / 1e9;
        let lot = plant::skim_milk_works_lot(kg, &format!("dairy-day-{day}"), tables()?)
            .map_err(error)?;
        self.works_account.inputs.add_lot(&lot)?;
        self.store_add_at(SKIM_MILK, lot, None)
    }

    pub(super) fn resin_works_ready(
        &self,
        works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let held = |item: &str| -> Result<bool> { Ok(self.works_item_kg(item)? > 0.0) };
        let state = works
            .resin
            .ok_or_else(|| error("resin works without its settings"))?;
        Ok(match works.kind {
            WorksKind::WoodDistillery if self.wood_item(true).is_none() => {
                // POLY1c-2.1: only wood that still knows its kind.
                Err(if self.wood_item(false).is_some() {
                    WorksReason::WoodKindUnknown
                } else {
                    WorksReason::NoMaterial
                })
            }
            WorksKind::FormalinWorks if !held(METHANOL)? => Err(WorksReason::NoMethanol),
            WorksKind::TarPhenolWorks if !held(TAR_MIDDLE_OIL)? => Err(WorksReason::NoMiddleOil),
            WorksKind::SyntheticPhenolWorks if !held(TAR_LIGHT_OIL)? => {
                Err(WorksReason::NoLightOil)
            }
            WorksKind::PhenolicResinWorks => {
                let setting = state
                    .phenolic
                    .ok_or_else(|| error("phenolic resin works without its method"))?;
                if !held(PHENOL)? {
                    Err(WorksReason::NoPhenol)
                } else if !held(FORMALIN)? {
                    Err(WorksReason::NoFormalin)
                } else if setting.method == PhenolicMethod::NovolakHexa && !held(LIQUID_AMMONIA)? {
                    Err(WorksReason::NoLiquidAmmonia)
                } else if setting.filled && self.wood_item(false).is_none() {
                    Err(WorksReason::NoMaterial)
                } else {
                    Ok(())
                }
            }
            WorksKind::CaseinPlasticWorks => {
                if !held(SKIM_MILK)? {
                    Err(WorksReason::NoSkimMilk)
                } else if !held(FORMALIN)? {
                    Err(WorksReason::NoFormalin)
                } else {
                    Ok(())
                }
            }
            _ => Ok(()),
        })
    }

    /// A preview of `kg` of a warehouse item, with the plan of its haul.
    pub(super) fn preview_feed(
        &self,
        item: &'static str,
        kg: f64,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<Option<(ItemPlan, Lot)>> {
        let plan = self.plan_item(road, region, item, kg, to)?;
        if short_of(plan.kg, kg) {
            return Ok(None);
        }
        let Some(preview) = self.dry_store_take(item, plan.kg)? else {
            return Ok(None);
        };
        Ok(Some((plan, preview)))
    }

    /// What a day of `grams` of the kind's main feed needs, or what falls short.
    fn resin_need(
        &self,
        works: &Works,
        grams: u64,
        road: &mut Haul,
        region: &Region,
    ) -> Result<std::result::Result<Need, ResinLimit>> {
        let t = tables()?;
        let settings = ResinWorksSettings::bundled()?;
        let to = works.position;
        let kg = grams as f64 / 1000.0;
        let cooling = kg
            * settings
                .plant(works.kind)
                .ok_or_else(|| error("resin works settings"))?
                .water_kg_per_kg;
        let state = works
            .resin
            .ok_or_else(|| error("resin works without its settings"))?;
        let refused = |e: ResinError, limit: ResinLimit| -> Result<ResinLimit> {
            match e {
                ResinError::Refused(_) => Ok(limit),
                other => Err(error(other)),
            }
        };
        Ok(match works.kind {
            WorksKind::WoodDistillery => {
                let Some(item) = self.wood_item(true) else {
                    return Ok(Err(if self.wood_item(false).is_some() {
                        ResinLimit::WoodKind
                    } else {
                        ResinLimit::Wood
                    }));
                };
                let Some((plan, preview)) = self.preview_feed(item, kg, road, region, to)? else {
                    return Ok(Err(ResinLimit::Wood));
                };
                match plant::run_wood_distillery(&preview, t) {
                    Ok(batch) => Ok(Need {
                        feeds: vec![(item, plan)],
                        heat_j: batch.net_fuel_heat_j,
                        water_kg: cooling,
                        reagents: Vec::new(),
                    }),
                    Err(e) => Err(refused(e, ResinLimit::WoodKind)?),
                }
            }
            WorksKind::FormalinWorks => {
                let Some((plan, preview)) = self.preview_feed(METHANOL, kg, road, region, to)?
                else {
                    return Ok(Err(ResinLimit::Methanol));
                };
                match plant::run_formalin_works(&preview, t) {
                    Ok(batch) => Ok(Need {
                        feeds: vec![(METHANOL, plan)],
                        heat_j: batch.fuel_heat_j,
                        water_kg: cooling + batch.scrubber_water_kg,
                        reagents: Vec::new(),
                    }),
                    Err(e) => Err(refused(e, ResinLimit::Methanol)?),
                }
            }
            WorksKind::TarPhenolWorks => {
                let Some((plan, preview)) =
                    self.preview_feed(TAR_MIDDLE_OIL, kg, road, region, to)?
                else {
                    return Ok(Err(ResinLimit::MiddleOil));
                };
                let need = match plant::tar_phenol_requirements(&preview, t) {
                    Ok(need) => need,
                    Err(e) => return Ok(Err(refused(e, ResinLimit::MiddleOil)?)),
                };
                let (naoh_kg, naoh_water, acid_kg, acid_water) = tar_reagents(&need, settings)?;
                match plant::run_tar_phenol_works(
                    &preview,
                    need.naoh_mol,
                    naoh_water,
                    need.h2so4_mol,
                    acid_water,
                    t,
                ) {
                    Ok(batch) => Ok(Need {
                        feeds: vec![(TAR_MIDDLE_OIL, plan)],
                        heat_j: batch.fuel_heat_j,
                        water_kg: cooling + naoh_water + acid_water,
                        reagents: vec![(CAUSTIC_SODA_REAGENT, naoh_kg), (SULFURIC_ACID, acid_kg)],
                    }),
                    Err(e) => Err(refused(e, ResinLimit::MiddleOil)?),
                }
            }
            WorksKind::SyntheticPhenolWorks => {
                // The light oil to take carries `kg` of benzene.
                let Some(held) = self.works_store.get(TAR_LIGHT_OIL) else {
                    return Ok(Err(ResinLimit::LightOil));
                };
                let held_kg = lot_kg(held)?;
                let benzene_kg =
                    plant::lot_chemical_kg(held, chemifacta_core::resin::BENZENE_RECORD, t)
                        .map_err(error)?;
                if benzene_kg <= 0.0 || held_kg <= 0.0 {
                    return Ok(Err(ResinLimit::LightOil));
                }
                let oil_kg = kg * held_kg / benzene_kg;
                let Some((plan, preview)) =
                    self.preview_feed(TAR_LIGHT_OIL, oil_kg, road, region, to)?
                else {
                    return Ok(Err(ResinLimit::LightOil));
                };
                let need = plant::synthetic_phenol_requirements(kg, t).map_err(error)?;
                match plant::run_synthetic_phenol_works(&preview, 1.0, 0.0, 0.0, t) {
                    Ok(batch) => {
                        debug_assert!((batch.benzene_kg - kg).abs() <= 1e-6 * kg.max(1.0));
                        Ok(Need {
                            feeds: vec![(TAR_LIGHT_OIL, plan)],
                            heat_j: batch.fuel_heat_j,
                            water_kg: cooling,
                            reagents: vec![
                                (SULFURIC_ACID, need.h2so4_total_mol * molar_kg("H2SO4")?),
                                (SLAKED_LIME, need.cao_lime_mol * molar_kg("Ca(OH)2")?),
                                (SODA_ASH, need.soda_ash_mol * molar_kg("Na2CO3")?),
                                (CAUSTIC_SODA_REAGENT, need.naoh_mol * molar_kg("NaOH")?),
                            ],
                        })
                    }
                    Err(e) => Err(refused(e, ResinLimit::LightOil)?),
                }
            }
            WorksKind::PhenolicResinWorks => {
                let setting = state
                    .phenolic
                    .ok_or_else(|| error("phenolic resin works without its method"))?;
                let Some((phenol_plan, phenol)) =
                    self.preview_feed(PHENOL, kg, road, region, to)?
                else {
                    return Ok(Err(ResinLimit::Phenol));
                };
                let need = match plant::phenolic_requirements(kg, setting.method, setting.filled, t)
                {
                    Ok(need) => need,
                    Err(e) => return Ok(Err(refused(e, ResinLimit::Phenol)?)),
                };
                let Some((formalin_plan, formalin)) =
                    self.preview_feed(FORMALIN, need.total_formalin_kg, road, region, to)?
                else {
                    return Ok(Err(ResinLimit::Formalin));
                };
                let mut feeds = vec![(PHENOL, phenol_plan), (FORMALIN, formalin_plan)];
                let mut ammonia = None;
                if setting.method == PhenolicMethod::NovolakHexa {
                    let nh3_kg = need.nh3_mol * molar_kg("NH3")?;
                    let Some(held) = self.works_store.get(LIQUID_AMMONIA) else {
                        return Ok(Err(ResinLimit::LiquidAmmonia));
                    };
                    let share = ammonia_share(held)?;
                    if share <= 0.0 {
                        return Ok(Err(ResinLimit::LiquidAmmonia));
                    }
                    let Some((plan, preview)) =
                        self.preview_feed(LIQUID_AMMONIA, nh3_kg / share, road, region, to)?
                    else {
                        return Ok(Err(ResinLimit::LiquidAmmonia));
                    };
                    ammonia = Some(hexa_ammonia_lot(&preview)?);
                    feeds.push((LIQUID_AMMONIA, plan));
                }
                let mut wood = None;
                if setting.filled {
                    let Some(item) = self.wood_item(false) else {
                        return Ok(Err(ResinLimit::Wood));
                    };
                    let Some((plan, preview)) =
                        self.preview_feed(item, need.wood_flour_kg, road, region, to)?
                    else {
                        return Ok(Err(ResinLimit::Wood));
                    };
                    wood = Some(preview);
                    feeds.push((item, plan));
                }
                match plant::run_phenolic_resin_works(
                    &phenol,
                    &formalin,
                    ammonia.as_ref(),
                    wood.as_ref(),
                    setting.method,
                    setting.filled,
                    t,
                ) {
                    Ok(batch) => Ok(Need {
                        feeds,
                        heat_j: batch.fuel_heat_j,
                        water_kg: cooling,
                        reagents: Vec::new(),
                    }),
                    Err(e) => Err(refused(e, ResinLimit::Phenol)?),
                }
            }
            WorksKind::CaseinPlasticWorks => {
                let Some((milk_plan, milk)) = self.preview_feed(SKIM_MILK, kg, road, region, to)?
                else {
                    return Ok(Err(ResinLimit::SkimMilk));
                };
                let need = match plant::casein_plastic_requirements(kg, t) {
                    Ok(need) => need,
                    Err(e) => return Ok(Err(refused(e, ResinLimit::SkimMilk)?)),
                };
                let Some((formalin_plan, formalin)) =
                    self.preview_feed(FORMALIN, need.formalin_kg, road, region, to)?
                else {
                    return Ok(Err(ResinLimit::Formalin));
                };
                let acid_water =
                    need.h2so4_kg * (1.0 / settings.merchant.acid_solution_wt_fraction - 1.0);
                match plant::run_casein_plastic_works(
                    &milk,
                    need.h2so4_kg,
                    acid_water,
                    &formalin,
                    t,
                ) {
                    Ok(batch) => Ok(Need {
                        feeds: vec![(SKIM_MILK, milk_plan), (FORMALIN, formalin_plan)],
                        heat_j: batch.fuel_heat_j,
                        water_kg: cooling + acid_water + batch.dilution_water_kg,
                        reagents: vec![(SULFURIC_ACID, need.h2so4_kg)],
                    }),
                    Err(e) => Err(refused(e, ResinLimit::SkimMilk)?),
                }
            }
            _ => return Err(error("not a resin works")),
        })
    }

    /// The draws of a day of `grams` of the kind's main feed, or what falls
    /// short.
    fn resin_day(
        &self,
        works: &Works,
        grams: u64,
        road: &mut Haul,
        region: &Region,
        node: u32,
        available: u64,
    ) -> Result<std::result::Result<ResinPlan, ResinLimit>> {
        let settings = ResinWorksSettings::bundled()?;
        let pos = works.position;
        let need = match self.resin_need(works, grams, road, region)? {
            Ok(need) => need,
            Err(limit) => return Ok(Err(limit)),
        };
        let mut freight: f64 = need.feeds.iter().map(|(_, p)| p.freight).sum();
        // POLY1c-2.1: the warehouse's chemicals first, the merchants' the rest.
        let own = self.plan_own_reagents(&need.reagents, road, region, pos)?;
        freight += own.freight;
        let merchant = own.merchant(&need.reagents);
        let reagent_kg: f64 = merchant.iter().map(|(_, kg)| kg).sum();
        let mut reagent_silver = 0u64;
        if reagent_kg > 0.0 {
            let city = road.city;
            let Some(rate) = road.per_kg(region, city, pos)? else {
                return Ok(Err(ResinLimit::ReagentRoad));
            };
            freight += reagent_kg * rate;
            for (code, kg) in &merchant {
                reagent_silver += charge_value(kg * settings.price(code))?;
            }
        }
        let mut coal_kg = 0.0;
        if need.heat_j > HEAT_TRACE_J {
            let Some((combustion, reach)) = self.fuel_supply(KilnFuel::Coal, road, region, pos)?
            else {
                return Ok(Err(ResinLimit::Fuel));
            };
            coal_kg = need.heat_j / combustion;
            if coal_kg > reach + 1e-6 {
                return Ok(Err(ResinLimit::Fuel));
            }
            freight += self
                .fuel_take(KilnFuel::Coal, coal_kg, road, region, pos)?
                .freight();
        }
        let water_kg = need.water_kg + own.water_kg;
        if water_kg > 0.0 && water_kg + 1.0 > self.river_kg(node) {
            return Ok(Err(ResinLimit::Water));
        }
        if reagent_silver > available {
            return Ok(Err(ResinLimit::ReagentFunds));
        }
        if reagent_silver + charge_value(freight)? > available {
            return Ok(Err(ResinLimit::Funds));
        }
        Ok(Ok(ResinPlan {
            grams,
            feeds: need.feeds,
            heat_j: need.heat_j,
            coal_kg,
            own,
            reagent_silver,
            freight,
        }))
    }

    /// Send a lot of waste where it goes: its definite chemicals into the river's
    /// water or the air (the environment's own accounts), the rest to a held
    /// release. Returns its mass, kg.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn resin_waste(
        &mut self,
        works: &Works,
        node: u32,
        port: &str,
        to: Medium,
        lot: Lot,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<f64> {
        let kg = lot_kg(&lot)?;
        if lot.components.is_empty() {
            return Ok(0.0);
        }
        let (chemicals, rest) = match to {
            Medium::Land => (Vec::new(), lot),
            _ => chemicals_and_rest(&lot)?,
        };
        if !chemicals.is_empty() {
            match to {
                Medium::Air => self.emit_flue(works, port, chemicals, day, emissions)?,
                _ => {
                    let stock = kg_stock(chemicals)?;
                    self.emit_water(works, node, port, stock, day, emissions)?;
                }
            }
        }
        if !rest.components.is_empty() {
            let release = match to {
                Medium::River => ReleaseTo::River,
                Medium::Air => ReleaseTo::Air,
                Medium::Land => ReleaseTo::Land,
            };
            self.release_lot(works.id, port, release, works.position, rest, day)?;
        }
        Ok(kg)
    }

    /// The merchants' chemicals a day used: the difference of its outputs and its
    /// feeds (less the oxygen and the river's water already counted), taken into
    /// the works' account. A negative difference is an error: a day may not lose
    /// mass or an element.
    pub(super) fn resin_external_inputs(
        &mut self,
        feeds: &[&Lot],
        outputs: &[&Lot],
        counted: &[&Lot],
        kept_water_kg: f64,
        what: &str,
        own: Option<(&Works, u64)>,
    ) -> Result<()> {
        let out = balance_of(outputs)?;
        let mut inn = balance_of(feeds)?;
        for (k, v) in balance_of(counted)? {
            *inn.entry(k).or_default() += v;
        }
        let water_mol = kept_water_kg / molar_kg("H2O")?;
        *inn.entry("H".into()).or_default() += 2.0 * water_mol;
        *inn.entry("O".into()).or_default() += water_mol;
        let keys: std::collections::BTreeSet<String> =
            out.keys().chain(inn.keys()).cloned().collect();
        // What the works' own chemicals gave beyond the day's use (the plan's
        // amounts are the requirements', the run's a hair less) goes to the dump.
        let mut surplus: BTreeMap<String, f64> = BTreeMap::new();
        for key in keys {
            let x = out.get(&key).copied().unwrap_or(0.0);
            let y = inn.get(&key).copied().unwrap_or(0.0);
            let diff = x - y;
            let scale = x.abs().max(y.abs()).max(1.0);
            if diff < -BALANCE_TOLERANCE * scale {
                if own.is_some() && diff >= -SURPLUS_TOLERANCE * scale {
                    surplus.insert(key, -diff);
                    continue;
                }
                return Err(error(format!(
                    "{what}: {key} {y} -> {x} (feeds {inn:?}, outputs {out:?})"
                )));
            }
            if diff > 0.0 {
                if let Some(label) = key.strip_prefix("unresolved:") {
                    *self
                        .works_account
                        .inputs
                        .unresolved_kg
                        .entry(label.to_owned())
                        .or_default() += diff;
                } else {
                    *self
                        .works_account
                        .inputs
                        .element_mol
                        .entry(key)
                        .or_default() += diff;
                }
            }
        }
        if let Some((works, day)) = own
            && !surplus.is_empty()
        {
            let lot = super::resin_own::rest_lot("resin-reagent-surplus", &surplus)?;
            if let Some(lot) = lot {
                self.release_lot(
                    works.id,
                    "resin-reagent-solids",
                    ReleaseTo::Land,
                    works.position,
                    lot,
                    day,
                )?;
            }
        }
        Ok(())
    }

    /// One day of a resin works (see the module notes).
    pub(super) fn step_resin_works(
        &mut self,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let t = tables()?;
        let pos = works.position;
        let node = self.water_node_at_works(pos)?;
        let full = works.grams_per_day;
        let (plan, limit) = {
            let mut try_day =
                |grams: u64| self.resin_day(works, grams, at.road, at.region, node, at.available);
            match try_day(full)? {
                Ok(plan) => (plan, None),
                Err(mut short) => {
                    let (mut low, mut high) = (0, full);
                    let mut best: Option<ResinPlan> = None;
                    while high - low > (full / 1_000_000).max(1) {
                        let mid = low + (high - low) / 2;
                        match try_day(mid)? {
                            Ok(plan) => {
                                low = plan.grams;
                                best = Some(plan);
                            }
                            Err(s) => {
                                high = mid;
                                short = s;
                            }
                        }
                    }
                    match best {
                        Some(plan) => (plan, Some(short)),
                        None => return Ok(Err(short.reason())),
                    }
                }
            }
        };

        // Take the feeds the plan found.
        let mut lots: BTreeMap<&'static str, Lot> = BTreeMap::new();
        for (item, item_plan) in &plan.feeds {
            let lot = self
                .store_take_parts(item, &item_plan.parts)?
                .ok_or_else(|| error(format!("resin works {item}")))?;
            lots.insert(item, lot);
        }
        let state = works
            .resin
            .ok_or_else(|| error("resin works without its settings"))?;
        let settings = ResinWorksSettings::bundled()?;
        let mut made = Made::default();
        let main = plan.feeds[0].0;
        made.feed_kg = lot_kg(&lots[main])?;
        let kg = made.feed_kg;
        // The cooling water follows the size the day planned (the benzene of the
        // synthetic phenol works, not the light oil that carries it).
        let cooling = plan.grams as f64 / 1000.0
            * settings
                .plant(works.kind)
                .ok_or_else(|| error("resin works settings"))?
                .water_kg_per_kg;
        made.water_kg = cooling;
        // The day's chemicals as the feeds taken ask for them (the plan's are the
        // same to a rounding of the draws).
        let reagents = actual_reagents(works.kind, &lots, settings)?;
        for (code, reagent_kg) in &reagents {
            made.used_kg.insert((*code).to_owned(), *reagent_kg);
        }
        // POLY1c-2.1: the warehouse's chemicals, the merchants' the rest.
        let taken = self.take_own_reagents(works, &plan.own, &reagents, day)?;
        made.water_kg += taken.slaking_kg;
        let with_own = |base: &[&Lot]| -> Vec<Lot> {
            base.iter()
                .map(|l| (*l).clone())
                .chain(taken.pure.iter().cloned())
                .collect()
        };
        let oil_origin = |lot: &Lot| lot.material.clone();

        match works.kind {
            WorksKind::WoodDistillery => {
                let batch: WoodDistilleryBatch =
                    plant::run_wood_distillery(&lots[main], t).map_err(error)?;
                made.heat_j = batch.net_fuel_heat_j;
                self.burn_oil(
                    works,
                    "retort-gas-flue",
                    &batch.fuel_gas_elements,
                    day,
                    emissions,
                )?;
                made.released_kg.insert(
                    "retort-gas-flue".into(),
                    batch.fuel_gas_elements.iter().try_fold(0.0, |kg, (e, n)| {
                        Ok::<_, RegionalError>(kg + n * molar_kg(e)?)
                    })?,
                );
                let WoodDistilleryBatch {
                    charcoal,
                    methanol,
                    acetic_acid,
                    wood_tar,
                    decomp_water,
                    ..
                } = batch;
                let water_kg = self.resin_waste(
                    works,
                    node,
                    "retort-water",
                    Medium::River,
                    decomp_water,
                    day,
                    emissions,
                )?;
                made.released_kg.insert("retort-water".into(), water_kg);
                for (item, lot) in [
                    (CHARCOAL, charcoal),
                    (METHANOL, methanol),
                    (ACETIC_ACID, acetic_acid),
                    (WOOD_TAR, wood_tar),
                ] {
                    made.outputs_kg.insert(item.to_owned(), lot_kg(&lot)?);
                    self.store_add_at(item, lot, Some(pos))?;
                }
            }
            WorksKind::FormalinWorks => {
                let batch: FormalinWorksBatch =
                    plant::run_formalin_works(&lots[METHANOL], t).map_err(error)?;
                made.heat_j = batch.fuel_heat_j;
                made.water_kg += batch.scrubber_water_kg;
                made.kept_water_kg = batch.scrubber_water_kg;
                self.works_account.inputs.add_lot(&batch.o2_in)?;
                let FormalinWorksBatch {
                    formalin, offgas, ..
                } = batch;
                let kg_off = self.resin_waste(
                    works,
                    node,
                    "formalin-offgas",
                    Medium::Air,
                    offgas,
                    day,
                    emissions,
                )?;
                made.released_kg.insert("formalin-offgas".into(), kg_off);
                made.outputs_kg
                    .insert(FORMALIN.to_owned(), lot_kg(&formalin)?);
                self.store_add_at(FORMALIN, formalin, Some(pos))?;
            }
            WorksKind::TarPhenolWorks => {
                let need =
                    plant::tar_phenol_requirements(&lots[TAR_MIDDLE_OIL], t).map_err(error)?;
                let (_, naoh_water, _, acid_water) = tar_reagents(&need, settings)?;
                let batch: TarPhenolBatch = plant::run_tar_phenol_works(
                    &lots[TAR_MIDDLE_OIL],
                    need.naoh_mol,
                    naoh_water,
                    need.h2so4_mol,
                    acid_water,
                    t,
                )
                .map_err(error)?;
                made.heat_j = batch.fuel_heat_j;
                made.water_kg += naoh_water + acid_water;
                made.kept_water_kg = naoh_water + acid_water;
                let TarPhenolBatch {
                    phenol,
                    dephenolated_oil,
                    spent_liquor,
                    ..
                } = batch;
                let feeds = with_own(&[&lots[TAR_MIDDLE_OIL]]);
                self.resin_external_inputs(
                    &feeds.iter().collect::<Vec<_>>(),
                    &[&phenol, &dephenolated_oil, &spent_liquor],
                    &[],
                    made.kept_water_kg,
                    "tar acid works",
                    taken.pure.as_ref().map(|_| (works, day)),
                )?;
                let liquor_kg = self.resin_waste(
                    works,
                    node,
                    "tar-acid-liquor",
                    Medium::River,
                    spent_liquor,
                    day,
                    emissions,
                )?;
                made.released_kg.insert("tar-acid-liquor".into(), liquor_kg);
                for (item, lot) in [(PHENOL, phenol), (TAR_HEAVY_OIL, dephenolated_oil)] {
                    made.outputs_kg.insert(item.to_owned(), lot_kg(&lot)?);
                    self.store_add_at(item, lot, Some(pos))?;
                }
            }
            WorksKind::SyntheticPhenolWorks => {
                let batch: SyntheticPhenolWorksBatch =
                    plant::run_synthetic_phenol_works(&lots[TAR_LIGHT_OIL], 1.0, 0.0, 0.0, t)
                        .map_err(error)?;
                made.heat_j = batch.fuel_heat_j;
                let SyntheticPhenolWorksBatch {
                    phenol,
                    residual_oil,
                    solid_cake,
                    spent_liquor,
                    ..
                } = batch;
                // What is left of the light oil is light oil still.
                let residual_oil = Lot::new(
                    &oil_origin(&lots[TAR_LIGHT_OIL]),
                    &residual_oil.origin,
                    residual_oil.components,
                );
                let feeds = with_own(&[&lots[TAR_LIGHT_OIL]]);
                self.resin_external_inputs(
                    &feeds.iter().collect::<Vec<_>>(),
                    &[&phenol, &residual_oil, &solid_cake, &spent_liquor],
                    &[],
                    0.0,
                    "synthetic phenol works",
                    taken.pure.as_ref().map(|_| (works, day)),
                )?;
                let cake_kg = self.resin_waste(
                    works,
                    node,
                    "sulfonation-cake",
                    Medium::Land,
                    solid_cake,
                    day,
                    emissions,
                )?;
                made.released_kg.insert("sulfonation-cake".into(), cake_kg);
                let liquor_kg = self.resin_waste(
                    works,
                    node,
                    "fusion-liquor",
                    Medium::River,
                    spent_liquor,
                    day,
                    emissions,
                )?;
                made.released_kg.insert("fusion-liquor".into(), liquor_kg);
                for (item, lot) in [(PHENOL, phenol), (TAR_LIGHT_OIL, residual_oil)] {
                    made.outputs_kg.insert(item.to_owned(), lot_kg(&lot)?);
                    self.store_add_at(item, lot, Some(pos))?;
                }
            }
            WorksKind::PhenolicResinWorks => {
                let setting = state
                    .phenolic
                    .ok_or_else(|| error("phenolic resin works without its method"))?;
                let ammonia = match lots.get(LIQUID_AMMONIA) {
                    Some(lot) => Some(hexa_ammonia_lot(lot)?),
                    None => None,
                };
                let batch: PhenolicResinBatch = plant::run_phenolic_resin_works(
                    &lots[PHENOL],
                    &lots[FORMALIN],
                    ammonia.as_ref(),
                    lots.iter().find(|(k, _)| is_wood_item(k)).map(|(_, l)| l),
                    setting.method,
                    setting.filled,
                    t,
                )
                .map_err(error)?;
                made.heat_j = batch.fuel_heat_j;
                for (item, lot) in &lots {
                    if *item != PHENOL {
                        made.used_kg.insert((*item).to_owned(), lot_kg(lot)?);
                    }
                }
                let PhenolicResinBatch {
                    product,
                    condensate_liquor,
                    cure_offgas,
                    ..
                } = batch;
                let feeds: Vec<&Lot> = lots.values().collect();
                self.resin_external_inputs(
                    &feeds,
                    &[&product, &condensate_liquor, &cure_offgas],
                    &[],
                    0.0,
                    "phenolic resin works",
                    None,
                )?;
                let liquor_kg = self.resin_waste(
                    works,
                    node,
                    "resin-condensate",
                    Medium::River,
                    condensate_liquor,
                    day,
                    emissions,
                )?;
                made.released_kg
                    .insert("resin-condensate".into(), liquor_kg);
                let gas_kg = self.resin_waste(
                    works,
                    node,
                    "resin-cure-offgas",
                    Medium::Air,
                    cure_offgas,
                    day,
                    emissions,
                )?;
                made.released_kg.insert("resin-cure-offgas".into(), gas_kg);
                made.outputs_kg
                    .insert(PHENOLIC_RESIN.to_owned(), lot_kg(&product)?);
                self.store_add_at(PHENOLIC_RESIN, product, Some(pos))?;
            }
            WorksKind::CaseinPlasticWorks => {
                let need = plant::casein_plastic_requirements(kg, t).map_err(error)?;
                let acid_water =
                    need.h2so4_kg * (1.0 / settings.merchant.acid_solution_wt_fraction - 1.0);
                let batch: CaseinPlasticWorksBatch = plant::run_casein_plastic_works(
                    &lots[SKIM_MILK],
                    need.h2so4_kg,
                    acid_water,
                    &lots[FORMALIN],
                    t,
                )
                .map_err(error)?;
                made.heat_j = batch.fuel_heat_j;
                made.water_kg += acid_water + batch.dilution_water_kg;
                made.kept_water_kg = acid_water + batch.dilution_water_kg;
                made.used_kg
                    .insert(FORMALIN.to_owned(), lot_kg(&lots[FORMALIN])?);
                let CaseinPlasticWorksBatch {
                    plastic,
                    whey,
                    spent_bath,
                    ..
                } = batch;
                let feeds = with_own(&[&lots[SKIM_MILK], &lots[FORMALIN]]);
                self.resin_external_inputs(
                    &feeds.iter().collect::<Vec<_>>(),
                    &[&plastic, &whey, &spent_bath],
                    &[],
                    made.kept_water_kg,
                    "casein plastic works",
                    taken.pure.as_ref().map(|_| (works, day)),
                )?;
                let whey_kg = self.resin_waste(
                    works,
                    node,
                    "casein-whey",
                    Medium::River,
                    whey,
                    day,
                    emissions,
                )?;
                made.released_kg.insert("casein-whey".into(), whey_kg);
                let bath_kg = self.resin_waste(
                    works,
                    node,
                    "casein-spent-bath",
                    Medium::River,
                    spent_bath,
                    day,
                    emissions,
                )?;
                made.released_kg.insert("casein-spent-bath".into(), bath_kg);
                made.outputs_kg
                    .insert(CASEIN_PLASTIC.to_owned(), lot_kg(&plastic)?);
                self.store_add_at(CASEIN_PLASTIC, plastic, Some(pos))?;
            }
            _ => return Err(error("not a resin works")),
        }

        // The heat the wastes did not give: coal.
        let mut coal_kg = 0.0;
        if plan.coal_kg > 0.0 {
            let draw = self.fuel_take(KilnFuel::Coal, plan.coal_kg, at.road, at.region, pos)?;
            let coal = self
                .take_fuel(&draw)?
                .ok_or_else(|| error("resin works coal"))?;
            coal_kg = lot_kg(&coal)?;
            self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;
        }
        debug_assert!((made.heat_j - plan.heat_j).abs() <= 1e-6 * plan.heat_j.max(1.0));
        // The river's water: drawn whole, what stays in the products kept.
        let parcel = self.draw_river(node, made.water_kg)?;
        let water_t = self.return_river(
            works,
            node,
            parcel,
            made.kept_water_kg + taken.slaking_kg,
            "resin-works-water",
            day,
            emissions,
        )?;
        let record = ResinRecord {
            feed_kg: made.feed_kg,
            used_kg: made.used_kg,
            coal_kg,
            water_t,
            released_kg: made.released_kg,
            reagent_silver: plan.reagent_silver,
            own_kg: taken.used_kg.clone(),
            limit,
        };
        Ok(Ok((
            WorksRecord {
                input_kg: made.feed_kg,
                outputs_kg: made.outputs_kg,
                resin: Some(record),
                ..WorksRecord::empty(day)
            },
            charge_value(plan.freight)?,
        )))
    }

    // ------------------------------------------------------- the player's

    /// 「見積もる」 for a resin works.
    pub fn quote_resin_works(
        &self,
        economy: &crate::Economy,
        kind: WorksKind,
        position: Position,
        grams_per_day: u64,
        state: ResinState,
    ) -> Result<WorksQuote> {
        checked_resin(kind, grams_per_day, &state)?;
        self.check_land(position)?;
        let plant = ResinWorksSettings::bundled()?
            .plant(kind)
            .ok_or_else(|| refusal(WorksRefusal::InvalidResinWorks))?;
        let mut quote = self.electric_quote(
            economy,
            kind,
            position,
            plant.size.construction_silver(grams_per_day)?,
            plant.size.crew(grams_per_day),
        )?;
        quote.grams_per_day = grams_per_day;
        quote.resin = Some(state);
        Ok(quote)
    }

    /// 「建設する」 for a resin works.
    #[allow(clippy::too_many_arguments)]
    pub fn build_resin_works_in(
        &mut self,
        region: &Region,
        kind: WorksKind,
        position: Position,
        grams_per_day: u64,
        state: ResinState,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_resin_works(economy, kind, position, grams_per_day, state)?;
        self.insert_quoted_works(region, economy, ledger_region, false, quote)
    }

    /// A phenolic resin works' method and filling (from the next day).
    pub fn set_phenolic_resin_works(&mut self, id: u64, setting: PhenolicSetting) -> Result<()> {
        let works = self.works_mut(id)?;
        if works.kind != WorksKind::PhenolicResinWorks {
            return Err(refusal(WorksRefusal::InvalidResinWorks));
        }
        works.resin = Some(ResinState {
            phenolic: Some(setting),
        });
        Ok(())
    }
}

/// The merchants' caustic soda and oil of vitriol of a day at the tar acid works,
/// kg, with the water that makes the caustic soda a 15 % solution and the acid
/// a solution of the set strength.
fn tar_reagents(
    need: &plant::TarPhenolRequirements,
    settings: &ResinWorksSettings,
) -> Result<(f64, f64, f64, f64)> {
    let naoh_kg = need.naoh_mol * molar_kg("NaOH")?;
    let naoh_water = naoh_kg * (1.0 / 0.15 - 1.0);
    let acid_kg = need.h2so4_mol * molar_kg("H2SO4")?;
    let acid_water = acid_kg * (1.0 / settings.merchant.acid_solution_wt_fraction - 1.0);
    Ok((naoh_kg, naoh_water, acid_kg, acid_water))
}

/// The chemicals (pure kg by code) a day's feeds ask for.
fn actual_reagents(
    kind: WorksKind,
    lots: &BTreeMap<&'static str, Lot>,
    settings: &ResinWorksSettings,
) -> Result<Vec<(&'static str, f64)>> {
    let t = tables()?;
    Ok(match kind {
        WorksKind::TarPhenolWorks => {
            let need = plant::tar_phenol_requirements(&lots[TAR_MIDDLE_OIL], t).map_err(error)?;
            let (naoh_kg, _, acid_kg, _) = tar_reagents(&need, settings)?;
            vec![(CAUSTIC_SODA_REAGENT, naoh_kg), (SULFURIC_ACID, acid_kg)]
        }
        WorksKind::SyntheticPhenolWorks => {
            let benzene_kg = plant::lot_chemical_kg(
                &lots[TAR_LIGHT_OIL],
                chemifacta_core::resin::BENZENE_RECORD,
                t,
            )
            .map_err(error)?;
            let need = plant::synthetic_phenol_requirements(benzene_kg, t).map_err(error)?;
            vec![
                (SULFURIC_ACID, need.h2so4_total_mol * molar_kg("H2SO4")?),
                (SLAKED_LIME, need.cao_lime_mol * molar_kg("Ca(OH)2")?),
                (SODA_ASH, need.soda_ash_mol * molar_kg("Na2CO3")?),
                (CAUSTIC_SODA_REAGENT, need.naoh_mol * molar_kg("NaOH")?),
            ]
        }
        WorksKind::CaseinPlasticWorks => {
            let need =
                plant::casein_plastic_requirements(lot_kg(&lots[SKIM_MILK])?, t).map_err(error)?;
            vec![(SULFURIC_ACID, need.h2so4_kg)]
        }
        _ => Vec::new(),
    })
}

/// The share of NH3 in the warehouse's liquid ammonia by mass.
fn ammonia_share(lot: &Lot) -> Result<f64> {
    let total = lot_kg(lot)?;
    let nh3: f64 = lot
        .components
        .iter()
        .filter_map(|c| match c {
            Component::Chemical { formula, mol, .. } if formula == "NH3" => Some(*mol),
            _ => None,
        })
        .sum::<f64>()
        * molar_kg("NH3")?;
    Ok(if total > 0.0 { nh3 / total } else { 0.0 })
}
