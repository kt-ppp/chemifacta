//! MET5 mercury core (docs/process/MET5.md): the roast of cinnabar with its condensers, the
//! lime assay of a mercury ore and vermilion made in the dry way.
//!
//! - **Thermochemistry**: USGS Bulletin 2131 only. Mercury has liquid rows to 629 K and gas
//!   rows above; below 629 K the ideal monatomic gas (Cp = 5R/2) is carried down from the
//!   printed row [estimate: an identity of the ideal gas]. Cinnabar and metacinnabar are
//!   printed at 298.15 K only, so an energy balance holds for what burns, and what is left
//!   unburnt is outside it.
//! - **Roast**: HgS + O2 = Hg(g) + SO2 and 2 FeS2 + 11/2 O2 = Fe2O3 + 4 SO2, the pyrite
//!   first [simplification]. The condenser lets through the vapour pressure of mercury at its
//!   temperature with the other gases, at 1 bar. The losses the chemistry does not give (burnt
//!   ore, walls, soot) are printed practice values [data/metallurgy/mercury.toml].
//! - **Assay**: 4 HgS + 4 CaO = 4 Hg + 3 CaS + CaSO4 in a closed retort.
//!
//! Every balance is exact in elements and mass; what leaves is listed. No rates.
//! Deterministic.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, ledger::Ledger};

use super::{
    Error,
    lead::{LeadSpecies, LeadThermo},
    lot::{Component, Lot, molar_mass},
    thermo::{Data, R, REFERENCE_K, STANDARD_PA, Species, evaluate_data, load_data},
};

pub const SOURCE: &str = include_str!("../../../../data/metallurgy/mercury.toml");

/// Lot materials of the mercury works (ledger records in `data/ledger/met5.toml`).
pub const ORE_RECORD: &str = "material.cinnabar_ore";
pub const QUICKSILVER_RECORD: &str = "material.quicksilver";
pub const SOOT_RECORD: &str = "material.mercury_soot";
pub const RESIDUE_RECORD: &str = "material.mercury_roast_residue";
pub const ETHIOPS_RECORD: &str = "material.ethiops";
pub const VERMILION_RECORD: &str = "material.vermilion";

