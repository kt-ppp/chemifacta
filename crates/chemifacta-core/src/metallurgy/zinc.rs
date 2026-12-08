//! MET4 zinc core (docs/process/MET4.md): the roast of zinc blende or the calcination of
//! calamine, the reduction and distillation of zinc in a retort, and a gravimetric zinc assay.
//!
//! - **Thermochemistry**: USGS Bulletin 2131 only. The vapour of zinc is printed from its
//!   boiling point (1180.2 K) up; below it the ideal monatomic gas (Cp = 5R/2) is carried down
//!   from the printed row at the boiling point [estimate: an identity of the ideal gas, not a
//!   fitted equation].
//! - **Roast**: ZnS + 3/2 O2 = ZnO + SO2 and 2 FeS2 + 11/2 O2 = Fe2O3 + 4 SO2 to the limit of
//!   the air, the pyrite first [simplification]. Good practice still leaves about 1 % sulfur in
//!   the roasted ore [source]. ZnCO3 = ZnO + CO2 goes when its CO2 pressure passes 1 bar.
//! - **Retort**: ZnO + C = Zn(g) + CO with C + CO2 = 2 CO. Zinc comes over only where the gas
//!   (zinc vapour, CO and CO2) reaches 1 bar, about 1180 K. Zinc sulfide is not reduced. In the
//!   condenser the carbon dioxide of the gas oxidises zinc again, the vapour pressure of zinc is
//!   lost with the gas, and below the melting point everything condenses as dust. The losses the
//!   chemistry does not give (unreduced oxide, walls and joints, blue powder) are printed
//!   practice values [data/metallurgy/zinc.toml].
//!
//! Every balance is exact in elements and mass; what leaves to the room is listed. No rates.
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

pub const SOURCE: &str = include_str!("../../../../data/metallurgy/zinc.toml");

/// Lot materials of the zinc works (ledger records in `data/ledger/met4.toml`).
pub const BLENDE_RECORD: &str = "material.zinc_blende_ore";
pub const CALAMINE_RECORD: &str = "material.calamine_ore";
pub const ROASTED_RECORD: &str = "material.roasted_zinc_ore";
pub const SPELTER_RECORD: &str = "material.spelter";
pub const BLUE_POWDER_RECORD: &str = "material.zinc_blue_powder";
pub const RESIDUE_RECORD: &str = "material.zinc_retort_residue";

