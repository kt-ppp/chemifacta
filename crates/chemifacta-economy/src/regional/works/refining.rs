//! PET1d (docs/design/pet1d-refinery.md, answers all option A;
//! docs/process/PET1d.md): the refinery (「製油所」) and the shale retort works
//! (「頁岩の乾留工場」), run by the petroleum bench's own operations on a
//! unit charge, scaled to the day.
//!
//! - **Refinery**: crude from an oil well's tank of the region, crude brought
//!   from another region's tank (PET1d-2), or the warehouse's retort oil,
//!   distilled at the tables' rows; some of the
//!   naphtha blended into the lamp oil; the lamp oil washed with the region's
//!   lead chamber acid of 74 % or more and with caustic soda, both at the
//!   sourced doses; the heavy oil chilled and pressed for its paraffin by a
//!   refrigerating machine on a steam engine (coal). The caustic soda is the
//!   warehouse's first, then soda ash and quicklime causticized in the works
//!   as the soap works does (PET1d.1). The still, the acid pans and the
//!   causticizing pots burn the stored off-specification kerosene, then the
//!   day's own coke, residue, naphtha (when asked) and heavy oil, then
//!   warehouse coal; what is left goes to the warehouse. Kerosene below the
//!   standard goes to its own item (PET1d.1).
//!   The still gas burns to the air. The acid sludge goes to a land dump, or
//!   gives back some of its acid (thinned with river water, the tar drawn
//!   off, boiled down), which waits in the warehouse for a superphosphate
//!   works. The spent soda goes to the river.
//! - **Shale retort works**: the rock of the region's pits, retorted the
//!   Scottish way with river water as steam. The retort gas heats the retorts
//!   first, then coal; what gas is left burns to the air. The oil and the
//!   ammonia liquor go to the warehouse, the spent rock to a dump.
//!
//! PET1e: a refinery set to crack distils a crude with the record (the
//! paraffinic crude) slowly: its cracked gas fires the still and pans first,
//! what is left burns to the air, and there is no paraffin. Another crude is
//! distilled straight, and the day says so.
//!
//! Both work the most of their size that the feeds, the fuel, the river and
//! the day's funds allow [simplification: a short day is the same works at a
//! smaller flow; the week of chilling is done in the day].

use super::kilns::SodaDraw;
use super::power_house::steam_flue;
use super::superphosphate::{AcidDraw, acid_lot_from_stock};
use super::*;
use chemifacta_core::{
    fertilizer::lots::ammonia_liquor,
    high_pressure::compression::{Drive, drive_energy},
    kiln,
    metallurgy::lot::species_molar_mass_formula,
    nitric::plant::plant_params,
    petroleum_refining::{
        OilOrigin, PetroleumLot, RockGround, RockSample, data, distill,
        plant::{self, Fractions, RefineForm, Washing},
        retort::{self, RetortRun},
        stock, treat,
    },
    power,
    soap::{
        Amounts, Ion, MATERIAL_MIX, MATERIAL_SODA_ASH,
        causticize::{CausticizeSettings, causticize},
        works::works_settings as soap_settings,
    },
};
use chemifacta_environment::Micrograms;
use chemifacta_world::{BedKind, CrudeFamily, PetroleumData, bed_lot};

pub use chemifacta_core::petroleum_refining::Cut;

/// Specific heat of the cooling water, J/kg/K.
const WATER_J_PER_KG_K: f64 = 4184.0;
/// Heat below which no coal is drawn, J.
const HEAT_TRACE_J: f64 = 1e-3;
/// A lead chamber or depot acid below this is not shown as the depot's
/// strength, kg.
const ACID_SHOWN_KG: f64 = 1.0;
const CELSIUS_K: f64 = 273.15;

/// 「原油の出どころ」
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrudeSource {
    /// 「油井のタンク（%s）」: the tank filled by this well of the region.
    Tank(u64),
    /// 「倉庫の乾留の粗油」
    RetortOil,
    /// PET1d-2: the warehouse's crude brought from region `origin`'s tanks.
    Stored { origin: u32, family: CrudeFamily },
}

/// PET1d-2.1: crude brought from another region's tank, one warehouse item
/// for each region of origin and family: (origin, family, item). The refinery
/// distils each family by its own table; the screens name an item by its
/// region of origin, not by its family.
pub const CRUDE_ITEMS: [(u32, CrudeFamily, &str); 18] = [
    (1, CrudeFamily::Paraffinic, "crude_1_paraffinic"),
    (1, CrudeFamily::Naphthenic, "crude_1_naphthenic"),
    (1, CrudeFamily::SourHeavy, "crude_1_sour_heavy"),
    (2, CrudeFamily::Paraffinic, "crude_2_paraffinic"),
    (2, CrudeFamily::Naphthenic, "crude_2_naphthenic"),
    (2, CrudeFamily::SourHeavy, "crude_2_sour_heavy"),
    (3, CrudeFamily::Paraffinic, "crude_3_paraffinic"),
    (3, CrudeFamily::Naphthenic, "crude_3_naphthenic"),
    (3, CrudeFamily::SourHeavy, "crude_3_sour_heavy"),
    (4, CrudeFamily::Paraffinic, "crude_4_paraffinic"),
    (4, CrudeFamily::Naphthenic, "crude_4_naphthenic"),
    (4, CrudeFamily::SourHeavy, "crude_4_sour_heavy"),
    (5, CrudeFamily::Paraffinic, "crude_5_paraffinic"),
    (5, CrudeFamily::Naphthenic, "crude_5_naphthenic"),
    (5, CrudeFamily::SourHeavy, "crude_5_sour_heavy"),
    (6, CrudeFamily::Paraffinic, "crude_6_paraffinic"),
    (6, CrudeFamily::Naphthenic, "crude_6_naphthenic"),
    (6, CrudeFamily::SourHeavy, "crude_6_sour_heavy"),
];

/// The item the crude of `family` from region `origin` travels and waits as.
pub fn crude_item(origin: u32, family: CrudeFamily) -> Option<&'static str> {
    CRUDE_ITEMS
        .iter()
        .find(|c| c.0 == origin && c.1 == family)
        .map(|c| c.2)
}

/// The region of origin and family of a crude item (None: another item).
pub fn crude_item_parts(item: &str) -> Option<(u32, CrudeFamily)> {
    CRUDE_ITEMS.iter().find(|c| c.2 == item).map(|c| (c.0, c.1))
}

/// A kg of a family's crude as a refinery charges it.
fn family_charge(family: CrudeFamily) -> Result<PetroleumLot> {
    let origin = match family {
        CrudeFamily::Paraffinic => OilOrigin::Paraffinic,
        CrudeFamily::Naphthenic => OilOrigin::Naphthenic,
        CrudeFamily::SourHeavy => OilOrigin::SourHeavy,
    };
    let fractions = &PetroleumData::bundled()?.family(family).fractions;
    refine(stock::crude_lot(origin, 1.0, fractions))
}

