//! The ORG1d data: the historical recipes with what the old books say
//! (data/organic/dyeing-recipes.toml), the provisional settings
//! (dyeing.toml) and the open-access colour measurements
//! (dye-references.toml). The recipe and measurement files are used only
//! while their ledger sources are cleared.

use std::{collections::BTreeSet, sync::OnceLock};

use serde::{Deserialize, Serialize};

use super::{DyeError, Dyestuff, Fibre, Mordant, Reagent, fastness::StatementCode, view::Shade};
use crate::ledger::{Ledger, Permission};

pub const RECIPES_SOURCE: &str = include_str!("../../../../data/organic/dyeing-recipes.toml");
pub const SETTINGS_SOURCE: &str = include_str!("../../../../data/organic/dyeing.toml");
pub const REFERENCES_SOURCE: &str = include_str!("../../../../data/organic/dye-references.toml");

fn cleared<'a>(ids: impl IntoIterator<Item = &'a str>) -> Result<(), DyeError> {
    let ledger = Ledger::builtin().map_err(|e| DyeError::Data(e.to_string()))?;
    for id in ids {
        if !ledger
            .sources()
            .any(|s| s.id == id && s.permission == Permission::Cleared)
        {
            return Err(DyeError::Data(format!("source {id} is not cleared")));
        }
    }
    Ok(())
}

fn parse<T: for<'de> Deserialize<'de>>(text: &str) -> Result<T, DyeError> {
    toml::from_str(text).map_err(|e| DyeError::Data(e.to_string()))
}

fn cached<T: Send + Sync + 'static>(
    slot: &'static OnceLock<Result<T, DyeError>>,
    load: impl FnOnce() -> Result<T, DyeError>,
) -> Result<&'static T, DyeError> {
    slot.get_or_init(load).as_ref().map_err(Clone::clone)
}

// ------------------------------------------------------------- recipes

