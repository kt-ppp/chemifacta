//! Glue and gelatin (Bogue 1922): washing, liming, deliming, the ossein of bones, boiling in
//! runs, clarifying, boiling down and drying.
//!
//! Collagen goes into the liquor as gelatin and the gelatin in hot solution breaks down, both
//! first order, so a run gives most at a time that depends on its temperature. The jelly
//! strength of a product is the share of intact gelatin in its dry matter (Bogue: strength is
//! proportional to the unhydrolysed protein).
//!
//! [simplification] Collagen, gelatin and the break-down products have one analysis; no
//! ammonia is given off; the heats of the protein reactions and of the neutralisations are not
//! counted. Heat is what warms the charge and boils off water.

use serde::{Deserialize, Serialize};

use super::*;

/// Molar gas constant, J/(mol K).
const R: f64 = 8.314_462_618;

fn q10(per_10k: f64, temperature_k: f64, at_k: f64) -> f64 {
    per_10k.powf((temperature_k - at_k) / 10.0)
}

/// Rate at which dissolved gelatin loses its strength, 1/h.
pub fn degradation_per_hour(temperature_k: f64) -> Result<f64, ProvisionError> {
    let s = &settings()?.sourced;
    let [k1, k2] = s.degradation_per_hour;
    let [t1, t2] = s.degradation_at_k;
    let energy_over_r = (k1 / k2).ln() / (1.0 / t2 - 1.0 / t1);
    Ok(k1 * (-energy_over_r * (1.0 / temperature_k - 1.0 / t1)).exp())
}

fn extraction_per_hour(temperature_k: f64) -> Result<f64, ProvisionError> {
    let b = &settings()?.boil;
    let at = settings()?.sourced.boil_runs_k[0];
    Ok(b.extract_per_hour * (-b.extract_energy / R * (1.0 / temperature_k - 1.0 / at)).exp())
}

/// Two lots out of an operation, and the heat it took.
#[derive(Debug, Clone, PartialEq)]
pub struct Split {
    /// What goes on to the next step.
    pub kept: Lot,
    /// What leaves it.
    pub drawn: Lot,
    pub heat_j: f64,
}

const STOCKS: [&str; 3] = [HIDE_MATERIAL, BONE_MATERIAL, OSSEIN_MATERIAL];

/// What a wash carries off: salts, acid and lime, dissolved or suspended.
const DISSOLVED: [Chem; 5] = [SALT, CALCIUM_CHLORIDE, MONOCALCIUM, HYDROCHLORIC, LIME];

/// Wash the stock: the dissolved salts, acid and lime leave with the water as the share of the
/// wash in all the water.
pub fn wash(stock: &Lot, water: &Lot) -> Result<Split, ProvisionError> {
    let mut m = mix_of(stock, &STOCKS)?;
    let wash = water_in(Some(water))?;
    let (held, added) = (m.water_kg()?, wash.water_kg()?);
    require(added > 0.0, "no_water")?;
    let share = added / (held + added);
    let mut out = wash;
    for c in DISSOLVED {
        m.move_chemical(&mut out, c, share);
    }
    let kept = m.lot(&stock.material, &stock.origin);
    let drawn = out.lot(WASTE_MATERIAL, "ferm3:wash");
    audit(&[stock, water], &[&kept, &drawn])?;
    Ok(Split {
        kept,
        drawn,
        heat_j: 0.0,
    })
}

/// What the liming did.
#[derive(Debug, Clone, PartialEq)]
pub struct Limed {
    pub split: Split,
    /// Share of the albumins and mucins dissolved out.
    pub mucin_removed: f64,
    /// Share of the collagen lost into the liquor.
    pub collagen_lost: f64,
}

