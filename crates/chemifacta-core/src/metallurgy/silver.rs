//! MET3b-1 silver refining core (docs/process/MET3b-1.md): cupellation
//! (灰吹き), the reduction of litharge by carbon, and one Pattinson
//! crystallization step.
//!
//! - **Cupellation**: the lead of the bullion is oxidised to litharge by the
//!   air supplied (Pb + 1/2 O2 = PbO); silver is not oxidised [Hofman 1918:
//!   silver has hardly any affinity for oxygen]. The litharge runs off the
//!   face of the hearth, except the share the porous hearth takes up
//!   [provisional, from the lead loss of about 5 %]; the silver that goes
//!   with it is a small share of the silver [provisional]. The alloy left on
//!   the hearth is richer in silver, and with the air in excess it is silver
//!   (the doré). No equilibrium is solved: the PbO rows of the USGS data end
//!   at 1000 K, below the hearth, so the hearth's heat is not evaluated.
//! - **Reduction of litharge**: 2 PbO + C = 2 Pb + CO2 to the limit of the
//!   carbon or of the litharge [simplification: no Boudouard equilibrium, no
//!   CO; the carbon in excess stays unburnt in the residue]; a share of the
//!   metal stays as drops in the residue [provisional]. The heat is the
//!   thermodynamic requirement of the reacting species from the USGS rows,
//!   within their range (800-1000 K).
//! - **Pattinson step**: the molten bullion is cooled to the pot's
//!   temperature; crystals of nearly pure lead separate (the ideal dilute
//!   liquidus with the heat of fusion of lead, USGS B2131), the liquid
//!   keeps the silver. The measured limit of 2.25 % silver [Percy, p. 138] is
//!   a hard limit: a melt or a pot temperature beyond it is refused, the
//!   model is not extrapolated into the eutectic region. The crystals carry
//!   mother liquor [provisional], and the air turns a share of the lead to
//!   skimmings (PbO) in the step [estimate].
//!
//! Every balance is exact in elements (the air oxygen and the carbon dioxide
//! are the only exchange with the room) and in mass. Deterministic.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::element::ElementTable;

use super::{
    Error,
    lead::{Amounts, LeadSpecies, LeadThermo},
    lot::{Component, Lot, molar_mass},
    thermo::{R as GAS_CONSTANT, REFERENCE_K, Species},
};

pub const SOURCE: &str = include_str!("../../../../data/metallurgy/silver-refining.toml");

/// Lot materials made here (ledger records in `data/ledger/met3a.toml`).
pub const DORE_RECORD: &str = "material.silver_dore";
pub const LITHARGE_RECORD: &str = "material.litharge";
pub const HEARTH_RECORD: &str = "material.cupel_hearth_lead";
pub const SKIMMINGS_RECORD: &str = "material.lead_skimmings";
pub const REDUCTION_RESIDUE_RECORD: &str = "material.litharge_reduction_residue";
/// The metal of the reduction and the Pattinson pots is lead bullion.
pub use super::lead::BULLION_RECORD;

