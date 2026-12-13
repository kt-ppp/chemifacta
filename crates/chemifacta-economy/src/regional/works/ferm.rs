//! FERM1-2 (docs/process/FERM1.md, docs/design/ferm1-fermentation.md): the
//! three fermentation works.
//!
//! - **Pre-treatment works** (前処理所): malts grain, presses the sugar root to
//!   a syrup, or washes starch out of the tuber and dries it, so that what is
//!   carried is a quarter or less of what grew.
//! - **Distillery** (蒸留所): mashes grain, dried starch or syrup (grain and
//!   starch by the warehouse's malt or by the works' acid), ferments it with
//!   the set strain, presses the yeast out and drives the spirit out of the
//!   beer in a pot still. The spirit goes to the warehouse as `ethanol`, the
//!   pressed yeast as `pressed_yeast`; the vat gas goes to the air, the
//!   stillage to the river.
//! - **Vinegar works** (酢の工場): dilutes the warehouse's spirit and oxidises
//!   its ethanol with the air (a cask or a tower). The vinegar goes to the
//!   warehouse as `acetic_acid`, one item with the wood distillery's, sold by
//!   its pure acid.
//!
//! Coal makes up the heat the day asks for. A day's mash, beer or vinegar is
//! never stored (one day's batch, in as many equal vats as the day fills).
//! The merchants' sulfuric acid and chalk of the acid method are drawn from
//! the warehouse first, as at the resin works (POLY1c-2.1).

use super::refining::PlantSizeSettings;
use super::resin::{
    BALANCE_TOLERANCE, Medium, ResinWorksSettings, SULFURIC_ACID, balance_of, chemicals_and_rest,
};
use super::resin_own::OwnReagents;
use super::*;
use chemifacta_core::fermentation::{
    self as fx, FermError, Tables,
    works::{self as plant, DistillBase, DistillSetting, Saccharify, VinegarSetting},
};
use chemifacta_core::pharma::works::{PharmaMake, SolventMake};
use chemifacta_core::provisions::works::{GlueSetting, PreserveSetting};

/// The merchants' chalk (code of the day's record).
pub const CHALK: &str = "chalk";
/// Heat below which no coal is drawn, J.
const HEAT_TRACE_J: f64 = 1e-3;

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
struct RawMerchant {
    chalk_silver_per_kg: f64,
}

#[derive(Debug, Clone, Deserialize)]
struct RawFile {
    schema_version: u32,
    classification: String,
    starch_sugar_works: RawPlant,
    alcohol_distillery: RawPlant,
    vinegar_works: RawPlant,
    merchant: RawMerchant,
    pharma_works: RawPlant,
    solvent_works: RawPlant,
    sugar_refinery: RawPlant,
    accumulator_works: RawPlant,
    photo_works: RawPlant,
    silicon_furnace_works: RawPlant,
    chlorosilane_works: RawPlant,
    aluminium_works: RawPlant,
    alumina_works: RawPlant,
    anode_works: RawPlant,
    fluoride_works: RawPlant,
    glue_works: RawPlant,
    preserving_works: RawPlant,
    ferm2_merchant: BTreeMap<String, f64>,
    ferm2_merchant_annual_cap_kg: BTreeMap<String, f64>,
}

/// A fermentation works' size, crew and construction, and its cooling water a
/// kg of feed.
#[derive(Debug, Clone)]
pub struct FermPlant {
    pub size: PlantSizeSettings,
    pub water_kg_per_kg: f64,
}

impl From<RawPlant> for FermPlant {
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
pub struct FermWorksSettings {
    pub starch_sugar_works: FermPlant,
    pub alcohol_distillery: FermPlant,
    pub vinegar_works: FermPlant,
    pub chalk_silver_per_kg: f64,
    /// FERM2-3: the pharmaceutical works, the solvent works, the sugar
    /// refinery, and the merchants' chemicals' prices, silver a kg.
    pub pharma_works: FermPlant,
    pub solvent_works: FermPlant,
    pub sugar_refinery: FermPlant,
    /// ADV1e: the accumulator, photographic paper, electric-furnace and
    /// chlorosilane works.
    pub accumulator_works: FermPlant,
    pub photo_works: FermPlant,
    pub silicon_furnace_works: FermPlant,
    pub chlorosilane_works: FermPlant,
    /// ELEC4-3: the aluminium works.
    pub aluminium_works: FermPlant,
    /// ELEC4-4: the Bayer works.
    pub alumina_works: FermPlant,
    pub anode_works: FermPlant,
    pub fluoride_works: FermPlant,
    /// FERM3: the glue works and the preserving works.
    pub glue_works: FermPlant,
    pub preserving_works: FermPlant,
    pub ferm2_merchant: BTreeMap<String, f64>,
    /// ECON4c: the kg a city's merchants can bring in a year, by code.
    pub ferm2_merchant_annual_cap_kg: BTreeMap<String, f64>,
}

impl FermWorksSettings {
    pub fn bundled() -> Result<&'static Self> {
        static S: OnceLock<std::result::Result<FermWorksSettings, String>> = OnceLock::new();
        S.get_or_init(|| {
            let raw: RawFile = toml::from_str(include_str!(
                "../../../../../data/economy/fermentation-works.toml"
            ))
            .map_err(|e| e.to_string())?;
            let s = Self {
                starch_sugar_works: raw.starch_sugar_works.into(),
                alcohol_distillery: raw.alcohol_distillery.into(),
                vinegar_works: raw.vinegar_works.into(),
                chalk_silver_per_kg: raw.merchant.chalk_silver_per_kg,
                pharma_works: raw.pharma_works.into(),
                solvent_works: raw.solvent_works.into(),
                sugar_refinery: raw.sugar_refinery.into(),
                accumulator_works: raw.accumulator_works.into(),
                photo_works: raw.photo_works.into(),
                silicon_furnace_works: raw.silicon_furnace_works.into(),
                chlorosilane_works: raw.chlorosilane_works.into(),
                aluminium_works: raw.aluminium_works.into(),
                alumina_works: raw.alumina_works.into(),
                anode_works: raw.anode_works.into(),
                fluoride_works: raw.fluoride_works.into(),
                glue_works: raw.glue_works.into(),
                preserving_works: raw.preserving_works.into(),
                ferm2_merchant: raw.ferm2_merchant,
                ferm2_merchant_annual_cap_kg: raw.ferm2_merchant_annual_cap_kg,
            };
            let positive = |x: f64| x.is_finite() && x > 0.0;
            if raw.schema_version != 1
                || raw.classification != "provisional"
                || !s.ferm2_merchant.values().all(|p| positive(*p))
                || !s
                    .ferm2_merchant_annual_cap_kg
                    .iter()
                    .all(|(code, kg)| s.ferm2_merchant.contains_key(code) && positive(*kg))
                || !WorksKind::FERM
                    .iter()
                    .chain(WorksKind::FERM2.iter())
                    .all(|k| {
                        s.plant(*k)
                            .is_some_and(|p| p.size.valid() && positive(p.water_kg_per_kg))
                    })
                || !positive(s.chalk_silver_per_kg)
            {
                return Err("invalid fermentation works settings".into());
            }
            Ok(s)
        })
        .as_ref()
        .map_err(|e| error(e.clone()))
    }

