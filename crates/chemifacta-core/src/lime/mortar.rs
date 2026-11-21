//! CER1b-2: mixing a lime mortar, moulding specimens, curing them and
//! testing them (LIME1a 5.3-5.4).
//!
//! Curing. A specimen is sealed in its mould until it is demoulded, then
//! kept where it was placed: room air, a moist cabinet, sealed, or under
//! still water. In room air its free water leaves at once [simplification:
//! the drying rate is not modelled] and its calcium hydroxide carbonates
//! behind the front of the Oliveira series (`carbonation`), the share of
//! the zone behind the front from the specimen's shape and exposed faces;
//! Ca(OH)2 + CO2 -> CaCO3 + H2O, the CO2 from the room, the water to it.
//! In a moist cabinet, sealed or under still water no CO2 reaches it
//! [simplification: the water's dissolved carbon and its exchange with the
//! air are not counted; a moist cabinet's pores are taken as blocked].
//! Where liquid water reaches (in the mould, sealed or moist before it has
//! dried, under water always) its larnite hydrates (2 Ca2SiO4 + 4 H2O ->
//! 3CaO.2SiO2.3H2O + Ca(OH)2, a simplified C-S-H) with a provisional time
//! constant, and lime left unslaked slakes late and may crack it; under
//! water the water comes from the bath. A dried specimen does not take up
//! moisture again except under water [simplification]. Leaching and sea
//! water are not modelled. A broken specimen no longer changes.
//!
//! Everything depends only on the time in air and the time wet, so curing
//! in one step or several gives the same specimen.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, metallurgy::lot::Lot};

use super::{
    Amounts, Error, LimeState, MATERIAL_MORTAR, MATERIAL_SAND, MATERIAL_SLAKED_LIME,
    MATERIAL_WATER, SECONDS_PER_DAY, add, carbonation, check_elements, enthalpy_298,
    params::params,
    slake::{self, BinderForm},
    strength::{self, SpecimenKey, StrengthMode, StrengthReading},
};

/// What was weighed into a mortar (kg) and what its binder is.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Recipe {
    /// The binder's form; None before a binder or when binders of
    /// different forms were weighed in.
    pub binder_form: Option<BinderForm>,
    pub binder_lots: u32,
    pub binder_kg: f64,
    pub binder_solids_kg: f64,
    pub binder_free_water_kg: f64,
    /// Lime as quicklime (CaO of the binder's Ca(OH)2 and CaO).
    pub lime_cao_kg: f64,
    /// Larnite, gehlenite and their hydrate in the binder.
    pub hydraulic_kg: f64,
    /// CaO left unslaked in the binder.
    pub unslaked_kg: f64,
    /// The hottest burn among the binder's limes, K.
    pub burn_k: f64,
    pub sand_kg: f64,
    pub water_added_kg: f64,
}

impl Recipe {
    fn scaled(&self, k: f64) -> Self {
        Self {
            binder_kg: self.binder_kg * k,
            binder_solids_kg: self.binder_solids_kg * k,
            binder_free_water_kg: self.binder_free_water_kg * k,
            lime_cao_kg: self.lime_cao_kg * k,
            hydraulic_kg: self.hydraulic_kg * k,
            unslaked_kg: self.unslaked_kg * k,
            sand_kg: self.sand_kg * k,
            water_added_kg: self.water_added_kg * k,
            ..*self
        }
    }
}

/// A specimen's shape, m. All faces are exposed once demoulded, but a slab
/// is exposed on one or two faces (its edges are not counted).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    /// The standard tensile briquette (taken as a 1 x 1 x 3 in prism).
    Briquette,
    Prism {
        a_m: f64,
        b_m: f64,
        c_m: f64,
    },
    Cylinder {
        diameter_m: f64,
        height_m: f64,
    },
    Slab {
        thickness_m: f64,
        side_m: f64,
        faces: u8,
    },
}

impl Shape {
    fn dims(&self) -> Result<Vec<f64>, Error> {
        Ok(match *self {
            Self::Briquette => params()?.mortar.briquette_m.to_vec(),
            Self::Prism { a_m, b_m, c_m } => vec![a_m, b_m, c_m],
            Self::Cylinder {
                diameter_m,
                height_m,
            } => vec![diameter_m, height_m],
            Self::Slab {
                thickness_m,
                side_m,
                ..
            } => vec![thickness_m, side_m],
        })
    }

