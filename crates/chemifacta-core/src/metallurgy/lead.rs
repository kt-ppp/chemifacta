//! MET3a-1 lead: the roast-reaction (air-reduction) method of lead smelting
//! in a reverberatory furnace, and the wet gravimetric lead assay
//! (docs/process/MET3.md, docs/process/MET3a-1.md).
//!
//! The furnace is the equilibrium-bounded batch of MET1b-1's crucible, with
//! no rates: a **roast** stage in air (oxygen supplied as a fraction of what
//! the sulfides need) and a **reaction** stage with the air shut and the
//! furnace gas diluted by the draft to a set SO2 partial pressure.
//!
//! - Roast (T <= 900 K, the last printed PbS row): the sulfides burn in the
//!   order of their driving force (the standard Gibbs energy per mol O2 of
//!   MS + 3/2 O2 -> MO + SO2, USGS Bulletin 2131 rows); the oxygen is used up
//!   in that order [simplification: no kinetics]. PbS gives PbO and PbSO4
//!   in the equilibrium ratio of PbO + SO2 + 1/2 O2 = PbSO4 at the furnace
//!   gas (SO2 at the draft pressure, O2 of the air in the rest).
//! - Reaction: PbS + 2PbO = 3Pb + SO2 (a) and PbS + PbSO4 = 2Pb + 2SO2 (b)
//!   run to the limit of their reagents when the furnace SO2 pressure is
//!   below their **measured** equilibrium pressure at the temperature
//!   (Schenck and Rassbach via Hofman 1918), and not at all when it is above.
//!   Outside the measured temperatures the model answers only when the
//!   pressure's monotonic rise with temperature decides it (below the range
//!   the pressure is lower than the lowest measurement, above it higher than
//!   the highest); otherwise it refuses. No value is extrapolated.
//!
//! Not modelled (reported with every result as `unmodelled`): the
//! irreversible reactions PbS + 3PbSO4 -> 4PbO + 4SO2 and Pb + PbSO4 ->
//! 2PbO + SO2 (no rate data), PbO-SiO2 slag formation, the oxidation of the
//! bullion by air, lead volatilised as fume (the dust is one measured
//! example's mass share, [provisional]), the hearth, and the shell loss of
//! the furnace. The silver of the ore is Ag2S; it is turned to silver by the
//! bullion's lead (Ag2S + Pb = 2Ag + PbS, taken to completion where lead
//! metal is present [simplification: trace, no heat data]).
//!
//! Element balances are exact (the SO2, the air oxygen and the dust are all
//! accounted for); the furnace's heat is the thermodynamic requirement
//! (reactants from 298.15 K, products and furnace gas at the stage
//! temperatures), `None` where a species has no printed rows for the
//! temperature. Deterministic: fixed orders, no randomness.

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, ledger::Ledger};

use super::{
    Error,
    lot::{Component, Lot, molar_mass},
    reduction::AIR_OXYGEN_MOLE_FRACTION,
    thermo::{
        Data, R as GAS_CONSTANT, REFERENCE_K, Species, Thermochemistry, evaluate_data, load_data,
    },
};

pub const SO2_SOURCE: &str = include_str!("../../../../data/metallurgy/lead-so2-equilibrium.toml");
pub const ORE_SOURCE: &str = include_str!("../../../../data/metallurgy/lead-ores.toml");

pub const BULLION_RECORD: &str = "material.lead_bullion";
pub const RESIDUE_RECORD: &str = "material.lead_furnace_residue";
pub const DUST_RECORD: &str = "material.lead_furnace_dust";
pub const ORE_RECORD: &str = "material.galena_ore";

/// The highest temperature the roast is evaluated at: the last printed PbS row, K.
pub const ROAST_MAX_K: f64 = 900.0;
/// The lowest temperature the roast is evaluated at, K [provisional: no
/// kinetic data; the sources put the first sulfate reactions near 550 C].
pub const ROAST_MIN_K: f64 = 773.15;
/// Reaction stage temperatures the model considers, K (the measured
/// pressures span 882-1143 K; outside them only a monotonic decision stands).
pub const REACT_MIN_K: f64 = 800.0;
pub const REACT_MAX_K: f64 = 1200.0;
/// Furnace gas SO2 partial pressures the draft can set, bar [provisional].
pub const SO2_MIN_BAR: f64 = 1.0e-3;
pub const SO2_MAX_BAR: f64 = 0.5;
/// Oxygen supplied as a fraction of what burns every sulfide to oxide and
/// SO2, at most this [provisional].
pub const AIR_RATIO_MAX: f64 = 1.5;
/// Mass of the dust carried out as a share of the charge: one measured
/// example, a Silesian reverberatory furnace in 1865, 275 lb dust from
/// 10 000 lb ore (Hofman p.92, OCR) [provisional, not verified on the page].
pub const DUST_SHARE_OF_CHARGE: f64 = 0.0275;
/// Heating the furnace, tapping and cooling, s [provisional].
pub const HEAT_UP_S: f64 = 7200.0;
pub const TAP_AND_COOL_S: f64 = 3600.0;

/// A reagent below this share of the furnace's lead does not decide the
/// reaction stage [simplification: it stays where it is].
const MATERIAL_SHARE: f64 = 1.0e-6;

const MMHG_BAR: f64 = 133.322_368e-5;