    pub fn plant(&self, kind: WorksKind) -> Option<&FermPlant> {
        Some(match kind {
            WorksKind::StarchSugarWorks => &self.starch_sugar_works,
            WorksKind::AlcoholDistillery => &self.alcohol_distillery,
            WorksKind::VinegarWorks => &self.vinegar_works,
            WorksKind::PharmaWorks => &self.pharma_works,
            WorksKind::SolventWorks => &self.solvent_works,
            WorksKind::SugarRefinery => &self.sugar_refinery,
            WorksKind::AccumulatorWorks => &self.accumulator_works,
            WorksKind::PhotoWorks => &self.photo_works,
            WorksKind::SiliconFurnaceWorks => &self.silicon_furnace_works,
            WorksKind::ChlorosilaneWorks => &self.chlorosilane_works,
            WorksKind::AluminiumWorks => &self.aluminium_works,
            WorksKind::AluminaWorks => &self.alumina_works,
            WorksKind::AnodeWorks => &self.anode_works,
            WorksKind::FluorideWorks => &self.fluoride_works,
            WorksKind::GlueWorks => &self.glue_works,
            WorksKind::PreservingWorks => &self.preserving_works,
            _ => return None,
        })
    }

    /// FERM2-3: a merchant's chemical, silver a kg.
    pub fn ferm2_price(&self, code: &str) -> Result<f64> {
        if code == "soda_ash" {
            return Ok(ResinWorksSettings::bundled()?
                .merchant
                .soda_ash_silver_per_kg);
        }
        if code == "sulfuric_acid" {
            return Ok(ResinWorksSettings::bundled()?
                .merchant
                .sulfuric_acid_silver_per_kg);
        }
        self.ferm2_merchant
            .get(code)
            .copied()
            .ok_or_else(|| error(format!("no price for the merchant's {code}")))
    }

    fn price(&self, reagent: &str) -> Result<f64> {
        Ok(match reagent {
            CHALK => self.chalk_silver_per_kg,
            _ => {
                ResinWorksSettings::bundled()?
                    .merchant
                    .sulfuric_acid_silver_per_kg
            }
        })
    }
}

impl WorksKind {
    /// The three works of the fermentation chain (FERM1-2).
    pub const FERM: [Self; 3] = [
        Self::StarchSugarWorks,
        Self::AlcoholDistillery,
        Self::VinegarWorks,
    ];
    pub fn is_ferm(self) -> bool {
        Self::FERM.contains(&self)
    }
    /// FERM2-3: the pharmaceutical works, the solvent works and the sugar
    /// refinery (they share `FermState` and `FermRecord`).
    pub const FERM2: [Self; 13] = [
        Self::PharmaWorks,
        Self::SolventWorks,
        Self::SugarRefinery,
        Self::AccumulatorWorks,
        Self::PhotoWorks,
        Self::SiliconFurnaceWorks,
        Self::ChlorosilaneWorks,
        Self::AluminiumWorks,
        Self::AluminaWorks,
        Self::AnodeWorks,
        Self::FluorideWorks,
        Self::GlueWorks,
        Self::PreservingWorks,
    ];
    pub fn is_ferm2(self) -> bool {
        Self::FERM2.contains(&self)
    }
    /// ADV1e: the four works of the advanced materials (they share
    /// `FermState` and `FermRecord` with FERM2-3).
    pub const ADV1: [Self; 8] = [
        Self::AccumulatorWorks,
        Self::PhotoWorks,
        Self::SiliconFurnaceWorks,
        Self::ChlorosilaneWorks,
        Self::AluminiumWorks,
        Self::AluminaWorks,
        Self::AnodeWorks,
        Self::FluorideWorks,
    ];
    pub fn is_adv1(self) -> bool {
        Self::ADV1.contains(&self)
    }
}

/// The chemistry tables of the fermentation chain, read once.
pub(super) fn tables() -> Result<&'static Tables> {
    static T: OnceLock<std::result::Result<Tables, String>> = OnceLock::new();
    T.get_or_init(|| Tables::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

/// The chemistry tables of the fermentation chain (read once), for the
/// planet's location studies.
#[allow(dead_code)]
pub fn ferm_tables() -> Result<&'static Tables> {
    tables()
}

/// The crew of a fermentation works of `grams_per_day`.
pub fn ferm_crew(kind: WorksKind, grams_per_day: u64) -> Result<u64> {
    Ok(FermWorksSettings::bundled()?
        .plant(kind)
        .ok_or_else(|| refusal(WorksRefusal::InvalidFermWorks))?
        .size
        .crew(grams_per_day))
}

/// What a pre-treatment works makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreMethod {
    /// Grain to malt.
    Malting,
    /// Sugar root to syrup.
    SugarPress,
    /// Tuber to dried starch.
    StarchExtraction,
}

impl PreMethod {
    pub fn code(self) -> &'static str {
        match self {
            Self::Malting => "malting",
            Self::SugarPress => "sugar_press",
            Self::StarchExtraction => "starch_extraction",
        }
    }
    /// The crop the method takes.
    pub fn crop_item(self) -> &'static str {
        match self {
            Self::Malting => CROP_GRAIN,
            Self::SugarPress => CROP_ROOT,
            Self::StarchExtraction => CROP_TUBER,
        }
    }
}

/// A fermentation works' setting: the pre-treatment works' method, the
/// distillery's mash and strain, the vinegar works' strain and method, and the
/// distillery's fire safeguards (ACID2e).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FermState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre: Option<PreMethod>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distill: Option<DistillSetting>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vinegar: Option<VinegarSetting>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub bund: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub lightning_conductor: bool,
    /// FERM2-3: the pharmaceutical works' make, the solvent works' make, and
    /// the sugar refinery (no setting).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pharma: Option<PharmaMake>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solvent: Option<SolventMake>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub refinery: bool,
    /// ADV1e: the make of an accumulator, photographic paper, furnace or
    /// chlorosilane works.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adv: Option<AdvMake>,
    /// ELEC4-4: the alumina works' digestion and washing (none: the standard circuit).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alumina: Option<AluminaSetting>,
    /// ELEC4-5: the anode works' paste and baking (none: the standard ones).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anode: Option<AnodeSetting>,
    /// ELEC4-5: the fluoride works' tubes (none: the standard temperature).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fluoride: Option<FluorideSetting>,
    /// FERM3: what the glue works boils and the preserving works lays down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glue: Option<GlueSetting>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preserving: Option<PreserveSetting>,
    /// FIX7: how a glue, pharmaceutical or solvent works runs, fixed when it is
    /// built: 0 (absent from its save) as before FIX7, 1 as now. The caller of
    /// a quote leaves it 0. FIX8: the same for the chlorosilane works on chlorine
    /// (0: the chlorine of before FIX8, 1: the stoichiometric one).
    #[serde(default, skip_serializing_if = "is_first_practice")]
    pub practice: u8,
    /// ENV2: a chlorosilane or fluoride works' safeguards against leaks. Absent
    /// from the works of an older save, which have no leak accident; a works built
    /// now has them (none installed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leak: Option<LeakSafety>,
}

/// ENV2: the safeguards of a chlorosilane or a fluoride works against a leak.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeakSafety {
    /// Extraction hoods drawing the vents to a scrubber.
    #[serde(default, skip_serializing_if = "is_false")]
    pub ventilation: bool,
    /// Sealed joints and dry-gas purging (no moist air in the lines).
    #[serde(default, skip_serializing_if = "is_false")]
    pub sealing: bool,
}

/// ELEC4-5: what the player sets of the anode works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnodeSetting {
    /// Share of pitch in the paste.
    pub binder_percent: u8,
    pub baking_celsius: u16,
}

impl AnodeSetting {
    pub fn model(self) -> chemifacta_core::anode::works::Setting {
        chemifacta_core::anode::works::Setting {
            binder: f64::from(self.binder_percent) / 100.0,
            baking_k: f64::from(self.baking_celsius) + 273.15,
        }
    }
}

/// ELEC4-5: what the player sets of the fluoride works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FluorideSetting {
    /// The aluminium fluoride tubes.
    pub tube_celsius: u16,
}