/// Heating the hearth, the oxidation and the cooling of one cupellation,
/// s [provisional].
pub const CUPEL_S: f64 = 3.0 * 3600.0;
/// Charging, the reduction and tapping of one litharge reduction, s
/// [provisional].
pub const REDUCE_S: f64 = 2.0 * 3600.0;
/// One Pattinson treatment: 4 h (Britannica 11th "Lead", the Luce-Rozan
/// pot: crystallising 1 h, one treatment 4 h) [source].
pub const PATTINSON_S: f64 = 4.0 * 3600.0;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CupelValues {
    pub hearth_min_k: f64,
    pub hearth_max_k: f64,
    pub oxygen_ratio_max: f64,
    pub hearth_absorbs_litharge: f64,
    pub silver_in_litharge: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReduceValues {
    pub furnace_min_k: f64,
    pub furnace_max_k: f64,
    pub carbon_ratio_max: f64,
    pub entrained_metal: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PattinsonValues {
    pub limit_mass_fraction_ag: f64,
    pub mother_liquor_per_crystal: f64,
    pub skim_fraction_per_step: f64,
}

/// The bundled values of the silver refining (`data/metallurgy/silver-refining.toml`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SilverValues {
    pub cupellation: CupelValues,
    pub reduction: ReduceValues,
    pub pattinson: PattinsonValues,
}

impl SilverValues {
    pub fn bundled() -> Result<Self, Error> {
        let v: Self = toml::from_str(SOURCE)
            .map_err(|e| Error::Data(format!("silver refining values: {e}")))?;
        v.validate()?;
        Ok(v)
    }

    pub fn validate(&self) -> Result<(), Error> {
        let frac = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
        let c = &self.cupellation;
        let r = &self.reduction;
        let p = &self.pattinson;
        let ok = c.hearth_min_k.is_finite()
            && c.hearth_min_k > 0.0
            && c.hearth_max_k > c.hearth_min_k
            && c.oxygen_ratio_max.is_finite()
            && c.oxygen_ratio_max >= 1.0
            && frac(c.hearth_absorbs_litharge)
            && frac(c.silver_in_litharge)
            && r.furnace_min_k > 0.0
            && r.furnace_max_k > r.furnace_min_k
            && r.carbon_ratio_max.is_finite()
            && r.carbon_ratio_max > 0.0
            && frac(r.entrained_metal)
            && frac(p.limit_mass_fraction_ag)
            && p.limit_mass_fraction_ag > 0.0
            && p.mother_liquor_per_crystal.is_finite()
            && p.mother_liquor_per_crystal >= 0.0
            && frac(p.skim_fraction_per_step);
        if ok {
            Ok(())
        } else {
            Err(Error::Data("silver refining values out of range".into()))
        }
    }
}

fn finite_positive(x: f64) -> bool {
    x.is_finite() && x > 0.0
}

/// The charge of lead and silver metal only (anything else is refused, never
/// lumped).
fn metal_amounts(lot: &Lot, elements: &ElementTable) -> Result<Amounts, Error> {
    lot.validate(elements)?;
    let a = Amounts::of_lot(lot)?;
    let other = a.pbs + a.pbo + a.pbso4 + a.zns + a.zno + a.fes2 + a.fe2o3 + a.sio2 + a.ag2s;
    if other > 0.0 {
        return Err(Error::Input(
            "this step takes lead and silver metal only; nothing else",
        ));
    }
    Ok(a)
}

fn element_diff(
    before: &BTreeMap<String, f64>,
    after: &BTreeMap<String, f64>,
) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for key in before.keys().chain(after.keys()) {
        let d = after.get(key).copied().unwrap_or(0.0) - before.get(key).copied().unwrap_or(0.0);
        if d != 0.0 {
            out.insert(key.clone(), d);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Cupellation
// ---------------------------------------------------------------------------

/// Settings of one cupellation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CupelSettings {
    /// Hearth temperature, K (the values' range).
    pub hearth_k: f64,
    /// Oxygen supplied per oxygen that turns all the lead of the charge to
    /// PbO (0 to the values' maximum). 1 or more oxidises all the lead.
    pub oxygen_ratio: f64,
}

impl CupelSettings {
    pub fn validate(&self, v: &SilverValues) -> Result<(), Error> {
        let c = &v.cupellation;
        if !(self.hearth_k.is_finite()
            && (c.hearth_min_k..=c.hearth_max_k).contains(&self.hearth_k))
        {
            return Err(Error::Range(
                "the hearth is outside the cupellation range of 1123 to 1273 K",
            ));
        }
        if !(finite_positive(self.oxygen_ratio) && self.oxygen_ratio <= c.oxygen_ratio_max) {
            return Err(Error::Input(
                "the oxygen ratio of a cupellation is above 0 and at most 1.5",
            ));
        }
        Ok(())
    }
}

/// What one cupellation made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CupelResult {
    pub settings: CupelSettings,
    /// The alloy left on the hearth (lead and silver).
    pub alloy: Amounts,
    /// The litharge that ran off (PbO with the silver drops it carried).
    pub litharge: Amounts,
    /// The litharge the hearth took up (PbO with its silver).
    pub hearth: Amounts,
    pub lead_oxidised_mol: f64,
    /// Silver of the charge that is in the alloy.
    pub silver_recovery: f64,
    /// Silver mass fraction of the alloy.
    pub fineness: f64,
    /// Elements the bench took from the room (the air's oxygen atoms).
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
    pub unmodelled: Vec<String>,
}

/// Cupellation of lead bullion (see the module text).
pub fn cupel(
    charge: &Lot,
    settings: &CupelSettings,
    values: &SilverValues,
    elements: &ElementTable,
) -> Result<CupelResult, Error> {
    settings.validate(values)?;
    // MET4: the zinc a Parkes retort bullion keeps burns before the lead.
    let mut zinc = 0.0;
    let mut rest = charge.clone();
    rest.components.retain(|c| match c {
        Component::Chemical { formula, mol, .. } if formula == "Zn" => {
            zinc += mol;
            false
        }
        _ => true,
    });
    if !(zinc.is_finite() && zinc >= 0.0) {
        return Err(Error::Input("amounts must be nonnegative"));
    }
    let a = metal_amounts(&rest, elements)?;
    if a.pb.is_nan() || a.pb <= 0.0 {
        return Err(Error::Input("a cupellation needs lead bullion"));
    }
    let v = &values.cupellation;
    let oxidised = if zinc > 0.0 && settings.oxygen_ratio < 1.0 {
        let left = (a.pb + zinc) * settings.oxygen_ratio - zinc;
        if left < 0.0 {
            return Err(Error::Input(
                "the air is not enough to burn the zinc off the bullion",
            ));
        }
        left.min(a.pb)
    } else {
        a.pb * settings.oxygen_ratio.min(1.0)
    };
    let silver_drops = a.ag * v.silver_in_litharge * (oxidised / a.pb);
    let absorbed = v.hearth_absorbs_litharge;
    let alloy = Amounts {
        pb: a.pb - oxidised,
        ag: a.ag - silver_drops,
        ..Amounts::default()
    };
    let litharge = Amounts {
        pbo: oxidised * (1.0 - absorbed),
        ag: silver_drops * (1.0 - absorbed),
        zno: zinc * (1.0 - absorbed),
        ..Amounts::default()
    };
    let hearth = Amounts {
        pbo: oxidised * absorbed,
        ag: silver_drops * absorbed,
        zno: zinc * absorbed,
        ..Amounts::default()
    };
    let alloy_kg = alloy.pb * molar_mass("Pb", elements)? + alloy.ag * molar_mass("Ag", elements)?;
    let fineness = if alloy_kg > 0.0 {
        alloy.ag * molar_mass("Ag", elements)? / alloy_kg
    } else {
        0.0
    };
    Ok(CupelResult {
        settings: *settings,
        alloy,
        litharge,
        hearth,
        lead_oxidised_mol: oxidised,
        silver_recovery: if a.ag > 0.0 { alloy.ag / a.ag } else { 1.0 },
        fineness,
        // Pb + 1/2 O2 = PbO: the oxygen atoms of the litharge come from the air.
        atmosphere_exchange_mol: BTreeMap::from([("O".to_owned(), oxidised + zinc)]),
        unmodelled: vec![
            "silver lost by volatilisation at the hearth".into(),
            "the bone-ash or marl of the hearth and its reaction with the litharge".into(),
            "the oxidation of copper, antimony and the other metals of a bullion (the bullion is lead and silver)".into(),
            "the heat of the hearth (the litharge rows of the USGS data end at 1000 K)".into(),
            "the rate of oxidation (the oxygen ratio is the extent)".into(),
        ],
    })
}

impl CupelResult {
    pub fn alloy_lot(&self, origin: &str) -> Lot {
        self.alloy.lot(DORE_RECORD, origin)
    }
    pub fn litharge_lot(&self, origin: &str) -> Lot {
        self.litharge.lot(LITHARGE_RECORD, origin)
    }
    pub fn hearth_lot(&self, origin: &str) -> Lot {
        self.hearth.lot(HEARTH_RECORD, origin)
    }
}

// ---------------------------------------------------------------------------
// Reduction of litharge
// ---------------------------------------------------------------------------

/// Settings of one reduction of litharge.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReduceSettings {
    /// Furnace temperature, K (800 to 1000: the range of the PbO rows).
    pub furnace_k: f64,
}