/// Things the model leaves out; reported with every result.
pub const UNMODELLED: [&str; 6] = [
    "irreversible sulfate reactions (PbS+3PbSO4, Pb+PbSO4)",
    "PbO-SiO2 slag formation",
    "oxidation of the bullion by air",
    "lead fume (dust is a measured mass share)",
    "reaction rates (extents are bounded by equilibrium and reagents)",
    "heat of the Ag2S trace, hearth and shell losses",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LeadSpecies {
    Lead,
    Silver,
    Galena,
    Litharge,
    Anglesite,
    Sphalerite,
    Zincite,
    SulfurDioxide,
    Pyrite,
}

impl LeadSpecies {
    pub const ALL: [Self; 9] = [
        Self::Lead,
        Self::Silver,
        Self::Galena,
        Self::Litharge,
        Self::Anglesite,
        Self::Sphalerite,
        Self::Zincite,
        Self::SulfurDioxide,
        Self::Pyrite,
    ];

    pub const fn formula(self) -> &'static str {
        match self {
            Self::Lead => "Pb",
            Self::Silver => "Ag",
            Self::Galena => "PbS",
            Self::Litharge => "PbO",
            Self::Anglesite => "PbSO4",
            Self::Sphalerite => "ZnS",
            Self::Zincite => "ZnO",
            Self::SulfurDioxide => "SO2",
            Self::Pyrite => "FeS2",
        }
    }

    /// Ledger record of the species.
    pub const fn record(self) -> &'static str {
        match self {
            Self::Lead => "substance.lead",
            Self::Silver => "substance.silver",
            Self::Galena => "substance.galena",
            Self::Litharge => "substance.lead_oxide",
            Self::Anglesite => "substance.anglesite",
            Self::Sphalerite => "substance.sphalerite",
            Self::Zincite => "substance.zincite",
            Self::SulfurDioxide => "species.legacy_055",
            Self::Pyrite => "species.legacy_071",
        }
    }

    const fn branch_keys(self) -> &'static [&'static str] {
        match self {
            Self::Lead => &["lead", "lead_liquid"],
            Self::Silver => &["silver", "silver_liquid"],
            Self::Galena => &["galena"],
            Self::Litharge => &["litharge"],
            Self::Anglesite => &["anglesite"],
            Self::Sphalerite => &["sphalerite"],
            Self::Zincite => &["zincite"],
            Self::SulfurDioxide => &["sulfur_dioxide"],
            Self::Pyrite => &["pyrite"],
        }
    }
}

/// A substance of the lead furnace's heat balance: one of the lead-system
/// species or one of the MET1 species.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sub {
    Lead(LeadSpecies),
    Base(Species),
}

/// USGS rows of the lead system next to the MET1 thermochemistry.
#[derive(Debug, Clone)]
pub struct LeadThermo {
    own: BTreeMap<LeadSpecies, Data>,
    base: Thermochemistry,
}

impl LeadThermo {
    pub fn builtin() -> Result<Self, Error> {
        let ledger = Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
        Self::from_ledger(&ledger)
    }

    pub fn from_ledger(ledger: &Ledger) -> Result<Self, Error> {
        let mut own = BTreeMap::new();
        for s in LeadSpecies::ALL {
            let mut d = load_data(ledger, s.branch_keys())?;
            if s == LeadSpecies::Sphalerite {
                // Printed relative to ideal S2 gas; every other species here
                // is relative to orthorhombic sulfur, whose difference per S
                // is half the formation enthalpy of S2 (g).
                let s2 = ledger
                    .property("usgs.s2_gas.formation_enthalpy")
                    .ok_or_else(|| Error::Data("missing S2 gas formation enthalpy".into()))?;
                d.shift_formation(0.5 * s2.values[0]);
            }
            own.insert(s, d);
        }
        Ok(Self {
            own,
            base: Thermochemistry::from_ledger(ledger)?,
        })
    }

    /// Printed range of a lead-system species, K.
    pub fn range(&self, s: LeadSpecies) -> (f64, f64) {
        self.own[&s].range()
    }

    fn point(&self, sub: Sub, kelvin: f64) -> Result<(f64, f64), Error> {
        let p = match sub {
            Sub::Lead(s) => evaluate_data(&self.own[&s], kelvin, false)?,
            Sub::Base(s) => self.base.at(s, kelvin)?,
        };
        Ok((p.enthalpy_j_per_mol, p.entropy_j_per_mol_k))
    }

    /// Absolute enthalpy of a lead-system species (formation enthalpy at
    /// 298.15 K plus the printed increment), J/mol.
    pub fn enthalpy_of(&self, s: LeadSpecies, kelvin: f64) -> Result<f64, Error> {
        self.enthalpy(Sub::Lead(s), kelvin)
    }

    /// Absolute enthalpy of a MET1 species (formation enthalpy at 298.15 K
    /// plus the printed increment), J/mol; MET2b-2 reads the copper roast's
    /// oxygen, hematite and inert solids through it.
    pub fn base_enthalpy_of(&self, s: Species, kelvin: f64) -> Result<f64, Error> {
        self.enthalpy(Sub::Base(s), kelvin)
    }

    /// Absolute enthalpy (formation enthalpy at 298.15 K plus the increment), J/mol.
    fn enthalpy(&self, sub: Sub, kelvin: f64) -> Result<f64, Error> {
        Ok(self.point(sub, kelvin)?.0)
    }

