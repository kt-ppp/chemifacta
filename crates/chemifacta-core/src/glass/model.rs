//! CER1b-1: melting a glass batch in a crucible, forming the melt, annealing
//! or air-cooling the piece, and what can be seen of it (docs/process/
//! CER1b-1.md).
//!
//! Melting (case A of CER1a): the batch's carbonates and clay react once the
//! furnace reaches the temperature at which calcite's CO2 pressure is 1 bar
//! (computed from USGS B2131, about 1161 K) [simplification: soda ash is
//! taken to react with the sand by then; below it nothing reacts]:
//! CaCO3 -> CaO + CO2, Na2CO3 -> Na2O (in the glass) + CO2, kaolinite ->
//! Al2O3 + 2 SiO2 + 2 H2O (steam). The glass holds its oxides on the oxide
//! basis. Its liquidus (USGS PP440-L) decides whether it melted; outside the
//! liquidus data it is not judged. The share of sand grains and of bubbles
//! left after the hold follows a provisional time-temperature model; the
//! colour follows its iron. Heat: the decomposition at 298.15 K (USGS
//! B2131) and the off-gas taken from 298.15 K to the furnace temperature are
//! evaluated; heating the batch and the melt, fusion, the formation of the
//! silicate glass and mixing are not [simplification: the true heat of
//! melting is not the evaluated sum; the decomposition to crystalline Na2O
//! overstates the soda's share, the omitted sensible heat understates].
//! Elements, mass and the evaluated heat are checked on every melt.

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::{
    element::ElementTable,
    metallurgy::{
        lot::{
            ASH_COMPONENT_OXIDES, Component, Lot, species_molar_mass, species_molar_mass_formula,
        },
        thermo::{Species, Thermochemistry},
    },
};

use super::{
    Error, Oxides,
    liquidus::{self, Liquidus},
    params::params,
    viscosity::{self, Viscosity},
};

pub const MATERIAL_GLASS: &str = "material.soda_lime_glass";
pub const MATERIAL_BATCH: &str = "material.glass_batch";
/// Phase code of an oxide counted in a glass (oxide basis, no free oxide).
pub const GLASS_PHASE: &str = "glass";
pub const REFERENCE_K: f64 = 298.15;
const SODA_ASH_RECORD: &str = "species.legacy_027";

/// What became of the batch in the furnace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MeltState {
    /// Below the reaction temperature: the batch is as it was put in.
    NotReacted,
    /// Reacted, but the furnace stayed below the liquidus: crystals remain.
    PartlyMelted,
    /// Above the liquidus.
    Melted,
    /// Reacted; the composition is outside the liquidus data (not judged).
    Unjudged,
}

/// How much of something is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    None,
    Few,
    Many,
}

/// The colour of a glass from its iron [provisional thresholds].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlassColor {
    Colorless,
    PaleGreen,
    Green,
    DarkGreen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shape {
    /// Left in the crucible (not formed).
    Lump,
    Formed,
    /// Too fluid to hold a shape (below the working point's viscosity).
    TooFluid,
    /// Too stiff to work (above the softening point's viscosity).
    TooStiff,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Cooling {
    /// Still at the furnace or forming temperature.
    Hot,
    /// Held in the annealing oven, then cooled slowly.
    Annealed { hold_k: f64, hold_s: f64 },
    /// Left to cool in the open air.
    InAir,
}

/// The furnace run that made a melt (backend truth).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeltRecord {
    pub temperature_k: f64,
    pub hold_s: f64,
    pub state: MeltState,
    /// None when the batch did not react.
    pub liquidus: Option<Liquidus>,
    /// Share of the sand grains and of the bubbles left (model values).
    pub stones_left: Option<f64>,
    pub bubbles_left: Option<f64>,
    pub stones: Option<Level>,
    pub bubbles: Option<Level>,
    pub color: Option<GlassColor>,
}

/// The history a melt or glass lot carries (`Lot::glass`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GlassState {
    pub melt: MeltRecord,
    pub shape: Shape,
    pub forming_k: Option<f64>,
    pub cooling: Cooling,
    pub cracked: bool,
    pub slumped: bool,
}