impl ReduceSettings {
    pub fn validate(&self, v: &SilverValues) -> Result<(), Error> {
        let r = &v.reduction;
        if !(self.furnace_k.is_finite()
            && (r.furnace_min_k..=r.furnace_max_k).contains(&self.furnace_k))
        {
            return Err(Error::Range(
                "the reduction furnace is outside 800 to 1000 K, where the litharge rows exist",
            ));
        }
        Ok(())
    }
}

/// What one reduction of litharge made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReduceResult {
    pub settings: ReduceSettings,
    /// The lead (with the silver of the litharge) that joined the metal.
    pub metal: Amounts,
    /// PbO reduced, mol, and the CO2 it made.
    pub reduced_mol: f64,
    pub co2_mol: f64,
    /// Lead of the litharge charge that is in the metal.
    pub lead_recovery: f64,
    /// What stays in the furnace: unreduced PbO, drops of metal, carbon in
    /// excess and the rest of the fuel as it was.
    pub residue: Vec<Component>,
    /// Heat the species of the reaction need from 298.15 K at the furnace
    /// temperature, J.
    pub heat_j: f64,
    /// Elements the bench gave to the room (the CO2 that left).
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
    pub unmodelled: Vec<String>,
}

fn carbon_of(c: &Component) -> Option<f64> {
    match c {
        Component::Phase {
            species: Species::Carbon,
            mol,
        } => Some(*mol),
        Component::Chemical { formula, mol, .. } if formula == "C" => Some(*mol),
        _ => None,
    }
}

