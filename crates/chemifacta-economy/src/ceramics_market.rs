//! CER1d: glass and lime in ECON1b's model A (docs/design/cer1-ceramics.md
//! CER1d decision 2, docs/process/GLMKT1a.md decision, docs/process/CER1d.md).
//! Every city market buys glass and quicklime by weight at a price set each
//! day by the residual demand against its incumbent producers (one band each,
//! capacity 2 D0), as pig iron (`iron_market`). A lot of glass is also paid
//! its grade coefficient (colour, stones and bubbles) [provisional].
//!
//! The settings are captured by `AdoptGlassMarket` / `AdoptLimeMarket`
//! (replayed) at a save's first glassworks / lime kiln, so a save never reads
//! new defaults. No market keeps stock; the buyers consume all.
//!
//! Glass and soda ash are linked by the material (GLMKT1a 2): from the glass
//! market's start, a city's soda-ash demand is the elastic rest of its
//! reference demand (D0 − population x 0.1992 kg/year) and the incumbent
//! glassworks' firm purchases of the day (their glass of the previous day x
//! 0.1992 / 1.60 kg/kg, not price-elastic). At the equilibrium the two make
//! the old D0; when the player's glass displaces the incumbents, they buy
//! less soda ash (`soda_link`).
//!
//! FAT1e (docs/design/fat1-soap.md): crude glycerin, by its pure glycerol.
//! Its incumbents are the soapmakers' own recovery, so their capacity each day
//! is the recoverable glycerol of the city's incumbent soap of the day before
//! (the soap market's), and the city's demand follows its opening soap demand;
//! at the opening they clear at P0. Above the top of their costs glycerin
//! comes in from outside [simplification], so a day without local soapmaking
//! does not price it without bound.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    EconomyError, SaveData,
    iron_market::{Curve, IncumbentBand},
    require,
};

pub const GLASS: &str = "glass";
pub const LIME: &str = "lime";
/// ELEC2d: the salt electrolysis works' wares.
pub const BLEACHING_POWDER: &str = "bleaching_powder";
pub const CAUSTIC: &str = "caustic_soda";
/// FAT1e.
pub const GLYCERIN: &str = "glycerin";
/// PET1d: 「灯りの油」「パラフィン蝋」「ナフサ」.
pub const LAMP_OIL: &str = "lamp_oil";
pub const PARAFFIN_WAX: &str = "paraffin_wax";
pub const NAPHTHA: &str = "naphtha";
/// ORG1f 「染料」, by its pure alizarin.
pub const DYE: &str = "dye";
/// POLY1e 「ゴム製品」「エボナイト」.
pub const RUBBER_GOODS: &str = "rubber_goods";
pub const EBONITE: &str = "ebonite";
/// POLY1c-2 「熱硬化性樹脂の製品」「カゼイン樹脂の製品」.
pub const PHENOLIC_RESIN_WARE: &str = "phenolic_resin";
pub const CASEIN_PLASTIC_WARE: &str = "casein_plastic";
/// FERM1-2 「エタノール」「酢酸」「圧搾した醸し菌」.
pub const ETHANOL_WARE: &str = "ethanol";
pub const ACETIC_ACID_WARE: &str = "acetic_acid";
pub const PRESSED_YEAST_WARE: &str = "pressed_yeast";
/// FERM2-3 「サリチル酸」「アスピリン」「アセトアニリド」「エーテル」「クロロホルム」「精製糖」.
pub const SALICYLIC_ACID_WARE: &str = "salicylic_acid";
pub const ASPIRIN_WARE: &str = "aspirin";
pub const ACETANILIDE_WARE: &str = "acetanilide";
pub const ETHER_WARE: &str = "ether";
pub const CHLOROFORM_WARE: &str = "chloroform";
pub const GRANULATED_SUGAR_WARE: &str = "granulated_sugar";
/// FERM3: glue, edible gelatin, tuber starch and preserved food.
pub const ANIMAL_GLUE_WARE: &str = "animal_glue";
pub const EDIBLE_GELATIN_WARE: &str = "edible_gelatin";
pub const STARCH_WARE: &str = "starch";
pub const PRESERVED_FOOD_WARE: &str = "preserved_food";
/// ADV1e 「蓄電池」「感光紙」「金属ケイ素」「炭化ケイ素」「クロロシラン」.
pub const ACCUMULATOR_WARE: &str = "accumulator";
pub const PHOTO_PAPER_WARE: &str = "photo_paper";
pub const SILICON_METAL_WARE: &str = "silicon_metal";
pub const SILICON_CARBIDE_WARE: &str = "silicon_carbide";
pub const CHLOROSILANE_WARE: &str = "chlorosilane";
/// NUC1e: the radioactive-ore works' products.
pub const URANIUM_YELLOW_WARE: &str = "uranium_yellow";
pub const THORIUM_NITRATE_WARE: &str = "thorium_nitrate";
pub const RARE_EARTH_OXALATE_WARE: &str = "rare_earth_oxalate";
pub const RADIUM_CHLORIDE_WARE: &str = "radium_chloride";
/// ELEC4-3 「アルミニウム」.
pub const ALUMINIUM_WARE: &str = "aluminium";
/// POLY1d-2 「再生セルロースの繊維」「セロハン」.
pub const RAYON_FIBER_WARE: &str = "rayon_fiber";
pub const CELLOPHANE_WARE: &str = "cellophane";
/// ELEC3d 「精製銅」「胆礬」, by their copper content (refined copper) and crystal weight.
pub const REFINED_COPPER_WARE: &str = "refined_copper";
pub const BLUESTONE_WARE: &str = "bluestone";
/// MET3a-2 「鉛」: lead bullion by weight (its silver is not paid for).
pub const LEAD_WARE: &str = "lead";
/// MET3b-2 「リサージ」: litharge (PbO) by weight.
pub const LITHARGE_WARE: &str = "litharge";
/// MET4: smelted zinc (spelter) by weight.
pub const ZINC_WARE: &str = "zinc";
/// MET5: tin, gunmetal, tinplate, mercury and vermilion by weight.
pub const TIN_WARE: &str = "tin";
pub const BRONZE_WARE: &str = "bronze";
pub const TINPLATE_WARE: &str = "tinplate";
pub const MERCURY_WARE: &str = "mercury";
pub const VERMILION_WARE: &str = "vermilion";
/// GEO1d-5 「磁器」: porcelain ware by weight, by its absorption grade.
pub const PORCELAIN_WARE: &str = "porcelain";
/// FAT1e: glycerin from outside the city, offered at the price ceiling:
/// this many times the city's demand, over this width about the ceiling.
const OUTSIDE_CAPACITY_RATIO: f64 = 1000.0;
const OUTSIDE_WIDTH: f64 = 0.02;

/// The wares (glass and lime of CER1d; bleaching powder and caustic soda of
/// ELEC2d, whose market model is the same).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ware {
    Glass,
    Lime,
    BleachingPowder,
    /// Caustic soda by its pure NaOH.
    Caustic,
    /// FAT1e: crude glycerin by its pure glycerol.
    Glycerin,
    /// PET1d: lamp oil meeting the burning point standard, paraffin wax
    /// (the pressed scale) and naphtha.
    LampOil,
    ParaffinWax,
    Naphtha,
    /// ORG1f: dye by its alizarin; its incumbents are the madder growers.
    Dye,
    /// POLY1e: soft rubber goods and hard rubber (ebonite).
    RubberGoods,
    Ebonite,
    /// POLY1c-2: cured phenolic resin goods and hardened casein plastic goods.
    PhenolicResin,
    CaseinPlastic,
    /// FERM1-2: ethanol and acetic acid by their pure content, and the
    /// pressed yeast cake.
    Ethanol,
    AceticAcid,
    PressedYeast,
    /// FERM2-3: the pharmacopoeial products (by their pure content) and the
    /// granulated sugar.
    SalicylicAcid,
    Aspirin,
    Acetanilide,
    Ether,
    Chloroform,
    GranulatedSugar,
    /// POLY1d-2: regenerated cellulose fiber (rayon) and cellophane film.
    RayonFiber,
    Cellophane,
    /// ELEC3d: electrolytic (cathode) copper and bluestone (CuSO4·5H2O crystals).
    RefinedCopper,
    Bluestone,
    /// MET3a-2: lead bullion by weight, as pig iron (the silver in it is not
    /// paid for until MET3b).
    Lead,
    /// MET3b-2: litharge (PbO) by weight, for glass and glazes (the lead's form).
    Litharge,
    /// ADV1e: the accumulator (by its mass), the photographic paper, the silicon
    /// metal, the silicon carbide and the chlorosilane, each sold only when it
    /// meets the buyers' standard.
    Accumulator,
    PhotoPaper,
    SiliconMetal,
    SiliconCarbide,
    Chlorosilane,
    /// NUC1e: uranium yellow, thorium nitrate, the rare-earth oxalate and radium chloride (sold by its radium).
    UraniumYellow,
    ThoriumNitrate,
    RareEarthOxalate,
    RadiumChloride,
    /// ELEC4-3: aluminium (the ingot), sold only when it meets the buyers' standard.
    Aluminium,
    /// FERM3: glue, edible gelatin, tuber starch and preserved food.
    AnimalGlue,
    EdibleGelatin,
    Starch,
    PreservedFood,
    /// MET4: smelted zinc by weight, as lead.
    Zinc,
    /// MET5: tin, gunmetal, tinplate, mercury and vermilion by weight.
    Tin,
    Bronze,
    Tinplate,
    Mercury,
    Vermilion,
    /// GEO1d-5: porcelain and other fired ware from the porcelain kiln, by weight
    /// and the grade of its water absorption.
    Porcelain,
}

