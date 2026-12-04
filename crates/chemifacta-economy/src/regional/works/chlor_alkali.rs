//! ELEC2d (docs/design/elec2-chloralkali.md decisions 3-5 and the added
//! decisions 1, 2, 6 and 7): the salt electrolysis works, its bleaching
//! chamber and the finishing of the caustic liquor.
//!
//! The cells run at their design current; the day's hours are the longest
//! the direct current of the cell's power houses, the anodes, the chamber's
//! room, quicklime, salt, brine water, the pan's fuel and the day's funds
//! allow. Chlorine with nowhere to go is never made (decision 6).
//!
//! The brine is made from the saltworks' salt and river water. Its salt's
//! impurities and the water's dissolved matter do not go through the cells
//! [simplification]: the salt's go to a waste lot on the land, the water's
//! go back to the river. The anolyte's chlorate and acid are drawn off and
//! the anode sludge removed as waste lots. Hydrogen goes to the air
//! [simplification] unless an ammonia works of the cell takes it (HP1d); so
//! does what the chamber does not take (5 % of the
//! chlorine, with the other gases; its effect in the air is not evaluated).
//!
//! The chamber slakes the day's quicklime (warehouse slaked lime first), the
//! lime's other contents going to waste. The open pan takes the liquor to
//! 50 % NaOH with 1 % NaCl [provisional]; the salt that falls out goes back
//! to the brine the same day. The exhaust of the cell's steam engines (about
//! 100 C) heats shallow pans held below the boil that evaporate from their
//! surface, up to about 29 % NaOH where the salt saturates the liquor
//! (ELEC2d.1) [simplification]; from there to 50 %, and whatever the exhaust
//! does not cover, coal fires the pan.

use super::power_house::{PowerPool, SupplyPart, steam_flue, terrain_cell};
use super::*;
use chemifacta_core::{
    electro::chlor_alkali::{
        AnodeMaterial, CATHOLYTE, Liquor, SLAKED_LIME, Sludge,
        bleach::{self, BleachSettings, LimeCharge},
        works::{self as cell_house, CellHouseTemplate},
    },
    metallurgy::lot::{Component, species_molar_mass_formula},
};
use chemifacta_environment::Micrograms;
use std::sync::Arc;

/// Material of the pan's 50 % caustic soda.
pub const CAUSTIC_SODA_MATERIAL: &str = "material.caustic_soda_50";
const FARADAY: f64 = chemifacta_core::electro::FARADAY_C_PER_MOL;
/// Seconds of a year of 365 days, for the anodes' rated charge.
const YEAR_S: f64 = 365.0 * 86_400.0;
/// Hours below which a day does not run.
const MIN_HOURS: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CausticFinish {
    /// 「陰極液のまま」
    Liquor,
    /// 「開放鍋で 50 % まで」
    OpenPan,
}
impl CausticFinish {
    pub const ALL: [Self; 2] = [Self::Liquor, Self::OpenPan];
    pub fn code(self) -> &'static str {
        match self {
            Self::Liquor => "liquor",
            Self::OpenPan => "open_pan",
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.code() == code)
    }
}

/// What the player chooses for a salt electrolysis works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChlorAlkaliInput {
    pub cells: u32,
    pub anode: AnodeMaterial,
    /// Draw-off strength of the catholyte, 0.01 mol/L.
    pub draw_centimol_per_l: u32,
    pub finish: CausticFinish,
}
impl ChlorAlkaliInput {
    pub fn draw_mol_per_l(&self) -> f64 {
        f64::from(self.draw_centimol_per_l) / 100.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChlorAlkaliState {
    pub input: ChlorAlkaliInput,
    /// The bleaching chamber's floor, m2 (None: not fitted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chamber_floor_m2: Option<u32>,
    /// Charge one cell's anodes have left, C.
    pub anode_charge_left_c: f64,
    /// The anodes of all the cells.
    pub anodes: Lot,
}

/// What limited a day's hours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CellLimit {
    Anode,
    Chamber,
    Salt,
    Quicklime,
    Water,
    /// The pan's coal.
    Fuel,
    /// The direct current (the engine's size, its fuel or its water).
    Power,
    Funds,
}
impl CellLimit {
    pub fn code(self) -> &'static str {
        match self {
            Self::Anode => "anode",
            Self::Chamber => "chamber",
            Self::Salt => "salt",
            Self::Quicklime => "quicklime",
            Self::Water => "water",
            Self::Fuel => "fuel",
            Self::Power => "power",
            Self::Funds => "funds",
        }
    }
    fn reason(self) -> WorksReason {
        match self {
            Self::Anode => WorksReason::AnodeSpent,
            Self::Chamber => WorksReason::NoChamber,
            Self::Salt => WorksReason::NoSalt,
            Self::Quicklime => WorksReason::NoQuicklime,
            Self::Water => WorksReason::NoWater,
            Self::Fuel => WorksReason::NoFuel,
            Self::Power => WorksReason::NoPower,
            Self::Funds => WorksReason::OperatingFunds,
        }
    }
}

