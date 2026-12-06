//! MET2b-3 (docs/process/MET2b-3.md): the dry copper smelter (銅の製錬所
//! （乾式）). Each working day it roasts the day's chalcopyrite ore from the
//! warehouse, smelts the calcine to a matte in the reverberatory furnace with
//! its fluxes, and blows the matte to blister copper in the converter, in the
//! operating-value model of the core (`chemifacta_core::metallurgy::
//! copper_sulfide`).
//!
//! - **Fluxes**: the iron flux (the warehouse's iron ore), the silica flux
//!   (river sand) and limestone are *calculated* each day from the analysed
//!   compositions of the charge (`matte_flux_plan`, `converter_silica_plan`),
//!   like the lead blast furnace's; nothing is smelted when a component was
//!   not analysed, when no ratio brings the slag into the printed ranges, or
//!   when the charge would make a slag or a matte outside them.
//! - **The converter's first-stage slag** goes back to the reverberatory
//!   furnace: it is held in the works' state overnight and charged with the
//!   next day's calcine (the lot is in the works' element account until
//!   then). The reverberatory furnace's slag goes to land.
//! - **Fuel**: coal from the warehouse at the printed ratios (the roast by
//!   the ore's sulfur, the furnace by its charge). The coal's carbon, hydrogen
//!   and sulfur burn completely (CO2, H2O, SO2), its ash goes to land.
//! - **The gases**: the SO2 share of each gas is the mole balance of the day
//!   (`copper_smelter::{roaster_gas, converter_gas, furnace_gas}`). The
//!   roaster's and the converter's gas, when set to be sent and holding at
//!   least the lead chamber's floor, go to the gas-fed lead chambers on the
//!   same cell; the part a chamber cannot take, and every other gas, goes to
//!   the air. The reverberatory furnace's gas is never sent.
//!
//! The day's air is derived from the element balance (only oxygen and
//! nitrogen may come from the air; any other element that does not close is
//! an error). No heat is evaluated for the smelting and the converter.

use super::*;
use chemifacta_core::metallurgy::{
    copper_smelter::{
        GasStream, converter_gas, finished_blister, furnace_gas, roast_coal_kg_per_kg_ore,
        roaster_gas,
    },
    copper_sulfide::{
        self as cu, CopperThermo, FluxError, MatteSettings, RoastSettings, Values as CuValues,
    },
    lot::species_molar_mass_formula,
};
use kilns::ash_record;
use power_house::terrain_cell;
use std::sync::OnceLock;

/// The works' provisional settings (data/economy/works.toml `[copper_smelter]`):
/// the roast and the matte holds, inside the core model's ranges.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopperSmelterSettings {
    pub roast_k: f64,
    /// The roast's air ratios, richest first; the works takes the first whose
    /// charge the slag calculation can bring into the printed ranges.
    pub roast_air_ratios: Vec<f64>,
    pub roast_hold_s: f64,
    pub matte_hold_s: f64,
}

/// MET2b-3.1: how the roast's air ratio is set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoastAir {
    /// The richest roast of the settings' list the slag calculation can bring
    /// into the printed ranges (the MET2b-3 rule).
    #[default]
    Richest,
    /// The player's air ratio (inside the roast's validity range); the day
    /// smelts only when the slag is within the printed ranges at it.
    Fixed(f64),
}

impl CopperSmelterSettings {
    pub fn roast(&self) -> RoastSettings {
        RoastSettings {
            temperature_k: self.roast_k,
            air_ratio: self.roast_air_ratios.first().copied().unwrap_or(0.0),
            hold_s: self.roast_hold_s,
        }
    }
    /// These settings with the roast at the one air ratio `air`.
    pub fn at_air(&self, air: f64) -> Self {
        Self {
            roast_air_ratios: vec![air],
            ..self.clone()
        }
    }
    pub fn matte(&self) -> MatteSettings {
        MatteSettings {
            hold_s: self.matte_hold_s,
        }
    }
    pub(super) fn validate(&self) -> Result<()> {
        let v = cu_values()?;
        ensure(
            !self.roast_air_ratios.is_empty(),
            "copper smelter roast air ratios",
        )?;
        for &air in &self.roast_air_ratios {
            self.at_air(air)
                .roast()
                .validate(v)
                .map_err(|_| error("invalid copper smelter settings"))?;
        }
        self.matte()
            .seconds(v)
            .map(|_| ())
            .map_err(|_| error("invalid copper smelter settings"))
    }
}

fn cu_values() -> Result<&'static CuValues> {
    static V: OnceLock<std::result::Result<CuValues, String>> = OnceLock::new();
    V.get_or_init(|| CuValues::bundled().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

fn cu_thermo() -> Result<&'static CopperThermo> {
    static T: OnceLock<std::result::Result<CopperThermo, String>> = OnceLock::new();
    T.get_or_init(|| CopperThermo::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

/// Which of the smelter's gases are sent to the lead chambers of the cell
/// (the reverberatory furnace's never is).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GasRoute {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub roaster: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub converter: bool,
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// The works' settings and what it holds overnight.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopperSmelterState {
    #[serde(default, skip_serializing_if = "is_default")]
    pub gas_route: GasRoute,
    /// MET2b-3.1: the iron flux (the warehouse's iron ore, or the kept
    /// pyrites cinder of the lead chambers).
    #[serde(default, skip_serializing_if = "is_default")]
    pub iron_flux: IronFlux,
    /// MET2b-3.1: the roast's air ratio.
    #[serde(default, skip_serializing_if = "is_default")]
    pub roast_air: RoastAir,
    /// The converter's first-stage slag of the last day, charged to the
    /// reverberatory furnace the next working day (in the element account).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carried_slag: Option<Lot>,
    /// The slag of the last charge examined (made, or refused as out of the
    /// printed ranges).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub last_slag: Vec<LeadSlagCheck>,
}

/// What a smelter did with one of its gases on its last day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GasFate {
    /// Not set to be sent (or the reverberatory furnace's).
    ToAir,
    /// Set to be sent but under the chamber's floor of 4 % SO2.
    TooLean,
    /// Set to be sent but no gas-fed lead chamber stands on the cell.
    NoChamber,
    /// Sent (the part the chambers could not take went to the air).
    Sent,
}

