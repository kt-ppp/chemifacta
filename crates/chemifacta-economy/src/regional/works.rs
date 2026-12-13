//! MET1d-1 (docs/design/met1d-iron-industry.md decisions 1, 2 and 6;
//! docs/process/MET1d-1.md): the works that turn forests and coal into the
//! fuels of ironmaking. A **logging camp** cuts dry wood from the forest of
//! one terrain cell (MET1b-2 forests) and puts it in the regional warehouse
//! as a composition-preserving lot of the cell's wood (USGS SIR 2004-5292). A
//! **charcoal kiln** takes wood from the warehouse, burns a share of it for
//! its heat [provisional] and carbonizes the rest by the USGS wood branch
//! (the laboratory yields used as they are [simplification]). A **coke
//! oven** battery takes warehouse coal whose analysis is a B510 pilot coal
//! and carbonizes it by the 900 C pilot branch (the pilot yields used as they
//! are [simplification]); its gas heats the ovens (USBM 1975 underfiring)
//! and the rest is burned [coordinator's decision Q4]. Byproducts (tar,
//! ammonia liquor) stay in the warehouse until the player disposes of them.
//!
//! Works follow the OPS1 rules of the mines (upkeep every day, wages while
//! working or reassembling, pause, resume after the crew is reassembled). The
//! values are in data/economy/works.toml [provisional].
//!
//! Accounts. The products are lots (element amounts and unresolved ash), so
//! the works keep an element account of their own: what entered (wood cut,
//! coal taken from the warehouse, air) equals what is held (the warehouse
//! lots), released as lots (wood volatiles, the unrecovered loss of the coke
//! test, ash, disposed tar: recorded with their composition, place and days,
//! but not taken by the environment's dispersion and deposition models
//! [simplification, decision Q5]) and emitted into the environment (the
//! definite chemicals: combustion gases, disposed ammonia liquor). The
//! regional mass account counts the works' emissions into the environment as
//! a boundary input (their mass came from the forest and from lots that had
//! already left the regional account as issued lots).
use super::{
    Chemical, LedgerCategory, OperationSettings, Phase, Position, RegionalError, RegionalIndustry,
    Result, Stock, bundled_costs, charge_value, ensure, error,
    haul::{self, Haul, HeldAt},
    kg_stock, mass, merge,
    mine::MineYard,
};
use chemifacta_core::{
    element::ElementTable,
    formula::Formula,
    metallurgy::{
        blast_furnace::{self, Operation},
        carbonization::{self, AIR_OXYGEN_FRACTION, PilotEntry},
        lot::{Component, Lot, WOOD_ASH_RECORD, WoodAnalysis},
        retort::{Carbonization, RetortSettings, SAMPLE_TOLERANCE},
        slag::Liquidus,
        thermo::{Species, Thermochemistry},
    },
};
use chemifacta_world::{Cell, Grams, Region};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Mutex, OnceLock},
};

pub mod ammonia;
pub mod cellulose;
pub mod chlor_alkali;
pub mod delivery;
pub mod explosives;
mod kilns;
pub mod nitric;
pub mod power_house;
pub mod refining;
pub mod soap;
pub use ammonia::{
    AirSeparationRecord, AmmoniaLimit, AmmoniaMakeup, AmmoniaRecord, AmmoniaSettings,
    AmmoniaWorksInput, AmmoniaWorksState, CoalGasRecord, CokeOvenGasRecord, CompressorDrive,
    HydrogenSource, NitrogenSource,
};
pub(in crate::regional) use ammonia::{CokeGasPool, CokeGasSupply, OwnAmmonia};
pub use cellulose::{
    CUSO4_REAGENT, CelluloseLimit, CelluloseLocationSettings, CelluloseMerchantSettings,
    CelluloseRecord, CelluloseWorksSettings, Cs2Plant, Cs2SafetySettings, Cs2WorksInput,
    Cs2WorksState, CuprammoniumPlant, CuprammoniumState, GLUCOSE_REAGENT, NA2S_REAGENT,
    PulpMillPlant, PulpMillState, ViscosePlant, ViscoseState, ZNSO4_REAGENT,
};
pub use chlor_alkali::{
    CAUSTIC_SODA_MATERIAL, CausticFinish, CellHousePlan, CellLimit, ChlorAlkaliInput,
    ChlorAlkaliRecord, ChlorAlkaliSettings, ChlorAlkaliState, PanSplit, cell_house_plan, pan_split,
};
pub use explosives::{
    AccidentCause, BLACK_POWDER_ITEM, BLACK_POWDER_RECORD, DYNAMITE_ITEM, DYNAMITE_RECORD,
    DamageLevel, ExplosiveChoice, ExplosiveKind, ExplosiveOrder, ExplosivesSettings,
    IncidentAdvice, IncidentKind, IncidentRecord, MagazineInput, MagazineSize, MagazineState,
};
pub use kilns::{free_lime_share, grade_code};
pub use nitric::{
    NitreOrder, NitricLimit, NitricRecord, NitricSettings, NitricWorksInput, NitricWorksState,
};
pub use power_house::{
    PowerHouseInput, PowerHouseState, PowerLimit, PowerRecord, WaterWheelSite, power_house_silver,
    water_wheel_site,
};
pub use refining::{
    CRUDE_ITEMS, CrudeSource, Cut, PetroleumWorksSettings, PlantSizeSettings, RefineryInput,
    RefineryLimit, RefineryRecord, RefineryState, RetortWorksLimit, ShaleRetortInput,
    ShaleRetortRecord, ShaleRetortState, crude_item, crude_item_parts,
};
mod adv1;
mod ferm;
mod input_prices;
pub use input_prices::{DAYS_PER_YEAR as MERCHANT_YEAR_DAYS, MerchantYear, WorksInputPrices};
mod ferm2;
mod resin;
mod resin_own;
pub use ferm::{
    AdvMake, AluminaSetting, AnodeSetting, FermLimit, FermPlant, FermRecord, FermState,
    FermWorksSettings, FluorideSetting, LeakSafety, PreMethod, ferm_crew,
};
pub use resin::{
    PhenolicSetting, ResinLimit, ResinMerchantSettings, ResinPlant, ResinRecord, ResinState,
    ResinWorksSettings, resin_crew,
};
mod rubber;
pub use rubber::{
    RubberInputsSettings, RubberLimit, RubberRecord, RubberState, RubberWorksSettings, rubber_unit,
};
mod dyestuff;
pub use dyestuff::{
    AlizarinRecord, DyestuffLimit, DyestuffWorksSettings, MerchantChemicalPrices,
    TAR_PRODUCT_BYPRODUCTS, TarDistilleryRecord, TarReference, tar_reference,
};
mod ammonium_sulfate;
pub use ammonium_sulfate::{
    AmmoniaFeed, AmmoniumSulfateInput, AmmoniumSulfateRecord, AmmoniumSulfateState,
    AmmoniumSulfateWorksSettings, CokeScrubberSettings, HclAbsorberConfig, grams_in_feed,
    liquor_equivalent_grams,
};
mod copper_refinery;
mod copper_smelter;
mod lead_blast;
mod lead_reverberatory;
mod leaks;
mod mercury_works;
mod nuc1;
mod silver_parkes;
mod silver_patio;
mod silver_refinery;
mod superphosphate;
mod tin_works;
mod wet_copper;
mod zinc_smelter;
pub use copper_refinery::{
    ElectrolyticLimit, ElectrolyticRecord, ElectrolyticReference, ElectrolyticRefinerySettings,
    ElectrolyticState, FireRefineryRecord, FireRefinerySettings, electrolytic_reference,
};
pub use copper_smelter::{
    CopperReference, CopperSmelterRecord, CopperSmelterSettings, CopperSmelterState, GasFate,
    GasRoute, RoastAir, copper_reference,
};
pub use lead_blast::{FluxRatios, IronFlux, LeadBlastRecord, LeadBlastState, LeadSlagCheck};
pub use lead_reverberatory::{
    LeadReverberatoryRecord, LeadReverberatorySettings, LeadReverberatoryState,
};
pub use leaks::{
    ChlorosilaneLeakEvent, HfLeak, LeakSafeguard, LeakSettings, chlorosilane_leak_roll,
    fluoride_leak_roll,
};
pub use mercury_works::{MercuryRecord, MercurySettings, MercuryWorksState};
pub use nuc1::{
    Nuc1Safety, Nuc1Settings, NucAccident, NucContamination, NucRecord, NucSafeguard, NucSafety,
    NucStaffing, NucStation, NucWorksState, ORE_MONAZITE, ORE_URANINITE, RadioactiveSite,
    nuc_accident_rolls, product_item,
};
pub use silver_parkes::{PARKES_ZINC_MAX, ParkesRecord, ParkesState};
pub use silver_patio::{
    SilverPatioInput, SilverPatioRecord, SilverPatioSettings, SilverPatioState, Torta,
};
pub use silver_refinery::{
    SilverLimit, SilverReference, SilverRefineryRecord, SilverRefinerySettings,
    SilverRefineryState, silver_refinery_reference,
};
pub use superphosphate::{
    SuperphosphateDenBatch, SuperphosphateInput, SuperphosphateRecord, SuperphosphateSettings,
    SuperphosphateState, feedstock_lot,
};
pub use tin_works::{
    BronzeFoundryRecord, BronzeFoundrySettings, TinSmelterRecord, TinSmelterSettings,
    TinplateRecord, TinplateWorksSettings,
};
pub use wet_copper::{
    WetCopperRecord, WetCopperReference, WetCopperSettings, WetCopperState, wet_copper_reference,
};
pub use zinc_smelter::{ZincSmelterRecord, ZincSmelterSettings, ZincSmelterState};

/// Works ids live apart from factory and mine ids (environmental releases
/// are keyed by id).
pub const WORKS_ID_BASE: u64 = 3_000_000_000;
/// Warehouse items of the works (keys of `works_store`), in screen order.
pub const WOOD: &str = "wood";
/// POLY1c-2.1: the wood of the logging camps by its kind (the item is named
/// by the forest sample the wood was cut from; `WOOD` stays the old, unsorted
/// item of the saves from before).
pub const WOOD_BROADLEAF: &str = "wood_broadleaf";
pub const WOOD_CONIFER: &str = "wood_conifer";
/// The warehouse's wood items, the old one last.
pub const WOOD_ITEMS: [&str; 3] = [WOOD_BROADLEAF, WOOD_CONIFER, WOOD];
/// Whether `item` is one of the wood items.
pub fn is_wood_item(item: &str) -> bool {
    WOOD_ITEMS.contains(&item)
}
pub const CHARCOAL: &str = "charcoal";
pub const COKE: &str = "coke";
pub const TAR: &str = "tar";
pub const LIQUOR: &str = "ammonia_liquor";
/// MET1d-2: the blast furnace's products.
pub const PIG_IRON: &str = "pig_iron";
/// MET2a-2: the copper oxide ore (atacamite) as the mine lots it is.
pub const ORE_ATACAMITE: &str = "material.atacamite_ore_lump";
/// MET3a-2: the galena ore as the mine lots it is, and the lead bullion the
/// lead reverberatory works makes (the warehouse's item).
pub const ORE_GALENA: &str = "material.galena_ore";
/// MET4: the zinc blende lots of a mine, the smelted zinc and the blue powder kept for the
/// next charge.
pub const ORE_SPHALERITE: &str = "material.zinc_blende_ore";
pub const ZINC: &str = "zinc";
pub const ZINC_BLUE_POWDER: &str = "zinc_blue_powder";
/// MET5: the tin ore and cinnabar lots of a mine; tin, the dross kept for the next charge (and
/// the bronze foundry's skimmings), gunmetal, tinplate, mercury and vermilion.
pub const ORE_CASSITERITE: &str = "material.tin_ore";
pub const ORE_CINNABAR: &str = "material.cinnabar_ore";
/// MET6: the silver ore of the patio works.
pub const ORE_SILVER: &str = chemifacta_core::metallurgy::amalgam::ORE_RECORD;
pub const TIN: &str = "tin";
pub const TIN_DROSS: &str = "tin_dross";
pub const BRONZE: &str = "bronze";
pub const TINPLATE: &str = "tinplate";
pub const QUICKSILVER: &str = "mercury";
pub const VERMILION: &str = "vermilion";
pub const LEAD_BULLION: &str = "lead_bullion";
/// MET3b-2: the silver refinery's products (the warehouse's items): silver bullion (silver, and
/// the gold of a slime), litharge, poor lead (the market's lead, with the silver left in it),
/// rich lead (kept when the works is set not to cupel), the cupel hearth's lead and the skimmings.
pub const SILVER_BULLION: &str = "silver_bullion";
pub const LITHARGE: &str = "litharge";
pub const POOR_LEAD: &str = "poor_lead";
pub const RICH_LEAD: &str = "rich_lead";
pub const CUPEL_HEARTH_LEAD: &str = "cupel_hearth_lead";
pub const LEAD_SKIMMINGS: &str = "lead_skimmings";
/// MET2b-3: the chalcopyrite ore as the mine lots it is (the dry copper
/// smelter's ore).
pub const ORE_CHALCOPYRITE: &str = "material.chalcopyrite_ore";
/// MET2a-2: the wet works' cement copper, the warehouse's item.
pub const CEMENT_COPPER: &str = "cement_copper";
pub const SLAG: &str = "slag";
/// CER1d: the glassworks' and lime kilns' products.
pub const GLASS: &str = "glass";
pub const QUICKLIME: &str = "quicklime";
/// GEO1d-5: the porcelain kiln's ware.
pub const PORCELAIN: &str = "porcelain";
/// FAT1d: the soap works' feeds, product, and solid mud/scum residue.
pub const SOAP: &str = "soap";
pub const TALLOW: &str = "tallow";
pub const COCONUT_OIL: &str = "coconut_oil";
pub const MUD_SCUM: &str = "mud_scum";
/// ACID2d-1: phosphate rock, bone ash and cured superphosphate fertilizer.
pub const PHOSPHATE_ROCK: &str = "phosphate_rock";
pub const BONE_ASH: &str = "bone_ash";
pub const SUPERPHOSPHATE: &str = "superphosphate";
/// ACID2d-2: recovered hydrochloric acid and crystalline ammonium sulfate.
pub const HYDROCHLORIC_ACID: &str = "hydrochloric_acid";
pub const AMMONIUM_SULFATE: &str = "ammonium_sulfate";
/// ELEC2d: the salt electrolysis works' products and the chamber's slaked
/// lime.
pub const CAUSTIC_LIQUOR: &str = "caustic_liquor";
pub const CAUSTIC_SODA: &str = "caustic_soda";
pub const BLEACHING_POWDER: &str = "bleaching_powder";
pub const SLAKED_LIME_ITEM: &str = "slaked_lime";
/// FAT1e: the crude glycerin a soap works recovers.
pub const GLYCERIN: &str = "crude_glycerin";
/// HP1d: the ammonia works' product (「液体アンモニア」).
pub const LIQUID_AMMONIA: &str = "liquid_ammonia";
/// HP1f-2.1: the cryogenic air-separation / coke-oven gas ammonia works'
/// by-products (「酸素」「エチレン留分」).
pub const OXYGEN: &str = "oxygen";
pub const ETHYLENE_FRACTION: &str = "ethylene_fraction";
/// HP1e-2: the soda nitre bought for the nitric acid works (「硝石」), its
/// acid (「硝酸」), the retort's cake (「硝石かす」) and the soda tower's
/// liquor (「亜硝酸と硝酸の塩の液」).
pub const NITRE: &str = "nitre";
pub const NITRIC_ACID: &str = "nitric_acid";
pub const NITRE_CAKE: &str = "nitre_cake";
pub const NITRITE_LIQUOR: &str = "nitrite_liquor";
/// PET1d: 「灯油」「パラフィン蝋」「ナフサ」「重油」「釜のコークス」
/// 「乾留の粗油」 and the superphosphate works' 「硫酸（酸の泥から）」.
pub const LAMP_OIL: &str = "lamp_oil";
pub const PARAFFIN_WAX: &str = "paraffin_wax";
pub const NAPHTHA: &str = "naphtha";
pub const HEAVY_OIL: &str = "heavy_oil";
pub const PETROLEUM_COKE: &str = "petroleum_coke";
pub const SHALE_CRUDE: &str = "retort_crude_oil";
pub const SLUDGE_ACID: &str = "sludge_acid";
/// PET1d.1: 「基準外の灯油」, kept apart from the lamp oil and burned by the
/// refineries before coal.
pub const OFF_SPEC_LAMP_OIL: &str = "off_spec_lamp_oil";
/// ORG1f: the tar distillery's products and the alizarin works' paste.
pub const CRUDE_ANTHRACENE: &str = "crude_anthracene";
pub const ANTHRACENE_MOTHER_LIQUOR: &str = "anthracene_mother_liquor";
pub const TAR_LIGHT_OIL: &str = "tar_light_oil";
pub const TAR_MIDDLE_OIL: &str = "tar_middle_oil";
pub const TAR_HEAVY_OIL: &str = "tar_heavy_oil";
pub const PITCH: &str = "pitch";
pub const ALIZARIN_PASTE: &str = "alizarin_paste";
/// POLY1e: 「生ゴム（洗う前）」「ゴム製品」「エボナイト」.
pub const CRUDE_RUBBER: &str = "crude_rubber";
pub const RUBBER_GOODS: &str = "rubber_goods";
pub const EBONITE: &str = "ebonite";
/// POLY1c-2: the resin chain's items: 「メタノール（木精）」「酢酸」「木タール」
/// 「ホルマリン」「フェノール」「熱硬化性樹脂」「脱脂乳」「カゼイン樹脂」.
pub const METHANOL: &str = "methanol";
pub const ACETIC_ACID: &str = "acetic_acid";
pub const WOOD_TAR: &str = "wood_tar";
pub const FORMALIN: &str = "formalin";
pub const PHENOL: &str = "phenol";
pub const PHENOLIC_RESIN: &str = "phenolic_resin";
pub const SKIM_MILK: &str = "skim_milk";
pub const CASEIN_PLASTIC: &str = "casein_plastic";
/// ACID2e: 「黒色火薬」「ダイナマイト」.
pub const BLACK_POWDER: &str = "black_powder";
pub const DYNAMITE: &str = "dynamite";
/// FERM1-2: the crops bought from the region's farms 「穂実」「甘根」「丸芋」,
/// what the pre-treatment works make (malt, dried starch, sugar syrup) and the
/// distillery's spirit and pressed yeast. The acetic acid of the vinegar works
/// joins `ACETIC_ACID`.
pub const CROP_GRAIN: &str = "ferm_grain";
pub const CROP_ROOT: &str = "ferm_sugar_root";
pub const CROP_TUBER: &str = "ferm_tuber";
pub const MALT: &str = "malt";
pub const DRIED_STARCH: &str = "dried_starch";
pub const SUGAR_SYRUP: &str = "sugar_syrup";
pub const ETHANOL: &str = "ethanol";
pub const PRESSED_YEAST: &str = "pressed_yeast";
/// POLY1d-2: the regenerated cellulose chain's items: 「未漂白パルプ」「溶解パルプ」
/// 「二硫化炭素」「再生セルロースの繊維」「セロハン」.
pub const UNBLEACHED_PULP: &str = "unbleached_pulp";
pub const DISSOLVING_PULP: &str = "dissolving_pulp";
pub const CARBON_DISULFIDE: &str = "carbon_disulfide";
pub const RAYON_FIBER: &str = "rayon_fiber";
pub const CELLOPHANE: &str = "cellophane";
/// ELEC3d: the copper refineries' items. 「粗銅」 (blister, bought from the merchants),
/// 「陽極銅」 (fire-refined, cast in anode plates), 「精製銅」 (the cathode copper), 「陽極の泥」,
/// 「胆礬」, 「ニッケル礬」.
pub const BLISTER_COPPER: &str = "blister_copper";
pub const ANODE_COPPER: &str = "anode_copper";
pub const REFINED_COPPER: &str = "refined_copper";
pub const ANODE_SLIME: &str = "anode_slime";
pub const BLUESTONE: &str = "bluestone";
pub const NICKEL_VITRIOL: &str = "nickel_vitriol";
/// FERM2-3: what the pharmaceutical, solvent and sugar works make, and the
/// bone-black the refinery keeps in the warehouse.
pub const SALICYLIC_ACID: &str = "salicylic_acid";
pub const ASPIRIN: &str = "aspirin";
pub const ACETANILIDE: &str = "acetanilide";
pub const ETHER: &str = "ether";
pub const CHLOROFORM: &str = "chloroform";
pub const GRANULATED_SUGAR: &str = "granulated_sugar";
pub const BONE_CHAR: &str = "bone_char";
/// ADV1e: what the accumulator, photographic paper, electric-furnace and
/// chlorosilane works make (the codes of `chemifacta_core::adv1_works`).
pub const ACCUMULATOR: &str = chemifacta_core::adv1_works::ACCUMULATOR;
pub const PHOTO_PAPER: &str = chemifacta_core::adv1_works::PHOTO_PAPER;
pub const SILICON_METAL: &str = chemifacta_core::adv1_works::SILICON_METAL;
pub const SILICON_CARBIDE: &str = chemifacta_core::adv1_works::SILICON_CARBIDE;
pub const CHLOROSILANE: &str = chemifacta_core::adv1_works::CHLOROSILANE;
/// NUC1d-2: what the uranium works, the monazite works and the radium room make
/// (uranium yellow, a colourant raw material; thorium nitrate solution, for gas
/// mantles; a rare-earth oxalate; a radium-barium chloride concentrate, a
/// luminous-paint raw material), and the radioactive stores.
pub const URANIUM_YELLOW: &str = "uranium_yellow";
pub const THORIUM_NITRATE: &str = "thorium_nitrate";
pub const RARE_EARTH_OXALATE: &str = "rare_earth_oxalate";
pub const RADIUM_CHLORIDE: &str = "radium_chloride";
pub const RADIOACTIVE_RESIDUE: &str = "radioactive_residue";
pub const RADIOACTIVE_LIQUOR: &str = "radioactive_liquor";
/// ELEC4-3: the aluminium ingot of the aluminium works.
pub const ALUMINIUM: &str = chemifacta_core::electro::aluminium::works::ALUMINIUM;
/// ELEC4-4: the alumina of the Bayer works (the potline takes it before the merchants').
pub const ALUMINA: &str = chemifacta_core::bayer::works::ALUMINA_ITEM;
/// ELEC4-5: the anodes and fluorides of the new works (the potline takes them before the
/// merchants').
pub const CARBON_ANODE: &str = chemifacta_core::anode::works::ANODE_ITEM;
pub const CRYOLITE: &str = chemifacta_core::fluoride::works::CRYOLITE_ITEM;
pub const ALUMINIUM_FLUORIDE: &str = chemifacta_core::fluoride::works::ALUMINIUM_FLUORIDE_ITEM;
/// FERM3: the hide pieces, bones and meat the works buy, and what the glue and
/// preserving works make.
pub const HIDE_PIECES: &str = "hide_pieces";
pub const ANIMAL_BONE: &str = "animal_bone";
pub const ANIMAL_MEAT: &str = "animal_meat";
pub const ANIMAL_GLUE: &str = "animal_glue";
pub const EDIBLE_GELATIN: &str = "edible_gelatin";
pub const PRESERVED_FOOD: &str = "preserved_food";
/// FIX7: the calcium phosphate a glue works throws down from the liquor that
/// softened its bones, sold as a fertilizer [source: Thorpe, Dictionary of
/// Applied Chemistry II, 1912, p. 542: prepared incidentally to the making of
/// gelatin from bones; Molinari 1913: 6-7 % hydrochloric acid, then lime].
pub const PRECIPITATED_PHOSPHATE: &str = "precipitated_phosphate";
pub const ITEMS: [&str; 126] = [
    WOOD,
    WOOD_BROADLEAF,
    WOOD_CONIFER,
    CHARCOAL,
    COKE,
    TAR,
    LIQUOR,
    PIG_IRON,
    CEMENT_COPPER,
    LEAD_BULLION,
    SLAG,
    GLASS,
    QUICKLIME,
    SOAP,
    TALLOW,
    COCONUT_OIL,
    MUD_SCUM,
    PHOSPHATE_ROCK,
    BONE_ASH,
    SUPERPHOSPHATE,
    HYDROCHLORIC_ACID,
    AMMONIUM_SULFATE,
    CAUSTIC_LIQUOR,
    CAUSTIC_SODA,
    BLEACHING_POWDER,
    SLAKED_LIME_ITEM,
    GLYCERIN,
    LIQUID_AMMONIA,
    NITRE,
    NITRIC_ACID,
    NITRE_CAKE,
    NITRITE_LIQUOR,
    LAMP_OIL,
    PARAFFIN_WAX,
    NAPHTHA,
    HEAVY_OIL,
    PETROLEUM_COKE,
    SHALE_CRUDE,
    SLUDGE_ACID,
    OFF_SPEC_LAMP_OIL,
    CRUDE_ANTHRACENE,
    ANTHRACENE_MOTHER_LIQUOR,
    TAR_LIGHT_OIL,
    TAR_MIDDLE_OIL,
    TAR_HEAVY_OIL,
    PITCH,
    ALIZARIN_PASTE,
    CRUDE_RUBBER,
    RUBBER_GOODS,
    EBONITE,
    BLACK_POWDER,
    DYNAMITE,
    METHANOL,
    ACETIC_ACID,
    WOOD_TAR,
    FORMALIN,
    PHENOL,
    PHENOLIC_RESIN,
    SKIM_MILK,
    CASEIN_PLASTIC,
    OXYGEN,
    ETHYLENE_FRACTION,
    CROP_GRAIN,
    CROP_ROOT,
    CROP_TUBER,
    MALT,
    DRIED_STARCH,
    SUGAR_SYRUP,
    ETHANOL,
    PRESSED_YEAST,
    SALICYLIC_ACID,
    ASPIRIN,
    ACETANILIDE,
    ETHER,
    CHLOROFORM,
    GRANULATED_SUGAR,
    BONE_CHAR,
    ACCUMULATOR,
    PHOTO_PAPER,
    SILICON_METAL,
    SILICON_CARBIDE,
    CHLOROSILANE,
    UNBLEACHED_PULP,
    DISSOLVING_PULP,
    CARBON_DISULFIDE,
    RAYON_FIBER,
    CELLOPHANE,
    BLISTER_COPPER,
    ANODE_COPPER,
    REFINED_COPPER,
    ANODE_SLIME,
    BLUESTONE,
    NICKEL_VITRIOL,
    SILVER_BULLION,
    LITHARGE,
    POOR_LEAD,
    RICH_LEAD,
    CUPEL_HEARTH_LEAD,
    LEAD_SKIMMINGS,
    URANIUM_YELLOW,
    THORIUM_NITRATE,
    RARE_EARTH_OXALATE,
    RADIUM_CHLORIDE,
    RADIOACTIVE_RESIDUE,
    RADIOACTIVE_LIQUOR,
    ALUMINIUM,
    ALUMINA,
    CARBON_ANODE,
    CRYOLITE,
    ALUMINIUM_FLUORIDE,
    HIDE_PIECES,
    ANIMAL_BONE,
    ANIMAL_MEAT,
    ANIMAL_GLUE,
    EDIBLE_GELATIN,
    PRESERVED_FOOD,
    PRECIPITATED_PHOSPHATE,
    // MET4.
    ZINC,
    ZINC_BLUE_POWDER,
    TIN,
    TIN_DROSS,
    BRONZE,
    TINPLATE,
    QUICKSILVER,
    VERMILION,
    PORCELAIN,
];
/// The wood item a lot of wood is kept as: by the forest sample it was cut
/// from (the unsorted one when it does not say).
pub fn wood_item_of(lot: &Lot) -> &'static str {
    match lot.wood_analysis.as_ref().map(|a| a.sample.as_str()) {
        Some(chemifacta_core::resin::works::BROADLEAF_FOREST_SAMPLE) => WOOD_BROADLEAF,
        Some(chemifacta_core::resin::works::CONIFER_FOREST_SAMPLE) => WOOD_CONIFER,
        _ => WOOD,
    }
}
/// Whether `item` is a warehouse item: one of `ITEMS`, or crude brought from
/// another region (`CRUDE_ITEMS`).
pub fn is_item(item: &str) -> bool {
    ITEMS.contains(&item) || crude_item_parts(item).is_some()
}
/// GEO1d-5: the pegmatite ore lots (the feldspar of the porcelain body).
pub const PEGMATITE_MATERIAL: &str = "material.pegmatite_ore";
/// CER1d: the sand lots the glassworks take from the warehouse.
pub const SAND_MATERIAL: &str = "material.river_sand";
/// Ore and limestone lots the blast furnace takes from the warehouse.
pub const ORE_MATERIAL: &str = "material.hematite_ore";
pub const LIMESTONE_MATERIAL: &str = "material.limestone_ore";
/// 298.15 K: the first printed USGS row; colder air is taken at it
/// [simplification, decision Q4].
const COLD_BLAST_K: f64 = 298.15;
/// Items the research/analysis bench may take from the warehouse.
pub const BENCH_ITEMS: [&str; 11] = [
    WOOD,
    WOOD_BROADLEAF,
    WOOD_CONIFER,
    CHARCOAL,
    COKE,
    LIQUOR,
    PHOSPHATE_ROCK,
    BONE_ASH,
    SUPERPHOSPHATE,
    HYDROCHLORIC_ACID,
    AMMONIUM_SULFATE,
];
/// The byproducts the player disposes of (「副産物を処分する」); ORG1f adds the
/// tar distillery's oils and pitch, dumped on the land as the tar is.
pub const BYPRODUCTS: [&str; 7] = [
    TAR,
    LIQUOR,
    ANTHRACENE_MOTHER_LIQUOR,
    TAR_LIGHT_OIL,
    TAR_MIDDLE_OIL,
    TAR_HEAVY_OIL,
    PITCH,
];
/// Ideal-gas molar volume at 0 C and 1 atm, m3/mol (R x 273.15 K /
/// 101,325 Pa), for the gas line of the coke ovens.
pub const MOLAR_VOLUME_M3: f64 = carbonization::MOLAR_GAS_CONSTANT * 273.15 / 101_325.0;
/// 1 Btu/lb (International Table) in J/kg.
const BTU_PER_LB_J_PER_KG: f64 = 2326.0;
/// Ambient pressure of the kilns and ovens.
const AMBIENT_PA: f64 = 101_325.0;
/// Relative tolerance of the element account (f64 lots; the emitted
/// chemicals are counted from their integer micrograms).
const ACCOUNT_TOLERANCE: f64 = 1e-9;

