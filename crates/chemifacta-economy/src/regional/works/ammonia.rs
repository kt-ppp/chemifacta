//! HP1d (docs/design/hp1-high-pressure.md "HP1d の設計" and the added
//! decisions; docs/process/HP1d.md): the ammonia synthesis works
//! (「アンモニア合成工場」).
//!
//! It takes the day's hydrogen of the salt electrolysis works in its own
//! terrain cell (250 m square), which that works would otherwise let go to
//! the air; what it does not take still goes to the air at the day's end
//! (no store across days). The chemistry is HP1b's, solved once for each
//! pressure and bed temperature (`high_pressure::plant`): the nitrogen from
//! burning part of the hydrogen in air, the air's CO2 taken up by caustic
//! liquor from the warehouse (the cell's own product), the loop's ammonia
//! condensed at -10 C into the warehouse's 「液体アンモニア」 and only the
//! purge washed, its ammonia into the warehouse's 「アンモニア水」.
//!
//! The compressor, the recycle compressor and the refrigerating machine are
//! driven by the cell's direct current (after the electrolysis works' loads)
//! or by a steam engine on warehouse coal and the cell's river water, its
//! exhaust to the air. The day's ammonia is the most the works' size, the
//! hydrogen, the drive, the water and the day's funds allow; a day below the
//! size is the same loop at a smaller flow [simplification]. The catalyst
//! lasts a set number of running days. The high-pressure vessels' wear and
//! inspection are charged daily with the upkeep [provisional].
//!
//! HP1f-1.1: an ammonia works may instead make its own synthesis gas from
//! coke (「水素の出どころ」：「石炭の合成ガス」, [`coal`]); it takes no
//! cell's hydrogen.

mod coal;
mod coke_oven;
pub use coal::{CoalGasRecord, coal_catalyst_kg};
pub use coke_oven::{AirSeparationRecord, CokeOvenGasRecord, coke_oven_catalyst_kg};
pub(in crate::regional) use coke_oven::{CokeGasPool, CokeGasSupply};

use super::power_house::{PowerPool, SupplyPart, steam_flue, terrain_cell};
use super::*;
use chemifacta_core::{
    high_pressure::{
        Gases,
        air_plant::{self, AirSepPlantTemplate},
        compression::{Drive, DriveEnergy},
        molar_mass_kg,
        plant::{self, PlantConditions, PlantTemplate},
    },
    metallurgy::lot::Component,
    power,
};
use chemifacta_environment::Micrograms;
use std::sync::Arc;

const DAYS_PER_YEAR: f64 = 365.0;

/// 「圧縮の動力」：「蒸気で回す」「電動機で回す」.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompressorDrive {
    Steam,
    Electric,
}
impl CompressorDrive {
    pub const ALL: [Self; 2] = [Self::Steam, Self::Electric];
    pub fn code(self) -> &'static str {
        match self {
            Self::Steam => "steam",
            Self::Electric => "electric",
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.code() == code)
    }
    pub(crate) fn core(self) -> Drive {
        match self {
            Self::Steam => Drive::Steam,
            Self::Electric => Drive::Electric,
        }
    }
}

/// HP1f-1.1 / HP1f-2.1 「水素の出どころ」：「食塩電解」「石炭の合成ガス」「コークス炉ガス」.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HydrogenSource {
    /// The hydrogen of a salt electrolysis works of the same cell.
    #[default]
    Electrolysis,
    /// Its own water gas and producer gas from warehouse coke.
    Coal,
    /// Raw coke-oven gas from the same cell's coke ovens, separated cryogenically.
    CokeOvenGas,
}
impl HydrogenSource {
    pub const ALL: [Self; 3] = [Self::Electrolysis, Self::Coal, Self::CokeOvenGas];
    pub fn code(self) -> &'static str {
        match self {
            Self::Electrolysis => "electrolysis",
            Self::Coal => "coal",
            Self::CokeOvenGas => "coke_oven_gas",
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.code() == code)
    }
    pub fn is_electrolysis(&self) -> bool {
        *self == Self::Electrolysis
    }
}

/// HP1f-2.1 「窒素の出どころ」.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NitrogenSource {
    /// HP1d: nitrogen by burning part of the hydrogen in air (or producer gas for coal).
    #[default]
    HydrogenCombustion,
    /// HP1f-2.1 「空気の分離」: cryogenic double-column air separation.
    AirSeparation,
}
impl NitrogenSource {
    pub const ALL: [Self; 2] = [Self::HydrogenCombustion, Self::AirSeparation];
    pub fn code(self) -> &'static str {
        match self {
            Self::HydrogenCombustion => "hydrogen_combustion",
            Self::AirSeparation => "air_separation",
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.code() == code)
    }
    pub fn is_default(&self) -> bool {
        *self == Self::HydrogenCombustion
    }
}