/// What a copper smelter made on its last working day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopperSmelterRecord {
    /// MET2b-3.1: the iron flux the day charged.
    #[serde(default, skip_serializing_if = "is_default")]
    pub iron_flux_kind: IronFlux,
    /// The roast's air ratio of the day (the richest the slag calculation allowed).
    pub roast_air_ratio: f64,
    pub ore_kg: f64,
    pub copper_in_kg: f64,
    pub silver_in_kg: f64,
    /// Fluxes and coal charged, kg.
    pub iron_flux_kg: f64,
    pub silica_kg: f64,
    pub converter_silica_kg: f64,
    pub limestone_kg: f64,
    pub roast_coal_kg: f64,
    pub furnace_coal_kg: f64,
    /// The converter's slag of the day before, charged today, kg.
    pub returned_slag_kg: f64,
    /// The flux ratios of the day, kg per kg of the calcine and the returned slag.
    pub iron_flux_kg_per_kg_calcine: f64,
    pub silica_kg_per_kg_calcine: f64,
    pub limestone_kg_per_kg_calcine: f64,
    pub matte_kg: f64,
    pub matte_grade: f64,
    pub blister_kg: f64,
    pub copper_in_blister_kg: f64,
    pub silver_in_blister_kg: f64,
    /// Copper in the blister over the copper of the ore (the rest is in the
    /// slag, which goes to land, and the converter slag held for tomorrow).
    pub copper_recovery: f64,
    /// The reverberatory slag to land and the converter slag held, kg.
    pub furnace_slag_kg: f64,
    pub converter_slag_kg: f64,
    /// The slag against the printed ranges (all within on a day that smelts).
    pub slag_checks: Vec<LeadSlagCheck>,
    /// The SO2 share (mole fraction) of each gas.
    pub roaster_so2_fraction: f64,
    pub converter_so2_fraction: f64,
    pub furnace_so2_fraction: f64,
    /// SO2 made in all, sent to the chambers and to the air (the coal's
    /// included), kg.
    pub so2_kg: f64,
    pub so2_sent_kg: f64,
    pub so2_air_kg: f64,
    pub roaster_gas: GasFate,
    pub converter_gas: GasFate,
    /// The lead chambers that took gas, by factory id.
    pub chambers: Vec<u64>,
}

/// The inputs of the day's chain (roast, matte smelting, converter) as lots.
struct ChainIn<'a> {
    ore: &'a Lot,
    returned: Option<&'a Lot>,
    iron: &'a Lot,
    silica_matte: &'a Lot,
    limestone: &'a Lot,
    silica_converter: &'a Lot,
}

/// The day's chain outputs.
struct Chain {
    roast: cu::RoastResult,
    charge: Lot,
    matte: cu::MatteResult,
    converter: cu::ConverterResult,
    blister: Lot,
    finish_so2_mol: f64,
}

/// The converter's slag as a charge of the calcine's material (it joins the
/// calcine in the furnace; its components are kept).
fn as_material_of(slag: &Lot, calcine: &Lot) -> Lot {
    let mut lot = slag.clone();
    lot.material = calcine.material.clone();
    lot
}

fn empty_lot(origin: &str) -> Lot {
    Lot::new("material.none", origin, Vec::new())
}

/// The refusal of a stage as the reason a day cannot smelt.
fn chain_refusal(err: chemifacta_core::metallurgy::Error) -> WorksReason {
    match err {
        chemifacta_core::metallurgy::Error::Range(k) if k == cu::REFUSAL_SLAG_RANGE => {
            WorksReason::SlagOutOfRange
        }
        _ => WorksReason::FurnaceOutOfRange,
    }
}

/// The roast the day chose: its settings, the floor of the flux draws, the
/// flux amounts wanted (kg), the ratios (kg per kg of the charge) and the
/// air ratio.
type ChosenRoast = (
    CopperSmelterSettings,
    f64,
    (f64, f64, f64),
    (f64, f64, f64),
    f64,
);

/// The roast and the matte smelting on lots (the returned slag joins the
/// calcine): (the roast, the charge of the furnace, the matte smelting).
fn run_matte(
    i: &ChainIn<'_>,
    s: &CopperSmelterSettings,
    e: &ElementTable,
) -> std::result::Result<(cu::RoastResult, Lot, cu::MatteResult), WorksReason> {
    let v = cu_values().map_err(|_| WorksReason::FurnaceOutOfRange)?;
    let t = cu_thermo().map_err(|_| WorksReason::FurnaceOutOfRange)?;
    let roast = cu::roast(i.ore, &s.roast(), t, v, e).map_err(chain_refusal)?;
    let charge = match i.returned {
        Some(slag) => roast
            .calcine
            .merged(&as_material_of(slag, &roast.calcine))
            .map_err(|_| WorksReason::FurnaceOutOfRange)?,
        None => roast.calcine.clone(),
    };
    let matte = cu::matte_smelt(
        &charge,
        &[i.iron, i.silica_matte, i.limestone],
        &s.matte(),
        v,
        e,
    )
    .map_err(chain_refusal)?;
    Ok((roast, charge, matte))
}

/// Run the three stages on lots; the reasons a day cannot smelt.
fn run_chain(
    i: &ChainIn<'_>,
    s: &CopperSmelterSettings,
    e: &ElementTable,
) -> std::result::Result<Chain, WorksReason> {
    let v = cu_values().map_err(|_| WorksReason::FurnaceOutOfRange)?;
    let (roast, charge, matte) = run_matte(i, s, e)?;
    let converter =
        cu::convert(&matte.matte, &[i.silica_converter], v, e).map_err(chain_refusal)?;
    let (blister, finish_so2_mol) = finished_blister(&converter, e).map_err(chain_refusal)?;
    Ok(Chain {
        roast,
        charge,
        matte,
        converter,
        blister,
        finish_so2_mol,
    })
}

fn slag_note(checks: &[cu::SlagCheck]) -> Vec<LeadSlagCheck> {
    checks
        .iter()
        .map(|c| LeadSlagCheck {
            oxide: c.oxide.to_owned(),
            fraction: c.fraction,
            min: c.min,
            max: c.max,
            within: c.within,
        })
        .collect()
}

/// The coal's combustion: (the flue gas incl. the air's nitrogen and any
/// excess oxygen, mol; mol O2 of air it takes).
fn coal_gas(lot: &Lot) -> Result<(BTreeMap<String, f64>, f64)> {
    let mol = lot_elements(&without_ash(lot))?;
    let get = |e: &str| mol.get(e).copied().unwrap_or(0.0).max(0.0);
    ensure(
        mol.keys()
            .all(|e| matches!(e.as_str(), "C" | "H" | "O" | "N" | "S")),
        "coal burning of an element other than C, H, O, N, S",
    )?;
    let (c, h, o, n, s) = (get("C"), get("H"), get("O"), get("N"), get("S"));
    let need = c + h / 4.0 + s - o / 2.0;
    let (air_o2, excess) = if need >= 0.0 {
        (need, 0.0)
    } else {
        (0.0, -need)
    };
    let mut gas = BTreeMap::new();
    for (f, m) in [
        ("CO2", c),
        ("H2O", h / 2.0),
        ("SO2", s),
        (
            "N2",
            n / 2.0 + air_o2 * (1.0 - AIR_OXYGEN_FRACTION) / AIR_OXYGEN_FRACTION,
        ),
        ("O2", excess),
    ] {
        if m > 0.0 {
            gas.insert(f.to_owned(), m);
        }
    }
    Ok((gas, air_o2))
}