impl Ware {
    pub const ALL: [Self; 49] = [
        Self::Glass,
        Self::Lime,
        Self::BleachingPowder,
        Self::Caustic,
        Self::Glycerin,
        Self::LampOil,
        Self::ParaffinWax,
        Self::Naphtha,
        Self::Dye,
        Self::RubberGoods,
        Self::Ebonite,
        Self::PhenolicResin,
        Self::CaseinPlastic,
        Self::Ethanol,
        Self::AceticAcid,
        Self::PressedYeast,
        Self::SalicylicAcid,
        Self::Aspirin,
        Self::Acetanilide,
        Self::Ether,
        Self::Chloroform,
        Self::GranulatedSugar,
        Self::RayonFiber,
        Self::Cellophane,
        Self::RefinedCopper,
        Self::Bluestone,
        Self::Lead,
        Self::Litharge,
        Self::Accumulator,
        Self::PhotoPaper,
        Self::SiliconMetal,
        Self::SiliconCarbide,
        Self::Chlorosilane,
        Self::UraniumYellow,
        Self::ThoriumNitrate,
        Self::RareEarthOxalate,
        Self::RadiumChloride,
        Self::Aluminium,
        Self::AnimalGlue,
        Self::EdibleGelatin,
        Self::Starch,
        Self::PreservedFood,
        Self::Zinc,
        Self::Tin,
        Self::Bronze,
        Self::Tinplate,
        Self::Mercury,
        Self::Vermilion,
        Self::Porcelain,
    ];
    pub fn code(self) -> &'static str {
        match self {
            Self::Glass => GLASS,
            Self::Lime => LIME,
            Self::BleachingPowder => BLEACHING_POWDER,
            Self::Caustic => CAUSTIC,
            Self::Glycerin => GLYCERIN,
            Self::LampOil => LAMP_OIL,
            Self::ParaffinWax => PARAFFIN_WAX,
            Self::Naphtha => NAPHTHA,
            Self::Dye => DYE,
            Self::RubberGoods => RUBBER_GOODS,
            Self::Ebonite => EBONITE,
            Self::PhenolicResin => PHENOLIC_RESIN_WARE,
            Self::CaseinPlastic => CASEIN_PLASTIC_WARE,
            Self::Ethanol => ETHANOL_WARE,
            Self::AceticAcid => ACETIC_ACID_WARE,
            Self::PressedYeast => PRESSED_YEAST_WARE,
            Self::SalicylicAcid => SALICYLIC_ACID_WARE,
            Self::Aspirin => ASPIRIN_WARE,
            Self::Acetanilide => ACETANILIDE_WARE,
            Self::Ether => ETHER_WARE,
            Self::Chloroform => CHLOROFORM_WARE,
            Self::GranulatedSugar => GRANULATED_SUGAR_WARE,
            Self::RayonFiber => RAYON_FIBER_WARE,
            Self::Cellophane => CELLOPHANE_WARE,
            Self::RefinedCopper => REFINED_COPPER_WARE,
            Self::Bluestone => BLUESTONE_WARE,
            Self::Lead => LEAD_WARE,
            Self::Litharge => LITHARGE_WARE,
            Self::Accumulator => ACCUMULATOR_WARE,
            Self::PhotoPaper => PHOTO_PAPER_WARE,
            Self::SiliconMetal => SILICON_METAL_WARE,
            Self::SiliconCarbide => SILICON_CARBIDE_WARE,
            Self::Chlorosilane => CHLOROSILANE_WARE,
            Self::UraniumYellow => URANIUM_YELLOW_WARE,
            Self::ThoriumNitrate => THORIUM_NITRATE_WARE,
            Self::RareEarthOxalate => RARE_EARTH_OXALATE_WARE,
            Self::RadiumChloride => RADIUM_CHLORIDE_WARE,
            Self::Aluminium => ALUMINIUM_WARE,
            Self::AnimalGlue => ANIMAL_GLUE_WARE,
            Self::EdibleGelatin => EDIBLE_GELATIN_WARE,
            Self::Starch => STARCH_WARE,
            Self::PreservedFood => PRESERVED_FOOD_WARE,
            Self::Zinc => ZINC_WARE,
            Self::Tin => TIN_WARE,
            Self::Bronze => BRONZE_WARE,
            Self::Tinplate => TINPLATE_WARE,
            Self::Mercury => MERCURY_WARE,
            Self::Vermilion => VERMILION_WARE,
            Self::Porcelain => PORCELAIN_WARE,
        }
    }
}

/// FERM2-3: the key of a granulated sugar sale's price ratio (1 when it meets
/// the standard), carried where a glass sale carries its grades.
pub const SUGAR_PRICE_RATIO: &str = "price_ratio";

/// ELEC2d: the key of a bleaching powder sale's quality (its available
/// chlorine, mass fraction), carried where a glass sale carries its grades.
pub const AVAILABLE_CHLORINE: &str = "available_chlorine";

/// ELEC2d decision 2: the incumbents' causticizing cost per kg of NaOH, from
/// the city's soda ash price.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CausticizingCost {
    pub soda_ash_kg_per_kg: f64,
    pub other_silver_per_kg: f64,
}
impl CausticizingCost {
    pub fn silver_per_kg(&self, soda_ash_price: f64) -> f64 {
        self.soda_ash_kg_per_kg * soda_ash_price + self.other_silver_per_kg
    }
}

/// CER1d decision 4: the grade coefficient of a glass from what is seen of
/// it [provisional]; the product of the three factors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlassGradeSettings {
    pub colorless: f64,
    pub pale_green: f64,
    pub green: f64,
    pub dark_green: f64,
    pub stones_none: f64,
    pub stones_few: f64,
    pub stones_many: f64,
    pub bubbles_none: f64,
    pub bubbles_few: f64,
    pub bubbles_many: f64,
}

impl GlassGradeSettings {
    fn all(&self) -> [f64; 10] {
        [
            self.colorless,
            self.pale_green,
            self.green,
            self.dark_green,
            self.stones_none,
            self.stones_few,
            self.stones_many,
            self.bubbles_none,
            self.bubbles_few,
            self.bubbles_many,
        ]
    }

    /// The coefficient of a grade code `<colour>/<stones>/<bubbles>` (the
    /// codes of `GlassGrade`).
    pub fn coefficient(&self, code: &str) -> Result<f64, EconomyError> {
        let grade = GlassGrade::from_code(code)
            .ok_or_else(|| EconomyError::Invalid(format!("glass grade {code}")))?;
        let color = match grade.color.as_str() {
            "colorless" => self.colorless,
            "pale_green" => self.pale_green,
            "green" => self.green,
            "dark_green" => self.dark_green,
            _ => return Err(EconomyError::Invalid(format!("glass colour {code}"))),
        };
        let level = |s: &str, none: f64, few: f64, many: f64| match s {
            "none" => Ok(none),
            "few" => Ok(few),
            "many" => Ok(many),
            _ => Err(EconomyError::Invalid(format!("glass grade {code}"))),
        };
        Ok(color
            * level(
                &grade.stones,
                self.stones_none,
                self.stones_few,
                self.stones_many,
            )?
            * level(
                &grade.bubbles,
                self.bubbles_none,
                self.bubbles_few,
                self.bubbles_many,
            )?)
    }

