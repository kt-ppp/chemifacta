//! NUC1d: the radiochemistry of uranium and thorium ores, on lots that carry
//! nuclides (`Lot::nuclides`). Each operation takes the lot and the reagents
//! the caller charges (mol), works out the reactions from their stoichiometry
//! and the settings (`data/nuclear/radiochem.toml`), and routes every
//! component to the liquid, the solid or the gas. The chemistry sees elements
//! only: a nuclide goes where its element goes (no isotope effect), and the
//! nuclides follow the components (so the lots stay in step).
//!
//! What this module does not do (scope, docs/process/NUC1d.md): it does not
//! change the isotopic composition of any element, makes no fission or
//! neutron product, and holds no process for enrichment or reprocessing. The
//! only separation of nuclides of one element from each other is the decay.
//!
//! Elements are closed exactly: the elements of the lot and of the reagents
//! charged equal the elements of the three lots made. Trace series elements
//! (everything but the uranium or thorium of the ore) move as the oxide they
//! stand for, or as free atoms, and take no reagent while they move
//! [simplification]; they take the chloride form where the radium salt is made.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use thiserror::Error;

use super::ore::SERIES_ELEMENTS;
use super::{NuclideInventory, NuclideTable};
use crate::element::ElementTable;
use crate::formula::Formula;
use crate::metallurgy::lot::{Component, Lot, species_molar_mass_formula};