fn add_gas(into: &mut BTreeMap<String, f64>, gas: &BTreeMap<String, f64>, share: f64) {
    for (f, m) in gas {
        if *m > 0.0 {
            *into.entry(f.clone()).or_default() += m * share;
        }
    }
}

fn gas_elements(
    gas: &BTreeMap<String, f64>,
    e: &ElementTable,
    into: &mut BTreeMap<String, f64>,
) -> Result<()> {
    for (formula, mol) in gas {
        let f = Formula::parse(formula, e).map_err(error)?;
        for (el, a) in f.composition() {
            *into.entry(el.clone()).or_default() += f64::from(*a) * mol;
        }
    }
    Ok(())
}

/// A lead chamber that can take gas on this cell today.
struct Chamber {
    id: u64,
    feed: usize,
    /// kg of sulfur of the chamber's daily lot, and held now.
    daily_kg: f64,
    held_kg: f64,
    /// The SO2 share of the burner gas the chamber is designed for.
    design_fraction: f64,
    chemical: Chemical,
    /// The gas volume (mol) left today.
    volume_left_mol: f64,
}

/// The gas the chambers took: by chamber index, µg of sulfur.
#[derive(Default)]
struct Sent {
    ug: Vec<u128>,
}

impl RegionalIndustry {
    /// The gas-fed lead chambers on the cell of `position`, by id.
    fn gas_chambers(&self, region: &Region, position: Position) -> Result<Vec<Chamber>> {
        let cell = terrain_cell(region, position)?;
        let s_kg = species_molar_mass_formula("S", elements()?).map_err(error)?;
        let v = cu_values()?;
        let mut out = Vec::new();
        for f in self.factories.values() {
            let Some(design) = f.lead_chamber.as_ref() else {
                continue;
            };
            if !f.gas_fed || !f.enabled || f.damaged.is_some() {
                continue;
            }
            if terrain_cell(region, f.position)? != cell {
                continue;
            }
            let Some(index) = f
                .feeds
                .iter()
                .position(|d| d.material == chemifacta_industry::Material::Sulfur)
            else {
                continue;
            };
            let feed = &f.feeds[index];
            let [(chemical, _)] = feed.daily_stock.items_slice() else {
                continue;
            };
            let daily_kg = mass(&feed.daily_stock)? as f64 / 1e9;
            let r = design.conditions.air_ratio;
            let n2 = (1.0 - v.gas.air_oxygen_mole_fraction) / v.gas.air_oxygen_mole_fraction;
            let design_fraction = 1.0 / (1.0 + (r - 1.0) + n2 * r);
            out.push(Chamber {
                id: f.id,
                feed: index,
                daily_kg,
                held_kg: mass(&feed.stock)? as f64 / 1e9,
                design_fraction,
                chemical: chemical.clone(),
                volume_left_mol: daily_kg / s_kg / design_fraction,
            });
        }
        Ok(out)
    }

    /// The sulfur a day (kg) the lead chambers of the cell of `position` that
    /// burn sulfur could take from a smelter's gas instead of buying it (the
    /// location comparison's measure of a nearby acid works; chambers not yet
    /// set to take gas count, as the player can set them).
    pub fn acid_works_sulfur_kg_per_day(&self, region: &Region, position: Position) -> Result<f64> {
        let cell = terrain_cell(region, position)?;
        let mut kg = 0.0;
        for f in self.factories.values() {
            if f.lead_chamber.is_none() || !f.enabled || f.damaged.is_some() {
                continue;
            }
            if terrain_cell(region, f.position)? != cell {
                continue;
            }
            let Some(feed) = f
                .feeds
                .iter()
                .find(|d| d.material == chemifacta_industry::Material::Sulfur)
            else {
                continue;
            };
            if feed.daily_stock.items_slice().len() != 1 {
                continue;
            }
            kg += mass(&feed.daily_stock)? as f64 / 1e9;
        }
        Ok(kg)
    }

    /// Whether a gas-fed lead chamber stands on the cell of `position`.
    pub fn has_gas_chamber(&self, region: &Region, position: Position) -> Result<bool> {
        Ok(!self.gas_chambers(region, position)?.is_empty())
    }

    /// Chalcopyrite ore in the region (the day can start).
    pub(super) fn copper_smelter_ready(&self) -> Result<std::result::Result<(), WorksReason>> {
        if self.furnace_lots(ORE_CHALCOPYRITE).is_empty() {
            return Ok(Err(WorksReason::NoOre));
        }
        Ok(Ok(()))
    }

