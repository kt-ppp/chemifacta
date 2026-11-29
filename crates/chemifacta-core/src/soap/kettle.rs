//! The soap kettle (FAT1 decisions 3-5): boiling fat with lye
//! (saponification inside its stoichiometric bound), boiling with salt and
//! resting (salting out: a provisional partition of the soap curd over the
//! lye), and taking the soap out. Calcium and magnesium in the liquor take
//! the soap 1:2 as a precipitate wherever soap and liquor meet
//! [simplification: a stoichiometric precipitate, no solubility product].

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::{
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
};

use super::{
    Amounts, Chain, ChainAmount, Error, Ion, MATERIAL_MIX, MATERIAL_SALTED, MATERIAL_SOAP,
    MATERIAL_SPENT_LYE, REAGENT_IMPURITY_RECORD, Solid, add_to, chain_list, check_conserved,
    element_mol_of, params::params, take_proportional, total,
};

/// What one boil did, mol.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Reaction {
    /// Free acid neutralized (by hydroxide, carbonate, bicarbonate).
    pub neutralized_mol: f64,
    /// Bound chains saponified.
    pub saponified_mol: f64,
    pub glycerol_mol: f64,
    /// Carbon dioxide driven off (free acid on bicarbonate).
    pub co2_mol: f64,
    /// Chains taken by calcium and magnesium.
    pub calcium_soap_chains_mol: f64,
    pub magnesium_soap_chains_mol: f64,
    /// Salt and soda ash dissolved.
    pub salt_dissolved_mol: f64,
    pub soda_dissolved_mol: f64,
}

/// What stopped the saponification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Limit {
    /// No fat left to saponify.
    Fat,
    /// No hydroxide left (or no cation to take the soap).
    Alkali,
}

/// Salt dissolves up to halite saturation in the liquor's water, mol per
/// kg: the bundled Pitzer model's NaCl-water solubility at 298.15 K
/// [simplification: the other ions and the temperature do not move it].
pub fn halite_solubility_mol_per_kg(elements: &ElementTable) -> Result<f64, Error> {
    static S: OnceLock<Result<f64, Error>> = OnceLock::new();
    S.get_or_init(|| {
        let mut a = Amounts {
            water: 1.0 / super::molar("H2O", elements)?,
            ..Amounts::default()
        };
        *a.ion_mut(Ion::Sodium) = 8.0;
        *a.ion_mut(Ion::Chloride) = 8.0;
        let (solved, _) = super::causticize::equilibrate(&a, 298.15, elements)?;
        if solved.solid(Solid::Salt) <= 0.0 {
            return Err(Error::Data("halite solubility".into()));
        }
        Ok(solved.ion(Ion::Chloride) / solved.water_kg(elements)?)
    })
    .as_ref()
    .copied()
    .map_err(Clone::clone)
}

/// Soda ash dissolves whole and salt up to saturation; the magnesium ion
/// pairs count as their ions [representation, no chemistry].
pub(crate) fn dissolve(a: &mut Amounts, r: &mut Reaction, e: &ElementTable) -> Result<(), Error> {
    let pair = a.ion(Ion::MagnesiumHydroxide);
    *a.ion_mut(Ion::MagnesiumHydroxide) = 0.0;
    *a.ion_mut(Ion::Magnesium) += pair;
    *a.ion_mut(Ion::Hydroxide) += pair;
    let pair = a.ion(Ion::MagnesiumCarbonate);
    *a.ion_mut(Ion::MagnesiumCarbonate) = 0.0;
    *a.ion_mut(Ion::Magnesium) += pair;
    *a.ion_mut(Ion::Carbonate) += pair;
    if a.water <= 0.0 {
        return Ok(());
    }
    let soda = a.solid(Solid::SodaAsh);
    *a.solid_mut(Solid::SodaAsh) = 0.0;
    *a.ion_mut(Ion::Sodium) += 2.0 * soda;
    *a.ion_mut(Ion::Carbonate) += soda;
    r.soda_dissolved_mol += soda;
    let room = halite_solubility_mol_per_kg(e)? * a.water_kg(e)? - a.ion(Ion::Chloride);
    let salt = a.solid(Solid::Salt).min(room.max(0.0));
    *a.solid_mut(Solid::Salt) -= salt;
    *a.ion_mut(Ion::Sodium) += salt;
    *a.ion_mut(Ion::Chloride) += salt;
    r.salt_dissolved_mol += salt;
    Ok(())
}