#[derive(Debug, Error)]
pub enum RadiochemError {
    #[error("radiochemistry input: {0}")]
    Input(&'static str),
    #[error("radiochemistry: the lot holds no {0}")]
    Missing(&'static str),
    #[error("radiochemistry data: {0}")]
    Data(String),
}

impl RadiochemError {
    /// Stable key of the refusal (no display text).
    pub fn key(&self) -> &'static str {
        match self {
            Self::Input(_) => "radiochem.invalid_input",
            Self::Missing(_) => "radiochem.missing_material",
            Self::Data(_) => "radiochem.data",
        }
    }
}

type Result<T> = std::result::Result<T, RadiochemError>;

fn data(e: impl std::fmt::Display) -> RadiochemError {
    RadiochemError::Data(e.to_string())
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Leach {
    pub uranium_extraction: f64,
    pub liquor_fraction: BTreeMap<String, f64>,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Diuranate {
    pub recovery: f64,
    pub solid_fraction: BTreeMap<String, f64>,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Monazite {
    pub digest_extraction: f64,
    pub liquor_fraction: BTreeMap<String, f64>,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thorium {
    pub th_centre_ph: f64,
    pub th_width_ph: f64,
    pub ree_centre_ph: f64,
    pub ree_width_ph: f64,
    pub solid_fraction: BTreeMap<String, f64>,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThoriumNitrate {
    pub recovery: f64,
    pub solution_fraction: BTreeMap<String, f64>,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RareEarths {
    pub recovery: f64,
    pub solid_fraction: BTreeMap<String, f64>,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Radium {
    pub doerner_hoskins: f64,
    pub barium_floor: f64,
    pub residue_dissolve_radium: f64,
    pub residue_dissolve_lead: f64,
    pub chloride_alpha: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RadioSettings {
    pub schema_version: u32,
    pub leach: Leach,
    pub diuranate: Diuranate,
    pub monazite: Monazite,
    pub thorium: Thorium,
    pub thorium_nitrate: ThoriumNitrate,
    pub rare_earths: RareEarths,
    pub radium: Radium,
}

impl RadioSettings {
    pub fn builtin() -> Result<Arc<Self>> {
        static S: OnceLock<std::result::Result<Arc<RadioSettings>, String>> = OnceLock::new();
        S.get_or_init(|| {
            let s: RadioSettings =
                toml::from_str(include_str!("../../../../data/nuclear/radiochem.toml"))
                    .map_err(|e| e.to_string())?;
            s.validate().map_err(|e| e.to_string())?;
            Ok(Arc::new(s))
        })
        .clone()
        .map_err(RadiochemError::Data)
    }

    pub fn validate(&self) -> Result<()> {
        let unit = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
        let maps = [
            &self.leach.liquor_fraction,
            &self.diuranate.solid_fraction,
            &self.monazite.liquor_fraction,
            &self.thorium.solid_fraction,
            &self.thorium_nitrate.solution_fraction,
            &self.rare_earths.solid_fraction,
        ];
        let scalars = [
            self.leach.uranium_extraction,
            self.diuranate.recovery,
            self.monazite.digest_extraction,
            self.thorium_nitrate.recovery,
            self.rare_earths.recovery,
            self.radium.barium_floor,
            self.radium.residue_dissolve_radium,
            self.radium.residue_dissolve_lead,
        ];
        if self.schema_version != 1
            || !scalars.iter().all(|x| unit(*x))
            || !maps.iter().all(|m| {
                m.iter()
                    .all(|(k, v)| SERIES_ELEMENTS.contains(&k.as_str()) && unit(*v))
            })
            || !(self.radium.doerner_hoskins >= 1.0 && self.radium.doerner_hoskins <= 3.0)
            || !(self.radium.chloride_alpha >= 1.0 && self.radium.chloride_alpha <= 3.0)
            || !(self.thorium.th_width_ph > 0.0 && self.thorium.ree_width_ph > 0.0)
        {
            return Err(RadiochemError::Data("invalid radiochem.toml".into()));
        }
        Ok(())
    }
}

/// The three lots an operation makes, and the reagents it charged.
#[derive(Debug, Clone, PartialEq)]
pub struct Routed {
    pub liquid: Lot,
    pub solid: Lot,
    pub gas: Lot,
    /// What the caller put in (the reagents charged, as chemicals): the
    /// elements of the input lot plus these equal the elements of the three.
    pub charged: Lot,
}

const SULFURIC: &str = "H2SO4";
const WATER: &str = "H2O";
const RARE_EARTHS: [(&str, &str, &str); 3] = [
    ("Ce", "CePO4", "Ce2(SO4)3"),
    ("La", "LaPO4", "La2(SO4)3"),
    ("Nd", "NdPO4", "Nd2(SO4)3"),
];

/// Ledger records of the chemicals of the steps (data/ledger/nuc1d.toml and the
/// older records of the reagents).
const RECORDS: [(&str, &str); 41] = [
    ("UO2", "substance.uraninite"),
    ("UO2SO4", "substance.uranyl_sulfate"),
    ("Na2U2O7", "substance.sodium_diuranate"),
    ("ThSiO4", "substance.thorite"),
    ("CePO4", "substance.cerium_phosphate"),
    ("LaPO4", "substance.lanthanum_phosphate"),
    ("NdPO4", "substance.neodymium_phosphate"),
    ("Ce2(SO4)3", "substance.cerium_sulfate"),
    ("La2(SO4)3", "substance.lanthanum_sulfate"),
    ("Nd2(SO4)3", "substance.neodymium_sulfate"),
    ("Th(SO4)2", "substance.thorium_sulfate"),
    ("Th3(PO4)4", "substance.thorium_phosphate"),
    ("Th(NO3)4", "substance.thorium_nitrate"),
    ("Th(C2O4)2", "substance.thorium_oxalate"),
    ("Ce2(C2O4)3", "substance.cerium_oxalate"),
    ("La2(C2O4)3", "substance.lanthanum_oxalate"),
    ("Nd2(C2O4)3", "substance.neodymium_oxalate"),
    ("H2C2O4", "substance.oxalic_acid"),
    ("RaCl2", "substance.radium_chloride"),
    ("RaSO4", "substance.radium_sulfate"),
    ("BaCl2", "substance.barium_chloride"),
    ("PbCl2", "substance.lead_chloride"),
    ("MnO2", "substance.pyrolusite"),
    ("MnSO4", "substance.manganese_sulfate"),
    ("Mn(OH)2", "substance.manganese_hydroxide"),
    ("Na3PO4", "substance.sodium_phosphate"),
    ("NaH2PO4", "substance.sodium_dihydrogen_phosphate"),
    ("BaSO4", "species.legacy_022"),
    ("C", "species.legacy_056"),
    ("CO", "species.legacy_052"),
    ("H2", "substance.hydrogen"),
    ("H2S", "substance.hydrogen_sulfide"),
    ("Na2SO4", "species.legacy_036"),
    ("NaNO3", "species.legacy_070"),
    ("NaOH", "substance.sodium_hydroxide"),
    ("PbSO4", "substance.anglesite"),
    ("SiO2", "substance.quartz"),
    ("H2SO4", "species.legacy_060"),
    ("HCl", "species.legacy_057"),
    ("HNO3", "species.legacy_069"),
    ("H3PO4", "aqueous.h3po4_aq"),
];

fn record_of(formula: &str) -> String {
    if formula == WATER {
        return "species.legacy_001".into();
    }
    RECORDS.iter().find(|(f, _)| *f == formula).map_or_else(
        || format!("substance.radiochem.{}", formula.to_lowercase()),
        |(_, r)| (*r).to_string(),
    )
}

fn chem(formula: &str, phase: &str, mol: f64) -> Component {
    Component::Chemical {
        record: record_of(formula),
        formula: formula.into(),
        phase: phase.into(),
        mol,
    }
}

/// Mol of a chemical in a lot, any phase.
pub fn mol_of(lot: &Lot, formula: &str) -> f64 {
    lot.components
        .iter()
        .filter_map(|c| match c {
            Component::Chemical {
                formula: f, mol, ..
            } if f == formula => Some(*mol),
            _ => None,
        })
        .sum()
}

fn put(lot: &mut Lot, formula: &str, phase: &str, mol: f64) {
    if mol <= 0.0 {
        return;
    }
    let slot = lot.components.iter_mut().find(|c| {
        matches!(c, Component::Chemical { formula: f, phase: p, .. } if f == formula && p == phase)
    });
    match slot {
        Some(Component::Chemical { mol: m, .. }) => *m += mol,
        _ => lot.components.push(chem(formula, phase, mol)),
    }
}

fn take(lot: &mut Lot, formula: &str, mol: f64) {
    let mut left = mol;
    for c in &mut lot.components {
        if let Component::Chemical {
            formula: f, mol: m, ..
        } = c
            && f == formula
            && left > 0.0
        {
            let t = left.min(*m);
            *m -= t;
            left -= t;
        }
    }
}

fn clean(lot: &mut Lot) {
    lot.components.retain(|c| match c {
        Component::Chemical { mol, .. } => *mol > 0.0,
        _ => true,
    });
}

fn finite_amount(x: f64) -> Result<f64> {
    if x.is_finite() && x >= 0.0 {
        Ok(x)
    } else {
        Err(RadiochemError::Input(
            "an amount must be finite and not negative",
        ))
    }
}

fn water_mol(kg: f64, elements: &ElementTable) -> Result<f64> {
    let m = species_molar_mass_formula(WATER, elements).map_err(data)?;
    Ok(finite_amount(kg)? / m)
}

/// A reagent lot: the chemicals charged, in the phase they are added in.
fn charged_lot(parts: &[(&str, &str, f64)]) -> Lot {
    let mut lot = Lot::new("material.radiochem_reagents", "reagents", Vec::new());
    for (f, p, m) in parts {
        put(&mut lot, f, p, *m);
    }
    lot
}

fn series_in(formula: &str, elements: &ElementTable) -> Result<Vec<String>> {
    let f = Formula::parse(formula, elements).map_err(data)?;
    Ok(f.composition()
        .keys()
        .filter(|e| SERIES_ELEMENTS.contains(&e.as_str()))
        .cloned()
        .collect())
}

fn atoms_of(c: &Component, symbol: &str, elements: &ElementTable) -> Result<f64> {
    match c {
        Component::Chemical { formula, mol, .. } => {
            let f = Formula::parse(formula, elements).map_err(data)?;
            Ok(f64::from(f.composition().get(symbol).copied().unwrap_or(0)) * mol)
        }
        _ => Ok(0.0),
    }
}

/// Splits a worked lot into liquid, solid and gas. Gas components go to the
/// gas. A component of a parent element (the uranium or thorium) goes by its
/// phase; a trace series element goes by its share to the liquid
/// (`trace_liquid`, `default_liquid` for the elements not listed; a step that
/// gives no table moves them by phase like everything else); everything
/// else goes by its phase (`aq` and `l` to the liquid, `s` to the solid). The
/// nuclides follow the components.
#[allow(clippy::too_many_arguments)]
fn route(
    work: Lot,
    charged: Lot,
    parents: &[&str],
    trace_liquid: &BTreeMap<String, f64>,
    default_liquid: f64,
    materials: (&str, &str, &str),
    table: &NuclideTable,
    elements: &ElementTable,
) -> Result<Routed> {
    let mut liquid = Lot::new(materials.0, &work.origin, Vec::new());
    let mut solid = Lot::new(materials.1, &work.origin, Vec::new());
    let mut gas = Lot::new(materials.2, &work.origin, Vec::new());
    for c in &work.components {
        let Component::Chemical {
            formula,
            phase,
            mol,
            ..
        } = c
        else {
            solid.components.push(c.clone());
            continue;
        };
        if *mol <= 0.0 {
            continue;
        }
        if phase == "g" {
            put(&mut gas, formula, "g", *mol);
            continue;
        }
        let series = series_in(formula, elements)?;
        let is_parent = series.iter().any(|s| parents.contains(&s.as_str()));
        if !series.is_empty() && !is_parent && !trace_liquid.is_empty() {
            let f = series
                .first()
                .and_then(|s| trace_liquid.get(s))
                .copied()
                .unwrap_or(default_liquid);
            put(&mut liquid, formula, phase, mol * f);
            put(&mut solid, formula, phase, mol * (1.0 - f));
        } else if phase == "aq" || phase == "l" {
            put(&mut liquid, formula, phase, *mol);
        } else {
            put(&mut solid, formula, phase, *mol);
        }
    }
    for l in [&mut liquid, &mut solid, &mut gas] {
        clean(l);
    }
    if let Some(inv) = &work.nuclides {
        let share = |lot: &Lot, symbol: &str| -> Result<f64> {
            lot.components
                .iter()
                .map(|c| atoms_of(c, symbol, elements))
                .sum::<Result<f64>>()
        };
        let mut to_gas = BTreeMap::new();
        let mut to_liquid = BTreeMap::new();
        for symbol in SERIES_ELEMENTS {
            let (g, l, s) = (
                share(&gas, symbol)?,
                share(&liquid, symbol)?,
                share(&solid, symbol)?,
            );
            if g > 0.0 {
                to_gas.insert(symbol.to_string(), g / (g + l + s));
            }
            if l > 0.0 {
                to_liquid.insert(symbol.to_string(), l / (l + s));
            }
        }
        let (g, rest) = inv.split_by_elements(table, &to_gas).map_err(data)?;
        let (l, s) = rest.split_by_elements(table, &to_liquid).map_err(data)?;
        liquid.nuclides = Some(Box::new(l));
        solid.nuclides = Some(Box::new(s));
        gas.nuclides = Some(Box::new(g));
    }
    Ok(Routed {
        liquid,
        solid,
        gas,
        charged,
    })
}

fn complement(m: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    m.iter().map(|(k, v)| (k.clone(), 1.0 - v)).collect()
}

fn working(lot: &Lot) -> Lot {
    let mut w = lot.clone();
    w.nuclides = lot.nuclides.clone();
    w
}

// ---------------------------------------------------------------- uranium

/// The oxidising sulfuric leach of a uraninite ore:
/// UO2 + MnO2 + 2 H2SO4 -> UO2SO4 + MnSO4 + 2 H2O. The uranium dissolved is
/// the settings' share of the uraninite, at most what the oxidant (1 mol per
/// mol) and the acid (2 mol per mol) allow. The radium and the lead stay in
/// the residue as sulfates; the radon and the helium leave as gas.
pub fn leach_uranium(
    ore: &Lot,
    sulfuric_mol: f64,
    oxidant_mol: f64,
    water_kg: f64,
    s: &RadioSettings,
    table: &NuclideTable,
    elements: &ElementTable,
) -> Result<Routed> {
    let acid = finite_amount(sulfuric_mol)?;
    let oxidant = finite_amount(oxidant_mol)?;
    let water = water_mol(water_kg, elements)?;
    let uo2 = mol_of(ore, "UO2");
    if uo2 <= 0.0 {
        return Err(RadiochemError::Missing("uraninite"));
    }
    let n = (uo2 * s.leach.uranium_extraction)
        .min(oxidant)
        .min(acid / 2.0);
    let mut w = working(ore);
    take(&mut w, "UO2", n);
    put(&mut w, "UO2SO4", "aq", n);
    put(&mut w, "MnSO4", "aq", n);
    put(&mut w, WATER, "l", 2.0 * n + water);
    put(&mut w, SULFURIC, "aq", acid - 2.0 * n);
    put(&mut w, "MnO2", "s", oxidant - n);
    let charged = charged_lot(&[
        (SULFURIC, "aq", acid),
        ("MnO2", "s", oxidant),
        (WATER, "l", water),
    ]);
    route(
        w,
        charged,
        &["U"],
        &s.leach.liquor_fraction,
        0.0,
        (
            "material.uranium_leach_liquor",
            "material.uranium_leach_residue",
            "material.ore_off_gas",
        ),
        table,
        elements,
    )
}

/// Sodium diuranate ("uranium yellow") from the leach liquor:
/// H2SO4 + 2 NaOH -> Na2SO4 + 2 H2O first, then
/// 2 UO2SO4 + 6 NaOH -> Na2U2O7 + 2 Na2SO4 + 3 H2O; manganese comes out as
/// the hydroxide only if the base is more than the uranium takes.
pub fn precipitate_diuranate(
    liquor: &Lot,
    naoh_mol: f64,
    s: &RadioSettings,
    table: &NuclideTable,
    elements: &ElementTable,
) -> Result<Routed> {
    let base = finite_amount(naoh_mol)?;
    let u = mol_of(liquor, "UO2SO4");
    if u <= 0.0 {
        return Err(RadiochemError::Missing("uranyl sulfate"));
    }
    let mut w = working(liquor);
    let acid = mol_of(&w, SULFURIC);
    let neutral = base.min(2.0 * acid);
    take(&mut w, SULFURIC, neutral / 2.0);
    put(&mut w, "Na2SO4", "aq", neutral / 2.0);
    put(&mut w, WATER, "l", neutral);
    let mut left = base - neutral;
    let n_u = (u * s.diuranate.recovery).min(left / 3.0);
    take(&mut w, "UO2SO4", n_u);
    put(&mut w, "Na2U2O7", "s", n_u / 2.0);
    put(&mut w, "Na2SO4", "aq", n_u);
    put(&mut w, WATER, "l", 1.5 * n_u);
    left -= 3.0 * n_u;
    let mn = mol_of(&w, "MnSO4");
    let n_mn = mn.min(left / 2.0).max(0.0);
    if left > 0.0 && n_mn > 0.0 {
        take(&mut w, "MnSO4", n_mn);
        put(&mut w, "Mn(OH)2", "s", n_mn);
        put(&mut w, "Na2SO4", "aq", n_mn);
        left -= 2.0 * n_mn;
    }
    put(&mut w, "NaOH", "aq", left);
    let charged = charged_lot(&[("NaOH", "aq", base)]);
    route(
        w,
        charged,
        &["U"],
        &complement(&s.diuranate.solid_fraction),
        1.0,
        (
            "material.diuranate_filtrate",
            "material.uranium_yellow",
            "material.ore_off_gas",
        ),
        table,
        elements,
    )
}

// ---------------------------------------------------------------- thorium

/// Sulfuric digestion of monazite sand and the water leach:
/// 2 REPO4 + 3 H2SO4 -> RE2(SO4)3 + 2 H3PO4 and
/// ThSiO4 + 2 H2SO4 -> Th(SO4)2 + SiO2 + 2 H2O. The share attacked is the
/// settings' share, scaled down if the acid is not enough.
pub fn digest_monazite(
    sand: &Lot,
    sulfuric_mol: f64,
    water_kg: f64,
    s: &RadioSettings,
    table: &NuclideTable,
    elements: &ElementTable,
) -> Result<Routed> {
    let acid = finite_amount(sulfuric_mol)?;
    let water = water_mol(water_kg, elements)?;
    let ext = s.monazite.digest_extraction;
    let th = mol_of(sand, "ThSiO4");
    let ree: f64 = RARE_EARTHS.iter().map(|(_, p, _)| mol_of(sand, p)).sum();
    if th + ree <= 0.0 {
        return Err(RadiochemError::Missing("monazite"));
    }
    let need = ext * (1.5 * ree + 2.0 * th);
    let scale = if need > acid { acid / need } else { 1.0 };
    let mut w = working(sand);
    let mut used = 0.0;
    for (_, phosphate, sulfate) in RARE_EARTHS {
        let n = ext * scale * mol_of(sand, phosphate);
        take(&mut w, phosphate, n);
        put(&mut w, sulfate, "aq", n / 2.0);
        put(&mut w, "H3PO4", "aq", n);
        used += 1.5 * n;
    }
    let n_th = ext * scale * th;
    take(&mut w, "ThSiO4", n_th);
    put(&mut w, "Th(SO4)2", "aq", n_th);
    put(&mut w, "SiO2", "s", n_th);
    put(&mut w, WATER, "l", 2.0 * n_th + water);
    used += 2.0 * n_th;
    put(&mut w, SULFURIC, "aq", acid - used);
    let charged = charged_lot(&[(SULFURIC, "aq", acid), (WATER, "l", water)]);
    route(
        w,
        charged,
        &["Th"],
        &s.monazite.liquor_fraction,
        0.0,
        (
            "material.monazite_liquor",
            "material.monazite_residue",
            "material.ore_off_gas",
        ),
        table,
        elements,
    )
}

/// The pH of the liquor after `naoh_mol` of base: a charge balance on the
/// sulfate and phosphate acids, with sodium, thorium and the rare earths as
/// spectator cations. Concentrations, not activities (the ionic strength is
/// high: [simplification]); pKa of HSO4- 1.99 and of H3PO4 2.15, 7.20, 12.35 at
/// 25 C (CRC Handbook values, recalled, not checked against a page).
pub fn liquor_ph(liquor: &Lot, naoh_mol: f64, elements: &ElementTable) -> Result<f64> {
    let volume = (mol_of(liquor, WATER)
        * species_molar_mass_formula(WATER, elements).map_err(data)?)
    .max(1e-9);
    let ree_sulfate: f64 = RARE_EARTHS.iter().map(|(_, _, s)| mol_of(liquor, s)).sum();
    let th = mol_of(liquor, "Th(SO4)2");
    let cations = naoh_mol + 4.0 * th + 6.0 * ree_sulfate;
    let sulfate = mol_of(liquor, SULFURIC) + 2.0 * th + 3.0 * ree_sulfate;
    let phosphate = mol_of(liquor, "H3PO4");
    let (k2s, k1, k2, k3) = (
        10f64.powf(-1.99),
        10f64.powf(-2.15),
        10f64.powf(-7.20),
        10f64.powf(-12.35),
    );
    let balance = |h: f64| -> f64 {
        let c = cations / volume;
        let st = sulfate / volume;
        let pt = phosphate / volume;
        let hso4 = st * h / (h + k2s);
        let so4 = st * k2s / (h + k2s);
        let d = h * h * h + k1 * h * h + k1 * k2 * h + k1 * k2 * k3;
        let (h2p, hp, p) = (
            k1 * h * h / d * pt,
            k1 * k2 * h / d * pt,
            k1 * k2 * k3 / d * pt,
        );
        c + h - hso4 - 2.0 * so4 - h2p - 2.0 * hp - 3.0 * p - 1e-14 / h
    };
    let (mut lo, mut hi) = (-2.0f64, 14.0f64);
    // balance(h) falls with rising pH: positive at low pH, negative at high.
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if balance(10f64.powf(-mid)) > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(0.5 * (lo + hi))
}

fn rise(ph: f64, centre: f64, width: f64) -> f64 {
    1.0 / (1.0 + 10f64.powf((centre - ph) / width))
}

/// Thorium phosphate from the digestion liquor by a controlled rise of the pH:
/// 3 Th(SO4)2 + 4 H3PO4 -> Th3(PO4)4 + 6 H2SO4, and, higher up, the rare earths
/// as phosphates: RE2(SO4)3 + 2 H3PO4 -> 2 REPO4 + 3 H2SO4. The base then
/// neutralises the free sulfuric acid (and the first step of the phosphoric).
/// The pH (from the base charged) fixes the shares. Returns the pH too.
pub fn precipitate_thorium(
    liquor: &Lot,
    naoh_mol: f64,
    s: &RadioSettings,
    table: &NuclideTable,
    elements: &ElementTable,
) -> Result<(Routed, f64)> {
    let base = finite_amount(naoh_mol)?;
    if mol_of(liquor, "Th(SO4)2") <= 0.0 {
        return Err(RadiochemError::Missing("thorium sulfate"));
    }
    let ph = liquor_ph(liquor, base, elements)?;
    let mut w = working(liquor);
    let f_th = rise(ph, s.thorium.th_centre_ph, s.thorium.th_width_ph);
    let f_ree = rise(ph, s.thorium.ree_centre_ph, s.thorium.ree_width_ph);
    let th = mol_of(&w, "Th(SO4)2");
    let n_th = (f_th * th).min(0.75 * mol_of(&w, "H3PO4"));
    take(&mut w, "Th(SO4)2", n_th);
    take(&mut w, "H3PO4", 4.0 * n_th / 3.0);
    put(&mut w, "Th3(PO4)4", "s", n_th / 3.0);
    put(&mut w, SULFURIC, "aq", 2.0 * n_th);
    for (_, phosphate, sulfate) in RARE_EARTHS {
        let available = mol_of(&w, sulfate);
        let n = (f_ree * 2.0 * available).min(mol_of(&w, "H3PO4"));
        take(&mut w, sulfate, n / 2.0);
        take(&mut w, "H3PO4", n);
        put(&mut w, phosphate, "s", n);
        put(&mut w, SULFURIC, "aq", 1.5 * n);
    }
    let acid = mol_of(&w, SULFURIC);
    let strong = base.min(2.0 * acid);
    take(&mut w, SULFURIC, strong / 2.0);
    put(&mut w, "Na2SO4", "aq", strong / 2.0);
    put(&mut w, WATER, "l", strong);
    let mut left = base - strong;
    let weak = left.min(mol_of(&w, "H3PO4"));
    take(&mut w, "H3PO4", weak);
    put(&mut w, "NaH2PO4", "aq", weak);
    put(&mut w, WATER, "l", weak);
    left -= weak;
    put(&mut w, "NaOH", "aq", left);
    let charged = charged_lot(&[("NaOH", "aq", base)]);
    let routed = route(
        w,
        charged,
        &["Th"],
        &complement(&s.thorium.solid_fraction),
        1.0,
        (
            "material.thorium_filtrate",
            "material.thorium_phosphate",
            "material.ore_off_gas",
        ),
        table,
        elements,
    )?;
    Ok((routed, ph))
}

/// Thorium nitrate from the thorium phosphate:
/// Th3(PO4)4 + 12 NaOH -> 3 Th(OH)4 + 4 Na3PO4, then
/// Th(OH)4 + 4 HNO3 -> Th(NO3)4 + 4 H2O. The thorium taken is the settings'
/// share, at most what the base and the acid allow (4 mol each per mol).
pub fn thorium_nitrate(
    phosphate: &Lot,
    naoh_mol: f64,
    hno3_mol: f64,
    water_kg: f64,
    s: &RadioSettings,
    table: &NuclideTable,
    elements: &ElementTable,
) -> Result<Routed> {
    let base = finite_amount(naoh_mol)?;
    let acid = finite_amount(hno3_mol)?;
    let water = water_mol(water_kg, elements)?;
    let th = 3.0 * mol_of(phosphate, "Th3(PO4)4");
    if th <= 0.0 {
        return Err(RadiochemError::Missing("thorium phosphate"));
    }
    let n = (th * s.thorium_nitrate.recovery)
        .min(base / 4.0)
        .min(acid / 4.0);
    let mut w = working(phosphate);
    take(&mut w, "Th3(PO4)4", n / 3.0);
    put(&mut w, "Na3PO4", "aq", 4.0 * n / 3.0);
    put(&mut w, "Th(NO3)4", "aq", n);
    put(&mut w, WATER, "l", 4.0 * n + water);
    let (mut base_left, mut acid_left) = (base - 4.0 * n, acid - 4.0 * n);
    let neutral = base_left.min(acid_left);
    put(&mut w, "NaNO3", "aq", neutral);
    put(&mut w, WATER, "l", neutral);
    base_left -= neutral;
    acid_left -= neutral;
    put(&mut w, "NaOH", "aq", base_left);
    put(&mut w, "HNO3", "aq", acid_left);
    let charged = charged_lot(&[
        ("NaOH", "aq", base),
        ("HNO3", "aq", acid),
        (WATER, "l", water),
    ]);
    route(
        w,
        charged,
        &["Th"],
        &s.thorium_nitrate.solution_fraction,
        0.0,
        (
            "material.thorium_nitrate_solution",
            "material.thorium_nitrate_residue",
            "material.ore_off_gas",
        ),
        table,
        elements,
    )
}

/// Rare-earth oxalates from the thorium filtrate:
/// RE2(SO4)3 + 3 H2C2O4 -> RE2(C2O4)3 + 3 H2SO4, and the thorium that stayed
/// goes with them: Th(SO4)2 + 2 H2C2O4 -> Th(C2O4)2 + 2 H2SO4. The oxalic acid
/// is shared out in the order Th, Ce, La, Nd.
pub fn precipitate_rare_earths(
    filtrate: &Lot,
    oxalic_mol: f64,
    s: &RadioSettings,
    table: &NuclideTable,
    elements: &ElementTable,
) -> Result<Routed> {
    let acid = finite_amount(oxalic_mol)?;
    let mut w = working(filtrate);
    let mut left = acid;
    let th = mol_of(&w, "Th(SO4)2");
    let n_th = (th * s.rare_earths.recovery).min(left / 2.0);
    take(&mut w, "Th(SO4)2", n_th);
    put(&mut w, "Th(C2O4)2", "s", n_th);
    put(&mut w, SULFURIC, "aq", 2.0 * n_th);
    left -= 2.0 * n_th;
    let mut any = n_th > 0.0;
    for (symbol, _, sulfate) in RARE_EARTHS {
        let have = mol_of(&w, sulfate);
        let n = (have * s.rare_earths.recovery).min(left / 3.0);
        take(&mut w, sulfate, n);
        put(&mut w, &format!("{symbol}2(C2O4)3"), "s", n);
        put(&mut w, SULFURIC, "aq", 3.0 * n);
        left -= 3.0 * n;
        any |= n > 0.0;
    }
    if !any
        && mol_of(filtrate, "Th(SO4)2")
            + RARE_EARTHS
                .iter()
                .map(|(_, _, s)| mol_of(filtrate, s))
                .sum::<f64>()
            <= 0.0
    {
        return Err(RadiochemError::Missing("rare-earth sulfate"));
    }
    put(&mut w, "H2C2O4", "aq", left);
    let charged = charged_lot(&[("H2C2O4", "aq", acid)]);
    route(
        w,
        charged,
        &["Th"],
        &complement(&s.rare_earths.solid_fraction),
        1.0,
        (
            "material.rare_earth_filtrate",
            "material.rare_earth_oxalates",
            "material.ore_off_gas",
        ),
        table,
        elements,
    )
}

// ----------------------------------------------------------------- radium

/// Valence of a series element as a free atom or in an oxide.
fn valence(symbol: &str) -> Option<u32> {
    match symbol {
        "Ra" | "Pb" => Some(2),
        "Bi" | "Ac" => Some(3),
        "Po" | "Th" => Some(4),
        "Pa" => Some(5),
        "Tl" | "Fr" => Some(1),
        _ => None,
    }
}

/// Brings the shares of the lot's trace-element carriers (free atoms and oxides)
/// into hydrochloric solution as chlorides, within the acid charged:
/// MO + 2 HCl -> MCl2 + H2O (and the like), M + 2 HCl -> MCl2 + H2.
pub fn dissolve_residue(
    residue: &Lot,
    hcl_mol: f64,
    water_kg: f64,
    s: &RadioSettings,
    table: &NuclideTable,
    elements: &ElementTable,
) -> Result<Routed> {
    let acid = finite_amount(hcl_mol)?;
    let water = water_mol(water_kg, elements)?;
    let share_of = |symbol: &str| match symbol {
        "Ra" => s.radium.residue_dissolve_radium,
        "Pb" => s.radium.residue_dissolve_lead,
        _ => 0.0,
    };
    // Carriers that dissolve and the acid they need.
    let mut plan: Vec<(usize, String, u32, u32, f64, f64)> = Vec::new();
    let mut need = 0.0;
    for (i, c) in residue.components.iter().enumerate() {
        let Component::Chemical { formula, mol, .. } = c else {
            continue;
        };
        let f = Formula::parse(formula, elements).map_err(data)?;
        let comp = f.composition();
        let series: Vec<&String> = comp
            .keys()
            .filter(|e| {
                SERIES_ELEMENTS.contains(&e.as_str()) && e.as_str() != "He" && e.as_str() != "Rn"
            })
            .collect();
        let [symbol] = series.as_slice() else {
            continue;
        };
        let a = comp[*symbol];
        let (is_free, o) = match comp.len() {
            1 => (true, 0),
            2 if comp.contains_key("O") => (false, comp["O"]),
            _ => continue,
        };
        let share = share_of(symbol);
        if share <= 0.0 {
            // Only radium and lead go into solution; the other trace
            // elements (uranium, astatine, ... from the decay) stay as they are.
            continue;
        }
        let v = if is_free {
            valence(symbol).ok_or(RadiochemError::Input("no valence for a trace element"))?
        } else {
            2 * o / a
        };
        if share > 0.0 && *mol > 0.0 {
            let acid_per_mol = f64::from(v * a);
            need += share * mol * acid_per_mol;
            plan.push((i, (*symbol).clone(), a, o, share, f64::from(v)));
        }
    }
    let scale = if need > acid && need > 0.0 {
        acid / need
    } else {
        1.0
    };
    let mut w = working(residue);
    let mut used = 0.0;
    for (i, symbol, a, o, share, v) in plan {
        let Component::Chemical { mol, .. } = w.components[i].clone() else {
            continue;
        };
        let n = mol * share * scale;
        if let Component::Chemical { mol: m, .. } = &mut w.components[i] {
            *m -= n;
        }
        let atoms = f64::from(a) * n;
        let chloride = if v == 1.0 {
            format!("{symbol}Cl")
        } else {
            format!("{symbol}Cl{}", v as u32)
        };
        put(&mut w, &chloride, "aq", atoms);
        used += v * atoms;
        if o > 0 {
            put(&mut w, WATER, "l", f64::from(o) * n);
        } else {
            put(&mut w, "H2", "g", v / 2.0 * atoms);
        }
    }
    put(&mut w, "HCl", "aq", acid - used);
    put(&mut w, WATER, "l", water);
    let charged = charged_lot(&[("HCl", "aq", acid), (WATER, "l", water)]);
    route(
        w,
        charged,
        &[],
        &BTreeMap::new(),
        0.0,
        (
            "material.radium_solution",
            "material.radium_residue",
            "material.ore_off_gas",
        ),
        table,
        elements,
    )
}

/// The share of a trace element taken into a growing carrier crystal when the
/// carrier's share `x` is out of the solution: 1 - (1 - x)^D (Doerner and
/// Hoskins: ln(Ra0/Ra) = D ln(Ba0/Ba)).
pub fn coprecipitated_share(x: f64, d: f64) -> f64 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powf(d)
}

/// Radium (and lead) with barium sulfate: BaCl2 + H2SO4 -> BaSO4 + 2 HCl, and
/// the radium and lead chlorides that go with it as sulfates
/// (MCl2 + H2SO4 -> MSO4 + 2 HCl) by the Doerner-Hoskins law. Barium that
/// stays in solution is at least the settings' floor.
pub fn coprecipitate_radium(
    solution: &Lot,
    bacl2_mol: f64,
    sulfuric_mol: f64,
    s: &RadioSettings,
    table: &NuclideTable,
    elements: &ElementTable,
) -> Result<Routed> {
    let ba_added = finite_amount(bacl2_mol)?;
    let acid = finite_amount(sulfuric_mol)?;
    let ba = mol_of(solution, "BaCl2") + ba_added;
    let ra = mol_of(solution, "RaCl2");
    let pb = mol_of(solution, "PbCl2");
    if ba <= 0.0 {
        return Err(RadiochemError::Missing("barium"));
    }
    let d = s.radium.doerner_hoskins;
    let limit = ba * (1.0 - s.radium.barium_floor);
    let mut n_ba = limit.min(acid);
    for _ in 0..3 {
        let x = n_ba / ba;
        let trace = ra * coprecipitated_share(x, d) + pb * coprecipitated_share(x, d);
        n_ba = limit.min((acid - trace).max(0.0));
    }
    let x = n_ba / ba;
    let f = coprecipitated_share(x, d);
    let mut w = working(solution);
    put(&mut w, "BaCl2", "aq", ba_added);
    take(&mut w, "BaCl2", n_ba);
    put(&mut w, "BaSO4", "s", n_ba);
    put(&mut w, "HCl", "aq", 2.0 * n_ba);
    let mut used = n_ba;
    for (chloride, sulfate, mol) in [("RaCl2", "RaSO4", ra), ("PbCl2", "PbSO4", pb)] {
        let n = mol * f;
        take(&mut w, chloride, n);
        put(&mut w, sulfate, "s", n);
        put(&mut w, "HCl", "aq", 2.0 * n);
        used += n;
    }
    put(&mut w, SULFURIC, "aq", acid - used);
    let charged = charged_lot(&[("BaCl2", "aq", ba_added), (SULFURIC, "aq", acid)]);
    route(
        w,
        charged,
        &[],
        &BTreeMap::new(),
        1.0,
        (
            "material.radium_filtrate",
            "material.radium_barium_sulfate",
            "material.ore_off_gas",
        ),
        table,
        elements,
    )
}

/// The barium sulfate (with radium sulfate) back to the chloride in solution:
/// MSO4 + 4 C -> MS + 4 CO, then MS + 2 HCl -> MCl2 + H2S, for barium and
/// radium by the same share (lead sulfate stays). The share is limited by the
/// carbon (4 mol per mol) and the acid (2 mol per mol).
pub fn convert_to_chloride(
    sulfate: &Lot,
    carbon_mol: f64,
    hcl_mol: f64,
    water_kg: f64,
    table: &NuclideTable,
    elements: &ElementTable,
) -> Result<Routed> {
    let carbon = finite_amount(carbon_mol)?;
    let acid = finite_amount(hcl_mol)?;
    let water = water_mol(water_kg, elements)?;
    let ba = mol_of(sulfate, "BaSO4");
    let ra = mol_of(sulfate, "RaSO4");
    if ba + ra <= 0.0 {
        return Err(RadiochemError::Missing("barium sulfate"));
    }
    let share = (carbon / (4.0 * (ba + ra)))
        .min(acid / (2.0 * (ba + ra)))
        .min(1.0);
    let mut w = working(sulfate);
    let mut c_used = 0.0;
    let mut a_used = 0.0;
    for (sulfate_f, chloride_f, mol) in [("BaSO4", "BaCl2", ba), ("RaSO4", "RaCl2", ra)] {
        let n = mol * share;
        take(&mut w, sulfate_f, n);
        put(&mut w, chloride_f, "aq", n);
        put(&mut w, "CO", "g", 4.0 * n);
        put(&mut w, "H2S", "g", n);
        c_used += 4.0 * n;
        a_used += 2.0 * n;
    }
    put(&mut w, "C", "s", carbon - c_used);
    put(&mut w, "HCl", "aq", acid - a_used);
    put(&mut w, WATER, "l", water);
    let charged = charged_lot(&[("C", "s", carbon), ("HCl", "aq", acid), (WATER, "l", water)]);
    route(
        w,
        charged,
        &[],
        &BTreeMap::new(),
        0.0,
        (
            "material.chloride_solution",
            "material.sulfate_left",
            "material.conversion_gas",
        ),
        table,
        elements,
    )
}

/// One stage of fractional crystallisation of the chlorides: the share
/// `crystallised` of the barium chloride crystallises (anhydrous, as a
/// bookkeeping choice), and 1 - (1 - c)^alpha of the radium chloride with it
/// (radium chloride is the less soluble). `evaporate_kg` of the water leaves
/// as vapour. The other chlorides stay in the mother liquor.
#[allow(clippy::too_many_arguments)]
pub fn crystallise_chloride(
    solution: &Lot,
    crystallised: f64,
    water_kg: f64,
    evaporate_kg: f64,
    s: &RadioSettings,
    table: &NuclideTable,
    elements: &ElementTable,
) -> Result<Routed> {
    if !(crystallised.is_finite() && (0.0..1.0).contains(&crystallised)) {
        return Err(RadiochemError::Input(
            "the crystallised share must be in [0, 1)",
        ));
    }
    let water = water_mol(water_kg, elements)?;
    let boil = water_mol(evaporate_kg, elements)?;
    if boil > mol_of(solution, WATER) + water {
        return Err(RadiochemError::Input("more water evaporated than there is"));
    }
    let ba = mol_of(solution, "BaCl2");
    let ra = mol_of(solution, "RaCl2");
    if ba + ra <= 0.0 {
        return Err(RadiochemError::Missing("barium chloride"));
    }
    let mut w = working(solution);
    put(&mut w, WATER, "l", water);
    take(&mut w, WATER, boil);
    put(&mut w, WATER, "g", boil);
    let c = crystallised;
    let f_ra = coprecipitated_share(c, s.radium.chloride_alpha);
    take(&mut w, "BaCl2", ba * c);
    put(&mut w, "BaCl2", "s", ba * c);
    take(&mut w, "RaCl2", ra * f_ra);
    put(&mut w, "RaCl2", "s", ra * f_ra);
    let charged = charged_lot(&[(WATER, "l", water)]);
    route(
        w,
        charged,
        &[],
        &BTreeMap::new(),
        1.0,
        (
            "material.chloride_mother_liquor",
            "material.radium_barium_chloride",
            "material.water_vapour",
        ),
        table,
        elements,
    )
}

/// Total mol of every element in a lot, for an element account.
pub fn elements_of(lot: &Lot, elements: &ElementTable) -> Result<BTreeMap<String, f64>> {
    lot.element_mol(elements).map_err(data)
}

/// Nuclides of a routed output (None for a lot made without nuclides).
pub fn nuclides_of(lot: &Lot) -> Option<&NuclideInventory> {
    lot.nuclides.as_deref()
}

/// One step of the ore chemistry with the amounts the player charges. The
/// lab bench and the works run the same steps through [`OreStep::apply`].
#[derive(Debug, Clone, PartialEq, serde::Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum OreStep {
    LeachUranium {
        sulfuric_mol: f64,
        oxidant_mol: f64,
        water_kg: f64,
    },
    PrecipitateDiuranate {
        naoh_mol: f64,
    },
    DigestMonazite {
        sulfuric_mol: f64,
        water_kg: f64,
    },
    PrecipitateThorium {
        naoh_mol: f64,
    },
    ThoriumNitrate {
        naoh_mol: f64,
        hno3_mol: f64,
        water_kg: f64,
    },
    PrecipitateRareEarths {
        oxalic_mol: f64,
    },
    DissolveResidue {
        hcl_mol: f64,
        water_kg: f64,
    },
    CoprecipitateRadium {
        bacl2_mol: f64,
        sulfuric_mol: f64,
    },
    ConvertToChloride {
        carbon_mol: f64,
        hcl_mol: f64,
        water_kg: f64,
    },
    CrystalliseChloride {
        crystallised: f64,
        water_kg: f64,
        evaporate_kg: f64,
    },
}

impl OreStep {
    /// Time the step takes, s [provisional: a working shift or more, set from
    /// the way these steps were done by hand; no data]. The lots go on
    /// decaying meanwhile.
    pub fn seconds(&self) -> f64 {
        const HOUR: f64 = 3600.0;
        match self {
            Self::LeachUranium { .. } => 8.0 * HOUR,
            Self::PrecipitateDiuranate { .. } => 3.0 * HOUR,
            Self::DigestMonazite { .. } => 8.0 * HOUR,
            Self::PrecipitateThorium { .. } | Self::PrecipitateRareEarths { .. } => 3.0 * HOUR,
            Self::ThoriumNitrate { .. } => 4.0 * HOUR,
            Self::DissolveResidue { .. } => 6.0 * HOUR,
            Self::CoprecipitateRadium { .. } => 4.0 * HOUR,
            Self::ConvertToChloride { .. } => 10.0 * HOUR,
            Self::CrystalliseChloride { .. } => 12.0 * HOUR,
        }
    }

    /// Runs the step on `input` with the built-in settings.
    pub fn apply(
        &self,
        input: &Lot,
        s: &RadioSettings,
        table: &NuclideTable,
        elements: &ElementTable,
    ) -> Result<Routed> {
        match *self {
            Self::LeachUranium {
                sulfuric_mol,
                oxidant_mol,
                water_kg,
            } => leach_uranium(
                input,
                sulfuric_mol,
                oxidant_mol,
                water_kg,
                s,
                table,
                elements,
            ),
            Self::PrecipitateDiuranate { naoh_mol } => {
                precipitate_diuranate(input, naoh_mol, s, table, elements)
            }
            Self::DigestMonazite {
                sulfuric_mol,
                water_kg,
            } => digest_monazite(input, sulfuric_mol, water_kg, s, table, elements),
            Self::PrecipitateThorium { naoh_mol } => {
                precipitate_thorium(input, naoh_mol, s, table, elements).map(|(r, _)| r)
            }
            Self::ThoriumNitrate {
                naoh_mol,
                hno3_mol,
                water_kg,
            } => thorium_nitrate(input, naoh_mol, hno3_mol, water_kg, s, table, elements),
            Self::PrecipitateRareEarths { oxalic_mol } => {
                precipitate_rare_earths(input, oxalic_mol, s, table, elements)
            }
            Self::DissolveResidue { hcl_mol, water_kg } => {
                dissolve_residue(input, hcl_mol, water_kg, s, table, elements)
            }
            Self::CoprecipitateRadium {
                bacl2_mol,
                sulfuric_mol,
            } => coprecipitate_radium(input, bacl2_mol, sulfuric_mol, s, table, elements),
            Self::ConvertToChloride {
                carbon_mol,
                hcl_mol,
                water_kg,
            } => convert_to_chloride(input, carbon_mol, hcl_mol, water_kg, table, elements),
            Self::CrystalliseChloride {
                crystallised,
                water_kg,
                evaporate_kg,
            } => crystallise_chloride(
                input,
                crystallised,
                water_kg,
                evaporate_kg,
                s,
                table,
                elements,
            ),
        }
    }
}