/// Reduction of litharge (a lot of PbO with the lead and silver it carries)
/// by the fixed carbon of `fuel` (see the module text).
pub fn reduce_litharge(
    litharge: &Lot,
    fuel: &Lot,
    settings: &ReduceSettings,
    values: &SilverValues,
    thermo: &LeadThermo,
    elements: &ElementTable,
) -> Result<ReduceResult, Error> {
    settings.validate(values)?;
    litharge.validate(elements)?;
    fuel.validate(elements)?;
    let a = Amounts::of_lot(litharge)?;
    // MET4: zinc oxide in the litharge is not reduced at these temperatures and stays.
    let other = a.pbs + a.pbso4 + a.zns + a.fes2 + a.fe2o3 + a.sio2 + a.ag2s;
    if other > 0.0 || a.pbo.is_nan() || a.pbo <= 0.0 {
        return Err(Error::Input(
            "the reduction takes litharge (with its lead and silver) only",
        ));
    }
    let carbon: f64 = fuel.components.iter().filter_map(carbon_of).sum();
    if carbon.is_nan() || carbon <= 0.0 {
        return Err(Error::Input(
            "the reduction needs carbon (charcoal or coke)",
        ));
    }
    let reduced = a.pbo.min(2.0 * carbon);
    let co2 = reduced / 2.0;
    let new_lead = reduced + a.pb;
    let keep = 1.0 - values.reduction.entrained_metal;
    let metal = Amounts {
        pb: new_lead * keep,
        ag: a.ag * keep,
        ..Amounts::default()
    };
    // The residue: unreduced PbO, drops of the metal, the carbon in excess
    // and the rest of the fuel as it was.
    let mut residue = Vec::new();
    let mut leftover = Amounts {
        pb: new_lead * values.reduction.entrained_metal,
        ag: a.ag * values.reduction.entrained_metal,
        pbo: a.pbo - reduced,
        zno: a.zno,
        ..Amounts::default()
    };
    leftover.pbo = leftover.pbo.max(0.0);
    residue.extend(leftover.lot(REDUCTION_RESIDUE_RECORD, "").components);
    let mut carbon_left = carbon - co2;
    for c in &fuel.components {
        if carbon_of(c).is_some() {
            continue;
        }
        residue.push(c.clone());
    }
    if carbon_left > 0.0 {
        residue.push(Component::Phase {
            species: Species::Carbon,
            mol: carbon_left,
        });
    } else {
        carbon_left = 0.0;
    }
    let _ = carbon_left;
    // The heat: the species of the reaction, reactants at 298.15 K, products
    // at the furnace temperature (the fuel's ash and volatile matter and the
    // silver's heat are not counted).
    let t = settings.furnace_k;
    let h = |s: LeadSpecies, k: f64, liquid: bool| thermo.enthalpy_on_branch(s, k, liquid);
    let h_out = metal.pb * h(LeadSpecies::Lead, t, true)?
        + leftover.pb * h(LeadSpecies::Lead, t, true)?
        + leftover.pbo * h(LeadSpecies::Litharge, t, false)?
        + co2 * thermo.base_enthalpy(Species::CarbonDioxide, t)?
        + (carbon - co2) * thermo.base_enthalpy(Species::Carbon, t)?;
    let h_in = a.pb * h(LeadSpecies::Lead, REFERENCE_K, false)?
        + a.pbo * h(LeadSpecies::Litharge, REFERENCE_K, false)?
        + carbon * thermo.base_enthalpy(Species::Carbon, REFERENCE_K)?;
    let lead_total = a.pb + a.pbo;
    let (exchange_c, exchange_o) = (-co2, -2.0 * co2);
    Ok(ReduceResult {
        settings: *settings,
        metal,
        reduced_mol: reduced,
        co2_mol: co2,
        lead_recovery: if lead_total > 0.0 {
            metal.pb / lead_total
        } else {
            0.0
        },
        residue,
        heat_j: h_out - h_in,
        atmosphere_exchange_mol: BTreeMap::from([
            ("C".to_owned(), exchange_c),
            ("O".to_owned(), exchange_o),
        ]),
        unmodelled: vec![
            "the Boudouard equilibrium and carbon monoxide (carbon in excess stays unburnt)".into(),
            "lead lost as fume at the furnace".into(),
            "the heat of the silver, the fuel's ash and its volatile matter".into(),
            "the rate of reduction".into(),
        ],
    })
}

