//! Distilling high-temperature coal tar into its works cuts: plan A, a
//! measured aggregate [simplification], not a multicomponent phase
//! equilibrium (docs/design/org1-organic.md decision 3, docs/core/ORG1c.md).
//!
//! The cut masses are Kraemer and Spilker's results for one German works tar
//! on a dry basis. Each cut holds the measured recovered amounts of the five
//! representative components that go into it; everything else is the
//! unidentified remainder, which gets the tar's own elements less those of the
//! identified components, divided among the products in proportion to their
//! unidentified mass (no per-cut ultimate analysis exists).
//!
//! Only the measured cut boundaries can be chosen: neighbouring cuts may be
//! caught together and a run may stop early (the rest stays in the still),
//! but no boundary between two measured ones is invented.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    DISTILLATE_CUT_MATERIAL, EnergyBalance, HOLDUP_MATERIAL, PITCH_MATERIAL, REFERENCE_K,
    RESIDUE_MATERIAL, Receiver, StillError, StillRun, VENT_MATERIAL, audit,
    binary::StillKind,
    data::{self, TarData},
};
use crate::{
    element::ElementTable,
    formula::Formula,
    ledger::Ledger,
    metallurgy::lot::{Component, Lot},
    organic::{
        OrganicComponent, OrganicLot, UNIDENTIFIED_ORGANIC_RESIDUE_RECORD, UnidentifiedComposition,
    },
    species::Phase,
};

/// The tar matrix of the MET1b-2 900 C pilot carbonization. The 500 C
/// low-temperature tar and the vacuum tar of TP 140 carry other records and
/// are refused: the aggregate is measured on high-temperature tar.
pub const COAL_TAR_RECORD: &str = "material.coal_tar";

/// A match tolerance for a chosen boundary, K (screens give whole Celsius).
const BOUNDARY_TOLERANCE_K: f64 = 0.01;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TarStillSettings {
    /// The still used (recorded; the measured works cuts do not depend on it
    /// [simplification]).
    #[serde(default)]
    pub still: StillKind,
    /// Upper boundaries of the receivers, rising, each one of
    /// [`measured_cut_temperatures_k`]; the run stops at the last.
    pub cut_temperatures_k: Vec<f64>,
    pub pressure_pa: f64,
}

/// The cut boundaries the aggregate was measured with, K.
pub fn measured_cut_temperatures_k() -> Result<Vec<f64>, StillError> {
    Ok(data::tar()?
        .reference_tar
        .cuts
        .iter()
        .map(|c| c.upper_k())
        .collect())
}

/// A charge of tar taken from a carbonization lot.
#[derive(Debug, Clone, PartialEq)]
pub struct TarCharge {
    pub origin: String,
    pub mass_kg: f64,
    pub mass_fractions: BTreeMap<String, f64>,
}

impl TarCharge {
    /// The charge as a lot of its elements (all unidentified).
    pub fn feed(&self, ledger: &Ledger, elements: &ElementTable) -> Result<OrganicLot, StillError> {
        let source = Lot::new(
            COAL_TAR_RECORD,
            &self.origin,
            vec![Component::Matrix {
                record: COAL_TAR_RECORD.into(),
                mass_kg: self.mass_kg,
                mass_fractions: self.mass_fractions.clone(),
            }],
        );
        Ok(OrganicLot::from_metallurgy_lot(&source, ledger, elements)?)
    }
}

/// The coal tar in a carbonization lot: its mass, kg. The gas-side light oil
/// (counted as benzene) and the unrecovered loss of the pilot test that
/// MET1b-2 keeps in the same vessel are not tar.
pub fn tar_mass_kg(lot: &Lot) -> f64 {
    lot.components
        .iter()
        .filter_map(|c| match c {
            Component::Matrix {
                record, mass_kg, ..
            } if record == COAL_TAR_RECORD => Some(*mass_kg),
            _ => None,
        })
        .sum()
}

