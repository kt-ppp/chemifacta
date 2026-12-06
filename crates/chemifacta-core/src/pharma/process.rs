//! The operations of FERM2: carboxylation, acidifying, acetylation, esterifying, ether,
//! chloroform, crystallising, drying and rectifying. Each takes lots and a few set
//! points and returns a [`Run`]; every run is audited element by element.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    ACETALDEHYDE, ACETANILIDE, ACETIC, ACETONE, ANHYDRIDE, ANILINE, ASPIRIN, BLEACH_COMPOUND,
    CA_ACETATE, CA_FORMATE, CACL2, CAOH2, CHLOROFORM, CO2, CRUDE_CHLOROFORM_MATERIAL,
    CRUDE_ETHER_MATERIAL, CRUDE_MATERIAL, CRYSTALS_MATERIAL, DISODIUM, ETHANOL, ETHER, ETHYLENE,
    Fed, H2SO4_AQ, H2SO4_L, HCL_AQ, HYDROGEN, IRON_LABEL, LIQUOR_MATERIAL, METHANOL,
    METHYL_SALICYLATE, NA_PHB, NA_SALICYLATE, NA2SO4, NACL, NAOH, O2, OIL_MATERIAL, PHBA, PHENOL,
    PHENOXIDE, Parts, PharmaError, RESIDUE_MATERIAL, RESIN_LABEL, Role, Run, SALICYLIC, SALSALATE,
    SO2, Tables, VAPOUR_MATERIAL, WATER, finish, lump_of, require,
};
use crate::organic::{OrganicLot, UnidentifiedComposition};

const KELVIN: f64 = 273.15;

fn tau_at(tau_ref: f64, t_ref: f64, t: f64, q10: f64) -> f64 {
    tau_ref * q10.powf((t_ref - t) / 10.0)
}

