//! ADV1e (docs/process/ADV1e.md): the chemistry of the four works of the
//! advanced materials: the accumulator works, the photographic paper works,
//! the electric-furnace works and the chlorosilane still. A day takes lots of
//! the warehouse, turns them to the bench inventories of ADV1b (lead-acid),
//! ADV1c (photo) and ADV1d (silicon), runs **one vat** with the benches'
//! models and scales it to the day's `n` equal vats [simplification: the
//! models are proportional]. Every element that is not in a product leaves
//! as a waste lot; what comes from the air or the electrodes is the
//! difference the economy books as external input. Nothing here is text for
//! the player.

use std::collections::BTreeMap;

use crate::{
    electro::{
        Error as CoreError,
        lead_acid::{
            AccumulatorCell, Direction, Inv as LaInv, Sp as LaSp, lots as la_lots,
            params::params as la_params,
        },
    },
    element::ElementTable,
    metallurgy::lot::{
        COAL_ASH_RECORD, COAL_ASH_REMAINDER_RECORD, Component, Lot, WOOD_ASH_RECORD,
        WOOD_ASH_REMAINDER_RECORD,
    },
    photo::{
        Substrate,
        process::dissolve_silver,
        sheet::PhotoSheet,
        species::{Inv as PhInv, Sp as PhSp},
    },
    silicon::{
        chlorination::{self, Reagent},
        furnace::{self, FurnaceSettings, Limit},
        rectify::{self, ColumnSettings},
        species::{Inv as SiInv, Sp as SiSp},
    },
    works_bridge::{Output, Waste},
};

/// Warehouse items the works make (the economy's `ITEMS` holds the same codes).
pub const ACCUMULATOR: &str = "accumulator";
pub const PHOTO_PAPER: &str = "photo_paper";
pub const SILICON_METAL: &str = "silicon_metal";
pub const SILICON_CARBIDE: &str = "silicon_carbide";
pub const CHLOROSILANE: &str = "chlorosilane";

/// Materials of the product lots (`data/ledger/adv1e.toml`).
pub const ACCUMULATOR_MATERIAL: &str = "material.accumulator_cell";
pub const PAPER_MATERIAL: &str = "material.photo_paper";
pub const METAL_MATERIAL: &str = "material.crude_silicon";
pub const CARBIDE_MATERIAL: &str = "material.silicon_carbide_lump";
pub const CHLOROSILANE_MATERIAL: &str = "material.chlorosilane_cut";

