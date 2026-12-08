//! MET3b-2 silver works core (docs/process/MET3b-2.md): what the silver works does beyond the
//! bench steps of `silver`: the pot temperature that takes a share of a Pattinson charge as
//! crystals, the boil of the anode slime in sulphuric acid, and the cupellation of the rich lead
//! with the boiled slime.
//!
//! - **Slime boil** (Ulke 1903 p.48): the dry slime is boiled with hot air and sulphuric acid; the
//!   copper (metal and Cu2O) goes into solution as copper sulphate, two thirds of the arsenious
//!   oxide goes as arsenious acid, the silver, the gold, the lead sulphate and the antimony oxide
//!   stay. The copper sulphate is crystallised as bluestone (a fixed share [estimate]); the liquor
//!   goes on. Cu + 1/2 O2 + H2SO4 = CuSO4 + H2O; Cu2O + 1/2 O2 + 2 H2SO4 = 2 CuSO4 + 2 H2O;
//!   As2O3 + 3 H2O = 2 H3AsO3. The acid limits the copper it can dissolve.
//! - **Cupellation with slime** (Ulke p.47, Hofman): the boiled slime is added to the rich lead of
//!   the cupel hearth. The lead and silver go as in `silver::cupel`; the gold is not oxidised and
//!   stays in the alloy [Hofman]; the copper left is oxidised to CuO and goes with the antimony
//!   oxide and the lead sulphate into the dross; the arsenious oxide goes up as fume
//!   [simplification: no measured distribution of Cu, Sb, As between the alloy, the litharge and
//!   the fume was read]. Every element is accounted for.
//!
//! Every balance is exact in elements and mass. Deterministic.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::element::ElementTable;

use super::{
    Error,
    lead::{Amounts, LeadThermo},
    lot::{Component, Lot, molar_mass},
    silver::{
        CupelResult, CupelSettings, SilverValues, cupel, liquidus_temperature, pattinson_pot_window,
    },
};

pub const SOURCE: &str = include_str!("../../../../data/metallurgy/silver-works.toml");

/// The dross of a cupellation with slime (CuO, Sb2O3, PbSO4) and the fume (As2O3).
pub const DROSS_RECORD: &str = "material.slime_cupel_dross";
pub const FUME_RECORD: &str = "material.slime_cupel_fume";
/// What the slime boil leaves in solution after the bluestone is taken.
pub const BOIL_LIQUOR_RECORD: &str = "material.slime_boil_liquor";
/// The boiled slime keeps the slime's material.
pub use crate::electro::copper_refining::species::SLIME as SLIME_RECORD;

use crate::electro::{
    CHALCANTHITE_RECORD, COPPER_RECORD, CU_2PLUS_RECORD, H_PLUS_RECORD, O2_GAS_RECORD,
    SO4_2MINUS_RECORD, WATER_RECORD,
    copper_refining::species::{
        ANGLESITE_RECORD, ANTIMONY_TRIOXIDE_RECORD as SB2O3_RECORD,
        ARSENIC_TRIOXIDE_RECORD as AS2O3_RECORD, ARSENIOUS_ACID_RECORD, CUPRITE_RECORD,
        GOLD_RECORD, SILVER_RECORD,
    },
};
const TENORITE_RECORD: &str = "substance.tenorite";
const O2_RECORD: &str = O2_GAS_RECORD;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlimeBoilValues {
    pub acid_kg_per_kg_slime: f64,
    pub acid_h2so4_fraction: f64,
    pub copper_dissolved: f64,
    pub arsenic_dissolved: f64,
    pub bluestone_recovery: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SilverWorksValues {
    pub schema_version: u32,
    pub slime_boil: SlimeBoilValues,
}

impl SilverWorksValues {
    pub fn bundled() -> Result<Self, Error> {
        let v: Self =
            toml::from_str(SOURCE).map_err(|e| Error::Data(format!("silver works values: {e}")))?;
        let b = &v.slime_boil;
        let frac = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
        if v.schema_version != 1
            || !(b.acid_kg_per_kg_slime.is_finite() && b.acid_kg_per_kg_slime > 0.0)
            || !(frac(b.acid_h2so4_fraction) && b.acid_h2so4_fraction > 0.0)
            || !frac(b.copper_dissolved)
            || !frac(b.arsenic_dissolved)
            || !frac(b.bluestone_recovery)
        {
            return Err(Error::Data("silver works values out of range".into()));
        }
        Ok(v)
    }
}

fn chem(record: &str, formula: &str, phase: &str, mol: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol,
    }
}

