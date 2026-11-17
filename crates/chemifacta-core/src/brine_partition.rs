//! Partition supersaturated evaporite brines at the M3a Pitzer boundary (`I_cut`).
//!
//! Splits inventories whose equilibrium ionic strength exceeds `I_cut` into:
//! - Saturated mother liquor (`I <= I_cut`) equilibrated with M3a's 9 brine solids
//! - Solid evaporite residue combining M3a solids (`k*`) and anhydrous neutral
//!   bookkeeping solids (`1 - k*`, `[簡略化] 帳簿上の固相であり、鉱物種の同定ではない`).

use std::collections::BTreeMap;

use crate::{
    brine::{
        ActivityModel, BrineError, BrineInput, BrineOptions, BrineResult, GasBoundary, equilibrate,
    },
    brine_data::BrineDatabase,
    element::ElementTable,
    formula::Formula,
    mixture::Mixture,
    pitzer::PitzerDatabase,
    species::{Phase, Species},
    units::{AmountOfSubstance, Temperature},
};

/// Single conservative Pitzer evaporation cutoff ionic strength (`mol / kg H2O`).
///
/// The bundled PHREEQC/Harvie-Moller-Weare (1984) Pitzer parameterization is valid
/// up to `I = 12.0 mol/kg`. SALT1a establishes `I_cut = 11.5 mol/kg` as the single
/// shared boundary where concentration halts and bittern purge is required.
pub const BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG: f64 = 11.5;

/// Existing M3a nine evaporite solids (matching M6 `salt_lake` and `SALT1b-1`).
pub const EVAPORATION_SOLIDS: [&str; 9] = [
    "halite",
    "sylvite",
    "gypsum",
    "anhydrite",
    "epsomite",
    "carnallite",
    "mirabilite",
    "thenardite",
    "calcite",
];

#[derive(Debug, Clone, PartialEq)]
pub struct SupersaturatedBrinePartition {
    /// Maximum dissolved fraction `k* in [0, 1]` equilibrated with solvent water
    /// inside M3a at `ionic_strength_mol_per_kg <= BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG`.
    pub equilibrated_fraction: f64,
    /// Saturated mother liquor (`H2O(l)` + aqueous solutes, `I <= I_cut`).
    pub liquid: Mixture,
    /// Combined solid evaporite assemblage (`equilibrated_solids + bookkeeping_solids`).
    pub solid: Mixture,
    /// Solids precipitated within M3a equilibrium at `k*`.
    pub equilibrated_solids: Mixture,
    /// Anhydrous neutral bookkeeping solids representing `(1 - k*)` beyond M3a (`[簡略化]`).
    pub bookkeeping_solids: Mixture,
    pub water_activity: f64,
    pub ionic_strength_mol_per_kg: f64,
    pub saturation_indices: BTreeMap<String, f64>,
    pub warnings: Vec<String>,
}

/// Canonical `BrineOptions` for M3a Pitzer brine evaporation across the 9 solids.
pub fn evaporation_brine_options(input_charge_tolerance_c: f64) -> BrineOptions {
    BrineOptions {
        activity_model: ActivityModel::Pitzer,
        enabled_solids: EVAPORATION_SOLIDS.map(str::to_owned).to_vec(),
        tolerance: 1e-12,
        input_charge_tolerance_c: input_charge_tolerance_c.max(1e-8),
        reuse_activity_state: true,
        ..BrineOptions::default()
    }
}

fn sp(formula: &str, phase: Phase, e: &ElementTable) -> Result<Species, BrineError> {
    Species::parse(formula, phase, e).map_err(|err| BrineError::Invalid(err.to_string()))
}

fn add_species(mix: &mut Mixture, species: &Species, moles: f64) -> Result<(), BrineError> {
    if moles == 0.0 {
        return Ok(());
    }
    let next = mix.amount(species).0 + moles;
    mix.set_amount(species.clone(), AmountOfSubstance(next))
        .map_err(Into::into)
}

