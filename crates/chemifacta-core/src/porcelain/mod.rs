//! GEO1d porcelain: a body of kaolin, quartz and feldspar fired in a kiln, and a feldspar
//! glaze fired on it (docs/process/GEO1d.md; data/porcelain/porcelain.toml).
//!
//! Chemistry (elements and mass are kept; a firing returns its steam and carbon dioxide):
//! - above 823 K kaolinite gives up its hydroxyl: 3 Al2Si2O5(OH)4 = Al6Si2O13 (mullite) +
//!   4 SiO2 + 6 H2O for the share that forms mullite, the rest stays as the oxides of the
//!   dehydroxylated clay (alumina and free silica) [simplification: no spinel phase];
//! - the flux (potash and soda feldspar, and the mica from 1123 K) melts over a temperature
//!   range and a hold [provisional: the liquidus was not read], into a glass of K2O, Na2O,
//!   Al2O3, SiO2 (and CaO) that also takes up free silica and quartz up to a [provisional]
//!   share; what is not melted stays crystalline (the feldspars, the mica, quartz);
//! - calcite (whiting) is calcined above its 1 bar point and its lime melts into the glass
//!   with the flux.
//!
//! Physics of the pores [provisional, simplification]: the open pores of the dry body close as
//! the liquid volume share grows (exponentially); an over-fired body bloats and then slumps.
//! A glaze closes the surface in proportion to its melt. The apparent porosity and the mass %
//! of water absorbed are backend truths (the bench shows only a measurement and the look);
//! the densities of the phases are derived from the molar volumes of USGS B2131. The heat of
//! the firing is not modelled beyond the reaction heats at 298.15 K from the formation
//! enthalpies of B2131 (the tests compare them) [simplification: the melt's heat is not
//! evaluated, the feldspar tables end at 1400 K].

pub mod params;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use crate::metallurgy::Error;
use crate::{
    element::ElementTable,
    metallurgy::{
        lot::{
            ASH_COMPONENT_OXIDES, Component, Lot, species_molar_mass, species_molar_mass_formula,
        },
        thermo::Species,
    },
};
use params::params;

pub const MATERIAL_BODY: &str = "material.porcelain_body";
pub const MATERIAL_FIRED: &str = "material.fired_porcelain";
pub const MATERIAL_GLAZE: &str = "material.porcelain_glaze";
/// Phase code of an oxide counted in a glass (as the glass model).
pub const GLASS_PHASE: &str = crate::glass::model::GLASS_PHASE;
const WATER: &str = "H2O";
const CO2: &str = "CO2";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FireSettings {
    pub temperature_k: f64,
    pub hold_s: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Condition {
    /// Not above the dehydroxylation of the clay: dry, not ceramic.
    Raw,
    /// Ceramic, but still porous (absorbs at or above the semivitreous limit).
    Underfired,
    /// Sintered and nearly closed.
    Mature,
    /// Over-fired: the melt has swollen the body.
    Bloated,
    /// Far over-fired: the piece has lost its shape.
    Slumped,
}

/// Trade classes of the water absorption.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AbsorptionClass {
    Nonvitreous,
    Semivitreous,
    Vitreous,
    Impervious,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GlazeRecord {
    pub settings: FireSettings,
    /// Share of the glaze's flux that melted.
    pub melt_share: f64,
    /// Share of the open surface the film closed (0 to 1).
    pub seal: f64,
    /// Glaze mass over the piece's mass.
    pub mass_fraction: f64,
}

/// The backend truth of a fired piece (the bench shows only the appearance and measurements).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FiredState {
    pub settings: FireSettings,
    pub mullite_share: f64,
    pub melt_share: f64,
    pub liquid_volume: f64,
    /// Open and closed pore shares of the bulk volume.
    pub open_porosity: f64,
    pub sealed_porosity: f64,
    pub bulk_density_kg_per_m3: f64,
    pub condition: Condition,
    pub glaze: Option<GlazeRecord>,
}

impl FiredState {
    /// Open porosity as the water finds it: the glaze film closes part of it.
    pub fn apparent_porosity(&self) -> f64 {
        self.open_porosity * (1.0 - self.glaze.map_or(0.0, |g| g.seal))
    }