/// Element amounts, mol, by symbol.
type ElementMol = BTreeMap<String, f64>;
/// A warehouse lot of whole ore (MET1c), a seam lot (MET1d) or a lot
/// received from another region (MET1d-3).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum LotKey {
    Mine(u64),
    Seam(u64, String),
    Received(String),
}
impl LotKey {
    /// The key as the screen and the shipments name it: `mine:<id>`,
    /// `mine:<id>:<seam>` or `received:<key>`.
    pub fn code(&self) -> String {
        match self {
            Self::Mine(id) => format!("mine:{id}"),
            Self::Seam(id, seam) => format!("mine:{id}:{seam}"),
            Self::Received(k) => format!("received:{k}"),
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        if let Some(k) = code.strip_prefix("received:") {
            return Some(Self::Received(k.to_owned()));
        }
        let rest = code.strip_prefix("mine:")?;
        match rest.split_once(':') {
            Some((id, seam)) => Some(Self::Seam(id.parse().ok()?, seam.to_owned())),
            None => Some(Self::Mine(rest.parse().ok()?)),
        }
    }
}

/// PET1e: the warehouse's one heavy oil is stored under the name it began
/// with. The refinery's still residue, heavy distillate and pressed oil are
/// records of the same ware; their elements are added by mass.
fn as_held(mut lot: Lot, held: &Lot) -> Lot {
    let named = std::mem::replace(&mut lot.material, held.material.clone());
    for component in &mut lot.components {
        if let Component::Matrix { record, .. } = component
            && *record == named
        {
            record.clone_from(&held.material);
        }
    }
    lot
}

fn thermo() -> Result<&'static Thermochemistry> {
    static TABLE: OnceLock<std::result::Result<Thermochemistry, String>> = OnceLock::new();
    TABLE
        .get_or_init(|| Thermochemistry::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

fn elements() -> Result<&'static ElementTable> {
    static TABLE: OnceLock<std::result::Result<ElementTable, String>> = OnceLock::new();
    TABLE
        .get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorksSettings {
    pub schema_version: u32,
    pub classification: String,
    pub source: String,
    pub limitations: String,
    /// Largest daily rate of any works, g (a game limit, as the mines').
    pub max_grams_per_day: u64,
    pub upkeep_per_mille_per_year: u64,
    pub logging_camp: KindSettings,
    /// FOR1: the move of a logging camp to the next forest.
    pub camp_move: CampMoveSettings,
    pub charcoal_kiln: KindSettings,
    pub coke_ovens: KindSettings,
    pub kiln: KilnSettings,
    pub ovens: OvenSettings,
    /// MET1d-2.
    pub blast_furnace: KindSettings,
    pub furnace: FurnaceSettings,
    /// CER1d.
    pub glassworks: KindSettings,
    pub lime_kiln: KindSettings,
    pub glass: GlassworksSettings,
    /// GEO1d-5.
    pub porcelain_kiln: KindSettings,
    pub porcelain: PorcelainKilnSettings,
    /// ACID2d-1.
    pub superphosphate_works: KindSettings,
    pub superphosphate: SuperphosphateSettings,
    /// MET2a-2.
    pub wet_copper_works: KindSettings,
    pub wet_copper: WetCopperSettings,
    /// ELEC3d.
    pub fire_refinery_works: KindSettings,
    pub fire_refinery: FireRefinerySettings,
    pub electrolytic_refinery_works: KindSettings,
    pub electrolytic_refinery: ElectrolyticRefinerySettings,
    /// MET3a-2.
    pub lead_reverberatory_works: KindSettings,
    pub lead_reverberatory: LeadReverberatorySettings,
    /// MET4: the zinc smelter.
    pub zinc_smelter_works: KindSettings,
    pub zinc_smelter: ZincSmelterSettings,
    /// MET5: the tin smelter, the bronze foundry, the tinplate works and the mercury works.
    pub tin_smelter_works: KindSettings,
    pub tin_smelter: TinSmelterSettings,
    pub bronze_foundry_works: KindSettings,
    pub bronze_foundry: BronzeFoundrySettings,
    pub tinplate_works: KindSettings,
    pub tinplate: TinplateWorksSettings,
    pub mercury_works: KindSettings,
    pub mercury: MercurySettings,
    /// MET6: the silver patio works.
    pub silver_patio_works: KindSettings,
    pub silver_patio: SilverPatioSettings,
    pub lead_blast_furnace_works: KindSettings,
    /// NUC1d-2.
    pub uranium_works: KindSettings,
    pub monazite_works: KindSettings,
    pub radium_room: KindSettings,
    pub nuc1: Nuc1Settings,
    /// MET2b-3.
    pub copper_smelter_works: KindSettings,
    pub copper_smelter: CopperSmelterSettings,
    /// MET3b-2.
    pub silver_refinery_works: KindSettings,
    pub silver_refinery: SilverRefinerySettings,
    /// ACID2d-2.
    pub coke_scrubber: CokeScrubberSettings,
    pub ammonium_sulfate_works: KindSettings,
    pub ammonium_sulfate: AmmoniumSulfateWorksSettings,
    pub hcl_absorber: HclAbsorberConfig,
    /// FAT1d.
    pub soap_works: KindSettings,
    /// FAT1e.
    pub glycerin_recovery: GlycerinRecoveryConfig,
}
/// FAT1e: the glycerin recovery added to a soap works.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlycerinRecoveryConfig {
    /// Construction per t of fat the works takes a day.
    pub plant_silver_per_t_per_day: u64,
}
/// GEO1d-5: the porcelain kiln's form limit and the kaolin the merchants bring.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PorcelainKilnSettings {
    /// The most of one body part per tonne of body the form accepts, kg.
    pub max_part_kg_per_t: u32,
}
/// GEO1d-5: the merchants' kaolin, silver per kg (the ledger's price in
/// data/economy/ceramic-raw-markets.toml [provisional]).
pub fn kaolin_silver_per_kg() -> Result<f64> {
    static P: std::sync::OnceLock<std::result::Result<f64, String>> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let v: toml::Value = toml::from_str(include_str!(
            "../../../../data/economy/ceramic-raw-markets.toml"
        ))
        .map_err(|e| e.to_string())?;
        v.get("kaolin")
            .and_then(|k| k.get("reference_price_per_kg"))
            .and_then(toml::Value::as_float)
            .filter(|p| p.is_finite() && *p > 0.0)
            .ok_or_else(|| "kaolin price".to_owned())
    })
    .clone()
    .map_err(error)
}
/// CER1d: the glassworks' form limits and the regenerative retrofit.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlassworksSettings {
    /// Construction of a regenerative furnace in place of the crucible
    /// furnace, per tonne of batch a day.
    pub regenerative_plant_silver_per_t_per_day: u64,
    /// The most of one batch part per tonne of batch the form accepts, kg.
    pub max_part_kg_per_t: u32,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FurnaceSettings {
    /// Construction of a hot-blast stove per tonne of ore a day.
    pub stove_plant_silver_per_t_per_day: u64,
    /// Limestone per tonne of ore the form accepts, kg.
    pub max_limestone_kg_per_t: u32,
    /// Blast temperatures a stove can be set to, C.
    pub min_hot_blast_c: u32,
    /// The blast temperature a stove starts at (also after a retrofit), C.
    pub default_hot_blast_c: u32,
    /// Share of the day's charge when the slag is outside its window.
    pub stiff_slag_charge_share: f64,
}
/// FOR1: how a logging camp moves on (`[camp_move]` of works.toml).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampMoveSettings {
    /// Reach from the place the camp was built at, m.
    pub radius_m: u32,
    /// Days of moving (no wood is cut; the crew is paid).
    pub days: u64,
    /// Cost of a move, per mille of the camp's construction cost.
    pub cost_per_mille: u64,
}
/// FOR1: a logging camp's moving setting. Camps of saves from before FOR1
/// have none and stay where they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampState {
    /// 「伐り尽くしたら、近くの森へ移る」
    pub auto_move: bool,
    /// Where the camp was built (or where the setting was first turned on);
    /// the reach is measured from here, so a camp cannot walk away.
    pub home: Position,
    /// The last move.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moved: Option<CampMove>,
}
/// FOR1: one move of a logging camp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampMove {
    /// The day the camp left (the first day of moving).
    pub day: u64,
    /// The first day of cutting at the new place.
    pub ready_day: u64,
    /// From the old place to the new one, m.
    pub distance_m: u64,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KindSettings {
    /// Tonnes of the works' input one person handles a day (dry wood cut,
    /// wood burned in the kilns, coal charged to the ovens).
    pub t_per_person_day: f64,
    /// Construction per tonne of input a day.
    pub plant_silver_per_t_per_day: u64,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KilnSettings {
    /// Share of the dry wood burned in the kiln for its heat.
    pub fuel_wood_fraction: f64,
    /// The laboratory program the USGS yields belong to (preheated
    /// furnace, one hour) and its reference charge, kg.
    pub heating_rate_k_per_min: f64,
    pub hold_minutes: f64,
    pub reference_charge_kg: f64,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OvenSettings {
    /// Heat of the oven firing per tonne of coke, GJ (gross).
    pub underfiring_gj_per_t_coke: f64,
    /// The B510 pilot program (900 C, 6-10 h) and reference charge, kg.
    pub heating_rate_k_per_min: f64,
    pub hold_minutes: f64,
    pub reference_charge_kg: f64,
}
impl WorksSettings {
    pub fn from_toml(text: &str) -> Result<Self> {
        let settings: Self = toml::from_str(text).map_err(error)?;
        settings.validate()?;
        Ok(settings)
    }
    pub fn bundled() -> Result<&'static Self> {
        static SETTINGS: OnceLock<std::result::Result<WorksSettings, String>> = OnceLock::new();
        SETTINGS
            .get_or_init(|| {
                Self::from_toml(include_str!("../../../../data/economy/works.toml"))
                    .map_err(|e| e.to_string())
            })
            .as_ref()
            .map_err(|e| error(e.clone()))
    }
    pub fn validate(&self) -> Result<()> {
        let positive = |x: f64| x.is_finite() && x > 0.0;
        self.wet_copper.validate()?;
        self.lead_reverberatory.validate()?;
        self.zinc_smelter.validate()?;
        self.tin_smelter.validate()?;
        self.bronze_foundry.validate()?;
        self.tinplate.validate()?;
        self.mercury.validate()?;
        self.silver_patio.validate()?;
        ensure(
            positive(self.silver_patio_works.t_per_person_day),
            "invalid silver patio works crew",
        )?;
        self.nuc1.validate()?;
        self.copper_smelter.validate()?;
        self.silver_refinery.validate()?;
        ensure(
            positive(self.silver_refinery_works.t_per_person_day),
            "invalid silver refinery crew",
        )?;
        ensure(
            positive(self.copper_smelter_works.t_per_person_day),
            "invalid copper smelter crew",
        )?;
        ensure(
            self.schema_version == 1
                && self.classification == "provisional"
                && !self.source.trim().is_empty()
                && !self.limitations.trim().is_empty()
                && (1..=10_000_000_000).contains(&self.max_grams_per_day)
                && self.upkeep_per_mille_per_year <= 1000
                && [
                    &self.logging_camp,
                    &self.charcoal_kiln,
                    &self.coke_ovens,
                    &self.glassworks,
                    &self.lime_kiln,
                    &self.porcelain_kiln,
                    &self.soap_works,
                    &self.superphosphate_works,
                    &self.ammonium_sulfate_works,
                ]
                .iter()
                .all(|k| positive(k.t_per_person_day))
                && self.coke_scrubber.validate().is_ok()
                && self.fire_refinery.validate().is_ok()
                && self.electrolytic_refinery.validate().is_ok()
                && self.glycerin_recovery.plant_silver_per_t_per_day > 0
                && self.superphosphate.validate().is_ok()
                && self.ammonium_sulfate.validate().is_ok()
                && self.hcl_absorber.validate().is_ok()
                && self.glass.max_part_kg_per_t > 0
                && self.porcelain.max_part_kg_per_t > 0
                && kaolin_silver_per_kg().is_ok()
                && (0.0..1.0).contains(&self.kiln.fuel_wood_fraction)
                && positive(self.kiln.heating_rate_k_per_min)
                && positive(self.kiln.reference_charge_kg)
                && self.kiln.hold_minutes >= 0.0
                && positive(self.ovens.underfiring_gj_per_t_coke)
                && positive(self.ovens.heating_rate_k_per_min)
                && positive(self.ovens.reference_charge_kg)
                && self.ovens.hold_minutes >= 0.0
                && positive(self.blast_furnace.t_per_person_day)
                && self.furnace.max_limestone_kg_per_t > 0
                && self.furnace.min_hot_blast_c > 25
                && self.furnace.min_hot_blast_c <= self.furnace.default_hot_blast_c
                && f64::from(self.furnace.default_hot_blast_c) + 273.15
                    <= self.max_hot_blast_k().unwrap_or(0.0)
                && self.furnace.stiff_slag_charge_share > 0.0
                && self.furnace.stiff_slag_charge_share <= 1.0,
            "invalid works settings",
        )
    }
    /// The settings of a works whose crew and cost follow its daily rate
    /// (ELEC2d's follow their own forms: `power_house` and `chlor_alkali`).
    pub fn kind(&self, kind: WorksKind) -> Option<&KindSettings> {
        Some(match kind {
            WorksKind::LoggingCamp => &self.logging_camp,
            WorksKind::CharcoalKiln => &self.charcoal_kiln,
            WorksKind::CokeOvens => &self.coke_ovens,
            WorksKind::BlastFurnace => &self.blast_furnace,
            WorksKind::Glassworks => &self.glassworks,
            WorksKind::LimeKiln => &self.lime_kiln,
            WorksKind::PorcelainKiln => &self.porcelain_kiln,
            WorksKind::SuperphosphateWorks => &self.superphosphate_works,
            WorksKind::AmmoniumSulfateWorks => &self.ammonium_sulfate_works,
            WorksKind::SoapWorks => &self.soap_works,
            WorksKind::WetCopperWorks => &self.wet_copper_works,
            WorksKind::FireRefinery => &self.fire_refinery_works,
            WorksKind::ElectrolyticRefinery => &self.electrolytic_refinery_works,
            WorksKind::LeadReverberatoryWorks => &self.lead_reverberatory_works,
            WorksKind::ZincSmelterWorks => &self.zinc_smelter_works,
            WorksKind::TinSmelterWorks => &self.tin_smelter_works,
            WorksKind::BronzeFoundry => &self.bronze_foundry_works,
            WorksKind::TinplateWorks => &self.tinplate_works,
            WorksKind::MercuryWorks => &self.mercury_works,
            WorksKind::SilverPatioWorks => &self.silver_patio_works,
            WorksKind::UraniumWorks => &self.uranium_works,
            WorksKind::MonaziteWorks => &self.monazite_works,
            WorksKind::RadiumRoom => &self.radium_room,
            WorksKind::LeadBlastFurnaceWorks => &self.lead_blast_furnace_works,
            WorksKind::CopperSmelterWorks => &self.copper_smelter_works,
            WorksKind::SilverRefinery => &self.silver_refinery_works,
            WorksKind::PowerHouse
            | WorksKind::ChlorAlkaliWorks
            | WorksKind::AmmoniaWorks
            | WorksKind::NitricWorks
            | WorksKind::ShaleRetortWorks
            | WorksKind::Refinery
            | WorksKind::TarDistillery
            | WorksKind::AlizarinWorks
            | WorksKind::RubberWorks
            | WorksKind::WoodDistillery
            | WorksKind::FormalinWorks
            | WorksKind::TarPhenolWorks
            | WorksKind::SyntheticPhenolWorks
            | WorksKind::PhenolicResinWorks
            | WorksKind::CaseinPlasticWorks
            | WorksKind::StarchSugarWorks
            | WorksKind::AlcoholDistillery
            | WorksKind::VinegarWorks
            | WorksKind::PharmaWorks
            | WorksKind::SolventWorks
            | WorksKind::SugarRefinery
            | WorksKind::AccumulatorWorks
            | WorksKind::PhotoWorks
            | WorksKind::SiliconFurnaceWorks
            | WorksKind::ChlorosilaneWorks
            | WorksKind::AluminiumWorks
            | WorksKind::AluminaWorks
            | WorksKind::AnodeWorks
            | WorksKind::FluorideWorks
            | WorksKind::GlueWorks
            | WorksKind::PreservingWorks
            | WorksKind::PowderMagazine
            | WorksKind::PulpMill
            | WorksKind::CarbonDisulfideWorks
            | WorksKind::ViscoseWorks
            | WorksKind::CuprammoniumWorks => {
                return None;
            }
        })
    }
    /// ACID2d-2 「ガスの洗浄塔を付ける（建設費 %s 銀）」 for coke ovens of
    /// `grams_per_day` coal.
    pub fn scrubber_silver(&self, grams_per_day: u64) -> Result<u64> {
        let plant = u128::from(grams_per_day)
            * u128::from(self.coke_scrubber.plant_silver_per_t_per_day)
            / 1_000_000;
        u64::try_from(plant).map_err(error)
    }
    /// FAT1e 「グリセリンの回収を付ける（建設費 %s 銀）」 for a soap works of
    /// `grams_per_day` of fat.
    pub fn glycerin_recovery_silver(&self, grams_per_day: u64) -> Result<u64> {
        let plant = u128::from(grams_per_day)
            * u128::from(self.glycerin_recovery.plant_silver_per_t_per_day)
            / 1_000_000;
        Ok(u64::try_from(plant).map_err(error)?.max(1))
    }
    /// CER1d 「蓄熱式の窯にする（建設費 {銀} 銀）」 for a glassworks of
    /// `grams_per_day` of batch.
    pub fn regenerative_silver(&self, grams_per_day: u64) -> Result<u64> {
        let plant = u128::from(grams_per_day)
            * u128::from(self.glass.regenerative_plant_silver_per_t_per_day)
            / 1_000_000;
        u64::try_from(plant).map_err(error)
    }
    /// The stove's highest blast temperature, K (the furnace model's).
    pub fn max_hot_blast_k(&self) -> Result<f64> {
        Ok(blast_furnace::data()
            .map_err(error)?
            .model
            .stove_max_blast_k)
    }
    /// 「熱風炉をつける（建設費 {銀} 銀）」 for a furnace of `grams_per_day` ore.
    pub fn stove_silver(&self, grams_per_day: u64) -> Result<u64> {
        let plant = u128::from(grams_per_day)
            * u128::from(self.furnace.stove_plant_silver_per_t_per_day)
            / 1_000_000;
        u64::try_from(plant).map_err(error)
    }
    /// A blast temperature a stove can give, C.
    pub fn hot_blast_ok(&self, blast_c: u32) -> Result<bool> {
        Ok(blast_c >= self.furnace.min_hot_blast_c
            && f64::from(blast_c) + 273.15 <= self.max_hot_blast_k()?)
    }
    /// The crew of a works handling `grams_per_day`: whole persons, at least
    /// one.
    pub fn crew(&self, kind: WorksKind, grams_per_day: u64) -> Result<u64> {
        // ORG1f: the two works' sizes are their own settings.
        if let Some(size) = DyestuffWorksSettings::bundled()?.size(kind) {
            return Ok(size.crew(grams_per_day));
        }
        if kind == WorksKind::AmmoniumSulfateWorks {
            let asw = &self.ammonium_sulfate;
            if grams_per_day <= asw.pilot_grams_per_day {
                return Ok(asw.pilot_crew);
            }
            let span = (asw.max_grams_per_day - asw.pilot_grams_per_day) as f64;
            let frac = ((grams_per_day - asw.pilot_grams_per_day) as f64 / span).clamp(0.0, 1.0);
            let crew = asw.pilot_crew as f64 + frac * (asw.ind_crew - asw.pilot_crew) as f64;
            return Ok(crew.round() as u64);
        }
        if kind == WorksKind::SuperphosphateWorks {
            let sp = &self.superphosphate;
            if grams_per_day <= sp.pilot_grams_per_day {
                return Ok(sp.pilot_crew);
            }
            let span = (sp.max_grams_per_day - sp.pilot_grams_per_day) as f64;
            let frac = ((grams_per_day - sp.pilot_grams_per_day) as f64 / span).clamp(0.0, 1.0);
            let crew = sp.pilot_crew as f64 + frac * (sp.ind_crew - sp.pilot_crew) as f64;
            return Ok(crew.round() as u64);
        }
        let rate = self
            .kind(kind)
            .ok_or_else(|| refusal(WorksRefusal::InvalidRate))?;
        let crew = (grams_per_day as f64 / 1e6 / rate.t_per_person_day)
            .ceil()
            .max(1.0);
        ensure(crew.is_finite() && crew < 1e12, "works crew overflow")?;
        Ok(crew as u64)
    }
    pub fn construction_silver(&self, kind: WorksKind, grams_per_day: u64) -> Result<u64> {
        let rate = self
            .kind(kind)
            .ok_or_else(|| refusal(WorksRefusal::InvalidRate))?;
        let plant =
            u128::from(grams_per_day) * u128::from(rate.plant_silver_per_t_per_day) / 1_000_000;
        u64::try_from(plant).map_err(error)
    }
    /// FOR1: the silver of one move of a logging camp.
    pub fn camp_move_cost(&self, construction_silver: u64) -> Result<u64> {
        let silver =
            u128::from(construction_silver) * u128::from(self.camp_move.cost_per_mille) / 1000;
        u64::try_from(silver).map_err(|_| error("camp move cost overflow"))
    }
    pub fn upkeep_per_day(&self, construction_silver: u64) -> Result<u64> {
        let days = OperationSettings::bundled()?.days_per_year;
        let year = u128::from(construction_silver) * u128::from(self.upkeep_per_mille_per_year);
        Ok((year / (1000 * u128::from(days))) as u64)
    }
    fn kiln_program(&self, final_c: u32) -> RetortSettings {
        RetortSettings {
            heating_rate_k_per_min: self.kiln.heating_rate_k_per_min,
            final_temperature_k: f64::from(final_c) + 273.15,
            hold_minutes: self.kiln.hold_minutes,
            pressure_pa: AMBIENT_PA,
        }
    }
    fn oven_program(&self) -> Result<RetortSettings> {
        Ok(RetortSettings {
            heating_rate_k_per_min: self.ovens.heating_rate_k_per_min,
            final_temperature_k: carbonization::pilot().map_err(error)?.wall_temperature_k,
            hold_minutes: self.ovens.hold_minutes,
            pressure_pa: AMBIENT_PA,
        })
    }
}

/// What a works does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorksKind {
    /// 「伐採所」
    LoggingCamp,
    /// 「炭焼き窯」
    CharcoalKiln,
    /// 「コークス炉」
    CokeOvens,
    /// MET1d-2 「高炉」
    BlastFurnace,
    /// CER1d 「ガラス工房」
    Glassworks,
    /// CER1d 「石灰窯」
    LimeKiln,
    /// GEO1d-5 「磁器窯」
    PorcelainKiln,
    /// FAT1d 「石けん工場」
    SoapWorks,
    /// ACID2d-1 「過リン酸石灰工場」
    SuperphosphateWorks,
    /// ACID2d-2 「硫安工場」
    AmmoniumSulfateWorks,
    /// ELEC2d 「動力所」 (works first each day: its loads draw on it).
    PowerHouse,
    /// ELEC2d 「食塩電解工場」
    ChlorAlkaliWorks,
    /// HP1d 「アンモニア合成工場」 (after the electrolysis works each day:
    /// it takes their hydrogen).
    AmmoniaWorks,
    /// HP1e-2 「硝酸工場」 (after the ammonia works each day: it takes the
    /// same day's liquid ammonia).
    NitricWorks,
    /// PET1d 「頁岩の乾留工場」 (before the refineries each day, which may
    /// take its oil).
    ShaleRetortWorks,
    /// PET1d 「製油所」
    Refinery,
    /// ORG1f 「タール蒸留所」 (before the alizarin works each day, which may
    /// take its crude anthracene; both after the coke ovens' tar).
    TarDistillery,
    /// ORG1f 「アリザリン工場」
    AlizarinWorks,
    /// POLY1e 「ゴム工場」
    RubberWorks,
    /// ACID2e 「火薬庫」
    PowderMagazine,
    /// POLY1c-2 「木材乾留所」「ホルマリン工場」「タール酸の抽出工場」
    /// 「合成フェノール工場」「フェノール樹脂工場」「カゼイン樹脂工場」
    WoodDistillery,
    FormalinWorks,
    TarPhenolWorks,
    SyntheticPhenolWorks,
    PhenolicResinWorks,
    CaseinPlasticWorks,
    /// FERM1-2 「前処理所」「蒸留所」「酢の工場」
    StarchSugarWorks,
    AlcoholDistillery,
    VinegarWorks,
    /// FERM2-3 「製薬所」「溶剤所」「精糖所」
    PharmaWorks,
    SolventWorks,
    SugarRefinery,
    /// ADV1e 「蓄電池工場」「感光材料工場」「電気炉工場」「クロロシラン精留所」
    AccumulatorWorks,
    PhotoWorks,
    SiliconFurnaceWorks,
    ChlorosilaneWorks,
    /// MET2a-2 「湿式銅工場」 (the copper oxide ore leached and cemented on
    /// the pig iron; after the acid and iron are in the warehouse each day).
    WetCopperWorks,
    /// MET3a-2 「反射炉」: the galena ore fired in the roast-reaction batch.
    LeadReverberatoryWorks,
    UraniumWorks,
    MonaziteWorks,
    RadiumRoom,
    /// MET3a-2 「溶鉱炉」: the galena ore smelted with iron ore, limestone and coke.
    LeadBlastFurnaceWorks,
    /// POLY1d-2 「パルプ工場」「二硫化炭素工場」「ビスコース工場」「銅アンモニア工場」
    PulpMill,
    CarbonDisulfideWorks,
    ViscoseWorks,
    CuprammoniumWorks,
    /// ELEC3d 「火の精錬所」「電解精錬所」 (after the wet works each day: the cement
    /// copper is fire-refined to anodes, and the anodes are refined electrolytically).
    FireRefinery,
    ElectrolyticRefinery,
    /// MET2b-3 「銅の製錬所（乾式）」: the roast, the matte furnace and the converter in a day.
    CopperSmelterWorks,
    /// MET3b-2 「銀の精錬所」: Pattinson steps, the cupel and the boil of the anode slime.
    SilverRefinery,
    /// ELEC4-3 「アルミニウムの電解所」: a potline on the direct current of the power houses of its cell.
    AluminiumWorks,
    /// ELEC4-4 「アルミナ工場」: the Bayer circuit on bauxite (the name is a TODO of the screens).
    AluminaWorks,
    /// ELEC4-5: carbon anodes from petroleum coke or oven coke and pitch.
    AnodeWorks,
    /// ELEC4-5: cryolite or aluminium fluoride from fluorspar.
    FluorideWorks,
    /// FERM3: the glue and gelatin works and the preserving works (their names
    /// are a TODO of the screens).
    GlueWorks,
    PreservingWorks,
    /// MET4: the zinc smelter (roasting and Belgian distillation furnaces).
    ZincSmelterWorks,
    /// MET5: the tin smelter, the bronze foundry, the tinplate works and the mercury works.
    TinSmelterWorks,
    BronzeFoundry,
    TinplateWorks,
    MercuryWorks,
    /// MET6: the silver patio works (amalgamation of silver ore in heaps).
    SilverPatioWorks,
}
impl WorksKind {
    pub const ALL: [Self; 62] = [
        Self::LoggingCamp,
        Self::CharcoalKiln,
        Self::CokeOvens,
        Self::BlastFurnace,
        Self::Glassworks,
        Self::LimeKiln,
        Self::PorcelainKiln,
        Self::SoapWorks,
        Self::SuperphosphateWorks,
        Self::AmmoniumSulfateWorks,
        Self::PowerHouse,
        Self::ChlorAlkaliWorks,
        Self::AmmoniaWorks,
        Self::NitricWorks,
        Self::ShaleRetortWorks,
        Self::Refinery,
        Self::TarDistillery,
        Self::AlizarinWorks,
        Self::RubberWorks,
        Self::PowderMagazine,
        Self::WoodDistillery,
        Self::FormalinWorks,
        Self::TarPhenolWorks,
        Self::SyntheticPhenolWorks,
        Self::PhenolicResinWorks,
        Self::CaseinPlasticWorks,
        Self::StarchSugarWorks,
        Self::AlcoholDistillery,
        Self::VinegarWorks,
        Self::PharmaWorks,
        Self::SolventWorks,
        Self::SugarRefinery,
        Self::AccumulatorWorks,
        Self::PhotoWorks,
        Self::SiliconFurnaceWorks,
        Self::ChlorosilaneWorks,
        Self::PulpMill,
        Self::CarbonDisulfideWorks,
        Self::ViscoseWorks,
        Self::CuprammoniumWorks,
        Self::WetCopperWorks,
        Self::FireRefinery,
        Self::ElectrolyticRefinery,
        Self::LeadReverberatoryWorks,
        Self::UraniumWorks,
        Self::MonaziteWorks,
        Self::RadiumRoom,
        Self::LeadBlastFurnaceWorks,
        Self::CopperSmelterWorks,
        Self::SilverRefinery,
        Self::AluminiumWorks,
        Self::AluminaWorks,
        Self::AnodeWorks,
        Self::FluorideWorks,
        Self::GlueWorks,
        Self::PreservingWorks,
        Self::ZincSmelterWorks,
        Self::TinSmelterWorks,
        Self::BronzeFoundry,
        Self::TinplateWorks,
        Self::MercuryWorks,
        Self::SilverPatioWorks,
    ];
    pub fn code(self) -> &'static str {
        match self {
            Self::LoggingCamp => "logging_camp",
            Self::CharcoalKiln => "charcoal_kiln",
            Self::CokeOvens => "coke_ovens",
            Self::BlastFurnace => "blast_furnace",
            Self::Glassworks => "glassworks",
            Self::LimeKiln => "lime_kiln",
            Self::PorcelainKiln => "porcelain_kiln",
            Self::SoapWorks => "soap_works",
            Self::SuperphosphateWorks => "superphosphate_works",
            Self::AmmoniumSulfateWorks => "ammonium_sulfate_works",
            Self::PowerHouse => "power_house",
            Self::ChlorAlkaliWorks => "chlor_alkali_works",
            Self::AmmoniaWorks => "ammonia_works",
            Self::NitricWorks => "nitric_works",
            Self::ShaleRetortWorks => "shale_retort_works",
            Self::Refinery => "refinery",
            Self::TarDistillery => "tar_distillery",
            Self::AlizarinWorks => "alizarin_works",
            Self::RubberWorks => "rubber_works",
            Self::PowderMagazine => "powder_magazine",
            Self::WoodDistillery => "wood_distillery",
            Self::FormalinWorks => "formalin_works",
            Self::TarPhenolWorks => "tar_phenol_works",
            Self::SyntheticPhenolWorks => "synthetic_phenol_works",
            Self::PhenolicResinWorks => "phenolic_resin_works",
            Self::CaseinPlasticWorks => "casein_plastic_works",
            Self::StarchSugarWorks => "starch_sugar_works",
            Self::AlcoholDistillery => "alcohol_distillery",
            Self::VinegarWorks => "vinegar_works",
            Self::PharmaWorks => "pharma_works",
            Self::SolventWorks => "solvent_works",
            Self::SugarRefinery => "sugar_refinery",
            Self::AccumulatorWorks => "accumulator_works",
            Self::PhotoWorks => "photo_works",
            Self::SiliconFurnaceWorks => "silicon_furnace_works",
            Self::ChlorosilaneWorks => "chlorosilane_works",
            Self::PulpMill => "pulp_mill",
            Self::CarbonDisulfideWorks => "carbon_disulfide_works",
            Self::ViscoseWorks => "viscose_works",
            Self::CuprammoniumWorks => "cuprammonium_works",
            Self::WetCopperWorks => "wet_copper_works",
            Self::FireRefinery => "fire_refinery",
            Self::ElectrolyticRefinery => "electrolytic_refinery",
            Self::LeadReverberatoryWorks => "lead_reverberatory_works",
            Self::ZincSmelterWorks => "zinc_smelter_works",
            Self::TinSmelterWorks => "tin_smelter_works",
            Self::BronzeFoundry => "bronze_foundry",
            Self::TinplateWorks => "tinplate_works",
            Self::MercuryWorks => "mercury_works",
            Self::SilverPatioWorks => "silver_patio_works",
            Self::UraniumWorks => "uranium_works",
            Self::MonaziteWorks => "monazite_works",
            Self::RadiumRoom => "radium_room",
            Self::LeadBlastFurnaceWorks => "lead_blast_furnace_works",
            Self::CopperSmelterWorks => "copper_smelter_works",
            Self::SilverRefinery => "silver_refinery",
            Self::AluminiumWorks => "aluminium_works",
            Self::AluminaWorks => "alumina_works",
            Self::AnodeWorks => "anode_works",
            Self::FluorideWorks => "fluoride_works",
            Self::GlueWorks => "glue_works",
            Self::PreservingWorks => "preserving_works",
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.code() == code)
    }
}
/// MET2b-3: which works `run_works` runs: the gas sources (the smelters,
/// before the factories) or the others (after the mines).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WorksPhase {
    GasSources,
    Rest,
}
/// Why a works did not work on its last day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorksReason {
    /// 「この区画の木は伐り尽くしました。…」: the cell holds less than one
    /// day's cut.
    Exhausted,
    /// FOR1: a moving camp's cell is cut out and no forest within reach
    /// holds enough to move to.
    NoForestNearby,
    /// No wood (kiln) or coal (ovens) in the warehouse.
    NoMaterial,
    /// 「この石炭は、コークス炉で計算できる範囲の外です（…）。」: the
    /// warehouse coal has no 900 C pilot test.
    CoalOutOfRange,
    /// The silver left today did not cover the day's wages.
    OperatingFunds,
    /// MET1d-2 「倉庫に鉱石がないため、止まっています。」
    NoOre,
    /// 「この鉱石は、高炉で計算できる範囲の外です。」: the warehouse holds
    /// iron ore only outside the model (pyrites cinder with FeS2).
    OreOutOfRange,
    /// 「倉庫に燃料がないため、止まっています。」
    NoFuel,
    /// 「倉庫に石灰石がないため、止まっています。」
    NoLimestone,
    /// MET3a-2 「倉庫に鉄鉱石（融剤）がないため、止まっています。」(TODO: the sentence is the coordinator's)
    NoIronFlux,
    /// MET3a-2.1 (TODO: the sentence is the coordinator's): the flux ratios
    /// are set to be calculated and a charge component was not analysed, so
    /// nothing is calculated; the charge stays in the warehouse.
    FluxNotAnalysed,
    /// MET3a-2.1 (TODO: the sentence is the coordinator's): no ratio of the
    /// iron flux and the limestone brings the slag into the printed ranges
    /// (the iron flux holds too much silica); nothing is smelted.
    FluxOutOfReach,
    /// MET3a-2.1 (TODO: the sentence is the coordinator's): the day's charge
    /// would make a slag outside the printed ranges (it would not melt as the
    /// source's slag); nothing is smelted and the charge stays in the
    /// warehouse. The slag it would have made is in the works' state.
    SlagOutOfRange,
    /// The furnace model refused the day's charge for another reason (e.g.
    /// limestone that does not calcine above the reserve zone).
    FurnaceOutOfRange,
    /// CER1d 「倉庫に砂がないため、止まっています。」
    NoSand,
    /// CER1d 「倉庫にソーダ灰がないため、止まっています。」
    NoSodaAsh,
    /// CER1d 「この配合は溶けきりません。配合を見直すか、蓄熱式の窯にして
    /// ください。」 (the batch does not melt at the furnace's temperature, or
    /// lies outside the liquidus data).
    NotMelting,
    /// GEO1d-5 (TODO: the sentence is the coordinator's): no pegmatite ore (the
    /// feldspar of the body) in the warehouse.
    NoFeldsparOre,
    /// GEO1d-5 (TODO: the sentence is the coordinator's): the merchants cannot bring
    /// kaolin (no road to the city).
    NoKaolin,
    /// GEO1d-5 (TODO: the sentence is the coordinator's): the body does not come
    /// out as ware at the set temperature and hold (not fired, or run down).
    NotFiring,
    /// ACID2d-1 「倉庫にリン鉱石がないため、止まっています。」
    NoPhosphateRock,
    /// ACID2d-1 「倉庫に骨灰がないため、止まっています。」
    NoBoneAsh,
    /// ACID2d-1 / ACID2d-2 「倉庫に硫酸がないため、止まっています。」
    NoSulfuricAcid,
    /// ACID2d-2 「倉庫にアンモニア水がないため、止まっています。」
    NoAmmoniaLiquor,
    /// MET2a-2 「倉庫に銑鉄がないため、止まっています。」
    NoPigIron,
    /// FAT1d: soap works feedstock/reactant/water shortages.
    NoFat,
    NoTallow,
    NoCoconutOil,
    NoQuicklime,
    NoSalt,
    NoWater,
    /// ELEC2d 「陽極が尽きたため、止まっています。」
    AnodeSpent,
    /// ELEC2d 「さらし粉の室がないため、通電を止めています。」
    NoChamber,
    /// ELEC2d: no direct current from a power house of the cell.
    NoPower,
    /// ELEC2d: the river gives a power house no water.
    NoRiverWater,
    /// HP1f-1.1 「倉庫にコークスがないため、止まっています。」
    NoCoke,
    /// HP1d 「同じ場所に食塩電解工場がないため、止まっています。」
    NoElectrolysis,
    /// HP1d: no hydrogen from the cell's electrolysis works today.
    NoHydrogen,
    /// HP1f-2.1 「同じ地点にコークス炉がないため、止まっています。」
    NoCokeOvens,
    /// HP1f-2.1: no raw coke-oven gas from the cell's coke ovens today.
    NoCokeOvenGas,
    /// HP1d: an ammonium sulfate works on liquid ammonia with none held.
    NoLiquidAmmonia,
    /// HP1d 「触媒を入れ替えてください。」
    CatalystSpent,
    /// HP1e-2 「倉庫に硝石がないため、止まっています。」
    NoNitre,
    /// HP1e-2 「網を入れ替えてください。」
    GauzeSpent,
    /// PET1d 「倉庫に原油がないため、止まっています。」
    NoCrude,
    /// PET1d: no lead chamber acid of 74 % or more.
    NoWashAcid,
    /// PET1d 「採掘場に岩がないため、止まっています。」
    NoRock,
    /// ORG1f 「倉庫にタールがないため、止まっています。」
    NoTar,
    /// ORG1f 「倉庫に粗アントラセンがないため、止まっています。」
    NoCrudeAnthracene,
    /// ORG1f 「薬品を買う資金が足りないため、止まっています。」
    NoReagentFunds,
    /// ORG1f: no road brings the merchants' chemicals from the city.
    NoReagentRoad,
    /// ECON4c: the city's merchants have no more of a ware this year.
    MerchantCap,
    /// POLY1e 「倉庫に生ゴムがないため、止まっています。」
    NoCrudeRubber,
    /// POLY1e 「硫黄を運ぶ道がないため、止まっています。」
    NoSulfurRoad,
    /// ACID2e 「事故で壊れたため、止まっています。」
    Damaged,
    /// POLY1c-2: no methanol, tar middle oil, tar light oil (benzene), phenol,
    /// formalin or skim milk in the warehouse; the warehouse's wood is of mixed or
    /// unknown kind, so the retort cannot read its yields.
    NoMethanol,
    NoMiddleOil,
    NoLightOil,
    NoPhenol,
    NoFormalin,
    NoSkimMilk,
    WoodKindUnknown,
    /// FERM1-2: no crop, malt, dried starch, syrup or spirit in the warehouse;
    /// the spirit holds wood spirit.
    NoGrain,
    NoSugarRoot,
    NoTuber,
    NoMalt,
    NoDriedStarch,
    /// FERM3: no hide pieces, bones or meat for the glue or preserving works.
    NoHidePieces,
    NoAnimalBone,
    NoAnimalMeat,
    NoSugarSyrup,
    NoSpirit,
    MethanolInSpirit,
    /// FERM2-3: no salicylic acid or acetic acid for the pharmaceutical works.
    NoSalicylicAcid,
    NoAceticAcidFeed,
    /// ADV1e: the warehouse lacks the lead, litharge, silver, nitric acid,
    /// carbon, silicon metal or hydrochloric acid of the day.
    NoLeadFeed,
    NoLithargeFeed,
    NoSilverFeed,
    NoNitricAcidFeed,
    NoCarbonFeed,
    NoSiliconMetalFeed,
    NoHydrochloricAcidFeed,
    /// POLY1d-2: no charcoal, dissolving pulp, or carbon disulfide in the warehouse.
    NoCharcoal,
    NoDissolvingPulp,
    NoCarbonDisulfide,
    /// ELEC3d: no cement copper or blister for the fire refinery; no anode copper
    /// or blister for the electrolytic refinery.
    NoCopperCharge,
    NoAnodeCopper,
    /// MET3b-2: no lead bullion (lead and silver only) for the silver refinery.
    NoRawLead,
    /// MET4: a Parkes works with no zinc (neither its own nor the merchants'); a bullion
    /// whose silver is outside the printed table.
    NoZinc,
    ParkesSilverRange,
    /// NUC1d-2: the radium room has no radioactive residue to work.
    NoRadioactiveResidue,
    /// NUC1d-2: the radioactive stores are full.
    WasteFull,
    /// NUC1f: too few of the roster can take the day within the dose limit.
    DoseLimit,
    /// ELEC4-4: no bauxite in the yards for the alumina works.
    NoBauxite,
    /// ELEC4-5: no petroleum coke or pitch in the warehouse for the anode works.
    NoPetroleumCoke,
    NoPitch,
    /// MET5: no tin in the warehouse for the bronze foundry or the tinplate works.
    NoTin,
}
impl WorksReason {
    pub fn code(self) -> &'static str {
        match self {
            Self::Exhausted => "exhausted",
            Self::NoForestNearby => "no_forest_nearby",
            Self::NoMaterial => "no_material",
            Self::CoalOutOfRange => "coal_out_of_range",
            Self::OperatingFunds => "operating_funds",
            Self::NoOre => "no_ore",
            Self::OreOutOfRange => "ore_out_of_range",
            Self::NoFuel => "no_fuel",
            Self::NoLimestone => "no_limestone",
            Self::NoIronFlux => "no_iron_flux",
            Self::FluxNotAnalysed => "flux_not_analysed",
            Self::FluxOutOfReach => "flux_out_of_reach",
            Self::SlagOutOfRange => "slag_out_of_range",
            Self::FurnaceOutOfRange => "furnace_out_of_range",
            Self::NoSand => "no_sand",
            Self::NoBauxite => "no_bauxite",
            Self::NoPetroleumCoke => "no_petroleum_coke",
            Self::NoPitch => "no_pitch",
            Self::NoSodaAsh => "no_soda_ash",
            Self::NotMelting => "not_melting",
            Self::NoFeldsparOre => "no_feldspar_ore",
            Self::NoKaolin => "no_kaolin",
            Self::NotFiring => "not_firing",
            Self::NoPhosphateRock => "no_phosphate_rock",
            Self::NoBoneAsh => "no_bone_ash",
            Self::NoSulfuricAcid => "no_sulfuric_acid",
            Self::NoAmmoniaLiquor => "no_ammonia_liquor",
            Self::NoPigIron => "no_pig_iron",
            Self::NoFat => "no_fat",
            Self::NoTallow => "no_tallow",
            Self::NoCoconutOil => "no_coconut_oil",
            Self::NoQuicklime => "no_quicklime",
            Self::NoSalt => "no_salt",
            Self::NoWater => "no_water",
            Self::AnodeSpent => "anode_spent",
            Self::NoChamber => "no_chamber",
            Self::NoPower => "no_power",
            Self::NoRiverWater => "no_river_water",
            Self::NoElectrolysis => "no_electrolysis",
            Self::NoCoke => "no_coke",
            Self::NoHydrogen => "no_hydrogen",
            Self::NoCokeOvens => "no_coke_ovens",
            Self::NoCokeOvenGas => "no_coke_oven_gas",
            Self::NoLiquidAmmonia => "no_liquid_ammonia",
            Self::CatalystSpent => "catalyst_spent",
            Self::NoNitre => "no_nitre",
            Self::GauzeSpent => "gauze_spent",
            Self::NoCrude => "no_crude",
            Self::NoWashAcid => "no_wash_acid",
            Self::NoRock => "no_rock",
            Self::NoTar => "no_tar",
            Self::NoCrudeAnthracene => "no_crude_anthracene",
            Self::NoReagentFunds => "no_reagent_funds",
            Self::NoReagentRoad => "no_reagent_road",
            Self::MerchantCap => "merchant_cap",
            Self::NoCrudeRubber => "no_crude_rubber",
            Self::NoSulfurRoad => "no_sulfur_road",
            Self::Damaged => "damaged",
            Self::NoMethanol => "no_methanol",
            Self::NoMiddleOil => "no_middle_oil",
            Self::NoLightOil => "no_light_oil",
            Self::NoPhenol => "no_phenol",
            Self::NoFormalin => "no_formalin",
            Self::NoSkimMilk => "no_skim_milk",
            Self::WoodKindUnknown => "wood_kind_unknown",
            Self::NoGrain => "no_grain",
            Self::NoSugarRoot => "no_sugar_root",
            Self::NoTuber => "no_tuber",
            Self::NoMalt => "no_malt",
            Self::NoDriedStarch => "no_dried_starch",
            Self::NoHidePieces => "no_hide_pieces",
            Self::NoAnimalBone => "no_animal_bone",
            Self::NoAnimalMeat => "no_animal_meat",
            Self::NoSugarSyrup => "no_sugar_syrup",
            Self::NoSpirit => "no_spirit",
            Self::MethanolInSpirit => "methanol_in_spirit",
            Self::NoSalicylicAcid => "no_salicylic_acid",
            Self::NoAceticAcidFeed => "no_acetic_acid_feed",
            Self::NoLeadFeed => "no_lead_feed",
            Self::NoLithargeFeed => "no_litharge_feed",
            Self::NoSilverFeed => "no_silver_feed",
            Self::NoNitricAcidFeed => "no_nitric_acid_feed",
            Self::NoCarbonFeed => "no_carbon_feed",
            Self::NoSiliconMetalFeed => "no_silicon_metal_feed",
            Self::NoHydrochloricAcidFeed => "no_hydrochloric_acid_feed",
            Self::NoCharcoal => "no_charcoal",
            Self::NoDissolvingPulp => "no_dissolving_pulp",
            Self::NoCarbonDisulfide => "no_carbon_disulfide",
            Self::NoCopperCharge => "no_copper_charge",
            Self::NoAnodeCopper => "no_anode_copper",
            Self::NoRawLead => "no_raw_lead",
            Self::NoZinc => "no_zinc",
            Self::NoTin => "no_tin",
            Self::ParkesSilverRange => "parkes_silver_range",
            Self::NoRadioactiveResidue => "no_radioactive_residue",
            Self::WasteFull => "waste_full",
            Self::DoseLimit => "dose_limit",
        }
    }
}
/// MET1d-2: the blast furnace's fuel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FurnaceFuel {
    Charcoal,
    Coke,
}
impl FurnaceFuel {
    pub fn code(self) -> &'static str {
        self.item()
    }
    pub fn item(self) -> &'static str {
        match self {
            Self::Charcoal => CHARCOAL,
            Self::Coke => COKE,
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        [Self::Charcoal, Self::Coke]
            .into_iter()
            .find(|f| f.code() == code)
    }
}
/// CER1d: the fuel of a glassworks or lime kiln (「燃料」：「石炭」「木炭」
/// 「木材」).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KilnFuel {
    Coal,
    Charcoal,
    Wood,
}
impl KilnFuel {
    pub const ALL: [Self; 3] = [Self::Coal, Self::Charcoal, Self::Wood];
    pub fn code(self) -> &'static str {
        match self {
            Self::Coal => "coal",
            Self::Charcoal => CHARCOAL,
            Self::Wood => WOOD,
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.code() == code)
    }
    /// The works item it is (None: coal, a warehouse lot).
    pub fn item(self) -> Option<&'static str> {
        match self {
            Self::Coal => None,
            Self::Charcoal => Some(CHARCOAL),
            Self::Wood => Some(WOOD),
        }
    }
}
/// CER1d: the glassworks' batch per tonne (「砂（配合 1 t あたり）」…) and
/// fuel. The parts are proportions of the day's batch (normalized by their
/// sum).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlassInput {
    pub sand_kg_per_t: u32,
    pub soda_ash_kg_per_t: u32,
    pub limestone_kg_per_t: u32,
    pub cullet_kg_per_t: u32,
    pub fuel: KilnFuel,
}
impl GlassInput {
    pub fn parts_kg_per_t(&self) -> u32 {
        self.sand_kg_per_t + self.soda_ash_kg_per_t + self.limestone_kg_per_t + self.cullet_kg_per_t
    }
}
/// CER1d: a glassworks' furnace and batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlassworksState {
    pub furnace: chemifacta_core::kiln::GlassFurnace,
    pub input: GlassInput,
}
/// GEO1d-5: a porcelain kiln's body (parts of the day's body per tonne: the
/// merchants' kaolin, the warehouse's washed river sand and pegmatite ore), its
/// firing (kiln temperature C, hold hours) and fuel. The parts are proportions
/// of the day's body (normalized by their sum).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PorcelainInput {
    pub kaolin_kg_per_t: u32,
    pub sand_kg_per_t: u32,
    pub feldspar_ore_kg_per_t: u32,
    pub kiln_c: u32,
    pub hold_hours: u32,
    pub fuel: KilnFuel,
}
impl PorcelainInput {
    pub fn parts_kg_per_t(&self) -> u32 {
        self.kaolin_kg_per_t + self.sand_kg_per_t + self.feldspar_ore_kg_per_t
    }
}
/// CER1d: a glassworks' or lime kiln's form (GEO1d-5: or a porcelain kiln's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KilnForm {
    Glass(GlassInput),
    Lime(KilnFuel),
    Porcelain(PorcelainInput),
}
/// CER1d: what a glassworks or lime kiln did on its last working day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KilnRecord {
    pub fuel: KilnFuel,
    pub fuel_kg: f64,
    /// Glass or quicklime made, kg.
    pub product_kg: f64,
    /// Share of the set charge that went in (1: the whole).
    pub charge_share: f64,
    /// CER1d.1: the fuel could not heat the whole charge (the share was cut
    /// by the heat, not by the batch's materials).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub heat_short: bool,
    /// Glass: the furnace and the grade code (`colour/stones/bubbles`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub furnace: Option<chemifacta_core::kiln::GlassFurnace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grade: Option<String>,
    /// GEO1d-5: the ware's water absorption (mass %) and the silver paid to the
    /// merchants for the day's kaolin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub absorption_percent: Option<f64>,
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub merchant_silver: u64,
    /// The day's heat (J): process, wall loss; and the flue gas exit, K.
    pub process_j: f64,
    pub wall_j: f64,
    pub exit_k: f64,
}
/// FAT1d: a soap works' form inputs (applied from the next batch).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoapInput {
    /// Total fat charge per 4-day batch, g.
    pub batch_fat_grams: u64,
    /// Tallow share of batch fat, 0..=100 % (rest is coconut oil).
    pub tallow_percent: u32,
    pub fuel: KilnFuel,
}
/// FAT1d: in-progress kettle contents held across the 4-day batch cycle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoapKettleBatch {
    pub fat_kg: f64,
    pub tallow_percent: u32,
    pub days_done: u64,
    pub days_total: u64,
    pub water_node: u32,
    pub soap: Lot,
    pub mud_scum: Lot,
    pub effluent_stock: Stock,
    pub off_gas_mol: BTreeMap<String, f64>,
    pub heat: chemifacta_core::soap::works::SoapBatchHeat,
    pub causticizers: u64,
    pub active_fraction: f64,
    pub mean_soap_molar_mass_kg_per_mol: f64,
    pub free_alkali_oh_mol_per_kg: f64,
    pub hardness_loss_soap_kg: f64,
    pub fuel_burned_kg: f64,
    pub batch_fuel_kg: f64,
    /// ELEC2d: bought caustic soda in the batch, kg of NaOH.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub caustic_naoh_kg: f64,
    /// FAT1e: the batch's glycerin recovery (its spent lye goes to the pans,
    /// not the river).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glycerin: Option<GlycerinBatch>,
    /// FAT1f: true when warehouse/depot salt fell short of the graining
    /// threshold, so the batch ran with only the base charge and did not
    /// grain (no glycerin recovery).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub salt_short: bool,
}
/// FAT1e: what the recovery makes of a batch's spent lye, held until the
/// batch ends (the sodium sulfate that crystallized is in the batch's mud
/// and scum).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlycerinBatch {
    pub crude: Lot,
    /// The salt (NaCl) crystallized out, for the next salting-out.
    pub salt: Lot,
    pub off_gas_mol: BTreeMap<String, f64>,
    pub glycerol_kg: f64,
    pub crude_kg: f64,
    pub purity: f64,
    /// Acid drawn from the warehouse, kg of solution.
    pub hydrochloric_kg: f64,
    pub sulfuric_kg: f64,
    pub salt_kg: f64,
    /// The pans' heat, burned over the batch's days.
    pub heat: chemifacta_core::soap::works::SoapBatchHeat,
    /// The pans' fuel for the batch, kg of the fuel at its start.
    pub fuel_kg: f64,
}
/// FAT1e: the glycerin recovery fitted to a soap works.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlycerinRecovery {
    pub construction_silver: u64,
    /// Salt crystallized out of the lye, held for the next salting-out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub salt: Option<Lot>,
    /// The last batch began without enough acid in the warehouse, so its
    /// lye went to the river.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub acid_short: bool,
}
/// FAT1d: soap works state stored inside `Works`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoapWorksState {
    pub input: SoapInput,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_batch: Option<SoapKettleBatch>,
    /// FAT1e.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery: Option<GlycerinRecovery>,
}
/// FAT1d: what a soap works did on its last running day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoapRecord {
    pub fuel: KilnFuel,
    pub fuel_kg: f64,
    pub batch_fat_kg: f64,
    pub tallow_percent: u32,
    pub days_done: u64,
    pub days_total: u64,
    pub batch_complete: bool,
    pub soap_kg: f64,
    pub active_fraction: f64,
    pub mud_scum_kg: f64,
    pub hardness_loss_soap_kg: f64,
    pub causticizers: u64,
    pub heat_total_j: f64,
    pub exit_k: f64,
    /// ELEC2d 「苛性ソーダ（倉庫から） %s t/仕込み」, kg of NaOH.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub caustic_naoh_kg: f64,
    /// FAT1e: the batch's glycerin recovery.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glycerin: Option<GlycerinRecord>,
    /// FAT1f: true when the batch ran without graining because salt fell
    /// short of the threshold.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub salt_short: bool,
}
/// FAT1e 「粗グリセリン」「中和に使う酸」「戻した食塩」「回収の燃料」, per batch.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlycerinRecord {
    pub crude_kg: f64,
    pub glycerol_kg: f64,
    pub purity: f64,
    pub acid_kg: f64,
    pub salt_kg: f64,
    pub fuel_kg: f64,
}
/// MET1d-2: the furnace's form (「燃料」「石灰石（鉱石 1 t あたり）」
/// 「送風の温度」「熱風炉をつける」).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FurnaceInput {
    pub fuel: FurnaceFuel,
    pub limestone_kg_per_t: u32,
    pub stove: bool,
    /// With a stove, C (None: the stove's default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blast_c: Option<u32>,
}
/// MET1d-2: a blast furnace's settings and the slag it holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FurnaceState {
    pub fuel: FurnaceFuel,
    pub limestone_kg_per_t: u32,
    pub stove: bool,
    /// The stove's blast temperature, C (Some iff `stove`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blast_c: Option<u32>,
    /// Slag kept in the hearth on days it did not flow; tapped with the
    /// next flowing day's slag (IRON1a 5: 「出滓が減った分は炉内残留側の収支へ」).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold_up: Option<Lot>,
}
impl FurnaceState {
    pub fn blast_k(&self) -> f64 {
        match (self.stove, self.blast_c) {
            (true, Some(c)) => f64::from(c) + 273.15,
            _ => COLD_BLAST_K,
        }
    }
}
/// MET1d-2: what a blast furnace did on its last working day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FurnaceRecord {
    pub fuel_kg: f64,
    pub limestone_kg: f64,
    pub pig_iron_kg: f64,
    /// Slag made today (kept in the hearth when it did not flow).
    pub slag_made_kg: f64,
    /// Dry top gas at 0 C and 1 atm, and the part the stove burned.
    pub top_gas_m3: f64,
    pub stove_gas_m3: f64,
    pub top_gas_k: f64,
    pub blast_k: f64,
    /// Share of the set charge that went in (1: the whole).
    pub charge_share: f64,
    /// 「スラグが流れにくく、炉の働きが落ちています。…」 (MET1d-2b: the
    /// slag's liquidus lies above the hottest hearth the data reach).
    pub slag_stiff: bool,
    /// MET1d-2b: 「このスラグの組成は、判定に使う測定の範囲の外です。」 (the
    /// slag is treated as not flowing).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub slag_out_of_range: bool,
    /// MET1d-2b: the liquidus of the slag judged today (the day's slag with
    /// the slag held in the hearth), K; None outside the measured range.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub liquidus_k: Option<f64>,
    /// MET1d-2b: the hearth temperature the heat balance used, K.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hearth_k: Option<f64>,
    /// 「炉の熱が足りず、生産が落ちています。」 (the fuel did not cover the
    /// whole charge).
    pub heat_short: bool,
    pub indirect_share: f64,
    pub gas_utilization: f64,
    pub height_m: f64,
}
/// The state shown for a works (OPS1's states).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorksStatus {
    Running,
    Paused,
    Reassembling,
    Stopped(WorksReason),
}
impl WorksStatus {
    pub fn code(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Reassembling => "reassembling",
            Self::Stopped(WorksReason::OperatingFunds) => "stopped_funds",
            Self::Stopped(_) => "stopped",
        }
    }
}
/// A rate change waiting for the crew to be re-formed (as the mines').
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorksRateChange {
    pub grams_per_day: u64,
    pub crew_count: u64,
    pub from_day: u64,
}
/// What a works made on its last working day (for the screen; kg, m3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorksRecord {
    pub day: u64,
    /// Dry wood cut, wood burned or coal charged, kg.
    pub input_kg: f64,
    /// Warehouse items made, kg.
    pub outputs_kg: BTreeMap<String, f64>,
    /// Coke ovens: the gas made and the part burned to heat the ovens (0 C,
    /// 1 atm); the rest is burned to waste.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gas_m3: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heating_gas_m3: Option<f64>,
    /// ACID2d-2: NH3 captured by the coke-oven gas scrubber today, kg NH3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coke_scrubber_nh3_kg: Option<f64>,
    /// MET1d-2: a blast furnace's day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub furnace: Option<FurnaceRecord>,
    /// CER1d: a glassworks' or lime kiln's day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kiln: Option<KilnRecord>,
    /// ACID2d-1: a superphosphate works' day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub superphosphate: Option<SuperphosphateRecord>,
    /// MET2a-2: a wet copper works' day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wet_copper: Option<WetCopperRecord>,
    /// MET3a-2: a lead reverberatory works' day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_reverberatory: Option<LeadReverberatoryRecord>,
    /// MET3a-2: a lead blast furnace's day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_blast: Option<LeadBlastRecord>,
    /// MET4: a zinc smelter's day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zinc_smelter: Option<ZincSmelterRecord>,
    /// MET5: the days of the tin smelter, bronze foundry, tinplate works and mercury works.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tin_smelter: Option<TinSmelterRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bronze_foundry: Option<BronzeFoundryRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tinplate: Option<TinplateRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mercury: Option<MercuryRecord>,
    /// MET6: a silver patio works' day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silver_patio: Option<SilverPatioRecord>,
    /// MET2b-3: a dry copper smelter's day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copper_smelter: Option<CopperSmelterRecord>,
    /// MET3b-2: a silver refinery's day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silver_refinery: Option<SilverRefineryRecord>,
    /// NUC1d-2: a uranium works', monazite works' or radium room's day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nuc: Option<NucRecord>,
    /// ACID2d-2: an ammonium sulfate works' day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ammonium_sulfate: Option<AmmoniumSulfateRecord>,
    /// FAT1d: a soap works' running day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soap: Option<SoapRecord>,
    /// ELEC2d: a power house's day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<PowerRecord>,
    /// ELEC2d: a salt electrolysis works' running day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chlor_alkali: Option<ChlorAlkaliRecord>,
    /// HP1d: an ammonia works' running day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ammonia: Option<AmmoniaRecord>,
    /// HP1e-2: a nitric acid works' running day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nitric: Option<NitricRecord>,
    /// PET1d: a refinery's and a shale retort works' running days.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refinery: Option<RefineryRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shale_retort: Option<ShaleRetortRecord>,
    /// ORG1f: a tar distillery's and an alizarin works' running days.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tar_distillery: Option<TarDistilleryRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alizarin: Option<AlizarinRecord>,
    /// POLY1e: a rubber works' running day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rubber: Option<RubberRecord>,
    /// POLY1c-2: a resin works' running day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resin: Option<ResinRecord>,
    /// FERM1-2: a fermentation works' running day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ferm: Option<FermRecord>,
    /// POLY1d-2: a cellulose works' running day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cellulose: Option<CelluloseRecord>,
    /// ELEC3d: a fire refinery's and an electrolytic refinery's day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire_refinery: Option<FireRefineryRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub electrolytic: Option<ElectrolyticRecord>,
    /// MET1d-3: the day's freight of the materials (silver) and the crew's
    /// wages (for 「1 日の費用」). Omitted when 0 (records from before).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub haul_silver: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub wages_silver: u64,
}
fn is_zero(n: &u64) -> bool {
    *n == 0
}
fn is_zero_u64(x: &u64) -> bool {
    *x == 0
}
fn is_zero_f64(x: &f64) -> bool {
    *x == 0.0
}
impl WorksRecord {
    /// A day's record with nothing made.
    pub fn empty(day: u64) -> Self {
        Self {
            day,
            input_kg: 0.0,
            outputs_kg: BTreeMap::new(),
            gas_m3: None,
            heating_gas_m3: None,
            coke_scrubber_nh3_kg: None,
            furnace: None,
            kiln: None,
            superphosphate: None,
            wet_copper: None,
            lead_reverberatory: None,
            zinc_smelter: None,
            tin_smelter: None,
            bronze_foundry: None,
            tinplate: None,
            mercury: None,
            silver_patio: None,
            lead_blast: None,
            copper_smelter: None,
            silver_refinery: None,
            nuc: None,
            ammonium_sulfate: None,
            soap: None,
            power: None,
            chlor_alkali: None,
            ammonia: None,
            nitric: None,
            refinery: None,
            shale_retort: None,
            tar_distillery: None,
            alizarin: None,
            rubber: None,
            resin: None,
            ferm: None,
            cellulose: None,
            fire_refinery: None,
            electrolytic: None,
            haul_silver: 0,
            wages_silver: 0,
        }
    }