    /// One working day of a copper smelter (see the module notes).
    pub(super) fn copper_smelter_day(
        &mut self,
        settings: &WorksSettings,
        works: &mut Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        mut at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let v = cu_values()?;
        let pos = works.position;
        let state = works.copper_smelter.clone().unwrap_or_default();
        let rate_kg = works.grams_per_day as f64 / 1000.0;
        let none = empty_lot("none");

        let ore = self.draw(ORE_CHALCOPYRITE, rate_kg, at.road, at.region, pos)?;
        let Some(ore_lot) = ore.lot.clone() else {
            return Ok(Err(WorksReason::NoOre));
        };
        let ore_kg = lot_kg(&ore_lot)?;
        if ore_kg <= 0.0 {
            return Ok(Err(WorksReason::NoOre));
        }
        // The ore as analysed: the flux plan reads nothing else.
        let Some(ore_an) = self.analysed_draw(&ore, at.region)? else {
            return Ok(Err(WorksReason::FluxNotAnalysed));
        };
        let refuse_note = |works: &mut Works, note: Vec<LeadSlagCheck>| {
            if let Some(st) = works.copper_smelter.as_mut()
                && !note.is_empty()
            {
                st.last_slag = note;
            }
        };
        // The returned slag joins the calcine (the analysed charge counts it
        // as it was made: its composition is the model's own).
        let returned = state.carried_slag.as_ref();
        let merge_in = |calcine: &Lot| -> Result<Lot> {
            match returned {
                Some(r) => calcine.merged(&as_material_of(r, calcine)).map_err(error),
                None => Ok(calcine.clone()),
            }
        };
        // The roast's air: the richest roast of the list (the most SO2 for the
        // chambers) whose charge the slag calculation can bring into the printed
        // ranges; a leaner roast leaves more iron and sulfur for the matte.
        let airs = match state.roast_air {
            RoastAir::Richest => settings.copper_smelter.roast_air_ratios.clone(),
            RoastAir::Fixed(a) => vec![a],
        };
        let mut chosen: Option<ChosenRoast> = None;
        'airs: for (k, &air) in airs.iter().enumerate() {
            let last = k + 1 == airs.len();
            let s = &settings.copper_smelter.at_air(air);
            let roast_an = match cu::roast(&ore_an, &s.roast(), cu_thermo()?, v, e) {
                Ok(r) => r,
                Err(_) if !last => continue 'airs,
                Err(_) => return Ok(Err(WorksReason::FurnaceOutOfRange)),
            };
            let roast_real = match cu::roast(&ore_lot, &s.roast(), cu_thermo()?, v, e) {
                Ok(r) => r,
                Err(_) if !last => continue 'airs,
                Err(_) => return Ok(Err(WorksReason::FurnaceOutOfRange)),
            };
            let charge_an = merge_in(&roast_an.calcine)?;
            let charge_real_kg = lot_kg(&merge_in(&roast_real.calcine)?)?;
            // The flux ratios: the slag calculation on the analysed compositions
            // of the lots the day would draw, repeated until the lots the amounts
            // bring are the lots the calculation used.
            let floor = charge_real_kg * 0.05;
            let mut want = (charge_real_kg, charge_real_kg, charge_real_kg);
            let mut ratios = (0.0, 0.0, 0.0);
            for _ in 0..4 {
                let iron =
                    self.lead_iron_source(state.iron_flux, want.0.max(floor), &mut at, pos)?;
                let sand = self.draw(SAND_MATERIAL, want.1.max(floor), at.road, at.region, pos)?;
                let lime = self.draw(
                    LIMESTONE_MATERIAL,
                    want.2.max(floor),
                    at.road,
                    at.region,
                    pos,
                )?;
                if iron.lot.is_none() {
                    return Ok(Err(WorksReason::NoIronFlux));
                }
                if sand.lot.is_none() {
                    return Ok(Err(WorksReason::NoSand));
                }
                if lime.lot.is_none() {
                    return Ok(Err(WorksReason::NoLimestone));
                }
                let iron_an = match state.iron_flux {
                    IronFlux::Cinder => iron.lot.clone(),
                    IronFlux::IronOre => match &iron.ore {
                        Some(d) => self.analysed_draw(d, at.region)?,
                        None => None,
                    },
                };
                let sand_an = self.analysed_draw(&sand, at.region)?;
                let lime_an = self.analysed_draw(&lime, at.region)?;
                match cu::matte_flux_plan(
                    Some(&charge_an),
                    iron_an.as_ref(),
                    sand_an.as_ref(),
                    lime_an.as_ref(),
                    v,
                    e,
                ) {
                    Ok(plan) => {
                        ratios = (
                            plan.iron_flux_kg_per_kg_calcine,
                            plan.silica_kg_per_kg_calcine,
                            plan.limestone_kg_per_kg_calcine,
                        );
                        // An amount under a milligram is no charge (the warehouse
                        // draws whole micrograms).
                        let clean = |kg: f64| if kg < 1e-6 { 0.0 } else { kg };
                        let next = (
                            clean(charge_real_kg * ratios.0),
                            clean(charge_real_kg * ratios.1),
                            clean(charge_real_kg * ratios.2),
                        );
                        let settled = (next.0 - want.0).abs() <= 1e-9 * (1.0 + next.0)
                            && (next.1 - want.1).abs() <= 1e-9 * (1.0 + next.1)
                            && (next.2 - want.2).abs() <= 1e-9 * (1.0 + next.2);
                        want = next;
                        if settled {
                            break;
                        }
                    }
                    Err(FluxError::NotAnalysed(_)) => {
                        return Ok(Err(WorksReason::FluxNotAnalysed));
                    }
                    Err(FluxError::OutOfReach(_)) if !last => continue 'airs,
                    Err(FluxError::Model(_)) if !last => continue 'airs,
                    Err(FluxError::OutOfReach(nearest)) => {
                        refuse_note(works, slag_note(&nearest.slag_checks));
                        return Ok(Err(WorksReason::FluxOutOfReach));
                    }
                    Err(FluxError::Model(_)) => {
                        return Ok(Err(WorksReason::FurnaceOutOfRange));
                    }
                }
            }
            chosen = Some((s.clone(), floor, want, ratios, air));
            break;
        }
        let Some((s_day, floor, want, ratios, roast_air_ratio)) = chosen else {
            return Ok(Err(WorksReason::FurnaceOutOfRange));
        };
        let s = &s_day;
        let iron = self.lead_iron_source(state.iron_flux, want.0, &mut at, pos)?;
        let lime = self.draw(LIMESTONE_MATERIAL, want.2, at.road, at.region, pos)?;
        if want.0 > 0.0 && (iron.lot.is_none() || iron.kg + 2e-6 < want.0 * (1.0 - 1e-9)) {
            return Ok(Err(WorksReason::NoIronFlux));
        }
        if want.2 > 0.0 && (lime.lot.is_none() || lime.kg + 2e-6 < want.2 * (1.0 - 1e-9)) {
            return Ok(Err(WorksReason::NoLimestone));
        }
        // The matte stage's sand, to find the matte the converter's silica
        // plan reads.
        let sand_m = self.draw(SAND_MATERIAL, want.1, at.road, at.region, pos)?;
        if want.1 > 0.0 && (sand_m.lot.is_none() || sand_m.kg + 2e-6 < want.1 * (1.0 - 1e-9)) {
            return Ok(Err(WorksReason::NoSand));
        }
        let iron_lot = iron.lot.clone().unwrap_or_else(|| none.clone());
        let lime_lot = lime.lot.clone().unwrap_or_else(|| none.clone());
        let sand_lot = sand_m.lot.clone().unwrap_or_else(|| none.clone());
        let first = match run_matte(
            &ChainIn {
                ore: &ore_lot,
                returned,
                iron: &iron_lot,
                silica_matte: &sand_lot,
                limestone: &lime_lot,
                silica_converter: &none,
            },
            s,
            e,
        ) {
            Ok((_, _, matte)) => matte,
            Err(r) => return Ok(Err(r)),
        };
        let matte_kg = lot_kg(&first.matte)?;
        // The converter's silica is read on the sand as drawn for the matte,
        // or (when the matte takes none) on a draw of the floor amount.
        let sand_an = if sand_m.lot.is_some() {
            self.analysed_draw(&sand_m, at.region)?
        } else {
            let probe = self.draw(SAND_MATERIAL, floor, at.road, at.region, pos)?;
            self.analysed_draw(&probe, at.region)?
        };
        let conv_ratio = match cu::converter_silica_plan(Some(&first.matte), sand_an.as_ref(), v, e)
        {
            Ok((ratio, _)) => ratio,
            Err(FluxError::NotAnalysed(_)) => return Ok(Err(WorksReason::FluxNotAnalysed)),
            Err(FluxError::OutOfReach(nearest)) => {
                refuse_note(works, slag_note(&nearest.slag_checks));
                return Ok(Err(WorksReason::FluxOutOfReach));
            }
            Err(FluxError::Model(_)) => return Ok(Err(WorksReason::FurnaceOutOfRange)),
        };
        let conv_sand_kg = if conv_ratio * matte_kg < 1e-6 {
            0.0
        } else {
            conv_ratio * matte_kg
        };
        let sand = self.draw(
            SAND_MATERIAL,
            want.1 + conv_sand_kg,
            at.road,
            at.region,
            pos,
        )?;
        let sand_total = want.1 + conv_sand_kg;
        if sand_total > 0.0 && (sand.lot.is_none() || sand.kg + 2e-6 < sand_total * (1.0 - 1e-9)) {
            return Ok(Err(WorksReason::NoSand));
        }
        let sand_all = sand.lot.clone().unwrap_or_else(|| none.clone());
        let share_m = if sand_total > 0.0 {
            want.1 / sand_total
        } else {
            1.0
        };
        let sand_m_lot = sand_all.scaled(share_m);
        let sand_c_lot = sand_all.scaled(1.0 - share_m);
        let chain = match run_chain(
            &ChainIn {
                ore: &ore_lot,
                returned,
                iron: &iron_lot,
                silica_matte: &sand_m_lot,
                limestone: &lime_lot,
                silica_converter: &sand_c_lot,
            },
            s,
            e,
        ) {
            Ok(c) => c,
            Err(r) => return Ok(Err(r)),
        };
        refuse_note(works, slag_note(&chain.matte.slag_checks));

