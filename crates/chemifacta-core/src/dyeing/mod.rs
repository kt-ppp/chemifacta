//! ORG1d: dyeing tests of madder and synthetic alizarin on wool and cotton
//! (docs/design/org1-organic.md 「ORG1d の設計」, docs/core/ORG1d-1.md).
//!
//! A cloth sample is a structure-ID organic lot (its fibre as a composition
//! lot, the fixed alizarin as `substance.alizarin`, the fixed mordant as its
//! hydroxide) with the history of what was done to it. Every wet step makes a
//! bath from the bench's stocks, moves the shares the cloth takes up, lifts
//! the cloth (it carries some liquor), and rinses; the spent bath and the
//! waste keep the rest, so elements, mass and charge close at every step.
//!
//! The colour and fastness are **not computed**: they are what the old books
//! say of the documented recipe the cloth followed ([`view`], [`fastness`]),
//! and measured colours exist only as reference values from open-access
//! papers, under their own conditions ([`data::colour_references`]). Where
//! nothing is documented, that is what is told.

pub mod data;
pub mod fastness;
pub mod process;
pub mod view;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{element::ElementTable, formula::Formula, ledger::Ledger, organic::OrganicLot};

pub const ALIZARIN: &str = "substance.alizarin";
pub const WATER: &str = "species.legacy_001";

pub const WOOL_MATERIAL: &str = "material.wool_cloth";
pub const COTTON_MATERIAL: &str = "material.cotton_cloth";
pub const OIL_EMULSION_MATERIAL: &str = "material.dye_oil_emulsion";
pub const MORDANT_LIQUOR_MATERIAL: &str = "material.dye_mordant_liquor";
pub const DYE_LIQUOR_MATERIAL: &str = "material.dye_bath_liquor";
pub const SOAP_LIQUOR_MATERIAL: &str = "material.dye_soap_liquor";
pub const WASTE_MATERIAL: &str = "material.dye_waste_liquor";

/// Unidentified remainder labels the model writes.
pub const ROOT_MATTER: &str = "madder_root_matter";
pub const FIXED_ALUMINIUM: &str = "fixed:aluminium_hydroxide";
pub const FIXED_IRON: &str = "fixed:iron_ii_hydroxide";
pub const FIXED_OIL: &str = "fixed:modified_oil";
pub const BATH_SULPHURIC_ACID: &str = "bath:sulphuric_acid";
pub const BATH_POTASSIUM_BISULPHATE: &str = "bath:potassium_hydrogen_sulphate";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fibre {
    Wool,
    Cotton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mordant {
    None,
    Alum,
    Iron,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dyestuff {
    /// Dry ground madder root.
    Madder,
    /// The bought 20 % alizarin paste.
    AlizarinPaste,
}

/// The bench's stocks a step draws from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reagent {
    Water,
    Madder,
    AlizarinPaste,
    AluminiumSulphate,
    PotashAlum,
    Tartar,
    GreenVitriol,
    LimeAcetate,
    Chalk,
    SodaCrystals,
    SodaAsh,
    OliveOil,
    Soap,
}

impl Reagent {
    pub const ALL: [Reagent; 13] = [
        Reagent::Water,
        Reagent::Madder,
        Reagent::AlizarinPaste,
        Reagent::AluminiumSulphate,
        Reagent::PotashAlum,
        Reagent::Tartar,
        Reagent::GreenVitriol,
        Reagent::LimeAcetate,
        Reagent::Chalk,
        Reagent::SodaCrystals,
        Reagent::SodaAsh,
        Reagent::OliveOil,
        Reagent::Soap,
    ];

    /// The container the stock stands in.
    pub fn stock_id(self) -> &'static str {
        match self {
            Self::Water => "dye-water",
            Self::Madder => "dye-madder",
            Self::AlizarinPaste => "dye-alizarin-paste",
            Self::AluminiumSulphate => "dye-aluminium-sulphate",
            Self::PotashAlum => "dye-potash-alum",
            Self::Tartar => "dye-tartar",
            Self::GreenVitriol => "dye-green-vitriol",
            Self::LimeAcetate => "dye-lime-acetate",
            Self::Chalk => "dye-chalk",
            Self::SodaCrystals => "dye-soda-crystals",
            Self::SodaAsh => "dye-soda-ash",
            Self::OliveOil => "dye-olive-oil",
            Self::Soap => "dye-soap",
        }
    }

    /// The ledger record of the stock's material.
    pub fn material(self) -> &'static str {
        match self {
            Self::Water => WATER,
            Self::Madder => "material.madder_root",
            Self::AlizarinPaste => "material.alizarin_paste",
            Self::AluminiumSulphate => "material.aluminium_sulphate_cake",
            Self::PotashAlum => "material.potash_alum",
            Self::Tartar => "material.cream_of_tartar",
            Self::GreenVitriol => "material.green_vitriol",
            Self::LimeAcetate => "material.lime_acetate",
            Self::Chalk => "material.dyeing_chalk",
            Self::SodaCrystals => "material.soda_crystals",
            Self::SodaAsh => "material.dyeing_soda_ash",
            Self::OliveOil => "material.olive_oil",
            Self::Soap => "material.soap",
        }
    }

    /// The composition label and formula of a reagent held as a composition
    /// lot (`None`: water, madder, paste).
    pub fn formula(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Self::Water | Self::Madder | Self::AlizarinPaste => return None,
            // Hydrate of "cake alum" [provisional].
            Self::AluminiumSulphate => ("reagent:aluminium_sulphate_18h2o", "Al2(SO4)3·18H2O"),
            Self::PotashAlum => ("reagent:potash_alum_12h2o", "KAl(SO4)2·12H2O"),
            Self::Tartar => ("reagent:potassium_hydrogen_tartrate", "C4H5KO6"),
            Self::GreenVitriol => ("reagent:ferrous_sulphate_7h2o", "FeSO4·7H2O"),
            // Taken as anhydrous [provisional].
            Self::LimeAcetate => ("reagent:calcium_acetate", "C4H6CaO4"),
            Self::Chalk => ("reagent:calcium_carbonate", "CaCO3"),
            Self::SodaCrystals => ("reagent:sodium_carbonate_10h2o", "Na2CO3·10H2O"),
            Self::SodaAsh => ("reagent:sodium_carbonate", "Na2CO3"),
            // [simplification] olive oil as triolein, soaps as sodium oleate.
            Self::OliveOil => ("reagent:olive_oil_as_triolein", "C57H104O6"),
            Self::Soap => ("reagent:soap_as_sodium_oleate", "C18H33NaO2"),
        })
    }
}