    /// MET3b-1: the melting point (K) and the heat of fusion (J/mol) of lead,
    /// from the two printed rows at the melting point (USGS B2131: the crystal
    /// and the liquid row at 600.6 K differ by the heat of fusion).
    pub fn lead_fusion(&self) -> Result<(f64, f64), Error> {
        let d = &self.own[&LeadSpecies::Lead];
        let tm = d
            .first_junction()
            .ok_or(Error::Data("lead has no liquid rows".into()))?;
        let solid = evaluate_data(d, tm, true)?;
        let liquid = evaluate_data(d, tm, false)?;
        Ok((tm, liquid.enthalpy_j_per_mol - solid.enthalpy_j_per_mol))
    }

    /// MET3b-1: the enthalpy of a lead-system species on its crystal rows
    /// (`liquid` false) or its liquid rows (true) at `kelvin`, J/mol. The
    /// liquid rows start at the melting point.
    pub fn enthalpy_on_branch(
        &self,
        s: LeadSpecies,
        kelvin: f64,
        liquid: bool,
    ) -> Result<f64, Error> {
        Ok(evaluate_data(&self.own[&s], kelvin, !liquid)?.enthalpy_j_per_mol)
    }

    /// MET3b-1: the heat capacity of a lead-system species at `kelvin` on its
    /// crystal rows (`liquid` false) or its liquid rows, J/(mol K).
    pub fn heat_capacity_on_branch(
        &self,
        s: LeadSpecies,
        kelvin: f64,
        liquid: bool,
    ) -> Result<f64, Error> {
        Ok(evaluate_data(&self.own[&s], kelvin, !liquid)?.heat_capacity_j_per_mol_k)
    }

    /// MET3b-1: the absolute enthalpy of one of the base (MET1) species, J/mol.
    pub fn base_enthalpy(&self, s: Species, kelvin: f64) -> Result<f64, Error> {
        self.enthalpy(Sub::Base(s), kelvin)
    }

    /// Gibbs energy at 1 bar, J/mol.
    fn gibbs(&self, sub: Sub, kelvin: f64) -> Result<f64, Error> {
        let (h, s) = self.point(sub, kelvin)?;
        Ok(h - kelvin * s)
    }

    /// MET4: the Gibbs energy at 1 bar of a lead-system species, J/mol.
    pub(crate) fn gibbs_of(&self, s: LeadSpecies, kelvin: f64) -> Result<f64, Error> {
        self.gibbs(Sub::Lead(s), kelvin)
    }

    /// MET4: the Gibbs energy at 1 bar of a MET1 species, J/mol.
    pub(crate) fn base_gibbs_of(&self, s: Species, kelvin: f64) -> Result<f64, Error> {
        self.gibbs(Sub::Base(s), kelvin)
    }

    /// Standard Gibbs energy of PbO + SO2 + 1/2 O2 = PbSO4, J/mol (<= 1000 K).
    pub fn sulfate_formation_gibbs(&self, kelvin: f64) -> Result<f64, Error> {
        let g = |s| self.gibbs(s, kelvin);
        Ok(g(Sub::Lead(LeadSpecies::Anglesite))?
            - g(Sub::Lead(LeadSpecies::Litharge))?
            - g(Sub::Lead(LeadSpecies::SulfurDioxide))?
            - 0.5 * g(Sub::Base(Species::Oxygen))?)
    }