/// What the player chooses for an ammonia works (its size is its rate: the
/// most ammonia it makes a day).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmmoniaWorksInput {
    pub pressure_atm: u32,
    pub bed_c: u32,
    pub drive: CompressorDrive,
    /// Left out of saves when electrolysis, as before HP1f-1.1.
    #[serde(default, skip_serializing_if = "HydrogenSource::is_electrolysis")]
    pub source: HydrogenSource,
    /// Left out of saves when default (`HydrogenCombustion`), as before HP1f-2.1.
    #[serde(default, skip_serializing_if = "NitrogenSource::is_default")]
    pub nitrogen_source: NitrogenSource,
}
impl AmmoniaWorksInput {
    pub fn conditions(&self) -> PlantConditions {
        PlantConditions {
            pressure_atm: self.pressure_atm,
            bed_c: self.bed_c,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmmoniaWorksState {
    pub input: AmmoniaWorksInput,
    /// The loaded catalyst.
    pub catalyst: Lot,
    /// Running days left before it must be replaced.
    pub catalyst_days_left: u32,
}

/// What kept a running day below the works' size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AmmoniaLimit {
    /// 「水素が足りないため、つくる量が減っています。」
    Hydrogen,
    /// 「動力所の直流が足りないため、圧縮の時間が減っています。」
    Power,
    /// The engine's coal.
    Fuel,
    Water,
    Funds,
    /// HP1f-1.1 「コークスが足りないため、つくる量が減っています。」
    Coke,
    /// HP1f-1.1 「ソーダ灰か生石灰が足りないため、つくる量が減っています。」
    /// (the works causticizes them for the last CO2).
    SodaAsh,
    Quicklime,
    /// HP1f-2.1 「コークス炉ガスが足りないため、つくる量が減っています。」
    CokeOvenGas,
}
impl AmmoniaLimit {
    pub fn code(self) -> &'static str {
        match self {
            Self::Hydrogen => "hydrogen",
            Self::Power => "power",
            Self::Fuel => "fuel",
            Self::Water => "water",
            Self::Funds => "funds",
            Self::Coke => "coke",
            Self::SodaAsh => "soda_ash",
            Self::Quicklime => "quicklime",
            Self::CokeOvenGas => "coke_oven_gas",
        }
    }
    fn reason(self) -> WorksReason {
        match self {
            Self::Hydrogen => WorksReason::NoHydrogen,
            Self::Power => WorksReason::NoPower,
            Self::Fuel => WorksReason::NoFuel,
            Self::Water => WorksReason::NoWater,
            Self::Funds => WorksReason::OperatingFunds,
            Self::Coke => WorksReason::NoCoke,
            Self::SodaAsh => WorksReason::NoSodaAsh,
            Self::Quicklime => WorksReason::NoQuicklime,
            Self::CokeOvenGas => WorksReason::NoCokeOvenGas,
        }
    }
}

/// An ammonia works' last running day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmmoniaRecord {
    /// Pure ammonia in the liquid, kg.
    pub ammonia_kg: f64,
    /// Hydrogen taken from the electrolysis works, and of it what burnt to
    /// make the nitrogen, kg.
    pub hydrogen_kg: f64,
    pub burnt_hydrogen_kg: f64,
    /// The drive: direct current, kWh, or engine steam, t.
    pub drive: CompressorDrive,
    pub electric_kwh: f64,
    pub steam_t: f64,
    pub coal_kg: f64,
    /// Ammonia leaving the converter, mole fraction.
    pub outlet_ammonia_fraction: f64,
    /// Ammonia water from the purge's wash, kg.
    pub ammonia_water_kg: f64,
    /// River water drawn, t.
    pub water_t: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<AmmoniaLimit>,
    /// HP1f-1.1: a coal synthesis gas works' day (its `coal_kg` is all the
    /// boiler coal, its hydrogen fields zero).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coal_gas: Option<CoalGasRecord>,
    /// HP1f-2.1: cryogenic air-separation rows (for `AirSeparation` or `CokeOvenGas`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air_separation: Option<AirSeparationRecord>,
    /// HP1f-2.1: coke-oven gas cryogenic separation rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coke_oven_gas: Option<CokeOvenGasRecord>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmmoniaSettings {
    pub schema_version: u32,
    pub classification: String,
    pub min_grams_per_day: u64,
    pub max_grams_per_day: u64,
    pub default_pressure_atm: u32,
    pub default_bed_c: u32,
    pub pilot_crew: u64,
    pub industrial_crew: u64,
    pub construction_silver_per_t_per_day: u64,
    /// HP1f-1.1: a works on coal synthesis gas.
    pub coal_construction_silver_per_t_per_day: u64,
    /// HP1f-1.1: copper of the CO washer's liquor made up each year, per
    /// mille of the construction, charged with the upkeep.
    pub coal_copper_per_mille_per_year: u64,
    /// HP1f-1.1: the shift catalyst replaced with the synthesis catalyst,
    /// per mille of the construction.
    pub coal_shift_catalyst_per_mille: u64,
    /// HP1f-2.1: a works on electrolytic hydrogen and air separation.
    pub air_sep_construction_silver_per_t_per_day: u64,
    /// HP1f-2.1: a works on coke-oven gas and air separation.
    pub coke_oven_construction_silver_per_t_per_day: u64,
    pub vessel_share: f64,
    pub vessel_life_years: f64,
    pub inspection_per_mille_per_year: u64,
    pub catalyst_life_days: u32,
    pub catalyst_silver_per_kg: u64,
}

impl AmmoniaSettings {
    pub fn bundled() -> Result<&'static Self> {
        static S: OnceLock<std::result::Result<AmmoniaSettings, String>> = OnceLock::new();
        S.get_or_init(|| {
            let s: AmmoniaSettings = toml::from_str(include_str!(
                "../../../../../data/economy/ammonia-works.toml"
            ))
            .map_err(|e| e.to_string())?;
            s.validate()?;
            Ok(s)
        })
        .as_ref()
        .map_err(|e| error(e.clone()))
    }
    fn validate(&self) -> std::result::Result<(), String> {
        let ok = self.schema_version == 1
            && self.classification == "provisional"
            && self.min_grams_per_day > 0
            && self.min_grams_per_day < self.max_grams_per_day
            && self.pilot_crew > 0
            && self.pilot_crew <= self.industrial_crew
            && self.construction_silver_per_t_per_day > 0
            && self.coal_construction_silver_per_t_per_day > 0
            && self.air_sep_construction_silver_per_t_per_day > 0
            && self.coke_oven_construction_silver_per_t_per_day > 0
            && self.coal_copper_per_mille_per_year <= 1000
            && self.coal_shift_catalyst_per_mille <= 1000
            && (0.0..=1.0).contains(&self.vessel_share)
            && self.vessel_life_years.is_finite()
            && self.vessel_life_years > 0.0
            && self.inspection_per_mille_per_year <= 1000
            && self.catalyst_life_days > 0
            && self.catalyst_silver_per_kg > 0
            && (AmmoniaWorksInput {
                pressure_atm: self.default_pressure_atm,
                bed_c: self.default_bed_c,
                drive: CompressorDrive::Electric,
                source: HydrogenSource::Electrolysis,
                nitrogen_source: NitrogenSource::HydrogenCombustion,
            })
            .conditions()
            .check()
            .is_ok();
        if ok {
            Ok(())
        } else {
            Err("invalid ammonia works settings".into())
        }
    }
    /// The crew of a works of `grams_per_day`.
    pub fn crew(&self, grams_per_day: u64) -> u64 {
        let span = (self.max_grams_per_day - self.min_grams_per_day) as f64;
        let f = (grams_per_day.saturating_sub(self.min_grams_per_day) as f64 / span).min(1.0);
        (self.pilot_crew as f64 + f * (self.industrial_crew - self.pilot_crew) as f64).round()
            as u64
    }
    /// The plant without its catalyst, silver (an electrolytic works).
    pub fn plant_silver(&self, grams_per_day: u64) -> Result<u64> {
        self.plant_silver_for(HydrogenSource::Electrolysis, grams_per_day)
    }
    /// The plant without its synthesis catalyst, silver.
    pub fn plant_silver_for(&self, source: HydrogenSource, grams_per_day: u64) -> Result<u64> {
        self.plant_silver_for_input(
            &AmmoniaWorksInput {
                pressure_atm: self.default_pressure_atm,
                bed_c: self.default_bed_c,
                drive: CompressorDrive::Electric,
                source,
                nitrogen_source: match source {
                    HydrogenSource::CokeOvenGas => NitrogenSource::AirSeparation,
                    _ => NitrogenSource::HydrogenCombustion,
                },
            },
            grams_per_day,
        )
    }

    /// The plant without its synthesis catalyst, silver, for `input`.
    pub fn plant_silver_for_input(
        &self,
        input: &AmmoniaWorksInput,
        grams_per_day: u64,
    ) -> Result<u64> {
        let rate = match (input.source, input.nitrogen_source) {
            (HydrogenSource::Electrolysis, NitrogenSource::HydrogenCombustion) => {
                self.construction_silver_per_t_per_day
            }
            (HydrogenSource::Electrolysis, NitrogenSource::AirSeparation) => {
                self.air_sep_construction_silver_per_t_per_day
            }
            (HydrogenSource::Coal, _) => self.coal_construction_silver_per_t_per_day,
            (HydrogenSource::CokeOvenGas, _) => self.coke_oven_construction_silver_per_t_per_day,
        };
        let v = u128::from(grams_per_day) * u128::from(rate) / 1_000_000;
        u64::try_from(v).map_err(error)
    }
    /// The copper made up in a coal works' liquor, silver a day.
    pub fn copper_silver_per_day(&self, source: HydrogenSource, construction_silver: u64) -> u64 {
        match source {
            HydrogenSource::Electrolysis | HydrogenSource::CokeOvenGas => 0,
            HydrogenSource::Coal => (construction_silver as f64
                * self.coal_copper_per_mille_per_year as f64
                / 1000.0
                / DAYS_PER_YEAR)
                .round() as u64,
        }
    }
    /// The shift catalyst's price with each replacement, silver.
    pub fn shift_catalyst_silver(&self, source: HydrogenSource, construction_silver: u64) -> u64 {
        match source {
            HydrogenSource::Electrolysis | HydrogenSource::CokeOvenGas => 0,
            HydrogenSource::Coal => {
                (construction_silver as f64 * self.coal_shift_catalyst_per_mille as f64 / 1000.0)
                    .ceil() as u64
            }
        }
    }
    /// The catalyst's price, silver (rounded up).
    pub fn catalyst_silver(&self, kg: f64) -> Result<u64> {
        charge_value(kg * self.catalyst_silver_per_kg as f64)
    }
    /// The vessels' wear and inspection a day, silver, for a works that
    /// cost `construction_silver`.
    pub fn vessel_silver_per_day(&self, construction_silver: u64) -> u64 {
        let c = construction_silver as f64;
        let wear = c * self.vessel_share / (self.vessel_life_years * DAYS_PER_YEAR);
        let inspection = c * self.inspection_per_mille_per_year as f64 / 1000.0 / DAYS_PER_YEAR;
        (wear + inspection).round() as u64
    }
}