/// What the player chooses for a refinery (its size is the crude it takes a
/// day).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefineryInput {
    pub source: CrudeSource,
    /// 「区切り %d：%s」: the upper row of each receiver.
    pub cuts: Vec<Cut>,
    /// 「灯油に混ぜるナフサの割合 %d %%」
    pub naphtha_blend_percent: u32,
    /// 「ナフサを燃料にする」
    pub burn_naphtha: bool,
    /// 「重油から蝋を搾る」
    pub press_wax: bool,
    /// 「酸の泥」: 「酸を取り戻す」 (otherwise 「捨てる」).
    pub recover_acid: bool,
    /// PET1e 「蒸留のしかた」: 「ゆっくり蒸留する（分解）」. Omitted when not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cracking: bool,
}
impl RefineryInput {
    pub fn form(&self) -> RefineForm {
        RefineForm {
            cuts: self.cuts.clone(),
            naphtha_blend_percent: self.naphtha_blend_percent,
            press_wax: self.press_wax,
            slow: self.cracking,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefineryState {
    pub input: RefineryInput,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bund: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lightning_conductor: bool,
}

/// What kept a refinery's day below its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefineryLimit {
    Crude,
    WashAcid,
    /// The soda ash and the quicklime to causticize.
    SodaAsh,
    Quicklime,
    Fuel,
    Water,
    Funds,
}
impl RefineryLimit {
    pub fn code(self) -> &'static str {
        match self {
            Self::Crude => "crude",
            Self::WashAcid => "wash_acid",
            Self::SodaAsh => "soda_ash",
            Self::Quicklime => "quicklime",
            Self::Fuel => "fuel",
            Self::Water => "water",
            Self::Funds => "funds",
        }
    }
    fn reason(self) -> WorksReason {
        match self {
            Self::Crude => WorksReason::NoCrude,
            Self::WashAcid => WorksReason::NoWashAcid,
            Self::SodaAsh => WorksReason::NoSodaAsh,
            Self::Quicklime => WorksReason::NoQuicklime,
            Self::Fuel => WorksReason::NoFuel,
            Self::Water => WorksReason::NoWater,
            Self::Funds => WorksReason::OperatingFunds,
        }
    }
}

/// A refinery's last running day (kg unless named).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefineryRecord {
    pub crude_kg: f64,
    pub lamp_oil_kg: f64,
    /// The day's lamp oil's burning point, K, where it is measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burning_point_k: Option<f64>,
    /// Whether the day's lamp oil meets the market's standard.
    pub lamp_passes: bool,
    pub wax_kg: f64,
    /// Naphtha not blended into the lamp oil (stored or burned).
    pub naphtha_kg: f64,
    /// Heavy oil and still residue made (burned or stored).
    pub heavy_kg: f64,
    pub coke_kg: f64,
    /// The lead chamber acid taken, as it is, and the warehouse's caustic
    /// soda items.
    pub acid_kg: f64,
    pub caustic_kg: f64,
    /// What was causticized in the works, and the lime mud to the dump.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub soda_ash_kg: f64,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub quicklime_kg: f64,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub causticizing_mud_kg: f64,
    /// The acid sludge drawn off the washes.
    pub sludge_kg: f64,
    /// The acid won back and its H2SO4 mass fraction.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub recovered_acid_kg: f64,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub recovered_acid_fraction: f64,
    /// Spent soda to the river.
    pub spent_soda_kg: f64,
    /// Own oil and coke burned (the stored off-specification kerosene among
    /// it), and coal for the furnaces and for chilling.
    pub own_fuel_kg: f64,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub off_spec_burnt_kg: f64,
    /// PET1e: the day was cracked, its gas burned in the furnaces and to the
    /// air; or cracking was asked of a crude without the record, which was
    /// distilled straight.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cracked: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_cracking_record: bool,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub cracked_gas_burnt_kg: f64,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub cracked_gas_flared_kg: f64,
    pub coal_kg: f64,
    pub chiller_coal_kg: f64,
    /// River water drawn, t (the cooling water goes back).
    pub water_t: f64,
    /// Lamp oil (off-specification too) and naphtha held at the day's end
    /// (the stocks a fire would meet; ACID2e).
    pub lamp_oil_stock_kg: f64,
    pub naphtha_stock_kg: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<RefineryLimit>,
}

/// What the player chooses for a shale retort works (its size is the rock it
/// retorts a day).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShaleRetortInput {
    /// 「岩」: 「油母頁岩」「燭炭」
    pub rock: BedKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShaleRetortState {
    pub input: ShaleRetortInput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetortWorksLimit {
    Rock,
    Fuel,
    Water,
    Funds,
}
impl RetortWorksLimit {
    pub fn code(self) -> &'static str {
        match self {
            Self::Rock => "rock",
            Self::Fuel => "fuel",
            Self::Water => "water",
            Self::Funds => "funds",
        }
    }
    fn reason(self) -> WorksReason {
        match self {
            Self::Rock => WorksReason::NoRock,
            Self::Fuel => WorksReason::NoFuel,
            Self::Water => WorksReason::NoWater,
            Self::Funds => WorksReason::OperatingFunds,
        }
    }
}

/// A shale retort works' last running day (kg unless named).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShaleRetortRecord {
    pub rock_kg: f64,
    pub oil_kg: f64,
    pub liquor_kg: f64,
    pub spent_kg: f64,
    /// Retort gas that heated the retorts, and the rest burned to the air.
    pub gas_burnt_kg: f64,
    pub gas_flared_kg: f64,
    pub coal_kg: f64,
    /// River water drawn, t.
    pub water_t: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<RetortWorksLimit>,
}

