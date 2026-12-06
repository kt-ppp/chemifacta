//! The bone-black bed of FERM2-2: a liquor runs through it (colour, organic non-sugars,
//! mineral salts and invert sugar are taken up, acid is neutralised by the carbonate, a worn
//! black tints the liquor), the sweet liquor is washed out with hot water, and the black is
//! dried and burned in the kiln and the decarboniser to make it fit again. What the black has
//! taken up stays in the bed lot until the kiln burns it.

use std::collections::BTreeMap;

use super::{
    ADS_COLOUR, ADS_ORGANIC, CA_LACTATE, CA_OXALATE, CA_SULFITE, CACO3, CARBON, CAS, CASO4,
    CHAR_MATERIAL, CO, CO2, COAG_COLOUR, COAG_ORGANIC, COLOUR, DEPOSIT, FE2O3, FERM1_REMAINDER,
    FRUCTOSE, Fed, FoodError, GLUCOSE, H3PO4, HYDROGEN, IRON_COLOUR, LIQUOR_MATERIAL, N2, NACL, O2,
    ORGANIC, OXALIC, Parts, Role, Run, SO2_AQ, SUCROSE, SULPHIDE_COLOUR, Tables, VAPOUR_MATERIAL,
    WATER, WHITLOCKITE, finish, require,
    sugar::{caramelise, free_acid_eq, inversion_share, invert_sucrose},
};
use crate::{organic::OrganicLot, species::Phase};

/// Mass of the dry black of a bed lot (what is not mobile liquor), kg.
pub fn dry_kg(p: &Parts, t: &Tables) -> Result<f64, FoodError> {
    let mut kg = p.unid().iter().map(|u| u.mass_kg).sum::<f64>();
    for (rec, phase, mol) in p.entries() {
        if !matches!(phase, Phase::Aqueous | Phase::Liquid | Phase::Gas) {
            kg += mol * t.molar(&rec)?;
        }
    }
    Ok(kg)
}

/// How well the black decolourises, 1 for a new one: its constituent carbon against that of
/// a new black, and the clogging by carbon that burning has left in the pores.
pub fn activity(p: &Parts, t: &Tables) -> Result<f64, FoodError> {
    let b = &t.settings.bed;
    let m = dry_kg(p, t)?;
    require(m > 0.0, "empty_lot")?;
    let carbon = p.kg(CARBON, t) / m;
    let deposit = p.unid_mass(DEPOSIT) / m;
    let f_carbon = (carbon / b.carbon_ref).min(1.0).powf(b.carbon_exponent);
    Ok(f_carbon * (-deposit / b.deposit_scale).exp())
}

/// Saturating uptake: a share `r` of the load `m` while the capacity `cap` lasts.
fn uptake(m: f64, r: f64, cap: f64) -> f64 {
    if cap <= 0.0 || m <= 0.0 {
        0.0
    } else {
        cap * (1.0 - (-r * m / cap).exp())
    }
}

fn is_mobile(phase: Phase) -> bool {
    matches!(phase, Phase::Aqueous | Phase::Liquid)
}

// ------------------------------------------------------------------ Filtration