    pub fn validate(&self) -> Result<(), Error> {
        let m = &params()?.mortar;
        if self
            .dims()?
            .iter()
            .any(|x| !(x.is_finite() && *x >= m.minimum_dimension_m && *x <= m.maximum_dimension_m))
        {
            return Err(Error::Range("specimen size outside the bench's moulds"));
        }
        if let Self::Slab { faces, .. } = self
            && !(1..=2).contains(faces)
        {
            return Err(Error::Input("a slab is exposed on one or two faces"));
        }
        Ok(())
    }

    pub fn volume_m3(&self) -> Result<f64, Error> {
        Ok(match *self {
            Self::Cylinder {
                diameter_m,
                height_m,
            } => std::f64::consts::PI / 4.0 * diameter_m * diameter_m * height_m,
            Self::Slab {
                thickness_m,
                side_m,
                ..
            } => thickness_m * side_m * side_m,
            _ => self.dims()?.iter().product(),
        })
    }

    /// The deepest a front can go (the middle), m.
    pub fn max_depth_m(&self) -> Result<f64, Error> {
        Ok(match *self {
            Self::Slab {
                thickness_m, faces, ..
            } => thickness_m / f64::from(faces),
            _ => self.dims()?.iter().copied().fold(f64::INFINITY, f64::min) / 2.0,
        })
    }

    /// Twice the deepest front: a cylinder's diameter, mm.
    pub fn size_mm(&self) -> Result<f64, Error> {
        Ok(2000.0 * self.max_depth_m()?)
    }

    /// Share of the volume behind a front at depth `x_m`.
    pub fn share_behind(&self, x_m: f64) -> Result<f64, Error> {
        let x = x_m.max(0.0);
        let left = |d: f64| ((d - 2.0 * x) / d).max(0.0);
        Ok(match *self {
            Self::Cylinder {
                diameter_m,
                height_m,
            } => 1.0 - left(diameter_m).powi(2) * left(height_m),
            Self::Slab {
                thickness_m, faces, ..
            } => (f64::from(faces) * x / thickness_m).min(1.0),
            _ => 1.0 - self.dims()?.iter().map(|d| left(*d)).product::<f64>(),
        })
    }
}

/// Where a specimen is kept.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Curing {
    /// Room air (accepted inside the bands of the carbonation series).
    Air {
        temperature_k: f64,
        relative_humidity: f64,
        co2_fraction: f64,
    },
    Moist,
    Sealed,
    /// Under still water.
    Water,
}

impl Curing {
    /// The bench room's air.
    pub fn room() -> Result<Self, Error> {
        let r = &params()?.room;
        Ok(Self::Air {
            temperature_k: r.temperature_k,
            relative_humidity: r.relative_humidity,
            co2_fraction: r.co2_fraction,
        })
    }

    /// Air outside the bands of the carbonation series (another
    /// temperature or humidity, enriched or CO2-free air) is refused.
    pub fn validate(&self) -> Result<(), Error> {
        let r = &params()?.room;
        if let Self::Air {
            temperature_k,
            relative_humidity,
            co2_fraction,
        } = *self
            && !((temperature_k - r.temperature_k).abs() <= r.temperature_band_k
                && (relative_humidity - r.relative_humidity).abs() <= r.humidity_band
                && co2_fraction >= 0.5 * r.co2_fraction
                && co2_fraction <= r.co2_maximum_fraction)
        {
            return Err(Error::Range("curing conditions outside the hardening data"));
        }
        Ok(())
    }