/// Soak the stock in milk of lime. The lime dissolves the albumins and mucins and opens the
/// collagen at the same pace; left long or warm it also eats the collagen. Salt left in the
/// stock hinders the swelling, and with too little lime bacteria spoil more of it.
pub fn lime(
    stock: &Lot,
    lime: &Lot,
    water: &Lot,
    temperature_k: f64,
    days: f64,
) -> Result<Limed, ProvisionError> {
    let s = settings()?;
    range(temperature_k, s.ranges.liming_k, "temperature_out_of_range")?;
    range(days, s.ranges.liming_days, "days_out_of_range")?;
    let mut m = mix_of(stock, &STOCKS)?;
    require(lime.material == LIME_MATERIAL, "wrong_material")?;
    let milk = Mix::of(lime)?;
    let stock_kg = m.total_kg()?;
    require(
        m.matrix_kg(COLLAGEN) + m.matrix_kg(LIMED_COLLAGEN) > 0.0,
        "no_collagen",
    )?;
    let added = water_in(Some(water))?;
    require(added.water_kg()? > 0.0, "no_water")?;
    m.merge(&milk);
    m.merge(&added);

    let l = &s.liming;
    let salt = m.kg(SALT)?;
    let salt_fraction = salt / (salt + m.water_kg()?);
    let swelling = 1.0 / (1.0 + salt_fraction / l.salt_half);
    let strength = (m.kg(LIME)? / (s.sourced.lime_per_stock * stock_kg)).min(1.0);
    let warm = q10(l.q10, temperature_k, 288.15);
    let removed = 1.0 - (-l.mucin_per_day * warm * swelling * strength * days).exp();
    let loss_rate = l.collagen_loss_per_day * warm * (1.0 + l.weak_lime_loss * (1.0 - strength));
    let lost = 1.0 - (-loss_rate * days).exp();

    let mut liquor = Mix::default();
    // The loss falls on opened and unopened collagen alike; what is left opens with the mucins.
    for label in [COLLAGEN, LIMED_COLLAGEN] {
        let gone = m.matrix_kg(label) * lost;
        m.turn(label, DEGRADED, gone);
    }
    m.move_matrix(&mut liquor, DEGRADED, 1.0);
    let opened = m.matrix_kg(COLLAGEN) * removed;
    m.turn(COLLAGEN, LIMED_COLLAGEN, opened);
    m.move_matrix(&mut liquor, MUCIN, removed);

    // The swollen stock keeps part of the milk; the rest is drawn off.
    let solids = m.matrix_kg(COLLAGEN)
        + m.matrix_kg(LIMED_COLLAGEN)
        + m.matrix_kg(MUCIN)
        + m.matrix_kg(TISSUE)
        + m.matrix_kg(FAT);
    let water_kg = m.water_kg()?;
    let held = (solids * l.held_water_per_kg).min(water_kg);
    let drawn_share = 1.0 - held / water_kg;
    for c in [WATER, SALT, CALCIUM_CHLORIDE, LIME] {
        m.move_chemical(&mut liquor, c, drawn_share);
    }

    let kept = m.lot(&stock.material, &stock.origin);
    let drawn = liquor.lot(WASTE_MATERIAL, "ferm3:lime_liquor");
    audit(&[stock, lime, water], &[&kept, &drawn])?;
    Ok(Limed {
        split: Split {
            kept,
            drawn,
            heat_j: 0.0,
        },
        mucin_removed: removed,
        collagen_lost: lost,
    })
}

/// Neutralise the lime left in the stock with dilute hydrochloric acid and wash:
/// Ca(OH)2 + 2 HCl -> CaCl2 + 2 H2O.
pub fn delime(stock: &Lot, acid: &Lot, water: &Lot) -> Result<Split, ProvisionError> {
    let mut m = mix_of(stock, &STOCKS)?;
    require(acid.material == ACID_MATERIAL, "wrong_material")?;
    m.merge(&Mix::of(acid)?);
    let n = (m.mol(HYDROCHLORIC) / 2.0).min(m.mol(LIME));
    m.add(LIME, -n);
    m.add(HYDROCHLORIC, -2.0 * n);
    m.add(CALCIUM_CHLORIDE, n);
    m.add(WATER, 2.0 * n);

    let wash = water_in(Some(water))?;
    require(wash.water_kg()? > 0.0, "no_water")?;
    let held = m.water_kg()?;
    let added = wash.water_kg()?;
    let share = added / (held + added);
    let mut out = Mix::default();
    for c in DISSOLVED {
        m.move_chemical(&mut out, c, share);
    }
    // The wash water passes through; the stock keeps what it held.
    out.merge(&wash);
    let kept = m.lot(&stock.material, &stock.origin);
    let drawn = out.lot(WASTE_MATERIAL, "ferm3:delime");
    audit(&[stock, acid, water], &[&kept, &drawn])?;
    Ok(Split {
        kept,
        drawn,
        heat_j: 0.0,
    })
}

