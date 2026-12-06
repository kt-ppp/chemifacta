//! What the player can see of a lot of FERM2: its appearance and the classical tests of
//! the pharmacopoeia (melting point, ferric chloride, ash, acid titration, specific
//! gravity, litmus, chloride, aldehyde). Nothing here discloses a composition: every test
//! reads the true lot and gives a number or a verdict; the bench adds the errors of its
//! instruments. The pharmacopoeial limits are checked by [`spec_check`].

use serde::{Deserialize, Serialize};

use super::{
    ACETALDEHYDE, ACETIC, ANHYDRIDE, ASPIRIN, BLEACH_MATERIAL, CACL2, CAKE_MATERIAL, CAOH2,
    CHLOROFORM, DISODIUM, ETHANOL, ETHER, H2SO4_AQ, H2SO4_L, HCL_AQ, IRON_LABEL, METHYL_SALICYLATE,
    NA_PHB, NA_SALICYLATE, NA2SO4, NACL, NAHCO3, NAOH, PHBA, PHENOL, PHENOXIDE, Parts, PharmaError,
    RESIN_LABEL, SALICYLIC, SALSALATE, SO2, Tables, WATER, require,
};
use crate::organic::OrganicLot;

const KELVIN: f64 = 273.15;
/// Specific gravity is read against water at 25 C.
const WATER_25C: f64 = 0.9970;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppearanceCode {
    WhitePowder,
    BrownCake,
    WhiteCrystals,
    TintedCrystals,
    DampCrystals,
    Paste,
    ClearMobileLiquid,
    ClearLiquid,
    ClearHeavyLiquid,
    CloudyLiquid,
    DarkLiquid,
    Gas,
}

fn kg_of(p: &Parts, rec: &str, t: &Tables) -> f64 {
    t.molar(rec).map_or(0.0, |m| m * p.mol(rec))
}

fn is_liquid_species(rec: &str, t: &Tables) -> bool {
    t.settings.density.contains_key(rec) || matches!(rec, HCL_AQ | H2SO4_AQ | H2SO4_L | PHENOXIDE)
}

/// The liquid part of a lot: its mass and the volume of the pure liquids added up.
fn liquid_part(p: &Parts, t: &Tables) -> Result<(f64, f64, f64), PharmaError> {
    let (mut liquid, mut volume, mut solid) = (0.0, 0.0, 0.0);
    for r in p.records() {
        let kg = p.mol(&r) * t.molar(&r)?;
        if let Some(d) = t.settings.density.get(&r) {
            liquid += kg;
            volume += kg / d;
        } else if is_liquid_species(&r, t) {
            liquid += kg;
            volume += kg / 1.3;
        } else {
            solid += kg;
        }
    }
    Ok((liquid, volume, solid))
}