    /// Standard Gibbs energy of MS + 3/2 O2 -> MO + SO2 per mol O2 for the
    /// three sulfides of the roast (lead, zinc; pyrite 11/4 O2 to 1/2 Fe2O3 + 2 SO2).
    fn burning_gibbs_per_o2(&self, ore: Burner, kelvin: f64) -> Result<f64, Error> {
        let g = |s| self.gibbs(s, kelvin);
        let so2 = g(Sub::Lead(LeadSpecies::SulfurDioxide))?;
        let o2 = g(Sub::Base(Species::Oxygen))?;
        Ok(match ore {
            Burner::Lead => {
                (g(Sub::Lead(LeadSpecies::Litharge))? + so2
                    - g(Sub::Lead(LeadSpecies::Galena))?
                    - 1.5 * o2)
                    / 1.5
            }
            Burner::Zinc => {
                (g(Sub::Lead(LeadSpecies::Zincite))? + so2
                    - g(Sub::Lead(LeadSpecies::Sphalerite))?
                    - 1.5 * o2)
                    / 1.5
            }
            Burner::Iron => {
                (0.5 * g(Sub::Base(Species::Hematite))? + 2.0 * so2
                    - g(Sub::Lead(LeadSpecies::Pyrite))?
                    - 2.75 * o2)
                    / 2.75
            }
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Burner {
    Lead,
    Zinc,
    Iron,
}

/// The two reversible reactions with measured SO2 pressures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reaction {
    /// PbS + 2PbO = 3Pb + SO2.
    LeadOxideAndSulfide,
    /// PbS + PbSO4 = 2Pb + 2SO2.
    LeadSulfateAndSulfide,
}

/// Measured SO2 equilibrium pressures: ln p linear in 1/T between the
/// measurements; nothing outside them.
#[derive(Debug, Clone)]
pub struct So2Equilibrium {
    a: Vec<(f64, f64)>,
    b: Vec<(f64, f64)>,
}

#[derive(Deserialize)]
struct So2File {
    mmhg_pa: f64,
    reaction: Vec<So2Reaction>,
}

#[derive(Deserialize)]
struct So2Reaction {
    id: String,
    points: Vec<[f64; 2]>,
}

/// The decision about a reaction at a furnace condition.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Verdict {
    /// The furnace SO2 pressure is below the equilibrium pressure: it runs.
    Runs,
    /// The furnace SO2 pressure is above the equilibrium pressure: it does not.
    Blocked,
}

impl So2Equilibrium {
    pub fn builtin() -> Result<Self, Error> {
        static E: OnceLock<Result<So2Equilibrium, String>> = OnceLock::new();
        E.get_or_init(|| Self::parse(SO2_SOURCE).map_err(|e| e.to_string()))
            .clone()
            .map_err(Error::Data)
    }

    fn parse(text: &str) -> Result<Self, Error> {
        let file: So2File =
            toml::from_str(text).map_err(|e| Error::Data(format!("lead SO2 data: {e}")))?;
        let _ = file.mmhg_pa;
        let mut a = None;
        let mut b = None;
        for r in file.reaction {
            // Celsius and mmHg of the source to K and bar.
            let pts: Vec<(f64, f64)> = r
                .points
                .iter()
                .map(|p| (p[0] + 273.15, p[1] * MMHG_BAR))
                .collect();
            if pts.len() < 2 || pts.windows(2).any(|w| w[1].0 <= w[0].0 || w[1].1 <= w[0].1) {
                return Err(Error::Data("lead SO2 data: points must rise".into()));
            }
            match r.id.as_str() {
                "a" => a = Some(pts),
                "b" => b = Some(pts),
                _ => return Err(Error::Data("lead SO2 data: unknown reaction".into())),
            }
        }
        Ok(Self {
            a: a.ok_or_else(|| Error::Data("lead SO2 data: reaction a missing".into()))?,
            b: b.ok_or_else(|| Error::Data("lead SO2 data: reaction b missing".into()))?,
        })
    }

    fn points(&self, r: Reaction) -> &[(f64, f64)] {
        match r {
            Reaction::LeadOxideAndSulfide => &self.a,
            Reaction::LeadSulfateAndSulfide => &self.b,
        }
    }

    /// The measured temperature range, K.
    pub fn range(&self, r: Reaction) -> (f64, f64) {
        let p = self.points(r);
        (p[0].0, p[p.len() - 1].0)
    }

    /// The measured SO2 pressure (bar) at a temperature inside the measured
    /// range; `Err(Range)` outside.
    pub fn pressure_bar(&self, r: Reaction, kelvin: f64) -> Result<f64, Error> {
        let p = self.points(r);
        let (lo, hi) = self.range(r);
        if !(kelvin.is_finite() && (lo..=hi).contains(&kelvin)) {
            return Err(Error::Range(
                "temperature outside the measured SO2 pressures",
            ));
        }
        let i = p.partition_point(|x| x.0 < kelvin).max(1);
        let (a, b) = (p[i - 1], p[i]);
        let w = (1.0 / kelvin - 1.0 / a.0) / (1.0 / b.0 - 1.0 / a.0);
        Ok((a.1.ln() + (b.1.ln() - a.1.ln()) * w).exp())
    }

    /// Whether a reaction runs in a furnace gas with SO2 at `p_bar`. Inside
    /// the measured range by the interpolated pressure; outside it only if
    /// the pressure's monotonic rise with temperature decides (the pressure
    /// is below the lowest measurement under the range and above the highest
    /// over it); otherwise `Err(Range)`.
    pub fn verdict(&self, r: Reaction, kelvin: f64, p_bar: f64) -> Result<Verdict, Error> {
        if !(kelvin.is_finite() && p_bar.is_finite() && p_bar > 0.0) {
            return Err(Error::Input("temperature and pressure must be positive"));
        }
        let p = self.points(r);
        let (lo, hi) = self.range(r);
        if kelvin < lo {
            // The equilibrium pressure here is below the lowest measurement.
            return if p_bar >= p[0].1 {
                Ok(Verdict::Blocked)
            } else {
                Err(Error::Range("below the measured SO2 pressures"))
            };
        }
        if kelvin > hi {
            // The equilibrium pressure here is above the highest measurement.
            return if p_bar < p[p.len() - 1].1 {
                Ok(Verdict::Runs)
            } else {
                Err(Error::Range("above the measured SO2 pressures"))
            };
        }
        Ok(if p_bar < self.pressure_bar(r, kelvin)? {
            Verdict::Runs
        } else {
            Verdict::Blocked
        })
    }
}

/// Amounts of the substances of a lead charge or product, mol.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Amounts {
    pub pb: f64,
    pub pbs: f64,
    pub pbo: f64,
    pub pbso4: f64,
    pub zns: f64,
    pub zno: f64,
    pub fes2: f64,
    pub fe2o3: f64,
    pub sio2: f64,
    pub ag: f64,
    pub ag2s: f64,
}

type Item = (
    &'static str,
    &'static str,
    &'static str,
    fn(&Amounts) -> f64,
);

const ITEMS: [Item; 11] = [
    ("substance.lead", "Pb", "l", |a| a.pb),
    ("substance.silver", "Ag", "s", |a| a.ag),
    ("substance.galena", "PbS", "s", |a| a.pbs),
    ("substance.lead_oxide", "PbO", "s", |a| a.pbo),
    ("substance.anglesite", "PbSO4", "s", |a| a.pbso4),
    ("substance.sphalerite", "ZnS", "s", |a| a.zns),
    ("substance.zincite", "ZnO", "s", |a| a.zno),
    ("species.legacy_071", "FeS2", "s", |a| a.fes2),
    ("species.legacy_072", "Fe2O3", "s", |a| a.fe2o3),
    ("substance.quartz", "SiO2", "s", |a| a.sio2),
    ("substance.silver_sulfide", "Ag2S", "s", |a| a.ag2s),
];

impl Amounts {
    /// The charge a lot makes. Only the substances of the lead furnace are
    /// accepted; anything else is refused (never lumped).
    pub fn of_lot(lot: &Lot) -> Result<Self, Error> {
        let mut a = Self::default();
        for c in &lot.components {
            match c {
                Component::Phase {
                    species: Species::Quartz,
                    mol,
                } => a.sio2 += mol,
                Component::Phase {
                    species: Species::Hematite,
                    mol,
                } => a.fe2o3 += mol,
                Component::Chemical { formula, mol, .. } => match formula.as_str() {
                    "Pb" => a.pb += mol,
                    "Ag" => a.ag += mol,
                    "PbS" => a.pbs += mol,
                    "PbO" => a.pbo += mol,
                    "PbSO4" => a.pbso4 += mol,
                    "ZnS" => a.zns += mol,
                    "ZnO" => a.zno += mol,
                    "FeS2" => a.fes2 += mol,
                    "Fe2O3" => a.fe2o3 += mol,
                    "SiO2" => a.sio2 += mol,
                    "Ag2S" => a.ag2s += mol,
                    _ => return Err(Error::Input("the lead furnace does not take this material")),
                },
                _ => return Err(Error::Input("the lead furnace does not take this material")),
            }
        }
        Ok(a)
    }

