//! Sugar house operations of FERM2-2 (everything but the bone-black bed, which is in
//! [`super::bed`]): melting, lime defecation, carbonatation, evaporation, crystallisation and
//! drying. Each takes the lots it works on and returns a [`Run`] whose elements are balanced.

use serde::{Deserialize, Serialize};

use super::{
    CA_LACTATE, CA_OXALATE, CA_SULFITE, CACO3, CAOH2, CASO4, CO2, COAG_COLOUR, COAG_ORGANIC,
    COLOUR, CRYSTALS_MATERIAL, FERM1_ASH, FERM1_REMAINDER, FRUCTOSE, Fed, FoodError, GLUCOSE,
    H3PO4, LIME_MATERIAL, LIQUOR_MATERIAL, ORGANIC, OXALIC, Parts, Role, Run, SCUM_MATERIAL, SO2,
    SO2_AQ, SUCROSE, Tables, VAPOUR_MATERIAL, WATER, WHITLOCKITE, finish, require,
};
use crate::{organic::OrganicLot, species::Phase};

const KELVIN: f64 = 273.15;

// ------------------------------------------------------------------ Readings of a liquor

/// Labels of the dissolved organic non-sugars.
pub const ORGANIC_LABELS: [&str; 2] = [ORGANIC, FERM1_REMAINDER];

/// Mass of the dissolved organic non-sugars, kg.
pub fn organic_kg(p: &Parts) -> f64 {
    ORGANIC_LABELS.iter().map(|l| p.unid_mass(l)).sum()
}

/// Mass of everything in solution except the water, kg: the species in the aqueous phase and
/// the dissolved lumps.
pub fn dissolved_kg(p: &Parts, t: &Tables) -> Result<f64, FoodError> {
    let mut kg = 0.0;
    for (rec, phase, mol) in p.entries() {
        if phase == Phase::Aqueous {
            kg += mol * t.molar(&rec)?;
        }
    }
    kg += organic_kg(p)
        + p.unid_mass(COLOUR)
        + p.unid_mass(FERM1_ASH)
        + p.unid_mass(super::SULPHIDE_COLOUR)
        + p.unid_mass(super::IRON_COLOUR);
    Ok(kg)
}

pub fn water_kg(p: &Parts, t: &Tables) -> f64 {
    p.kg(WATER, t)
}

/// Brix: dissolved solids over dissolved solids and water.
pub fn brix(p: &Parts, t: &Tables) -> Result<f64, FoodError> {
    let d = dissolved_kg(p, t)?;
    let w = water_kg(p, t);
    require(d + w > 0.0, "empty_lot")?;
    Ok(d / (d + w))
}

/// Mass fraction of sucrose in a saturated solution of the pure sugar at `temperature_k`.
pub fn saturation_fraction(temperature_k: f64, t: &Tables) -> f64 {
    let c = &t.settings.crystal;
    let deg = temperature_k - KELVIN;
    (c.solubility_a + c.solubility_b * deg + c.solubility_c * deg * deg) / 100.0
}

/// Kilograms of sucrose that a kilogram of water holds when saturated, pure.
pub fn saturation_per_water(temperature_k: f64, t: &Tables) -> f64 {
    let f = saturation_fraction(temperature_k, t);
    f / (1.0 - f)
}

/// Equivalents of free acid in a liquor, mol: phosphoric 3, oxalic 2, sulphurous 2.
pub fn free_acid_eq(p: &Parts) -> f64 {
    3.0 * p.mol_in(H3PO4, Phase::Aqueous)
        + 2.0 * p.mol_in(OXALIC, Phase::Aqueous)
        + 2.0 * p.mol_in(SO2_AQ, Phase::Aqueous)
}

/// Heat of evaporating a kilogram of water at `temperature_k`, kJ.
pub fn latent_kj_per_kg(temperature_k: f64, t: &Tables) -> f64 {
    let e = &t.settings.evaporation;
    e.latent_kj_per_kg_273 - e.latent_kj_per_kg_per_k * (temperature_k - KELVIN)
}

// ------------------------------------------------------------------ Decay of the sugar