/// Cations that can take soap: sodium, then calcium and magnesium, in
/// charge (mol of chains).
fn cation_room(a: &Amounts) -> f64 {
    a.ion(Ion::Sodium) + 2.0 * (a.ion(Ion::Calcium) + a.ion(Ion::Magnesium))
}

/// Soap anions formed (per chain) find their cations: sodium first, then
/// calcium and magnesium as insoluble soaps.
fn pair_soap(a: &mut Amounts, formed: BTreeMap<Chain, f64>, r: &mut Reaction) {
    let mut formed = formed;
    let n = total(&formed);
    let to_sodium = n.min(a.ion(Ion::Sodium));
    for (c, m) in take_proportional(&mut formed, to_sodium) {
        add_to(&mut a.soap, c, m);
    }
    *a.ion_mut(Ion::Sodium) -= to_sodium;
    for ion in [Ion::Calcium, Ion::Magnesium] {
        let chains = total(&formed).min(2.0 * a.ion(ion));
        for (c, m) in take_proportional(&mut formed, chains) {
            let map = if ion == Ion::Calcium {
                r.calcium_soap_chains_mol += m;
                &mut a.calcium_soap
            } else {
                r.magnesium_soap_chains_mol += m;
                &mut a.magnesium_soap
            };
            add_to(map, c, m / 2.0);
        }
        *a.ion_mut(ion) -= chains / 2.0;
    }
}

/// Calcium and magnesium of the liquor take the dissolved sodium soap 1:2
/// (stoichiometric precipitate [simplification]); calcium first.
pub(crate) fn precipitate_hardness(a: &mut Amounts, r: &mut Reaction) {
    for ion in [Ion::Calcium, Ion::Magnesium] {
        let chains = total(&a.soap).min(2.0 * a.ion(ion));
        if chains <= 0.0 {
            continue;
        }
        for (c, m) in take_proportional(&mut a.soap, chains) {
            let map = if ion == Ion::Calcium {
                r.calcium_soap_chains_mol += m;
                &mut a.calcium_soap
            } else {
                r.magnesium_soap_chains_mol += m;
                &mut a.magnesium_soap
            };
            add_to(map, c, m / 2.0);
        }
        *a.ion_mut(ion) -= chains / 2.0;
        *a.ion_mut(Ion::Sodium) += chains;
    }
}