/// Ossein from bones, the leach of the phosphate and the gas.
#[derive(Debug, Clone, PartialEq)]
pub struct Demineralised {
    pub ossein: Lot,
    pub leach: Lot,
    pub gas: Lot,
    /// Share of the bone's mineral matter dissolved.
    pub dissolved: f64,
}

/// Soak crushed bones in dilute hydrochloric acid:
/// CaCO3 + 2 HCl -> CaCl2 + CO2 + H2O, then
/// Ca3(PO4)2 + 4 HCl -> 2 CaCl2 + Ca(H2PO4)2, as far as the acid and the days reach.
pub fn demineralise(
    bone: &Lot,
    acid: &Lot,
    water: &Lot,
    temperature_k: f64,
    days: f64,
) -> Result<Demineralised, ProvisionError> {
    let s = settings()?;
    range(
        temperature_k,
        s.ranges.demineralise_k,
        "temperature_out_of_range",
    )?;
    range(days, s.ranges.demineralise_days, "days_out_of_range")?;
    let mut m = mix_of(bone, &[BONE_MATERIAL])?;
    require(acid.material == ACID_MATERIAL, "wrong_material")?;
    let mut bath = Mix::of(acid)?;
    bath.merge(&water_in(Some(water))?);
    let strength = bath.kg(HYDROCHLORIC)? / bath.total_kg()?;
    range(strength, s.ranges.acid_fraction, "acid_out_of_range")?;

    // The acid creeps in: about two thirds of the way in a week [provisional].
    let reach = 1.0 - (-days / 7.0 * q10(2.0, temperature_k, 288.15)).exp();
    let mineral_before = m.kg(TRICALCIUM)? + m.kg(CHALK)?;
    let mut hcl = bath.mol(HYDROCHLORIC);
    let chalk = (m.mol(CHALK) * reach).min(hcl / 2.0);
    hcl -= 2.0 * chalk;
    let phosphate = (m.mol(TRICALCIUM) * reach).min(hcl / 4.0);

    m.add(CHALK, -chalk);
    m.add(TRICALCIUM, -phosphate);
    bath.add(HYDROCHLORIC, -(2.0 * chalk + 4.0 * phosphate));
    bath.add(CALCIUM_CHLORIDE, chalk + 2.0 * phosphate);
    bath.add(MONOCALCIUM, phosphate);
    bath.add(WATER, chalk);
    let mut gas = Mix::default();
    gas.add(CARBON_DIOXIDE, chalk);

    // The ossein stays swollen with the bath's liquid.
    let solids =
        m.matrix_kg(COLLAGEN) + m.matrix_kg(MUCIN) + m.matrix_kg(TISSUE) + m.matrix_kg(FAT);
    let wanted = solids * s.liming.held_water_per_kg;
    let have = m.water_kg()? + bath.water_kg()?;
    require(have > wanted, "not_enough_water")?;
    let take = ((wanted - m.water_kg()?) / bath.water_kg()?).clamp(0.0, 1.0);
    for c in [WATER, CALCIUM_CHLORIDE, MONOCALCIUM, HYDROCHLORIC] {
        bath.move_chemical(&mut m, c, take);
    }

    let dissolved = 1.0 - (m.kg(TRICALCIUM)? + m.kg(CHALK)?) / mineral_before;
    let ossein = m.lot(OSSEIN_MATERIAL, &bone.origin);
    let leach = bath.lot(LIQUOR_MATERIAL, "ferm3:bone_leach");
    let gas = gas.lot(VAPOUR_MATERIAL, "ferm3:bone_gas");
    audit(&[bone, acid, water], &[&ossein, &leach, &gas])?;
    Ok(Demineralised {
        ossein,
        leach,
        gas,
        dissolved,
    })
}

