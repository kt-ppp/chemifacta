//! MET6 patio (amalgamation) core (docs/process/MET6.md): a heap (torta) of silver ore treated with
//! salt, blue vitriol and quicksilver for days, the washing that parts amalgam, quicksilver and
//! tailings, and the distillation of the amalgam.
//!
//! - **Reactions** (C. Schnabel, *Handbook of Metallurgy* I, 1898, pp.637-642): copper sulfate and
//!   salt make cupric chloride; mercury turns it to cuprous chloride and calomel; cuprous chloride
//!   and mercury decompose silver sulfide (Laur): 2Ag2S + Cu2Cl2 + 2Hg = 4Ag + 2CuS + Hg2Cl2;
//!   mercury alone decomposes some silver sulfide: Ag2S + Hg = 2Ag + HgS; silver chloride is
//!   reduced: 2AgCl + 2Hg = Hg2Cl2 + 2Ag. Every step closes in elements and mass. The text says how
//!   far each goes is unsettled, so the split between the routes is a [provisional] setting.
//! - **Time**: no rate law. The progress of a heap is the printed series of a heap at Guanajuato,
//!   scaled by temperature [provisional]. What a heap can give at the end is the printed 75 to
//!   80 % of the assay [provisional value inside it].
//! - **Mercury**: what is lost follows from the reactions (calomel, black mercury sulfide) and from
//!   the floured mercury [provisional]; excess copper turns mercury to calomel (the "hot" heap).
//!
//! No heat is followed (a damp heap at the temperature of the weather) [simplification]. Every
//! balance is exact in elements and mass; what leaves is listed. Deterministic.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, ledger::Ledger};

use super::{
    Error,
    lot::{Component, Lot, molar_mass},
};

pub const SOURCE: &str = include_str!("../../../../data/metallurgy/amalgam.toml");

/// Lot materials of the patio works (ledger records in `data/ledger/met6.toml`).
pub const ORE_RECORD: &str = "material.silver_ore";
pub const TAILINGS_RECORD: &str = "material.patio_tailings";
pub const AMALGAM_RECORD: &str = "material.silver_amalgam";
pub const SILVER_RECORD: &str = "material.retort_silver";
pub const QUICKSILVER_RECORD: &str = "material.quicksilver";

