//! ACID2b Decision 3: Ordinary superphosphate from bone ash or phosphate rock
//! and sulfuric acid — mixing, den solidification, curing and phosphorus
//! availability partition.
//!
//! Chemistry modelled:
//! 1. **Carbonate impurity acid consumption**:
//!    `CaCO3(s) + H2SO4(l) -> CaSO4(s) + CO2(g) + H2O(l)`.
//! 2. **Iron and aluminium oxide impurity acid consumption and phosphate
//!    reversion** [simplification]:
//!    - `Fe2O3(s) + Ca(H2PO4)2·H2O(s) + H2SO4(l) -> 2 FePO4·2H2O(s) + CaSO4(s)`
//!    - `Al2O3(s) + Ca(H2PO4)2·H2O(s) + H2SO4(l) -> 2 AlPO4(s) + CaSO4(s) + 4 H2O(l)`
//! 3. **Calcium phosphate acidulation to water-soluble monocalcium phosphate
//!    monohydrate (`Ca(H2PO4)2·H2O`)**:
//!    - Whitlockite:
//!      `Ca3(PO4)2 + 2 H2SO4 + H2O -> Ca(H2PO4)2·H2O + 2 CaSO4`
//!    - Fluorapatite:
//!      `Ca5(PO4)3F + 3.5 H2SO4 + 1.5 H2O -> 1.5 Ca(H2PO4)2·H2O + 3.5 CaSO4 + HF(g)`
//!    - Hydroxyapatite:
//!      `Ca5(PO4)3OH + 3.5 H2SO4 + 0.5 H2O -> 1.5 Ca(H2PO4)2·H2O + 3.5 CaSO4`
//! 4. **Curing and under-acidulation conversion to citrate-soluble dicalcium
//!    phosphate dihydrate (`CaHPO4·2H2O`, brushite)** [simplification]:
//!    When free `H2SO4` is exhausted and unreacted tricalcium phosphate
//!    remains, monocalcium phosphate attacks the remaining phosphate during
//!    curing:
//!    `Ca(H2PO4)2·H2O + Ca3(PO4)2 + 7 H2O -> 4 CaHPO4·2H2O`.
//! 5. **Steam volatilization & gypsum hydration (solidification)**:
//!    Exothermic reaction heat drives off a bounded share of free water as
//!    `H2O(g)` along with `CO2(g)` and `HF(g)`, and anhydrous `CaSO4` binds
//!    free liquid water (`CaSO4 + 2 H2O(l) -> CaSO4·2H2O`, gypsum) to solidify
//!    the mass into a friable powder (or leave a wet acid paste when
//!    over-acidulated or overly wet).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, metallurgy::lot::Lot};

use super::{
    Amounts, Error, MATERIAL_BONE_ASH, MATERIAL_PHOSPHATE_ROCK, MATERIAL_SULFURIC_ACID,
    MATERIAL_SUPERPHOSPHATE, SECONDS_PER_DAY, add, check_conservation, enthalpy_298, fm,
    params::params,
};

/// Physical state of a superphosphate lot after mixing or curing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SuperphosphateForm {
    /// Dry, crumbly solid cake/powder (gypsum and MCPM have bound the free
    /// liquid water).
    FriableSolid,
    /// Sticky, wet paste caused by excess free sulfuric acid or excess free
    /// water.
    WetPaste,
}