/// ELEC4-4: what the player sets of the alumina works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AluminaSetting {
    pub digestion_celsius: u16,
    /// Counter-current washings of the red mud.
    pub wash_stages: u8,
}

impl AluminaSetting {
    pub fn model(self) -> chemifacta_core::bayer::works::Setting {
        chemifacta_core::bayer::works::Setting {
            digestion_k: f64::from(self.digestion_celsius) + 273.15,
            wash_stages: self.wash_stages,
        }
    }
}

/// ADV1e: what an advanced-materials works makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdvMake {
    Accumulator,
    PhotoPaper,
    SiliconMetal,
    SiliconCarbide,
    ChlorosilaneHcl,
    ChlorosilaneChlorine,
    /// ELEC4-3: the potline.
    Aluminium,
    /// ELEC4-4: alumina from bauxite.
    Alumina,
    /// ELEC4-5: carbon anodes, by the filler.
    AnodePetroleumCoke,
    AnodeOvenCoke,
    /// ELEC4-5: the fluoride works' product.
    Cryolite,
    AluminiumFluoride,
}

impl AdvMake {
    pub fn code(self) -> &'static str {
        match self {
            Self::Accumulator => "accumulator",
            Self::PhotoPaper => "photo_paper",
            Self::SiliconMetal => "silicon_metal",
            Self::SiliconCarbide => "silicon_carbide",
            Self::ChlorosilaneHcl => "chlorosilane_hcl",
            Self::ChlorosilaneChlorine => "chlorosilane_chlorine",
            Self::Aluminium => "aluminium",
            Self::Alumina => "alumina",
            Self::AnodePetroleumCoke => "anode_petroleum_coke",
            Self::AnodeOvenCoke => "anode_oven_coke",
            Self::Cryolite => "cryolite",
            Self::AluminiumFluoride => "aluminium_fluoride",
        }
    }
    /// The kind of works the make belongs to.
    pub fn kind(self) -> WorksKind {
        match self {
            Self::Accumulator => WorksKind::AccumulatorWorks,
            Self::PhotoPaper => WorksKind::PhotoWorks,
            Self::SiliconMetal | Self::SiliconCarbide => WorksKind::SiliconFurnaceWorks,
            Self::ChlorosilaneHcl | Self::ChlorosilaneChlorine => WorksKind::ChlorosilaneWorks,
            Self::Aluminium => WorksKind::AluminiumWorks,
            Self::Alumina => WorksKind::AluminaWorks,
            Self::AnodePetroleumCoke | Self::AnodeOvenCoke => WorksKind::AnodeWorks,
            Self::Cryolite | Self::AluminiumFluoride => WorksKind::FluorideWorks,
        }
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_first_practice(n: &u8) -> bool {
    *n == 0
}

/// The practice a glue, pharmaceutical, solvent or chlorosilane (chlorine) works built now runs by.
pub const FERM_PRACTICE: u8 = 1;

impl FermState {
    /// ADV1e 「蓄電池工場」「感光材料工場」「電気炉工場」「クロロシラン精留所」.
    pub fn adv(make: AdvMake) -> Self {
        Self {
            adv: Some(make),
            ..Self::pre(PreMethod::Malting).without_pre()
        }
    }
    /// FERM3: the glue works and the preserving works.
    pub fn glue(setting: GlueSetting) -> Self {
        Self {
            glue: Some(setting),
            ..Self::pre(PreMethod::Malting).without_pre()
        }
    }
    pub fn preserving(setting: PreserveSetting) -> Self {
        Self {
            preserving: Some(setting),
            ..Self::pre(PreMethod::Malting).without_pre()
        }
    }
    /// FERM2-3 「製薬所」「溶剤所」「精糖所」.
    pub fn pharma(make: PharmaMake) -> Self {
        Self {
            pharma: Some(make),
            ..Self::pre(PreMethod::Malting).without_pre()
        }
    }
    pub fn solvent(make: SolventMake) -> Self {
        Self {
            solvent: Some(make),
            ..Self::pre(PreMethod::Malting).without_pre()
        }
    }
    pub fn refinery() -> Self {
        Self {
            refinery: true,
            ..Self::pre(PreMethod::Malting).without_pre()
        }
    }
    fn without_pre(mut self) -> Self {
        self.pre = None;
        self
    }
    pub fn pre(method: PreMethod) -> Self {
        Self {
            pre: Some(method),
            distill: None,
            vinegar: None,
            bund: false,
            lightning_conductor: false,
            pharma: None,
            solvent: None,
            refinery: false,
            adv: None,
            alumina: None,
            anode: None,
            fluoride: None,
            glue: None,
            preserving: None,
            practice: 0,
            leak: None,
        }
    }
    pub fn distillery(setting: DistillSetting) -> Self {
        Self {
            pre: None,
            distill: Some(setting),
            vinegar: None,
            bund: false,
            lightning_conductor: false,
            pharma: None,
            solvent: None,
            refinery: false,
            adv: None,
            alumina: None,
            anode: None,
            fluoride: None,
            glue: None,
            preserving: None,
            practice: 0,
            leak: None,
        }
    }
    pub fn vinegar(setting: VinegarSetting) -> Self {
        Self {
            pre: None,
            distill: None,
            vinegar: Some(setting),
            bund: false,
            lightning_conductor: false,
            pharma: None,
            solvent: None,
            refinery: false,
            adv: None,
            alumina: None,
            anode: None,
            fluoride: None,
            glue: None,
            preserving: None,
            practice: 0,
            leak: None,
        }
    }
}

/// A size of a fermentation works within what it can do, and a setting that
/// suits its kind.
pub(super) fn checked_ferm(kind: WorksKind, grams_per_day: u64, state: &FermState) -> Result<()> {
    let plant = FermWorksSettings::bundled()?
        .plant(kind)
        .ok_or_else(|| refusal(WorksRefusal::InvalidFermWorks))?;
    if !plant.size.in_range(grams_per_day) {
        return Err(refusal(WorksRefusal::InvalidFermRate));
    }
    if let Some(setting) = state.alumina
        && (kind != WorksKind::AluminaWorks || setting.model().check().is_err())
    {
        return Err(refusal(WorksRefusal::InvalidFermWorks));
    }
    if let Some(setting) = state.anode
        && (kind != WorksKind::AnodeWorks || setting.model().check().is_err())
    {
        return Err(refusal(WorksRefusal::InvalidFermWorks));
    }
    if let Some(setting) = state.fluoride {
        let model = chemifacta_core::fluoride::works::Setting {
            product: chemifacta_core::fluoride::works::Product::AluminiumFluoride,
            tube_k: f64::from(setting.tube_celsius) + 273.15,
        };
        if state.adv != Some(AdvMake::AluminiumFluoride) || model.check().is_err() {
            return Err(refusal(WorksRefusal::InvalidFermWorks));
        }
    }
    // ENV2: only the chlorosilane and fluoride works have leak safeguards.
    if state.leak.is_some()
        && !matches!(
            kind,
            WorksKind::ChlorosilaneWorks | WorksKind::FluorideWorks
        )
    {
        return Err(refusal(WorksRefusal::InvalidFermWorks));
    }
    // Meat is salted, not pickled.
    if state.glue.is_some() != (kind == WorksKind::GlueWorks)
        || state.preserving.is_some() != (kind == WorksKind::PreservingWorks)
        || state
            .preserving
            .is_some_and(|s| chemifacta_core::provisions::works::preserve_need(1.0, s).is_err())
    {
        return Err(refusal(WorksRefusal::InvalidFermWorks));
    }
    if kind.is_ferm2() {
        let none = state.pre.is_none() && state.distill.is_none() && state.vinegar.is_none();
        let fits = none
            && state.adv.is_some() == kind.is_adv1()
            && state.adv.is_none_or(|m| m.kind() == kind)
            && match kind {
                k if k.is_adv1() => {
                    state.pharma.is_none() && state.solvent.is_none() && !state.refinery
                }
                WorksKind::GlueWorks | WorksKind::PreservingWorks => {
                    state.pharma.is_none() && state.solvent.is_none() && !state.refinery
                }
                WorksKind::PharmaWorks => {
                    state.pharma.is_some() && state.solvent.is_none() && !state.refinery
                }
                WorksKind::SolventWorks => {
                    state.solvent.is_some() && state.pharma.is_none() && !state.refinery
                }
                _ => state.refinery && state.pharma.is_none() && state.solvent.is_none(),
            };
        // The safeguards are the solvent works' (ACID2e).
        if !fits || (kind != WorksKind::SolventWorks && (state.bund || state.lightning_conductor)) {
            return Err(refusal(WorksRefusal::InvalidFermWorks));
        }
        return Ok(());
    }
    let fits = match kind {
        WorksKind::StarchSugarWorks => {
            state.pre.is_some() && state.distill.is_none() && state.vinegar.is_none()
        }
        WorksKind::AlcoholDistillery => {
            state.pre.is_none() && state.distill.is_some() && state.vinegar.is_none()
        }
        _ => {
            state.pre.is_none()
                && state.distill.is_none()
                && state.vinegar.is_some()
                && !state.bund
                && !state.lightning_conductor
        }
    };
    if !fits || (kind == WorksKind::StarchSugarWorks && (state.bund || state.lightning_conductor)) {
        return Err(refusal(WorksRefusal::InvalidFermWorks));
    }
    Ok(())
}

/// What kept a day short of the size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FermLimit {
    Grain,
    SugarRoot,
    Tuber,
    Malt,
    DriedStarch,
    SugarSyrup,
    Spirit,
    /// FERM2-3: no phenol, salicylic acid or acetic acid for the pharmaceutical works.
    Phenol,
    SalicylicAcid,
    AceticAcid,
    /// ADV1e: no lead, litharge, silver, nitric acid, sand, carbon, silicon
    /// metal or hydrochloric acid, or no power.
    Lead,
    Litharge,
    Silver,
    NitricAcid,
    Sand,
    Carbon,
    SiliconMetal,
    HydrochloricAcid,
    Power,
    /// ELEC4-4: no bauxite for the alumina works.
    Bauxite,
    /// ELEC4-5: no coke or pitch for the anode works.
    PetroleumCoke,
    OvenCoke,
    Pitch,
    /// FERM3: no hide pieces, bones or meat.
    HidePieces,
    AnimalBone,
    AnimalMeat,
    /// The spirit holds wood spirit (methanol).
    MethanolInSpirit,
    Fuel,
    Water,
    /// No road brings the merchants' chemicals from the city.
    ReagentRoad,
    /// The day's silver does not pay the merchants' chemicals.
    ReagentFunds,
    /// ECON4c: the city's merchants have no more of a ware this year.
    MerchantCap,
    /// The day's silver does not pay the freight.
    Funds,
}