    fn scaled(&self, f: f64) -> Self {
        Self {
            pb: self.pb * f,
            pbs: self.pbs * f,
            pbo: self.pbo * f,
            pbso4: self.pbso4 * f,
            zns: self.zns * f,
            zno: self.zno * f,
            fes2: self.fes2 * f,
            fe2o3: self.fe2o3 * f,
            sio2: self.sio2 * f,
            ag: self.ag * f,
            ag2s: self.ag2s * f,
        }
    }

    fn minus(&self, o: &Self) -> Self {
        let d = |x: f64, y: f64| (x - y).max(0.0);
        Self {
            pb: d(self.pb, o.pb),
            pbs: d(self.pbs, o.pbs),
            pbo: d(self.pbo, o.pbo),
            pbso4: d(self.pbso4, o.pbso4),
            zns: d(self.zns, o.zns),
            zno: d(self.zno, o.zno),
            fes2: d(self.fes2, o.fes2),
            fe2o3: d(self.fe2o3, o.fe2o3),
            sio2: d(self.sio2, o.sio2),
            ag: d(self.ag, o.ag),
            ag2s: d(self.ag2s, o.ag2s),
        }
    }

    /// Lead in all its forms, mol.
    pub fn lead(&self) -> f64 {
        self.pb + self.pbs + self.pbo + self.pbso4
    }

    /// Silver in all its forms, mol.
    pub fn silver(&self) -> f64 {
        self.ag + 2.0 * self.ag2s
    }

    /// The lot of these amounts (components in a fixed order, only those present).
    pub fn lot(&self, material: &str, origin: &str) -> Lot {
        let components = ITEMS
            .iter()
            .filter_map(|(record, formula, phase, get)| {
                let mol = get(self);
                (mol > 0.0).then(|| Component::Chemical {
                    record: (*record).into(),
                    formula: (*formula).into(),
                    phase: (*phase).into(),
                    mol,
                })
            })
            .collect();
        Lot::new(material, origin, components)
    }

    fn mass_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        let mut m = 0.0;
        for (_, formula, _, get) in ITEMS {
            m += get(self) * molar_mass(formula, elements)?;
        }
        Ok(m)
    }

    /// Enthalpy at `kelvin`, J. The Ag2S trace has no data and counts nothing.
    fn enthalpy_j(&self, t: &LeadThermo, kelvin: f64) -> Result<f64, Error> {
        use LeadSpecies as L;
        let h = |s: Sub| t.enthalpy(s, kelvin);
        let mut e = 0.0;
        for (mol, sub) in [
            (self.pb, Sub::Lead(L::Lead)),
            (self.ag, Sub::Lead(L::Silver)),
            (self.pbs, Sub::Lead(L::Galena)),
            (self.pbo, Sub::Lead(L::Litharge)),
            (self.pbso4, Sub::Lead(L::Anglesite)),
            (self.zns, Sub::Lead(L::Sphalerite)),
            (self.zno, Sub::Lead(L::Zincite)),
            (self.fes2, Sub::Lead(L::Pyrite)),
            (self.fe2o3, Sub::Base(Species::Hematite)),
            (self.sio2, Sub::Base(Species::Quartz)),
        ] {
            if mol > 0.0 {
                e += mol * h(sub)?;
            }
        }
        Ok(e)
    }
}

