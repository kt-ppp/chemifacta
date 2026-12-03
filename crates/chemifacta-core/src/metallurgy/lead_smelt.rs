//! MET3a-2: the lead blast furnace (溶鉱炉), operating-value model. No
//! equilibrium is computed (PbO has no printed liquid rows above 1000 K, so
//! the furnace's reactions are not evaluated); the element destinations and
//! the coke ratio are the source's operating values in
//! `data/metallurgy/lead-smelting.toml` [史料 / 暫定], and every element
//! balance closes by construction (docs/process/MET3a-2.md).
//!
//! Charge: the ore, an iron flux, a limestone flux and the coke are lots as
//! the warehouse holds them (their real components: the gangue of the ore and
//! the fluxes, the clay, the ash and volatile matter of the coke). Nothing is
//! idealised to a pure reagent. The furnace works on the elements:
//!
//! - lead, silver and sulfur go where the operating values put them
//!   (bullion, slag as PbO, dust and matte; the sulfur as SO2 to the top gas
//!   and the rest in the matte);
//! - zinc, iron, silicon, aluminium, calcium, magnesium and the other
//!   rock-forming metals leave as oxides in the slag (the gangue and the
//!   fluxes' rock are *in* the slag, not beside it); unresolved ash goes to
//!   the slag with its mass;
//! - the carbon of the carbonates leaves as CO2, the rest of the carbon as
//!   CO [simplification: the carbon of the coke is not split between CO and
//!   CO2 by the shaft's gas equilibrium]; hydrogen as steam; nitrogen as N2;
//! - the blast air's oxygen is the balance of oxygen atoms (it must be
//!   nonnegative) and brings its nitrogen.
//!
//! The slag composition is a result: it is compared with the printed ranges
//! (SiO2 30-33 %, FeO 27-50 %, CaO 12-28 %, E) and reported, never fitted.
//! No heat is reported [simplification: not evaluated].
//! Deterministic: fixed orders, no randomness.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::{
    element::ElementTable,
    metallurgy::{
        Error,
        lot::{Component, Lot, species_molar_mass_formula},
        thermo::Species,
    },
};

pub const SMELT_SOURCE: &str = include_str!("../../../../data/metallurgy/lead-smelting.toml");

/// Ledger records of the furnace's materials and products.
pub const BULLION_RECORD: &str = "material.lead_bullion";
pub const SLAG_RECORD: &str = "material.lead_blast_slag";
pub const DUST_RECORD: &str = "material.lead_furnace_dust";

/// The operating values of the blast furnace (data/metallurgy/lead-smelting.toml).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmeltValues {
    pub schema_version: u32,
    pub classification: String,
    pub coke_share_of_charge: f64,
    pub lead_to_bullion: f64,
    pub lead_to_slag: f64,
    pub lead_to_dust_matte: f64,
    pub silver_to_bullion: f64,
    pub silver_to_slag: f64,
    pub silver_to_dust_matte: f64,
    pub sulfur_to_so2: f64,
    pub sulfur_to_dust_matte: f64,
    /// The printed slag ranges (mass fraction of the slag, [min, max]):
    /// a comparison only, never a target.
    pub slag_sio2_range: [f64; 2],
    pub slag_feo_range: [f64; 2],
    pub slag_cao_range: [f64; 2],
}

impl SmeltValues {
    pub fn bundled() -> Result<Self, Error> {
        let v: Self = toml::from_str(SMELT_SOURCE)
            .map_err(|e| Error::Data(format!("lead smelting values: {e}")))?;
        v.validate()?;
        Ok(v)
    }

    pub fn validate(&self) -> Result<(), Error> {
        let frac = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
        let sums = (self.lead_to_bullion + self.lead_to_slag + self.lead_to_dust_matte - 1.0).abs()
            < 1e-9
            && (self.silver_to_bullion + self.silver_to_slag + self.silver_to_dust_matte - 1.0)
                .abs()
                < 1e-9
            && (self.sulfur_to_so2 + self.sulfur_to_dust_matte - 1.0).abs() < 1e-9;
        let range = |r: &[f64; 2]| frac(r[0]) && frac(r[1]) && r[0] < r[1];
        if self.schema_version != 1
            || !(0.0..=1.0).contains(&self.coke_share_of_charge)
            || ![
                self.lead_to_bullion,
                self.lead_to_slag,
                self.lead_to_dust_matte,
                self.silver_to_bullion,
                self.silver_to_slag,
                self.silver_to_dust_matte,
                self.sulfur_to_so2,
                self.sulfur_to_dust_matte,
            ]
            .iter()
            .all(|x| frac(*x))
            || !sums
            || !range(&self.slag_sio2_range)
            || !range(&self.slag_feo_range)
            || !range(&self.slag_cao_range)
        {
            return Err(Error::Data("lead smelting values are inconsistent".into()));
        }
        Ok(())
    }
}