impl FermLimit {
    pub fn code(self) -> &'static str {
        match self {
            Self::Grain => "grain",
            Self::SugarRoot => "sugar_root",
            Self::Tuber => "tuber",
            Self::Malt => "malt",
            Self::DriedStarch => "dried_starch",
            Self::SugarSyrup => "sugar_syrup",
            Self::Spirit => "spirit",
            Self::Phenol => "phenol",
            Self::SalicylicAcid => "salicylic_acid",
            Self::AceticAcid => "acetic_acid",
            Self::Lead => "lead",
            Self::Litharge => "litharge",
            Self::Silver => "silver",
            Self::NitricAcid => "nitric_acid",
            Self::Sand => "sand",
            Self::Bauxite => "bauxite",
            Self::PetroleumCoke => "petroleum_coke",
            Self::OvenCoke => "coke",
            Self::Pitch => "pitch",
            Self::HidePieces => "hide_pieces",
            Self::AnimalBone => "animal_bone",
            Self::AnimalMeat => "animal_meat",
            Self::Carbon => "carbon",
            Self::SiliconMetal => "silicon_metal",
            Self::HydrochloricAcid => "hydrochloric_acid",
            Self::Power => "power",
            Self::MethanolInSpirit => "methanol_in_spirit",
            Self::Fuel => "fuel",
            Self::Water => "water",
            Self::ReagentRoad => "reagent_road",
            Self::ReagentFunds => "reagent_funds",
            Self::MerchantCap => "merchant_cap",
            Self::Funds => "funds",
        }
    }
    pub(super) fn reason(self) -> WorksReason {
        match self {
            Self::Phenol => WorksReason::NoPhenol,
            Self::SalicylicAcid => WorksReason::NoSalicylicAcid,
            Self::AceticAcid => WorksReason::NoAceticAcidFeed,
            Self::Lead => WorksReason::NoLeadFeed,
            Self::Litharge => WorksReason::NoLithargeFeed,
            Self::Silver => WorksReason::NoSilverFeed,
            Self::NitricAcid => WorksReason::NoNitricAcidFeed,
            Self::Sand => WorksReason::NoSand,
            Self::Bauxite => WorksReason::NoBauxite,
            Self::PetroleumCoke => WorksReason::NoPetroleumCoke,
            Self::OvenCoke => WorksReason::NoCoke,
            Self::Pitch => WorksReason::NoPitch,
            Self::HidePieces => WorksReason::NoHidePieces,
            Self::AnimalBone => WorksReason::NoAnimalBone,
            Self::AnimalMeat => WorksReason::NoAnimalMeat,
            Self::Carbon => WorksReason::NoCarbonFeed,
            Self::SiliconMetal => WorksReason::NoSiliconMetalFeed,
            Self::HydrochloricAcid => WorksReason::NoHydrochloricAcidFeed,
            Self::Power => WorksReason::NoPower,
            Self::Grain => WorksReason::NoGrain,
            Self::SugarRoot => WorksReason::NoSugarRoot,
            Self::Tuber => WorksReason::NoTuber,
            Self::Malt => WorksReason::NoMalt,
            Self::DriedStarch => WorksReason::NoDriedStarch,
            Self::SugarSyrup => WorksReason::NoSugarSyrup,
            Self::Spirit => WorksReason::NoSpirit,
            Self::MethanolInSpirit => WorksReason::MethanolInSpirit,
            Self::Fuel => WorksReason::NoFuel,
            Self::Water => WorksReason::NoWater,
            Self::ReagentRoad => WorksReason::NoReagentRoad,
            Self::ReagentFunds => WorksReason::NoReagentFunds,
            Self::MerchantCap => WorksReason::MerchantCap,
            Self::Funds => WorksReason::OperatingFunds,
        }
    }
}

/// A fermentation works' running day, kg (water: t; money: silver).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FermRecord {
    /// The main feed taken (the crop, the grain, dried starch or syrup of the
    /// mash, the spirit).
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
    /// The pure chemical kg the works' own stock gave toward the day's
    /// chemicals, by code.
    #[serde(default)]
    pub own_kg: BTreeMap<String, f64>,
    /// The distillery's spirit strength (ethanol mass fraction) and the beer's.
    #[serde(default)]
    pub strength: f64,
    #[serde(default)]
    pub beer_ethanol_fraction: f64,
    /// ADV1e: the direct current the day took, kWh.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub electric_kwh: f64,
    pub limit: Option<FermLimit>,
}

fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