/// Heating a furnace, drawing and cooling the product of one roast, s [provisional].
pub const ROAST_HEAT_AND_COOL_S: f64 = 3.0 * 3600.0;
/// Charging a retort and its condenser, bringing it to heat, drawing and cooling, s
/// [provisional].
pub const RETORT_HEAT_AND_COOL_S: f64 = 4.0 * 3600.0;
/// Nitrogen of the air per oxygen, mol/mol (79/21).
const N2_PER_O2: f64 = 79.0 / 21.0;
/// 1 bar, the pressure the retort gas must reach to leave the retort.
const ATMOSPHERE_BAR: f64 = STANDARD_PA / 1.0e5;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZincRoastValues {
    pub min_k: f64,
    pub max_k: f64,
    pub air_ratio_max: f64,
    pub residual_sulfur: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalcineValues {
    pub min_k: f64,
    pub max_k: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetortValues {
    pub charge_min_k: f64,
    pub charge_max_k: f64,
    pub condenser_min_k: f64,
    pub condenser_max_k: f64,
    pub unvolatilised: f64,
    pub wall_and_leak: f64,
    pub blue_powder: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZincOre {
    pub id: String,
    pub zns: f64,
    pub fes2: f64,
    pub znco3: f64,
}

/// The bundled values (`data/metallurgy/zinc.toml`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZincValues {
    pub schema_version: u32,
    pub roast: ZincRoastValues,
    pub calcine: CalcineValues,
    pub retort: RetortValues,
    pub ore: Vec<ZincOre>,
}

impl ZincValues {
    pub fn bundled() -> Result<Self, Error> {
        let v: Self =
            toml::from_str(SOURCE).map_err(|e| Error::Data(format!("zinc values: {e}")))?;
        v.validate()?;
        Ok(v)
    }

    pub fn validate(&self) -> Result<(), Error> {
        let frac = |x: f64| x.is_finite() && (0.0..1.0).contains(&x);
        let range = |lo: f64, hi: f64| lo.is_finite() && lo > 0.0 && hi > lo;
        let r = &self.retort;
        let ok = self.schema_version == 1
            && range(self.roast.min_k, self.roast.max_k)
            && self.roast.air_ratio_max >= 1.0
            && frac(self.roast.residual_sulfur)
            && range(self.calcine.min_k, self.calcine.max_k)
            && range(r.charge_min_k, r.charge_max_k)
            && range(r.condenser_min_k, r.condenser_max_k)
            && frac(r.unvolatilised)
            && frac(r.wall_and_leak)
            && frac(r.blue_powder)
            && self.ore.iter().all(|o| {
                frac(o.zns) && frac(o.fes2) && frac(o.znco3) && o.zns + o.fes2 + o.znco3 <= 1.0
            });
        if ok {
            Ok(())
        } else {
            Err(Error::Data("zinc values out of range".into()))
        }
    }
}

// ---------------------------------------------------------------------------
// Thermochemistry
// ---------------------------------------------------------------------------

/// The rows of zinc and smithsonite beside the lead-system and MET1 thermochemistry (which
/// hold sphalerite, zincite, sulfur dioxide, lead, silver, carbon and the gases).
#[derive(Debug, Clone)]
pub struct ZincThermo {
    zinc_condensed: Data,
    zinc_gas: Data,
    smithsonite: Data,
    pub(crate) lead: LeadThermo,
}

/// Partial pressures over zinc oxide and carbon, bar.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RetortGas {
    pub zinc_bar: f64,
    pub co_bar: f64,
    pub co2_bar: f64,
}

impl RetortGas {
    pub fn total_bar(&self) -> f64 {
        self.zinc_bar + self.co_bar + self.co2_bar
    }
}

impl ZincThermo {
    pub fn builtin() -> Result<Self, Error> {
        let ledger = Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
        Self::from_ledger(&ledger)
    }

    pub fn from_ledger(ledger: &Ledger) -> Result<Self, Error> {
        Ok(Self {
            zinc_condensed: load_data(ledger, &["zinc_crystal", "zinc_liquid"])?,
            zinc_gas: load_data(ledger, &["zinc_gas"])?,
            smithsonite: load_data(ledger, &["smithsonite"])?,
            lead: LeadThermo::from_ledger(ledger)?,
        })
    }

    /// Melting and boiling points of zinc, K (the junctions of the printed rows).
    pub fn zinc_melting_k(&self) -> f64 {
        self.zinc_condensed.first_junction().unwrap_or(f64::NAN)
    }

    pub fn zinc_boiling_k(&self) -> f64 {
        self.zinc_gas.range().0
    }

    /// Enthalpy and entropy of zinc vapour at `kelvin`.
    fn vapour(&self, kelvin: f64) -> Result<(f64, f64), Error> {
        let boil = self.zinc_boiling_k();
        if kelvin >= boil {
            let p = evaluate_data(&self.zinc_gas, kelvin, false)?;
            return Ok((p.enthalpy_j_per_mol, p.entropy_j_per_mol_k));
        }
        if !(kelvin.is_finite() && kelvin >= REFERENCE_K) {
            return Err(Error::Range("temperature outside the printed USGS rows"));
        }
        let at = evaluate_data(&self.zinc_gas, boil, true)?;
        let cp = 2.5 * R;
        Ok((
            at.enthalpy_j_per_mol - cp * (boil - kelvin),
            at.entropy_j_per_mol_k - cp * (boil / kelvin).ln(),
        ))
    }

    /// Enthalpy of zinc vapour, J/mol.
    pub fn vapour_enthalpy(&self, kelvin: f64) -> Result<f64, Error> {
        Ok(self.vapour(kelvin)?.0)
    }

    /// Enthalpy of solid or liquid zinc, J/mol (to the boiling point).
    pub fn condensed_enthalpy(&self, kelvin: f64) -> Result<f64, Error> {
        Ok(evaluate_data(&self.zinc_condensed, kelvin, false)?.enthalpy_j_per_mol)
    }

    pub fn smithsonite_enthalpy(&self, kelvin: f64) -> Result<f64, Error> {
        Ok(evaluate_data(&self.smithsonite, kelvin, false)?.enthalpy_j_per_mol)
    }

    /// The vapour pressure of solid or liquid zinc, bar (up to the boiling point).
    pub fn vapour_pressure_bar(&self, kelvin: f64) -> Result<f64, Error> {
        let c = evaluate_data(&self.zinc_condensed, kelvin, false)?;
        let (h, s) = self.vapour(kelvin)?;
        let dg = (h - kelvin * s) - (c.enthalpy_j_per_mol - kelvin * c.entropy_j_per_mol_k);
        Ok((-dg / (R * kelvin)).exp())
    }

    /// The CO2 pressure over smithsonite and zinc oxide, bar.
    pub fn smithsonite_co2_bar(&self, kelvin: f64) -> Result<f64, Error> {
        let c = evaluate_data(&self.smithsonite, kelvin, false)?;
        let g = c.enthalpy_j_per_mol - kelvin * c.entropy_j_per_mol_k;
        let dg = self.lead.gibbs_of(LeadSpecies::Zincite, kelvin)?
            + self.lead.base_gibbs_of(Species::CarbonDioxide, kelvin)?
            - g;
        Ok((-dg / (R * kelvin)).exp())
    }

    /// The gas over zinc oxide and carbon at `kelvin`: ZnO + C = Zn(g) + CO and
    /// C + CO2 = 2 CO, with the oxygen of the gas coming from the zinc oxide
    /// (p_Zn = p_CO + 2 p_CO2).
    pub fn retort_gas(&self, kelvin: f64) -> Result<RetortGas, Error> {
        let (h, s) = self.vapour(kelvin)?;
        let vapour = h - kelvin * s;
        let zno = self.lead.gibbs_of(LeadSpecies::Zincite, kelvin)?;
        let c = self.lead.base_gibbs_of(Species::Carbon, kelvin)?;
        let co = self.lead.base_gibbs_of(Species::CarbonMonoxide, kelvin)?;
        let co2 = self.lead.base_gibbs_of(Species::CarbonDioxide, kelvin)?;
        let k1 = (-(vapour + co - zno - c) / (R * kelvin)).exp();
        let boudouard = (-(2.0 * co - co2 - c) / (R * kelvin)).exp();
        // p_CO (p_CO + 2 p_CO^2 / K_B) = K1: monotonic in p_CO, solved by bisection.
        let (mut lo, mut hi) = (0.0_f64, k1.sqrt());
        for _ in 0..200 {
            let m = 0.5 * (lo + hi);
            if m * (m + 2.0 * m * m / boudouard) > k1 {
                hi = m;
            } else {
                lo = m;
            }
        }
        let co_bar = 0.5 * (lo + hi);
        if !(co_bar.is_finite() && co_bar > 0.0) {
            return Err(Error::Solve("the retort gas equilibrium did not converge"));
        }
        Ok(RetortGas {
            zinc_bar: k1 / co_bar,
            co_bar,
            co2_bar: co_bar * co_bar / boudouard,
        })
    }
}

// ---------------------------------------------------------------------------
// Amounts
// ---------------------------------------------------------------------------

/// The chemicals of the zinc works in a lot, mol.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ZincAmounts {
    pub zn: f64,
    pub zno: f64,
    pub zns: f64,
    pub znco3: f64,
    pub fes2: f64,
    pub fe2o3: f64,
    pub fe: f64,
    pub sio2: f64,
}