/// Throw down the phosphate of the bone leach with lime:
/// Ca(H2PO4)2 + Ca(OH)2 -> 2 CaHPO4 + 2 H2O; free acid is neutralised first.
pub fn precipitate_phosphate(leach: &Lot, lime: &Lot) -> Result<Split, ProvisionError> {
    let mut m = mix_of(leach, &[LIQUOR_MATERIAL])?;
    require(m.mol(MONOCALCIUM) > 0.0, "no_phosphate")?;
    require(lime.material == LIME_MATERIAL, "wrong_material")?;
    m.merge(&Mix::of(lime)?);
    let neutral = (m.mol(HYDROCHLORIC) / 2.0).min(m.mol(LIME));
    m.add(LIME, -neutral);
    m.add(HYDROCHLORIC, -2.0 * neutral);
    m.add(CALCIUM_CHLORIDE, neutral);
    m.add(WATER, 2.0 * neutral);
    let n = m.mol(MONOCALCIUM).min(m.mol(LIME));
    m.add(MONOCALCIUM, -n);
    m.add(LIME, -n);
    m.add(WATER, 2.0 * n);
    let mut cake = Mix::default();
    cake.add(DICALCIUM, 2.0 * n);
    m.move_chemical(&mut cake, LIME, 1.0);
    let kept = cake.lot(PHOSPHATE_MATERIAL, "ferm3:phosphate");
    let drawn = m.lot(WASTE_MATERIAL, "ferm3:spent_leach");
    audit(&[leach, lime], &[&kept, &drawn])?;
    Ok(Split {
        kept,
        drawn,
        heat_j: 0.0,
    })
}

/// One boiling run: the stock under hot water, then the liquor drawn off.
pub fn boil(
    stock: &Lot,
    water: &Lot,
    temperature_k: f64,
    hours: f64,
) -> Result<Split, ProvisionError> {
    let s = settings()?;
    range(temperature_k, s.ranges.boil_k, "temperature_out_of_range")?;
    range(hours, s.ranges.boil_hours, "hours_out_of_range")?;
    let mut m = mix_of(stock, &STOCKS)?;
    let added = water_in(Some(water))?;
    require(added.water_kg()? > 0.0, "no_water")?;
    m.merge(&added);
    let b = &s.boil;
    let heat_j = m.total_kg()? * b.liquor_cp * (temperature_k - b.ambient_k).max(0.0);

    let d = degradation_per_hour(temperature_k)?;
    let x = extraction_per_hour(temperature_k)?;
    // Gelatin already dissolved breaks down for the whole run.
    let old = m.matrix_kg(GELATIN);
    m.turn(GELATIN, DEGRADED, old * (1.0 - (-d * hours).exp()));
    for (label, rate) in [(LIMED_COLLAGEN, x), (COLLAGEN, x * b.raw_factor)] {
        let c0 = m.matrix_kg(label);
        let left = (-rate * hours).exp();
        let intact = if (d - rate).abs() > 1e-9 {
            c0 * rate / (d - rate) * ((-rate * hours).exp() - (-d * hours).exp())
        } else {
            c0 * rate * hours * (-rate * hours).exp()
        };
        let dissolved = c0 * (1.0 - left);
        let intact = intact.clamp(0.0, dissolved);
        m.turn(label, GELATIN, intact);
        m.turn(label, DEGRADED, dissolved - intact);
    }

    let mut liquor = Mix::default();
    let soluble = 1.0 - (-x * b.mucin_factor * hours).exp();
    m.move_matrix(&mut liquor, GELATIN, 1.0);
    m.move_matrix(&mut liquor, DEGRADED, 1.0);
    m.move_matrix(&mut liquor, MUCIN, soluble);
    let warm = ((temperature_k - 313.15) / 60.0).clamp(0.0, 1.0);
    m.move_matrix(&mut liquor, FAT, b.fat_into_liquor * warm);
    m.move_matrix(&mut liquor, TISSUE, b.tissue_into_liquor * warm);

    // The residue keeps some liquor, with what is dissolved in it.
    let solids = m.matrix_kg(COLLAGEN)
        + m.matrix_kg(LIMED_COLLAGEN)
        + m.matrix_kg(MUCIN)
        + m.matrix_kg(TISSUE)
        + m.matrix_kg(FAT)
        + m.kg(TRICALCIUM)?
        + m.kg(CHALK)?;
    let water_kg = m.water_kg()?;
    let held = (solids * b.held_water_per_kg).min(0.5 * water_kg);
    let drawn_share = 1.0 - held / water_kg;
    for c in [
        WATER,
        SALT,
        CALCIUM_CHLORIDE,
        MONOCALCIUM,
        HYDROCHLORIC,
        LIME,
    ] {
        m.move_chemical(&mut liquor, c, drawn_share);
    }
    // What the residue holds of the dissolved glue stays for the next run.
    for label in [GELATIN, DEGRADED] {
        liquor.move_matrix(&mut m, label, 1.0 - drawn_share);
    }

    let kept = m.lot(&stock.material, &stock.origin);
    let drawn = liquor.lot(LIQUOR_MATERIAL, "ferm3:run");
    audit(&[stock, water], &[&kept, &drawn])?;
    Ok(Split {
        kept,
        drawn,
        heat_j,
    })
}

