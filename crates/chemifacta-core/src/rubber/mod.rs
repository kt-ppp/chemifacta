//! POLY1b (docs/core/POLY1b.md): natural rubber from the latex of the
//! planet's latex tree [fiction; its make-up is a real analysis], coagulated
//! with acetic acid, milled with sulphur and cured only at the measured
//! points of Weber's (1902) table and ebonites. The combined sulphur is
//! determined as Weber did (acetone extraction, Carius); how a piece swells
//! and stretches is told only in stages.
//!
//! Lots are ORG1b organic lots: the rubber hydrocarbon is a POLY1a polymer
//! part (units of isoprene, molecules not measured), free sulphur, water and
//! acid are components, and the proteins, resins, sugar and mineral matter,
//! whose elements were not analysed, are unresolved masses. Vulcanisation is
//! an addition (Weber pp.86-89): the combined sulphur goes into a sulphur
//! bridge entry whose count is unmeasured and which takes no hydrogen, so no
//! crosslink density is claimed; no hydrogen sulphide leaves
//! [simplification].

pub mod data;
pub mod view;
pub mod works;

use std::collections::BTreeMap;

use thiserror::Error;

use crate::{
    element::ElementTable,
    ledger::Ledger,
    metallurgy::lot::species_molar_mass_formula,
    organic::{OrganicComponent, OrganicError, OrganicLot, UnidentifiedComposition},
    polymer::{Link, Measure, PolymerComponent},
    species::Phase,
};

