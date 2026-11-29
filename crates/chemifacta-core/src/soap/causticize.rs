//! Causticizing (FAT1 decision 2): soda ash and slaked lime stirred in water
//! give a caustic soda lye and a mud of calcium carbonate,
//! Na2CO3 + Ca(OH)2 = 2 NaOH + CaCO3. The pot is solved with the existing
//! aqueous equilibrium (Pitzer activities; calcite, portlandite and halite
//! as the solids). FAT1b.1/FAT1b.2: portlandite's solubility product is the
//! PROC5 constant at 298.15 K with the change in temperature of the pinned
//! USGS PHREEQC llnl.dat analytic laws (data/fat/causticizing-equilibria.toml,
//! [estimate]), so the pot is evaluated up to boiling (100 C); calcite keeps
//! pitzer.dat's analytic law. The mud keeps a provisional share of the liquor.
//! Equilibrium is taken as reached in the stirring time (no rate)
//! [simplification].

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::{
    brine::{self, BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG, BrineInput, BrineOptions, GasBoundary},
    brine_data::BrineDatabase,
    brine_purification::chained_charge_bound,
    element::ElementTable,
    metallurgy::lot::Lot,
    mixture::Mixture,
    pitzer::PitzerDatabase,
    species::{Phase, Species},
    units::{AmountOfSubstance, Temperature},
};