/// Where a range or a time comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    Historical,
    /// Worked out from a printed range.
    Converted,
    Provisional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimeRule {
    None,
    Optional,
    Required,
    /// The recipe gives the colour only with it; without it a documented
    /// poorer colour.
    RequiredForShade,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimeBase {
    Fibre,
    Dyestuff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoapingKind {
    /// The optional brightening of wool.
    Brighten,
    /// The soaping that finishes iron-mordanted cotton.
    Soap,
    /// The two clearings of Turkey red.
    TurkeyRedClearing,
}

/// A colour word with where it is said (no source: nothing is said).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShadeCite {
    pub code: Shade,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locator: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatementData {
    pub test: super::fastness::TestKind,
    pub statement: StatementCode,
    pub source: String,
    pub locator: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LowTemperature {
    pub shade: ShadeCite,
    pub extra_seconds: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Soaping {
    pub kind: SoapingKind,
    pub soap_owf: f64,
    pub soda_crystals_owf: f64,
    pub temperature_c: f64,
    pub seconds: f64,
    pub basis: Basis,
    pub source: String,
    pub locator: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub id: String,
    pub fibre: Fibre,
    pub mordant: Mordant,
    pub dyestuff: Dyestuff,
    /// Cotton oiled as for Turkey red before mordanting.
    pub oiled: bool,
    pub mordant_owf: [f64; 2],
    pub tartar_owf: [f64; 2],
    pub mordant_basis: Basis,
    /// The basis of `tartar_owf` where the books give it differently from the
    /// mordant's (`None`: as the mordant's).
    #[serde(default)]
    pub tartar_basis: Option<Basis>,
    pub mordant_seconds: f64,
    pub dye_owf: [f64; 2],
    pub dye_basis: Basis,
    pub lime: LimeRule,
    #[serde(default)]
    pub lime_reagent: Option<Reagent>,
    #[serde(default)]
    pub lime_relative_to: Option<LimeBase>,
    #[serde(default)]
    pub lime_owf: Option<[f64; 2]>,
    #[serde(default)]
    pub lime_basis: Option<Basis>,
    pub dye_seconds: f64,
    pub shade: ShadeCite,
    #[serde(default)]
    pub without_lime: Option<ShadeCite>,
    #[serde(default)]
    pub low_temperature: Option<LowTemperature>,
    #[serde(default)]
    pub shade_before_clearing: Option<ShadeCite>,
    #[serde(default)]
    pub soaping: Option<Soaping>,
    #[serde(default)]
    pub fastness: Vec<StatementData>,
}

impl Recipe {
    /// A soaping or clearing that is part of the recipe (not the optional
    /// brightening).
    pub fn soaping_is_a_step(&self) -> bool {
        self.soaping
            .as_ref()
            .is_some_and(|s| s.kind != SoapingKind::Brighten)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WoolAnalysis {
    pub carbon: f64,
    pub hydrogen: f64,
    pub oxygen: f64,
    pub nitrogen: f64,
    pub sulphur: f64,
    pub locator: String,
}

impl WoolAnalysis {
    /// Percent by mass, by element symbol.
    pub fn percent(&self) -> [(&'static str, f64); 5] {
        [
            ("C", self.carbon),
            ("H", self.hydrogen),
            ("O", self.oxygen),
            ("N", self.nitrogen),
            ("S", self.sulphur),
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CottonFormula {
    pub formula: String,
    pub locator: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fibres {
    pub wool: WoolAnalysis,
    pub cotton: CottonFormula,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Oiling {
    pub olive_oil_owf: f64,
    pub soda_ash_owf: f64,
    pub seconds: f64,
    pub source: String,
    pub locator: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WashingTest {
    pub soap_g_per_l: f64,
    pub liquor_ml: f64,
    pub temperature_c: f64,
    pub seconds: f64,
    pub source: String,
    pub locator: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightTest {
    pub weeks: Vec<u32>,
    pub source: String,
    pub locator: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipes {
    schema_version: u32,
    pub sources: Vec<String>,
    pub fibres: Fibres,
    pub oiling: Oiling,
    pub washing_test: WashingTest,
    pub light_test: LightTest,
    pub recipes: Vec<Recipe>,
}

impl Recipes {
    pub fn by_id(&self, id: &str) -> Option<&Recipe> {
        self.recipes.iter().find(|r| r.id == id)
    }

    /// The recipe of a fibre, its preparation and mordant, and a dye.
    pub fn find(
        &self,
        fibre: Fibre,
        oiled: bool,
        mordant: Mordant,
        dyestuff: Dyestuff,
    ) -> Option<&Recipe> {
        self.recipes.iter().find(|r| {
            r.fibre == fibre && r.oiled == oiled && r.mordant == mordant && r.dyestuff == dyestuff
        })
    }

    /// The recipes a mordanting of this cloth may lead to.
    pub fn for_mordant(&self, fibre: Fibre, oiled: bool, mordant: Mordant) -> Vec<&Recipe> {
        self.recipes
            .iter()
            .filter(|r| r.fibre == fibre && r.oiled == oiled && r.mordant == mordant)
            .collect()
    }

    fn check(self) -> Result<Self, DyeError> {
        let bad = |m: String| Err(DyeError::Data(format!("dyeing recipes: {m}")));
        if self.schema_version != 1 {
            return bad("schema".into());
        }
        cleared(self.sources.iter().map(String::as_str))?;
        let listed: BTreeSet<&str> = self.sources.iter().map(String::as_str).collect();
        let sum: f64 = self.fibres.wool.percent().iter().map(|(_, p)| p).sum();
        if (sum - 100.0).abs() > 1e-9 {
            return bad("the wool analysis must add to 100 %".into());
        }
        let mut keys = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for r in &self.recipes {
            if !ids.insert(r.id.as_str()) || !keys.insert((r.fibre, r.oiled, r.mordant, r.dyestuff))
            {
                return bad(format!("duplicate recipe {}", r.id));
            }
            // Oil goes with a mordant on cotton, and only there.
            if r.oiled != (r.fibre == Fibre::Cotton && r.mordant != Mordant::None) {
                return bad(format!("{}: oiling", r.id));
            }
            let range = |x: [f64; 2]| x[0].is_finite() && 0.0 <= x[0] && x[0] <= x[1];
            let mordanted = r.mordant != Mordant::None;
            if !range(r.mordant_owf)
                || !range(r.tartar_owf)
                || !range(r.dye_owf)
                || r.dye_owf[0] <= 0.0
                || (r.mordant_owf[0] > 0.0) != mordanted
                || (r.mordant_seconds > 0.0) != mordanted
                || !r.dye_seconds.is_finite()
                || r.dye_seconds <= 0.0
            {
                return bad(format!("{}: ranges", r.id));
            }
            let lime_given = r.lime_reagent.is_some()
                && r.lime_relative_to.is_some()
                && r.lime_basis.is_some()
                && r.lime_owf.is_some_and(|x| range(x) && x[0] > 0.0);
            if (r.lime == LimeRule::None) == lime_given
                || r.lime_reagent
                    .is_some_and(|x| !matches!(x, Reagent::LimeAcetate | Reagent::Chalk))
                || (r.lime == LimeRule::RequiredForShade) != r.without_lime.is_some()
            {
                return bad(format!("{}: lime", r.id));
            }
            let cites = [
                Some(&r.shade),
                r.without_lime.as_ref(),
                r.shade_before_clearing.as_ref(),
                r.low_temperature.as_ref().map(|l| &l.shade),
            ];
            for c in cites.into_iter().flatten() {
                let described = c.code != Shade::NotDescribed;
                if c.source.is_some() != described
                    || c.locator.is_some() != described
                    || c.source.as_deref().is_some_and(|s| !listed.contains(s))
                {
                    return bad(format!("{}: colour citation", r.id));
                }
            }
            let clearing = r
                .soaping
                .as_ref()
                .is_some_and(|s| s.kind == SoapingKind::TurkeyRedClearing);
            if clearing != r.shade_before_clearing.is_some()
                || r.soaping
                    .as_ref()
                    .is_some_and(|s| !listed.contains(s.source.as_str()))
                || r.fastness
                    .iter()
                    .any(|s| !listed.contains(s.source.as_str()) || s.locator.is_empty())
            {
                return bad(format!("{}: soaping or fastness", r.id));
            }
        }
        // Two fibres, three mordants and two dyes.
        if self.recipes.len() != 12 {
            return bad("twelve recipes".into());
        }
        Ok(self)
    }
}

pub fn recipes() -> Result<&'static Recipes, DyeError> {
    static CELL: OnceLock<Result<Recipes, DyeError>> = OnceLock::new();
    cached(&CELL, || parse::<Recipes>(RECIPES_SOURCE)?.check())
}

// ------------------------------------------------------------- settings

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Baths {
    pub liquor_ratio: f64,
    pub carryover_kg_per_kg_fibre: f64,
    pub rinse_kg_per_kg_fibre: f64,
    pub mordant_uptake: f64,
    pub oil_fixed_fraction: f64,
    pub coloured_bath_alizarin_mg_per_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DyeUptake {
    pub mordanted: f64,
    pub without_lime: f64,
    pub wool_unmordanted: f64,
    pub cotton_unmordanted: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dyestuffs {
    pub paste_alizarin_fraction: f64,
    pub madder_alizarin_fraction: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stocks {
    pub wool_cloth: f64,
    pub cotton_cloth: f64,
    pub water: f64,
    pub madder: f64,
    pub alizarin_paste: f64,
    pub aluminium_sulphate: f64,
    pub potash_alum: f64,
    pub tartar: f64,
    pub green_vitriol: f64,
    pub lime_acetate: f64,
    pub chalk: f64,
    pub soda_crystals: f64,
    pub soda_ash: f64,
    pub olive_oil: f64,
    pub soap: f64,
}

impl Stocks {
    pub fn of(&self, reagent: Reagent) -> f64 {
        match reagent {
            Reagent::Water => self.water,
            Reagent::Madder => self.madder,
            Reagent::AlizarinPaste => self.alizarin_paste,
            Reagent::AluminiumSulphate => self.aluminium_sulphate,
            Reagent::PotashAlum => self.potash_alum,
            Reagent::Tartar => self.tartar,
            Reagent::GreenVitriol => self.green_vitriol,
            Reagent::LimeAcetate => self.lime_acetate,
            Reagent::Chalk => self.chalk,
            Reagent::SodaCrystals => self.soda_crystals,
            Reagent::SodaAsh => self.soda_ash,
            Reagent::OliveOil => self.olive_oil,
            Reagent::Soap => self.soap,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SampleLimits {
    pub minimum_kg: f64,
    pub maximum_kg: f64,
    pub minimum_test_piece_kg: f64,
    pub maximum_test_piece_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Times {
    pub cut_s: f64,
    pub prepare_s: f64,
    pub wash_dry_s: f64,
    pub observe_s: f64,
    pub test_prepare_s: f64,
    pub rubbing_s: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Balance {
    pub resolution_kg: f64,
    pub random_half_width_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    schema_version: u32,
    pub classification: String,
    pub baths: Baths,
    pub dye_uptake: DyeUptake,
    pub dyestuffs: Dyestuffs,
    pub stocks: Stocks,
    pub sample: SampleLimits,
    pub time: Times,
    pub balance: Balance,
}

impl Settings {
    fn check(self) -> Result<Self, DyeError> {
        let bad = |m: &str| Err(DyeError::Data(format!("dyeing settings: {m}")));
        let share = |x: f64| (0.0..=1.0).contains(&x);
        if self.schema_version != 1 || self.classification != "provisional" {
            return bad("schema or classification");
        }
        let b = &self.baths;
        if !(b.liquor_ratio > b.carryover_kg_per_kg_fibre && b.carryover_kg_per_kg_fibre > 0.0)
            || !b.rinse_kg_per_kg_fibre.is_finite()
            || b.rinse_kg_per_kg_fibre <= 0.0
            || !share(b.mordant_uptake)
            || !share(b.oil_fixed_fraction)
        {
            return bad("baths");
        }
        let u = &self.dye_uptake;
        if ![
            u.mordanted,
            u.without_lime,
            u.wool_unmordanted,
            u.cotton_unmordanted,
        ]
        .into_iter()
        .all(share)
        {
            return bad("uptake shares");
        }
        let d = &self.dyestuffs;
        if !share(d.paste_alizarin_fraction) || !share(d.madder_alizarin_fraction) {
            return bad("dyestuffs");
        }
        let s = &self.sample;
        if !(0.0 < s.minimum_test_piece_kg
            && s.minimum_test_piece_kg <= s.maximum_test_piece_kg
            && 0.0 < s.minimum_kg
            && s.minimum_kg <= s.maximum_kg)
        {
            return bad("sample range");
        }
        Ok(self)
    }
}

pub fn settings() -> Result<&'static Settings, DyeError> {
    static CELL: OnceLock<Result<Settings, DyeError>> = OnceLock::new();
    cached(&CELL, || parse::<Settings>(SETTINGS_SOURCE)?.check())
}

// ------------------------------------------------------------- references

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaperSource {
    pub id: String,
    pub attribution: String,
    pub doi: String,
    pub licence: String,
    pub licence_url: String,
}

/// The conditions of one paper's dyeings (codes and numbers it gives).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Study {
    pub id: String,
    pub source: String,
    pub fibre: Fibre,
    pub material: String,
    pub mordant_method: String,
    pub mordant_reagent: String,
    /// "" when the paper does not state it.
    pub illuminant: String,
    /// 0 when the paper does not state it.
    pub observer_deg: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dye_bath_ph: Option<f64>,
    pub dye_temperature_c: f64,
    /// The cloth was oiled before mordanting (as for Turkey red).
    pub oiled: bool,
    /// The test standards as the paper prints them (none where it tests no
    /// fastness).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub standards: Vec<TestStandard>,
}

/// One of a paper's standards for a bench test.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestStandard {
    pub test: super::fastness::TestKind,
    pub name: String,
}

impl Study {
    /// Only a stated D65 / 10 degree measurement may be turned into a screen
    /// swatch (design decision 1).
    pub fn swatch_allowed(&self) -> bool {
        self.illuminant == "D65" && self.observer_deg == 10
    }
}

/// A measured CIELAB colour (D65 white) as sRGB, 0 to 1, for a screen swatch.
/// The white-relative values are put on sRGB's D65 white (XYZ scaling); the
/// difference between the 10 and 2 degree observers is ignored, and colours
/// outside sRGB are clipped [simplification]. Only for studies that allow a
/// swatch ([`Study::swatch_allowed`]).
pub fn lab_to_srgb(lab: [f64; 3]) -> [f64; 3] {
    const WHITE_D65: [f64; 3] = [0.950_47, 1.0, 1.088_83];
    let [lightness, a, b] = lab;
    let fy = (lightness + 16.0) / 116.0;
    let f = [fy + a / 500.0, fy, fy - b / 200.0];
    let delta = 6.0_f64 / 29.0;
    let ratio = f.map(|t| {
        if t > delta {
            t.powi(3)
        } else {
            3.0 * delta * delta * (t - 4.0 / 29.0)
        }
    });
    let [x, y, z] = [0, 1, 2].map(|i| ratio[i] * WHITE_D65[i]);
    [
        3.2406 * x - 1.5372 * y - 0.4986 * z,
        -0.9689 * x + 1.8758 * y + 0.0415 * z,
        0.0557 * x - 0.2040 * y + 1.0570 * z,
    ]
    .map(|linear| {
        let c = linear.clamp(0.0, 1.0);
        let encoded = if c <= 0.003_130_8 {
            12.92 * c
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        encoded.clamp(0.0, 1.0)
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColourReference {
    pub study: String,
    pub mordant: Mordant,
    pub locator: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dye_percent_owf: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mordant_percent_owf: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ph: Option<f64>,
    /// L*, a*, b*.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lab: Option<[f64; 3]>,
    /// L*, C*, h (degrees).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lch: Option<[f64; 3]>,
    /// C* and h given beside L*, a*, b*.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chroma_hue: Option<[f64; 2]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GradeItem {
    pub test: super::fastness::TestKind,
    pub item: String,
    /// Grey-scale grade as printed ([4, 5] for "4-5").
    pub grade: [u8; 2],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GradeReference {
    pub study: String,
    pub mordant: Mordant,
    pub dye_percent_owf: f64,
    pub locator: String,
    pub items: Vec<GradeItem>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct References {
    schema_version: u32,
    pub sources: Vec<PaperSource>,
    pub studies: Vec<Study>,
    pub colours: Vec<ColourReference>,
    pub grades: Vec<GradeReference>,
}

impl References {
    pub fn study(&self, id: &str) -> Option<&Study> {
        self.studies.iter().find(|s| s.id == id)
    }

    pub fn source(&self, id: &str) -> Option<&PaperSource> {
        self.sources.iter().find(|s| s.id == id)
    }

    /// Measured colours of natural madder on this fibre, mordant and oiling.
    /// Nothing was measured for the synthetic paste, and nothing is
    /// interpolated or carried over from cloth treated differently (a Turkey
    /// red's oiled cotton has no measurement).
    pub fn colours_for(
        &self,
        fibre: Fibre,
        mordant: Mordant,
        dyestuff: Dyestuff,
        oiled: bool,
    ) -> Vec<(&Study, &ColourReference)> {
        if dyestuff != Dyestuff::Madder {
            return Vec::new();
        }
        self.colours
            .iter()
            .filter(|c| c.mordant == mordant)
            .filter_map(|c| Some((self.study(&c.study)?, c)))
            .filter(|(s, _)| s.fibre == fibre && s.oiled == oiled)
            .collect()
    }

    /// Measured grades of natural madder on this fibre, mordant and oiling.
    pub fn grades_for(
        &self,
        fibre: Fibre,
        mordant: Mordant,
        dyestuff: Dyestuff,
        oiled: bool,
    ) -> Vec<(&Study, &GradeReference)> {
        if dyestuff != Dyestuff::Madder {
            return Vec::new();
        }
        self.grades
            .iter()
            .filter(|g| g.mordant == mordant)
            .filter_map(|g| Some((self.study(&g.study)?, g)))
            .filter(|(s, _)| s.fibre == fibre && s.oiled == oiled)
            .collect()
    }

    /// For oiled cloth: the papers that measured the same fibre, mordant and
    /// dyestuff without oil (the screen says such a measurement exists, and
    /// gives none of its values).
    pub fn unoiled_papers(
        &self,
        fibre: Fibre,
        mordant: Mordant,
        dyestuff: Dyestuff,
    ) -> Vec<&PaperSource> {
        let mut papers: Vec<&PaperSource> = Vec::new();
        for (study, _) in self.colours_for(fibre, mordant, dyestuff, false) {
            if let Some(paper) = self.source(&study.source)
                && !papers.iter().any(|p| p.id == paper.id)
            {
                papers.push(paper);
            }
        }
        papers
    }

    fn check(self) -> Result<Self, DyeError> {
        let bad = |m: String| Err(DyeError::Data(format!("dye references: {m}")));
        if self.schema_version != 1 {
            return bad("schema".into());
        }
        cleared(self.sources.iter().map(|s| s.id.as_str()))?;
        for s in &self.sources {
            if !s.licence.starts_with("CC BY ") || s.attribution.is_empty() || s.doi.is_empty() {
                return bad(format!("{}: attribution", s.id));
            }
        }
        for study in &self.studies {
            if self.source(&study.source).is_none() {
                return bad(format!("{}: source", study.id));
            }
        }
        for c in &self.colours {
            if self.study(&c.study).is_none()
                || c.lab.is_some() == c.lch.is_some()
                || (c.chroma_hue.is_some() && c.lab.is_none())
                || c.locator.is_empty()
            {
                return bad(format!("colour of {}", c.study));
            }
        }
        for g in &self.grades {
            let Some(study) = self.study(&g.study) else {
                return bad(format!("grades of {}", g.study));
            };
            if g.items.is_empty()
                || g.items.iter().any(|i| {
                    !(1..=5).contains(&i.grade[0])
                        || !(i.grade[0]..=5).contains(&i.grade[1])
                        || !study.standards.iter().any(|s| s.test == i.test)
                })
            {
                return bad(format!("grades of {}", g.study));
            }
        }
        Ok(self)
    }
}

pub fn references() -> Result<&'static References, DyeError> {
    static CELL: OnceLock<Result<References, DyeError>> = OnceLock::new();
    cached(&CELL, || parse::<References>(REFERENCES_SOURCE)?.check())
}