pub const LATEX_RECORD: &str = "material.rubber_latex";
pub const SERUM_RECORD: &str = "material.latex_serum";
pub const RAW_RECORD: &str = "material.raw_rubber";
pub const MIX_RECORD: &str = "material.rubber_sulfur_mix";
pub const SOFT_RECORD: &str = "material.soft_vulcanized_rubber";
pub const EBONITE_RECORD: &str = "material.ebonite";
pub const EXTRACT_RECORD: &str = "material.rubber_acetone_extract";
pub const ACID_SPECIES: &str = "substance.acetic_acid";
pub const SULPHUR_SPECIES: &str = "species.legacy_063";
pub const WATER_SPECIES: &str = "species.legacy_001";
pub const RUBBER_POLYMER: &str = "polymer.cis_1_4_polyisoprene";
pub const ISOPRENE_UNIT: &str = "unit.cis_1_4_isoprene";
pub const SULPHUR_BRIDGE: &str = "link.sulfur_bridge";
/// Latex constituents whose elements were not analysed.
pub const ALBUMEN: &str = "latex_albumen";
pub const RESIN: &str = "latex_resin";
pub const SUGAR: &str = "latex_sugar";
pub const MINERAL: &str = "latex_mineral";

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RubberError {
    /// A refusal the screen words by its code.
    #[error("rubber refused: {0}")]
    Refused(&'static str),
    #[error("rubber data error: {0}")]
    Data(String),
    #[error("rubber balance: {0}")]
    Balance(String),
}

impl From<OrganicError> for RubberError {
    fn from(e: OrganicError) -> Self {
        Self::Data(e.to_string())
    }
}

pub(crate) fn refused<T>(code: &'static str) -> Result<T, RubberError> {
    Err(RubberError::Refused(code))
}

fn require(ok: bool, code: &'static str) -> Result<(), RubberError> {
    if ok { Ok(()) } else { refused(code) }
}

fn within(value: f64, range: [f64; 2]) -> bool {
    value >= range[0] * (1.0 - 1e-9) && value <= range[1] * (1.0 + 1e-9)
}

/// The ledger and element table the operations read.
pub struct Tables {
    pub ledger: Ledger,
    pub elements: ElementTable,
}

impl Tables {
    pub fn builtin() -> Result<Self, RubberError> {
        Ok(Self {
            ledger: Ledger::builtin().map_err(|e| RubberError::Data(e.to_string()))?,
            elements: ElementTable::builtin().map_err(|e| RubberError::Data(e.to_string()))?,
        })
    }

    pub fn molar_kg(&self, formula: &str) -> Result<f64, RubberError> {
        species_molar_mass_formula(formula, &self.elements)
            .map_err(|e| RubberError::Data(e.to_string()))
    }

    pub fn mass_kg(&self, lot: &OrganicLot) -> Result<f64, RubberError> {
        Ok(lot.mass_kg(&self.ledger, &self.elements)?)
    }
}

// ----------------------------------------------------------- the stocks

fn component(record: &str, phase: Phase, mol: f64) -> OrganicComponent {
    OrganicComponent {
        record: record.to_owned(),
        phase,
        mol,
    }
}

fn unresolved(label: &str, kg: f64) -> Result<UnidentifiedComposition, RubberError> {
    Ok(UnidentifiedComposition::from_unresolved_mass(label, kg)?)
}

fn lot(
    material: &str,
    origin: &str,
    components: Vec<OrganicComponent>,
    rest: Vec<UnidentifiedComposition>,
    polymers: Vec<PolymerComponent>,
    t: &Tables,
) -> Result<OrganicLot, RubberError> {
    Ok(
        OrganicLot::new(material, origin, components, rest, &t.ledger, &t.elements)?
            .with_polymers(polymers, &t.ledger, &t.elements)?,
    )
}

/// `kg` of latex of the sourced make-up.
pub fn latex_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, RubberError> {
    require(kg.is_finite() && kg > 0.0, "short")?;
    let l = &data::sourced()?.latex;
    let share = |percent: f64| kg * percent / 100.0;
    let rubber = PolymerComponent::from_unit_mass(
        RUBBER_POLYMER,
        &[(ISOPRENE_UNIT.to_owned(), 1.0)].into(),
        share(l.rubber),
        &t.ledger,
        &t.elements,
    )?;
    lot(
        LATEX_RECORD,
        origin,
        vec![component(
            WATER_SPECIES,
            Phase::Liquid,
            share(l.water) / t.molar_kg("H2O")?,
        )],
        vec![
            unresolved(ALBUMEN, share(l.albumen))?,
            unresolved(RESIN, share(l.resins))?,
            unresolved(SUGAR, share(l.sugar))?,
            unresolved(MINERAL, share(l.mineral))?,
        ],
        vec![rubber],
        t,
    )
}

fn pure(
    material: &str,
    species: &str,
    phase: Phase,
    formula: &str,
    kg: f64,
    origin: &str,
    t: &Tables,
) -> Result<OrganicLot, RubberError> {
    require(kg.is_finite() && kg > 0.0, "short")?;
    lot(
        material,
        origin,
        vec![component(species, phase, kg / t.molar_kg(formula)?)],
        Vec::new(),
        Vec::new(),
        t,
    )
}

/// `kg` of acetic acid, taken as pure [simplification].
pub fn acid_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, RubberError> {
    pure(
        ACID_SPECIES,
        ACID_SPECIES,
        Phase::Liquid,
        "C2H4O2",
        kg,
        origin,
        t,
    )
}

/// `kg` of precipitated sulphur.
pub fn sulphur_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, RubberError> {
    pure(
        SULPHUR_SPECIES,
        SULPHUR_SPECIES,
        Phase::Solid,
        "S",
        kg,
        origin,
        t,
    )
}

// -------------------------------------------------------------- taking

/// `(kg taken, the rest)`; the whole lot when `kg` is its mass within 1 mg.
pub fn take_kg(
    source: &OrganicLot,
    kg: f64,
    t: &Tables,
) -> Result<(OrganicLot, Option<OrganicLot>), RubberError> {
    let mass = t.mass_kg(source)?;
    require(kg.is_finite() && kg > 0.0 && kg <= mass + 1e-6, "short")?;
    if kg >= mass - 1e-6 {
        return Ok((source.clone(), None));
    }
    let (taken, rest) = source.split(kg / mass, &t.ledger, &t.elements)?;
    Ok((taken, Some(rest)))
}

/// What may be poured together: only liquids and powders onto more of
/// themselves; rubber is cut, not poured together.
pub fn pours_together(onto: &OrganicLot, taken: &OrganicLot) -> bool {
    onto.material == taken.material
        && [LATEX_RECORD, SERUM_RECORD, ACID_SPECIES, SULPHUR_SPECIES]
            .contains(&onto.material.as_str())
}

// ----------------------------------------------------------- the audit

/// Elements (mol) and unresolved masses (kg) of lots together.
pub fn totals(lots: &[&OrganicLot], t: &Tables) -> Result<BTreeMap<String, f64>, RubberError> {
    let mut out = BTreeMap::new();
    for l in lots {
        for (e, n) in l.element_mol(&t.ledger, &t.elements)? {
            *out.entry(e).or_default() += n;
        }
        for u in l.unidentified.iter().filter(|u| u.element_mol.is_empty()) {
            *out.entry(format!("unresolved:{}", u.label)).or_default() += u.mass_kg;
        }
    }
    Ok(out)
}

fn audit(before: &[&OrganicLot], after: &[&OrganicLot], t: &Tables) -> Result<(), RubberError> {
    let (a, b) = (totals(before, t)?, totals(after, t)?);
    let scale: f64 = a.values().map(|v| v.abs()).sum::<f64>().max(1e-12);
    for key in a.keys().chain(b.keys()) {
        let (x, y) = (
            a.get(key).copied().unwrap_or(0.0),
            b.get(key).copied().unwrap_or(0.0),
        );
        if (x - y).abs() > 1e-10 * scale {
            return Err(RubberError::Balance(format!("{key}: {x} -> {y}")));
        }
    }
    Ok(())
}

// --------------------------------------------------------- coagulation

#[derive(Debug, Clone, PartialEq)]
pub struct Coagulated {
    /// Washed and dried.
    pub rubber: OrganicLot,
    pub serum: OrganicLot,
    pub latex_left: Option<OrganicLot>,
    pub acid_left: Option<OrganicLot>,
}

/// Coagulate `latex_kg` of latex with `acid_kg` of acetic acid.
pub fn coagulate(
    latex: &OrganicLot,
    latex_kg: f64,
    acid: &OrganicLot,
    acid_kg: f64,
    t: &Tables,
) -> Result<Coagulated, RubberError> {
    let s = &data::settings()?.coagulation;
    require(latex.material == LATEX_RECORD, "not_latex")?;
    require(
        acid.material == ACID_SPECIES && acid.unidentified.is_empty() && acid.polymers.is_empty(),
        "not_acid",
    )?;
    require(within(latex_kg, s.latex_charge_range_kg), "charge_range")?;
    let (charge, latex_left) = take_kg(latex, latex_kg, t)?;
    require(
        within(acid_kg / t.mass_kg(&charge)?, s.acid_fraction_range),
        "acid_dose",
    )?;
    let (dose, acid_left) = take_kg(acid, acid_kg, t)?;
    let keeps = |label: &str| label == ALBUMEN || label == RESIN;
    let (kept, drained): (Vec<_>, Vec<_>) = charge
        .unidentified
        .iter()
        .cloned()
        .partition(|u| keeps(&u.label));
    let origin = charge.origin.clone();
    let rubber = lot(
        RAW_RECORD,
        &origin,
        Vec::new(),
        kept,
        charge.polymers.clone(),
        t,
    )?;
    let mut components = charge.components.clone();
    components.extend(dose.components.iter().cloned());
    let serum = lot(SERUM_RECORD, &origin, components, drained, Vec::new(), t)?;
    audit(&[&charge, &dose], &[&rubber, &serum], t)?;
    Ok(Coagulated {
        rubber,
        serum,
        latex_left,
        acid_left,
    })
}

// -------------------------------------------------------------- mixing

/// The free sulphur in a lot, kg.
pub fn free_sulphur_kg(lot: &OrganicLot, t: &Tables) -> Result<f64, RubberError> {
    Ok(lot.mol_of(SULPHUR_SPECIES, Phase::Solid) * t.molar_kg("S")?)
}

/// Sulphur per hundred of raw rubber (everything but the free sulphur), by
/// mass: the book's "parts".
pub fn sulphur_parts(mix: &OrganicLot, t: &Tables) -> Result<f64, RubberError> {
    let free = free_sulphur_kg(mix, t)?;
    let rubber = t.mass_kg(mix)? - free;
    require(rubber > 0.0, "not_rubber")?;
    Ok(100.0 * free / rubber)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mixed {
    pub mix: OrganicLot,
    pub rubber_left: Option<OrganicLot>,
    pub sulphur_left: Option<OrganicLot>,
}

/// Mill `sulphur_kg` of sulphur into `rubber_kg` of raw rubber.
pub fn mix_sulphur(
    rubber: &OrganicLot,
    rubber_kg: f64,
    sulphur: &OrganicLot,
    sulphur_kg: f64,
    t: &Tables,
) -> Result<Mixed, RubberError> {
    require(rubber.material == RAW_RECORD, "not_raw_rubber")?;
    require(
        sulphur.material == SULPHUR_SPECIES
            && sulphur.unidentified.is_empty()
            && sulphur.polymers.is_empty(),
        "not_sulphur",
    )?;
    require(
        within(rubber_kg, data::settings()?.mixing.rubber_charge_range_kg),
        "charge_range",
    )?;
    let (base, rubber_left) = take_kg(rubber, rubber_kg, t)?;
    let (dose, sulphur_left) = take_kg(sulphur, sulphur_kg, t)?;
    let mut components = base.components.clone();
    components.extend(dose.components.iter().cloned());
    let mix = lot(
        MIX_RECORD,
        &base.origin,
        components,
        base.unidentified.clone(),
        base.polymers.clone(),
        t,
    )?;
    audit(&[&base, &dose], &[&mix], t)?;
    Ok(Mixed {
        mix,
        rubber_left,
        sulphur_left,
    })
}

// ------------------------------------------------------------- curing

/// A measured point a cure can run at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Node {
    pub hard: bool,
    pub temperature_c: f64,
    pub minutes: f64,
    /// Combined sulphur, percent of the extracted sample.
    pub combined_percent: f64,
}

/// The measured point of a recipe of `parts` sulphur cured at
/// `temperature_k` for `minutes`, or why there is none.
pub fn find_node(parts: f64, temperature_k: f64, minutes: f64) -> Result<Node, RubberError> {
    let sourced = data::sourced()?;
    let s = &data::settings()?.cure;
    require(
        temperature_k.is_finite() && minutes.is_finite(),
        "temperature_unmeasured",
    )?;
    let at_temperature =
        |c: f64| (temperature_k - (c + 273.15)).abs() <= s.temperature_tolerance_k + 1e-9;
    let at_time = |m: f64| (minutes - m).abs() <= s.time_tolerance_minutes + 1e-9;
    let curve = &sourced.para_curve;
    if (parts - curve.sulphur_parts).abs() <= s.sulphur_parts_tolerance + 1e-9 {
        let Some(series) = curve
            .series
            .iter()
            .find(|x| at_temperature(x.temperature_c))
        else {
            return refused("temperature_unmeasured");
        };
        let Some(point) = series.points.iter().find(|p| at_time(p[0])) else {
            return refused("time_unmeasured");
        };
        if curve
            .conflicts
            .iter()
            .any(|c| c[0] == series.temperature_c && c[1] == point[0])
        {
            return refused("source_conflict");
        }
        return Ok(Node {
            hard: false,
            temperature_c: series.temperature_c,
            minutes: point[0],
            combined_percent: point[1],
        });
    }
    let recipe: Vec<_> = sourced
        .ebonite
        .nodes
        .iter()
        .filter(|n| (parts - n.sulphur_parts).abs() <= s.sulphur_parts_tolerance + 1e-9)
        .collect();
    require(!recipe.is_empty(), "recipe_unmeasured")?;
    let Some(node) = recipe.iter().find(|n| at_temperature(n.temperature_c)) else {
        return refused("temperature_unmeasured");
    };
    require(at_time(node.hours * 60.0), "time_unmeasured")?;
    Ok(Node {
        hard: true,
        temperature_c: node.temperature_c,
        minutes: node.hours * 60.0,
        combined_percent: node.combined_percent,
    })
}

/// The rubber hydrocarbon of a lot.
pub fn rubber_part(lot: &OrganicLot) -> Result<&PolymerComponent, RubberError> {
    match lot.polymers.iter().find(|p| p.record == RUBBER_POLYMER) {
        Some(p) => Ok(p),
        None => refused("not_rubber"),
    }
}

/// The rubber hydrocarbon of a solid piece: what can be stretched, soaked or
/// determined (not latex).
fn solid_rubber(lot: &OrganicLot) -> Result<&PolymerComponent, RubberError> {
    require(
        [RAW_RECORD, MIX_RECORD, SOFT_RECORD, EBONITE_RECORD].contains(&lot.material.as_str()),
        "not_rubber",
    )?;
    rubber_part(lot)
}

fn is_cured(lot: &OrganicLot) -> bool {
    lot.material == SOFT_RECORD || lot.material == EBONITE_RECORD
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cured {
    pub product: OrganicLot,
    pub combined_sulphur_kg: f64,
    pub node: Node,
}

/// Cure a whole mix lot. The combined sulphur is the node's share of rubber
/// hydrocarbon plus sulphur [analogy: Weber's extracted Para, taken as
/// rubber and sulphur]; the rest of the sulphur stays free.
pub fn cure(
    mix: &OrganicLot,
    temperature_k: f64,
    minutes: f64,
    t: &Tables,
) -> Result<Cured, RubberError> {
    if is_cured(mix) {
        return refused("already_cured");
    }
    require(mix.material == MIX_RECORD, "not_mix")?;
    require(
        within(t.mass_kg(mix)?, data::settings()?.cure.charge_range_kg),
        "charge_range",
    )?;
    let node = find_node(sulphur_parts(mix, t)?, temperature_k, minutes)?;
    let rubber = rubber_part(mix)?;
    let p = node.combined_percent / 100.0;
    let combined = rubber.unit_mass_kg(&t.ledger, &t.elements)? * p / (1.0 - p);
    let molar = t.molar_kg("S")?;
    let free = mix.mol_of(SULPHUR_SPECIES, Phase::Solid);
    let taken = combined / molar;
    if taken > free {
        return Err(RubberError::Balance(
            "more sulphur combined than mixed".into(),
        ));
    }
    let mut product = mix.clone();
    product.material = if node.hard {
        EBONITE_RECORD
    } else {
        SOFT_RECORD
    }
    .to_owned();
    for c in &mut product.components {
        if c.record == SULPHUR_SPECIES && c.phase == Phase::Solid {
            c.mol -= taken;
        }
    }
    for part in &mut product.polymers {
        if part.record == RUBBER_POLYMER {
            // Its molecules are no longer counted; the gel's soluble part is
            // not measured.
            part.gel(Measure::Unmeasured)?;
            part.links.push(Link {
                record: SULPHUR_BRIDGE.to_owned(),
                count: Measure::Unmeasured,
                atoms: [("S".to_owned(), taken)].into(),
                hydrogen_removed_mol: 0.0,
            });
        }
    }
    product.normalize()?;
    product.validate(&t.ledger, &t.elements)?;
    audit(&[mix], &[&product], t)?;
    Ok(Cured {
        product,
        combined_sulphur_kg: combined,
        node,
    })
}

/// Bench time of a cure, s: the cure and setting up.
pub fn cure_seconds(minutes: f64) -> Result<f64, RubberError> {
    Ok(minutes * 60.0 + data::settings()?.time.cure_setup_s)
}

// -------------------------------------------------------------- assay

/// `(extracted, left)` parts of a sample: acetone takes the free sulphur,
/// the resins (and any water and acid).
fn extract(sample: &OrganicLot, t: &Tables) -> Result<(OrganicLot, OrganicLot), RubberError> {
    let (resins, kept): (Vec<_>, Vec<_>) = sample
        .unidentified
        .iter()
        .cloned()
        .partition(|u| u.label == RESIN);
    let extract = lot(
        EXTRACT_RECORD,
        &sample.origin,
        sample.components.clone(),
        resins,
        Vec::new(),
        t,
    )?;
    let residue = lot(
        &sample.material,
        &sample.origin,
        Vec::new(),
        kept,
        sample.polymers.clone(),
        t,
    )?;
    Ok((extract, residue))
}

/// The combined sulphur of a lot as a share of what acetone leaves, and the
/// coefficient of vulcanisation (combined sulphur per rubber), both percent:
/// the truth, not a reading.
pub fn combined_shares(lot: &OrganicLot, t: &Tables) -> Result<(f64, f64), RubberError> {
    let rubber = rubber_part(lot)?;
    let sulphur = rubber.added_element_mol("S") * t.molar_kg("S")?;
    let (_, residue) = extract(lot, t)?;
    let rubber_kg = rubber.unit_mass_kg(&t.ledger, &t.elements)?;
    Ok((
        100.0 * sulphur / t.mass_kg(&residue)?,
        100.0 * sulphur / rubber_kg,
    ))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Assayed {
    /// What is left of the lot.
    pub rest: Option<OrganicLot>,
    /// What the acetone took.
    pub extract: OrganicLot,
    /// The extracted sample, destroyed in the sealed tube.
    pub burnt: OrganicLot,
    /// Combined sulphur, percent of the extracted sample (truth).
    pub combined_percent: f64,
}

/// Determine the combined sulphur of `sample_kg` of a rubber lot.
pub fn assay(lot: &OrganicLot, sample_kg: f64, t: &Tables) -> Result<Assayed, RubberError> {
    solid_rubber(lot)?;
    require(
        within(sample_kg, data::settings()?.assay.sample_range_kg),
        "sample_range",
    )?;
    let (sample, rest) = take_kg(lot, sample_kg, t)?;
    let (taken, burnt) = extract(&sample, t)?;
    let combined_percent = combined_shares(&sample, t)?.0;
    audit(&[&sample], &[&taken, &burnt], t)?;
    Ok(Assayed {
        rest,
        extract: taken,
        burnt,
        combined_percent,
    })
}

/// Bench time of a determination, s: the sourced extraction and the tube.
pub fn assay_seconds() -> Result<f64, RubberError> {
    Ok(data::sourced()?.para_curve.extraction_days * 86_400.0 + data::settings()?.time.carius_s)
}

// ------------------------------------------------------------- stages

fn is_hard(lot: &OrganicLot, t: &Tables) -> Result<bool, RubberError> {
    Ok(combined_shares(lot, t)?.0 >= data::settings()?.stages.hard_rubber_sulphur_percent)
}

/// How a piece behaves in benzene, a stage only: no swelling was measured
/// against a cure. Weber's remarks on raw rubber, and by analogy those on
/// cold-cured rubber in benzene and on hard rubber in carbon disulphide
/// (docs/core/POLY1b.md).
pub fn swelling(lot: &OrganicLot, t: &Tables) -> Result<&'static str, RubberError> {
    let rubber = solid_rubber(lot)?;
    Ok(if rubber.added_element_mol("S") == 0.0 {
        "swells_and_dissolves"
    } else if is_hard(lot, t)? {
        "hardly_swells"
    } else {
        "swells_undissolved"
    })
}

/// How a piece feels when stretched by hand, a stage only: raw rubber
/// plastic and sticky; from little combined sulphur to much, less
/// stretchable and stiffer (Weber pp.82, 91-92; the stage bounds are
/// provisional); hard rubber hard.
pub fn stretch(lot: &OrganicLot, t: &Tables) -> Result<&'static str, RubberError> {
    let rubber = solid_rubber(lot)?;
    if rubber.added_element_mol("S") == 0.0 {
        return Ok("plastic_tacky");
    }
    if is_hard(lot, t)? {
        return Ok("hard");
    }
    let stages = &data::settings()?.stages;
    let coefficient = combined_shares(lot, t)?.1;
    Ok(if coefficient < stages.elastic_coefficient {
        "weak_stretchy"
    } else if coefficient < stages.stiffer_coefficient {
        "elastic"
    } else {
        "stiffer"
    })
}