/// Heating the furnace, drawing the burnt ore and cooling, s [provisional].
pub const ROAST_HEAT_AND_COOL_S: f64 = 6.0 * 3600.0;
/// Mixing sulfur and mercury in the barrel: "2 or 3 hours" (S p.345).
pub const GRIND_S: f64 = 2.5 * 3600.0;
/// Boiling off the sulfur before the sublimation and cooling after it, s: "2 1/2 hours"
/// (S p.345) and the cooling [provisional].
pub const SUBLIME_HEAT_AND_COOL_S: f64 = 4.0 * 3600.0;
/// Nitrogen of the air per oxygen, mol/mol (79/21).
const N2_PER_O2: f64 = 79.0 / 21.0;
const ATMOSPHERE_BAR: f64 = STANDARD_PA / 1.0e5;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MercuryRoastValues {
    pub min_k: f64,
    pub max_k: f64,
    pub condenser_min_k: f64,
    pub condenser_max_k: f64,
    pub air_ratio_max: f64,
    pub residue: f64,
    pub walls: f64,
    /// ENV2: the share of the walls-and-joints loss that leaves as vapour into
    /// the air (the rest soaks into the brickwork and the ground) [provisional].
    pub walls_to_air: f64,
    pub soot: f64,
    pub soot_recovered: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VermilionValues {
    pub mercury_parts: f64,
    pub sulfur_parts: f64,
    pub min_k: f64,
    pub max_k: f64,
    pub loss: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CinnabarOre {
    pub id: String,
    pub hgs: f64,
    pub fes2: f64,
}

/// The bundled values (`data/metallurgy/mercury.toml`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MercuryValues {
    pub schema_version: u32,
    pub roast: MercuryRoastValues,
    pub vermilion: VermilionValues,
    pub ore: Vec<CinnabarOre>,
}

impl MercuryValues {
    pub fn bundled() -> Result<Self, Error> {
        let v: Self =
            toml::from_str(SOURCE).map_err(|e| Error::Data(format!("mercury values: {e}")))?;
        v.validate()?;
        Ok(v)
    }

    pub fn validate(&self) -> Result<(), Error> {
        let frac = |x: f64| x.is_finite() && (0.0..1.0).contains(&x);
        let range = |lo: f64, hi: f64| lo.is_finite() && lo > 0.0 && hi > lo;
        let r = &self.roast;
        let ok = self.schema_version == 1
            && range(r.min_k, r.max_k)
            && range(r.condenser_min_k, r.condenser_max_k)
            && r.air_ratio_max >= 1.0
            && frac(r.residue)
            && frac(r.walls)
            && frac(r.walls_to_air)
            && frac(r.soot)
            && frac(r.soot_recovered)
            && self.vermilion.mercury_parts > 0.0
            && self.vermilion.sulfur_parts > 0.0
            && range(self.vermilion.min_k, self.vermilion.max_k)
            && frac(self.vermilion.loss)
            && self
                .ore
                .iter()
                .all(|o| frac(o.hgs) && frac(o.fes2) && o.hgs + o.fes2 <= 1.0);
        if ok {
            Ok(())
        } else {
            Err(Error::Data("mercury values out of range".into()))
        }
    }
}

// ---------------------------------------------------------------------------
// Thermochemistry
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct MercuryThermo {
    liquid: Data,
    gas: Data,
    /// Formation enthalpies at 298.15 K, J/mol.
    cinnabar_h298: f64,
    metacinnabar_h298: f64,
    lead: LeadThermo,
}

impl MercuryThermo {
    pub fn builtin() -> Result<Self, Error> {
        let ledger = Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
        Self::from_ledger(&ledger)
    }

    pub fn from_ledger(ledger: &Ledger) -> Result<Self, Error> {
        let formation = |key: &str| -> Result<f64, Error> {
            ledger
                .property(&format!("usgs.{key}.formation_enthalpy"))
                .map(|p| p.values[0])
                .ok_or_else(|| Error::Data(format!("missing {key} formation enthalpy")))
        };
        Ok(Self {
            liquid: load_data(ledger, &["mercury_liquid"])?,
            gas: load_data(ledger, &["mercury_gas"])?,
            cinnabar_h298: formation("cinnabar")?,
            metacinnabar_h298: formation("metacinnabar")?,
            lead: LeadThermo::from_ledger(ledger)?,
        })
    }

    pub fn boiling_k(&self) -> f64 {
        self.gas.range().0
    }

    pub fn cinnabar_h298(&self) -> f64 {
        self.cinnabar_h298
    }

    pub fn metacinnabar_h298(&self) -> f64 {
        self.metacinnabar_h298
    }

    /// Enthalpy and entropy of mercury vapour at `kelvin`.
    fn vapour(&self, kelvin: f64) -> Result<(f64, f64), Error> {
        let boil = self.boiling_k();
        if kelvin >= boil {
            let p = evaluate_data(&self.gas, kelvin, false)?;
            return Ok((p.enthalpy_j_per_mol, p.entropy_j_per_mol_k));
        }
        if !(kelvin.is_finite() && kelvin >= REFERENCE_K) {
            return Err(Error::Range("temperature outside the printed USGS rows"));
        }
        let at = evaluate_data(&self.gas, boil, true)?;
        let cp = 2.5 * R;
        Ok((
            at.enthalpy_j_per_mol - cp * (boil - kelvin),
            at.entropy_j_per_mol_k - cp * (boil / kelvin).ln(),
        ))
    }

    pub fn vapour_enthalpy(&self, kelvin: f64) -> Result<f64, Error> {
        Ok(self.vapour(kelvin)?.0)
    }

    pub fn liquid_enthalpy(&self, kelvin: f64) -> Result<f64, Error> {
        Ok(evaluate_data(&self.liquid, kelvin, false)?.enthalpy_j_per_mol)
    }

    /// The vapour pressure of liquid mercury, bar (up to the boiling point).
    pub fn vapour_pressure_bar(&self, kelvin: f64) -> Result<f64, Error> {
        let l = evaluate_data(&self.liquid, kelvin, false)?;
        let (h, s) = self.vapour(kelvin)?;
        let dg = (h - kelvin * s) - (l.enthalpy_j_per_mol - kelvin * l.entropy_j_per_mol_k);
        Ok((-dg / (R * kelvin)).exp())
    }

    fn solids(&self, a: &MercuryAmounts, kelvin: f64) -> Result<f64, Error> {
        let mut e = 0.0;
        if a.fes2 > 0.0 {
            e += a.fes2 * self.lead.enthalpy_of(LeadSpecies::Pyrite, kelvin)?;
        }
        if a.fe2o3 > 0.0 {
            e += a.fe2o3 * self.lead.base_enthalpy_of(Species::Hematite, kelvin)?;
        }
        if a.sio2 > 0.0 {
            e += a.sio2 * self.lead.base_enthalpy_of(Species::Quartz, kelvin)?;
        }
        Ok(e)
    }

    fn gases(&self, so2: f64, o2: f64, n2: f64, kelvin: f64) -> Result<f64, Error> {
        let mut e = 0.0;
        if so2 > 0.0 {
            e += so2 * self.lead.enthalpy_of(LeadSpecies::SulfurDioxide, kelvin)?;
        }
        if o2 > 0.0 {
            e += o2 * self.lead.base_enthalpy_of(Species::Oxygen, kelvin)?;
        }
        if n2 > 0.0 {
            e += n2 * self.lead.base_enthalpy_of(Species::Nitrogen, kelvin)?;
        }
        Ok(e)
    }
}

// ---------------------------------------------------------------------------
// Amounts
// ---------------------------------------------------------------------------

/// The chemicals of the mercury works in a lot, mol.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct MercuryAmounts {
    pub hg: f64,
    /// Red mercury sulfide.
    pub cinnabar: f64,
    /// Black mercury sulfide.
    pub metacinnabar: f64,
    pub sulfur: f64,
    pub fes2: f64,
    pub fe2o3: f64,
    pub sio2: f64,
}