/// The draws of a day.
struct FermPlan {
    grams: u64,
    feeds: Vec<(&'static str, ItemPlan)>,
    heat_j: f64,
    coal_kg: f64,
    own: OwnReagents,
    reagent_silver: u64,
    freight: f64,
}

/// What a kind's day needs, worked out from the feeds' previews.
struct FermNeed {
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
    water_kg: f64,
    kept_water_kg: f64,
    strength: f64,
    beer_ethanol_fraction: f64,
}

/// Why a day of some size cannot run (FIX5; also the FERM1 works since FIX6).
#[derive(Clone, Copy)]
pub(super) enum Short {
    /// Something the works needs is short.
    Of(FermLimit),
    /// The model refuses the lot, which includes a charge too small for its
    /// operations. It names the main feed, but says nothing about a shortage.
    Refused(FermLimit),
}

impl Short {
    fn limit(self) -> FermLimit {
        match self {
            Self::Of(limit) | Self::Refused(limit) => limit,
        }
    }
}

/// The largest day of up to `full` grams that runs and what holds it back, or,
/// if no day runs, what is short.
pub(super) fn largest_day<P>(
    full: u64,
    mut try_day: impl FnMut(u64) -> Result<std::result::Result<P, Short>>,
) -> Result<std::result::Result<(P, Option<FermLimit>), FermLimit>> {
    let mut short = match try_day(full)? {
        Ok(plan) => return Ok(Ok((plan, None))),
        Err(short) => short,
    };
    // The shortage of the smallest day tried.
    let mut lacking = match short {
        Short::Of(limit) => Some(limit),
        Short::Refused(_) => None,
    };
    let (mut low, mut high) = (0, full);
    let mut best: Option<P> = None;
    while high - low > (full / 1_000_000).max(1) {
        let mid = low + (high - low) / 2;
        match try_day(mid)? {
            Ok(plan) => {
                low = mid;
                best = Some(plan);
            }
            Err(s) => {
                high = mid;
                short = s;
                if let Short::Of(limit) = s {
                    lacking = Some(limit);
                }
            }
        }
    }
    Ok(match best {
        // The failure just above the day that runs holds it back.
        Some(plan) => Ok((plan, Some(short.limit()))),
        // No day runs. The smallest ones are refused as too small a charge, so
        // a shortage says more than that last refusal.
        None => Err(lacking.unwrap_or(short.limit())),
    })
}

/// The main feed of a kind's setting, and the item that holds it.
fn main_item(state: &FermState) -> Result<&'static str> {
    if let Some(pre) = state.pre {
        return Ok(pre.crop_item());
    }
    if let Some(d) = state.distill {
        return Ok(base_item(d.base));
    }
    if state.vinegar.is_some() {
        return Ok(ETHANOL);
    }
    Err(error("fermentation works without its setting"))
}

/// PH1g: the orders a fermentation works' feed comes from (the crops bought
/// by a standing order, and hide, bone and meat).
pub(super) fn order_codes(state: &FermState) -> Vec<&'static str> {
    use chemifacta_core::provisions::works::{GlueRaw, PreserveFood};
    let code = if let Some(pre) = state.pre {
        Some(match pre {
            PreMethod::Malting => "grain",
            PreMethod::SugarPress => "root",
            PreMethod::StarchExtraction => "tuber",
        })
    } else if let Some(d) = state.distill {
        (d.base == DistillBase::Grain).then_some("grain")
    } else if let Some(glue) = state.glue {
        Some(match glue.raw {
            GlueRaw::Hide => "hide",
            GlueRaw::Bone => "bone",
        })
    } else {
        state.preserving.map(|p| match p.food {
            PreserveFood::Meat => "meat",
            PreserveFood::Tuber => "tuber",
            PreserveFood::SweetRoot => "root",
        })
    };
    code.into_iter().collect()
}

fn base_item(base: DistillBase) -> &'static str {
    match base {
        DistillBase::Grain => CROP_GRAIN,
        DistillBase::DriedStarch => DRIED_STARCH,
        DistillBase::Syrup => SUGAR_SYRUP,
    }
}

fn item_limit(item: &str) -> FermLimit {
    match item {
        CROP_GRAIN => FermLimit::Grain,
        CROP_ROOT => FermLimit::SugarRoot,
        CROP_TUBER => FermLimit::Tuber,
        MALT => FermLimit::Malt,
        DRIED_STARCH => FermLimit::DriedStarch,
        SUGAR_SYRUP => FermLimit::SugarSyrup,
        _ => FermLimit::Spirit,
    }
}

fn limit_item(limit: FermLimit) -> WorksReason {
    limit.reason()
}

fn from_fx<T>(res: std::result::Result<T, FermError>) -> Result<std::result::Result<T, ()>> {
    match res {
        Ok(v) => Ok(Ok(v)),
        Err(FermError::Refused(_)) => Ok(Err(())),
        Err(e) => Err(error(e)),
    }
}

impl RegionalIndustry {
    /// The port of the farms: the day's crop bought in the region arrives in
    /// the warehouse (its city).
    pub fn receive_crop(&mut self, crop: &str, micrograms: u128, day: u64) -> Result<()> {
        if micrograms == 0 {
            return Ok(());
        }
        let kg = micrograms as f64 / 1e9;
        let t = tables()?;
        let origin = format!("farm-day-{day}");
        let (item, lot) = match crop {
            crate::CROP_GRAIN => (CROP_GRAIN, plant::grain_works_lot(kg, &origin, t)),
            crate::CROP_ROOT => (CROP_ROOT, plant::root_works_lot(kg, &origin, t)),
            crate::CROP_TUBER => (CROP_TUBER, plant::tuber_works_lot(kg, &origin, t)),
            _ => return Err(error("unknown crop")),
        };
        let lot = lot.map_err(error)?;
        self.works_account.inputs.add_lot(&lot)?;
        self.store_add_at(item, lot, None)
    }

    /// FERM3: the day's hide pieces, bones or meat bought in the region arrive
    /// in the warehouse (its city).
    pub fn receive_animal(&mut self, supply: &str, micrograms: u128) -> Result<()> {
        use chemifacta_core::provisions::{Stock, stock};
        if micrograms == 0 {
            return Ok(());
        }
        let (item, kind) = match supply {
            crate::SUPPLY_HIDE => (HIDE_PIECES, Stock::Hide),
            crate::SUPPLY_BONE => (ANIMAL_BONE, Stock::Bone),
            crate::SUPPLY_MEAT => (ANIMAL_MEAT, Stock::Meat),
            _ => return Err(error("unknown animal supply")),
        };
        let kg = micrograms as f64 / 1e9;
        // The model's charges start at a gram.
        if kg < 0.001 {
            return Ok(());
        }
        let lot = stock(kind, kg).map_err(error)?;
        self.works_account.inputs.add_lot(&lot)?;
        self.store_add_at(item, lot, None)
    }

    /// Kilograms of ethanol (pure) in the warehouse's spirit.
    pub fn ethanol_pure_kg(&self) -> Result<f64> {
        let Some(lot) = self.works_store.get(ETHANOL) else {
            return Ok(0.0);
        };
        plant::chemical_kg(lot, fx::ETHANOL_RECORD, tables()?).map_err(error)
    }

    /// Kilograms of acetic acid (pure) in the warehouse's acetic acid (the
    /// wood distillery's and the vinegar works').
    pub fn acetic_pure_kg(&self) -> Result<f64> {
        let Some(lot) = self.works_store.get(ACETIC_ACID) else {
            return Ok(0.0);
        };
        plant::chemical_kg(lot, fx::ACETIC_ACID_RECORD, tables()?).map_err(error)
    }