    /// MET5: the day's purchases from the merchants of the tin, bronze, tinplate and mercury
    /// works, with their ledger names.
    fn met5_purchases(&self) -> [(u64, &'static str); 6] {
        [
            // GEO1d-5: the kaolin of a porcelain kiln.
            (
                self.kiln.as_ref().map_or(0, |k| k.merchant_silver),
                crate::saved::LEDGER_MERCHANT_CHEMICALS,
            ),
            (
                self.tin_smelter.as_ref().map_or(0, |r| r.merchant_silver),
                crate::saved::LEDGER_SCRAP_AND_LIME,
            ),
            (
                self.bronze_foundry.as_ref().map_or(0, |r| r.copper_silver),
                crate::saved::LEDGER_COPPER,
            ),
            (
                self.tinplate.as_ref().map_or(0, |r| r.merchant_silver),
                crate::saved::LEDGER_TINPLATE_MATERIALS,
            ),
            (
                self.mercury.as_ref().map_or(0, |r| r.sulfur_silver),
                crate::saved::LEDGER_SULFUR,
            ),
            // MET6: the salt, blue vitriol and quicksilver of a silver patio works.
            (
                self.silver_patio.as_ref().map_or(0, |r| r.merchant_silver),
                crate::saved::LEDGER_MERCHANT_CHEMICALS,
            ),
        ]
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Works {
    pub id: u64,
    pub kind: WorksKind,
    pub position: Position,
    /// A logging camp's forest cell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cell: Option<Cell>,
    /// FOR1: a logging camp's moving setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camp: Option<CampState>,
    /// Dry wood cut, wood burned or coal charged a day, g.
    pub grams_per_day: u64,
    /// A kiln's final temperature, C (a temperature of the USGS table).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature_c: Option<u32>,
    pub crew_count: u64,
    pub construction_silver: u64,
    pub start_day: u64,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crew_ready_day: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_change: Option<WorksRateChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<WorksReason>,
    /// Input handled so far, g.
    pub processed_grams: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<WorksRecord>,
    /// MET1d-2: a blast furnace's settings and hold-up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub furnace: Option<FurnaceState>,
    /// CER1d: a glassworks' furnace and batch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glassworks: Option<GlassworksState>,
    /// CER1d: a lime kiln's fuel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lime_fuel: Option<KilnFuel>,
    /// GEO1d-5: a porcelain kiln's body, firing and fuel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub porcelain: Option<PorcelainInput>,
    /// ACID2d-1: a superphosphate works' feed, curing time and curing den.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub superphosphate: Option<SuperphosphateState>,
    /// MET2a-2: a wet copper works (its state marks the kind).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wet_copper: Option<WetCopperState>,
    /// MET3a-2: a lead reverberatory works (its state marks the kind).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_reverberatory: Option<LeadReverberatoryState>,
    /// MET3a-2: a lead blast furnace (its state marks the kind).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_blast: Option<LeadBlastState>,
    /// MET4: a zinc smelter (its state marks the kind).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zinc_smelter: Option<ZincSmelterState>,
    /// MET5: a mercury works' setting (its state marks the kind).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mercury: Option<MercuryWorksState>,
    /// MET6: a silver patio works' settings and heaps (its state marks the kind).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silver_patio: Option<SilverPatioState>,
    /// MET2b-3: a dry copper smelter (its state marks the kind).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copper_smelter: Option<CopperSmelterState>,
    /// MET3b-2: a silver refinery's settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silver_refinery: Option<SilverRefineryState>,
    /// NUC1d-2: a uranium works', monazite works' or radium room's air and dose record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nuc: Option<NucWorksState>,
    /// ACID2d-2: an ammonium sulfate works' boiler fuel and saturator mother liquor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ammonium_sulfate: Option<AmmoniumSulfateState>,
    /// ACID2d-2: whether coke ovens have the attachable gas scrubber for free NH3.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_scrubber: bool,
    /// FAT1d: a soap works' settings and active kettle batch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soapworks: Option<SoapWorksState>,
    /// ELEC2d: a power house's engine, rating, fuel and wheel site.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<PowerHouseState>,
    /// ELEC2d: a salt electrolysis works' cells, anodes and chamber.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chlor_alkali: Option<ChlorAlkaliState>,
    /// HP1d: an ammonia works' conditions and catalyst.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ammonia: Option<AmmoniaWorksState>,
    /// HP1e-2: a nitric acid works' method, towers and gauze.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nitric: Option<NitricWorksState>,
    /// PET1d: a refinery's and a shale retort works' settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refinery: Option<RefineryState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shale_retort: Option<ShaleRetortState>,
    /// POLY1e: a rubber works' cure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rubber: Option<RubberState>,
    /// POLY1c-2: a resin works' setting (the phenolic resin works' method).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resin: Option<ResinState>,
    /// FERM1-2: a fermentation works' method and safeguards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ferm: Option<FermState>,
    /// ACID2e: a powder magazine's size, safeguards, and explosive stock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magazine: Option<MagazineState>,
    /// ACID2e: accident damage halting operation until repaired.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damaged: Option<DamageLevel>,
    /// POLY1d-2: cellulose chain works states.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pulp_mill: Option<PulpMillState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cs2_works: Option<Cs2WorksState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viscose: Option<ViscoseState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cuprammonium: Option<CuprammoniumState>,
    /// ELEC3d: an electrolytic refinery's tanks, bath and starter sheets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub electrolytic: Option<ElectrolyticState>,
}
impl Works {
    pub fn status(&self, today: u64) -> WorksStatus {
        if !self.enabled {
            WorksStatus::Paused
        } else if self.crew_ready_day.is_some_and(|d| today < d) {
            WorksStatus::Reassembling
        } else if let Some(reason) = self.reason {
            WorksStatus::Stopped(reason)
        } else {
            WorksStatus::Running
        }
    }
    /// PH1g: the standing daily orders this works takes from, by the order's
    /// code: the crops `grain`, `root` and `tuber`, `hide`, `bone`, `meat`,
    /// `milk`, `rubber`, `tallow`, `coconut_oil`, `phosphate_rock` and
    /// `bone_ash`.
    pub fn order_codes(&self) -> Vec<&'static str> {
        match self.kind {
            WorksKind::SoapWorks => vec!["tallow", "coconut_oil"],
            WorksKind::SuperphosphateWorks => vec!["phosphate_rock", "bone_ash"],
            WorksKind::CaseinPlasticWorks => vec!["milk"],
            WorksKind::RubberWorks => vec!["rubber"],
            _ => self.ferm.as_ref().map_or_else(Vec::new, ferm::order_codes),
        }
    }
}
/// Where a released lot went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseTo {
    Air,
    Land,
    /// POLY1e: solids washed into the river (no water chemistry).
    River,
}
/// A lot released by the works, with its composition, place and days
/// (decision Q5): `works` is the releasing works, or 0 for the warehouse's
/// disposals.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReleasedLot {
    pub works: u64,
    pub port: String,
    pub release: ReleaseTo,
    pub position: Position,
    pub lot: Lot,
    pub first_day: u64,
    pub last_day: u64,
}
/// Element amounts (mol) and unresolved materials (kg).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tally {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub element_mol: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unresolved_kg: BTreeMap<String, f64>,
}
impl Tally {
    pub fn is_empty(&self) -> bool {
        self.element_mol.is_empty() && self.unresolved_kg.is_empty()
    }
    pub fn add_lot(&mut self, lot: &Lot) -> Result<()> {
        for (e, n) in lot.element_mol(elements()?).map_err(error)? {
            *self.element_mol.entry(e).or_default() += n;
        }
        for (r, kg) in lot.unresolved_kg() {
            *self.unresolved_kg.entry(r).or_default() += kg;
        }
        Ok(())
    }
    fn add_elements(&mut self, mol: &BTreeMap<String, f64>) {
        for (e, n) in mol {
            *self.element_mol.entry(e.clone()).or_default() += n;
        }
    }
    /// The elements of an integer environmental stock.
    pub fn add_stock(&mut self, stock: &Stock) -> Result<()> {
        let e = elements()?;
        for (c, m) in stock.entries() {
            let f = Formula::parse(c.formula(), e).map_err(error)?;
            let kg_per_mol = f.molar_mass(e).map_err(error)?.0;
            let mol = m.0 as f64 / 1e9 / kg_per_mol;
            for (el, a) in f.composition() {
                *self.element_mol.entry(el.clone()).or_default() += f64::from(*a) * mol;
            }
        }
        Ok(())
    }
    pub fn plus(&self, other: &Self) -> Self {
        let mut out = self.clone();
        out.add_elements(&other.element_mol);
        for (r, kg) in &other.unresolved_kg {
            *out.unresolved_kg.entry(r.clone()).or_default() += kg;
        }
        out
    }
}
/// The works' element account (see the module notes).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorksAccount {
    /// Dry wood the camps cut, g (the forest's `wood_harvested_g` side).
    pub wood_cut_g: u64,
    /// Wood cut, coal taken from the warehouse and air drawn in.
    pub inputs: Tally,
    /// Definite chemicals released into the environment (or waiting to be,
    /// in `works_pending`), from their integer micrograms.
    pub emitted: Tally,
    /// MET1d-1.1: lots issued to the metallurgy bench (wood, charcoal,
    /// coke). Omitted when empty.
    #[serde(default, skip_serializing_if = "Tally::is_empty")]
    pub issued: Tally,
    /// MET1d-2: pig iron sold at the city market. Omitted when empty.
    #[serde(default, skip_serializing_if = "Tally::is_empty")]
    pub sold: Tally,
    /// MET1d-3 (decision 2): items sent to other regions, and items
    /// received from them (an input of this account). Omitted when empty.
    #[serde(default, skip_serializing_if = "Tally::is_empty")]
    pub shipped: Tally,
    #[serde(default, skip_serializing_if = "Tally::is_empty")]
    pub received: Tally,
    /// NUC1d-2: the elements radioactive decay has made into others (the
    /// atoms that are gone; the atoms that came into being are inputs).
    #[serde(default, skip_serializing_if = "Tally::is_empty")]
    pub decayed: Tally,
}
impl WorksAccount {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}
/// A release into the environment waiting for the next staged day (the
/// player's disposal of the ammonia liquor).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingRelease {
    pub works: u64,
    pub port: String,
    pub position: Position,
    pub stock: Stock,
}
/// The works' element audit.
#[derive(Debug, Clone, PartialEq)]
pub struct WorksAudit {
    pub inputs: Tally,
    pub held: Tally,
    pub released: Tally,
    pub emitted: Tally,
    /// Largest |inputs - outputs| / max(inputs, 1e-9) over the elements and
    /// unresolved materials.
    pub max_relative_error: f64,
    pub balanced: bool,
}
/// Why a works cannot be built or changed (codes for the screen).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorksRefusal {
    /// 「この地点には森林がありません。」 (a logging camp).
    NoForest,
    /// The point is not on the region's land.
    NotLand,
    InvalidRate,
    /// A kiln temperature outside the USGS table.
    InvalidTemperature,
    UnknownWorks,
    /// Nothing to dispose of.
    NoByproducts,
    /// MET1d-2: limestone per tonne of ore outside the form's range.
    InvalidLimestone,
    /// MET1d-2: a blast temperature without a stove or outside its range.
    InvalidBlast,
    /// MET1d-2: the blast furnace's settings are missing or belong to
    /// another kind; or the stove is already there.
    InvalidFurnace,
    /// MET3a-2.1: a lead blast furnace's flux setting outside its bounds (or
    /// a works that is not a lead blast furnace).
    InvalidFlux,
    /// MET3b-2: not a silver refinery, or settings outside the ranges.
    InvalidSilverRefinery,
    /// NUC1d-2: air changes outside the range, or a works that is not a NUC1d works.
    InvalidNucVentilation,
    /// NUC1f.
    InvalidNucShield,
    InvalidNucDistance,
    InvalidNucRoster,
    InvalidNucSafeguard,
    NoContamination,
    /// MET3b-2: no silver bullion for the mint; no litharge to sell.
    NoSilverBullion,
    NoLitharge,
    /// MET4: no zinc in the warehouse to sell.
    NoZinc,
    /// MET5: nothing of the metal or goods to sell; a vermilion share outside 0 to 1 or a
    /// works that is not a mercury works.
    NoTin,
    NoBronze,
    NoTinplate,
    NoMercury,
    NoVermilion,
    InvalidMercuryWorks,
    /// MET6: settings of a silver patio works out of range, or a works that is not one.
    InvalidSilverPatio,
    /// MET1d-2: no pig iron in the warehouse.
    NoPigIron,
    /// ECON5: the raw good is not in the warehouse, or no merchant buys it.
    NoRawGoods,
    /// ECON5: the merchant takes no more of it this year.
    RawSoldOut,
    /// ECON5: the lot holds too little to be worth buying.
    RawNoValue,
    /// ECON5: the haul to the city costs as much as the merchant pays.
    RawFreight,
    /// MET1d-2b: no slag in the warehouse to dispose of.
    NoSlag,
    /// CER1d: a batch outside the form (no part, a part above the limit).
    InvalidBatch,
    /// CER1d: the glassworks' or lime kiln's settings are missing or belong
    /// to another kind; or the furnace is already regenerative.
    InvalidKiln,
    /// CER1d: no glass or quicklime in the warehouse to sell.
    NoGlass,
    NoQuicklime,
    /// GEO1d-5: no porcelain in the warehouse to sell.
    NoPorcelain,
    /// ACID2d-1: invalid feed / curing days or wrong works kind.
    InvalidSuperphosphate,
    /// ACID2d-1: no superphosphate in the warehouse to sell.
    NoSuperphosphate,
    /// ACID2d-2: split byproduct disposal, scrubber, HCl absorber, ammonium sulfate.
    NoTar,
    NoLiquor,
    InvalidScrubber,
    InvalidAmmoniumSulfate,
    NoAmmoniumSulfate,
    NoPrecipitatedPhosphate,
    NoHydrochloricAcid,
    InvalidHclAbsorber,
    /// FAT1d: invalid soap works settings or missing soap / mud-scum.
    InvalidSoap,
    NoSoap,
    NoMudScum,
    /// FAT1e: the recovery is already fitted, or the works is no soap works.
    InvalidGlycerinRecovery,
    /// FAT1e: no crude glycerin in the warehouse to sell.
    NoGlycerin,
    /// ELEC2d 「この地点は川ではないため、水車は建てられません。」
    NotRiver,
    /// ELEC2d: a river reach without a fall.
    NoHead,
    /// ELEC2d: a rating outside the engine's range.
    InvalidPower,
    /// ELEC2d: a cell house form the screen does not offer, or the wrong
    /// works.
    InvalidChlorAlkali,
    /// ELEC2d.1 「槽の数は %d〜%d にしてください。」
    InvalidCells,
    /// ELEC2d.1 「抜き出す苛性の濃さは 1〜2 mol/L にしてください。」
    InvalidDraw,
    /// ELEC2d: a chamber floor outside its range, or a chamber already
    /// fitted.
    InvalidChamber,
    /// ELEC2d: the anodes are still new.
    AnodesNew,
    /// ELEC2d: nothing of the item to sell.
    NoCaustic,
    NoBleachingPowder,
    /// HP1d: an ammonia works' size outside 20 kg to 2 t a day.
    InvalidAmmoniaRate,
    /// HP1d: conditions outside 100-300 atm and 450-550 C.
    InvalidAmmoniaConditions,
    /// HP1d: the catalyst is still new.
    CatalystNew,
    /// HP1d: no liquid ammonia in the warehouse to sell.
    NoLiquidAmmonia,
    /// HP1e-2: a nitric acid works' size outside its range.
    InvalidNitricRate,
    /// HP1e-2: towers or water outside the model, or a change of method.
    InvalidNitricConditions,
    /// HP1e-2: the gauze is still new.
    GauzeNew,
    /// HP1e-2: no nitric acid in the warehouse to sell.
    NoNitricAcid,
    /// HP1e-2: a nitre order outside its range.
    InvalidNitreOrder,
    /// PET1d: a refinery's size, form or settings; no lamp oil (or lamp oil
    /// below the standard), wax or naphtha to sell.
    InvalidRefineryRate,
    InvalidRefinery,
    NoLampOil,
    NoParaffinWax,
    NoNaphtha,
    InvalidRetortRate,
    InvalidRetortWorks,
    /// ORG1f: a tar distillery's or alizarin works' size outside its range;
    /// no alizarin paste to sell or to send to the bench.
    InvalidTarDistillery,
    InvalidAlizarinWorks,
    NoAlizarinPaste,
    /// POLY1e: a rubber works' size or cure outside what it can do; no
    /// rubber goods or ebonite to sell.
    InvalidRubberRate,
    InvalidRubberWorks,
    NoRubberGoods,
    NoEbonite,
    /// POLY1c-2: a resin works' size or setting outside what it can do; no
    /// phenolic resin or casein plastic to sell.
    InvalidResinRate,
    InvalidResinWorks,
    NoPhenolicResin,
    NoCaseinPlastic,
    /// FERM1-2: a fermentation works' size or setting outside what it can do;
    /// no ethanol, acetic acid or pressed yeast to sell; wood spirit in the
    /// spirit at the shipping inspection; a safeguard of a works that has none.
    InvalidFermRate,
    InvalidFermWorks,
    NoEthanol,
    NoAceticAcid,
    NoPressedYeast,
    MethanolInSpirit,
    InvalidFermSafeguard,
    /// FERM2-3: nothing of the product to sell; the stock does not meet the standard.
    NoSalicylicAcidStock,
    NoAspirin,
    NoAcetanilide,
    NoEther,
    NoChloroform,
    NoGranulatedSugar,
    /// FERM3: nothing of the ware to sell.
    NoAnimalGlue,
    NoEdibleGelatin,
    NoStarchStock,
    NoPreservedFood,
    /// ADV1e: nothing of the ware to sell.
    NoAccumulator,
    NoPhotoPaper,
    NoSiliconMetalStock,
    NoSiliconCarbideStock,
    NoChlorosilane,
    /// NUC1e: nothing of the ware to sell.
    NoUraniumYellow,
    NoThoriumNitrate,
    NoRareEarthOxalate,
    NoRadiumChloride,
    /// NUC1e: no radioactive residue or liquor to dispose.
    NoRadioactiveStore,
    /// ELEC4-3: no aluminium of the aluminium works to sell.
    NoAluminium,
    OffSpecification,
    /// ACID2e: magazine siting/capacity/safeguards, refinery safeguards, orders, repair.
    InvalidMagazine,
    MagazineTooCloseToCity,
    MagazineTooCloseToFacility,
    MagazineTooCloseToMagazine,
    MagazineNeedsMasonryOrLightning,
    NotDamaged,
    InvalidRefinerySafeguard,
    InvalidExplosiveOrder,
    /// POLY1d-2: cellulose works sizing, settings, safeguards, or empty market stock.
    InvalidCelluloseRate,
    InvalidCelluloseWorks,
    InvalidCelluloseConditions,
    InvalidCelluloseSafeguard,
    NoRayonFiber,
    NoCellophane,
    /// ELEC3d: nothing of the item in the warehouse to sell; a purchase outside the
    /// merchants' range.
    NoRefinedCopper,
    NoBluestone,
    NoAnodeSlime,
    NoNickelVitriol,
    InvalidBlisterPurchase,
    /// MET3a-2 「倉庫に粗鉛がありません」(TODO: the sentence is the coordinator's)
    NoLeadBullion,
    /// MET2b-3 (TODO: the sentence is the coordinator's): no lead chamber set to take gas stands on
    /// the smelter's cell.
    NoAcidWorksHere,
    /// MET2b-3: the gas route is not one the smelter has (a works that is not a smelter).
    InvalidGasRoute,
    /// MET2b-3: no blister in the warehouse to sell.
    NoBlisterCopper,
    /// MET2S-2: no cement copper in the warehouse to sell.
    NoCementCopper,
}
impl WorksRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::NoForest => "no_forest",
            Self::NotLand => "not_land",
            Self::InvalidRate => "invalid_rate",
            Self::InvalidTemperature => "invalid_temperature",
            Self::UnknownWorks => "unknown_works",
            Self::NoByproducts => "no_byproducts",
            Self::NoSlag => "no_slag",
            Self::InvalidLimestone => "invalid_limestone",
            Self::InvalidBlast => "invalid_blast",
            Self::InvalidFurnace => "invalid_furnace",
            Self::InvalidFlux => "invalid_flux",
            Self::InvalidSilverRefinery => "invalid_silver_refinery",
            Self::InvalidNucVentilation => "invalid_nuc_ventilation",
            Self::InvalidNucShield => "invalid_nuc_shield",
            Self::InvalidNucDistance => "invalid_nuc_distance",
            Self::InvalidNucRoster => "invalid_nuc_roster",
            Self::InvalidNucSafeguard => "invalid_nuc_safeguard",
            Self::NoContamination => "no_contamination",
            Self::NoSilverBullion => "no_silver_bullion",
            Self::NoLitharge => "no_litharge",
            Self::NoZinc => "no_zinc",
            Self::NoTin => "no_tin",
            Self::NoBronze => "no_bronze",
            Self::NoTinplate => "no_tinplate",
            Self::NoMercury => "no_mercury",
            Self::NoVermilion => "no_vermilion",
            Self::InvalidMercuryWorks => "invalid_mercury_works",
            Self::InvalidSilverPatio => "invalid_silver_patio",
            Self::NoPigIron => "no_pig_iron",
            Self::NoRawGoods => "no_raw_goods",
            Self::RawSoldOut => "raw_sold_out",
            Self::RawNoValue => "raw_no_value",
            Self::RawFreight => "raw_freight",
            Self::InvalidBatch => "invalid_batch",
            Self::InvalidKiln => "invalid_kiln",
            Self::NoGlass => "no_glass",
            Self::NoQuicklime => "no_quicklime",
            Self::NoPorcelain => "no_porcelain",
            Self::InvalidSuperphosphate => "invalid_superphosphate",
            Self::NoSuperphosphate => "no_superphosphate",
            Self::NoTar => "no_tar",
            Self::NoLiquor => "no_liquor",
            Self::InvalidScrubber => "invalid_scrubber",
            Self::InvalidAmmoniumSulfate => "invalid_ammonium_sulfate",
            Self::NoAmmoniumSulfate => "no_ammonium_sulfate",
            Self::NoPrecipitatedPhosphate => "no_precipitated_phosphate",
            Self::NoHydrochloricAcid => "no_hydrochloric_acid",
            Self::InvalidHclAbsorber => "invalid_hcl_absorber",
            Self::InvalidSoap => "invalid_soap",
            Self::NoSoap => "no_soap",
            Self::NoMudScum => "no_mud_scum",
            Self::InvalidGlycerinRecovery => "invalid_glycerin_recovery",
            Self::NoGlycerin => "no_glycerin",
            Self::NotRiver => "not_river",
            Self::NoHead => "no_head",
            Self::InvalidPower => "invalid_power",
            Self::InvalidChlorAlkali => "invalid_chlor_alkali",
            Self::InvalidCells => "invalid_cells",
            Self::InvalidDraw => "invalid_draw",
            Self::InvalidChamber => "invalid_chamber",
            Self::AnodesNew => "anodes_new",
            Self::NoCaustic => "no_caustic",
            Self::NoBleachingPowder => "no_bleaching_powder",
            Self::InvalidAmmoniaRate => "invalid_ammonia_rate",
            Self::InvalidAmmoniaConditions => "invalid_ammonia_conditions",
            Self::CatalystNew => "catalyst_new",
            Self::NoLiquidAmmonia => "no_liquid_ammonia",
            Self::InvalidNitricRate => "invalid_nitric_rate",
            Self::InvalidNitricConditions => "invalid_nitric_conditions",
            Self::GauzeNew => "gauze_new",
            Self::NoNitricAcid => "no_nitric_acid",
            Self::InvalidNitreOrder => "invalid_nitre_order",
            Self::InvalidRefineryRate => "invalid_refinery_rate",
            Self::InvalidRefinery => "invalid_refinery",
            Self::NoLampOil => "no_lamp_oil",
            Self::NoParaffinWax => "no_paraffin_wax",
            Self::NoNaphtha => "no_naphtha",
            Self::InvalidRetortRate => "invalid_retort_rate",
            Self::InvalidRetortWorks => "invalid_retort_works",
            Self::InvalidTarDistillery => "invalid_tar_distillery",
            Self::InvalidAlizarinWorks => "invalid_alizarin_works",
            Self::NoAlizarinPaste => "no_alizarin_paste",
            Self::InvalidRubberRate => "invalid_rubber_rate",
            Self::InvalidRubberWorks => "invalid_rubber_works",
            Self::NoRubberGoods => "no_rubber_goods",
            Self::NoEbonite => "no_ebonite",
            Self::InvalidResinRate => "invalid_resin_rate",
            Self::InvalidResinWorks => "invalid_resin_works",
            Self::NoPhenolicResin => "no_phenolic_resin",
            Self::NoCaseinPlastic => "no_casein_plastic",
            Self::InvalidFermRate => "invalid_ferm_rate",
            Self::InvalidFermWorks => "invalid_ferm_works",
            Self::NoEthanol => "no_ethanol",
            Self::NoAceticAcid => "no_acetic_acid",
            Self::NoPressedYeast => "no_pressed_yeast",
            Self::MethanolInSpirit => "methanol_in_spirit",
            Self::InvalidFermSafeguard => "invalid_ferm_safeguard",
            Self::NoSalicylicAcidStock => "no_salicylic_acid_stock",
            Self::NoAspirin => "no_aspirin",
            Self::NoAcetanilide => "no_acetanilide",
            Self::NoEther => "no_ether",
            Self::NoChloroform => "no_chloroform",
            Self::NoGranulatedSugar => "no_granulated_sugar",
            Self::NoAnimalGlue => "no_animal_glue",
            Self::NoEdibleGelatin => "no_edible_gelatin",
            Self::NoStarchStock => "no_starch_stock",
            Self::NoPreservedFood => "no_preserved_food",
            Self::NoAccumulator => "no_accumulator",
            Self::NoPhotoPaper => "no_photo_paper",
            Self::NoSiliconMetalStock => "no_silicon_metal_stock",
            Self::NoSiliconCarbideStock => "no_silicon_carbide_stock",
            Self::NoChlorosilane => "no_chlorosilane",
            Self::NoUraniumYellow => "no_uranium_yellow",
            Self::NoThoriumNitrate => "no_thorium_nitrate",
            Self::NoRareEarthOxalate => "no_rare_earth_oxalate",
            Self::NoRadiumChloride => "no_radium_chloride",
            Self::NoRadioactiveStore => "no_radioactive_store",
            Self::NoAluminium => "no_aluminium",
            Self::OffSpecification => "off_specification",
            Self::InvalidMagazine => "invalid_magazine",
            Self::MagazineTooCloseToCity => "magazine_too_close_to_city",
            Self::MagazineTooCloseToFacility => "magazine_too_close_to_facility",
            Self::MagazineTooCloseToMagazine => "magazine_too_close_to_magazine",
            Self::MagazineNeedsMasonryOrLightning => "magazine_needs_masonry_or_lightning",
            Self::NotDamaged => "not_damaged",
            Self::InvalidRefinerySafeguard => "invalid_refinery_safeguard",
            Self::InvalidExplosiveOrder => "invalid_explosive_order",
            Self::InvalidCelluloseRate => "invalid_cellulose_rate",
            Self::InvalidCelluloseWorks => "invalid_cellulose_works",
            Self::InvalidCelluloseConditions => "invalid_cellulose_conditions",
            Self::InvalidCelluloseSafeguard => "invalid_cellulose_safeguard",
            Self::NoRayonFiber => "no_rayon_fiber",
            Self::NoCellophane => "no_cellophane",
            Self::NoRefinedCopper => "no_refined_copper",
            Self::NoBluestone => "no_bluestone",
            Self::NoAnodeSlime => "no_anode_slime",
            Self::NoNickelVitriol => "no_nickel_vitriol",
            Self::InvalidBlisterPurchase => "invalid_blister_purchase",
            Self::NoLeadBullion => "no_lead_bullion",
            Self::NoAcidWorksHere => "no_acid_works_here",
            Self::InvalidGasRoute => "invalid_gas_route",
            Self::NoBlisterCopper => "no_blister_copper",
            Self::NoCementCopper => "no_cement_copper",
        }
    }
}
fn refusal(r: WorksRefusal) -> RegionalError {
    RegionalError::Works(r)
}
/// The estimate shown before a works is built (the mines' quote lines).
#[derive(Debug, Clone, PartialEq)]
pub struct WorksQuote {
    pub kind: WorksKind,
    pub position: Position,
    pub cell: Option<Cell>,
    pub grams_per_day: u64,
    pub temperature_c: Option<u32>,
    pub construction_silver: u64,
    pub crew_count: u64,
    pub wages_per_day: u64,
    pub upkeep_per_day: u64,
    /// MET1d-2: the furnace's form, and the cost of a stove for it (shown
    /// whether or not it is chosen; included in `construction_silver` when
    /// it is).
    pub furnace: Option<FurnaceInput>,
    pub stove_silver: Option<u64>,
    /// CER1d: the glassworks' or lime kiln's form, and the cost of a
    /// regenerative furnace for a glassworks (shown on its detail).
    pub kiln: Option<KilnForm>,
    pub regenerative_silver: Option<u64>,
    /// ACID2d-1: the superphosphate works' feed and curing days.
    pub superphosphate: Option<SuperphosphateInput>,
    /// ACID2d-2: the coke-oven gas scrubber cost and ammonium sulfate works' fuel.
    pub scrubber_silver: Option<u64>,
    pub ammonium_sulfate: Option<AmmoniumSulfateInput>,
    /// FAT1d: the soap works' form.
    pub soap: Option<SoapInput>,
    /// ELEC2d: a power house's form and, for a water wheel, its site.
    pub power: Option<(PowerHouseInput, Option<WaterWheelSite>)>,
    /// ELEC2d: a salt electrolysis works' form.
    pub chlor_alkali: Option<ChlorAlkaliInput>,
    /// HP1d: an ammonia works' form.
    pub ammonia: Option<AmmoniaWorksInput>,
    /// HP1e-2: a nitric acid works' form.
    pub nitric: Option<NitricWorksInput>,
    /// PET1d: a refinery's and a shale retort works' forms.
    pub refinery: Option<RefineryInput>,
    pub shale_retort: Option<ShaleRetortInput>,
    /// POLY1e: a rubber works' cure.
    pub rubber: Option<chemifacta_core::rubber::works::Cure>,
    /// POLY1c-2: a resin works' setting.
    pub resin: Option<ResinState>,
    /// FERM1-2: a fermentation works' setting.
    pub ferm: Option<FermState>,
    /// ACID2e: a powder magazine's size and safeguards.
    pub magazine: Option<MagazineInput>,
    /// POLY1d-2: cellulose chain works quotes.
    pub pulp_mill: Option<PulpMillState>,
    pub cs2_works: Option<Cs2WorksInput>,
    pub viscose: Option<ViscoseState>,
    pub cuprammonium: Option<CuprammoniumState>,
}
impl WorksQuote {
    /// 「1 日の費用 … 銀」.
    pub fn daily_silver(&self) -> u64 {
        self.wages_per_day.saturating_add(self.upkeep_per_day)
    }
}