/// Settings of one reverberatory batch.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReverbSettings {
    /// Roast temperature, K (773.15 to 900).
    pub roast_k: f64,
    /// Oxygen supplied to the roast as a fraction of what burns every
    /// sulfide of the charge to oxide and SO2 (0 to 1.5).
    pub air_ratio: f64,
    /// Time held at the roast temperature, s.
    pub roast_hold_s: f64,
    /// Reaction stage temperature, K (800 to 1200).
    pub react_k: f64,
    /// SO2 partial pressure of the furnace gas in the reaction stage, bar.
    pub so2_bar: f64,
    /// Time held at the reaction temperature, s.
    pub react_hold_s: f64,
}

impl ReverbSettings {
    pub fn validate(&self) -> Result<(), Error> {
        let ok = |x: f64, lo: f64, hi: f64| x.is_finite() && (lo..=hi).contains(&x);
        if !ok(self.roast_k, ROAST_MIN_K, ROAST_MAX_K) {
            return Err(Error::Range(
                "roast temperature outside 773.15-900 K (the printed PbS rows end at 900 K)",
            ));
        }
        if !ok(self.air_ratio, 0.0, AIR_RATIO_MAX) {
            return Err(Error::Input("air ratio must be between 0 and 1.5"));
        }
        if !ok(self.react_k, REACT_MIN_K, REACT_MAX_K) {
            return Err(Error::Range("reaction temperature outside 800-1200 K"));
        }
        if !ok(self.so2_bar, SO2_MIN_BAR, SO2_MAX_BAR) {
            return Err(Error::Input("furnace SO2 pressure outside 0.001-0.5 bar"));
        }
        if !(self.roast_hold_s.is_finite()
            && self.roast_hold_s >= 0.0
            && self.react_hold_s.is_finite()
            && self.react_hold_s >= 0.0)
        {
            return Err(Error::Input("hold times must be nonnegative"));
        }
        Ok(())
    }

    /// The bench time of the whole batch, s.
    pub fn seconds(&self) -> Result<f64, Error> {
        self.validate()?;
        Ok(HEAT_UP_S + self.roast_hold_s + self.react_hold_s + TAP_AND_COOL_S)
    }
}

/// What the roast did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoastStage {
    pub o2_in_mol: f64,
    pub o2_out_mol: f64,
    pub n2_mol: f64,
    pub so2_out_mol: f64,
    /// Sulfides burnt, mol, in the order they were burnt.
    pub burnt: Vec<(String, f64)>,
    /// Share of the burnt PbS that became PbSO4 (the rest PbO).
    pub sulfate_share: f64,
    /// Heat the furnace needs, J; None where a species lacks printed rows.
    pub heat_j: Option<f64>,
}

/// What the reaction stage did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReactStage {
    /// None when the reagent of the reaction is not in the furnace.
    pub verdict_a: Option<Verdict>,
    pub verdict_b: Option<Verdict>,
    /// Reactions of (a) and (b), mol.
    pub extent_a_mol: f64,
    pub extent_b_mol: f64,
    /// Ag2S turned to silver by the lead, mol.
    pub silver_sulfide_reduced_mol: f64,
    pub so2_out_mol: f64,
    pub n2_draft_mol: f64,
    pub heat_j: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReverbResult {
    pub settings: ReverbSettings,
    pub roast: RoastStage,
    pub react: ReactStage,
    pub bullion: Amounts,
    pub residue: Amounts,
    pub dust: Amounts,
    /// Elements the bench gained (+) from or gave (-) to the room (the air
    /// oxygen and the furnace gas SO2; nitrogen and unused oxygen pass through).
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
    /// Lead of the charge that is metallic lead in the bullion.
    pub lead_recovery: f64,
    /// Silver of the charge that is in the bullion.
    pub silver_recovery: f64,
    pub unmodelled: Vec<String>,
}