        // The coal: the roast by the ore's sulfur, the furnace by its charge.
        let ore_s_fraction = {
            let sulfur = lot_elements(&ore_an)?.get("S").copied().unwrap_or(0.0)
                * species_molar_mass_formula("S", e).map_err(error)?;
            sulfur / lot_kg(&ore_an)?
        };
        let roast_coal_kg = roast_coal_kg_per_kg_ore(ore_s_fraction, &v.fuel) * ore_kg;
        let furnace_charge_kg =
            lot_kg(&chain.charge)? + lot_kg(&iron_lot)? + lot_kg(&lime_lot)? + lot_kg(&sand_m_lot)?;
        let furnace_coal_kg = v.fuel.furnace_coal_kg_per_kg_charge * furnace_charge_kg;
        let coal_kg = roast_coal_kg + furnace_coal_kg;
        let coal_draw = if coal_kg > 0.0 {
            let Some((_, reach)) = self.fuel_reach(KilnFuel::Coal, at.road, at.region, pos)? else {
                return Ok(Err(WorksReason::NoFuel));
            };
            if reach + 1e-9 < coal_kg {
                return Ok(Err(WorksReason::NoFuel));
            }
            Some(self.fuel_take(KilnFuel::Coal, coal_kg, at.road, at.region, pos)?)
        } else {
            None
        };
        let freight = charge_value(
            ore.freight(1.0)
                + iron.freight
                + lime.freight(1.0)
                + sand.freight(1.0)
                + coal_draw.as_ref().map_or(0.0, |d| d.freight()),
        )?;
        if freight > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }

        // ---- Everything is settled: take the lots. ----
        let ore_taken = self
            .take_draw(&ore, 1.0)?
            .ok_or_else(|| error("copper smelter ore"))?;
        let take_flux = |this: &mut Self, d: &Draw, what: &str| -> Result<Lot> {
            match &d.lot {
                Some(_) => this
                    .take_draw(d, 1.0)?
                    .ok_or_else(|| error(format!("copper smelter {what}"))),
                None => Ok(empty_lot("none")),
            }
        };
        let iron_taken = match (&iron.lot, &iron.ore) {
            (Some(_), Some(draw)) => self
                .take_draw(draw, 1.0)?
                .ok_or_else(|| error("copper smelter iron flux"))?,
            (Some(_), None) => self.issue_cinder_micrograms(iron.cinder_ug)?,
            (None, _) => empty_lot("none"),
        };
        let lime_taken = take_flux(self, &lime, "limestone")?;
        let sand_taken = take_flux(self, &sand, "silica flux")?;
        let coal_taken = match &coal_draw {
            Some(d) => Some(
                self.take_fuel(d)?
                    .ok_or_else(|| error("copper smelter coal"))?,
            ),
            None => None,
        };
        self.works_account.inputs.add_lot(&ore_taken)?;
        self.works_account.inputs.add_lot(&iron_taken)?;
        self.works_account.inputs.add_lot(&lime_taken)?;
        self.works_account.inputs.add_lot(&sand_taken)?;
        let sand_m_taken = sand_taken.scaled(share_m);
        let sand_c_taken = sand_taken.scaled(1.0 - share_m);
        let returned_taken = works
            .copper_smelter
            .as_mut()
            .and_then(|st| st.carried_slag.take());
        let chain = run_chain(
            &ChainIn {
                ore: &ore_taken,
                returned: returned_taken.as_ref(),
                iron: &iron_taken,
                silica_matte: &sand_m_taken,
                limestone: &lime_taken,
                silica_converter: &sand_c_taken,
            },
            s,
            e,
        )
        .map_err(|r| error(format!("copper smelter chain after the plan: {r:?}")))?;

        // ---- The gases. ----
        let roast_stream = roaster_gas(&chain.roast, &v.gas);
        let conv_stream = converter_gas(&chain.converter, chain.finish_so2_mol, &v.gas);
        // Coal: split by the ratio of the day (the roast's fuel burns in the
        // muffle, its gas leaves apart; the furnace's joins the furnace gas).
        let (mut roast_fuel_gas, mut furnace_fuel_gas) = (BTreeMap::new(), BTreeMap::new());
        let mut furnace_fuel_o2 = 0.0;
        let mut coal_ash: Option<Lot> = None;
        if let Some(coal) = &coal_taken {
            let (gas, o2) = coal_gas(coal)?;
            let r_share = roast_coal_kg / coal_kg;
            add_gas(&mut roast_fuel_gas, &gas, r_share);
            add_gas(&mut furnace_fuel_gas, &gas, 1.0 - r_share);
            furnace_fuel_o2 = o2 * (1.0 - r_share);
            coal_ash = Some(ash_of(coal, ash_record(KilnFuel::Coal)));
        }
        let furnace_stream = furnace_gas(
            &chain.matte.gas_mol,
            chain.matte.air_o2_mol,
            &furnace_fuel_gas,
            furnace_fuel_o2,
            &v.gas,
        );

        // Which chambers take which gas.
        let mut chambers = self.gas_chambers(at.region, pos)?;
        let route = state.gas_route;
        let s_kg_mol = species_molar_mass_formula("S", e).map_err(error)?;
        let floor = v.gas.chamber_so2_min_fraction;
        let mut sent = Sent {
            ug: vec![0; chambers.len()],
        };
        let mut fates = [GasFate::ToAir, GasFate::ToAir];
        let mut sent_by_stream = [0.0_f64; 2];
        let mut taken_by: Vec<u64> = Vec::new();
        for (n, (stream, wanted)) in [
            (&roast_stream, route.roaster),
            (&conv_stream, route.converter),
        ]
        .into_iter()
        .enumerate()
        {
            if !wanted {
                continue;
            }
            let c = stream.so2_fraction();
            if chambers.is_empty() {
                fates[n] = GasFate::NoChamber;
                continue;
            }
            if c < floor {
                fates[n] = GasFate::TooLean;
                continue;
            }
            let mut left_mol = stream.amount("SO2");
            for (k, ch) in chambers.iter_mut().enumerate() {
                if left_mol <= 0.0 {
                    break;
                }
                let c_eff = c.min(ch.design_fraction);
                let room_mol = ((2.0 * ch.daily_kg - ch.held_kg) / s_kg_mol
                    - sent.ug[k] as f64 / 1e9 / s_kg_mol)
                    .max(0.0);
                let x = left_mol.min(ch.volume_left_mol * c_eff).min(room_mol);
                // Whole micrograms of sulfur, as the chamber's stock holds it.
                let ug = (x * s_kg_mol * 1e9).floor() as u128;
                if ug == 0 {
                    continue;
                }
                let x_mol = ug as f64 / 1e9 / s_kg_mol;
                sent.ug[k] += ug;
                ch.volume_left_mol -= x_mol / c_eff;
                left_mol -= x_mol;
                fates[n] = GasFate::Sent;
                sent_by_stream[n] += x_mol;
                if !taken_by.contains(&ch.id) {
                    taken_by.push(ch.id);
                }
            }
        }
        for (k, ch) in chambers.iter().enumerate() {
            if sent.ug[k] == 0 {
                continue;
            }
            let kg = sent.ug[k] as f64 / 1e9;
            let stock = kg_stock(vec![(ch.chemical.clone(), kg)])?;
            self.works_account.emitted.add_stock(&stock)?;
            merge(&mut self.works_emitted, &stock)?;
            let factory = self
                .factories
                .get_mut(&ch.id)
                .ok_or_else(|| error("gas-fed lead chamber"))?;
            merge(&mut factory.feeds[ch.feed].stock, &stock)?;
        }
        let share_air = |n: usize, stream: &GasStream| -> f64 {
            let so2 = stream.amount("SO2");
            if so2 > 0.0 {
                1.0 - sent_by_stream[n] / so2
            } else {
                1.0
            }
        };
        let (air_roast, air_conv) = (share_air(0, &roast_stream), share_air(1, &conv_stream));
        // The gases to the air.
        let mut to_air: Vec<(&str, BTreeMap<String, f64>)> = Vec::new();
        let mut roast_air = BTreeMap::new();
        add_gas(&mut roast_air, &roast_stream.mol, air_roast);
        to_air.push(("copper-roaster-gas", roast_air));
        to_air.push(("copper-roast-fuel-gas", roast_fuel_gas));
        to_air.push(("copper-reverberatory-gas", furnace_stream.mol.clone()));
        let mut conv_air = BTreeMap::new();
        add_gas(&mut conv_air, &conv_stream.mol, air_conv);
        to_air.push(("copper-converter-gas", conv_air));
        let mut air_el: BTreeMap<String, f64> = BTreeMap::new();
        let mut so2_air_mol = 0.0;
        for (port, gas) in &to_air {
            gas_elements(gas, e, &mut air_el)?;
            so2_air_mol += gas.get("SO2").copied().unwrap_or(0.0);
            self.emit_flue(works, port, kilns::gas_list(gas)?, day, emissions)?;
        }

        // ---- The solids. ----
        let origin = format!("copper-smelter-{}", works.id);
        let mut furnace_slag = chain.matte.slag.clone();
        furnace_slag.origin = origin.clone();
        let mut carried = chain.converter.slag.clone();
        carried.origin = origin.clone();
        let blister = chain.blister.clone();
        let furnace_slag_kg = lot_kg(&furnace_slag)?;
        let converter_slag_kg = lot_kg(&carried)?;
        let blister_kg = lot_kg(&blister)?;
        let copper_in_blister_kg = element_kg_of(&blister, "Cu", e)?;
        let silver_in_blister_kg = element_kg_of(&blister, "Ag", e)?;
        let copper_in_kg = element_kg_of(&ore_taken, "Cu", e)?;
        let silver_in_kg = element_kg_of(&ore_taken, "Ag", e)?;
        let matte_kg_done = lot_kg(&chain.matte.matte)?;

        // The air the day drew: the element balance of everything that came in
        // and everything that left. Only oxygen and nitrogen may come from
        // the air; any other element that does not close is an error.
        let mut balance: BTreeMap<String, f64> = BTreeMap::new();
        let put = |lot: &Lot, sign: f64, balance: &mut BTreeMap<String, f64>| -> Result<()> {
            for (el, n) in lot_elements(lot)? {
                *balance.entry(el).or_default() += sign * n;
            }
            Ok(())
        };
        for lot in [&blister, &furnace_slag, &carried] {
            put(lot, 1.0, &mut balance)?;
        }
        if let Some(ash) = &coal_ash {
            put(ash, 1.0, &mut balance)?;
        }
        for (el, n) in &air_el {
            *balance.entry(el.clone()).or_default() += n;
        }
        let sent_s_mol: f64 = sent.ug.iter().map(|u| *u as f64 / 1e9 / s_kg_mol).sum();
        *balance.entry("S".into()).or_default() += sent_s_mol;
        let mut scale = 1.0_f64;
        for lot in [&ore_taken, &iron_taken, &lime_taken, &sand_taken] {
            put(lot, -1.0, &mut balance)?;
            scale += lot_elements(lot)?.values().sum::<f64>();
        }
        if let Some(r) = &returned_taken {
            put(r, -1.0, &mut balance)?;
        }
        if let Some(coal) = &coal_taken {
            put(coal, -1.0, &mut balance)?;
        }
        let mut air_in: BTreeMap<String, f64> = BTreeMap::new();
        for (el, diff) in balance {
            if (el == "O" || el == "N") && diff > 0.0 {
                air_in.insert(el, diff);
            } else if diff.abs() > 1e-9 * scale {
                return Err(error(format!(
                    "copper smelter element balance: {el} off by {diff} mol"
                )));
            }
        }
        self.works_account.inputs.add_elements(&air_in);

        self.release_lot(
            works.id,
            "copper-reverberatory-slag",
            ReleaseTo::Land,
            pos,
            furnace_slag,
            day,
        )?;
        if let Some(ash) = coal_ash {
            self.release_lot(
                works.id,
                "copper-smelter-coal-ash",
                ReleaseTo::Land,
                pos,
                ash,
                day,
            )?;
        }
        self.store_add_at(BLISTER_COPPER, blister, Some(pos))?;
        let st = works
            .copper_smelter
            .as_mut()
            .ok_or_else(|| error("copper smelter without state"))?;
        st.carried_slag = Some(carried);

        let mm = |f: &str| species_molar_mass_formula(f, e).map_err(error);
        let so2_kg_mol = mm("SO2")?;
        let so2_total_mol = so2_air_mol + sent_s_mol;
        let mut record = WorksRecord::empty(day);
        record.input_kg = ore_kg;
        if blister_kg > 0.0 {
            record.outputs_kg.insert(BLISTER_COPPER.into(), blister_kg);
        }
        record.copper_smelter = Some(CopperSmelterRecord {
            iron_flux_kind: state.iron_flux,
            roast_air_ratio,
            ore_kg,
            copper_in_kg,
            silver_in_kg,
            iron_flux_kg: lot_kg(&iron_taken)?,
            silica_kg: lot_kg(&sand_m_taken)?,
            converter_silica_kg: lot_kg(&sand_c_taken)?,
            limestone_kg: lot_kg(&lime_taken)?,
            roast_coal_kg,
            furnace_coal_kg,
            returned_slag_kg: match &returned_taken {
                Some(r) => lot_kg(r)?,
                None => 0.0,
            },
            iron_flux_kg_per_kg_calcine: ratios.0,
            silica_kg_per_kg_calcine: ratios.1,
            limestone_kg_per_kg_calcine: ratios.2,
            matte_kg: matte_kg_done,
            matte_grade: chain.matte.matte_grade,
            blister_kg,
            copper_in_blister_kg,
            silver_in_blister_kg,
            copper_recovery: if copper_in_kg > 0.0 {
                copper_in_blister_kg / copper_in_kg
            } else {
                0.0
            },
            furnace_slag_kg,
            converter_slag_kg,
            slag_checks: slag_note(&chain.matte.slag_checks),
            roaster_so2_fraction: roast_stream.so2_fraction(),
            converter_so2_fraction: conv_stream.so2_fraction(),
            furnace_so2_fraction: furnace_stream.so2_fraction(),
            so2_kg: so2_total_mol * so2_kg_mol,
            so2_sent_kg: sent_s_mol * so2_kg_mol,
            so2_air_kg: so2_air_mol * so2_kg_mol,
            roaster_gas: fates[0],
            converter_gas: fates[1],
            chambers: taken_by,
        });
        Ok(Ok((record, freight)))
    }
}