/// Share of the sucrose that free acid inverts in `hours` (first order in the acid).
pub fn inversion_share(acid_mmol_per_kg: f64, temperature_k: f64, hours: f64, t: &Tables) -> f64 {
    let c = &t.settings.carbonation;
    let k = c.inversion_per_mmol_h
        * acid_mmol_per_kg
        * c.inversion_q10
            .powf((temperature_k - c.inversion_ref_k) / 10.0);
    1.0 - (-k * hours).exp()
}

/// Invert a share of the dissolved sucrose: sucrose and water to glucose and fructose.
/// Returns the moles inverted.
pub fn invert_sucrose(p: &mut Parts, share: f64) -> f64 {
    let n = p.mol_in(SUCROSE, Phase::Aqueous) * share.clamp(0.0, 1.0);
    let n = n.min(p.mol_in(WATER, Phase::Liquid));
    if n <= 0.0 {
        return 0.0;
    }
    p.take_in(SUCROSE, Phase::Aqueous, n);
    p.take_in(WATER, Phase::Liquid, n);
    p.add_in(GLUCOSE, Phase::Aqueous, n);
    p.add_in(FRUCTOSE, Phase::Aqueous, n);
    n
}

/// Turn a share of the dissolved sucrose into caramel colour (C12H22O11 to C12H18O9 and two
/// waters). Returns the moles turned.
pub fn caramelise(p: &mut Parts, share: f64, t: &Tables) -> Result<f64, FoodError> {
    let n = p.mol_in(SUCROSE, Phase::Aqueous) * share.clamp(0.0, 1.0);
    if n <= 0.0 {
        return Ok(0.0);
    }
    p.take_in(SUCROSE, Phase::Aqueous, n);
    let mut els = std::collections::BTreeMap::new();
    els.insert("C".to_owned(), 12.0 * n);
    els.insert("H".to_owned(), 18.0 * n);
    els.insert("O".to_owned(), 9.0 * n);
    p.push_unid(t.lump(COLOUR, els)?);
    p.add_in(WATER, Phase::Liquid, 2.0 * n);
    Ok(n)
}

/// Colour made in the pan or the evaporator: the share of the sucrose per hour.
fn colour_share(temperature_k: f64, hours: f64, t: &Tables) -> f64 {
    let e = &t.settings.evaporation;
    let k = e.colour_per_h * e.colour_q10.powf((temperature_k - e.colour_ref_k) / 10.0);
    1.0 - (-k * hours).exp()
}