type Item = (
    &'static str,
    &'static str,
    &'static str,
    fn(&MercuryAmounts) -> f64,
    fn(&mut MercuryAmounts) -> &mut f64,
);

const ITEMS: [Item; 7] = [
    ("substance.mercury", "Hg", "l", |a| a.hg, |a| &mut a.hg),
    (
        "substance.cinnabar",
        "HgS",
        "s",
        |a| a.cinnabar,
        |a| &mut a.cinnabar,
    ),
    (
        "substance.metacinnabar",
        "HgS",
        "s",
        |a| a.metacinnabar,
        |a| &mut a.metacinnabar,
    ),
    (
        "species.legacy_063",
        "S",
        "s",
        |a| a.sulfur,
        |a| &mut a.sulfur,
    ),
    (
        "species.legacy_071",
        "FeS2",
        "s",
        |a| a.fes2,
        |a| &mut a.fes2,
    ),
    (
        "species.legacy_072",
        "Fe2O3",
        "s",
        |a| a.fe2o3,
        |a| &mut a.fe2o3,
    ),
    ("substance.quartz", "SiO2", "s", |a| a.sio2, |a| &mut a.sio2),
];

const REFUSED: &str = "a substance the mercury works does not take";

impl MercuryAmounts {
    /// The chemicals of a lot, and rock of unreported composition, which passes through.
    pub fn of_lot(lot: &Lot) -> Result<(Self, Vec<Component>), Error> {
        let mut a = Self::default();
        let mut inert = Vec::new();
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
                Component::Chemical {
                    record,
                    formula,
                    mol,
                    ..
                } => {
                    // Sulfur may carry another record (a merchant's brimstone), and so may
                    // the two forms of HgS: the formula decides, the record picks the form.
                    let item = ITEMS
                        .iter()
                        .find(|(r, f, _, _, _)| f == formula && r == record)
                        .or_else(|| ITEMS.iter().find(|(_, f, _, _, _)| f == formula))
                        .ok_or(Error::Input(REFUSED))?;
                    *(item.4)(&mut a) += mol;
                }
                Component::Unresolved { .. } => inert.push(c.clone()),
                _ => return Err(Error::Input(REFUSED)),
            }
        }
        Ok((a, inert))
    }

    pub fn lot(&self, material: &str, origin: &str) -> Lot {
        let components = ITEMS
            .iter()
            .filter(|(_, _, _, get, _)| get(self) > 0.0)
            .map(|(record, formula, phase, get, _)| Component::Chemical {
                record: (*record).into(),
                formula: (*formula).into(),
                phase: (*phase).into(),
                mol: get(self),
            })
            .collect();
        Lot::new(material, origin, components)
    }

    /// Mercury atoms in whatever form.
    pub fn mercury_mol(&self) -> f64 {
        self.hg + self.cinnabar + self.metacinnabar
    }

    pub fn mass_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        let mut m = 0.0;
        for (_, formula, _, get, _) in ITEMS {
            let n = get(self);
            if n > 0.0 {
                m += n * molar_mass(formula, elements)?;
            }
        }
        Ok(m)
    }
}