/// The reverberatory batch (see the module text).
pub fn reverberatory(
    charge: &Lot,
    settings: &ReverbSettings,
    thermo: &LeadThermo,
    so2: &So2Equilibrium,
    elements: &ElementTable,
) -> Result<ReverbResult, Error> {
    settings.validate()?;
    charge.validate(elements)?;
    let a0 = Amounts::of_lot(charge)?;
    let mass0 = a0.mass_kg(elements)?;
    if !(mass0.is_finite() && mass0 > 0.0) {
        return Err(Error::Input("an empty charge cannot be fired"));
    }
    // --- roast ---
    let t1 = settings.roast_k;
    let o2_full = 1.5 * a0.pbs + 1.5 * a0.zns + 2.75 * a0.fes2;
    let o2_in = settings.air_ratio * o2_full;
    let n2 = o2_in * (1.0 - AIR_OXYGEN_MOLE_FRACTION) / AIR_OXYGEN_MOLE_FRACTION;
    let p_o2 = AIR_OXYGEN_MOLE_FRACTION * (1.0 - settings.so2_bar);
    let ratio = (-thermo.sulfate_formation_gibbs(t1)? / (GAS_CONSTANT * t1)).exp()
        * settings.so2_bar
        * p_o2.sqrt();
    let sulfate_share = ratio / (1.0 + ratio);
    let mut order = [Burner::Lead, Burner::Zinc, Burner::Iron];
    let mut gibbs = BTreeMap::new();
    for b in order {
        gibbs.insert(b, thermo.burning_gibbs_per_o2(b, t1)?);
    }
    order.sort_by(|x, y| gibbs[x].total_cmp(&gibbs[y]).then(x.cmp(y)));
    let mut a1 = a0;
    let mut o2_left = o2_in;
    let mut so2_roast = 0.0;
    let mut burnt = Vec::new();
    for b in order {
        match b {
            Burner::Lead => {
                let need = 1.5 + 0.5 * sulfate_share;
                let take = a1.pbs.min(o2_left / need);
                a1.pbs -= take;
                a1.pbso4 += take * sulfate_share;
                a1.pbo += take * (1.0 - sulfate_share);
                o2_left -= take * need;
                so2_roast += take * (1.0 - sulfate_share);
                burnt.push(("PbS".to_owned(), take));
            }
            Burner::Zinc => {
                let take = a1.zns.min(o2_left / 1.5);
                a1.zns -= take;
                a1.zno += take;
                o2_left -= take * 1.5;
                so2_roast += take;
                burnt.push(("ZnS".to_owned(), take));
            }
            Burner::Iron => {
                let take = a1.fes2.min(o2_left / 2.75);
                a1.fes2 -= take;
                a1.fe2o3 += 0.5 * take;
                o2_left -= take * 2.75;
                so2_roast += 2.0 * take;
                burnt.push(("FeS2".to_owned(), take));
            }
        }
    }
    let o2_left = o2_left.max(0.0);
    // Dust leaves with the draft at the roast temperature.
    let solids_mass = a1.mass_kg(elements)?;
    let dust_share = (DUST_SHARE_OF_CHARGE * mass0 / solids_mass).min(1.0);
    let dust = a1.scaled(dust_share);
    let a2 = a1.minus(&dust);

    // --- reaction (air shut) ---
    // A reaction is decided only when its reagent is present; a refusal
    // (outside the measured pressures with no monotonic answer) refuses the
    // whole batch.
    let present = |mol: f64| mol > MATERIAL_SHARE * a2.lead();
    let verdict_a = if present(a2.pbs) && present(a2.pbo) {
        Some(so2.verdict(
            Reaction::LeadOxideAndSulfide,
            settings.react_k,
            settings.so2_bar,
        )?)
    } else {
        None
    };
    let verdict_b = if present(a2.pbs) && present(a2.pbso4) {
        Some(so2.verdict(
            Reaction::LeadSulfateAndSulfide,
            settings.react_k,
            settings.so2_bar,
        )?)
    } else {
        None
    };
    let run_a = verdict_a == Some(Verdict::Runs);
    let run_b = verdict_b == Some(Verdict::Runs);
    let max_a = if run_a { a2.pbs.min(a2.pbo / 2.0) } else { 0.0 };
    let max_b = if run_b { a2.pbs.min(a2.pbso4) } else { 0.0 };
    let (max_a, max_b) = (max_a.max(0.0), max_b.max(0.0));
    let (xa, xb) = if max_a + max_b <= a2.pbs {
        (max_a, max_b)
    } else {
        let f = a2.pbs / (max_a + max_b);
        (max_a * f, max_b * f)
    };
    let mut a3 = a2;
    a3.pbs -= xa + xb;
    a3.pbo -= 2.0 * xa;
    a3.pbso4 -= xb;
    a3.pb += 3.0 * xa + 2.0 * xb;
    let so2_react = xa + 2.0 * xb;
    // Silver sulfide to silver by the bullion's lead.
    let y = a3.ag2s.min(a3.pb);
    a3.ag2s -= y;
    a3.pb -= y;
    a3.pbs += y;
    a3.ag += 2.0 * y;
    let n2_draft = so2_react * (1.0 - settings.so2_bar) / settings.so2_bar;

    // Products: the bullion carries the metals, the residue the rest.
    let bullion = Amounts {
        pb: a3.pb,
        ag: a3.ag,
        ..Amounts::default()
    };
    let residue = Amounts {
        pb: 0.0,
        ag: 0.0,
        ..a3
    };

    // --- heat ---
    let heat1 = (|| -> Result<f64, Error> {
        let h = |s: Sub, k: f64| thermo.enthalpy(s, k);
        let hot = a1.enthalpy_j(thermo, t1)?
            + so2_roast * h(Sub::Lead(LeadSpecies::SulfurDioxide), t1)?
            + o2_left * h(Sub::Base(Species::Oxygen), t1)?
            + n2 * h(Sub::Base(Species::Nitrogen), t1)?;
        let cold = a0.enthalpy_j(thermo, REFERENCE_K)?
            + o2_in * h(Sub::Base(Species::Oxygen), REFERENCE_K)?
            + n2 * h(Sub::Base(Species::Nitrogen), REFERENCE_K)?;
        Ok(hot - cold)
    })()
    .ok();
    let t2 = settings.react_k;
    let heat2 = (|| -> Result<f64, Error> {
        let h = |s: Sub, k: f64| thermo.enthalpy(s, k);
        let hot = a3.enthalpy_j(thermo, t2)?
            + so2_react * h(Sub::Lead(LeadSpecies::SulfurDioxide), t2)?
            + n2_draft * h(Sub::Base(Species::Nitrogen), t2)?;
        let cold =
            a2.enthalpy_j(thermo, t1)? + n2_draft * h(Sub::Base(Species::Nitrogen), REFERENCE_K)?;
        Ok(hot - cold)
    })()
    .ok();

    // --- accounting ---
    let so2_total = so2_roast + so2_react;
    let o2_used = o2_in - o2_left;
    let mut exchange = BTreeMap::new();
    exchange.insert("S".to_owned(), -so2_total);
    exchange.insert("O".to_owned(), 2.0 * o2_used - 2.0 * so2_total);
    let lead0 = a0.lead();
    let silver0 = a0.silver();
    Ok(ReverbResult {
        settings: *settings,
        roast: RoastStage {
            o2_in_mol: o2_in,
            o2_out_mol: o2_left,
            n2_mol: n2,
            so2_out_mol: so2_roast,
            burnt,
            sulfate_share,
            heat_j: heat1,
        },
        react: ReactStage {
            verdict_a,
            verdict_b,
            extent_a_mol: xa,
            extent_b_mol: xb,
            silver_sulfide_reduced_mol: y,
            so2_out_mol: so2_react,
            n2_draft_mol: n2_draft,
            heat_j: heat2,
        },
        bullion,
        residue,
        dust,
        atmosphere_exchange_mol: exchange,
        lead_recovery: if lead0 > 0.0 { bullion.pb / lead0 } else { 0.0 },
        silver_recovery: if silver0 > 0.0 {
            bullion.silver() / silver0
        } else {
            0.0
        },
        unmodelled: UNMODELLED.iter().map(|s| (*s).to_owned()).collect(),
    })
}