/// Mole of cell-gas hydrogen for `ammonia_kg` of liquid ammonia.
pub fn hydrogen_for_mol(template: &PlantTemplate, ammonia_kg: f64) -> Result<f64> {
    let per = template.ammonia_kg_per_mol(elements()?).map_err(error)?;
    Ok(ammonia_kg / per)
}

/// The catalyst of a works of `grams_per_day` at `conditions`, kg.
pub fn catalyst_kg(conditions: PlantConditions, grams_per_day: u64) -> Result<f64> {
    let t = plant::template(conditions).map_err(error)?;
    let mol_per_h = hydrogen_for_mol(&t, grams_per_day as f64 / 1000.0)? / 24.0;
    let density = chemifacta_core::high_pressure::params::params()
        .map_err(error)?
        .catalyst
        .bulk_density_kg_per_m3;
    Ok(t.catalyst_m3_per_mol_h * mol_per_h * density)
}

/// The catalyst of an air-separation electrolytic works of `grams_per_day`, kg.
pub fn air_sep_catalyst_kg(conditions: PlantConditions, grams_per_day: u64) -> Result<f64> {
    let t = air_plant::template(conditions).map_err(error)?;
    let per = t.ammonia_kg_per_mol(elements()?).map_err(error)?;
    let mol_per_h = grams_per_day as f64 / 1000.0 / per / 24.0;
    let density = chemifacta_core::high_pressure::params::params()
        .map_err(error)?
        .catalyst
        .bulk_density_kg_per_m3;
    Ok(t.catalyst_m3_per_mol_h * mol_per_h * density)
}

/// The synthesis catalyst of a works of `grams_per_day`, kg, from either
/// source of its gas.
pub fn charge_kg(input: &AmmoniaWorksInput, grams_per_day: u64) -> Result<f64> {
    match (input.source, input.nitrogen_source) {
        (HydrogenSource::Electrolysis, NitrogenSource::HydrogenCombustion) => {
            catalyst_kg(input.conditions(), grams_per_day)
        }
        (HydrogenSource::Electrolysis, NitrogenSource::AirSeparation) => {
            air_sep_catalyst_kg(input.conditions(), grams_per_day)
        }
        (HydrogenSource::Coal, _) => coal_catalyst_kg(input.conditions(), grams_per_day),
        (HydrogenSource::CokeOvenGas, _) => {
            coke_oven_catalyst_kg(input.conditions(), grams_per_day)
        }
    }
}

/// The works' size and conditions within their ranges.
pub(super) fn checked_ammonia(
    grams_per_day: u64,
    input: AmmoniaWorksInput,
) -> Result<AmmoniaWorksInput> {
    let s = AmmoniaSettings::bundled()?;
    if !(s.min_grams_per_day..=s.max_grams_per_day).contains(&grams_per_day) {
        return Err(refusal(WorksRefusal::InvalidAmmoniaRate));
    }
    if input.conditions().check().is_err() {
        return Err(refusal(WorksRefusal::InvalidAmmoniaConditions));
    }
    let valid_sources = match input.source {
        HydrogenSource::Electrolysis => true,
        HydrogenSource::Coal => input.nitrogen_source == NitrogenSource::HydrogenCombustion,
        HydrogenSource::CokeOvenGas => input.nitrogen_source == NitrogenSource::AirSeparation,
    };
    if !valid_sources {
        return Err(refusal(WorksRefusal::InvalidAmmoniaConditions));
    }
    Ok(input)
}

/// The day's hydrogen of the electrolysis works whose cell has an ammonia
/// works, held until the ammonia works take it.
#[derive(Debug, Clone, Default)]
pub(super) struct HydrogenPool {
    pub supplies: Vec<HydrogenSupply>,
}
#[derive(Debug, Clone)]
pub(super) struct HydrogenSupply {
    pub cell: Cell,
    /// The electrolysis works (its gas goes to the air under its name).
    pub works: Works,
    pub hydrogen_mol: f64,
    pub steam_mol: f64,
    pub cell_k: f64,
}
impl HydrogenPool {
    fn of(&self, cell: Cell) -> impl Iterator<Item = &HydrogenSupply> {
        self.supplies.iter().filter(move |s| s.cell == cell)
    }
    /// The hydrogen held for `cell`, mol.
    pub fn available(&self, cell: Cell) -> f64 {
        self.of(cell).map(|s| s.hydrogen_mol).sum()
    }
    /// The held gas's steam per hydrogen and temperature.
    fn steam_and_temperature(&self, cell: Cell) -> (f64, f64) {
        let h: f64 = self.available(cell);
        if h <= 0.0 {
            return (0.0, 0.0);
        }
        let steam: f64 = self.of(cell).map(|s| s.steam_mol).sum();
        let k: f64 = self.of(cell).map(|s| s.cell_k * s.hydrogen_mol).sum();
        (steam / h, k / h)
    }
    /// Take `mol` of hydrogen (and its steam) from the cell's supplies,
    /// earliest first; returns the steam taken.
    fn take(&mut self, cell: Cell, mol: f64) -> f64 {
        let mut left = mol;
        let mut steam = 0.0;
        for s in self.supplies.iter_mut().filter(|s| s.cell == cell) {
            if left <= 0.0 || s.hydrogen_mol <= 0.0 {
                continue;
            }
            let share = (left / s.hydrogen_mol).min(1.0);
            let h = s.hydrogen_mol * share;
            let w = s.steam_mol * share;
            s.hydrogen_mol -= h;
            s.steam_mol -= w;
            left -= h;
            steam += w;
        }
        steam
    }
}

