//! POLY1e (docs/process/POLY1e.md): a rubber works' charge, per kg of crude
//! rubber as imported. The crude is washed and dried (what leaves, water and
//! dirt, was not analysed), milled with the sulphur of a measured cure and
//! cured at it, with the bench's own chemistry (a small sample of it, scaled:
//! every step is in proportion). The product is a soft rubber good when its
//! coefficient of vulcanisation is in the bench's "springs back" stage, a
//! hard rubber (ebonite) when its combined sulphur makes it hard, and off
//! the standard otherwise.
//!
//! The washed crude is the rubber the bench coagulates from the latex tree's
//! latex [provisional: that latex carries much resin].

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::{
    ALBUMEN, Node, RESIN, RUBBER_POLYMER, RubberError, SULPHUR_SPECIES, Tables, acid_lot,
    coagulate, combined_shares, cure, data, find_node, latex_lot, mix_sulphur, refused,
    rubber_part, sulphur_lot,
};
use crate::{organic::OrganicLot, species::Phase};

/// The water and dirt washing and drying take from crude rubber.
pub const WASHING_LOSS: &str = "rubber_water_and_dirt";
/// The sulphur the cure binds (the bridge's atoms), and the sulphur left
/// free in the product.
pub const BOUND_SULPHUR_RECORD: &str = super::SULPHUR_BRIDGE;
pub const FREE_SULPHUR_RECORD: &str = SULPHUR_SPECIES;
pub const HYDROCARBON_RECORD: &str = RUBBER_POLYMER;
/// The rubber hydrocarbon's unit.
pub const HYDROCARBON_FORMULA: &str = "C5H8";
/// Latex used for the sample the chemistry runs on, kg, and its acid.
const SAMPLE_LATEX_KG: f64 = 0.5;
const SAMPLE_ACID_KG: f64 = 0.0025;
const CELSIUS_K: f64 = 273.15;

const SETTINGS: &str = include_str!("../../../../data/rubber/rubber-works.toml");

/// A measured cure the works can run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cure {
    /// Sulphur per hundred of washed raw rubber.
    pub sulphur_parts: u32,
    pub temperature_c: u32,
    pub minutes: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub schema_version: u32,
    pub classification: String,
    pub washing_loss: f64,
    pub default_cure: Cure,
}

pub fn settings() -> Result<&'static Settings, RubberError> {
    static S: OnceLock<Result<Settings, RubberError>> = OnceLock::new();
    S.get_or_init(|| {
        let s: Settings = toml::from_str(SETTINGS).map_err(|e| RubberError::Data(e.to_string()))?;
        if s.schema_version != 1
            || s.classification != "provisional"
            || !(s.washing_loss > 0.0 && s.washing_loss < 1.0)
        {
            return Err(RubberError::Data("rubber works settings".into()));
        }
        Ok(s)
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// The measured point of a cure, or why there is none.
pub fn node_of(c: Cure) -> Result<Node, RubberError> {
    find_node(
        f64::from(c.sulphur_parts),
        f64::from(c.temperature_c) + CELSIUS_K,
        f64::from(c.minutes),
    )
}

/// Every cure the works can run: the measured points that are not refused,
/// the soft ones first, by temperature and time, then the hard ones.
pub fn options() -> Result<Vec<Cure>, RubberError> {
    let sourced = data::sourced()?;
    let curve = &sourced.para_curve;
    let soft = curve.series.iter().flat_map(|series| {
        series.points.iter().map(move |p| Cure {
            sulphur_parts: curve.sulphur_parts.round() as u32,
            temperature_c: series.temperature_c.round() as u32,
            minutes: p[0].round() as u32,
        })
    });
    let hard = sourced.ebonite.nodes.iter().map(|n| Cure {
        sulphur_parts: n.sulphur_parts.round() as u32,
        temperature_c: n.temperature_c.round() as u32,
        minutes: (n.hours * 60.0).round() as u32,
    });
    Ok(soft.chain(hard).filter(|&c| node_of(c).is_ok()).collect())
}

/// What a product sells as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grade {
    /// 「ゴム製品」
    Goods,
    /// 「エボナイト」
    Ebonite,
    /// 「規格外のゴム」
    OffStandard,
}

impl Grade {
    pub fn code(self) -> &'static str {
        match self {
            Self::Goods => "goods",
            Self::Ebonite => "ebonite",
            Self::OffStandard => "off_standard",
        }
    }
}

/// The amounts of a rubber lot: the hydrocarbon and sulphur as they are, the
/// proteins and resins and the washing's loss as unanalyzed mass.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Amounts {
    pub hydrocarbon_mol: f64,
    pub bound_sulphur_mol: f64,
    pub free_sulphur_mol: f64,
    pub albumen_kg: f64,
    pub resin_kg: f64,
    /// Water and dirt of the crude.
    pub loss_kg: f64,
}

impl Amounts {
    pub fn times(&self, k: f64) -> Self {
        Self {
            hydrocarbon_mol: self.hydrocarbon_mol * k,
            bound_sulphur_mol: self.bound_sulphur_mol * k,
            free_sulphur_mol: self.free_sulphur_mol * k,
            albumen_kg: self.albumen_kg * k,
            resin_kg: self.resin_kg * k,
            loss_kg: self.loss_kg * k,
        }
    }