#[derive(Debug, Clone, PartialEq)]
pub enum AdvError {
    /// The feed is one the model does not take (the day falls short).
    Refused(&'static str),
    Core(String),
}

impl From<CoreError> for AdvError {
    fn from(e: CoreError) -> Self {
        match e {
            CoreError::Range(m) | CoreError::Input(m) => Self::Core(m.to_owned()),
            other => Self::Core(other.to_string()),
        }
    }
}

impl std::fmt::Display for AdvError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(m) => write!(f, "refused: {m}"),
            Self::Core(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for AdvError {}

type R<T> = Result<T, AdvError>;

/// What a day made and used (kg, J). Every lot is the day's.
#[derive(Debug, Clone)]
pub struct AdvBatch {
    /// The products by warehouse item.
    pub products: Vec<(&'static str, Lot)>,
    pub wastes: Vec<Output>,
    /// The merchants' chemicals the day bought, kg by code.
    pub merchants: Vec<(&'static str, f64)>,
    pub kept_water_kg: f64,
    pub cooling_water_kg: f64,
    pub heat_j: f64,
    /// Direct current the day asked of a power house, J.
    pub electric_j: f64,
    /// Vats of the day.
    pub vats: f64,
}

impl AdvBatch {
    fn scaled(mut self, n: f64) -> Self {
        for p in &mut self.products {
            p.1 = p.1.scaled(n);
        }
        for w in &mut self.wastes {
            w.lot = w.lot.scaled(n);
        }
        for m in &mut self.merchants {
            m.1 *= n;
        }
        self.kept_water_kg *= n;
        self.cooling_water_kg *= n;
        self.heat_j *= n;
        self.electric_j *= n;
        self.vats = n;
        self
    }
}

// ---------------------------------------------------------------- settings

/// Sizes of one vat and the settings of the models [provisional: game
/// settings, not fitted to any historical works].
pub mod vat {
    /// Accumulator: lead of both grids, litharge of both pastes, oil of
    /// vitriol and water (the ADV1b reference cell), kg.
    pub const GRID_LEAD_KG: f64 = 0.30;
    pub const PASTE_LITHARGE_KG: f64 = 0.50;
    pub const ACID_OIL_KG: f64 = 1.0;
    pub const ACID_WATER_KG: f64 = 1.6;
    pub const PLATE_AREA_M2: f64 = 0.02;
    pub const PLATE_GAP_M: f64 = 0.005;
    /// Forming charge, A, and the time it runs at most, s.
    pub const FORMING_CURRENT_A: f64 = 5.0;
    pub const FORMING_MAX_S: f64 = 190_000.0;
    pub const FORMING_LIMIT_V: f64 = 2.65;
    pub const CELL_K: f64 = 298.15;
    /// A cell is formed when this much of its lead is lead dioxide or lead
    /// (not sulphate) [provisional].
    pub const FORMED_MIN: f64 = 0.55;

    /// Photographic paper: silver of a vat, kg, and the salt's excess.
    pub const SILVER_KG: f64 = 0.25;
    pub const SALT_EXCESS: f64 = 1.02;
    pub const ACID_EXCESS: f64 = 1.02;
    /// Silver strength of the coating solution, mol per kg of liquid.
    pub const COATING_MOL_PER_KG: f64 = 1.0;
    /// Silver chloride per square metre of the paper that passes, g.
    pub const AGCL_G_PER_M2_MIN: f64 = 5.0;
    pub const AGCL_G_PER_M2_MAX: f64 = 40.0;
    pub const AGCL_SHARE_MIN: f64 = 0.97;

    /// Furnace: the charge's sand, kg, the power, W, and the operating
    /// temperatures of the two makes, K, and the carbon ratios.
    pub const SAND_KG: f64 = 18.0;
    pub const POWER_W: f64 = 100_000.0;
    pub const METAL_K: f64 = 1900.0;
    pub const METAL_RATIO: f64 = 1.0;
    pub const CARBIDE_K: f64 = 1900.0;
    pub const CARBIDE_RATIO: f64 = 1.6;
    /// Silicon of the metal at least (share of the mass), and the carbide's.
    pub const METAL_SI_MIN: f64 = 0.90;
    pub const CARBIDE_SIC_MIN: f64 = 0.80;

    /// Chlorosilane: the metal of a vat, kg, the excess of the reagent, the
    /// reactor, the trap and the column.
    pub const METAL_KG: f64 = 1.5;
    pub const HCL_EXCESS: f64 = 1.6;
    pub const CL2_EXCESS: f64 = 1.1;
    /// FIX8: the chlorine mol of a mol of silicon before FIX8 (a mistake: it
    /// was the excess alone, where SiCl4 takes 2 mol).
    pub const CL2_PER_SI_BEFORE_FIX8: f64 = 1.1;
    pub const REACTOR_K: f64 = 600.0;
    pub const REACTOR_S: f64 = 14_400.0;
    pub const TRAP_K: f64 = 275.0;
    pub const STAGES: usize = 20;
    pub const REFLUX: f64 = 10.0;
    pub const HEATER_W: f64 = 400.0;
    pub const CONDENSER_K: f64 = 275.0;
    pub const EQUILIBRATE_S: f64 = 1800.0;
    pub const HEAD_LIMITS_K: [f64; 3] = [295.0, 318.0, 340.0];
    pub const COLUMN_MAX_S: f64 = 40_000.0;
    /// Boron and phosphorus chlorides of the product, mass share at most.
    pub const IMPURITY_MAX: f64 = 0.001;
}

// -------------------------------------------------------------- helpers

fn atomic_kg(e: &ElementTable, symbol: &str) -> R<f64> {
    Ok(crate::metallurgy::lot::species_molar_mass_formula(
        symbol, e,
    )?)
}

/// Element amounts of a lot of the warehouse; a lot with an unresolved part
/// is refused.
pub fn elements_of(lot: &Lot, e: &ElementTable) -> R<BTreeMap<String, f64>> {
    if !lot.unresolved_kg().is_empty() {
        return Err(AdvError::Refused("unresolved_feed"));
    }
    Ok(lot.element_mol(e)?)
}

fn take(m: &mut BTreeMap<String, f64>, key: &str) -> f64 {
    m.remove(key).unwrap_or(0.0)
}

/// A lot of what is left, as an element matrix (None if nothing is).
fn rest_lot(
    label: &str,
    mol: &BTreeMap<String, f64>,
    e: &ElementTable,
    scale: f64,
) -> R<Option<Lot>> {
    let mut kg = BTreeMap::new();
    for (sym, n) in mol {
        let n = n * scale;
        if n > 1e-12 {
            kg.insert(sym.clone(), n * atomic_kg(e, sym)?);
        }
    }
    let total: f64 = kg.values().sum();
    if total <= 1e-15 {
        return Ok(None);
    }
    Ok(Some(Lot::new(
        label,
        "",
        vec![Component::Matrix {
            record: label.to_owned(),
            mass_kg: total,
            mass_fractions: kg.into_iter().map(|(s, m)| (s, m / total)).collect(),
        }],
    )))
}

fn gas(record: &str, formula: &str, phase: &str, mol: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol,
    }
}

fn out(port: &str, to: Waste, lot: Lot) -> Option<Output> {
    if lot.components.is_empty() {
        None
    } else {
        Some(Output {
            port: port.to_owned(),
            to,
            lot,
        })
    }
}

fn wastes_from(list: Vec<Option<Output>>) -> Vec<Output> {
    list.into_iter().flatten().collect()
}

/// Leftover elements of a feed go by their kind: gases and water to the air,
/// the rest to the land.
fn split_rest(
    rest: &BTreeMap<String, f64>,
    e: &ElementTable,
    scale: f64,
    air: &str,
    land: &str,
) -> R<Vec<Option<Output>>> {
    let (mut a, mut l) = (BTreeMap::new(), BTreeMap::new());
    for (k, v) in rest {
        if matches!(k.as_str(), "H" | "O" | "N" | "S" | "Cl" | "F") {
            a.insert(k.clone(), *v);
        } else {
            l.insert(k.clone(), *v);
        }
    }
    Ok(vec![
        rest_lot(&format!("material.{air}"), &a, e, scale)?
            .and_then(|lot| out(air, Waste::Air, lot)),
        rest_lot(&format!("material.{land}"), &l, e, scale)?
            .and_then(|lot| out(land, Waste::Land, lot)),
    ])
}

// ------------------------------------------------------------- accumulator

/// What the day's lead, in lots of the warehouse, makes: the vats.
fn accumulator_vats(lead: &Lot, e: &ElementTable) -> R<f64> {
    let pb = elements_of(lead, e)?.get("Pb").copied().unwrap_or(0.0);
    let per_vat = vat::GRID_LEAD_KG / atomic_kg(e, "Pb")?;
    if pb <= 0.0 {
        return Err(AdvError::Refused("no_lead"));
    }
    Ok(pb / per_vat)
}

/// Kilograms of litharge of this lot a day of `lead` needs.
pub fn accumulator_litharge_kg(lead: &Lot, litharge: &Lot, e: &ElementTable) -> R<f64> {
    let n = accumulator_vats(lead, e)?;
    let m = elements_of(litharge, e)?;
    let pbo = m
        .get("Pb")
        .copied()
        .unwrap_or(0.0)
        .min(m.get("O").copied().unwrap_or(0.0));
    if pbo <= 0.0 {
        return Err(AdvError::Refused("no_litharge"));
    }
    let per_kg = pbo / litharge.mass_kg(e)?;
    Ok(n * vat::PASTE_LITHARGE_KG / (per_kg * atomic_kg_pbo(e)?))
}

fn atomic_kg_pbo(e: &ElementTable) -> R<f64> {
    Ok(atomic_kg(e, "Pb")? + atomic_kg(e, "O")?)
}

/// The grids' lead and the pastes' litharge of one vat as lots, and what is
/// left of the feeds.
pub fn run_accumulator(lead: &Lot, litharge: &Lot, e: &ElementTable) -> R<AdvBatch> {
    let n = accumulator_vats(lead, e)?;
    let mut lead_m = elements_of(lead, e)?;
    let mut lith_m = elements_of(litharge, e)?;
    let (pb_lead, pb_lith, o_lith) = (
        take(&mut lead_m, "Pb"),
        take(&mut lith_m, "Pb"),
        take(&mut lith_m, "O"),
    );
    let pbo = pb_lith.min(o_lith);
    // What is not the grid's lead or the paste's oxide goes to the dross.
    *lith_m.entry("Pb".into()).or_default() += pb_lith - pbo;
    *lith_m.entry("O".into()).or_default() += o_lith - pbo;
    let (grid_mol, paste_mol) = (pb_lead / n, pbo / n);
    let plate = |g: f64, p: f64| -> Lot {
        let mut inv = LaInv::default();
        inv.add(LaSp::Pb, g);
        inv.add(LaSp::PbO, p);
        inv.lot(la_lots_plate(), "")
    };
    let (neg, pos) = (
        plate(grid_mol / 2.0, paste_mol / 2.0),
        plate(grid_mol / 2.0, paste_mol / 2.0),
    );
    let acid = la_lots::prepare_acid(
        &[
            la_lots::oil_of_vitriol(vat::ACID_OIL_KG, e)?,
            la_lots::water(vat::ACID_WATER_KG, e)?,
        ],
        e,
    )?;
    let mut cell = AccumulatorCell::new(
        &neg,
        &pos,
        &acid,
        vat::PLATE_AREA_M2,
        vat::PLATE_GAP_M,
        vat::CELL_K,
        e,
    )?;
    let p = la_params()?;
    let max_s = vat::FORMING_MAX_S.min(p.validity.max_run_s);
    let report = cell.run(
        Direction::Charge,
        vat::FORMING_CURRENT_A,
        max_s,
        vat::CELL_K,
        Some(vat::FORMING_LIMIT_V),
        e,
    );
    let (work_j, h2, o2) = match report {
        Ok(r) => (r.work_j, r.hydrogen_mol, r.oxygen_mol),
        // A cell at the voltage limit from the start has nothing to form.
        Err(_) => (0.0, 0.0, 0.0),
    };
    let mut product = LaInv::default();
    for lot in cell.lots() {
        for (sp, mol) in LaInv::from_lot(&lot)?.0 {
            product.add(sp, mol);
        }
    }
    let mut gases = LaInv::default();
    gases.add(LaSp::H2, h2);
    gases.add(LaSp::O2, o2);
    let mut wastes = vec![out(
        "accumulator-gas",
        Waste::Air,
        gases.lot("material.accumulator_gas", ""),
    )];
    wastes.push(
        rest_lot("material.lead_dross", &lead_m, e, 1.0 / n)?
            .and_then(|lot| out("lead-dross", Waste::Land, lot)),
    );
    wastes.push(
        rest_lot("material.litharge_dross", &lith_m, e, 1.0 / n)?
            .and_then(|lot| out("litharge-dross", Waste::Land, lot)),
    );
    let mut b = AdvBatch {
        products: vec![(ACCUMULATOR, product.lot(ACCUMULATOR_MATERIAL, ""))],
        wastes: wastes_from(wastes),
        merchants: vec![("sulfuric_acid", vat::ACID_OIL_KG)],
        kept_water_kg: vat::ACID_WATER_KG,
        cooling_water_kg: 0.0,
        heat_j: 0.0,
        electric_j: work_j.max(0.0),
        vats: 1.0,
    };
    // The lead's and litharge's per-vat lots are `1/n` of the feeds; the
    // gases and the cell are one vat's.
    b = b.scaled(n);
    Ok(b)
}

fn la_lots_plate() -> &'static str {
    crate::electro::lead_acid::species::PASTED_PLATE
}

/// Share of the lead of a formed cell that is not sulphate (the plates are
/// charged), 0 to 1, and whether it meets the standard.
pub fn accumulator_formed_share(lot: &Lot) -> R<f64> {
    let inv = LaInv::from_lot(lot)?;
    let pb = inv.get(LaSp::Pb) + inv.get(LaSp::PbO2);
    let all = pb + inv.get(LaSp::PbSO4) + inv.get(LaSp::PbO);
    if all <= 0.0 {
        return Ok(0.0);
    }
    Ok(pb / all)
}

pub fn accumulator_meets_spec(lot: &Lot) -> R<bool> {
    Ok(accumulator_formed_share(lot)? >= vat::FORMED_MIN)
}

// ------------------------------------------------------------------- photo

/// Nitric acid lot as the photographic bench's inventory (nitric acid and
/// water only).
fn nitric_inv(acid: &Lot, e: &ElementTable) -> R<PhInv> {
    let m = elements_of(acid, e)?;
    let (n, h, o) = (
        m.get("N").copied().unwrap_or(0.0),
        m.get("H").copied().unwrap_or(0.0),
        m.get("O").copied().unwrap_or(0.0),
    );
    if m.keys().any(|k| !matches!(k.as_str(), "N" | "H" | "O")) || n <= 0.0 {
        return Err(AdvError::Refused("not_nitric_acid"));
    }
    let water = (h - n) / 2.0;
    if (o - 3.0 * n - water).abs() > 1e-6 * o.max(1.0) || water < 0.0 {
        return Err(AdvError::Refused("not_nitric_acid"));
    }
    let mut inv = PhInv::default();
    inv.add(PhSp::Hno3, n);
    inv.add(PhSp::Water, water);
    Ok(inv)
}

/// Kilograms of this nitric acid a day of `silver_mol` of silver needs.
pub fn photo_nitric_kg(silver_mol: f64, acid: &Lot, e: &ElementTable) -> R<f64> {
    let inv = nitric_inv(acid, e)?;
    let w = inv.get(PhSp::Hno3) * PhSp::Hno3.kg_per_mol(e)? / inv.mass_kg(e)?;
    let d = &crate::photo::params::params()?.dissolving;
    let phi = ((w - d.no_below_mass_fraction)
        / (d.no2_above_mass_fraction - d.no_below_mass_fraction))
        .clamp(0.0, 1.0);
    let need = silver_mol * (2.0 * phi + 4.0 / 3.0 * (1.0 - phi)) * vat::ACID_EXCESS;
    Ok(need * PhSp::Hno3.kg_per_mol(e)? / w)
}

/// Silver of a lot, mol.
pub fn silver_mol_of(silver: &Lot, e: &ElementTable) -> R<f64> {
    Ok(elements_of(silver, e)?.get("Ag").copied().unwrap_or(0.0))
}

pub fn run_photo(silver: &Lot, acid: &Lot, e: &ElementTable) -> R<AdvBatch> {
    let p = crate::photo::params::params()?;
    let mut sil_m = elements_of(silver, e)?;
    let ag_total = take(&mut sil_m, "Ag");
    if ag_total <= 0.0 {
        return Err(AdvError::Refused("no_silver"));
    }
    let per_vat_ag = vat::SILVER_KG / PhSp::Ag.kg_per_mol(e)?;
    let n = ag_total / per_vat_ag;
    let acid_inv = nitric_inv(&acid.scaled(1.0 / n), e)?;
    let (solution, no_gas, report) = dissolve_silver(per_vat_ag, &acid_inv, e)?;
    if solution.get(PhSp::Ag) > 1e-9 * per_vat_ag {
        return Err(AdvError::Refused("acid_short"));
    }
    // Sheets of the vat: the layer takes the coating strength.
    let liquid_per_sheet = 0.0008;
    let ag_per_sheet = liquid_per_sheet * vat::COATING_MOL_PER_KG;
    let sheets = report.dissolved_mol / ag_per_sheet;
    let dilution_kg = sheets * liquid_per_sheet - solution.liquid_mass_kg(e)?;
    if dilution_kg < 0.0 {
        return Err(AdvError::Refused("solution_too_strong"));
    }
    let mut nitrate = solution.clone();
    nitrate.add(PhSp::Water, dilution_kg / PhSp::Water.kg_per_mol(e)?);
    let salt_mol = report.dissolved_mol * vat::SALT_EXCESS;
    let mut salt = PhInv::default();
    salt.add(PhSp::NaPlus, salt_mol);
    salt.add(PhSp::ClMinus, salt_mol);
    let salt_water = sheets * liquid_per_sheet - salt.liquid_mass_kg(e)?;
    if salt_water < 0.0 {
        return Err(AdvError::Refused("salt_too_strong"));
    }
    salt.add(PhSp::Water, salt_water / PhSp::Water.kg_per_mol(e)?);
    nitrate.0.retain(|_, v| *v > 1e-15);
    salt.0.retain(|_, v| *v > 1e-15);
    let (sheet, _) = PhotoSheet::coat(
        Substrate::Paper,
        &salt.scaled(1.0 / sheets),
        &nitrate.scaled(1.0 / sheets),
        e,
    )?;
    let mut layer = sheet.total().scaled(sheets);
    // The paper dries: its water goes to the air.
    let water_mol = layer.get(PhSp::Water);
    layer.set(PhSp::Water, 0.0);
    let paper_kg = sheets * p.sheet.paper_mass_kg;
    let paper = paper_lot(paper_kg, e)?;
    let mut product = layer.lot(PAPER_MATERIAL, "");
    product.components.extend(paper.components);
    let mut air = vec![out(
        "photo-drying",
        Waste::Air,
        Lot::new(
            "material.photo_drying",
            "",
            vec![gas("species.legacy_001", "H2O", "g", water_mol)],
        ),
    )];
    let mut no_comps = Vec::new();
    for (formula, mol) in &no_gas {
        no_comps.push(gas("species.legacy_nitrogen_oxide", formula, "g", *mol));
    }
    if !no_comps.is_empty() {
        air.push(out(
            "photo-nitrous-fumes",
            Waste::Air,
            Lot::new("material.photo_fumes", "", no_comps),
        ));
    }
    air.push(
        rest_lot("material.silver_dross", &sil_m, e, 1.0 / n)?
            .and_then(|lot| out("silver-dross", Waste::Land, lot)),
    );
    let _ = salt_mol;
    let b = AdvBatch {
        products: vec![(PHOTO_PAPER, product)],
        wastes: wastes_from(air),
        merchants: vec![("salt", salt_mol * 0.058_44), ("blank_paper", paper_kg)],
        kept_water_kg: (dilution_kg + salt_water),
        cooling_water_kg: 0.0,
        heat_j: water_mol * 0.018_015 * 2.5e6,
        electric_j: 0.0,
        vats: 1.0,
    };
    Ok(b.scaled(n))
}

fn paper_lot(kg: f64, e: &ElementTable) -> R<Lot> {
    // Cellulose, C6H10O5 [simplification: the paper is pure cellulose].
    let mut frac = BTreeMap::new();
    let (c, h, o) = (
        6.0 * atomic_kg(e, "C")?,
        10.0 * atomic_kg(e, "H")?,
        5.0 * atomic_kg(e, "O")?,
    );
    let t = c + h + o;
    frac.insert("C".to_owned(), c / t);
    frac.insert("H".to_owned(), h / t);
    frac.insert("O".to_owned(), o / t);
    Ok(Lot::new(
        "material.blank_paper",
        "",
        vec![Component::Matrix {
            record: "material.blank_paper".into(),
            mass_kg: kg,
            mass_fractions: frac,
        }],
    ))
}

/// Silver chloride per square metre of the paper, g, and its share of the
/// silver.
pub fn photo_coverage(lot: &Lot, e: &ElementTable) -> R<(f64, f64)> {
    let mut inv = PhInv::default();
    let mut paper_kg = 0.0;
    for c in &lot.components {
        match c {
            Component::Matrix { mass_kg, .. } => paper_kg += mass_kg,
            Component::Chemical {
                record,
                formula,
                phase,
                mol,
            } => {
                let sp = PhSp::from_spec(record, formula, phase)
                    .ok_or(AdvError::Refused("component"))?;
                inv.add(sp, *mol);
            }
            _ => return Err(AdvError::Refused("component")),
        }
    }
    let p = crate::photo::params::params()?;
    let sheets = paper_kg / p.sheet.paper_mass_kg;
    if sheets <= 0.0 {
        return Err(AdvError::Refused("no_paper"));
    }
    let agcl = inv.get(PhSp::AgCl);
    let silver = agcl + inv.get(PhSp::AgPlus) + inv.get(PhSp::Ag);
    let agcl_g = agcl * PhSp::AgCl.kg_per_mol(e)? * 1000.0 / (sheets * p.sheet.area_m2);
    Ok((agcl_g, if silver > 0.0 { agcl / silver } else { 0.0 }))
}

pub fn photo_meets_spec(lot: &Lot, e: &ElementTable) -> R<bool> {
    let (g, share) = photo_coverage(lot, e)?;
    Ok(
        (vat::AGCL_G_PER_M2_MIN..=vat::AGCL_G_PER_M2_MAX).contains(&g)
            && share >= vat::AGCL_SHARE_MIN,
    )
}

// ----------------------------------------------------------------- furnace

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FurnaceMake {
    Metal,
    Carbide,
}

use serde::{Deserialize, Serialize};

fn make_ratio(make: FurnaceMake) -> (f64, f64) {
    match make {
        FurnaceMake::Metal => (vat::METAL_RATIO, vat::METAL_K),
        FurnaceMake::Carbide => (vat::CARBIDE_RATIO, vat::CARBIDE_K),
    }
}

/// Ash whose composition nothing gives: the coal's or the wood's (MET1d-2),
/// or what an ash analysis does not list (MET1d-2b).
fn is_unknown_ash(c: &Component) -> bool {
    matches!(c, Component::Unresolved { record, .. }
        if [
            COAL_ASH_RECORD,
            WOOD_ASH_RECORD,
            COAL_ASH_REMAINDER_RECORD,
            WOOD_ASH_REMAINDER_RECORD,
        ]
        .contains(&record.as_str()))
}

/// A feed lot as the furnace's oxides and carbon, the elements left over, and
/// its unknown ash. FIX15: charcoal and coke carry ash of unknown composition;
/// it does not react and goes to the residue as it came [simplification: it
/// takes no heat either]. Any other unknown part is refused.
fn furnace_part(lot: &Lot, e: &ElementTable) -> R<(SiInv, BTreeMap<String, f64>, Vec<Component>)> {
    let mut known = lot.clone();
    let ash: Vec<Component> = known
        .components
        .iter()
        .filter(|c| is_unknown_ash(c))
        .cloned()
        .collect();
    known.components.retain(|c| !is_unknown_ash(c));
    let mut m = elements_of(&known, e)?;
    let mut inv = SiInv::default();
    let si = take(&mut m, "Si");
    let al = take(&mut m, "Al");
    let fe = take(&mut m, "Fe");
    let ca = take(&mut m, "Ca");
    let b = take(&mut m, "B");
    let ph = take(&mut m, "P");
    let c = take(&mut m, "C");
    inv.add(SiSp::Quartz, si);
    inv.add(SiSp::Al2O3, al / 2.0);
    inv.add(SiSp::Fe2O3, fe / 2.0);
    inv.add(SiSp::CaO, ca);
    inv.add(SiSp::B2O3, b / 2.0);
    inv.add(SiSp::P2O5, ph / 2.0);
    inv.add(SiSp::Carbon, c);
    // The oxygen of the oxides comes first from the lot's own.
    let needed = 2.0 * si + 1.5 * al + 1.5 * fe + ca + 1.5 * b + 2.5 * ph;
    let have = m.get("O").copied().unwrap_or(0.0);
    let used = needed.min(have);
    if used > 0.0 {
        *m.entry("O".into()).or_default() -= used;
    }
    m.retain(|_, v| *v > 1e-12);
    Ok((inv, m, ash))
}

fn quartz_mol(sand: &Lot, e: &ElementTable) -> R<f64> {
    Ok(furnace_part(sand, e)?.0.get(SiSp::Quartz))
}

/// Kilograms of this carbon lot a day of `sand` needs for the make.
pub fn furnace_carbon_kg(sand: &Lot, carbon: &Lot, make: FurnaceMake, e: &ElementTable) -> R<f64> {
    let q = quartz_mol(sand, e)?;
    let c_per_kg = furnace_part(carbon, e)?.0.get(SiSp::Carbon) / carbon.mass_kg(e)?;
    if q <= 0.0 || c_per_kg <= 0.0 {
        return Err(AdvError::Refused("no_quartz_or_carbon"));
    }
    let (ratio, _) = make_ratio(make);
    Ok(2.0 * q * ratio / c_per_kg)
}

pub fn run_furnace(sand: &Lot, carbon: &Lot, make: FurnaceMake, e: &ElementTable) -> R<AdvBatch> {
    let sand_kg = sand.mass_kg(e)?;
    let n = sand_kg / vat::SAND_KG;
    if n <= 0.0 {
        return Err(AdvError::Refused("no_sand"));
    }
    let (mut charge, mut rest, sand_ash) = furnace_part(&sand.scaled(1.0 / n), e)?;
    let (c_inv, c_rest, carbon_ash) = furnace_part(&carbon.scaled(1.0 / n), e)?;
    charge.merge(&c_inv);
    for (k, v) in c_rest {
        *rest.entry(k).or_default() += v;
    }
    if charge.get(SiSp::Quartz) <= 0.0 || charge.get(SiSp::Carbon) <= 0.0 {
        return Err(AdvError::Refused("no_quartz_or_carbon"));
    }
    let (_, operating_k) = make_ratio(make);
    // The shortest run that does not stop for want of electricity.
    let settings = |d: f64| FurnaceSettings {
        power_w: vat::POWER_W,
        duration_s: d,
        operating_k,
    };
    let (mut lo, mut hi) = (60.0_f64, 86_400.0_f64);
    let top = furnace::run(&charge, settings(hi), e)?;
    if matches!(top.report.limit, Limit::NotHot) {
        return Err(AdvError::Refused("furnace_not_hot"));
    }
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        match furnace::run(&charge, settings(mid), e) {
            Ok(r) if !matches!(r.report.limit, Limit::Energy | Limit::NotHot) => hi = mid,
            _ => lo = mid,
        }
    }
    let run = furnace::run(&charge, settings(hi), e)?;
    let report = &run.report;
    let mut wastes: Vec<Option<Output>> = Vec::new();
    let mut co2 = Vec::new();
    if report.co_mol > 0.0 {
        // The carbon monoxide burns at the furnace mouth.
        co2.push(gas("species.legacy_015", "CO2", "g", report.co_mol));
    }
    wastes.push(out(
        "furnace-gas",
        Waste::Air,
        Lot::new("material.furnace_gas", "", co2),
    ));
    wastes.push(out(
        "silica-fume",
        Waste::Air,
        run.fume.lot(crate::silicon::species::SILICA_FUME, ""),
    ));
    let residue_record = crate::silicon::species::FURNACE_RESIDUE;
    let mut residue = run.residue.lot(residue_record, "");
    let ash =
        Lot::new(residue_record, "", sand_ash).merged(&Lot::new(residue_record, "", carbon_ash))?;
    residue.components.extend(ash.components);
    wastes.push(out("furnace-residue", Waste::Land, residue));
    wastes.extend(split_rest(&rest, e, 1.0, "furnace-volatiles", "feed-ash")?);
    let metal = run.metal.lot(METAL_MATERIAL, "");
    let carbide = run.carbide.lot(CARBIDE_MATERIAL, "");
    let mut products = Vec::new();
    if !metal.components.is_empty() {
        products.push((SILICON_METAL, metal));
    }
    if !carbide.components.is_empty() {
        products.push((SILICON_CARBIDE, carbide));
    }
    if products.is_empty() {
        return Err(AdvError::Refused("nothing_made"));
    }
    let electrode_kg = report.electrode_carbon_mol * 0.012_011;
    let b = AdvBatch {
        products,
        wastes: wastes_from(wastes),
        merchants: vec![("graphite_electrode", electrode_kg)],
        kept_water_kg: 0.0,
        cooling_water_kg: 0.0,
        heat_j: 0.0,
        electric_j: report.electricity_j,
        vats: 1.0,
    };
    Ok(b.scaled(n))
}

fn si_share(lot: &Lot, sp: SiSp, e: &ElementTable) -> R<f64> {
    let inv = SiInv::from_lot(lot)?;
    let total = inv.mass_kg(e)?;
    if total <= 0.0 {
        return Ok(0.0);
    }
    Ok(inv.get(sp) * sp.kg_per_mol(e)? / total)
}

/// Silicon's share of the mass of a metal lot.
pub fn metal_silicon_share(lot: &Lot, e: &ElementTable) -> R<f64> {
    si_share(lot, SiSp::Si, e)
}

/// Silicon carbide's share of the mass of a carbide lot.
pub fn carbide_share(lot: &Lot, e: &ElementTable) -> R<f64> {
    si_share(lot, SiSp::SiC, e)
}

// ----------------------------------------------------------- chlorosilane

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChlorosilaneMake {
    Hcl,
    Chlorine,
}

/// Silicon (as silicon and its carbide's) mol of a metal lot.
fn sample_inv(metal: &Lot) -> R<SiInv> {
    SiInv::from_lot(metal).map_err(|_| AdvError::Refused("not_silicon_metal"))
}

/// Hydrogen chloride mol per kg of a hydrochloric-acid lot (its chlorine).
fn hcl_per_kg(acid: &Lot, e: &ElementTable) -> R<f64> {
    let m = elements_of(acid, e)?;
    if m.keys().any(|k| !matches!(k.as_str(), "H" | "Cl" | "O")) {
        return Err(AdvError::Refused("not_hydrochloric_acid"));
    }
    let cl = m.get("Cl").copied().unwrap_or(0.0);
    if cl <= 0.0 {
        return Err(AdvError::Refused("not_hydrochloric_acid"));
    }
    Ok(cl / acid.mass_kg(e)?)
}

/// Kilograms of the reagent a day of `metal` needs: of the acid's lot (the
/// hydrogen chloride route) or the chlorine, kg.
pub fn chlorosilane_reagent_kg(
    metal: &Lot,
    acid_sample: Option<&Lot>,
    make: ChlorosilaneMake,
    e: &ElementTable,
) -> R<f64> {
    chlorosilane_reagent_kg_as(metal, acid_sample, make, false, e)
}

/// `chlorosilane_reagent_kg` of a works that charges its chlorine as before
/// FIX8 (`before_fix8`): 1.1 mol of Cl2 to a mol of silicon, where SiCl4 takes 2
/// mol, so that half of the silicon went to the land unreacted. The
/// hydrogen chloride route is the same in both.
pub fn chlorosilane_reagent_kg_as(
    metal: &Lot,
    acid_sample: Option<&Lot>,
    make: ChlorosilaneMake,
    before_fix8: bool,
    e: &ElementTable,
) -> R<f64> {
    let inv = sample_inv(metal)?;
    let si = inv.get(SiSp::Si);
    if si <= 0.0 {
        return Err(AdvError::Refused("no_silicon"));
    }
    Ok(match make {
        ChlorosilaneMake::Hcl => {
            let acid = acid_sample.ok_or(AdvError::Refused("no_acid"))?;
            3.0 * si * vat::HCL_EXCESS / hcl_per_kg(acid, e)?
        }
        ChlorosilaneMake::Chlorine => {
            // Si + 2 Cl2 = SiCl4, with the excess on the 2 mol (the impurities
            // take theirs from it).
            let mol_per_si = if before_fix8 {
                vat::CL2_PER_SI_BEFORE_FIX8
            } else {
                2.0 * vat::CL2_EXCESS
            };
            si * mol_per_si * SiSp::Cl2.kg_per_mol(e)?
        }
    })
}

pub fn run_chlorosilane(
    metal: &Lot,
    reagent: &Lot,
    make: ChlorosilaneMake,
    e: &ElementTable,
) -> R<AdvBatch> {
    let inv_all = sample_inv(metal)?;
    let metal_kg = inv_all.mass_kg(e)?;
    let n = metal_kg / vat::METAL_KG;
    if n <= 0.0 {
        return Err(AdvError::Refused("no_silicon"));
    }
    let sample = inv_all.scaled(1.0 / n);
    let reagent_v = reagent.scaled(1.0 / n);
    let (which, reagent_mol, water_lot) = match make {
        ChlorosilaneMake::Hcl => {
            let m = elements_of(&reagent_v, e)?;
            let cl = m.get("Cl").copied().unwrap_or(0.0);
            let h = m.get("H").copied().unwrap_or(0.0);
            let o = m.get("O").copied().unwrap_or(0.0);
            // The acid's water leaves with the dried gas: H2O = (H - Cl) / 2.
            let water = (h - cl) / 2.0;
            if water < -1e-9 || (o - water).abs() > 1e-6 * o.max(1.0) {
                return Err(AdvError::Refused("not_hydrochloric_acid"));
            }
            (
                Reagent::Hcl,
                cl,
                Some(Lot::new(
                    "material.acid_water",
                    "",
                    vec![gas("species.legacy_001", "H2O", "l", water.max(0.0))],
                )),
            )
        }
        ChlorosilaneMake::Chlorine => {
            let m = elements_of(&reagent_v, e)?;
            if m.keys().any(|k| k != "Cl") {
                return Err(AdvError::Refused("not_chlorine"));
            }
            (
                Reagent::Cl2,
                m.get("Cl").copied().unwrap_or(0.0) / 2.0,
                None,
            )
        }
    };
    let run = chlorination::run(
        &sample,
        which,
        reagent_mol,
        vat::REACTOR_K,
        vat::REACTOR_S,
        vat::TRAP_K,
        e,
    )?;
    let column = rectify::run(
        &run.condensate,
        &ColumnSettings {
            stages: vat::STAGES,
            reflux_ratio: vat::REFLUX,
            heater_w: vat::HEATER_W,
            condenser_k: vat::CONDENSER_K,
            equilibrate_s: vat::EQUILIBRATE_S,
            head_limits_k: vat::HEAD_LIMITS_K.to_vec(),
            max_duration_s: vat::COLUMN_MAX_S,
        },
        e,
    )?;
    let mut product = SiInv::default();
    for (i, cut) in column.receivers.iter().enumerate() {
        if i >= 1 {
            product.merge(cut);
        }
    }
    let mut wastes: Vec<Option<Output>> = Vec::new();
    // The forerun (boron chloride) and the pot go to the land.
    if let Some(first) = column.receivers.first() {
        wastes.push(out(
            "chlorosilane-forerun",
            Waste::Land,
            first.lot(crate::silicon::species::CHLOROSILANE_CUT, ""),
        ));
    }
    wastes.push(out(
        "chlorosilane-pot",
        Waste::Land,
        column.pot.lot(crate::silicon::species::POT_RESIDUE, ""),
    ));
    wastes.push(out(
        "chlorination-residue",
        Waste::Land,
        run.residue
            .lot(crate::silicon::species::CHLORINATION_RESIDUE, ""),
    ));
    let mut vent_comps = Vec::new();
    let column_vent: Vec<(&str, f64)> = column
        .report
        .vent_mol
        .iter()
        .map(|(v, m)| (volatile_formula(*v), *m))
        .collect();
    let vented: Vec<(&str, f64)> = run
        .vent
        .iter()
        .map(|(f, m)| (f.as_str(), *m))
        .chain(column_vent)
        .collect();
    for (formula, mol) in vented {
        if mol > 0.0 {
            vent_comps.push(gas(vent_record(formula), formula, "g", mol));
        }
    }
    wastes.push(out(
        "chlorosilane-vent",
        Waste::Air,
        Lot::new("material.chlorosilane_vent", "", vent_comps),
    ));
    if let Some(w) = water_lot {
        wastes.push(out("acid-water", Waste::River, w));
    }
    let merchants = match make {
        ChlorosilaneMake::Hcl => vec![],
        ChlorosilaneMake::Chlorine => vec![("chlorine", reagent_mol * SiSp::Cl2.kg_per_mol(e)?)],
    };
    let b = AdvBatch {
        products: vec![(CHLOROSILANE, product.lot(CHLOROSILANE_MATERIAL, ""))],
        wastes: wastes_from(wastes),
        merchants,
        kept_water_kg: 0.0,
        cooling_water_kg: 0.0,
        heat_j: column.report.heater_j + 0.0,
        electric_j: 0.0,
        vats: 1.0,
    };
    Ok(b.scaled(n))
}

fn volatile_formula(v: crate::silicon::thermo::Volatile) -> &'static str {
    use crate::silicon::thermo::Volatile;
    match v {
        Volatile::Bcl3 => "BCl3",
        Volatile::Sihcl3 => "SiHCl3",
        Volatile::Sicl4 => "SiCl4",
        Volatile::Pcl3 => "PCl3",
    }
}