fn smoothstep(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

// ------------------------------------------------------------------ Melting

/// Dissolve sugar (raw sugar, crystals, a syrup that crystallised) in `water_kg` of hot
/// water, as the melter of a refinery does. What does not dissolve at the temperature stays
/// as crystals.
pub fn melt(
    sugar: &OrganicLot,
    water_kg: f64,
    temperature_k: f64,
    t: &Tables,
) -> Result<Run, FoodError> {
    let s = &t.settings;
    t.check_water(water_kg)?;
    t.range_check(
        temperature_k,
        s.defecation.temperature_k,
        "temperature_out_of_range",
    )?;
    require(
        matches!(
            sugar.material.as_str(),
            super::RAW_SUGAR_MATERIAL | CRYSTALS_MATERIAL | LIQUOR_MATERIAL
        ),
        "wrong_material",
    )?;
    let mut p = Parts::of(sugar);
    let mut fed = Fed::new();
    t.add_elements(&mut fed, WATER, water_kg / t.molar(WATER)?)?;
    p.add_in(WATER, Phase::Liquid, water_kg / t.molar(WATER)?);
    let before_solid = p.mol_in(SUCROSE, Phase::Solid);
    for rec in [SUCROSE, GLUCOSE, FRUCTOSE, super::NACL, CASO4] {
        let n = p.take_in(rec, Phase::Solid, f64::MAX);
        p.add_in(rec, Phase::Aqueous, n);
    }
    // What the water can hold at the temperature (the non-sugars raise it a little).
    let water = water_kg_of(&p, t);
    let nonsugar = dissolved_kg(&p, t)? - p.kg(SUCROSE, t);
    let q = 1.0 + s.crystal.saturation_q * nonsugar / water.max(1e-12);
    let cap_kg = saturation_per_water(temperature_k, t) * q * water;
    let have_kg = p.kg(SUCROSE, t);
    let mut undissolved = 0.0;
    if have_kg > cap_kg {
        let n = (have_kg - cap_kg) / t.molar(SUCROSE)?;
        p.take_in(SUCROSE, Phase::Aqueous, n);
        p.add_in(SUCROSE, Phase::Solid, n);
        undissolved = n;
    }
    let dissolved_mol = (before_solid - undissolved).max(0.0);
    let heat = -s.crystal.crystallisation_kj_per_mol * dissolved_mol;
    let lot = p.into_lot(LIQUOR_MATERIAL, "ferm2:melt", t)?;
    finish(
        &[sugar],
        fed,
        vec![(Role::Main, lot)],
        heat,
        vec![("undissolved_mol", undissolved)],
        t,
    )
}

fn water_kg_of(p: &Parts, t: &Tables) -> f64 {
    water_kg(p, t)
}

// ------------------------------------------------------------------ Lime defecation

/// Defecate a juice or liquor with lime: the acids are precipitated as calcium salts, the
/// invert sugar is resolved into calcium lactate, the albumen, gums and some colour are
/// coagulated (more with more excess lime and with heat), and above 90 C the sucrose itself
/// begins to turn to caramel. The coagulum and the salts stay suspended in the limed liquor
/// until a saturation and a filter press take them out.
pub fn defecate(
    juice: &OrganicLot,
    lime: &OrganicLot,
    temperature_k: f64,
    hours: f64,
    t: &Tables,
) -> Result<Run, FoodError> {
    let s = &t.settings.defecation;
    t.range_check(temperature_k, s.temperature_k, "temperature_out_of_range")?;
    t.check_hours(hours)?;
    require(juice.material == LIQUOR_MATERIAL, "wrong_material")?;
    require(lime.material == LIME_MATERIAL, "wrong_material")?;
    let mut p = Parts::of(juice);
    let lp = Parts::of(lime);
    let juice_kg = p.mass_kg(t)?;
    require(p.mol(WATER) > 0.0 && p.mol(SUCROSE) > 0.0, "no_juice")?;
    let lime_mol0 = lp.mol(CAOH2);
    require(lime_mol0 > 0.0, "no_lime")?;
    let m_lime = t.molar(CAOH2)?;
    t.range_check(lime_mol0 * m_lime / juice_kg, s.dose, "lime_out_of_range")?;
    p.merge(lp);
    // The hydroxide goes into the liquor (as the milk of lime and the sucrate).
    let solid = p.take_in(CAOH2, Phase::Solid, f64::MAX);
    p.add_in(CAOH2, Phase::Aqueous, solid);
    let mut lime_mol = p.mol_in(CAOH2, Phase::Aqueous);

    // Acids first.
    let ox = p.mol_in(OXALIC, Phase::Aqueous).min(lime_mol);
    p.take_in(OXALIC, Phase::Aqueous, ox);
    p.add_in(CA_OXALATE, Phase::Solid, ox);
    p.add_in(WATER, Phase::Liquid, 2.0 * ox);
    lime_mol -= ox;
    let ph = p.mol_in(H3PO4, Phase::Aqueous).min(lime_mol / 1.5);
    p.take_in(H3PO4, Phase::Aqueous, ph);
    p.add_in(WHITLOCKITE, Phase::Solid, ph / 2.0);
    p.add_in(WATER, Phase::Liquid, 3.0 * ph);
    lime_mol -= 1.5 * ph;

    // Invert sugar resolved by hot lime: C6H12O6 + Ca(OH)2 -> Ca(C3H5O3)2 + 2 H2O.
    let excess_share = lime_mol * m_lime / juice_kg;
    let alkali = (excess_share / 0.002).min(1.0);
    let k = s.invert_per_h * s.invert_q10.powf((temperature_k - 353.15) / 10.0) * alkali;
    let phi = 1.0 - (-k * hours).exp();
    let hexose = p.mol_in(GLUCOSE, Phase::Aqueous) + p.mol_in(FRUCTOSE, Phase::Aqueous);
    let destroyed = (hexose * phi).min(lime_mol);
    if destroyed > 0.0 && hexose > 0.0 {
        for rec in [GLUCOSE, FRUCTOSE] {
            let n = p.mol_in(rec, Phase::Aqueous);
            p.take_in(rec, Phase::Aqueous, destroyed * n / hexose);
        }
        p.add_in(CA_LACTATE, Phase::Aqueous, destroyed);
        p.add_in(WATER, Phase::Liquid, 2.0 * destroyed);
        lime_mol -= destroyed;
    }

    // Coagulation of the albumen, gums and colour by the lime that is left.
    p.take_in(CAOH2, Phase::Aqueous, f64::MAX);
    p.add_in(CAOH2, Phase::Aqueous, lime_mol);
    let d_ex = lime_mol * m_lime / juice_kg;
    let tfac = smoothstep((temperature_k - s.coag_start_k) / (s.coag_full_k - s.coag_start_k));
    let f_org = s.organic_max * (1.0 - (-d_ex / s.organic_scale).exp()) * tfac;
    let f_col = s.colour_max * (1.0 - (-d_ex / s.colour_scale).exp()) * tfac;
    for label in super::sugar::ORGANIC_LABELS {
        p.relabel_share(label, COAG_ORGANIC, f_org);
    }
    p.relabel_share(COLOUR, COAG_COLOUR, f_col);

    // Hot lime also turns sucrose to caramel above the limit.
    let mut caramel = 0.0;
    if temperature_k > s.caramel_start_k {
        let rate = s.caramel_per_h
            * s.caramel_q10
                .powf((temperature_k - s.caramel_start_k) / 10.0);
        caramel = caramelise(&mut p, 1.0 - (-rate * hours).exp(), t)?;
    }

    let heat = s.neutralisation_kj_per_mol * (ox + 1.5 * ph);
    let lot = p.into_lot(LIQUOR_MATERIAL, "ferm2:limed", t)?;
    finish(
        &[juice, lime],
        Fed::new(),
        vec![(Role::Main, lot)],
        heat,
        vec![
            ("excess_lime_dose", d_ex),
            ("organic_coagulated", f_org),
            ("colour_coagulated", f_col),
            ("invert_destroyed_mol", destroyed),
            ("caramel_mol", caramel),
        ],
        t,
    )
}

// ------------------------------------------------------------------ Saturation

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gas {
    CarbonDioxide,
    SulphurDioxide,
}

/// Split a limed or saturated liquor on the filter press: the precipitates and the coagulum
/// stay in the cake, which keeps liquor of the liquor's composition.
fn press(p: Parts, t: &Tables) -> Result<(Parts, Parts, f64), FoodError> {
    let mut solids = Parts::default();
    let mut liquid = Parts::default();
    for (r, ph, mol) in p.entries() {
        if ph == Phase::Solid {
            solids.add_in(&r, ph, mol);
        } else {
            liquid.add_in(&r, ph, mol);
        }
    }
    let mut lumps = p.clone();
    for u in lumps.take_all_unid() {
        if u.label == COAG_ORGANIC || u.label == COAG_COLOUR {
            solids.push_unid(u);
        } else {
            liquid.push_unid(u);
        }
    }
    let solids_kg = solids.mass_kg(t)?;
    let liquid_kg = liquid.mass_kg(t)?;
    let retained = t.settings.carbonation.cake_liquor_per_solid * solids_kg;
    let e = if liquid_kg > 0.0 {
        (retained / liquid_kg).min(0.9)
    } else {
        0.0
    };
    let mut cake = solids;
    cake.merge(liquid.scaled(e));
    Ok((liquid.scaled(1.0 - e), cake, e))
}

/// Saturate a limed liquor with carbon dioxide or sulphur dioxide and filter it: the lime is
/// precipitated as calcium carbonate or sulphite, which takes the coagulum with it into the
/// scum. Carried beyond the lime (below 0.05 % CaO) the impurities begin to re-dissolve; an
/// excess of sulphur dioxide leaves free acid that inverts the sucrose. The gas that is not
/// taken up leaves.
pub fn carbonate(
    limed: &OrganicLot,
    gas: Gas,
    gas_kg: f64,
    temperature_k: f64,
    hours: f64,
    t: &Tables,
) -> Result<Run, FoodError> {
    let c = &t.settings.carbonation;
    t.range_check(
        temperature_k,
        t.settings.defecation.temperature_k,
        "temperature_out_of_range",
    )?;
    t.range_check(hours, c.hours, "hours_out_of_range")?;
    require(
        gas_kg.is_finite() && gas_kg > 0.0 && gas_kg <= t.settings.ranges.gas_kg[1],
        "gas_out_of_range",
    )?;
    require(limed.material == LIQUOR_MATERIAL, "wrong_material")?;
    let mut p = Parts::of(limed);
    let mass_kg = p.mass_kg(t)?;
    let (gas_rec, product, heat_per_mol) = match gas {
        Gas::CarbonDioxide => (CO2, CACO3, c.heat_co2_kj_per_mol),
        Gas::SulphurDioxide => (SO2, CA_SULFITE, c.heat_so2_kj_per_mol),
    };
    let m_cao = t.atomic_kg("Ca")? + t.atomic_kg("O")?;
    let lime0 = p.mol_in(CAOH2, Phase::Aqueous);
    let mut fed = Fed::new();
    let g = gas_kg / t.molar(gas_rec)?;
    t.add_elements(&mut fed, gas_rec, g)?;
    let want = g * c.absorption;
    let a = want.min(lime0);
    let over = (want - lime0).max(0.0);
    p.take_in(CAOH2, Phase::Aqueous, a);
    p.add_in(product, Phase::Solid, a);
    p.add_in(WATER, Phase::Liquid, a);
    let alk_end = p.mol_in(CAOH2, Phase::Aqueous) * m_cao / mass_kg;
    let mut out_gas = g - a;

    // Sulphur dioxide beyond the lime stays as free acid.
    let mut acid_over = 0.0;
    if gas == Gas::SulphurDioxide && over > 0.0 {
        acid_over = over;
        p.add_in(SO2_AQ, Phase::Aqueous, over);
        out_gas -= over;
    }
    // Sulphurous acid bleaches part of the dissolved colour (same elements, no colour).
    let mut bleached = 0.0;
    if gas == Gas::SulphurDioxide && a > 0.0 {
        let colour = p.unid_mass(COLOUR);
        if colour > 0.0 {
            bleached = c.bleach_max * (1.0 - (-a / (c.bleach_mol_per_kg_colour * colour)).exp());
            p.relabel_share(COLOUR, ORGANIC, bleached);
        }
    }
    // Carried too far, the coagulum re-dissolves.
    let deficit = ((c.alkalinity_safe - alk_end) / c.alkalinity_safe).max(0.0)
        + if lime0 > 0.0 { over / lime0 } else { 0.0 };
    let redissolved = c.redissolve_max * (1.0 - (-c.redissolve_scale * deficit).exp());
    if redissolved > 0.0 {
        p.relabel_share(COAG_ORGANIC, ORGANIC, redissolved);
        p.relabel_share(COAG_COLOUR, COLOUR, redissolved);
    }
    // Free acid inverts the sucrose.
    let acid_mmol = free_acid_eq(&p) * 1000.0 / mass_kg;
    let inverted = if acid_mmol > 0.0 {
        let share = inversion_share(acid_mmol, temperature_k, hours, t);
        invert_sucrose(&mut p, share)
    } else {
        0.0
    };

    let (filtrate, cake, e) = press(p, t)?;
    let mut outputs = vec![
        (
            Role::Main,
            filtrate.into_lot(LIQUOR_MATERIAL, "ferm2:saturated", t)?,
        ),
        (
            Role::Residue,
            cake.into_lot(SCUM_MATERIAL, "ferm2:scum", t)?,
        ),
    ];
    if out_gas > 1e-12 {
        let mut v = Parts::default();
        v.add_in(gas_rec, Phase::Gas, out_gas);
        outputs.push((Role::Vapour, v.into_lot(VAPOUR_MATERIAL, "ferm2:gas", t)?));
    }
    finish(
        &[limed],
        fed,
        outputs,
        heat_per_mol * a,
        vec![
            ("alkalinity_cao", alk_end),
            ("absorbed_mol", a),
            ("over_mol", over),
            ("acid_over_mol", acid_over),
            ("redissolved", redissolved),
            ("bleached", bleached),
            ("inverted_mol", inverted),
            ("cake_liquor_share", e),
        ],
        t,
    )
}

// ------------------------------------------------------------------ Evaporation

/// Boil a clarified liquor down to `target_brix`: the water leaves (a little sugar is carried
/// over with it), the calcium sulphate that the remaining water cannot hold deposits as scale,
/// and colour forms (and sucrose inverts if the liquor is acid) with the heat and the time.
pub fn evaporate(
    liquor: &OrganicLot,
    target_brix: f64,
    temperature_k: f64,
    hours: f64,
    t: &Tables,
) -> Result<Run, FoodError> {
    let e = &t.settings.evaporation;
    t.range_check(temperature_k, e.temperature_k, "temperature_out_of_range")?;
    t.check_hours(hours)?;
    t.range_check(target_brix, e.brix, "brix_out_of_range")?;
    require(liquor.material == LIQUOR_MATERIAL, "wrong_material")?;
    require(
        target_brix <= saturation_fraction(temperature_k, t),
        "supersaturated",
    )?;
    let mut p = Parts::of(liquor);
    // Time and heat first.
    let mass0 = p.mass_kg(t)?;
    let acid_mmol = free_acid_eq(&p) * 1000.0 / mass0;
    if acid_mmol > 0.0 {
        let share = inversion_share(acid_mmol, temperature_k, hours, t);
        invert_sucrose(&mut p, share);
    }
    let coloured = caramelise(&mut p, colour_share(temperature_k, hours, t), t)?;
    let d = dissolved_kg(&p, t)?;
    let w = water_kg(&p, t);
    let w_target = d * (1.0 - target_brix) / target_brix;
    require(w_target < w, "brix_not_higher")?;
    let removed = w - w_target;
    let carried = e.entrainment * (removed / w) * p.mol_in(SUCROSE, Phase::Aqueous);
    let mut vapour = Parts::default();
    p.take_in(WATER, Phase::Liquid, removed / t.molar(WATER)?);
    vapour.add_in(WATER, Phase::Gas, removed / t.molar(WATER)?);
    p.take_in(SUCROSE, Phase::Aqueous, carried);
    vapour.add_in(SUCROSE, Phase::Aqueous, carried);
    // Scale: calcium sulphate beyond what the water holds.
    let cap_kg = e.caso4_per_kg_water * w_target;
    let have_kg = p.kg_in(CASO4, Phase::Aqueous, t);
    let mut scale = Parts::default();
    if have_kg > cap_kg {
        let n = (have_kg - cap_kg) / t.molar(CASO4)?;
        p.take_in(CASO4, Phase::Aqueous, n);
        scale.add_in(CASO4, Phase::Solid, n);
    }
    let heat = -removed * latent_kj_per_kg(temperature_k, t);
    let mut outputs = vec![
        (
            Role::Main,
            p.into_lot(LIQUOR_MATERIAL, "ferm2:evaporated", t)?,
        ),
        (
            Role::Vapour,
            vapour.into_lot(VAPOUR_MATERIAL, "ferm2:steam", t)?,
        ),
    ];
    let scaled = scale.mass_kg(t)?;
    if scaled > 1e-12 {
        outputs.push((
            Role::Residue,
            scale.into_lot(SCUM_MATERIAL, "ferm2:scale", t)?,
        ));
    }
    finish(
        &[liquor],
        Fed::new(),
        outputs,
        heat,
        vec![
            ("water_removed_kg", removed),
            ("scale_kg", scaled),
            ("caramel_mol", coloured),
            ("sucrose_carried_mol", carried),
        ],
        t,
    )
}

// ------------------------------------------------------------------ Crystallisation

/// Boil a liquor to massecuite in the vacuum pan (water share `water_fraction`), cool it in
/// the crystalliser to `cool_k` over `hours` in all, and spin it in the centrifugal,
/// washing the crystals with `wash_kg` of water. The sugar that the mother liquor cannot
/// hold at `cool_k` crystallises; the non-sugars raise what it can hold; too short a time
/// or too quick a cooling makes false grain that goes through the basket into the syrup.
pub fn crystallise(
    liquor: &OrganicLot,
    water_fraction: f64,
    pan_k: f64,
    cool_k: f64,
    hours: f64,
    wash_kg: f64,
    t: &Tables,
) -> Result<Run, FoodError> {
    let c = &t.settings.crystal;
    t.range_check(pan_k, c.pan_k, "temperature_out_of_range")?;
    t.range_check(cool_k, c.cool_k, "temperature_out_of_range")?;
    require(cool_k <= pan_k, "cooling_order")?;
    t.range_check(
        water_fraction,
        c.water_fraction,
        "water_fraction_out_of_range",
    )?;
    t.range_check(hours, c.hours, "hours_out_of_range")?;
    t.check_water(wash_kg)?;
    require(liquor.material == LIQUOR_MATERIAL, "wrong_material")?;
    let mut p = Parts::of(liquor);
    let mass0 = p.mass_kg(t)?;
    for (rec, phase, mol) in p.entries() {
        require(phase != Phase::Solid || rec == SUCROSE, "not_clear")?;
        let _ = mol;
    }
    // Time at the pan temperature: colour and, in an acid liquor, inversion.
    let acid_mmol = free_acid_eq(&p) * 1000.0 / mass0;
    if acid_mmol > 0.0 {
        let share = inversion_share(acid_mmol, pan_k, hours, t);
        invert_sucrose(&mut p, share);
    }
    let caramel = caramelise(&mut p, colour_share(pan_k, hours, t), t)?;
    // Suspended crystals (an unfinished melt) dissolve in the hot pan.
    let solid = p.take_in(SUCROSE, Phase::Solid, f64::MAX);
    p.add_in(SUCROSE, Phase::Aqueous, solid);

    // Boil down to the massecuite water.
    let w = water_kg(&p, t);
    let nonwater = p.mass_kg(t)? - w;
    let w_left = (water_fraction / (1.0 - water_fraction) * nonwater).min(w);
    let removed = w - w_left;
    let mut vapour = Parts::default();
    p.take_in(WATER, Phase::Liquid, removed / t.molar(WATER)?);
    vapour.add_in(WATER, Phase::Gas, removed / t.molar(WATER)?);

    // What the mother liquor holds at the final temperature.
    let sucrose_kg = p.kg(SUCROSE, t);
    let nonsugar = dissolved_kg(&p, t)? - sucrose_kg;
    let q = 1.0 + c.saturation_q * nonsugar / w_left.max(1e-12);
    let held = (saturation_per_water(cool_k, t) * q * w_left).min(sucrose_kg);
    let formed_kg = sucrose_kg - held;
    let rate = (pan_k - cool_k) / hours;
    let false_grain = (c.false_grain_max * (-hours / c.false_grain_tau_h).exp()
        + c.false_grain_per_k_h * (rate - c.free_cooling_k_per_h).max(0.0))
    .min(0.5);
    let crystal_kg = formed_kg * (1.0 - false_grain);
    require(
        wash_kg <= c.wash_kg_max_per_crystal * crystal_kg.max(1e-9) || wash_kg == 0.0,
        "wash_out_of_range",
    )?;
    let crystal_mol = crystal_kg / t.molar(SUCROSE)?;
    p.take_in(SUCROSE, Phase::Aqueous, crystal_mol);
    let mut crystals = Parts::default();
    crystals.add_in(SUCROSE, Phase::Solid, crystal_mol);

    // The centrifugal: a film of mother liquor stays on the crystals; the wash water drives
    // most of it off and dissolves a little of the crystals.
    let mut fed = Fed::new();
    let mut syrup = p;
    let mut dissolved_mol = 0.0;
    if crystal_kg > 0.0 {
        let film = c.film_per_crystal * crystal_kg;
        let ml_kg = syrup.mass_kg(t)?;
        let kept = film * (-wash_kg / (c.wash_kappa * film)).exp();
        let share = (kept / ml_kg).min(0.5);
        crystals.merge(syrup.scaled(share));
        syrup = syrup.scaled(1.0 - share);
        if wash_kg > 0.0 {
            let n_w = wash_kg / t.molar(WATER)?;
            t.add_elements(&mut fed, WATER, n_w)?;
            syrup.add_in(WATER, Phase::Liquid, n_w);
            let d_kg = (c.wash_saturation * saturation_per_water(cool_k, t) * wash_kg)
                .min(0.2 * crystal_kg);
            dissolved_mol = (d_kg / t.molar(SUCROSE)?).min(crystals.mol_in(SUCROSE, Phase::Solid));
            crystals.take_in(SUCROSE, Phase::Solid, dissolved_mol);
            syrup.add_in(SUCROSE, Phase::Aqueous, dissolved_mol);
        }
    }
    let heat = c.crystallisation_kj_per_mol * crystal_mol - removed * latent_kj_per_kg(pan_k, t);
    let purity = {
        let d = dissolved_kg(&syrup, t)?;
        if d > 0.0 {
            syrup.kg(SUCROSE, t) / d
        } else {
            0.0
        }
    };
    let mut outputs = vec![
        (
            Role::Liquor,
            syrup.into_lot(LIQUOR_MATERIAL, "ferm2:syrup", t)?,
        ),
        (
            Role::Vapour,
            vapour.into_lot(VAPOUR_MATERIAL, "ferm2:steam", t)?,
        ),
    ];
    if crystal_kg > 0.0 {
        outputs.insert(
            0,
            (
                Role::Main,
                crystals.into_lot(CRYSTALS_MATERIAL, "ferm2:crystals", t)?,
            ),
        );
    }
    finish(
        &[liquor],
        fed,
        outputs,
        heat,
        vec![
            ("crystals_kg", crystal_kg),
            (
                "yield",
                if sucrose_kg > 0.0 {
                    crystal_kg / sucrose_kg
                } else {
                    0.0
                },
            ),
            ("mother_purity", purity),
            ("false_grain", false_grain),
            ("saturation_factor", q),
            ("caramel_mol", caramel),
            ("wash_dissolved_mol", dissolved_mol),
        ],
        t,
    )
}

// ------------------------------------------------------------------ Drying

/// Dry wet sugar in warm air: the water of the film leaves, what was dissolved in it stays
/// on the crystals.
pub fn dry(wet: &OrganicLot, temperature_k: f64, hours: f64, t: &Tables) -> Result<Run, FoodError> {
    let d = &t.settings.dry;
    t.range_check(temperature_k, d.temperature_k, "temperature_out_of_range")?;
    t.check_hours(hours)?;
    require(
        matches!(
            wet.material.as_str(),
            CRYSTALS_MATERIAL | super::RAW_SUGAR_MATERIAL
        ),
        "wrong_material",
    )?;
    let mut p = Parts::of(wet);
    let rate = d.per_h * 2.0_f64.powf((temperature_k - d.ref_k) / d.scale_k);
    let share = 1.0 - (-rate * hours).exp();
    let n = p.take_share(WATER, Phase::Liquid, share);
    let mut vapour = Parts::default();
    vapour.add_in(WATER, Phase::Gas, n);
    let heat = -t.settings.revivify.vaporisation_kj_per_mol * n;
    let main = p.into_lot(CRYSTALS_MATERIAL, "ferm2:dried", t)?;
    let mut outputs = vec![(Role::Main, main)];
    if n > 0.0 {
        outputs.push((
            Role::Vapour,
            vapour.into_lot(VAPOUR_MATERIAL, "ferm2:steam", t)?,
        ));
    }
    finish(
        &[wet],
        Fed::new(),
        outputs,
        heat,
        vec![("water_removed_mol", n)],
        t,
    )
}
