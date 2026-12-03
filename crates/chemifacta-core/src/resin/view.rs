//! Qualitative appearance, solubility and heating verdicts of `POLY1c` materials
//! (opaque codes only; all display text lives in `ja.csv` for POLY1c-3).

use serde::{Deserialize, Serialize};

use super::{
    ACETIC_ACID_RECORD, AMMONIA_AQ_RECORD, BENZENE_RECORD, BROADLEAF_WOOD_RECORD,
    CASEIN_PLASTIC_RECORD, CASEIN_POLYMER, CHARCOAL_RECORD, COAL_TAR_OIL_RECORD,
    CONIFER_WOOD_RECORD, CURED_PHENOLIC_RECORD, DRY_CASEIN_RECORD, FORMALIN_RECORD,
    GRAPHITE_CARBON_SPECIES, H2SO4_RECORD, HEXA_RECORD, METHANOL_RECORD, METHYLENE_BRIDGE,
    NAOH_RECORD, NOVOLAK_RECORD, PEPTIDE_METHYLENE_BRIDGE, PF_POLYMER, PYROLIGNEOUS_RECORD,
    RESOL_RECORD, ResinError, SKIM_MILK_RECORD, Tables, WATER_VAPOR_SPECIES, WHEY_RECORD,
    WOOD_FLOUR_LABEL, WOOD_FLOUR_RECORD, WOOD_TAR_RECORD, data,
};
use crate::{organic::OrganicLot, polymer::Topology, species::Phase};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppearanceCode {
    TimberBillet,
    ClearLiquid,
    DarkTarryLiquid,
    BlackCharcoal,
    MilkyLiquid,
    WhitePowder,
    ResinViscousA,
    ResinBrittleB,
    ResinFusibleSolid,
    ResinInfusibleAmber,
    ResinMoldedDense,
    ResinSpongyFoamed,
    ResinCharred,
    CaseinHornHard,
    CaseinUnhardenedMass,
    CrystallineSalt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResinSolvent {
    AlcoholOrAcetone,
    Water,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolventVerdict {
    DissolvesCompletely,
    SwellsAndSoftens,
    PartiallySoluble,
    InsolubleResists,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeatVerdict {
    MeltsFusibly,
    SoftensThenSetsHard,
    InfusibleRigid,
    SoftensSlightlyCharsHighHeat,
    CharsAndCracks,
    LiquorBoilsOrSteams,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CureQualityCode {
    StageAOrUncured,
    StageBIntermediate,
    FusibleNovolak,
    StageCDensePure,
    StageCMoldedFilled,
    StageCFoamedPorous,
    StageCBrittleExcessHexa,
    StageCOverheatedCharred,
    CaseinUnhardened,
    CaseinHardenedGalalith,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualitativeState {
    pub appearance: AppearanceCode,
    pub quality: Option<CureQualityCode>,
}

pub fn has_wood_flour(lot: &OrganicLot) -> bool {
    lot.unidentified
        .iter()
        .any(|u| u.label == WOOD_FLOUR_LABEL && u.mass_kg > 1e-12)
}

pub fn has_excess_hexa(lot: &OrganicLot) -> bool {
    lot.mol_of(HEXA_RECORD, Phase::Solid) > 1e-12
}

pub fn is_foamed(lot: &OrganicLot) -> bool {
    lot.mol_of(WATER_VAPOR_SPECIES, Phase::Gas) > 1e-12
        || lot.mol_of(super::AMMONIA_GAS_SPECIES, Phase::Gas) > 1e-12
}

pub fn is_overheated(lot: &OrganicLot) -> bool {
    lot.mol_of(GRAPHITE_CARBON_SPECIES, Phase::Solid) > 1e-12
}

pub fn classify_lot(lot: &OrganicLot, t: &Tables) -> Result<QualitativeState, ResinError> {
    let _ = t;
    match lot.material.as_str() {
        BROADLEAF_WOOD_RECORD | CONIFER_WOOD_RECORD | WOOD_FLOUR_RECORD => Ok(QualitativeState {
            appearance: AppearanceCode::TimberBillet,
            quality: None,
        }),
        CHARCOAL_RECORD => Ok(QualitativeState {
            appearance: AppearanceCode::BlackCharcoal,
            quality: None,
        }),
        WOOD_TAR_RECORD | COAL_TAR_OIL_RECORD => Ok(QualitativeState {
            appearance: AppearanceCode::DarkTarryLiquid,
            quality: None,
        }),
        PYROLIGNEOUS_RECORD | FORMALIN_RECORD | METHANOL_RECORD | ACETIC_ACID_RECORD
        | BENZENE_RECORD | NAOH_RECORD | H2SO4_RECORD | AMMONIA_AQ_RECORD | WHEY_RECORD => {
            Ok(QualitativeState {
                appearance: AppearanceCode::ClearLiquid,
                quality: None,
            })
        }
        SKIM_MILK_RECORD => Ok(QualitativeState {
            appearance: AppearanceCode::MilkyLiquid,
            quality: None,
        }),
        DRY_CASEIN_RECORD => Ok(QualitativeState {
            appearance: AppearanceCode::WhitePowder,
            quality: Some(CureQualityCode::CaseinUnhardened),
        }),
        CASEIN_PLASTIC_RECORD => {
            let hardened = lot.polymers.iter().any(|p| {
                p.record == CASEIN_POLYMER
                    && matches!(p.topology, Topology::Network { .. })
                    && p.links.iter().any(|l| l.record == PEPTIDE_METHYLENE_BRIDGE)
            });
            Ok(QualitativeState {
                appearance: if hardened {
                    AppearanceCode::CaseinHornHard
                } else {
                    AppearanceCode::CaseinUnhardenedMass
                },
                quality: Some(if hardened {
                    CureQualityCode::CaseinHardenedGalalith
                } else {
                    CureQualityCode::CaseinUnhardened
                }),
            })
        }
        RESOL_RECORD => {
            let stage_b = lot.polymers.iter().any(|p| {
                let units = p.units_mol();
                let bridges = p
                    .links
                    .iter()
                    .find(|l| l.record == METHYLENE_BRIDGE)
                    .and_then(|l| l.count.known())
                    .unwrap_or(0.0);
                p.record == PF_POLYMER && units > 0.0 && bridges > 0.35 * units
            });
            Ok(QualitativeState {
                appearance: if stage_b {
                    AppearanceCode::ResinBrittleB
                } else {
                    AppearanceCode::ResinViscousA
                },
                quality: Some(if stage_b {
                    CureQualityCode::StageBIntermediate
                } else {
                    CureQualityCode::StageAOrUncured
                }),
            })
        }
        NOVOLAK_RECORD => Ok(QualitativeState {
            appearance: AppearanceCode::ResinFusibleSolid,
            quality: Some(CureQualityCode::FusibleNovolak),
        }),
        CURED_PHENOLIC_RECORD => {
            let filled = has_wood_flour(lot);
            if is_overheated(lot) {
                return Ok(QualitativeState {
                    appearance: AppearanceCode::ResinCharred,
                    quality: Some(CureQualityCode::StageCOverheatedCharred),
                });
            }
            if is_foamed(lot) {
                return Ok(QualitativeState {
                    appearance: AppearanceCode::ResinSpongyFoamed,
                    quality: Some(CureQualityCode::StageCFoamedPorous),
                });
            }
            if has_excess_hexa(lot) {
                return Ok(QualitativeState {
                    appearance: AppearanceCode::ResinInfusibleAmber,
                    quality: Some(CureQualityCode::StageCBrittleExcessHexa),
                });
            }
            Ok(QualitativeState {
                appearance: if filled {
                    AppearanceCode::ResinMoldedDense
                } else {
                    AppearanceCode::ResinInfusibleAmber
                },
                quality: Some(if filled {
                    CureQualityCode::StageCMoldedFilled
                } else {
                    CureQualityCode::StageCDensePure
                }),
            })
        }
        _ => Ok(QualitativeState {
            appearance: AppearanceCode::CrystallineSalt,
            quality: None,
        }),
    }
}

pub fn test_solvent(
    lot: &OrganicLot,
    solvent: ResinSolvent,
    t: &Tables,
) -> Result<SolventVerdict, ResinError> {
    let state = classify_lot(lot, t)?;
    Ok(match (state.quality, solvent) {
        (
            Some(CureQualityCode::StageAOrUncured | CureQualityCode::FusibleNovolak),
            ResinSolvent::AlcoholOrAcetone,
        ) => SolventVerdict::DissolvesCompletely,
        (Some(CureQualityCode::StageBIntermediate), ResinSolvent::AlcoholOrAcetone) => {
            SolventVerdict::SwellsAndSoftens
        }
        (
            Some(
                CureQualityCode::StageCDensePure
                | CureQualityCode::StageCMoldedFilled
                | CureQualityCode::StageCFoamedPorous
                | CureQualityCode::StageCBrittleExcessHexa
                | CureQualityCode::StageCOverheatedCharred,
            ),
            ResinSolvent::AlcoholOrAcetone | ResinSolvent::Water,
        ) => SolventVerdict::InsolubleResists,
        (Some(CureQualityCode::CaseinUnhardened), ResinSolvent::Water) => {
            SolventVerdict::SwellsAndSoftens
        }
        (
            Some(CureQualityCode::CaseinHardenedGalalith),
            ResinSolvent::Water | ResinSolvent::AlcoholOrAcetone,
        ) => SolventVerdict::InsolubleResists,
        _ => SolventVerdict::PartiallySoluble,
    })
}

pub fn test_heat(
    lot: &OrganicLot,
    temperature_k: f64,
    t: &Tables,
) -> Result<HeatVerdict, ResinError> {
    if !temperature_k.is_finite() || temperature_k < 250.0 || temperature_k > 900.0 {
        return Err(ResinError::Refused("temperature"));
    }
    let state = classify_lot(lot, t)?;
    let nbs_limit_k = data::sourced(&t.ledger)?
        .bakelite
        .nbs_continuous_heat_limit_c
        + 273.15;
    Ok(match state.quality {
        Some(CureQualityCode::FusibleNovolak) if !has_excess_hexa(lot) => HeatVerdict::MeltsFusibly,
        Some(
            CureQualityCode::StageAOrUncured
            | CureQualityCode::StageBIntermediate
            | CureQualityCode::FusibleNovolak,
        ) => {
            if temperature_k > nbs_limit_k + 40.0 {
                HeatVerdict::CharsAndCracks
            } else {
                HeatVerdict::SoftensThenSetsHard
            }
        }
        Some(
            CureQualityCode::StageCDensePure
            | CureQualityCode::StageCMoldedFilled
            | CureQualityCode::StageCFoamedPorous
            | CureQualityCode::StageCBrittleExcessHexa
            | CureQualityCode::StageCOverheatedCharred,
        ) => {
            if temperature_k > nbs_limit_k + 25.0 {
                HeatVerdict::CharsAndCracks
            } else {
                HeatVerdict::InfusibleRigid
            }
        }
        Some(CureQualityCode::CaseinUnhardened | CureQualityCode::CaseinHardenedGalalith) => {
            if temperature_k > 440.0 {
                HeatVerdict::CharsAndCracks
            } else {
                HeatVerdict::SoftensSlightlyCharsHighHeat
            }
        }
        None => HeatVerdict::LiquorBoilsOrSteams,
    })
}
