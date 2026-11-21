//! CER1b-2: burning limestone in a crucible furnace (LIME1a 5.1-5.2).
//!
//! Decomposition: CaCO3 -> CaO + CO2. The equilibrium CO2 pressure of
//! calcite comes from USGS B2131 (calcite, lime, CO2). The gas over the
//! charge can carry away at most what the equilibrium allows: in the
//! furnace air (the MET1b-1 provisional flow F, with the room's CO2 y_in)
//! the hold can release at most F t (y_eq - y_in) / (1 - y_eq); where y_eq
//! reaches 1 bar the charge's own CO2 leaves and the whole charge may
//! decompose; under a lid nothing decomposes below that temperature. Above
//! the last printed calcite row (1200 K, where the pressure is already
//! about 1.74 bar) the charge may decompose wholly (MET1b-1's rule). The
//! result is this bound: the rate in a lump (heat and gas transfer) is not
//! evaluated and no series of weight loss is used [simplification,
//! `kinetics_evaluated = false`].
//!
//! Clay: kaolinite gives off its water above a provisional temperature and
//! stays as the oxides of a dehydrated clay. Hydraulic phases: from 850 C,
//! gehlenite (Ca2Al2SiO7) takes the clay's alumina and larnite (Ca2SiO4)
//! the remaining silica, each a provisional share of its stoichiometric
//! bound (the Ca, Si and Al given to one phase are not used again).
//! A charge with silica or clay is refused above 1200 C. Overburning:
//! the burn (hottest temperature) travels with the lime and slows its
//! slaking; no CaO is removed at any temperature.
//!
//! Heat: the reactions at 298.15 K (USGS B2131; the dehydrated clay counted
//! as corundum and quartz) and the off-gas from 298.15 K to the furnace are
//! evaluated; heating the solids and the furnace is not.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    element::ElementTable,
    metallurgy::{lot::Lot, thermo::Species},
};