    /// The shipping inspection of the warehouse's spirit: wood spirit in it
    /// refuses the sale.
    pub fn inspect_ethanol_stock(&self) -> Result<()> {
        let Some(lot) = self.works_store.get(ETHANOL) else {
            return Ok(());
        };
        plant::inspect_spirit(lot, tables()?).map_err(|_| refusal(WorksRefusal::MethanolInSpirit))
    }

    /// Kilograms of the warehouse's spirit that is a fire object (ethanol
    /// above the strength at which water puts the flame out; ACID2e).
    pub fn strong_ethanol_kg(&self) -> Result<f64> {
        let Some(lot) = self.works_store.get(ETHANOL) else {
            return Ok(0.0);
        };
        if plant::is_fire_stock(lot, tables()?).map_err(error)? {
            lot_kg(lot)
        } else {
            Ok(0.0)
        }
    }

    pub(super) fn ferm_works_ready(
        &self,
        works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let state = works
            .ferm
            .ok_or_else(|| error("fermentation works without its settings"))?;
        let held = |item: &str| -> Result<bool> { Ok(self.works_item_kg(item)? > 0.0) };
        let main = main_item(&state)?;
        if !held(main)? {
            return Ok(Err(limit_item(item_limit(main))));
        }
        if let Some(d) = state.distill
            && d.base != DistillBase::Syrup
            && d.saccharify == Saccharify::Malt
            && !held(MALT)?
        {
            return Ok(Err(WorksReason::NoMalt));
        }
        if state.vinegar.is_some()
            && let Some(lot) = self.works_store.get(ETHANOL)
            && plant::inspect_spirit(lot, tables()?).is_err()
        {
            return Ok(Err(WorksReason::MethanolInSpirit));
        }
        Ok(Ok(()))
    }

    /// What a day of `grams` of the kind's main feed needs, or what falls
    /// short.
    fn ferm_need(
        &self,
        works: &Works,
        grams: u64,
        road: &mut Haul,
        region: &Region,
    ) -> Result<std::result::Result<FermNeed, Short>> {
        let t = tables()?;
        let settings = FermWorksSettings::bundled()?;
        let to = works.position;
        let kg = grams as f64 / 1000.0;
        let cooling = kg
            * settings
                .plant(works.kind)
                .ok_or_else(|| error("fermentation works settings"))?
                .water_kg_per_kg;
        let state = works
            .ferm
            .ok_or_else(|| error("fermentation works without its settings"))?;
        let main = main_item(&state)?;
        let Some((plan, preview)) = self.preview_feed(main, kg, road, to_region(region), to)?
        else {
            return Ok(Err(Short::Of(item_limit(main))));
        };
        if let Some(method) = state.pre {
            let (heat_j, wash) = match method {
                PreMethod::Malting => match from_fx(plant::run_malting(&preview, t))? {
                    Ok(b) => (b.heat_j, 0.0),
                    Err(()) => return Ok(Err(Short::Refused(FermLimit::Grain))),
                },
                PreMethod::SugarPress => match from_fx(plant::run_sugar_press(&preview, t))? {
                    Ok(b) => (b.heat_j, b.wash_water_kg),
                    Err(()) => return Ok(Err(Short::Refused(FermLimit::SugarRoot))),
                },
                PreMethod::StarchExtraction => {
                    match from_fx(plant::run_starch_works(&preview, t))? {
                        Ok(b) => (b.heat_j, b.wash_water_kg),
                        Err(()) => return Ok(Err(Short::Refused(FermLimit::Tuber))),
                    }
                }
            };
            return Ok(Ok(FermNeed {
                feeds: vec![(main, plan)],
                heat_j,
                water_kg: cooling + wash,
                reagents: Vec::new(),
            }));
        }
        if let Some(setting) = state.distill {
            let need = match from_fx(plant::distill_need(&preview, setting, t))? {
                Ok(n) => n,
                Err(()) => return Ok(Err(Short::Refused(item_limit(main)))),
            };
            let mut feeds = vec![(main, plan)];
            let mut malt_preview = None;
            if need.malt_kg > 0.0 {
                let Some((malt_plan, malt)) =
                    self.preview_feed(MALT, need.malt_kg, road, to_region(region), to)?
                else {
                    return Ok(Err(Short::Of(FermLimit::Malt)));
                };
                feeds.push((MALT, malt_plan));
                malt_preview = Some(malt);
            }
            let batch = match from_fx(plant::run_distillery(
                &preview,
                malt_preview.as_ref(),
                setting,
                &need,
                t,
            ))? {
                Ok(b) => b,
                Err(()) => return Ok(Err(Short::Refused(item_limit(main)))),
            };
            let mut reagents = Vec::new();
            if need.h2so4_kg > 0.0 {
                reagents.push((SULFURIC_ACID, need.h2so4_kg));
                reagents.push((CHALK, need.chalk_kg));
            }
            return Ok(Ok(FermNeed {
                feeds,
                heat_j: batch.heat_j,
                water_kg: cooling + batch.water_kg + batch.ferment_heat_kj / (4.18 * 10.0),
                reagents,
            }));
        }
        let setting = state
            .vinegar
            .ok_or_else(|| error("fermentation works without its setting"))?;
        let water = match from_fx(plant::vinegar_water(&preview, setting, t)) {
            Ok(Ok(w)) => w,
            _ => return Ok(Err(Short::Refused(FermLimit::MethanolInSpirit))),
        };
        match plant::run_vinegar_works(&preview, water, setting, t) {
            Ok(batch) => Ok(Ok(FermNeed {
                feeds: vec![(main, plan)],
                heat_j: 0.0,
                water_kg: cooling + batch.water_kg,
                reagents: Vec::new(),
            })),
            // Wood spirit in the stock stops a day of any size.
            Err(FermError::Refused("methanol_present")) => {
                Ok(Err(Short::Of(FermLimit::MethanolInSpirit)))
            }
            Err(FermError::Refused(_)) => Ok(Err(Short::Refused(FermLimit::Spirit))),
            Err(e) => Err(error(e)),
        }
    }

    /// The draws of a day of `grams` of the kind's main feed, or what falls
    /// short.
    fn ferm_day(
        &self,
        works: &Works,
        grams: u64,
        road: &mut Haul,
        region: &Region,
        node: u32,
        available: u64,
    ) -> Result<std::result::Result<FermPlan, Short>> {
        let settings = FermWorksSettings::bundled()?;
        let pos = works.position;
        let need = match self.ferm_need(works, grams, road, region)? {
            Ok(need) => need,
            Err(short) => return Ok(Err(short)),
        };
        let mut freight: f64 = need.feeds.iter().map(|(_, p)| p.freight).sum();
        let own = self.plan_own_reagents(&need.reagents, road, region, pos)?;
        freight += own.freight;
        let merchant = own.merchant(&need.reagents);
        let reagent_kg: f64 = merchant.iter().map(|(_, kg)| kg).sum();
        let mut reagent_silver = 0u64;
        if reagent_kg > 0.0 {
            let city = road.city;
            let Some(rate) = road.per_kg(region, city, pos)? else {
                return Ok(Err(Short::Of(FermLimit::ReagentRoad)));
            };
            freight += reagent_kg * rate;
            for (code, kg) in &merchant {
                reagent_silver += charge_value(kg * settings.price(code)?)?;
            }
        }
        let mut coal_kg = 0.0;
        if need.heat_j > HEAT_TRACE_J {
            let Some((combustion, reach)) = self.fuel_supply(KilnFuel::Coal, road, region, pos)?
            else {
                return Ok(Err(Short::Of(FermLimit::Fuel)));
            };
            coal_kg = need.heat_j / combustion;
            if coal_kg > reach + 1e-6 {
                return Ok(Err(Short::Of(FermLimit::Fuel)));
            }
            freight += self
                .fuel_take(KilnFuel::Coal, coal_kg, road, region, pos)?
                .freight();
        }
        let water_kg = need.water_kg + own.water_kg;
        if water_kg > 0.0 && water_kg + 1.0 > self.river_kg(node) {
            return Ok(Err(Short::Of(FermLimit::Water)));
        }
        if reagent_silver > available {
            return Ok(Err(Short::Of(FermLimit::ReagentFunds)));
        }
        if reagent_silver + charge_value(freight)? > available {
            return Ok(Err(Short::Of(FermLimit::Funds)));
        }
        Ok(Ok(FermPlan {
            grams,
            feeds: need.feeds,
            heat_j: need.heat_j,
            coal_kg,
            own,
            reagent_silver,
            freight,
        }))
    }

