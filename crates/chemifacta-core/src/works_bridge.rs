//! FERM2-3: the bridge between a bench lot (`OrganicLot`, the lab's and the
//! FERM2 chemistry's) and a lot of the warehouse (`Lot`). Both keep the same
//! elements; a warehouse lot holds unidentified lumps as matrices or as
//! unresolved masses. Shared by `pharma::works` and `food::works`.

use std::collections::BTreeMap;

use crate::{
    element::ElementTable,
    formula::Formula,
    ledger::Ledger,
    metallurgy::lot::{Component, Lot},
    organic::{OrganicLot, UnidentifiedComposition},
    species::Phase,
};

/// What a warehouse lot holds, taken apart for a bench's `Parts`: the
/// definite chemicals (record, phase, mol) and the lumps.
pub type Taken = (Vec<(String, Phase, f64)>, Vec<UnidentifiedComposition>);

fn atomic_kg(elements: &ElementTable, symbol: &str) -> Result<f64, String> {
    Formula::parse(symbol, elements)
        .map_err(|e| e.to_string())?
        .molar_mass(elements)
        .map(|m| m.0)
        .map_err(|e| e.to_string())
}

fn formula_of(ledger: &Ledger, record: &str) -> Result<String, String> {
    ledger
        .get(record)
        .and_then(|r| r.structure.as_ref())
        .and_then(|s| s.formula.clone())
        .ok_or_else(|| format!("missing formula for {record}"))
}

/// A bench lot as a warehouse lot under `material`.
pub fn to_lot(
    lot: &OrganicLot,
    material: &str,
    origin: &str,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<Lot, String> {
    let mut components = Vec::new();
    for c in &lot.components {
        if c.mol > 1e-14 {
            components.push(Component::Chemical {
                record: c.record.clone(),
                formula: formula_of(ledger, &c.record)?,
                phase: c.phase.to_string(),
                mol: c.mol,
            });
        }
    }
    for u in &lot.unidentified {
        if !u.element_mol.is_empty() {
            let mut kg = BTreeMap::new();
            for (sym, n) in &u.element_mol {
                if *n > 0.0 {
                    let atomic = atomic_kg(elements, sym)?;
                    kg.insert(sym.clone(), n * atomic);
                }
            }
            let total: f64 = kg.values().sum();
            if total > 1e-15 {
                components.push(Component::Matrix {
                    record: u.label.clone(),
                    mass_kg: total,
                    mass_fractions: kg.into_iter().map(|(e, m)| (e, m / total)).collect(),
                });
            }
        } else if u.mass_kg > 1e-14 {
            components.push(Component::Unresolved {
                record: u.label.clone(),
                mass_kg: u.mass_kg,
            });
        }
    }
    Ok(Lot::new(material, origin, components))
}

/// A warehouse lot taken apart for a bench.
pub fn take_apart(lot: &Lot, elements: &ElementTable) -> Result<Taken, String> {
    let mut comps: Vec<(String, Phase, f64)> = Vec::new();
    let mut unid = Vec::new();
    for c in &lot.components {
        match c {
            Component::Chemical {
                record, phase, mol, ..
            } => {
                if *mol > 1e-14 {
                    let ph = match phase.as_str() {
                        "s" => Phase::Solid,
                        "l" => Phase::Liquid,
                        "g" => Phase::Gas,
                        "aq" => Phase::Aqueous,
                        _ => return Err(format!("unknown phase {phase}")),
                    };
                    comps.push((record.clone(), ph, *mol));
                }
            }
            Component::Matrix {
                record,
                mass_kg,
                mass_fractions,
            } => {
                if *mass_kg <= 1e-14 {
                    continue;
                }
                let mut mols = BTreeMap::new();
                for (sym, frac) in mass_fractions {
                    let atomic = atomic_kg(elements, sym)?;
                    let m = *mass_kg * *frac / atomic;
                    if m > 0.0 {
                        mols.insert(sym.clone(), m);
                    }
                }
                unid.push(
                    UnidentifiedComposition::from_element_mol(
                        record, None, None, mols, 0.0, elements,
                    )
                    .map_err(|e| e.to_string())?,
                );
            }
            Component::Unresolved { record, mass_kg } => {
                if *mass_kg > 1e-14 {
                    unid.push(
                        UnidentifiedComposition::from_unresolved_mass(record, *mass_kg)
                            .map_err(|e| e.to_string())?,
                    );
                }
            }
            Component::Phase { .. } => return Err("a species lot is not a bench lot".into()),
        }
    }
    Ok((comps, unid))
}

/// Where a day's waste goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waste {
    River,
    Air,
    Land,
}

/// A waste lot of a day's batch and the port it leaves by.
#[derive(Debug, Clone)]
pub struct Output {
    pub port: String,
    pub to: Waste,
    pub lot: Lot,
}

/// What one day's batch of a FERM2 works made and used (kg, J). Every lot is
/// the day's, in as many equal vats as the feed fills (the models are
/// proportional [simplification]).
#[derive(Debug, Clone)]
pub struct Batch {
    /// The product, as a warehouse lot.
    pub product: Lot,
    /// Everything else that left.
    pub wastes: Vec<Output>,
    /// The merchants' chemicals the day bought, kg by code.
    pub merchants: Vec<(&'static str, f64)>,
    /// Water the day mixed into its products and liquors (from the river), kg.
    pub kept_water_kg: f64,
    /// Cooling water the day passed through, kg.
    pub cooling_water_kg: f64,
    /// Heat the day asked for, J.
    pub heat_j: f64,
}

/// Specific heat of the charges [provisional, simplification], kJ/kg/K.
pub const CP_KJ_PER_KG_K: f64 = 3.0;
/// Starting temperature of a day's charge, K.
pub const START_K: f64 = 288.15;
/// River water's rise through a cooler, K (as at the fermentation works).
pub const COOLING_RISE_K: f64 = 10.0;
/// Water's specific heat, kJ/kg/K.
pub const WATER_CP: f64 = 4.18;

impl Batch {
    /// The whole day, `n` times the one vat's.
    pub fn scaled(mut self, n: f64) -> Self {
        self.product = self.product.scaled(n);
        for w in &mut self.wastes {
            w.lot = w.lot.scaled(n);
        }
        for m in &mut self.merchants {
            m.1 *= n;
        }
        self.kept_water_kg *= n;
        self.cooling_water_kg *= n;
        self.heat_j *= n;
        self
    }
}