/// The boil at the stoichiometric bound [simplification: no rate]: free
/// acid neutralized by hydroxide, then carbonate (to bicarbonate), then
/// bicarbonate (carbon dioxide off); bound chains saponified by the
/// hydroxide left; the soap takes sodium (then calcium, magnesium); the
/// backbone of each three saponified chains becomes a glycerol.
pub(crate) fn react(a: &mut Amounts, r: &mut Reaction) -> Limit {
    if a.water > 0.0 {
        // Free acid on hydroxide: RCOOH + OH- -> RCOO- + H2O.
        let n = total(&a.acid)
            .min(a.ion(Ion::Hydroxide))
            .min(cation_room(a));
        if n > 0.0 {
            let formed = take_proportional(&mut a.acid, n);
            *a.ion_mut(Ion::Hydroxide) -= n;
            a.water += n;
            pair_soap(a, formed, r);
            r.neutralized_mol += n;
        }
        // On carbonate: RCOOH + CO3-- -> RCOO- + HCO3-.
        let n = total(&a.acid)
            .min(a.ion(Ion::Carbonate))
            .min(cation_room(a));
        if n > 0.0 {
            let formed = take_proportional(&mut a.acid, n);
            *a.ion_mut(Ion::Carbonate) -= n;
            *a.ion_mut(Ion::Bicarbonate) += n;
            pair_soap(a, formed, r);
            r.neutralized_mol += n;
        }
        // On bicarbonate: RCOOH + HCO3- -> RCOO- + CO2 + H2O; the carbon
        // dioxide leaves the boiling kettle [simplification].
        let n = total(&a.acid)
            .min(a.ion(Ion::Bicarbonate))
            .min(cation_room(a));
        if n > 0.0 {
            let formed = take_proportional(&mut a.acid, n);
            *a.ion_mut(Ion::Bicarbonate) -= n;
            a.water += n;
            r.co2_mol += n;
            pair_soap(a, formed, r);
            r.neutralized_mol += n;
        }
        // Bound chains: RCO-(glyceryl/3) + OH- -> RCOO- + glycerol/3.
        let n = total(&a.acyl)
            .min(a.ion(Ion::Hydroxide))
            .min(cation_room(a));
        if n > 0.0 {
            let formed = take_proportional(&mut a.acyl, n);
            *a.ion_mut(Ion::Hydroxide) -= n;
            a.glyceryl -= n / 3.0;
            if a.glyceryl < 1e-300 || total(&a.acyl) == 0.0 {
                a.glyceryl = 0.0;
            }
            a.glycerol += n / 3.0;
            pair_soap(a, formed, r);
            r.saponified_mol += n;
            r.glycerol_mol += n / 3.0;
        }
    }
    precipitate_hardness(a, r);
    if total(&a.acyl) + total(&a.acid) <= 0.0 {
        Limit::Fat
    } else {
        Limit::Alkali
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SaponifySettings {
    pub temperature_k: f64,
    pub hold_s: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaponifyResult {
    pub product: Lot,
    pub reaction: Reaction,
    pub limit: Limit,
    /// Bound and free chains left (fat not saponified), by chain.
    pub fat_left: Vec<ChainAmount>,
    /// Gas off to the room, mol by formula.
    pub off_gas_mol: BTreeMap<String, f64>,
    /// The rate is not evaluated: the result is the bound.
    pub kinetics_evaluated: bool,
}

fn boil(
    kettle: &Lot,
    material: &str,
    origin: &str,
    elements: &ElementTable,
) -> Result<SaponifyResult, Error> {
    let mut a = Amounts::of(kettle, elements)?;
    let mut r = Reaction::default();
    dissolve(&mut a, &mut r, elements)?;
    let limit = react(&mut a, &mut r);
    // Exact zero for a glyceride backbone left without its chains.
    if total(&a.acyl) == 0.0 {
        a.glyceryl = 0.0;
    }
    let product = a.lot(material, origin);
    let off_gas_mol = if r.co2_mol > 0.0 {
        BTreeMap::from([("CO2".to_owned(), r.co2_mol)])
    } else {
        BTreeMap::new()
    };
    let gone = element_mol_of(&off_gas_mol, elements)?;
    check_conserved(&[kettle], &[&product], &gone, "saponify", elements)?;
    let mut fat_left = a.acyl.clone();
    for (c, n) in &a.acid {
        add_to(&mut fat_left, *c, *n);
    }
    Ok(SaponifyResult {
        product,
        reaction: r,
        limit,
        fat_left: chain_list(&fat_left),
        off_gas_mol,
        kinetics_evaluated: false,
    })
}

/// Boil the kettle (fat and lye) at `temperature_k` for the hold: the
/// stoichiometric bound of the saponification.
pub fn saponify(
    kettle: &Lot,
    settings: SaponifySettings,
    elements: &ElementTable,
) -> Result<SaponifyResult, Error> {
    let p = &params()?.saponify;
    if !(settings.temperature_k.is_finite()
        && (p.minimum_k..=p.maximum_k).contains(&settings.temperature_k))
    {
        return Err(Error::Range("kettle temperature outside the liquid lye"));
    }
    if !(settings.hold_s.is_finite() && settings.hold_s >= 0.0) {
        return Err(Error::Input("hold must be nonnegative"));
    }
    let material = if kettle.material == MATERIAL_SALTED {
        MATERIAL_SALTED
    } else {
        MATERIAL_MIX
    };
    boil(kettle, material, "saponify", elements)
}

/// Time saponifying needs: bringing the kettle up and the hold, s.
pub fn saponify_seconds(hold_s: f64) -> Result<f64, Error> {
    Ok(params()?.saponify.heat_up_s + hold_s.max(0.0))
}

/// Whether the soap of a liquor grains, and the numbers it is judged by.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Graining {
    pub grained: bool,
    /// Sodium of the liquor, mol per kg of its water.
    pub sodium_mol_per_kg: f64,
    /// The soap's threshold [provisional].
    pub threshold_mol_per_kg: f64,
}

pub fn graining(a: &Amounts, elements: &ElementTable) -> Result<Graining, Error> {
    let p = &params()?.salting;
    let soap = total(&a.soap);
    let water_kg = a.water_kg(elements)?;
    let sodium = if water_kg > 0.0 {
        a.ion(Ion::Sodium) / water_kg
    } else {
        0.0
    };
    let threshold = if soap > 0.0 {
        a.soap
            .iter()
            .map(|(c, n)| {
                n * if c.carbons <= p.short_chain_maximum_carbons {
                    p.grain_short_mol_per_kg
                } else {
                    p.grain_long_mol_per_kg
                }
            })
            .sum::<f64>()
            / soap
    } else {
        0.0
    };
    Ok(Graining {
        grained: soap > 0.0 && water_kg > 0.0 && sodium >= threshold,
        sodium_mol_per_kg: sodium,
        threshold_mol_per_kg: threshold,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SaltSettings {
    /// Resting after the boil, s.
    pub rest_s: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaltResult {
    pub boil: SaponifyResult,
    pub graining: Graining,
    /// Salt weighed in, mol.
    pub salt_mol: f64,
}

/// Boil the kettle with salt (taken from a salt lot) and let it rest.
pub fn salt_out(
    kettle: &Lot,
    salt: &Lot,
    settings: SaltSettings,
    elements: &ElementTable,
) -> Result<SaltResult, Error> {
    if !(settings.rest_s.is_finite() && settings.rest_s >= 0.0) {
        return Err(Error::Input("rest must be nonnegative"));
    }
    let s = Amounts::of(salt, elements)?;
    let salt_mol = s.solid(Solid::Salt);
    let only_salt = Amounts {
        solids: {
            let mut x = [0.0; super::SOLIDS.len()];
            x[Solid::Salt as usize] = salt_mol;
            x
        },
        ..Amounts::default()
    };
    if salt_mol <= 0.0 || s != only_salt {
        return Err(Error::Input("salt out with common salt"));
    }
    let k = Amounts::of(kettle, elements)?;
    if total(&k.soap) + k.fat_chains() <= 0.0 {
        return Err(Error::Input("nothing to salt out"));
    }
    let mixed = k.plus(&s).lot(MATERIAL_MIX, "salt-out");
    check_conserved(
        &[kettle, salt],
        &[&mixed],
        &BTreeMap::new(),
        "salt out",
        elements,
    )?;
    let boil = boil(&mixed, MATERIAL_SALTED, "salt-out", elements)?;
    let graining = graining(&Amounts::of(&boil.product, elements)?, elements)?;
    Ok(SaltResult {
        boil,
        graining,
        salt_mol,
    })
}

/// ELEC2d: boil and grain a kettle whose liquor already holds the salt (bought
/// cell liquor), with none weighed in.
pub(crate) fn salt_out_dissolved(
    kettle: &Lot,
    elements: &ElementTable,
) -> Result<SaltResult, Error> {
    let k = Amounts::of(kettle, elements)?;
    if total(&k.soap) + k.fat_chains() <= 0.0 {
        return Err(Error::Input("nothing to salt out"));
    }
    let boil = boil(kettle, MATERIAL_SALTED, "salt-out", elements)?;
    let graining = graining(&Amounts::of(&boil.product, elements)?, elements)?;
    Ok(SaltResult {
        boil,
        graining,
        salt_mol: 0.0,
    })
}

/// Time salting out needs: the boil with salt and the rest, s.
pub fn salt_seconds(rest_s: f64) -> Result<f64, Error> {
    Ok(params()?.salting.boil_s + rest_s.max(0.0))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TakeOutResult {
    pub soap: Lot,
    /// The lye drawn off from under a grained curd.
    pub spent_lye: Option<Lot>,
    pub graining: Graining,
    /// Share of the liquor's water held in the curd.
    pub liquor_in_curd: f64,
}

/// Take the soap out of the kettle. A salted batch that grained parts into
/// the curd (soap, the fat left, the unsaponifiable matter and the liquor its
/// water holds) and the lye under it (the rest of the liquor, a little soap
/// and what settled); otherwise the whole kettle is the soap (a soap that
/// keeps its glycerol and lye).
pub fn take_out(kettle: &Lot, elements: &ElementTable) -> Result<TakeOutResult, Error> {
    let p = &params()?.salting;
    let a = Amounts::of(kettle, elements)?;
    if total(&a.soap) <= 0.0 {
        return Err(Error::Input("no soap in the kettle"));
    }
    let graining = graining(&a, elements)?;
    if !(kettle.material == MATERIAL_SALTED && graining.grained) {
        let soap = a.lot(MATERIAL_SOAP, "take-out");
        check_conserved(&[kettle], &[&soap], &BTreeMap::new(), "take out", elements)?;
        return Ok(TakeOutResult {
            soap,
            spent_lye: None,
            graining,
            liquor_in_curd: 0.0,
        });
    }
    let mut lower = a.clone();
    let mut curd = Amounts::default();
    // Soap: all but a little.
    let keep = total(&lower.soap) * (1.0 - p.soap_left_in_lye);
    curd.soap = take_proportional(&mut lower.soap, keep);
    curd.calcium_soap = std::mem::take(&mut lower.calcium_soap);
    curd.magnesium_soap = std::mem::take(&mut lower.magnesium_soap);
    curd.acyl = std::mem::take(&mut lower.acyl);
    curd.acid = std::mem::take(&mut lower.acid);
    curd.glyceryl = std::mem::take(&mut lower.glyceryl);
    // Unsaponifiable fat matter rises with the curd; minerals and reagent impurities settle.
    let (up, down): (Vec<Component>, Vec<Component>) = lower.inert.iter().cloned().partition(|c| {
        matches!(
            c,
            Component::Unresolved { record, .. } if record != REAGENT_IMPURITY_RECORD
        )
    });
    curd.inert = up;
    lower.inert = down;
    // The curd's water holds the liquor at the lye's composition.
    let water_kg = a.water_kg(elements)?;
    let held = if water_kg > 0.0 {
        (p.curd_water_per_soap * curd.soap_kg(elements)? / water_kg).min(1.0)
    } else {
        0.0
    };
    let liquor = lower.liquor();
    let taken = liquor.scaled(held);
    let left = liquor.scaled(1.0 - held);
    let curd = curd.plus(&taken);
    let lower = Amounts {
        glycerol: left.glycerol,
        water: left.water,
        ions: left.ions,
        ..lower
    };
    let soap = curd.lot(MATERIAL_SOAP, "take-out");
    let spent = lower.lot(MATERIAL_SPENT_LYE, "take-out");
    check_conserved(
        &[kettle],
        &[&soap, &spent],
        &BTreeMap::new(),
        "take out",
        elements,
    )?;
    Ok(TakeOutResult {
        soap,
        spent_lye: Some(spent),
        graining,
        liquor_in_curd: held,
    })
}

/// Time taking the soap out needs, s.
pub fn take_out_seconds() -> Result<f64, Error> {
    Ok(params()?.salting.take_out_s)
}