fn logistic(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

/// Solve `K (a - x)(b - x) = (c0 + x)(d0 + x)` for the extent `x` of A + B <=> C + D.
pub fn equilibrium_extent(k: f64, a: f64, b: f64, c0: f64, d0: f64) -> f64 {
    let lo = -c0.min(d0);
    let hi = a.min(b);
    if hi <= 0.0 {
        return 0.0;
    }
    let qa = k - 1.0;
    let qb = -(k * (a + b) + c0 + d0);
    let qc = k * a * b - c0 * d0;
    let x = if qa.abs() < 1e-12 {
        -qc / qb
    } else {
        let disc = (qb * qb - 4.0 * qa * qc).max(0.0).sqrt();
        let r1 = (-qb - disc) / (2.0 * qa);
        let r2 = (-qb + disc) / (2.0 * qa);
        let ok = |r: f64| r >= lo - 1e-12 && r <= hi + 1e-12;
        if ok(r1) {
            r1
        } else if ok(r2) {
            r2
        } else {
            0.0
        }
    };
    x.clamp(lo.min(0.0), hi)
}

fn lot(parts: Parts, material: &str, origin: &str, t: &Tables) -> Result<OrganicLot, PharmaError> {
    parts.into_lot(material, origin, t)
}

fn fed_mol(fed: &mut Fed, record: &str, mol: f64, t: &Tables) -> Result<(), PharmaError> {
    t.add_elements(fed, record, mol)
}

fn fed_kg(fed: &mut Fed, record: &str, kg: f64, t: &Tables) -> Result<f64, PharmaError> {
    let mol = kg / t.molar(record)?;
    fed_mol(fed, record, mol, t)?;
    Ok(mol)
}

// ---------------------------------------------------------------- carboxylation

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Route {
    /// Atmospheric pressure, the phenate dried and heated in a current of CO2 (Kolbe).
    Kolbe,
    /// Dry phenate under CO2 pressure at 120-140 C (Schmitt).
    Schmitt,
}

/// Share of the carboxylated phenate that gives the para acid.
pub fn para_share(t: &Tables, temperature_k: f64, excess_alkali: f64) -> f64 {
    let c = &t.sourced.salicylic.carboxylation;
    let (t_lim, t_main) = (c[2] + KELVIN, c[3] + KELVIN);
    let base = c[4];
    let at = if temperature_k <= t_lim {
        base
    } else if temperature_k >= t_main {
        t.settings.carboxylation.para_at_493k
    } else {
        base + (t.settings.carboxylation.para_at_493k - base)
            * ((temperature_k - t_lim) / (t_main - t_lim))
                .powf(t.settings.carboxylation.para_exponent)
    };
    (at + excess_alkali.max(0.0) * t.settings.carboxylation.para_per_excess_alkali).clamp(0.0, 1.0)
}

/// Carboxylate sodium phenate made from `phenol` and `naoh_kg` (dried: the water of its
/// making leaves).
pub fn carboxylate(
    phenol: &OrganicLot,
    naoh_kg: f64,
    route: Route,
    temperature_k: f64,
    pressure_pa: f64,
    hours: f64,
    t: &Tables,
) -> Result<Run, PharmaError> {
    let c = &t.settings.carboxylation;
    t.check_charge(naoh_kg)?;
    t.check_temperature(temperature_k)?;
    t.check_hours(hours)?;
    t.check_pressure(pressure_pa)?;
    let mut p = Parts::of(phenol);
    let n_ph = p.mol(PHENOL);
    require(n_ph > 0.0, "no_phenol")?;
    let n_na = naoh_kg / t.molar(NAOH)?;
    let ratio = n_na / n_ph;
    require(
        ratio >= c.alkali_ratio[0] && ratio <= c.alkali_ratio[1],
        "alkali_ratio_out_of_range",
    )?;
    match route {
        Route::Schmitt => require(pressure_pa >= c.schmitt_min_pa, "pressure_too_low")?,
        Route::Kolbe => {
            require(pressure_pa <= c.kolbe_max_pa, "pressure_too_high")?;
            require(temperature_k >= c.kolbe_min_k, "temperature_too_low")?;
        }
    }
    let mut fed = Fed::new();
    fed_mol(&mut fed, NAOH, n_na, t)?;

    // Sodium phenate, dried; the water of its making leaves.
    let n_pho = n_ph.min(n_na);
    p.take(PHENOL, n_pho);
    let excess_naoh = n_na - n_pho;
    let resin = n_pho * c.resin_fraction;
    let mut pho = n_pho - resin;
    let mut heat = 0.0;
    let share = para_share(t, temperature_k, (ratio - 1.0).max(0.0));
    let water_out = p.take(WATER, f64::MAX) + n_pho;
    let (sal, phb, dis, phenol_back, conversion, co2);
    match route {
        Route::Schmitt => {
            let tau = tau_at(c.schmitt_tau_h, c.schmitt_ref_k, temperature_k, c.q10);
            let eff = hours * (pressure_pa / c.schmitt_full_pa).min(1.0);
            conversion = 1.0 - (-eff / tau).exp();
            let n = conversion * pho;
            sal = (1.0 - share) * n;
            phb = share * n;
            dis = 0.0;
            phenol_back = 0.0;
            pho -= n;
            co2 = n;
            heat -= n * t.settings.enthalpy_kj_per_mol.schmitt;
        }
        Route::Kolbe => {
            let tau = tau_at(c.kolbe_tau_h, c.kolbe_ref_k, temperature_k, c.q10);
            conversion = 1.0 - (-hours / tau).exp();
            let n = conversion * pho;
            sal = 0.0;
            dis = (1.0 - share) * n / 2.0;
            phenol_back = dis;
            phb = share * n;
            pho -= n;
            co2 = dis + phb;
            heat -= (dis + phb) * t.settings.enthalpy_kj_per_mol.kolbe;
        }
    }
    fed_mol(&mut fed, CO2, co2, t)?;
    let mut cake = Parts::default();
    cake.set(PHENOXIDE, pho);
    cake.set(NAOH, excess_naoh);
    cake.set(NA_SALICYLATE, sal);
    cake.set(NA_PHB, phb);
    cake.set(DISODIUM, dis);
    cake.push_unid(lump_of(RESIN_LABEL, PHENOXIDE, resin, t)?);
    let mut distillate = Parts::default();
    let unreacted = p.take(PHENOL, f64::MAX);
    match route {
        Route::Kolbe => {
            distillate.add(PHENOL, phenol_back + unreacted);
            distillate.add(WATER, water_out);
        }
        Route::Schmitt => {
            cake.add(PHENOL, unreacted);
            distillate.add(WATER, water_out);
        }
    }
    // Whatever else the phenol lot held (other than phenol and water) stays with the cake.
    let rest = p;
    cake.merge(rest);
    let main = lot(cake, super::CAKE_MATERIAL, "ferm2:carboxylation", t)?;
    let dist = lot(distillate, LIQUOR_MATERIAL, "ferm2:carboxylation", t)?;
    finish(
        &[phenol],
        fed,
        vec![(Role::Main, main), (Role::Distillate, dist)],
        heat,
        vec![
            ("conversion", conversion),
            ("para_share", share),
            ("co2_mol", co2),
        ],
        t,
    )
}

// ---------------------------------------------------------------- crystallising

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolventKind {
    Water,
    Ethanol,
}

/// Solubility in g per kg of solvent, or `None` for a substance with no entry (miscible
/// liquids and gases).
pub fn solubility_g_per_kg(
    t: &Tables,
    record: &str,
    kind: SolventKind,
    temperature_k: f64,
) -> Option<f64> {
    let s = t.settings.solubility.get(record)?;
    let (cold, hot, t_hot) = match kind {
        SolventKind::Water => (s.cold_water, s.hot_water, t.settings.crystals.hot_k),
        SolventKind::Ethanol => (
            s.cold_ethanol,
            s.hot_ethanol,
            t.settings.crystals.ethanol_hot_k,
        ),
    };
    if cold <= 0.0 || hot <= 0.0 {
        return Some(cold.min(hot));
    }
    let t_cold = t.settings.crystals.cold_k;
    let frac =
        (temperature_k.clamp(t.settings.crystals.min_cool_k, t_hot) - t_cold) / (t_hot - t_cold);
    Some((cold.ln() + (hot.ln() - cold.ln()) * frac).exp())
}

fn miscible(record: &str) -> bool {
    matches!(
        record,
        WATER | ETHANOL | METHANOL | ACETONE | ACETIC | ACETALDEHYDE
    )
}

pub fn solvent_kind(p: &Parts, t: &Tables) -> Result<(SolventKind, f64), PharmaError> {
    let mut water = 0.0;
    let mut other = 0.0;
    for r in p.records() {
        if miscible(&r) {
            let kg = p.mol(&r) * t.molar(&r)?;
            if r == WATER {
                water += kg;
            } else if r == ETHANOL {
                other += kg;
            } else {
                water += kg * 0.5;
                other += kg * 0.5;
            }
        }
    }
    let kind = if other > water {
        SolventKind::Ethanol
    } else {
        SolventKind::Water
    };
    Ok((kind, water + other))
}

/// Separate what crystallises (or stays undissolved) at `temperature_k` from the liquor;
/// the wet crystals hold `entrainment` of their mass as liquor. Lumps go with the crystals.
pub fn crystallise(
    p: &Parts,
    temperature_k: f64,
    entrainment: f64,
    t: &Tables,
) -> Result<(Parts, Parts), PharmaError> {
    let (kind, solvent_kg) = solvent_kind(p, t)?;
    let mut crystals = Parts::default();
    let mut liquor = Parts::default();
    for r in p.records() {
        let mol = p.mol(&r);
        match solubility_g_per_kg(t, &r, kind, temperature_k) {
            Some(s) => {
                let cap = s * solvent_kg / 1000.0 / t.molar(&r)?;
                let dissolved = mol.min(cap);
                liquor.add(&r, dissolved);
                crystals.add(&r, mol - dissolved);
            }
            None => liquor.add(&r, mol),
        }
    }
    for u in p.unid() {
        crystals.push_unid(u.clone());
    }
    // The wet cake holds `entrainment` of its own mass as mother liquor (at most all of it).
    let cake_kg = crystals.mass_kg(t)?;
    let liquor_kg = liquor.mass_kg(t)?;
    let share = if liquor_kg > 0.0 {
        (entrainment / (1.0 - entrainment) * cake_kg / liquor_kg).min(1.0)
    } else {
        0.0
    };
    let wet = liquor.scaled(share);
    let liquor = liquor.scaled(1.0 - share);
    crystals.merge(wet);
    Ok((crystals, liquor))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Acid {
    Hydrochloric,
    Sulfuric,
}

/// Dissolve the cake in `water_kg`, add `acid_kg` of strong acid, cool to
/// `temperature_k`, and filter: the crude acid and the mother liquor.
pub fn acidify(
    cake: &OrganicLot,
    acid: Acid,
    acid_kg: f64,
    water_kg: f64,
    temperature_k: f64,
    t: &Tables,
) -> Result<Run, PharmaError> {
    t.check_charge(acid_kg)?;
    t.check_water(water_kg)?;
    t.check_temperature(temperature_k)?;
    require(
        temperature_k <= t.settings.crystals.hot_k,
        "temperature_out_of_range",
    )?;
    let mut p = Parts::of(cake);
    let cake_kg = t.mass_kg(cake)?;
    require(water_kg >= 2.0 * cake_kg, "not_enough_water")?;
    let mut fed = Fed::new();
    fed_kg(&mut fed, WATER, water_kg, t)?;
    p.add(WATER, water_kg / t.molar(WATER)?);
    let (acid_record, equiv, counter) = match acid {
        Acid::Hydrochloric => (HCL_AQ, 1.0, NACL),
        Acid::Sulfuric => (H2SO4_AQ, 2.0, NA2SO4),
    };
    let n_acid = fed_kg(&mut fed, acid_record, acid_kg, t)?;
    let mut h = n_acid * equiv;
    let mut used = 0.0;
    let mut heat = 0.0;
    let enthalpy = t.settings.enthalpy_kj_per_mol.neutralisation_strong;
    // Strongest base first: alkali, phenate, the phenate end of the disodium salt, then
    // the carboxylates.
    let u = h.min(p.mol(NAOH));
    p.take(NAOH, u);
    p.add(WATER, u);
    h -= u;
    used += u;
    let u = h.min(p.mol(PHENOXIDE));
    p.take(PHENOXIDE, u);
    p.add(PHENOL, u);
    h -= u;
    used += u;
    let u = h.min(p.mol(DISODIUM));
    p.take(DISODIUM, u);
    p.add(NA_SALICYLATE, u);
    h -= u;
    used += u;
    let (s, q) = (p.mol(NA_SALICYLATE), p.mol(NA_PHB));
    let u = h.min(s + q);
    if u > 0.0 {
        let us = u * s / (s + q);
        let uq = u - us;
        p.take(NA_SALICYLATE, us);
        p.take(NA_PHB, uq);
        p.add(SALICYLIC, us);
        p.add(PHBA, uq);
        h -= u;
        used += u;
    }
    heat -= used * enthalpy;
    p.add(counter, used / equiv);
    let leftover = n_acid - used / equiv;
    if leftover.abs() > 0.0 {
        p.add(acid_record, leftover.max(0.0));
    }
    let (crystals, liquor) = crystallise(&p, temperature_k, t.settings.crystals.entrainment, t)?;
    let main = lot(crystals, CRUDE_MATERIAL, "ferm2:acidify", t)?;
    let liq = lot(liquor, LIQUOR_MATERIAL, "ferm2:acidify", t)?;
    finish(
        &[cake],
        fed,
        vec![(Role::Main, main), (Role::Liquor, liq)],
        heat,
        vec![("acid_used_mol", used), ("acid_excess_mol", h.max(0.0))],
        t,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Solvent {
    Water,
    Ethanol90,
}

/// Recrystallise: dissolve in `solvent_kg` of the solvent at `hot_k`, filter hot, cool to
/// `cool_k`. Aspirin hydrolyses while hot in water.
pub fn recrystallise(
    crude: &OrganicLot,
    solvent: Solvent,
    solvent_kg: f64,
    hot_k: f64,
    cool_k: f64,
    hours: f64,
    t: &Tables,
) -> Result<Run, PharmaError> {
    let cr = &t.settings.crystals;
    t.check_charge(solvent_kg)?;
    t.check_temperature(hot_k)?;
    t.check_temperature(cool_k)?;
    t.check_hours(hours)?;
    require(cool_k >= cr.min_cool_k && cool_k < hot_k, "cooling_order")?;
    let mut p = Parts::of(crude);
    let mut fed = Fed::new();
    match solvent {
        Solvent::Water => {
            fed_kg(&mut fed, WATER, solvent_kg, t)?;
            p.add(WATER, solvent_kg / t.molar(WATER)?);
        }
        Solvent::Ethanol90 => {
            fed_kg(&mut fed, ETHANOL, solvent_kg * 0.9, t)?;
            fed_kg(&mut fed, WATER, solvent_kg * 0.1, t)?;
            p.add(ETHANOL, solvent_kg * 0.9 / t.molar(ETHANOL)?);
            p.add(WATER, solvent_kg * 0.1 / t.molar(WATER)?);
        }
    }
    let (kind, _) = solvent_kind(&p, t)?;
    require(
        hot_k
            <= if kind == SolventKind::Ethanol {
                cr.ethanol_hot_k
            } else {
                cr.hot_k
            },
        "temperature_out_of_range",
    )?;
    let mut heat = 0.0;
    // Hydrolysis of the aspirin in the hot solution.
    let water_share = {
        let w = p.mol(WATER) * t.molar(WATER)?;
        let total = (solvent_kind(&p, t)?).1.max(1e-12);
        w / total
    };
    let k = cr.hydrolysis_per_h * cr.hydrolysis_q10.powf((hot_k - 313.15) / 10.0) * water_share;
    let hydrolysed = p.mol(ASPIRIN) * (1.0 - (-k * hours).exp());
    if hydrolysed > 0.0 {
        let n = hydrolysed.min(p.mol(WATER));
        p.take(ASPIRIN, n);
        p.take(WATER, n);
        p.add(SALICYLIC, n);
        p.add(ACETIC, n);
        heat -= n * t.settings.enthalpy_kj_per_mol.hydrolysis_aspirin;
    }
    // Hot filtration.
    let (mut residue, mut solution) = crystallise(&p, hot_k, 0.0, t)?;
    let lumps = residue.take_all_unid();
    for u in lumps {
        let keep = cr.resin_kept_on_recrystallisation;
        solution.push_unid(scale(&u, keep));
        residue.push_unid(scale(&u, 1.0 - keep));
    }
    let (crystals, liquor) = crystallise(&solution, cool_k, cr.entrainment, t)?;
    let main = lot(crystals, CRYSTALS_MATERIAL, "ferm2:recrystallise", t)?;
    let liq = lot(liquor, LIQUOR_MATERIAL, "ferm2:recrystallise", t)?;
    let res = lot(residue, RESIDUE_MATERIAL, "ferm2:recrystallise", t)?;
    finish(
        &[crude],
        fed,
        vec![
            (Role::Main, main),
            (Role::Liquor, liq),
            (Role::Residue, res),
        ],
        heat,
        vec![("aspirin_hydrolysed_mol", hydrolysed)],
        t,
    )
}

fn scale(u: &UnidentifiedComposition, f: f64) -> UnidentifiedComposition {
    let mut out = u.clone();
    out.mass_kg *= f;
    out.charge_mol *= f;
    for v in out.element_mol.values_mut() {
        *v *= f;
    }
    out
}

/// Dry crystals in a current of warm air: the volatile liquids leave, the dissolved salts
/// they carried stay. Wet aspirin hydrolyses a little.
pub fn dry(
    wet: &OrganicLot,
    temperature_k: f64,
    hours: f64,
    t: &Tables,
) -> Result<Run, PharmaError> {
    let cr = &t.settings.crystals;
    t.check_temperature(temperature_k)?;
    t.check_hours(hours)?;
    require(temperature_k <= cr.dry_max_k, "dry_too_hot")?;
    let mut p = Parts::of(wet);
    // Not above the melting point of the main crystalline substance.
    let mut main_mol = 0.0;
    let mut melt = f64::MAX;
    for (rec, c) in &t.settings.melting.pure_c {
        let n = p.mol(rec);
        if n > main_mol {
            main_mol = n;
            melt = c + KELVIN;
        }
    }
    require(temperature_k < melt - 5.0, "above_melting")?;
    let mut heat = 0.0;
    let aspirin_kg = p.mol(ASPIRIN) * t.molar(ASPIRIN)?;
    let water_kg = p.mol(WATER) * t.molar(WATER)?;
    if aspirin_kg > 0.0 && water_kg > 0.0 {
        let wet_factor = (water_kg / aspirin_kg * 10.0).min(1.0);
        let k = cr.hydrolysis_per_h
            * cr.hydrolysis_q10.powf((temperature_k - 313.15) / 10.0)
            * wet_factor;
        let n = (p.mol(ASPIRIN) * (1.0 - (-k * hours).exp())).min(p.mol(WATER));
        p.take(ASPIRIN, n);
        p.take(WATER, n);
        p.add(SALICYLIC, n);
        p.add(ACETIC, n);
        heat -= n * t.settings.enthalpy_kj_per_mol.hydrolysis_aspirin;
    }
    let frac =
        1.0 - (-cr.dry_per_h * hours * ((temperature_k - 333.15) / cr.dry_scale_k).exp()).exp();
    let mut gone = Parts::default();
    for r in p.records() {
        let volatile = t
            .settings
            .boiling_point_k
            .get(&r)
            .is_some_and(|bp| *bp <= 413.15)
            && !matches!(r.as_str(), SO2 | ETHYLENE);
        if volatile {
            let n = p.take(&r, p.mol(&r) * frac);
            gone.add(&r, n);
        }
    }
    let dried = lot(p, CRYSTALS_MATERIAL, "ferm2:dry", t)?;
    let vap = lot(gone, VAPOUR_MATERIAL, "ferm2:dry", t)?;
    finish(
        &[wet],
        Fed::new(),
        vec![(Role::Main, dried), (Role::Vapour, vap)],
        heat,
        vec![("dried_fraction", frac)],
        t,
    )
}

// ---------------------------------------------------------------- acetanilide

/// Acetanilide from aniline and acetic acid; heated `open` (water and some acid leave
/// through a column) or closed under pressure.
pub fn acetylate_aniline(
    aniline: &OrganicLot,
    acetic: &OrganicLot,
    temperature_k: f64,
    hours: f64,
    open: bool,
    t: &Tables,
) -> Result<Run, PharmaError> {
    let s = &t.settings.acetanilide;
    t.check_temperature(temperature_k)?;
    t.check_hours(hours)?;
    require(
        temperature_k >= s.min_k && temperature_k <= s.max_k,
        "temperature_out_of_range",
    )?;
    let mut p = Parts::of(aniline);
    p.merge(Parts::of(acetic));
    let a = p.mol(ANILINE);
    let b = p.mol(ACETIC);
    require(a > 0.0, "no_aniline")?;
    require(b > 0.0, "no_acetic_acid")?;
    let w0 = p.mol(WATER);
    let x_eq = if open {
        s.open_conversion * a.min(b)
    } else {
        equilibrium_extent(s.closed_k, a, b, 0.0, w0)
    };
    let tau = tau_at(s.tau_h, s.tau_ref_k, temperature_k, s.q10);
    let x = x_eq * (1.0 - (-hours / tau).exp());
    p.take(ANILINE, x);
    p.take(ACETIC, x);
    p.add(ACETANILIDE, x);
    p.add(WATER, x);
    let mut vapour = Parts::default();
    if open {
        let w = p.take(WATER, f64::MAX);
        vapour.add(WATER, w);
        let loss = p.mol(ACETIC) * s.open_loss;
        vapour.add(ACETIC, p.take(ACETIC, loss));
    }
    let heat = -x * t.settings.enthalpy_kj_per_mol.acetanilide;
    let main = lot(p, CRYSTALS_MATERIAL, "ferm2:acetanilide", t)?;
    let vap = lot(vapour, VAPOUR_MATERIAL, "ferm2:acetanilide", t)?;
    finish(
        &[aniline, acetic],
        Fed::new(),
        vec![(Role::Main, main), (Role::Vapour, vap)],
        heat,
        vec![("conversion", x / a), ("equilibrium_conversion", x_eq / a)],
        t,
    )
}

// ---------------------------------------------------------------- aspirin and the ester

/// Equilibrium constant of salicylic acid + acetic anhydride <=> aspirin + acetic acid at
/// `temperature_k`, from the two conversions of Tsakalotos and Horsch for the charge of
/// Ullmann [derived: ln K is linear in 1/T between the two points].
pub fn aspirin_k(t: &Tables, temperature_k: f64) -> f64 {
    let e = &t.sourced.aspirin.equilibrium;
    let ch = &t.sourced.aspirin.charge;
    let a = ch[0] / 138.12;
    let b = ch[1] / 102.09;
    let k_at = |x: f64| x * x / ((a - x) * (b - x)) * a * a;
    let (k1, t1) = (k_at(e[0] * a), e[1]);
    let (k2, t2) = (k_at(e[2] * a), e[3]);
    let slope = (k1.ln() - k2.ln()) / (1.0 / t1 - 1.0 / t2);
    (k1.ln() + slope * (1.0 / temperature_k - 1.0 / t1)).exp()
}

/// Acetylsalicylic acid from salicylic acid and acetic anhydride. A trace of sulfuric
/// acid speeds it; above 90 C salicylosalicylic acid forms; an iron vessel colours it.
pub fn acetylate_salicylic(
    salicylic: &OrganicLot,
    anhydride: &OrganicLot,
    catalyst_kg: f64,
    iron_vessel: bool,
    temperature_k: f64,
    hours: f64,
    t: &Tables,
) -> Result<Run, PharmaError> {
    let s = &t.settings.aspirin;
    t.check_temperature(temperature_k)?;
    t.check_hours(hours)?;
    require(
        catalyst_kg.is_finite() && catalyst_kg >= 0.0,
        "catalyst_out_of_range",
    )?;
    require(
        temperature_k >= s.min_k && temperature_k <= s.max_k,
        "temperature_out_of_range",
    )?;
    let mut p = Parts::of(salicylic);
    p.merge(Parts::of(anhydride));
    let sa_kg = p.mol(SALICYLIC) * t.molar(SALICYLIC)?;
    require(p.mol(SALICYLIC) > 0.0, "no_salicylic_acid")?;
    require(p.mol(ANHYDRIDE) > 0.0, "no_anhydride")?;
    require(
        catalyst_kg <= s.max_catalyst_fraction * sa_kg,
        "catalyst_too_much",
    )?;
    let mut fed = Fed::new();
    let mut heat = 0.0;
    if catalyst_kg > 0.0 {
        fed_kg(&mut fed, H2SO4_L, catalyst_kg, t)?;
        p.add(H2SO4_L, catalyst_kg / t.molar(H2SO4_L)?);
    }
    // Water in the charge destroys anhydride first.
    let w = p.mol(WATER).min(p.mol(ANHYDRIDE));
    p.take(WATER, w);
    p.take(ANHYDRIDE, w);
    p.add(ACETIC, 2.0 * w);
    heat -= w * t.settings.enthalpy_kj_per_mol.hydrolysis_anhydride;
    let a = p.mol(SALICYLIC);
    let b = p.mol(ANHYDRIDE);
    let k = aspirin_k(t, temperature_k);
    let x_eq = equilibrium_extent(k, a, b, p.mol(ACETIC), p.mol(ASPIRIN));
    let rate_factor = t.sourced.aspirin.equilibrium[4];
    let gain = 1.0 + (s.catalyst_factor - 1.0) * (catalyst_kg / (0.004 * sa_kg)).min(1.0);
    let tau = tau_at(s.tau_ref_h, s.tau_ref_k, temperature_k, rate_factor) / gain;
    let x = x_eq * (1.0 - (-hours / tau).exp());
    p.take(SALICYLIC, x);
    p.take(ANHYDRIDE, x);
    p.add(ASPIRIN, x);
    p.add(ACETIC, x);
    heat -= x * t.settings.enthalpy_kj_per_mol.aspirin;
    // Above 90 C: aspirin + salicylic acid -> salicylosalicylic acid + acetic acid.
    let over = ((temperature_k - s.salsalate_limit_k) / s.salsalate_scale_k).max(0.0);
    let mut salsalate = 0.0;
    if over > 0.0 {
        let frac = 1.0 - (-s.salsalate_per_h * over * hours).exp();
        salsalate = frac * p.mol(ASPIRIN).min(p.mol(SALICYLIC));
        p.take(ASPIRIN, salsalate);
        p.take(SALICYLIC, salsalate);
        p.add(SALSALATE, salsalate);
        p.add(ACETIC, salsalate);
        heat -= salsalate * t.settings.enthalpy_kj_per_mol.salsalate;
    }
    // Iron: Fe + 3 C7H6O3 -> Fe(C7H5O3)3 + 1.5 H2.
    let mut vapour = Parts::default();
    let mut iron = 0.0;
    if iron_vessel {
        iron = (p.mol(SALICYLIC) * s.iron_fraction / 3.0).min(p.mol(SALICYLIC) / 3.0);
        p.take(SALICYLIC, 3.0 * iron);
        let mut els = BTreeMap::new();
        t.add_elements(&mut els, SALICYLIC, 3.0 * iron)?;
        *els.entry("H".to_owned()).or_default() -= 3.0 * iron;
        els.insert("Fe".to_owned(), iron);
        p.push_unid(UnidentifiedComposition::from_element_mol(
            IRON_LABEL,
            None,
            None,
            els,
            0.0,
            &t.elements,
        )?);
        fed.insert("Fe".to_owned(), iron);
        vapour.add(HYDROGEN, 1.5 * iron);
        heat -= iron * t.settings.enthalpy_kj_per_mol.iron;
    }
    let main = lot(p, OIL_MATERIAL, "ferm2:aspirin", t)?;
    let vap = lot(vapour, VAPOUR_MATERIAL, "ferm2:aspirin", t)?;
    finish(
        &[salicylic, anhydride],
        fed,
        vec![(Role::Main, main), (Role::Vapour, vap)],
        heat,
        vec![
            ("conversion", x / a.max(1e-12)),
            ("equilibrium_extent_mol", x_eq),
            ("salsalate_mol", salsalate),
            ("iron_mol", iron),
        ],
        t,
    )
}

/// Pour the acetylation mixture into water: the anhydride is destroyed, the aspirin
/// crystallises on cooling to `temperature_k`.
pub fn drown(
    mix: &OrganicLot,
    water_kg: f64,
    temperature_k: f64,
    t: &Tables,
) -> Result<Run, PharmaError> {
    t.check_water(water_kg)?;
    t.check_temperature(temperature_k)?;
    require(water_kg > 0.0, "no_water")?;
    let mut p = Parts::of(mix);
    let mut fed = Fed::new();
    let n_w = fed_kg(&mut fed, WATER, water_kg, t)?;
    p.add(WATER, n_w);
    let n = p.mol(ANHYDRIDE).min(p.mol(WATER));
    p.take(ANHYDRIDE, n);
    p.take(WATER, n);
    p.add(ACETIC, 2.0 * n);
    let heat = -n * t.settings.enthalpy_kj_per_mol.hydrolysis_anhydride;
    let (crystals, liquor) = crystallise(&p, temperature_k, t.settings.crystals.entrainment, t)?;
    let main = lot(crystals, CRUDE_MATERIAL, "ferm2:drown", t)?;
    let liq = lot(liquor, LIQUOR_MATERIAL, "ferm2:drown", t)?;
    finish(
        &[mix],
        fed,
        vec![(Role::Main, main), (Role::Liquor, liq)],
        heat,
        vec![("anhydride_destroyed_mol", n)],
        t,
    )
}

/// Methyl salicylate from salicylic acid and methanol with sulfuric acid.
pub fn esterify(
    salicylic: &OrganicLot,
    methanol: &OrganicLot,
    catalyst_kg: f64,
    temperature_k: f64,
    hours: f64,
    t: &Tables,
) -> Result<Run, PharmaError> {
    let s = &t.settings.ester;
    t.check_temperature(temperature_k)?;
    t.check_hours(hours)?;
    require(
        temperature_k >= s.min_k && temperature_k <= s.max_k,
        "temperature_out_of_range",
    )?;
    require(
        catalyst_kg.is_finite() && catalyst_kg >= 0.0,
        "catalyst_out_of_range",
    )?;
    let mut p = Parts::of(salicylic);
    p.merge(Parts::of(methanol));
    let a = p.mol(SALICYLIC);
    let b = p.mol(METHANOL);
    require(a > 0.0, "no_salicylic_acid")?;
    require(b > 0.0, "no_methanol")?;
    let sa_kg = a * t.molar(SALICYLIC)?;
    require(
        catalyst_kg <= s.max_catalyst_fraction * sa_kg,
        "catalyst_too_much",
    )?;
    let mut fed = Fed::new();
    if catalyst_kg > 0.0 {
        fed_kg(&mut fed, H2SO4_L, catalyst_kg, t)?;
        p.add(H2SO4_L, catalyst_kg / t.molar(H2SO4_L)?);
    }
    let x_eq = equilibrium_extent(s.k_eq, a, b, p.mol(METHYL_SALICYLATE), p.mol(WATER));
    let gain = 1.0 + s.catalyst_gain * catalyst_kg / sa_kg;
    let tau = tau_at(s.tau_h, s.tau_ref_k, temperature_k, s.q10) / gain;
    let x = x_eq * (1.0 - (-hours / tau).exp());
    p.take(SALICYLIC, x);
    p.take(METHANOL, x);
    p.add(METHYL_SALICYLATE, x);
    p.add(WATER, x);
    let heat = -x * t.settings.enthalpy_kj_per_mol.ester;
    let main = lot(p, OIL_MATERIAL, "ferm2:ester", t)?;
    finish(
        &[salicylic, methanol],
        fed,
        vec![(Role::Main, main)],
        heat,
        vec![("conversion", x / a), ("equilibrium_conversion", x_eq / a)],
        t,
    )
}

// ---------------------------------------------------------------- ether

/// Ether by Boullay's continuous process: alcohol runs into hot sulfuric acid
/// (`acid_kg`, 96 %) over `hours`; above the best range ethylene, acetaldehyde and
/// sulfur dioxide take their share.
pub fn etherify(
    alcohol: &OrganicLot,
    acid_kg: f64,
    temperature_k: f64,
    hours: f64,
    t: &Tables,
) -> Result<Run, PharmaError> {
    let s = &t.settings.ether;
    t.check_charge(acid_kg)?;
    t.check_temperature(temperature_k)?;
    t.check_hours(hours)?;
    let mut p = Parts::of(alcohol);
    let n_et = p.mol(ETHANOL);
    require(n_et > 0.0, "no_ethanol")?;
    let alcohol_kg = t.mass_kg(alcohol)?;
    let mut fed = Fed::new();
    let n_acid = fed_kg(&mut fed, H2SO4_L, acid_kg * 0.96, t)?;
    let n_acid_water = fed_kg(&mut fed, WATER, acid_kg * 0.04, t)?;
    // How much of the alcohol the acid and the feed rate let through.
    let temp_factor = ((temperature_k - s.no_conversion_k)
        / (s.full_conversion_k - s.no_conversion_k))
        .clamp(0.0, 1.0);
    let cap_factor = (s.acid_capacity_ratio * acid_kg / alcohol_kg).min(1.0);
    let feed_factor = (s.max_feed_per_acid_h * acid_kg * hours / alcohol_kg).min(1.0);
    let over = (temperature_k - s.high_k).max(0.0);
    let (mut s_y, mut s_o) = (
        s.base_ethylene + s.ethylene_per_k * over,
        s.base_aldehyde + s.aldehyde_per_k * over,
    );
    if s_y + s_o > s.max_side {
        let f = s.max_side / (s_y + s_o);
        s_y *= f;
        s_o *= f;
    }
    let s_e = 1.0 - s_y - s_o;
    let mut n_conv = temp_factor * cap_factor * feed_factor * n_et;
    // The acid is spent by the oxidation: not more than 90 % of it.
    if n_conv * s_o > 0.9 * n_acid {
        n_conv = 0.9 * n_acid / s_o;
    }
    let n_ether = n_conv * s_e / 2.0;
    let n_y = n_conv * s_y;
    let n_o = n_conv * s_o;
    p.take(ETHANOL, n_conv);
    let water_made = n_ether + n_y + 2.0 * n_o;
    p.add(ETHER, n_ether);
    p.add(ETHYLENE, n_y);
    p.add(ACETALDEHYDE, n_o);
    p.add(SO2, n_o);
    p.add(WATER, water_made);
    p.add(H2SO4_L, n_acid - n_o);
    p.add(WATER, n_acid_water);
    let en = &t.settings.enthalpy_kj_per_mol;
    let heat = -(n_ether * en.ether + n_y * en.ethylene + n_o * en.aldehyde_so2);

    // The pot keeps the acid, its water and a share of the water made; the rest distils.
    let mut pot = Parts::default();
    pot.add(H2SO4_AQ, p.take(H2SO4_L, f64::MAX));
    let water_all = p.take(WATER, f64::MAX);
    let kept = n_acid_water + s.water_retained * water_made;
    pot.add(WATER, kept.min(water_all));
    let mut crude = Parts::default();
    crude.add(WATER, water_all - kept.min(water_all));
    let mut vapour = Parts::default();
    vapour.add(ETHYLENE, p.take(ETHYLENE, f64::MAX));
    let so2 = p.take(SO2, f64::MAX);
    crude.add(SO2, so2 * s.so2_dissolved);
    vapour.add(SO2, so2 * (1.0 - s.so2_dissolved));
    let ether = p.take(ETHER, f64::MAX);
    vapour.add(ETHER, ether * s.evaporation_loss);
    crude.add(ETHER, ether * (1.0 - s.evaporation_loss));
    for r in p.records() {
        let n = p.take(&r, f64::MAX);
        crude.add(&r, n);
    }
    let _ = n_acid_water;
    let crude_lot = lot(crude, CRUDE_ETHER_MATERIAL, "ferm2:ether", t)?;
    let pot_lot = lot(pot, RESIDUE_MATERIAL, "ferm2:ether", t)?;
    let vap = lot(vapour, VAPOUR_MATERIAL, "ferm2:ether", t)?;
    finish(
        &[alcohol],
        fed,
        vec![
            (Role::Main, crude_lot),
            (Role::Residue, pot_lot),
            (Role::Vapour, vap),
        ],
        heat,
        vec![
            ("conversion", n_conv / n_et),
            ("ether_share", s_e),
            ("ethylene_share", s_y),
            ("aldehyde_share", s_o),
        ],
        t,
    )
}

// ---------------------------------------------------------------- chloroform

/// Chloroform from alcohol and/or acetone and bleaching powder in `water_kg` of water,
/// distilled over when the reaction is done. Above the cooling temperature the
/// hypochlorite decomposes into chloride and oxygen.
pub fn chloroform_run(
    substrate: &OrganicLot,
    powder: &OrganicLot,
    water_kg: f64,
    temperature_k: f64,
    hours: f64,
    t: &Tables,
) -> Result<Run, PharmaError> {
    let s = &t.settings.chloroform;
    t.check_water(water_kg)?;
    t.check_hours(hours)?;
    require(
        temperature_k >= s.min_k && temperature_k <= s.max_k,
        "temperature_out_of_range",
    )?;
    let mut p = Parts::of(substrate);
    p.merge(Parts::of(powder));
    let n_comp = p.mol(BLEACH_COMPOUND);
    require(n_comp > 0.0, "no_bleaching_powder")?;
    let n_eth = p.mol(ETHANOL);
    let n_ace = p.mol(ACETONE);
    require(n_eth + n_ace > 0.0, "no_substrate")?;
    let mut fed = Fed::new();
    let n_w = fed_kg(&mut fed, WATER, water_kg, t)?;
    p.add(WATER, n_w);
    let en = &t.settings.enthalpy_kj_per_mol;
    let mut heat = 0.0;

    // Hypochlorite that decomposes before it can work: CaCl2O.H2O -> CaCl2 + H2O + 1/2 O2.
    let lam = ((temperature_k - s.loss_start_k) / (s.loss_full_k - s.loss_start_k)).clamp(0.0, 1.0)
        * s.loss_max;
    let lost = lam * n_comp;
    p.take(BLEACH_COMPOUND, lost);
    p.add(CACL2, lost);
    p.add(WATER, lost);
    let mut vapour = Parts::default();
    vapour.add(O2, lost / 2.0);
    heat -= lost * en.hypochlorite_loss;
    let n_av = n_comp - lost;

    let tau = tau_at(s.tau_h, s.tau_ref_k, temperature_k, s.q10);
    let gamma = 1.0 - (-hours / tau).exp();
    let (ye, ya) = (s.ethanol_yield, s.acetone_yield);
    let need_e = ye * 4.0 + (1.0 - ye) * 2.0;
    let need_a = 3.0 * ya;
    let want = gamma * (n_eth * need_e + n_ace * need_a);
    let f = if want > n_av { n_av / want } else { 1.0 };
    let (e, a) = (gamma * f * n_eth, gamma * f * n_ace);
    let (e1, e2) = (ye * e, (1.0 - ye) * e);
    // R1: EtOH + 4 Comp -> CHCl3 + 1/2 Ca(HCOO)2 + 5/2 CaCl2 + 5 H2O + Ca(OH)2
    // R2: EtOH + 2 Comp + 1/2 Ca(OH)2 -> 1/2 Ca(OAc)2 + 2 CaCl2 + 4 H2O
    // R3: Me2CO + 3 Comp -> CHCl3 + 1/2 Ca(OAc)2 + 3/2 CaCl2 + 3 H2O + Ca(OH)2
    p.take(ETHANOL, e);
    p.take(ACETONE, a);
    p.take(BLEACH_COMPOUND, 4.0 * e1 + 2.0 * e2 + 3.0 * a);
    p.add(CHLOROFORM, e1 + a);
    p.add(CA_FORMATE, 0.5 * e1);
    p.add(CA_ACETATE, 0.5 * e2 + 0.5 * a);
    p.add(CACL2, 2.5 * e1 + 2.0 * e2 + 1.5 * a);
    p.add(WATER, 5.0 * e1 + 4.0 * e2 + 3.0 * a);
    p.add(CAOH2, e1 + a);
    let lime = p.mol(CAOH2) - 0.5 * e2;
    require(lime >= -1e-12, "lime_shortage")?;
    p.set(CAOH2, lime.max(0.0));
    heat -=
        e1 * en.chloroform_from_ethanol + a * en.chloroform_from_acetone + e2 * en.chloroform_side;

    // Distillation: the chloroform, unreacted substrate and the water it carries.
    let mut crude = Parts::default();
    let chl = p.take(CHLOROFORM, f64::MAX);
    crude.add(CHLOROFORM, chl);
    let carry = (s.water_carry * chl * t.molar(CHLOROFORM)? / t.molar(WATER)?).min(p.mol(WATER));
    crude.add(WATER, p.take(WATER, carry));
    for r in [ETHANOL, ACETONE] {
        let n = p.take(r, f64::MAX);
        crude.add(r, n);
    }
    let residue = lot(p, RESIDUE_MATERIAL, "ferm2:chloroform", t)?;
    let crude_lot = lot(crude, CRUDE_CHLOROFORM_MATERIAL, "ferm2:chloroform", t)?;
    let vap = lot(vapour, VAPOUR_MATERIAL, "ferm2:chloroform", t)?;
    finish(
        &[substrate, powder],
        fed,
        vec![
            (Role::Main, crude_lot),
            (Role::Residue, residue),
            (Role::Vapour, vap),
        ],
        heat,
        vec![
            ("chlorine_lost_fraction", lam),
            ("chloroform_mol", e1 + a),
            ("chlorine_limited", f64::from(u8::from(f < 1.0))),
        ],
        t,
    )
}

// ---------------------------------------------------------------- rectifying

/// Boiling point of a record in the pot, K: from the settings, azeotropic ethanol with
/// chloroform, `None` for what does not boil off.
fn boiling_point(p: &Parts, record: &str, t: &Tables) -> f64 {
    if record == ETHANOL && p.mol(CHLOROFORM) > 0.0 {
        return t.settings.rectify.azeotrope_k;
    }
    t.settings
        .boiling_point_k
        .get(record)
        .copied()
        .unwrap_or(700.0)
}

/// Distil, collecting what boils between `low_k` and `high_k` as the main cut; what boils
/// lower is the forerun, what is higher stays in the pot. The cuts overlap by `width_k`.
pub fn rectify(
    crude: &OrganicLot,
    low_k: f64,
    high_k: f64,
    t: &Tables,
) -> Result<Run, PharmaError> {
    let r = &t.settings.rectify;
    require(
        low_k.is_finite()
            && high_k.is_finite()
            && low_k >= r.min_cut_k
            && high_k <= r.max_cut_k
            && low_k < high_k,
        "cut_out_of_range",
    )?;
    let mut p = Parts::of(crude);
    let mut fore = Parts::default();
    let mut main = Parts::default();
    let mut vapour = Parts::default();
    let w = r.width_k;
    let chl_present = p.mol(CHLOROFORM) > 0.0;
    for rec in p.records() {
        let n = p.mol(&rec);
        let bp = boiling_point(&p, &rec, t);
        let above_low = logistic((bp - low_k) / w);
        let below_high = logistic((high_k - bp) / w);
        let f_fore = 1.0 - above_low;
        let f_main = above_low * below_high;
        let mut to_main = n * f_main;
        if rec == ETHANOL && chl_present {
            // The azeotrope holds only so much alcohol.
            let chl_main = p.mol(CHLOROFORM)
                * logistic((t.settings.boiling_point_k[CHLOROFORM] - low_k) / w)
                * logistic((high_k - t.settings.boiling_point_k[CHLOROFORM]) / w);
            let cap = r.azeotrope_ethanol_fraction / (1.0 - r.azeotrope_ethanol_fraction)
                * chl_main
                * t.molar(CHLOROFORM)?
                / t.molar(ETHANOL)?;
            to_main = to_main.min(cap);
        }
        let to_fore = n * f_fore;
        let loss = if bp < r.loss_below_k {
            to_main * r.condenser_loss
        } else {
            0.0
        };
        main.add(&rec, to_main - loss);
        vapour.add(&rec, loss);
        fore.add(&rec, to_fore);
        p.set(&rec, n - to_main - to_fore);
    }
    for u in p.take_all_unid() {
        p.push_unid(u);
    }
    let pot = lot(p, RESIDUE_MATERIAL, "ferm2:rectify", t)?;
    let main_lot = lot(main, OIL_MATERIAL, "ferm2:rectify", t)?;
    let fore_lot = lot(fore, OIL_MATERIAL, "ferm2:rectify", t)?;
    let vap = lot(vapour, VAPOUR_MATERIAL, "ferm2:rectify", t)?;
    finish(
        &[crude],
        Fed::new(),
        vec![
            (Role::Main, main_lot),
            (Role::Forerun, fore_lot),
            (Role::Residue, pot),
            (Role::Vapour, vap),
        ],
        0.0,
        vec![],
        t,
    )
}