impl ReduceResult {
    pub fn metal_lot(&self, origin: &str) -> Lot {
        self.metal.lot(BULLION_RECORD, origin)
    }
    pub fn residue_lot(&self, origin: &str) -> Lot {
        Lot::new(REDUCTION_RESIDUE_RECORD, origin, self.residue.clone())
    }
}

// ---------------------------------------------------------------------------
// Pattinson
// ---------------------------------------------------------------------------

/// Settings of one Pattinson step.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PattinsonSettings {
    /// The melt's temperature when charged, K (at least the melting point of
    /// lead and within the liquid rows).
    pub start_k: f64,
    /// The pot's temperature when the crystals are ladled out, K.
    pub pot_k: f64,
}

/// The mole fraction of silver of a lead-silver alloy of `mass_fraction` silver.
fn mole_fraction_ag(mass_fraction: f64, elements: &ElementTable) -> Result<f64, Error> {
    let (ag, pb) = (molar_mass("Ag", elements)?, molar_mass("Pb", elements)?);
    let a = mass_fraction / ag;
    Ok(a / (a + (1.0 - mass_fraction) / pb))
}

/// The ideal dilute liquidus of lead: the liquid's silver mole fraction in
/// equilibrium with crystals of lead at `kelvin` (ln(1 - x) = -dHf/R (1/T -
/// 1/Tm)), `kelvin` at most the melting point.
pub fn liquid_silver_fraction(
    kelvin: f64,
    melting_k: f64,
    fusion_j_per_mol: f64,
) -> Result<f64, Error> {
    if !(kelvin.is_finite() && kelvin > 0.0 && kelvin <= melting_k) {
        return Err(Error::Input(
            "the liquidus is below the melting point of lead",
        ));
    }
    Ok(1.0 - (-(fusion_j_per_mol / GAS_CONSTANT) * (1.0 / kelvin - 1.0 / melting_k)).exp())
}

/// The temperature where the liquid holds `x` mole fraction of silver (the
/// inverse of [`liquid_silver_fraction`]).
pub fn liquidus_temperature(x: f64, melting_k: f64, fusion_j_per_mol: f64) -> Result<f64, Error> {
    if !(x.is_finite() && (0.0..1.0).contains(&x)) {
        return Err(Error::Input("a mole fraction lies in [0, 1)"));
    }
    Ok(1.0 / (1.0 / melting_k - GAS_CONSTANT / fusion_j_per_mol * (1.0 - x).ln()))
}

/// What one Pattinson step made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PattinsonResult {
    pub settings: PattinsonSettings,
    /// The crystals ladled out (lead and the mother liquor they carry).
    pub crystals: Amounts,
    /// The enriched liquid left in the pot.
    pub enriched: Amounts,
    /// The skimmings (PbO).
    pub skimmings: Amounts,
    /// Lead crystallised (before the mother liquor they carry), mol.
    pub crystallised_mol: f64,
    /// The silver mass fraction of the enriched lead (None: empty).
    pub enriched_silver_fraction: Option<f64>,
    /// The temperature (K) at which the charge's silver would begin to
    /// crystallise lead (the ideal dilute liquidus).
    pub charge_liquidus_k: f64,
    /// The temperature (K) of the printed limit of 2.25 % silver.
    pub limit_k: f64,
    /// Heat removed from the lead (cooling, the heat of fusion), J.
    pub heat_removed_j: f64,
    /// Elements the bench took from the room (the oxygen of the skimmings).
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
    pub unmodelled: Vec<String>,
}