/// The kiln temperatures of a wood (the USGS 1-hour rows), C.
pub fn kiln_temperatures(wood_sample: &str) -> Result<Vec<u32>> {
    Ok(carbonization::wood_data()
        .map_err(error)?
        .chars
        .iter()
        .filter(|c| c.wood == wood_sample)
        .map(|c| c.temperature_c.round() as u32)
        .collect())
}

/// The crew a works of its form needs.
fn crew_of(settings: &WorksSettings, works: &Works) -> Result<u64> {
    if let Some(p) = &works.power {
        return Ok(chemifacta_core::power::settings()
            .map_err(error)?
            .crew(p.input.engine));
    }
    if let Some(c) = &works.chlor_alkali {
        return Ok(ChlorAlkaliSettings::bundled()?.crew(c.input.cells, c.chamber_floor_m2));
    }
    if works.ammonia.is_some() {
        return Ok(AmmoniaSettings::bundled()?.crew(works.grams_per_day));
    }
    if let Some(n) = &works.nitric {
        return Ok(NitricSettings::bundled()?.crew(n.input.method, works.grams_per_day));
    }
    if works.refinery.is_some() {
        return Ok(PetroleumWorksSettings::bundled()?
            .refinery
            .crew(works.grams_per_day));
    }
    if works.shale_retort.is_some() {
        return Ok(PetroleumWorksSettings::bundled()?
            .shale_retort
            .crew(works.grams_per_day));
    }
    if works.kind.is_resin() {
        return resin_crew(works.kind, works.grams_per_day);
    }
    if works.kind.is_ferm() || works.kind.is_ferm2() {
        return ferm_crew(works.kind, works.grams_per_day);
    }
    if works.kind.is_cellulose() {
        return cellulose::cellulose_crew(works);
    }
    if works.rubber.is_some() {
        return Ok(RubberWorksSettings::bundled()?
            .rubber_works
            .crew(works.grams_per_day));
    }
    if let Some(m) = &works.magazine {
        return Ok(ExplosivesSettings::bundled()?.magazine_crew(m.input.size));
    }
    settings.crew(works.kind, works.grams_per_day)
}

/// MET1d-3 (decision 3): a facility's cost of one day (silver): the crew's
/// wages, the upkeep, the construction spread over 10 years (3,650 days),
/// and an engine house's fuel.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DayCost {
    pub wages: f64,
    pub upkeep: f64,
    pub capital: f64,
    pub power: f64,
}
impl DayCost {
    pub fn total(&self) -> f64 {
        self.wages + self.upkeep + self.capital + self.power
    }
    pub fn plus(&self, o: &Self) -> Self {
        Self {
            wages: self.wages + o.wages,
            upkeep: self.upkeep + o.upkeep,
            capital: self.capital + o.capital,
            power: self.power + o.power,
        }
    }
}
/// MET1d-3: the slag's disposal price, silver per kg (the solid-waste
/// price the warehouse's slag disposal pays [provisional]).
pub fn slag_price_per_kg() -> Result<f64> {
    Ok(bundled_costs()?.solid_waste_per_kg)
}
/// The days a construction is spread over in the comparisons (10 years).
pub const CAPITAL_DAYS: f64 = 3650.0;

/// MET1d-3: the day's cost of a works of `kind` handling `grams_per_day`
/// (with a furnace's stove when `stove`), by the works settings.
pub fn works_day_cost(
    economy: &crate::Economy,
    kind: WorksKind,
    grams_per_day: u64,
    stove: bool,
) -> Result<DayCost> {
    let settings = WorksSettings::bundled()?;
    let grams = grams_per_day.clamp(1, settings.max_grams_per_day);
    let mut construction = settings.construction_silver(kind, grams)?;
    if stove && kind == WorksKind::BlastFurnace {
        construction = construction.saturating_add(settings.stove_silver(grams)?);
    }
    // CER1d: a glassworks after research (`stove`): its regenerative furnace.
    if stove && kind == WorksKind::Glassworks {
        construction = construction.saturating_add(settings.regenerative_silver(grams)?);
    }
    let crew = settings.crew(kind, grams)?;
    Ok(DayCost {
        wages: economy.labor_quote(crew)? as f64,
        upkeep: settings.upkeep_per_day(construction)? as f64,
        capital: construction as f64 / CAPITAL_DAYS,
        power: 0.0,
    })
}

/// MET1d-3 (Q2 b): the charcoal a kiln makes of dry wood of `wood_sample`
/// at `final_c` (the kiln's own rule: a share burned for its heat, the rest
/// carbonized at the laboratory yield), as a lot of 1 kg; and the dry wood
/// cut per kg of charcoal.
pub fn charcoal_estimate(wood_sample: &str, final_c: u32) -> Result<(Lot, f64)> {
    let settings = WorksSettings::bundled()?;
    let e = elements()?;
    let analysis = chemifacta_world::wood_analysis(wood_sample)?;
    let mut wood = Lot::wood(&analysis, 1.0, e).map_err(error)?;
    if let Some(a) = chemifacta_core::metallurgy::ash::for_sample(wood_sample).map_err(error)? {
        wood = wood.with_ash(&a, e).map_err(error)?;
    }
    let (_, charge) = wood
        .split(settings.kiln.fuel_wood_fraction)
        .map_err(error)?;
    let (reference_charge, result) = kiln_reference(settings, &analysis, final_c)?;
    let factor = lot_kg(&charge)? / lot_kg(&reference_charge)?;
    let charcoal = with_ash_of(result.coke.scaled(factor), &charge);
    let kg = lot_kg(&charcoal)?;
    ensure(kg > 0.0, "kiln makes no charcoal")?;
    Ok((charcoal.scaled(1.0 / kg), lot_kg(&wood)? / kg))
}

/// MET1d-3 (Q2 b): the coke the ovens make of a coal deposit's usable seam
/// (a B510 pilot coal): the coke as a lot of 1 kg, the deposit's coal dug
/// per kg of coke (the seam's share of the dug coal), the seam's coal per kg
/// of coke, and the pilot sample. None when no seam is a pilot coal.
pub fn coke_estimate(
    region: &Region,
    deposit: chemifacta_world::DepositId,
) -> Result<Option<(Lot, f64, f64, String)>> {
    let settings = WorksSettings::bundled()?;
    let e = elements()?;
    for seam in region.coal_seams(deposit)? {
        let analysis = seam.analysis(e)?;
        let ash = seam.ash_analysis()?;
        let coal = chemifacta_world::coal_lot(&analysis, ash.as_ref(), 1.0, e)?;
        let Some(entry) = pilot_entry_for(&coal)? else {
            continue;
        };
        let (reference_charge, result) = oven_reference(settings, entry)?;
        let factor = lot_kg(&coal)? / lot_kg(&reference_charge)?;
        let coke = with_ash_of(result.coke.scaled(factor), &coal);
        let coke_kg = lot_kg(&coke)?;
        let coal_kg = lot_kg(&coal)?;
        let share = seam.share_ppm as f64 / 1e6;
        ensure(coke_kg > 0.0 && share > 0.0, "ovens make no coke")?;
        return Ok(Some((
            coke.scaled(1.0 / coke_kg),
            coal_kg / coke_kg / share,
            coal_kg / coke_kg,
            entry.sample.clone(),
        )));
    }
    Ok(None)
}

/// ORG1f-2: the tar the coke ovens make of 1 kg of the coal at `deposit` (the
/// first seam that is a pilot coal, as `coke_estimate`). None when no seam is.
pub fn coke_tar_estimate(
    region: &Region,
    deposit: chemifacta_world::DepositId,
) -> Result<Option<Lot>> {
    let settings = WorksSettings::bundled()?;
    let e = elements()?;
    for seam in region.coal_seams(deposit)? {
        let analysis = seam.analysis(e)?;
        let ash = seam.ash_analysis()?;
        let coal = chemifacta_world::coal_lot(&analysis, ash.as_ref(), 1.0, e)?;
        let Some(entry) = pilot_entry_for(&coal)? else {
            continue;
        };
        let (reference_charge, result) = oven_reference(settings, entry)?;
        let factor = lot_kg(&coal)? / lot_kg(&reference_charge)?;
        let (tar_parts, _loss) = split_tar_loss(result.tar_and_loss.scaled(factor));
        let tar = Lot::new("material.coal_tar", &coal.origin, tar_parts);
        return Ok(Some(tar.scaled(1.0 / lot_kg(&coal)?)));
    }
    Ok(None)
}

/// The test's tar and light oil, and its unrecovered loss.
fn split_tar_loss(lot: Lot) -> (Vec<Component>, Vec<Component>) {
    lot.components.into_iter().partition(
        |c| !matches!(c, Component::Matrix { record, .. } if record == "material.carbonization_loss"),
    )
}

/// MET1d-3 (Q2 a): an ore or limestone lot of `kg` from a survey's grade of
/// its principal component (`ppm`); the rest, not measured, as quartz
/// [provisional, simplification].
pub fn surveyed_lot(material: &str, principal: Species, ppm: u64, kg: f64) -> Result<Lot> {
    use chemifacta_core::metallurgy::lot::species_molar_mass;
    let e = elements()?;
    let share = (ppm.min(1_000_000) as f64) / 1e6;
    let mut components = Vec::new();
    for (species, part) in [(principal, share), (Species::Quartz, 1.0 - share)] {
        if part > 0.0 {
            components.push(Component::Phase {
                species,
                mol: kg * part / species_molar_mass(species, e).map_err(error)?,
            });
        }
    }
    Ok(Lot::new(material, "survey-estimate", components))
}

/// The usable B510 pilot coal whose analysis a lot carries, if any.
pub fn pilot_entry_for(lot: &Lot) -> Result<Option<&'static PilotEntry>> {
    let Some(a) = lot.coal_analysis.as_ref() else {
        return Ok(None);
    };
    Ok(carbonization::pilot()
        .map_err(error)?
        .entries
        .iter()
        .find(|e| e.usable && e.analysis().matches(a, SAMPLE_TOLERANCE)))
}

/// Reference carbonizations, computed once per program (deterministic).
fn reference(key: String, f: impl FnOnce() -> Result<Carbonization>) -> Result<Carbonization> {
    static CACHE: OnceLock<Mutex<BTreeMap<String, Carbonization>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
    if let Some(hit) = cache.lock().map_err(error)?.get(&key) {
        return Ok(hit.clone());
    }
    let value = f()?;
    cache.lock().map_err(error)?.insert(key, value.clone());
    Ok(value)
}

/// The kiln's laboratory carbonization of 1 reference charge of `wood`.
fn kiln_reference(
    settings: &WorksSettings,
    wood: &WoodAnalysis,
    final_c: u32,
) -> Result<(Lot, Carbonization)> {
    let e = elements()?;
    let charge = Lot::wood(wood, settings.kiln.reference_charge_kg, e).map_err(error)?;
    let program = settings.kiln_program(final_c);
    let result = reference(format!("wood:{}:{final_c}", wood.sample), || {
        carbonization::carbonize_wood(&charge, &program, e).map_err(error)
    })?;
    Ok((charge, result))
}

/// The ovens' pilot carbonization of 1 reference charge of `entry`'s coal.
fn oven_reference(settings: &WorksSettings, entry: &PilotEntry) -> Result<(Lot, Carbonization)> {
    let e = elements()?;
    let charge =
        Lot::coal(&entry.analysis(), settings.ovens.reference_charge_kg, e).map_err(error)?;
    let program = settings.oven_program()?;
    let result = reference(format!("pilot:{}", entry.sample), || {
        carbonization::carbonize_pilot(&charge, &program, e).map_err(error)
    })?;
    Ok((charge, result))
}

/// Complete combustion of element amounts with dry air [simplification:
/// stoichiometric air, C to CO2, H to H2O, S to SO2, N to N2; no CO, NOx or
/// soot]: (the flue gas chemicals in kg, the air's element mol).
fn combustion(mol: &BTreeMap<String, f64>) -> Result<(Vec<(Chemical, f64)>, ElementMol)> {
    let get = |e: &str| mol.get(e).copied().unwrap_or(0.0).max(0.0);
    ensure(
        mol.keys()
            .all(|e| matches!(e.as_str(), "C" | "H" | "O" | "N" | "S")),
        "combustion of an element other than C, H, O, N, S",
    )?;
    let (c, h, o, n, s) = (get("C"), get("H"), get("O"), get("N"), get("S"));
    let o2 = c + h / 4.0 + s - o / 2.0;
    let (air_o2, excess_o2) = if o2 >= 0.0 { (o2, 0.0) } else { (0.0, -o2) };
    let air_n2 = air_o2 * (1.0 - AIR_OXYGEN_FRACTION) / AIR_OXYGEN_FRACTION;
    let e = elements()?;
    let kg = |f: &str, n: f64| -> Result<f64> {
        Ok(n * Formula::parse(f, e)
            .map_err(error)?
            .molar_mass(e)
            .map_err(error)?
            .0)
    };
    let mut flue = Vec::new();
    for (f, n) in [
        ("CO2", c),
        ("H2O", h / 2.0),
        ("SO2", s),
        ("N2", n / 2.0 + air_n2),
        ("O2", excess_o2),
    ] {
        if n > 0.0 {
            flue.push((Chemical::new(f, Phase::Gas)?, kg(f, n)?));
        }
    }
    let air: BTreeMap<String, f64> = [
        ("O".to_owned(), 2.0 * air_o2),
        ("N".to_owned(), 2.0 * air_n2),
    ]
    .into_iter()
    .filter(|(_, n)| *n > 0.0)
    .collect();
    Ok((flue, air))
}

/// The organic element mol of a lot (matrices and chemicals; no ash).
fn lot_elements(lot: &Lot) -> Result<BTreeMap<String, f64>> {
    lot.element_mol(elements()?).map_err(error)
}

/// A lot with only its ash: the unresolved materials and (MET1d-2b) the
/// analysed ash oxides.
fn ash_of(lot: &Lot, material: &str) -> Lot {
    Lot::new(
        material,
        &lot.origin,
        lot.ash_components()
            .into_iter()
            .filter(|c| match c {
                Component::Unresolved { mass_kg, .. } => *mass_kg > 0.0,
                Component::Chemical { mol, .. } => *mol > 0.0,
                _ => false,
            })
            .collect(),
    )
}

/// The lot without its ash (the organic matter and free water).
fn without_ash(lot: &Lot) -> Lot {
    let ash = lot.ash_components();
    let mut out = lot.clone();
    out.components.retain(|c| !ash.contains(c));
    out
}

/// A carbonization product scaled from the reference charge, with the ash
/// of the actual charge in place of the reference's (all ash stays in the
/// solid product; MET1d-2b: the actual lot may carry analysed ash oxides).
fn with_ash_of(product: Lot, charge: &Lot) -> Lot {
    let mut out = without_ash(&product);
    out.components
        .extend(ash_of(charge, &product.material).components);
    out.ash_analysis = charge.ash_analysis.clone();
    out
}

/// The definite chemicals of a lot as an integer environmental stock.
fn chemical_stock(lot: &Lot) -> Result<Stock> {
    let e = elements()?;
    let mut entries = Vec::new();
    for c in &lot.components {
        match c {
            Component::Chemical {
                formula,
                phase,
                mol,
                ..
            } => {
                let phase = match phase.as_str() {
                    "g" => Phase::Gas,
                    "l" => Phase::Liquid,
                    "aq" => Phase::Aqueous,
                    "s" => Phase::Solid,
                    _ => return Err(error("lot chemical phase")),
                };
                let kg = mol
                    * Formula::parse(formula, e)
                        .map_err(error)?
                        .molar_mass(e)
                        .map_err(error)?
                        .0;
                entries.push((Chemical::new(formula, phase)?, kg));
            }
            Component::Phase { .. } => {
                return Err(error("lot species without an environmental chemical"));
            }
            _ => return Err(error("lot material without a formula")),
        }
    }
    kg_stock(entries)
}

/// MET1d-3: a disposal's released-lot port and point: the city's keeps the
/// old port name; another place's carries its point.
fn place_port(port: &str, place: Option<Position>, city: Position) -> (String, Position) {
    match place {
        Some(p) if p != city => (format!("{port}@{},{}", p.x_m, p.z_m), p),
        _ => (port.to_owned(), city),
    }
}

fn lot_kg(lot: &Lot) -> Result<f64> {
    lot.mass_kg(elements()?).map_err(error)
}

impl RegionalIndustry {
    /// ECON3c.1: the merchants' prices this region's works use: its copy, or,
    /// before the first works is built, what the copy would be (the data's
    /// prices; the earlier ones if the region has works but no copy).
    pub fn input_prices(&self) -> Result<WorksInputPrices> {
        let mut prices = match &self.input_prices {
            Some(prices) => prices.clone(),
            None if self.works.is_empty() => WorksInputPrices::current()?,
            None => WorksInputPrices::earlier()?,
        };
        // ECON4d: the later wares follow the day's basic chemicals (a game with
        // the new methods; a table from before them is not linked).
        prices.index = self.basic_index.filter(|_| prices.version >= 2);
        Ok(prices)
    }