    fn of(lot: &OrganicLot, t: &Tables) -> Result<Self, RubberError> {
        let rubber = rubber_part(lot)?;
        let unresolved = |label: &str| -> f64 {
            lot.unidentified
                .iter()
                .filter(|u| u.label == label)
                .map(|u| u.mass_kg)
                .sum()
        };
        let amounts = Self {
            hydrocarbon_mol: rubber.unit_mass_kg(&t.ledger, &t.elements)?
                / t.molar_kg(HYDROCARBON_FORMULA)?,
            bound_sulphur_mol: rubber.added_element_mol("S"),
            free_sulphur_mol: lot.mol_of(SULPHUR_SPECIES, Phase::Solid),
            albumen_kg: unresolved(ALBUMEN),
            resin_kg: unresolved(RESIN),
            loss_kg: 0.0,
        };
        // Nothing else is in a washed, milled or cured rubber.
        let known = amounts.mass_kg(t)?;
        let mass = t.mass_kg(lot)?;
        if (known - mass).abs() > 1e-9 * mass {
            return Err(RubberError::Balance(format!(
                "rubber amounts {known} of {mass}"
            )));
        }
        Ok(amounts)
    }

    pub fn mass_kg(&self, t: &Tables) -> Result<f64, RubberError> {
        Ok(self.hydrocarbon_mol * t.molar_kg(HYDROCARBON_FORMULA)?
            + (self.bound_sulphur_mol + self.free_sulphur_mol) * t.molar_kg("S")?
            + self.albumen_kg
            + self.resin_kg
            + self.loss_kg)
    }

    /// Elements, mol (the unanalyzed masses apart).
    pub fn element_mol(&self) -> [(&'static str, f64); 3] {
        [
            ("C", 5.0 * self.hydrocarbon_mol),
            ("H", 8.0 * self.hydrocarbon_mol),
            ("S", self.bound_sulphur_mol + self.free_sulphur_mol),
        ]
    }
}

/// The unanalyzed labels of [`Amounts`], by field.
pub const UNRESOLVED_LABELS: [&str; 3] = [ALBUMEN, RESIN, WASHING_LOSS];

/// What a kg of crude rubber becomes at a cure.
#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    pub cure: Cure,
    pub node: Node,
    /// The kg of crude as the warehouse keeps it: the washed rubber and the
    /// loss.
    pub crude: Amounts,
    /// The product of that kg.
    pub product: Amounts,
    pub product_kg: f64,
    /// Precipitated sulphur milled in, kg.
    pub sulphur_kg: f64,
    /// Water and dirt washed away, kg.
    pub loss_kg: f64,
    /// Combined sulphur, percent of the extracted sample, and the
    /// coefficient of vulcanisation (percent of the rubber).
    pub combined_percent: f64,
    pub coefficient: f64,
    pub grade: Grade,
}

/// The washed rubber of a kg of crude, and the sample it is taken from.
fn washed_sample(t: &Tables) -> Result<OrganicLot, RubberError> {
    let latex = latex_lot(SAMPLE_LATEX_KG, "rubber-works", t)?;
    let acid = acid_lot(SAMPLE_ACID_KG, "rubber-works", t)?;
    Ok(coagulate(&latex, SAMPLE_LATEX_KG, &acid, SAMPLE_ACID_KG, t)?.rubber)
}

/// A kg of crude rubber as the port sells it.
pub fn crude_unit(t: &Tables) -> Result<Amounts, RubberError> {
    let loss = settings()?.washing_loss;
    let raw = washed_sample(t)?;
    let washed_kg = 1.0 - loss;
    let mut amounts = Amounts::of(&raw, t)?.times(washed_kg / t.mass_kg(&raw)?);
    amounts.loss_kg = loss;
    Ok(amounts)
}

/// A kg of crude rubber through the works at `chosen`.
pub fn unit(chosen: Cure, t: &Tables) -> Result<Unit, RubberError> {
    let node = node_of(chosen)?;
    let crude = crude_unit(t)?;
    let washed_kg = 1.0 - crude.loss_kg;
    let raw = washed_sample(t)?;
    let raw_kg = t.mass_kg(&raw)?;
    let sulphur_per_raw = f64::from(chosen.sulphur_parts) / 100.0;
    let sulphur = sulphur_lot(raw_kg * sulphur_per_raw, "rubber-works", t)?;
    let mix = mix_sulphur(&raw, raw_kg, &sulphur, raw_kg * sulphur_per_raw, t)?.mix;
    let cured = cure(&mix, node.temperature_c + CELSIUS_K, node.minutes, t)?;
    if cured.node != node {
        return refused("time_unmeasured");
    }
    let (combined_percent, coefficient) = combined_shares(&cured.product, t)?;
    let stages = &data::settings()?.stages;
    let grade = if combined_percent >= stages.hard_rubber_sulphur_percent {
        Grade::Ebonite
    } else if coefficient >= stages.elastic_coefficient && coefficient < stages.stiffer_coefficient
    {
        Grade::Goods
    } else {
        Grade::OffStandard
    };
    let scale = washed_kg / raw_kg;
    let product = Amounts::of(&cured.product, t)?.times(scale);
    let sulphur_kg = washed_kg * sulphur_per_raw;
    let product_kg = product.mass_kg(t)?;
    // Elements and unanalyzed mass: crude and sulphur make product and loss.
    let balance = product_kg + crude.loss_kg - 1.0 - sulphur_kg;
    if balance.abs() > 1e-9 {
        return Err(RubberError::Balance(format!("rubber works mass {balance}")));
    }
    let s_in = sulphur_kg / t.molar_kg("S")?;
    for ((symbol, before), (_, after)) in crude.element_mol().iter().zip(product.element_mol()) {
        let added = if *symbol == "S" { s_in } else { 0.0 };
        if (before + added - after).abs() > 1e-9 * (before + added).max(1e-9) {
            return Err(RubberError::Balance(format!("rubber works {symbol}")));
        }
    }
    Ok(Unit {
        cure: chosen,
        node,
        crude,
        product,
        product_kg,
        sulphur_kg,
        loss_kg: crude.loss_kg,
        combined_percent,
        coefficient,
        grade,
    })
}