/// Kg of one element in a lot.
fn element_kg_of(lot: &Lot, symbol: &str, e: &ElementTable) -> Result<f64> {
    let mol = lot.element_mol(e).map_err(error)?;
    let per_mol = species_molar_mass_formula(symbol, e).map_err(error)?;
    Ok(mol.get(symbol).copied().unwrap_or(0.0) * per_mol)
}

impl RegionalIndustry {
    /// MET2b-3: which of a copper smelter's gases go to the lead chambers on
    /// its cell, from the next day. Refused when a gas is set to be sent and
    /// no gas-fed chamber stands on the cell.
    pub fn set_copper_smelter_gas_route(
        &mut self,
        region: &Region,
        id: u64,
        route: GasRoute,
    ) -> Result<()> {
        let position = {
            let w = self.works.get(&id).ok_or_else(|| error("copper smelter"))?;
            ensure(
                w.copper_smelter.is_some(),
                "gas route of a works that is not a copper smelter",
            )?;
            w.position
        };
        if (route.roaster || route.converter) && !self.has_gas_chamber(region, position)? {
            return Err(refusal(WorksRefusal::NoAcidWorksHere));
        }
        let state = self
            .works_mut(id)?
            .copper_smelter
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidGasRoute))?;
        state.gas_route = route;
        Ok(())
    }

    /// MET2b-3.1: a copper smelter's iron flux and roast air ratio, from the
    /// next day. A fixed air ratio must be inside the roast's validity range.
    pub fn set_copper_smelter_flux(
        &mut self,
        id: u64,
        iron_flux: IronFlux,
        roast_air: RoastAir,
    ) -> Result<()> {
        if let RoastAir::Fixed(a) = roast_air {
            let ok = a.is_finite() && (0.0..=cu_values()?.roast.air_ratio_max).contains(&a);
            if !ok {
                return Err(refusal(WorksRefusal::InvalidFlux));
            }
        }
        let state = self
            .works_mut(id)?
            .copper_smelter
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidFlux))?;
        state.iron_flux = iron_flux;
        state.roast_air = roast_air;
        Ok(())
    }

    /// MET2b-3: the blister the warehouse holds: (kg, copper, silver, gold kg).
    pub fn blister_held(&self) -> Result<(f64, f64, f64, f64)> {
        let Some(lot) = self.works_store.get(BLISTER_COPPER) else {
            return Ok((0.0, 0.0, 0.0, 0.0));
        };
        let e = elements()?;
        Ok((
            lot_kg(lot)?,
            element_kg_of(lot, "Cu", e)?,
            element_kg_of(lot, "Ag", e)?,
            element_kg_of(lot, "Au", e)?,
        ))
    }

    /// MET2b-3: `kg` (or all that is held, if less) of the warehouse's blister
    /// leaves into `works_account.sold`.
    pub fn take_blister_for_sale(&mut self, kg: f64) -> Result<Lot> {
        let lot = self
            .store_take(BLISTER_COPPER, kg)?
            .ok_or_else(|| refusal(WorksRefusal::NoBlisterCopper))?;
        if !self.works_store.contains_key(BLISTER_COPPER) {
            self.works_places.remove(BLISTER_COPPER);
        }
        self.works_account.sold.add_lot(&lot)?;
        Ok(lot)
    }
}