/// A plant's size, crew and construction.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlantSizeSettings {
    pub min_grams_per_day: u64,
    pub max_grams_per_day: u64,
    pub default_grams_per_day: u64,
    pub min_crew: u64,
    pub t_per_person_day: f64,
    pub construction_silver_per_t_per_day: u64,
}
impl PlantSizeSettings {
    pub fn crew(&self, grams_per_day: u64) -> u64 {
        ((grams_per_day as f64 / 1e6 / self.t_per_person_day - 1e-9).ceil() as u64)
            .max(self.min_crew)
    }
    pub fn construction_silver(&self, grams_per_day: u64) -> Result<u64> {
        u64::try_from(
            u128::from(grams_per_day) * u128::from(self.construction_silver_per_t_per_day)
                / 1_000_000,
        )
        .map_err(error)
    }
    pub(super) fn in_range(&self, grams_per_day: u64) -> bool {
        (self.min_grams_per_day..=self.max_grams_per_day).contains(&grams_per_day)
    }
    pub(super) fn valid(&self) -> bool {
        self.min_grams_per_day > 0
            && self.in_range(self.default_grams_per_day)
            && self.min_crew > 0
            && self.t_per_person_day > 0.0
            && self.construction_silver_per_t_per_day > 0
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PetroleumWorksSettings {
    pub schema_version: u32,
    pub classification: String,
    pub refinery: PlantSizeSettings,
    pub shale_retort: PlantSizeSettings,
}
impl PetroleumWorksSettings {
    pub fn bundled() -> Result<&'static Self> {
        static S: OnceLock<std::result::Result<PetroleumWorksSettings, String>> = OnceLock::new();
        S.get_or_init(|| {
            let s: PetroleumWorksSettings = toml::from_str(include_str!(
                "../../../../../data/economy/petroleum-works.toml"
            ))
            .map_err(|e| e.to_string())?;
            if s.schema_version != 1
                || s.classification != "provisional"
                || !s.refinery.valid()
                || !s.shale_retort.valid()
            {
                return Err("invalid petroleum works settings".into());
            }
            Ok(s)
        })
        .as_ref()
        .map_err(|e| error(e.clone()))
    }
}

pub(super) fn checked_refinery(grams_per_day: u64, input: &RefineryInput) -> Result<()> {
    if !PetroleumWorksSettings::bundled()?
        .refinery
        .in_range(grams_per_day)
    {
        return Err(refusal(WorksRefusal::InvalidRefineryRate));
    }
    if let CrudeSource::Stored { origin, family } = input.source
        && crude_item(origin, family).is_none()
    {
        return Err(refusal(WorksRefusal::InvalidRefinery));
    }
    input
        .form()
        .check()
        .map_err(|_| refusal(WorksRefusal::InvalidRefinery))
}

pub(super) fn checked_retort_works(grams_per_day: u64) -> Result<()> {
    if !PetroleumWorksSettings::bundled()?
        .shale_retort
        .in_range(grams_per_day)
    {
        return Err(refusal(WorksRefusal::InvalidRetortRate));
    }
    Ok(())
}

/// The family of the oil in a region's structure.
fn structure_family(region: &Region, structure: u32) -> Result<CrudeFamily> {
    region
        .petroleum()
        .and_then(|r| r.system.structure(structure))
        .and_then(|s| s.family)
        .ok_or_else(|| error("crude family"))
}

fn mass_of(formula: &str) -> Result<f64> {
    species_molar_mass_formula(formula, elements()?).map_err(error)
}

fn refine<T>(
    r: std::result::Result<T, chemifacta_core::petroleum_refining::RefineError>,
) -> Result<T> {
    r.map_err(error)
}

/// A petroleum lot as the warehouse keeps it: the parts' elements as one
/// material, the chemicals as they are.
fn oil_lot(oil: &PetroleumLot, record: &str) -> Result<Lot> {
    let mut elements_kg: BTreeMap<String, f64> = BTreeMap::new();
    for part in &oil.parts {
        for (e, kg) in &part.elements_kg {
            *elements_kg.entry(e.clone()).or_default() += kg;
        }
    }
    let mut components = Vec::new();
    let mass: f64 = elements_kg.values().sum();
    if mass > 0.0 {
        components.push(Component::Matrix {
            record: record.into(),
            mass_kg: mass,
            mass_fractions: elements_kg
                .into_iter()
                .map(|(e, kg)| (e, kg / mass))
                .collect(),
        });
    }
    for (formula, &kg) in &oil.chemicals_kg {
        let (chemical_record, phase) = match formula.as_str() {
            "H2SO4" => (chemifacta_core::fertilizer::SULFURIC_RECORD, "l"),
            "H2O" => (chemifacta_core::fertilizer::MATERIAL_WATER, "l"),
            _ => return Err(error("petroleum lot chemical")),
        };
        components.push(Component::Chemical {
            record: chemical_record.into(),
            formula: formula.clone(),
            phase: phase.into(),
            mol: kg / mass_of(formula)?,
        });
    }
    Ok(Lot::new(record, "petroleum-works", components))
}

/// The heat a kg of a fuel oil, coke or retort gas gives (the coal's rule by
/// elements), J.
fn fuel_j_per_kg(oil: &PetroleumLot) -> Result<f64> {
    let lot = oil_lot(oil, &oil.record)?;
    Ok(kiln::fuel(&lot, elements()?)
        .map_err(error)?
        .combustion_j_per_kg)
}

/// The retort oil held in the warehouse, a kg of it as the refinery reads it.
/// Shale and cannel oil follow the same table [simplification].
fn retort_oil_charge(lot: &Lot) -> Result<PetroleumLot> {
    let e = elements()?;
    let mut elements_kg: BTreeMap<String, f64> = BTreeMap::new();
    for (symbol, mol) in lot.element_mol(e).map_err(error)? {
        elements_kg.insert(
            symbol.clone(),
            mol * species_molar_mass_formula(&symbol, e).map_err(error)?,
        );
    }
    let mass: f64 = elements_kg.values().sum();
    ensure(mass > 0.0, "retort oil without mass")?;
    elements_kg.values_mut().for_each(|kg| *kg /= mass);
    let mut charge = PetroleumLot::new(stock::RETORT_OIL_RECORD);
    charge.parts = refine(stock::decompose(OilOrigin::Shale, &elements_kg))?;
    Ok(charge)
}

pub(super) fn water_stock(kg: f64) -> Result<Stock> {
    let ug = (kg.max(0.0) * 1e9).round() as u128;
    Ok(Stock::new(
        (ug > 0)
            .then(|| -> Result<(Chemical, Micrograms)> {
                Ok((Chemical::new("H2O", Phase::Liquid)?, Micrograms(ug)))
            })
            .transpose()?,
    )?)
}

/// The H2SO4 and water of an acid lot, kg, and its other components.
pub(super) fn split_acid(lot: &Lot) -> Result<(f64, f64, Vec<Component>)> {
    let (mut acid, mut water) = (0.0, 0.0);
    let mut rest = Vec::new();
    for c in &lot.components {
        match c {
            Component::Chemical { formula, mol, .. } if formula == "H2SO4" => {
                acid += mol * mass_of("H2SO4")?;
            }
            Component::Chemical { formula, mol, .. } if formula == "H2O" => {
                water += mol * mass_of("H2O")?;
            }
            other => rest.push(other.clone()),
        }
    }
    Ok((acid, water, rest))
}

/// Where the day's crude comes from.
enum CrudePlan {
    Tank(u64),
    /// A warehouse item.
    Item(&'static str, ItemPlan),
}

/// The refinery's streams that can fire its furnaces, in the order they do.
#[derive(Clone, Copy)]
enum Stream {
    Coke,
    Residue,
    Naphtha,
    Heavy,
}

fn stream(f: &Fractions, s: Stream) -> &PetroleumLot {
    match s {
        Stream::Coke => &f.coke,
        Stream::Residue => &f.residue,
        Stream::Naphtha => &f.naphtha,
        Stream::Heavy => &f.heavy,
    }
}

/// The warehouse caustic soda a wash takes.
pub(super) struct CausticTake {
    pub(super) parts: Vec<(&'static str, ItemPlan)>,
    /// NaOH in them and their water, kg.
    pub(super) naoh_kg: f64,
    pub(super) water_kg: f64,
}

/// What a kg of NaOH made in the works takes, at the soap works' pot
/// proportions (its lye is weaker than the wash's 12 °B)
/// [simplification: weighed as pure reagents, as the soap works does].
#[derive(Debug, Clone, Copy)]
pub(super) struct CausticUnit {
    pub(super) soda_kg: f64,
    pub(super) lime_kg: f64,
    /// Water into the pot, and the water in the clear lye drawn off.
    pub(super) water_kg: f64,
    pub(super) lye_water_kg: f64,
}

pub(super) fn causticize_unit() -> Result<CausticUnit> {
    static UNIT: OnceLock<std::result::Result<CausticUnit, String>> = OnceLock::new();
    UNIT.get_or_init(|| {
        let unit = || -> Result<CausticUnit> {
            let f = &soap_settings().map_err(error)?.formulation;
            let (oh_mol, lye_water_kg) = soap::full_lye(1.0)?;
            let naoh_kg = oh_mol * mass_of("NaOH")?;
            ensure(naoh_kg > 0.0, "causticizing unit")?;
            Ok(CausticUnit {
                soda_kg: f.soda_ash_per_fat_kg / naoh_kg,
                lime_kg: f.quicklime_per_fat_kg / naoh_kg,
                water_kg: f.causticize_water_per_fat_kg / naoh_kg,
                lye_water_kg: lye_water_kg / naoh_kg,
            })
        };
        unit().map_err(|e| e.to_string())
    })
    .as_ref()
    .copied()
    .map_err(|e| error(e.clone()))
}

/// The soda ash and quicklime a day causticizes.
struct CausticizePlan {
    soda_kg: f64,
    lime_kg: f64,
    water_kg: f64,
    soda: SodaDraw,
    lime: ItemPlan,
}

/// Heat to bring the pot to the causticizing temperature, J (its slaking
/// and reaction heats are not counted, as in the soap works).
pub(super) fn causticize_heat_j(soda_kg: f64, lime_kg: f64, water_kg: f64) -> Result<f64> {
    let s = soap_settings().map_err(error)?;
    let rise =
        CELSIUS_K + s.causticize.temperature_c - refine(data::settings())?.plant.chill_start_k;
    Ok((water_kg * s.thermal.water_cp_j_per_kg_k
        + (soda_kg + lime_kg) * s.thermal.solids_cp_j_per_kg_k)
        * rise.max(0.0))
}

/// A stock drawn short of a day's need (beyond rounding).
pub(super) fn short_of(got_kg: f64, need_kg: f64) -> bool {
    got_kg < need_kg * (1.0 - 1e-6) - 2e-9
}

/// A day of `grams` of crude.
struct DayPlan {
    grams: u64,
    crude: CrudePlan,
    acid: Option<AcidDraw>,
    /// H2SO4 mass fraction of the drawn acid.
    strength: f64,
    caustic: Vec<(&'static str, ItemPlan)>,
    causticize: Option<CausticizePlan>,
    soda_dilution_kg: f64,
    /// kg of each own stream burned (coke, residue, naphtha, heavy).
    own_fuel_kg: [f64; 4],
    /// The cracked gas the furnaces take, kg.
    cracked_gas_kg: f64,
    /// The stored off-specification kerosene burned.
    off_spec: Option<ItemPlan>,
    coal_kg: f64,
    chiller_coal_kg: f64,
    boiler_steam_kg: f64,
    /// River water drawn, kg.
    water_kg: f64,
    freight: f64,
}

/// How a unit charge goes through the still.
struct UnitRun {
    unit: Fractions,
    cracked: bool,
    no_cracking_record: bool,
}

/// A kg of `charge` as the refinery's settings distil it: slowly when asked
/// and the crude has the record, straight otherwise.
fn unit_run(charge: &PetroleumLot, input: &RefineryInput) -> Result<UnitRun> {
    let cracked = input.cracking && refine(distill::has_cracking_record(charge))?;
    let form = RefineForm {
        slow: cracked,
        ..input.form()
    };
    Ok(UnitRun {
        unit: refine(plant::fractions(charge, &form))?,
        cracked,
        no_cracking_record: input.cracking && !cracked,
    })
}

/// What a day's size is worked out from.
struct Refinery<'a> {
    input: &'a RefineryInput,
    /// A kg of the crude through the still and the press.
    unit: Fractions,
    cracked: bool,
    position: Position,
    full_grams: u64,
}

impl RegionalIndustry {
    /// A kg of the refinery's crude as it would be charged (None: its source
    /// holds nothing).
    fn refinery_charge(
        &self,
        region: &Region,
        source: CrudeSource,
    ) -> Result<Option<PetroleumLot>> {
        match source {
            CrudeSource::Tank(id) => {
                let Some(tank) = self.petroleum_works().tanks().get(&id) else {
                    return Ok(None);
                };
                Ok(Some(family_charge(structure_family(
                    region,
                    tank.structure,
                )?)?))
            }
            CrudeSource::Stored { origin, family } => crude_item(origin, family)
                .is_some_and(|item| self.works_store.contains_key(item))
                .then(|| family_charge(family))
                .transpose(),
            CrudeSource::RetortOil => match self.works_store.get(SHALE_CRUDE) {
                Some(lot) => Ok(Some(retort_oil_charge(lot)?)),
                None => Ok(None),
            },
        }
    }