    /// One day of a fermentation works (see the module notes).
    pub(super) fn step_ferm_works(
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
        let (plan, limit) = match largest_day(full, |grams| {
            self.ferm_day(works, grams, at.road, at.region, node, at.available)
        })? {
            Ok(found) => found,
            Err(limit) => return Ok(Err(limit.reason())),
        };

        let mut lots: BTreeMap<&'static str, Lot> = BTreeMap::new();
        for (item, item_plan) in &plan.feeds {
            let lot = self
                .store_take_parts(item, &item_plan.parts)?
                .ok_or_else(|| error(format!("fermentation works {item}")))?;
            lots.insert(item, lot);
        }
        let state = works
            .ferm
            .ok_or_else(|| error("fermentation works without its settings"))?;
        let settings = FermWorksSettings::bundled()?;
        let main = plan.feeds[0].0;
        let mut made = Made {
            feed_kg: lot_kg(&lots[main])?,
            ..Made::default()
        };
        let cooling = plan.grams as f64 / 1000.0
            * settings
                .plant(works.kind)
                .ok_or_else(|| error("fermentation works settings"))?
                .water_kg_per_kg;
        made.water_kg = cooling;
        if let Some(malt) = lots.get(MALT) {
            made.used_kg.insert(MALT.to_owned(), lot_kg(malt)?);
        }

        // The day's chemicals as the feeds taken ask for them.
        let mut need_now = plant::DistillNeed::default();
        let mut reagents: Vec<(&'static str, f64)> = Vec::new();
        if let Some(setting) = state.distill {
            need_now = plant::distill_need(&lots[main], setting, t).map_err(error)?;
            if need_now.h2so4_kg > 0.0 {
                reagents.push((SULFURIC_ACID, need_now.h2so4_kg));
                reagents.push((CHALK, need_now.chalk_kg));
            }
        }
        for (code, reagent_kg) in &reagents {
            made.used_kg.insert((*code).to_owned(), *reagent_kg);
        }
        let taken = self.take_own_reagents(works, &plan.own, &reagents, day)?;
        made.water_kg += taken.slaking_kg;
        let with_own = |base: &[&Lot]| -> Vec<Lot> {
            base.iter()
                .map(|l| (*l).clone())
                .chain(taken.pure.iter().cloned())
                .collect()
        };
        let own_account = taken.pure.as_ref().map(|_| (works, day));

        if let Some(method) = state.pre {
            match method {
                PreMethod::Malting => {
                    let b = plant::run_malting(&lots[main], t).map_err(error)?;
                    made.heat_j = b.heat_j;
                    self.works_account.inputs.add_lot(&b.o2_in)?;
                    self.resin_external_inputs(
                        &[&lots[main]],
                        &[&b.malt, &b.gas],
                        &[&b.o2_in],
                        0.0,
                        "malting",
                        None,
                    )?;
                    let kg = self.resin_waste(
                        works,
                        node,
                        "kiln-gas",
                        Medium::Air,
                        b.gas,
                        day,
                        emissions,
                    )?;
                    made.released_kg.insert("kiln-gas".into(), kg);
                    made.outputs_kg.insert(MALT.to_owned(), lot_kg(&b.malt)?);
                    self.store_add_at(MALT, b.malt, Some(pos))?;
                }
                PreMethod::SugarPress => {
                    let b = plant::run_sugar_press(&lots[main], t).map_err(error)?;
                    made.heat_j = b.heat_j;
                    made.water_kg += b.wash_water_kg;
                    made.kept_water_kg = b.wash_water_kg;
                    self.resin_external_inputs(
                        &[&lots[main]],
                        &[&b.syrup, &b.pulp, &b.vapour],
                        &[],
                        made.kept_water_kg,
                        "sugar press",
                        None,
                    )?;
                    let kg = self.resin_waste(
                        works,
                        node,
                        "evaporator-vapour",
                        Medium::Air,
                        b.vapour,
                        day,
                        emissions,
                    )?;
                    made.released_kg.insert("evaporator-vapour".into(), kg);
                    let kg = self.resin_waste(
                        works,
                        node,
                        "press-pulp",
                        Medium::Land,
                        b.pulp,
                        day,
                        emissions,
                    )?;
                    made.released_kg.insert("press-pulp".into(), kg);
                    made.outputs_kg
                        .insert(SUGAR_SYRUP.to_owned(), lot_kg(&b.syrup)?);
                    self.store_add_at(SUGAR_SYRUP, b.syrup, Some(pos))?;
                }
                PreMethod::StarchExtraction => {
                    let b = plant::run_starch_works(&lots[main], t).map_err(error)?;
                    made.heat_j = b.heat_j;
                    made.water_kg += b.wash_water_kg;
                    made.kept_water_kg = b.wash_water_kg;
                    self.resin_external_inputs(
                        &[&lots[main]],
                        &[&b.starch, &b.pulp, &b.effluent, &b.vapour],
                        &[],
                        made.kept_water_kg,
                        "starch works",
                        None,
                    )?;
                    for (port, medium, lot) in [
                        ("dryer-vapour", Medium::Air, b.vapour),
                        ("starch-pulp", Medium::Land, b.pulp),
                        ("starch-effluent", Medium::River, b.effluent),
                    ] {
                        let kg =
                            self.resin_waste(works, node, port, medium, lot, day, emissions)?;
                        made.released_kg.insert(port.into(), kg);
                    }
                    made.outputs_kg
                        .insert(DRIED_STARCH.to_owned(), lot_kg(&b.starch)?);
                    self.store_add_at(DRIED_STARCH, b.starch, Some(pos))?;
                }
            }
        } else if let Some(setting) = state.distill {
            let b = plant::run_distillery(&lots[main], lots.get(MALT), setting, &need_now, t)
                .map_err(error)?;
            made.heat_j = b.heat_j;
            made.water_kg += b.water_kg;
            made.kept_water_kg = b.water_kg;
            made.strength = b.strength;
            made.beer_ethanol_fraction = b.beer_ethanol_fraction;
            // The vats' cooling: the fermentation's heat, over a 10 K rise
            // of the water (4.18 kJ/kg/K) [simplification].
            made.water_kg += b.ferment_heat_kj / (4.18 * 10.0);
            let mut feeds_base: Vec<&Lot> = vec![&lots[main]];
            if let Some(m) = lots.get(MALT) {
                feeds_base.push(m);
            }
            let feeds = with_own(&feeds_base);
            let mut outputs: Vec<&Lot> = vec![&b.spirit, &b.yeast, &b.stillage, &b.gas];
            if let Some(s) = &b.sludge {
                outputs.push(s);
            }
            // The merchants' acid and chalk are the day's difference (as at
            // the resin works): they are not feeds of the warehouse.
            self.resin_external_inputs(
                &feeds.iter().collect::<Vec<_>>(),
                &outputs,
                &[],
                made.kept_water_kg,
                "distillery",
                own_account,
            )?;
            let plant::DistillBatch {
                spirit,
                yeast,
                stillage,
                gas,
                sludge,
                ..
            } = b;
            let kg = self.resin_waste(works, node, "vat-gas", Medium::Air, gas, day, emissions)?;
            made.released_kg.insert("vat-gas".into(), kg);
            let kg = self.resin_waste(
                works,
                node,
                "stillage",
                Medium::River,
                stillage,
                day,
                emissions,
            )?;
            made.released_kg.insert("stillage".into(), kg);
            if let Some(sludge) = sludge {
                let kg = self.resin_waste(
                    works,
                    node,
                    "saccharification-sludge",
                    Medium::Land,
                    sludge,
                    day,
                    emissions,
                )?;
                made.released_kg
                    .insert("saccharification-sludge".into(), kg);
            }
            for (item, lot) in [(ETHANOL, spirit), (PRESSED_YEAST, yeast)] {
                made.outputs_kg.insert(item.to_owned(), lot_kg(&lot)?);
                self.store_add_at(item, lot, Some(pos))?;
            }
        } else if let Some(setting) = state.vinegar {
            let water = plant::vinegar_water(&lots[main], setting, t).map_err(error)?;
            let b = plant::run_vinegar_works(&lots[main], water, setting, t).map_err(error)?;
            made.water_kg += b.water_kg;
            made.kept_water_kg = b.water_kg;
            made.strength = b.acid_fraction;
            self.works_account.inputs.add_lot(&b.o2_in)?;
            self.resin_external_inputs(
                &[&lots[main]],
                &[&b.vinegar, &b.gas],
                &[&b.o2_in],
                made.kept_water_kg,
                "vinegar works",
                None,
            )?;
            let kg = self.resin_waste(
                works,
                node,
                "acetic-gas",
                Medium::Air,
                b.gas,
                day,
                emissions,
            )?;
            made.released_kg.insert("acetic-gas".into(), kg);
            // One item with the wood distillery's acid, sold by its pure acid.
            let mut vinegar = b.vinegar;
            vinegar.material = fx::ACETIC_ACID_RECORD.to_owned();
            made.outputs_kg
                .insert(ACETIC_ACID.to_owned(), lot_kg(&vinegar)?);
            self.store_add_at(ACETIC_ACID, vinegar, Some(pos))?;
        }

        // The heat the works asked for: coal.
        let mut coal_kg = 0.0;
        if plan.coal_kg > 0.0 {
            let draw = self.fuel_take(KilnFuel::Coal, plan.coal_kg, at.road, at.region, pos)?;
            let coal = self
                .take_fuel(&draw)?
                .ok_or_else(|| error("fermentation works coal"))?;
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
            "ferm-works-water",
            day,
            emissions,
        )?;
        let record = FermRecord {
            feed_kg: made.feed_kg,
            used_kg: made.used_kg,
            coal_kg,
            water_t,
            released_kg: made.released_kg,
            reagent_silver: plan.reagent_silver,
            own_kg: taken.used_kg.clone(),
            strength: made.strength,
            beer_ethanol_fraction: made.beer_ethanol_fraction,
            electric_kwh: 0.0,
            limit,
        };
        Ok(Ok((
            WorksRecord {
                input_kg: made.feed_kg,
                outputs_kg: made.outputs_kg,
                ferm: Some(record),
                ..WorksRecord::empty(day)
            },
            charge_value(plan.freight)?,
        )))
    }

    // ------------------------------------------------------- the player's

    /// 「見積もる」 for a fermentation works.
    pub fn quote_ferm_works(
        &self,
        economy: &crate::Economy,
        kind: WorksKind,
        position: Position,
        grams_per_day: u64,
        state: FermState,
    ) -> Result<WorksQuote> {
        checked_ferm(kind, grams_per_day, &state)?;
        self.check_land(position)?;
        let plant = FermWorksSettings::bundled()?
            .plant(kind)
            .ok_or_else(|| refusal(WorksRefusal::InvalidFermWorks))?;
        let mut quote = self.electric_quote(
            economy,
            kind,
            position,
            plant.size.construction_silver(grams_per_day)?,
            plant.size.crew(grams_per_day),
        )?;
        quote.grams_per_day = grams_per_day;
        // FIX8: the chlorosilane works on chlorine charges the stoichiometric chlorine.
        let changed = state.glue.is_some()
            || state.pharma.is_some()
            || state.solvent.is_some()
            || state.adv == Some(AdvMake::ChlorosilaneChlorine);
        quote.ferm = Some(FermState {
            practice: if changed { FERM_PRACTICE } else { 0 },
            // ENV2: a chlorosilane or fluoride works built now can leak.
            leak: if matches!(
                kind,
                WorksKind::ChlorosilaneWorks | WorksKind::FluorideWorks
            ) {
                Some(state.leak.unwrap_or_default())
            } else {
                None
            },
            ..state
        });
        Ok(quote)
    }

    /// 「建設する」 for a fermentation works.
    #[allow(clippy::too_many_arguments)]
    pub fn build_ferm_works_in(
        &mut self,
        region: &Region,
        kind: WorksKind,
        position: Position,
        grams_per_day: u64,
        state: FermState,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_ferm_works(economy, kind, position, grams_per_day, state)?;
        self.insert_quoted_works(region, economy, ledger_region, false, quote)
    }

    /// A fermentation works' method and strains (from the next day); the
    /// kind, the safeguards and the practice (FIX7) stay.
    pub fn set_ferm_works(&mut self, id: u64, setting: FermState) -> Result<()> {
        let works = self.works_mut(id)?;
        let old = works
            .ferm
            .ok_or_else(|| refusal(WorksRefusal::InvalidFermWorks))?;
        let next = FermState {
            bund: old.bund,
            lightning_conductor: old.lightning_conductor,
            practice: old.practice,
            leak: old.leak,
            ..setting
        };
        checked_ferm(works.kind, works.grams_per_day, &next)?;
        works.ferm = Some(next);
        Ok(())
    }

    /// ACID2e 「防油堤を築く」 on a distillery (the refinery's bund price).
    pub fn add_distillery_bund(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        self.add_distillery_safeguard(id, economy, ledger_region, true)
    }

    /// ACID2e 「避雷針を付ける」 on a distillery.
    pub fn add_distillery_lightning(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        self.add_distillery_safeguard(id, economy, ledger_region, false)
    }

    fn add_distillery_safeguard(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
        bund: bool,
    ) -> Result<u64> {
        let s = ExplosivesSettings::bundled()?;
        let mut next = self.clone();
        let works = next.works_mut(id)?;
        let state = works
            .ferm
            .as_mut()
            .filter(|f| {
                (f.distill.is_some() || f.solvent.is_some())
                    && !(if bund { f.bund } else { f.lightning_conductor })
            })
            .ok_or_else(|| refusal(WorksRefusal::InvalidFermSafeguard))?;
        let cost = if bund {
            state.bund = true;
            s.refinery_safeguards.bund_silver
        } else {
            state.lightning_conductor = true;
            s.refinery_safeguards.lightning_conductor_silver
        };
        works.construction_silver = works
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

pub(super) fn to_region(region: &Region) -> &Region {
    region
}

#[allow(dead_code)]
const _: f64 = BALANCE_TOLERANCE;
#[allow(dead_code)]
fn _unused(_: &[&Lot]) -> Result<BTreeMap<String, f64>> {
    balance_of(&[])
}
#[allow(dead_code)]
fn _unused_chemicals(lot: &Lot) -> Result<Lot> {
    chemicals_and_rest(lot).map(|(_, l)| l)
}