/// The coke the sourced share asks for, kg, for a charge of `charge_kg`
/// (ore and fluxes together).
pub fn coke_kg(charge_kg: f64, values: &SmeltValues) -> f64 {
    values.coke_share_of_charge * charge_kg
}

/// Elements the furnace model takes in its charge; any other is refused.
const ALLOWED: [&str; 18] = [
    "Pb", "Ag", "S", "Zn", "Fe", "Si", "Al", "Ca", "Mg", "Mn", "Na", "K", "Ti", "P", "C", "H", "O",
    "N",
];

/// The slag oxides: (element, atoms of it per formula unit, formula, ledger
/// record, oxygen atoms per formula unit). Iron is wustite (FeO), the oxide
/// of the slag [simplification: no metallic iron or magnetite].
const SLAG_OXIDES: [(&str, f64, &str, &str, f64); 11] = [
    ("Si", 1.0, "SiO2", "substance.quartz", 2.0),
    ("Fe", 1.0, "FeO", "substance.ferrous_oxide", 1.0),
    ("Ca", 1.0, "CaO", "species.legacy_024", 1.0),
    ("Al", 2.0, "Al2O3", "substance.alumina", 3.0),
    ("Mg", 1.0, "MgO", "substance.magnesia", 1.0),
    ("Mn", 1.0, "MnO", "substance.manganese_oxide", 1.0),
    ("Na", 2.0, "Na2O", "substance.sodium_oxide", 1.0),
    ("K", 2.0, "K2O", "substance.potassium_oxide", 1.0),
    ("Ti", 1.0, "TiO2", "substance.titania", 2.0),
    ("P", 2.0, "P2O5", "substance.phosphorus_pentoxide", 5.0),
    ("Zn", 1.0, "ZnO", "substance.zincite", 1.0),
];

/// One of the slag's printed ranges against the slag this charge made.
#[derive(Debug, Clone, PartialEq)]
pub struct SlagCheck {
    pub oxide: &'static str,
    /// Mass fraction of the slag.
    pub fraction: f64,
    pub min: f64,
    pub max: f64,
    pub within: bool,
}

/// A furnace day's products and gases.
#[derive(Debug, Clone, PartialEq)]
pub struct SmeltResult {
    pub bullion: Lot,
    pub slag: Lot,
    pub dust: Lot,
    /// Gases to the top: formula -> mol (SO2, CO, CO2, H2O, N2).
    pub gas_mol: BTreeMap<String, f64>,
    /// Oxygen of the blast air, mol O2 (the balance of oxygen atoms).
    pub air_o2_mol: f64,
    pub lead_recovery: f64,
    pub silver_recovery: f64,
    /// The slag against the printed ranges (SiO2, FeO, CaO).
    pub slag_checks: Vec<SlagCheck>,
    /// Coke over the charge (ore and fluxes), as charged.
    pub coke_share_of_charge: f64,
    /// Heat is not evaluated (no PbO liquid rows above 1000 K).
    pub heat_evaluated: bool,
}

fn add(map: &mut BTreeMap<String, f64>, element: &str, mol: f64) {
    *map.entry(element.to_owned()).or_insert(0.0) += mol;
}

fn chemical_lot(material: &str, origin: &str, parts: Vec<(&str, &str, &str, f64)>) -> Lot {
    Lot::new(
        material,
        origin,
        parts
            .into_iter()
            .filter(|(_, _, _, mol)| *mol > 0.0)
            .map(|(record, formula, phase, mol)| Component::Chemical {
                record: record.into(),
                formula: formula.into(),
                phase: phase.into(),
                mol,
            })
            .collect(),
    )
}