type Item = (
    &'static str,
    &'static str,
    &'static str,
    fn(&ZincAmounts) -> f64,
);

const ITEMS: [Item; 8] = [
    ("substance.zinc", "Zn", "s", |a| a.zn),
    ("substance.zincite", "ZnO", "s", |a| a.zno),
    ("substance.sphalerite", "ZnS", "s", |a| a.zns),
    ("substance.smithsonite", "ZnCO3", "s", |a| a.znco3),
    ("species.legacy_071", "FeS2", "s", |a| a.fes2),
    ("species.legacy_072", "Fe2O3", "s", |a| a.fe2o3),
    ("substance.iron", "Fe", "s", |a| a.fe),
    ("substance.quartz", "SiO2", "s", |a| a.sio2),
];

impl ZincAmounts {
    /// The zinc chemicals of a lot, and the components that take no part (rock of unreported
    /// composition), which pass through. A chemical outside the list is refused.
    pub fn of_lot(lot: &Lot) -> Result<(Self, Vec<Component>), Error> {
        let mut a = Self::default();
        let mut inert = Vec::new();
        for c in &lot.components {
            match c {
                Component::Phase { species, mol } => match species {
                    Species::Quartz => a.sio2 += mol,
                    Species::Hematite => a.fe2o3 += mol,
                    Species::Iron => a.fe += mol,
                    _ => return Err(Error::Input("a substance the zinc works does not take")),
                },
                Component::Chemical { formula, mol, .. } => match formula.as_str() {
                    "Zn" => a.zn += mol,
                    "ZnO" => a.zno += mol,
                    "ZnS" => a.zns += mol,
                    "ZnCO3" => a.znco3 += mol,
                    "FeS2" => a.fes2 += mol,
                    "Fe2O3" => a.fe2o3 += mol,
                    "Fe" => a.fe += mol,
                    "SiO2" => a.sio2 += mol,
                    _ => return Err(Error::Input("a substance the zinc works does not take")),
                },
                Component::Unresolved { .. } => inert.push(c.clone()),
                Component::Matrix { .. } => {
                    return Err(Error::Input("a substance the zinc works does not take"));
                }
            }
        }
        Ok((a, inert))
    }

    pub fn lot(&self, material: &str, origin: &str) -> Lot {
        let components = ITEMS
            .iter()
            .filter(|(_, _, _, get)| get(self) > 0.0)
            .map(|(record, formula, phase, get)| Component::Chemical {
                record: (*record).into(),
                formula: (*formula).into(),
                phase: (*phase).into(),
                mol: get(self),
            })
            .collect();
        Lot::new(material, origin, components)
    }