fn add(map: &mut BTreeMap<String, f64>, element: &str, mol: f64) {
    if mol != 0.0 {
        *map.entry(element.to_owned()).or_insert(0.0) += mol;
    }
}

fn within(kelvin: f64, lo: f64, hi: f64, what: &'static str) -> Result<(), Error> {
    if kelvin.is_finite() && (lo..=hi).contains(&kelvin) {
        Ok(())
    } else {
        Err(Error::Range(what))
    }
}

fn hold(heat_and_cool: f64, hold_s: f64) -> Result<f64, Error> {
    if !(hold_s.is_finite() && hold_s >= 0.0) {
        return Err(Error::Input("hold times must be nonnegative"));
    }
    Ok(heat_and_cool + hold_s)
}

/// An ore sample of the bench as a lot of `mass_kg`.
pub fn ore_lot(
    sample: &str,
    mass_kg: f64,
    values: &MercuryValues,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    let ore = values
        .ore
        .iter()
        .find(|o| o.id == sample)
        .ok_or(Error::Input("unknown mercury ore sample"))?;
    if !(mass_kg.is_finite() && mass_kg > 0.0) {
        return Err(Error::Input("lot mass must be positive"));
    }
    let n = |share: f64, formula: &str| -> Result<f64, Error> {
        Ok(share * mass_kg / molar_mass(formula, elements)?)
    };
    let a = MercuryAmounts {
        cinnabar: n(ore.hgs, "HgS")?,
        fes2: n(ore.fes2, "FeS2")?,
        sio2: n(1.0 - ore.hgs - ore.fes2, "SiO2")?,
        ..MercuryAmounts::default()
    };
    Ok(a.lot(ORE_RECORD, "mercury-bench-stock"))
}

// ---------------------------------------------------------------------------
// Roast and condensation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MercuryRoastSettings {
    pub furnace_k: f64,
    pub condenser_k: f64,
    /// Oxygen supplied per oxygen that burns every sulfide of the charge (0 to 1.5).
    pub air_ratio: f64,
    pub hold_s: f64,
}