/// How a lot looks (no composition).
pub fn observe(lot: &OrganicLot, t: &Tables) -> Result<AppearanceCode, PharmaError> {
    if lot.material == BLEACH_MATERIAL {
        return Ok(AppearanceCode::WhitePowder);
    }
    let p = Parts::of(lot);
    let total = p.mass_kg(t)?;
    require(total > 0.0, "empty_lot")?;
    let (liquid, volume, solid) = liquid_part(&p, t)?;
    let lumps = p.unid_mass(RESIN_LABEL) + p.unid_mass(IRON_LABEL);
    let gas_only = p.records().iter().all(|r| {
        matches!(
            r.as_str(),
            super::CO2 | super::O2 | SO2 | super::ETHYLENE | super::HYDROGEN
        )
    });
    if gas_only && lumps == 0.0 && solid == 0.0 && liquid == 0.0 {
        return Ok(AppearanceCode::Gas);
    }
    if liquid > 0.6 * total {
        if lumps > 0.002 * total {
            return Ok(AppearanceCode::DarkLiquid);
        }
        if solid > 0.05 * total {
            return Ok(AppearanceCode::CloudyLiquid);
        }
        let rho = liquid / volume;
        return Ok(if rho < 0.8 {
            AppearanceCode::ClearMobileLiquid
        } else if rho > 1.3 {
            AppearanceCode::ClearHeavyLiquid
        } else {
            AppearanceCode::ClearLiquid
        });
    }
    if lot.material == CAKE_MATERIAL {
        return Ok(AppearanceCode::BrownCake);
    }
    if liquid > 0.2 * total {
        return Ok(AppearanceCode::Paste);
    }
    if liquid > 0.03 * total {
        return Ok(AppearanceCode::DampCrystals);
    }
    if lumps > 0.003 * total {
        return Ok(AppearanceCode::TintedCrystals);
    }
    Ok(AppearanceCode::WhiteCrystals)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Test {
    /// Capillary melting point of a dry-looking solid.
    MeltingPoint,
    /// A drop of ferric chloride: violet with a free ortho-hydroxy acid or a phenol.
    FerricChloride,
    /// Ignite a weighed sample; the weighed residue.
    AshResidue,
    /// N/10 sodium hydroxide on a weighed sample.
    AcidTitration,
    /// Specific gravity at 25 C of a liquid.
    Gravity,
    /// Moist litmus paper.
    Litmus,
    /// Silver nitrate in nitric acid.
    Chloride,
    /// Silver nitrate in ammonia: reduced by an aldehyde.
    Aldehyde,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reading {
    MeltingPointKelvin,
    AshFraction,
    AcidTitreMl,
    SpecificGravity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    FerricViolet,
    FerricFaintViolet,
    FerricNoColour,
    LitmusAcid,
    LitmusAlkaline,
    LitmusNeutral,
    ChlorideTurbid,
    ChlorideClear,
    AldehydeReduces,
    AldehydeNoReaction,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub readings: Vec<(Reading, f64)>,
    pub verdict: Option<Verdict>,
}

/// The crystalline substance that makes up most of a solid: record and its pure melting
/// point, K.
fn main_crystal(p: &Parts, t: &Tables) -> Option<(String, f64)> {
    let mut best: Option<(String, f64, f64)> = None;
    for (rec, c) in &t.settings.melting.pure_c {
        let n = p.mol(rec);
        if n > 0.0 && best.as_ref().is_none_or(|b| n > b.2) {
            best = Some((rec.clone(), c + KELVIN, n));
        }
    }
    best.map(|(r, m, _)| (r, m))
}

/// Melting point of the lot, K (ideal depression by what is mixed with the main
/// crystalline substance; salts do not take part).
pub fn melting_point_k(lot: &OrganicLot, t: &Tables) -> Result<f64, PharmaError> {
    let p = Parts::of(lot);
    let (main, pure) =
        main_crystal(&p, t).ok_or(PharmaError::Refused("not_a_crystalline_solid"))?;
    let mut other = 0.0;
    let mut total = 0.0;
    for r in p.records() {
        let n = p.mol(&r);
        total += n;
        let salt = matches!(
            r.as_str(),
            NACL | CACL2 | CAOH2 | NA2SO4 | NAHCO3 | NAOH | super::CA_FORMATE | super::CA_ACETATE
        );
        if r != main && !salt {
            other += n;
        }
    }
    let n_main = p.mol(&main);
    let x = other / (other + n_main).max(1e-30);
    let _ = total;
    Ok(pure - t.settings.melting.depression_k * x)
}

/// Equivalents of acid (positive) or base (negative) per mole of a record.
fn acid_equivalents(rec: &str) -> f64 {
    match rec {
        SALICYLIC | PHBA | ASPIRIN | SALSALATE | ACETIC | HCL_AQ => 1.0,
        H2SO4_AQ | H2SO4_L | ANHYDRIDE | SO2 => 2.0,
        NAOH | PHENOXIDE | DISODIUM | NAHCO3 => -1.0,
        CAOH2 => -2.0,
        _ => 0.0,
    }
}

fn net_acid_mmol(p: &Parts) -> f64 {
    p.records()
        .iter()
        .map(|r| acid_equivalents(r) * p.mol(r) * 1000.0)
        .sum()
}

fn ash_fraction(lot: &OrganicLot, t: &Tables) -> Result<f64, PharmaError> {
    let p = Parts::of(lot);
    let total = p.mass_kg(t)?;
    require(total > 0.0, "empty_lot")?;
    let els = lot.element_mol(&t.ledger, &t.elements)?;
    let mol = |s: &str| els.get(s).copied().unwrap_or(0.0);
    let (nacl, cacl2, sulfate) = (p.mol(NACL), p.mol(CACL2), p.mol(NA2SO4));
    let mut ash = nacl * t.molar(NACL)? + cacl2 * t.molar(CACL2)? + sulfate * t.molar(NA2SO4)?;
    // Sodium left over ends as carbonate, calcium as carbonate, iron as ferric oxide.
    let na_left = (mol("Na") - nacl - 2.0 * sulfate).max(0.0);
    let ca_left = (mol("Ca") - cacl2).max(0.0);
    let na2co3 = 2.0 * t.atomic_kg("Na")? + t.atomic_kg("C")? + 3.0 * t.atomic_kg("O")?;
    let caco3 = t.atomic_kg("Ca")? + t.atomic_kg("C")? + 3.0 * t.atomic_kg("O")?;
    let fe2o3 = 2.0 * t.atomic_kg("Fe")? + 3.0 * t.atomic_kg("O")?;
    ash += na_left * 0.5 * na2co3 + ca_left * caco3 + mol("Fe") * 0.5 * fe2o3;
    Ok(ash / total)
}

/// Specific gravity at 25 C of a liquid lot (volumes of the pure liquids added up).
pub fn specific_gravity(lot: &OrganicLot, t: &Tables) -> Result<f64, PharmaError> {
    let p = Parts::of(lot);
    let total = p.mass_kg(t)?;
    require(total > 0.0, "empty_lot")?;
    let (liquid, volume, _) = liquid_part(&p, t)?;
    require(liquid > 0.95 * total, "not_a_liquid")?;
    Ok(liquid / volume / WATER_25C)
}

fn mmol_per_kg(mol: f64, total_kg: f64) -> f64 {
    mol * 1000.0 / total_kg
}

pub fn run_test(lot: &OrganicLot, test: Test, t: &Tables) -> Result<Outcome, PharmaError> {
    let p = Parts::of(lot);
    let total = p.mass_kg(t)?;
    require(total > 0.0, "empty_lot")?;
    let s = &t.settings.tests;
    Ok(match test {
        Test::MeltingPoint => {
            let (_, _, solid) = liquid_part(&p, t)?;
            require(solid > 0.5 * total, "not_a_crystalline_solid")?;
            Outcome {
                readings: vec![(Reading::MeltingPointKelvin, melting_point_k(lot, t)?)],
                verdict: None,
            }
        }
        Test::FerricChloride => {
            let chelating: f64 = [
                SALICYLIC,
                SALSALATE,
                METHYL_SALICYLATE,
                PHENOL,
                NA_SALICYLATE,
            ]
            .iter()
            .map(|r| kg_of(&p, r, t))
            .sum::<f64>()
                + p.unid_mass(IRON_LABEL);
            let share = chelating / total;
            let verdict = if share >= s.iron_violet {
                Verdict::FerricViolet
            } else if share >= s.iron_faint {
                Verdict::FerricFaintViolet
            } else {
                Verdict::FerricNoColour
            };
            Outcome {
                readings: vec![],
                verdict: Some(verdict),
            }
        }
        Test::AshResidue => Outcome {
            readings: vec![(Reading::AshFraction, ash_fraction(lot, t)?)],
            verdict: None,
        },
        Test::AcidTitration => {
            // N/10: 1 mL is 0.1 mmol; the sample is weighed in grams.
            let mmol_per_g = net_acid_mmol(&p) / (total * 1000.0);
            Outcome {
                readings: vec![(
                    Reading::AcidTitreMl,
                    mmol_per_g * s.titration_sample_g / 0.1,
                )],
                verdict: None,
            }
        }
        Test::Gravity => Outcome {
            readings: vec![(Reading::SpecificGravity, specific_gravity(lot, t)?)],
            verdict: None,
        },
        Test::Litmus => {
            let net = net_acid_mmol(&p) / total;
            let verdict = if net >= s.acid_reaction_mmol_per_kg {
                Verdict::LitmusAcid
            } else if net <= -s.acid_reaction_mmol_per_kg {
                Verdict::LitmusAlkaline
            } else {
                Verdict::LitmusNeutral
            };
            Outcome {
                readings: vec![],
                verdict: Some(verdict),
            }
        }
        Test::Chloride => {
            let cl = p.mol(NACL) + 2.0 * p.mol(CACL2) + p.mol(HCL_AQ);
            Outcome {
                readings: vec![],
                verdict: Some(if mmol_per_kg(cl, total) >= s.chloride_mmol_per_kg {
                    Verdict::ChlorideTurbid
                } else {
                    Verdict::ChlorideClear
                }),
            }
        }
        Test::Aldehyde => Outcome {
            readings: vec![],
            verdict: Some(
                if mmol_per_kg(p.mol(ACETALDEHYDE), total) >= s.aldehyde_mmol_per_kg {
                    Verdict::AldehydeReduces
                } else {
                    Verdict::AldehydeNoReaction
                },
            ),
        },
    })
}

// ---------------------------------------------------------------- specifications

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Product {
    SalicylicAcid,
    Acetanilide,
    Aspirin,
    Ether,
    Chloroform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpecItem {
    MeltingPoint,
    Assay,
    Ash,
    SpecificGravity,
    Alcohol,
    FreeSalicylicAcid,
    Wet,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecReport {
    pub product: Product,
    pub failed: Vec<SpecItem>,
}

impl SpecReport {
    pub fn meets(&self) -> bool {
        self.failed.is_empty()
    }
}

/// Whether a lot meets the pharmacopoeial description of a product, by its true
/// composition (the buyer's test; the player sees only what the tests show).
pub fn spec_check(
    product: Product,
    lot: &OrganicLot,
    t: &Tables,
) -> Result<SpecReport, PharmaError> {
    let p = Parts::of(lot);
    let total = p.mass_kg(t)?;
    require(total > 0.0, "empty_lot")?;
    let mut failed = Vec::new();
    let frac = |rec: &str| kg_of(&p, rec, t) / total;
    let mp_c = |lo: f64, hi: f64, failed: &mut Vec<SpecItem>| -> Result<(), PharmaError> {
        let mp = melting_point_k(lot, t)? - KELVIN;
        // A capillary reading is good to about half a degree.
        if mp < lo - 0.5 || mp > hi + 0.5 {
            failed.push(SpecItem::MeltingPoint);
        }
        Ok(())
    };
    let wet = frac(WATER) > 0.005;
    match product {
        Product::SalicylicAcid => {
            let s = &t.sourced.salicylic.spec;
            mp_c(s[0], s[1], &mut failed)?;
            if frac(SALICYLIC) < s[2] {
                failed.push(SpecItem::Assay);
            }
            if ash_fraction(lot, t)? > s[3] {
                failed.push(SpecItem::Ash);
            }
            if wet {
                failed.push(SpecItem::Wet);
            }
        }
        Product::Acetanilide => {
            let s = &t.sourced.acetanilide.spec;
            mp_c(s[0], s[1], &mut failed)?;
            if ash_fraction(lot, t)? > s[2] {
                failed.push(SpecItem::Ash);
            }
            if wet {
                failed.push(SpecItem::Wet);
            }
        }
        Product::Aspirin => {
            let s = &t.sourced.aspirin.spec;
            mp_c(s[0], s[1], &mut failed)?;
            let free = frac(SALICYLIC) + frac(SALSALATE);
            if free >= t.settings.tests.iron_violet {
                failed.push(SpecItem::FreeSalicylicAcid);
            }
            if wet {
                failed.push(SpecItem::Wet);
            }
        }
        Product::Ether => {
            let s = &t.sourced.ether.spec;
            let f = frac(ETHER);
            if f < s[0] - 1e-12 || f > s[1] + 1e-12 {
                failed.push(SpecItem::Assay);
            }
            let sg = specific_gravity(lot, t)?;
            if sg < s[2] || sg > s[3] {
                failed.push(SpecItem::SpecificGravity);
            }
        }
        Product::Chloroform => {
            let s = &t.sourced.chloroform.spec;
            let f = frac(CHLOROFORM);
            if f < s[0] - 1e-12 || f > s[1] + 1e-12 {
                failed.push(SpecItem::Assay);
            }
            let alcohol = frac(ETHANOL);
            if alcohol < s[2] - 1e-12 || alcohol > s[3] + 1e-12 {
                failed.push(SpecItem::Alcohol);
            }
            let sg = specific_gravity(lot, t)?;
            if sg < s[4] || sg > s[5] {
                failed.push(SpecItem::SpecificGravity);
            }
        }
    }
    Ok(SpecReport { product, failed })
}

// The ferric test counts the para acid and the sodium salts of phenols as nothing.
#[allow(dead_code)]
const _UNUSED: [&str; 2] = [NA_PHB, super::PHBA];
