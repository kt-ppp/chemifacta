//! CER1b-2: slaking (LIME1a 2, 5.3). CaO + H2O(l) -> Ca(OH)2, the heat at
//! 298.15 K from USGS B2131 (-65.2 kJ/mol). The free lime slakes as
//! 1 - exp(-t / tau) with a provisional tau that grows with the burn
//! (overburnt lime slakes slowly), limited by the water. Dicalcium silicate
//! takes up water as in curing (slowly). The temperature of the mix is not
//! evaluated (no cleared heat capacity of liquid water in the ledger), so
//! no water boils off [simplification].

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, metallurgy::lot::Lot};

use super::{
    Amounts, Error, Level, LimeState, MATERIAL_SLAKED_LIME, MATERIAL_WATER, SECONDS_PER_DAY,
    check_elements, enthalpy_298, level, params::params,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SlakeSettings {
    pub wait_s: f64,
}

/// The slaking a slaked lime carries.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Slaked {
    /// The burn of its quicklime, K.
    pub burn_k: f64,
    /// Free lime before slaking, mol (0 for a bought hydrate).
    pub lime_before_mol: f64,
    pub wait_s: f64,
    /// Heat of the slaking at 298.15 K, J (negative: given off).
    pub heat_298_j: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlakeResult {
    pub product: Lot,
    pub slaked_mol: f64,
    pub unslaked_mol: f64,
    pub larnite_hydrated_mol: f64,
    pub time_constant_s: f64,
    /// CaO + H2O(l) -> Ca(OH)2 at 298.15 K, J.
    pub heat_298_j: f64,
    /// Always false: the heat of forming C-S-H (no source value).
    pub hydrate_heat_evaluated: bool,
    /// Always false: the temperature of the mix.
    pub temperature_evaluated: bool,
}

/// A dry hydrate, a damp powder or a putty, from its free water.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinderForm {
    Dry,
    Damp,
    Putty,
}

pub fn binder_form(lot: &Lot, elements: &ElementTable) -> Result<BinderForm, Error> {
    let a = Amounts::of(lot)?;
    let m = a.masses(elements)?;
    let total = a.mass_kg(elements)?;
    let share = if total > 0.0 {
        a.water * m.water_m / total
    } else {
        0.0
    };
    let s = &params()?.slaking;
    Ok(if share >= s.putty_from {
        BinderForm::Putty
    } else if share < s.dry_below {
        BinderForm::Dry
    } else {
        BinderForm::Damp
    })
}

/// The burn a lime lot carries, K (refused for other lots).
pub fn burn_k(lot: &Lot) -> Result<f64, Error> {
    match &lot.lime {
        Some(LimeState::Burnt(b)) => Ok(b.temperature_k),
        Some(LimeState::Slaked(s)) => Ok(s.burn_k),
        _ => Err(Error::Input("not a burnt lime")),
    }
}

/// Larnite hydrated after `wet_s` with liquid water (the share of the
/// amount present at the start), provisional time constant.
pub fn hydrated_share(wet_s: f64) -> Result<f64, Error> {
    let tau = params()?.hydration.time_constant_days * SECONDS_PER_DAY;
    Ok(1.0 - (-wet_s.max(0.0) / tau).exp())
}

/// Slake a burnt lime (or slake a slaked lime further) with water for a
/// wait.
pub fn slake(
    lime: &Lot,
    water: &Lot,
    settings: SlakeSettings,
    elements: &ElementTable,
) -> Result<SlakeResult, Error> {
    let p = params()?;
    if !(settings.wait_s.is_finite() && settings.wait_s >= 0.0) {
        return Err(Error::Input("slaking wait must be finite"));
    }
    if water.material != MATERIAL_WATER {
        return Err(Error::Input("slake with water"));
    }
    let burn = burn_k(lime)?;
    let w = Amounts::of(water)?;
    let mut a = Amounts::of(lime)?;
    if a.lime <= 0.0 {
        return Err(Error::Input("no free lime to slake"));
    }
    let lime_before = match &lime.lime {
        Some(LimeState::Slaked(s)) if s.lime_before_mol > 0.0 => s.lime_before_mol,
        _ => a.lime,
    };
    a.water += w.water;
    let tau = p.slaking.time_constant_s(burn);
    let slaked = (a.lime * (1.0 - (-settings.wait_s / tau).exp())).min(a.water);
    a.lime -= slaked;
    a.water -= slaked;
    a.portlandite += slaked;
    // 2 Ca2SiO4 + 4 H2O -> 3CaO.2SiO2.3H2O + Ca(OH)2, per mol larnite.
    let hydrated = (a.larnite * hydrated_share(settings.wait_s)?).min(a.water / 2.0);
    a.larnite -= hydrated;
    a.water -= 2.0 * hydrated;
    a.csh += hydrated / 2.0;
    a.portlandite += hydrated / 2.0;
    let heat_298_j = slaked * enthalpy_298()?.slaking();
    let mut product = Lot::new(MATERIAL_SLAKED_LIME, &lime.origin, a.components());
    let prior_wait = match &lime.lime {
        Some(LimeState::Slaked(s)) => s.wait_s,
        _ => 0.0,
    };
    let prior_heat = match &lime.lime {
        Some(LimeState::Slaked(s)) => s.heat_298_j,
        _ => 0.0,
    };
    product.lime = Some(LimeState::Slaked(Slaked {
        burn_k: burn,
        lime_before_mol: lime_before,
        wait_s: prior_wait + settings.wait_s,
        heat_298_j: prior_heat + heat_298_j,
    }));
    let mut merged = lime.clone();
    merged.components.extend(water.components.iter().cloned());
    check_elements(&merged, &product, &Default::default(), "slaking", elements)?;
    Ok(SlakeResult {
        product,
        slaked_mol: slaked,
        unslaked_mol: a.lime,
        larnite_hydrated_mol: hydrated,
        time_constant_s: tau,
        heat_298_j,
        hydrate_heat_evaluated: false,
        temperature_evaluated: false,
    })
}

/// What can be seen of a slaked lime: unslaked lumps (the share of its
/// lime left), putty or powder, whether it gave off heat. The unburnt core
/// of the stone (calcite) also stays as grit; it is in `grit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlakedView {
    pub unslaked: Level,
    pub grit: bool,
    pub form: BinderForm,
    pub heated: bool,
}

pub fn slaked_view(lot: &Lot, elements: &ElementTable) -> Result<Option<SlakedView>, Error> {
    let Some(LimeState::Slaked(s)) = &lot.lime else {
        return Ok(None);
    };
    let a = Amounts::of(lot)?;
    let p = &params()?.slaking;
    let unslaked = if s.lime_before_mol > 0.0 {
        level(a.lime / s.lime_before_mol, p.many_above, p.none_below)
    } else if a.lime > 0.0 {
        Level::Few
    } else {
        Level::None
    };
    Ok(Some(SlakedView {
        unslaked,
        grit: a.calcite > 0.0,
        form: binder_form(lot, elements)?,
        heated: s.heat_298_j < 0.0,
    }))
}

/// Time a slaking needs: measuring the water and stirring, then the wait.
pub fn slake_seconds(wait_s: f64) -> Result<f64, Error> {
    Ok(params()?.slaking.handling_s + wait_s.max(0.0))
}