fn vent_record(formula: &str) -> &'static str {
    SiSp::ALL
        .into_iter()
        .map(SiSp::spec)
        .find(|s| s.1 == formula)
        .map_or("substance.vent", |s| s.0)
}

/// Mass share of boron and phosphorus chlorides in a chlorosilane lot.
pub fn chlorosilane_impurity_share(lot: &Lot, e: &ElementTable) -> R<f64> {
    let inv = SiInv::from_lot(lot)?;
    let total = inv.mass_kg(e)?;
    if total <= 0.0 {
        return Ok(1.0);
    }
    let imp = inv.get(SiSp::BCl3) * SiSp::BCl3.kg_per_mol(e)?
        + inv.get(SiSp::PCl3) * SiSp::PCl3.kg_per_mol(e)?;
    Ok(imp / total)
}

/// What one reference vat of the electric furnace takes and makes (for the
/// location study): pure quartz sand and pure carbon, [簡略化：灰と不純物なし].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FurnaceReference {
    pub sand_kg: f64,
    pub carbon_kg: f64,
    /// The silicon metal lot's mass, kg.
    pub metal_kg: f64,
    /// The direct current of the vat, kWh.
    pub electric_kwh: f64,
}

/// The reference vat of the metal make.
pub fn furnace_reference(e: &ElementTable) -> R<FurnaceReference> {
    use crate::metallurgy::lot::{Component, species_molar_mass_formula};
    let quartz = |kg: f64| {
        Ok::<_, AdvError>(Lot::new(
            SAND_MATERIAL_REFERENCE,
            "reference",
            vec![Component::Chemical {
                record: "substance.quartz".into(),
                formula: "SiO2".into(),
                phase: "s".into(),
                mol: kg / species_molar_mass_formula("SiO2", e).map_err(AdvError::from)?,
            }],
        ))
    };
    let carbon = |kg: f64| {
        Ok::<_, AdvError>(Lot::new(
            "material.coke",
            "reference",
            vec![Component::Chemical {
                record: "species.legacy_056".into(),
                formula: "C".into(),
                phase: "s".into(),
                mol: kg / species_molar_mass_formula("C", e).map_err(AdvError::from)?,
            }],
        ))
    };
    let sand = quartz(vat::SAND_KG)?;
    let probe = carbon(1.0)?;
    let carbon_kg = furnace_carbon_kg(&sand, &probe, FurnaceMake::Metal, e)?;
    let batch = run_furnace(&sand, &carbon(carbon_kg)?, FurnaceMake::Metal, e)?;
    let metal_kg = batch
        .products
        .iter()
        .filter(|(item, _)| *item == SILICON_METAL)
        .map(|(_, l)| l.mass_kg(e))
        .sum::<Result<f64, _>>()?;
    Ok(FurnaceReference {
        sand_kg: vat::SAND_KG,
        carbon_kg,
        metal_kg,
        electric_kwh: batch.electric_j / 3.6e6,
    })
}

const SAND_MATERIAL_REFERENCE: &str = "material.river_sand";