/// MET2b-3: what a smelter makes of 1 kg of an ore, on the analysed
/// compositions of the ore and the three fluxes (the location comparison's
/// reference day; the works' own day calculates the same way on the lots it
/// draws). All per kg of ore.
#[derive(Debug, Clone, PartialEq)]
pub struct CopperReference {
    /// MET2b-3.1: the roast's air ratio the reference day used (the richest
    /// of the settings' list the slag calculation allowed).
    pub roast_air_ratio: f64,
    pub blister_kg: f64,
    pub copper_in_blister_kg: f64,
    pub silver_in_blister_kg: f64,
    pub iron_flux_kg: f64,
    /// The matte's and the converter's silica together.
    pub silica_kg: f64,
    pub limestone_kg: f64,
    /// The roast's and the furnace's coal together (the price of coal is the
    /// comparison's).
    pub coal_kg: f64,
    /// SO2 mole fraction of the roaster's and the converter's gas.
    pub roaster_so2_fraction: f64,
    pub converter_so2_fraction: f64,
    /// SO2 of the roaster's gas, of the converter's gas, and in all
    /// (furnace and coal included), kg.
    pub roaster_so2_kg: f64,
    pub converter_so2_kg: f64,
    pub so2_kg: f64,
}

/// The reference day of an ore of the given analysed compositions: the roast,
/// the flux ratios of the plan, the matte smelting, the converter silica of
/// its plan, the converter and the gases, on 1000 kg of ore (the first day,
/// without a returned slag). `Err(reason)` is why the charge cannot be
/// smelted (the same reasons as the works').
pub fn copper_reference(
    ore: &Lot,
    iron: &Lot,
    sand: &Lot,
    limestone: &Lot,
    settings: &WorksSettings,
) -> Result<std::result::Result<CopperReference, WorksReason>> {
    let e = elements()?;
    let v = cu_values()?;
    let s = &settings.copper_smelter;
    let none = empty_lot("none");
    let kg = 1000.0;
    let ore = ore.scaled(kg / lot_kg(ore)?);
    // The richest roast of the list the slag calculation can bring into the
    // printed ranges (as the works' own day does).
    let n_air = s.roast_air_ratios.len();
    let mut found = None;
    for (k, &air) in s.roast_air_ratios.iter().enumerate() {
        let last = k + 1 == n_air;
        let at = s.at_air(air);
        let roast = match cu::roast(&ore, &at.roast(), cu_thermo()?, v, e) {
            Ok(r) => r,
            Err(_) if !last => continue,
            Err(_) => return Ok(Err(WorksReason::FurnaceOutOfRange)),
        };
        match cu::matte_flux_plan(
            Some(&roast.calcine),
            Some(iron),
            Some(sand),
            Some(limestone),
            v,
            e,
        ) {
            Ok(p) => {
                found = Some((at, roast, p));
                break;
            }
            Err(FluxError::NotAnalysed(_)) => return Ok(Err(WorksReason::FluxNotAnalysed)),
            Err(FluxError::OutOfReach(_)) if !last => {}
            Err(FluxError::Model(_)) if !last => {}
            Err(FluxError::OutOfReach(_)) => return Ok(Err(WorksReason::FluxOutOfReach)),
            Err(FluxError::Model(_)) => return Ok(Err(WorksReason::FurnaceOutOfRange)),
        }
    }
    let Some((s_day, roast, plan)) = found else {
        return Ok(Err(WorksReason::FurnaceOutOfRange));
    };
    let s = &s_day;
    let calcine_kg = lot_kg(&roast.calcine)?;
    let scale = |lot: &Lot, ratio: f64| -> Result<Lot> {
        if ratio > 0.0 {
            Ok(lot.scaled(ratio * calcine_kg / lot_kg(lot)?))
        } else {
            Ok(empty_lot("none"))
        }
    };
    let iron_lot = scale(iron, plan.iron_flux_kg_per_kg_calcine)?;
    let sand_m = scale(sand, plan.silica_kg_per_kg_calcine)?;
    let lime_lot = scale(limestone, plan.limestone_kg_per_kg_calcine)?;
    let first = match run_matte(
        &ChainIn {
            ore: &ore,
            returned: None,
            iron: &iron_lot,
            silica_matte: &sand_m,
            limestone: &lime_lot,
            silica_converter: &none,
        },
        s,
        e,
    ) {
        Ok((_, _, m)) => m,
        Err(r) => return Ok(Err(r)),
    };
    let matte_kg = lot_kg(&first.matte)?;
    let conv_ratio = match cu::converter_silica_plan(Some(&first.matte), Some(sand), v, e) {
        Ok((ratio, _)) => ratio,
        Err(FluxError::NotAnalysed(_)) => return Ok(Err(WorksReason::FluxNotAnalysed)),
        Err(FluxError::OutOfReach(_)) => return Ok(Err(WorksReason::FluxOutOfReach)),
        Err(FluxError::Model(_)) => return Ok(Err(WorksReason::FurnaceOutOfRange)),
    };
    let sand_c = if conv_ratio > 0.0 {
        sand.scaled(conv_ratio * matte_kg / lot_kg(sand)?)
    } else {
        empty_lot("none")
    };
    let chain = match run_chain(
        &ChainIn {
            ore: &ore,
            returned: None,
            iron: &iron_lot,
            silica_matte: &sand_m,
            limestone: &lime_lot,
            silica_converter: &sand_c,
        },
        s,
        e,
    ) {
        Ok(c) => c,
        Err(r) => return Ok(Err(r)),
    };
    let ore_s = {
        let sulfur = lot_elements(&ore)?.get("S").copied().unwrap_or(0.0)
            * species_molar_mass_formula("S", e).map_err(error)?;
        sulfur / kg
    };
    let roast_coal = roast_coal_kg_per_kg_ore(ore_s, &v.fuel) * kg;
    let furnace_charge =
        lot_kg(&chain.charge)? + lot_kg(&iron_lot)? + lot_kg(&lime_lot)? + lot_kg(&sand_m)?;
    let furnace_coal = v.fuel.furnace_coal_kg_per_kg_charge * furnace_charge;
    let roast_stream = roaster_gas(&chain.roast, &v.gas);
    let conv_stream = converter_gas(&chain.converter, chain.finish_so2_mol, &v.gas);
    let furnace_stream = furnace_gas(
        &chain.matte.gas_mol,
        chain.matte.air_o2_mol,
        &BTreeMap::new(),
        0.0,
        &v.gas,
    );
    let so2_kg_mol = species_molar_mass_formula("SO2", e).map_err(error)?;
    let per = 1.0 / kg;
    Ok(Ok(CopperReference {
        roast_air_ratio: s.roast_air_ratios.first().copied().unwrap_or(0.0),
        blister_kg: lot_kg(&chain.blister)? * per,
        copper_in_blister_kg: element_kg_of(&chain.blister, "Cu", e)? * per,
        silver_in_blister_kg: element_kg_of(&chain.blister, "Ag", e)? * per,
        iron_flux_kg: lot_kg(&iron_lot)? * per,
        silica_kg: (lot_kg(&sand_m)? + lot_kg(&sand_c)?) * per,
        limestone_kg: lot_kg(&lime_lot)? * per,
        coal_kg: (roast_coal + furnace_coal) * per,
        roaster_so2_fraction: roast_stream.so2_fraction(),
        converter_so2_fraction: conv_stream.so2_fraction(),
        roaster_so2_kg: roast_stream.amount("SO2") * so2_kg_mol * per,
        converter_so2_kg: conv_stream.amount("SO2") * so2_kg_mol * per,
        so2_kg: (roast_stream.amount("SO2")
            + conv_stream.amount("SO2")
            + furnace_stream.amount("SO2"))
            * so2_kg_mol
            * per,
    }))
}