    pub fn zinc_mol(&self) -> f64 {
        self.zn + self.zno + self.zns + self.znco3
    }

    pub fn mass_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        let mut m = 0.0;
        for (_, formula, _, get) in ITEMS {
            m += get(self) * molar_mass(formula, elements)?;
        }
        Ok(m)
    }
}

fn add(map: &mut BTreeMap<String, f64>, element: &str, mol: f64) {
    if mol != 0.0 {
        *map.entry(element.to_owned()).or_insert(0.0) += mol;
    }
}

/// An ore sample of the bench as a lot of `mass_kg`.
pub fn ore_lot(
    sample: &str,
    mass_kg: f64,
    values: &ZincValues,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    let ore = values
        .ore
        .iter()
        .find(|o| o.id == sample)
        .ok_or(Error::Input("unknown zinc ore sample"))?;
    if !(mass_kg.is_finite() && mass_kg > 0.0) {
        return Err(Error::Input("lot mass must be positive"));
    }
    let n = |share: f64, formula: &str| -> Result<f64, Error> {
        Ok(share * mass_kg / molar_mass(formula, elements)?)
    };
    let a = ZincAmounts {
        zns: n(ore.zns, "ZnS")?,
        fes2: n(ore.fes2, "FeS2")?,
        znco3: n(ore.znco3, "ZnCO3")?,
        sio2: n(1.0 - ore.zns - ore.fes2 - ore.znco3, "SiO2")?,
        ..ZincAmounts::default()
    };
    let record = if ore.znco3 > 0.0 {
        CALAMINE_RECORD
    } else {
        BLENDE_RECORD
    };
    Ok(a.lot(record, "zinc-bench-stock"))
}

// ---------------------------------------------------------------------------
// Roast
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZincRoastSettings {
    pub furnace_k: f64,
    /// Oxygen supplied per oxygen that burns every sulfide of the charge (0 to 1.5).
    pub air_ratio: f64,
    /// Time held at the temperature, s.
    pub hold_s: f64,
}

