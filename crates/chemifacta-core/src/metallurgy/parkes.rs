//! MET4 Parkes process (docs/process/MET4.md): zinc stirred into molten lead bullion collects
//! its silver in a crust, the zinc of the crust is distilled off for another use, and the
//! zinc left in the desilvered lead is burnt out.
//!
//! - **Kettle**: lead keeps about 0.7 % of zinc dissolved; only the zinc beyond that forms a
//!   crust and takes silver. The zinc a bullion needs is the table of Plattner as Hofman
//!   prints it; with less zinc the silver is taken in proportion [simplification: there is no
//!   measured Pb-Zn-Ag equilibrium in the data used]. A bullion outside the table's silver is
//!   refused.
//! - **Retort of the crust**: the zinc divides between metal, blue powder, the retort bullion
//!   and dross as one printed balance gives it; the recovered zinc carries a little silver.
//! - **Dezincing**: the zinc of the lead is oxidised by air and skimmed with some of the lead.
//!
//! The retort bullion (lead, silver and some zinc) goes to `silver::cupel`, where the zinc
//! burns first. Every balance is exact in elements and mass. No rates. Deterministic.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::element::ElementTable;

use super::{
    Error,
    lead::LeadSpecies,
    lot::{Component, Lot, molar_mass},
    thermo::{REFERENCE_K, Species},
    zinc::ZincThermo,
};

pub const SOURCE: &str = include_str!("../../../../data/metallurgy/parkes.toml");

pub const CRUST_RECORD: &str = "material.parkes_zinc_crust";
pub const DESILVERED_RECORD: &str = "material.desilvered_lead";
pub const RETORT_BULLION_RECORD: &str = "material.parkes_retort_bullion";
pub const SKIMMINGS_RECORD: &str = "material.dezincing_skimmings";