/// A salt electrolysis works' last running day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChlorAlkaliRecord {
    pub hours: f64,
    /// NaOH made (pure), kg.
    pub naoh_kg: f64,
    /// The product (liquor or 50 % soda), kg.
    pub product_kg: f64,
    pub finish: CausticFinish,
    pub bleach_kg: f64,
    pub bleach_available_fraction: f64,
    /// Chlorine the chamber took, kg.
    pub chlorine_kg: f64,
    pub salt_kg: f64,
    pub quicklime_kg: f64,
    #[serde(default)]
    pub slaked_lime_kg: f64,
    pub dc_kwh: f64,
    pub current_efficiency: f64,
    pub pan_coal_kg: f64,
    pub pan_exhaust_gj: f64,
    /// River water drawn for the brine and slaking, t.
    pub water_t: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<CellLimit>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellSettings {
    pub construction_silver_per_cell: u64,
    pub magnetite_anode_silver_per_cell: u64,
    pub carbon_anode_silver_per_cell: u64,
    pub magnetite_life_years: f64,
    pub carbon_life_years: f64,
    pub magnetite_anode_kg_per_cell: f64,
    pub carbon_anode_kg_per_cell: f64,
    pub maximum_cells: u32,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellCrew {
    pub pilot_cells: u32,
    pub pilot_crew: u64,
    pub industrial_cells: u32,
    pub industrial_crew: u64,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChamberSettings {
    pub floor_m2_per_t_bleach_per_day: f64,
    pub construction_silver_per_m2: u64,
    pub maximum_floor_m2: u32,
    pub temperature_c: f64,
    pub pilot_t_per_day: f64,
    pub pilot_crew: u64,
    pub industrial_t_per_day: f64,
    pub industrial_crew: u64,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanSettings {
    pub water_kg_per_kg_reference_coal: f64,
    pub reference_coal_j_per_kg: f64,
    pub water_latent_j_per_kg: f64,
    /// Where the exhaust-heated shallow pans stop (ELEC2d.1): NaOH and the
    /// salt still dissolved, mass fractions.
    pub exhaust_naoh_mass_fraction: f64,
    pub exhaust_salt_mass_fraction: f64,
    pub product_naoh_mass_fraction: f64,
    pub product_salt_mass_fraction: f64,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChlorAlkaliSettings {
    pub schema_version: u32,
    pub classification: String,
    pub cell: CellSettings,
    pub crew: CellCrew,
    pub chamber: ChamberSettings,
    pub pan: PanSettings,
}

/// Linear between the pilot and the industrial point, in proportion above,
/// never below the pilot's.
fn interpolated_crew(x: f64, low: f64, low_crew: u64, high: f64, high_crew: u64) -> u64 {
    if x <= low {
        low_crew
    } else if x <= high {
        let f = (x - low) / (high - low);
        (low_crew as f64 + f * (high_crew as f64 - low_crew as f64)).round() as u64
    } else {
        (high_crew as f64 * x / high).round() as u64
    }
}

impl ChlorAlkaliSettings {
    pub fn bundled() -> Result<&'static Self> {
        static S: OnceLock<std::result::Result<ChlorAlkaliSettings, String>> = OnceLock::new();
        S.get_or_init(|| {
            let s: ChlorAlkaliSettings = toml::from_str(include_str!(
                "../../../../../data/economy/chlor-alkali-works.toml"
            ))
            .map_err(|e| e.to_string())?;
            s.validate()?;
            Ok(s)
        })
        .as_ref()
        .map_err(|e| error(e.clone()))
    }
    fn validate(&self) -> std::result::Result<(), String> {
        let c = &self.cell;
        let h = &self.chamber;
        let p = &self.pan;
        let positive = |x: f64| x.is_finite() && x > 0.0;
        if self.schema_version != 1
            || self.classification != "provisional"
            || !(c.construction_silver_per_cell > 0
                && positive(c.magnetite_life_years)
                && positive(c.carbon_life_years)
                && positive(c.magnetite_anode_kg_per_cell)
                && positive(c.carbon_anode_kg_per_cell)
                && c.maximum_cells > 0
                && self.crew.pilot_cells < self.crew.industrial_cells
                && positive(h.floor_m2_per_t_bleach_per_day)
                && h.maximum_floor_m2 > 0
                && h.pilot_t_per_day < h.industrial_t_per_day
                && positive(p.water_kg_per_kg_reference_coal)
                && positive(p.reference_coal_j_per_kg)
                && positive(p.water_latent_j_per_kg)
                && p.exhaust_naoh_mass_fraction > 0.0
                && p.exhaust_naoh_mass_fraction < p.product_naoh_mass_fraction
                && p.exhaust_salt_mass_fraction >= 0.0
                && p.exhaust_naoh_mass_fraction + p.exhaust_salt_mass_fraction < 1.0
                && p.product_naoh_mass_fraction > 0.0
                && p.product_salt_mass_fraction >= 0.0
                && p.product_naoh_mass_fraction + p.product_salt_mass_fraction < 1.0)
        {
            return Err("invalid salt electrolysis settings".into());
        }
        Ok(())
    }
    pub fn anode_silver_per_cell(&self, anode: AnodeMaterial) -> u64 {
        match anode {
            AnodeMaterial::Magnetite => self.cell.magnetite_anode_silver_per_cell,
            AnodeMaterial::Carbon => self.cell.carbon_anode_silver_per_cell,
        }
    }
    pub fn anode_kg_per_cell(&self, anode: AnodeMaterial) -> f64 {
        match anode {
            AnodeMaterial::Magnetite => self.cell.magnetite_anode_kg_per_cell,
            AnodeMaterial::Carbon => self.cell.carbon_anode_kg_per_cell,
        }
    }
    /// The charge one cell's anodes last at the rated current, C.
    pub fn anode_life_c(&self, anode: AnodeMaterial) -> Result<f64> {
        let years = match anode {
            AnodeMaterial::Magnetite => self.cell.magnetite_life_years,
            AnodeMaterial::Carbon => self.cell.carbon_life_years,
        };
        Ok(years * YEAR_S * cell_house::cell_current_a().map_err(error)?)
    }
    /// The cells and their anodes, silver.
    pub fn construction_silver(&self, input: ChlorAlkaliInput) -> Result<u64> {
        u64::from(input.cells)
            .checked_mul(
                self.cell.construction_silver_per_cell + self.anode_silver_per_cell(input.anode),
            )
            .ok_or_else(|| error("construction overflow"))
    }
    pub fn anode_replacement_silver(&self, input: ChlorAlkaliInput) -> u64 {
        u64::from(input.cells) * self.anode_silver_per_cell(input.anode)
    }
    pub fn chamber_silver(&self, floor_m2: u32) -> u64 {
        u64::from(floor_m2) * self.chamber.construction_silver_per_m2
    }
    /// Bleaching powder the chamber can make a day, kg.
    pub fn chamber_kg_per_day(&self, floor_m2: u32) -> f64 {
        f64::from(floor_m2) / self.chamber.floor_m2_per_t_bleach_per_day * 1000.0
    }
    pub fn crew(&self, cells: u32, chamber_floor_m2: Option<u32>) -> u64 {
        let c = &self.crew;
        let cell_crew = interpolated_crew(
            f64::from(cells),
            f64::from(c.pilot_cells),
            c.pilot_crew,
            f64::from(c.industrial_cells),
            c.industrial_crew,
        );
        let chamber_crew = chamber_floor_m2.map_or(0, |floor| {
            let h = &self.chamber;
            interpolated_crew(
                self.chamber_kg_per_day(floor) / 1000.0,
                h.pilot_t_per_day,
                h.pilot_crew,
                h.industrial_t_per_day,
                h.industrial_crew,
            )
        });
        cell_crew + chamber_crew
    }
}

pub(super) fn checked_chlor_alkali(input: ChlorAlkaliInput) -> Result<ChlorAlkaliInput> {
    let s = ChlorAlkaliSettings::bundled()?;
    let c = cell_house::settings().map_err(error)?;
    let draw = input.draw_mol_per_l();
    if input.cells == 0 || input.cells > s.cell.maximum_cells {
        return Err(refusal(WorksRefusal::InvalidCells));
    }
    if !(c.minimum_draw_mol_per_l - 1e-9..=c.maximum_draw_mol_per_l + 1e-9).contains(&draw) {
        return Err(refusal(WorksRefusal::InvalidDraw));
    }
    Ok(input)
}

fn molar(formula: &str) -> Result<f64> {
    species_molar_mass_formula(formula, elements()?).map_err(error)
}

/// The open pan's split of a drawn liquor.
#[derive(Debug, Clone, PartialEq)]
pub struct PanSplit {
    pub product: Liquor,
    /// Salt that falls out and goes back to the brine, mol.
    pub recovered_salt_mol: f64,
    /// Water boiled off, mol.
    pub evaporated_water_mol: f64,
    /// Of it, what the exhaust-heated shallow pans can take: down to about
    /// 29 % NaOH (ELEC2d.1).
    pub exhaust_water_mol: f64,
}

/// Boil a catholyte down to the pan's product.
pub fn pan_split(liquor: &Liquor) -> Result<PanSplit> {
    let p = &ChlorAlkaliSettings::bundled()?.pan;
    let naoh_kg = liquor.oh_mol * molar("NaOH")?;
    let product_kg = naoh_kg / p.product_naoh_mass_fraction;
    let salt_mol = liquor.na_mol - liquor.oh_mol - liquor.chlorate_mol + liquor.salt_solid_mol;
    let kept = (p.product_salt_mass_fraction * product_kg / molar("NaCl")?).min(salt_mol);
    let water_kg =
        product_kg - naoh_kg - kept * molar("NaCl")? - liquor.chlorate_mol * molar("NaClO3")?;
    let water = (water_kg / molar("H2O")?).clamp(0.0, liquor.water_mol);
    let product = Liquor {
        water_mol: water,
        na_mol: liquor.oh_mol + kept + liquor.chlorate_mol,
        cl_mol: kept + (liquor.cl_mol - (liquor.na_mol - liquor.oh_mol - liquor.chlorate_mol)),
        oh_mol: liquor.oh_mol,
        h_mol: liquor.h_mol,
        chlorate_mol: liquor.chlorate_mol,
        salt_solid_mol: 0.0,
    };
    // The shallow pans' end: the liquor at the exhaust's strength, with the
    // salt still dissolved there.
    let mid_kg = naoh_kg / p.exhaust_naoh_mass_fraction;
    let mid_salt_mol = (p.exhaust_salt_mass_fraction * mid_kg / molar("NaCl")?).min(salt_mol);
    let mid_water_kg =
        mid_kg - naoh_kg - mid_salt_mol * molar("NaCl")? - liquor.chlorate_mol * molar("NaClO3")?;
    let mid_water = (mid_water_kg / molar("H2O")?).clamp(water, liquor.water_mol);
    Ok(PanSplit {
        product,
        recovered_salt_mol: salt_mol - kept,
        evaporated_water_mol: liquor.water_mol - water,
        exhaust_water_mol: liquor.water_mol - mid_water,
    })
}

/// The cell house, its chamber and finishing per mole of electrons.
#[derive(Debug, Clone)]
pub struct CellHousePlan {
    pub template: Arc<CellHouseTemplate>,
    pub pan: Option<PanSplit>,
    /// Fresh salt (after the pan's recovered salt), mol.
    pub salt_mol: f64,
    /// River water for the brine, mol.
    pub brine_water_mol: f64,
    /// Calcium (as quicklime) for the chamber, and its slaking water, mol.
    pub lime_ca_mol: f64,
    pub slaking_water_mol: f64,
    pub bleach_kg: f64,
    pub chlorine_taken_mol: f64,
    pub bleach_available_fraction: f64,
}

fn gas_component(record: &str, formula: &str, mol: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: "g".into(),
        mol,
    }
}

/// The anode gas of `faradays` (Cl2, O2, CO2, steam).
fn anode_gas(t: &CellHouseTemplate, faradays: f64) -> Lot {
    use chemifacta_core::electro::chlor_alkali::{
        ANODE_GAS, CHLORINE_RECORD, CO2_RECORD, O2_GAS_RECORD, STEAM_RECORD,
    };
    let p = &t.per_faraday;
    Lot::new(
        ANODE_GAS,
        "chlor-alkali",
        [
            (CHLORINE_RECORD, "Cl2", p.cl2),
            (O2_GAS_RECORD, "O2", p.o2),
            (CO2_RECORD, "CO2", p.co2),
            (STEAM_RECORD, "H2O", p.anode_steam),
        ]
        .into_iter()
        .filter(|x| x.2 > 0.0)
        .map(|(r, f, mol)| gas_component(r, f, mol * faradays))
        .collect(),
    )
}

fn slaked_charge(ca_mol: f64) -> Result<LimeCharge> {
    let share = chemifacta_core::electro::chlor_alkali::params::params()
        .map_err(error)?
        .bleach
        .slaked_lime_free_water_per_hydroxide_mass;
    Ok(LimeCharge {
        calcium_hydroxide_mol: ca_mol,
        water_mol: ca_mol * molar("Ca(OH)2")? * share / molar("H2O")?,
        ..LimeCharge::default()
    })
}

fn chamber_settings() -> Result<BleachSettings> {
    Ok(BleachSettings {
        temperature_k: ChlorAlkaliSettings::bundled()?.chamber.temperature_c + 273.15,
        exposure_s: 86_400.0,
    })
}

/// The works' flows per mole of electrons (a pure function of the data).
pub fn cell_house_plan(
    anode: AnodeMaterial,
    draw_mol_per_l: f64,
    finish: CausticFinish,
) -> Result<CellHousePlan> {
    let t = cell_house::template(anode, draw_mol_per_l).map_err(error)?;
    let pan = match finish {
        CausticFinish::OpenPan => Some(pan_split(&t.per_faraday.product)?),
        CausticFinish::Liquor => None,
    };
    let salt = t.per_faraday.feed_salt - pan.as_ref().map_or(0.0, |p| p.recovered_salt_mol);
    let b = chemifacta_core::electro::chlor_alkali::params::params()
        .map_err(error)?
        .bleach;
    // Exactly the lime that takes the chamber's share of the chlorine.
    let ca = b.chlorine_recovery * t.per_faraday.cl2 / b.max_chlorine_per_lime;
    let charge = slaked_charge(ca)?;
    let result = bleach::absorb(
        &charge.lot(SLAKED_LIME, "plan"),
        &anode_gas(&t, 1.0),
        chamber_settings()?,
        elements()?,
    )
    .map_err(error)?;
    Ok(CellHousePlan {
        salt_mol: salt,
        brine_water_mol: t.per_faraday.feed_water,
        lime_ca_mol: ca,
        slaking_water_mol: ca + charge.water_mol,
        bleach_kg: result.report.product_kg,
        chlorine_taken_mol: result.report.chlorine_taken_mol,
        bleach_available_fraction: result.report.available_chlorine_mass_fraction,
        template: t,
        pan,
    })
}

/// CaO in a quicklime lot, mol.
fn quicklime_cao_mol(lot: &Lot) -> f64 {
    lot.components.iter().map(cao_of).sum()
}
fn cao_of(c: &Component) -> f64 {
    match c {
        Component::Phase {
            species: Species::Lime,
            mol,
        } => *mol,
        Component::Chemical { formula, mol, .. } if formula == "CaO" => *mol,
        _ => 0.0,
    }
}

/// A lot's components of one chemical removed up to `mol`; returns the amount
/// removed and the lot of everything else.
fn remove_chemical(lot: &Lot, is: impl Fn(&Component) -> f64, mol: f64) -> (f64, Lot) {
    let mut left = mol;
    let mut rest = lot.clone();
    for c in &mut rest.components {
        let have = is(c);
        if have <= 0.0 {
            continue;
        }
        let take = have.min(left);
        left -= take;
        match c {
            Component::Phase { mol, .. } | Component::Chemical { mol, .. } => *mol -= take,
            Component::Matrix { .. } | Component::Unresolved { .. } => {}
        }
    }
    rest.components.retain(|c| match c {
        Component::Phase { mol, .. } | Component::Chemical { mol, .. } => *mol > 0.0,
        Component::Matrix { mass_kg, .. } | Component::Unresolved { mass_kg, .. } => *mass_kg > 0.0,
    });
    (mol - left, rest)
}

/// Gas lot components as a flue list (kg).
fn lot_flue(lot: &Lot) -> Result<Vec<(Chemical, f64)>> {
    lot.components
        .iter()
        .filter_map(|c| match c {
            Component::Chemical { formula, mol, .. } if *mol > 0.0 => Some((formula, *mol)),
            _ => None,
        })
        .map(|(formula, mol)| Ok((Chemical::new(formula, Phase::Gas)?, mol * molar(formula)?)))
        .collect()
}

/// A day's draws for `hours`, found reachable and affordable.
struct DayNeeds {
    power_parts: Vec<(SupplyPart, f64)>,
    exhaust_used_j: f64,
    pan_coal_kg: f64,
    salt: super::kilns::SodaDraw,
    slaked: ItemPlan,
    quicklime: ItemPlan,
    freight: f64,
}

/// The day's context shared by the planning steps.
struct Bank<'a> {
    plan: &'a CellHousePlan,
    position: Position,
    cell: Cell,
    /// The cells' river node.
    node: u32,
    /// Electrons a running hour, mol, and the bank's direct current, kW.
    faradays_per_hour: f64,
    kw: f64,
    /// CaO per kg of the warehouse's quicklime and Ca(OH)2 per kg of its
    /// slaked lime, mol.
    cao_per_kg: f64,
    slaked_ca_per_kg: f64,
}

impl RegionalIndustry {
    /// The salt a draw of `nacl_kg` of NaCl takes from the saltworks and the
    /// depot (cheapest haul first), and the NaCl it holds, kg.
    fn nacl_draw(
        &self,
        nacl_kg: f64,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<(super::kilns::SodaDraw, f64)> {
        let mut ordered = Vec::new();
        for (source, place, stock) in self.salt_stocks()? {
            if let Some(rate) = road.per_kg(region, road.at(place), to)? {
                ordered.push((source, rate, stock));
            }
        }
        ordered.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        let mut draw = super::kilns::SodaDraw {
            parts: Vec::new(),
            kg: 0.0,
            lot: None,
        };
        let mut held = 0.0;
        for (source, rate, stock) in ordered {
            let want = nacl_kg - held;
            if want <= 0.0 {
                break;
            }
            let total = mass(stock)?;
            let lot = super::soap::salt_lot(stock)?;
            let nacl = lot
                .components
                .iter()
                .map(|c| match c {
                    Component::Chemical { formula, mol, .. } if formula == "NaCl" => *mol,
                    _ => 0.0,
                })
                .sum::<f64>()
                * molar("NaCl")?;
            let share = nacl / (total as f64 / 1e9);
            if share <= 0.0 {
                continue;
            }
            let take = ((want / share * 1e9).ceil() as u128).min(total);
            held += take as f64 / 1e9 * share;
            draw.kg += take as f64 / 1e9;
            draw.parts.push((source, take, rate));
        }
        Ok((draw, held))
    }

    pub(super) fn chlor_alkali_ready(
        &self,
        works: &Works,
        region: &Region,
        pool: &PowerPool,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let state = works
            .chlor_alkali
            .as_ref()
            .ok_or_else(|| error("electrolysis works without state"))?;
        if state.anode_charge_left_c <= cell_house::cell_current_a().map_err(error)? {
            return Ok(Err(WorksReason::AnodeSpent));
        }
        if state.chamber_floor_m2.is_none() {
            return Ok(Err(WorksReason::NoChamber));
        }
        if self.soapworks_salt_kg()? <= 0.0 {
            return Ok(Err(WorksReason::NoSalt));
        }
        if self.works_item_kg(QUICKLIME)? + self.works_item_kg(SLAKED_LIME_ITEM)? <= 0.0 {
            return Ok(Err(WorksReason::NoQuicklime));
        }
        if pool
            .plan(terrain_cell(region, works.position)?, 1.0, 24.0)?
            .hours
            <= 0.0
        {
            return Ok(Err(WorksReason::NoPower));
        }
        Ok(Ok(()))
    }

    /// A fuel's heat and reachable kg, looked up once a day.
    pub(super) fn cached_fuel(
        &self,
        fuels: &mut BTreeMap<KilnFuel, Option<(f64, f64)>>,
        fuel: KilnFuel,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<Option<(f64, f64)>> {
        Ok(match fuels.entry(fuel) {
            std::collections::btree_map::Entry::Occupied(held) => *held.get(),
            std::collections::btree_map::Entry::Vacant(slot) => {
                *slot.insert(self.fuel_supply(fuel, road, region, to)?)
            }
        })
    }

    /// The draws of `hours`, or what falls short.
    #[allow(clippy::too_many_arguments)] // One day's shared accounts.
    fn cell_day_needs(
        &self,
        bank: &Bank<'_>,
        hours: f64,
        pool: &PowerPool,
        road: &mut Haul,
        region: &Region,
        available: u64,
        fuels: &mut BTreeMap<KilnFuel, Option<(f64, f64)>>,
    ) -> Result<std::result::Result<DayNeeds, CellLimit>> {
        let settings = ChlorAlkaliSettings::bundled()?;
        let to = bank.position;
        let faradays = bank.faradays_per_hour * hours;
        let power = pool.plan(bank.cell, bank.kw, hours)?;
        if power.hours + 1e-9 < hours {
            return Ok(Err(CellLimit::Power));
        }
        let mut need: BTreeMap<KilnFuel, f64> = BTreeMap::new();
        let mut parts = Vec::new();
        for part in &power.parts {
            let supply = &pool.supplies[part.index];
            let mut kg = 0.0;
            if part.steam_kg > 0.0 {
                let fuel = supply.fuel;
                let Some((combustion, _)) = self.cached_fuel(fuels, fuel, road, region, to)? else {
                    return Ok(Err(CellLimit::Power));
                };
                kg = Self::steam_fuel_kg(part.steam_kg, combustion)?;
                *need.entry(fuel).or_default() += kg;
            }
            parts.push((*part, kg));
        }
        let engines_coal = need.get(&KilnFuel::Coal).copied().unwrap_or(0.0);
        // The pan: exhaust heat first, then coal.
        let mut pan_coal_kg = 0.0;
        let mut exhaust_used_j = 0.0;
        if let Some(pan) = &bank.plan.pan {
            let p = &settings.pan;
            let water_kg = pan.evaporated_water_mol * faradays * molar("H2O")?;
            let by_exhaust = (pan.exhaust_water_mol * faradays * molar("H2O")?)
                .min(power.exhaust_j / p.water_latent_j_per_kg);
            exhaust_used_j = by_exhaust * p.water_latent_j_per_kg;
            let rest_kg = water_kg - by_exhaust;
            if rest_kg > 1e-9 {
                let Some((combustion, _)) =
                    self.cached_fuel(fuels, KilnFuel::Coal, road, region, to)?
                else {
                    return Ok(Err(CellLimit::Fuel));
                };
                pan_coal_kg = rest_kg * p.reference_coal_j_per_kg
                    / p.water_kg_per_kg_reference_coal
                    / combustion;
                *need.entry(KilnFuel::Coal).or_default() += pan_coal_kg;
            }
        }
        for (fuel, kg) in &need {
            let reach = fuels
                .get(fuel)
                .copied()
                .flatten()
                .map_or(0.0, |(_, reach)| reach);
            if *kg > reach + 1e-6 {
                let pan_only =
                    *fuel == KilnFuel::Coal && pan_coal_kg > 0.0 && engines_coal <= reach + 1e-6;
                return Ok(Err(if pan_only {
                    CellLimit::Fuel
                } else {
                    CellLimit::Power
                }));
            }
        }
        // Salt, lime (the warehouse's slaked lime first) and fuel freight.
        let nacl_kg = bank.plan.salt_mol * faradays * molar("NaCl")?;
        let (salt, held) = self.nacl_draw(nacl_kg, road, region, to)?;
        if held + 1e-6 < nacl_kg {
            return Ok(Err(CellLimit::Salt));
        }
        let ca = bank.plan.lime_ca_mol * faradays;
        let slaked = if bank.slaked_ca_per_kg > 0.0 {
            self.plan_item(
                road,
                region,
                SLAKED_LIME_ITEM,
                ca / bank.slaked_ca_per_kg,
                to,
            )?
        } else {
            ItemPlan::default()
        };
        let ca_left = (ca - slaked.kg * bank.slaked_ca_per_kg).max(0.0);
        let quicklime = if ca_left > 1e-9 && bank.cao_per_kg > 0.0 {
            self.plan_item(road, region, QUICKLIME, ca_left / bank.cao_per_kg, to)?
        } else {
            ItemPlan::default()
        };
        if quicklime.kg * bank.cao_per_kg + 1e-6 < ca_left {
            return Ok(Err(CellLimit::Quicklime));
        }
        let mut freight = salt.freight(1.0) + slaked.freight + quicklime.freight;
        for (fuel, kg) in &need {
            if *kg > 0.0 {
                freight += self.fuel_take(*fuel, *kg, road, region, to)?.freight();
            }
        }
        if charge_value(freight)? > available {
            return Ok(Err(CellLimit::Funds));
        }
        // BUG1: the day's river water, the engines' boilers included
        // (checked last: a day that could draw it keeps its amounts and the
        // reason that cut it).
        let own = self.cell_water_liters(bank, faradays, &slaked, &quicklime)?;
        if !self.day_water_fits(pool, &parts, (bank.node, own))? {
            return Ok(Err(CellLimit::Water));
        }
        Ok(Ok(DayNeeds {
            power_parts: parts,
            exhaust_used_j,
            pan_coal_kg,
            salt,
            slaked,
            quicklime,
            freight,
        }))
    }

    /// BUG1: the litres the cells' own day draws: the brine's water and the
    /// slaking water of the quicklime they take (as the day takes it).
    fn cell_water_liters(
        &self,
        bank: &Bank<'_>,
        faradays: f64,
        slaked: &ItemPlan,
        quicklime: &ItemPlan,
    ) -> Result<u64> {
        let kg_of = |plan: &ItemPlan| plan.parts.iter().map(|p| p.1).sum::<f64>();
        let mut held_ca = 0.0;
        if slaked.kg > 0.0 {
            let lot = self
                .dry_store_take(SLAKED_LIME_ITEM, kg_of(slaked))?
                .ok_or_else(|| error("electrolysis slaked lime"))?;
            held_ca = LimeCharge::from_lot(&lot, elements()?)
                .map_err(error)?
                .calcium_hydroxide_mol;
        }
        let ca_to_slake = (bank.plan.lime_ca_mol * faradays - held_ca).max(0.0);
        let mut slaking_water_mol = 0.0;
        if quicklime.kg > 0.0 {
            let lot = self
                .dry_store_take(QUICKLIME, kg_of(quicklime))?
                .ok_or_else(|| error("electrolysis quicklime"))?;
            let (used, _) = remove_chemical(&lot, cao_of, ca_to_slake);
            slaking_water_mol = used + slaked_charge(used)?.water_mol;
        }
        let kg = (bank.plan.brine_water_mol * faradays + slaking_water_mol) * molar("H2O")?;
        Ok(kg.ceil().max(1.0) as u64)
    }

    /// One day of a salt electrolysis works (see the module notes). The
    /// returned freight includes the power houses' fuel.
    pub(super) fn step_chlor_alkali(
        &mut self,
        works: &mut Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
        pool: &mut PowerPool,
        hydrogen: &mut super::ammonia::HydrogenPool,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let settings = ChlorAlkaliSettings::bundled()?;
        let state = works
            .chlor_alkali
            .clone()
            .ok_or_else(|| error("electrolysis works without state"))?;
        let input = state.input;
        let floor = state
            .chamber_floor_m2
            .ok_or_else(|| error("chamber missing"))?;
        let plan = cell_house_plan(input.anode, input.draw_mol_per_l(), input.finish)?;
        let pos = works.position;
        let cell = terrain_cell(at.region, pos)?;
        let current = cell_house::cell_current_a().map_err(error)?;
        let faradays_per_hour = f64::from(input.cells) * current * 3600.0 / FARADAY;
        let kw = f64::from(input.cells) * current * plan.template.mean_voltage_v / 1000.0;
        let cao_per_kg = match self.works_store().get(QUICKLIME) {
            Some(lot) => quicklime_cao_mol(lot) / lot_kg(lot)?,
            None => 0.0,
        };
        let slaked_ca_per_kg = match self.works_store().get(SLAKED_LIME_ITEM) {
            Some(lot) => {
                let c = LimeCharge::from_lot(lot, elements()?).map_err(error)?;
                c.calcium_hydroxide_mol / lot_kg(lot)?
            }
            None => 0.0,
        };
        let node = self.water_node_at_works(pos)?;
        let bank = Bank {
            plan: &plan,
            position: pos,
            cell,
            node,
            faradays_per_hour,
            kw,
            cao_per_kg,
            slaked_ca_per_kg,
        };

        // The limits that do not depend on the draws' order.
        let hour_faradays = faradays_per_hour;
        let mut limits = vec![
            (
                CellLimit::Anode,
                state.anode_charge_left_c / (current * 3600.0),
            ),
            (
                CellLimit::Chamber,
                settings.chamber_kg_per_day(floor) / (plan.bleach_kg * hour_faradays),
            ),
        ];
        let (_, nacl_reach) = self.nacl_draw(f64::INFINITY, at.road, at.region, pos)?;
        limits.push((
            CellLimit::Salt,
            nacl_reach / (plan.salt_mol * hour_faradays * molar("NaCl")?),
        ));
        let slaked_reach = self
            .plan_item(at.road, at.region, SLAKED_LIME_ITEM, f64::INFINITY, pos)?
            .kg;
        let quick_reach = self
            .plan_item(at.road, at.region, QUICKLIME, f64::INFINITY, pos)?
            .kg;
        limits.push((
            CellLimit::Quicklime,
            (slaked_reach * slaked_ca_per_kg + quick_reach * cao_per_kg)
                / (plan.lime_ca_mol * hour_faradays),
        ));
        let water_kg_per_hour =
            (plan.brine_water_mol + plan.slaking_water_mol) * hour_faradays * molar("H2O")?;
        let river_kg = self
            .environment
            .water_node_stock(node)
            .map_or(0.0, |s| s.water_mass().0 as f64 / 1e9);
        limits.push((
            CellLimit::Water,
            (river_kg - 1.0).max(0.0) / water_kg_per_hour,
        ));

        let mut hours = 24.0;
        let mut limit = None;
        for (what, h) in limits {
            // A sliver below the day keeps the draws within what was found.
            let h = if h < 24.0 { h * (1.0 - 1e-9) } else { h };
            if h < hours {
                hours = h;
                limit = Some(what);
            }
        }
        if hours <= MIN_HOURS {
            return Ok(Err(limit.unwrap_or(CellLimit::Quicklime).reason()));
        }
        let power = pool.plan(cell, kw, hours)?;
        if power.hours + 1e-9 < hours {
            hours = power.hours;
            limit = Some(CellLimit::Power);
        }
        if hours <= MIN_HOURS {
            return Ok(Err(WorksReason::NoPower));
        }

        // The engines' and the pan's fuel and the day's funds: the longest
        // part of the hours that they cover.
        let mut fuels = BTreeMap::new();
        let first = self.cell_day_needs(
            &bank,
            hours,
            pool,
            at.road,
            at.region,
            at.available,
            &mut fuels,
        )?;
        let needs = match first {
            Ok(needs) => needs,
            Err(mut short) => {
                let (mut low, mut high) = (0.0, hours);
                let mut best = None;
                for _ in 0..40 {
                    let mid = 0.5 * (low + high);
                    if mid <= MIN_HOURS {
                        break;
                    }
                    match self.cell_day_needs(
                        &bank,
                        mid,
                        pool,
                        at.road,
                        at.region,
                        at.available,
                        &mut fuels,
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
                        hours = low;
                        limit = Some(short);
                        needs
                    }
                    None => return Ok(Err(short.reason())),
                }
            }
        };
        if hours >= 24.0 - 1e-6 {
            limit = None;
        }
        let faradays = faradays_per_hour * hours;
        let t = &plan.template;
        let p = &t.per_faraday;

        // Salt and quicklime.
        let salt = self
            .take_product_depot(
                super::soap::SALT_CARGO,
                super::soap::salt_lot,
                &needs.salt,
                1.0,
            )?
            .ok_or_else(|| error("electrolysis salt"))?;
        self.works_account.inputs.add_lot(&salt)?;
        let salt_kg = lot_kg(&salt)?;
        let nacl_mol = plan.salt_mol * faradays;
        let (_, salt_waste) = remove_chemical(
            &salt,
            |c| match c {
                Component::Chemical { formula, mol, .. } if formula == "NaCl" => *mol,
                _ => 0.0,
            },
            nacl_mol,
        );
        self.release_waste(works, "brine-impurities", salt_waste, day)?;
        let ca = plan.lime_ca_mol * faradays;
        let mut lime = LimeCharge::default();
        let mut slaked_kg = 0.0;
        if needs.slaked.kg > 0.0 {
            let lot = self
                .store_take_parts(SLAKED_LIME_ITEM, &needs.slaked.parts)?
                .ok_or_else(|| error("electrolysis slaked lime"))?;
            slaked_kg = lot_kg(&lot)?;
            lime = LimeCharge::from_lot(&lot, elements()?).map_err(error)?;
        }
        let ca_to_slake = (ca - lime.calcium_hydroxide_mol).max(0.0);
        let mut quicklime_kg = 0.0;
        let mut slaking_water_mol = 0.0;
        if needs.quicklime.kg > 0.0 {
            let lot = self
                .store_take_parts(QUICKLIME, &needs.quicklime.parts)?
                .ok_or_else(|| error("electrolysis quicklime"))?;
            quicklime_kg = lot_kg(&lot)?;
            let (used, rest) = remove_chemical(&lot, cao_of, ca_to_slake);
            let fresh = slaked_charge(used)?;
            lime.calcium_hydroxide_mol += fresh.calcium_hydroxide_mol;
            lime.water_mol += fresh.water_mol;
            slaking_water_mol = used + fresh.water_mol;
            self.release_waste(works, "slaking-grit", rest, day)?;
        }

        // River water: the brine's and the slaking water; the rest of the
        // parcel (its dissolved matter) goes back.
        let used_water_kg = (plan.brine_water_mol * faradays + slaking_water_mol) * molar("H2O")?;
        let liters = used_water_kg.ceil().max(1.0) as u64;
        let parcel = self.environment.extract_water(node, liters)?;
        self.works_account.inputs.add_stock(&parcel)?;
        let used_ug = ((used_water_kg * 1e9).round() as u128).min(parcel.water_mass().0);
        let mut back = parcel;
        let used = Stock::new([(Chemical::new("H2O", Phase::Liquid)?, Micrograms(used_ug))])?;
        super::super::subtract(&mut back, &used)?;
        self.emit_water(works, node, "brine-water-return", back, day, emissions)?;

        // The power houses.
        for (part, fuel_kg) in &needs.power_parts {
            self.run_supply(pool, part, *fuel_kg, at.road, at.region)?;
        }
        let mut pan_coal_taken_kg = 0.0;
        if needs.pan_coal_kg > 0.0 {
            let take =
                self.fuel_take(KilnFuel::Coal, needs.pan_coal_kg, at.road, at.region, pos)?;
            let coal = self.take_fuel(&take)?.ok_or_else(|| error("pan coal"))?;
            pan_coal_taken_kg = lot_kg(&coal)?;
            self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;
        }
        pool.use_exhaust(cell, needs.exhaust_used_j)?;

        // The cells. HP1d: with an ammonia works in the cell the cathode gas
        // waits for it (what it leaves goes to the air at the day's end).
        if self.ammonia_in_cell(at.region, pos)? {
            hydrogen.supplies.push(super::ammonia::HydrogenSupply {
                cell,
                works: works.clone(),
                hydrogen_mol: p.h2 * faradays,
                steam_mol: p.cathode_steam * faradays,
                cell_k: t.temperature_k,
            });
        } else {
            self.emit_flue(
                works,
                "cell-hydrogen",
                [
                    vec![(
                        Chemical::new("H2", Phase::Gas)?,
                        p.h2 * faradays * molar("H2")?,
                    )],
                    steam_flue(p.cathode_steam * faradays * molar("H2O")?)?,
                ]
                .concat(),
                day,
                emissions,
            )?;
        }
        let purge = Liquor {
            water_mol: 0.0,
            na_mol: (p.chlorate_purge + p.caustic_purge) * faradays,
            cl_mol: p.acid_purge * faradays,
            oh_mol: p.caustic_purge * faradays,
            h_mol: p.acid_purge * faradays,
            chlorate_mol: p.chlorate_purge * faradays,
            salt_solid_mol: 0.0,
        };
        self.release_waste(
            works,
            "anolyte-purge",
            purge.lot(
                chemifacta_core::electro::chlor_alkali::ANOLYTE,
                "chlor-alkali",
                &Sludge::default(),
            ),
            day,
        )?;
        let sludge = Sludge {
            carbon_mol: p.sludge_carbon * faradays,
            magnetite_mol: p.sludge_magnetite * faradays,
        };
        self.release_waste(
            works,
            "anode-sludge",
            Liquor::default().lot(
                chemifacta_core::electro::chlor_alkali::ANOLYTE,
                "chlor-alkali",
                &sludge,
            ),
            day,
        )?;
        let (_, anodes) = remove_chemical(
            &state.anodes,
            |c| match c {
                Component::Chemical { mol, .. } => *mol,
                _ => 0.0,
            },
            p.anode_used * faradays,
        );
        let scaled = |l: &Liquor| Liquor {
            water_mol: l.water_mol * faradays,
            na_mol: l.na_mol * faradays,
            cl_mol: l.cl_mol * faradays,
            oh_mol: l.oh_mol * faradays,
            h_mol: l.h_mol * faradays,
            chlorate_mol: l.chlorate_mol * faradays,
            salt_solid_mol: l.salt_solid_mol * faradays,
        };
        let (item, product) = match &plan.pan {
            Some(split) => {
                self.emit_flue(
                    works,
                    "pan-vapour",
                    steam_flue(split.evaporated_water_mol * faradays * molar("H2O")?)?,
                    day,
                    emissions,
                )?;
                (
                    CAUSTIC_SODA,
                    scaled(&split.product).lot(
                        CAUSTIC_SODA_MATERIAL,
                        "chlor-alkali",
                        &Sludge::default(),
                    ),
                )
            }
            None => (
                CAUSTIC_LIQUOR,
                scaled(&p.product).lot(CATHOLYTE, "chlor-alkali", &Sludge::default()),
            ),
        };
        let product_kg = lot_kg(&product)?;
        self.store_add_at(item, product, Some(pos))?;

        // The chamber.
        let result = bleach::absorb(
            &lime.lot(SLAKED_LIME, "chlor-alkali"),
            &anode_gas(t, faradays),
            chamber_settings()?,
            elements()?,
        )
        .map_err(error)?;
        self.emit_flue(
            works,
            "chamber-off-gas",
            lot_flue(&result.off_gas)?,
            day,
            emissions,
        )?;
        let bleach_kg = result.report.product_kg;
        self.store_add_at(BLEACHING_POWDER, result.product, Some(pos))?;

        let naoh_kg = p.product.oh_mol * faradays * molar("NaOH")?;
        if let Some(st) = works.chlor_alkali.as_mut() {
            st.anodes = anodes;
            st.anode_charge_left_c = (st.anode_charge_left_c - current * 3600.0 * hours).max(0.0);
        }
        let record = ChlorAlkaliRecord {
            hours,
            naoh_kg,
            product_kg,
            finish: input.finish,
            bleach_kg,
            bleach_available_fraction: result.report.available_chlorine_mass_fraction,
            chlorine_kg: result.report.chlorine_taken_mol * molar("Cl2")?,
            salt_kg,
            quicklime_kg,
            slaked_lime_kg: slaked_kg,
            dc_kwh: kw * hours,
            current_efficiency: t.current_efficiency,
            pan_coal_kg: pan_coal_taken_kg,
            pan_exhaust_gj: needs.exhaust_used_j / 1e9,
            water_t: liters as f64 / 1000.0,
            limit,
        };
        let freight = charge_value(needs.freight)?;
        Ok(Ok((
            WorksRecord {
                day,
                input_kg: salt_kg,
                outputs_kg: [
                    (item.to_owned(), product_kg),
                    (BLEACHING_POWDER.to_owned(), bleach_kg),
                ]
                .into_iter()
                .collect(),
                chlor_alkali: Some(record),
                ..WorksRecord::empty(day)
            },
            freight,
        )))
    }

    /// A waste lot on the land at the works.
    pub(super) fn release_waste(
        &mut self,
        works: &Works,
        port: &str,
        lot: Lot,
        day: u64,
    ) -> Result<()> {
        if lot.components.is_empty() || lot_kg(&lot)? <= 0.0 {
            return Ok(());
        }
        self.release_lot(works.id, port, ReleaseTo::Land, works.position, lot, day)
    }

    /// 「さらし粉の室を付ける」: fit the chamber (its cost is booked now).
    pub fn add_bleach_chamber(
        &mut self,
        id: u64,
        floor_m2: u32,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let settings = ChlorAlkaliSettings::bundled()?;
        if floor_m2 == 0 || floor_m2 > settings.chamber.maximum_floor_m2 {
            return Err(refusal(WorksRefusal::InvalidChamber));
        }
        let mut next = self.clone();
        let works = next.works_mut(id)?;
        let state = works
            .chlor_alkali
            .as_mut()
            .filter(|s| s.chamber_floor_m2.is_none())
            .ok_or_else(|| refusal(WorksRefusal::InvalidChlorAlkali))?;
        state.chamber_floor_m2 = Some(floor_m2);
        let cells = state.input.cells;
        let cost = settings.chamber_silver(floor_m2);
        works.crew_count = settings.crew(cells, Some(floor_m2));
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

    /// 「陽極を取り替える」: the old anodes go to waste, new ones are bought.
    pub fn replace_anodes(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let settings = ChlorAlkaliSettings::bundled()?;
        let mut next = self.clone();
        let day = next.day;
        let works = next.works_mut(id)?;
        let state = works
            .chlor_alkali
            .as_ref()
            .ok_or_else(|| refusal(WorksRefusal::InvalidChlorAlkali))?;
        let input = state.input;
        if state.anode_charge_left_c >= settings.anode_life_c(input.anode)? {
            return Err(refusal(WorksRefusal::AnodesNew));
        }
        let old = state.anodes.clone();
        let (anodes, charge) = new_anodes(input)?;
        let works_copy = works.clone();
        if let Some(st) = works.chlor_alkali.as_mut() {
            st.anodes = anodes.clone();
            st.anode_charge_left_c = charge;
        }
        works.reason = None;
        next.works_account.inputs.add_lot(&anodes)?;
        next.release_waste(&works_copy, "spent-anodes", old, day)?;
        let cost = settings.anode_replacement_silver(input);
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

    /// The draw-off strength and finishing (from the next day).
    pub fn set_chlor_alkali(
        &mut self,
        id: u64,
        draw_centimol_per_l: u32,
        finish: CausticFinish,
    ) -> Result<()> {
        let works = self.works_mut(id)?;
        let state = works
            .chlor_alkali
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidChlorAlkali))?;
        let input = checked_chlor_alkali(ChlorAlkaliInput {
            draw_centimol_per_l,
            finish,
            ..state.input
        })?;
        state.input = input;
        Ok(())
    }
}

/// New anodes for a bank of cells, and the charge each cell's last.
pub(super) fn new_anodes(input: ChlorAlkaliInput) -> Result<(Lot, f64)> {
    let settings = ChlorAlkaliSettings::bundled()?;
    let kg = f64::from(input.cells) * settings.anode_kg_per_cell(input.anode);
    let lot = match input.anode {
        AnodeMaterial::Carbon => chemifacta_core::electro::chlor_alkali::lots::carbon_anode(kg),
        AnodeMaterial::Magnetite => {
            chemifacta_core::electro::chlor_alkali::lots::magnetite_anode(kg)
        }
    }
    .map_err(error)?;
    Ok((lot, settings.anode_life_c(input.anode)?))
}