type IonStoich = (&'static str, f64);

struct DissolvableSalt {
    phase: Phase,
    formula: &'static str,
    hydration: f64,
    ions: &'static [IonStoich],
}

const fn ds(
    phase: Phase,
    formula: &'static str,
    hydration: f64,
    ions: &'static [IonStoich],
) -> DissolvableSalt {
    DissolvableSalt {
        phase,
        formula,
        hydration,
        ions,
    }
}

/// Neutral salt -> (`water_coeff`, ion stoichiometry) expansion table.
/// Includes M3a solids, `salt_lake` hydrates, aqueous salts, and bookkeeping solids.
const DISSOLVABLE_SALTS: &[DissolvableSalt] = &[
    // Neutral aqueous electrolytes
    ds(Phase::Aqueous, "HCl", 0.0, &[("H+", 1.0), ("Cl-", 1.0)]),
    ds(Phase::Aqueous, "NH4Cl", 0.0, &[("NH4+", 1.0), ("Cl-", 1.0)]),
    ds(Phase::Aqueous, "NaOH", 0.0, &[("Na+", 1.0), ("OH-", 1.0)]),
    ds(Phase::Aqueous, "KOH", 0.0, &[("K+", 1.0), ("OH-", 1.0)]),
    ds(Phase::Aqueous, "NaCl", 0.0, &[("Na+", 1.0), ("Cl-", 1.0)]),
    ds(Phase::Aqueous, "KCl", 0.0, &[("K+", 1.0), ("Cl-", 1.0)]),
    ds(
        Phase::Aqueous,
        "MgCl2",
        0.0,
        &[("Mg^2+", 1.0), ("Cl-", 2.0)],
    ),
    ds(
        Phase::Aqueous,
        "CaCl2",
        0.0,
        &[("Ca^2+", 1.0), ("Cl-", 2.0)],
    ),
    ds(
        Phase::Aqueous,
        "Na2SO4",
        0.0,
        &[("Na+", 2.0), ("SO4^2-", 1.0)],
    ),
    ds(
        Phase::Aqueous,
        "K2SO4",
        0.0,
        &[("K+", 2.0), ("SO4^2-", 1.0)],
    ),
    ds(
        Phase::Aqueous,
        "MgSO4",
        0.0,
        &[("Mg^2+", 1.0), ("SO4^2-", 1.0)],
    ),
    ds(
        Phase::Aqueous,
        "CaSO4",
        0.0,
        &[("Ca^2+", 1.0), ("SO4^2-", 1.0)],
    ),
    ds(
        Phase::Aqueous,
        "(NH4)2SO4",
        0.0,
        &[("NH4+", 2.0), ("SO4^2-", 1.0)],
    ),
    ds(
        Phase::Aqueous,
        "Na2CO3",
        0.0,
        &[("Na+", 2.0), ("CO3^2-", 1.0)],
    ),
    ds(
        Phase::Aqueous,
        "K2CO3",
        0.0,
        &[("K+", 2.0), ("CO3^2-", 1.0)],
    ),
    ds(
        Phase::Aqueous,
        "NaHCO3",
        0.0,
        &[("Na+", 1.0), ("HCO3-", 1.0)],
    ),
    ds(Phase::Aqueous, "KHCO3", 0.0, &[("K+", 1.0), ("HCO3-", 1.0)]),
    // M3a + bookkeeping solids (exact round-trip to M3a aqueous ions + solvent H2O)
    ds(Phase::Solid, "NaCl", 0.0, &[("Na+", 1.0), ("Cl-", 1.0)]),
    ds(Phase::Solid, "KCl", 0.0, &[("K+", 1.0), ("Cl-", 1.0)]),
    ds(Phase::Solid, "MgCl2", 0.0, &[("Mg^2+", 1.0), ("Cl-", 2.0)]),
    ds(
        Phase::Solid,
        "MgCl2·H2O",
        1.0,
        &[("Mg^2+", 1.0), ("Cl-", 2.0)],
    ),
    ds(
        Phase::Solid,
        "MgCl2·2H2O",
        2.0,
        &[("Mg^2+", 1.0), ("Cl-", 2.0)],
    ),
    ds(
        Phase::Solid,
        "MgCl2·4H2O",
        4.0,
        &[("Mg^2+", 1.0), ("Cl-", 2.0)],
    ),
    ds(
        Phase::Solid,
        "MgCl2·6H2O",
        6.0,
        &[("Mg^2+", 1.0), ("Cl-", 2.0)],
    ),
    ds(Phase::Solid, "CaCl2", 0.0, &[("Ca^2+", 1.0), ("Cl-", 2.0)]),
    ds(
        Phase::Solid,
        "KMgCl3·6H2O",
        6.0,
        &[("K+", 1.0), ("Mg^2+", 1.0), ("Cl-", 3.0)],
    ),
    ds(
        Phase::Solid,
        "CaSO4",
        0.0,
        &[("Ca^2+", 1.0), ("SO4^2-", 1.0)],
    ),
    ds(
        Phase::Solid,
        "CaSO4·2H2O",
        2.0,
        &[("Ca^2+", 1.0), ("SO4^2-", 1.0)],
    ),
    ds(
        Phase::Solid,
        "MgSO4",
        0.0,
        &[("Mg^2+", 1.0), ("SO4^2-", 1.0)],
    ),
    ds(
        Phase::Solid,
        "MgSO4·7H2O",
        7.0,
        &[("Mg^2+", 1.0), ("SO4^2-", 1.0)],
    ),
    ds(
        Phase::Solid,
        "Na2SO4",
        0.0,
        &[("Na+", 2.0), ("SO4^2-", 1.0)],
    ),
    ds(
        Phase::Solid,
        "Na2SO4·10H2O",
        10.0,
        &[("Na+", 2.0), ("SO4^2-", 1.0)],
    ),
    ds(Phase::Solid, "K2SO4", 0.0, &[("K+", 2.0), ("SO4^2-", 1.0)]),
    ds(Phase::Solid, "NH4Cl", 0.0, &[("NH4+", 1.0), ("Cl-", 1.0)]),
    ds(
        Phase::Solid,
        "(NH4)2SO4",
        0.0,
        &[("NH4+", 2.0), ("SO4^2-", 1.0)],
    ),
    ds(
        Phase::Solid,
        "CaCO3",
        0.0,
        &[("Ca^2+", 1.0), ("CO3^2-", 1.0)],
    ),
    ds(
        Phase::Solid,
        "MgCO3",
        0.0,
        &[("Mg^2+", 1.0), ("CO3^2-", 1.0)],
    ),
    ds(
        Phase::Solid,
        "Na2CO3",
        0.0,
        &[("Na+", 2.0), ("CO3^2-", 1.0)],
    ),
    ds(
        Phase::Solid,
        "Na2CO3·10H2O",
        10.0,
        &[("Na+", 2.0), ("CO3^2-", 1.0)],
    ),
    ds(Phase::Solid, "K2CO3", 0.0, &[("K+", 2.0), ("CO3^2-", 1.0)]),
    ds(
        Phase::Solid,
        "(NH4)2CO3",
        0.0,
        &[("NH4+", 2.0), ("CO3^2-", 1.0)],
    ),
    ds(Phase::Solid, "NaHCO3", 0.0, &[("Na+", 1.0), ("HCO3-", 1.0)]),
    ds(Phase::Solid, "KHCO3", 0.0, &[("K+", 1.0), ("HCO3-", 1.0)]),
    ds(
        Phase::Solid,
        "Ca(HCO3)2",
        0.0,
        &[("Ca^2+", 1.0), ("HCO3-", 2.0)],
    ),
    ds(
        Phase::Solid,
        "Mg(HCO3)2",
        0.0,
        &[("Mg^2+", 1.0), ("HCO3-", 2.0)],
    ),
    ds(Phase::Solid, "NaOH", 0.0, &[("Na+", 1.0), ("OH-", 1.0)]),
    ds(Phase::Solid, "KOH", 0.0, &[("K+", 1.0), ("OH-", 1.0)]),
    ds(
        Phase::Solid,
        "Ca(OH)2",
        0.0,
        &[("Ca^2+", 1.0), ("OH-", 2.0)],
    ),
    ds(
        Phase::Solid,
        "Mg(OH)2",
        0.0,
        &[("Mg^2+", 1.0), ("OH-", 2.0)],
    ),
];

/// Convert dissolved neutral salts and M3a / bookkeeping evaporite solids into
/// aqueous ions plus liquid `H2O`, conserving every element and total charge.
pub fn dissolve_evaporite_solids(
    input: &Mixture,
    elements: &ElementTable,
) -> Result<Mixture, BrineError> {
    let water = sp("H2O", Phase::Liquid, elements)?;
    let mut out = Mixture::new();
    for (s, n) in input.amounts() {
        if n.0 == 0.0 {
            continue;
        }
        let mut matched = None;
        for entry in DISSOLVABLE_SALTS {
            if s.phase() == entry.phase
                && s.formula() == sp(entry.formula, entry.phase, elements)?.formula()
            {
                matched = Some((entry.hydration, entry.ions));
                break;
            }
        }
        if let Some((hydration, ions)) = matched {
            if hydration > 0.0 {
                add_species(&mut out, &water, n.0 * hydration)?;
            }
            for &(ion_formula, coeff) in ions {
                let ion = sp(ion_formula, Phase::Aqueous, elements)?;
                add_species(&mut out, &ion, n.0 * coeff)?;
            }
        } else {
            add_species(&mut out, s, n.0)?;
        }
    }
    Ok(out)
}

const BOOKKEEPING_SALTS: &[(&str, &str, f64, &str, f64)] = &[
    // Carbonate
    ("CaCO3", "Ca^2+", 1.0, "CO3^2-", 1.0),
    ("MgCO3", "Mg^2+", 1.0, "CO3^2-", 1.0),
    ("Na2CO3", "Na+", 2.0, "CO3^2-", 1.0),
    ("K2CO3", "K+", 2.0, "CO3^2-", 1.0),
    ("(NH4)2CO3", "NH4+", 2.0, "CO3^2-", 1.0),
    // Bicarbonate
    ("NaHCO3", "Na+", 1.0, "HCO3-", 1.0),
    ("KHCO3", "K+", 1.0, "HCO3-", 1.0),
    ("Ca(HCO3)2", "Ca^2+", 1.0, "HCO3-", 2.0),
    ("Mg(HCO3)2", "Mg^2+", 1.0, "HCO3-", 2.0),
    // Sulfate
    ("CaSO4", "Ca^2+", 1.0, "SO4^2-", 1.0),
    ("MgSO4", "Mg^2+", 1.0, "SO4^2-", 1.0),
    ("Na2SO4", "Na+", 2.0, "SO4^2-", 1.0),
    ("K2SO4", "K+", 2.0, "SO4^2-", 1.0),
    ("(NH4)2SO4", "NH4+", 2.0, "SO4^2-", 1.0),
    // Chloride
    ("NH4Cl", "NH4+", 1.0, "Cl-", 1.0),
    ("KCl", "K+", 1.0, "Cl-", 1.0),
    ("MgCl2", "Mg^2+", 1.0, "Cl-", 2.0),
    ("CaCl2", "Ca^2+", 1.0, "Cl-", 2.0),
    ("NaCl", "Na+", 1.0, "Cl-", 1.0),
    // Hydroxide
    ("Mg(OH)2", "Mg^2+", 1.0, "OH-", 2.0),
    ("Ca(OH)2", "Ca^2+", 1.0, "OH-", 2.0),
    ("NaOH", "Na+", 1.0, "OH-", 1.0),
    ("KOH", "K+", 1.0, "OH-", 1.0),
];

/// Pack a non-water solute load into anhydrous neutral bookkeeping solids (`[簡略化]`).
/// Existing `Phase::Solid` minerals (including hydrated M3a solids) remain intact;
/// only `Phase::Aqueous` species are ionized and paired into neutral bookkeeping salts.
pub fn pack_evaporite_bookkeeping_solids(
    solute_load: &Mixture,
    elements: &ElementTable,
    charge_tolerance_c: f64,
) -> Result<Mixture, BrineError> {
    if !charge_tolerance_c.is_finite() || charge_tolerance_c < 0.0 {
        return Err(BrineError::Invalid(
            "invalid bookkeeping charge tolerance".into(),
        ));
    }
    let mut aqueous_only = Mixture::new();
    let mut out = Mixture::new();
    for (s, n) in solute_load.amounts() {
        if n.0 == 0.0 {
            continue;
        }
        if s.phase() == Phase::Solid {
            add_species(&mut out, s, n.0)?;
        } else if s.phase() == Phase::Aqueous {
            add_species(&mut aqueous_only, s, n.0)?;
        } else {
            return Err(BrineError::UnsupportedSpecies(s.clone()));
        }
    }
    let normalized = dissolve_evaporite_solids(&aqueous_only, elements)?;
    let mut remaining: BTreeMap<Formula, f64> = BTreeMap::new();
    for (s, n) in normalized.amounts() {
        if n.0 == 0.0 {
            continue;
        }
        if s.phase() == Phase::Aqueous {
            *remaining.entry(s.formula().clone()).or_insert(0.0) += n.0;
        } else {
            return Err(BrineError::UnsupportedSpecies(s.clone()));
        }
    }

    for &(salt_formula, cat, nu_c, an, nu_a) in BOOKKEEPING_SALTS {
        let cat_f = sp(cat, Phase::Aqueous, elements)?.formula().clone();
        let an_f = sp(an, Phase::Aqueous, elements)?.formula().clone();
        let nc = remaining.get(&cat_f).copied().unwrap_or(0.0);
        let na = remaining.get(&an_f).copied().unwrap_or(0.0);
        if nc <= 0.0 || na <= 0.0 {
            continue;
        }
        let max_by_cat = nc / nu_c;
        let max_by_an = na / nu_a;
        let moles = max_by_cat.min(max_by_an);
        if moles <= 0.0 {
            continue;
        }
        let solid = sp(salt_formula, Phase::Solid, elements)?;
        add_species(&mut out, &solid, moles)?;
        if max_by_cat <= max_by_an {
            remaining.remove(&cat_f);
            let next_a = (na - moles * nu_a).max(0.0);
            if next_a <= 1e-16 * na {
                remaining.remove(&an_f);
            } else {
                remaining.insert(an_f, next_a);
            }
        } else {
            remaining.remove(&an_f);
            let next_c = (nc - moles * nu_c).max(0.0);
            if next_c <= 1e-16 * nc {
                remaining.remove(&cat_f);
            } else {
                remaining.insert(cat_f, next_c);
            }
        }
    }

    // Sub-tolerance boundary charge rounding residual (e.g. integer microgram rounding)
    // is retained in exact molar amounts iff total residual charge <= charge_tolerance_c.
    let mut residual_mix = Mixture::new();
    for (formula, moles) in remaining {
        if moles <= 0.0 {
            continue;
        }
        let s = Species::new(formula, Phase::Aqueous);
        if s.formula().charge_number() == 0 {
            return Err(BrineError::UnsupportedSpecies(s));
        }
        add_species(&mut out, &s, moles)?;
        add_species(&mut residual_mix, &s, moles)?;
    }
    let residual_charge_c = residual_mix.total_charge()?.0;
    if residual_charge_c.abs() > charge_tolerance_c.max(1e-8) {
        return Err(BrineError::Invalid(format!(
            "unpacked ionic residual exceeds charge tolerance ({charge_tolerance_c} C): {residual_charge_c:e} C"
        )));
    }
    Ok(out)
}

fn split_liquid_solid(inventory: &Mixture) -> Result<(Mixture, Mixture), BrineError> {
    let mut liquid = Mixture::new();
    let mut solid = Mixture::new();
    for (s, n) in inventory.amounts() {
        if n.0 == 0.0 {
            continue;
        }
        match s.phase() {
            Phase::Liquid | Phase::Aqueous => add_species(&mut liquid, s, n.0)?,
            Phase::Solid => add_species(&mut solid, s, n.0)?,
            Phase::Gas => return Err(BrineError::UnsupportedSpecies(s.clone())),
        }
    }
    Ok((liquid, solid))
}

fn scale_mixture(mix: &Mixture, factor: f64) -> Result<Mixture, BrineError> {
    let mut out = Mixture::new();
    for (s, n) in mix.amounts() {
        let scaled = n.0 * factor;
        if scaled > 0.0 {
            add_species(&mut out, s, scaled)?;
        }
    }
    Ok(out)
}

fn collect_warnings(res: &BrineResult) -> Vec<String> {
    let mut warnings = res.warnings.clone();
    for (constant_id, ws) in &res.data_warnings {
        for w in ws {
            warnings.push(format!("{constant_id}: {w:?}"));
        }
    }
    warnings
}

/// Partition an aqueous or supersaturated brine inventory into saturated mother
/// liquor (`I <= I_cut`) plus evaporite solids while conserving all elements and
/// net charge deterministically.
pub fn partition_supersaturated_brine(
    inventory: &Mixture,
    temperature: Temperature,
    db: &BrineDatabase,
    pitzer: &PitzerDatabase,
    elements: &ElementTable,
    input_charge_tolerance_c: f64,
) -> Result<SupersaturatedBrinePartition, BrineError> {
    if !temperature.0.is_finite() || !(273.15..=373.15).contains(&temperature.0) {
        return Err(BrineError::Invalid(
            "temperature outside 273.15..373.15 K".into(),
        ));
    }
    if !input_charge_tolerance_c.is_finite() || input_charge_tolerance_c < 0.0 {
        return Err(BrineError::Invalid("invalid input charge tolerance".into()));
    }
    let normalized = dissolve_evaporite_solids(inventory, elements)?;
    let water_species = sp("H2O", Phase::Liquid, elements)?;
    let water_moles = normalized.amount(&water_species).0;
    if !water_moles.is_finite() || water_moles <= 0.0 {
        return Err(BrineError::Invalid(
            "explicit solvent water required".into(),
        ));
    }
    let mut solute_load = Mixture::new();
    for (s, n) in normalized.amounts() {
        if s != &water_species && n.0 > 0.0 {
            add_species(&mut solute_load, s, n.0)?;
        }
    }
    let charge_tol = input_charge_tolerance_c.max(1e-8);
    let q = solute_load.total_charge()?.0;
    if q.abs() > charge_tol {
        return Err(BrineError::Invalid(format!(
            "electroneutral inventory required ({charge_tol} C); residual={q:e} C"
        )));
    }

    let options = evaporation_brine_options(charge_tol);
    let try_fraction = |k: f64| -> Result<Option<BrineResult>, BrineError> {
        let mut trial = scale_mixture(&solute_load, k)?;
        add_species(&mut trial, &water_species, water_moles)?;
        match equilibrate(
            &BrineInput {
                inventory: trial,
                temperature,
                gas: GasBoundary::None,
            },
            db,
            pitzer,
            elements,
            &options,
        ) {
            Ok(res) if res.ionic_strength_mol_per_kg <= BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG => {
                Ok(Some(res))
            }
            Ok(_)
            | Err(BrineError::NonConvergence(_))
            | Err(BrineError::Pitzer(_))
            | Err(BrineError::Invalid(_)) => Ok(None),
            Err(other) => Err(other),
        }
    };

    if let Some(res) = try_fraction(1.0)? {
        let (liquid, equilibrated_solids) = split_liquid_solid(&res.inventory)?;
        let warnings = collect_warnings(&res);
        return Ok(SupersaturatedBrinePartition {
            equilibrated_fraction: 1.0,
            liquid,
            solid: equilibrated_solids.clone(),
            equilibrated_solids,
            bookkeeping_solids: Mixture::new(),
            water_activity: res.water_activity,
            ionic_strength_mol_per_kg: res.ionic_strength_mol_per_kg,
            saturation_indices: res.saturation_indices,
            warnings,
        });
    }

    let mut lo = 0.0;
    let mut hi = 1.0;
    let mut best = try_fraction(0.0)?
        .ok_or_else(|| BrineError::Invalid("pure water baseline equilibrium failed".into()))?;
    for _ in 0..54 {
        let mid = 0.5 * (lo + hi);
        if let Some(res) = try_fraction(mid)? {
            lo = mid;
            best = res;
        } else {
            hi = mid;
        }
    }

    let (liquid, equilibrated_solids) = split_liquid_solid(&best.inventory)?;
    let remainder = scale_mixture(&solute_load, 1.0 - lo)?;
    let bookkeeping_solids = pack_evaporite_bookkeeping_solids(&remainder, elements, charge_tol)?;
    let mut solid = equilibrated_solids.clone();
    for (s, n) in bookkeeping_solids.amounts() {
        add_species(&mut solid, s, n.0)?;
    }

    let mut warnings = collect_warnings(&best);
    warnings.push(format!(
        "[simplification] bookkeeping solids (k*={lo:.6}): the remainder (1-k*) beyond I_cut={BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG} mol/kg as anhydrous neutral salts conserving elements and charge, not an identification of minerals; hydrated phases: SALT1d."
    ));

    Ok(SupersaturatedBrinePartition {
        equilibrated_fraction: lo,
        liquid,
        solid,
        equilibrated_solids,
        bookkeeping_solids,
        water_activity: best.water_activity,
        ionic_strength_mol_per_kg: best.ionic_strength_mol_per_kg,
        saturation_indices: best.saturation_indices,
        warnings,
    })
}