/// The window of a Pattinson pot's temperature, K: from the temperature of
/// the printed 2.25 % silver limit (the ideal dilute liquidus there) up to
/// the melting point of lead (MET3S: the screen words the pot's range).
pub fn pattinson_pot_window(
    values: &SilverValues,
    thermo: &LeadThermo,
    elements: &ElementTable,
) -> Result<(f64, f64), Error> {
    let (tm, hf) = thermo.lead_fusion()?;
    let x_limit = mole_fraction_ag(values.pattinson.limit_mass_fraction_ag, elements)?;
    Ok((liquidus_temperature(x_limit, tm, hf)?, tm))
}

/// One Pattinson step (see the module text).
pub fn pattinson_step(
    melt: &Lot,
    settings: &PattinsonSettings,
    values: &SilverValues,
    thermo: &LeadThermo,
    elements: &ElementTable,
) -> Result<PattinsonResult, Error> {
    let p = &values.pattinson;
    let a = metal_amounts(melt, elements)?;
    if a.pb.is_nan() || a.pb <= 0.0 {
        return Err(Error::Input("a Pattinson pot needs lead"));
    }
    let (tm, hf) = thermo.lead_fusion()?;
    let liquid_max = thermo.range(LeadSpecies::Lead).1;
    if !(settings.start_k.is_finite() && (tm..=liquid_max).contains(&settings.start_k)) {
        return Err(Error::Range(
            "the melt is charged between the melting point of lead and the end of its liquid rows",
        ));
    }
    let (m_pb, m_ag) = (molar_mass("Pb", elements)?, molar_mass("Ag", elements)?);
    let w0 = a.ag * m_ag / (a.pb * m_pb + a.ag * m_ag);
    if w0 > p.limit_mass_fraction_ag {
        return Err(Error::Range(
            "the melt holds more silver than the 2.25 % at which a Pattinson pot can enrich no further",
        ));
    }
    let x_limit = mole_fraction_ag(p.limit_mass_fraction_ag, elements)?;
    let limit_k = liquidus_temperature(x_limit, tm, hf)?;
    if !(settings.pot_k.is_finite() && settings.pot_k <= tm && settings.pot_k >= limit_k) {
        return Err(Error::Range(
            "the pot is between the melting point of lead and the temperature of the 2.25 % silver limit",
        ));
    }
    // The skimmings: the air turns a share of the lead to PbO.
    let skim = a.pb * p.skim_fraction_per_step;
    let lead = a.pb - skim;
    let x_charge = if lead + a.ag > 0.0 {
        a.ag / (lead + a.ag)
    } else {
        0.0
    };
    let charge_liquidus_k = if a.ag > 0.0 {
        liquidus_temperature(x_charge, tm, hf)?
    } else {
        tm
    };
    let x_l = liquid_silver_fraction(settings.pot_k, tm, hf)?;
    // Lead of the melt that crystallises: what the liquid at x_l cannot hold.
    let (crystallised, crystals, enriched) = if a.ag > 0.0 {
        let liquid_lead = a.ag * (1.0 - x_l) / x_l;
        let solid = (lead - liquid_lead).max(0.0);
        let liquid_lead = lead - solid;
        // Mother liquor carried by the crystals (never more than the liquid).
        let per_mol = (1.0 - x_l) * m_pb + x_l * m_ag;
        let carried_mol =
            (p.mother_liquor_per_crystal * solid * m_pb / per_mol).min(if x_l < 1.0 {
                liquid_lead / (1.0 - x_l)
            } else {
                0.0
            });
        let (carried_pb, carried_ag) = if solid > 0.0 {
            (carried_mol * (1.0 - x_l), carried_mol * x_l)
        } else {
            (0.0, 0.0)
        };
        (
            solid,
            Amounts {
                pb: solid + carried_pb,
                ag: carried_ag,
                ..Amounts::default()
            },
            // (When the crystals carry all the liquid, nothing is left.)
            Amounts {
                pb: (liquid_lead - carried_pb).max(0.0),
                ag: (a.ag - carried_ag).max(0.0),
                ..Amounts::default()
            },
        )
    } else {
        // Pure lead below its melting point is all crystals.
        (
            lead,
            Amounts {
                pb: lead,
                ..Amounts::default()
            },
            Amounts::default(),
        )
    };
    let skimmings = Amounts {
        pbo: skim,
        ..Amounts::default()
    };
    // Heat removed (lead only: the silver is at most 2.25 % by mass): from
    // the charged liquid at the start temperature to the crystals on their
    // crystal rows at the pot temperature and the liquid solution at the pot
    // temperature, whose enthalpy below the melting point is the liquid row's
    // at the melting point less its heat capacity times the cooling
    // [simplification: ideal solution, no heat of mixing].
    let h = |liquid: bool, k: f64| thermo.enthalpy_on_branch(LeadSpecies::Lead, k, liquid);
    let cp_liquid = thermo.heat_capacity_on_branch(LeadSpecies::Lead, tm, true)?;
    let liquid_lead = lead - crystallised;
    let h_initial = lead * h(true, settings.start_k)?;
    let h_final = crystallised * h(false, settings.pot_k)?
        + liquid_lead * (h(true, tm)? - cp_liquid * (tm - settings.pot_k));
    let heat_removed_j = h_initial - h_final;
    let enriched_mass = enriched.pb * m_pb + enriched.ag * m_ag;
    Ok(PattinsonResult {
        settings: *settings,
        crystals,
        enriched,
        skimmings,
        crystallised_mol: crystallised,
        enriched_silver_fraction: (enriched_mass > 0.0).then(|| enriched.ag * m_ag / enriched_mass),
        charge_liquidus_k,
        limit_k,
        heat_removed_j,
        atmosphere_exchange_mol: BTreeMap::from([("O".to_owned(), skim)]),
        unmodelled: vec![
            "the eutectic and the solid solution of silver in lead (no data read; the 2.25 % limit is the printed one)".into(),
            "the heat of the silver, of the skimmings' oxidation and of the pot's walls".into(),
            "the rate of crystallisation and the stirring (the pot is at its final temperature)".into(),
            "copper, antimony, bismuth and the other metals of a bullion".into(),
        ],
    })
}