impl ZincRoastSettings {
    pub fn seconds(&self) -> Result<f64, Error> {
        if !(self.hold_s.is_finite() && self.hold_s >= 0.0) {
            return Err(Error::Input("hold times must be nonnegative"));
        }
        Ok(ROAST_HEAT_AND_COOL_S + self.hold_s)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZincRoastResult {
    pub settings: ZincRoastSettings,
    pub product: ZincAmounts,
    pub inert: Vec<Component>,
    pub o2_in_mol: f64,
    pub o2_out_mol: f64,
    pub so2_out_mol: f64,
    pub co2_out_mol: f64,
    pub n2_mol: f64,
    /// Share of the charge's zinc sulfide and carbonate that became oxide.
    pub zinc_to_oxide: f64,
    /// Sulfur mass fraction of the roasted ore.
    pub sulfur_fraction: f64,
    /// Heat from the ore and air at 298.15 K to the products at the furnace temperature, J
    /// (negative: the roast gives heat). None where a species lacks printed rows.
    pub heat_j: Option<f64>,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
    pub unmodelled: Vec<String>,
}

impl ZincRoastResult {
    pub fn product_lot(&self, origin: &str) -> Lot {
        let mut lot = self.product.lot(ROASTED_RECORD, origin);
        lot.components.extend(self.inert.iter().cloned());
        lot
    }
}

/// The roast of blende or the calcination of calamine (see the module text).
pub fn roast(
    charge: &Lot,
    settings: &ZincRoastSettings,
    values: &ZincValues,
    thermo: &ZincThermo,
    elements: &ElementTable,
) -> Result<ZincRoastResult, Error> {
    charge.validate(elements)?;
    settings.seconds()?;
    let (a, inert) = ZincAmounts::of_lot(charge)?;
    if a.zns + a.znco3 + a.fes2 <= 0.0 {
        return Err(Error::Input(
            "the roast needs zinc blende or calamine to work on",
        ));
    }
    let t = settings.furnace_k;
    let sulfide = a.zns + a.fes2 > 0.0;
    let within = |lo: f64, hi: f64| t.is_finite() && (lo..=hi).contains(&t);
    if sulfide && !within(values.roast.min_k, values.roast.max_k) {
        return Err(Error::Range(
            "the blende roast is outside 1073 to 1273 K (below it zinc sulfate forms)",
        ));
    }
    if a.znco3 > 0.0 && !within(values.calcine.min_k, values.calcine.max_k) {
        return Err(Error::Range("the calcination is outside 673 to 1200 K"));
    }
    if !(settings.air_ratio.is_finite()
        && (0.0..=values.roast.air_ratio_max).contains(&settings.air_ratio))
    {
        return Err(Error::Input("air ratio must be between 0 and 1.5"));
    }
    let stoich = 1.5 * a.zns + 2.75 * a.fes2;
    let o2_in = stoich * settings.air_ratio;
    let mut o2 = o2_in;
    let mut p = a;
    // The pyrite burns first [simplification].
    let pyrite = a.fes2.min(o2 / 2.75);
    o2 -= 2.75 * pyrite;
    p.fes2 -= pyrite;
    p.fe2o3 += 0.5 * pyrite;
    // The carbonate, when its CO2 pressure passes the atmosphere.
    let calcined = if a.znco3 > 0.0 && thermo.smithsonite_co2_bar(t)? >= ATMOSPHERE_BAR {
        a.znco3
    } else {
        0.0
    };
    p.znco3 -= calcined;
    p.zno += calcined;
    // The blende, down to the sulfur good practice still leaves.
    let mut blende = 0.0;
    if a.zns > 0.0 {
        let (m_s, m_zno, m_zns) = (
            molar_mass("S", elements)?,
            molar_mass("ZnO", elements)?,
            molar_mass("ZnS", elements)?,
        );
        let inert_kg: f64 = inert
            .iter()
            .map(|c| match c {
                Component::Unresolved { mass_kg, .. } => *mass_kg,
                _ => 0.0,
            })
            .sum();
        // The mass of the product if all the sulfide became oxide.
        let all_oxide = ZincAmounts {
            zno: p.zno + p.zns,
            zns: 0.0,
            ..p
        }
        .mass_kg(elements)?
            + inert_kg;
        let f = values.roast.residual_sulfur;
        // r mol of ZnS kept so that r M_S = f (all_oxide + r (M_ZnS - M_ZnO)).
        let kept = (f * all_oxide / (m_s - f * (m_zns - m_zno))).min(a.zns);
        blende = (a.zns - kept).max(0.0).min(o2 / 1.5);
        o2 -= 1.5 * blende;
        p.zns -= blende;
        p.zno += blende;
    }
    let so2 = blende + 2.0 * pyrite;
    let n2 = o2_in * N2_PER_O2;
    let mut exchange = BTreeMap::new();
    // What the solids gained from the room (+) or gave to it (-).
    add(
        &mut exchange,
        "O",
        2.0 * (o2_in - o2) - 2.0 * so2 - 2.0 * calcined,
    );
    add(&mut exchange, "S", -so2);
    add(&mut exchange, "C", -calcined);
    let heat_j = roast_heat(&a, &p, o2_in, o2, so2, calcined, n2, t, thermo).ok();
    let mass = p.mass_kg(elements)?;
    let sulfur_fraction = if mass > 0.0 {
        (p.zns + 2.0 * p.fes2) * molar_mass("S", elements)? / mass
    } else {
        0.0
    };
    let to_oxide = a.zns + a.znco3;
    Ok(ZincRoastResult {
        settings: *settings,
        product: p,
        inert,
        o2_in_mol: o2_in,
        o2_out_mol: o2,
        so2_out_mol: so2,
        co2_out_mol: calcined,
        n2_mol: n2,
        zinc_to_oxide: if to_oxide > 0.0 {
            (blende + calcined) / to_oxide
        } else {
            0.0
        },
        sulfur_fraction,
        heat_j,
        atmosphere_exchange_mol: exchange,
        unmodelled: vec![
            "zinc sulfate and zinc ferrite".into(),
            "dust carried off by the draught".into(),
            "the rate of roasting (the air ratio is the extent)".into(),
            "the furnace's fuel, walls and losses".into(),
        ],
    })
}

#[allow(clippy::too_many_arguments)]
fn roast_heat(
    before: &ZincAmounts,
    after: &ZincAmounts,
    o2_in: f64,
    o2_out: f64,
    so2: f64,
    co2: f64,
    n2: f64,
    t: f64,
    thermo: &ZincThermo,
) -> Result<f64, Error> {
    let l = &thermo.lead;
    let out = solids_heat(after, t, thermo)?
        + o2_out * l.base_enthalpy_of(Species::Oxygen, t)?
        + so2 * l.enthalpy_of(LeadSpecies::SulfurDioxide, t)?
        + co2 * l.base_enthalpy_of(Species::CarbonDioxide, t)?
        + n2 * l.base_enthalpy_of(Species::Nitrogen, t)?;
    let r = REFERENCE_K;
    let before_h = solids_heat(before, r, thermo)?
        + o2_in * l.base_enthalpy_of(Species::Oxygen, r)?
        + n2 * l.base_enthalpy_of(Species::Nitrogen, r)?;
    Ok(out - before_h)
}

/// The enthalpy of the solids of `a` at `kelvin`, J.
fn solids_heat(a: &ZincAmounts, kelvin: f64, thermo: &ZincThermo) -> Result<f64, Error> {
    let l = &thermo.lead;
    let mut e = 0.0;
    if a.zn > 0.0 {
        e += a.zn * thermo.condensed_enthalpy(kelvin)?;
    }
    if a.zno > 0.0 {
        e += a.zno * l.enthalpy_of(LeadSpecies::Zincite, kelvin)?;
    }
    if a.zns > 0.0 {
        e += a.zns * l.enthalpy_of(LeadSpecies::Sphalerite, kelvin)?;
    }
    if a.znco3 > 0.0 {
        e += a.znco3 * thermo.smithsonite_enthalpy(kelvin)?;
    }
    if a.fes2 > 0.0 {
        e += a.fes2 * l.enthalpy_of(LeadSpecies::Pyrite, kelvin)?;
    }
    if a.fe2o3 > 0.0 {
        e += a.fe2o3 * l.base_enthalpy_of(Species::Hematite, kelvin)?;
    }
    if a.fe > 0.0 {
        e += a.fe * l.base_enthalpy_of(Species::Iron, kelvin)?;
    }
    if a.sio2 > 0.0 {
        e += a.sio2 * l.base_enthalpy_of(Species::Quartz, kelvin)?;
    }
    Ok(e)
}

// ---------------------------------------------------------------------------
// Retort
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZincRetortSettings {
    /// Temperature of the charge, K.
    pub charge_k: f64,
    /// Temperature of the condenser, K.
    pub condenser_k: f64,
    /// Time of the distillation, s.
    pub hold_s: f64,
}

impl ZincRetortSettings {
    pub fn seconds(&self) -> Result<f64, Error> {
        if !(self.hold_s.is_finite() && self.hold_s >= 0.0) {
            return Err(Error::Input("hold times must be nonnegative"));
        }
        Ok(RETORT_HEAT_AND_COOL_S + self.hold_s)
    }

    pub fn validate(&self, v: &ZincValues) -> Result<(), Error> {
        let r = &v.retort;
        self.seconds()?;
        if !(self.charge_k.is_finite()
            && (r.charge_min_k..=r.charge_max_k).contains(&self.charge_k))
        {
            return Err(Error::Range("the retort charge is outside 1073 to 1573 K"));
        }
        if !(self.condenser_k.is_finite()
            && (r.condenser_min_k..=r.condenser_max_k).contains(&self.condenser_k))
        {
            return Err(Error::Range("the condenser is outside 600 to 1100 K"));
        }
        Ok(())
    }
}

/// The reducing fuel of a retort charge: the carbon that can reduce, the elements that leave
/// as gas when it is heated (moisture and volatile matter) and the solids that stay.
#[derive(Debug, Clone, PartialEq)]
pub struct ReducingFuel {
    pub carbon_mol: f64,
    pub volatiles_mol: BTreeMap<String, f64>,
    pub solids: Vec<Component>,
}

/// Splits a charcoal, coke or coal lot. Coal gives its printed fixed carbon; a material
/// known by its elements only gives its carbon [simplification].
pub fn reducing_fuel(lot: &Lot, elements: &ElementTable) -> Result<ReducingFuel, Error> {
    lot.validate(elements)?;
    let m_c = molar_mass("C", elements)?;
    let mut carbon = 0.0;
    let mut bound = BTreeMap::new();
    let mut solids = Vec::new();
    for c in &lot.components {
        match c {
            Component::Phase {
                species: Species::Carbon,
                mol,
            } => carbon += mol,
            Component::Chemical { formula, mol, .. } if formula == "C" => carbon += mol,
            Component::Chemical { formula, .. } if formula == "H2O" => {
                for (el, n) in Lot::new("", "", vec![c.clone()]).element_mol(elements)? {
                    add(&mut bound, &el, n);
                }
            }
            Component::Matrix { .. } => {
                for (el, n) in Lot::new("", "", vec![c.clone()]).element_mol(elements)? {
                    add(&mut bound, &el, n);
                }
            }
            other => solids.push(other.clone()),
        }
    }
    let bound_carbon = bound.get("C").copied().unwrap_or(0.0);
    if bound_carbon > 0.0 {
        let fixed = match &lot.coal_analysis {
            Some(analysis) => {
                (analysis.fixed_carbon * lot.mass_kg(elements)? / m_c - carbon).max(0.0)
            }
            None => bound_carbon,
        }
        .min(bound_carbon);
        carbon += fixed;
        add(&mut bound, "C", -fixed);
    }
    bound.retain(|_, n| *n > 0.0);
    Ok(ReducingFuel {
        carbon_mol: carbon,
        volatiles_mol: bound,
        solids,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZincRetortResult {
    pub settings: ZincRetortSettings,
    pub gas: RetortGas,
    /// Whether the gas reached 1 bar, so that zinc was reduced and came over.
    pub distils: bool,
    pub spelter: ZincAmounts,
    pub blue_powder: ZincAmounts,
    pub residue: ZincAmounts,
    /// Rock, ash and carbon left over, as they are.
    pub residue_extra: Vec<Component>,
    pub zinc_in_charge_mol: f64,
    pub reduced_mol: f64,
    /// Zinc vapour lost into the walls and joints, and out of the condenser with the gas.
    pub lost_to_walls_mol: f64,
    pub uncondensed_mol: f64,
    /// Zinc oxidised again by the carbon dioxide in the condenser.
    pub reoxidised_mol: f64,
    pub co_out_mol: f64,
    pub co2_out_mol: f64,
    pub carbon_short: bool,
    /// Zinc of the charge that is in the spelter.
    pub recovery: f64,
    /// Heat from the charge at 298.15 K to the vapour and residue at the charge temperature, J
    /// (the volatile matter, the ash and the unchanged zinc sulfide, whose printed rows end at
    /// 1300 K, not counted). None where a species lacks printed rows.
    pub heat_j: Option<f64>,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
    pub unmodelled: Vec<String>,
}

impl ZincRetortResult {
    pub fn spelter_lot(&self, origin: &str) -> Lot {
        self.spelter.lot(SPELTER_RECORD, origin)
    }
    pub fn blue_powder_lot(&self, origin: &str) -> Lot {
        self.blue_powder.lot(BLUE_POWDER_RECORD, origin)
    }
    pub fn residue_lot(&self, origin: &str) -> Lot {
        let mut lot = self.residue.lot(RESIDUE_RECORD, origin);
        lot.components.extend(self.residue_extra.iter().cloned());
        lot
    }
}

/// One distillation: roasted ore (and any blue powder in it) with a reducing fuel.
pub fn retort(
    charge: &Lot,
    fuel: &Lot,
    settings: &ZincRetortSettings,
    values: &ZincValues,
    thermo: &ZincThermo,
    elements: &ElementTable,
) -> Result<ZincRetortResult, Error> {
    settings.validate(values)?;
    charge.validate(elements)?;
    let (a, inert) = ZincAmounts::of_lot(charge)?;
    if a.znco3 > 0.0 || a.fes2 > 0.0 {
        return Err(Error::Input(
            "the retort takes roasted or calcined ore: calcine or roast it first",
        ));
    }
    if a.zinc_mol() <= 0.0 {
        return Err(Error::Input("the retort charge holds no zinc"));
    }
    let fuel_parts = reducing_fuel(fuel, elements)?;
    if fuel_parts.carbon_mol <= 0.0 {
        return Err(Error::Input("the retort needs carbon (coal or charcoal)"));
    }
    let v = &values.retort;
    let t = settings.charge_k;
    let gas = thermo.retort_gas(t)?;
    let distils = gas.total_bar() >= ATMOSPHERE_BAR;
    let mut carbon = fuel_parts.carbon_mol;
    // The iron oxide takes its carbon first [simplification].
    let iron_oxide = a.fe2o3.min(carbon / 3.0);
    carbon -= 3.0 * iron_oxide;
    // CO2 to CO of the gas over the carbon.
    let q = gas.co2_bar / gas.co_bar;
    let carbon_per_oxide = (1.0 + q) / (1.0 + 2.0 * q);
    let wanted = if distils {
        a.zno * (1.0 - v.unvolatilised)
    } else {
        0.0
    };
    let reduced = wanted.min(carbon / carbon_per_oxide);
    let carbon_short = reduced < wanted;
    carbon = (carbon - reduced * carbon_per_oxide).max(0.0);
    let co_made = reduced / (1.0 + 2.0 * q);
    let co2_made = q * co_made;
    // Metal already in the charge (blue powder going round) boils off with the rest.
    let metal = if distils || t >= thermo.zinc_boiling_k() {
        a.zn
    } else {
        0.0
    };
    let vapour = reduced + metal;
    let walls = vapour * v.wall_and_leak;
    let to_condenser = vapour - walls;
    let reoxidised = to_condenser.min(co2_made);
    let left = to_condenser - reoxidised;
    let dry_gas = co_made + co2_made + 3.0 * iron_oxide;
    let p = thermo.vapour_pressure_bar(settings.condenser_k)?;
    let uncondensed = if p >= ATMOSPHERE_BAR {
        left
    } else {
        (p / (ATMOSPHERE_BAR - p) * dry_gas).min(left)
    };
    let condensed = left - uncondensed;
    let (liquid, dust) = if settings.condenser_k < thermo.zinc_melting_k() {
        (0.0, condensed)
    } else {
        (condensed * (1.0 - v.blue_powder), condensed * v.blue_powder)
    };
    let spelter = ZincAmounts {
        zn: liquid,
        ..ZincAmounts::default()
    };
    let blue_powder = ZincAmounts {
        zn: dust,
        zno: reoxidised,
        ..ZincAmounts::default()
    };
    let residue = ZincAmounts {
        zn: a.zn - metal,
        zno: a.zno - reduced,
        zns: a.zns,
        fe2o3: a.fe2o3 - iron_oxide,
        fe: a.fe + 2.0 * iron_oxide,
        sio2: a.sio2,
        ..ZincAmounts::default()
    };
    let mut residue_extra = inert;
    residue_extra.extend(fuel_parts.solids.iter().cloned());
    if carbon > 0.0 {
        residue_extra.push(Component::Phase {
            species: Species::Carbon,
            mol: carbon,
        });
    }
    // The gas: CO and CO2 (the reoxidation turns CO2 back to CO), the zinc vapour lost and
    // the volatile matter of the fuel.
    let co_out = co_made + 3.0 * iron_oxide + reoxidised;
    let co2_out = co2_made - reoxidised;
    let mut exchange = BTreeMap::new();
    add(&mut exchange, "C", -(co_out + co2_out));
    add(&mut exchange, "O", -(co_out + 2.0 * co2_out));
    add(&mut exchange, "Zn", -(walls + uncondensed));
    for (el, n) in &fuel_parts.volatiles_mol {
        add(&mut exchange, el, -n);
    }
    let heat_j = (|| -> Result<f64, Error> {
        let l = &thermo.lead;
        let carbon_in = fuel_parts.carbon_mol;
        let out = vapour * thermo.vapour_enthalpy(t)?
            + (co_made + 3.0 * iron_oxide) * l.base_enthalpy_of(Species::CarbonMonoxide, t)?
            + co2_made * l.base_enthalpy_of(Species::CarbonDioxide, t)?
            + carbon * l.base_enthalpy_of(Species::Carbon, t)?
            + solids_heat(
                &ZincAmounts {
                    zns: 0.0,
                    ..residue
                },
                t,
                thermo,
            )?;
        let before = solids_heat(&ZincAmounts { zns: 0.0, ..a }, REFERENCE_K, thermo)?
            + carbon_in * l.base_enthalpy_of(Species::Carbon, REFERENCE_K)?;
        Ok(out - before)
    })()
    .ok();
    let zinc = a.zinc_mol();
    Ok(ZincRetortResult {
        settings: *settings,
        gas,
        distils,
        spelter,
        blue_powder,
        residue,
        residue_extra,
        zinc_in_charge_mol: zinc,
        reduced_mol: reduced,
        lost_to_walls_mol: walls,
        uncondensed_mol: uncondensed,
        reoxidised_mol: reoxidised,
        co_out_mol: co_out,
        co2_out_mol: co2_out,
        carbon_short,
        recovery: liquid / zinc,
        heat_j,
        atmosphere_exchange_mol: exchange,
        unmodelled: vec![
            "the rate of reduction and the heat flow into the retort".into(),
            "the heat taken up by the unreduced zinc sulfide".into(),
            "lead, cadmium and iron carried over into the spelter".into(),
            "zinc silicate, ferrite and the zinc the retort clay turns to spinel (within the wall loss)".into(),
            "the furnace's fuel (the works takes the printed ratio)".into(),
        ],
    })
}

// ---------------------------------------------------------------------------
// Assay
// ---------------------------------------------------------------------------

/// The gravimetric zinc assay: the sample is dissolved, the iron removed, the zinc
/// precipitated as carbonate, ignited and weighed as ZnO [simplification: complete].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZincAssay {
    pub zno_mol: f64,
    pub zno_kg: f64,
    pub sample_kg: f64,
    pub sample_elements_mol: BTreeMap<String, f64>,
}

pub fn assay_zinc(sample: &Lot, elements: &ElementTable) -> Result<ZincAssay, Error> {
    sample.validate(elements)?;
    let sample_elements_mol = sample.element_mol(elements)?;
    let sample_kg = sample.mass_kg(elements)?;
    if !(sample_kg.is_finite() && sample_kg > 0.0) {
        return Err(Error::Input("an empty sample cannot be assayed"));
    }
    let zinc = sample_elements_mol.get("Zn").copied().unwrap_or(0.0);
    Ok(ZincAssay {
        zno_mol: zinc,
        zno_kg: zinc * molar_mass("ZnO", elements)?,
        sample_kg,
        sample_elements_mol,
    })
}

/// The zinc mass fraction of a sample from the ZnO weighed (the player's calculation).
pub fn zinc_fraction(zno_kg: f64, sample_kg: f64, elements: &ElementTable) -> Result<f64, Error> {
    if !(zno_kg.is_finite() && zno_kg >= 0.0 && sample_kg.is_finite() && sample_kg > 0.0) {
        return Err(Error::Input("masses must be positive"));
    }
    Ok(zno_kg / molar_mass("ZnO", elements)? * molar_mass("Zn", elements)? / sample_kg)
}