/// Why a step was refused. The screen words the code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// A stock or the cloth has too little.
    Short,
    /// A sample or test piece outside the bench's range.
    PieceSize,
    /// No such cloth.
    NoCloth,
    /// No documented recipe for this fibre, preparation, mordant and dye.
    NotARecipe,
    /// Only cotton is oiled.
    OilOnlyCotton,
    AlreadyOiled,
    AlreadyMordanted,
    AlreadyDyed,
    NotDyed,
    /// The mordant or tartar share is outside the documented range.
    MordantRange,
    /// The mordant was given outside the range of this dye's recipe.
    MordantNotForThisDye,
    DyeRange,
    /// Lime that the recipe does not use, or an amount outside its range.
    LimeRange,
    /// The recipe needs lime.
    LimeRequired,
    /// The lower temperature is documented for another recipe only.
    TemperatureVariant,
    /// No soaping or clearing in this recipe.
    SoapNotInRecipe,
    AlreadySoaped,
    /// The light test looks after 1, 2 or 4 weeks.
    Weeks,
    /// A piece already used in a fastness test.
    Tested,
}

impl Refusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::Short => "short",
            Self::PieceSize => "piece_size",
            Self::NoCloth => "no_cloth",
            Self::NotARecipe => "not_a_recipe",
            Self::OilOnlyCotton => "oil_only_cotton",
            Self::AlreadyOiled => "already_oiled",
            Self::AlreadyMordanted => "already_mordanted",
            Self::AlreadyDyed => "already_dyed",
            Self::NotDyed => "not_dyed",
            Self::MordantRange => "mordant_range",
            Self::MordantNotForThisDye => "mordant_not_for_this_dye",
            Self::DyeRange => "dye_range",
            Self::LimeRange => "lime_range",
            Self::LimeRequired => "lime_required",
            Self::TemperatureVariant => "temperature_variant",
            Self::SoapNotInRecipe => "soap_not_in_recipe",
            Self::AlreadySoaped => "already_soaped",
            Self::Weeks => "weeks",
            Self::Tested => "tested",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DyeError {
    #[error("dyeing refused: {}", .0.code())]
    Refused(Refusal),
    #[error("dyeing data error: {0}")]
    Data(String),
    #[error("dyeing balance: {0}")]
    Balance(String),
}

impl From<Refusal> for DyeError {
    fn from(value: Refusal) -> Self {
        Self::Refused(value)
    }
}

impl From<crate::organic::OrganicError> for DyeError {
    fn from(value: crate::organic::OrganicError) -> Self {
        Self::Balance(value.to_string())
    }
}