impl PattinsonResult {
    pub fn crystals_lot(&self, origin: &str) -> Lot {
        self.crystals.lot(BULLION_RECORD, origin)
    }
    pub fn enriched_lot(&self, origin: &str) -> Lot {
        self.enriched.lot(BULLION_RECORD, origin)
    }
    pub fn skimmings_lot(&self, origin: &str) -> Lot {
        self.skimmings.lot(SKIMMINGS_RECORD, origin)
    }
}

/// The silver mass fraction of a lead-silver lot (the player's own
/// calculation from an assay, in kg/kg); an error for other lots.
pub fn silver_fraction(lot: &Lot, elements: &ElementTable) -> Result<f64, Error> {
    let a = metal_amounts(lot, elements)?;
    let (pb, ag) = (
        a.pb * molar_mass("Pb", elements)?,
        a.ag * molar_mass("Ag", elements)?,
    );
    if pb + ag <= 0.0 {
        return Err(Error::Input("an empty lot has no silver fraction"));
    }
    Ok(ag / (pb + ag))
}

/// Elements of a result's lots as a map (a helper for balances).
pub fn lots_elements(
    lots: &[&Lot],
    elements: &ElementTable,
) -> Result<BTreeMap<String, f64>, Error> {
    let mut out = BTreeMap::new();
    for lot in lots {
        for (e, n) in lot.element_mol(elements)? {
            *out.entry(e).or_insert(0.0) += n;
        }
    }
    Ok(out)
}

/// The elements a step gave (+ in the products, - in the charge) beyond the
/// room's exchange: all near zero for a closed step.
pub fn balance_residual(
    charge: &BTreeMap<String, f64>,
    products: &BTreeMap<String, f64>,
    exchange_taken_from_room: &BTreeMap<String, f64>,
) -> BTreeMap<String, f64> {
    let mut inputs = charge.clone();
    for (e, n) in exchange_taken_from_room {
        *inputs.entry(e.clone()).or_insert(0.0) += n;
    }
    element_diff(&inputs, products)
}