    fn kind(&self) -> CuringKind {
        match self {
            Self::Air { .. } => CuringKind::Air,
            Self::Moist => CuringKind::Moist,
            Self::Sealed => CuringKind::Sealed,
            Self::Water => CuringKind::Water,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CuringKind {
    Mould,
    Air,
    Moist,
    Sealed,
    Water,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    pub kind: CuringKind,
    pub seconds: f64,
}

/// A moulded specimen (backend truth).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Specimen {
    /// The batch's recipe (its proportions are the specimen's).
    pub recipe: Recipe,
    pub shape: Shape,
    /// Bench clock at moulding, s.
    pub moulded_s: f64,
    /// Time in the mould, s.
    pub demould_s: f64,
    pub placement: Curing,
    /// Bench clock the specimen has been cured to, s.
    pub evaluated_s: f64,
    pub history: Vec<Segment>,
    pub air_s: f64,
    pub wet_s: f64,
    pub dried: bool,
    /// The specimen's share of the batch's binder solids, kg.
    pub binder_solids_kg: f64,
    pub larnite_start_mol: f64,
    pub lime_start_mol: f64,
    pub front_m: f64,
    pub carbonated_mol: f64,
    pub hydrated_mol: f64,
    pub late_slaked_mol: f64,
    pub cracked: bool,
    pub broken: bool,
}

fn plus(a: &Amounts, b: &Amounts) -> Amounts {
    Amounts {
        calcite: a.calcite + b.calcite,
        lime: a.lime + b.lime,
        portlandite: a.portlandite + b.portlandite,
        larnite: a.larnite + b.larnite,
        gehlenite: a.gehlenite + b.gehlenite,
        csh: a.csh + b.csh,
        quartz: a.quartz + b.quartz,
        clay_sio2: a.clay_sio2 + b.clay_sio2,
        clay_al2o3: a.clay_al2o3 + b.clay_al2o3,
        kaolinite: a.kaolinite + b.kaolinite,
        corundum: a.corundum + b.corundum,
        hematite: a.hematite + b.hematite,
        water: a.water + b.water,
    }
}

/// Weigh `part` (slaked lime, sand or water) into the mortar (a new one
/// when None). Quicklime is refused (slake it first).
pub fn add_to_mortar(
    mortar: Option<Lot>,
    part: &Lot,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    let a = Amounts::of(part)?;
    let kg = a.mass_kg(elements)?;
    if !(kg.is_finite() && kg > 0.0) {
        return Err(Error::Input("weigh something into the mortar"));
    }
    let (base, mut recipe) = match &mortar {
        None => (Amounts::default(), Recipe::default()),
        Some(m) => match &m.lime {
            Some(LimeState::Mortar(r)) => (Amounts::of(m)?, **r),
            _ => return Err(Error::Input("weigh into an unmoulded mortar")),
        },
    };
    match (part.material.as_str(), &part.lime) {
        (MATERIAL_SAND, None) => recipe.sand_kg += kg,
        (MATERIAL_WATER, None) => recipe.water_added_kg += kg,
        (MATERIAL_SLAKED_LIME, Some(LimeState::Slaked(s))) => {
            let m = a.masses(elements)?;
            let free_water = a.water * m.water_m;
            let form = slake::binder_form(part, elements)?;
            recipe.binder_form = match (recipe.binder_lots, recipe.binder_form) {
                (0, _) => Some(form),
                (_, Some(f)) if f == form => Some(f),
                _ => None,
            };
            recipe.binder_lots += 1;
            recipe.binder_kg += kg;
            recipe.binder_free_water_kg += free_water;
            recipe.binder_solids_kg += kg - free_water;
            recipe.lime_cao_kg += a.free_calcium() * m.lime_m;
            recipe.hydraulic_kg += a.hydraulic_kg(elements)?;
            recipe.unslaked_kg += a.lime * m.lime_m;
            recipe.burn_k = recipe.burn_k.max(s.burn_k);
        }
        (super::MATERIAL_QUICKLIME, _) => return Err(Error::Input("slake the lime first")),
        _ => return Err(Error::Input("not a mortar ingredient")),
    }
    let mut lot = Lot::new(MATERIAL_MORTAR, "lime-mortar", plus(&base, &a).components());
    lot.lime = Some(LimeState::Mortar(Box::new(recipe)));
    let mut merged = mortar.unwrap_or_else(|| Lot::new(MATERIAL_MORTAR, "lime-mortar", vec![]));
    merged.components.extend(part.components.iter().cloned());
    check_elements(&merged, &lot, &BTreeMap::new(), "mortar", elements)?;
    Ok(lot)
}

/// Mould `count` specimens of `shape` from the mortar at bench clock
/// `clock_s`, to be demoulded after `demould_s`. Returns the specimens and
/// what is left of the mortar (None when nothing).
pub fn mould(
    mortar: &Lot,
    shape: Shape,
    count: u32,
    demould_s: f64,
    clock_s: f64,
    elements: &ElementTable,
) -> Result<(Vec<Lot>, Option<Lot>), Error> {
    let p = params()?;
    let Some(LimeState::Mortar(recipe)) = &mortar.lime else {
        return Err(Error::Input("mould a fresh mortar"));
    };
    if recipe.binder_kg <= 0.0 {
        return Err(Error::Input("the mortar has no binder"));
    }
    shape.validate()?;
    if count == 0 || count > p.mortar.maximum_specimens {
        return Err(Error::Input(
            "number of specimens outside the bench's moulds",
        ));
    }
    if !(demould_s.is_finite() && demould_s >= 0.0 && clock_s.is_finite()) {
        return Err(Error::Input("demoulding time must be finite"));
    }
    let total = mortar.mass_kg(elements)?;
    let each = p.mortar.fresh_density_kg_per_m3 * shape.volume_m3()?;
    let needed = each * f64::from(count);
    if needed > total * (1.0 + 1e-12) {
        return Err(Error::Input("not enough mortar for the specimens"));
    }
    let mut rest = mortar.clone();
    let mut left = total;
    let mut specimens = Vec::new();
    for _ in 0..count {
        let (taken, remainder) = rest.split((each / left).min(1.0))?;
        rest = remainder;
        left -= each;
        let a = Amounts::of(&taken)?;
        let mut lot = Lot::new(MATERIAL_MORTAR, "lime-specimen", a.components());
        lot.lime = Some(LimeState::Specimen(Box::new(Specimen {
            recipe: **recipe,
            shape,
            moulded_s: clock_s,
            demould_s,
            placement: Curing::room()?,
            evaluated_s: clock_s,
            history: Vec::new(),
            air_s: 0.0,
            wet_s: 0.0,
            dried: false,
            binder_solids_kg: recipe.binder_solids_kg * each / total,
            larnite_start_mol: a.larnite,
            lime_start_mol: a.lime,
            front_m: 0.0,
            carbonated_mol: 0.0,
            hydrated_mol: 0.0,
            late_slaked_mol: 0.0,
            cracked: false,
            broken: false,
        })));
        specimens.push(lot);
    }
    let rest_kg = (total - needed).max(0.0);
    let rest = if rest_kg > 1e-12 * total {
        let mut r = Lot::new(
            MATERIAL_MORTAR,
            "lime-mortar",
            Amounts::of(&rest)?.components(),
        );
        r.lime = Some(LimeState::Mortar(Box::new(recipe.scaled(rest_kg / total))));
        Some(r)
    } else {
        None
    };
    Ok((specimens, rest))
}

/// Place a specimen (it stays in its mould until demoulded).
pub fn place(lot: &Lot, curing: Curing) -> Result<Lot, Error> {
    curing.validate()?;
    let mut out = lot.clone();
    match &mut out.lime {
        Some(LimeState::Specimen(s)) if !s.broken => s.placement = curing,
        Some(LimeState::Specimen(_)) => {
            return Err(Error::Input("the specimen is already broken"));
        }
        _ => return Err(Error::Input("not a specimen")),
    }
    Ok(out)
}

/// What curing exchanged and what it evaluated (backend truth).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Aging {
    pub co2_from_room_mol: f64,
    pub water_to_room_mol: f64,
    pub water_from_bath_mol: f64,
    pub carbonated_mol: f64,
    pub hydrated_mol: f64,
    pub late_slaked_mol: f64,
    /// Carbonation and late slaking at 298.15 K, J.
    pub heat_298_j: f64,
    /// Always false: the heat of forming C-S-H.
    pub hydration_heat_evaluated: bool,
}

impl Aging {
    /// Elements the bench gained (+) from or gave (-) to the room and bath.
    pub fn exchange_mol(&self) -> BTreeMap<String, f64> {
        let mut out = BTreeMap::new();
        let water = self.water_from_bath_mol - self.water_to_room_mol;
        if self.co2_from_room_mol != 0.0 {
            add(&mut out, "C", self.co2_from_room_mol);
        }
        if self.co2_from_room_mol != 0.0 || water != 0.0 {
            add(&mut out, "O", 2.0 * self.co2_from_room_mol + water);
        }
        if water != 0.0 {
            add(&mut out, "H", 2.0 * water);
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.co2_from_room_mol == 0.0
            && self.water_to_room_mol == 0.0
            && self.water_from_bath_mol == 0.0
            && self.hydrated_mol == 0.0
            && self.late_slaked_mol == 0.0
    }
}

/// Cure a specimen up to bench clock `to_s` where it is kept. Other lots
/// come back unchanged.
pub fn cure_to(lot: &Lot, to_s: f64, elements: &ElementTable) -> Result<(Lot, Aging), Error> {
    let mut aging = Aging::default();
    let Some(LimeState::Specimen(spec)) = &lot.lime else {
        return Ok((lot.clone(), aging));
    };
    if !to_s.is_finite() || to_s < spec.evaluated_s {
        return Err(Error::Input("curing cannot go back in time"));
    }
    let mut s = (**spec).clone();
    let mut a = Amounts::of(lot)?;
    if s.broken {
        s.evaluated_s = to_s;
        let mut out = lot.clone();
        out.lime = Some(LimeState::Specimen(Box::new(s)));
        return Ok((out, aging));
    }
    let p = params()?;
    let m = a.masses(elements)?;
    let h = enthalpy_298()?;
    let demould_at = s.moulded_s + s.demould_s;
    let mut intervals = Vec::new();
    if s.evaluated_s < demould_at {
        intervals.push((CuringKind::Mould, demould_at.min(to_s) - s.evaluated_s));
    }
    if to_s > demould_at {
        intervals.push((s.placement.kind(), to_s - demould_at.max(s.evaluated_s)));
    }
    let tau_slake = p.slaking.time_constant_s(s.recipe.burn_k);
    for (kind, dt) in intervals {
        if dt <= 0.0 {
            continue;
        }
        match s.history.last_mut() {
            Some(last) if last.kind == kind => last.seconds += dt,
            _ => s.history.push(Segment { kind, seconds: dt }),
        }
        if kind == CuringKind::Air && !s.dried {
            aging.water_to_room_mol += a.water;
            a.water = 0.0;
            s.dried = true;
        }
        let bath = kind == CuringKind::Water;
        let wet = bath || (!s.dried && kind != CuringKind::Air);
        if wet {
            s.wet_s += dt;
            // Lime left unslaked slakes late.
            let left = s.lime_start_mol * (-s.wet_s / tau_slake).exp();
            let mut n = (a.lime - left).max(0.0);
            if !bath {
                n = n.min(a.water);
            }
            let from_bath = (n - a.water).max(0.0);
            aging.water_from_bath_mol += from_bath;
            a.water += from_bath;
            a.lime -= n;
            a.water -= n;
            a.portlandite += n;
            s.late_slaked_mol += n;
            aging.late_slaked_mol += n;
            aging.heat_298_j += n * h.slaking();
            // Larnite hydrates.
            let target = s.larnite_start_mol * slake::hydrated_share(s.wet_s)? - s.hydrated_mol;
            let mut k = target.max(0.0).min(a.larnite);
            if !bath {
                k = k.min(a.water / 2.0);
            }
            let from_bath = (2.0 * k - a.water).max(0.0);
            aging.water_from_bath_mol += from_bath;
            a.water += from_bath;
            a.larnite -= k;
            a.water -= 2.0 * k;
            a.csh += k / 2.0;
            a.portlandite += k / 2.0;
            s.hydrated_mol += k;
            aging.hydrated_mol += k;
        }
        if kind == CuringKind::Air {
            s.air_s += dt;
            let (depth_mm, _) =
                carbonation::front_mm(s.air_s / SECONDS_PER_DAY, s.shape.size_mm()?)?;
            s.front_m = (depth_mm / 1000.0).min(s.shape.max_depth_m()?);
            let share = carbonation::carbonation()?.carbonated_share_behind_front
                * s.shape.share_behind(s.front_m)?;
            let target = share * (a.portlandite + s.carbonated_mol);
            let n = (target - s.carbonated_mol).max(0.0).min(a.portlandite);
            a.portlandite -= n;
            a.calcite += n;
            s.carbonated_mol += n;
            aging.co2_from_room_mol += n;
            aging.water_to_room_mol += n;
            aging.carbonated_mol += n;
            aging.heat_298_j += n * h.carbonation();
        }
        if s.binder_solids_kg > 0.0
            && s.late_slaked_mol * m.lime_m / s.binder_solids_kg > p.hydration.crack_slaked_share
        {
            s.cracked = true;
        }
    }
    s.evaluated_s = to_s;
    let mut out = Lot::new(&lot.material, &lot.origin, a.components());
    out.lime = Some(LimeState::Specimen(Box::new(s)));
    // Elements: before + exchange = after.
    let mut gone = BTreeMap::new();
    for (e, n) in aging.exchange_mol() {
        add(&mut gone, &e, -n);
    }
    check_elements(lot, &out, &gone, "curing", elements)?;
    Ok((out, aging))
}

/// What can be seen of a specimen without breaking it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecimenView {
    /// Holds its shape and resists the thumbnail (hydrated enough, or a
    /// carbonated rim).
    pub firm: bool,
    pub cracked: bool,
    pub in_mould: bool,
    pub under_water: bool,
    pub dry: bool,
    pub broken: bool,
}

fn specimen(lot: &Lot) -> Result<&Specimen, Error> {
    match &lot.lime {
        Some(LimeState::Specimen(s)) => Ok(s),
        _ => Err(Error::Input("not a specimen")),
    }
}

pub fn view(lot: &Lot, elements: &ElementTable) -> Result<SpecimenView, Error> {
    let s = specimen(lot)?;
    let p = params()?;
    let m = Amounts::of(lot)?.masses(elements)?;
    let hydrated_share = if s.binder_solids_kg > 0.0 {
        s.hydrated_mol * m.larnite_m / s.binder_solids_kg
    } else {
        0.0
    };
    Ok(SpecimenView {
        firm: hydrated_share >= p.hydration.firm_hydrated_share
            || s.front_m >= p.hydration.firm_front_m,
        cracked: s.cracked,
        in_mould: s.evaluated_s < s.moulded_s + s.demould_s,
        under_water: s.placement == Curing::Water && s.evaluated_s >= s.moulded_s + s.demould_s,
        dry: s.dried,
        broken: s.broken,
    })
}

/// What a strength test gives: the reading (or why there is none) and the
/// front seen with the indicator on the broken face (None outside the
/// carbonation series).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TestResult {
    pub mode: StrengthMode,
    pub reading: StrengthReading,
    pub front_mm: Option<f64>,
    pub age_days: f64,
}