/// Run `liquor` through the bed for `hours` (the filtrate is what comes out). The liquor must
/// be clear. The spent bed keeps what it took up and the pore liquor.
pub fn char_filter(
    liquor: &OrganicLot,
    bed: &OrganicLot,
    liquor_k: f64,
    bed_k: f64,
    hours: f64,
    t: &Tables,
) -> Result<Run, FoodError> {
    let b = &t.settings.bed;
    t.range_check(liquor_k, b.liquor_k, "temperature_out_of_range")?;
    t.range_check(bed_k, b.bed_k, "bed_temperature_out_of_range")?;
    t.range_check(hours, b.hours, "hours_out_of_range")?;
    require(liquor.material == LIQUOR_MATERIAL, "wrong_material")?;
    require(bed.material == CHAR_MATERIAL, "wrong_material")?;
    let mut l = Parts::of(liquor);
    let mut bd = Parts::of(bed);
    for (rec, phase, _) in l.entries() {
        require(phase != Phase::Solid || rec == SUCROSE, "not_clear")?;
    }
    require(l.mol(SUCROSE) > 0.0, "no_sugar")?;
    let liq_kg = l.mass_kg(t)?;
    let bed_dry = dry_kg(&bd, t)?;
    require(bed_dry > 0.0, "empty_lot")?;
    let mut gas = Parts::default();

    // 1. The carbonate of the black neutralises free acid at once.
    let eq = free_acid_eq(&l);
    let mut neutralised = 0.0;
    if eq > 0.0 {
        let u = (eq / 2.0).min(bd.mol_in(CACO3, Phase::Solid));
        let phi = 2.0 * u / eq;
        neutralised = u;
        bd.take_in(CACO3, Phase::Solid, u);
        let n_h = l.take_share(H3PO4, Phase::Aqueous, phi);
        bd.add_in(WHITLOCKITE, Phase::Solid, n_h / 2.0);
        l.add_in(WATER, Phase::Liquid, 1.5 * n_h);
        gas.add_in(CO2, Phase::Gas, 1.5 * n_h);
        let n_o = l.take_share(OXALIC, Phase::Aqueous, phi);
        bd.add_in(CA_OXALATE, Phase::Solid, n_o);
        l.add_in(WATER, Phase::Liquid, n_o);
        gas.add_in(CO2, Phase::Gas, n_o);
        let n_s = l.take_share(SO2_AQ, Phase::Aqueous, phi);
        bd.add_in(CA_SULFITE, Phase::Solid, n_s);
        gas.add_in(CO2, Phase::Gas, n_s);
    }
    // 2. What acid is left inverts the sucrose on the black.
    let acid_mmol = free_acid_eq(&l) * 1000.0 / liq_kg;
    let inverted = if acid_mmol > 0.0 {
        invert_sucrose(&mut l, inversion_share(acid_mmol, liquor_k, hours, t))
    } else {
        0.0
    };
    // 3. Hot black scorches the sugar.
    let mut scorched = 0.0;
    if bed_k > b.scorch_k {
        let share = (b.scorch_per_10k * (bed_k - b.scorch_k) / 10.0).min(b.scorch_cap);
        scorched = caramelise(&mut l, share, t)?;
    }

    // 4. Uptake.
    let act = activity(&bd, t)?;
    let tau = liq_kg / (bed_dry * hours);
    let eta = 1.0 / (1.0 + (tau / b.flow_ref).powi(2));
    let mut taken_colour = 0.0;
    let colour = l.unid_mass(COLOUR);
    if colour > 0.0 {
        let cap = b.capacity_colour * bed_dry * act - bd.unid_mass(ADS_COLOUR);
        let removed = uptake(colour, b.removal_colour * eta, cap);
        taken_colour = removed / colour;
        if let Some(mut u) = l.take_lump_share(COLOUR, taken_colour) {
            u.label = ADS_COLOUR.to_owned();
            bd.push_unid(u);
        }
    }
    let mut taken_organic = 0.0;
    let organic: f64 = [ORGANIC, FERM1_REMAINDER]
        .iter()
        .map(|x| l.unid_mass(x))
        .sum();
    if organic > 0.0 {
        let cap = b.capacity_organic * bed_dry * act - bd.unid_mass(ADS_ORGANIC);
        let removed = uptake(organic, b.removal_organic * eta, cap);
        taken_organic = removed / organic;
        for label in [ORGANIC, FERM1_REMAINDER] {
            if let Some(mut u) = l.take_lump_share(label, taken_organic) {
                u.label = ADS_ORGANIC.to_owned();
                bd.push_unid(u);
            }
        }
    }
    // Mineral salts and acids share one capacity; the chloride is hardly taken at all.
    let salts = [CASO4, H3PO4, OXALIC, CA_LACTATE];
    let m_salt: f64 = salts.iter().map(|r| l.kg_in(r, Phase::Aqueous, t)).sum();
    let mut taken_salts = 0.0;
    if m_salt > 0.0 {
        let loaded: f64 = salts.iter().map(|r| bd.kg_in(r, Phase::Solid, t)).sum();
        let cap = b.capacity_salts * bed_dry * act - loaded;
        let removed = uptake(m_salt, b.removal_salts * eta, cap);
        taken_salts = removed / m_salt;
        for r in salts {
            let n = l.take_share(r, Phase::Aqueous, taken_salts);
            bd.add_in(r, Phase::Solid, n);
        }
    }
    let n = l.take_share(NACL, Phase::Aqueous, b.removal_nacl * eta);
    bd.add_in(NACL, Phase::Solid, n);
    // Invert sugar far more than sucrose.
    let invert_kg = l.kg_in(GLUCOSE, Phase::Aqueous, t) + l.kg_in(FRUCTOSE, Phase::Aqueous, t);
    let mut taken_invert = 0.0;
    if invert_kg > 0.0 {
        let loaded = bd.kg_in(GLUCOSE, Phase::Solid, t) + bd.kg_in(FRUCTOSE, Phase::Solid, t);
        let cap = b.capacity_invert * bed_dry * act - loaded;
        let removed = uptake(invert_kg, b.removal_invert * eta, cap);
        taken_invert = removed / invert_kg;
        for r in [GLUCOSE, FRUCTOSE] {
            let n = l.take_share(r, Phase::Aqueous, taken_invert);
            bd.add_in(r, Phase::Solid, n);
        }
    }
    let n = l.take_share(SUCROSE, Phase::Aqueous, b.removal_sucrose * eta);
    bd.add_in(SUCROSE, Phase::Solid, n);

    // 5. What was in the pores before runs out with the liquor, and the pores fill with the
    // liquor of the end of the run.
    let had_water = bd.kg_in(WATER, Phase::Liquid, t);
    for (rec, phase, mol) in bd.entries() {
        if is_mobile(phase) {
            bd.set_in(&rec, phase, 0.0);
            l.add_in(&rec, phase, mol);
        }
    }
    let stream_kg = l.mass_kg(t)?;
    let pore_kg = b.pore_liquor_per_kg * bed_dry;
    let e = (pore_kg / stream_kg).min(0.9);
    bd.merge(l.scaled(e));
    let mut filtrate = l.scaled(1.0 - e);

    // 6. Worn black tints the liquor with sulphide and iron.
    let limit = t.sourced.char.practice[9];
    let cas_kg = bd.kg(CAS, t);
    let mut leached_cas = 0.0;
    if cas_kg > 0.0 {
        let excess = (cas_kg / bed_dry / limit).powi(2);
        let kg = (b.sulphide_leach * liq_kg * excess).min(b.leach_cap * cas_kg);
        let mol = kg / t.molar(CAS)?;
        bd.take_in(CAS, Phase::Solid, mol);
        filtrate.push_unid(t.lump_of(SULPHIDE_COLOUR, CAS, mol)?);
        leached_cas = mol;
    }
    let fe_kg = bd.kg(FE2O3, t);
    let mut leached_fe = 0.0;
    if fe_kg > 0.0 {
        let excess = fe_kg / bed_dry / b.iron_ref;
        let kg = (b.iron_leach * liq_kg * excess).min(b.leach_cap * fe_kg);
        let mol = kg / t.molar(FE2O3)?;
        bd.take_in(FE2O3, Phase::Solid, mol);
        filtrate.push_unid(t.lump_of(IRON_COLOUR, FE2O3, mol)?);
        leached_fe = mol;
    }

    let heat = if had_water <= 1e-9 {
        b.wetting_kj_per_kg * bed_dry
    } else {
        0.0
    };
    let mut outputs = vec![
        (
            Role::Main,
            filtrate.into_lot(LIQUOR_MATERIAL, "ferm2:filtrate", t)?,
        ),
        (
            Role::Residue,
            bd.into_lot(CHAR_MATERIAL, "ferm2:spent_bed", t)?,
        ),
    ];
    if gas.mass_kg(t)? > 1e-12 {
        outputs.push((Role::Vapour, gas.into_lot(VAPOUR_MATERIAL, "ferm2:gas", t)?));
    }
    finish(
        &[liquor, bed],
        Fed::new(),
        outputs,
        heat,
        vec![
            ("activity", act),
            ("flow_factor", eta),
            ("colour_taken", taken_colour),
            ("organic_taken", taken_organic),
            ("salts_taken", taken_salts),
            ("invert_taken", taken_invert),
            ("carbonate_used_mol", neutralised),
            ("inverted_mol", inverted),
            ("scorched_mol", scorched),
            ("sulphide_leached_mol", leached_cas),
            ("iron_leached_mol", leached_fe),
            ("pore_share", e),
        ],
        t,
    )
}