/// Mix two liquors of different runs.
pub fn blend(first: &Lot, second: &Lot) -> Result<Lot, ProvisionError> {
    let mut m = mix_of(first, &[LIQUOR_MATERIAL])?;
    m.merge(&mix_of(second, &[LIQUOR_MATERIAL])?);
    let out = m.lot(LIQUOR_MATERIAL, "ferm3:blend");
    audit(&[first, second], &[&out])?;
    Ok(out)
}

/// Strain the liquor through paper pulp and, if phosphoric acid is given, throw down the lime
/// left in it: 3 Ca(OH)2 + 2 H3PO4 -> Ca3(PO4)2 + 6 H2O.
pub fn clarify(liquor: &Lot, acid: Option<&Lot>) -> Result<Split, ProvisionError> {
    let c = &settings()?.clarify;
    let mut m = mix_of(liquor, &[LIQUOR_MATERIAL])?;
    require(
        m.matrix_kg(GELATIN) + m.matrix_kg(DEGRADED) > 0.0,
        "no_gelatin",
    )?;
    let mut cake = Mix::default();
    if let Some(a) = acid {
        require(a.material == PHOSPHORIC_MATERIAL, "wrong_material")?;
        m.merge(&Mix::of(a)?);
        let n = (m.mol(LIME) / 3.0).min(m.mol(PHOSPHORIC) / 2.0);
        m.add(LIME, -3.0 * n);
        m.add(PHOSPHORIC, -2.0 * n);
        m.add(WATER, 6.0 * n);
        cake.add(TRICALCIUM, n);
    }
    m.move_matrix(&mut cake, FAT, c.fat);
    m.move_matrix(&mut cake, TISSUE, c.tissue);
    m.move_matrix(&mut cake, MUCIN, c.mucin);
    m.move_matrix(&mut cake, GELATIN, c.gelatin_loss);
    m.move_matrix(&mut cake, DEGRADED, c.gelatin_loss);
    m.move_chemical(&mut cake, TRICALCIUM, 1.0);
    let kept = m.lot(LIQUOR_MATERIAL, "ferm3:clear");
    let drawn = cake.lot(WASTE_MATERIAL, "ferm3:filter_cake");
    let mut inputs = vec![liquor];
    inputs.extend(acid);
    audit(&inputs, &[&kept, &drawn])?;
    Ok(Split {
        kept,
        drawn,
        heat_j: 0.0,
    })
}

/// Boil the liquor down under reduced pressure to a jelly of the wanted dry share; the gelatin
/// breaks down while the pan runs.
pub fn evaporate(
    liquor: &Lot,
    solids_fraction: f64,
    temperature_k: f64,
) -> Result<Split, ProvisionError> {
    let s = settings()?;
    range(
        temperature_k,
        s.ranges.evaporate_k,
        "temperature_out_of_range",
    )?;
    range(
        solids_fraction,
        s.ranges.solids_fraction,
        "solids_out_of_range",
    )?;
    let mut m = mix_of(liquor, &[LIQUOR_MATERIAL])?;
    let heat_up = m.total_kg()? * s.boil.liquor_cp * (temperature_k - s.boil.ambient_k).max(0.0);
    let d = degradation_per_hour(temperature_k)?;
    let intact = m.matrix_kg(GELATIN);
    m.turn(
        GELATIN,
        DEGRADED,
        intact * (1.0 - (-d * s.evaporate.hours).exp()),
    );
    let dry = m.dry_kg()?;
    let target = dry * (1.0 - solids_fraction) / solids_fraction;
    let water = m.water_kg()?;
    require(water > target, "already_that_strong")?;
    let mut vapour = Mix::default();
    m.move_chemical(&mut vapour, WATER, (water - target) / water);
    let boiled = vapour.water_kg()?;
    let kept = m.lot(JELLY_MATERIAL, "ferm3:jelly");
    let drawn = vapour.lot(VAPOUR_MATERIAL, "ferm3:pan");
    audit(&[liquor], &[&kept, &drawn])?;
    Ok(Split {
        kept,
        drawn,
        heat_j: heat_up + boiled * s.evaporate.latent_j_per_kg,
    })
}