const SECONDS_PER_DAY: f64 = 86_400.0;
/// The heap's own hands-on time in the retort: charging, the fire, cooling, s [provisional].
pub const DISTIL_S: f64 = 15.0 * 3600.0 + 6.0 * 3600.0;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatioValues {
    pub days_min: f64,
    pub days_max: f64,
    pub temperature_min_k: f64,
    pub temperature_max_k: f64,
    pub frozen_k: f64,
    pub reference_k: f64,
    pub q10: f64,
    pub salt_max: f64,
    pub salt_full: f64,
    pub vitriol_max: f64,
    pub ultimate: f64,
    pub mercury_alone_share: f64,
    pub amalgam_min_ratio: f64,
    pub floured: f64,
    pub progress: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WashValues {
    pub amalgam_mercury_ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetortValues {
    pub min_k: f64,
    pub max_k: f64,
    pub vapour_loss: f64,
    pub retained: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SilverOreSample {
    pub id: String,
    pub ag2s: f64,
    pub agcl: f64,
    pub ag: f64,
    pub fes2: f64,
}

/// The bundled values (`data/metallurgy/amalgam.toml`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmalgamValues {
    pub schema_version: u32,
    pub patio: PatioValues,
    pub wash: WashValues,
    pub retort: RetortValues,
    pub ore: Vec<SilverOreSample>,
}

impl AmalgamValues {
    pub fn bundled() -> Result<Self, Error> {
        let v: Self =
            toml::from_str(SOURCE).map_err(|e| Error::Data(format!("amalgam values: {e}")))?;
        v.validate()?;
        Ok(v)
    }

    pub fn validate(&self) -> Result<(), Error> {
        let frac = |x: f64| x.is_finite() && (0.0..1.0).contains(&x);
        let range = |lo: f64, hi: f64| lo.is_finite() && lo > 0.0 && hi > lo;
        let p = &self.patio;
        let series_ok = p.progress.len() >= 2
            && p.progress[0] == [0.0, 0.0]
            && p.progress
                .windows(2)
                .all(|w| w[1][0] > w[0][0] && w[1][1] >= w[0][1])
            && p.progress.iter().all(|x| (0.0..=1.0).contains(&x[1]))
            && (p.progress[p.progress.len() - 1][1] - 1.0).abs() < 1e-12;
        let ok = self.schema_version == 1
            && range(p.days_min, p.days_max)
            && range(p.temperature_min_k, p.temperature_max_k)
            && p.frozen_k > p.temperature_min_k
            && p.reference_k > 0.0
            && p.q10 >= 1.0
            && p.salt_max > 0.0
            && p.salt_max < 1.0
            && p.salt_full > 0.0
            && p.salt_full <= p.salt_max
            && p.vitriol_max > 0.0
            && p.vitriol_max < 1.0
            && p.ultimate > 0.0
            && p.ultimate <= 1.0
            && frac(p.mercury_alone_share)
            && p.amalgam_min_ratio > 0.0
            && frac(p.floured)
            && series_ok
            && self.wash.amalgam_mercury_ratio >= p.amalgam_min_ratio
            && range(self.retort.min_k, self.retort.max_k)
            && frac(self.retort.vapour_loss)
            && frac(self.retort.retained)
            && self.ore.iter().all(|o| {
                frac(o.ag2s)
                    && frac(o.agcl)
                    && frac(o.ag)
                    && frac(o.fes2)
                    && o.ag2s + o.agcl + o.ag + o.fes2 <= 1.0
            });
        if ok {
            Ok(())
        } else {
            Err(Error::Data("amalgam values out of range".into()))
        }
    }

    /// The share of what is finally had that a heap has given after `effective_days`.
    pub fn progress_at(&self, effective_days: f64) -> f64 {
        let s = &self.patio.progress;
        if !(effective_days.is_finite() && effective_days > 0.0) {
            return 0.0;
        }
        for w in s.windows(2) {
            if effective_days <= w[1][0] {
                let t = (effective_days - w[0][0]) / (w[1][0] - w[0][0]);
                return w[0][1] + t * (w[1][1] - w[0][1]);
            }
        }
        s[s.len() - 1][1]
    }
}

// ---------------------------------------------------------------------------
// Amounts
// ---------------------------------------------------------------------------

/// The chemicals of the patio in a lot, mol.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct PatioAmounts {
    pub ag: f64,
    pub ag2s: f64,
    pub agcl: f64,
    pub hg: f64,
    pub calomel: f64,
    pub hgs: f64,
    pub fes2: f64,
    pub sio2: f64,
    pub nacl: f64,
    pub na2so4: f64,
    pub vitriol: f64,
    pub cus: f64,
    pub cucl: f64,
    pub water: f64,
}

type Item = (
    &'static str,
    &'static str,
    &'static str,
    fn(&PatioAmounts) -> f64,
    fn(&mut PatioAmounts) -> &mut f64,
);

const ITEMS: [Item; 14] = [
    ("substance.silver", "Ag", "s", |a| a.ag, |a| &mut a.ag),
    (
        "substance.silver_sulfide",
        "Ag2S",
        "s",
        |a| a.ag2s,
        |a| &mut a.ag2s,
    ),
    (
        "substance.chlorargyrite",
        "AgCl",
        "s",
        |a| a.agcl,
        |a| &mut a.agcl,
    ),
    ("substance.mercury", "Hg", "l", |a| a.hg, |a| &mut a.hg),
    (
        "substance.calomel",
        "Hg2Cl2",
        "s",
        |a| a.calomel,
        |a| &mut a.calomel,
    ),
    (
        "substance.metacinnabar",
        "HgS",
        "s",
        |a| a.hgs,
        |a| &mut a.hgs,
    ),
    (
        "species.legacy_071",
        "FeS2",
        "s",
        |a| a.fes2,
        |a| &mut a.fes2,
    ),
    ("substance.quartz", "SiO2", "s", |a| a.sio2, |a| &mut a.sio2),
    (
        "species.legacy_020",
        "NaCl",
        "s",
        |a| a.nacl,
        |a| &mut a.nacl,
    ),
    (
        "species.legacy_036",
        "Na2SO4",
        "s",
        |a| a.na2so4,
        |a| &mut a.na2so4,
    ),
    (
        "substance.chalcanthite",
        "CuSO4·5H2O",
        "s",
        |a| a.vitriol,
        |a| &mut a.vitriol,
    ),
    ("substance.covellite", "CuS", "s", |a| a.cus, |a| &mut a.cus),
    (
        "substance.nantokite",
        "CuCl",
        "s",
        |a| a.cucl,
        |a| &mut a.cucl,
    ),
    (
        "species.legacy_001",
        "H2O",
        "l",
        |a| a.water,
        |a| &mut a.water,
    ),
];

const REFUSED: &str = "a substance the patio does not take";

impl PatioAmounts {
    /// The chemicals of a lot, and rock of unreported composition, which passes through.
    pub fn of_lot(lot: &Lot) -> Result<(Self, Vec<Component>), Error> {
        let mut a = Self::default();
        let mut inert = Vec::new();
        for c in &lot.components {
            match c {
                Component::Chemical {
                    record,
                    formula,
                    mol,
                    ..
                } => {
                    let item = ITEMS
                        .iter()
                        .find(|(r, f, _, _, _)| f == formula && r == record)
                        .or_else(|| ITEMS.iter().find(|(_, f, _, _, _)| f == formula))
                        .ok_or(Error::Input(REFUSED))?;
                    *(item.4)(&mut a) += mol;
                }
                Component::Phase {
                    species: super::thermo::Species::Quartz,
                    mol,
                } => a.sio2 += mol,
                Component::Unresolved { .. } => inert.push(c.clone()),
                _ => return Err(Error::Input(REFUSED)),
            }
        }
        Ok((a, inert))
    }

    pub fn lot(&self, material: &str, origin: &str) -> Lot {
        let components = ITEMS
            .iter()
            .filter(|(_, _, _, get, _)| get(self) > 0.0)
            .map(|(record, formula, phase, get, _)| Component::Chemical {
                record: (*record).into(),
                formula: (*formula).into(),
                phase: (*phase).into(),
                mol: get(self),
            })
            .collect();
        Lot::new(material, origin, components)
    }

    /// Silver atoms in whatever form.
    pub fn silver_mol(&self) -> f64 {
        self.ag + 2.0 * self.ag2s + self.agcl
    }

    /// Mercury atoms in whatever form.
    pub fn mercury_mol(&self) -> f64 {
        self.hg + 2.0 * self.calomel + self.hgs
    }

    pub fn mass_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        let mut m = 0.0;
        for (_, formula, _, get, _) in ITEMS {
            let n = get(self);
            if n > 0.0 {
                m += n * molar_mass(formula, elements)?;
            }
        }
        Ok(m)
    }
}