// ------------------------------------------------------------------ Sweetening off

/// Wash the sweet liquor out of a spent bed with `water_kg` of hot water. The water displaces
/// the pore liquor (all of it only if there is enough), brings most of the adsorbed invert
/// sugar out again, and leaves the colour and the organic matter on the black.
pub fn sweeten_off(
    bed: &OrganicLot,
    water_kg: f64,
    temperature_k: f64,
    t: &Tables,
) -> Result<Run, FoodError> {
    let s = &t.settings.sweeten;
    t.range_check(temperature_k, s.temperature_k, "temperature_out_of_range")?;
    t.check_water(water_kg)?;
    require(water_kg > 0.0, "water_out_of_range")?;
    require(bed.material == CHAR_MATERIAL, "wrong_material")?;
    let mut bd = Parts::of(bed);
    let dry = dry_kg(&bd, t)?;
    let pore = t.settings.bed.pore_liquor_per_kg * dry;
    let mw = bd.kg_in(WATER, Phase::Liquid, t).max(pore);
    let eff = s.displacement * ((temperature_k - 298.15) / 75.0).clamp(0.2, 1.2);
    let e = 1.0 - (-eff * water_kg / mw).exp();
    let mut sweet = Parts::default();
    for (rec, phase, mol) in bd.entries() {
        if phase == Phase::Aqueous {
            bd.set_in(&rec, phase, mol * (1.0 - e));
            sweet.add_in(&rec, phase, mol * e);
        }
    }
    let mut desorbed = 0.0;
    for rec in [GLUCOSE, FRUCTOSE, SUCROSE] {
        let n = bd.take_share(rec, Phase::Solid, s.desorb_invert * e);
        sweet.add_in(rec, Phase::Aqueous, n);
        desorbed += n * t.molar(rec)?;
    }
    let mut fed = Fed::new();
    let n_w = water_kg / t.molar(WATER)?;
    t.add_elements(&mut fed, WATER, n_w)?;
    sweet.add_in(WATER, Phase::Liquid, n_w);
    finish(
        &[bed],
        fed,
        vec![
            (
                Role::Main,
                bd.into_lot(CHAR_MATERIAL, "ferm2:washed_bed", t)?,
            ),
            (
                Role::Liquor,
                sweet.into_lot(LIQUOR_MATERIAL, "ferm2:sweet_water", t)?,
            ),
        ],
        0.0,
        vec![("displaced", e), ("desorbed_kg", desorbed)],
        t,
    )
}