/// Break a specimen in tension or compression at bench clock `clock_s`.
pub fn test(
    lot: &Lot,
    mode: StrengthMode,
    clock_s: f64,
    elements: &ElementTable,
) -> Result<(Lot, TestResult), Error> {
    let s = specimen(lot)?;
    if s.broken {
        return Err(Error::Input("the specimen is already broken"));
    }
    if clock_s < s.moulded_s + s.demould_s {
        return Err(Error::Input("the specimen is still in its mould"));
    }
    let age_days = (clock_s - s.moulded_s) / SECONDS_PER_DAY;
    let air_only = s
        .history
        .iter()
        .all(|g| matches!(g.kind, CuringKind::Mould | CuringKind::Air));
    let r = &s.recipe;
    let solids = r.binder_solids_kg;
    let key = SpecimenKey {
        mode,
        briquette: s.shape == Shape::Briquette,
        binder_form: r.binder_form,
        lime_cao_kg: r.lime_cao_kg,
        binder_kg: r.binder_kg,
        binder_solids_kg: solids,
        binder_free_water_kg: r.binder_free_water_kg,
        sand_kg: r.sand_kg,
        water_added_kg: r.water_added_kg,
        hydraulic_share: if solids > 0.0 {
            r.hydraulic_kg / solids
        } else {
            0.0
        },
        unslaked_share: if solids > 0.0 {
            r.unslaked_kg / solids
        } else {
            0.0
        },
        cracked: s.cracked,
        air_only,
        mould_hours: s.demould_s / 3600.0,
        age_days,
    };
    let reading = strength::read(&key)?;
    let (_, within) = carbonation::front_mm(s.air_s / SECONDS_PER_DAY, s.shape.size_mm()?)?;
    let front_mm = (air_only && within).then_some(1000.0 * s.front_m);
    let _ = elements;
    let mut out = lot.clone();
    if let Some(LimeState::Specimen(x)) = &mut out.lime {
        x.broken = true;
    }
    Ok((
        out,
        TestResult {
            mode,
            reading,
            front_mm,
            age_days,
        },
    ))
}

pub fn mould_seconds() -> Result<f64, Error> {
    Ok(params()?.mortar.mould_s)
}

pub fn cure_seconds(days: f64) -> Result<f64, Error> {
    if !(days.is_finite() && days >= 0.0) {
        return Err(Error::Input("curing days must be finite"));
    }
    Ok(days * SECONDS_PER_DAY)
}

pub fn observe_seconds() -> Result<f64, Error> {
    Ok(params()?.mortar.observe_s)
}

pub fn test_seconds() -> Result<f64, Error> {
    Ok(params()?.mortar.test_s)
}