    /// Mass % of water the piece takes up (the boiled-and-soaked test).
    pub fn absorption_percent(&self) -> Result<f64, Error> {
        let rho = params()?.density.water;
        Ok(100.0 * self.apparent_porosity() * rho / self.bulk_density_kg_per_m3)
    }

    pub fn absorption_class(&self) -> Result<AbsorptionClass, Error> {
        let a = self.absorption_percent()?;
        let l = params()?.pores.class_limits_percent;
        Ok(if a >= l[0] {
            AbsorptionClass::Nonvitreous
        } else if a >= l[1] {
            AbsorptionClass::Semivitreous
        } else if a >= l[2] {
            AbsorptionClass::Vitreous
        } else {
            AbsorptionClass::Impervious
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FireResult {
    pub lot: Lot,
    pub state: FiredState,
    /// Water, carbon dioxide (and nothing else) the firing gave to the air, mol.
    pub released_mol: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ring {
    Dull,
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gloss {
    Bare,
    Rough,
    Matt,
    Glossy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Appearance {
    pub condition: Condition,
    pub ring: Ring,
    pub translucent: bool,
    pub gloss: Gloss,
}

/// What can be seen and heard of a fired piece.
pub fn appearance(state: &FiredState) -> Result<Appearance, Error> {
    let p = params()?;
    let a = state.absorption_percent()?;
    Ok(Appearance {
        condition: state.condition,
        ring: if state.condition != Condition::Raw && a < p.pores.class_limits_percent[1] {
            Ring::Clear
        } else {
            Ring::Dull
        },
        translucent: state.condition == Condition::Mature
            && state.liquid_volume >= p.appearance.translucent_liquid_volume
            && a < p.appearance.translucent_absorption_percent,
        gloss: match state.glaze {
            None => Gloss::Bare,
            Some(g) if g.seal >= 0.9 => Gloss::Glossy,
            Some(g) if g.seal >= 0.2 => Gloss::Matt,
            Some(_) => Gloss::Rough,
        },
    })
}

#[derive(Debug, Clone, Copy, Default)]
struct Inputs {
    kaolinite: f64,
    quartz: f64,
    microcline: f64,
    albite: f64,
    muscovite: f64,
    calcite: f64,
    water: f64,
}

fn inputs(lot: &Lot) -> Result<Inputs, Error> {
    let mut i = Inputs::default();
    for c in &lot.components {
        match c {
            Component::Phase { species, mol } => {
                let slot = match species {
                    Species::Kaolinite => &mut i.kaolinite,
                    Species::Quartz => &mut i.quartz,
                    Species::Microcline => &mut i.microcline,
                    Species::Albite => &mut i.albite,
                    Species::Muscovite => &mut i.muscovite,
                    Species::Calcite => &mut i.calcite,
                    _ => return Err(Error::Input("a body holds clay, quartz, feldspar and mica")),
                };
                *slot += mol;
            }
            Component::Chemical { formula, mol, .. } if formula == WATER => i.water += mol,
            _ => return Err(Error::Input("a body holds clay, quartz, feldspar and mica")),
        }
    }
    if ![
        i.kaolinite,
        i.quartz,
        i.microcline,
        i.albite,
        i.muscovite,
        i.calcite,
        i.water,
    ]
    .iter()
    .all(|x| x.is_finite() && *x >= 0.0)
    {
        return Err(Error::Input("amounts must be finite and nonnegative"));
    }
    Ok(i)
}

fn ramp(x: f64, from: f64, to: f64) -> f64 {
    ((x - from) / (to - from)).clamp(0.0, 1.0)
}

fn check_settings(s: &FireSettings) -> Result<(), Error> {
    let p = params()?;
    if !(s.temperature_k.is_finite() && s.hold_s.is_finite() && s.hold_s >= 0.0) {
        return Err(Error::Input(
            "temperature and hold must be finite, hold not negative",
        ));
    }
    if s.temperature_k <= crate::metallurgy::thermo::REFERENCE_K
        || s.temperature_k > p.firing.maximum_k
        || s.hold_s > p.firing.maximum_hold_s
    {
        return Err(Error::Range(
            "the kiln runs above 298.15 K up to 1800 K, holds up to 72 h",
        ));
    }
    Ok(())
}

/// Seconds a firing takes: heating and cooling at the kiln's rate and the hold.
pub fn fire_seconds(s: &FireSettings) -> Result<f64, Error> {
    check_settings(s)?;
    let p = params()?;
    Ok(
        2.0 * (s.temperature_k - crate::metallurgy::thermo::REFERENCE_K) / p.firing.rate_k_per_s
            + s.hold_s,
    )
}

struct Reacted {
    components: Vec<Component>,
    released: BTreeMap<String, f64>,
    mullite_share: f64,
    melt_share: f64,
    /// kg of every kind of crystal and glass left, with its density: (kg, kg/m3, is_glass).
    parts: Vec<(f64, f64, bool)>,
    cao_mass_fraction: f64,
}

fn react(
    i: Inputs,
    s: &FireSettings,
    melt_hold_scale_s: f64,
    elements: &ElementTable,
) -> Result<Reacted, Error> {
    let p = params()?;
    let molar = |sp: Species| species_molar_mass(sp, elements);
    let fm = |f: &str| species_molar_mass_formula(f, elements);
    let t = s.temperature_k;
    let hold = s.hold_s;
    let mut released: BTreeMap<String, f64> = BTreeMap::new();

    // Drying and calcination.
    if t >= p.firing.drying_k && i.water > 0.0 {
        *released.entry(WATER.into()).or_insert(0.0) += i.water;
    }
    let cao = if t >= p.firing.calcite_decomposition_k {
        *released.entry(CO2.into()).or_insert(0.0) += i.calcite;
        i.calcite
    } else {
        0.0
    };
    let calcite_left = i.calcite - cao;

    // Kaolinite.
    let (kaolinite_left, mullite, corundum, mut clay_silica, mullite_share) =
        if t >= p.firing.dehydroxylation_k {
            *released.entry(WATER.into()).or_insert(0.0) += 2.0 * i.kaolinite;
            let share = ramp(t, p.mullite.onset_k, p.mullite.plateau_k)
                * (1.0 - (-hold / p.mullite.hold_scale_s).exp());
            let k = i.kaolinite;
            (
                0.0,
                share * k / 3.0,
                (1.0 - share) * k,
                2.0 * k - 2.0 * share * k / 3.0,
                share,
            )
        } else {
            (i.kaolinite, 0.0, 0.0, 0.0, 0.0)
        };

    // The lime of the glaze lowers the melting range.
    let calcined_kg = i.quartz * molar(Species::Quartz)?
        + i.microcline * molar(Species::Microcline)?
        + i.albite * molar(Species::Albite)?
        + i.muscovite * molar(Species::Muscovite)?
        + i.calcite * molar(Species::Lime)?
        + i.kaolinite * (molar(Species::Kaolinite)? - 2.0 * fm(WATER)?);
    let cao_mass_fraction = if calcined_kg > 0.0 {
        i.calcite * molar(Species::Lime)? / calcined_kg
    } else {
        0.0
    };
    let lowering = p.glaze.cao_lowering_k * cao_mass_fraction;

    // The flux melts.
    let mica_in = t >= p.firing.muscovite_dehydroxylation_k;
    let has_flux = i.microcline + i.albite + i.muscovite + i.calcite > 0.0;
    let melt_share = if has_flux {
        ramp(t, p.melt.start_k - lowering, p.melt.full_k - lowering)
            * (1.0 - (-hold / melt_hold_scale_s).exp())
    } else {
        0.0
    };
    let m_m = i.microcline * melt_share;
    let m_a = i.albite * melt_share;
    let m_u = if mica_in {
        i.muscovite * melt_share
    } else {
        0.0
    };
    let m_cao = cao * melt_share;
    if m_u > 0.0 {
        *released.entry(WATER.into()).or_insert(0.0) += m_u;
    }
    let mut glass: BTreeMap<&'static str, f64> = BTreeMap::new();
    glass.insert("K2O", 0.5 * (m_m + m_u));
    glass.insert("Na2O", 0.5 * m_a);
    glass.insert("Al2O3", 0.5 * (m_m + m_a) + 1.5 * m_u);
    glass.insert("SiO2", 3.0 * (m_m + m_a + m_u));
    glass.insert("CaO", m_cao);
    let mut flux_kg = 0.0;
    for (f, mol) in &glass {
        flux_kg += mol * fm(f)?;
    }
    // The silica the melt takes up: free silica of the clay first, then quartz.
    let cap_mol = p.melt.silica_mass_per_flux_mass * flux_kg / fm("SiO2")?;
    let from_clay = cap_mol.min(clay_silica);
    let from_quartz = (cap_mol - from_clay).min(i.quartz).max(0.0);
    clay_silica -= from_clay;
    *glass.get_mut("SiO2").unwrap_or(&mut 0.0) += from_clay + from_quartz;
    let quartz_left = i.quartz - from_quartz;

    // The lot.
    let mut components = Vec::new();
    let mut parts = Vec::new();
    let d = &p.density;
    for (species, mol, rho) in [
        (Species::Kaolinite, kaolinite_left, d.kaolinite),
        (Species::Quartz, quartz_left, d.quartz),
        (Species::Cristobalite, clay_silica, d.cristobalite),
        (Species::Corundum, corundum, d.corundum),
        (Species::Mullite, mullite, d.mullite),
        (Species::Microcline, i.microcline - m_m, d.microcline),
        (Species::Albite, i.albite - m_a, d.albite),
        (Species::Muscovite, i.muscovite - m_u, d.muscovite),
        (Species::Calcite, calcite_left, d.calcite),
        (Species::Lime, cao - m_cao, d.lime),
    ] {
        if mol > 0.0 {
            components.push(Component::Phase { species, mol });
            parts.push((mol * molar(species)?, rho, false));
        }
    }
    let mut glass_kg = 0.0;
    for (formula, record) in ASH_COMPONENT_OXIDES {
        if let Some(&mol) = glass.get(formula)
            && mol > 0.0
        {
            components.push(Component::Chemical {
                record: record.into(),
                formula: formula.into(),
                phase: GLASS_PHASE.into(),
                mol,
            });
            glass_kg += mol * fm(formula)?;
        }
    }
    if glass_kg > 0.0 {
        parts.push((glass_kg, d.glass, true));
    }
    Ok(Reacted {
        components,
        released,
        mullite_share,
        melt_share,
        parts,
        cao_mass_fraction,
    })
}

fn check_balance(
    before: &Lot,
    after: &Lot,
    released: &BTreeMap<String, f64>,
    elements: &ElementTable,
) -> Result<(), Error> {
    let mut want = before.element_mol(elements)?;
    for (f, mol) in released {
        let formula =
            crate::formula::Formula::parse(f, elements).map_err(|e| Error::Data(e.to_string()))?;
        for (e, a) in formula.composition() {
            *want.entry(e.clone()).or_insert(0.0) -= f64::from(*a) * mol;
        }
    }
    let got = after.element_mol(elements)?;
    for e in want.keys().chain(got.keys()) {
        let a = want.get(e).copied().unwrap_or(0.0);
        let b = got.get(e).copied().unwrap_or(0.0);
        if (a - b).abs() > 1e-9 * a.abs().max(b.abs()).max(1e-3) {
            return Err(Error::Balance(format!("{e}: {a} against {b} mol")));
        }
    }
    Ok(())
}

fn state_of(r: &Reacted, s: &FireSettings) -> Result<FiredState, Error> {
    let p = params()?;
    let solid_kg: f64 = r.parts.iter().map(|x| x.0).sum();
    let solid_m3: f64 = r.parts.iter().map(|x| x.0 / x.1).sum();
    let glass_m3: f64 = r.parts.iter().filter(|x| x.2).map(|x| x.0 / x.1).sum();
    if !(solid_kg > 0.0 && solid_m3 > 0.0) {
        return Err(Error::Input("nothing to fire"));
    }
    let liquid = glass_m3 / solid_m3;
    let ceramic = s.temperature_k >= p.firing.dehydroxylation_k;
    let (open, sealed) = if ceramic {
        (
            p.pores.green_porosity * (-liquid / p.pores.closing_liquid_volume).exp(),
            p.pores.sealed_initial
                + p.pores.bloat_per_liquid_volume
                    * (liquid - p.pores.overfire_liquid_volume).max(0.0),
        )
    } else {
        (p.pores.green_porosity, 0.0)
    };
    if open + sealed >= 1.0 {
        return Err(Error::Range("the body bloats beyond the model"));
    }
    let bulk = solid_kg / (solid_m3 / (1.0 - open - sealed));
    let mut state = FiredState {
        settings: *s,
        mullite_share: r.mullite_share,
        melt_share: r.melt_share,
        liquid_volume: liquid,
        open_porosity: open,
        sealed_porosity: sealed,
        bulk_density_kg_per_m3: bulk,
        condition: Condition::Raw,
        glaze: None,
    };
    state.condition = if !ceramic {
        Condition::Raw
    } else if liquid > p.pores.slump_liquid_volume {
        Condition::Slumped
    } else if liquid > p.pores.overfire_liquid_volume {
        Condition::Bloated
    } else if state.absorption_percent()? < p.pores.class_limits_percent[1] {
        Condition::Mature
    } else {
        Condition::Underfired
    };
    Ok(state)
}

/// Fire an unfired body (clay, quartz, feldspar, mica, whiting, water) in the kiln.
pub fn fire(body: &Lot, s: &FireSettings, elements: &ElementTable) -> Result<FireResult, Error> {
    check_settings(s)?;
    let i = inputs(body)?;
    if i.kaolinite + i.quartz + i.microcline + i.albite + i.muscovite + i.calcite <= 0.0 {
        return Err(Error::Input("the body is empty"));
    }
    let r = react(i, s, params()?.melt.hold_scale_s, elements)?;
    let mut lot = Lot::new(MATERIAL_FIRED, "porcelain-kiln", r.components.clone());
    lot.origin = body.origin.clone();
    check_balance(body, &lot, &r.released, elements)?;
    let state = state_of(&r, s)?;
    Ok(FireResult {
        lot,
        state,
        released_mol: r.released,
    })
}

/// Fire a glaze (clay, quartz, feldspar, whiting; a slip in water) on a fired piece. The glaze
/// melts by the same model (its lime lowers the melting range); the piece's own state is not
/// changed except for the film [simplification: the body does not go on vitrifying].
pub fn glaze(
    piece: &FireResult,
    glaze: &Lot,
    s: &FireSettings,
    elements: &ElementTable,
) -> Result<FireResult, Error> {
    let p = params()?;
    check_settings(s)?;
    if piece.state.condition == Condition::Raw
        || piece.lot.material != MATERIAL_FIRED
        || piece.state.glaze.is_some()
    {
        return Err(Error::Input("glaze a fired, unglazed piece"));
    }
    if glaze.material != MATERIAL_GLAZE {
        return Err(Error::Input("not a glaze"));
    }
    let i = inputs(glaze)?;
    let glaze_kg = glaze.mass_kg(elements)?;
    let piece_kg = piece.lot.mass_kg(elements)?;
    let fraction = glaze_kg / piece_kg;
    if !fraction.is_finite() || fraction <= 0.0 {
        return Err(Error::Input("the glaze is empty"));
    }
    if fraction > p.glaze.maximum_mass_fraction {
        return Err(Error::Range("too much glaze: it runs off the piece"));
    }
    let r = react(i, s, p.glaze.melt_hold_scale_s, elements)?;
    let mut fired_glaze = Lot::new(MATERIAL_FIRED, "porcelain-glaze", r.components.clone());
    check_balance(glaze, &fired_glaze, &r.released, elements)?;
    let lot = piece.lot.merged(&{
        fired_glaze.origin = piece.lot.origin.clone();
        fired_glaze
    })?;
    let seal = ramp(r.melt_share, p.glaze.seal_start, p.glaze.seal_full)
        * (fraction / p.glaze.minimum_mass_fraction).min(1.0);
    let mut state = piece.state.clone();
    state.glaze = Some(GlazeRecord {
        settings: *s,
        melt_share: r.melt_share,
        seal,
        mass_fraction: fraction,
    });
    let _ = r.cao_mass_fraction;
    let mut released = piece.released_mol.clone();
    for (f, mol) in r.released {
        *released.entry(f).or_insert(0.0) += mol;
    }
    Ok(FireResult {
        lot,
        state,
        released_mol: released,
    })
}