// ------------------------------------------------------------------ Revivification

/// What becomes of organic matter that is heated without air: nitrogen leaves as N2, hydrogen
/// takes the oxygen to water, the oxygen left takes carbon to CO2, and the carbon that is
/// left stays behind. Returns the carbon left and the gases (record, mol).
fn pyrolyse(el: &BTreeMap<String, f64>) -> (f64, Vec<(&'static str, f64)>) {
    let g = |k: &str| el.get(k).copied().unwrap_or(0.0);
    let (c, h, o, n) = (g("C"), g("H"), g("O"), g("N"));
    let mut gases = Vec::new();
    if n > 0.0 {
        gases.push((N2, n / 2.0));
    }
    let w = (h / 2.0).min(o);
    if w > 0.0 {
        gases.push((WATER, w));
    }
    let h_left = h - 2.0 * w;
    if h_left > 1e-15 {
        gases.push((HYDROGEN, h_left / 2.0));
    }
    let o_left = o - w;
    let c2 = c.min(o_left / 2.0).max(0.0);
    if c2 > 0.0 {
        gases.push((CO2, c2));
    }
    let o2_left = o_left - 2.0 * c2;
    if o2_left > 1e-15 {
        gases.push((O2, o2_left / 2.0));
    }
    (c - c2, gases)
}

fn deposit_mol(p: &Parts) -> f64 {
    p.unid()
        .iter()
        .filter(|u| u.label == DEPOSIT)
        .map(|u| u.element_mol.get("C").copied().unwrap_or(0.0))
        .sum()
}

/// Dry and burn a washed bed in the kiln at `kiln_k` for `hours`, then burn the carbon that the
/// burning left in the pores in the decarboniser with `air_kg` of air (only its oxygen is
/// counted). The organic matter chars (more above about 700 K), the calcium sulphate of the
/// black is reduced to sulphide by the carbon that is there, and the air burns first the loose
/// carbon and only then, the hotter the sooner, the carbon that makes the black work.
pub fn revivify(
    bed: &OrganicLot,
    kiln_k: f64,
    hours: f64,
    air_kg: f64,
    t: &Tables,
) -> Result<Run, FoodError> {
    let r = &t.settings.revivify;
    t.range_check(kiln_k, r.kiln_k, "temperature_out_of_range")?;
    t.range_check(hours, r.hours, "hours_out_of_range")?;
    t.range_check(air_kg, r.air_kg, "air_out_of_range")?;
    require(bed.material == CHAR_MATERIAL, "wrong_material")?;
    let mut b = Parts::of(bed);
    let mut gas = Parts::default();
    let mut fed = Fed::new();
    let mut heat = 0.0;

    // Drying.
    let w = b.take_in(WATER, Phase::Liquid, f64::MAX);
    gas.add_in(WATER, Phase::Gas, w);
    heat -= r.vaporisation_kj_per_mol * w;
    for (rec, phase, mol) in b.entries() {
        if phase == Phase::Aqueous {
            b.set_in(&rec, phase, 0.0);
            b.add_in(&rec, Phase::Solid, mol);
        }
    }

    // Charring.
    let share = 1.0 / (1.0 + (-(kiln_k - r.char_mid_k) / r.char_width_k).exp());
    let mut el: BTreeMap<String, f64> = BTreeMap::new();
    let add_el = |rec: &str, n: f64, el: &mut BTreeMap<String, f64>| -> Result<(), FoodError> {
        t.add_elements(el, rec, n)
    };
    for rec in [SUCROSE, GLUCOSE, FRUCTOSE] {
        let n = b.take_share(rec, Phase::Solid, share);
        add_el(rec, n, &mut el)?;
    }
    let n_l = b.take_share(CA_LACTATE, Phase::Solid, share);
    if n_l > 0.0 {
        b.add_in(CACO3, Phase::Solid, n_l);
        let mut rest = BTreeMap::new();
        t.add_elements(&mut rest, CA_LACTATE, n_l)?;
        let mut used = BTreeMap::new();
        t.add_elements(&mut used, CACO3, n_l)?;
        for (k, v) in used {
            *rest.entry(k).or_default() -= v;
        }
        for (k, v) in rest {
            if k != "Ca" && v > 1e-15 {
                *el.entry(k).or_default() += v;
            }
        }
    }
    let n_o = b.take_share(CA_OXALATE, Phase::Solid, share);
    if n_o > 0.0 {
        b.add_in(CACO3, Phase::Solid, n_o);
        gas.add_in(CO, Phase::Gas, n_o);
    }
    for label in [
        ADS_COLOUR,
        ADS_ORGANIC,
        ORGANIC,
        COLOUR,
        FERM1_REMAINDER,
        COAG_ORGANIC,
        COAG_COLOUR,
    ] {
        if let Some(u) = b.take_lump_share(label, share) {
            for (k, v) in u.element_mol {
                *el.entry(k).or_default() += v;
            }
        }
    }
    // Phosphoric acid on the black meets its carbonate.
    let n_p = b.mol_in(H3PO4, Phase::Solid);
    if n_p > 0.0 {
        let u = n_p.min(b.mol_in(CACO3, Phase::Solid) / 1.5);
        b.take_in(H3PO4, Phase::Solid, u);
        b.take_in(CACO3, Phase::Solid, 1.5 * u);
        b.add_in(WHITLOCKITE, Phase::Solid, u / 2.0);
        gas.add_in(CO2, Phase::Gas, 1.5 * u);
        gas.add_in(WATER, Phase::Gas, 1.5 * u);
        heat -= r.vaporisation_kj_per_mol * 1.5 * u;
    }
    let (carbon, gases) = pyrolyse(&el);
    for (rec, n) in gases {
        gas.add_in(rec, Phase::Gas, n);
        if rec == WATER {
            heat -= r.vaporisation_kj_per_mol * n;
        }
    }
    if carbon > 0.0 {
        let mut els = BTreeMap::new();
        els.insert("C".to_owned(), carbon);
        b.push_unid(t.lump(DEPOSIT, els)?);
    }

    // Calcium sulphate reduced by the carbon of the burnt organic matter.
    let k_red = r.sulphate_per_h * ((kiln_k - r.sulphate_ref_k) / r.sulphate_scale_k).exp();
    let red_share = 1.0 - (-k_red * hours).exp();
    let dep = deposit_mol(&b);
    let n_red = (b.mol_in(CASO4, Phase::Solid) * red_share).min(dep / 2.0);
    if n_red > 0.0 {
        b.take_in(CASO4, Phase::Solid, n_red);
        b.add_in(CAS, Phase::Solid, n_red);
        b.take_lump_share(DEPOSIT, 2.0 * n_red / dep);
        gas.add_in(CO2, Phase::Gas, 2.0 * n_red);
        heat -= r.sulphate_reduction_kj_per_mol * n_red;
    }

    // The decarboniser.
    let mut o2 = air_kg * r.o2_mass_fraction / t.molar(O2)?;
    t.add_elements(&mut fed, O2, o2)?;
    let k_d =
        r.burn_deposit_per_h * ((kiln_k - r.burn_deposit_ref_k) / r.burn_deposit_scale_k).exp();
    let dep = deposit_mol(&b);
    let n_bd = (dep * (1.0 - (-k_d * hours).exp())).min(o2);
    if n_bd > 0.0 && dep > 0.0 {
        b.take_lump_share(DEPOSIT, n_bd / dep);
        gas.add_in(CO2, Phase::Gas, n_bd);
        o2 -= n_bd;
        heat += r.burn_kj_per_mol * n_bd;
    }
    let k_c = r.burn_constituent_per_h
        * ((kiln_k - r.burn_constituent_ref_k) / r.burn_constituent_scale_k).exp();
    let n_bc = (b.mol_in(CARBON, Phase::Solid) * (1.0 - (-k_c * hours).exp())).min(o2);
    if n_bc > 0.0 {
        b.take_in(CARBON, Phase::Solid, n_bc);
        gas.add_in(CO2, Phase::Gas, n_bc);
        o2 -= n_bc;
        heat += r.burn_kj_per_mol * n_bc;
    }
    gas.add_in(O2, Phase::Gas, o2);

    let act = activity(&b, t)?;
    let outputs = vec![
        (
            Role::Main,
            b.into_lot(CHAR_MATERIAL, "ferm2:revivified", t)?,
        ),
        (
            Role::Vapour,
            gas.into_lot(VAPOUR_MATERIAL, "ferm2:kiln_gas", t)?,
        ),
    ];
    finish(
        &[bed],
        fed,
        outputs,
        heat,
        vec![
            ("charred", share),
            ("sulphate_reduced_mol", n_red),
            ("deposit_burnt_mol", n_bd),
            ("constituent_burnt_mol", n_bc),
            ("activity", act),
        ],
        t,
    )
}