    pub fn works(&self) -> &BTreeMap<u64, Works> {
        &self.works
    }
    /// MET1d: the works' items in the regional warehouse (wood, charcoal,
    /// coke, tar, ammonia liquor) as composition-preserving lots.
    pub fn works_store(&self) -> &BTreeMap<String, Lot> {
        &self.works_store
    }
    /// MET1d: the lots the works released (composition, place, days).
    pub fn works_released(&self) -> &BTreeMap<String, ReleasedLot> {
        &self.works_released
    }
    pub fn works_account(&self) -> &WorksAccount {
        &self.works_account
    }
    /// POLY1c-2.1: the wood item the warehouse holds most of (a tie: broadleaf,
    /// conifer, the old unsorted one); with `analysed` only the lots that
    /// still know their forest sample [simplification: one kind a day].
    pub(super) fn wood_item(&self, analysed: bool) -> Option<&'static str> {
        let mut best: Option<(&'static str, f64)> = None;
        for item in WOOD_ITEMS {
            let Some(lot) = self.works_store.get(item) else {
                continue;
            };
            if analysed && lot.wood_analysis.is_none() {
                continue;
            }
            let kg = lot_kg(lot).unwrap_or(0.0);
            if kg > 0.0 && best.is_none_or(|(_, most)| kg > most) {
                best = Some((item, kg));
            }
        }
        best.map(|(item, _)| item)
    }
    /// The warehouse item a kiln fuel is drawn from: none for coal; for wood
    /// the kind held most of.
    pub(super) fn fuel_item(&self, fuel: KilnFuel) -> Option<&'static str> {
        match fuel.item() {
            Some(WOOD) => Some(self.wood_item(false).unwrap_or(WOOD)),
            other => other,
        }
    }
    /// kg of a works item in the warehouse (or in powder magazines for explosives).
    pub fn works_item_kg(&self, item: &str) -> Result<f64> {
        let store_kg = self.works_store.get(item).map_or(Ok(0.0), lot_kg)?;
        if let Some(kind) = ExplosiveKind::from_code(item) {
            return Ok(store_kg + self.magazine_item_kg(kind));
        }
        Ok(store_kg)
    }
    /// 「副産物を処分する（{銀} 銀）」: the disposal cost of the byproducts in
    /// the warehouse (the bundled solid-waste price per kg [provisional]).
    pub fn byproduct_disposal_silver(&self) -> Result<u64> {
        let kg: f64 = BYPRODUCTS
            .iter()
            .map(|i| self.works_item_kg(i))
            .sum::<Result<f64>>()?;
        charge_value(kg * bundled_costs()?.solid_waste_per_kg)
    }
    /// ACID2d-2 「タールを処分する（%s 銀）」.
    pub fn tar_disposal_silver(&self) -> Result<u64> {
        charge_value(self.works_item_kg(TAR)? * bundled_costs()?.solid_waste_per_kg)
    }
    /// ACID2d-2 「アンモニア水を処分する（%s 銀）」.
    pub fn liquor_disposal_silver(&self) -> Result<u64> {
        charge_value(self.works_item_kg(LIQUOR)? * bundled_costs()?.solid_waste_per_kg)
    }
    /// MET1d-2b 「スラグを処分する（%s 銀）」: the warehouse's slag at the
    /// solid-waste unit price (the byproducts' price [provisional]).
    pub fn slag_disposal_silver(&self) -> Result<u64> {
        charge_value(self.works_item_kg(SLAG)? * bundled_costs()?.solid_waste_per_kg)
    }
    fn works_mut(&mut self, id: u64) -> Result<&mut Works> {
        self.works
            .get_mut(&id)
            .ok_or_else(|| refusal(WorksRefusal::UnknownWorks))
    }
    fn next_works_id(&self) -> Result<u64> {
        self.works
            .keys()
            .copied()
            .chain(self.works_released.values().map(|r| r.works))
            .chain(self.works_pending.iter().map(|r| r.works))
            .filter(|id| *id > WORKS_ID_BASE)
            .max()
            .unwrap_or(WORKS_ID_BASE)
            .checked_add(1)
            .ok_or_else(|| error("works id overflow"))
    }

    /// 「施設を建てる」の見積り (read only).
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    pub fn quote_works(
        &self,
        region: &Region,
        economy: &crate::Economy,
        kind: WorksKind,
        position: Position,
        grams_per_day: u64,
        temperature_c: Option<u32>,
        furnace: Option<FurnaceInput>,
        kiln: Option<KilnForm>,
    ) -> Result<WorksQuote> {
        if matches!(kind, WorksKind::SuperphosphateWorks) {
            return Err(refusal(WorksRefusal::InvalidSuperphosphate));
        }
        if matches!(kind, WorksKind::AmmoniumSulfateWorks) {
            return Err(refusal(WorksRefusal::InvalidAmmoniumSulfate));
        }
        self.quote_works_inner(
            region,
            economy,
            kind,
            position,
            grams_per_day,
            temperature_c,
            furnace,
            kiln,
            None,
            None,
            None,
        )
    }

    /// ACID2d-1 「過リン酸石灰工場」の見積り (read only).
    pub fn quote_superphosphate_works(
        &self,
        region: &Region,
        economy: &crate::Economy,
        position: Position,
        grams_per_day: u64,
        input: SuperphosphateInput,
    ) -> Result<WorksQuote> {
        self.quote_works_inner(
            region,
            economy,
            WorksKind::SuperphosphateWorks,
            position,
            grams_per_day,
            None,
            None,
            None,
            Some(input),
            None,
            None,
        )
    }

    /// FAT1d 「石けん工場」 quote (read only).
    pub fn quote_soap_works(
        &self,
        region: &Region,
        economy: &crate::Economy,
        position: Position,
        soap: SoapInput,
    ) -> Result<WorksQuote> {
        let rate_g = soap.batch_fat_grams.div_ceil(4);
        self.quote_works_inner(
            region,
            economy,
            WorksKind::SoapWorks,
            position,
            rate_g,
            None,
            None,
            None,
            None,
            Some(soap),
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn quote_works_inner(
        &self,
        region: &Region,
        economy: &crate::Economy,
        kind: WorksKind,
        position: Position,
        grams_per_day: u64,
        temperature_c: Option<u32>,
        furnace: Option<FurnaceInput>,
        kiln: Option<KilnForm>,
        superphosphate: Option<SuperphosphateInput>,
        soap: Option<SoapInput>,
        ammonium_sulfate: Option<AmmoniumSulfateInput>,
    ) -> Result<WorksQuote> {
        self.check_region(region)?;
        let settings = WorksSettings::bundled()?;
        let soap = match (kind, soap) {
            (WorksKind::SoapWorks, Some(s)) => Some(soap::checked_soap(settings, s)?),
            (WorksKind::SoapWorks, None) => return Err(refusal(WorksRefusal::InvalidSoap)),
            (_, None) => None,
            (_, Some(_)) => return Err(refusal(WorksRefusal::InvalidSoap)),
        };
        let grams_per_day = soap.map_or(grams_per_day, |s| s.batch_fat_grams.div_ceil(4));
        if grams_per_day == 0 || grams_per_day > settings.max_grams_per_day {
            return Err(refusal(WorksRefusal::InvalidRate));
        }
        // ELEC3d: the smallest day of the copper refineries.
        let least_kg = match kind {
            WorksKind::FireRefinery => settings.fire_refinery.min_kg_per_day,
            WorksKind::ElectrolyticRefinery => settings.electrolytic_refinery.min_kg_per_day,
            _ => 0.0,
        };
        if (grams_per_day as f64) < least_kg * 1000.0 {
            return Err(refusal(WorksRefusal::InvalidRate));
        }
        let cell = region
            .truth()
            .terrain()
            .cell_at(position)
            .ok_or_else(|| refusal(WorksRefusal::NotLand))?;
        let land = self
            .environment
            .world_grid()
            .and_then(|g| g.land_cell_at(position))
            .is_some();
        let camp_cell = match kind {
            WorksKind::LoggingCamp => {
                if region.forest_cell(cell)?.woodland_m2 == 0 {
                    return Err(refusal(WorksRefusal::NoForest));
                }
                Some(cell)
            }
            _ => {
                if !land {
                    return Err(refusal(WorksRefusal::NotLand));
                }
                None
            }
        };
        let temperature = match kind {
            WorksKind::CharcoalKiln => {
                let t = temperature_c.ok_or_else(|| refusal(WorksRefusal::InvalidTemperature))?;
                if !kiln_temperatures(&region.forest_wood_sample()?)?.contains(&t) {
                    return Err(refusal(WorksRefusal::InvalidTemperature));
                }
                Some(t)
            }
            _ => None,
        };
        let furnace = match kind {
            WorksKind::BlastFurnace => {
                let f = furnace.ok_or_else(|| refusal(WorksRefusal::InvalidFurnace))?;
                Some(checked_furnace(settings, f)?)
            }
            _ => None,
        };
        let stove_silver = match kind {
            WorksKind::BlastFurnace => Some(settings.stove_silver(grams_per_day)?),
            _ => None,
        };
        // CER1d: the glassworks' batch and fuel, the lime kiln's fuel.
        let kiln = match (kind, kiln) {
            (WorksKind::Glassworks, Some(KilnForm::Glass(g))) => {
                Some(KilnForm::Glass(checked_batch(settings, g)?))
            }
            (WorksKind::LimeKiln, Some(KilnForm::Lime(f))) => Some(KilnForm::Lime(f)),
            (WorksKind::PorcelainKiln, Some(KilnForm::Porcelain(p))) => {
                Some(KilnForm::Porcelain(checked_porcelain(settings, p)?))
            }
            (WorksKind::Glassworks | WorksKind::LimeKiln | WorksKind::PorcelainKiln, _) => {
                return Err(refusal(WorksRefusal::InvalidKiln));
            }
            (_, None) => None,
            (_, Some(_)) => return Err(refusal(WorksRefusal::InvalidKiln)),
        };
        let superphosphate = match (kind, superphosphate) {
            (WorksKind::SuperphosphateWorks, Some(sp)) => Some(
                superphosphate::checked_superphosphate(settings, grams_per_day, sp)?,
            ),
            (WorksKind::SuperphosphateWorks, None) => {
                return Err(refusal(WorksRefusal::InvalidSuperphosphate));
            }
            (_, None) => None,
            (_, Some(_)) => return Err(refusal(WorksRefusal::InvalidSuperphosphate)),
        };
        let ammonium_sulfate = match (kind, ammonium_sulfate) {
            (WorksKind::AmmoniumSulfateWorks, Some(asw)) => Some(
                ammonium_sulfate::checked_ammonium_sulfate(settings, grams_per_day, asw)?,
            ),
            (WorksKind::AmmoniumSulfateWorks, None) => {
                return Err(refusal(WorksRefusal::InvalidAmmoniumSulfate));
            }
            (_, None) => None,
            (_, Some(_)) => return Err(refusal(WorksRefusal::InvalidAmmoniumSulfate)),
        };
        let regenerative_silver = match kind {
            WorksKind::Glassworks => Some(settings.regenerative_silver(grams_per_day)?),
            _ => None,
        };
        let scrubber_silver = match kind {
            WorksKind::CokeOvens => Some(settings.scrubber_silver(grams_per_day)?),
            _ => None,
        };
        // HP1d.1: an ammonium sulfate works on liquid ammonia is sized by
        // the liquor holding its ammonia.
        let sized = match ammonium_sulfate {
            Some(a) => liquor_equivalent_grams(grams_per_day, a.feed)?,
            None => grams_per_day,
        };
        let mut construction = settings.construction_silver(kind, sized)?;
        if furnace.is_some_and(|f| f.stove) {
            construction = construction
                .checked_add(stove_silver.unwrap_or(0))
                .ok_or_else(|| error("construction overflow"))?;
        }
        let crew = settings.crew(kind, sized)?;
        Ok(WorksQuote {
            kind,
            position,
            cell: camp_cell,
            grams_per_day,
            temperature_c: temperature,
            construction_silver: construction,
            crew_count: crew,
            wages_per_day: economy.labor_quote(crew)?,
            upkeep_per_day: settings.upkeep_per_day(construction)?,
            furnace,
            stove_silver,
            kiln,
            regenerative_silver,
            superphosphate,
            scrubber_silver,
            ammonium_sulfate,
            soap,
            power: None,
            chlor_alkali: None,
            ammonia: None,
            nitric: None,
            refinery: None,
            shale_retort: None,
            rubber: None,
            resin: None,
            ferm: None,
            magazine: None,
            pulp_mill: None,
            cs2_works: None,
            viscose: None,
            cuprammonium: None,
        })
    }

    /// 「建設する」: build a works (its construction cost is booked now).
    #[allow(clippy::too_many_arguments)] // The form's inputs and the accounts.
    #[allow(clippy::too_many_arguments)]
    pub fn build_works_in(
        &mut self,
        region: &Region,
        kind: WorksKind,
        position: Position,
        grams_per_day: u64,
        temperature_c: Option<u32>,
        furnace: Option<FurnaceInput>,
        kiln: Option<KilnForm>,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        self.build_works_inner(
            region,
            kind,
            position,
            grams_per_day,
            temperature_c,
            furnace,
            kiln,
            None,
            None,
            None,
            true,
            economy,
            ledger_region,
        )
    }

    pub fn build_soap_works_in(
        &mut self,
        region: &Region,
        position: Position,
        soap: SoapInput,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        self.build_soap_works_with_market(region, position, soap, true, economy, ledger_region)
    }

    /// Planet-layer entry point that defers `ensure_soap_market` to `World`,
    /// which knows every region's city intake water hardness.
    pub fn build_soap_works_for_planet_in(
        &mut self,
        region: &Region,
        position: Position,
        soap: SoapInput,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        self.build_soap_works_with_market(region, position, soap, false, economy, ledger_region)
    }

    #[allow(clippy::too_many_arguments)]
    fn build_soap_works_with_market(
        &mut self,
        region: &Region,
        position: Position,
        soap: SoapInput,
        start_soap_market: bool,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let rate_g = soap.batch_fat_grams.div_ceil(4);
        self.build_works_inner(
            region,
            WorksKind::SoapWorks,
            position,
            rate_g,
            None,
            None,
            None,
            None,
            Some(soap),
            None,
            start_soap_market,
            economy,
            ledger_region,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn build_works_inner(
        &mut self,
        region: &Region,
        kind: WorksKind,
        position: Position,
        grams_per_day: u64,
        temperature_c: Option<u32>,
        furnace: Option<FurnaceInput>,
        kiln: Option<KilnForm>,
        superphosphate: Option<SuperphosphateInput>,
        soap: Option<SoapInput>,
        ammonium_sulfate: Option<AmmoniumSulfateInput>,
        start_soap_market: bool,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_works_inner(
            region,
            economy,
            kind,
            position,
            grams_per_day,
            temperature_c,
            furnace,
            kiln,
            superphosphate,
            soap,
            ammonium_sulfate,
        )?;
        self.insert_quoted_works(region, economy, ledger_region, start_soap_market, quote)
    }

    /// ACID2d-1: build a superphosphate works from `input`.
    pub fn build_superphosphate_works_in(
        &mut self,
        region: &Region,
        position: Position,
        grams_per_day: u64,
        input: SuperphosphateInput,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote =
            self.quote_superphosphate_works(region, economy, position, grams_per_day, input)?;
        self.insert_quoted_works(region, economy, ledger_region, false, quote)
    }

    /// ELEC2d 「見積もる」 for a power house.
    pub fn quote_power_house(
        &self,
        region: &Region,
        economy: &crate::Economy,
        position: Position,
        input: PowerHouseInput,
    ) -> Result<WorksQuote> {
        let input = power_house::checked_power(input)?;
        self.check_land(position)?;
        let wheel = match input.engine {
            chemifacta_core::power::Engine::WaterWheel => {
                let site = water_wheel_site(region, position)?;
                let node = self.water_node_at_works(position)?;
                if self.reach_flow_m3_s(node) <= 0.0 {
                    return Err(refusal(WorksRefusal::NotRiver));
                }
                Some(site)
            }
            _ => None,
        };
        let construction = power_house_silver(input, wheel)?;
        let crew = chemifacta_core::power::settings()
            .map_err(error)?
            .crew(input.engine);
        let mut quote =
            self.electric_quote(economy, WorksKind::PowerHouse, position, construction, crew)?;
        quote.power = Some((input, wheel));
        Ok(quote)
    }

    /// ELEC2d 「見積もる」 for a salt electrolysis works (without its
    /// chamber, which is fitted afterwards).
    pub fn quote_chlor_alkali_works(
        &self,
        economy: &crate::Economy,
        position: Position,
        input: ChlorAlkaliInput,
    ) -> Result<WorksQuote> {
        let input = chlor_alkali::checked_chlor_alkali(input)?;
        self.check_land(position)?;
        let settings = ChlorAlkaliSettings::bundled()?;
        let mut quote = self.electric_quote(
            economy,
            WorksKind::ChlorAlkaliWorks,
            position,
            settings.construction_silver(input)?,
            settings.crew(input.cells, None),
        )?;
        quote.chlor_alkali = Some(input);
        Ok(quote)
    }

    fn check_land(&self, position: Position) -> Result<()> {
        if self
            .environment
            .world_grid()
            .and_then(|g| g.land_cell_at(position))
            .is_none()
        {
            return Err(refusal(WorksRefusal::NotLand));
        }
        Ok(())
    }

    fn electric_quote(
        &self,
        economy: &crate::Economy,
        kind: WorksKind,
        position: Position,
        construction: u64,
        crew: u64,
    ) -> Result<WorksQuote> {
        let settings = WorksSettings::bundled()?;
        Ok(WorksQuote {
            kind,
            position,
            cell: None,
            // Their rates follow the forms; 1 is a placeholder.
            grams_per_day: 1,
            temperature_c: None,
            construction_silver: construction,
            crew_count: crew,
            wages_per_day: economy.labor_quote(crew)?,
            upkeep_per_day: settings.upkeep_per_day(construction)?,
            furnace: None,
            stove_silver: None,
            kiln: None,
            regenerative_silver: None,
            superphosphate: None,
            scrubber_silver: None,
            ammonium_sulfate: None,
            soap: None,
            power: None,
            chlor_alkali: None,
            ammonia: None,
            nitric: None,
            refinery: None,
            shale_retort: None,
            rubber: None,
            resin: None,
            ferm: None,
            magazine: None,
            pulp_mill: None,
            cs2_works: None,
            viscose: None,
            cuprammonium: None,
        })
    }

    /// 「建設する」 for a power house.
    pub fn build_power_house_in(
        &mut self,
        region: &Region,
        position: Position,
        input: PowerHouseInput,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_power_house(region, economy, position, input)?;
        self.insert_quoted_works(region, economy, ledger_region, false, quote)
    }

    /// 「建設する」 for a salt electrolysis works.
    pub fn build_chlor_alkali_works_in(
        &mut self,
        region: &Region,
        position: Position,
        input: ChlorAlkaliInput,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_chlor_alkali_works(economy, position, input)?;
        self.insert_quoted_works(region, economy, ledger_region, false, quote)
    }

    /// ELEC3d 「粗銅を買い入れる」: whether an electrolytic refinery buys the blister it lacks.
    pub fn set_electrolytic_blister_purchase(&mut self, id: u64, buy: bool) -> Result<()> {
        let works = self.works_mut(id)?;
        let state = works
            .electrolytic
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::UnknownWorks))?;
        state.buy_blister = buy;
        Ok(())
    }

    /// ELEC2d: a steam power house's fuel (from the next day).
    pub fn set_power_house_fuel(&mut self, id: u64, fuel: KilnFuel) -> Result<()> {
        let works = self.works_mut(id)?;
        let state = works
            .power
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidPower))?;
        state.input.fuel = fuel;
        Ok(())
    }

    pub(super) fn insert_quoted_works(
        &mut self,
        region: &Region,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
        start_soap_market: bool,
        quote: WorksQuote,
    ) -> Result<u64> {
        let kind = quote.kind;
        let position = quote.position;
        let grams_per_day = quote.grams_per_day;
        let mut next = self.clone();
        // ENV2: the first nuclear works of a game with nothing nuclear yet.
        if matches!(
            kind,
            WorksKind::UraniumWorks | WorksKind::MonaziteWorks | WorksKind::RadiumRoom
        ) {
            next.start_radon_to_air();
        }
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Construction,
            quote.construction_silver,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        // MET1d-2: the city markets buy pig iron from the first furnace on.
        if kind == WorksKind::BlastFurnace {
            account.ensure_pig_iron_market()?;
        }
        // CER1d: glass and lime from the first glassworks / lime kiln on.
        match kind {
            WorksKind::Glassworks => {
                account.ensure_ware_market(crate::Ware::Glass)?;
            }
            WorksKind::LimeKiln => {
                account.ensure_ware_market(crate::Ware::Lime)?;
            }
            WorksKind::PorcelainKiln => {
                account.ensure_ware_market(crate::Ware::Porcelain)?;
            }
            // ELEC2d: bleaching powder and caustic soda from the first
            // electrolysis works on.
            WorksKind::ChlorAlkaliWorks => {
                account.ensure_ware_market(crate::Ware::BleachingPowder)?;
                account.ensure_ware_market(crate::Ware::Caustic)?;
            }
            // HP1e-2: nitric acid's market from the first nitric works on
            // (once the merchant chemical markets run).
            WorksKind::NitricWorks => {
                account.ensure_nitric_market()?;
            }
            // PET1d: lamp oil, paraffin wax and naphtha from the first
            // refinery on.
            WorksKind::Refinery => {
                account.ensure_ware_market(crate::Ware::LampOil)?;
                account.ensure_ware_market(crate::Ware::ParaffinWax)?;
                account.ensure_ware_market(crate::Ware::Naphtha)?;
            }
            // ORG1f: the dye market from the first alizarin works on.
            WorksKind::AlizarinWorks => {
                account.ensure_ware_market(crate::Ware::Dye)?;
            }
            // POLY1e: rubber goods, ebonite and the port's crude rubber from
            // the first rubber works on.
            WorksKind::RubberWorks => {
                account.ensure_ware_market(crate::Ware::RubberGoods)?;
                account.ensure_ware_market(crate::Ware::Ebonite)?;
                account.ensure_rubber_import()?;
            }
            // POLY1c-2: the phenolic resin and the casein plastic markets from
            // the first works of each kind on (the milk supply is the planet's).
            WorksKind::PhenolicResinWorks => {
                account.ensure_ware_market(crate::Ware::PhenolicResin)?;
            }
            WorksKind::CaseinPlasticWorks => {
                account.ensure_ware_market(crate::Ware::CaseinPlastic)?;
            }
            // FERM1-2: the acetic acid market is the wood acid's and the
            // vinegar's, one ware; ethanol and pressed yeast from the first
            // distillery on (the crop supply is the planet's).
            // FERM3: the tuber starch's buyers (the works' method may change).
            WorksKind::StarchSugarWorks => {
                account.ensure_ware_market(crate::Ware::Starch)?;
            }
            WorksKind::WoodDistillery | WorksKind::VinegarWorks => {
                account.ensure_ware_market(crate::Ware::AceticAcid)?;
            }
            // FERM2-3: the pharmaceutical and food markets from the first works
            // that makes the ware.
            WorksKind::PharmaWorks => {
                account.ensure_ware_market(crate::Ware::SalicylicAcid)?;
                account.ensure_ware_market(crate::Ware::Aspirin)?;
                account.ensure_ware_market(crate::Ware::Acetanilide)?;
            }
            WorksKind::SolventWorks => {
                account.ensure_ware_market(crate::Ware::Ether)?;
                account.ensure_ware_market(crate::Ware::Chloroform)?;
            }
            WorksKind::SugarRefinery => {
                account.ensure_ware_market(crate::Ware::GranulatedSugar)?;
            }
            // FERM3: the markets from the first works that makes the ware.
            WorksKind::GlueWorks => {
                account.ensure_ware_market(crate::Ware::AnimalGlue)?;
                account.ensure_ware_market(crate::Ware::EdibleGelatin)?;
            }
            WorksKind::PreservingWorks => {
                account.ensure_ware_market(crate::Ware::PreservedFood)?;
            }
            // ADV1e: the buyers of the advanced materials from the first works
            // that makes the ware.
            WorksKind::AccumulatorWorks => {
                account.ensure_ware_market(crate::Ware::Accumulator)?;
            }
            WorksKind::PhotoWorks => {
                account.ensure_ware_market(crate::Ware::PhotoPaper)?;
            }
            WorksKind::AluminiumWorks => {
                account.ensure_ware_market(crate::Ware::Aluminium)?;
            }
            WorksKind::SiliconFurnaceWorks => {
                account.ensure_ware_market(crate::Ware::SiliconMetal)?;
                account.ensure_ware_market(crate::Ware::SiliconCarbide)?;
            }
            WorksKind::ChlorosilaneWorks => {
                account.ensure_ware_market(crate::Ware::Chlorosilane)?;
            }
            // NUC1e: the buyers of the ore works' products.
            WorksKind::UraniumWorks => {
                account.ensure_ware_market(crate::Ware::UraniumYellow)?;
            }
            WorksKind::MonaziteWorks => {
                account.ensure_ware_market(crate::Ware::ThoriumNitrate)?;
                account.ensure_ware_market(crate::Ware::RareEarthOxalate)?;
            }
            WorksKind::RadiumRoom => {
                account.ensure_ware_market(crate::Ware::RadiumChloride)?;
            }
            WorksKind::AlcoholDistillery => {
                account.ensure_ware_market(crate::Ware::Ethanol)?;
                account.ensure_ware_market(crate::Ware::PressedYeast)?;
            }
            // POLY1d-2: the regenerated cellulose fiber & film markets from the first spinning works on.
            WorksKind::ViscoseWorks => {
                account.ensure_ware_market(crate::Ware::RayonFiber)?;
                account.ensure_ware_market(crate::Ware::Cellophane)?;
            }
            WorksKind::CuprammoniumWorks => {
                account.ensure_ware_market(crate::Ware::RayonFiber)?;
            }
            // ELEC3d: the refined copper's and the bluestone's markets from the first
            // electrolytic refinery on.
            WorksKind::ElectrolyticRefinery => {
                account.ensure_ware_market(crate::Ware::RefinedCopper)?;
                account.ensure_ware_market(crate::Ware::Bluestone)?;
            }
            // MET3a-2: lead bullion's market from the first lead works on.
            WorksKind::LeadReverberatoryWorks | WorksKind::LeadBlastFurnaceWorks => {
                account.ensure_ware_market(crate::Ware::Lead)?;
            }
            // MET4: zinc's market from the first zinc smelter on.
            WorksKind::ZincSmelterWorks => {
                account.ensure_ware_market(crate::Ware::Zinc)?;
            }
            // MET5: the markets of tin, bronze, tinplate, mercury and vermilion.
            WorksKind::TinSmelterWorks => {
                account.ensure_ware_market(crate::Ware::Tin)?;
            }
            WorksKind::BronzeFoundry => {
                account.ensure_ware_market(crate::Ware::Bronze)?;
            }
            WorksKind::TinplateWorks => {
                account.ensure_ware_market(crate::Ware::Tinplate)?;
            }
            WorksKind::MercuryWorks => {
                account.ensure_ware_market(crate::Ware::Mercury)?;
                account.ensure_ware_market(crate::Ware::Vermilion)?;
            }
            // MET3b-2: the lead and litharge markets from the first silver refinery on.
            WorksKind::SilverRefinery => {
                account.ensure_ware_market(crate::Ware::Lead)?;
                account.ensure_ware_market(crate::Ware::Litharge)?;
            }
            WorksKind::SoapWorks if start_soap_market && !account.soap_market_started() => {
                let h = next
                    .environment
                    .intakes()
                    .first()
                    .and_then(|i| {
                        next.environment
                            .water_hardness_caco3_mg_l(i.water_node)
                            .ok()
                            .flatten()
                    })
                    .unwrap_or(0.0);
                account.ensure_soap_market(BTreeMap::from([(1, h)]))?;
            }
            _ => {}
        }
        let id = next.next_works_id()?;
        let chlor_alkali = match quote.chlor_alkali {
            Some(input) => {
                let (anodes, charge) = chlor_alkali::new_anodes(input)?;
                next.works_account.inputs.add_lot(&anodes)?;
                Some(ChlorAlkaliState {
                    input,
                    chamber_floor_m2: None,
                    anode_charge_left_c: charge,
                    anodes,
                })
            }
            None => None,
        };
        let nitric = match quote.nitric {
            Some(input) => Some(NitricWorksState {
                input,
                gauze_days_left: match input.method {
                    chemifacta_core::nitric::plant::NitricMethod::Retort => 0,
                    chemifacta_core::nitric::plant::NitricMethod::Oxidation => {
                        NitricSettings::bundled()?.gauze_life_days
                    }
                },
            }),
            None => None,
        };
        let refinery = quote.refinery.map(|input| RefineryState {
            input,
            bund: false,
            lightning_conductor: false,
        });
        let shale_retort = quote.shale_retort.map(|input| ShaleRetortState { input });
        let rubber = quote.rubber.map(|cure| RubberState { cure });
        let resin = quote.resin;
        let ferm = quote.ferm;
        let magazine = quote.magazine.map(MagazineState::new);
        let ammonia = match quote.ammonia {
            Some(input) => {
                let kg = ammonia::charge_kg(&input, grams_per_day)?;
                let catalyst =
                    chemifacta_core::high_pressure::plant::fused_catalyst_lot(kg, elements()?)
                        .map_err(error)?;
                next.works_account.inputs.add_lot(&catalyst)?;
                Some(AmmoniaWorksState {
                    input,
                    catalyst,
                    catalyst_days_left: AmmoniaSettings::bundled()?.catalyst_life_days,
                })
            }
            None => None,
        };
        let electrolytic = if kind == WorksKind::ElectrolyticRefinery {
            let state = ElectrolyticState::new(grams_per_day)?;
            next.works_account.inputs.add_lot(&state.bath)?;
            next.works_account.inputs.add_lot(&state.starter)?;
            Some(state)
        } else {
            None
        };
        let nuc = if matches!(
            kind,
            WorksKind::UraniumWorks | WorksKind::MonaziteWorks | WorksKind::RadiumRoom
        ) {
            Some(NucWorksState::new(&WorksSettings::bundled()?.nuc1))
        } else {
            None
        };

        // ECON3c.1: the merchants' prices are copied into the region's save with
        // its first works; a region that already has works without them is an
        // older save and keeps the earlier prices.
        if next.input_prices.is_none() {
            next.input_prices = Some(if next.works.is_empty() {
                WorksInputPrices::current()?
            } else {
                WorksInputPrices::earlier()?
            });
        }
        next.works.insert(
            id,
            Works {
                id,
                kind,
                position,
                cell: quote.cell,
                grams_per_day,
                temperature_c: quote.temperature_c,
                crew_count: quote.crew_count,
                construction_silver: quote.construction_silver,
                start_day: account.day() + 1,
                enabled: true,
                crew_ready_day: None,
                camp: (quote.kind == WorksKind::LoggingCamp).then_some(CampState {
                    auto_move: true,
                    home: quote.position,
                    moved: None,
                }),
                rate_change: None,
                reason: None,
                processed_grams: 0,
                last: None,
                furnace: quote.furnace.map(|f| FurnaceState {
                    fuel: f.fuel,
                    limestone_kg_per_t: f.limestone_kg_per_t,
                    stove: f.stove,
                    blast_c: f.blast_c,
                    hold_up: None,
                }),
                glassworks: match quote.kiln {
                    Some(KilnForm::Glass(input)) => Some(GlassworksState {
                        furnace: chemifacta_core::kiln::GlassFurnace::Crucible,
                        input,
                    }),
                    _ => None,
                },
                lime_fuel: match quote.kiln {
                    Some(KilnForm::Lime(f)) => Some(f),
                    _ => None,
                },
                porcelain: match quote.kiln {
                    Some(KilnForm::Porcelain(p)) => Some(p),
                    _ => None,
                },
                wet_copper: (kind == WorksKind::WetCopperWorks).then(WetCopperState::default),
                lead_reverberatory: (kind == WorksKind::LeadReverberatoryWorks)
                    .then(LeadReverberatoryState::default),
                zinc_smelter: (kind == WorksKind::ZincSmelterWorks).then(ZincSmelterState::default),
                // ENV2: a new works runs with the walls' loss partly to the air.
                mercury: (kind == WorksKind::MercuryWorks).then_some(MercuryWorksState {
                    vermilion_share: 0.0,
                    practice: 1,
                }),
                silver_patio: if kind == WorksKind::SilverPatioWorks {
                    Some(SilverPatioState::new(
                        WorksSettings::bundled()?.silver_patio.input(),
                    ))
                } else {
                    None
                },
                lead_blast: (kind == WorksKind::LeadBlastFurnaceWorks)
                    .then(LeadBlastState::default),
                copper_smelter: (kind == WorksKind::CopperSmelterWorks)
                    .then(CopperSmelterState::default),
                silver_refinery: (kind == WorksKind::SilverRefinery)
                    .then(SilverRefineryState::default),
                nuc,
                superphosphate: quote.superphosphate.map(|sp| SuperphosphateState {
                    feed: sp.feed,
                    curing_days: sp.curing_days,
                    den: Vec::new(),
                }),
                ammonium_sulfate: quote.ammonium_sulfate.map(|asw| AmmoniumSulfateState {
                    fuel: asw.fuel,
                    feed: asw.feed,
                    mother_liquor: None,
                }),
                has_scrubber: false,
                soapworks: quote.soap.map(|input| SoapWorksState {
                    input,
                    in_batch: None,
                    recovery: None,
                }),
                power: quote
                    .power
                    .map(|(input, wheel)| PowerHouseState { input, wheel }),
                chlor_alkali,
                ammonia,
                nitric,
                refinery,
                shale_retort,
                rubber,
                resin,
                ferm,
                magazine,
                damaged: None,
                pulp_mill: quote.pulp_mill,
                cs2_works: quote.cs2_works.map(Into::into),
                viscose: quote.viscose,
                cuprammonium: quote.cuprammonium,
                electrolytic,
            },
        );
        next.validate(region)?;
        *self = next;
        *economy = account;
        Ok(id)
    }

    /// MET1d-2: a furnace's fuel, limestone and (with a stove) blast
    /// temperature, from the next day.
    pub fn set_furnace(
        &mut self,
        id: u64,
        fuel: FurnaceFuel,
        limestone_kg_per_t: u32,
        blast_c: Option<u32>,
    ) -> Result<()> {
        let settings = WorksSettings::bundled()?;
        let works = self.works_mut(id)?;
        let state = works
            .furnace
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidFurnace))?;
        let input = checked_furnace(
            settings,
            FurnaceInput {
                fuel,
                limestone_kg_per_t,
                stove: state.stove,
                blast_c: if state.stove {
                    blast_c.or(state.blast_c)
                } else {
                    blast_c
                },
            },
        )?;
        state.fuel = input.fuel;
        state.limestone_kg_per_t = input.limestone_kg_per_t;
        state.blast_c = input.blast_c;
        Ok(())
    }
    /// MET1d-2 「熱風炉をつける」: retrofit a stove (its cost is booked now);
    /// the blast starts at the stove's default temperature.
    pub fn add_stove(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let settings = WorksSettings::bundled()?;
        let mut next = self.clone();
        let works = next.works_mut(id)?;
        let grams = works.grams_per_day;
        let state = works
            .furnace
            .as_mut()
            .filter(|f| !f.stove)
            .ok_or_else(|| refusal(WorksRefusal::InvalidFurnace))?;
        state.stove = true;
        state.blast_c = Some(settings.furnace.default_hot_blast_c);
        let cost = settings.stove_silver(grams)?;
        works.construction_silver = works
            .construction_silver
            .checked_add(cost)
            .ok_or_else(|| error("construction overflow"))?;
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Construction,
            cost,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        *self = next;
        *economy = account;
        Ok(cost)
    }
    /// ACID2d-2 「ガスの洗浄塔を付ける（建設費 %s 銀）」: retrofit a gas
    /// scrubber to coke ovens so volatile free NH3 is washed into `ammonia_liquor`.
    pub fn add_scrubber(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let settings = WorksSettings::bundled()?;
        let mut next = self.clone();
        let works = next.works_mut(id)?;
        if works.kind != WorksKind::CokeOvens || works.has_scrubber {
            return Err(refusal(WorksRefusal::InvalidScrubber));
        }
        works.has_scrubber = true;
        let cost = settings.scrubber_silver(works.grams_per_day)?;
        works.construction_silver = works
            .construction_silver
            .checked_add(cost)
            .ok_or_else(|| error("construction overflow"))?;
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Construction,
            cost,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        *self = next;
        *economy = account;
        Ok(cost)
    }
    /// FAT1e: what the glycerin recovery of a soap works would cost (its
    /// size follows the fat the works is set to take a day).
    pub fn glycerin_recovery_quote(&self, id: u64) -> Result<u64> {
        let works = self
            .works
            .get(&id)
            .ok_or_else(|| refusal(WorksRefusal::UnknownWorks))?;
        let state = works
            .soapworks
            .as_ref()
            .filter(|s| s.recovery.is_none())
            .ok_or_else(|| refusal(WorksRefusal::InvalidGlycerinRecovery))?;
        WorksSettings::bundled()?.glycerin_recovery_silver(state.input.batch_fat_grams.div_ceil(4))
    }
    /// FAT1e 「グリセリンの回収を付ける（建設費 %s 銀）」: fit the recovery to a
    /// soap works. It takes the spent lye from the next batch.
    pub fn add_glycerin_recovery(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let cost = self.glycerin_recovery_quote(id)?;
        let mut next = self.clone();
        let works = next.works_mut(id)?;
        let state = works
            .soapworks
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidGlycerinRecovery))?;
        state.recovery = Some(GlycerinRecovery {
            construction_silver: cost,
            salt: None,
            acid_short: false,
        });
        works.construction_silver = works
            .construction_silver
            .checked_add(cost)
            .ok_or_else(|| error("construction overflow"))?;
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Construction,
            cost,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        // The city markets buy crude glycerin from the first recovery on
        // (they follow the soap market).
        if account.soap_market_started() {
            account.ensure_ware_market(crate::Ware::Glycerin)?;
        }
        *self = next;
        *economy = account;
        Ok(cost)
    }
    /// FAT1e: the pure glycerol of the warehouse's crude glycerin, kg.
    pub fn crude_glycerin_pure_kg(&self) -> Result<f64> {
        match self.works_store.get(GLYCERIN) {
            Some(lot) => {
                chemifacta_core::soap::recovery::glycerol_kg(lot, elements()?).map_err(error)
            }
            None => Ok(0.0),
        }
    }
    /// ELEC2d: a bleaching powder sale's quality (its available chlorine,
    /// mass fraction), as the market reads it.
    pub fn bleach_grades(&self) -> Result<BTreeMap<String, f64>> {
        let Some(lot) = self.works_store.get(BLEACHING_POWDER) else {
            return Ok(BTreeMap::new());
        };
        let fraction = chemifacta_core::electro::chlor_alkali::bleach::available_chlorine_fraction(
            lot,
            elements()?,
        )
        .map_err(error)?;
        Ok(BTreeMap::from([(
            crate::AVAILABLE_CHLORINE.to_owned(),
            fraction,
        )]))
    }
    /// ELEC2d: the pure NaOH of a caustic warehouse item, kg (its
    /// hydroxide).
    pub fn caustic_naoh_kg(&self, item: &str) -> Result<f64> {
        ensure(
            item == CAUSTIC_LIQUOR || item == CAUSTIC_SODA,
            "not caustic soda",
        )?;
        let Some(lot) = self.works_store.get(item) else {
            return Ok(0.0);
        };
        let oh: f64 = lot
            .components
            .iter()
            .map(|c| match c {
                Component::Chemical { formula, mol, .. } if formula == "OH-" => *mol,
                _ => 0.0,
            })
            .sum();
        Ok(oh
            * chemifacta_core::metallurgy::lot::species_molar_mass_formula("NaOH", elements()?)
                .map_err(error)?)
    }
    /// ELEC2d 「市場で売る」: the whole of a warehouse item leaves as sold.
    pub fn take_item_for_sale(&mut self, item: &str, empty: WorksRefusal) -> Result<Lot> {
        let lot = self
            .works_store
            .remove(item)
            .ok_or_else(|| refusal(empty))?;
        self.works_places.remove(item);
        self.works_account.sold.add_lot(&lot)?;
        Ok(lot)
    }
    /// ECON5: `kg` of a raw works item leaves as sold, from the places of
    /// the cheapest haul to the city.
    pub(super) fn take_item_kg_for_sale(
        &mut self,
        region: &Region,
        item: &str,
        kg: f64,
    ) -> Result<()> {
        let plan = self.item_to_city(region, item, kg)?;
        let lot = self
            .store_take_parts(item, &plan.parts)?
            .ok_or_else(|| refusal(WorksRefusal::NoRawGoods))?;
        self.works_account.sold.add_lot(&lot)?;
        Ok(())
    }
    /// MET1d-2: kg of pig iron in the warehouse.
    pub fn pig_iron_kg(&self) -> Result<f64> {
        self.works_item_kg(PIG_IRON)
    }
    /// MET1d-2 「市場で売る」: the warehouse's whole pig iron leaves as sold
    /// (the economy is credited by the caller in the same operation).
    pub fn take_pig_iron_for_sale(&mut self) -> Result<Lot> {
        let lot = self
            .works_store
            .remove(PIG_IRON)
            .ok_or_else(|| refusal(WorksRefusal::NoPigIron))?;
        self.works_places.remove(PIG_IRON);
        self.works_account.sold.add_lot(&lot)?;
        Ok(lot)
    }
    /// MET1d-3 (Q1 B): the freight, silver, of up to `kg` of an item from
    /// its places to the city (the places of the cheapest haul first), and
    /// the parts. Refused when a place holding the item has no road.
    pub fn item_to_city(&self, region: &Region, item: &str, kg: f64) -> Result<ItemPlan> {
        if let Some(kind) = ExplosiveKind::from_code(item) {
            return self.explosive_to_city(region, kind, kg);
        }
        let mut road = self.haul(region)?;
        let city = road.city;
        let held = self.works_item_kg(item)?;
        let plan = self.plan_item(&mut road, region, item, kg.min(held), city)?;
        ensure(
            plan.kg >= kg.min(held) * (1.0 - 1e-12),
            "a place of the item has no road to the city",
        )?;
        Ok(plan)
    }
    /// MET1d-3 (decision 2): take up to `kg` of a shippable works item for
    /// another region, from the places of the cheapest haul to the city.
    pub(super) fn ship_works_item(&mut self, region: &Region, item: &str, kg: f64) -> Result<Lot> {
        let lot = if let Some(kind) = ExplosiveKind::from_code(item) {
            self.take_explosive_for_shipment(region, kind, kg)?
        } else {
            let plan = self.item_to_city(region, item, kg)?;
            self.store_take_parts(item, &plan.parts)?
                .ok_or_else(|| error("no such warehouse item"))?
        };
        self.works_account.shipped.add_lot(&lot)?;
        Ok(lot)
    }
    /// MET1d-3 (decision 2): a works item arrived from another region, at
    /// the city.
    pub fn receive_works_item(&mut self, item: &str, lot: &Lot) -> Result<()> {
        ensure(is_item(item), "works item")?;
        self.works_account.received.add_lot(lot)?;
        if let Some(kind) = ExplosiveKind::from_code(item)
            && let Some(excess) = self.store_explosive_in_magazines(kind, lot.clone())?
        {
            return self.store_add_at(item, excess, None);
        }
        if ExplosiveKind::from_code(item).is_some() {
            return Ok(());
        }
        self.store_add_at(item, lot.clone(), None)
    }
    /// MET1d-3: replace (or, None, remove) a warehouse lot.
    pub(super) fn set_warehouse_lot(&mut self, key: &LotKey, lot: Option<MineYard>) {
        match (key, lot) {
            (LotKey::Mine(id), Some(y)) => {
                self.depot_lots.insert(*id, y);
            }
            (LotKey::Mine(id), None) => {
                self.depot_lots.remove(id);
            }
            (LotKey::Seam(id, seam), Some(y)) => {
                self.depot_seam_lots
                    .entry(*id)
                    .or_default()
                    .insert(seam.clone(), y);
            }
            (LotKey::Seam(id, seam), None) => {
                if let Some(m) = self.depot_seam_lots.get_mut(id) {
                    m.remove(seam);
                    if m.is_empty() {
                        self.depot_seam_lots.remove(id);
                    }
                }
            }
            (LotKey::Received(k), Some(y)) => {
                self.received_lots.insert(k.clone(), y);
            }
            (LotKey::Received(k), None) => {
                self.received_lots.remove(k);
            }
        }
    }
    /// MET1d-3: the silver of the freight of the whole pig iron to the city
    /// market.
    pub fn pig_iron_sale_freight(&self, region: &Region) -> Result<u64> {
        let kg = self.pig_iron_kg()?;
        if kg <= 0.0 {
            return Ok(0);
        }
        charge_value(self.item_to_city(region, PIG_IRON, kg)?.freight)
    }

    /// Change a works' daily amount from the next day (MET1d-1.1, design
    /// 「追加 2」2: 「次の日から新しい量で動かします。」; unlike a mine's, the
    /// works' crew is re-formed by the next day [simplification]). Returns
    /// the first day of the new amount.
    pub fn set_works_rate(&mut self, id: u64, grams_per_day: u64) -> Result<u64> {
        let settings = WorksSettings::bundled()?;
        if grams_per_day == 0 || grams_per_day > settings.max_grams_per_day {
            return Err(refusal(WorksRefusal::InvalidRate));
        }
        let today = self.day + 1;
        let works = self.works_mut(id)?;
        if DyestuffWorksSettings::bundled()?.size(works.kind).is_some() {
            dyestuff::checked_dyestuff(works.kind, grams_per_day)?;
        }
        if matches!(
            works.kind,
            WorksKind::PowerHouse
                | WorksKind::ChlorAlkaliWorks
                | WorksKind::AmmoniaWorks
                | WorksKind::NitricWorks
                | WorksKind::ShaleRetortWorks
                | WorksKind::Refinery
                | WorksKind::RubberWorks
                | WorksKind::PowderMagazine
        ) || works.kind.is_resin()
            || works.kind.is_ferm()
            || works.kind.is_ferm2()
        {
            return Err(refusal(WorksRefusal::InvalidRate));
        }
        if works.kind == WorksKind::SuperphosphateWorks
            && (grams_per_day < settings.superphosphate.min_grams_per_day
                || grams_per_day > settings.superphosphate.max_grams_per_day)
        {
            return Err(refusal(WorksRefusal::InvalidRate));
        }
        // HP1d.1: an ammonium sulfate works' amount is in its feed's own.
        let sized = match &works.ammonium_sulfate {
            Some(a) => liquor_equivalent_grams(grams_per_day, a.feed)?,
            None => grams_per_day,
        };
        if works.kind == WorksKind::AmmoniumSulfateWorks
            && (sized < settings.ammonium_sulfate.min_grams_per_day
                || sized > settings.ammonium_sulfate.max_grams_per_day)
        {
            return Err(refusal(WorksRefusal::InvalidRate));
        }
        let crew = settings.crew(works.kind, sized)?;
        if grams_per_day == works.grams_per_day {
            works.rate_change = None;
            return Ok(today);
        }
        works.rate_change = Some(WorksRateChange {
            grams_per_day,
            crew_count: crew,
            from_day: today,
        });
        Ok(today)
    }
    /// MET1d-1.1 (design 「追加 2」9): issue `micrograms` of the warehouse's
    /// wood, charcoal or coke to the metallurgy bench as a
    /// composition-preserving lot (it leaves the works' account as issued).
    pub fn issue_works_item(&mut self, item: &str, micrograms: u128) -> Result<Lot> {
        ensure(BENCH_ITEMS.contains(&item), "not a bench item")?;
        let total_kg = self.works_item_kg(item)?;
        let kg = micrograms as f64 / 1e9;
        ensure(
            micrograms > 0 && kg <= total_kg * (1.0 + 1e-12),
            "issue exceeds the warehouse lot",
        )?;
        let lot = self
            .store_take_even(item, kg)?
            .ok_or_else(|| error("no such warehouse lot"))?;
        if item == LIQUOR {
            if !self.works_store.contains_key(LIQUOR) {
                self.liquor_free_nh3_mol = 0.0;
            } else if total_kg > 0.0 {
                let rem = (total_kg - lot_kg(&lot)?).max(0.0) / total_kg;
                self.liquor_free_nh3_mol *= rem;
            }
        }
        self.works_account.issued.add_lot(&lot)?;
        Ok(lot)
    }
    /// A kiln's final temperature (from the next day).
    pub fn set_kiln_temperature(
        &mut self,
        region: &Region,
        id: u64,
        temperature_c: u32,
    ) -> Result<()> {
        let allowed = kiln_temperatures(&region.forest_wood_sample()?)?;
        let works = self.works_mut(id)?;
        ensure(works.kind == WorksKind::CharcoalKiln, "not a kiln")
            .map_err(|_| refusal(WorksRefusal::UnknownWorks))?;
        if !allowed.contains(&temperature_c) {
            return Err(refusal(WorksRefusal::InvalidTemperature));
        }
        works.temperature_c = Some(temperature_c);
        Ok(())
    }
    /// 「休止」: the crew is disbanded; upkeep only.
    pub fn pause_works(&mut self, id: u64) -> Result<()> {
        let works = self.works_mut(id)?;
        works.enabled = false;
        works.crew_ready_day = None;
        works.reason = None;
        Ok(())
    }
    /// 「再開」: the crew is reassembled (OPS1); returns the first working day.
    pub fn resume_works(&mut self, id: u64) -> Result<u64> {
        let today = self.day + 1;
        let days = OperationSettings::bundled()?.crew_reassembly_days;
        let works = self.works_mut(id)?;
        if works.enabled {
            return Ok(works.crew_ready_day.unwrap_or(today).max(today));
        }
        let ready = today + days;
        works.enabled = true;
        works.reason = None;
        works.crew_ready_day = (days > 0).then_some(ready);
        Ok(ready)
    }
    /// Remove a works (its construction cost is not returned). Its released
    /// lots stay in the record.
    pub fn remove_works(&mut self, id: u64) -> Result<()> {
        let works = self
            .works
            .remove(&id)
            .ok_or_else(|| refusal(WorksRefusal::UnknownWorks))?;
        // MET1d-2: a furnace's slag still in the hearth is dug out into the
        // warehouse's slag.
        if let Some(hold_up) = works.furnace.and_then(|f| f.hold_up) {
            self.store_add_at(SLAG, hold_up, Some(works.position))?;
        }
        // ELEC2d: the anodes are broken up on the land.
        if let Some(st) = &works.chlor_alkali {
            self.release_lot(
                works.id,
                "demolish-anodes",
                ReleaseTo::Land,
                works.position,
                st.anodes.clone(),
                self.day,
            )?;
        }
        // HP1d: the catalyst goes to the land.
        if let Some(st) = &works.ammonia {
            self.release_lot(
                works.id,
                "demolish-catalyst",
                ReleaseTo::Land,
                works.position,
                st.catalyst.clone(),
                self.day,
            )?;
        }
        // FAT1d/FAT1e: a soap works' kettle and the recovery's salt leave
        // the works.
        if let Some(st) = works.soapworks {
            self.empty_soap_works(works.id, works.position, st)?;
        }
        // ACID2d-1: release uncured den batches into the warehouse on demolition
        // so element conservation remains intact.
        if let Some(sp) = works.superphosphate {
            for batch in sp.den {
                self.store_add_at(SUPERPHOSPHATE, batch.lot, Some(works.position))?;
            }
        }
        if let Some(ml) = works.ammonium_sulfate.and_then(|s| s.mother_liquor) {
            let stock = chemical_stock(&ml)?;
            self.works_account.emitted.add_stock(&stock)?;
            self.works_pending.push(PendingRelease {
                works: works.id,
                port: "demolish-mother-liquor".into(),
                position: works.position,
                stock,
            });
        }
        // ACID2e: explosives held inside a demolished magazine are released
        // to land to preserve mass accounting.
        if let Some(mag) = works.magazine {
            for (port, lot) in [
                ("demolish-black-powder", mag.black_powder),
                ("demolish-dynamite", mag.dynamite),
            ] {
                if let Some(lot) = lot {
                    self.release_lot(
                        works.id,
                        port,
                        ReleaseTo::Land,
                        works.position,
                        lot,
                        self.day,
                    )?;
                }
            }
        }
        Ok(())
    }
    /// 「副産物を処分する」: pay the disposal of the tar and ammonia liquor in
    /// the warehouse and release them at the warehouse: the liquor (water
    /// and ammonia) into the environment on the next day, the tar as a
    /// released lot on the land [simplification, decision Q5]. Returns the
    /// silver paid.
    pub fn dispose_works_byproducts(
        &mut self,
        region: &Region,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let cost = self.byproduct_disposal_silver()?;
        if BYPRODUCTS
            .iter()
            .all(|i| !self.works_store.contains_key(*i))
        {
            return Err(refusal(WorksRefusal::NoByproducts));
        }
        let warehouse = self.warehouse_node(region)?;
        let position = self
            .logistics
            .network()
            .nodes()
            .get(&warehouse)
            .map(|n| n.position)
            .ok_or_else(|| error("warehouse position"))?;
        let mut next = self.clone();
        let mut account = economy.clone();
        if cost > 0 {
            account.expense_in(
                LedgerCategory::Disposal,
                cost,
                crate::saved::LEDGER_DISPOSAL,
                ledger_region,
            )?;
        }
        let day = next.day + 1;
        // MET1d-3: each place's share is released where it lies (the city's
        // under the old port names).
        for item in std::iter::once(TAR).chain(TAR_PRODUCT_BYPRODUCTS) {
            let prefix = format!("disposal-{}", item.replace('_', "-"));
            for (place, part) in next.split_by_place(item)? {
                let (port, at) = place_port(&prefix, place, position);
                next.release_lot(0, &port, ReleaseTo::Land, at, part, day)?;
            }
        }
        for (place, liquor) in next.split_by_place(LIQUOR)? {
            let stock = chemical_stock(&liquor)?;
            next.works_account.emitted.add_stock(&stock)?;
            next.works_pending.push(PendingRelease {
                works: 0,
                port: "disposal-liquor".into(),
                position: place.unwrap_or(position),
                stock,
            });
        }
        next.liquor_free_nh3_mol = 0.0;
        next.validate(region)?;
        *self = next;
        *economy = account;
        Ok(cost)
    }

    /// ACID2d-2 「タールを処分する」: dispose only `tar` from the warehouse onto land.
    pub fn dispose_works_tar(
        &mut self,
        region: &Region,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        self.dispose_works_solid_item(TAR, WorksRefusal::NoTar, region, economy, ledger_region)
    }

    /// ACID2d-2 「アンモニア水を処分する」: dispose only `ammonia_liquor` to water.
    pub fn dispose_works_liquor(
        &mut self,
        region: &Region,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let cost = self.liquor_disposal_silver()?;
        if !self.works_store.contains_key(LIQUOR) {
            return Err(refusal(WorksRefusal::NoLiquor));
        }
        let warehouse = self.warehouse_node(region)?;
        let position = self
            .logistics
            .network()
            .nodes()
            .get(&warehouse)
            .map(|n| n.position)
            .ok_or_else(|| error("warehouse position"))?;
        let mut next = self.clone();
        let mut account = economy.clone();
        if cost > 0 {
            account.expense_in(
                LedgerCategory::Disposal,
                cost,
                crate::saved::LEDGER_DISPOSAL,
                ledger_region,
            )?;
        }
        for (place, liquor) in next.split_by_place(LIQUOR)? {
            let stock = chemical_stock(&liquor)?;
            next.works_account.emitted.add_stock(&stock)?;
            next.works_pending.push(PendingRelease {
                works: 0,
                port: "disposal-liquor".into(),
                position: place.unwrap_or(position),
                stock,
            });
        }
        next.liquor_free_nh3_mol = 0.0;
        next.validate(region)?;
        *self = next;
        *economy = account;
        Ok(cost)
    }

    /// MET1d-2b 「スラグを処分する」: the warehouse's slag is dumped on the
    /// ground at the warehouse (a released lot, as the disposed tar) and the
    /// cost is paid (ledger 「廃棄物の処分」). The slag held in a hearth is
    /// not touched.
    pub fn dispose_works_slag(
        &mut self,
        region: &Region,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        self.dispose_works_solid_item(SLAG, WorksRefusal::NoSlag, region, economy, ledger_region)
    }

    pub(super) fn dispose_works_solid_item(
        &mut self,
        item: &str,
        empty_refusal: WorksRefusal,
        region: &Region,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let cost = charge_value(self.works_item_kg(item)? * bundled_costs()?.solid_waste_per_kg)?;
        if !self.works_store.contains_key(item) {
            return Err(refusal(empty_refusal));
        }
        let warehouse = self.warehouse_node(region)?;
        let position = self
            .logistics
            .network()
            .nodes()
            .get(&warehouse)
            .map(|n| n.position)
            .ok_or_else(|| error("warehouse position"))?;
        let mut next = self.clone();
        let mut account = economy.clone();
        if cost > 0 {
            account.expense_in(
                LedgerCategory::Disposal,
                cost,
                crate::saved::LEDGER_DISPOSAL,
                ledger_region,
            )?;
        }
        let day = next.day + 1;
        let port_prefix = format!("disposal-{}", item.replace('_', "-"));
        for (place, part) in next.split_by_place(item)? {
            let (port, at) = place_port(&port_prefix, place, position);
            next.release_lot(0, &port, ReleaseTo::Land, at, part, day)?;
        }
        next.validate(region)?;
        *self = next;
        *economy = account;
        Ok(cost)
    }

    /// Add `lot` to a warehouse item, lying at `place` (None: the city).
    pub(super) fn store_add_at(
        &mut self,
        item: &str,
        lot: Lot,
        place: Option<Position>,
    ) -> Result<()> {
        if lot.components.is_empty() {
            return Ok(());
        }
        let kg = lot_kg(&lot)?;
        let places = self.item_places(item)?;
        let next = match self.works_store.remove(item) {
            Some(held) if item == HEAVY_OIL => held.merged(&as_held(lot, &held)).map_err(error)?,
            Some(held) => held.merged(&lot).map_err(error)?,
            None => lot,
        };
        let total = lot_kg(&next)?;
        self.works_store.insert(item.to_owned(), next);
        self.set_places(
            item,
            haul::normalized(&haul::with_part(&places, place, kg), total),
        );
        Ok(())
    }
    /// MET1d-3: where a warehouse item lies (kg by place, summing to the
    /// item's mass); empty when the item is not held.
    pub fn item_places(&self, item: &str) -> Result<Vec<HeldAt>> {
        let Some(lot) = self.works_store.get(item) else {
            return Ok(Vec::new());
        };
        let total = lot_kg(lot)?;
        Ok(haul::normalized(
            self.works_places.get(item).map_or(&[][..], Vec::as_slice),
            total,
        ))
    }
    /// Remove a whole item from the warehouse, split by the places it lies
    /// at (in the places' order; the last place takes the rest).
    fn split_by_place(&mut self, item: &str) -> Result<Vec<(Option<Position>, Lot)>> {
        let places = self.item_places(item)?;
        let Some(mut lot) = self.works_store.remove(item) else {
            return Ok(Vec::new());
        };
        self.works_places.remove(item);
        let mut out = Vec::new();
        let mut left: f64 = places.iter().map(|p| p.kg).sum();
        for (i, p) in places.iter().enumerate() {
            if i + 1 == places.len() || left <= 0.0 {
                out.push((p.position, lot));
                return Ok(out);
            }
            let (part, rest) = lot.split(p.kg / left).map_err(error)?;
            left -= p.kg;
            out.push((p.position, part));
            lot = rest;
        }
        out.push((None, lot));
        Ok(out)
    }
    /// Record an item's places; an item all at the city has no entry (the
    /// form of saves from before MET1d-3).
    fn set_places(&mut self, item: &str, places: Vec<HeldAt>) {
        if places.iter().all(|p| p.position.is_none()) {
            self.works_places.remove(item);
        } else {
            self.works_places.insert(item.to_owned(), places);
        }
    }
    /// Take the planned parts of an item (each part from its place).
    pub(super) fn store_take_parts(
        &mut self,
        item: &str,
        parts: &[(Option<Position>, f64)],
    ) -> Result<Option<Lot>> {
        let kg: f64 = parts.iter().map(|p| p.1).sum();
        let places = self.item_places(item)?;
        let taken = self.store_take(item, kg)?;
        match self.works_store.get(item) {
            Some(rest) => {
                let total = lot_kg(rest)?;
                self.set_places(
                    item,
                    haul::normalized(&haul::without_parts(&places, parts), total),
                );
            }
            None => {
                self.works_places.remove(item);
            }
        }
        Ok(taken)
    }
    /// Take up to `kg` of an item evenly from every place (the bench's
    /// grams [simplification: no freight for a laboratory sample]).
    fn store_take_even(&mut self, item: &str, kg: f64) -> Result<Option<Lot>> {
        let places = self.item_places(item)?;
        let taken = self.store_take(item, kg)?;
        match self.works_store.get(item) {
            Some(rest) => {
                let total = lot_kg(rest)?;
                self.set_places(item, haul::normalized(&places, total));
            }
            None => {
                self.works_places.remove(item);
            }
        }
        Ok(taken)
    }
    /// The parts of up to `kg` of an item to bring to `to`: from the places
    /// of the cheapest haul first (places without a road left out), with
    /// the freight in silver.
    pub(super) fn plan_item(
        &self,
        haul: &mut Haul,
        region: &Region,
        item: &str,
        kg: f64,
        to: Position,
    ) -> Result<ItemPlan> {
        let places = self.item_places(item)?;
        let mut plan = ItemPlan::default();
        let mut left = kg.max(0.0);
        for (p, rate) in haul::by_freight(haul, region, &places, to)? {
            if left <= 0.0 {
                break;
            }
            let take = left.min(p.kg);
            if take <= 0.0 {
                continue;
            }
            left -= take;
            plan.kg += take;
            plan.freight += take * rate;
            plan.parts.push((p.position, take));
        }
        Ok(plan)
    }
    /// Preview `store_take` without mutating `self.works_store`.
    pub(super) fn dry_store_take(&self, item: &str, kg: f64) -> Result<Option<Lot>> {
        let Some(held) = self.works_store.get(item) else {
            return Ok(None);
        };
        let total = lot_kg(held)?;
        if total <= 0.0 {
            return Ok(None);
        }
        if kg >= total {
            return Ok(Some(held.clone()));
        }
        let (taken, _) = held.split(kg / total).map_err(error)?;
        Ok(Some(taken))
    }
    /// Take up to `kg` of a warehouse item (proportional split). None when
    /// the item is not held. The places are the caller's.
    fn store_take(&mut self, item: &str, kg: f64) -> Result<Option<Lot>> {
        let Some(held) = self.works_store.get(item) else {
            return Ok(None);
        };
        let total = lot_kg(held)?;
        if total <= 0.0 {
            self.works_store.remove(item);
            return Ok(None);
        }
        if kg >= total {
            return Ok(self.works_store.remove(item));
        }
        let (taken, rest) = held.split(kg / total).map_err(error)?;
        // ECON3b.1: the places of the item follow the mass left, evenly (a sale of a
        // part of an item left them at the old total, and a save written then did
        // not load).
        let rest_kg = lot_kg(&rest)?;
        let places = self.item_places(item)?;
        self.works_store.insert(item.to_owned(), rest);
        if self.works_places.contains_key(item) {
            self.set_places(item, haul::normalized(&places, rest_kg));
        }
        Ok(Some(taken))
    }
    /// ECON3b.1: the places of a warehouse item written before the sale of a part of it
    /// followed the mass left (the saves that did not load): scale them to the mass held.
    pub(super) fn repair_places(&mut self) -> Result<()> {
        let items: Vec<String> = self.works_places.keys().cloned().collect();
        for item in items {
            let Some(lot) = self.works_store.get(&item) else {
                continue;
            };
            let total = lot_kg(lot)?;
            let places = self.works_places[&item].clone();
            let sum: f64 = places.iter().map(|p| p.kg).sum();
            if total > 0.0
                && sum.is_finite()
                && sum > 0.0
                && places.iter().all(|p| p.kg.is_finite() && p.kg > 0.0)
                && (sum - total).abs() > 1e-9 * total
            {
                self.set_places(&item, haul::normalized(&places, total));
            }
        }
        Ok(())
    }
    fn release_lot(
        &mut self,
        works: u64,
        port: &str,
        release: ReleaseTo,
        position: Position,
        lot: Lot,
        day: u64,
    ) -> Result<()> {
        if lot.components.is_empty() {
            return Ok(());
        }
        let mut key = format!("{works}:{port}");
        // FIX15: a port that already holds another material (a mine that
        // changed its explosive, two oils spilled by one fire) keeps the new
        // one as a record of its own, because a `Lot` merges one material only.
        if self
            .works_released
            .get(&key)
            .is_some_and(|held| held.lot.material != lot.material)
        {
            key = format!("{key}:{}", lot.material);
        }
        let next = match self.works_released.remove(&key) {
            Some(mut held) => {
                held.lot = held.lot.merged(&lot).map_err(error)?;
                held.last_day = day;
                held
            }
            None => ReleasedLot {
                works,
                port: port.into(),
                release,
                position,
                lot,
                first_day: day,
                last_day: day,
            },
        };
        self.works_released.insert(key, next);
        Ok(())
    }
    pub(super) fn emit_flue(
        &mut self,
        works: &Works,
        port: &str,
        flue: Vec<(Chemical, f64)>,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<()> {
        let stock = kg_stock(flue)?;
        if mass(&stock)? == 0 {
            return Ok(());
        }
        self.works_account.emitted.add_stock(&stock)?;
        merge(&mut self.works_emitted, &stock)?;
        emissions.push(self.emission_at(works.id, works.position, port, stock, day)?);
        Ok(())
    }

    pub(super) fn emit_water(
        &mut self,
        works: &Works,
        water_node: u32,
        port: &str,
        stock: Stock,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<()> {
        if mass(&stock)? == 0 {
            return Ok(());
        }
        self.works_account.emitted.add_stock(&stock)?;
        merge(&mut self.works_emitted, &stock)?;
        emissions.push(chemifacta_environment::Emission {
            day,
            facility_id: works.id,
            port: port.into(),
            position: chemifacta_environment::Point {
                x_m: i64::from(works.position.x_m),
                z_m: i64::from(works.position.z_m),
            },
            release: chemifacta_environment::Release::Water(water_node),
            stock,
        });
        Ok(())
    }

    /// The upkeep of every works today.
    pub(super) fn works_upkeep(&self) -> Result<u64> {
        let settings = WorksSettings::bundled()?;
        self.works.values().try_fold(0u64, |sum, w| {
            // HP1d: the high-pressure vessels' wear and inspection.
            // HP1f-1.1: and a coal works' copper made up.
            let vessels = match w.kind {
                WorksKind::AmmoniaWorks => {
                    let settings = AmmoniaSettings::bundled()?;
                    let source = w
                        .ammonia
                        .as_ref()
                        .map(|a| a.input.source)
                        .unwrap_or_default();
                    settings.vessel_silver_per_day(w.construction_silver)
                        + settings.copper_silver_per_day(source, w.construction_silver)
                }
                _ => 0,
            };
            sum.checked_add(settings.upkeep_per_day(w.construction_silver)? + vessels)
                .ok_or_else(|| error("upkeep overflow"))
        })
    }

    /// One day of every works, after the mines: the disposals waiting for
    /// the day enter the environment, then the camps, the kilns and the
    /// ovens work in that order (each in id order).
    #[allow(clippy::too_many_arguments)] // One day's shared accounts.
    pub(super) fn run_works(
        &mut self,
        region: &mut Region,
        next_day: u64,
        labor_rate: u64,
        funds: &mut u64,
        charges: &mut Vec<(LedgerCategory, u64, String)>,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        crews: &mut u64,
        phase: WorksPhase,
    ) -> Result<()> {
        // MET2b-3: the smelters (the sources of the lead chambers' gas) run
        // before the factories (`WorksPhase::GasSources`, only when one is
        // built: an older save does not run this phase at all); the other works
        // run after the mines.
        let gas_phase = phase == WorksPhase::GasSources;
        if gas_phase
            && !self
                .works
                .values()
                .any(|w| w.kind == WorksKind::CopperSmelterWorks)
        {
            return Ok(());
        }
        let pendings = if gas_phase {
            Vec::new()
        } else {
            std::mem::take(&mut self.works_pending)
        };
        for pending in pendings {
            merge(&mut self.works_emitted, &pending.stock)?;
            emissions.push(self.emission_at(
                pending.works,
                pending.position,
                &pending.port,
                pending.stock,
                next_day,
            )?);
        }
        // HP1e-2: the ordered nitre arrives before the works' day.
        if !gas_phase {
            self.buy_nitre(funds, charges)?;
            // NUC1d-2: a day of decay of the lots that have nuclides.
            self.decay_nuclide_lots()?;
            // ENV2: and the radon of the lots in the open goes to the air.
            self.exhale_radon(next_day)?;
        }
        if self.works.is_empty() {
            return Ok(());
        }
        let settings = WorksSettings::bundled()?;
        let mut ids: Vec<(WorksKind, u64)> = self
            .works
            .values()
            .filter(|w| (w.kind == WorksKind::CopperSmelterWorks) == gas_phase)
            .map(|w| (w.kind, w.id))
            .collect();
        // ELEC2d: the power houses open first; their loads follow in the
        // order of the others.
        ids.sort_by_key(|&(kind, id)| (kind != WorksKind::PowerHouse, kind, id));
        let mut pool = power_house::PowerPool::default();
        // HP1d: the hydrogen of the cells that have an ammonia works.
        let mut hydrogen = ammonia::HydrogenPool::default();
        // HP1f-2.1: the raw gas of coke ovens whose cell has a coke-oven gas
        // ammonia works (plus the methane/tail gas returned to heat them).
        let mut coke_gas = CokeGasPool::default();
        let mut counted_haul = 0.0;
        // MET1d-3: today's road, for the works that take materials.
        let mut road = if self
            .works
            .values()
            .any(|w| w.kind != WorksKind::LoggingCamp && w.enabled)
        {
            Some(self.haul(region)?)
        } else {
            None
        };
        for (_, id) in ids {
            let mut works = self.works[&id].clone();
            if let Some(change) = works.rate_change
                && next_day >= change.from_day
            {
                works.grams_per_day = change.grams_per_day;
                works.crew_count = change.crew_count;
                if let Some(st) = works.soapworks.as_mut() {
                    st.input.batch_fat_grams = change.grams_per_day.saturating_mul(4);
                }
                works.rate_change = None;
            }
            let reassembling = works.crew_ready_day.is_some_and(|d| next_day < d);
            if !reassembling {
                works.crew_ready_day = None;
            }
            // NUC1f: a nuclear works pays and holds its whole roster.
            let hands = match &works.nuc {
                Some(n) => n.staffing(works.crew_count, &settings.nuc1).roster,
                None => works.crew_count,
            };
            let wages = hands
                .checked_mul(labor_rate)
                .ok_or_else(|| error("labor overflow"))?;
            let released = self.release_superphosphate_den(&mut works, next_day, emissions)?;
            // FOR1: a moving camp whose cell is cut out moves on instead.
            let moving = works.enabled
                && works.damaged.is_none()
                && !reassembling
                && self.camp_must_move(region, &works)?;
            if moving {
                match self.camp_destination(region, settings, &works)? {
                    None => works.reason = Some(WorksReason::NoForestNearby),
                    Some((cell, position, distance_m)) => {
                        let cost = settings.camp_move_cost(works.construction_silver)?;
                        let due = wages
                            .checked_add(cost)
                            .ok_or_else(|| error("camp move cost overflow"))?;
                        if due > *funds {
                            works.reason = Some(WorksReason::OperatingFunds);
                        } else {
                            *funds -= due;
                            *crews += hands;
                            if cost > 0 {
                                charges.push((
                                    LedgerCategory::Construction,
                                    cost,
                                    crate::saved::LEDGER_CONSTRUCTION.into(),
                                ));
                            }
                            let ready_day = next_day + settings.camp_move.days;
                            works.reason = None;
                            works.cell = Some(cell);
                            works.position = position;
                            works.crew_ready_day = (ready_day > next_day).then_some(ready_day);
                            let moved = CampMove {
                                day: next_day,
                                ready_day,
                                distance_m,
                            };
                            if let Some(camp) = works.camp.as_mut() {
                                camp.moved = Some(moved);
                            }
                            self.camp_moves_today.push(moved);
                        }
                    }
                }
            } else if !works.enabled {
                works.reason = None;
            } else if works.damaged.is_some() {
                works.reason = Some(WorksReason::Damaged);
            } else if reassembling {
                works.reason = None;
                if wages <= *funds {
                    *funds -= wages;
                    *crews += hands;
                } else {
                    works.reason = Some(WorksReason::OperatingFunds);
                }
            } else {
                let ready = match works.kind {
                    WorksKind::LoggingCamp => self.camp_ready(region, &works)?,
                    WorksKind::CharcoalKiln => self.kiln_ready()?,
                    WorksKind::CokeOvens => self.ovens_ready(settings, &works)?,
                    WorksKind::BlastFurnace => self.furnace_ready(&works)?,
                    WorksKind::Glassworks => self.glassworks_ready(&works)?,
                    WorksKind::LimeKiln => self.lime_kiln_ready(&works)?,
                    WorksKind::PorcelainKiln => self.porcelain_kiln_ready(&works)?,
                    WorksKind::SuperphosphateWorks => {
                        self.superphosphate_ready(settings, &works)?
                    }
                    WorksKind::WetCopperWorks => self.wet_copper_ready()?,
                    WorksKind::LeadReverberatoryWorks => self.lead_reverberatory_ready()?,
                    WorksKind::ZincSmelterWorks => self.zinc_smelter_ready()?,
                    WorksKind::TinSmelterWorks => self.tin_smelter_ready()?,
                    WorksKind::BronzeFoundry => self.bronze_foundry_ready()?,
                    WorksKind::TinplateWorks => self.tinplate_works_ready()?,
                    WorksKind::MercuryWorks => self.mercury_works_ready()?,
                    WorksKind::SilverPatioWorks => self.silver_patio_ready(&works)?,
                    WorksKind::UraniumWorks | WorksKind::MonaziteWorks | WorksKind::RadiumRoom => {
                        self.nuc1_works_ready(&works)?
                    }
                    WorksKind::LeadBlastFurnaceWorks => self.lead_blast_ready()?,
                    WorksKind::CopperSmelterWorks => self.copper_smelter_ready()?,
                    WorksKind::SilverRefinery => self.silver_refinery_ready()?,
                    WorksKind::AmmoniumSulfateWorks => {
                        self.ammonium_sulfate_ready(settings, &works)?
                    }
                    WorksKind::SoapWorks => self.soap_works_ready(&works, region)?,
                    WorksKind::PowerHouse => self.power_house_ready(&works)?,
                    WorksKind::ChlorAlkaliWorks => {
                        self.chlor_alkali_ready(&works, region, &pool)?
                    }
                    WorksKind::AmmoniaWorks => {
                        self.ammonia_ready(&works, region, &pool, &hydrogen, &coke_gas)?
                    }
                    WorksKind::NitricWorks => self.nitric_ready(&works)?,
                    WorksKind::ShaleRetortWorks => self.shale_retort_ready(&works)?,
                    WorksKind::Refinery => self.refinery_ready(region, &works)?,
                    WorksKind::TarDistillery => self.tar_distillery_ready(&works)?,
                    WorksKind::AlizarinWorks => self.alizarin_works_ready(&works)?,
                    WorksKind::RubberWorks => self.rubber_works_ready(&works)?,
                    WorksKind::WoodDistillery
                    | WorksKind::FormalinWorks
                    | WorksKind::TarPhenolWorks
                    | WorksKind::SyntheticPhenolWorks
                    | WorksKind::PhenolicResinWorks
                    | WorksKind::CaseinPlasticWorks => self.resin_works_ready(&works)?,
                    WorksKind::StarchSugarWorks
                    | WorksKind::AlcoholDistillery
                    | WorksKind::VinegarWorks => self.ferm_works_ready(&works)?,
                    WorksKind::PharmaWorks
                    | WorksKind::SolventWorks
                    | WorksKind::SugarRefinery
                    | WorksKind::GlueWorks
                    | WorksKind::PreservingWorks => self.ferm2_works_ready(&works)?,
                    WorksKind::AccumulatorWorks
                    | WorksKind::PhotoWorks
                    | WorksKind::SiliconFurnaceWorks
                    | WorksKind::ChlorosilaneWorks
                    | WorksKind::AluminiumWorks
                    | WorksKind::AluminaWorks
                    | WorksKind::AnodeWorks
                    | WorksKind::FluorideWorks => self.adv1_works_ready(&works, region, &pool)?,
                    WorksKind::PulpMill
                    | WorksKind::CarbonDisulfideWorks
                    | WorksKind::ViscoseWorks
                    | WorksKind::CuprammoniumWorks => {
                        self.cellulose_works_ready(&works, region, &pool)?
                    }
                    WorksKind::PowderMagazine => Ok(()),
                    WorksKind::FireRefinery => self.fire_refinery_ready()?,
                    WorksKind::ElectrolyticRefinery => {
                        self.electrolytic_ready(&works, region, &pool)?
                    }
                };
                match ready {
                    Err(reason) => works.reason = Some(reason),
                    Ok(()) if wages > *funds => {
                        works.reason = Some(WorksReason::OperatingFunds);
                    }
                    Ok(()) => {
                        *funds -= wages;
                        *crews += hands;
                        works.reason = None;
                        if works.kind == WorksKind::PowerHouse {
                            // Its day is recorded after its loads.
                            self.open_supply(&works, region, wages, &mut pool)?;
                            self.works.insert(id, works);
                            continue;
                        }
                        // MET1d-3: the materials' freight is paid from what
                        // is left after the wages; a works that cannot pay
                        // it does not work (its crew is paid, as on the
                        // furnace's other idle days).
                        let available = *funds;
                        let done = match works.kind {
                            WorksKind::LoggingCamp => {
                                Ok((self.cut_wood(region, &works, next_day)?, 0))
                            }
                            kind => {
                                let road = road.as_mut().ok_or_else(|| error("works road"))?;
                                let at = Today {
                                    region: &*region,
                                    road,
                                    available,
                                };
                                match kind {
                                    WorksKind::CharcoalKiln => self
                                        .burn_charcoal(settings, &works, next_day, emissions, at)?,
                                    WorksKind::CokeOvens => self.make_coke(
                                        settings,
                                        &works,
                                        next_day,
                                        emissions,
                                        at,
                                        &mut coke_gas,
                                    )?,
                                    WorksKind::Glassworks => {
                                        self.melt_glass(&works, next_day, emissions, at)?
                                    }
                                    WorksKind::LimeKiln => {
                                        self.burn_lime(&works, next_day, emissions, at)?
                                    }
                                    WorksKind::PorcelainKiln => {
                                        self.fire_porcelain(&works, next_day, emissions, at)?
                                    }
                                    WorksKind::SuperphosphateWorks => self
                                        .mix_superphosphate_works(
                                            settings, &mut works, next_day, released, emissions, at,
                                        )?,
                                    WorksKind::WetCopperWorks => self.wet_copper_day(
                                        settings, &works, next_day, emissions, at,
                                    )?,
                                    WorksKind::LeadReverberatoryWorks => self
                                        .lead_reverberatory_day(
                                            settings, &works, next_day, emissions, at,
                                        )?,
                                    WorksKind::UraniumWorks
                                    | WorksKind::MonaziteWorks
                                    | WorksKind::RadiumRoom => self
                                        .nuc1_day(settings, &mut works, next_day, emissions, at)?,
                                    WorksKind::ZincSmelterWorks => self.zinc_smelter_day(
                                        settings, &works, next_day, emissions, at,
                                    )?,
                                    WorksKind::TinSmelterWorks => self.tin_smelter_day(
                                        settings, &works, next_day, emissions, at,
                                    )?,
                                    WorksKind::BronzeFoundry => self.bronze_foundry_day(
                                        settings, &works, next_day, emissions, at,
                                    )?,
                                    WorksKind::TinplateWorks => self.tinplate_works_day(
                                        settings, &works, next_day, emissions, at,
                                    )?,
                                    WorksKind::MercuryWorks => self.mercury_works_day(
                                        settings, &works, next_day, emissions, at,
                                    )?,
                                    WorksKind::SilverPatioWorks => self.silver_patio_day(
                                        settings, &mut works, next_day, emissions, at,
                                    )?,
                                    WorksKind::LeadBlastFurnaceWorks => self.lead_blast_day(
                                        settings, &mut works, next_day, emissions, at,
                                    )?,
                                    WorksKind::CopperSmelterWorks => self.copper_smelter_day(
                                        settings, &mut works, next_day, emissions, at,
                                    )?,
                                    WorksKind::SilverRefinery => self.silver_refinery_day(
                                        settings, &works, next_day, emissions, at,
                                    )?,
                                    WorksKind::AmmoniumSulfateWorks => self
                                        .step_ammonium_sulfate_works(
                                            settings, &mut works, next_day, emissions, at,
                                        )?,
                                    WorksKind::SoapWorks => {
                                        self.step_soap_works(&mut works, next_day, emissions, at)?
                                    }
                                    WorksKind::ChlorAlkaliWorks => self.step_chlor_alkali(
                                        &mut works,
                                        next_day,
                                        emissions,
                                        at,
                                        &mut pool,
                                        &mut hydrogen,
                                    )?,
                                    WorksKind::AmmoniaWorks => self.step_ammonia_works(
                                        &mut works,
                                        next_day,
                                        emissions,
                                        at,
                                        &mut pool,
                                        &mut hydrogen,
                                        &mut coke_gas,
                                    )?,
                                    WorksKind::NitricWorks => {
                                        self.step_nitric_works(&mut works, next_day, emissions, at)?
                                    }
                                    WorksKind::ShaleRetortWorks => {
                                        self.step_shale_retort(&works, next_day, emissions, at)?
                                    }
                                    WorksKind::Refinery => {
                                        self.step_refinery(&works, next_day, emissions, at)?
                                    }
                                    WorksKind::TarDistillery => {
                                        self.step_tar_distillery(&works, next_day, emissions, at)?
                                    }
                                    WorksKind::AlizarinWorks => {
                                        self.step_alizarin_works(&works, next_day, emissions, at)?
                                    }
                                    WorksKind::RubberWorks => {
                                        self.step_rubber_works(&works, next_day, emissions, at)?
                                    }
                                    WorksKind::WoodDistillery
                                    | WorksKind::FormalinWorks
                                    | WorksKind::TarPhenolWorks
                                    | WorksKind::SyntheticPhenolWorks
                                    | WorksKind::PhenolicResinWorks
                                    | WorksKind::CaseinPlasticWorks => {
                                        self.step_resin_works(&works, next_day, emissions, at)?
                                    }
                                    WorksKind::StarchSugarWorks
                                    | WorksKind::AlcoholDistillery
                                    | WorksKind::VinegarWorks => {
                                        self.step_ferm_works(&works, next_day, emissions, at)?
                                    }
                                    WorksKind::PharmaWorks
                                    | WorksKind::SolventWorks
                                    | WorksKind::SugarRefinery
                                    | WorksKind::GlueWorks
                                    | WorksKind::PreservingWorks => {
                                        self.step_ferm2_works(&works, next_day, emissions, at)?
                                    }
                                    WorksKind::AccumulatorWorks
                                    | WorksKind::PhotoWorks
                                    | WorksKind::SiliconFurnaceWorks
                                    | WorksKind::ChlorosilaneWorks
                                    | WorksKind::AluminiumWorks
                                    | WorksKind::AluminaWorks
                                    | WorksKind::AnodeWorks
                                    | WorksKind::FluorideWorks => self.step_adv1_works(
                                        &works, next_day, emissions, at, &mut pool,
                                    )?,
                                    WorksKind::PulpMill
                                    | WorksKind::CarbonDisulfideWorks
                                    | WorksKind::ViscoseWorks
                                    | WorksKind::CuprammoniumWorks => self.step_cellulose_works(
                                        &works, next_day, emissions, at, &mut pool,
                                    )?,
                                    WorksKind::PowderMagazine => {
                                        Ok((WorksRecord::empty(next_day), 0))
                                    }
                                    WorksKind::FireRefinery => self.fire_refinery_day(
                                        settings, &works, next_day, emissions, at,
                                    )?,
                                    WorksKind::ElectrolyticRefinery => self.electrolytic_day(
                                        settings, &mut works, next_day, emissions, at, &mut pool,
                                    )?,
                                    _ => self.smelt_iron(
                                        settings, &mut works, next_day, emissions, at,
                                    )?,
                                }
                            }
                        };
                        // ELEC2d: the power houses' fuel freight goes to
                        // their records.
                        let power_haul = match works.kind {
                            WorksKind::ChlorAlkaliWorks
                            | WorksKind::AmmoniaWorks
                            | WorksKind::ElectrolyticRefinery
                            | WorksKind::CarbonDisulfideWorks => {
                                let total: f64 = pool.supplies.iter().map(|s| s.haul).sum();
                                let counted = std::mem::replace(&mut counted_haul, total);
                                total - counted
                            }
                            _ => 0.0,
                        };
                        let mut record = match done {
                            Ok((record, freight)) => {
                                // POLY1e: a rubber works' sulphur and its
                                // cloth and compounding materials.
                                if let Some(r) = &record.rubber {
                                    *funds = funds
                                        .checked_sub(r.purchases_silver())
                                        .ok_or_else(|| error("rubber works funds"))?;
                                    for (silver, name) in [
                                        (r.sulfur_silver, crate::saved::LEDGER_SULFUR),
                                        (r.materials_silver, crate::saved::LEDGER_RUBBER_MATERIALS),
                                    ] {
                                        if silver > 0 {
                                            charges.push((
                                                LedgerCategory::FuelAndRawMaterial,
                                                silver,
                                                name.into(),
                                            ));
                                        }
                                    }
                                }
                                // ELEC3d: an electrolytic refinery's blister bought from the
                                // merchants (the day's plan kept it within the funds).
                                if let Some(r) = &record.electrolytic
                                    && r.blister_silver > 0
                                {
                                    *funds = funds
                                        .checked_sub(r.blister_silver)
                                        .ok_or_else(|| error("blister funds"))?;
                                    charges.push((
                                        LedgerCategory::FuelAndRawMaterial,
                                        r.blister_silver,
                                        crate::saved::LEDGER_BLISTER_COPPER.into(),
                                    ));
                                }
                                // MET4: the zinc a Parkes silver refinery bought.
                                if let Some(r) = &record.silver_refinery
                                    && let Some(p) = &r.parkes
                                    && p.zinc_silver > 0
                                {
                                    *funds = funds
                                        .checked_sub(p.zinc_silver)
                                        .ok_or_else(|| error("zinc funds"))?;
                                    charges.push((
                                        LedgerCategory::FuelAndRawMaterial,
                                        p.zinc_silver,
                                        crate::saved::LEDGER_ZINC.into(),
                                    ));
                                }
                                // MET5: what the tin, bronze, tinplate and mercury works
                                // bought from the merchants (the day's plan kept it within
                                // the funds).
                                for (silver, name) in record.met5_purchases() {
                                    if silver > 0 {
                                        *funds = funds
                                            .checked_sub(silver)
                                            .ok_or_else(|| error("MET5 works funds"))?;
                                        charges.push((
                                            LedgerCategory::FuelAndRawMaterial,
                                            silver,
                                            name.into(),
                                        ));
                                    }
                                }
                                // NUC1d-2: the merchants' chemicals of a radiochemical works.
                                if let Some(r) = &record.nuc
                                    && r.reagent_silver > 0
                                {
                                    *funds = funds
                                        .checked_sub(r.reagent_silver)
                                        .ok_or_else(|| error("NUC1 works funds"))?;
                                    charges.push((
                                        LedgerCategory::FuelAndRawMaterial,
                                        r.reagent_silver,
                                        crate::saved::LEDGER_MERCHANT_CHEMICALS.into(),
                                    ));
                                }
                                // POLY1c-2: a resin works' merchants' chemicals,
                                // booked together as the raw materials of the day.
                                if let Some(r) = &record.resin
                                    && r.reagent_silver > 0
                                {
                                    *funds = funds
                                        .checked_sub(r.reagent_silver)
                                        .ok_or_else(|| error("resin works funds"))?;
                                    charges.push((
                                        LedgerCategory::FuelAndRawMaterial,
                                        r.reagent_silver,
                                        crate::saved::LEDGER_MERCHANT_CHEMICALS.into(),
                                    ));
                                }
                                // FERM1-2: a fermentation works' merchants' chalk and
                                // acid, booked as the raw materials of the day.
                                if let Some(r) = &record.ferm
                                    && r.reagent_silver > 0
                                {
                                    *funds = funds
                                        .checked_sub(r.reagent_silver)
                                        .ok_or_else(|| error("fermentation works funds"))?;
                                    charges.push((
                                        LedgerCategory::FuelAndRawMaterial,
                                        r.reagent_silver,
                                        crate::saved::LEDGER_MERCHANT_CHEMICALS.into(),
                                    ));
                                }
                                if let Some(c) = &record.cellulose
                                    && c.reagent_silver > 0
                                {
                                    *funds = funds
                                        .checked_sub(c.reagent_silver)
                                        .ok_or_else(|| error("cellulose works funds"))?;
                                    charges.push((
                                        LedgerCategory::FuelAndRawMaterial,
                                        c.reagent_silver,
                                        crate::saved::LEDGER_MERCHANT_CHEMICALS.into(),
                                    ));
                                }
                                // ORG1f: the merchants' chemicals of the day
                                // (the day's plan kept them within the funds).
                                if let Some(a) = &record.alizarin {
                                    *funds = funds
                                        .checked_sub(a.reagent_silver())
                                        .ok_or_else(|| error("reagent funds"))?;
                                    for (silver, name) in [
                                        (a.dichromate_silver, crate::saved::LEDGER_DICHROMATE),
                                        (a.oleum_silver, crate::saved::LEDGER_FUMING_ACID),
                                        (a.chlorate_silver, crate::saved::LEDGER_CHLORATE),
                                    ] {
                                        if silver > 0 {
                                            charges.push((
                                                LedgerCategory::FuelAndRawMaterial,
                                                silver,
                                                name.into(),
                                            ));
                                        }
                                    }
                                }
                                *funds -= freight;
                                if freight > 0 {
                                    charges.push((
                                        LedgerCategory::Transport,
                                        freight,
                                        crate::saved::LEDGER_TRANSPORT.into(),
                                    ));
                                }
                                WorksRecord {
                                    haul_silver: freight.saturating_sub(charge_value(power_haul)?),
                                    ..record
                                }
                            }
                            Err(reason) => {
                                works.reason = Some(reason);
                                self.works.insert(id, works);
                                continue;
                            }
                        };
                        record.wages_silver = wages;
                        works.processed_grams = works
                            .processed_grams
                            .checked_add((record.input_kg * 1000.0).round() as u64)
                            .ok_or_else(|| error("processed overflow"))?;
                        works.last = Some(record);
                    }
                }
            }
            self.works.insert(id, works);
        }
        if gas_phase {
            return Ok(());
        }
        self.vent_hydrogen(hydrogen, next_day, emissions)?;
        self.close_coke_gas(coke_gas, next_day, emissions)?;
        for supply in &pool.supplies {
            self.close_supply(supply, next_day, emissions)?;
            let power = supply.record()?;
            let record = WorksRecord {
                input_kg: power.fuel_kg,
                power: Some(power),
                haul_silver: charge_value(supply.haul)?,
                wages_silver: supply.wages_silver,
                ..WorksRecord::empty(next_day)
            };
            let works = self
                .works
                .get_mut(&supply.id)
                .ok_or_else(|| error("power house"))?;
            works.processed_grams = works
                .processed_grams
                .checked_add((record.input_kg * 1000.0).round() as u64)
                .ok_or_else(|| error("processed overflow"))?;
            works.last = Some(record);
        }
        Ok(())
    }

    fn camp_ready(
        &self,
        region: &Region,
        works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let cell = works
            .cell
            .ok_or_else(|| error("logging camp without a cell"))?;
        Ok(if region.forest_cell(cell)?.stock_g < works.grams_per_day {
            Err(WorksReason::Exhausted)
        } else {
            Ok(())
        })
    }
    /// FOR1: the camp is set to move and its cell holds less than a day's
    /// cut.
    fn camp_must_move(&self, region: &Region, works: &Works) -> Result<bool> {
        Ok(works.camp.is_some_and(|c| c.auto_move)
            && self.camp_ready(region, works)? == Err(WorksReason::Exhausted))
    }
    /// FOR1: the forest cell within reach of the camp's home that holds the
    /// most wood today, not taken by another camp, with its middle and the
    /// distance from the camp. Ties go to the nearer cell, then to the lower
    /// (z, x). A cell must hold the cut of the days a move costs
    /// [simplification: a camp does not move for less].
    fn camp_destination(
        &self,
        region: &Region,
        settings: &WorksSettings,
        works: &Works,
    ) -> Result<Option<(Cell, Position, u64)>> {
        let Some(camp) = works.camp else {
            return Ok(None);
        };
        let taken: BTreeSet<(u32, u32)> = self
            .works
            .values()
            .filter(|w| w.id != works.id)
            .filter_map(|w| w.cell.map(|c| (c.z, c.x)))
            .collect();
        let least = works
            .grams_per_day
            .saturating_mul(settings.camp_move.days.max(1));
        let square = |a: Position, b: Position| {
            let dx = u64::from(a.x_m.abs_diff(b.x_m));
            let dz = u64::from(a.z_m.abs_diff(b.z_m));
            dx * dx + dz * dz
        };
        Ok(region
            .forest_cells_within(camp.home, settings.camp_move.radius_m)?
            .into_iter()
            .filter(|(f, _)| f.stock_g >= least && !taken.contains(&(f.cell.z, f.cell.x)))
            .max_by_key(|(f, p)| {
                (
                    f.stock_g,
                    std::cmp::Reverse((square(*p, works.position), f.cell.z, f.cell.x)),
                )
            })
            .map(|(f, p)| (f.cell, p, square(p, works.position).isqrt())))
    }
    /// 「伐り尽くしたら、近くの森へ移る」 of one camp. A camp from before FOR1
    /// takes the place where it stands as its home.
    pub fn set_camp_auto_move(&mut self, id: u64, on: bool) -> Result<()> {
        let works = self.works_mut(id)?;
        if works.kind != WorksKind::LoggingCamp {
            return Err(refusal(WorksRefusal::UnknownWorks));
        }
        match works.camp.as_mut() {
            Some(camp) => camp.auto_move = on,
            None => {
                works.camp = Some(CampState {
                    auto_move: on,
                    home: works.position,
                    moved: None,
                });
            }
        }
        // The reason of yesterday belongs to the old setting.
        if !on && works.reason == Some(WorksReason::NoForestNearby) {
            works.reason = Some(WorksReason::Exhausted);
        }
        Ok(())
    }
    fn kiln_ready(&self) -> Result<std::result::Result<(), WorksReason>> {
        let held = self.wood_item(true);
        Ok(match held {
            Some(_) => Ok(()),
            None => Err(WorksReason::NoMaterial),
        })
    }
    /// The warehouse coal lots the ovens can carbonize, in a fixed order
    /// (whole-ore lots by mine id, then seam lots by mine id and seam), and
    /// whether the warehouse holds any coal at all.
    fn oven_coal(&self) -> Result<(Vec<LotKey>, bool)> {
        let mut usable = Vec::new();
        let mut any = false;
        for (key, y) in self.warehouse_lots() {
            if y.lot.material == "material.coal" {
                any = true;
                if pilot_entry_for(&y.lot)?.is_some() {
                    usable.push(key);
                }
            }
        }
        Ok((usable, any))
    }
    /// Every warehouse lot (whole ore by mine id, then seam lots by mine id
    /// and seam, then lots received from other regions by key).
    pub fn warehouse_lots(&self) -> Vec<(LotKey, &MineYard)> {
        let mut out: Vec<(LotKey, &MineYard)> = self
            .depot_lots
            .iter()
            .map(|(id, y)| (LotKey::Mine(*id), y))
            .collect();
        for (id, seams) in &self.depot_seam_lots {
            for (seam, y) in seams {
                out.push((LotKey::Seam(*id, seam.clone()), y));
            }
        }
        for (k, y) in &self.received_lots {
            out.push((LotKey::Received(k.clone()), y));
        }
        out
    }
    pub fn warehouse_lot(&self, key: &LotKey) -> Option<&MineYard> {
        match key {
            LotKey::Mine(id) => self.depot_lots.get(id),
            LotKey::Seam(id, seam) => self.depot_seam_lots.get(id).and_then(|m| m.get(seam)),
            LotKey::Received(k) => self.received_lots.get(k),
        }
    }
    /// Issue `take` µg of a warehouse lot (it leaves the regional account as
    /// an issued lot).
    pub fn issue_warehouse_lot(&mut self, key: &LotKey, take: u128) -> Result<Lot> {
        match key {
            LotKey::Mine(id) => self.issue_depot_lot(*id, take),
            LotKey::Seam(id, seam) => self.issue_depot_seam_lot(*id, seam, take),
            LotKey::Received(k) => {
                let held = self
                    .received_lots
                    .get(k)
                    .ok_or_else(|| error("no such warehouse lot"))?
                    .clone();
                let (lot, rest) = super::mine::issue_part(&held, take)?;
                merge(&mut self.lots_issued, &lot.0)?;
                match rest {
                    Some(rest) => {
                        self.received_lots.insert(k.clone(), rest);
                    }
                    None => {
                        self.received_lots.remove(k);
                    }
                }
                Ok(lot.1)
            }
        }
    }
    fn ovens_ready(
        &self,
        settings: &WorksSettings,
        works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let (usable, any) = self.oven_coal()?;
        if usable.is_empty() {
            return Ok(if any {
                Err(WorksReason::CoalOutOfRange)
            } else {
                Err(WorksReason::NoMaterial)
            });
        }
        if works.has_scrubber {
            let need_liters = ((works.grams_per_day as f64 / 1000.0)
                * settings.coke_scrubber.water_per_kg_coal)
                .ceil()
                .max(1.0) as u64;
            let have_at = |node: u32| {
                self.environment
                    .water_node_stock(node)
                    .map_or(0, |s| s.water_mass().0)
            };
            let need_ug = u128::from(need_liters) * 1_000_000_000;
            let node = self
                .environment
                .world_grid()
                .and_then(|g| g.water_node_at(works.position))
                .filter(|&n| have_at(n) >= need_ug)
                .or_else(|| {
                    self.environment
                        .intakes()
                        .iter()
                        .map(|i| i.water_node)
                        .find(|&n| have_at(n) >= need_ug)
                });
            if node.is_none() {
                return Ok(Err(WorksReason::NoWater));
            }
        }
        Ok(Ok(()))
    }

    fn cut_wood(&mut self, region: &mut Region, works: &Works, day: u64) -> Result<WorksRecord> {
        let cell = works
            .cell
            .ok_or_else(|| error("logging camp without a cell"))?;
        let harvest = region.harvest_wood(cell, Grams(works.grams_per_day))?;
        let lot = harvest.lot(elements()?)?;
        self.works_account.inputs.add_lot(&lot)?;
        self.works_account.wood_cut_g = self
            .works_account
            .wood_cut_g
            .checked_add(works.grams_per_day)
            .ok_or_else(|| error("wood cut overflow"))?;
        let kg = works.grams_per_day as f64 / 1000.0;
        // POLY1c-2.1: by the kind of the forest it was cut in.
        let item = wood_item_of(&lot);
        self.store_add_at(item, lot, Some(works.position))?;
        Ok(WorksRecord {
            day,
            input_kg: kg,
            outputs_kg: [(item.to_owned(), kg)].into_iter().collect(),
            gas_m3: None,
            heating_gas_m3: None,
            coke_scrubber_nh3_kg: None,
            furnace: None,
            kiln: None,
            superphosphate: None,
            wet_copper: None,
            lead_reverberatory: None,
            zinc_smelter: None,
            tin_smelter: None,
            bronze_foundry: None,
            tinplate: None,
            mercury: None,
            silver_patio: None,
            lead_blast: None,
            copper_smelter: None,
            silver_refinery: None,
            nuc: None,
            ammonium_sulfate: None,
            soap: None,
            power: None,
            chlor_alkali: None,
            ammonia: None,
            nitric: None,
            refinery: None,
            shale_retort: None,
            tar_distillery: None,
            alizarin: None,
            rubber: None,
            resin: None,
            ferm: None,
            cellulose: None,
            fire_refinery: None,
            electrolytic: None,
            haul_silver: 0,
            wages_silver: 0,
        })
    }

    fn burn_charcoal(
        &mut self,
        settings: &WorksSettings,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let final_c = works
            .temperature_c
            .ok_or_else(|| error("kiln without a temperature"))?;
        // MET1d-3: the wood of the cheapest haul first, its freight paid
        // (POLY1c-2.1: of the kind the warehouse holds most of).
        let wood_item = self.wood_item(true).unwrap_or(WOOD);
        let plan = self.plan_item(
            at.road,
            at.region,
            wood_item,
            works.grams_per_day as f64 / 1000.0,
            works.position,
        )?;
        if plan.parts.is_empty() {
            return Ok(Err(WorksReason::NoMaterial));
        }
        let freight = charge_value(plan.freight)?;
        if freight > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }
        let wood = self
            .store_take_parts(wood_item, &plan.parts)?
            .ok_or_else(|| error("kiln without wood"))?;
        let analysis = wood
            .wood_analysis
            .clone()
            .ok_or_else(|| error("kiln wood without its analysis"))?;
        let wood_kg = lot_kg(&wood)?;
        // [provisional] a share of the wood is burned for the kiln's heat.
        let (fuel, charge) = wood
            .split(settings.kiln.fuel_wood_fraction)
            .map_err(error)?;
        let (reference_charge, result) = kiln_reference(settings, &analysis, final_c)?;
        let factor = lot_kg(&charge)? / lot_kg(&reference_charge)?;
        let charcoal = with_ash_of(result.coke.scaled(factor), &charge);
        let volatiles = result.tar_and_loss.scaled(factor);
        let charcoal_kg = lot_kg(&charcoal)?;
        // The burned wood: its organic elements to the flue gas, its ash left
        // at the kiln.
        let (flue, air) = combustion(&lot_elements(&without_ash(&fuel))?)?;
        self.works_account.inputs.add_elements(&air);
        self.emit_flue(works, "kiln-flue", flue, day, emissions)?;
        self.release_lot(
            works.id,
            "fuel-ash",
            ReleaseTo::Land,
            works.position,
            ash_of(&fuel, WOOD_ASH_RECORD),
            day,
        )?;
        self.release_lot(
            works.id,
            "wood-volatiles",
            ReleaseTo::Air,
            works.position,
            volatiles,
            day,
        )?;
        self.store_add_at(CHARCOAL, charcoal, Some(works.position))?;
        self.carbonized.insert(format!("wood:{}", analysis.sample));
        Ok(Ok((
            WorksRecord {
                day,
                input_kg: wood_kg,
                outputs_kg: [(CHARCOAL.to_owned(), charcoal_kg)].into_iter().collect(),
                gas_m3: None,
                heating_gas_m3: None,
                coke_scrubber_nh3_kg: None,
                furnace: None,
                kiln: None,
                superphosphate: None,
                wet_copper: None,
                lead_reverberatory: None,
                zinc_smelter: None,
                tin_smelter: None,
                bronze_foundry: None,
                tinplate: None,
                mercury: None,
                silver_patio: None,
                lead_blast: None,
                copper_smelter: None,
                silver_refinery: None,
                nuc: None,
                ammonium_sulfate: None,
                soap: None,
                power: None,
                chlor_alkali: None,
                ammonia: None,
                nitric: None,
                refinery: None,
                shale_retort: None,
                tar_distillery: None,
                alizarin: None,
                rubber: None,
                resin: None,
                ferm: None,
                cellulose: None,
                fire_refinery: None,
                electrolytic: None,
                haul_silver: 0,
                wages_silver: 0,
            },
            freight,
        )))
    }

    fn make_coke(
        &mut self,
        settings: &WorksSettings,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
        coke_gas: &mut CokeGasPool,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let (usable, _) = self.oven_coal()?;
        // MET1d-3: the coal of the cheapest haul first, its freight paid.
        let ordered = self.lots_by_freight(&usable, at.road, at.region, works.position)?;
        let mut left = u128::from(works.grams_per_day) * 1_000_000;
        let mut parts = Vec::new();
        let mut freight_silver = 0.0;
        for (key, rate) in ordered {
            if left == 0 {
                break;
            }
            let held = self
                .warehouse_lot(&key)
                .ok_or_else(|| error("oven coal lot"))?;
            let take = left.min(mass(&held.stock)?);
            if take == 0 {
                continue;
            }
            left -= take;
            freight_silver += take as f64 / 1e9 * rate;
            parts.push((key, take));
        }
        if parts.is_empty() {
            return Ok(Err(WorksReason::NoMaterial));
        }
        let freight = charge_value(freight_silver)?;
        if freight > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }
        let total_coal_kg: f64 = parts.iter().map(|(_, t)| *t as f64 / 1e9).sum();
        let scrubber_wash_mol_per_kg = if works.has_scrubber && total_coal_kg > 0.0 {
            let wash_liters = (total_coal_kg * settings.coke_scrubber.water_per_kg_coal)
                .ceil()
                .max(1.0) as u64;
            let have_at = |node: u32| {
                self.environment
                    .water_node_stock(node)
                    .map_or(0, |s| s.water_mass().0)
            };
            let need_ug = u128::from(wash_liters) * 1_000_000_000;
            let Some(water_node) = self
                .environment
                .world_grid()
                .and_then(|g| g.water_node_at(works.position))
                .filter(|&n| have_at(n) >= need_ug)
                .or_else(|| {
                    self.environment
                        .intakes()
                        .iter()
                        .map(|i| i.water_node)
                        .find(|&n| have_at(n) >= need_ug)
                })
            else {
                return Ok(Err(WorksReason::NoWater));
            };
            let water_stock = self.environment.extract_water(water_node, wash_liters)?;
            self.works_account.inputs.add_stock(&water_stock)?;
            let h2o = Chemical::new("H2O", Phase::Liquid)?;
            let mut h2o_kg = 0.0;
            let mut bystander_entries = Vec::new();
            for (c, m) in water_stock.entries() {
                if *c == h2o {
                    h2o_kg += m.0 as f64 / 1e9;
                } else {
                    bystander_entries.push((c.clone(), *m));
                }
            }
            if !bystander_entries.is_empty() {
                let bystander = Stock::new(bystander_entries)?;
                self.emit_water(
                    works,
                    water_node,
                    "scrubber-blowdown",
                    bystander,
                    day,
                    emissions,
                )?;
            }
            let el = elements()?;
            let h2o_m = chemifacta_core::metallurgy::lot::species_molar_mass_formula("H2O", el)
                .map_err(error)?;
            (h2o_kg / h2o_m) / total_coal_kg
        } else {
            0.0
        };
        let mut record = WorksRecord {
            day,
            input_kg: 0.0,
            outputs_kg: BTreeMap::new(),
            gas_m3: Some(0.0),
            heating_gas_m3: Some(0.0),
            coke_scrubber_nh3_kg: if works.has_scrubber { Some(0.0) } else { None },
            furnace: None,
            kiln: None,
            superphosphate: None,
            wet_copper: None,
            lead_reverberatory: None,
            zinc_smelter: None,
            tin_smelter: None,
            bronze_foundry: None,
            tinplate: None,
            mercury: None,
            silver_patio: None,
            lead_blast: None,
            copper_smelter: None,
            silver_refinery: None,
            nuc: None,
            ammonium_sulfate: None,
            soap: None,
            power: None,
            chlor_alkali: None,
            ammonia: None,
            nitric: None,
            refinery: None,
            shale_retort: None,
            tar_distillery: None,
            alizarin: None,
            rubber: None,
            resin: None,
            ferm: None,
            cellulose: None,
            fire_refinery: None,
            electrolytic: None,
            haul_silver: 0,
            wages_silver: 0,
        };
        for (key, take) in parts {
            let coal = self.issue_warehouse_lot(&key, take)?;
            let entry = pilot_entry_for(&coal)?.ok_or_else(|| error("oven coal without data"))?;
            self.carbonized.insert(format!("coal:{}", entry.sample));
            let (reference_charge, result) = oven_reference(settings, entry)?;
            let factor = lot_kg(&coal)? / lot_kg(&reference_charge)?;
            // The taken coal must be the coal as analysed (the lots of one
            // seam keep its analysis; merged lots of other coals drop it).
            // MET1d-2b: the organic part element by element, the ash by mass
            // (it may be split into analysed oxides).
            let actual = lot_elements(&without_ash(&coal))?;
            for (e, n) in lot_elements(&without_ash(&reference_charge))? {
                let a = actual.get(&e).copied().unwrap_or(0.0);
                ensure(
                    (a - n * factor).abs() <= 1e-9 * (n * factor).abs().max(1e-12),
                    "oven coal differs from its analysis",
                )?;
            }
            let ash_ref = lot_kg(&ash_of(&reference_charge, "material.coal_ash"))? * factor;
            ensure(
                (lot_kg(&ash_of(&coal, "material.coal_ash"))? - ash_ref).abs()
                    <= 1e-9 * ash_ref.max(1e-12),
                "oven coal differs from its analysis",
            )?;
            self.works_account.inputs.add_lot(&coal)?;
            let coal_kg = lot_kg(&coal)?;
            let coke = with_ash_of(result.coke.scaled(factor), &coal);
            let mut liquor = result.liquor.scaled(factor);
            let mut gas = result.gas.scaled(factor);
            if works.has_scrubber {
                let el = elements()?;
                let capture = settings.coke_scrubber.capture_fraction;
                let nh3_m = chemifacta_core::metallurgy::lot::species_molar_mass_formula("NH3", el)
                    .map_err(error)?;
                let mut captured_nh3_mol = 0.0;
                for c in &mut gas.components {
                    if let Component::Chemical {
                        formula,
                        phase,
                        mol,
                        ..
                    } = c
                        && formula == "NH3"
                        && phase == "g"
                        && *mol > 0.0
                    {
                        let cap = *mol * capture;
                        *mol -= cap;
                        captured_nh3_mol += cap;
                    }
                }
                let wash_water_mol = scrubber_wash_mol_per_kg * coal_kg;
                if captured_nh3_mol > 0.0 || wash_water_mol > 0.0 {
                    let add_components = [
                        (
                            chemifacta_core::fertilizer::MATERIAL_WATER,
                            "H2O",
                            "l",
                            wash_water_mol,
                        ),
                        ("species.legacy_018", "NH3", "aq", captured_nh3_mol),
                    ];
                    for (rec, form, ph, add_mol) in add_components {
                        if add_mol <= 0.0 {
                            continue;
                        }
                        if let Some(Component::Chemical { mol, .. }) =
                            liquor.components.iter_mut().find(|c| {
                                matches!(
                                    c,
                                    Component::Chemical { formula, phase, .. }
                                    if formula == form && phase == ph
                                )
                            })
                        {
                            *mol += add_mol;
                        } else {
                            liquor.components.push(Component::Chemical {
                                record: rec.into(),
                                formula: form.into(),
                                phase: ph.into(),
                                mol: add_mol,
                            });
                        }
                    }
                }
                self.liquor_free_nh3_mol += captured_nh3_mol;
                *record.coke_scrubber_nh3_kg.get_or_insert(0.0) += captured_nh3_mol * nh3_m;
            }
            // Tar: the condensed tar and the light oil; the test's
            // unrecovered loss is released at the ovens [simplification].
            let (tar_parts, loss_parts) = split_tar_loss(result.tar_and_loss.scaled(factor));
            let tar = Lot::new("material.coal_tar", &coal.origin, tar_parts);
            let loss = Lot::new("material.carbonization_loss", &coal.origin, loss_parts);
            // Air drawn into the retort in the test (its N2 is in the gas).
            let fit = result.fit.as_ref().ok_or_else(|| error("pilot fit"))?;
            self.works_account.inputs.add_elements(
                &carbonization::air_elements(fit.air_mol * factor)
                    .iter()
                    .zip(chemifacta_core::metallurgy::balance::ELEMENTS)
                    .filter(|(n, _)| **n > 0.0)
                    .map(|(n, e)| (e.to_owned(), *n))
                    .collect(),
            );
            // The gas heats the ovens (USBM 1975 underfiring) and the rest is
            // burned to waste (decision Q4): all of it is burned.
            let gas_mol: f64 = gas
                .components
                .iter()
                .map(|c| match c {
                    Component::Chemical { mol, .. } => *mol,
                    _ => 0.0,
                })
                .sum();
            let nominal_coal_kg = settings.ovens.reference_charge_kg * factor;
            let gas_heat_j =
                entry.gas.btu_per_pound_of_coal * BTU_PER_LB_J_PER_KG * nominal_coal_kg;
            let coke_kg = lot_kg(&coke)?;
            let heating_share = if gas_heat_j > 0.0 {
                (settings.ovens.underfiring_gj_per_t_coke * 1e9 * coke_kg / 1000.0 / gas_heat_j)
                    .min(1.0)
            } else {
                1.0
            };
            if self.coke_oven_ammonia_in_cell(at.region, works.position)? {
                let gases = chemifacta_core::high_pressure::coke_oven_plant::gases_from_lot(&gas)
                    .map_err(error)?;
                coke_gas.supplies.push(CokeGasSupply {
                    cell: power_house::terrain_cell(at.region, works.position)?,
                    works: works.clone(),
                    gases,
                    returned: Default::default(),
                });
            } else {
                let (flue, air) = combustion(&lot_elements(&gas)?)?;
                self.works_account.inputs.add_elements(&air);
                self.emit_flue(works, "oven-flue", flue, day, emissions)?;
            }
            self.release_lot(
                works.id,
                "unrecovered",
                ReleaseTo::Air,
                works.position,
                loss,
                day,
            )?;
            record.input_kg += coal_kg;
            for (item, lot) in [(COKE, coke), (TAR, tar), (LIQUOR, liquor)] {
                *record.outputs_kg.entry(item.to_owned()).or_default() += lot_kg(&lot)?;
                self.store_add_at(item, lot, Some(works.position))?;
            }
            let m3 = gas_mol * MOLAR_VOLUME_M3;
            *record.gas_m3.get_or_insert(0.0) += m3;
            *record.heating_gas_m3.get_or_insert(0.0) += m3 * heating_share;
        }
        Ok(Ok((record, freight)))
    }
    /// MET1d-3: warehouse lots in the order of their haul to `to` (cheapest
    /// first, then the key), with the silver per kg; lots without a road
    /// are left out.
    fn lots_by_freight(
        &self,
        keys: &[LotKey],
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<Vec<(LotKey, f64)>> {
        let mut out = Vec::new();
        for key in keys {
            let Some(y) = self.warehouse_lot(key) else {
                continue;
            };
            if let Some(rate) = road.per_kg(region, road.at(y.place), to)? {
                out.push((key.clone(), rate));
            }
        }
        out.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        Ok(out)
    }

    /// The works' element account (see the module notes).
    pub fn works_audit(&self) -> Result<WorksAudit> {
        let mut held = Tally::default();
        for lot in self.works_store.values() {
            held.add_lot(lot)?;
        }
        for hold_up in self
            .works
            .values()
            .filter_map(|w| w.furnace.as_ref()?.hold_up.as_ref())
        {
            held.add_lot(hold_up)?;
        }
        for st in self.works.values().filter_map(|w| w.chlor_alkali.as_ref()) {
            held.add_lot(&st.anodes)?;
        }
        // MET6: the heaps of the silver patio works in work.
        for st in self.works.values().filter_map(|w| w.silver_patio.as_ref()) {
            for torta in &st.tortas {
                for lot in [&torta.ore, &torta.salt, &torta.vitriol, &torta.mercury] {
                    held.add_lot(lot)?;
                }
            }
        }
        for st in self.works.values().filter_map(|w| w.ammonia.as_ref()) {
            held.add_lot(&st.catalyst)?;
        }
        // MET2b-3: the converter slag a smelter keeps for the next day's furnace charge.
        for slag in self
            .works
            .values()
            .filter_map(|w| w.copper_smelter.as_ref()?.carried_slag.as_ref())
        {
            held.add_lot(slag)?;
        }
        for st in self.works.values().filter_map(|w| w.electrolytic.as_ref()) {
            held.add_lot(&st.bath)?;
            held.add_lot(&st.starter)?;
        }
        for salt in self
            .works
            .values()
            .filter_map(|w| w.soapworks.as_ref()?.recovery.as_ref()?.salt.as_ref())
        {
            held.add_lot(salt)?;
        }
        for batch in self
            .works
            .values()
            .filter_map(|w| w.superphosphate.as_ref())
            .flat_map(|s| s.den.iter())
        {
            held.add_lot(&batch.lot)?;
        }
        for ml in self
            .works
            .values()
            .filter_map(|w| w.ammonium_sulfate.as_ref()?.mother_liquor.as_ref())
        {
            held.add_lot(ml)?;
        }
        for batch in self
            .works
            .values()
            .filter_map(|w| w.soapworks.as_ref()?.in_batch.as_ref())
        {
            soap::batch_held_tally(batch, &mut held)?;
        }
        for mag in self.works.values().filter_map(|w| w.magazine.as_ref()) {
            if let Some(lot) = &mag.black_powder {
                held.add_lot(lot)?;
            }
            if let Some(lot) = &mag.dynamite {
                held.add_lot(lot)?;
            }
        }
        let mut released = Tally::default();
        for r in self.works_released.values() {
            released.add_lot(&r.lot)?;
        }
        let inputs = self.works_account.inputs.plus(&self.works_account.received);
        let emitted = self.works_account.emitted.clone();
        let outputs = held
            .plus(&released)
            .plus(&emitted)
            .plus(&self.works_account.issued)
            .plus(&self.works_account.sold)
            .plus(&self.works_account.shipped)
            .plus(&self.works_account.decayed);
        let mut max = 0.0_f64;
        let keys: std::collections::BTreeSet<&String> = inputs
            .element_mol
            .keys()
            .chain(outputs.element_mol.keys())
            .collect();
        let scale = inputs.element_mol.values().fold(0.0_f64, |a, b| a.max(*b));
        for k in keys {
            let a = inputs.element_mol.get(k).copied().unwrap_or(0.0);
            let b = outputs.element_mol.get(k).copied().unwrap_or(0.0);
            max = max.max((a - b).abs() / scale.max(1e-9));
        }
        let ukeys: std::collections::BTreeSet<&String> = inputs
            .unresolved_kg
            .keys()
            .chain(outputs.unresolved_kg.keys())
            .collect();
        for k in ukeys {
            let a = inputs.unresolved_kg.get(k).copied().unwrap_or(0.0);
            let b = outputs.unresolved_kg.get(k).copied().unwrap_or(0.0);
            max = max.max((a - b).abs() / a.max(b).max(1e-9));
        }
        Ok(WorksAudit {
            inputs,
            held,
            released,
            emitted,
            max_relative_error: max,
            balanced: max <= ACCOUNT_TOLERANCE,
        })
    }

    pub(super) fn validate_works(&self, region: &Region) -> Result<()> {
        if self.works.is_empty()
            && self.works_store.is_empty()
            && self.works_released.is_empty()
            && self.works_pending.is_empty()
            && self.works_account.is_empty()
            && self.received_lots.is_empty()
        {
            return Ok(());
        }
        let settings = WorksSettings::bundled()?;
        let e = elements()?;
        for (id, w) in &self.works {
            ensure(
                *id == w.id
                    && *id > WORKS_ID_BASE
                    && w.grams_per_day > 0
                    && w.grams_per_day <= settings.max_grams_per_day
                    && w.crew_count == crew_of(settings, w)?
                    && (w.kind == WorksKind::PowerHouse) == w.power.is_some()
                    && (w.kind == WorksKind::ChlorAlkaliWorks) == w.chlor_alkali.is_some()
                    && (w.kind == WorksKind::AmmoniaWorks) == w.ammonia.is_some()
                    && (w.kind == WorksKind::NitricWorks) == w.nitric.is_some()
                    && (w.kind == WorksKind::Refinery) == w.refinery.is_some()
                    && (w.kind == WorksKind::ElectrolyticRefinery) == w.electrolytic.is_some()
                    && (w.kind == WorksKind::CopperSmelterWorks) == w.copper_smelter.is_some()
                    && (w.kind == WorksKind::SilverRefinery) == w.silver_refinery.is_some()
                    && (w.kind == WorksKind::MercuryWorks) == w.mercury.is_some()
                    && w.mercury.as_ref().is_none_or(MercuryWorksState::validate)
                    && (w.kind == WorksKind::SilverPatioWorks) == w.silver_patio.is_some()
                    && w.silver_patio
                        .as_ref()
                        .is_none_or(SilverPatioState::validate)
                    && (w.kind == WorksKind::ShaleRetortWorks) == w.shale_retort.is_some()
                    && (w.kind == WorksKind::RubberWorks) == w.rubber.is_some()
                    && (w.kind == WorksKind::PowderMagazine) == w.magazine.is_some()
                    && matches!(
                        w.kind,
                        WorksKind::UraniumWorks | WorksKind::MonaziteWorks | WorksKind::RadiumRoom
                    ) == w.nuc.is_some()
                    && (w.kind.is_ferm() || w.kind.is_ferm2()) == w.ferm.is_some()
                    && w.ferm
                        .as_ref()
                        .is_none_or(|f| ferm::checked_ferm(w.kind, w.grams_per_day, f).is_ok())
                    && w.kind.is_resin() == w.resin.is_some()
                    && w.resin
                        .as_ref()
                        .is_none_or(|r| resin::checked_resin(w.kind, w.grams_per_day, r).is_ok())
                    && (!w.kind.is_cellulose() || cellulose::checked_cellulose_works(w).is_ok())
                    && w.magazine.as_ref().is_none_or(|m| m.validate().is_ok())
                    && w.rubber
                        .as_ref()
                        .is_none_or(|r| rubber::checked_rubber(w.grams_per_day, r.cure).is_ok())
                    && w.refinery.as_ref().is_none_or(|r| {
                        refining::checked_refinery(w.grams_per_day, &r.input).is_ok()
                    })
                    && w.shale_retort
                        .is_none_or(|_| refining::checked_retort_works(w.grams_per_day).is_ok())
                    && (!matches!(w.kind, WorksKind::TarDistillery | WorksKind::AlizarinWorks)
                        || dyestuff::checked_dyestuff(w.kind, w.grams_per_day).is_ok())
                    && w.nitric.as_ref().is_none_or(|n| {
                        nitric::checked_nitric(w.grams_per_day, n.input).is_ok()
                            && Self::valid_nitric(n).unwrap_or(false)
                    })
                    && w.ammonia.as_ref().is_none_or(|a| {
                        ammonia::checked_ammonia(w.grams_per_day, a.input).is_ok()
                            && a.catalyst.validate(e).is_ok()
                            && a.catalyst_days_left
                                <= AmmoniaSettings::bundled().map_or(0, |s| s.catalyst_life_days)
                    })
                    && w.power.as_ref().is_none_or(|p| {
                        power_house::checked_power(p.input).is_ok()
                            && (p.input.engine == chemifacta_core::power::Engine::WaterWheel)
                                == p.wheel.is_some()
                            && p.wheel.is_none_or(|s| s.head_m > 0.0 && s.slope > 0.0)
                    })
                    && w.chlor_alkali.as_ref().is_none_or(|c| {
                        chlor_alkali::checked_chlor_alkali(c.input).is_ok()
                            && c.anode_charge_left_c.is_finite()
                            && c.anode_charge_left_c >= 0.0
                            && c.anodes.validate(e).is_ok()
                    })
                    && (w.kind == WorksKind::LoggingCamp) == w.cell.is_some()
                    && (w.kind == WorksKind::LoggingCamp || w.camp.is_none())
                    && (w.kind == WorksKind::CharcoalKiln) == w.temperature_c.is_some()
                    && (w.kind == WorksKind::BlastFurnace) == w.furnace.is_some()
                    && (w.kind == WorksKind::Glassworks) == w.glassworks.is_some()
                    && (w.kind == WorksKind::LimeKiln) == w.lime_fuel.is_some()
                    && (w.kind == WorksKind::PorcelainKiln) == w.porcelain.is_some()
                    && w.porcelain
                        .is_none_or(|p| checked_porcelain(settings, p).is_ok())
                    && (w.kind == WorksKind::SuperphosphateWorks) == w.superphosphate.is_some()
                    && (w.kind == WorksKind::AmmoniumSulfateWorks) == w.ammonium_sulfate.is_some()
                    && (!w.has_scrubber || w.kind == WorksKind::CokeOvens)
                    && (w.kind == WorksKind::SoapWorks) == w.soapworks.is_some()
                    && w.glassworks
                        .is_none_or(|g| checked_batch(settings, g.input).is_ok())
                    && w.ammonium_sulfate.as_ref().is_none_or(|a| {
                        ammonium_sulfate::checked_ammonium_sulfate(
                            settings,
                            w.grams_per_day,
                            AmmoniumSulfateInput {
                                fuel: a.fuel,
                                feed: a.feed,
                            },
                        )
                        .is_ok()
                            && a.mother_liquor
                                .as_ref()
                                .is_none_or(|ml| ml.validate(e).is_ok())
                    })
                    && w.superphosphate.as_ref().is_none_or(|s| {
                        superphosphate::checked_superphosphate(
                            settings,
                            w.grams_per_day,
                            SuperphosphateInput {
                                feed: s.feed,
                                curing_days: s.curing_days,
                            },
                        )
                        .is_ok()
                            && s.den
                                .iter()
                                .all(|b| b.ready_day > b.mix_day && b.lot.mass_kg(e).is_ok())
                    })
                    && w.soapworks.as_ref().is_none_or(|s| {
                        soap::checked_soap(settings, s.input).is_ok()
                            && w.rate_change
                                .as_ref()
                                .map_or(w.grams_per_day, |c| c.grams_per_day)
                                == s.input.batch_fat_grams.div_ceil(4)
                            && s.in_batch.as_ref().is_none_or(|b| {
                                b.days_done > 0
                                    && b.days_done < b.days_total
                                    && b.soap.validate(e).is_ok()
                                    && b.mud_scum.validate(e).is_ok()
                                    && b.glycerin.as_ref().is_none_or(|g| {
                                        s.recovery.is_some()
                                            && g.crude.validate(e).is_ok()
                                            && g.salt.validate(e).is_ok()
                                            && g.fuel_kg.is_finite()
                                            && g.fuel_kg >= 0.0
                                    })
                            })
                            && s.recovery.as_ref().is_none_or(|r| {
                                r.salt.as_ref().is_none_or(|l| l.validate(e).is_ok())
                            })
                    })
                    && w.furnace.as_ref().is_none_or(|f| {
                        checked_furnace(
                            settings,
                            FurnaceInput {
                                fuel: f.fuel,
                                limestone_kg_per_t: f.limestone_kg_per_t,
                                stove: f.stove,
                                blast_c: f.blast_c,
                            },
                        )
                        .is_ok_and(|c| c.blast_c == f.blast_c)
                    })
                    && w.rate_change.is_none_or(|c| {
                        c.grams_per_day > 0
                            && c.grams_per_day <= settings.max_grams_per_day
                            && !matches!(
                                w.kind,
                                WorksKind::PowerHouse
                                    | WorksKind::ChlorAlkaliWorks
                                    | WorksKind::AmmoniaWorks
                                    | WorksKind::NitricWorks
                                    | WorksKind::ShaleRetortWorks
                                    | WorksKind::Refinery
                                    | WorksKind::RubberWorks
                                    | WorksKind::PowderMagazine
                            )
                            && !w.kind.is_resin()
                            && !w.kind.is_ferm()
                            && !w.kind.is_ferm2()
                            && !w.kind.is_cellulose()
                            && settings
                                .crew(w.kind, c.grams_per_day)
                                .is_ok_and(|n| n == c.crew_count)
                    }),
                "works state",
            )?;
            if let Some(cell) = w.cell {
                ensure(region.forest_cell(cell).is_ok(), "logging camp cell")?;
            }
            if let Some(n) = &w.nuc {
                let nw = &WorksSettings::bundled()?.nuc1.work;
                ensure(
                    n.ventilation_per_hour >= nw.ventilation_min_per_hour
                        && n.ventilation_per_hour <= nw.ventilation_max_per_hour,
                    "NUC1 works ventilation",
                )?;
                let ns = &WorksSettings::bundled()?.nuc1.safety;
                ensure(
                    n.safety
                        .roster_factor
                        .is_none_or(|f| (1.0..=ns.roster_max_factor).contains(&f))
                        && [
                            (n.safety.feed_distance_m, nw.feed_distance_m),
                            (n.safety.product_distance_m, nw.product_distance_m),
                        ]
                        .iter()
                        .all(|(d, base)| {
                            d.is_none_or(|d| (*base..=ns.distance_max_m).contains(&d))
                        }),
                    "NUC1 works safety",
                )?;
            }
            if let Some(hold_up) = w.furnace.as_ref().and_then(|f| f.hold_up.as_ref()) {
                hold_up.validate(e).map_err(error)?;
            }
            if let Some(patio) = &w.silver_patio {
                patio.validate_lots(e)?;
            }
        }
        for (item, lot) in &self.works_store {
            ensure(is_item(item), "works item")?;
            lot.validate(e).map_err(error)?;
        }
        if let Some(order) = self.nitre_order {
            ensure(order.validate()?, "nitre order")?;
        }
        for order in self.explosive_orders.values() {
            ensure(order.validate()?, "explosive order")?;
        }
        // MET1d-3: an item's places hold the item's mass.
        for (item, places) in &self.works_places {
            let lot = self
                .works_store
                .get(item)
                .ok_or_else(|| error("places of an item not held"))?;
            let total = lot_kg(lot)?;
            let sum: f64 = places.iter().map(|p| p.kg).sum();
            ensure(
                places.iter().all(|p| p.kg.is_finite() && p.kg > 0.0)
                    && (sum - total).abs() <= 1e-9 * total.max(1e-9),
                "places of a works item",
            )?;
        }
        for y in self.received_lots.values() {
            y.lot.validate(e).map_err(error)?;
        }
        for r in self.works_released.values() {
            // A mine's blasting releases under the mine's number (ACID2e), which
            // is under the works' numbers.
            ensure(
                r.works == 0 || r.works > super::mine::MINE_ID_BASE,
                "released lot",
            )?;
            r.lot.validate(e).map_err(error)?;
        }
        self.validate_glass_grades()?;
        self.validate_porcelain_grades()?;
        ensure(self.works_audit()?.balanced, "works element account")
    }
}