/// Take `charge_kg` of the coal tar out of a carbonization lot. Returns the
/// charge and what is left in the vessel (`None` when nothing is left).
pub fn take_tar(
    lot: &Lot,
    charge_kg: f64,
    elements: &ElementTable,
) -> Result<(TarCharge, Option<Lot>), StillError> {
    lot.validate(elements)
        .map_err(|_| StillError::Input("invalid source lot"))?;
    let mut indices = lot.components.iter().enumerate().filter(
        |(_, c)| matches!(c, Component::Matrix { record, .. } if record == COAL_TAR_RECORD),
    );
    let (index, tar) = indices
        .next()
        .ok_or(StillError::Range("no high-temperature coal tar in the lot"))?;
    if indices.next().is_some() {
        return Err(StillError::Input("more than one tar matrix in the lot"));
    }
    let Component::Matrix {
        mass_kg,
        mass_fractions,
        ..
    } = tar
    else {
        unreachable!("filtered to matrices")
    };
    if !(charge_kg.is_finite() && charge_kg > 0.0) || charge_kg > mass_kg * (1.0 + 1e-12) {
        return Err(StillError::Input("charge exceeds the tar in the lot"));
    }
    let charge = TarCharge {
        origin: lot.origin.clone(),
        mass_kg: charge_kg.min(*mass_kg),
        mass_fractions: mass_fractions.clone(),
    };
    let mut rest = lot.clone();
    let left = mass_kg - charge.mass_kg;
    if left > 1e-12 * mass_kg {
        if let Component::Matrix { mass_kg, .. } = &mut rest.components[index] {
            *mass_kg = left;
        }
    } else {
        rest.components.remove(index);
    }
    let rest = (!rest.components.is_empty()).then_some(rest);
    Ok((charge, rest))
}

struct Identified {
    record: String,
    molar_mass_kg: f64,
    composition: BTreeMap<String, f64>,
    /// mol of the component in each of the four measured cuts.
    by_cut: Vec<f64>,
}