use super::{
    Amounts, Error, Level, LimeState, MATERIAL_QUICKLIME, REFERENCE_K, check_elements,
    element_mol_of, enthalpy_298, level, params::params, thermo,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ventilation {
    /// An open crucible in the furnace air.
    FurnaceAir,
    /// A lidded crucible: the charge's own CO2 over it (1 bar).
    Covered,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CalcineSettings {
    pub temperature_k: f64,
    pub hold_s: f64,
    pub ventilation: Ventilation,
}

/// The burn a lime carries.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Burn {
    /// The hottest burn, K.
    pub temperature_k: f64,
    /// The holds of its burns together, s.
    pub hold_s: f64,
    /// The calcite of the stone before its first burn, mol (0 when the lime
    /// was bought burnt).
    pub stone_calcite_mol: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HydraulicPhases {
    /// Share of the bound formed (provisional).
    pub formed_share: f64,
    pub gehlenite_bound_mol: f64,
    pub larnite_bound_mol: f64,
    pub gehlenite_mol: f64,
    pub larnite_mol: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CalcineHeat {
    /// Calcite and kaolinite decomposition at 298.15 K.
    pub decomposition_298_j: f64,
    /// Larnite and gehlenite from the oxides at 298.15 K.
    pub phase_formation_298_j: f64,
    /// CO2 and steam from 298.15 K to the furnace temperature.
    pub off_gas_sensible_j: f64,
    pub evaluated_j: f64,
    /// Always false: heating the charge, the crucible and the furnace.
    pub solids_heat_evaluated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalcineResult {
    pub product: Lot,
    /// Gas that left the crucible, mol, by formula (CO2, H2O).
    pub off_gas_mol: BTreeMap<String, f64>,
    /// Calcite's equilibrium CO2 pressure, bar (None above its rows).
    pub equilibrium_co2_bar: Option<f64>,
    pub decomposition_bound_mol: f64,
    pub decomposed_mol: f64,
    pub hydraulic: HydraulicPhases,
    pub heat: CalcineHeat,
    /// Always false: the decomposition is the bound, not a rate.
    pub kinetics_evaluated: bool,
}

/// Calcite's equilibrium CO2 pressure at `kelvin`, bar (USGS B2131); None
/// above the last printed calcite row.
pub fn equilibrium_co2_bar(kelvin: f64) -> Result<Option<f64>, Error> {
    let t = thermo()?;
    if kelvin > t.range(Species::Calcite).1 {
        return Ok(None);
    }
    let dg = t.at(Species::Lime, kelvin)?.gibbs_j_per_mol(kelvin)
        + t.at(Species::CarbonDioxide, kelvin)?
            .gibbs_j_per_mol(kelvin)
        - t.at(Species::Calcite, kelvin)?.gibbs_j_per_mol(kelvin);
    Ok(Some((-dg / (crate::metallurgy::thermo::R * kelvin)).exp()))
}

/// The temperature at which calcite's CO2 pressure is `bar`, K (bisection
/// on the USGS rows).
pub fn decomposition_k(bar: f64) -> Result<f64, Error> {
    let t = thermo()?;
    let (mut lo, mut hi) = (500.0, t.range(Species::Calcite).1);
    let p = |k: f64| -> Result<f64, Error> { Ok(equilibrium_co2_bar(k)?.unwrap_or(f64::INFINITY)) };
    if !(p(lo)? < bar && p(hi)? > bar) {
        return Err(Error::Range("pressure outside the calcite rows"));
    }
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if p(mid)? < bar {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(0.5 * (lo + hi))
}

/// Burn a dry charge (limestone, clayey limestone, a survey sample or a
/// lime) at a set furnace temperature for a hold. Refused outside the
/// thermochemistry range, for a siliceous charge above the hydraulic-phase
/// data, and for components the model does not hold.
pub fn calcine(
    charge: &Lot,
    settings: CalcineSettings,
    elements: &ElementTable,
) -> Result<CalcineResult, Error> {
    let p = params()?;
    let t = settings.temperature_k;
    if !(t.is_finite() && settings.hold_s.is_finite() && settings.hold_s >= 0.0) {
        return Err(Error::Input("furnace temperature and hold must be finite"));
    }
    if t <= REFERENCE_K || t > p.calcine.maximum_k {
        return Err(Error::Range(
            "furnace temperature outside the lime thermochemistry range",
        ));
    }
    charge.validate(elements)?;
    let before = Amounts::of(charge)?;
    if before.portlandite + before.water + before.csh > 0.0 {
        return Err(Error::Input("burn a dry, unslaked charge"));
    }
    let siliceous = before.quartz + before.clay_sio2 + before.kaolinite > 0.0;
    if siliceous && t > p.hydraulic.maximum_k {
        return Err(Error::Range(
            "a siliceous charge above the hydraulic-phase data",
        ));
    }
    let mut a = before;
    // Decomposition bound.
    let y_eq = equilibrium_co2_bar(t)?;
    let bound = match y_eq {
        None => a.calcite,
        Some(y) if y >= 1.0 => a.calcite,
        Some(y) => match settings.ventilation {
            Ventilation::Covered => 0.0,
            Ventilation::FurnaceAir => {
                let y_in = p.room.co2_fraction;
                if y > y_in {
                    p.calcine.furnace_air_mol_per_s * settings.hold_s * (y - y_in) / (1.0 - y)
                } else {
                    0.0
                }
            }
        },
    };
    let decomposed = a.calcite.min(bound);
    a.calcite -= decomposed;
    a.lime += decomposed;
    // Clay.
    let dehydrated = if t >= p.calcine.clay_dehydroxylation_k {
        a.kaolinite
    } else {
        0.0
    };
    a.kaolinite -= dehydrated;
    a.clay_al2o3 += dehydrated;
    a.clay_sio2 += 2.0 * dehydrated;
    // Hydraulic phases inside their stoichiometric bounds.
    let share = p.hydraulic.share(t, settings.hold_s);
    let take_silica = |a: &mut Amounts, n: f64| {
        let from_clay = a.clay_sio2.min(n);
        a.clay_sio2 -= from_clay;
        a.quartz = (a.quartz - (n - from_clay)).max(0.0);
    };
    let silica = |a: &Amounts| a.clay_sio2 + a.quartz;
    let gehlenite_bound = (a.lime / 2.0).min(a.clay_al2o3).min(silica(&a));
    let gehlenite = share * gehlenite_bound;
    a.lime -= 2.0 * gehlenite;
    a.clay_al2o3 -= gehlenite;
    take_silica(&mut a, gehlenite);
    a.gehlenite += gehlenite;
    let larnite_bound = (a.lime / 2.0).min(silica(&a));
    let larnite = share * larnite_bound;
    a.lime -= 2.0 * larnite;
    take_silica(&mut a, larnite);
    a.larnite += larnite;
    // Product.
    let mut off_gas_mol = BTreeMap::new();
    if decomposed > 0.0 {
        off_gas_mol.insert("CO2".to_owned(), decomposed);
    }
    if dehydrated > 0.0 {
        off_gas_mol.insert("H2O".to_owned(), 2.0 * dehydrated);
    }
    let prior = match &charge.lime {
        Some(LimeState::Burnt(b)) => Some(*b),
        _ => None,
    };
    let burn = Burn {
        temperature_k: prior.map_or(t, |b| b.temperature_k.max(t)),
        hold_s: prior.map_or(0.0, |b| b.hold_s) + settings.hold_s,
        stone_calcite_mol: match prior {
            Some(b) => b.stone_calcite_mol,
            None => before.calcite,
        },
    };
    let material = if a.lime + a.larnite + a.gehlenite > 0.0 {
        MATERIAL_QUICKLIME
    } else {
        charge.material.as_str()
    };
    let mut product = Lot::new(material, &charge.origin, a.components());
    product.lime = Some(LimeState::Burnt(burn));
    // Heat at 298.15 K, reaction by reaction ...
    let h = enthalpy_298()?;
    let d_calcite = h.lime + h.carbon_dioxide - h.calcite;
    let d_kaolinite = h.corundum + 2.0 * h.quartz + 2.0 * h.steam - h.kaolinite;
    let d_larnite = h.larnite - 2.0 * h.lime - h.quartz;
    let d_gehlenite = h.gehlenite - 2.0 * h.lime - h.corundum - h.quartz;
    let decomposition_298_j = decomposed * d_calcite + dehydrated * d_kaolinite;
    let phase_formation_298_j = larnite * d_larnite + gehlenite * d_gehlenite;
    // ... checked against the species totals of the two sides.
    let h_in = h.of(&before);
    let h_out = h.of(&a) + decomposed * h.carbon_dioxide + 2.0 * dehydrated * h.steam;
    let sum = decomposition_298_j + phase_formation_298_j;
    if (h_out - h_in - sum).abs() > 1e-9 * h_in.abs().max(h_out.abs()).max(1.0) {
        return Err(Error::Balance("lime burn heat".into()));
    }
    let th = thermo()?;
    let sensible = |s: Species| -> Result<f64, Error> {
        Ok(th.at(s, t)?.enthalpy_j_per_mol - th.at(s, REFERENCE_K)?.enthalpy_j_per_mol)
    };
    let off_gas_sensible_j = decomposed * sensible(Species::CarbonDioxide)?
        + 2.0 * dehydrated * sensible(Species::Steam)?;
    let heat = CalcineHeat {
        decomposition_298_j,
        phase_formation_298_j,
        off_gas_sensible_j,
        evaluated_j: sum + off_gas_sensible_j,
        solids_heat_evaluated: false,
    };
    // Elements: charge = product + off-gas.
    let gone = element_mol_of(&off_gas_mol, elements)?;
    check_elements(charge, &product, &gone, "lime burn", elements)?;
    Ok(CalcineResult {
        product,
        off_gas_mol,
        equilibrium_co2_bar: y_eq,
        decomposition_bound_mol: bound,
        decomposed_mol: decomposed,
        hydraulic: HydraulicPhases {
            formed_share: share,
            gehlenite_bound_mol: gehlenite_bound,
            larnite_bound_mol: larnite_bound,
            gehlenite_mol: gehlenite,
            larnite_mol: larnite,
        },
        heat,
        kinetics_evaluated: false,
    })
}

/// What can be seen of a burnt lot: how much of the stone is unburnt (the
/// core of the lumps; the stone's calcite left). None for other lots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BurntView {
    pub unburnt: Option<Level>,
}

pub fn burnt_view(lot: &Lot) -> Result<Option<BurntView>, Error> {
    let Some(LimeState::Burnt(b)) = &lot.lime else {
        return Ok(None);
    };
    let a = Amounts::of(lot)?;
    let s = &params()?.slaking;
    let unburnt = (b.stone_calcite_mol > 0.0)
        .then(|| level(a.calcite / b.stone_calcite_mol, s.many_above, s.none_below));
    Ok(Some(BurntView { unburnt }))
}

/// Time a burn needs: bringing the furnace up, the hold and cooling, s.
pub fn calcine_seconds(hold_s: f64) -> Result<f64, Error> {
    let c = &params()?.calcine;
    Ok(c.heat_up_s + hold_s.max(0.0) + c.cooling_s)
}
