//! Qualitative appearance, dope control measurements, dry/wet tensile & density
//! measurements, and fiber/film identification tests for `POLY1d`
//! (opaque codes only; all display text lives in `ja.csv` for POLY1d-3).

use serde::{Deserialize, Serialize};

use super::{
    ALKALI_CELLULOSE_RECORD, CELLOPHANE_RECORD, CELLULOSE_XANTHATE_RECORD, CONIFER_WOOD_RECORD,
    CS2_RECORD, CUPRAMMONIUM_CELLULOSE_RECORD, CUPRAMMONIUM_RAYON_RECORD, CelluloseError,
    DISSOLVING_PULP_RECORD, GLYCEROL_RECORD, POLYMER_CELLULOSE, SODA_PULP_RECORD,
    SULFITE_PULP_RECORD, Tables, VISCOSE_RAYON_RECORD, VISCOSE_RECORD, XANTHIC_SUBSTITUENT,
};
use crate::{
    organic::OrganicLot,
    polymer::{Measure, Topology},
    species::Phase,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppearanceCode {
    TimberBillet,
    ClearVolatileLiquid,
    SulfiteUnbleachedSheet,
    SodaUnbleachedSheet,
    WhiteDissolvingSheet,
    AlkaliCelluloseCrumbs,
    OrangeXanthateCrumbs,
    AmberViscousDope,
    GelledViscoseMass,
    DeepBlueCuoxamDope,
    LustrousViscoseYarn,
    FineCuoxamYarn,
    BrittleClearFilm,
    FlexibleCellophaneFilm,
    SpentLiquor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityCode {
    UnripenedViscose,
    SpinnableViscose,
    OverripenedGel,
    StandardViscoseRayon,
    HighTenacityViscoseRayon,
    CuprammoniumFineRayon,
    UnplasticizedBrittleFilm,
    PlasticizedCellophane,
    SpentOrWaste,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentificationMethod {
    ConcentratedSulfuricAcid,
    CalciumThiocyanate70C,
    FlameAndOdor,
    CellophaneFlex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentificationVerdict {
    /// Cuprammonium rayon turns yellowish-brown in cold conc. H2SO4 (Thorpe 1913 Vol. IV).
    AcidYellowBrown,
    /// Viscose rayon & cellophane turn reddish-brown in conc. H2SO4 (Thorpe 1913 Vol. IV).
    AcidReddishBrown,
    NoSpecificColor,
    /// NBS RP821: Ca(SCN)2 sp.gr. 1.20 dissolves silk; 1.35-1.36 dissolves regenerated cellulose.
    InsolubleAt120DissolvesAt135,
    InsolubleInThiocyanate,
    /// Posselt 1920: cellulosic fiber flashes rapidly with burnt-paper odor and minimal ash.
    RapidFlamePaperOdor,
    NonFlammableLiquor,
    PliableSheet,
    CracksWhenFolded,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DopeStateReadout {
    pub xanthate_ds: Option<f64>,
    pub salt_index: f64,
    pub falling_ball_viscosity_s: f64,
    pub gelled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MechanicalReadout {
    pub dry_tenacity_g_per_denier: f64,
    pub wet_tenacity_g_per_denier: f64,
    pub wet_strength_loss_percent: f64,
    pub breaking_elongation_percent: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualitativeState {
    pub appearance: AppearanceCode,
    pub quality: Option<QualityCode>,
}

pub fn xanthate_ds(lot: &OrganicLot) -> f64 {
    let Some(p) = lot.polymers.iter().find(|p| p.record == POLYMER_CELLULOSE) else {
        return 0.0;
    };
    let units = p.units_mol();
    if units <= 1e-12 {
        return 0.0;
    }
    let count = p
        .links
        .iter()
        .find(|l| l.record == XANTHIC_SUBSTITUENT)
        .map(|l| match l.count {
            Measure::Known(v) => v,
            Measure::Unmeasured => l.hydrogen_removed_mol,
        })
        .unwrap_or(0.0);
    (count / units).clamp(0.0, 3.0)
}

pub fn is_gelled(lot: &OrganicLot) -> bool {
    lot.polymers
        .iter()
        .any(|p| p.record == POLYMER_CELLULOSE && matches!(p.topology, Topology::Network { .. }))
}

pub fn chain_dp(lot: &OrganicLot) -> Option<f64> {
    let p = lot
        .polymers
        .iter()
        .find(|p| p.record == POLYMER_CELLULOSE)?;
    let n = p.units_mol();
    match p.topology {
        Topology::Chains {
            chains: Measure::Known(c),
            ..
        } if c > 1e-12 => Some(n / c),
        _ => None,
    }
}

pub fn has_glycerol_plasticizer(lot: &OrganicLot) -> bool {
    lot.mol_of(GLYCEROL_RECORD, Phase::Liquid) > 1e-9
        || lot.mol_of(GLYCEROL_RECORD, Phase::Aqueous) > 1e-9
}

pub fn observe(lot: &OrganicLot, t: &Tables) -> QualitativeState {
    let s = &t.settings.viscose;
    match lot.material.as_str() {
        m if m == crate::resin::BROADLEAF_WOOD_RECORD || m == CONIFER_WOOD_RECORD => {
            QualitativeState {
                appearance: AppearanceCode::TimberBillet,
                quality: None,
            }
        }
        CS2_RECORD => QualitativeState {
            appearance: AppearanceCode::ClearVolatileLiquid,
            quality: None,
        },
        SULFITE_PULP_RECORD => QualitativeState {
            appearance: AppearanceCode::SulfiteUnbleachedSheet,
            quality: None,
        },
        SODA_PULP_RECORD => QualitativeState {
            appearance: AppearanceCode::SodaUnbleachedSheet,
            quality: None,
        },
        DISSOLVING_PULP_RECORD => QualitativeState {
            appearance: AppearanceCode::WhiteDissolvingSheet,
            quality: None,
        },
        ALKALI_CELLULOSE_RECORD => QualitativeState {
            appearance: AppearanceCode::AlkaliCelluloseCrumbs,
            quality: None,
        },
        CELLULOSE_XANTHATE_RECORD => QualitativeState {
            appearance: AppearanceCode::OrangeXanthateCrumbs,
            quality: None,
        },
        VISCOSE_RECORD => {
            if is_gelled(lot) {
                QualitativeState {
                    appearance: AppearanceCode::GelledViscoseMass,
                    quality: Some(QualityCode::OverripenedGel),
                }
            } else {
                let ds = xanthate_ds(lot);
                let quality = if ds > s.spinnable_ds_max {
                    QualityCode::UnripenedViscose
                } else if ds >= s.spinnable_ds_min {
                    QualityCode::SpinnableViscose
                } else {
                    QualityCode::OverripenedGel
                };
                QualitativeState {
                    appearance: AppearanceCode::AmberViscousDope,
                    quality: Some(quality),
                }
            }
        }
        CUPRAMMONIUM_CELLULOSE_RECORD => QualitativeState {
            appearance: AppearanceCode::DeepBlueCuoxamDope,
            quality: None,
        },
        VISCOSE_RAYON_RECORD => {
            let ten =
                estimate_rayon_mechanical(lot, t).map_or(1.5, |m| m.dry_tenacity_g_per_denier);
            QualitativeState {
                appearance: AppearanceCode::LustrousViscoseYarn,
                quality: Some(if ten >= 2.0 {
                    QualityCode::HighTenacityViscoseRayon
                } else {
                    QualityCode::StandardViscoseRayon
                }),
            }
        }
        CUPRAMMONIUM_RAYON_RECORD => QualitativeState {
            appearance: AppearanceCode::FineCuoxamYarn,
            quality: Some(QualityCode::CuprammoniumFineRayon),
        },
        CELLOPHANE_RECORD => {
            if has_glycerol_plasticizer(lot) {
                QualitativeState {
                    appearance: AppearanceCode::FlexibleCellophaneFilm,
                    quality: Some(QualityCode::PlasticizedCellophane),
                }
            } else {
                QualitativeState {
                    appearance: AppearanceCode::BrittleClearFilm,
                    quality: Some(QualityCode::UnplasticizedBrittleFilm),
                }
            }
        }
        _ => QualitativeState {
            appearance: AppearanceCode::SpentLiquor,
            quality: Some(QualityCode::SpentOrWaste),
        },
    }
}

pub fn measure_dope(lot: &OrganicLot, t: &Tables) -> Result<DopeStateReadout, CelluloseError> {
    super::require(
        lot.material == VISCOSE_RECORD
            || lot.material == CELLULOSE_XANTHATE_RECORD
            || lot.material == CUPRAMMONIUM_CELLULOSE_RECORD,
        "wrong_material",
    )?;
    if lot.material == CUPRAMMONIUM_CELLULOSE_RECORD {
        let dp = chain_dp(lot).unwrap_or(450.0);
        return Ok(DopeStateReadout {
            xanthate_ds: None,
            salt_index: 0.0,
            falling_ball_viscosity_s: (dp / 30.0).clamp(5.0, 80.0),
            gelled: false,
        });
    }
    let gelled = is_gelled(lot);
    let ds = xanthate_ds(lot);
    let dp = chain_dp(lot).unwrap_or(t.settings.viscose.target_spinning_dp);
    // Cross & Bevan (1906) p. 96: as DS drops through C12 -> C24, salt/alcohol coagulation
    // index decreases continuously, while viscosity passes a shallow minimum before sharp gelation.
    let salt_index = if gelled {
        0.0
    } else {
        (ds * 18.0).clamp(0.5, 16.0)
    };
    let dp_scale = (dp / t.settings.viscose.target_spinning_dp).clamp(0.4, 2.5);
    let visc = if gelled {
        600.0
    } else {
        let shift = (ds - 0.32) / 0.14;
        (38.0 * dp_scale * (1.0 + 0.55 * shift * shift)).clamp(12.0, 450.0)
    };
    Ok(DopeStateReadout {
        xanthate_ds: Some(ds),
        salt_index,
        falling_ball_viscosity_s: visc,
        gelled,
    })
}

fn estimate_rayon_mechanical(lot: &OrganicLot, t: &Tables) -> Option<MechanicalReadout> {
    let nbs = &t.sourced.fiber_properties.nbs361_tenacity_and_stretch;
    let th_loss = &t.sourced.fiber_properties.wet_tenacity_loss_percent;
    let dp = chain_dp(lot).unwrap_or(340.0);
    let dp_factor = (dp / 340.0).sqrt().clamp(0.65, 1.15);
    match lot.material.as_str() {
        VISCOSE_RAYON_RECORD => {
            // High-stretch & zinc modification flagged via zinc trace / origin tag in POLY1d-1.
            let high_stretch = lot.origin.contains("high_stretch");
            let base_dry = if high_stretch { nbs[1] } else { nbs[0] };
            let dry = (base_dry * dp_factor).clamp(0.95, 2.75);
            let loss_pct = if high_stretch {
                th_loss[0]
            } else {
                0.5 * (th_loss[0] + th_loss[1])
            };
            let wet = dry * (1.0 - loss_pct / 100.0);
            let stretch = if high_stretch {
                0.5 * (nbs[2] - 4.0) + 6.0
            } else {
                0.5 * (nbs[2] + nbs[3])
            };
            Some(MechanicalReadout {
                dry_tenacity_g_per_denier: dry,
                wet_tenacity_g_per_denier: wet,
                wet_strength_loss_percent: loss_pct,
                breaking_elongation_percent: stretch,
            })
        }
        CUPRAMMONIUM_RAYON_RECORD => {
            let dry = (nbs[4] * dp_factor).clamp(1.10, 2.10);
            let loss_pct = th_loss[0];
            let wet = dry * (1.0 - loss_pct / 100.0);
            let stretch = 0.5 * (nbs[5] + nbs[6]);
            Some(MechanicalReadout {
                dry_tenacity_g_per_denier: dry,
                wet_tenacity_g_per_denier: wet,
                wet_strength_loss_percent: loss_pct,
                breaking_elongation_percent: stretch,
            })
        }
        CELLOPHANE_RECORD => {
            let plasticized = has_glycerol_plasticizer(lot);
            let dry = if plasticized { 1.35 } else { 1.15 };
            let loss_pct = th_loss[1];
            Some(MechanicalReadout {
                dry_tenacity_g_per_denier: dry * dp_factor,
                wet_tenacity_g_per_denier: dry * dp_factor * (1.0 - loss_pct / 100.0),
                wet_strength_loss_percent: loss_pct,
                breaking_elongation_percent: if plasticized { 18.0 } else { 3.5 },
            })
        }
        _ => None,
    }
}

pub fn measure_mechanical(
    lot: &OrganicLot,
    t: &Tables,
) -> Result<MechanicalReadout, CelluloseError> {
    estimate_rayon_mechanical(lot, t).ok_or(CelluloseError::Refused("wrong_material"))
}

pub fn measure_specific_gravity(lot: &OrganicLot, t: &Tables) -> Result<f64, CelluloseError> {
    let sp = t.sourced.fiber_properties.rayon_sp_gr;
    match lot.material.as_str() {
        VISCOSE_RAYON_RECORD | CUPRAMMONIUM_RAYON_RECORD => Ok(sp),
        CELLOPHANE_RECORD => Ok(if has_glycerol_plasticizer(lot) {
            1.44
        } else {
            sp
        }),
        DISSOLVING_PULP_RECORD | SULFITE_PULP_RECORD | SODA_PULP_RECORD => Ok(1.52),
        CS2_RECORD => Ok(t.sourced.carbon_disulfide.hazard_constants[2]),
        _ => Err(CelluloseError::Refused("wrong_material")),
    }
}

pub fn test_identification(
    lot: &OrganicLot,
    method: IdentificationMethod,
    t: &Tables,
) -> Result<IdentificationVerdict, CelluloseError> {
    let _ = t;
    Ok(match method {
        IdentificationMethod::ConcentratedSulfuricAcid => match lot.material.as_str() {
            CUPRAMMONIUM_RAYON_RECORD => IdentificationVerdict::AcidYellowBrown,
            VISCOSE_RAYON_RECORD | CELLOPHANE_RECORD => IdentificationVerdict::AcidReddishBrown,
            _ => IdentificationVerdict::NoSpecificColor,
        },
        IdentificationMethod::CalciumThiocyanate70C => match lot.material.as_str() {
            VISCOSE_RAYON_RECORD | CUPRAMMONIUM_RAYON_RECORD | CELLOPHANE_RECORD => {
                IdentificationVerdict::InsolubleAt120DissolvesAt135
            }
            _ => IdentificationVerdict::InsolubleInThiocyanate,
        },
        IdentificationMethod::FlameAndOdor => match lot.material.as_str() {
            VISCOSE_RAYON_RECORD
            | CUPRAMMONIUM_RAYON_RECORD
            | CELLOPHANE_RECORD
            | DISSOLVING_PULP_RECORD
            | SULFITE_PULP_RECORD
            | SODA_PULP_RECORD => IdentificationVerdict::RapidFlamePaperOdor,
            _ => IdentificationVerdict::NonFlammableLiquor,
        },
        IdentificationMethod::CellophaneFlex => {
            super::require(lot.material == CELLOPHANE_RECORD, "wrong_material")?;
            if has_glycerol_plasticizer(lot) {
                IdentificationVerdict::PliableSheet
            } else {
                IdentificationVerdict::CracksWhenFolded
            }
        }
    })
}
