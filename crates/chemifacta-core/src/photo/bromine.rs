//! ADV1f-3: bromine from bittern with chlorine and steam, taken up by moist iron borings, and
//! potassium bromide made from the iron liquor (Britannica 11th ed., "Bromine", the continuous
//! process).
//!
//! The ledger of salts does not carry the trace of bromide in a salt works' mother liquor, so it
//! is entered when the bittern is used, as magnesium bromide **from outside**
//! ([`StripReport::outside_input_mol`]); a stripped bittern is never given it twice (the bench
//! marks it as spent). Bromine is free only inside the tower: without enough iron to take it up
//! the run is refused.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    dry_params::dry_params,
    species::{Inv, Sp},
};
use crate::{
    electro::{Error, ledger_scalar},
    element::ElementTable,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StripReport {
    /// Elements entered from outside with the bittern's trace of bromide (Br and Mg), mol.
    pub outside_input_mol: BTreeMap<String, f64>,
    /// Bromide in the bittern, mol.
    pub bromide_mol: f64,
    pub chlorine_mol: f64,
    /// Br2 set free by the chlorine, mol.
    pub bromine_freed_mol: f64,
    /// Br2 the steam carried to the iron, mol.
    pub bromine_taken_mol: f64,
    /// Chlorine more than the bromide could use, which goes to the iron too, mol Cl2.
    pub excess_chlorine_mol: f64,
    pub iron_used_mol: f64,
    /// Enthalpy of Cl2 + 2 Br- = Br2(l) + 2 Cl- at 298.15 K (USGS B2131), J.
    pub displacement_enthalpy_j: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaltReport {
    /// Potassium carbonate used (to the end of precipitation), mol.
    pub carbonate_mol: f64,
    /// Water evaporated from the filtrate, mol.
    pub evaporated_water_mol: f64,
    pub potassium_bromide_mol: f64,
    pub potassium_chloride_mol: f64,
}

/// Enthalpy of Cl2(g) + 2 Br-(aq) = Br2(l) + 2 Cl-(aq), J per mol of Br2.
pub fn displacement_enthalpy_j_per_mol() -> Result<f64, Error> {
    Ok(2.0 * ledger_scalar("usgs.chloride_ion.formation_enthalpy")?
        - 2.0 * ledger_scalar("usgs.bromide_ion.formation_enthalpy")?)
}

/// Bromide that a bittern carries, mol: its chloride mass times the ratio of the settings.
pub fn trace_bromide_mol(bittern: &Inv, elements: &ElementTable) -> Result<f64, Error> {
    let p = dry_params()?;
    let chlorine_kg = bittern.get(Sp::ClMinus) * Sp::ClMinus.kg_per_mol(elements)?;
    Ok(chlorine_kg * p.bromide.bromine_per_chlorine_mass / Sp::BrMinus.kg_per_mol(elements)?)
}

/// Chlorine and steam against hot bittern; the vapour goes to moist iron borings. `steam` is the
/// water that is boiled (it condenses on the iron). Returns the spent bittern, the iron liquor
/// (with the iron left over) and a report.
pub fn strip(
    bittern: &Inv,
    chlorine_mol: f64,
    steam: &Inv,
    iron_mol: f64,
    elements: &ElementTable,
) -> Result<(Inv, Inv, StripReport), Error> {
    let p = dry_params()?;
    let s = &p.stripping;
    let salts = [
        Sp::Water,
        Sp::MgTwo,
        Sp::NaPlus,
        Sp::KPlus,
        Sp::ClMinus,
        Sp::So4,
    ];
    if bittern
        .0
        .iter()
        .any(|(x, n)| *n > 0.0 && !salts.contains(x))
    {
        return Err(Error::Input("not a bittern the tower takes"));
    }
    if bittern.net_charge().abs() > 1e-7 {
        return Err(Error::Input("the liquid is not electrically neutral"));
    }
    let bittern_kg = bittern.mass_kg(elements)?;
    if !(s.minimum_bittern_kg..=s.maximum_bittern_kg).contains(&bittern_kg) {
        return Err(Error::Range("bittern outside the sizes the tower takes"));
    }
    if steam.0.iter().any(|(x, n)| *n > 0.0 && *x != Sp::Water) {
        return Err(Error::Input("the steam is raised from water"));
    }
    let steam_ratio = steam.mass_kg(elements)? / bittern_kg;
    if !(steam_ratio > 0.0 && steam_ratio <= s.maximum_steam_kg_per_kg) {
        return Err(Error::Range("steam outside the tower's working"));
    }
    let bromide = trace_bromide_mol(bittern, elements)?;
    if bromide <= 0.0 {
        return Err(Error::Input("the bittern has no chloride"));
    }
    if !(chlorine_mol.is_finite()
        && chlorine_mol > 0.0
        && chlorine_mol <= s.maximum_chlorine_ratio * bromide / 2.0)
    {
        return Err(Error::Range("chlorine outside the tower's working"));
    }
    let freed = chlorine_mol.min(bromide / 2.0);
    let taken = freed * (1.0 - (-steam_ratio / s.steam_scale_kg_per_kg).exp());
    let excess = chlorine_mol - freed;
    let need = taken + excess;
    if !(iron_mol.is_finite() && iron_mol >= need) {
        return Err(Error::Range("not enough iron to take up the bromine"));
    }

    let mut spent = bittern.clone();
    spent.add(Sp::MgTwo, bromide / 2.0);
    spent.add(Sp::BrMinus, bromide - 2.0 * freed);
    spent.add(Sp::ClMinus, 2.0 * freed);
    spent.add(Sp::Br2, freed - taken);

    let mut liquor = steam.clone();
    liquor.add(Sp::Fe2, need);
    liquor.add(Sp::BrMinus, 2.0 * taken);
    liquor.add(Sp::ClMinus, 2.0 * excess);
    liquor.add(Sp::Iron, iron_mol - need);

    let report = StripReport {
        outside_input_mol: BTreeMap::from([
            ("Br".to_owned(), bromide),
            ("Mg".to_owned(), bromide / 2.0),
        ]),
        bromide_mol: bromide,
        chlorine_mol,
        bromine_freed_mol: freed,
        bromine_taken_mol: taken,
        excess_chlorine_mol: excess,
        iron_used_mol: need,
        displacement_enthalpy_j: freed * displacement_enthalpy_j_per_mol()?,
    };
    Ok((spent, liquor, report))
}

/// Potash is added to the iron liquor until no more precipitate falls [simplification: the end
/// is found exactly], the iron carbonate is filtered off and the filtrate boiled dry. `potash` is
/// the stock solution; what is not used is left in it. Returns the salt, the residue and a report.
pub fn potassium_bromide(liquor: &Inv, potash: &mut Inv) -> Result<(Inv, Inv, SaltReport), Error> {
    let takes = [Sp::Water, Sp::Fe2, Sp::BrMinus, Sp::ClMinus, Sp::Iron];
    if liquor.0.iter().any(|(x, n)| *n > 0.0 && !takes.contains(x)) {
        return Err(Error::Input("not a ferrous bromide liquor"));
    }
    let stock = [Sp::Water, Sp::KPlus, Sp::Co3];
    if potash.0.iter().any(|(x, n)| *n > 0.0 && !stock.contains(x)) {
        return Err(Error::Input("potash is potassium carbonate in water"));
    }
    let iron = liquor.get(Sp::Fe2);
    if iron <= 0.0 {
        return Err(Error::Input("no ferrous salt in the liquor"));
    }
    let have = potash.get(Sp::Co3);
    if have < iron {
        return Err(Error::Range("not enough potash for the iron"));
    }
    let used = iron / have;
    let part = potash.scaled(used);
    *potash = potash.scaled(1.0 - used);

    let mut salt = Inv::default();
    salt.add(Sp::KBr, liquor.get(Sp::BrMinus));
    salt.add(Sp::KCl, liquor.get(Sp::ClMinus));
    let mut residue = Inv::default();
    residue.add(Sp::FeCO3, iron);
    residue.add(Sp::Iron, liquor.get(Sp::Iron));
    let report = SaltReport {
        carbonate_mol: iron,
        evaporated_water_mol: liquor.get(Sp::Water) + part.get(Sp::Water),
        potassium_bromide_mol: salt.get(Sp::KBr),
        potassium_chloride_mol: salt.get(Sp::KCl),
    };
    Ok((salt, residue, report))
}