fn add(map: &mut BTreeMap<String, f64>, element: &str, mol: f64) {
    if mol != 0.0 {
        *map.entry(element.to_owned()).or_insert(0.0) += mol;
    }
}

/// An ore sample of the bench as a lot of `mass_kg`.
pub fn ore_lot(
    sample: &str,
    mass_kg: f64,
    values: &AmalgamValues,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    let ore = values
        .ore
        .iter()
        .find(|o| o.id == sample)
        .ok_or(Error::Input("unknown silver ore sample"))?;
    if !(mass_kg.is_finite() && mass_kg > 0.0) {
        return Err(Error::Input("lot mass must be positive"));
    }
    let n = |share: f64, formula: &str| -> Result<f64, Error> {
        Ok(share * mass_kg / molar_mass(formula, elements)?)
    };
    let a = PatioAmounts {
        ag2s: n(ore.ag2s, "Ag2S")?,
        agcl: n(ore.agcl, "AgCl")?,
        ag: n(ore.ag, "Ag")?,
        fes2: n(ore.fes2, "FeS2")?,
        sio2: n(1.0 - ore.ag2s - ore.agcl - ore.ag - ore.fes2, "SiO2")?,
        ..PatioAmounts::default()
    };
    Ok(a.lot(ORE_RECORD, "patio-bench-stock"))
}