/// GEO1d-5: a porcelain body within the form: some part, none above the limit,
/// the kiln's temperature and hold inside the range of the porcelain kiln.
pub(super) fn checked_porcelain(
    settings: &WorksSettings,
    input: PorcelainInput,
) -> Result<PorcelainInput> {
    let max = settings.porcelain.max_part_kg_per_t;
    let in_range = chemifacta_core::kiln::porcelain_in_range(
        f64::from(input.kiln_c),
        f64::from(input.hold_hours),
    )
    .map_err(error)?;
    if input.parts_kg_per_t() == 0
        || [
            input.kaolin_kg_per_t,
            input.sand_kg_per_t,
            input.feldspar_ore_kg_per_t,
        ]
        .iter()
        .any(|p| *p > max)
        || !in_range
    {
        return Err(refusal(WorksRefusal::InvalidBatch));
    }
    Ok(input)
}

/// CER1d: a batch within the form: some part, none above the limit.
pub(super) fn checked_batch(settings: &WorksSettings, input: GlassInput) -> Result<GlassInput> {
    let max = settings.glass.max_part_kg_per_t;
    if input.parts_kg_per_t() == 0
        || [
            input.sand_kg_per_t,
            input.soda_ash_kg_per_t,
            input.limestone_kg_per_t,
            input.cullet_kg_per_t,
        ]
        .iter()
        .any(|p| *p > max)
    {
        return Err(refusal(WorksRefusal::InvalidBatch));
    }
    Ok(input)
}