/// A lead ore sample: mass fractions of the ore (the rest is quartz).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct OreSample {
    pub id: String,
    pub pbs: f64,
    pub zns: f64,
    pub fes2: f64,
    pub ag2s: f64,
}

#[derive(Deserialize)]
struct OreFile {
    ore: Vec<OreSample>,
}

/// The ore samples of the data file.
pub fn ore_samples() -> Result<Vec<OreSample>, Error> {
    let f: OreFile =
        toml::from_str(ORE_SOURCE).map_err(|e| Error::Data(format!("lead ores: {e}")))?;
    for o in &f.ore {
        let sum = o.pbs + o.zns + o.fes2 + o.ag2s;
        if ![o.pbs, o.zns, o.fes2, o.ag2s]
            .iter()
            .all(|x| (0.0..=1.0).contains(x))
            || sum >= 1.0
        {
            return Err(Error::Data(format!("lead ore {}: fractions", o.id)));
        }
    }
    Ok(f.ore)
}

/// A lot of `mass_kg` of an ore sample (galena, sphalerite, pyrite, silver
/// sulfide and quartz gangue as definite components).
pub fn ore_lot(id: &str, mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    if !(mass_kg.is_finite() && mass_kg > 0.0) {
        return Err(Error::Input("lot mass must be positive"));
    }
    let sample = ore_samples()?
        .into_iter()
        .find(|o| o.id == id)
        .ok_or(Error::Input("unknown lead ore sample"))?;
    let mol = |fraction: f64, formula: &str| -> Result<f64, Error> {
        Ok(fraction * mass_kg / molar_mass(formula, elements)?)
    };
    let quartz = 1.0 - sample.pbs - sample.zns - sample.fes2 - sample.ag2s;
    let a = Amounts {
        pbs: mol(sample.pbs, "PbS")?,
        zns: mol(sample.zns, "ZnS")?,
        fes2: mol(sample.fes2, "FeS2")?,
        ag2s: mol(sample.ag2s, "Ag2S")?,
        sio2: mol(quartz, "SiO2")?,
        ..Amounts::default()
    };
    Ok(a.lot(ORE_RECORD, &format!("lead-ore:{id}")))
}

/// The wet gravimetric lead assay of a sample (dissolve, precipitate as
/// PbSO4 with sulfuric acid, filter, wash, dry, weigh): the whole lead of
/// the sample is weighed as PbSO4, the rest goes to the filtrate. The
/// solubility of PbSO4 (about 4.5 mg/L), co-precipitation and losses on the
/// paper are not modelled [simplification]; the balance's reading error is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeadAssay {
    /// PbSO4 precipitated, mol (= the lead of the sample).
    pub pbso4_mol: f64,
    pub pbso4_kg: f64,
    pub sample_kg: f64,
    /// Elements the sample's lot gave up to the filtrate and drain (+) and
    /// the precipitant's sulfate taken in (-): the bench's exchange is the
    /// negative of this plus the precipitate.
    pub sample_elements_mol: BTreeMap<String, f64>,
}

pub fn assay_lead(sample: &Lot, elements: &ElementTable) -> Result<LeadAssay, Error> {
    sample.validate(elements)?;
    let a = Amounts::of_lot(sample)?;
    let pb = a.lead();
    let sample_kg = a.mass_kg(elements)?;
    if !(sample_kg.is_finite() && sample_kg > 0.0) {
        return Err(Error::Input("an empty sample cannot be assayed"));
    }
    Ok(LeadAssay {
        pbso4_mol: pb,
        pbso4_kg: pb * molar_mass("PbSO4", elements)?,
        sample_kg,
        sample_elements_mol: sample.element_mol(elements)?,
    })
}

/// The lead fraction of a sample from the PbSO4 mass weighed (the player's
/// calculation, in kg/kg).
pub fn lead_fraction(pbso4_kg: f64, sample_kg: f64, elements: &ElementTable) -> Result<f64, Error> {
    if !(pbso4_kg.is_finite() && pbso4_kg >= 0.0 && sample_kg.is_finite() && sample_kg > 0.0) {
        return Err(Error::Input("masses must be positive"));
    }
    Ok(pbso4_kg / molar_mass("PbSO4", elements)? * molar_mass("Pb", elements)? / sample_kg)
}