// ---------------------------------------------------------------------------
// The heap
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatioSettings {
    /// Days the heap is worked before it is washed.
    pub days: f64,
    /// Mean temperature of the heap, K.
    pub temperature_k: f64,
}

impl PatioSettings {
    pub fn seconds(&self) -> Result<f64, Error> {
        if !(self.days.is_finite() && self.days > 0.0) {
            return Err(Error::Input("the heap needs a positive number of days"));
        }
        Ok(self.days * SECONDS_PER_DAY)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatioResult {
    pub settings: PatioSettings,
    /// Silver and the mercury alloyed with it, drained to a paste.
    pub amalgam: PatioAmounts,
    /// Free quicksilver recovered in the washing.
    pub quicksilver: PatioAmounts,
    /// The washed heap: the ore left, the products of the reactions and the floured mercury.
    pub tailings: PatioAmounts,
    pub inert: Vec<Component>,
    /// Share of the silver of the ore in the amalgam.
    pub recovery: f64,
    /// Silver obtained by each route, mol.
    pub silver_by_copper: f64,
    pub silver_by_mercury: f64,
    pub silver_from_chloride: f64,
    pub silver_native: f64,
    /// Mercury lost to calomel and black sulfide, and floured, mol (all in the tailings).
    pub mercury_chemical_mol: f64,
    pub mercury_floured_mol: f64,
    /// Mercury lost in the washing per mass of silver in the amalgam (kg/kg); none if no silver.
    pub mercury_lost_per_silver: Option<f64>,
    pub unmodelled: Vec<String>,
}

impl PatioResult {
    pub fn amalgam_lot(&self, origin: &str) -> Lot {
        self.amalgam.lot(AMALGAM_RECORD, origin)
    }
    pub fn quicksilver_lot(&self, origin: &str) -> Lot {
        self.quicksilver.lot(QUICKSILVER_RECORD, origin)
    }
    pub fn tailings_lot(&self, origin: &str) -> Lot {
        let mut lot = self.tailings.lot(TAILINGS_RECORD, origin);
        lot.components.extend(self.inert.iter().cloned());
        lot
    }
}

fn only(a: &PatioAmounts, keep: PatioAmounts) -> bool {
    *a == keep
}

/// A heap of ore treated with salt, blue vitriol and quicksilver for `settings.days`, then washed.
pub fn patio(
    ore: &Lot,
    salt: &Lot,
    vitriol: &Lot,
    mercury: &Lot,
    settings: &PatioSettings,
    values: &AmalgamValues,
    elements: &ElementTable,
) -> Result<PatioResult, Error> {
    for lot in [ore, salt, vitriol, mercury] {
        lot.validate(elements)?;
    }
    settings.seconds()?;
    let v = &values.patio;
    if !(settings.days >= v.days_min && settings.days <= v.days_max) {
        return Err(Error::Range("a heap is worked between 1 and 90 days"));
    }
    if !(settings.temperature_k.is_finite()
        && (v.temperature_min_k..=v.temperature_max_k).contains(&settings.temperature_k))
    {
        return Err(Error::Range("the heap is at 263 to 318 K"));
    }
    let (o, inert) = PatioAmounts::of_lot(ore)?;
    let (s, s_inert) = PatioAmounts::of_lot(salt)?;
    let (c, c_inert) = PatioAmounts::of_lot(vitriol)?;
    let (m, m_inert) = PatioAmounts::of_lot(mercury)?;
    if !(s_inert.is_empty() && c_inert.is_empty() && m_inert.is_empty()) {
        return Err(Error::Input(REFUSED));
    }
    let ore_chemicals = PatioAmounts {
        ag: o.ag,
        ag2s: o.ag2s,
        agcl: o.agcl,
        fes2: o.fes2,
        sio2: o.sio2,
        ..PatioAmounts::default()
    };
    if !only(&o, ore_chemicals)
        || !only(
            &s,
            PatioAmounts {
                nacl: s.nacl,
                ..PatioAmounts::default()
            },
        )
        || !only(
            &c,
            PatioAmounts {
                vitriol: c.vitriol,
                ..PatioAmounts::default()
            },
        )
        || !only(
            &m,
            PatioAmounts {
                hg: m.hg,
                ..PatioAmounts::default()
            },
        )
    {
        return Err(Error::Input(
            "the heap takes ore, salt, blue vitriol and quicksilver, each as itself",
        ));
    }
    let ore_kg = ore.mass_kg(elements)?;
    if !(ore_kg.is_finite() && ore_kg > 0.0) {
        return Err(Error::Input("the heap holds no ore"));
    }
    let salt_share = s.mass_kg(elements)? / ore_kg;
    let vitriol_share = c.mass_kg(elements)? / ore_kg;
    if salt_share > v.salt_max * (1.0 + 1e-9) {
        return Err(Error::Range("the salt is above 10 % of the ore"));
    }
    if vitriol_share > v.vitriol_max * (1.0 + 1e-9) {
        return Err(Error::Range("the blue vitriol is above 1 % of the ore"));
    }
    if o.silver_mol() <= 0.0 {
        return Err(Error::Input("the ore holds no silver"));
    }
    if m.hg <= 0.0 {
        return Err(Error::Input("the heap needs quicksilver"));
    }

    let m_ag = molar_mass("Ag", elements)?;
    let m_hg = molar_mass("Hg", elements)?;
    // Progress of the treatment and what can finally be had.
    let effective_days = if settings.temperature_k <= v.frozen_k {
        0.0
    } else {
        settings.days * v.q10.powf((settings.temperature_k - v.reference_k) / 10.0)
    };
    let salt_factor = (salt_share / v.salt_full).min(1.0);
    let reach = values.progress_at(effective_days) * v.ultimate * salt_factor;

    // Cupric chloride from the vitriol, reduced by mercury to cuprous chloride and calomel.
    let cu = c.vitriol.min(s.nacl / 2.0).min(m.hg);
    let cucl = cu;
    let mut calomel = cu / 2.0;
    let mercury_after_copper = m.hg - cu;

    // What the routes could take, mol of silver.
    let sulfide_silver = 2.0 * o.ag2s;
    let sulfide_target = reach * sulfide_silver;
    let by_copper_cap = 2.0 * cucl;
    let want_copper = sulfide_target.min(by_copper_cap);
    let want_mercury = (sulfide_target - want_copper)
        .min(v.mercury_alone_share * sulfide_silver)
        .max(0.0);
    let want_chloride = reach * o.agcl;
    let want_native = reach * o.ag;
    // Mercury spent by the reactions and mercury held by the amalgam, per mol of silver.
    let amalgam_min_mol_per_ag = v.amalgam_min_ratio * m_ag / m_hg;
    let silver_total_want = want_copper + want_mercury + want_chloride + want_native;
    let chemical_want = 0.5 * want_copper + 0.5 * want_mercury + want_chloride;
    let need = chemical_want + amalgam_min_mol_per_ag * silver_total_want;
    let f = if need > 0.0 {
        (mercury_after_copper / need).min(1.0)
    } else {
        0.0
    };
    let by_copper = f * want_copper;
    let by_mercury = f * want_mercury;
    let from_chloride = f * want_chloride;
    let native = f * want_native;

    // The reactions.
    let ag2s_used = 0.5 * (by_copper + by_mercury);
    calomel += 0.25 * by_copper + 0.5 * from_chloride;
    let hgs = 0.5 * by_mercury;
    let cus = 0.5 * by_copper;
    let hg_chemical = 0.5 * by_copper + 0.5 * by_mercury + from_chloride;
    let free_mercury = mercury_after_copper - hg_chemical;
    let floured = (v.floured * m.hg).min(free_mercury);
    let silver_out = by_copper + by_mercury + from_chloride + native;
    let alloy_target = values.wash.amalgam_mercury_ratio * silver_out * m_ag / m_hg;
    let alloyed = alloy_target.min(free_mercury - floured);
    let free_out = free_mercury - floured - alloyed;

    let amalgam = PatioAmounts {
        ag: silver_out,
        hg: alloyed,
        ..PatioAmounts::default()
    };
    let quicksilver = PatioAmounts {
        hg: free_out,
        ..PatioAmounts::default()
    };
    let tailings = PatioAmounts {
        ag: o.ag - native,
        ag2s: o.ag2s - ag2s_used,
        agcl: o.agcl - from_chloride,
        hg: floured,
        calomel,
        hgs,
        fes2: o.fes2,
        sio2: o.sio2,
        nacl: s.nacl - 2.0 * cu,
        na2so4: cu,
        vitriol: c.vitriol - cu,
        cus,
        cucl: cucl - 0.5 * by_copper,
        water: 5.0 * cu,
    };
    let silver_in = o.silver_mol();
    let lost_mol = floured + hg_chemical + cu;
    Ok(PatioResult {
        settings: *settings,
        recovery: silver_out / silver_in,
        silver_by_copper: by_copper,
        silver_by_mercury: by_mercury,
        silver_from_chloride: from_chloride,
        silver_native: native,
        mercury_chemical_mol: hg_chemical + cu,
        mercury_floured_mol: floured,
        mercury_lost_per_silver: (silver_out > 0.0).then(|| lost_mol * m_hg / (silver_out * m_ag)),
        unmodelled: vec![
            "iron sulfates, copper oxychloride and the air".into(),
            "the rate of each reaction and the weather of the heap".into(),
            "copper sulfide turned back to sulfate".into(),
        ],
        amalgam,
        quicksilver,
        tailings,
        inert,
    })
}

// ---------------------------------------------------------------------------
// The bench heap: reagents drawn from stocks
// ---------------------------------------------------------------------------

/// A heap on the bench: the reagents are drawn from stock lots by the shares the player sets.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BenchHeapSettings {
    pub days: f64,
    pub temperature_k: f64,
    /// Salt as a share of the ore's mass.
    pub salt_share: f64,
    /// Blue vitriol (the crystals) as a share of the ore's mass.
    pub vitriol_share: f64,
    /// Quicksilver as a multiple of the silver of the ore (mass per mass).
    pub mercury_per_silver: f64,
}

impl BenchHeapSettings {
    pub fn patio(&self) -> PatioSettings {
        PatioSettings {
            days: self.days,
            temperature_k: self.temperature_k,
        }
    }
}

/// The reagents of a bench heap and what is left of the stocks.
#[derive(Debug, Clone, PartialEq)]
pub struct HeapReagents {
    pub salt: Lot,
    pub vitriol: Lot,
    pub mercury: Lot,
    pub salt_left: Option<Lot>,
    pub vitriol_left: Option<Lot>,
    pub mercury_left: Option<Lot>,
}

fn draw_from(
    stock: &Lot,
    need_kg: f64,
    elements: &ElementTable,
) -> Result<(Lot, Option<Lot>), Error> {
    let have = stock.mass_kg(elements)?;
    if !(need_kg.is_finite() && need_kg >= 0.0) {
        return Err(Error::Input("reagent amounts must be nonnegative"));
    }
    if need_kg == 0.0 {
        // None of it is a choice: an empty lot, the stock untouched.
        return Ok((
            Lot::new(stock.material.as_str(), "none", vec![]),
            Some(stock.clone()),
        ));
    }
    if need_kg > have * (1.0 + 1e-12) {
        return Err(Error::Input("the stock holds less than the heap takes"));
    }
    if need_kg >= have * (1.0 - 1e-12) {
        return Ok((stock.clone(), None));
    }
    let (taken, left) = stock.split(need_kg / have)?;
    Ok((taken, Some(left)))
}

/// Draw the reagents of a bench heap from the stocks.
pub fn draw_reagents(
    ore: &Lot,
    salt_stock: &Lot,
    vitriol_stock: &Lot,
    mercury_stock: &Lot,
    settings: &BenchHeapSettings,
    elements: &ElementTable,
) -> Result<HeapReagents, Error> {
    ore.validate(elements)?;
    let (o, _) = PatioAmounts::of_lot(ore)?;
    let ore_kg = ore.mass_kg(elements)?;
    let silver_kg = o.silver_mol() * molar_mass("Ag", elements)?;
    let shares = [
        settings.salt_share,
        settings.vitriol_share,
        settings.mercury_per_silver,
    ];
    if !shares.iter().all(|x| x.is_finite() && *x >= 0.0) {
        return Err(Error::Input("reagent amounts must be nonnegative"));
    }
    let (salt, salt_left) = draw_from(salt_stock, settings.salt_share * ore_kg, elements)?;
    let (vitriol, vitriol_left) =
        draw_from(vitriol_stock, settings.vitriol_share * ore_kg, elements)?;
    let (mercury, mercury_left) = draw_from(
        mercury_stock,
        settings.mercury_per_silver * silver_kg,
        elements,
    )?;
    Ok(HeapReagents {
        salt,
        vitriol,
        mercury,
        salt_left,
        vitriol_left,
        mercury_left,
    })
}

// ---------------------------------------------------------------------------
// Distillation of the amalgam
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DistilSettings {
    pub retort_k: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DistilResult {
    pub settings: DistilSettings,
    /// Mercury run into the water trough.
    pub quicksilver: PatioAmounts,
    /// The silver left in the retort, with the mercury that stays in it.
    pub silver: PatioAmounts,
    /// Mercury that left the retort as vapour, mol.
    pub vapour_to_air_mol: f64,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
    pub unmodelled: Vec<String>,
}

impl DistilResult {
    pub fn quicksilver_lot(&self, origin: &str) -> Lot {
        self.quicksilver.lot(QUICKSILVER_RECORD, origin)
    }
    pub fn silver_lot(&self, origin: &str) -> Lot {
        self.silver.lot(SILVER_RECORD, origin)
    }
}

/// The drained amalgam heated in an iron retort with a water trough: the mercury distils over and
/// the silver stays.
pub fn distil(
    amalgam: &Lot,
    settings: &DistilSettings,
    values: &AmalgamValues,
    elements: &ElementTable,
) -> Result<DistilResult, Error> {
    amalgam.validate(elements)?;
    let r = &values.retort;
    if !(settings.retort_k.is_finite() && (r.min_k..=r.max_k).contains(&settings.retort_k)) {
        return Err(Error::Range("the retort is between 673 and 1073 K"));
    }
    let (a, inert) = PatioAmounts::of_lot(amalgam)?;
    let kept = PatioAmounts {
        ag: a.ag,
        hg: a.hg,
        ..PatioAmounts::default()
    };
    if !inert.is_empty() || !only(&a, kept) || a.ag <= 0.0 || a.hg <= 0.0 {
        return Err(Error::Input("the retort takes silver amalgam"));
    }
    let vapour = r.vapour_loss * a.hg;
    let retained = r.retained * a.hg;
    let mut exchange = BTreeMap::new();
    add(&mut exchange, "Hg", -vapour);
    Ok(DistilResult {
        settings: *settings,
        quicksilver: PatioAmounts {
            hg: a.hg - vapour - retained,
            ..PatioAmounts::default()
        },
        silver: PatioAmounts {
            ag: a.ag,
            hg: retained,
            ..PatioAmounts::default()
        },
        vapour_to_air_mol: vapour,
        atmosphere_exchange_mol: exchange,
        unmodelled: vec![
            "the base metals and gold of a real amalgam".into(),
            "the fire and its fuel".into(),
        ],
    })
}

/// Ledger check used by tests: the records of the patio exist.
pub fn records_exist(ledger: &Ledger) -> bool {
    ITEMS.iter().all(|(r, _, _, _, _)| ledger.get(r).is_some())
        && [
            ORE_RECORD,
            TAILINGS_RECORD,
            AMALGAM_RECORD,
            SILVER_RECORD,
            QUICKSILVER_RECORD,
        ]
        .iter()
        .all(|r| ledger.get(r).is_some())
}
