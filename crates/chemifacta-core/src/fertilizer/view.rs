//! Player-safe qualitative visual and physical observations of an ACID2b lot
//! (no chemical formulas, numeric compositions, or true assay values).

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, metallurgy::lot::Lot};

use super::{
    Amounts, Error, MATERIAL_AMMONIUM_SULFATE, MATERIAL_BONE_ASH, MATERIAL_HCL_GAS,
    MATERIAL_HYDROCHLORIC_ACID, MATERIAL_IGNITED_PYROPHOSPHATE, MATERIAL_MOTHER_LIQUOR,
    MATERIAL_PHOSPHATE_EXTRACT, MATERIAL_PHOSPHATE_PRECIPITATE, MATERIAL_PHOSPHATE_ROCK,
    MATERIAL_RETORT_LIQUOR, MATERIAL_SALT, MATERIAL_SALT_CAKE, MATERIAL_SULFURIC_ACID,
    MATERIAL_SUPERPHOSPHATE, MATERIAL_WATER, fm,
    params::params,
    superphosphate::{SuperphosphateForm, breakdown},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LotStateKind {
    GranularSolid,
    FinePowder,
    FriableCake,
    WetStickyPaste,
    CrystallineSalt,
    ClearLiquid,
    FumingLiquid,
    AmmoniacalLiquor,
    PungentGas,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FertilizerView {
    pub state: LotStateKind,
    pub fumes_in_air: bool,
    pub ammoniacal_odor: bool,
    pub superphosphate_form: Option<SuperphosphateForm>,
}

pub fn view(lot: &Lot, elements: &ElementTable) -> Result<FertilizerView, Error> {
    lot.validate(elements)?;
    let a = Amounts::of(lot)?;
    let total_kg = lot.mass_kg(elements)?;
    let hcl_kg = a.cl_minus.min(a.h_plus) * fm("HCl", elements)?;
    let hcl_frac = if total_kg > 0.0 {
        hcl_kg / total_kg
    } else {
        0.0
    };

    Ok(match lot.material.as_str() {
        MATERIAL_HYDROCHLORIC_ACID => {
            let fuming = hcl_frac >= 0.30;
            FertilizerView {
                state: if fuming {
                    LotStateKind::FumingLiquid
                } else {
                    LotStateKind::ClearLiquid
                },
                fumes_in_air: fuming,
                ammoniacal_odor: false,
                superphosphate_form: None,
            }
        }
        MATERIAL_SULFURIC_ACID | MATERIAL_WATER | MATERIAL_PHOSPHATE_EXTRACT => FertilizerView {
            state: LotStateKind::ClearLiquid,
            fumes_in_air: false,
            ammoniacal_odor: false,
            superphosphate_form: None,
        },
        MATERIAL_RETORT_LIQUOR | MATERIAL_MOTHER_LIQUOR => FertilizerView {
            state: if a.nh3_aq > 0.0 {
                LotStateKind::AmmoniacalLiquor
            } else {
                LotStateKind::ClearLiquid
            },
            fumes_in_air: false,
            ammoniacal_odor: a.nh3_aq > 0.0,
            superphosphate_form: None,
        },
        MATERIAL_SUPERPHOSPHATE => {
            let bd = breakdown(lot, elements)?;
            FertilizerView {
                state: match bd.form {
                    SuperphosphateForm::FriableSolid => LotStateKind::FriableCake,
                    SuperphosphateForm::WetPaste => LotStateKind::WetStickyPaste,
                },
                fumes_in_air: false,
                ammoniacal_odor: false,
                superphosphate_form: Some(bd.form),
            }
        }
        MATERIAL_AMMONIUM_SULFATE | MATERIAL_SALT | MATERIAL_SALT_CAKE => FertilizerView {
            state: LotStateKind::CrystallineSalt,
            fumes_in_air: false,
            ammoniacal_odor: false,
            superphosphate_form: None,
        },
        MATERIAL_BONE_ASH | MATERIAL_PHOSPHATE_PRECIPITATE | MATERIAL_IGNITED_PYROPHOSPHATE => {
            FertilizerView {
                state: LotStateKind::FinePowder,
                fumes_in_air: false,
                ammoniacal_odor: false,
                superphosphate_form: None,
            }
        }
        MATERIAL_PHOSPHATE_ROCK => FertilizerView {
            state: LotStateKind::GranularSolid,
            fumes_in_air: false,
            ammoniacal_odor: false,
            superphosphate_form: None,
        },
        MATERIAL_HCL_GAS => FertilizerView {
            state: LotStateKind::PungentGas,
            fumes_in_air: a.hcl_gas > 0.0,
            ammoniacal_odor: false,
            superphosphate_form: None,
        },
        _ => return Err(Error::Input("lot material outside the fertilizer view")),
    })
}

pub fn observe_seconds() -> Result<f64, Error> {
    Ok(params()?.analysis.observe_s)
}