    /// The mass-weighted coefficient of a pool of grades (code → kg).
    pub fn pool_coefficient(&self, grades: &BTreeMap<String, f64>) -> Result<f64, EconomyError> {
        let total: f64 = grades.values().sum();
        require(
            total.is_finite() && total > 0.0 && grades.values().all(|kg| *kg >= 0.0),
            "invalid glass grades",
        )?;
        let mut sum = 0.0;
        for (code, kg) in grades {
            sum += kg * self.coefficient(code)?;
        }
        Ok(sum / total)
    }
}

/// GEO1d-5: the grade coefficient of fired ware from its water absorption class
/// [provisional; no source]: P0 is the price of impervious (vitreous china /
/// porcelain) ware, the classes of the porcelain core's trade limits below it.
/// An over-fired (bloated) piece sells as a second.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PorcelainGradeSettings {
    pub impervious: f64,
    pub vitreous: f64,
    pub semivitreous: f64,
    pub nonvitreous: f64,
    pub bloated: f64,
}

impl PorcelainGradeSettings {
    fn all(&self) -> [f64; 5] {
        [
            self.impervious,
            self.vitreous,
            self.semivitreous,
            self.nonvitreous,
            self.bloated,
        ]
    }

    pub fn coefficient(&self, code: &str) -> Result<f64, EconomyError> {
        match code {
            "impervious" => Ok(self.impervious),
            "vitreous" => Ok(self.vitreous),
            "semivitreous" => Ok(self.semivitreous),
            "nonvitreous" => Ok(self.nonvitreous),
            "bloated" => Ok(self.bloated),
            _ => Err(EconomyError::Invalid(format!("porcelain grade {code}"))),
        }
    }

    /// The mass-weighted coefficient of a pool of grades (code → kg).
    pub fn pool_coefficient(&self, grades: &BTreeMap<String, f64>) -> Result<f64, EconomyError> {
        let total: f64 = grades.values().sum();
        require(
            total.is_finite() && total > 0.0 && grades.values().all(|kg| *kg >= 0.0),
            "invalid porcelain grades",
        )?;
        let mut sum = 0.0;
        for (code, kg) in grades {
            sum += kg * self.coefficient(code)?;
        }
        Ok(sum / total)
    }
}

/// What can be seen of a glass (the grade of the glass core's observation):
/// codes `colorless`/`pale_green`/`green`/`dark_green` and
/// `none`/`few`/`many`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct GlassGrade {
    pub color: String,
    pub stones: String,
    pub bubbles: String,
}

impl GlassGrade {
    pub fn code(&self) -> String {
        format!("{}/{}/{}", self.color, self.stones, self.bubbles)
    }
    pub fn from_code(code: &str) -> Option<Self> {
        let mut parts = code.split('/');
        let (c, s, b) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            color: c.into(),
            stones: s.into(),
            bubbles: b.into(),
        })
    }
}