    /// The acid of the region's lead chambers and depot that washes: 74 %
    /// H2SO4 or more.
    fn wash_acid_draw(
        &self,
        h2so4_kg: f64,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<AcidDraw> {
        let limit = refine(data::settings().map(|s| s.treatment.minimum_acid_mass_fraction))?;
        let h2so4 = Chemical::new("H2SO4", Phase::Liquid)?;
        self.plan_acid_draw_where(h2so4_kg, road, region, to, |stock| {
            let total = mass(stock)?;
            Ok(total > 0
                && stock.entries().get(&h2so4).map_or(0, |m| m.0) as f64
                    >= limit * total as f64 * (1.0 - 1e-12))
        })
    }

    /// PET1d-2: the family of the crude in the tank of well `well` (its
    /// item's, with the region it leaves).
    pub fn crude_tank_family(&self, region: &Region, well: u64) -> Result<CrudeFamily> {
        let tank = self
            .petroleum_works()
            .tanks()
            .get(&well)
            .ok_or_else(|| error("no crude tank"))?;
        structure_family(region, tank.structure)
    }

    /// PET1d-2: `micrograms` (whole grams) of a tank's crude toward another
    /// region: its lot, into the works' account and shipped out.
    pub(in crate::regional) fn ship_crude_tank(
        &mut self,
        region: &Region,
        well: u64,
        micrograms: u128,
    ) -> Result<Lot> {
        let grams = u64::try_from(micrograms / 1_000_000).map_err(error)?;
        let lot = self.issue_crude(region, well, grams)?;
        self.works_account.inputs.add_lot(&lot)?;
        self.works_account.shipped.add_lot(&lot)?;
        Ok(lot)
    }

    /// The H2SO4 mass fraction of the region's strongest acid held (the
    /// lead chambers' warehouses and the depot), which the washes read
    /// (「倉庫の硫酸の濃さ」); None: no acid of a kilogram or more.
    pub fn strongest_acid_fraction(&self) -> Result<Option<f64>> {
        let h2so4 = Chemical::new("H2SO4", Phase::Liquid)?;
        let mut strongest: Option<f64> = None;
        for (_, _, stock) in self.acid_stocks()? {
            let total = mass(stock)?;
            if (total as f64) < ACID_SHOWN_KG * 1e9 {
                continue;
            }
            let fraction = stock.entries().get(&h2so4).map_or(0, |m| m.0) as f64 / total as f64;
            strongest = Some(strongest.map_or(fraction, |s: f64| s.max(fraction)));
        }
        Ok(strongest)
    }

    pub(super) fn refinery_ready(
        &self,
        region: &Region,
        works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let state = works
            .refinery
            .as_ref()
            .ok_or_else(|| error("refinery without state"))?;
        let Some(charge) = self.refinery_charge(region, state.input.source)? else {
            return Ok(Err(WorksReason::NoCrude));
        };
        let unit = unit_run(&charge, &state.input)?.unit;
        if refine(plant::wash_h2so4_kg(&unit.lamp))? > 0.0 {
            let limit = refine(data::settings().map(|s| s.treatment.minimum_acid_mass_fraction))?;
            let h2so4 = Chemical::new("H2SO4", Phase::Liquid)?;
            let mut strong = false;
            for (_, _, stock) in self.acid_stocks()? {
                strong |= stock.entries().get(&h2so4).map_or(0, |m| m.0) as f64
                    >= limit * mass(stock)? as f64 * (1.0 - 1e-12);
            }
            if !strong {
                return Ok(Err(WorksReason::NoWashAcid));
            }
            if self.works_item_kg(CAUSTIC_SODA)? + self.works_item_kg(CAUSTIC_LIQUOR)? <= 0.0 {
                if self.glassworks_soda_ash_kg()? <= 0.0 {
                    return Ok(Err(WorksReason::NoSodaAsh));
                }
                if self.works_item_kg(QUICKLIME)? <= 0.0 {
                    return Ok(Err(WorksReason::NoQuicklime));
                }
            }
        }
        Ok(Ok(()))
    }

    /// The warehouse's caustic soda toward `naoh_kg`: the 50 % soda first,
    /// then the cell liquor.
    pub(super) fn caustic_for(
        &self,
        naoh_kg: f64,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<CausticTake> {
        let mut parts = Vec::new();
        let mut left = naoh_kg;
        let mut water = 0.0;
        for item in [CAUSTIC_SODA, CAUSTIC_LIQUOR] {
            if left <= naoh_kg * 1e-9 {
                break;
            }
            let Some(lot) = self.works_store.get(item) else {
                continue;
            };
            let read = soap::bought_caustic(std::slice::from_ref(lot))?;
            let kg = lot_kg(lot)?;
            let per_kg = read.naoh_kg / kg;
            if per_kg <= 0.0 {
                continue;
            }
            let plan = self.plan_item(road, region, item, left / per_kg * (1.0 + 1e-9), to)?;
            if plan.kg > 0.0 {
                left -= plan.kg * per_kg;
                water += plan.kg * read.water_kg / kg;
                parts.push((item, plan));
            }
        }
        Ok(CausticTake {
            parts,
            naoh_kg: (naoh_kg - left).min(naoh_kg),
            water_kg: water,
        })
    }

    /// The draws of a day of `grams` of crude, or what falls short.
    fn refinery_day(
        &self,
        shift: &Refinery<'_>,
        grams: u64,
        road: &mut Haul,
        region: &Region,
        node: u32,
        available: u64,
    ) -> Result<std::result::Result<DayPlan, RefineryLimit>> {
        let values = refine(data::settings())?.plant;
        let to = shift.position;
        let kg = grams as f64 / 1000.0;
        let unit = &shift.unit;
        let mut freight = 0.0;
        let crude = match shift.input.source {
            CrudeSource::Tank(id) => {
                let Some(tank) = self.petroleum_works().tanks().get(&id) else {
                    return Ok(Err(RefineryLimit::Crude));
                };
                if tank.grams < grams {
                    return Ok(Err(RefineryLimit::Crude));
                }
                let from = tank.position;
                let Some(rate) = road.per_kg(region, from, to)? else {
                    return Ok(Err(RefineryLimit::Crude));
                };
                freight += kg * rate;
                CrudePlan::Tank(id)
            }
            CrudeSource::RetortOil | CrudeSource::Stored { .. } => {
                let item = match shift.input.source {
                    CrudeSource::Stored { origin, family } => {
                        crude_item(origin, family).ok_or_else(|| error("crude origin"))?
                    }
                    _ => SHALE_CRUDE,
                };
                let plan = self.plan_item(road, region, item, kg, to)?;
                if plan.kg < kg * (1.0 - 1e-9) {
                    return Ok(Err(RefineryLimit::Crude));
                }
                freight += plan.freight;
                CrudePlan::Item(item, plan)
            }
        };
        // The washes.
        let h2so4_kg = refine(plant::wash_h2so4_kg(&unit.lamp))? * kg;
        let mut acid = None;
        let mut strength = 1.0;
        let mut caustic = Vec::new();
        let mut causticizing = None;
        let mut soda_dilution_kg = 0.0;
        let mut washing: Option<Washing> = None;
        if h2so4_kg > 0.0 {
            let draw = self.wash_acid_draw(h2so4_kg, road, region, to)?;
            if draw.h2so4_kg < h2so4_kg * (1.0 - 1e-9) {
                return Ok(Err(RefineryLimit::WashAcid));
            }
            let (h, w, _) = split_acid(&acid_lot_from_stock(&self.dry_acid_draw(&draw)?)?)?;
            strength = h / (h + w);
            freight += draw.freight;
            acid = Some(draw);
            let washed = refine(plant::wash_lamp(&unit.lamp, strength))?;
            let naoh_kg = washed.soda_naoh_kg * kg;
            let taken = self.caustic_for(naoh_kg, road, region, to)?;
            let mut lye_water_kg = taken.water_kg;
            let rest = naoh_kg - taken.naoh_kg;
            if rest > naoh_kg * 1e-9 {
                let unit = causticize_unit()?;
                // BUG2: by the soda ash's Na2CO3 and the quicklime's free lime.
                let na2co3_kg = rest * unit.soda_kg;
                let (soda, held_na2co3_kg) =
                    self.soda_draw_by_na2co3(na2co3_kg, soap::soap_soda_lot, road, region, to)?;
                if short_of(held_na2co3_kg, na2co3_kg) {
                    return Ok(Err(RefineryLimit::SodaAsh));
                }
                let soda_kg = soda.kg;
                let lime_share = self.quicklime_free_lime_share()?;
                if lime_share <= 0.0 {
                    return Ok(Err(RefineryLimit::Quicklime));
                }
                let lime_kg = rest * unit.lime_kg / lime_share;
                let lime = self.plan_item(road, region, QUICKLIME, lime_kg, to)?;
                if short_of(lime.kg, lime_kg) {
                    return Ok(Err(RefineryLimit::Quicklime));
                }
                freight += soda.freight(1.0) + lime.freight;
                lye_water_kg += rest * unit.lye_water_kg;
                causticizing = Some(CausticizePlan {
                    soda_kg,
                    lime_kg,
                    water_kg: rest * unit.water_kg,
                    soda,
                    lime,
                });
            }
            // The wash is made up to its sourced strength with river water
            // (a weaker lye from the works goes in as it is).
            soda_dilution_kg = (washed.soda_water_kg * kg - lye_water_kg).max(0.0);
            freight += taken.parts.iter().map(|(_, p)| p.freight).sum::<f64>();
            caustic = taken.parts;
            washing = Some(washed);
        }
        // The acid pans' water and heat.
        let mut dilution_kg = 0.0;
        let mut pan_j = 0.0;
        if shift.input.recover_acid
            && let Some(washed) = &washing
            && washed.sludge.chemical_kg("H2SO4") > 0.0
        {
            let recovery = refine(plant::recover_acid(&washed.sludge.times(kg)))?;
            dilution_kg = recovery.dilution_water_kg;
            pan_j = recovery.heat_j;
        }
        let (causticize_water_kg, causticize_j) = match &causticizing {
            Some(c) => (
                c.water_kg,
                causticize_heat_j(c.soda_kg, c.lime_kg, c.water_kg)?,
            ),
            None => (0.0, 0.0),
        };
        // The furnaces: the cracked gas first (it cannot be kept), then the
        // stored off-specification kerosene (kept only to be burned), the
        // day's own oil and coal.
        let mut left_j = (unit.distill_j * kg + pan_j + causticize_j) / values.furnace_efficiency;
        let mut cracked_gas_kg = 0.0;
        if shift.cracked {
            let held = unit.vent.mass_kg() * kg;
            if held > 0.0 && left_j > HEAT_TRACE_J {
                let per_kg = fuel_j_per_kg(&unit.vent)?;
                cracked_gas_kg = held.min(left_j / per_kg);
                left_j = (left_j - cracked_gas_kg * per_kg).max(0.0);
            }
        }
        let mut off_spec = None;
        if left_j > HEAT_TRACE_J
            && let Some(held) = self.works_store.get(OFF_SPEC_LAMP_OIL)
        {
            let per_kg = kiln::fuel(held, elements()?)
                .map_err(error)?
                .combustion_j_per_kg;
            let plan = self.plan_item(road, region, OFF_SPEC_LAMP_OIL, left_j / per_kg, to)?;
            if plan.kg > 0.0 {
                left_j = (left_j - plan.kg * per_kg).max(0.0);
                freight += plan.freight;
                off_spec = Some(plan);
            }
        }
        let mut own_fuel_kg = [0.0; 4];
        for (i, s) in [
            Stream::Coke,
            Stream::Residue,
            Stream::Naphtha,
            Stream::Heavy,
        ]
        .into_iter()
        .enumerate()
        {
            if matches!(s, Stream::Naphtha) && !shift.input.burn_naphtha {
                continue;
            }
            let lot = stream(unit, s);
            let held = lot.mass_kg() * kg;
            if held <= 0.0 || left_j <= HEAT_TRACE_J {
                continue;
            }
            let per_kg = fuel_j_per_kg(lot)?;
            let burnt = held.min(left_j / per_kg);
            own_fuel_kg[i] = burnt;
            left_j = (left_j - burnt * per_kg).max(0.0);
        }
        // The chillers' steam engine (HP1e-2's cold water form).
        let chill_j = unit.chill_j * kg;
        let work_j = chill_j / values.chiller_coefficient_of_performance;
        let boiler_steam_kg = if work_j > 0.0 {
            drive_energy(work_j, Drive::Steam).map_err(error)?.steam_kg
        } else {
            0.0
        };
        let (mut coal_kg, mut chiller_coal_kg) = (0.0, 0.0);
        if left_j > HEAT_TRACE_J || boiler_steam_kg > 0.0 {
            let Some((combustion, reach)) = self.fuel_supply(KilnFuel::Coal, road, region, to)?
            else {
                return Ok(Err(RefineryLimit::Fuel));
            };
            if left_j > HEAT_TRACE_J {
                coal_kg = left_j / combustion;
            }
            if boiler_steam_kg > 0.0 {
                chiller_coal_kg = Self::steam_fuel_kg(boiler_steam_kg, combustion)?;
            }
            let total = coal_kg + chiller_coal_kg;
            if total > reach + 1e-6 {
                return Ok(Err(RefineryLimit::Fuel));
            }
            freight += self
                .fuel_take(KilnFuel::Coal, total, road, region, to)?
                .freight();
        }
        // River water: into the works (the pans, the soda wash, the boiler),
        // the boiler's blowdown and the once-through cooling water.
        let boiler = &power::settings().map_err(error)?.boiler;
        let rise = plant_params().map_err(error)?.works.cooling_water_rise_k;
        let cooling_kg = (chill_j + work_j) / (WATER_J_PER_KG_K * rise);
        let water_kg = dilution_kg
            + causticize_water_kg
            + soda_dilution_kg
            + boiler_steam_kg * (1.0 + boiler.blowdown_share)
            + cooling_kg;
        let river_kg = self
            .environment
            .water_node_stock(node)
            .map_or(0.0, |s| s.water_mass().0 as f64 / 1e9);
        if water_kg > 0.0 && water_kg + 1.0 > river_kg {
            return Ok(Err(RefineryLimit::Water));
        }
        if charge_value(freight)? > available {
            return Ok(Err(RefineryLimit::Funds));
        }
        Ok(Ok(DayPlan {
            grams,
            crude,
            acid,
            strength,
            caustic,
            causticize: causticizing,
            soda_dilution_kg,
            own_fuel_kg,
            cracked_gas_kg,
            off_spec,
            coal_kg,
            chiller_coal_kg,
            boiler_steam_kg,
            water_kg,
            freight,
        }))
    }

    /// The largest day up to the refinery's size that the draws allow.
    fn refinery_largest_day(
        &self,
        shift: &Refinery<'_>,
        road: &mut Haul,
        region: &Region,
        node: u32,
        available: u64,
    ) -> Result<std::result::Result<(DayPlan, Option<RefineryLimit>), RefineryLimit>> {
        let full = shift.full_grams;
        let mut short = match self.refinery_day(shift, full, road, region, node, available)? {
            Ok(plan) => return Ok(Ok((plan, None))),
            Err(short) => short,
        };
        let (mut low, mut high) = (0, full);
        let mut best = None;
        // Down to a millionth of the size (at least a gram).
        while high - low > (full / 1_000_000).max(1) {
            let mid = low + (high - low) / 2;
            match self.refinery_day(shift, mid, road, region, node, available)? {
                Ok(plan) => {
                    low = mid;
                    best = Some(plan);
                }
                Err(s) => {
                    high = mid;
                    short = s;
                }
            }
        }
        Ok(match best {
            Some(plan) => Ok((plan, Some(short))),
            None => Err(short),
        })
    }

    /// Burn gas or oil elements: the flue to the air, the air drawn in.
    pub(super) fn burn_oil(
        &mut self,
        works: &Works,
        port: &str,
        elements_mol: &BTreeMap<String, f64>,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<()> {
        if elements_mol.values().all(|n| *n <= 0.0) {
            return Ok(());
        }
        let (flue, air) = combustion(elements_mol)?;
        self.works_account.inputs.add_elements(&air);
        self.emit_flue(works, port, flue, day, emissions)
    }

    /// One day of a refinery (see the module notes).
    pub(super) fn step_refinery(
        &mut self,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let input = works
            .refinery
            .as_ref()
            .ok_or_else(|| error("refinery without state"))?
            .input
            .clone();
        let Some(charge) = self.refinery_charge(at.region, input.source)? else {
            return Ok(Err(WorksReason::NoCrude));
        };
        let pos = works.position;
        let node = self.water_node_at_works(pos)?;
        let run = unit_run(&charge, &input)?;
        let (cracked, no_cracking_record) = (run.cracked, run.no_cracking_record);
        let shift = Refinery {
            input: &input,
            unit: run.unit,
            cracked,
            position: pos,
            full_grams: works.grams_per_day,
        };
        let (plan, limit) =
            match self.refinery_largest_day(&shift, at.road, at.region, node, at.available)? {
                Ok(found) => found,
                Err(short) => return Ok(Err(short.reason())),
            };
        let unit = &shift.unit;

        // The crude.
        let crude = match &plan.crude {
            CrudePlan::Tank(id) => {
                let lot = self.issue_crude(at.region, *id, plan.grams)?;
                self.works_account.inputs.add_lot(&lot)?;
                lot
            }
            CrudePlan::Item(item, plan) => self
                .store_take_parts(item, &plan.parts)?
                .ok_or_else(|| error("refinery warehouse crude"))?,
        };
        let kg = lot_kg(&crude)?;

        let parcel = if plan.water_kg > 0.0 {
            let liters = plan.water_kg.ceil().max(1.0) as u64;
            let parcel = self.environment.extract_water(node, liters)?;
            self.works_account.inputs.add_stock(&parcel)?;
            Some((parcel, liters))
        } else {
            None
        };
        // Water that stays in what the works makes or sends off.
        let mut kept_water_kg = 0.0;

        // The washes.
        let mut acid_kg = 0.0;
        let mut caustic_kg = 0.0;
        let mut spent_soda_kg = 0.0;
        let (mut soda_ash_kg, mut quicklime_kg, mut mud_kg) = (0.0, 0.0, 0.0);
        let mut lamp = unit.lamp.times(kg);
        let mut sludge = PetroleumLot::new(treat::SLUDGE_RECORD);
        let mut sludge_extra: Vec<Component> = Vec::new();
        if let Some(draw) = &plan.acid {
            let washed = refine(plant::wash_lamp(&unit.lamp, plan.strength))?;
            let stock = self.take_acid_draw(draw)?;
            let acid = acid_lot_from_stock(&stock)?;
            self.works_account.inputs.add_lot(&acid)?;
            acid_kg = lot_kg(&acid)?;
            let (h2so4, water, rest) = split_acid(&acid)?;
            lamp = washed.oil.times(kg);
            let residual = washed.residual_h2so4_kg * kg;
            for part in &washed.sludge.parts {
                sludge.add_part(part.clone());
            }
            sludge = sludge.times(kg);
            sludge.add_chemical("H2SO4", h2so4 - residual);
            sludge.add_chemical("H2O", water);
            sludge_extra = rest;

            // The warehouse's caustic soda.
            let mut lots = Vec::new();
            for (item, item_plan) in &plan.caustic {
                lots.push(
                    self.store_take_parts(item, &item_plan.parts)?
                        .ok_or_else(|| error("refinery caustic soda"))?,
                );
            }
            for lot in &lots {
                caustic_kg += lot_kg(lot)?;
            }
            let bought = (!lots.is_empty())
                .then(|| soap::bought_caustic(&lots))
                .transpose()?;
            // The lye causticized in the works; its mud to the dump.
            let mut lye = Amounts::default();
            if let Some(c) = &plan.causticize {
                let soda = soap::or_nothing(
                    self.take_soap_soda(&c.soda, 1.0)?,
                    c.soda_kg,
                    MATERIAL_SODA_ASH,
                    "refinery soda ash",
                )?;
                self.works_account.inputs.add_lot(&soda)?;
                let lime = soap::or_nothing(
                    self.store_take_parts(QUICKLIME, &c.lime.parts)?,
                    c.lime_kg,
                    MATERIAL_MIX,
                    "refinery quicklime",
                )?;
                soda_ash_kg = lot_kg(&soda)?;
                quicklime_kg = lot_kg(&lime)?;
                kept_water_kg += c.water_kg;
                let water =
                    chemifacta_core::soap::lots::water(c.water_kg, "refinery", e).map_err(error)?;
                let mut components = soda.components;
                components.extend(lime.components);
                components.extend(water.components);
                let settings = soap_settings().map_err(error)?;
                let out = causticize(
                    &Lot::new(MATERIAL_MIX, "refinery-causticizing", components),
                    CausticizeSettings {
                        temperature_k: CELSIUS_K + settings.causticize.temperature_c,
                        stir_s: settings.causticize.stir_hours * 3600.0,
                    },
                    e,
                )
                .map_err(error)?;
                lye = Amounts::of(&out.lye, e).map_err(error)?;
                if let Some(mud) = out.mud {
                    mud_kg = lot_kg(&mud)?;
                    self.release_lot(works.id, "causticizing-mud", ReleaseTo::Land, pos, mud, day)?;
                }
            }
            // The acid left in the oil takes the warehouse's soda first, then
            // the lye's: 2 NaOH + H2SO4 = Na2SO4 + 2 H2O.
            let residual_mol = residual / mass_of("H2SO4")?;
            let (bought_naoh_kg, salt_kg, bought_water_kg) = bought
                .as_ref()
                .map_or((0.0, 0.0, 0.0), |b| (b.naoh_kg, b.salt_kg, b.water_kg));
            let need_mol = 2.0 * residual_mol;
            let bought_mol = bought_naoh_kg / mass_of("NaOH")?;
            let from_bought = need_mol.min(bought_mol);
            let from_lye = need_mol - from_bought;
            ensure(
                from_lye <= lye.ion(Ion::Hydroxide).min(lye.ion(Ion::Sodium)),
                "refinery soda wash short",
            )?;
            if from_lye > 0.0 {
                *lye.ion_mut(Ion::Hydroxide) -= from_lye;
                *lye.ion_mut(Ion::Sodium) -= from_lye;
            }
            kept_water_kg += plan.soda_dilution_kg;
            let mut spent = kg_stock([
                (
                    Chemical::new("NaOH", Phase::Aqueous)?,
                    (bought_mol - from_bought) * mass_of("NaOH")?,
                ),
                (
                    Chemical::new("Na2SO4", Phase::Aqueous)?,
                    residual_mol * mass_of("Na2SO4")?,
                ),
                (Chemical::new("NaCl", Phase::Aqueous)?, salt_kg),
                (
                    Chemical::new("H2O", Phase::Liquid)?,
                    bought_water_kg + plan.soda_dilution_kg + need_mol * mass_of("H2O")?,
                ),
            ])?;
            if let Some(b) = &bought {
                merge(&mut spent, &b.chlorate)?;
            }
            if plan.causticize.is_some() {
                merge(
                    &mut spent,
                    &soap::effluent_stock(&lye, &Stock::default(), e)?,
                )?;
            }
            spent_soda_kg = mass(&spent)? as f64 / 1e9;
            self.emit_water(works, node, "refinery-spent-soda", spent, day, emissions)?;
        }

        // The furnaces and the chillers.
        let day_lot = |lot: &PetroleumLot| lot.times(kg);
        let mut streams = [
            day_lot(&unit.coke),
            day_lot(&unit.residue),
            day_lot(&unit.naphtha),
            day_lot(&unit.heavy),
        ];
        let heavy_made = streams[1].mass_kg() + streams[3].mass_kg();
        let naphtha_made = streams[2].mass_kg();
        let coke_made = streams[0].mass_kg();
        let mut burnt_mol: BTreeMap<String, f64> = BTreeMap::new();
        let mut own_fuel_kg = 0.0;
        for (i, lot) in streams.iter_mut().enumerate() {
            let burnt = plan.own_fuel_kg[i].min(lot.mass_kg());
            if burnt <= 0.0 {
                continue;
            }
            let (taken, rest) = refine(lot.split(burnt / lot.mass_kg()))?;
            own_fuel_kg += taken.mass_kg();
            for (symbol, n) in refine(taken.element_mol(e))? {
                *burnt_mol.entry(symbol).or_default() += n;
            }
            *lot = rest;
        }
        let mut off_spec_burnt_kg = 0.0;
        if let Some(p) = &plan.off_spec {
            let lot = self
                .store_take_parts(OFF_SPEC_LAMP_OIL, &p.parts)?
                .ok_or_else(|| error("refinery off-specification kerosene"))?;
            off_spec_burnt_kg = lot_kg(&lot)?;
            own_fuel_kg += off_spec_burnt_kg;
            for (symbol, n) in lot.element_mol(e).map_err(error)? {
                *burnt_mol.entry(symbol).or_default() += n;
            }
        }
        self.burn_oil(works, "refinery-flue", &burnt_mol, day, emissions)?;
        let coal_wanted = plan.coal_kg + plan.chiller_coal_kg;
        let mut coal_share = 1.0;
        if coal_wanted > 0.0 {
            let draw = self.fuel_take(KilnFuel::Coal, coal_wanted, at.road, at.region, pos)?;
            let coal = self
                .take_fuel(&draw)?
                .ok_or_else(|| error("refinery coal"))?;
            coal_share = lot_kg(&coal)? / coal_wanted;
            self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;
        }
        if plan.boiler_steam_kg > 0.0 {
            kept_water_kg += plan.boiler_steam_kg;
            self.emit_flue(
                works,
                "refinery-chiller-steam",
                steam_flue(plan.boiler_steam_kg)?,
                day,
                emissions,
            )?;
        }
        let vent = unit.vent.times(kg);
        self.burn_oil(
            works,
            "refinery-still-gas",
            &refine(vent.element_mol(e))?,
            day,
            emissions,
        )?;

        // The sludge: to the dump, or some of its acid back.
        let sludge_kg = sludge.mass_kg()
            + sludge_extra.iter().try_fold(0.0, |sum, c| -> Result<f64> {
                Ok(sum + lot_kg(&Lot::new("sludge", "sludge", vec![c.clone()]))?)
            })?;
        let mut recovered_acid_kg = 0.0;
        let mut recovered_acid_fraction = 0.0;
        if sludge.mass_kg() > 0.0 {
            let mut dump = sludge.clone();
            if input.recover_acid && sludge.chemical_kg("H2SO4") > 0.0 {
                let recovery = refine(plant::recover_acid(&sludge))?;
                kept_water_kg += recovery.dilution_water_kg;
                self.emit_flue(
                    works,
                    "refinery-acid-pan",
                    steam_flue(recovery.evaporated_kg)?,
                    day,
                    emissions,
                )?;
                let mut acid = PetroleumLot::new(stock::ACID_RECORD);
                acid.add_chemical("H2SO4", recovery.acid_h2so4_kg);
                acid.add_chemical("H2O", recovery.acid_water_kg);
                recovered_acid_kg = acid.mass_kg();
                recovered_acid_fraction = recovery.acid_h2so4_kg / recovered_acid_kg;
                self.store_add_at(SLUDGE_ACID, oil_lot(&acid, stock::ACID_RECORD)?, Some(pos))?;
                dump = recovery.dump;
            }
            let mut lot = oil_lot(&dump, treat::SLUDGE_RECORD)?;
            lot.components.extend(sludge_extra);
            self.release_lot(works.id, "acid-sludge", ReleaseTo::Land, pos, lot, day)?;
        }

        // The cooling water and blowdown go back to the river.
        let mut water_t = 0.0;
        if let Some((parcel, liters)) = parcel {
            water_t = liters as f64 / 1000.0;
            let kept_ug = ((kept_water_kg * 1e9).round() as u128).min(parcel.water_mass().0);
            let mut back = parcel;
            super::super::subtract(&mut back, &water_stock(kept_ug as f64 / 1e9)?)?;
            self.emit_water(works, node, "refinery-water-return", back, day, emissions)?;
        }

        // What goes to the warehouse.
        let lamp_kg = lamp.mass_kg();
        let wax = unit.wax.times(kg);
        let mut outputs_kg = BTreeMap::new();
        let mut burning_point_k = None;
        let mut lamp_passes = false;
        if lamp_kg > 0.0 {
            let volumes = refine(plant::lamp_volumes(&lamp))?;
            let grade = refine(plant::grade(&volumes))?;
            burning_point_k = grade.burning_point_k;
            lamp_passes = grade.passes;
            // Below the standard: its own item, burned before coal.
            let item = if lamp_passes {
                LAMP_OIL
            } else {
                OFF_SPEC_LAMP_OIL
            };
            self.store_add_at(
                item,
                oil_lot(&lamp, "material.petroleum_burning_oil")?,
                Some(pos),
            )?;
            outputs_kg.insert(item.to_owned(), lamp_kg);
        }
        let [coke, residue, naphtha, heavy] = streams;
        for (item, lot) in [
            (PARAFFIN_WAX, &wax),
            (NAPHTHA, &naphtha),
            (HEAVY_OIL, &residue),
            (HEAVY_OIL, &heavy),
            (PETROLEUM_COKE, &coke),
        ] {
            if lot.mass_kg() <= 1e-9 {
                // A trace left by the burning goes to the dump.
                if lot.mass_kg() > 0.0 {
                    let stored = oil_lot(lot, &lot.record)?;
                    self.release_lot(works.id, "oil-trace", ReleaseTo::Land, pos, stored, day)?;
                }
                continue;
            }
            *outputs_kg.entry(item.to_owned()).or_insert(0.0) += lot.mass_kg();
            self.store_add_at(item, oil_lot(lot, &lot.record)?, Some(pos))?;
        }
        let left_over = vent.mass_kg() - plan.cracked_gas_kg;
        // Rounding's remainder of a day that burned it all is none.
        let cracked_gas_flared_kg = if cracked && left_over > 1e-6 {
            left_over
        } else {
            0.0
        };
        let record = RefineryRecord {
            crude_kg: kg,
            lamp_oil_kg: lamp_kg,
            burning_point_k,
            lamp_passes,
            wax_kg: wax.mass_kg(),
            naphtha_kg: naphtha_made,
            heavy_kg: heavy_made,
            coke_kg: coke_made,
            acid_kg,
            caustic_kg,
            soda_ash_kg,
            quicklime_kg,
            causticizing_mud_kg: mud_kg,
            sludge_kg,
            recovered_acid_kg,
            recovered_acid_fraction,
            spent_soda_kg,
            own_fuel_kg,
            off_spec_burnt_kg,
            cracked,
            no_cracking_record,
            cracked_gas_burnt_kg: plan.cracked_gas_kg,
            cracked_gas_flared_kg,
            coal_kg: plan.coal_kg * coal_share,
            chiller_coal_kg: plan.chiller_coal_kg * coal_share,
            water_t,
            lamp_oil_stock_kg: self.works_item_kg(LAMP_OIL)?
                + self.works_item_kg(OFF_SPEC_LAMP_OIL)?,
            naphtha_stock_kg: self.works_item_kg(NAPHTHA)?,
            limit,
        };
        Ok(Ok((
            WorksRecord {
                input_kg: kg,
                outputs_kg,
                refinery: Some(record),
                ..WorksRecord::empty(day)
            },
            charge_value(plan.freight)?,
        )))
    }

    // ------------------------------------------------- shale retort works

    pub(super) fn shale_retort_ready(
        &self,
        works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let state = works
            .shale_retort
            .ok_or_else(|| error("shale retort works without state"))?;
        Ok(
            if self
                .petroleum_works()
                .piles()
                .values()
                .any(|p| p.kind == state.input.rock && p.grams > 0)
            {
                Ok(())
            } else {
                Err(WorksReason::NoRock)
            },
        )
    }

    /// A kg of a bed's rock through the retort.
    fn bed_run(region: &Region, bed: u32, kind: BedKind) -> Result<RetortRun> {
        let system = &region
            .petroleum()
            .ok_or_else(|| error("no petroleum record"))?
            .system;
        let rules = system.bed(bed).ok_or_else(|| error("organic bed"))?;
        let sample = RockSample {
            lot: bed_lot(system, bed, 1000)?,
            ground: RockGround {
                kind: match kind {
                    BedKind::OilShale => OilOrigin::Shale,
                    BedKind::CannelCoal => OilOrigin::Cannel,
                },
                oil_l_per_t: rules.oil_l_per_t,
                ammonium_sulfate_g_per_t: rules.ammonium_sulfate_g_per_t,
            },
        };
        refine(retort::retort(&sample, &stock::water_lot(10.0)))
    }

    /// The draws of a day of `grams` of rock, or what falls short.
    #[allow(clippy::too_many_arguments)] // One day's shared accounts.
    fn retort_day(
        &self,
        runs: &mut BTreeMap<u32, RetortRun>,
        kind: BedKind,
        position: Position,
        grams: u64,
        road: &mut Haul,
        region: &Region,
        node: u32,
        available: u64,
    ) -> Result<std::result::Result<RockPlan, RetortWorksLimit>> {
        let values = refine(data::settings())?.plant;
        // The piles of the rock, the cheapest haul first.
        let mut piles = Vec::new();
        for (&id, pile) in self.petroleum_works().piles() {
            if pile.kind == kind
                && pile.grams > 0
                && let Some(rate) = road.per_kg(region, pile.position, position)?
            {
                piles.push((rate, id, pile.bed, pile.grams));
            }
        }
        piles.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut left = grams;
        let mut portions = Vec::new();
        let mut freight = 0.0;
        let (mut heat_j, mut gas_j, mut steam_kg) = (0.0, 0.0, 0.0);
        for (rate, id, bed, held) in piles {
            let take = left.min(held);
            if take == 0 {
                break;
            }
            left -= take;
            let run = match runs.entry(bed) {
                std::collections::btree_map::Entry::Occupied(o) => o.into_mut(),
                std::collections::btree_map::Entry::Vacant(v) => {
                    v.insert(Self::bed_run(region, bed, kind)?)
                }
            };
            let kg = take as f64 / 1000.0;
            freight += kg * rate;
            heat_j += run.heat.burner_j * kg;
            gas_j += fuel_j_per_kg(&run.vent)? * run.vent.mass_kg() * kg;
            steam_kg += run.water_used.mass_kg() * kg;
            portions.push((id, bed, take));
        }
        if left > 0 {
            return Ok(Err(RetortWorksLimit::Rock));
        }
        let need_j = heat_j / values.furnace_efficiency;
        let gas_share = if gas_j > 0.0 {
            (need_j / gas_j).min(1.0)
        } else {
            0.0
        };
        let rest_j = (need_j - gas_share * gas_j).max(0.0);
        let mut coal_kg = 0.0;
        if rest_j > HEAT_TRACE_J {
            let Some((combustion, reach)) =
                self.fuel_supply(KilnFuel::Coal, road, region, position)?
            else {
                return Ok(Err(RetortWorksLimit::Fuel));
            };
            coal_kg = rest_j / combustion;
            if coal_kg > reach + 1e-6 {
                return Ok(Err(RetortWorksLimit::Fuel));
            }
            freight += self
                .fuel_take(KilnFuel::Coal, coal_kg, road, region, position)?
                .freight();
        }
        let river_kg = self
            .environment
            .water_node_stock(node)
            .map_or(0.0, |s| s.water_mass().0 as f64 / 1e9);
        if steam_kg + 1.0 > river_kg {
            return Ok(Err(RetortWorksLimit::Water));
        }
        if charge_value(freight)? > available {
            return Ok(Err(RetortWorksLimit::Funds));
        }
        Ok(Ok(RockPlan {
            portions,
            gas_share,
            coal_kg,
            steam_kg,
            freight,
        }))
    }

    /// One day of a shale retort works (see the module notes).
    pub(super) fn step_shale_retort(
        &mut self,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let kind = works
            .shale_retort
            .ok_or_else(|| error("shale retort works without state"))?
            .input
            .rock;
        let pos = works.position;
        let node = self.water_node_at_works(pos)?;
        let full = works.grams_per_day;
        let mut runs = BTreeMap::new();
        let (plan, limit) = {
            let mut try_day = |grams: u64| {
                self.retort_day(
                    &mut runs,
                    kind,
                    pos,
                    grams,
                    at.road,
                    at.region,
                    node,
                    at.available,
                )
            };
            match try_day(full)? {
                Ok(plan) => (plan, None),
                Err(mut short) => {
                    let (mut low, mut high) = (0, full);
                    let mut best = None;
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

        let liters = plan.steam_kg.ceil().max(1.0) as u64;
        let parcel = self.environment.extract_water(node, liters)?;
        self.works_account.inputs.add_stock(&parcel)?;

        let (mut rock_kg, mut oil_kg, mut liquor_kg, mut spent_kg) = (0.0, 0.0, 0.0, 0.0);
        let mut gas_kg = 0.0;
        let mut gas_mol: BTreeMap<String, f64> = BTreeMap::new();
        let mut steam_kg = 0.0;
        for &(pit, bed, grams) in &plan.portions {
            let rock = self.issue_bed_rock(at.region, pit, grams)?;
            self.works_account.inputs.add_lot(&rock)?;
            let kg = grams as f64 / 1000.0;
            rock_kg += kg;
            let run = runs.get(&bed).ok_or_else(|| error("retort run"))?;
            steam_kg += run.water_used.mass_kg() * kg;
            let oil = oil_lot(&run.oil.times(kg), stock::RETORT_OIL_RECORD)?;
            oil_kg += lot_kg(&oil)?;
            self.store_add_at(SHALE_CRUDE, oil, Some(pos))?;
            let ammonia = run.liquor.chemical_kg("NH3") * kg;
            let water = run.liquor.chemical_kg("H2O") * kg;
            if water + ammonia > 0.0 {
                let liquor = ammonia_liquor(
                    water + ammonia,
                    ammonia / (water + ammonia),
                    "shale-retort",
                    e,
                )
                .map_err(error)?;
                liquor_kg += lot_kg(&liquor)?;
                self.store_add_at(LIQUOR, liquor, Some(pos))?;
                // All of it free ammonia [simplification].
                self.liquor_free_nh3_mol += ammonia / mass_of("NH3")?;
            }
            let spent = run.spent.scaled(kg);
            spent_kg += lot_kg(&spent)?;
            self.release_lot(works.id, "spent-shale", ReleaseTo::Land, pos, spent, day)?;
            let gas = run.vent.times(kg);
            gas_kg += gas.mass_kg();
            for (symbol, n) in refine(gas.element_mol(e))? {
                *gas_mol.entry(symbol).or_default() += n;
            }
        }
        self.burn_oil(works, "retort-gas-flue", &gas_mol, day, emissions)?;
        let mut coal_kg = 0.0;
        if plan.coal_kg > 0.0 {
            let draw = self.fuel_take(KilnFuel::Coal, plan.coal_kg, at.road, at.region, pos)?;
            let coal = self
                .take_fuel(&draw)?
                .ok_or_else(|| error("retort works coal"))?;
            coal_kg = lot_kg(&coal)?;
            self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;
        }
        // The steam condensed into the liquor; the rest goes back.
        let kept_ug = ((steam_kg * 1e9).round() as u128).min(parcel.water_mass().0);
        let mut back = parcel;
        super::super::subtract(&mut back, &water_stock(kept_ug as f64 / 1e9)?)?;
        self.emit_water(works, node, "retort-water-return", back, day, emissions)?;

        let record = ShaleRetortRecord {
            rock_kg,
            oil_kg,
            liquor_kg,
            spent_kg,
            gas_burnt_kg: gas_kg * plan.gas_share,
            gas_flared_kg: gas_kg * (1.0 - plan.gas_share),
            coal_kg,
            water_t: liters as f64 / 1000.0,
            limit,
        };
        Ok(Ok((
            WorksRecord {
                input_kg: rock_kg,
                outputs_kg: BTreeMap::from([
                    (SHALE_CRUDE.to_owned(), oil_kg),
                    (LIQUOR.to_owned(), liquor_kg),
                ]),
                shale_retort: Some(record),
                ..WorksRecord::empty(day)
            },
            charge_value(plan.freight)?,
        )))
    }

    // ------------------------------------------------------- the player's

    /// 「見積もる」 for a refinery.
    pub fn quote_refinery(
        &self,
        economy: &crate::Economy,
        position: Position,
        grams_per_day: u64,
        input: &RefineryInput,
    ) -> Result<WorksQuote> {
        checked_refinery(grams_per_day, input)?;
        self.check_land(position)?;
        let size = &PetroleumWorksSettings::bundled()?.refinery;
        let mut quote = self.electric_quote(
            economy,
            WorksKind::Refinery,
            position,
            size.construction_silver(grams_per_day)?,
            size.crew(grams_per_day),
        )?;
        quote.grams_per_day = grams_per_day;
        quote.refinery = Some(input.clone());
        Ok(quote)
    }

    /// 「建設する」 for a refinery.
    pub fn build_refinery_in(
        &mut self,
        region: &Region,
        position: Position,
        grams_per_day: u64,
        input: &RefineryInput,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_refinery(economy, position, grams_per_day, input)?;
        self.insert_quoted_works(region, economy, ledger_region, false, quote)
    }

    /// A refinery's settings (from the next day).
    pub fn set_refinery(&mut self, id: u64, input: &RefineryInput) -> Result<()> {
        let works = self.works_mut(id)?;
        checked_refinery(works.grams_per_day, input)?;
        let state = works
            .refinery
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidRefinery))?;
        state.input = input.clone();
        Ok(())
    }

    /// 「見積もる」 for a shale retort works.
    pub fn quote_shale_retort(
        &self,
        economy: &crate::Economy,
        position: Position,
        grams_per_day: u64,
        input: ShaleRetortInput,
    ) -> Result<WorksQuote> {
        checked_retort_works(grams_per_day)?;
        self.check_land(position)?;
        let size = &PetroleumWorksSettings::bundled()?.shale_retort;
        let mut quote = self.electric_quote(
            economy,
            WorksKind::ShaleRetortWorks,
            position,
            size.construction_silver(grams_per_day)?,
            size.crew(grams_per_day),
        )?;
        quote.grams_per_day = grams_per_day;
        quote.shale_retort = Some(input);
        Ok(quote)
    }

    /// 「建設する」 for a shale retort works.
    pub fn build_shale_retort_in(
        &mut self,
        region: &Region,
        position: Position,
        grams_per_day: u64,
        input: ShaleRetortInput,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_shale_retort(economy, position, grams_per_day, input)?;
        self.insert_quoted_works(region, economy, ledger_region, false, quote)
    }

    /// A shale retort works' rock (from the next day).
    pub fn set_shale_retort(&mut self, id: u64, input: ShaleRetortInput) -> Result<()> {
        let state = self
            .works_mut(id)?
            .shale_retort
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidRetortWorks))?;
        state.input = input;
        Ok(())
    }
}

/// A shale retort works' day.
struct RockPlan {
    /// (pit, bed, grams).
    portions: Vec<(u64, u32, u64)>,
    /// Share of the retort gas that heats the retorts.
    gas_share: f64,
    coal_kg: f64,
    steam_kg: f64,
    freight: f64,
}