/// Smelt a charge: the `ore`, the `iron_flux`, the `limestone` and the `coke`
/// as lots with their real components.
pub fn smelt(
    ore: &Lot,
    iron_flux: &Lot,
    limestone: &Lot,
    coke: &Lot,
    values: &SmeltValues,
    e: &ElementTable,
) -> Result<SmeltResult, Error> {
    values.validate()?;
    let lots = [ore, iron_flux, limestone, coke];
    let mut el: BTreeMap<String, f64> = BTreeMap::new();
    let mut calcite = 0.0;
    let mut unresolved: BTreeMap<String, f64> = BTreeMap::new();
    let mut charge_kg = 0.0;
    for (i, lot) in lots.iter().enumerate() {
        for (k, v) in lot.element_mol(e)? {
            if !ALLOWED.contains(&k.as_str()) {
                return Err(Error::Range(
                    "charge element outside the lead furnace model",
                ));
            }
            add(&mut el, &k, v);
        }
        calcite += lot.phase_mol(Species::Calcite);
        for (record, kg) in lot.unresolved_kg() {
            *unresolved.entry(record).or_insert(0.0) += kg;
        }
        if i < 3 {
            charge_kg += lot.mass_kg(e)?;
        }
    }
    let get = |m: &BTreeMap<String, f64>, k: &str| m.get(k).copied().unwrap_or(0.0);
    let (pb, ag, s) = (get(&el, "Pb"), get(&el, "Ag"), get(&el, "S"));
    if pb.is_nan() || pb <= 0.0 {
        return Err(Error::Input("the lead blast furnace needs lead in the ore"));
    }
    let v = values;

    // Lead and silver; sulfur.
    let (pb_bullion, pb_slag, pb_dust) = (
        v.lead_to_bullion * pb,
        v.lead_to_slag * pb,
        v.lead_to_dust_matte * pb,
    );
    let (ag_bullion, ag_slag, ag_dust) = (
        v.silver_to_bullion * ag,
        v.silver_to_slag * ag,
        v.silver_to_dust_matte * ag,
    );
    let (s_so2, s_dust) = (v.sulfur_to_so2 * s, v.sulfur_to_dust_matte * s);

    // Rock-forming metals as oxides in the slag; oxygen they hold.
    let mut slag_parts: Vec<(&str, &str, &str, f64)> = Vec::new();
    let mut oxide_o = 0.0;
    let mut oxide_mol: BTreeMap<&str, f64> = BTreeMap::new();
    for (element, atoms, formula, record, o_atoms) in SLAG_OXIDES {
        let mol = get(&el, element) / atoms;
        if mol > 0.0 {
            slag_parts.push((record, formula, "s", mol));
            oxide_o += mol * o_atoms;
            oxide_mol.insert(formula, mol);
        }
    }
    slag_parts.push(("substance.lead_oxide", "PbO", "s", pb_slag));
    slag_parts.push(("substance.silver", "Ag", "s", ag_slag));
    oxide_o += pb_slag;

    // Gases: CO2 from the carbonates, CO from the rest of the carbon, steam
    // from the hydrogen, N2 from the nitrogen.
    let carbon = get(&el, "C");
    let co2 = calcite.min(carbon);
    let co = carbon - co2;
    let h2o = get(&el, "H") / 2.0;
    let o_in = get(&el, "O");
    let o_out = 2.0 * s_so2 + co + 2.0 * co2 + h2o + oxide_o;
    let o_air = o_out - o_in;
    if o_air < -1e-9 * (1.0 + o_out.abs()) {
        return Err(Error::Balance(
            "the charge gives more oxygen than the furnace takes".into(),
        ));
    }
    let air_o2 = o_air.max(0.0) / 2.0;
    let n2 = get(&el, "N") / 2.0 + air_o2 * 79.0 / 21.0;

    let mut slag = chemical_lot(SLAG_RECORD, "lead-blast-furnace", slag_parts);
    for (record, mass_kg) in unresolved {
        if mass_kg > 0.0 {
            slag.components
                .push(Component::Unresolved { record, mass_kg });
        }
    }
    let bullion = chemical_lot(
        BULLION_RECORD,
        "lead-blast-furnace",
        vec![
            ("substance.lead", "Pb", "l", pb_bullion),
            ("substance.silver", "Ag", "s", ag_bullion),
        ],
    );
    let dust = chemical_lot(
        DUST_RECORD,
        "lead-blast-furnace",
        vec![
            ("substance.lead", "Pb", "s", pb_dust),
            ("substance.silver", "Ag", "s", ag_dust),
            ("element.s", "S", "s", s_dust),
        ],
    );
    let mut gas_mol = BTreeMap::new();
    for (formula, mol) in [
        ("SO2", s_so2),
        ("CO", co),
        ("CO2", co2),
        ("H2O", h2o),
        ("N2", n2),
    ] {
        if mol > 0.0 {
            gas_mol.insert(formula.to_owned(), mol);
        }
    }

    // The slag against the printed ranges.
    let slag_kg = slag.mass_kg(e)?;
    let mut slag_checks = Vec::new();
    for (oxide, range) in [
        ("SiO2", v.slag_sio2_range),
        ("FeO", v.slag_feo_range),
        ("CaO", v.slag_cao_range),
    ] {
        let kg =
            oxide_mol.get(oxide).copied().unwrap_or(0.0) * species_molar_mass_formula(oxide, e)?;
        let fraction = if slag_kg > 0.0 { kg / slag_kg } else { 0.0 };
        slag_checks.push(SlagCheck {
            oxide,
            fraction,
            min: range[0],
            max: range[1],
            within: fraction >= range[0] && fraction <= range[1],
        });
    }
    let coke_share = if charge_kg > 0.0 {
        coke.mass_kg(e)? / charge_kg
    } else {
        0.0
    };
    Ok(SmeltResult {
        bullion,
        slag,
        dust,
        gas_mol,
        air_o2_mol: air_o2,
        lead_recovery: pb_bullion / pb,
        silver_recovery: if ag > 0.0 { ag_bullion / ag } else { 0.0 },
        slag_checks,
        coke_share_of_charge: coke_share,
        heat_evaluated: false,
    })
}