/// What was done with the mordant: shares on weight of fibre.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mordanting {
    pub mordant: Mordant,
    pub mordant_owf: f64,
    pub tartar_owf: f64,
}

/// What was done in the dye bath.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dyeing {
    pub dyestuff: Dyestuff,
    /// The recipe followed.
    pub recipe: String,
    /// Dyestuff as bought (paste or dry root) on weight of fibre.
    pub dye_owf: f64,
    /// Lime on the recipe's base (cloth or dyestuff); 0: none.
    pub lime_share: f64,
    /// The documented lower temperature with a longer dyeing.
    pub low_temperature: bool,
}

/// A piece of cloth: its fibre and everything on it, with its history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClothSample {
    pub fibre: Fibre,
    /// Dry fibre, the base of "on weight of fibre", kg.
    pub fibre_kg: f64,
    pub lot: OrganicLot,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub oiled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mordanting: Option<Mordanting>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dyeing: Option<Dyeing>,
    /// Soaped, brightened or cleared after dyeing, as the recipe says.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub soaped: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<fastness::FastnessResult>,
}

impl ClothSample {
    /// The mordant on the cloth.
    pub fn mordant(&self) -> Mordant {
        self.mordanting.map_or(Mordant::None, |m| m.mordant)
    }

    pub fn validate(&self, ledger: &Ledger, elements: &ElementTable) -> Result<(), DyeError> {
        if !(self.fibre_kg.is_finite() && self.fibre_kg > 0.0) {
            return Err(DyeError::Balance("cloth without fibre".into()));
        }
        if let Some(d) = &self.dyeing
            && data::recipes()?.by_id(&d.recipe).is_none()
        {
            return Err(DyeError::Data(format!("unknown recipe {}", d.recipe)));
        }
        self.lot.validate(ledger, elements)?;
        Ok(())
    }
}

fn molar_mass_kg(formula: &Formula, elements: &ElementTable) -> Result<f64, DyeError> {
    formula
        .molar_mass(elements)
        .map(|m| m.0)
        .map_err(|e| DyeError::Data(e.to_string()))
}

pub(crate) fn parse_formula(text: &str, elements: &ElementTable) -> Result<Formula, DyeError> {
    Formula::parse(text, elements).map_err(|e| DyeError::Data(e.to_string()))
}

/// Molar mass of a formula, kg/mol.
pub fn molar_mass_of(text: &str, elements: &ElementTable) -> Result<f64, DyeError> {
    molar_mass_kg(&parse_formula(text, elements)?, elements)
}

/// Element amounts, charge and the mass of material without a reported
/// composition of a set of lots.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Totals {
    pub elements_mol: BTreeMap<String, f64>,
    pub unresolved_kg: BTreeMap<String, f64>,
    pub charge_mol: f64,
    pub mass_kg: f64,
}

pub fn totals<'a>(
    lots: impl IntoIterator<Item = &'a OrganicLot>,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<Totals, DyeError> {
    let mut out = Totals::default();
    for lot in lots {
        for (e, n) in lot.element_mol(ledger, elements)? {
            *out.elements_mol.entry(e).or_default() += n;
        }
        for u in lot.unidentified.iter().filter(|u| u.element_mol.is_empty()) {
            *out.unresolved_kg.entry(u.label.clone()).or_default() += u.mass_kg;
        }
        out.charge_mol += lot.charge_mol(ledger, elements)?;
        out.mass_kg += lot.mass_kg(ledger, elements)?;
    }
    Ok(out)
}

/// What goes into a step equals what comes out: every element, the
/// unresolved mass of each kind, charge and total mass.
pub fn audit<'a, 'b>(
    inputs: impl IntoIterator<Item = &'a OrganicLot>,
    outputs: impl IntoIterator<Item = &'b OrganicLot>,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(), DyeError> {
    let before = totals(inputs, ledger, elements)?;
    let after = totals(outputs, ledger, elements)?;
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-10 + 1e-10 * a.abs().max(b.abs());
    let maps = [
        (&before.elements_mol, &after.elements_mol),
        (&before.unresolved_kg, &after.unresolved_kg),
    ];
    for (a, b) in maps {
        for key in a.keys().chain(b.keys()) {
            let (x, y) = (
                a.get(key).copied().unwrap_or(0.0),
                b.get(key).copied().unwrap_or(0.0),
            );
            if !close(x, y) {
                return Err(DyeError::Balance(format!("{key}: {x} in, {y} out")));
            }
        }
    }
    if !close(before.charge_mol, after.charge_mol) || !close(before.mass_kg, after.mass_kg) {
        return Err(DyeError::Balance("charge or mass".into()));
    }
    Ok(())
}