/// MET1d-2: the furnace form within the settings (the stove's default
/// blast temperature filled in).
fn checked_furnace(settings: &WorksSettings, input: FurnaceInput) -> Result<FurnaceInput> {
    if input.limestone_kg_per_t > settings.furnace.max_limestone_kg_per_t {
        return Err(refusal(WorksRefusal::InvalidLimestone));
    }
    let blast_c = if input.stove {
        let c = input
            .blast_c
            .unwrap_or(settings.furnace.default_hot_blast_c);
        if !settings.hot_blast_ok(c)? {
            return Err(refusal(WorksRefusal::InvalidBlast));
        }
        Some(c)
    } else {
        if input.blast_c.is_some() {
            return Err(refusal(WorksRefusal::InvalidBlast));
        }
        None
    };
    Ok(FurnaceInput { blast_c, ..input })
}

/// Whether the furnace model can take a lot as its ore (iron oxides and
/// minerals of the model only).
fn furnace_ore(lot: &Lot) -> bool {
    lot.material == ORE_MATERIAL
        && lot.phase_mol(Species::Hematite) + lot.phase_mol(Species::Magnetite) > 0.0
        && lot.components.iter().all(|c| match c {
            Component::Phase { species, .. } => matches!(
                species,
                Species::Hematite
                    | Species::Magnetite
                    | Species::Wustite
                    | Species::Quartz
                    | Species::Calcite
                    | Species::Lime
                    // MET1d-2b: the clay of new region 3 ores.
                    | Species::Kaolinite
                    | Species::Corundum
                    | Species::Periclase
            ),
            Component::Unresolved { .. } => true,
            _ => false,
        })
}