impl GlassState {
    /// The temperature the lot is at (forming, else furnace), K.
    pub fn hot_k(&self) -> f64 {
        self.forming_k.unwrap_or(self.melt.temperature_k)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MeltSettings {
    pub temperature_k: f64,
    pub hold_s: f64,
}

/// The heat of a melt (J), with what is not evaluated said.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeltHeat {
    /// Decomposition of the carbonates and clay at 298.15 K (USGS B2131).
    pub decomposition_298_j: f64,
    /// CO2 and steam from 298.15 K to the furnace temperature.
    pub off_gas_sensible_j: f64,
    pub evaluated_j: f64,
    /// Always false: heating the batch and melt, fusion, silicate formation
    /// and mixing are not evaluated.
    pub condensed_heat_evaluated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeltResult {
    pub product: Lot,
    /// Gas that left the crucible, mol, by formula (CO2, H2O).
    pub off_gas_mol: BTreeMap<String, f64>,
    /// Temperature from which the batch reacts, K.
    pub reaction_k: f64,
    /// Oxides of the product, kg (backend truth).
    pub oxides_kg: Oxides,
    pub heat: MeltHeat,
}

fn thermo() -> Result<&'static Thermochemistry, Error> {
    static T: OnceLock<Result<Thermochemistry, Error>> = OnceLock::new();
    T.get_or_init(Thermochemistry::builtin)
        .as_ref()
        .map_err(Clone::clone)
}

fn ledger_scalar(id: &str) -> Result<f64, Error> {
    let ledger = crate::ledger::Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
    ledger
        .property(id)
        .filter(|p| p.values.len() == 1 && p.values[0].is_finite())
        .map(|p| p.values[0])
        .ok_or_else(|| Error::Data(format!("missing {id}")))
}

/// Formation enthalpies at 298.15 K (USGS B2131), J/mol.
struct Formation {
    soda_ash: f64,
    sodium_oxide: f64,
}

fn formation() -> Result<&'static Formation, Error> {
    static F: OnceLock<Result<Formation, Error>> = OnceLock::new();
    F.get_or_init(|| {
        Ok(Formation {
            soda_ash: ledger_scalar("usgs.sodium_carbonate.formation_enthalpy")?,
            sodium_oxide: ledger_scalar("usgs.disodium_monoxide.formation_enthalpy")?,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// The temperature at which calcite's equilibrium CO2 pressure is 1 bar
/// (USGS B2131 calcite, lime and CO2), K: the batch reacts from here.
pub fn reaction_k() -> Result<f64, Error> {
    static K: OnceLock<Result<f64, Error>> = OnceLock::new();
    K.get_or_init(|| {
        let t = thermo()?;
        let dg = |k: f64| -> Result<f64, Error> {
            Ok(t.at(Species::Lime, k)?.gibbs_j_per_mol(k)
                + t.at(Species::CarbonDioxide, k)?.gibbs_j_per_mol(k)
                - t.at(Species::Calcite, k)?.gibbs_j_per_mol(k))
        };
        let (mut lo, mut hi) = (900.0, t.range(Species::Calcite).1);
        if !(dg(lo)? > 0.0 && dg(hi)? < 0.0) {
            return Err(Error::Data("calcite decomposition not bracketed".into()));
        }
        for _ in 0..80 {
            let mid = 0.5 * (lo + hi);
            if dg(mid)? > 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Ok(0.5 * (lo + hi))
    })
    .as_ref()
    .map(|k| *k)
    .map_err(Clone::clone)
}

fn add(map: &mut BTreeMap<String, f64>, key: &str, n: f64) {
    *map.entry(key.to_owned()).or_insert(0.0) += n;
}

/// The oxides a lot holds on the oxide basis (glass or ash oxides), kg, and
/// its unresolved masses (kg) counted as `other`. None if it holds anything
/// else (a raw batch).
pub fn glass_oxides(lot: &Lot, elements: &ElementTable) -> Result<Option<Oxides>, Error> {
    let mut o = Oxides::default();
    for c in &lot.components {
        match c {
            Component::Chemical {
                formula,
                phase,
                mol,
                ..
            } if phase == GLASS_PHASE => {
                let kg = mol * species_molar_mass_formula(formula, elements)?;
                put_oxide(&mut o, formula, kg)?;
            }
            Component::Unresolved { mass_kg, .. } => o.other += mass_kg,
            _ => return Ok(None),
        }
    }
    Ok(Some(o))
}

fn put_oxide(o: &mut Oxides, formula: &str, kg: f64) -> Result<(), Error> {
    match formula {
        "SiO2" => o.sio2 += kg,
        "Na2O" => o.na2o += kg,
        "K2O" => o.k2o += kg,
        "CaO" => o.cao += kg,
        "MgO" => o.mgo += kg,
        "Al2O3" => o.al2o3 += kg,
        "Fe2O3" => o.fe2o3 += kg,
        f if ASH_COMPONENT_OXIDES.iter().any(|(x, _)| *x == f) => o.other += kg,
        _ => return Err(Error::Input("component outside the glass model")),
    }
    Ok(())
}

fn level(left: f64) -> Result<Level, Error> {
    let p = params()?;
    Ok(if left > p.levels.many_above {
        Level::Many
    } else if left < p.levels.none_below {
        Level::None
    } else {
        Level::Few
    })
}

/// Colour of a glass from its Fe2O3 mass % [provisional thresholds].
pub fn color(fe2o3_percent: f64) -> Result<GlassColor, Error> {
    let c = &params()?.color;
    Ok(if fe2o3_percent < c.colorless_below {
        GlassColor::Colorless
    } else if fe2o3_percent < c.pale_green_below {
        GlassColor::PaleGreen
    } else if fe2o3_percent < c.green_below {
        GlassColor::Green
    } else {
        GlassColor::DarkGreen
    })
}

/// Melt a batch (or remelt a glass) in a crucible at a set furnace
/// temperature for a hold. Refused outside the thermochemistry range
/// (298.15 K to the last printed USGS rows) and for components the model
/// does not hold (moisture, carbon, organic matter, metals, ...).
pub fn melt(
    batch: &Lot,
    settings: MeltSettings,
    elements: &ElementTable,
) -> Result<MeltResult, Error> {
    let p = params()?;
    let t = settings.temperature_k;
    if !(t.is_finite() && settings.hold_s.is_finite() && settings.hold_s >= 0.0) {
        return Err(Error::Input("furnace temperature and hold must be finite"));
    }
    if t <= REFERENCE_K || t > p.melt.maximum_k {
        return Err(Error::Range(
            "furnace temperature outside the glass thermochemistry range",
        ));
    }
    batch.validate(elements)?;
    let th = thermo()?;
    let fm = formation()?;
    let m = |s: Species| species_molar_mass(s, elements);
    let mut oxide_kg: BTreeMap<String, f64> = BTreeMap::new();
    let mut unresolved: Vec<Component> = Vec::new();
    let (mut calcite, mut soda, mut kaolinite) = (0.0, 0.0, 0.0);
    for c in &batch.components {
        match c {
            Component::Phase { species, mol } => {
                let (formula, n) = match species {
                    Species::Quartz | Species::Cristobalite => ("SiO2", *mol),
                    Species::Hematite => ("Fe2O3", *mol),
                    Species::Lime => ("CaO", *mol),
                    Species::Periclase => ("MgO", *mol),
                    Species::Corundum => ("Al2O3", *mol),
                    Species::Calcite => {
                        calcite += mol;
                        ("CaO", *mol)
                    }
                    Species::Kaolinite => {
                        kaolinite += mol;
                        add(&mut oxide_kg, "SiO2", 2.0 * mol * m(Species::Quartz)?);
                        ("Al2O3", *mol)
                    }
                    _ => return Err(Error::Input("component outside the glass model")),
                };
                add(
                    &mut oxide_kg,
                    formula,
                    n * species_molar_mass_formula(formula, elements)?,
                );
            }
            Component::Chemical {
                record,
                formula,
                phase,
                mol,
            } => {
                if formula == "Na2CO3" && phase == "s" && record == SODA_ASH_RECORD {
                    soda += mol;
                    add(
                        &mut oxide_kg,
                        "Na2O",
                        mol * species_molar_mass_formula("Na2O", elements)?,
                    );
                } else if (phase == GLASS_PHASE || phase == "s")
                    && ASH_COMPONENT_OXIDES.iter().any(|(f, _)| f == formula)
                {
                    add(
                        &mut oxide_kg,
                        formula,
                        mol * species_molar_mass_formula(formula, elements)?,
                    );
                } else {
                    return Err(Error::Input("component outside the glass model"));
                }
            }
            Component::Matrix { .. } => {
                return Err(Error::Input("component outside the glass model"));
            }
            Component::Unresolved { .. } => unresolved.push(c.clone()),
        }
    }
    let reaction_k = reaction_k()?;
    let reacts = calcite + soda + kaolinite > 0.0;
    if reacts && t < reaction_k {
        let mut product = batch.clone();
        product.material = MATERIAL_BATCH.into();
        product.glass = Some(GlassState {
            melt: MeltRecord {
                temperature_k: t,
                hold_s: settings.hold_s,
                state: MeltState::NotReacted,
                liquidus: None,
                stones_left: None,
                bubbles_left: None,
                stones: None,
                bubbles: None,
                color: None,
            },
            shape: Shape::Lump,
            forming_k: None,
            cooling: Cooling::Hot,
            cracked: false,
            slumped: false,
        });
        let oxides_kg = Oxides::default();
        return Ok(MeltResult {
            product,
            off_gas_mol: BTreeMap::new(),
            reaction_k,
            oxides_kg,
            heat: MeltHeat {
                decomposition_298_j: 0.0,
                off_gas_sensible_j: 0.0,
                evaluated_j: 0.0,
                condensed_heat_evaluated: false,
            },
        });
    }
    // The product on the oxide basis, in the fixed order of the oxide list.
    let mut components = Vec::new();
    let mut oxides = Oxides::default();
    for (formula, record) in ASH_COMPONENT_OXIDES {
        let Some(kg) = oxide_kg.get(formula).copied() else {
            continue;
        };
        if kg > 0.0 {
            put_oxide(&mut oxides, formula, kg)?;
            components.push(Component::Chemical {
                record: record.into(),
                formula: formula.into(),
                phase: GLASS_PHASE.into(),
                mol: kg / species_molar_mass_formula(formula, elements)?,
            });
        }
    }
    for c in &unresolved {
        if let Component::Unresolved { mass_kg, .. } = c {
            oxides.other += mass_kg;
        }
    }
    components.extend(unresolved);
    let mut off_gas_mol = BTreeMap::new();
    let co2 = calcite + soda;
    let steam = 2.0 * kaolinite;
    if co2 > 0.0 {
        off_gas_mol.insert("CO2".to_owned(), co2);
    }
    if steam > 0.0 {
        off_gas_mol.insert("H2O".to_owned(), steam);
    }
    // Heat. Reaction by reaction at 298.15 K ...
    let h = |s: Species, k: f64| th.at(s, k).map(|pt| pt.enthalpy_j_per_mol);
    let r = REFERENCE_K;
    let d_calcite = h(Species::Lime, r)? + h(Species::CarbonDioxide, r)? - h(Species::Calcite, r)?;
    let d_soda = fm.sodium_oxide + h(Species::CarbonDioxide, r)? - fm.soda_ash;
    let d_kaolinite =
        h(Species::Corundum, r)? + 2.0 * h(Species::Quartz, r)? + 2.0 * h(Species::Steam, r)?
            - h(Species::Kaolinite, r)?;
    let decomposition_298_j = calcite * d_calcite + soda * d_soda + kaolinite * d_kaolinite;
    // ... checked against the species totals of the two sides.
    let h_in = calcite * h(Species::Calcite, r)?
        + soda * fm.soda_ash
        + kaolinite * h(Species::Kaolinite, r)?;
    let h_out = calcite * h(Species::Lime, r)?
        + soda * fm.sodium_oxide
        + kaolinite * (h(Species::Corundum, r)? + 2.0 * h(Species::Quartz, r)?)
        + co2 * h(Species::CarbonDioxide, r)?
        + steam * h(Species::Steam, r)?;
    if (h_out - h_in - decomposition_298_j).abs() > 1e-9 * h_in.abs().max(h_out.abs()).max(1.0) {
        return Err(Error::Balance("glass melt heat".into()));
    }
    let off_gas_sensible_j = co2 * (h(Species::CarbonDioxide, t)? - h(Species::CarbonDioxide, r)?)
        + steam * (h(Species::Steam, t)? - h(Species::Steam, r)?);
    let heat = MeltHeat {
        decomposition_298_j,
        off_gas_sensible_j,
        evaluated_j: decomposition_298_j + off_gas_sensible_j,
        condensed_heat_evaluated: false,
    };
    // Whether it melted.
    let rest = oxides.total() - oxides.na2o - oxides.cao - oxides.sio2;
    let liq = liquidus::liquidus(oxides.na2o, oxides.cao, oxides.sio2, rest.max(0.0))?;
    let fe_percent = 100.0 * oxides.fe2o3 / oxides.total();
    let tint = Some(color(fe_percent)?);
    let (state, stones_left, bubbles_left) = match liq.kelvin() {
        Some(k) if t >= k => (
            MeltState::Melted,
            Some(p.stones.left(t - k, settings.hold_s)),
            Some(p.bubbles.left(t - k, settings.hold_s)),
        ),
        Some(_) => (MeltState::PartlyMelted, Some(1.0), Some(1.0)),
        None => (MeltState::Unjudged, None, None),
    };
    let mut product = Lot::new(MATERIAL_GLASS, &batch.origin, components);
    product.glass = Some(GlassState {
        melt: MeltRecord {
            temperature_k: t,
            hold_s: settings.hold_s,
            state,
            liquidus: Some(liq),
            stones_left,
            bubbles_left,
            stones: stones_left.map(level).transpose()?,
            bubbles: bubbles_left.map(level).transpose()?,
            color: tint,
        },
        shape: Shape::Lump,
        forming_k: None,
        cooling: Cooling::Hot,
        cracked: false,
        slumped: false,
    });
    // Elements and unresolved masses: batch = product + off-gas.
    let before = batch.element_mol(elements)?;
    let mut after = product.element_mol(elements)?;
    add(&mut after, "C", co2);
    add(&mut after, "O", 2.0 * co2 + steam);
    add(&mut after, "H", 2.0 * steam);
    let keys: std::collections::BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    for k in keys {
        let (a, b) = (
            before.get(k).copied().unwrap_or(0.0),
            after.get(k).copied().unwrap_or(0.0),
        );
        if (a - b).abs() > 1e-9 * a.abs().max(b.abs()).max(1e-12) {
            return Err(Error::Balance(format!("glass melt element {k}")));
        }
    }
    if batch.unresolved_kg() != product.unresolved_kg() {
        return Err(Error::Balance("glass melt unresolved mass".into()));
    }
    Ok(MeltResult {
        product,
        off_gas_mol,
        reaction_k,
        oxides_kg: oxides,
        heat,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormResult {
    pub temperature_k: f64,
    pub viscosity: Viscosity,
    pub shape: Shape,
}

/// Work the melt at `temperature_k` (after cooling it from the furnace).
/// Refused when it did not melt, was not judged, is already formed or
/// cooled, is to be worked above its furnace temperature, or when its
/// viscosity there is outside the data.
pub fn form(
    lot: &Lot,
    temperature_k: f64,
    elements: &ElementTable,
) -> Result<(Lot, FormResult), Error> {
    let p = params()?;
    let state = lot.glass.as_ref().ok_or(Error::Input("not a melt"))?;
    match state.melt.state {
        MeltState::Melted => {}
        MeltState::Unjudged => {
            return Err(Error::Range("the melt is outside the liquidus data"));
        }
        MeltState::NotReacted | MeltState::PartlyMelted => {
            return Err(Error::Input("the melt is not fully melted"));
        }
    }
    if state.shape != Shape::Lump || state.cooling != Cooling::Hot {
        return Err(Error::Input("the glass has already been worked"));
    }
    if !(temperature_k.is_finite() && temperature_k > REFERENCE_K) {
        return Err(Error::Input("forming temperature must be finite"));
    }
    if temperature_k > state.melt.temperature_k {
        return Err(Error::Input("forming above the furnace temperature"));
    }
    let oxides = glass_oxides(lot, elements)?.ok_or(Error::Input("not a melt"))?;
    let v = viscosity::viscosity(&oxides, temperature_k)?;
    let Some(log) = v.log10_poise() else {
        return Err(Error::Range("viscosity outside the data"));
    };
    let shape = if log < p.forming.working_point_log10_poise {
        Shape::TooFluid
    } else if log > p.forming.softening_point_log10_poise {
        Shape::TooStiff
    } else {
        Shape::Formed
    };
    let mut out = lot.clone();
    let g = out.glass.as_mut().ok_or(Error::Input("not a melt"))?;
    g.shape = shape;
    g.forming_k = Some(temperature_k);
    Ok((
        out,
        FormResult {
            temperature_k,
            viscosity: v,
            shape,
        },
    ))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnnealResult {
    pub cooling: Cooling,
    /// Viscosity at the annealing hold (None when not annealed).
    pub hold_viscosity: Option<Viscosity>,
    pub slumped: bool,
    pub cracked: bool,
}

/// Cool a hot melt or piece: annealed (held, then cooled slowly) or in the
/// open air. Air cooling cracks a glass [simplification: expansion not
/// evaluated]; a formed piece held where it is softer than its softening
/// point slumps (when the viscosity there is in the data).
pub fn anneal(
    lot: &Lot,
    cooling: Cooling,
    elements: &ElementTable,
) -> Result<(Lot, AnnealResult), Error> {
    let p = params()?;
    let state = lot.glass.as_ref().ok_or(Error::Input("not a melt"))?;
    if state.cooling != Cooling::Hot {
        return Err(Error::Input("the glass has already cooled"));
    }
    let glassy = state.melt.state != MeltState::NotReacted;
    let (hold_viscosity, slumped, cracked) = match cooling {
        Cooling::Hot => return Err(Error::Input("choose how to cool")),
        Cooling::InAir => (None, false, glassy),
        Cooling::Annealed { hold_k, hold_s } => {
            if !(hold_k.is_finite() && hold_s.is_finite() && hold_s >= 0.0) {
                return Err(Error::Input("annealing hold must be finite"));
            }
            if hold_k <= REFERENCE_K || hold_k > state.hot_k() {
                return Err(Error::Input(
                    "annealing hold between room and working temperature",
                ));
            }
            let v = match glass_oxides(lot, elements)? {
                Some(o) if glassy => Some(viscosity::viscosity(&o, hold_k)?),
                _ => None,
            };
            let soft = v
                .as_ref()
                .and_then(Viscosity::log10_poise)
                .is_some_and(|l| l < p.forming.softening_point_log10_poise);
            (v, state.shape == Shape::Formed && soft, false)
        }
    };
    let mut out = lot.clone();
    let g = out.glass.as_mut().ok_or(Error::Input("not a melt"))?;
    g.cooling = cooling;
    g.cracked = cracked;
    g.slumped = slumped;
    Ok((
        out,
        AnnealResult {
            cooling,
            hold_viscosity,
            slumped,
            cracked,
        },
    ))
}

/// What can be seen of a melt or glass lot (no composition).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Appearance {
    pub state: MeltState,
    pub color: Option<GlassColor>,
    pub stones: Option<Level>,
    pub bubbles: Option<Level>,
    pub shape: Shape,
    pub cooled: bool,
    /// Seen only once cooled.
    pub cracked: bool,
    pub slumped: bool,
}

pub fn appearance(lot: &Lot) -> Option<Appearance> {
    let g = lot.glass.as_ref()?;
    let cooled = g.cooling != Cooling::Hot;
    Some(Appearance {
        state: g.melt.state,
        color: g.melt.color,
        stones: g.melt.stones,
        bubbles: g.melt.bubbles,
        shape: g.shape,
        cooled,
        cracked: cooled && g.cracked,
        slumped: g.slumped,
    })
}

/// Time a melt needs: bringing the furnace up, then the hold, s.
pub fn melt_seconds(hold_s: f64) -> Result<f64, Error> {
    Ok(params()?.bench.heat_up_seconds + hold_s.max(0.0))
}

pub fn form_seconds() -> Result<f64, Error> {
    Ok(params()?.forming.seconds)
}

/// Annealed: the hold, then cooling to the room at the provisional rate;
/// in the air: the provisional air cooling time, s.
pub fn anneal_seconds(cooling: Cooling) -> Result<f64, Error> {
    let a = &params()?.annealing;
    Ok(match cooling {
        Cooling::Hot => 0.0,
        Cooling::InAir => a.air_cool_seconds,
        Cooling::Annealed { hold_k, hold_s } => {
            hold_s.max(0.0) + (hold_k - REFERENCE_K).max(0.0) / a.cool_k_per_s
        }
    })
}

pub fn observe_seconds() -> Result<f64, Error> {
    Ok(params()?.bench.observe_seconds)
}