impl MercuryRoastSettings {
    pub fn seconds(&self) -> Result<f64, Error> {
        hold(ROAST_HEAT_AND_COOL_S, self.hold_s)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MercuryRoastResult {
    pub settings: MercuryRoastSettings,
    /// Mercury drawn from the condensers, with what the soot gave back.
    pub quicksilver: MercuryAmounts,
    pub soot: MercuryAmounts,
    pub residue: MercuryAmounts,
    pub inert: Vec<Component>,
    /// Vapour that left the condenser with the gas, and mercury lost into walls and joints.
    pub vapour_to_air_mol: f64,
    pub to_walls_mol: f64,
    pub so2_out_mol: f64,
    pub o2_in_mol: f64,
    pub o2_out_mol: f64,
    pub n2_mol: f64,
    /// Share of the charge's mercury drawn as quicksilver.
    pub recovery: f64,
    /// Heat from the feed at 298.15 K to the vapour, gas and burnt ore at the furnace
    /// temperature, J (unburnt cinnabar, with no high rows, left out).
    pub furnace_heat_j: Option<f64>,
    /// Heat given up from the furnace temperature to the condenser temperature, J (negative);
    /// the burnt ore stays with the furnace.
    pub condenser_heat_j: Option<f64>,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
    pub unmodelled: Vec<String>,
}

impl MercuryRoastResult {
    pub fn quicksilver_lot(&self, origin: &str) -> Lot {
        self.quicksilver.lot(QUICKSILVER_RECORD, origin)
    }
    pub fn soot_lot(&self, origin: &str) -> Lot {
        self.soot.lot(SOOT_RECORD, origin)
    }
    pub fn residue_lot(&self, origin: &str) -> Lot {
        let mut lot = self.residue.lot(RESIDUE_RECORD, origin);
        lot.components.extend(self.inert.iter().cloned());
        lot
    }
}

/// Cinnabar ore (and any soot worked back) roasted in a draught of air, the mercury condensed.
pub fn roast(
    charge: &Lot,
    settings: &MercuryRoastSettings,
    values: &MercuryValues,
    thermo: &MercuryThermo,
    elements: &ElementTable,
) -> Result<MercuryRoastResult, Error> {
    charge.validate(elements)?;
    settings.seconds()?;
    let v = &values.roast;
    within(
        settings.furnace_k,
        v.min_k,
        v.max_k,
        "the mercury furnace is outside 773 to 1073 K",
    )?;
    within(
        settings.condenser_k,
        v.condenser_min_k,
        v.condenser_max_k,
        "the condenser is outside 298 to 473 K",
    )?;
    if !(settings.air_ratio.is_finite() && (0.0..=v.air_ratio_max).contains(&settings.air_ratio)) {
        return Err(Error::Input("air ratio must be between 0 and 1.5"));
    }
    let (a, inert) = MercuryAmounts::of_lot(charge)?;
    if a.sulfur > 0.0 || a.metacinnabar > 0.0 {
        return Err(Error::Input(REFUSED));
    }
    if a.mercury_mol() <= 0.0 {
        return Err(Error::Input("the charge holds no mercury"));
    }
    let o2_in = (a.cinnabar + 2.75 * a.fes2) * settings.air_ratio;
    let mut o2 = o2_in;
    // The pyrite burns first [simplification].
    let pyrite = a.fes2.min(o2 / 2.75);
    o2 -= 2.75 * pyrite;
    let burnt = ((1.0 - v.residue) * a.cinnabar).min(o2);
    o2 -= burnt;
    let so2 = burnt + 2.0 * pyrite;
    let n2 = o2_in * N2_PER_O2;
    let vapour = burnt + a.hg;
    let walls = v.walls * vapour;
    // The gas leaving the condenser is saturated with mercury at its temperature.
    let p = thermo.vapour_pressure_bar(settings.condenser_k)?;
    let permanent = so2 + o2 + n2;
    let escaped = (p / (ATMOSPHERE_BAR - p) * permanent).min(vapour - walls);
    let condensed = vapour - walls - escaped;
    let held = v.soot * (1.0 - v.soot_recovered) * condensed;
    let quicksilver = MercuryAmounts {
        hg: condensed - held,
        ..MercuryAmounts::default()
    };
    let soot = MercuryAmounts {
        hg: held,
        ..MercuryAmounts::default()
    };
    let residue = MercuryAmounts {
        cinnabar: a.cinnabar - burnt,
        fes2: a.fes2 - pyrite,
        fe2o3: a.fe2o3 + 0.5 * pyrite,
        sio2: a.sio2,
        ..MercuryAmounts::default()
    };
    let mut exchange = BTreeMap::new();
    // 2 O of the air into SO2 leave again; the hematite keeps 1.5 O per pyrite.
    add(&mut exchange, "O", 1.5 * 0.5 * 2.0 * pyrite);
    add(&mut exchange, "Hg", -(walls + escaped));
    add(&mut exchange, "S", -so2);
    let (t, c) = (settings.furnace_k, settings.condenser_k);
    let furnace = || -> Result<f64, Error> {
        let out = thermo.solids(&residue, t)?
            + vapour * thermo.vapour_enthalpy(t)?
            + thermo.gases(so2, o2, n2, t)?;
        // Unburnt cinnabar is left out of both sides.
        let fed = thermo.solids(&a, REFERENCE_K)?
            + burnt * thermo.cinnabar_h298()
            + a.hg * thermo.liquid_enthalpy(REFERENCE_K)?
            + thermo.gases(0.0, o2_in, n2, REFERENCE_K)?;
        Ok(out - fed)
    };
    let condenser = || -> Result<f64, Error> {
        Ok((condensed + walls) * thermo.liquid_enthalpy(c)?
            + escaped * thermo.vapour_enthalpy(c)?
            + thermo.gases(so2, o2, n2, c)?
            - vapour * thermo.vapour_enthalpy(t)?
            - thermo.gases(so2, o2, n2, t)?)
    };
    Ok(MercuryRoastResult {
        settings: *settings,
        vapour_to_air_mol: escaped,
        to_walls_mol: walls,
        so2_out_mol: so2,
        o2_in_mol: o2_in,
        o2_out_mol: o2,
        n2_mol: n2,
        recovery: quicksilver.hg / a.mercury_mol(),
        furnace_heat_j: furnace().ok(),
        condenser_heat_j: condenser().ok(),
        atmosphere_exchange_mol: exchange,
        unmodelled: vec![
            "mercury oxide and sulfate".into(),
            "the water and hydrocarbons of the ore".into(),
            "the rate of roasting and the furnace's fuel".into(),
        ],
        quicksilver,
        soot,
        residue,
        inert,
    })
}

// ---------------------------------------------------------------------------
// Assay with lime
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MercuryAssay {
    /// Mercury distilled over and weighed.
    pub hg_mol: f64,
    pub hg_kg: f64,
    /// Lime that took the sulfur: 4 HgS + 4 CaO = 4 Hg + 3 CaS + CaSO4.
    pub lime_mol: f64,
    pub sample_kg: f64,
    pub sample_elements_mol: BTreeMap<String, f64>,
}

/// A sample distilled with lime in a closed retort [simplification: complete].
pub fn assay_mercury(sample: &Lot, elements: &ElementTable) -> Result<MercuryAssay, Error> {
    sample.validate(elements)?;
    let sample_elements_mol = sample.element_mol(elements)?;
    let sample_kg = sample.mass_kg(elements)?;
    if !(sample_kg.is_finite() && sample_kg > 0.0) {
        return Err(Error::Input("an empty sample cannot be assayed"));
    }
    let (a, _) = MercuryAmounts::of_lot(sample)?;
    let hg = a.mercury_mol();
    Ok(MercuryAssay {
        hg_mol: hg,
        hg_kg: hg * molar_mass("Hg", elements)?,
        lime_mol: a.cinnabar + a.metacinnabar,
        sample_kg,
        sample_elements_mol,
    })
}

/// The mercury mass fraction of a sample from the mercury weighed.
pub fn mercury_fraction(hg_kg: f64, sample_kg: f64) -> Result<f64, Error> {
    if !(hg_kg.is_finite() && hg_kg >= 0.0 && sample_kg.is_finite() && sample_kg > 0.0) {
        return Err(Error::Input("masses must be positive"));
    }
    Ok(hg_kg / sample_kg)
}

// ---------------------------------------------------------------------------
// Vermilion
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EthiopsResult {
    pub ethiops: MercuryAmounts,
    pub inert: Vec<Component>,
    /// Heat of combination at 298.15 K, J (negative).
    pub heat_298_j: f64,
}

impl EthiopsResult {
    pub fn ethiops_lot(&self, origin: &str) -> Lot {
        let mut lot = self.ethiops.lot(ETHIOPS_RECORD, origin);
        lot.components.extend(self.inert.iter().cloned());
        lot
    }
}

/// Mercury and sulfur turned together in a barrel until they are a black mass of HgS
/// [simplification: all that can combine does].
pub fn grind(
    mercury: &Lot,
    sulfur: &Lot,
    thermo: &MercuryThermo,
    elements: &ElementTable,
) -> Result<EthiopsResult, Error> {
    mercury.validate(elements)?;
    sulfur.validate(elements)?;
    let (m, mut inert) = MercuryAmounts::of_lot(mercury)?;
    let (s, s_inert) = MercuryAmounts::of_lot(sulfur)?;
    inert.extend(s_inert);
    let metal = MercuryAmounts {
        hg: m.hg,
        ..MercuryAmounts::default()
    };
    let brimstone = MercuryAmounts {
        sulfur: s.sulfur,
        ..MercuryAmounts::default()
    };
    if m != metal || s != brimstone || m.hg <= 0.0 || s.sulfur <= 0.0 {
        return Err(Error::Input("vermilion is made from mercury and sulfur"));
    }
    let combined = m.hg.min(s.sulfur);
    Ok(EthiopsResult {
        ethiops: MercuryAmounts {
            hg: m.hg - combined,
            sulfur: s.sulfur - combined,
            metacinnabar: combined,
            ..MercuryAmounts::default()
        },
        inert,
        heat_298_j: combined * thermo.metacinnabar_h298(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SublimeSettings {
    pub retort_k: f64,
    /// Time of the sublimation, s.
    pub hold_s: f64,
}

impl SublimeSettings {
    pub fn seconds(&self) -> Result<f64, Error> {
        hold(SUBLIME_HEAT_AND_COOL_S, self.hold_s)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SublimeResult {
    pub settings: SublimeSettings,
    pub vermilion: MercuryAmounts,
    /// Mercury that found no sulfur distils over.
    pub quicksilver: MercuryAmounts,
    pub residue: MercuryAmounts,
    pub inert: Vec<Component>,
    /// Sulfur in excess burns at the mouth of the hood.
    pub so2_out_mol: f64,
    /// Heat of the change from black to red and of the burning sulfur at 298.15 K, J; the
    /// warming of the retort is not given (no high rows for HgS).
    pub reaction_heat_298_j: Option<f64>,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
    pub unmodelled: Vec<String>,
}

impl SublimeResult {
    pub fn vermilion_lot(&self, origin: &str) -> Lot {
        self.vermilion.lot(VERMILION_RECORD, origin)
    }
    pub fn quicksilver_lot(&self, origin: &str) -> Lot {
        self.quicksilver.lot(QUICKSILVER_RECORD, origin)
    }
    pub fn residue_lot(&self, origin: &str) -> Lot {
        let mut lot = self.residue.lot(RESIDUE_RECORD, origin);
        lot.components.extend(self.inert.iter().cloned());
        lot
    }
}

/// The black mass heated until it sublimes as red cinnabar, which is ground under water.
pub fn sublime(
    ethiops: &Lot,
    settings: &SublimeSettings,
    values: &MercuryValues,
    thermo: &MercuryThermo,
    elements: &ElementTable,
) -> Result<SublimeResult, Error> {
    ethiops.validate(elements)?;
    settings.seconds()?;
    let v = &values.vermilion;
    within(
        settings.retort_k,
        v.min_k,
        v.max_k,
        "vermilion is sublimed between 823 and 973 K",
    )?;
    let (a, inert) = MercuryAmounts::of_lot(ethiops)?;
    if a.fes2 > 0.0 || a.fe2o3 > 0.0 || a.sio2 > 0.0 {
        return Err(Error::Input(REFUSED));
    }
    let sulfide = a.cinnabar + a.metacinnabar;
    if sulfide <= 0.0 {
        return Err(Error::Input("there is no mercury sulfide to sublime"));
    }
    let lost = v.loss * sulfide;
    let so2 = a.sulfur;
    let vermilion = MercuryAmounts {
        cinnabar: sulfide - lost,
        ..MercuryAmounts::default()
    };
    let quicksilver = MercuryAmounts {
        hg: a.hg,
        ..MercuryAmounts::default()
    };
    let residue = MercuryAmounts {
        cinnabar: lost,
        ..MercuryAmounts::default()
    };
    let mut exchange = BTreeMap::new();
    add(&mut exchange, "S", -so2);
    let heat = || -> Result<f64, Error> {
        Ok(
            a.metacinnabar * (thermo.cinnabar_h298() - thermo.metacinnabar_h298())
                + thermo.gases(so2, 0.0, 0.0, REFERENCE_K)?
                - thermo.gases(0.0, so2, 0.0, REFERENCE_K)?,
        )
    };
    Ok(SublimeResult {
        settings: *settings,
        so2_out_mol: so2,
        reaction_heat_298_j: heat().ok(),
        atmosphere_exchange_mol: exchange,
        unmodelled: vec![
            "the shade given by grinding and washing with potash".into(),
            "mercury vapour escaping from the retort".into(),
            "the temperature and rate of sublimation".into(),
        ],
        vermilion,
        quicksilver,
        residue,
        inert,
    })
}