/// One ware's model-A settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WareSettings {
    pub reference_price_per_kg: f64,
    pub kg_per_person_year: f64,
    pub elasticity: f64,
    pub bands: Vec<IncumbentBand>,
    /// Glass: the soda ash of the incumbents' glass in the city's soda-ash
    /// demand, kg/person/year.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soda_ash_kg_per_person_year: Option<f64>,
    /// Glass: the grade coefficients.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grade: Option<GlassGradeSettings>,
    /// Bleaching powder: the available chlorine the price refers to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_available_chlorine: Option<f64>,
    /// Caustic soda: the incumbents' causticizing cost (the reference price
    /// of the day).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub causticizing: Option<CausticizingCost>,
    /// Glycerin: the incumbents are the city's soapmakers; their capacity of
    /// a day is this much glycerol per kg of their soap of the day before,
    /// and the demand follows the city's opening soap demand
    /// (`kg_per_person_year` per the soap's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub incumbent_soap_kg_per_kg: Option<f64>,
    /// Glycerin: the price, over P0, at which glycerin comes in from outside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outside_price_ratio: Option<f64>,
    /// ECON4d: the code (data/economy/price-links.toml) by which the reference
    /// price follows the basic chemicals of the day; absent: it does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_link: Option<String>,
    /// Porcelain: the coefficient of each absorption grade of the ware.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub porcelain_grade: Option<PorcelainGradeSettings>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsFile {
    schema_version: u32,
    glass: WareSettings,
    lime: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GlycerinFile {
    schema_version: u32,
    glycerin: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PetroleumFile {
    schema_version: u32,
    lamp_oil: WareSettings,
    paraffin_wax: WareSettings,
    naphtha: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DyeFile {
    schema_version: u32,
    dye: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RubberFile {
    schema_version: u32,
    rubber_goods: WareSettings,
    ebonite: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResinFile {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    phenolic_resin: WareSettings,
    casein_plastic: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FermFile {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    ethanol: WareSettings,
    acetic_acid: WareSettings,
    pressed_yeast: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ferm2File {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    salicylic_acid: WareSettings,
    aspirin: WareSettings,
    acetanilide: WareSettings,
    ether: WareSettings,
    chloroform: WareSettings,
    granulated_sugar: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ferm3File {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    animal_glue: WareSettings,
    edible_gelatin: WareSettings,
    starch: WareSettings,
    preserved_food: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Adv1File {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    accumulator: WareSettings,
    photo_paper: WareSettings,
    silicon_metal: WareSettings,
    silicon_carbide: WareSettings,
    chlorosilane: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nuc1File {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    uranium_yellow: WareSettings,
    thorium_nitrate: WareSettings,
    rare_earth_oxalate: WareSettings,
    radium_chloride: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AluminiumFile {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    aluminium: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CelluloseFile {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    rayon_fiber: WareSettings,
    cellophane: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CopperRefiningFile {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    refined_copper: WareSettings,
    bluestone: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ZincFile {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    zinc: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Met5File {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    tin: WareSettings,
    bronze: WareSettings,
    tinplate: WareSettings,
    mercury: WareSettings,
    vermilion: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PorcelainFile {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    porcelain: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LithargeFile {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    litharge: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LeadFile {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    lead: WareSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChlorAlkaliFile {
    schema_version: u32,
    bleaching_powder: WareSettings,
    caustic: WareSettings,
}

impl WareSettings {
    pub fn bundled(ware: Ware) -> Result<Self, EconomyError> {
        let invalid = |e: toml::de::Error| EconomyError::Invalid(e.to_string());
        let settings = match ware {
            Ware::Glass | Ware::Lime => {
                let file: SettingsFile =
                    toml::from_str(include_str!("../../../data/economy/glass-lime.toml"))
                        .map_err(invalid)?;
                require(file.schema_version == 1, "glass and lime settings schema")?;
                match ware {
                    Ware::Glass => file.glass,
                    _ => file.lime,
                }
            }
            Ware::BleachingPowder | Ware::Caustic => {
                let file: ChlorAlkaliFile = toml::from_str(include_str!(
                    "../../../data/economy/chlor-alkali-market.toml"
                ))
                .map_err(invalid)?;
                require(file.schema_version == 1, "chlor-alkali market schema")?;
                match ware {
                    Ware::BleachingPowder => file.bleaching_powder,
                    _ => file.caustic,
                }
            }
            Ware::Glycerin => {
                let file: GlycerinFile =
                    toml::from_str(include_str!("../../../data/economy/glycerin-market.toml"))
                        .map_err(invalid)?;
                require(file.schema_version == 1, "glycerin market schema")?;
                file.glycerin
            }
            Ware::LampOil | Ware::ParaffinWax | Ware::Naphtha => {
                let file: PetroleumFile =
                    toml::from_str(include_str!("../../../data/economy/petroleum-markets.toml"))
                        .map_err(invalid)?;
                require(file.schema_version == 1, "petroleum market schema")?;
                match ware {
                    Ware::LampOil => file.lamp_oil,
                    Ware::ParaffinWax => file.paraffin_wax,
                    _ => file.naphtha,
                }
            }
            Ware::Dye => {
                let file: DyeFile =
                    toml::from_str(include_str!("../../../data/economy/dye-market.toml"))
                        .map_err(invalid)?;
                require(file.schema_version == 1, "dye market schema")?;
                file.dye
            }
            Ware::RubberGoods | Ware::Ebonite => {
                let file: RubberFile =
                    toml::from_str(include_str!("../../../data/economy/rubber-market.toml"))
                        .map_err(invalid)?;
                require(file.schema_version == 1, "rubber market schema")?;
                match ware {
                    Ware::RubberGoods => file.rubber_goods,
                    _ => file.ebonite,
                }
            }
            Ware::PhenolicResin | Ware::CaseinPlastic => {
                let file: ResinFile =
                    toml::from_str(include_str!("../../../data/economy/resin-market.toml"))
                        .map_err(invalid)?;
                require(file.schema_version == 1, "resin market schema")?;
                match ware {
                    Ware::PhenolicResin => file.phenolic_resin,
                    _ => file.casein_plastic,
                }
            }
            Ware::Ethanol | Ware::AceticAcid | Ware::PressedYeast => {
                let file: FermFile = toml::from_str(include_str!(
                    "../../../data/economy/fermentation-markets.toml"
                ))
                .map_err(invalid)?;
                require(file.schema_version == 1, "fermentation market schema")?;
                match ware {
                    Ware::Ethanol => file.ethanol,
                    Ware::AceticAcid => file.acetic_acid,
                    _ => file.pressed_yeast,
                }
            }
            Ware::SalicylicAcid
            | Ware::Aspirin
            | Ware::Acetanilide
            | Ware::Ether
            | Ware::Chloroform
            | Ware::GranulatedSugar => {
                let file: Ferm2File =
                    toml::from_str(include_str!("../../../data/economy/ferm2-markets.toml"))
                        .map_err(invalid)?;
                require(file.schema_version == 1, "FERM2 market schema")?;
                match ware {
                    Ware::SalicylicAcid => file.salicylic_acid,
                    Ware::Aspirin => file.aspirin,
                    Ware::Acetanilide => file.acetanilide,
                    Ware::Ether => file.ether,
                    Ware::Chloroform => file.chloroform,
                    _ => file.granulated_sugar,
                }
            }
            Ware::AnimalGlue | Ware::EdibleGelatin | Ware::Starch | Ware::PreservedFood => {
                let file: Ferm3File =
                    toml::from_str(include_str!("../../../data/economy/ferm3-markets.toml"))
                        .map_err(invalid)?;
                require(file.schema_version == 1, "FERM3 market schema")?;
                match ware {
                    Ware::AnimalGlue => file.animal_glue,
                    Ware::EdibleGelatin => file.edible_gelatin,
                    Ware::Starch => file.starch,
                    _ => file.preserved_food,
                }
            }
            Ware::RayonFiber | Ware::Cellophane => {
                let file: CelluloseFile =
                    toml::from_str(include_str!("../../../data/economy/cellulose-market.toml"))
                        .map_err(invalid)?;
                require(file.schema_version == 1, "cellulose market schema")?;
                match ware {
                    Ware::RayonFiber => file.rayon_fiber,
                    _ => file.cellophane,
                }
            }
            Ware::RefinedCopper | Ware::Bluestone => {
                let file: CopperRefiningFile = toml::from_str(include_str!(
                    "../../../data/economy/copper-refining-markets.toml"
                ))
                .map_err(invalid)?;
                require(file.schema_version == 1, "copper refining market schema")?;
                match ware {
                    Ware::RefinedCopper => file.refined_copper,
                    _ => file.bluestone,
                }
            }
            Ware::Lead => {
                let file: LeadFile =
                    toml::from_str(include_str!("../../../data/economy/lead-market.toml"))
                        .map_err(invalid)?;
                require(file.schema_version == 1, "lead market schema")?;
                file.lead
            }
            Ware::UraniumYellow
            | Ware::ThoriumNitrate
            | Ware::RareEarthOxalate
            | Ware::RadiumChloride => {
                let file: Nuc1File =
                    toml::from_str(include_str!("../../../data/economy/nuc1-markets.toml"))
                        .map_err(invalid)?;
                require(file.schema_version == 1, "NUC1e market schema")?;
                match ware {
                    Ware::UraniumYellow => file.uranium_yellow,
                    Ware::ThoriumNitrate => file.thorium_nitrate,
                    Ware::RareEarthOxalate => file.rare_earth_oxalate,
                    _ => file.radium_chloride,
                }
            }
            Ware::Accumulator
            | Ware::PhotoPaper
            | Ware::SiliconMetal
            | Ware::SiliconCarbide
            | Ware::Chlorosilane => {
                let file: Adv1File =
                    toml::from_str(include_str!("../../../data/economy/adv1-markets.toml"))
                        .map_err(invalid)?;
                require(file.schema_version == 1, "ADV1e market schema")?;
                match ware {
                    Ware::Accumulator => file.accumulator,
                    Ware::PhotoPaper => file.photo_paper,
                    Ware::SiliconMetal => file.silicon_metal,
                    Ware::SiliconCarbide => file.silicon_carbide,
                    _ => file.chlorosilane,
                }
            }
            Ware::Aluminium => {
                let file: AluminiumFile =
                    toml::from_str(include_str!("../../../data/economy/aluminium-market.toml"))
                        .map_err(invalid)?;
                require(file.schema_version == 1, "aluminium market schema")?;
                file.aluminium
            }
            Ware::Litharge => {
                let file: LithargeFile =
                    toml::from_str(include_str!("../../../data/economy/litharge-market.toml"))
                        .map_err(invalid)?;
                require(file.schema_version == 1, "litharge market schema")?;
                file.litharge
            }
            Ware::Zinc => {
                let file: ZincFile =
                    toml::from_str(include_str!("../../../data/economy/zinc-market.toml"))
                        .map_err(invalid)?;
                require(file.schema_version == 1, "zinc market schema")?;
                file.zinc
            }
            Ware::Tin | Ware::Bronze | Ware::Tinplate | Ware::Mercury | Ware::Vermilion => {
                let file: Met5File =
                    toml::from_str(include_str!("../../../data/economy/met5-markets.toml"))
                        .map_err(invalid)?;
                require(file.schema_version == 1, "MET5 market schema")?;
                match ware {
                    Ware::Tin => file.tin,
                    Ware::Bronze => file.bronze,
                    Ware::Tinplate => file.tinplate,
                    Ware::Mercury => file.mercury,
                    _ => file.vermilion,
                }
            }
            Ware::Porcelain => {
                let file: PorcelainFile =
                    toml::from_str(include_str!("../../../data/economy/porcelain-market.toml"))
                        .map_err(invalid)?;
                require(file.schema_version == 1, "porcelain market schema")?;
                file.porcelain
            }
        };
        settings.validate(ware)?;
        Ok(settings)
    }

    pub(crate) fn validate(&self, ware: Ware) -> Result<(), EconomyError> {
        let grade_ok = match (ware, &self.grade) {
            (Ware::Glass, Some(g)) => g
                .all()
                .iter()
                .all(|x| x.is_finite() && (0.0..=1.0).contains(x) && *x > 0.0),
            (
                Ware::Lime
                | Ware::BleachingPowder
                | Ware::Caustic
                | Ware::Glycerin
                | Ware::LampOil
                | Ware::ParaffinWax
                | Ware::Naphtha
                | Ware::Dye
                | Ware::RubberGoods
                | Ware::Ebonite
                | Ware::PhenolicResin
                | Ware::CaseinPlastic
                | Ware::Ethanol
                | Ware::AceticAcid
                | Ware::PressedYeast
                | Ware::SalicylicAcid
                | Ware::Aspirin
                | Ware::Acetanilide
                | Ware::Ether
                | Ware::Chloroform
                | Ware::GranulatedSugar
                | Ware::RayonFiber
                | Ware::Cellophane
                | Ware::RefinedCopper
                | Ware::Bluestone
                | Ware::Lead
                | Ware::Litharge
                | Ware::Zinc
                | Ware::Tin
                | Ware::Bronze
                | Ware::Tinplate
                | Ware::Mercury
                | Ware::Vermilion
                | Ware::Porcelain
                | Ware::Accumulator
                | Ware::PhotoPaper
                | Ware::SiliconMetal
                | Ware::SiliconCarbide
                | Ware::Chlorosilane
                | Ware::UraniumYellow
                | Ware::ThoriumNitrate
                | Ware::RareEarthOxalate
                | Ware::RadiumChloride
                | Ware::Aluminium
                | Ware::AnimalGlue
                | Ware::EdibleGelatin
                | Ware::Starch
                | Ware::PreservedFood,
                None,
            ) => true,
            _ => false,
        };
        let porcelain_ok = match (ware, &self.porcelain_grade) {
            (Ware::Porcelain, Some(g)) => g
                .all()
                .iter()
                .all(|x| x.is_finite() && *x > 0.0 && *x <= 1.0),
            (Ware::Porcelain, None) => false,
            (_, g) => g.is_none(),
        };
        let soda_ok = match (ware, self.soda_ash_kg_per_person_year) {
            (Ware::Glass, Some(s)) => s.is_finite() && s > 0.0 && s < self.kg_per_person_year,
            // A kg of caustic takes more than a kg of soda ash.
            (Ware::Caustic, Some(s)) => s.is_finite() && s > 0.0,
            (
                Ware::Lime
                | Ware::BleachingPowder
                | Ware::Glycerin
                | Ware::LampOil
                | Ware::ParaffinWax
                | Ware::Naphtha
                | Ware::Dye
                | Ware::RubberGoods
                | Ware::Ebonite
                | Ware::PhenolicResin
                | Ware::CaseinPlastic
                | Ware::Ethanol
                | Ware::AceticAcid
                | Ware::PressedYeast
                | Ware::SalicylicAcid
                | Ware::Aspirin
                | Ware::Acetanilide
                | Ware::Ether
                | Ware::Chloroform
                | Ware::GranulatedSugar
                | Ware::RayonFiber
                | Ware::Cellophane
                | Ware::RefinedCopper
                | Ware::Bluestone
                | Ware::Lead
                | Ware::Litharge
                | Ware::Zinc
                | Ware::Tin
                | Ware::Bronze
                | Ware::Tinplate
                | Ware::Mercury
                | Ware::Vermilion
                | Ware::Porcelain
                | Ware::Accumulator
                | Ware::PhotoPaper
                | Ware::SiliconMetal
                | Ware::SiliconCarbide
                | Ware::Chlorosilane
                | Ware::UraniumYellow
                | Ware::ThoriumNitrate
                | Ware::RareEarthOxalate
                | Ware::RadiumChloride
                | Ware::Aluminium
                | Ware::AnimalGlue
                | Ware::EdibleGelatin
                | Ware::Starch
                | Ware::PreservedFood,
                None,
            ) => true,
            _ => false,
        };
        let linked_ok = match (
            ware,
            self.incumbent_soap_kg_per_kg,
            self.outside_price_ratio,
        ) {
            (Ware::Glycerin, Some(r), Some(top)) => {
                r.is_finite()
                    && (0.001..0.2).contains(&r)
                    && top.is_finite()
                    && self.bands.iter().all(|b| b.cost_high_ratio <= top)
                    && top <= 100.0
            }
            (Ware::Glycerin, _, _) => false,
            (_, r, top) => r.is_none() && top.is_none(),
        };
        let chlorine_ok = match (ware, self.reference_available_chlorine) {
            (Ware::BleachingPowder, Some(f)) => f.is_finite() && (0.05..1.0).contains(&f),
            (Ware::BleachingPowder, None) => false,
            (_, f) => f.is_none(),
        };
        let causticizing_ok = match (ware, self.causticizing) {
            (Ware::Caustic, Some(c)) => {
                c.soda_ash_kg_per_kg.is_finite()
                    && c.soda_ash_kg_per_kg > 0.0
                    && c.other_silver_per_kg.is_finite()
                    && c.other_silver_per_kg >= 0.0
            }
            (Ware::Caustic, None) => false,
            (_, c) => c.is_none(),
        };
        require(
            self.reference_price_per_kg.is_finite()
                && (0.001..=1.0e12).contains(&self.reference_price_per_kg)
                && self.kg_per_person_year.is_finite()
                && (1e-12..=1000.0).contains(&self.kg_per_person_year)
                && self.elasticity.is_finite()
                && (0.05..=5.0).contains(&self.elasticity)
                && (1..=4).contains(&self.bands.len())
                && self.bands.iter().all(|b| {
                    b.capacity_ratio.is_finite()
                        && (0.01..=100.0).contains(&b.capacity_ratio)
                        && b.cost_low_ratio.is_finite()
                        && b.cost_high_ratio.is_finite()
                        && 0.01 <= b.cost_low_ratio
                        && b.cost_low_ratio + 0.01 <= b.cost_high_ratio
                        && b.cost_high_ratio <= 100.0
                })
                && grade_ok
                && porcelain_ok
                && soda_ok
                && chlorine_ok
                && causticizing_ok
                && linked_ok
                && self
                    .price_link
                    .as_deref()
                    .is_none_or(crate::price_links::has),
            "invalid ware market settings",
        )
    }

    pub(crate) fn curve(&self) -> Curve {
        Curve::of(self.elasticity, &self.bands)
    }

    /// Σ K / D0.
    pub fn capacity_ratio(&self) -> f64 {
        self.bands.iter().map(|b| b.capacity_ratio).sum()
    }
}

/// A ware's curve of the day, relative to the city's demand `d0`, and its
/// incumbents' capacity, kg a day. Glycerin's capacity follows the city's
/// soapmakers, and outside glycerin comes in above their costs.
fn day_curve(
    data: &SaveData,
    settings: &WareSettings,
    region: u32,
    d0: f64,
) -> Result<(Curve, f64), EconomyError> {
    let (curve, capacity) = day_curve_plain(data, settings, region, d0)?;
    // ECON4d: the caustic soda market's new method.
    if settings.causticizing.is_none() {
        return Ok((curve, capacity));
    }
    let p0 = reference_price(data, settings, region)?;
    let band = crate::new_method::band(data, region, crate::new_method::CAUSTIC, p0, d0);
    Ok((curve.with_new_method(band), capacity))
}

fn day_curve_plain(
    data: &SaveData,
    settings: &WareSettings,
    region: u32,
    d0: f64,
) -> Result<(Curve, f64), EconomyError> {
    let (Some(per_soap), Some(top)) = (
        settings.incumbent_soap_kg_per_kg,
        settings.outside_price_ratio,
    ) else {
        return Ok((settings.curve(), settings.capacity_ratio() * d0));
    };
    let (incumbent_soap_kg, _, _) = crate::soap_market::soapmakers(data, region)
        .ok_or_else(|| EconomyError::Invalid("glycerin needs the soap market".into()))?;
    let capacity = per_soap * incumbent_soap_kg;
    // The bands keep their costs; their capacity follows the soapmakers (a
    // sliver at least, so that the shares stay defined).
    let scale = (capacity / (settings.capacity_ratio() * d0)).max(1e-9);
    let mut bands: Vec<IncumbentBand> = settings
        .bands
        .iter()
        .map(|b| IncumbentBand {
            capacity_ratio: b.capacity_ratio * scale,
            ..b.clone()
        })
        .collect();
    bands.push(IncumbentBand {
        name: "outside".into(),
        capacity_ratio: OUTSIDE_CAPACITY_RATIO,
        cost_low_ratio: top,
        cost_high_ratio: top + OUTSIDE_WIDTH,
    });
    Ok((Curve::of(settings.elasticity, &bands), capacity))
}

/// The share of the local incumbents' capacity running at price `x` (without
/// what comes from outside).
fn local_utilization(settings: &WareSettings, x: f64) -> f64 {
    settings.curve().utilization(x)
}

/// One city's day of a ware.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WareDay {
    pub(crate) today_kg: f64,
    pub(crate) previous_day_kg: f64,
    pub(crate) incumbent_utilization_previous_day: f64,
    /// What the player sold since the market started (all consumed).
    pub(crate) consumed_kg: f64,
    /// Glycerin: the incumbents' output of the day before, kg (their capacity
    /// changes from day to day).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) incumbent_supply_previous_day_kg: Option<f64>,
}

impl WareDay {
    fn opened(curve: &Curve) -> Self {
        Self {
            today_kg: 0.0,
            previous_day_kg: 0.0,
            incumbent_utilization_previous_day: curve.utilization(curve.price(0.0)),
            consumed_kg: 0.0,
            incumbent_supply_previous_day_kg: None,
        }
    }
}

/// Model A of one ware in a save (inside the founding market's state).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WareMarkets {
    pub(crate) settings: WareSettings,
    pub(crate) adopted_day: u64,
    /// City markets by planet region (1 = the founding city).
    pub(crate) markets: BTreeMap<u32, WareDay>,
}

/// What a city's glass or lime market shows (public numbers only).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WareView {
    pub ware: String,
    pub region: u32,
    pub population: u64,
    pub reference_price_per_kg: f64,
    pub demand_kg_per_day: f64,
    pub supplied_today_kg: f64,
    pub marginal_price_per_kg: f64,
    pub incumbent_capacity_kg_per_day: f64,
    pub incumbent_supply_previous_day_kg: f64,
    pub incumbent_utilization_previous_day: f64,
    pub consumed_kg: f64,
}

fn slot(data: &SaveData, ware: Ware) -> Option<&WareMarkets> {
    let m = data.state.market.as_ref()?;
    match ware {
        Ware::Glass => m.glass.as_ref(),
        Ware::Lime => m.lime.as_ref(),
        Ware::BleachingPowder => m.bleaching_powder.as_ref(),
        Ware::Caustic => m.caustic.as_ref(),
        Ware::Glycerin => m.glycerin.as_ref(),
        Ware::LampOil => m.lamp_oil.as_ref(),
        Ware::ParaffinWax => m.paraffin_wax.as_ref(),
        Ware::Naphtha => m.naphtha.as_ref(),
        Ware::Dye => m.dye.as_ref(),
        Ware::RubberGoods => m.rubber_goods.as_ref(),
        Ware::Ebonite => m.ebonite.as_ref(),
        Ware::PhenolicResin => m.phenolic_resin.as_ref(),
        Ware::CaseinPlastic => m.casein_plastic.as_ref(),
        Ware::Ethanol => m.ethanol.as_ref(),
        Ware::AceticAcid => m.acetic_acid.as_ref(),
        Ware::PressedYeast => m.pressed_yeast.as_ref(),
        Ware::SalicylicAcid => m.salicylic_acid.as_ref(),
        Ware::Aspirin => m.aspirin.as_ref(),
        Ware::Acetanilide => m.acetanilide.as_ref(),
        Ware::Ether => m.ether.as_ref(),
        Ware::Chloroform => m.chloroform.as_ref(),
        Ware::GranulatedSugar => m.granulated_sugar.as_ref(),
        Ware::RayonFiber => m.rayon_fiber.as_ref(),
        Ware::Cellophane => m.cellophane.as_ref(),
        Ware::RefinedCopper => m.refined_copper.as_ref(),
        Ware::Bluestone => m.bluestone.as_ref(),
        Ware::Lead => m.lead.as_ref(),
        Ware::Litharge => m.litharge.as_ref(),
        Ware::Accumulator => m.accumulator.as_ref(),
        Ware::PhotoPaper => m.photo_paper.as_ref(),
        Ware::SiliconMetal => m.silicon_metal.as_ref(),
        Ware::SiliconCarbide => m.silicon_carbide.as_ref(),
        Ware::Chlorosilane => m.chlorosilane.as_ref(),
        Ware::UraniumYellow => m.uranium_yellow.as_ref(),
        Ware::ThoriumNitrate => m.thorium_nitrate.as_ref(),
        Ware::RareEarthOxalate => m.rare_earth_oxalate.as_ref(),
        Ware::RadiumChloride => m.radium_chloride.as_ref(),
        Ware::Aluminium => m.aluminium.as_ref(),
        Ware::AnimalGlue => m.animal_glue.as_ref(),
        Ware::EdibleGelatin => m.edible_gelatin.as_ref(),
        Ware::Starch => m.starch.as_ref(),
        Ware::PreservedFood => m.preserved_food.as_ref(),
        Ware::Zinc => m.zinc.as_ref(),
        Ware::Tin => m.tin.as_ref(),
        Ware::Bronze => m.bronze.as_ref(),
        Ware::Tinplate => m.tinplate.as_ref(),
        Ware::Mercury => m.mercury.as_ref(),
        Ware::Vermilion => m.vermilion.as_ref(),
        Ware::Porcelain => m.porcelain.as_ref(),
    }
}

fn slot_mut(data: &mut SaveData, ware: Ware) -> Option<&mut WareMarkets> {
    let m = data.state.market.as_mut()?;
    match ware {
        Ware::Glass => m.glass.as_mut(),
        Ware::Lime => m.lime.as_mut(),
        Ware::BleachingPowder => m.bleaching_powder.as_mut(),
        Ware::Caustic => m.caustic.as_mut(),
        Ware::Glycerin => m.glycerin.as_mut(),
        Ware::LampOil => m.lamp_oil.as_mut(),
        Ware::ParaffinWax => m.paraffin_wax.as_mut(),
        Ware::Naphtha => m.naphtha.as_mut(),
        Ware::Dye => m.dye.as_mut(),
        Ware::RubberGoods => m.rubber_goods.as_mut(),
        Ware::Ebonite => m.ebonite.as_mut(),
        Ware::PhenolicResin => m.phenolic_resin.as_mut(),
        Ware::CaseinPlastic => m.casein_plastic.as_mut(),
        Ware::Ethanol => m.ethanol.as_mut(),
        Ware::AceticAcid => m.acetic_acid.as_mut(),
        Ware::PressedYeast => m.pressed_yeast.as_mut(),
        Ware::SalicylicAcid => m.salicylic_acid.as_mut(),
        Ware::Aspirin => m.aspirin.as_mut(),
        Ware::Acetanilide => m.acetanilide.as_mut(),
        Ware::Ether => m.ether.as_mut(),
        Ware::Chloroform => m.chloroform.as_mut(),
        Ware::GranulatedSugar => m.granulated_sugar.as_mut(),
        Ware::RayonFiber => m.rayon_fiber.as_mut(),
        Ware::Cellophane => m.cellophane.as_mut(),
        Ware::RefinedCopper => m.refined_copper.as_mut(),
        Ware::Bluestone => m.bluestone.as_mut(),
        Ware::Lead => m.lead.as_mut(),
        Ware::Litharge => m.litharge.as_mut(),
        Ware::Accumulator => m.accumulator.as_mut(),
        Ware::PhotoPaper => m.photo_paper.as_mut(),
        Ware::SiliconMetal => m.silicon_metal.as_mut(),
        Ware::SiliconCarbide => m.silicon_carbide.as_mut(),
        Ware::Chlorosilane => m.chlorosilane.as_mut(),
        Ware::UraniumYellow => m.uranium_yellow.as_mut(),
        Ware::ThoriumNitrate => m.thorium_nitrate.as_mut(),
        Ware::RareEarthOxalate => m.rare_earth_oxalate.as_mut(),
        Ware::RadiumChloride => m.radium_chloride.as_mut(),
        Ware::Aluminium => m.aluminium.as_mut(),
        Ware::AnimalGlue => m.animal_glue.as_mut(),
        Ware::EdibleGelatin => m.edible_gelatin.as_mut(),
        Ware::Starch => m.starch.as_mut(),
        Ware::PreservedFood => m.preserved_food.as_mut(),
        Ware::Zinc => m.zinc.as_mut(),
        Ware::Tin => m.tin.as_mut(),
        Ware::Bronze => m.bronze.as_mut(),
        Ware::Tinplate => m.tinplate.as_mut(),
        Ware::Mercury => m.mercury.as_mut(),
        Ware::Vermilion => m.vermilion.as_mut(),
        Ware::Porcelain => m.porcelain.as_mut(),
    }
}

fn population(data: &SaveData, region: u32) -> Option<u64> {
    if region == 1 {
        data.state.market.as_ref().map(|m| m.population)
    } else {
        data.state
            .cities
            .get(&region)
            .map(|c| c.settings.population)
    }
}

fn days_per_year(data: &SaveData) -> Result<f64, EconomyError> {
    Ok(data
        .config
        .market
        .as_ref()
        .ok_or_else(|| {
            EconomyError::Invalid("the glass and lime markets need the demand model".into())
        })?
        .days_per_year as f64)
}

fn demand(data: &SaveData, settings: &WareSettings, region: u32) -> Result<f64, EconomyError> {
    let people = population(data, region)
        .ok_or_else(|| EconomyError::Invalid(format!("no city market in region {region}")))?;
    // FAT1e: glycerin follows the city's opening soap demand (with its
    // multiplier): half of what its soapmakers could recover.
    if settings.incumbent_soap_kg_per_kg.is_some() {
        let (_, soap_kg_per_day, soap_kg_per_person) = crate::soap_market::soapmakers(data, region)
            .ok_or_else(|| EconomyError::Invalid("glycerin needs the soap market".into()))?;
        return Ok(soap_kg_per_day * settings.kg_per_person_year / soap_kg_per_person);
    }
    Ok(people as f64 * settings.kg_per_person_year / days_per_year(data)?)
}

pub(crate) fn adopted(data: &SaveData, ware: Ware) -> bool {
    slot(data, ware).is_some()
}

/// Start a ware's model in every city market open today (one replayed
/// command).
pub(crate) fn adopt(
    data: &mut SaveData,
    ware: Ware,
    mut settings: WareSettings,
) -> Result<(), EconomyError> {
    // ECON4d: a save without the new methods is not linked (and keeps its bytes).
    if !crate::new_method::started(data) {
        settings.price_link = None;
    }
    settings.validate(ware)?;
    require(
        data.config.market.is_some(),
        "the glass and lime markets need the demand model",
    )?;
    require(!adopted(data, ware), "the market has started")?;
    require(
        settings.incumbent_soap_kg_per_kg.is_none() || crate::soap_market::adopted(data),
        "glycerin needs the soap market",
    )?;
    let curve = settings.curve();
    let mut days = BTreeMap::from([(1, WareDay::opened(&curve))]);
    for region in data.state.cities.keys() {
        days.insert(*region, WareDay::opened(&curve));
    }
    let day = data.state.day;
    let state = data.state.market.as_mut().ok_or_else(|| {
        EconomyError::Invalid("the glass and lime markets need the demand model".into())
    })?;
    let markets = Some(WareMarkets {
        settings,
        adopted_day: day + 1,
        markets: days,
    });
    match ware {
        Ware::Glass => state.glass = markets,
        Ware::Lime => state.lime = markets,
        Ware::BleachingPowder => state.bleaching_powder = markets,
        Ware::Caustic => state.caustic = markets,
        Ware::Glycerin => state.glycerin = markets,
        Ware::LampOil => state.lamp_oil = markets,
        Ware::ParaffinWax => state.paraffin_wax = markets,
        Ware::Naphtha => state.naphtha = markets,
        Ware::Dye => state.dye = markets,
        Ware::RubberGoods => state.rubber_goods = markets,
        Ware::Ebonite => state.ebonite = markets,
        Ware::PhenolicResin => state.phenolic_resin = markets,
        Ware::CaseinPlastic => state.casein_plastic = markets,
        Ware::Ethanol => state.ethanol = markets,
        Ware::AceticAcid => state.acetic_acid = markets,
        Ware::PressedYeast => state.pressed_yeast = markets,
        Ware::SalicylicAcid => state.salicylic_acid = markets,
        Ware::Aspirin => state.aspirin = markets,
        Ware::Acetanilide => state.acetanilide = markets,
        Ware::Ether => state.ether = markets,
        Ware::Chloroform => state.chloroform = markets,
        Ware::GranulatedSugar => state.granulated_sugar = markets,
        Ware::RayonFiber => state.rayon_fiber = markets,
        Ware::Cellophane => state.cellophane = markets,
        Ware::RefinedCopper => state.refined_copper = markets,
        Ware::Bluestone => state.bluestone = markets,
        Ware::Lead => state.lead = markets,
        Ware::Litharge => state.litharge = markets,
        Ware::Accumulator => state.accumulator = markets,
        Ware::PhotoPaper => state.photo_paper = markets,
        Ware::SiliconMetal => state.silicon_metal = markets,
        Ware::SiliconCarbide => state.silicon_carbide = markets,
        Ware::Chlorosilane => state.chlorosilane = markets,
        Ware::UraniumYellow => state.uranium_yellow = markets,
        Ware::ThoriumNitrate => state.thorium_nitrate = markets,
        Ware::RareEarthOxalate => state.rare_earth_oxalate = markets,
        Ware::RadiumChloride => state.radium_chloride = markets,
        Ware::Aluminium => state.aluminium = markets,
        Ware::AnimalGlue => state.animal_glue = markets,
        Ware::EdibleGelatin => state.edible_gelatin = markets,
        Ware::Starch => state.starch = markets,
        Ware::PreservedFood => state.preserved_food = markets,
        Ware::Zinc => state.zinc = markets,
        Ware::Tin => state.tin = markets,
        Ware::Bronze => state.bronze = markets,
        Ware::Tinplate => state.tinplate = markets,
        Ware::Mercury => state.mercury = markets,
        Ware::Vermilion => state.vermilion = markets,
        Ware::Porcelain => state.porcelain = markets,
    }
    Ok(())
}

/// A newly opened city joins at its equilibrium.
pub(crate) fn open_city(data: &mut SaveData, region: u32) {
    for ware in Ware::ALL {
        if let Some(m) = slot_mut(data, ware) {
            let curve = m.settings.curve();
            m.markets
                .entry(region)
                .or_insert_with(|| WareDay::opened(&curve));
        }
    }
}

pub(crate) fn view(
    data: &SaveData,
    ware: Ware,
    region: u32,
) -> Result<Option<WareView>, EconomyError> {
    let Some(m) = slot(data, ware) else {
        return Ok(None);
    };
    let Some(day) = m.markets.get(&region) else {
        return Ok(None);
    };
    let d0 = demand(data, &m.settings, region)?;
    let (curve, capacity) = day_curve(data, &m.settings, region, d0)?;
    let p0 = reference_price(data, &m.settings, region)?;
    Ok(Some(WareView {
        ware: ware.code().into(),
        region,
        population: population(data, region).unwrap_or(0),
        reference_price_per_kg: p0,
        demand_kg_per_day: d0,
        supplied_today_kg: day.today_kg,
        marginal_price_per_kg: p0 * curve.price(day.today_kg / d0),
        incumbent_capacity_kg_per_day: capacity,
        incumbent_supply_previous_day_kg: day
            .incumbent_supply_previous_day_kg
            .unwrap_or(day.incumbent_utilization_previous_day * capacity),
        incumbent_utilization_previous_day: day.incumbent_utilization_previous_day,
        consumed_kg: day.consumed_kg,
    }))
}

/// (P0, the lot's mean demand coefficient) of selling `kg` today.
pub(crate) fn quote(
    data: &SaveData,
    ware: Ware,
    region: u32,
    kg: f64,
) -> Result<(f64, f64), EconomyError> {
    let m = slot(data, ware)
        .ok_or_else(|| EconomyError::Invalid("the market has not started".into()))?;
    let day = m
        .markets
        .get(&region)
        .ok_or_else(|| EconomyError::Invalid(format!("no city market in region {region}")))?;
    require(kg.is_finite() && kg > 0.0, "invalid sale quantity")?;
    let d0 = demand(data, &m.settings, region)?;
    let (curve, _) = day_curve(data, &m.settings, region, d0)?;
    let coefficient = curve.lot_coefficient(day.today_kg, kg, d0)?;
    Ok((reference_price(data, &m.settings, region)?, coefficient))
}

/// A ware's reference price of the day: caustic soda's is the incumbents'
/// causticizing cost at the city's soda ash price. ECON4d: a ware with a
/// `price_link` follows the basic chemicals of the day.
fn reference_price(
    data: &SaveData,
    settings: &WareSettings,
    region: u32,
) -> Result<f64, EconomyError> {
    let price = match settings.causticizing {
        Some(c) => crate::market::city_price_per_kg(data, region, "Na2CO3")?
            .map_or(settings.reference_price_per_kg, |p| c.silver_per_kg(p)),
        None => settings.reference_price_per_kg,
    };
    Ok(match &settings.price_link {
        Some(code) => crate::price_links::linked_price(
            code,
            price,
            crate::new_method::basic_index(data, region),
        ),
        None => price,
    })
}

/// ECON4d: what the player sold a city of `ware` today, kg (None: the ware
/// has no market there).
pub(crate) fn sold_today_kg(data: &SaveData, region: u32, ware: Ware) -> Option<f64> {
    Some(slot(data, ware)?.markets.get(&region)?.today_kg)
}

/// ECON4d: the caustic soda's price in a city with no sale of the day, silver
/// per kg, with or without the new method (its reference price follows the
/// soda ash's, which is then also with or without it).
pub(crate) fn caustic_zero_price(
    data: &SaveData,
    region: u32,
    with_new_method: bool,
) -> Option<f64> {
    let m = slot(data, Ware::Caustic)?;
    m.markets.get(&region)?;
    let cost = m.settings.causticizing?;
    let soda = crate::market::soda_zero_price(data, region, with_new_method)?;
    let p0 = cost.silver_per_kg(soda);
    let d0 = demand(data, &m.settings, region).ok()?;
    let (curve, _) = day_curve_plain(data, &m.settings, region, d0).ok()?;
    let band = crate::new_method::band(data, region, crate::new_method::CAUSTIC, p0, d0)
        .filter(|_| with_new_method);
    Some(p0 * curve.with_new_method(band).price(0.0))
}

/// ELEC2d: a bleaching powder sale's kg of powder of the reference
/// strength: its mass times its available chlorine over the reference.
pub(crate) fn reference_strength_kg(
    data: &SaveData,
    kg: f64,
    grades: &BTreeMap<String, f64>,
) -> Result<(f64, f64), EconomyError> {
    let m = slot(data, Ware::BleachingPowder)
        .ok_or_else(|| EconomyError::Invalid("the market has not started".into()))?;
    let reference = m
        .settings
        .reference_available_chlorine
        .ok_or_else(|| EconomyError::Invalid("bleaching powder reference".into()))?;
    let fraction = grades
        .get(AVAILABLE_CHLORINE)
        .copied()
        .filter(|f| grades.len() == 1 && f.is_finite() && (0.0..1.0).contains(f))
        .ok_or_else(|| EconomyError::Invalid("bleaching powder strength".into()))?;
    require(
        fraction > 0.0,
        "bleaching powder without available chlorine",
    )?;
    let coefficient = fraction / reference;
    Ok((kg * coefficient, coefficient))
}

/// The grade coefficient of a pool of glass (code → kg) under the captured
/// settings.
pub(crate) fn glass_grade_coefficient(
    data: &SaveData,
    grades: &BTreeMap<String, f64>,
) -> Result<f64, EconomyError> {
    let m = slot(data, Ware::Glass)
        .ok_or_else(|| EconomyError::Invalid("the glass market has not started".into()))?;
    m.settings
        .grade
        .as_ref()
        .ok_or_else(|| EconomyError::Invalid("glass grade settings".into()))?
        .pool_coefficient(grades)
}

/// The grade coefficient of a pool of porcelain (code → kg) under the captured
/// settings.
pub(crate) fn porcelain_grade_coefficient(
    data: &SaveData,
    grades: &BTreeMap<String, f64>,
) -> Result<f64, EconomyError> {
    let m = slot(data, Ware::Porcelain)
        .ok_or_else(|| EconomyError::Invalid("the porcelain market has not started".into()))?;
    m.settings
        .porcelain_grade
        .as_ref()
        .ok_or_else(|| EconomyError::Invalid("porcelain grade settings".into()))?
        .pool_coefficient(grades)
}

pub(crate) fn record_sale(
    data: &mut SaveData,
    ware: Ware,
    region: u32,
    kg: f64,
) -> Result<(), EconomyError> {
    let day = slot_mut(data, ware)
        .and_then(|m| m.markets.get_mut(&region))
        .ok_or_else(|| EconomyError::Invalid("the market has not started".into()))?;
    day.today_kg += kg;
    day.consumed_kg += kg;
    require(day.today_kg.is_finite(), "ware supply overflow")
}

/// End of a city's day for both wares: the incumbents' run at the day's last
/// price, then a new day. After the soda-ash market's close (its curve read
/// the glass incumbents of the previous day).
pub(crate) fn close_day(data: &mut SaveData, region: u32) -> Result<(), EconomyError> {
    for ware in Ware::ALL {
        let Some(m) = slot(data, ware) else {
            continue;
        };
        if !m.markets.contains_key(&region) {
            continue;
        }
        let d0 = demand(data, &m.settings, region)?;
        let (curve, capacity) = day_curve(data, &m.settings, region, d0)?;
        let linked = m.settings.incumbent_soap_kg_per_kg.is_some();
        let today = m.markets[&region].today_kg;
        let price = curve.price(today / d0);
        let utilization = if linked {
            local_utilization(&m.settings, price)
        } else {
            curve.utilization(price)
        };
        let day = slot_mut(data, ware)
            .and_then(|m| m.markets.get_mut(&region))
            .expect("checked above");
        day.incumbent_utilization_previous_day = utilization;
        if linked {
            day.incumbent_supply_previous_day_kg = Some(utilization * capacity);
        }
        day.previous_day_kg = day.today_kg;
        day.today_kg = 0.0;
    }
    Ok(())
}

/// The glass and caustic markets' links into a city's soda-ash demand of
/// reference `soda_demand` kg/day: `(baseline_share, firm_incumbent_share)`.
pub(crate) fn glass_soda_terms(
    data: &SaveData,
    region: u32,
    soda_demand: f64,
) -> Result<Option<(f64, f64)>, EconomyError> {
    let mut linked = None;
    for ware in [Ware::Glass, Ware::Caustic] {
        let Some((share, firm)) = ware_soda_terms(data, ware, region, soda_demand)? else {
            continue;
        };
        let (s, f) = linked.unwrap_or((0.0, 0.0));
        linked = Some((s + share, f + firm));
    }
    Ok(linked)
}

fn ware_soda_terms(
    data: &SaveData,
    ware: Ware,
    region: u32,
    soda_demand: f64,
) -> Result<Option<(f64, f64)>, EconomyError> {
    let Some(m) = slot(data, ware) else {
        return Ok(None);
    };
    let Some(day) = m.markets.get(&region) else {
        return Ok(None);
    };
    let soda_per_person = m
        .settings
        .soda_ash_kg_per_person_year
        .ok_or_else(|| EconomyError::Invalid("soda-ash link".into()))?;
    let people = population(data, region)
        .ok_or_else(|| EconomyError::Invalid(format!("no city market in region {region}")))?;
    let days = days_per_year(data)?;
    require(
        soda_demand.is_finite() && soda_demand > 0.0,
        "invalid soda-ash demand",
    )?;
    // The ware's share of the city's soda ash; at most 99 % of it (only a
    // city whose soda-ash multiplier is below 0.49 would reach it).
    let part = (people as f64 * soda_per_person / days).min(0.99 * soda_demand);
    let ware_demand = demand(data, &m.settings, region)?;
    let incumbents =
        day.incumbent_utilization_previous_day * m.settings.capacity_ratio() * ware_demand;
    let firm = incumbents * soda_per_person / m.settings.kg_per_person_year;
    Ok(Some((part / soda_demand, firm / soda_demand)))
}

#[allow(dead_code)]
pub(crate) fn soda_link(
    data: &SaveData,
    region: u32,
    soda_demand: f64,
) -> Result<Option<(f64, f64)>, EconomyError> {
    let Some((share, firm)) = glass_soda_terms(data, region, soda_demand)? else {
        return Ok(None);
    };
    Ok(Some((1.0 - share, firm)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_and_lime_clear_at_their_reference_prices() {
        for (ware, p0, d0, low) in [
            (Ware::Glass, 20.0, 1.60, 0.65),
            (Ware::Lime, 0.65, 10.0, 0.70),
        ] {
            let s = WareSettings::bundled(ware).unwrap();
            assert_eq!(s.reference_price_per_kg, p0);
            assert_eq!(s.kg_per_person_year, d0);
            assert_eq!(s.capacity_ratio(), 2.0);
            let c = s.curve();
            // GLMKT1a 1: S(P0) = D0, the incumbents half running.
            assert_eq!(c.price(0.0), 1.0);
            assert_eq!(c.utilization(1.0), 0.5);
            assert!(c.incumbent_supply(low - 1e-9) == 0.0);
            let mut previous = 1.0;
            for i in 1..200 {
                let x = c.price(f64::from(i) * 0.02);
                assert!(x <= previous);
                previous = x;
            }
        }
    }

    #[test]
    fn the_glass_grade_is_the_product_of_its_parts() {
        let g = WareSettings::bundled(Ware::Glass).unwrap().grade.unwrap();
        assert_eq!(g.coefficient("colorless/none/none").unwrap(), 1.0);
        assert!((g.coefficient("pale_green/few/many").unwrap() - 0.9 * 0.85 * 0.5).abs() < 1e-12);
        assert!(g.coefficient("purple/none/none").is_err());
        assert!(g.coefficient("colorless/none").is_err());
        let pool: BTreeMap<String, f64> = [
            ("colorless/none/none".to_string(), 3.0),
            ("dark_green/many/many".to_string(), 1.0),
        ]
        .into_iter()
        .collect();
        let expected = (3.0 * 1.0 + 0.5 * 0.5 * 0.5) / 4.0;
        assert!((g.pool_coefficient(&pool).unwrap() - expected).abs() < 1e-12);
        let code = GlassGrade::from_code("green/few/none").unwrap();
        assert_eq!(code.code(), "green/few/none");
        // The lime has neither grades nor the soda-ash link.
        let lime = WareSettings::bundled(Ware::Lime).unwrap();
        assert!(lime.grade.is_none() && lime.soda_ash_kg_per_person_year.is_none());
    }
}