/// Share of intact gelatin in the dry matter.
pub fn intact_share(m: &Mix) -> Result<f64, ProvisionError> {
    let dry = m.dry_kg()?;
    Ok(if dry > 0.0 {
        m.matrix_kg(GELATIN) / dry
    } else {
        0.0
    })
}

/// Cut the set jelly into sheets and dry them in a current of air. A sheet melts in air warmer
/// than its jelly stands, and a liquor too broken down does not set at all.
pub fn dry(jelly: &Lot, air_k: f64) -> Result<Split, ProvisionError> {
    let s = settings()?;
    range(air_k, s.ranges.air_k, "temperature_out_of_range")?;
    let mut m = mix_of(jelly, &[JELLY_MATERIAL])?;
    let intact = intact_share(&m)?;
    require(intact >= s.grade.setting_share, "will_not_set")?;
    require(
        air_k <= s.dry.melt_base_k + s.dry.melt_rise_k * intact,
        "jelly_melts",
    )?;
    // The better the glue, the more water it holds in the same air (Bogue).
    let [low, high] = s.sourced.gelatin_moisture;
    let moisture = low + (high - low) * intact;
    let dry_kg = m.dry_kg()?;
    let target = dry_kg * moisture / (1.0 - moisture);
    let water = m.water_kg()?;
    require(water > target, "already_dry")?;
    let mut vapour = Mix::default();
    m.move_chemical(&mut vapour, WATER, (water - target) / water);
    let boiled = vapour.water_kg()?;
    let kept = m.lot(GELATIN_MATERIAL, "ferm3:sheets");
    let drawn = vapour.lot(VAPOUR_MATERIAL, "ferm3:drying_alley");
    audit(&[jelly], &[&kept, &drawn])?;
    Ok(Split {
        kept,
        drawn,
        heat_j: boiled * s.evaporate.latent_j_per_kg,
    })
}

/// What the tests of a dried lot find.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quality {
    /// Jelly strength on Alexander's scale, g (0 when it does not set).
    pub jelly_g: f64,
    /// Ash, mass fraction of the lot.
    pub ash: f64,
    pub moisture: f64,
    /// Fat, membranes and mucins, mass fraction of the lot.
    pub impurity: f64,
}

/// The grade a dried lot makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grade {
    Photographic,
    Edible,
    Glue,
    Unsaleable,
}

impl Grade {
    pub fn code(self) -> &'static str {
        match self {
            Self::Photographic => "photographic",
            Self::Edible => "edible",
            Self::Glue => "glue",
            Self::Unsaleable => "unsaleable",
        }
    }
}

pub fn quality(lot: &Lot) -> Result<Quality, ProvisionError> {
    let s = settings()?;
    let m = mix_of(lot, &[GELATIN_MATERIAL, JELLY_MATERIAL, LIQUOR_MATERIAL])?;
    let total = m.total_kg()?;
    let intact = intact_share(&m)?;
    let mut ash = 0.0;
    for c in [
        SALT,
        CALCIUM_CHLORIDE,
        LIME,
        CHALK,
        TRICALCIUM,
        DICALCIUM,
        MONOCALCIUM,
        PHOSPHORIC,
    ] {
        ash += m.kg(c)?;
    }
    Ok(Quality {
        jelly_g: if intact >= s.grade.setting_share {
            s.sourced.jelly_grades_g[1] * intact
        } else {
            0.0
        },
        ash: ash / total,
        moisture: m.water_kg()? / total,
        impurity: (m.matrix_kg(FAT) + m.matrix_kg(TISSUE) + m.matrix_kg(MUCIN)) / total,
    })
}

pub fn grade(q: &Quality) -> Result<Grade, ProvisionError> {
    let s = settings()?;
    let g = &s.grade;
    let dried = q.moisture <= s.sourced.gelatin_moisture[1] + 1e-9;
    Ok(if !dried || q.jelly_g < s.sourced.jelly_grades_g[0] {
        Grade::Unsaleable
    } else if q.jelly_g >= g.photographic_jelly_g
        && q.ash <= g.photographic_ash
        && q.impurity <= g.photographic_impurity
    {
        Grade::Photographic
    } else if q.jelly_g >= g.edible_jelly_g
        && q.ash <= s.sourced.edible_ash_max
        && q.impurity <= g.edible_impurity
    {
        Grade::Edible
    } else {
        Grade::Glue
    })
}