fn identified(
    data: &TarData,
    mass_kg: f64,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<Vec<Identified>, StillError> {
    data.components
        .iter()
        .map(|c| {
            let record = ledger
                .get(&c.record)
                .and_then(|r| r.structure.as_ref())
                .and_then(|s| s.formula.as_deref())
                .ok_or_else(|| StillError::Data(format!("no formula for {}", c.record)))?;
            let formula =
                Formula::parse(record, elements).map_err(|e| StillError::Data(e.to_string()))?;
            let molar_mass_kg = formula
                .molar_mass(elements)
                .map_err(|e| StillError::Data(e.to_string()))?
                .0;
            let shares: f64 = c.cut_shares.values().sum();
            let by_cut = data
                .reference_tar
                .cuts
                .iter()
                .map(|cut| {
                    let share = c.cut_shares.get(&cut.id).copied().unwrap_or(0.0) / shares;
                    data.recovered_fraction(c) * share * mass_kg / molar_mass_kg
                })
                .collect();
            Ok(Identified {
                record: c.record.clone(),
                molar_mass_kg,
                composition: formula
                    .composition()
                    .iter()
                    .map(|(e, n)| (e.clone(), f64::from(*n)))
                    .collect(),
                by_cut,
            })
        })
        .collect()
}

/// One product before its unidentified remainder is given out.
struct Stream {
    material: String,
    mass_kg: f64,
    /// mol of each identified component, in data order.
    components: Vec<f64>,
}

impl Stream {
    fn identified_kg(&self, list: &[Identified]) -> f64 {
        self.components
            .iter()
            .zip(list)
            .map(|(n, c)| n * c.molar_mass_kg)
            .sum()
    }
}

/// Distil a charge of high-temperature coal tar.
pub fn distill(
    charge: &TarCharge,
    settings: &TarStillSettings,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<StillRun, StillError> {
    let data = data::tar()?;
    let p = &data::settings()?.tar;
    if !(settings.pressure_pa >= p.minimum_pressure_pa
        && settings.pressure_pa <= p.maximum_pressure_pa)
    {
        return Err(StillError::Range("pressure outside the atmospheric data"));
    }
    if !(charge.mass_kg >= p.minimum_charge_kg && charge.mass_kg <= p.maximum_charge_kg) {
        return Err(StillError::Range("charge outside the bench still"));
    }
    let measured = measured_cut_temperatures_k()?;
    if settings.cut_temperatures_k.is_empty() {
        return Err(StillError::Input("choose at least one cut temperature"));
    }
    let mut chosen: Vec<usize> = Vec::new();
    for t in &settings.cut_temperatures_k {
        let k = measured
            .iter()
            .position(|m| (m - t).abs() <= BOUNDARY_TOLERANCE_K)
            .ok_or(StillError::Range(
                "tar cut temperature is not a measured boundary",
            ))?;
        if chosen.last().is_some_and(|last| *last >= k) {
            return Err(StillError::Input("cut temperatures must rise"));
        }
        chosen.push(k);
    }
    let reference = &data.reference_tar;
    let m = charge.mass_kg;
    let oil: Vec<f64> = reference
        .cuts
        .iter()
        .map(|c| data.dry_fraction(c.percent) * m)
        .collect();
    let pitch_kg = data.dry_fraction(reference.pitch_percent) * m;
    let loss_kg = data.dry_fraction(reference.loss_percent_by_difference) * m;
    let last = *chosen.last().expect("at least one cut");
    // [simplification] The measured loss of the whole run, in proportion to
    // the oil that was distilled.
    let distilled_kg: f64 = oil[..=last].iter().sum();
    let vent_kg = loss_kg * distilled_kg / oil.iter().sum::<f64>();
    let list = identified(data, m, ledger, elements)?;

    let mut streams: Vec<Stream> = Vec::new();
    let mut from = 0;
    for &k in &chosen {
        let material = if k == from {
            reference.cuts[k].record.clone()
        } else {
            DISTILLATE_CUT_MATERIAL.into()
        };
        streams.push(Stream {
            material,
            mass_kg: oil[from..=k].iter().sum(),
            components: list
                .iter()
                .map(|c| c.by_cut[from..=k].iter().sum())
                .collect(),
        });
        from = k + 1;
    }
    let residue_kg = m - distilled_kg - vent_kg;
    let all_oils = last + 1 == reference.cuts.len();
    streams.push(Stream {
        material: if all_oils {
            PITCH_MATERIAL.into()
        } else {
            RESIDUE_MATERIAL.into()
        },
        mass_kg: residue_kg,
        components: list.iter().map(|c| c.by_cut[from..].iter().sum()).collect(),
    });
    streams.push(Stream {
        material: VENT_MATERIAL.into(),
        mass_kg: vent_kg,
        components: vec![0.0; list.len()],
    });

    // The tar's elements less the identified components.
    let feed = charge.feed(ledger, elements)?;
    let mut remainder = feed.element_mol(ledger, elements)?;
    for stream in &streams {
        for (n, c) in stream.components.iter().zip(&list) {
            for (symbol, per) in &c.composition {
                *remainder.entry(symbol.clone()).or_insert(0.0) -= per * n;
            }
        }
    }
    let scale: f64 = feed.element_mol(ledger, elements)?.values().sum();
    if remainder.values().any(|v| *v < -1e-12 * scale) {
        return Err(StillError::Range(
            "the tar holds less of an element than the identified components need",
        ));
    }
    remainder.retain(|_, v| *v > 1e-12 * scale);
    let unidentified: Vec<f64> = streams
        .iter()
        .map(|s| s.mass_kg - s.identified_kg(&list))
        .collect();
    if unidentified.iter().any(|v| *v < -1e-12 * m) {
        return Err(StillError::Range(
            "a product is smaller than its identified components",
        ));
    }
    let total_unidentified: f64 = unidentified.iter().map(|v| v.max(0.0)).sum();

    let origin = format!("coal-tar:{}", charge.origin);
    let mut lots = Vec::with_capacity(streams.len());
    for (stream, u) in streams.iter().zip(&unidentified) {
        let components = stream
            .components
            .iter()
            .zip(&list)
            .filter(|(n, _)| **n > 0.0)
            .map(|(n, c)| OrganicComponent {
                record: c.record.clone(),
                // Dissolved in the oil or pitch [simplification].
                phase: Phase::Liquid,
                mol: *n,
            })
            .collect();
        let share = u.max(0.0) / total_unidentified;
        let element_mol: BTreeMap<String, f64> = remainder
            .iter()
            .map(|(symbol, n)| (symbol.clone(), n * share))
            .filter(|(_, n)| *n > 0.0)
            .collect();
        let rest = if element_mol.is_empty() {
            Vec::new()
        } else {
            vec![UnidentifiedComposition::from_element_mol(
                UNIDENTIFIED_ORGANIC_RESIDUE_RECORD,
                None,
                None,
                element_mol,
                0.0,
                elements,
            )?]
        };
        lots.push(
            (stream.mass_kg > 0.0)
                .then(|| {
                    OrganicLot::new(
                        stream.material.clone(),
                        origin.clone(),
                        components,
                        rest,
                        ledger,
                        elements,
                    )
                })
                .transpose()?,
        );
    }
    let vent = lots.pop().flatten();
    let residue = lots.pop().flatten();
    // The apparatus keeps a share of every distilled cut.
    let mut holdup: Option<OrganicLot> = None;
    let mut receivers = Vec::with_capacity(lots.len());
    let mut lower = None;
    for (lot, &k) in lots.into_iter().zip(&chosen) {
        let lot = match lot {
            Some(lot) => {
                let (mut held, collected) = lot.split(p.holdup_fraction, ledger, elements)?;
                held.material = HOLDUP_MATERIAL.into();
                holdup = Some(match holdup {
                    Some(h) => h.merged(&held, ledger, elements)?,
                    None => held,
                });
                Some(collected)
            }
            None => None,
        };
        let upper_k = measured[k];
        receivers.push(Receiver {
            lower_k: lower,
            upper_k,
            lot,
        });
        lower = Some(upper_k);
    }

    // First law. Each measured cut leaves as vapour at the middle of its
    // temperature interval [simplification].
    let end_k = measured[last];
    let h = p.holdup_fraction;
    let cp_o = p.oil_heat_capacity_j_per_kg_k;
    let cp_p = p.pitch_heat_capacity_j_per_kg_k;
    let latent = p.oil_latent_heat_j_per_kg;
    let (t_feed, t_rec) = (p.feed_temperature_k, p.receiver_temperature_k);
    let residue_pitch = pitch_kg.min(residue_kg);
    let residue_c = residue_pitch * cp_p + (residue_kg - residue_pitch) * cp_o;
    let feed_c = residue_c + (distilled_kg + vent_kg) * cp_o;
    let mut heat_in = residue_c * (end_k - t_feed);
    let (mut condenser, mut vent_j, mut collected_kg) = (0.0, 0.0, 0.0);
    let mut low = reference.light_oil_start_temperature_c + 273.15;
    for (i, cut) in reference.cuts.iter().enumerate().take(last + 1) {
        let t = 0.5 * (low + cut.upper_k());
        low = cut.upper_k();
        let lost = vent_kg * oil[i] / distilled_kg;
        heat_in += (oil[i] + lost) * (cp_o * (t - t_feed) + latent);
        condenser += oil[i] * (latent + cp_o * (t - t_rec));
        vent_j += lost * (latent + cp_o * (t - REFERENCE_K));
        collected_kg += oil[i];
    }
    let liquid_j = collected_kg * cp_o * (t_rec - REFERENCE_K);
    let energy = EnergyBalance::closed(
        feed_c * (t_feed - REFERENCE_K),
        heat_in,
        (1.0 - h) * liquid_j,
        residue_c * (end_k - REFERENCE_K),
        vent_j,
        h * liquid_j,
        condenser,
    );
    let run = StillRun {
        receivers,
        residue,
        vent,
        holdup,
        first_drop_k: None,
        end_temperature_k: end_k,
        energy,
        assumptions: vec![
            "aggregate of measured works cuts (Kraemer and Spilker No. I, dry basis), not a phase equilibrium".into(),
            "identified components are Roscoe's recovered yields (a lower bound of the content), from another tar".into(),
            "the unidentified remainder has one element composition in every product".into(),
            "heat capacities and heat of vaporization of the cuts are provisional".into(),
        ],
    };
    audit(&feed, &run, ledger, elements)?;
    Ok(run)
}