/// The amounts of a lot by formula (mol), refusing a component that is not a plain chemical.
fn by_formula(lot: &Lot, elements: &ElementTable) -> Result<BTreeMap<String, f64>, Error> {
    lot.validate(elements)?;
    let mut out = BTreeMap::new();
    for c in &lot.components {
        match c {
            Component::Chemical { formula, mol, .. } => {
                *out.entry(formula.clone()).or_insert(0.0) += mol;
            }
            _ => return Err(Error::Input("the silver works takes plain chemicals only")),
        }
    }
    Ok(out)
}

fn nonzero(c: Component) -> Option<Component> {
    match &c {
        Component::Chemical { mol, .. } if *mol > 0.0 => Some(c),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// The Pattinson pot for a share of crystals
// ---------------------------------------------------------------------------

/// The pot temperature (K) at which a Pattinson charge crystallises `share` of its lead: the
/// liquid left holds the silver of the charge in `1 - share` of the lead (after the skimming) (the ideal dilute
/// liquidus). The temperature is kept inside the pot's window (down to the printed 2.25 % silver
/// limit); the flag says the window cut it (the step then crystallises less than `share`).
pub fn pot_k_for_crystal_share(
    melt: &Lot,
    share: f64,
    values: &SilverValues,
    thermo: &LeadThermo,
    elements: &ElementTable,
) -> Result<(f64, bool), Error> {
    if !(share.is_finite() && (0.0..1.0).contains(&share)) {
        return Err(Error::Input("the crystal share lies in [0, 1)"));
    }
    let a = Amounts::of_lot(melt)?;
    if a.pb <= 0.0 || a.pb.is_nan() {
        return Err(Error::Input("a Pattinson pot needs lead"));
    }
    let (limit_k, tm) = pattinson_pot_window(values, thermo, elements)?;
    if a.ag <= 0.0 {
        return Ok((tm, false));
    }
    let (_, hf) = thermo.lead_fusion()?;
    // The step skims a share of the lead to PbO before it crystallises.
    let lead = a.pb * (1.0 - values.pattinson.skim_fraction_per_step);
    let liquid_lead = lead * (1.0 - share);
    let x_liquid = a.ag / (a.ag + liquid_lead);
    let wanted = liquidus_temperature(x_liquid, tm, hf)?;
    if wanted < limit_k {
        Ok((limit_k, true))
    } else {
        Ok((wanted.min(tm), false))
    }
}

// ---------------------------------------------------------------------------
// The boil of the slime
// ---------------------------------------------------------------------------

/// What the boil made.
#[derive(Debug, Clone, PartialEq)]
pub struct SlimeBoil {
    /// The slime left (silver, gold, lead sulphate, antimony oxide, the arsenious oxide and the
    /// copper that did not dissolve).
    pub cleaned: Lot,
    /// Bluestone, CuSO4·5H2O.
    pub bluestone: Lot,
    /// The liquor that goes on (acid, copper sulphate, arsenious acid, water).
    pub liquor: Lot,
    /// Oxygen atoms the boil's air supplied (mol).
    pub air_o_mol: f64,
    /// Copper of the slime that dissolved, mol, and the arsenic that dissolved, mol.
    pub copper_dissolved_mol: f64,
    pub arsenic_dissolved_mol: f64,
    /// The acid the copper could not use (mol H2SO4 left in the liquor).
    pub acid_left_mol: f64,
}

/// The acid (H2SO4, kg) a boil of `slime_kg` of dry slime takes at the printed ratio.
pub fn boil_acid_kg(slime_kg: f64, w: &SilverWorksValues) -> f64 {
    slime_kg * w.slime_boil.acid_kg_per_kg_slime * w.slime_boil.acid_h2so4_fraction
}

/// Boil `slime` with `acid_mol` of H2SO4 in `water_mol` of water (the acid's own water included).
pub fn boil_slime(
    slime: &Lot,
    acid_mol: f64,
    water_mol: f64,
    w: &SilverWorksValues,
    elements: &ElementTable,
) -> Result<SlimeBoil, Error> {
    if !(acid_mol.is_finite() && acid_mol >= 0.0 && water_mol.is_finite() && water_mol >= 0.0) {
        return Err(Error::Input(
            "the acid and the water of a boil are nonnegative",
        ));
    }
    let mut s = by_formula(slime, elements)?;
    for key in s.keys() {
        if !matches!(
            key.as_str(),
            "Cu" | "Cu2O" | "Ag" | "Au" | "PbSO4" | "Sb2O3" | "As2O3"
        ) {
            return Err(Error::Input("the slime boil does not take this material"));
        }
    }
    let get = |m: &BTreeMap<String, f64>, k: &str| m.get(k).copied().unwrap_or(0.0);
    let b = &w.slime_boil;
    // The copper to dissolve; the acid (2 H+ for a Cu, 4 H+ for a Cu2O: 2 H+ per Cu either way)
    // limits it.
    let cu_wish = b.copper_dissolved * (get(&s, "Cu") + 2.0 * get(&s, "Cu2O"));
    let cu_do = cu_wish.min(acid_mol);
    let share = if cu_wish > 0.0 { cu_do / cu_wish } else { 0.0 };
    let (d_cu, d_cu2o) = (
        share * b.copper_dissolved * get(&s, "Cu"),
        share * b.copper_dissolved * get(&s, "Cu2O"),
    );
    let d_as2o3 = b.arsenic_dissolved * get(&s, "As2O3");
    // Air: 1/2 O2 (one O atom) per Cu, per Cu2O.
    let air_o = d_cu + d_cu2o;
    // The solution.
    let cu2plus = d_cu + 2.0 * d_cu2o;
    // H+ spent: 2 per Cu2+ (Cu + 2H+ -> Cu2+; Cu2O + 4H+ -> 2 Cu2+).
    let h_plus = 2.0 * acid_mol - 2.0 * cu2plus;
    let so4 = acid_mol;
    let water = water_mol + cu2plus - 3.0 * d_as2o3;
    let h3aso3 = 2.0 * d_as2o3;
    if water < -1e-12 * (1.0 + water_mol) {
        return Err(Error::Range(
            "the boil has too little water for the arsenic",
        ));
    }
    let water = water.max(0.0);
    // The slime that is left.
    *s.entry("Cu".into()).or_insert(0.0) -= d_cu;
    *s.entry("Cu2O".into()).or_insert(0.0) -= d_cu2o;
    *s.entry("As2O3".into()).or_insert(0.0) -= d_as2o3;
    let solid = |key: &str, record: &str| {
        let mol = get(&s, key).max(0.0);
        nonzero(chem(record, key, "s", mol))
    };
    let cleaned_components: Vec<Component> = [
        solid("Cu", COPPER_RECORD),
        solid("Cu2O", CUPRITE_RECORD),
        solid("Ag", SILVER_RECORD),
        solid("Au", GOLD_RECORD),
        solid("PbSO4", ANGLESITE_RECORD),
        solid("Sb2O3", SB2O3_RECORD),
        solid("As2O3", AS2O3_RECORD),
    ]
    .into_iter()
    .flatten()
    .collect();
    // The bluestone: a share of the copper with its sulphate and five waters.
    let blue_mol = (b.bluestone_recovery * cu2plus)
        .min(so4)
        .min(water / 5.0)
        .max(0.0);
    let bluestone = if blue_mol > 0.0 {
        vec![chem(CHALCANTHITE_RECORD, "CuSO4·5H2O", "s", blue_mol)]
    } else {
        Vec::new()
    };
    let liquor_components: Vec<Component> = [
        chem(CU_2PLUS_RECORD, "Cu^2+", "aq", cu2plus - blue_mol),
        chem(H_PLUS_RECORD, "H+", "aq", h_plus.max(0.0)),
        chem(SO4_2MINUS_RECORD, "SO4^2-", "aq", so4 - blue_mol),
        chem(ARSENIOUS_ACID_RECORD, "H3AsO3", "aq", h3aso3),
        chem(WATER_RECORD, "H2O", "l", water - 5.0 * blue_mol),
    ]
    .into_iter()
    .filter_map(nonzero)
    .collect();
    let out = SlimeBoil {
        cleaned: Lot::new(SLIME_RECORD, "", cleaned_components),
        bluestone: Lot::new(crate::electro::MATERIAL_CHALCANTHITE, "", bluestone),
        liquor: Lot::new(BOIL_LIQUOR_RECORD, "", liquor_components),
        air_o_mol: air_o,
        copper_dissolved_mol: cu2plus,
        arsenic_dissolved_mol: 2.0 * d_as2o3,
        acid_left_mol: (acid_mol - cu2plus).max(0.0),
    };
    // The balance: slime + the acid's H, S, O and the water + the air's oxygen = the three lots.
    let supply = Lot::new(
        BOIL_LIQUOR_RECORD,
        "",
        [
            chem(H_PLUS_RECORD, "H+", "aq", 2.0 * acid_mol),
            chem(SO4_2MINUS_RECORD, "SO4^2-", "aq", acid_mol),
            chem(WATER_RECORD, "H2O", "l", water_mol),
            chem(O2_RECORD, "O2", "g", air_o / 2.0),
        ]
        .into_iter()
        .filter_map(nonzero)
        .collect(),
    );
    crate::electro::check_conservation(
        &[slime, &supply],
        &[&out.cleaned, &out.bluestone, &out.liquor],
        &BTreeMap::new(),
        "slime boil",
        elements,
    )
    .map_err(|e| Error::Balance(e.to_string()))?;
    Ok(out)
}

// ---------------------------------------------------------------------------
// Cupellation with slime
// ---------------------------------------------------------------------------

/// What one cupellation of rich lead with boiled slime made.
#[derive(Debug, Clone, PartialEq)]
pub struct SlimeCupel {
    /// The alloy left on the hearth: silver and gold (and the lead the air has not oxidised).
    pub alloy: Lot,
    /// The litharge that ran off, the litharge the hearth took up.
    pub litharge: Lot,
    pub hearth: Lot,
    /// The copper oxide, antimony oxide and lead sulphate of the slime.
    pub dross: Lot,
    /// The arsenious oxide that went up.
    pub fume: Lot,
    pub lead_oxidised_mol: f64,
    pub silver_recovery: f64,
    pub gold_recovery: f64,
    /// Oxygen atoms the hearth's air supplied (mol).
    pub air_o_mol: f64,
    pub bench: CupelResult,
    pub unmodelled: Vec<String>,
}

/// Cupel `rich` (lead and silver) with `slime` (boiled slime, or none).
pub fn cupel_with_slime(
    rich: &Lot,
    slime: &Lot,
    settings: &CupelSettings,
    values: &SilverValues,
    elements: &ElementTable,
) -> Result<SlimeCupel, Error> {
    let r = by_formula(rich, elements)?;
    // MET4: a Parkes retort bullion also keeps some zinc, which burns first.
    if r.keys().any(|k| k != "Pb" && k != "Ag" && k != "Zn") {
        return Err(Error::Input("the rich lead is lead, silver and zinc only"));
    }
    let s = by_formula(slime, elements)?;
    for key in s.keys() {
        if !matches!(
            key.as_str(),
            "Cu" | "Cu2O" | "Ag" | "Au" | "PbSO4" | "Sb2O3" | "As2O3"
        ) {
            return Err(Error::Input("the cupellation takes boiled slime only"));
        }
    }
    let get = |m: &BTreeMap<String, f64>, k: &str| m.get(k).copied().unwrap_or(0.0);
    let (pb, ag_rich) = (get(&r, "Pb"), get(&r, "Ag"));
    let ag_total = ag_rich + get(&s, "Ag");
    // The bench step takes the lead and the silver (the slime's silver joins the charge).
    let charge = Amounts {
        pb,
        ag: ag_total,
        ..Amounts::default()
    }
    .lot(super::lead::BULLION_RECORD, "");
    let mut charge = charge;
    if get(&r, "Zn") > 0.0 {
        charge
            .components
            .push(chem("substance.zinc", "Zn", "s", get(&r, "Zn")));
    }
    let bench = cupel(&charge, settings, values, elements)?;
    let mut alloy = bench.alloy_lot("");
    let au = get(&s, "Au");
    if au > 0.0 {
        alloy.components.push(chem(GOLD_RECORD, "Au", "s", au));
    }
    let cu_total = get(&s, "Cu") + 2.0 * get(&s, "Cu2O");
    let dross: Vec<Component> = [
        chem(TENORITE_RECORD, "CuO", "s", cu_total),
        chem(SB2O3_RECORD, "Sb2O3", "s", get(&s, "Sb2O3")),
        chem(ANGLESITE_RECORD, "PbSO4", "s", get(&s, "PbSO4")),
    ]
    .into_iter()
    .filter_map(nonzero)
    .collect();
    let fume: Vec<Component> = [chem(AS2O3_RECORD, "As2O3", "s", get(&s, "As2O3"))]
        .into_iter()
        .filter_map(nonzero)
        .collect();
    // O atoms: Cu -> CuO one, Cu2O -> 2 CuO one.
    let air_o = bench
        .atmosphere_exchange_mol
        .get("O")
        .copied()
        .unwrap_or(0.0)
        + get(&s, "Cu")
        + get(&s, "Cu2O");
    let out = SlimeCupel {
        alloy,
        litharge: bench.litharge_lot(""),
        hearth: bench.hearth_lot(""),
        dross: Lot::new(DROSS_RECORD, "", dross),
        fume: Lot::new(FUME_RECORD, "", fume),
        lead_oxidised_mol: bench.lead_oxidised_mol,
        silver_recovery: bench.silver_recovery,
        gold_recovery: if au > 0.0 { 1.0 } else { 0.0 },
        air_o_mol: air_o,
        unmodelled: {
            let mut u = bench.unmodelled.clone();
            u.push(
                "how copper, antimony and arsenic divide between the alloy, the litharge and the fume (all of the copper, the antimony and the lead sulphate go to the dross, all of the arsenic to the fume)"
                    .into(),
            );
            u
        },
        bench,
    };
    let air = Lot::new(
        super::lead::BULLION_RECORD,
        "",
        vec![chem(O2_RECORD, "O2", "g", air_o / 2.0)],
    );
    crate::electro::check_conservation(
        &[rich, slime, &air],
        &[
            &out.alloy,
            &out.litharge,
            &out.hearth,
            &out.dross,
            &out.fume,
        ],
        &BTreeMap::new(),
        "cupellation with slime",
        elements,
    )
    .map_err(|e| Error::Balance(e.to_string()))?;
    Ok(out)
}

/// The mass (kg) of a species mol of a formula, for callers.
pub fn kg_per_mol(formula: &str, elements: &ElementTable) -> Result<f64, Error> {
    molar_mass(formula, elements)
}