use super::{
    Amounts, Error, IONS, Ion, MATERIAL_LYE, MATERIAL_MUD, SOLIDS, Solid, check_conserved,
    params::params,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CausticizeSettings {
    pub temperature_k: f64,
    /// Stirring before the mud settles, s.
    pub stir_s: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CausticizeResult {
    pub lye: Lot,
    /// None when nothing is left undissolved.
    pub mud: Option<Lot>,
    /// Carbonate charged (soda ash and dissolved), mol.
    pub carbonate_mol: f64,
    /// Calcite formed (the carbonate converted), mol.
    pub calcite_formed_mol: f64,
    /// Sodium of the liquor as hydroxide over hydroxide and carbonate.
    pub causticity: f64,
    pub ph: f64,
    pub ionic_strength_mol_per_kg: f64,
    /// Share of the liquor left in the mud.
    pub liquor_in_mud: f64,
    pub warnings: Vec<String>,
}

/// The bundled equilibria (calcite, halite, water, carbonate), the FAT1b.1
/// supplement (portlandite's temperature change from llnl.dat) and PROC5's
/// (portlandite at 298.15 K, the anchor).
const BASE_EQUILIBRIA: &str = include_str!("../../../../data/brine-equilibria.toml");
pub const CAUSTICIZING_EQUILIBRIA: &str =
    include_str!("../../../../data/fat/causticizing-equilibria.toml");

/// The phase of slaked lime in the pot (PROC5's value at 298.15 K, llnl.dat's
/// change with temperature).
pub const PORTLANDITE_PHASE: &str = "portlandite_anchored";

pub(crate) fn databases() -> Result<&'static (BrineDatabase, PitzerDatabase), Error> {
    static D: OnceLock<Result<(BrineDatabase, PitzerDatabase), Error>> = OnceLock::new();
    D.get_or_init(|| {
        Ok((
            BrineDatabase::with_purification(&format!(
                "{BASE_EQUILIBRIA}\n{CAUSTICIZING_EQUILIBRIA}"
            ))
            .map_err(|e| Error::Data(e.to_string()))?,
            PitzerDatabase::builtin().map_err(|e| Error::Data(e.to_string()))?,
        ))
    })
    .as_ref()
    .map_err(Clone::clone)
}

pub(crate) fn species(formula: &str, phase: Phase, e: &ElementTable) -> Result<Species, Error> {
    Species::parse(formula, phase, e).map_err(|x| Error::Data(x.to_string()))
}

pub(crate) fn put(m: &mut Mixture, s: Species, n: f64) -> Result<(), Error> {
    let have = m.amount(&s).0;
    m.set_amount(s, AmountOfSubstance(have + n))
        .map_err(|e| Error::Data(e.to_string()))
}

/// The pot's liquor and reactive solids as the equilibrium's inventory
/// (soda ash and salt dissolved to their ions).
pub(crate) fn mixture(a: &Amounts, e: &ElementTable) -> Result<Mixture, Error> {
    let mut m = Mixture::new();
    put(&mut m, species("H2O", Phase::Liquid, e)?, a.water)?;
    for ((_, _, formula), n) in IONS.iter().zip(&a.ions) {
        if *n > 0.0 {
            put(&mut m, species(formula, Phase::Aqueous, e)?, *n)?;
        }
    }
    let na = species("Na+", Phase::Aqueous, e)?;
    put(
        &mut m,
        na.clone(),
        2.0 * a.solid(Solid::SodaAsh) + a.solid(Solid::Salt),
    )?;
    put(
        &mut m,
        species("CO3^2-", Phase::Aqueous, e)?,
        a.solid(Solid::SodaAsh),
    )?;
    put(
        &mut m,
        species("Cl-", Phase::Aqueous, e)?,
        a.solid(Solid::Salt),
    )?;
    for (solid, formula) in [(Solid::Portlandite, "Ca(OH)2"), (Solid::Calcite, "CaCO3")] {
        if a.solid(solid) > 0.0 {
            put(&mut m, species(formula, Phase::Solid, e)?, a.solid(solid))?;
        }
    }
    // Drop the zero entries put above.
    let mut out = Mixture::new();
    for (s, n) in m.amounts() {
        if n.0 > 0.0 {
            out.set_amount(s.clone(), *n)
                .map_err(|x| Error::Data(x.to_string()))?;
        }
    }
    Ok(out)
}

/// The equilibrium's inventory back as amounts (liquor and solids).
pub(crate) fn from_mixture(m: &Mixture, e: &ElementTable) -> Result<Amounts, Error> {
    let mut a = Amounts::default();
    let water = species("H2O", Phase::Liquid, e)?;
    let ions: Vec<(Ion, Species)> = IONS
        .iter()
        .map(|(ion, _, f)| Ok((*ion, species(f, Phase::Aqueous, e)?)))
        .collect::<Result<_, Error>>()?;
    let solids: Vec<(Solid, Species)> = SOLIDS
        .iter()
        .map(|(s, _, f)| Ok((*s, species(f, Phase::Solid, e)?)))
        .collect::<Result<_, Error>>()?;
    for (s, n) in m.amounts() {
        if s == &water {
            a.water += n.0;
        } else if let Some((ion, _)) = ions.iter().find(|(_, x)| x == s) {
            *a.ion_mut(*ion) += n.0;
        } else if let Some((solid, _)) = solids.iter().find(|(_, x)| x == s) {
            *a.solid_mut(*solid) += n.0;
        } else {
            return Err(Error::Data(
                "equilibrium species outside the soap model".into(),
            ));
        }
    }
    Ok(a)
}

/// Solve a liquor and its solids at `temperature_k` with the existing
/// equilibrium (calcite, the anchored portlandite, halite).
pub(crate) fn equilibrate(
    a: &Amounts,
    temperature_k: f64,
    e: &ElementTable,
) -> Result<(Amounts, brine::BrineResult), Error> {
    let (db, pitzer) = databases()?;
    let inventory = mixture(a, e)?;
    let bound = chained_charge_bound(&inventory).map_err(|x| Error::Data(x.to_string()))?;
    let result = brine::equilibrate(
        &BrineInput {
            inventory,
            temperature: Temperature(temperature_k),
            gas: GasBoundary::None,
        },
        db,
        pitzer,
        e,
        &BrineOptions {
            enabled_solids: ["calcite", PORTLANDITE_PHASE, "halite"]
                .map(str::to_owned)
                .to_vec(),
            tolerance: 1e-13,
            reuse_activity_state: true,
            input_charge_tolerance_c: bound.max(1e-8),
            ..BrineOptions::default()
        },
    )
    .map_err(|_| Error::Solve("the lye's equilibrium did not converge"))?;
    if result.ionic_strength_mol_per_kg > BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG {
        return Err(Error::Range("lye outside the aqueous equilibrium data"));
    }
    let mut out = from_mixture(&result.inventory, e)?;
    out.inert = a.inert.clone();
    Ok((out, result))
}

/// Stir the pot (soda ash, slaked lime, water; quicklime slakes first) at
/// `temperature_k`, let the mud settle and draw off the clear lye.
pub fn causticize(
    pot: &Lot,
    settings: CausticizeSettings,
    elements: &ElementTable,
) -> Result<CausticizeResult, Error> {
    let p = &params()?.causticize;
    if !(settings.temperature_k.is_finite()
        && (p.minimum_k..=p.maximum_k).contains(&settings.temperature_k))
    {
        return Err(Error::Range(
            "causticizing outside the lime equilibrium data",
        ));
    }
    if !(settings.stir_s.is_finite() && settings.stir_s >= 0.0) {
        return Err(Error::Input("stirring time must be nonnegative"));
    }
    let mut a = Amounts::of(pot, elements)?;
    if a.chains() > 0.0 || a.glyceryl > 0.0 || a.glycerol > 0.0 {
        return Err(Error::Input("not a causticizing charge"));
    }
    // Quicklime slakes in the pot first [simplification: its heat is not
    // evaluated].
    let quick = a.solid(Solid::Quicklime);
    if quick > 0.0 {
        if a.water <= quick {
            return Err(Error::Input("not enough water to slake the lime"));
        }
        a.water -= quick;
        *a.solid_mut(Solid::Portlandite) += quick;
        *a.solid_mut(Solid::Quicklime) = 0.0;
    }
    let water_kg = a.water_kg(elements)?;
    if water_kg <= 0.0 {
        return Err(Error::Input("causticize in water"));
    }
    let carbonate = a.solid(Solid::SodaAsh)
        + a.ion(Ion::Carbonate)
        + a.ion(Ion::Bicarbonate)
        + a.ion(Ion::MagnesiumCarbonate)
        + a.ion(Ion::CarbonDioxide);
    if carbonate / water_kg > p.maximum_carbonate_mol_per_kg {
        return Err(Error::Range("lye outside the aqueous equilibrium data"));
    }
    let calcite_before = a.solid(Solid::Calcite);
    let (solved, eq) = equilibrate(&a, settings.temperature_k, elements)?;
    // Settle: the solids (and inert minerals) with a share of the liquor.
    let liquor = solved.liquor();
    let solids = solved.without_liquor();
    let solids_kg = solids.mass_kg(elements)?;
    let liquor_kg = liquor.mass_kg(elements)?;
    let retained = if solids_kg > 0.0 && liquor_kg > 0.0 {
        (p.mud_liquor_per_solid * solids_kg / liquor_kg).min(1.0)
    } else {
        0.0
    };
    let lye = liquor.scaled(1.0 - retained);
    let mud = if solids_kg > 0.0 {
        Some(
            solids
                .plus(&liquor.scaled(retained))
                .lot(MATERIAL_MUD, "causticize"),
        )
    } else {
        None
    };
    let lye = lye.lot(MATERIAL_LYE, "causticize");
    let mut after = vec![&lye];
    if let Some(m) = &mud {
        after.push(m);
    }
    check_conserved(&[pot], &after, &BTreeMap::new(), "causticize", elements)?;
    let oh = liquor.ion(Ion::Hydroxide);
    let co3 = liquor.ion(Ion::Carbonate) + liquor.ion(Ion::MagnesiumCarbonate);
    let hco3 = liquor.ion(Ion::Bicarbonate);
    Ok(CausticizeResult {
        lye,
        mud,
        carbonate_mol: carbonate,
        calcite_formed_mol: solved.solid(Solid::Calcite) - calcite_before,
        causticity: if oh + 2.0 * co3 + hco3 > 0.0 {
            oh / (oh + 2.0 * co3 + hco3)
        } else {
            0.0
        },
        ph: eq.ph,
        ionic_strength_mol_per_kg: eq.ionic_strength_mol_per_kg,
        liquor_in_mud: retained,
        warnings: eq.warnings,
    })
}

/// Time causticizing needs: the stirring and the settling, s.
pub fn causticize_seconds(stir_s: f64) -> Result<f64, Error> {
    Ok(stir_s.max(0.0) + params()?.causticize.settle_s)
}