/// One treatment of a kettle with zinc: melting, stirring, cooling, skimming, s [provisional].
pub const DESILVER_S: f64 = 8.0 * 3600.0;
/// One distillation of a crust: 6 to 8 h (H p.578) [source, OCR].
pub const CRUST_RETORT_S: f64 = 7.0 * 3600.0;
/// One dezincing: 6 to 8 h (H p.553) [source, OCR].
pub const DEZINC_S: f64 = 7.0 * 3600.0;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KettleValues {
    pub zinc_saturation: f64,
    pub zinc_max: f64,
    pub residual_silver: f64,
    pub crust_lead_per_zinc: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlattnerRow {
    /// Silver mass fraction of the bullion.
    pub silver: f64,
    /// Zinc needed, per lead by weight.
    pub zinc: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrustRetortValues {
    pub temperature_k: f64,
    pub to_metal: f64,
    pub to_blue_powder: f64,
    pub to_bullion: f64,
    pub to_dross: f64,
    pub silver_in_zinc: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DezincValues {
    pub lead_per_zinc: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParkesValues {
    pub schema_version: u32,
    pub kettle: KettleValues,
    pub plattner: Vec<PlattnerRow>,
    pub retort: CrustRetortValues,
    pub dezincing: DezincValues,
}

impl ParkesValues {
    pub fn bundled() -> Result<Self, Error> {
        let v: Self =
            toml::from_str(SOURCE).map_err(|e| Error::Data(format!("Parkes values: {e}")))?;
        v.validate()?;
        Ok(v)
    }

    pub fn validate(&self) -> Result<(), Error> {
        let frac = |x: f64| x.is_finite() && (0.0..1.0).contains(&x);
        let k = &self.kettle;
        let r = &self.retort;
        let split = r.to_metal + r.to_blue_powder + r.to_bullion + r.to_dross;
        let ok = self.schema_version == 1
            && frac(k.zinc_saturation)
            && frac(k.zinc_max)
            && k.zinc_max > k.zinc_saturation
            && frac(k.residual_silver)
            && k.crust_lead_per_zinc.is_finite()
            && k.crust_lead_per_zinc >= 0.0
            && self.plattner.len() >= 2
            && self
                .plattner
                .windows(2)
                .all(|w| w[1].silver > w[0].silver && w[1].zinc >= w[0].zinc)
            && self
                .plattner
                .iter()
                .all(|p| frac(p.silver) && p.zinc > k.zinc_saturation && p.zinc <= k.zinc_max)
            && [r.to_metal, r.to_blue_powder, r.to_bullion, r.to_dross]
                .iter()
                .all(|x| frac(*x))
            && (split - 1.0).abs() < 1e-12
            && frac(r.silver_in_zinc)
            && r.temperature_k > 0.0
            && self.dezincing.lead_per_zinc >= 0.0;
        if ok {
            Ok(())
        } else {
            Err(Error::Data("Parkes values out of range".into()))
        }
    }

    /// The silver range of the table (mass fractions of the bullion).
    pub fn silver_range(&self) -> (f64, f64) {
        (
            self.plattner[0].silver,
            self.plattner[self.plattner.len() - 1].silver,
        )
    }

    /// The zinc (per lead by weight) that desilverises a bullion of this silver.
    pub fn zinc_needed(&self, silver: f64) -> Result<f64, Error> {
        let (lo, hi) = self.silver_range();
        // A hair of tolerance for a bullion weighed out at a printed row.
        if !(silver.is_finite() && silver >= lo * (1.0 - 1e-9) && silver <= hi * (1.0 + 1e-9)) {
            return Err(Error::Range(
                "the Parkes table covers bullion of 963 to 8400 g of silver a tonne",
            ));
        }
        let w = self
            .plattner
            .windows(2)
            .find(|w| silver <= w[1].silver)
            .unwrap_or(&self.plattner[self.plattner.len() - 2..]);
        let t = ((silver - w[0].silver) / (w[1].silver - w[0].silver)).clamp(0.0, 1.0);
        Ok(w[0].zinc + t * (w[1].zinc - w[0].zinc))
    }
}

/// The substances of the Parkes works in a lot, mol.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ParkesAmounts {
    pub pb: f64,
    pub ag: f64,
    pub zn: f64,
    pub zno: f64,
    pub pbo: f64,
}

impl ParkesAmounts {
    pub fn of_lot(lot: &Lot) -> Result<Self, Error> {
        let mut a = Self::default();
        for c in &lot.components {
            match c {
                Component::Chemical { formula, mol, .. } => match formula.as_str() {
                    "Pb" => a.pb += mol,
                    "Ag" => a.ag += mol,
                    "Zn" => a.zn += mol,
                    "ZnO" => a.zno += mol,
                    "PbO" => a.pbo += mol,
                    _ => return Err(Error::Input("the Parkes works does not take this material")),
                },
                _ => return Err(Error::Input("the Parkes works does not take this material")),
            }
        }
        Ok(a)
    }

    pub fn lot(&self, material: &str, origin: &str) -> Lot {
        let components = [
            ("substance.lead", "Pb", self.pb),
            ("substance.silver", "Ag", self.ag),
            ("substance.zinc", "Zn", self.zn),
            ("substance.zincite", "ZnO", self.zno),
            ("substance.lead_oxide", "PbO", self.pbo),
        ]
        .into_iter()
        .filter(|(_, _, mol)| *mol > 0.0)
        .map(|(record, formula, mol)| Component::Chemical {
            record: record.into(),
            formula: formula.into(),
            phase: "s".into(),
            mol,
        })
        .collect();
        Lot::new(material, origin, components)
    }

    /// The metals only (a charge of the kettle or the retorts).
    fn metals(lot: &Lot, elements: &ElementTable) -> Result<Self, Error> {
        lot.validate(elements)?;
        let a = Self::of_lot(lot)?;
        if a.zno > 0.0 || a.pbo > 0.0 {
            return Err(Error::Input("this step takes metal only"));
        }
        Ok(a)
    }
}

struct Masses {
    pb: f64,
    ag: f64,
    zn: f64,
}

fn masses(elements: &ElementTable) -> Result<Masses, Error> {
    Ok(Masses {
        pb: molar_mass("Pb", elements)?,
        ag: molar_mass("Ag", elements)?,
        zn: molar_mass("Zn", elements)?,
    })
}

// ---------------------------------------------------------------------------
// The kettle
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesilverResult {
    pub crust: ParkesAmounts,
    pub lead: ParkesAmounts,
    /// Silver mass fraction of the bullion charged.
    pub bullion_silver: f64,
    /// Zinc in the kettle per lead by weight, and what the table asks.
    pub zinc_per_lead: f64,
    pub zinc_needed: f64,
    /// Share of the silver that went into the crust.
    pub silver_to_crust: f64,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
    pub unmodelled: Vec<String>,
}

impl DesilverResult {
    pub fn crust_lot(&self, origin: &str) -> Lot {
        self.crust.lot(CRUST_RECORD, origin)
    }
    pub fn lead_lot(&self, origin: &str) -> Lot {
        self.lead.lot(DESILVERED_RECORD, origin)
    }
}

/// One treatment of `bullion` with `zinc` (metal, with the silver recovered zinc carries).
pub fn desilver(
    bullion: &Lot,
    zinc: &Lot,
    values: &ParkesValues,
    elements: &ElementTable,
) -> Result<DesilverResult, Error> {
    let b = ParkesAmounts::metals(bullion, elements)?;
    let z = ParkesAmounts::metals(zinc, elements)?;
    if !(b.pb > 0.0) {
        return Err(Error::Input("the Parkes kettle needs lead bullion"));
    }
    if !(z.zn > 0.0) || z.pb > 0.0 {
        return Err(Error::Input("the zinc added is zinc metal"));
    }
    let m = masses(elements)?;
    let k = &values.kettle;
    let pb_kg = b.pb * m.pb;
    let silver = b.ag * m.ag / (pb_kg + b.ag * m.ag + b.zn * m.zn);
    let needed = values.zinc_needed(silver)?;
    let zn_kg = (b.zn + z.zn) * m.zn;
    let per_lead = zn_kg / pb_kg;
    if per_lead > k.zinc_max {
        return Err(Error::Range(
            "more than 5 % of zinc in one treatment is outside the model",
        ));
    }
    let crust_zn_kg = (zn_kg - k.zinc_saturation * pb_kg).max(0.0);
    let taken = ((per_lead - k.zinc_saturation) / (needed - k.zinc_saturation)).clamp(0.0, 1.0);
    let ag_total = b.ag + z.ag;
    let residual = k.residual_silver * pb_kg / m.ag;
    let ag_crust = if crust_zn_kg > 0.0 {
        taken * (ag_total - residual).max(0.0)
    } else {
        0.0
    };
    let crust_zn = crust_zn_kg / m.zn;
    let crust_pb = (k.crust_lead_per_zinc * crust_zn_kg / m.pb).min(b.pb);
    let crust = ParkesAmounts {
        pb: crust_pb,
        ag: ag_crust,
        zn: crust_zn,
        ..ParkesAmounts::default()
    };
    let lead = ParkesAmounts {
        pb: b.pb - crust_pb,
        ag: ag_total - ag_crust,
        zn: (b.zn + z.zn - crust_zn).max(0.0),
        ..ParkesAmounts::default()
    };
    Ok(DesilverResult {
        crust,
        lead,
        bullion_silver: silver,
        zinc_per_lead: per_lead,
        zinc_needed: needed,
        silver_to_crust: if ag_total > 0.0 {
            ag_crust / ag_total
        } else {
            0.0
        },
        atmosphere_exchange_mol: BTreeMap::new(),
        unmodelled: vec![
            "the Pb-Zn-Ag equilibrium (the zinc needed is the printed practice table)".into(),
            "the temperatures of the kettle and its heat".into(),
            "copper, gold and other metals of a bullion".into(),
            "zinc and lead oxidised while the kettle is skimmed".into(),
        ],
    })
}

// ---------------------------------------------------------------------------
// The retort of the crust
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrustRetortResult {
    pub zinc: ParkesAmounts,
    pub blue_powder: ParkesAmounts,
    pub bullion: ParkesAmounts,
    pub dross: ParkesAmounts,
    /// Heat to bring the lead and silver to the retort's heat and drive off the zinc, J
    /// (the metals taken as pure; the zinc left in the bullion and the dross not counted).
    pub heat_j: f64,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
    pub unmodelled: Vec<String>,
}

impl CrustRetortResult {
    pub fn zinc_lot(&self, origin: &str) -> Lot {
        self.zinc.lot(super::zinc::SPELTER_RECORD, origin)
    }
    pub fn blue_powder_lot(&self, origin: &str) -> Lot {
        self.blue_powder
            .lot(super::zinc::BLUE_POWDER_RECORD, origin)
    }
    pub fn bullion_lot(&self, origin: &str) -> Lot {
        self.bullion.lot(RETORT_BULLION_RECORD, origin)
    }
    pub fn dross_lot(&self, origin: &str) -> Lot {
        self.dross.lot(SKIMMINGS_RECORD, origin)
    }
}

pub fn retort_crust(
    crust: &Lot,
    values: &ParkesValues,
    thermo: &ZincThermo,
    elements: &ElementTable,
) -> Result<CrustRetortResult, Error> {
    let c = ParkesAmounts::metals(crust, elements)?;
    if !(c.zn > 0.0) {
        return Err(Error::Input("a crust to distil holds zinc"));
    }
    let m = masses(elements)?;
    let r = &values.retort;
    let to_metal = c.zn * r.to_metal;
    let ag_over = (r.silver_in_zinc * to_metal * m.zn / m.ag).min(c.ag);
    let zinc = ParkesAmounts {
        zn: to_metal,
        ag: ag_over,
        ..ParkesAmounts::default()
    };
    let blue_powder = ParkesAmounts {
        zn: c.zn * r.to_blue_powder,
        ..ParkesAmounts::default()
    };
    let dross = ParkesAmounts {
        zno: c.zn * r.to_dross,
        ..ParkesAmounts::default()
    };
    let bullion = ParkesAmounts {
        pb: c.pb,
        ag: c.ag - ag_over,
        zn: (c.zn - zinc.zn - blue_powder.zn - dross.zno).max(0.0),
        ..ParkesAmounts::default()
    };
    let t = r.temperature_k;
    let l = &thermo.lead;
    let rise = |s: LeadSpecies| -> Result<f64, Error> {
        Ok(l.enthalpy_of(s, t)? - l.enthalpy_of(s, REFERENCE_K)?)
    };
    let heat_j = (zinc.zn + blue_powder.zn)
        * (thermo.vapour_enthalpy(t)? - thermo.condensed_enthalpy(REFERENCE_K)?)
        + c.pb * rise(LeadSpecies::Lead)?
        + c.ag * rise(LeadSpecies::Silver)?
        + dross.zno
            * (l.enthalpy_of(LeadSpecies::Zincite, t)?
                - thermo.condensed_enthalpy(REFERENCE_K)?
                - 0.5 * l.base_enthalpy_of(Species::Oxygen, REFERENCE_K)?);
    Ok(CrustRetortResult {
        zinc,
        blue_powder,
        bullion,
        dross,
        heat_j,
        // The oxygen of the dross comes from the room.
        atmosphere_exchange_mol: BTreeMap::from([("O".to_owned(), dross.zno)]),
        unmodelled: vec![
            "the zinc's activity in lead (the split of the zinc is one printed balance)".into(),
            "lead carried over with the zinc".into(),
            "the charcoal laid over the crust and the furnace's fuel".into(),
        ],
    })
}

// ---------------------------------------------------------------------------
// Dezincing
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DezincResult {
    pub lead: ParkesAmounts,
    pub skimmings: ParkesAmounts,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
    pub unmodelled: Vec<String>,
}

impl DezincResult {
    pub fn lead_lot(&self, origin: &str) -> Lot {
        self.lead.lot(super::lead::BULLION_RECORD, origin)
    }
    pub fn skimmings_lot(&self, origin: &str) -> Lot {
        self.skimmings.lot(SKIMMINGS_RECORD, origin)
    }
}

pub fn dezinc(
    lead: &Lot,
    values: &ParkesValues,
    elements: &ElementTable,
) -> Result<DezincResult, Error> {
    let a = ParkesAmounts::metals(lead, elements)?;
    if !(a.pb > 0.0 && a.zn > 0.0) {
        return Err(Error::Input("dezincing takes lead that holds zinc"));
    }
    let m = masses(elements)?;
    let pbo = (values.dezincing.lead_per_zinc * a.zn * m.zn / m.pb).min(a.pb);
    let skimmings = ParkesAmounts {
        zno: a.zn,
        pbo,
        ..ParkesAmounts::default()
    };
    Ok(DezincResult {
        lead: ParkesAmounts {
            pb: a.pb - pbo,
            ag: a.ag,
            ..ParkesAmounts::default()
        },
        skimmings,
        atmosphere_exchange_mol: BTreeMap::from([("O".to_owned(), a.zn + pbo)]),
        unmodelled: vec![
            "the steam or air of the softening furnace and its heat".into(),
            "silver carried off in the skimmings".into(),
        ],
    })
}