/// Backend partition of phosphorus (as P2O5 equivalent), free acid and free
/// moisture in a phosphate feed or superphosphate lot (ACID2a section 3).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SuperphosphateBreakdown {
    pub total_mass_kg: f64,
    pub water_soluble_p2o5_kg: f64,
    pub citrate_soluble_p2o5_kg: f64,
    pub available_p2o5_kg: f64,
    pub insoluble_p2o5_kg: f64,
    pub reverted_p2o5_kg: f64,
    pub total_p2o5_kg: f64,
    pub water_soluble_p2o5_fraction: f64,
    pub citrate_soluble_p2o5_fraction: f64,
    pub available_p2o5_fraction: f64,
    pub insoluble_p2o5_fraction: f64,
    pub total_p2o5_fraction: f64,
    pub free_acid_h2so4_kg: f64,
    pub free_acid_fraction: f64,
    pub free_moisture_kg: f64,
    pub free_moisture_fraction: f64,
    pub gypsum_kg: f64,
    pub form: SuperphosphateForm,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MixSuperphosphateResult {
    pub product: Lot,
    /// Off-gas evolved during mixing and den setting (`CO2`, `HF`, `H2O`), mol.
    pub off_gas_mol: BTreeMap<String, f64>,
    pub breakdown: SuperphosphateBreakdown,
    /// Heat of carbonate acidulation, gypsum hydration and steam vaporization
    /// at 298.15 K from USGS B2131, J.
    pub evaluated_partial_heat_298_j: f64,
    /// Always false: formation enthalpies of `Ca(H2PO4)2·H2O` and
    /// `CaHPO4·2H2O` are not in USGS B2131.
    pub phosphate_hydration_heat_evaluated: bool,
    /// Always false: curing rate uses the upper-bound transition model
    /// [simplification].
    pub curing_kinetics_evaluated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CureSuperphosphateResult {
    pub product: Lot,
    pub days: f64,
    pub breakdown: SuperphosphateBreakdown,
    /// Always false: curing rate uses the upper-bound transition model
    /// [simplification].
    pub curing_kinetics_evaluated: bool,
}

/// Evaluate the phosphorus, free-acid and moisture partition of any phosphate
/// or superphosphate lot.
pub fn breakdown(lot: &Lot, elements: &ElementTable) -> Result<SuperphosphateBreakdown, Error> {
    lot.validate(elements)?;
    let a = Amounts::of(lot)?;
    let total_mass_kg = lot.mass_kg(elements)?;
    if total_mass_kg <= 0.0 {
        return Err(Error::Input("lot mass must be positive"));
    }
    let p2o5_m = fm("P2O5", elements)?;
    // 1 mol P2O5 corresponds to 2 mol P.
    let water_soluble_p_mol = 2.0 * a.mcpm + a.h2po4_minus + a.hpo4_2minus + a.h3po4_aq;
    let citrate_soluble_p_mol = a.dcpd;
    let reverted_p_mol = a.strengite + a.berlinite;
    let unreacted_p_mol = 2.0 * a.whitlockite + 3.0 * a.fluorapatite + 3.0 * a.hydroxyapatite;
    let insoluble_p_mol = unreacted_p_mol + reverted_p_mol;
    let available_p_mol = water_soluble_p_mol + citrate_soluble_p_mol;
    let total_p_mol = available_p_mol + insoluble_p_mol;

    let water_soluble_p2o5_kg = 0.5 * water_soluble_p_mol * p2o5_m;
    let citrate_soluble_p2o5_kg = 0.5 * citrate_soluble_p_mol * p2o5_m;
    let available_p2o5_kg = 0.5 * available_p_mol * p2o5_m;
    let insoluble_p2o5_kg = 0.5 * insoluble_p_mol * p2o5_m;
    let reverted_p2o5_kg = 0.5 * reverted_p_mol * p2o5_m;
    let total_p2o5_kg = 0.5 * total_p_mol * p2o5_m;

    let free_acid_h2so4_kg = a.sulfuric_acid * fm("H2SO4", elements)?;
    let free_moisture_kg = a.water * fm("H2O", elements)?;
    let gypsum_kg = a.gypsum * fm("CaSO4·2H2O", elements)?;

    let free_liquid_fraction = (free_acid_h2so4_kg + free_moisture_kg) / total_mass_kg;
    let form = if free_liquid_fraction > params()?.superphosphate.wet_paste_threshold {
        SuperphosphateForm::WetPaste
    } else {
        SuperphosphateForm::FriableSolid
    };

    Ok(SuperphosphateBreakdown {
        total_mass_kg,
        water_soluble_p2o5_kg,
        citrate_soluble_p2o5_kg,
        available_p2o5_kg,
        insoluble_p2o5_kg,
        reverted_p2o5_kg,
        total_p2o5_kg,
        water_soluble_p2o5_fraction: water_soluble_p2o5_kg / total_mass_kg,
        citrate_soluble_p2o5_fraction: citrate_soluble_p2o5_kg / total_mass_kg,
        available_p2o5_fraction: available_p2o5_kg / total_mass_kg,
        insoluble_p2o5_fraction: insoluble_p2o5_kg / total_mass_kg,
        total_p2o5_fraction: total_p2o5_kg / total_mass_kg,
        free_acid_h2so4_kg,
        free_acid_fraction: free_acid_h2so4_kg / total_mass_kg,
        free_moisture_kg,
        free_moisture_fraction: free_moisture_kg / total_mass_kg,
        gypsum_kg,
        form,
    })
}

/// Internal reaction advance shared by mixing (`conversion_share` < 1, with
/// hot gas/steam release) and curing (`conversion_share` advancing toward 1).
fn advance_superphosphate(
    a: &mut Amounts,
    conversion_share: f64,
    reversion_share: f64,
    dcpd_share: f64,
    evaporate_steam: bool,
) -> Result<(BTreeMap<String, f64>, f64), Error> {
    let p = &params()?.superphosphate;
    let h = enthalpy_298()?;
    let mut off_gas = BTreeMap::new();
    let mut partial_heat_298_j = 0.0;
    let mut acid_reacted = 0.0;

    // 1. Carbonate impurity reacts first with free H2SO4:
    //    CaCO3 + H2SO4 -> CaSO4 + CO2(g) + H2O(l)
    let carb_reacted = a.calcite.min(a.sulfuric_acid);
    if carb_reacted > 0.0 {
        a.calcite -= carb_reacted;
        a.sulfuric_acid -= carb_reacted;
        a.anhydrite += carb_reacted;
        a.water += carb_reacted;
        add(&mut off_gas, "CO2", carb_reacted);
        partial_heat_298_j += carb_reacted * h.carbonate_acidulation();
        acid_reacted += carb_reacted;
    }

    // 2. Primary acidulation of calcium phosphates to MCPM + CaSO4:
    //    - Whitlockite: Ca3(PO4)2 + 2 H2SO4 + H2O -> Ca(H2PO4)2·H2O + 2 CaSO4
    //    - Fluorapatite: Ca5(PO4)3F + 3.5 H2SO4 + 1.5 H2O -> 1.5 Ca(H2PO4)2·H2O + 3.5 CaSO4 + HF(g)
    //    - Hydroxyapatite: Ca5(PO4)3OH + 3.5 H2SO4 + 0.5 H2O -> 1.5 Ca(H2PO4)2·H2O + 3.5 CaSO4
    let w_target = a.whitlockite * conversion_share;
    let f_target = a.fluorapatite * conversion_share;
    let h_target = a.hydroxyapatite * conversion_share;
    let acid_demand = 2.0 * w_target + 3.5 * f_target + 3.5 * h_target;
    let water_demand = 1.0 * w_target + 1.5 * f_target + 0.5 * h_target;

    let scale = if acid_demand <= 0.0 {
        0.0
    } else {
        let s_acid = (a.sulfuric_acid / acid_demand).min(1.0);
        let s_water = if water_demand > 0.0 {
            (a.water / water_demand).min(1.0)
        } else {
            1.0
        };
        s_acid.min(s_water)
    };

    let dw = w_target * scale;
    let df = f_target * scale;
    let dh = h_target * scale;

    if dw + df + dh > 0.0 {
        let d_acid = 2.0 * dw + 3.5 * df + 3.5 * dh;
        let d_water = 1.0 * dw + 1.5 * df + 0.5 * dh;
        a.whitlockite -= dw;
        a.fluorapatite -= df;
        a.hydroxyapatite -= dh;
        a.sulfuric_acid = (a.sulfuric_acid - d_acid).max(0.0);
        a.water = (a.water - d_water).max(0.0);
        a.mcpm += dw + 1.5 * df + 1.5 * dh;
        a.anhydrite += 2.0 * dw + 3.5 * df + 3.5 * dh;
        if df > 0.0 {
            add(&mut off_gas, "HF", df);
        }
        acid_reacted += d_acid;
    }

    // 3. Iron and aluminium oxide reversion with MCPM (with free H2SO4 when
    //    present, and directly with MCPM -> DCPD + FePO4·2H2O / AlPO4 when free
    //    H2SO4 is exhausted):
    //    - With H2SO4:
    //      Fe2O3 + Ca(H2PO4)2·H2O + H2SO4 -> 2 FePO4·2H2O + CaSO4
    //      Al2O3 + Ca(H2PO4)2·H2O + H2SO4 -> 2 AlPO4 + CaSO4 + 4 H2O
    //    - Without H2SO4 (during curing / under-acidulation):
    //      Fe2O3 + 2 Ca(H2PO4)2·H2O + 3 H2O -> 2 FePO4·2H2O + 2 CaHPO4·2H2O
    //      Al2O3 + 2 Ca(H2PO4)2·H2O -> 2 AlPO4 + 2 CaHPO4·2H2O + H2O
    let mut fe_rem = a.hematite * reversion_share;
    let mut al_rem = a.corundum * reversion_share;
    let rev_total = fe_rem + al_rem;
    if rev_total > 0.0 && a.mcpm > 0.0 && a.sulfuric_acid > 0.0 {
        let rev_scale = (a.mcpm / rev_total)
            .min(a.sulfuric_acid / rev_total)
            .min(1.0);
        let d_fe = fe_rem * rev_scale;
        let d_al = al_rem * rev_scale;
        a.hematite -= d_fe;
        a.corundum -= d_al;
        a.mcpm = (a.mcpm - (d_fe + d_al)).max(0.0);
        a.sulfuric_acid = (a.sulfuric_acid - (d_fe + d_al)).max(0.0);
        a.strengite += 2.0 * d_fe;
        a.berlinite += 2.0 * d_al;
        a.anhydrite += d_fe + d_al;
        a.water += 4.0 * d_al;
        acid_reacted += d_fe + d_al;
        fe_rem -= d_fe;
        al_rem -= d_al;
    }
    if al_rem > 0.0 && a.mcpm > 0.0 {
        let d_al = al_rem.min(0.5 * a.mcpm);
        a.corundum -= d_al;
        a.mcpm = (a.mcpm - 2.0 * d_al).max(0.0);
        a.berlinite += 2.0 * d_al;
        a.dcpd += 2.0 * d_al;
        a.water += d_al;
    }
    if fe_rem > 0.0 && a.mcpm > 0.0 && a.water > 0.0 {
        let d_fe = fe_rem.min(0.5 * a.mcpm).min(a.water / 3.0);
        a.hematite -= d_fe;
        a.mcpm = (a.mcpm - 2.0 * d_fe).max(0.0);
        a.water = (a.water - 3.0 * d_fe).max(0.0);
        a.strengite += 2.0 * d_fe;
        a.dcpd += 2.0 * d_fe;
    }

    // 4. Secondary DCPD (citrate-soluble brushite) formation when free acid is
    //    exhausted and unreacted whitlockite remains:
    //    Ca(H2PO4)2·H2O + Ca3(PO4)2 + 7 H2O -> 4 CaHPO4·2H2O
    if dcpd_share > 0.0 && a.sulfuric_acid <= 1e-12 && a.whitlockite > 0.0 && a.mcpm > 0.0 {
        let dcpd_bound = (a.whitlockite * dcpd_share)
            .min(a.mcpm * dcpd_share)
            .min(a.water / 7.0);
        if dcpd_bound > 0.0 {
            a.whitlockite -= dcpd_bound;
            a.mcpm -= dcpd_bound;
            a.water = (a.water - 7.0 * dcpd_bound).max(0.0);
            a.dcpd += 4.0 * dcpd_bound;
        }
    }

    // 5. Steam volatilization during hot mixing and gypsum hydration:
    //    CaSO4 + 2 H2O(l) -> CaSO4·2H2O(s)
    if evaporate_steam && acid_reacted > 0.0 && a.water > 0.0 {
        // Reserve water for gypsum hydration and curing so hot steam loss and
        // gypsum crystallization coexist as in the 1900 US Census den balance.
        let desired_steam = acid_reacted * p.steam_evaporated_per_mol_acid;
        let steam = desired_steam.min(a.water * 0.55);
        if steam > 0.0 {
            a.water -= steam;
            add(&mut off_gas, "H2O", steam);
            partial_heat_298_j += steam * h.water_vaporization();
        }
    }

    let gypsum_formed = a.anhydrite.min(a.water / 2.0);
    if gypsum_formed > 0.0 {
        a.anhydrite -= gypsum_formed;
        a.water = (a.water - 2.0 * gypsum_formed).max(0.0);
        a.gypsum += gypsum_formed;
        partial_heat_298_j += gypsum_formed * h.gypsum_hydration();
    }

    Ok((off_gas, partial_heat_298_j))
}

/// Mix a bone ash or phosphate rock lot with a sulfuric acid lot and let it
/// solidify in the den (`material.superphosphate`).
pub fn mix_superphosphate(
    phosphate_feed: &Lot,
    sulfuric_acid: &Lot,
    elements: &ElementTable,
) -> Result<MixSuperphosphateResult, Error> {
    phosphate_feed.validate(elements)?;
    sulfuric_acid.validate(elements)?;
    if phosphate_feed.material != MATERIAL_BONE_ASH
        && phosphate_feed.material != MATERIAL_PHOSPHATE_ROCK
    {
        return Err(Error::Input(
            "superphosphate requires bone ash or phosphate rock as the phosphate feed",
        ));
    }
    if sulfuric_acid.material != MATERIAL_SULFURIC_ACID {
        return Err(Error::Input(
            "superphosphate requires a sulfuric acid lot for acidulation",
        ));
    }
    let f_in = Amounts::of(phosphate_feed)?;
    let a_in = Amounts::of(sulfuric_acid)?;
    if f_in.whitlockite + f_in.fluorapatite + f_in.hydroxyapatite <= 0.0 {
        return Err(Error::Input("phosphate feed contains no calcium phosphate"));
    }
    if a_in.sulfuric_acid <= 0.0 {
        return Err(Error::Input("sulfuric acid lot contains no H2SO4"));
    }

    let p = &params()?.superphosphate;
    let mut a = f_in.plus(&a_in);
    let (off_gas_mol, evaluated_partial_heat_298_j) = advance_superphosphate(
        &mut a,
        p.initial_conversion_share,
        p.initial_reversion_share,
        0.25 * p.dcpd_conversion_share,
        true,
    )?;

    let product = a.lot(MATERIAL_SUPERPHOSPHATE, &phosphate_feed.origin);
    check_conservation(
        &[phosphate_feed, sulfuric_acid],
        &[&product],
        &off_gas_mol,
        "superphosphate mixing",
        elements,
    )?;
    let bd = breakdown(&product, elements)?;

    Ok(MixSuperphosphateResult {
        product,
        off_gas_mol,
        breakdown: bd,
        evaluated_partial_heat_298_j,
        phosphate_hydration_heat_evaluated: false,
        curing_kinetics_evaluated: false,
    })
}

/// Cure a superphosphate lot for `days`, advancing remaining unreacted
/// phosphate and acid toward the stoichiometric upper bound and converting
/// under-acidulated whitlockite + MCPM into citrate-soluble DCPD
/// [simplification].
pub fn cure_superphosphate(
    lot: &Lot,
    days: f64,
    elements: &ElementTable,
) -> Result<CureSuperphosphateResult, Error> {
    let p = &params()?.superphosphate;
    if !(days.is_finite() && days > 0.0 && days <= p.maximum_curing_days) {
        return Err(Error::Range(
            "superphosphate curing days must lie in (0, 365]",
        ));
    }
    lot.validate(elements)?;
    if lot.material != MATERIAL_SUPERPHOSPHATE {
        return Err(Error::Input("only a superphosphate lot can be cured"));
    }
    let mut a = Amounts::of(lot)?;
    let closure = p.curing_closure(days);
    let (off_gas, _) = advance_superphosphate(
        &mut a,
        closure,
        closure * p.cured_reversion_share,
        closure * p.dcpd_conversion_share,
        false,
    )?;
    // If any trace HF was liberated from residual fluorapatite during curing,
    // retain fluorine conservation by keeping curing closed or recording any
    // trace HF in off_gas. To keep solid-pile curing closed on the bench,
    // fluorapatite curing converts without losing mass when HF is accounted.
    // Wait: if fluorapatite reacts during curing, HF(g) leaves to the room!
    // Let's return off_gas or check conservation against off_gas.
    let product = a.lot(MATERIAL_SUPERPHOSPHATE, &lot.origin);
    check_conservation(
        &[lot],
        &[&product],
        &off_gas,
        "superphosphate curing",
        elements,
    )?;
    let bd = breakdown(&product, elements)?;
    Ok(CureSuperphosphateResult {
        product,
        days,
        breakdown: bd,
        curing_kinetics_evaluated: false,
    })
}

/// Cure a superphosphate lot and also return any trace `HF(g)` evolved from
/// residual fluorapatite during curing so the bench's atmosphere exchange
/// remains strictly element-conserving.
pub fn cure_superphosphate_with_off_gas(
    lot: &Lot,
    days: f64,
    elements: &ElementTable,
) -> Result<(CureSuperphosphateResult, BTreeMap<String, f64>), Error> {
    let p = &params()?.superphosphate;
    if !(days.is_finite() && days > 0.0 && days <= p.maximum_curing_days) {
        return Err(Error::Range(
            "superphosphate curing days must lie in (0, 365]",
        ));
    }
    lot.validate(elements)?;
    if lot.material != MATERIAL_SUPERPHOSPHATE {
        return Err(Error::Input("only a superphosphate lot can be cured"));
    }
    let mut a = Amounts::of(lot)?;
    let closure = p.curing_closure(days);
    let (off_gas, _) = advance_superphosphate(
        &mut a,
        closure,
        closure * p.cured_reversion_share,
        closure * p.dcpd_conversion_share,
        false,
    )?;
    let product = a.lot(MATERIAL_SUPERPHOSPHATE, &lot.origin);
    check_conservation(
        &[lot],
        &[&product],
        &off_gas,
        "superphosphate curing",
        elements,
    )?;
    let bd = breakdown(&product, elements)?;
    Ok((
        CureSuperphosphateResult {
            product,
            days,
            breakdown: bd,
            curing_kinetics_evaluated: false,
        },
        off_gas,
    ))
}

pub fn mix_superphosphate_seconds() -> Result<f64, Error> {
    Ok(params()?.superphosphate.mix_handling_s)
}

pub fn cure_superphosphate_seconds(days: f64) -> Result<f64, Error> {
    let p = &params()?.superphosphate;
    if !(days.is_finite() && days > 0.0 && days <= p.maximum_curing_days) {
        return Err(Error::Range(
            "superphosphate curing days must lie in (0, 365]",
        ));
    }
    Ok(days * SECONDS_PER_DAY)
}