/// A gas list (mol) as flue entries (kg).
fn gas_flue(gas: &Gases) -> Result<Vec<(Chemical, f64)>> {
    gas.iter()
        .filter(|(_, mol)| *mol > 0.0)
        .map(|(g, mol)| {
            Ok((
                Chemical::new(g.formula(), Phase::Gas)?,
                mol * molar_mass_kg(g.formula(), elements()?).map_err(error)?,
            ))
        })
        .collect()
}

/// What a day of `hydrogen_mol` takes.
struct DayNeeds {
    power_parts: Vec<(SupplyPart, f64)>,
    coal_kg: f64,
    water_kg: f64,
    boiler_steam_kg: f64,
    caustic: Vec<(&'static str, ItemPlan, f64)>,
    freight: f64,
}

#[derive(Clone, Copy)]
enum ElecTemplate<'a> {
    Combustion(&'a PlantTemplate),
    AirSep(&'a AirSepPlantTemplate),
}

impl<'a> ElecTemplate<'a> {
    fn drive_energy(self, drive: Drive) -> Result<DriveEnergy> {
        match self {
            Self::Combustion(t) => t.drive_energy(drive).map_err(error),
            Self::AirSep(t) => t.drive_energy(drive).map_err(error),
        }
    }

    fn separation_electric_j(self) -> f64 {
        match self {
            Self::Combustion(_) => 0.0,
            Self::AirSep(t) => t.air_separation_electric_j,
        }
    }

    fn scrub_water_mol(self) -> f64 {
        match self {
            Self::Combustion(t) => t.scrub_water_mol,
            Self::AirSep(t) => t.scrub_water_mol,
        }
    }

    fn carbon_dioxide_mol(self) -> f64 {
        match self {
            Self::Combustion(t) => t.carbon_dioxide_mol,
            Self::AirSep(t) => t.carbon_dioxide_mol,
        }
    }

    fn extra_condensed_mol(self) -> f64 {
        match self {
            Self::Combustion(t) => t.burner_water_mol + t.compression_drain_mol,
            Self::AirSep(t) => t.deox_drain_mol + t.compression_drain_mol,
        }
    }

    fn air_gases(self, take: f64) -> Result<Gases> {
        match self {
            Self::Combustion(t) => Ok(t.air.scaled(take)),
            Self::AirSep(t) => coke_oven::air_gases_for_mol(t.air_mol * take),
        }
    }

    fn vented_off(self, take: f64) -> Gases {
        match self {
            Self::Combustion(t) => t.vented.plus(&t.purge_vent).plus(&t.leak).scaled(take),
            Self::AirSep(t) => t
                .vented
                .plus(&t.gas_oxygen)
                .plus(&t.purge_vent)
                .plus(&t.leak)
                .scaled(take),
        }
    }

    fn ammonia_lot(self, take: f64) -> Lot {
        match self {
            Self::Combustion(t) => t.ammonia_lot(take),
            Self::AirSep(t) => t.ammonia_lot(take),
        }
    }

    fn ammonia_kg_per_mol(self, e: &chemifacta_core::element::ElementTable) -> Result<f64> {
        match self {
            Self::Combustion(t) => t.ammonia_kg_per_mol(e).map_err(error),
            Self::AirSep(t) => t.ammonia_kg_per_mol(e).map_err(error),
        }
    }

    fn washed_ammonia_mol(self) -> f64 {
        match self {
            Self::Combustion(t) => t.washed_ammonia_mol,
            Self::AirSep(t) => t.washed_ammonia_mol,
        }
    }

    fn outlet_ammonia_fraction(self) -> f64 {
        match self {
            Self::Combustion(t) => t.outlet_ammonia_fraction,
            Self::AirSep(t) => t.outlet_ammonia_fraction,
        }
    }

    fn burnt_hydrogen_share(self) -> f64 {
        match self {
            Self::Combustion(t) => t.hydrogen_burnt_mol,
            Self::AirSep(_) => 0.0,
        }
    }

    fn oxygen_lot(self, take: f64) -> Option<Lot> {
        match self {
            Self::Combustion(_) => None,
            Self::AirSep(t) => Some(t.oxygen_lot(take)),
        }
    }
}

struct Shift<'a> {
    template: ElecTemplate<'a>,
    drive: CompressorDrive,
    position: Position,
    cell: Cell,
    /// The hydrogen of a full day at the works' size, mol.
    full_mol: f64,
    /// Steam per hydrogen and temperature of the cell gas.
    steam_ratio: f64,
    cell_k: f64,
}

impl RegionalIndustry {
    /// Whether a salt electrolysis works stands in `cell`.
    fn electrolysis_in_cell(&self, region: &Region, cell: Cell) -> Result<bool> {
        for w in self.works.values() {
            if w.kind == WorksKind::ChlorAlkaliWorks && terrain_cell(region, w.position)? == cell {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether an ammonia works stands in the cell of `position`: then the
    /// electrolysis works there hold their hydrogen for it.
    pub(super) fn ammonia_in_cell(&self, region: &Region, position: Position) -> Result<bool> {
        let cell = terrain_cell(region, position)?;
        for w in self.works.values() {
            if w.kind == WorksKind::AmmoniaWorks
                && w.ammonia
                    .as_ref()
                    .is_some_and(|a| a.input.source.is_electrolysis())
                && terrain_cell(region, w.position)? == cell
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The hydrogen no ammonia works took goes to the air (as without one).
    pub(super) fn vent_hydrogen(
        &mut self,
        pool: HydrogenPool,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<()> {
        let e = elements()?;
        for s in pool.supplies {
            if s.hydrogen_mol <= 0.0 && s.steam_mol <= 0.0 {
                continue;
            }
            let hydrogen = s.hydrogen_mol * molar_mass_kg("H2", e).map_err(error)?;
            let steam = s.steam_mol * molar_mass_kg("H2O", e).map_err(error)?;
            self.emit_flue(
                &s.works,
                "cell-hydrogen",
                [
                    vec![(Chemical::new("H2", Phase::Gas)?, hydrogen)],
                    steam_flue(steam)?,
                ]
                .concat(),
                day,
                emissions,
            )?;
        }
        Ok(())
    }

    pub(super) fn ammonia_ready(
        &self,
        works: &Works,
        region: &Region,
        pool: &PowerPool,
        hydrogen: &HydrogenPool,
        coke_gas: &CokeGasPool,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let state = works
            .ammonia
            .as_ref()
            .ok_or_else(|| error("ammonia works without state"))?;
        if state.catalyst_days_left == 0 {
            return Ok(Err(WorksReason::CatalystSpent));
        }
        match state.input.source {
            HydrogenSource::Coal => {
                return self.coal_ammonia_ready(works, region, pool, state.input.drive);
            }
            HydrogenSource::CokeOvenGas => {
                return self.coke_oven_ammonia_ready(works, region, pool, coke_gas);
            }
            HydrogenSource::Electrolysis => {}
        }
        let cell = terrain_cell(region, works.position)?;
        if !self.electrolysis_in_cell(region, cell)? {
            return Ok(Err(WorksReason::NoElectrolysis));
        }
        if hydrogen.available(cell) <= 0.0 {
            return Ok(Err(WorksReason::NoHydrogen));
        }
        if state.input.nitrogen_source == NitrogenSource::AirSeparation
            && pool.plan(cell, 1.0, 24.0)?.hours <= 0.0
        {
            return Ok(Err(WorksReason::NoPower));
        }
        Ok(match state.input.drive {
            CompressorDrive::Steam if !self.kiln_fuel_held(KilnFuel::Coal)? => {
                Err(WorksReason::NoFuel)
            }
            CompressorDrive::Electric if pool.plan(cell, 1.0, 24.0)?.hours <= 0.0 => {
                Err(WorksReason::NoPower)
            }
            _ => Ok(()),
        })
    }

    /// OH- in a warehouse caustic item, mol per kg.
    pub(super) fn hydroxide_per_kg(&self, item: &str) -> Result<f64> {
        let Some(lot) = self.works_store().get(item) else {
            return Ok(0.0);
        };
        let oh: f64 = lot
            .components
            .iter()
            .map(|c| match c {
                Component::Chemical { formula, mol, .. } if formula == "OH-" => *mol,
                _ => 0.0,
            })
            .sum();
        let kg = lot_kg(lot)?;
        Ok(if kg > 0.0 { oh / kg } else { 0.0 })
    }

    /// The draws of a day taking `hydrogen_mol`, or what falls short.
    #[allow(clippy::too_many_arguments)] // One day's shared accounts.
    fn ammonia_day_needs(
        &self,
        shift: &Shift<'_>,
        hydrogen_mol: f64,
        pool: &PowerPool,
        road: &mut Haul,
        region: &Region,
        node: u32,
        available: u64,
    ) -> Result<std::result::Result<DayNeeds, AmmoniaLimit>> {
        let t = shift.template;
        let e = elements()?;
        let energy = t.drive_energy(shift.drive.core())?;
        let boiler = &power::settings().map_err(error)?.boiler;
        let to = shift.position;
        let mut power_parts = Vec::new();
        let mut coal_kg = 0.0;
        let mut boiler_steam_kg = 0.0;
        let mut freight = 0.0;
        let sep_j = t.separation_electric_j();
        let synth_j = if shift.drive == CompressorDrive::Electric {
            energy.electric_j
        } else {
            0.0
        };
        let mut need: BTreeMap<KilnFuel, f64> = BTreeMap::new();
        if sep_j + synth_j > 0.0 {
            let load_kw = (sep_j + synth_j) * shift.full_mol / 3.6e6 / 24.0;
            let hours = 24.0 * hydrogen_mol / shift.full_mol;
            let plan = pool.plan(shift.cell, load_kw, hours)?;
            if plan.hours + 1e-9 < hours {
                return Ok(Err(AmmoniaLimit::Power));
            }
            for part in &plan.parts {
                let supply = &pool.supplies[part.index];
                let mut kg = 0.0;
                if part.steam_kg > 0.0 {
                    let Some((combustion, reach)) =
                        self.fuel_supply(supply.fuel, road, region, to)?
                    else {
                        return Ok(Err(AmmoniaLimit::Power));
                    };
                    kg = Self::steam_fuel_kg(part.steam_kg, combustion)?;
                    let total = need.entry(supply.fuel).or_default();
                    *total += kg;
                    if *total > reach + 1e-6 {
                        return Ok(Err(AmmoniaLimit::Power));
                    }
                }
                power_parts.push((*part, kg));
            }
        }
        if shift.drive == CompressorDrive::Steam {
            boiler_steam_kg = energy.steam_kg * hydrogen_mol;
            let Some((combustion, reach)) = self.fuel_supply(KilnFuel::Coal, road, region, to)?
            else {
                return Ok(Err(AmmoniaLimit::Fuel));
            };
            coal_kg = Self::steam_fuel_kg(boiler_steam_kg, combustion)?;
            let total = need.entry(KilnFuel::Coal).or_default();
            *total += coal_kg;
            if *total > reach + 1e-6 {
                return Ok(Err(AmmoniaLimit::Fuel));
            }
        }
        for (fuel, kg) in &need {
            freight += self.fuel_take(*fuel, *kg, road, region, to)?.freight();
        }
        // River water: the cell gas's wash (it all goes back), the purge's
        // scrub, and the engine's boiler feed.
        let water_molar = molar_mass_kg("H2O", e).map_err(error)?;
        let wash =
            plant::wash_cell_gas(hydrogen_mol, shift.steam_ratio * hydrogen_mol, shift.cell_k)
                .map_err(error)?;
        let wash_in =
            wash.water_out_mol - shift.steam_ratio * hydrogen_mol + wash.gas.amounts.water;
        let water_kg = (wash_in + t.scrub_water_mol() * hydrogen_mol) * water_molar
            + boiler_steam_kg * (1.0 + boiler.blowdown_share);
        let river_kg = self
            .environment
            .water_node_stock(node)
            .map_or(0.0, |s| s.water_mass().0 as f64 / 1e9);
        if water_kg + 1.0 > river_kg {
            return Ok(Err(AmmoniaLimit::Water));
        }
        // The caustic liquor for the air's CO2 (the cell's own product).
        let mut hydroxide = 2.0 * t.carbon_dioxide_mol() * hydrogen_mol;
        let mut caustic = Vec::new();
        for item in [CAUSTIC_LIQUOR, CAUSTIC_SODA] {
            if hydroxide <= 0.0 {
                break;
            }
            let per_kg = self.hydroxide_per_kg(item)?;
            if per_kg <= 0.0 {
                continue;
            }
            let plan = self.plan_item(road, region, item, hydroxide / per_kg, to)?;
            if plan.kg <= 0.0 {
                continue;
            }
            let taken = (plan.kg * per_kg).min(hydroxide);
            hydroxide -= taken;
            freight += plan.freight;
            caustic.push((item, plan, taken));
        }
        // Without caustic for its CO2 the synthesis gas cannot be used: the
        // works makes only what the caustic allows [simplification: the cell
        // that gave the hydrogen made far more].
        if hydroxide > 1e-9 {
            return Ok(Err(AmmoniaLimit::Hydrogen));
        }
        if charge_value(freight)? > available {
            return Ok(Err(AmmoniaLimit::Funds));
        }
        // BUG1: with the power houses' boilers, every withdrawal of the day
        // fits (checked last, as the electrolysis works').
        let own = water_kg.ceil().max(1.0) as u64;
        if !self.day_water_fits(pool, &power_parts, (node, own))? {
            return Ok(Err(AmmoniaLimit::Water));
        }
        Ok(Ok(DayNeeds {
            power_parts,
            coal_kg,
            water_kg,
            boiler_steam_kg,
            caustic,
            freight,
        }))
    }

    /// One day of an ammonia works (see the module notes). The returned
    /// freight includes the power houses' fuel for its share of their load.
    #[allow(clippy::too_many_arguments)] // One day's shared accounts.
    pub(super) fn step_ammonia_works(
        &mut self,
        works: &mut Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
        pool: &mut PowerPool,
        hydrogen: &mut HydrogenPool,
        coke_gas: &mut CokeGasPool,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let state = works
            .ammonia
            .clone()
            .ok_or_else(|| error("ammonia works without state"))?;
        match state.input.source {
            HydrogenSource::Coal => {
                return self.step_coal_ammonia_works(works, state.input, day, emissions, at, pool);
            }
            HydrogenSource::CokeOvenGas => {
                return self.step_coke_oven_ammonia_works(
                    works,
                    state.input,
                    day,
                    emissions,
                    at,
                    pool,
                    coke_gas,
                );
            }
            HydrogenSource::Electrolysis => {}
        }
        let combustion_tpl: Option<Arc<PlantTemplate>>;
        let air_sep_tpl: Option<Arc<AirSepPlantTemplate>>;
        let template = match state.input.nitrogen_source {
            NitrogenSource::HydrogenCombustion => {
                combustion_tpl = Some(plant::template(state.input.conditions()).map_err(error)?);
                ElecTemplate::Combustion(combustion_tpl.as_deref().unwrap())
            }
            NitrogenSource::AirSeparation => {
                air_sep_tpl = Some(air_plant::template(state.input.conditions()).map_err(error)?);
                ElecTemplate::AirSep(air_sep_tpl.as_deref().unwrap())
            }
        };
        let pos = works.position;
        let cell = terrain_cell(at.region, pos)?;
        let held = hydrogen.available(cell);
        if held <= 0.0 {
            return Ok(Err(WorksReason::NoHydrogen));
        }
        let full_mol = works.grams_per_day as f64 / 1000.0 / template.ammonia_kg_per_mol(e)?;
        let (steam_ratio, cell_k) = hydrogen.steam_and_temperature(cell);
        let shift = Shift {
            template,
            drive: state.input.drive,
            position: pos,
            cell,
            full_mol,
            steam_ratio,
            cell_k,
        };
        let node = self.water_node_at_works(pos)?;
        let mut take = full_mol;
        let mut limit = None;
        if held < full_mol * (1.0 - 1e-9) {
            take = held;
            limit = Some(AmmoniaLimit::Hydrogen);
        }
        // The longest part of that hydrogen the drive, the water, the
        // caustic and the funds allow.
        let needs = match self.ammonia_day_needs(
            &shift,
            take,
            pool,
            at.road,
            at.region,
            node,
            at.available,
        )? {
            Ok(needs) => needs,
            Err(mut short) => {
                let (mut low, mut high) = (0.0, take);
                let mut best = None;
                for _ in 0..40 {
                    let mid = 0.5 * (low + high);
                    if mid <= 1e-9 * full_mol {
                        break;
                    }
                    match self.ammonia_day_needs(
                        &shift,
                        mid,
                        pool,
                        at.road,
                        at.region,
                        node,
                        at.available,
                    )? {
                        Ok(needs) => {
                            low = mid;
                            best = Some(needs);
                        }
                        Err(s) => {
                            high = mid;
                            short = s;
                        }
                    }
                }
                match best {
                    Some(needs) => {
                        take = low;
                        limit = Some(short);
                        needs
                    }
                    None => return Ok(Err(short.reason())),
                }
            }
        };

        // The hydrogen and its steam, washed.
        let steam_mol = hydrogen.take(cell, take);
        let washed = plant::wash_cell_gas(take, steam_mol, cell_k).map_err(error)?;
        let water_molar = molar_mass_kg("H2O", e).map_err(error)?;
        // The drive.
        for (part, fuel_kg) in &needs.power_parts {
            self.run_supply(pool, part, *fuel_kg, at.road, at.region)?;
        }
        let mut coal_taken_kg = 0.0;
        if needs.coal_kg > 0.0 {
            let draw = self.fuel_take(KilnFuel::Coal, needs.coal_kg, at.road, at.region, pos)?;
            let coal = self
                .take_fuel(&draw)?
                .ok_or_else(|| error("ammonia works coal"))?;
            coal_taken_kg = lot_kg(&coal)?;
            self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;
        }

        // River water in; the scrub water and the boiler's steam stay, the
        // condensed water of the gas comes out with it.
        let liters = needs.water_kg.ceil().max(1.0) as u64;
        let parcel = self.environment.extract_water(node, liters)?;
        self.works_account.inputs.add_stock(&parcel)?;
        let boiler_steam_kg = needs.boiler_steam_kg;
        let kept_kg = template.scrub_water_mol() * take * water_molar + boiler_steam_kg;
        let kept_ug = ((kept_kg * 1e9).round() as u128).min(parcel.water_mass().0);
        let mut back = parcel;
        let kept = Stock::new([(Chemical::new("H2O", Phase::Liquid)?, Micrograms(kept_ug))])?;
        super::super::subtract(&mut back, &kept)?;
        let condensed_mol =
            steam_mol - washed.gas.amounts.water + template.extra_condensed_mol() * take;
        let condensed = Stock::new([(
            Chemical::new("H2O", Phase::Liquid)?,
            Micrograms((condensed_mol.max(0.0) * water_molar * 1e9).round() as u128),
        )])?;
        super::super::merge(&mut back, &condensed)?;
        self.emit_water(works, node, "ammonia-water-return", back, day, emissions)?;
        if boiler_steam_kg > 0.0 {
            self.emit_flue(
                works,
                "compressor-steam",
                steam_flue(boiler_steam_kg)?,
                day,
                emissions,
            )?;
        }

        // The burner's / air-separation unit's air in; the lost hydrogen,
        // the leak, any unliquefied O2 and the washed purge out.
        let air = template.air_gases(take)?;
        let air_stock = super::super::kg_stock(gas_flue(&air)?)?;
        self.works_account.inputs.add_stock(&air_stock)?;
        let off = template.vented_off(take);
        self.emit_flue(works, "synthesis-vent", gas_flue(&off)?, day, emissions)?;

        // The air's CO2 into caustic liquor (the spent portion to the land).
        let co2 = template.carbon_dioxide_mol() * take;
        let hydroxide: f64 = needs.caustic.iter().map(|c| c.2).sum();
        for (item, plan, oh) in &needs.caustic {
            let portion = self
                .store_take_parts(item, &plan.parts)?
                .ok_or_else(|| error("ammonia works caustic"))?;
            let spent = plant::carbonated_liquor(&portion, co2 * oh / hydroxide.max(1e-300))
                .map_err(error)?;
            self.release_waste(works, "co2-wash", spent, day)?;
        }

        // The products.
        let ammonia = template.ammonia_lot(take);
        let ammonia_kg = template.ammonia_kg_per_mol(e)? * take;
        let ammonia_lot_kg = lot_kg(&ammonia)?;
        self.store_add_at(LIQUID_AMMONIA, ammonia, Some(pos))?;
        let washed_nh3_mol = template.washed_ammonia_mol() * take;
        let share = plant::plant_params()
            .map_err(error)?
            .ammonia_water_mass_fraction;
        let water_ammonia_kg = washed_nh3_mol * molar_mass_kg("NH3", e).map_err(error)? / share;
        let mut outputs_kg = BTreeMap::from([(LIQUID_AMMONIA.to_owned(), ammonia_lot_kg)]);
        if water_ammonia_kg > 0.0 {
            let liquor = chemifacta_core::fertilizer::lots::ammonia_liquor(
                water_ammonia_kg,
                share,
                "ammonia-synthesis",
                e,
            )
            .map_err(error)?;
            outputs_kg.insert(LIQUOR.to_owned(), lot_kg(&liquor)?);
            self.store_add_at(LIQUOR, liquor, Some(pos))?;
            // All of it free ammonia (no coke oven's fixed salts).
            self.liquor_free_nh3_mol += washed_nh3_mol;
        }
        let mut o2_kg = 0.0;
        if let Some(o2_lot) = template.oxygen_lot(take) {
            o2_kg = lot_kg(&o2_lot)?;
            if o2_kg > 0.0 {
                outputs_kg.insert(OXYGEN.to_owned(), o2_kg);
                self.store_add_at(OXYGEN, o2_lot, Some(pos))?;
            }
        }

        let hydrogen_kg = take * molar_mass_kg("H2", e).map_err(error)?;
        if let Some(st) = works.ammonia.as_mut() {
            st.catalyst_days_left = st.catalyst_days_left.saturating_sub(1);
        }
        let energy = template.drive_energy(state.input.drive.core())?;
        let air_separation = if matches!(template, ElecTemplate::AirSep(_)) {
            Some(AirSeparationRecord {
                air_kg: coke_oven::gases_mass_kg(&air, e)?,
                liquid_oxygen_kg: o2_kg,
                separation_kw: template.separation_electric_j() * take / 3.6e6 / 24.0,
            })
        } else {
            None
        };
        let record = AmmoniaRecord {
            ammonia_kg,
            hydrogen_kg,
            burnt_hydrogen_kg: hydrogen_kg * template.burnt_hydrogen_share(),
            drive: state.input.drive,
            electric_kwh: energy.electric_j * take / 3.6e6,
            steam_t: boiler_steam_kg / 1000.0,
            coal_kg: coal_taken_kg,
            outlet_ammonia_fraction: template.outlet_ammonia_fraction(),
            ammonia_water_kg: water_ammonia_kg,
            water_t: liters as f64 / 1000.0,
            limit,
            coal_gas: None,
            air_separation,
            coke_oven_gas: None,
        };
        let freight = charge_value(needs.freight)?;
        Ok(Ok((
            WorksRecord {
                input_kg: hydrogen_kg,
                outputs_kg,
                ammonia: Some(record),
                ..WorksRecord::empty(day)
            },
            freight,
        )))
    }

    /// 「見積もる」 for an ammonia works.
    pub fn quote_ammonia_works(
        &self,
        economy: &crate::Economy,
        position: Position,
        grams_per_day: u64,
        input: AmmoniaWorksInput,
    ) -> Result<WorksQuote> {
        let input = checked_ammonia(grams_per_day, input)?;
        self.check_land(position)?;
        let settings = AmmoniaSettings::bundled()?;
        let catalyst = settings.catalyst_silver(charge_kg(&input, grams_per_day)?)?;
        let construction = settings
            .plant_silver_for_input(&input, grams_per_day)?
            .checked_add(catalyst)
            .ok_or_else(|| error("construction overflow"))?;
        let mut quote = self.electric_quote(
            economy,
            WorksKind::AmmoniaWorks,
            position,
            construction,
            settings.crew(grams_per_day),
        )?;
        quote.grams_per_day = grams_per_day;
        quote.upkeep_per_day = quote.upkeep_per_day.saturating_add(
            settings.vessel_silver_per_day(construction)
                + settings.copper_silver_per_day(input.source, construction),
        );
        quote.ammonia = Some(input);
        Ok(quote)
    }

    /// 「建設する」 for an ammonia works.
    pub fn build_ammonia_works_in(
        &mut self,
        region: &Region,
        position: Position,
        grams_per_day: u64,
        input: AmmoniaWorksInput,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_ammonia_works(economy, position, grams_per_day, input)?;
        self.insert_quoted_works(region, economy, ledger_region, false, quote)
    }

    /// The pressure, the bed temperature and the drive (from the next day).
    pub fn set_ammonia_works(&mut self, id: u64, input: AmmoniaWorksInput) -> Result<()> {
        let works = self.works_mut(id)?;
        let grams = works.grams_per_day;
        let state = works
            .ammonia
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidAmmoniaConditions))?;
        // Another source of gas or nitrogen is another works.
        if input.source != state.input.source
            || input.nitrogen_source != state.input.nitrogen_source
        {
            return Err(refusal(WorksRefusal::InvalidAmmoniaConditions));
        }
        state.input = checked_ammonia(grams, input)?;
        Ok(())
    }

    /// The price of a new catalyst charge for works `id`.
    pub fn ammonia_catalyst_silver(&self, id: u64) -> Result<u64> {
        let works = self
            .works
            .get(&id)
            .ok_or_else(|| refusal(WorksRefusal::UnknownWorks))?;
        let state = works
            .ammonia
            .as_ref()
            .ok_or_else(|| refusal(WorksRefusal::InvalidAmmoniaConditions))?;
        let settings = AmmoniaSettings::bundled()?;
        settings
            .catalyst_silver(charge_kg(&state.input, works.grams_per_day)?)?
            .checked_add(
                settings.shift_catalyst_silver(state.input.source, works.construction_silver),
            )
            .ok_or_else(|| error("catalyst price overflow"))
    }

    /// 「触媒を入れ替える」: the old charge goes to the land, a new one is
    /// bought. Refused while the charge is new.
    pub fn replace_ammonia_catalyst(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let settings = AmmoniaSettings::bundled()?;
        let cost = self.ammonia_catalyst_silver(id)?;
        let mut next = self.clone();
        let day = next.day;
        let works = next.works_mut(id)?;
        let state = works
            .ammonia
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidAmmoniaConditions))?;
        if state.catalyst_days_left >= settings.catalyst_life_days {
            return Err(refusal(WorksRefusal::CatalystNew));
        }
        let kg = charge_kg(&state.input, works.grams_per_day)?;
        let fresh = plant::fused_catalyst_lot(kg, elements()?).map_err(error)?;
        let old = std::mem::replace(&mut state.catalyst, fresh.clone());
        state.catalyst_days_left = settings.catalyst_life_days;
        if works.reason == Some(WorksReason::CatalystSpent) {
            works.reason = None;
        }
        let at = works.clone();
        next.works_account.inputs.add_lot(&fresh)?;
        next.release_waste(&at, "spent-catalyst", old, day)?;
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

    /// The pure ammonia of the warehouse's liquid ammonia, kg.
    pub fn liquid_ammonia_nh3_kg(&self) -> Result<f64> {
        let Some(lot) = self.works_store().get(LIQUID_AMMONIA) else {
            return Ok(0.0);
        };
        let mol: f64 = lot
            .components
            .iter()
            .map(|c| match c {
                Component::Chemical { formula, mol, .. } if formula == "NH3" => *mol,
                _ => 0.0,
            })
            .sum();
        Ok(mol * molar_mass_kg("NH3", elements()?).map_err(error)?)
    }

    /// ECON2/HP1d: the whole of the warehouse's liquid ammonia leaves as
    /// sold.
    pub fn take_liquid_ammonia_for_sale(&mut self) -> Result<Lot> {
        self.take_item_for_sale(LIQUID_AMMONIA, WorksRefusal::NoLiquidAmmonia)
    }
}

/// HP1d 「アンモニアの補給（倉庫から %s kg・商人から %s kg）」: an ammonia
/// works' soda factory's makeup on its latest day of ordering it, kept from
/// the first day the warehouse gave any.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmmoniaMakeup {
    pub day: u64,
    pub warehouse_micrograms: u64,
    pub merchant_micrograms: u64,
}

impl AmmoniaMakeup {
    /// Add an order to the day's record (a new day starts a new one).
    pub(in crate::regional) fn add(
        record: &mut Option<Self>,
        day: u64,
        warehouse: u64,
        merchant: u64,
    ) -> Result<()> {
        let mut next = match *record {
            Some(r) if r.day == day => r,
            _ => Self {
                day,
                warehouse_micrograms: 0,
                merchant_micrograms: 0,
            },
        };
        let add = |a: u64, b: u64| a.checked_add(b).ok_or_else(|| error("makeup overflow"));
        next.warehouse_micrograms = add(next.warehouse_micrograms, warehouse)?;
        next.merchant_micrograms = add(next.merchant_micrograms, merchant)?;
        *record = Some(next);
        Ok(())
    }
}

/// What the warehouse gave of a soda factory's makeup lot.
pub(in crate::regional) enum OwnAmmonia {
    /// None held (or no road to it): buy the lot.
    NotAvailable,
    /// The silver left today does not cover its freight.
    Funds,
    Taken {
        /// The ammonia as the feed takes it.
        lot: Stock,
        micrograms: u64,
        transport: u64,
        /// The rest for the merchant (None: the whole lot came).
        rest: Option<Stock>,
    },
}

impl RegionalIndustry {
    /// HP1d: the makeup lot's ammonia from the warehouse's liquid ammonia
    /// first (hauled by road the same day, as a soap works' caustic). The
    /// liquid's trace of water goes to the air at the factory.
    #[allow(clippy::too_many_arguments)] // One port's order and the day.
    pub(in crate::regional) fn procure_own_ammonia(
        &mut self,
        region: &Region,
        factory: &super::super::Factory,
        index: usize,
        funds: u64,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<OwnAmmonia> {
        let feed = &factory.feeds[index];
        let is_ammonia = |c: &Chemical| matches!(c.formula(), "NH3" | "H3N");
        let Some((species, need)) = feed
            .daily_stock
            .entries()
            .iter()
            .find(|(c, _)| is_ammonia(c))
            .map(|(c, m)| (c.clone(), m.0))
        else {
            return Ok(OwnAmmonia::NotAvailable);
        };
        let held_kg = self.works_item_kg(LIQUID_AMMONIA)?;
        let held_nh3 = self.liquid_ammonia_nh3_kg()?;
        if need == 0 || held_kg <= 0.0 || held_nh3 <= 0.0 {
            return Ok(OwnAmmonia::NotAvailable);
        }
        let per_kg = held_nh3 / held_kg;
        let mut road = self.haul(region)?;
        let want = (need as f64 / 1e9 / per_kg).min(held_kg);
        let plan = self.plan_item(&mut road, region, LIQUID_AMMONIA, want, factory.position)?;
        if plan.kg <= 0.0 {
            return Ok(OwnAmmonia::NotAvailable);
        }
        let transport = charge_value(plan.freight)?;
        if transport > funds {
            return Ok(OwnAmmonia::Funds);
        }
        let taken = self
            .store_take_parts(LIQUID_AMMONIA, &plan.parts)?
            .ok_or_else(|| error("makeup ammonia"))?;
        self.works_account.issued.add_lot(&taken)?;
        let e = elements()?;
        let (mut nh3, mut water) = (0.0, 0.0);
        for c in &taken.components {
            if let Component::Chemical { formula, mol, .. } = c {
                match formula.as_str() {
                    "NH3" => nh3 += mol,
                    _ => water += mol,
                }
            }
        }
        let nh3_ug = (nh3 * molar_mass_kg("NH3", e).map_err(error)? * 1e9).round() as u128;
        let water_ug = (water * molar_mass_kg("H2O", e).map_err(error)? * 1e9).round() as u128;
        let given = nh3_ug.min(need);
        let lot = Stock::new([(species.clone(), Micrograms(given))])?;
        let trace = Stock::new(
            [
                (Chemical::new("NH3", Phase::Gas)?, nh3_ug - given),
                (Chemical::new("H2O", Phase::Gas)?, water_ug),
            ]
            .into_iter()
            .filter(|(_, m)| *m > 0)
            .map(|(c, m)| (c, Micrograms(m))),
        )?;
        super::super::merge(&mut self.external_inputs, &lot)?;
        if super::super::mass(&trace)? > 0 {
            super::super::merge(&mut self.external_inputs, &trace)?;
            let emission = self.emission(factory, "ammonia-makeup-trace", trace, day)?;
            match emissions
                .iter_mut()
                .find(|e| e.facility_id == emission.facility_id && e.port == emission.port)
            {
                Some(held) => super::super::merge(&mut held.stock, &emission.stock)?,
                None => emissions.push(emission),
            }
        }
        let rest = if given < need {
            let mut rest = feed.daily_stock.clone();
            super::super::subtract(&mut rest, &lot)?;
            Some(rest)
        } else {
            None
        };
        Ok(OwnAmmonia::Taken {
            lot,
            micrograms: u64::try_from(given).map_err(error)?,
            transport,
            rest,
        })
    }
}