/// A share of the warehouse's lots of one kind, taken from the lots of the
/// cheapest haul first (MET1d-3; before, in mine-id order).
struct Draw {
    /// (lot, µg to take, freight silver per kg of the lot's place).
    parts: Vec<(LotKey, u128, f64)>,
    /// The same share of the lots' compositions (for the plan).
    lot: Option<Lot>,
    kg: f64,
}
impl Draw {
    /// Silver of the freight of `share` of the draw.
    fn freight(&self, share: f64) -> f64 {
        self.parts
            .iter()
            .map(|(_, ug, rate)| ((*ug as f64) * share).floor() / 1e9 * rate)
            .sum()
    }
}
/// MET1d-3: what a works' day reads besides the warehouse: the region, the
/// road and the silver left for the freight.
pub(super) struct Today<'a> {
    pub region: &'a Region,
    pub road: &'a mut Haul,
    pub available: u64,
}
/// MET1d-3: the parts of a warehouse item to bring to a works.
#[derive(Debug, Clone, Default)]
pub struct ItemPlan {
    /// (place, kg).
    pub parts: Vec<(Option<Position>, f64)>,
    pub kg: f64,
    /// Silver.
    pub freight: f64,
}

impl RegionalIndustry {
    /// Ore (or limestone) lots of the warehouse (whole-ore lots by mine id,
    /// then lots received from other regions).
    fn furnace_lots(&self, material: &str) -> Vec<(LotKey, &MineYard)> {
        self.warehouse_lots()
            .into_iter()
            .filter(|(k, y)| {
                !matches!(k, LotKey::Seam(..))
                    && y.lot.material == material
                    && (material != ORE_MATERIAL || furnace_ore(&y.lot))
            })
            .collect()
    }
    /// Up to `kg` of the warehouse lots of `material`, from the lots of the
    /// cheapest haul to the furnace at `to` first (MET1d-3).
    fn draw(
        &self,
        material: &str,
        kg: f64,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<Draw> {
        let mut left = (kg.max(0.0) * 1e9).floor() as u128;
        let mut draw = Draw {
            parts: Vec::new(),
            lot: None,
            kg: 0.0,
        };
        let keys: Vec<LotKey> = self
            .furnace_lots(material)
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        for (key, rate) in self.lots_by_freight(&keys, road, region, to)? {
            if left == 0 {
                break;
            }
            let yard = self
                .warehouse_lot(&key)
                .ok_or_else(|| error("furnace lot"))?;
            let total = mass(&yard.stock)?;
            let take = left.min(total);
            if take == 0 {
                continue;
            }
            left -= take;
            let part = yard.lot.scaled(take as f64 / total as f64);
            draw.kg += take as f64 / 1e9;
            draw.lot = Some(match draw.lot {
                Some(lot) => lot.merged(&part).map_err(error)?,
                None => part,
            });
            draw.parts.push((key, take, rate));
        }
        Ok(draw)
    }
    /// Take `share` of a draw from the warehouse (whole µg, never more).
    fn take_draw(&mut self, draw: &Draw, share: f64) -> Result<Option<Lot>> {
        let mut out: Option<Lot> = None;
        for (key, ug, _) in &draw.parts {
            let take = ((*ug as f64) * share).floor() as u128;
            if take == 0 {
                continue;
            }
            let lot = self.issue_warehouse_lot(key, take.min(*ug))?;
            out = Some(match out {
                Some(held) => held.merged(&lot).map_err(error)?,
                None => lot,
            });
        }
        Ok(out)
    }

    fn furnace_ready(&self, works: &Works) -> Result<std::result::Result<(), WorksReason>> {
        let state = works
            .furnace
            .as_ref()
            .ok_or_else(|| error("blast furnace without its settings"))?;
        if self.furnace_lots(ORE_MATERIAL).is_empty() {
            let e = elements()?;
            let other_iron = self.cinder_micrograms()? > 0
                || self.warehouse_lots().into_iter().map(|(_, y)| y).any(|y| {
                    y.lot.material != LIMESTONE_MATERIAL
                        && y.lot.material != "material.coal"
                        && y.lot
                            .element_mol(e)
                            .is_ok_and(|m| m.get("Fe").is_some_and(|n| *n > 0.0))
                });
            return Ok(Err(if other_iron {
                WorksReason::OreOutOfRange
            } else {
                WorksReason::NoOre
            }));
        }
        match self.works_store.get(state.fuel.item()) {
            Some(lot) if lot_kg(lot)? > 0.0 => {}
            _ => return Ok(Err(WorksReason::NoFuel)),
        }
        if state.limestone_kg_per_t > 0 && self.furnace_lots(LIMESTONE_MATERIAL).is_empty() {
            return Ok(Err(WorksReason::NoLimestone));
        }
        Ok(Ok(()))
    }

    /// One day of a blast furnace (MET1d-2): the set ore and its limestone
    /// from the warehouse, the fuel the heat balance needs (or the share of
    /// the charge the warehouse's fuel can keep hot), the pig iron and slag
    /// to the warehouse (the slag kept in the hearth while it does not
    /// flow), the top gas burned (in the stove, the rest at the throat).
    fn smelt_iron(
        &mut self,
        settings: &WorksSettings,
        works: &mut Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let (t, e) = (thermo()?, elements()?);
        let state = works
            .furnace
            .clone()
            .ok_or_else(|| error("blast furnace without its settings"))?;
        let rate_kg = works.grams_per_day as f64 / 1000.0;
        let ore = self.draw(ORE_MATERIAL, rate_kg, at.road, at.region, works.position)?;
        let Some(ore_lot) = ore.lot.clone() else {
            return Ok(Err(WorksReason::NoOre));
        };
        let flux = if state.limestone_kg_per_t > 0 {
            let d = self.draw(
                LIMESTONE_MATERIAL,
                ore.kg * f64::from(state.limestone_kg_per_t) / 1000.0,
                at.road,
                at.region,
                works.position,
            )?;
            if d.lot.is_none() {
                return Ok(Err(WorksReason::NoLimestone));
            }
            Some(d)
        } else {
            None
        };
        let flux_lot = flux.as_ref().and_then(|d| d.lot.clone());
        let range = |r: chemifacta_core::metallurgy::Error| match r {
            chemifacta_core::metallurgy::Error::Range(_) => Ok(WorksReason::FurnaceOutOfRange),
            other => Err(error(other)),
        };
        // The furnace's size: the make of its set charge.
        let make = match blast_furnace::pig_iron_kg(t, &ore_lot, flux_lot.as_ref(), e) {
            Ok(kg) => kg * rate_kg / ore.kg / 1000.0,
            Err(r) => return Ok(Err(range(r)?)),
        };
        let op = Operation {
            blast_k: state.blast_k(),
            stove: state.stove,
            scale: blast_furnace::scale(t, make).map_err(error)?,
        };
        // MET1d-3: the fuel the furnace can reach by road (all of it but
        // the places without a road), in the order of the cheapest haul.
        let fuel_store = self
            .works_store
            .get(state.fuel.item())
            .cloned()
            .ok_or_else(|| error("furnace fuel"))?;
        let reach = self.plan_item(
            at.road,
            at.region,
            state.fuel.item(),
            f64::INFINITY,
            works.position,
        )?;
        if reach.parts.is_empty() {
            return Ok(Err(WorksReason::NoFuel));
        }
        let fuel_held = fuel_store.scaled(reach.kg / lot_kg(&fuel_store)?);
        let fuel_held_kg = lot_kg(&fuel_held)?;
        let plan = |share: f64| {
            blast_furnace::plan(
                t,
                &ore_lot.scaled(share),
                flux_lot.as_ref().map(|l| l.scaled(share)).as_ref(),
                &fuel_held,
                &op,
                e,
            )
        };
        let full = match plan(1.0) {
            Ok(p) => p,
            Err(r) => return Ok(Err(range(r)?)),
        };
        // MET1d-2b: whether the slag flows is judged on the slag the planned
        // charge makes (its fuel's ash included) together with the slag held
        // in the hearth (SLAG1a 5.3); on a day it does not flow the charge is
        // cut and the slag stays in the hearth.
        let judged = match full {
            Some((share, fuel_kg)) => {
                let day_slag = blast_furnace::charge_products(
                    t,
                    &ore_lot.scaled(share),
                    flux_lot.as_ref().map(|l| l.scaled(share)).as_ref(),
                    &fuel_held.scaled(fuel_kg / fuel_held_kg),
                    e,
                );
                let day_slag = match day_slag {
                    Ok((_, slag)) => slag,
                    Err(r) => return Ok(Err(range(r)?)),
                };
                let in_hearth = match &state.hold_up {
                    Some(held) => held.merged(&day_slag).map_err(error)?,
                    None => day_slag,
                };
                Some(blast_furnace::slag_judgement(&in_hearth, e).map_err(error)?)
            }
            None => None,
        };
        let flows = judged.as_ref().is_some_and(|j| j.flows);
        let out_of_range = judged
            .as_ref()
            .is_some_and(|j| matches!(j.liquidus, Liquidus::Outside(_)));
        let stiff_share = if flows || judged.is_none() {
            1.0
        } else {
            settings.furnace.stiff_slag_charge_share
        };
        let planned = if stiff_share < 1.0 {
            match plan(stiff_share) {
                Ok(p) => p,
                Err(r) => return Ok(Err(range(r)?)),
            }
        } else {
            full
        };
        let mut record = WorksRecord {
            day,
            input_kg: 0.0,
            outputs_kg: BTreeMap::new(),
            gas_m3: None,
            heating_gas_m3: None,
            coke_scrubber_nh3_kg: None,
            furnace: Some(FurnaceRecord {
                fuel_kg: 0.0,
                limestone_kg: 0.0,
                pig_iron_kg: 0.0,
                slag_made_kg: 0.0,
                top_gas_m3: 0.0,
                stove_gas_m3: 0.0,
                top_gas_k: 0.0,
                blast_k: op.blast_k,
                charge_share: 0.0,
                slag_stiff: judged.is_some() && !flows && !out_of_range,
                slag_out_of_range: out_of_range,
                liquidus_k: judged.as_ref().and_then(|j| j.liquidus.kelvin()),
                hearth_k: None,
                heat_short: true,
                indirect_share: 0.0,
                gas_utilization: op.scale.gas_utilization,
                height_m: op.scale.height_m,
            }),
            kiln: None,
            superphosphate: None,
            wet_copper: None,
            lead_reverberatory: None,
            zinc_smelter: None,
            tin_smelter: None,
            bronze_foundry: None,
            tinplate: None,
            mercury: None,
            silver_patio: None,
            lead_blast: None,
            copper_smelter: None,
            silver_refinery: None,
            nuc: None,
            ammonium_sulfate: None,
            soap: None,
            power: None,
            chlor_alkali: None,
            ammonia: None,
            nitric: None,
            refinery: None,
            shale_retort: None,
            tar_distillery: None,
            alizarin: None,
            rubber: None,
            resin: None,
            ferm: None,
            cellulose: None,
            fire_refinery: None,
            electrolytic: None,
            haul_silver: 0,
            wages_silver: 0,
        };
        // The warehouse's fuel cannot keep even a hundredth of the charge
        // hot: nothing goes in today.
        let Some((share, fuel_kg)) = planned else {
            return Ok(Ok((record, 0)));
        };
        let charge = share * stiff_share;
        // MET1d-3: the day's freight (ore, limestone, fuel) before anything
        // is taken.
        let fuel_plan = self.plan_item(
            at.road,
            at.region,
            state.fuel.item(),
            fuel_kg,
            works.position,
        )?;
        let freight = charge_value(
            ore.freight(charge)
                + flux.as_ref().map_or(0.0, |d| d.freight(charge))
                + fuel_plan.freight,
        )?;
        if freight > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }
        let ore_taken = self
            .take_draw(&ore, charge)?
            .ok_or_else(|| error("furnace ore"))?;
        let flux_taken = match &flux {
            Some(d) => self.take_draw(d, charge)?,
            None => None,
        };
        let fuel = self
            .store_take_parts(state.fuel.item(), &fuel_plan.parts)?
            .ok_or_else(|| error("furnace fuel"))?;
        let smelt = blast_furnace::smelt(t, &ore_taken, flux_taken.as_ref(), &fuel, &op, e)
            .map_err(error)?;
        // Accounts: the ore and limestone left the regional account as
        // issued lots and enter the works'; the fuel was already held; the
        // blast is drawn from the air.
        self.works_account.inputs.add_lot(&ore_taken)?;
        if let Some(l) = &flux_taken {
            self.works_account.inputs.add_lot(l)?;
        }
        self.works_account.inputs.add_elements(
            &[
                ("O".to_owned(), 2.0 * smelt.blast_o2_mol),
                ("N".to_owned(), 2.0 * smelt.blast_n2_mol),
            ]
            .into_iter()
            .collect(),
        );
        let pig_kg = lot_kg(&smelt.pig_iron)?;
        let slag_kg = lot_kg(&smelt.slag)?;
        self.store_add_at(PIG_IRON, smelt.pig_iron.clone(), Some(works.position))?;
        let furnace = works
            .furnace
            .as_mut()
            .ok_or_else(|| error("blast furnace without its settings"))?;
        let mut tapped = 0.0;
        if flows {
            if let Some(held) = furnace.hold_up.take() {
                tapped += lot_kg(&held)?;
                self.store_add_at(SLAG, held, Some(works.position))?;
            }
            tapped += slag_kg;
            self.store_add_at(SLAG, smelt.slag.clone(), Some(works.position))?;
        } else {
            furnace.hold_up = Some(match furnace.hold_up.take() {
                Some(held) => held.merged(&smelt.slag).map_err(error)?,
                None => smelt.slag.clone(),
            });
        }
        // The top gas is burned: the stove's share heats the blast, the rest
        // burns at the throat [simplification: complete combustion].
        let mut gas: BTreeMap<String, f64> = BTreeMap::new();
        let mut gas_mol = 0.0;
        for (s, n) in &smelt.top_gas_mol {
            gas_mol += n;
            for (el, x) in s.composition() {
                *gas.entry((*el).to_owned()).or_default() += x * n;
            }
        }
        let (flue, air) = combustion(&gas)?;
        self.works_account.inputs.add_elements(&air);
        self.emit_flue(works, "furnace-flue", flue, day, emissions)?;
        let m3 = gas_mol * MOLAR_VOLUME_M3;
        record.input_kg = lot_kg(&ore_taken)?;
        record.outputs_kg = [(PIG_IRON.to_owned(), pig_kg), (SLAG.to_owned(), tapped)]
            .into_iter()
            .collect();
        record.furnace = Some(FurnaceRecord {
            fuel_kg: lot_kg(&fuel)?,
            limestone_kg: flux_taken.as_ref().map_or(Ok(0.0), lot_kg)?,
            pig_iron_kg: pig_kg,
            slag_made_kg: slag_kg,
            top_gas_m3: m3,
            stove_gas_m3: m3 * smelt.stove_gas_share,
            top_gas_k: smelt.top_gas_k,
            blast_k: smelt.blast_k,
            charge_share: charge,
            slag_stiff: !flows && !out_of_range,
            slag_out_of_range: out_of_range,
            liquidus_k: judged.as_ref().and_then(|j| j.liquidus.kelvin()),
            hearth_k: Some(smelt.judgement.hearth_k),
            heat_short: share < 1.0,
            indirect_share: smelt.indirect_share,
            gas_utilization: smelt.scale.gas_utilization,
            height_m: smelt.scale.height_m,
        });
        Ok(Ok((record, freight)))
    }
}
