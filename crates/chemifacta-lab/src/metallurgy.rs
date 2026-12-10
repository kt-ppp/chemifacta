//! MET1b-1 laboratory metallurgy on the bench: the crucible furnace (set
//! temperature or self-heated; in air or packed in charcoal), the laboratory
//! retort, and the wet gravimetric iron assay (digest in hydrochloric acid,
//! precipitate with ammonia, filter, ignite, weigh, calculate).
//!
//! All chemistry is `chemifacta_core::metallurgy`. Ore, coal, coke and the
//! products are composition-preserving lots held in `Bench::lots`; solutions
//! are vessel inventories speciated with the PHREEQC iron selection. True
//! model results stay in `Warning::Metallurgy`, which `player_view` redacts.
//! Every operation advances the bench clock by the time it needs
//! ([`operation_seconds`]) so that the research-time model (RT1) can use it.
//! This crate holds no display text.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        Error as MetError,
        assay::{self, Comp, Totals},
        lot::{Component, Lot},
        reduction::{self, CrucibleCharge, FurnaceResult, Heating},
        retort::{self, Carbonization, RetortSettings},
        thermo::{Species, Thermochemistry},
    },
    species::Species as CoreSpecies,
};
use serde::{Deserialize, Serialize};

use crate::{
    Lab, LabError,
    chemistry::{REFERENCE_K, core_error, finite, nonnegative},
    model::*,
};

/// Component stoichiometry of an aqueous species: (components, water).
type Stoichiometry = (Vec<(Comp, f64)>, f64);

/// Manifest tag of the MET1b-1 apparatus (replay selects it).
pub const MODEL_TAG: &str = "MET1b-1-metallurgy-lots-USGS-B2131-PHREEQC-iron-298.15K";

// Apparatus assumptions [provisional scenario settings, not sourced].
/// Air reaching the charge of an open crucible in the furnace, mol/s.
pub const FURNACE_AIR_MOL_PER_S: f64 = 2.0e-5;
/// Bringing the furnace and crucible to temperature, s.
pub const FURNACE_HEAT_UP_S: f64 = 1800.0;
/// Cooling a crucible or the retort before weighing, s.
pub const COOLING_S: f64 = 1800.0;

// Bench IDs (opaque; display names are catalog entries).
pub const ORE: &str = "met-ore";
pub const COAL: &str = "met-coal";
pub const CHARCOAL: &str = "met-charcoal";
pub const CHARGE: &str = "met-crucible-charge";
pub const PACK: &str = "met-crucible-pack";
pub const PRODUCT: &str = "met-crucible-product";
pub const PACK_RESIDUE: &str = "met-pack-residue";
pub const RETORT_CHARGE: &str = "met-retort-charge";
pub const COKE: &str = "met-retort-coke";
pub const TAR: &str = "met-retort-tar";
pub const LIQUOR: &str = "met-retort-liquor";
pub const GAS: &str = "met-retort-gas";
pub const ASSAY_SAMPLE: &str = "met-assay-sample";
pub const ACID: &str = "met-hydrochloric-acid";
pub const AMMONIA: &str = "met-ammonia";
pub const BEAKER: &str = "met-beaker";
pub const FILTRATE: &str = "met-filtrate";
pub const RESIDUE_PAPER: &str = "met-residue-paper";
pub const PRECIPITATE_PAPER: &str = "met-precipitate-paper";
pub const WASTE: &str = "met-waste";
pub const CRUCIBLE: &str = "met-crucible";
pub const BALANCE: &str = "met-balance";
pub const PH_METER: &str = "met-ph";
/// Derived "iron in the sample" result from the player's weighings.
pub const ANALYSIS: &str = "met-iron-analysis";
/// Derived "lead in the sample" and "silver in the sample" results from the
/// player's weighings (MET3S.1).
pub const LEAD_ANALYSIS: &str = "met-lead-analysis";
pub const SILVER_ANALYSIS: &str = "met-silver-analysis";
/// MET4: the "instrument" of a worked-out zinc fraction.
pub const ZINC_ANALYSIS: &str = "met-zinc-analysis";
/// MET5: the "instruments" of a worked-out tin or mercury fraction.
pub const TIN_ANALYSIS: &str = "met-tin-analysis";
pub const MERCURY_ANALYSIS: &str = "met-mercury-analysis";

/// Initial stocks of the standard bench [provisional scenario settings].
pub const ORE_STOCK_KG: f64 = 0.05;
pub const ORE_HEMATITE_MASS_FRACTION: f64 = 0.4;
pub const COAL_STOCK_KG: f64 = 0.005;
pub const CHARCOAL_STOCK_KG: f64 = 0.05;
/// 6 mol/L hydrochloric acid, 0.2 L; 15 mol/L aqueous ammonia, 0.1 L.
pub const ACID_MOL_PER_M3: f64 = 6000.0;
pub const ACID_STOCK_M3: f64 = 2.0e-4;
pub const AMMONIA_MOL_PER_M3: f64 = 15_000.0;
pub const AMMONIA_STOCK_M3: f64 = 1.0e-4;
/// The coal sample of the standard bench (a tabulated retort sample).
pub const STANDARD_COAL: &str = "usbm-tp140-650";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum FurnaceHeating {
    /// The furnace holds this temperature; the heat it needs is the result.
    Temperature { kelvin: f64 },
    /// No outside heat: the charge's own carbon burns in the air reaching it
    /// and the temperature is the result.
    ChargeFuel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FurnaceAtmosphere {
    /// Open crucible in the furnace air.
    Air,
    /// Crucible packed in charcoal from a lot.
    Charcoal,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FurnaceSettings {
    pub heating: FurnaceHeating,
    pub atmosphere: FurnaceAtmosphere,
    /// Time at temperature, s.
    pub hold_s: f64,
}

/// Backend truth of a metallurgy operation (redacted from the player).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MetallurgyEvaluation {
    Sample {
        mass_kg: f64,
        duration_s: f64,
    },
    Furnace {
        settings: FurnaceSettings,
        air_mol: f64,
        result: Box<FurnaceResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    Retort {
        result: Box<Carbonization>,
        duration_s: f64,
    },
    Digestion {
        digestion: assay::Digestion,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    Ignition {
        ferric_hydroxide_mol: f64,
        temperature_k: f64,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET1b-2: a lot received from outside the bench; `received_mol` are
    /// its elements (and `unresolved:<record>` masses, kg) brought in.
    Received {
        mass_kg: f64,
        received_mol: BTreeMap<String, f64>,
    },
    /// FIX5: a lot carried to another bench; `handed_mol` are the elements
    /// (and `unresolved:<record>` masses, kg) that left, as in `Received`.
    HandedOver {
        mass_kg: f64,
        handed_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    /// MET3a-1: a lead charge roasted and reacted in the reverberatory test
    /// furnace.
    LeadFurnace {
        result: Box<chemifacta_core::metallurgy::lead::ReverbResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET3a-1: the PbSO4 of a sample weighed; the sample's elements left
    /// the bench.
    LeadAssay {
        assay: chemifacta_core::metallurgy::lead::LeadAssay,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET3b-1: a lead bullion cupelled.
    Cupellation {
        result: Box<chemifacta_core::metallurgy::silver::CupelResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET3b-1: litharge reduced with carbon.
    LithargeReduction {
        result: Box<chemifacta_core::metallurgy::silver::ReduceResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET3b-1: one Pattinson step.
    Pattinson {
        result: Box<chemifacta_core::metallurgy::silver::PattinsonResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET5: a tin concentrate calcined.
    TinCalcine {
        result: Box<chemifacta_core::metallurgy::tin::TinCalcineResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET5: tin ore or rich slag smelted.
    TinSmelt {
        result: Box<chemifacta_core::metallurgy::tin::TinSmeltResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET5: crude tin liquated and poled.
    TinRefine {
        result: Box<chemifacta_core::metallurgy::tin::TinRefineResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET5: copper and tin melted together.
    BronzeCast {
        result: Box<chemifacta_core::metallurgy::tin::BronzeResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET5: black plate pickled and tinned.
    TinPlating {
        result: Box<chemifacta_core::metallurgy::tin::TinplateResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET5: cinnabar roasted and condensed.
    CinnabarRoast {
        result: Box<chemifacta_core::metallurgy::mercury::MercuryRoastResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET5: vermilion sublimed.
    Vermilion {
        result: Box<chemifacta_core::metallurgy::mercury::SublimeResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET5: a tin sample assayed.
    TinAssay {
        assay: chemifacta_core::metallurgy::tin::TinAssay,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET5: a mercury ore assayed with lime.
    MercuryAssay {
        assay: chemifacta_core::metallurgy::mercury::MercuryAssay,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET5: mercury and sulfur ground together (nothing leaves).
    Ethiops {
        result: Box<chemifacta_core::metallurgy::mercury::EthiopsResult>,
        duration_s: f64,
    },
    /// MET6: a heap of silver ore worked and washed.
    PatioHeap {
        result: Box<chemifacta_core::metallurgy::amalgam::PatioResult>,
        duration_s: f64,
    },
    /// MET6: silver amalgam distilled in the retort.
    AmalgamDistil {
        result: Box<chemifacta_core::metallurgy::amalgam::DistilResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET4: zinc blende roasted or calamine calcined.
    ZincRoast {
        result: Box<chemifacta_core::metallurgy::zinc::ZincRoastResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET4: one distillation of zinc in the retort.
    ZincRetort {
        result: Box<chemifacta_core::metallurgy::zinc::ZincRetortResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET4: the ZnO of a sample weighed; the sample's elements left the bench.
    ZincAssay {
        assay: chemifacta_core::metallurgy::zinc::ZincAssay,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET4: a bullion treated with zinc in the Parkes pot.
    ParkesKettle {
        result: Box<chemifacta_core::metallurgy::parkes::DesilverResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET4: the zinc of a Parkes crust distilled off.
    ZincCrustRetort {
        result: Box<chemifacta_core::metallurgy::parkes::CrustRetortResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET4: the zinc burnt out of desilvered lead.
    Dezincing {
        result: Box<chemifacta_core::metallurgy::parkes::DezincResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET2b-2: a copper sulfide charge roasted.
    CopperRoast {
        result: Box<chemifacta_core::metallurgy::copper_sulfide::RoastResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET2b-2: a roasted charge smelted to matte and slag.
    CopperMatte {
        result: Box<chemifacta_core::metallurgy::copper_sulfide::MatteResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET2b-2: a matte blown to blister copper.
    CopperConverter {
        result: Box<chemifacta_core::metallurgy::copper_sulfide::ConverterResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// MET1c-2: glassware washed; `discarded_mol` are the elements that went
    /// to the drain (vessel contents and wash water).
    Washed {
        discarded_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
}

impl MetallurgyEvaluation {
    /// Elements the bench took from (+) or gave to (-) the room.
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Furnace {
                atmosphere_exchange_mol,
                ..
            }
            | Self::LeadFurnace {
                atmosphere_exchange_mol,
                ..
            }
            | Self::LeadAssay {
                atmosphere_exchange_mol,
                ..
            }
            | Self::Cupellation {
                atmosphere_exchange_mol,
                ..
            }
            | Self::LithargeReduction {
                atmosphere_exchange_mol,
                ..
            }
            | Self::Pattinson {
                atmosphere_exchange_mol,
                ..
            }
            | Self::TinCalcine {
                atmosphere_exchange_mol,
                ..
            }
            | Self::TinSmelt {
                atmosphere_exchange_mol,
                ..
            }
            | Self::TinRefine {
                atmosphere_exchange_mol,
                ..
            }
            | Self::BronzeCast {
                atmosphere_exchange_mol,
                ..
            }
            | Self::TinPlating {
                atmosphere_exchange_mol,
                ..
            }
            | Self::AmalgamDistil {
                atmosphere_exchange_mol,
                ..
            }
            | Self::CinnabarRoast {
                atmosphere_exchange_mol,
                ..
            }
            | Self::Vermilion {
                atmosphere_exchange_mol,
                ..
            }
            | Self::TinAssay {
                atmosphere_exchange_mol,
                ..
            }
            | Self::MercuryAssay {
                atmosphere_exchange_mol,
                ..
            }
            | Self::ZincRoast {
                atmosphere_exchange_mol,
                ..
            }
            | Self::ZincRetort {
                atmosphere_exchange_mol,
                ..
            }
            | Self::ZincAssay {
                atmosphere_exchange_mol,
                ..
            }
            | Self::ParkesKettle {
                atmosphere_exchange_mol,
                ..
            }
            | Self::ZincCrustRetort {
                atmosphere_exchange_mol,
                ..
            }
            | Self::Dezincing {
                atmosphere_exchange_mol,
                ..
            }
            | Self::CopperRoast {
                atmosphere_exchange_mol,
                ..
            }
            | Self::CopperMatte {
                atmosphere_exchange_mol,
                ..
            }
            | Self::CopperConverter {
                atmosphere_exchange_mol,
                ..
            }
            | Self::Digestion {
                atmosphere_exchange_mol,
                ..
            }
            | Self::Ignition {
                atmosphere_exchange_mol,
                ..
            } => atmosphere_exchange_mol.clone(),
            Self::Received { received_mol, .. } => received_mol.clone(),
            Self::Washed { discarded_mol, .. } => {
                discarded_mol.iter().map(|(e, n)| (e.clone(), -n)).collect()
            }
            Self::HandedOver { handed_mol, .. } => {
                handed_mol.iter().map(|(e, n)| (e.clone(), -n)).collect()
            }
            _ => BTreeMap::new(),
        }
    }

    pub fn duration_s(&self) -> f64 {
        match self {
            Self::Sample { duration_s, .. }
            | Self::Furnace { duration_s, .. }
            | Self::Retort { duration_s, .. }
            | Self::Digestion { duration_s, .. }
            | Self::LeadFurnace { duration_s, .. }
            | Self::LeadAssay { duration_s, .. }
            | Self::Cupellation { duration_s, .. }
            | Self::LithargeReduction { duration_s, .. }
            | Self::Pattinson { duration_s, .. }
            | Self::TinCalcine { duration_s, .. }
            | Self::TinSmelt { duration_s, .. }
            | Self::TinRefine { duration_s, .. }
            | Self::BronzeCast { duration_s, .. }
            | Self::TinPlating { duration_s, .. }
            | Self::CinnabarRoast { duration_s, .. }
            | Self::PatioHeap { duration_s, .. }
            | Self::AmalgamDistil { duration_s, .. }
            | Self::Vermilion { duration_s, .. }
            | Self::TinAssay { duration_s, .. }
            | Self::MercuryAssay { duration_s, .. }
            | Self::Ethiops { duration_s, .. }
            | Self::ZincRoast { duration_s, .. }
            | Self::ZincRetort { duration_s, .. }
            | Self::ZincAssay { duration_s, .. }
            | Self::ParkesKettle { duration_s, .. }
            | Self::ZincCrustRetort { duration_s, .. }
            | Self::Dezincing { duration_s, .. }
            | Self::CopperRoast { duration_s, .. }
            | Self::CopperMatte { duration_s, .. }
            | Self::CopperConverter { duration_s, .. }
            | Self::Ignition { duration_s, .. } => *duration_s,
            Self::Received { .. } => 0.0,
            Self::Washed { duration_s, .. } | Self::HandedOver { duration_s, .. } => *duration_s,
        }
    }
}

/// MET1c-2: washing one piece of glassware (rinse, scrub, rinse, drain)
/// [provisional].
pub const GLASS_WASH_S: f64 = 100.0;
/// MET1c-2: wash water per piece of glassware [provisional].
pub const GLASS_WASH_WATER_KG: f64 = 0.02;
/// FIX5: carrying a lot to another bench of the laboratory [provisional].
pub const HAND_OVER_S: f64 = 60.0;

/// MET1c-2: what can be seen of a solid lot: its colour, and whether it
/// sticks to a magnet (metallic iron or magnetite above 1 % of its mass).
/// Colour by mass fractions, strongest pigment first: black (magnetite,
/// wustite, carbon, coal or tar matter) at 5 %, red-brown (hematite) at 5 %,
/// grey (metallic iron) at 5 %, brass yellow (pyrite) at 5 %, else white.
/// Metallic iron above half the mass is grey; coke is silver-grey
/// [simplification: from the phases only; grain size and lustre are not
/// modelled]. `None` for lots that are not solids (tar, liquor, gas).
pub fn appearance(lot: &Lot, elements: &ElementTable) -> Option<(Color, bool)> {
    const SOLIDS: [&str; 10] = [
        "material.crucible_product",
        "material.charcoal",
        "material.coke",
        "material.char",
        "material.coal",
        "material.hematite_ore",
        "material.pyrite_ore",
        "material.limestone_ore",
        "material.pyrite_cinder",
        "material.field_sample",
    ];
    if !SOLIDS.contains(&lot.material.as_str()) {
        return None;
    }
    let total = lot.mass_kg(elements).ok()?;
    if !total.is_finite() || total <= 0.0 {
        return None;
    }
    let kg = |species: Species| {
        chemifacta_core::metallurgy::lot::species_molar_mass(species, elements)
            .map(|m| lot.phase_mol(species) * m / total)
            .unwrap_or(0.0)
    };
    let iron = kg(Species::Iron);
    let magnetite = kg(Species::Magnetite);
    let hematite = kg(Species::Hematite);
    let mut black = magnetite + kg(Species::Wustite) + kg(Species::Carbon);
    let mut pyrite = 0.0;
    for c in &lot.components {
        match c {
            Component::Matrix { mass_kg, .. } => black += mass_kg / total,
            Component::Chemical {
                formula,
                phase,
                mol,
                ..
            } if formula == "FeS2" && phase == "s" => {
                pyrite +=
                    chemifacta_core::metallurgy::lot::species_molar_mass_formula(formula, elements)
                        .map(|m| mol * m / total)
                        .unwrap_or(0.0);
            }
            _ => {}
        }
    }
    let color = if iron >= 0.5 {
        Color::Grey
    } else if lot.material == "material.coke" {
        Color::SilverGrey
    } else if black >= 0.05 {
        Color::Black
    } else if hematite >= 0.05 {
        Color::RedBrown
    } else if iron >= 0.05 {
        Color::Grey
    } else if pyrite >= 0.05 {
        Color::Yellow
    } else {
        Color::White
    };
    Some((color, iron + magnetite >= 0.01))
}

/// MET1c: dissolved salts left on an ignited paper below this mass (1 % of
/// the 0.1 mg balance division) are taken as driven off [simplification].
pub const IGNITION_TRACE_KG: f64 = 1.0e-9;

/// Weighing out a sample [provisional].
pub const SAMPLING_S: f64 = 300.0;

/// NOTE2d: the blank of the iron analysis takes the digestion, the ignition
/// and the cooling of the analysis' standard steps [provisional], s.
pub const BLANK_IRON_SECONDS: f64 = 3600.0 + 1800.0 + COOLING_S;

/// Time a metallurgy operation needs on the bench, from its own inputs
/// (heat-up, hold or program, digestion, ignition, cooling). None for other
/// operations. The same value is added to the bench clock when it runs.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    Some(match op {
        Operation::Blank { of } => return crate::blank::blank_seconds(of),
        Operation::SampleLot { .. } => SAMPLING_S,
        Operation::ReceiveLot { .. } => 0.0,
        Operation::HandOverLot { .. } => HAND_OVER_S,
        Operation::FireCrucible { settings, .. } => {
            FURNACE_HEAT_UP_S + settings.hold_s.max(0.0) + COOLING_S
        }
        Operation::CarbonizeInRetort { settings, .. } => settings.program_seconds() + COOLING_S,
        Operation::DigestInAcid { seconds, .. } => seconds.max(0.0),
        Operation::IgnitePrecipitate { seconds, .. } => seconds.max(0.0) + COOLING_S,
        Operation::CalculateIronFraction { .. }
        | Operation::CalculateLeadFraction { .. }
        | Operation::CalculateSilverFraction { .. }
        | Operation::CalculateZincFraction { .. }
        | Operation::CalculateTinFraction { .. }
        | Operation::CalculateMercuryFraction { .. } => 0.0,
        Operation::CalcineTinOre { .. }
        | Operation::SmeltTin { .. }
        | Operation::SmeltTinSlag { .. }
        | Operation::RefineTin { .. }
        | Operation::CastBronze { .. }
        | Operation::DipTinplate { .. }
        | Operation::AssayTin { .. } => {
            return crate::tin::operation_seconds(op);
        }
        Operation::PatioHeap { .. } | Operation::DistilAmalgam { .. } => {
            return crate::patio::operation_seconds(op);
        }
        Operation::RoastCinnabar { .. }
        | Operation::AssayMercury { .. }
        | Operation::GrindEthiops { .. }
        | Operation::SublimeVermilion { .. } => {
            return crate::mercury::operation_seconds(op);
        }
        Operation::WeighLot { .. } => 0.0,
        Operation::FireLeadFurnace { .. } | Operation::AssayLead { .. } => {
            return crate::lead::operation_seconds(op);
        }
        Operation::Cupel { .. }
        | Operation::ReduceLitharge { .. }
        | Operation::PattinsonStep { .. } => {
            return crate::silver::operation_seconds(op);
        }
        Operation::RoastZincOre { .. }
        | Operation::DistilZinc { .. }
        | Operation::AssayZinc { .. }
        | Operation::ParkesDesilver { .. }
        | Operation::DistilZincCrust { .. }
        | Operation::DezincLead { .. } => {
            return crate::zinc::operation_seconds(op);
        }
        Operation::FireCopperRoast { .. }
        | Operation::FireCopperMatteFurnace { .. }
        | Operation::BlowCopperConverter { .. } => {
            return crate::copper::operation_seconds(op);
        }
        Operation::WashGlassware { vessels, .. } => GLASS_WASH_S * vessels.len() as f64,
        _ => return None,
    })
}

pub(crate) fn met(e: MetError) -> LabError {
    match e {
        MetError::Input(m) | MetError::Range(m) | MetError::Solve(m) => {
            LabError::Invalid(m.to_owned())
        }
        MetError::Data(m) | MetError::Balance(m) => LabError::Chemistry(m),
    }
}

fn thermo() -> Result<&'static Thermochemistry, LabError> {
    static T: OnceLock<Result<Thermochemistry, String>> = OnceLock::new();
    T.get_or_init(|| Thermochemistry::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

/// FNV-1a of the metallurgy data (change detector for the replay manifest).
pub(crate) fn data_fingerprint() -> Result<String, LabError> {
    let model = assay::model().map_err(met)?;
    let bytes = format!(
        "{:?}{:?}{:?}",
        thermo()?,
        retort::table().map_err(met)?,
        model
    );
    let hash = bytes.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    Ok(format!("MET1b-1-data-fnv1a64:{hash:016x}"))
}

fn add(map: &mut BTreeMap<String, f64>, e: &str, n: f64) {
    *map.entry(e.to_owned()).or_insert(0.0) += n;
}

fn amount(formula: &str, phase: Phase, mol: f64) -> ChemicalAmount {
    ChemicalAmount {
        formula: formula.into(),
        phase,
        mol,
    }
}

fn instrument(kind: InstrumentKind, resolution: f64, random_half_width: f64) -> Instrument {
    Instrument {
        kind,
        resolution,
        random_half_width,
        systematic_bias: 0.0,
        calibration: Calibration::Calibrated,
        uncalibrated_bias: 0.0,
    }
}

/// The standard metallurgy bench: ore (hematite in quartz), a tabulated coal
/// sample, charcoal (as carbon [simplification: no analysis yet]), 6 mol/L
/// hydrochloric acid, 15 mol/L ammonia, glassware, filter papers, a crucible,
/// an analytical balance and a pH meter. Nothing reacts on initialization.
pub fn metallurgy_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_metallurgy(standard_bench(1, false)?, seed)
}

/// MET1c: glassware sets of the metallurgy panel's bench. Each iron assay
/// takes a clean set (set 1 has the standard IDs) [provisional scenario
/// setting: the bench holds this many sets, no washing-up is modelled].
pub const ASSAY_SETS: usize = 8;
/// MET1c: distilled water for washing precipitates on the panel's bench.
pub const WASH_WATER: &str = "met-wash-water";
pub const WASH_WATER_STOCK_M3: f64 = 2.0e-3;

/// The assay glassware of set `n` (1-based; set 1 is the standard IDs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssaySet {
    pub beaker: String,
    pub filtrate: String,
    pub residue_paper: String,
    pub precipitate_paper: String,
    pub waste: String,
    pub crucible: String,
}

pub fn assay_set(n: usize) -> AssaySet {
    let id = |base: &str| {
        if n <= 1 {
            base.to_owned()
        } else {
            format!("{base}-{n}")
        }
    };
    AssaySet {
        beaker: id(BEAKER),
        filtrate: id(FILTRATE),
        residue_paper: id(RESIDUE_PAPER),
        precipitate_paper: id(PRECIPITATE_PAPER),
        waste: id(WASTE),
        crucible: id(CRUCIBLE),
    }
}

/// MET1c: the metallurgy panel's bench: the standard bench with
/// [`ASSAY_SETS`] glassware sets and a wash-water stock.
pub fn metallurgy_panel_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_metallurgy(standard_bench(ASSAY_SETS, true)?, seed)
}

fn standard_bench(sets: usize, wash_water: bool) -> Result<Bench, LabError> {
    let elements = ElementTable::builtin().map_err(core_error)?;
    let mut bench = Bench::default();
    let hem_kg = chemifacta_core::metallurgy::lot::species_molar_mass(Species::Hematite, &elements)
        .map_err(met)?;
    let qtz_kg = chemifacta_core::metallurgy::lot::species_molar_mass(Species::Quartz, &elements)
        .map_err(met)?;
    bench.lots.insert(
        ORE.into(),
        Lot::new(
            "material.hematite_ore",
            "met1b-standard-ore",
            vec![
                Component::Phase {
                    species: Species::Hematite,
                    mol: ORE_STOCK_KG * ORE_HEMATITE_MASS_FRACTION / hem_kg,
                },
                Component::Phase {
                    species: Species::Quartz,
                    mol: ORE_STOCK_KG * (1.0 - ORE_HEMATITE_MASS_FRACTION) / qtz_kg,
                },
            ],
        ),
    );
    let entry = retort::table()
        .map_err(met)?
        .iter()
        .find(|e| e.sample == STANDARD_COAL)
        .ok_or_else(|| LabError::Chemistry("standard coal".into()))?;
    bench.lots.insert(
        COAL.into(),
        Lot::coal(
            &entry.analysis(retort::table_source()),
            COAL_STOCK_KG,
            &elements,
        )
        .map_err(met)?,
    );
    let c_kg = chemifacta_core::metallurgy::lot::species_molar_mass(Species::Carbon, &elements)
        .map_err(met)?;
    bench.lots.insert(
        CHARCOAL.into(),
        Lot::new(
            "material.charcoal",
            "met1b-standard-charcoal",
            vec![Component::Phase {
                species: Species::Carbon,
                mol: CHARCOAL_STOCK_KG / c_kg,
            }],
        ),
    );
    let water = |m3: f64| {
        amount(
            "H2O",
            Phase::Liquid,
            m3 * 1000.0 / crate::chemistry::WATER_MOLAR_KG,
        )
    };
    let mut vessel =
        |id: &str, kind, material, capacity_m3: f64, inventory: Vec<ChemicalAmount>| {
            let mut spec = VesselSpec::beaker(capacity_m3);
            spec.kind = kind;
            spec.material = material;
            spec.maximum_temperature_k = 373.15;
            let mut v = Vessel::empty(spec);
            v.inventory = inventory;
            v.bath_k = Some(REFERENCE_K);
            bench.vessels.insert(id.into(), v);
        };
    // Dilute-volume proxy: the acid's water volume is its stock volume.
    vessel(
        ACID,
        VesselKind::ReagentBottle,
        Material::Borosilicate,
        3e-4,
        vec![
            water(ACID_STOCK_M3),
            amount("H+", Phase::Aqueous, ACID_STOCK_M3 * ACID_MOL_PER_M3),
            amount("Cl-", Phase::Aqueous, ACID_STOCK_M3 * ACID_MOL_PER_M3),
        ],
    );
    vessel(
        AMMONIA,
        VesselKind::ReagentBottle,
        Material::Borosilicate,
        2e-4,
        vec![
            water(AMMONIA_STOCK_M3),
            amount("NH3", Phase::Aqueous, AMMONIA_STOCK_M3 * AMMONIA_MOL_PER_M3),
        ],
    );
    if wash_water {
        vessel(
            WASH_WATER,
            VesselKind::ReagentBottle,
            Material::Borosilicate,
            2.5e-3,
            vec![water(WASH_WATER_STOCK_M3)],
        );
    }
    for n in 1..=sets.max(1) {
        let set = assay_set(n);
        for id in [&set.beaker, &set.filtrate, &set.waste] {
            vessel(
                id,
                VesselKind::Beaker,
                Material::Borosilicate,
                6e-4,
                Vec::new(),
            );
        }
        for id in [&set.residue_paper, &set.precipitate_paper] {
            vessel(
                id,
                VesselKind::FilterPaper,
                Material::Paper,
                1e-4,
                Vec::new(),
            );
        }
        vessel(
            &set.crucible,
            VesselKind::Crucible,
            Material::Porcelain,
            3e-5,
            Vec::new(),
        );
    }
    // Scenario instrument assumptions [provisional]: 0.1 mg balance.
    bench.instruments.insert(
        BALANCE.into(),
        instrument(InstrumentKind::Balance, 1e-7, 1e-7),
    );
    bench.instruments.insert(
        PH_METER.into(),
        instrument(InstrumentKind::PhMeter, 0.01, 0.0),
    );
    // MET3S: the panel's bench also holds the silver bench's two bullions
    // (a poor and a rich lead) to refine; the standard bench of `metallurgy_lab`
    // is as before.
    if wash_water {
        crate::silver::add_bullion_stock(&mut bench)?;
        // MET2S-1: and the copper bench's three ores and three fluxes.
        crate::copper::add_copper_stock(&mut bench)?;
        // MET4S: and the zinc bench's ores, charcoal, zinc and Parkes bullion.
        crate::zinc::add_zinc_stock(&mut bench)?;
        // MET5S: and the tin and mercury benches' ores, fuel, metals and sulfur.
        crate::tin::add_tin_stock(&mut bench)?;
        crate::mercury::add_mercury_stock(&mut bench)?;
        // MET6S: and the patio bench's ores, salt, blue vitriol and quicksilver.
        crate::patio::add_patio_stock(&mut bench)?;
    }
    Ok(bench)
}

impl Lab {
    /// MET1b-1 apparatus: lots, furnace, retort and the iron assay. Uses the
    /// brine caloric proxy for vessels (reaction heat of the assay solutions
    /// is not evaluated); furnace and retort heat are reported per operation.
    pub fn new_metallurgy(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_brine(bench, seed)?;
        lab.metallurgy_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-4-metallurgy".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint()?);
        let elements = &lab.chemistry.elements;
        for lot in lab.state.lots.values() {
            lot.validate(elements).map_err(met)?;
        }
        Ok(lab)
    }

    pub(crate) fn metallurgy(&self) -> Result<(), LabError> {
        if self.metallurgy_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_metallurgy for metallurgy apparatus".into(),
            ))
        }
    }

    pub(crate) fn take_lot(&self, b: &mut Bench, id: &str) -> Result<Lot, LabError> {
        b.lots
            .remove(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))
    }

    pub(crate) fn put_lot(&self, b: &mut Bench, id: &str, lot: Lot) -> Result<(), LabError> {
        if b.lots.contains_key(id) || b.vessels.contains_key(id) {
            return Err(LabError::Invalid(format!("container {id} is not empty")));
        }
        b.lots.insert(id.into(), lot);
        Ok(())
    }

    pub(crate) fn advance(&self, b: &mut Bench, seconds: f64) -> Result<(), LabError> {
        b.elapsed_s += nonnegative(seconds, "operation time")?;
        finite(b.elapsed_s, "clock").map(|_| ())
    }

    /// MET1b-2: place an outside lot (validated) in an empty container.
    pub(crate) fn receive_lot(
        &self,
        b: &mut Bench,
        to: &str,
        lot: &Lot,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        lot.validate(&self.chemistry.elements).map_err(met)?;
        let mass_kg = lot.mass_kg(&self.chemistry.elements).map_err(met)?;
        if !(mass_kg.is_finite() && mass_kg > 0.0) {
            return Err(LabError::Invalid("an empty lot cannot be received".into()));
        }
        let mut received_mol: BTreeMap<String, f64> =
            lot.element_mol(&self.chemistry.elements).map_err(met)?;
        for (record, kg) in lot.unresolved_kg() {
            *received_mol
                .entry(format!("unresolved:{record}"))
                .or_insert(0.0) += kg;
        }
        self.put_lot(b, to, lot.clone())?;
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::Received {
                mass_kg,
                received_mol,
            },
        )));
        Ok(())
    }

    /// FIX5: take the whole lot off the bench for another bench.
    pub(crate) fn hand_over_lot(
        &self,
        b: &mut Bench,
        from: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let elements = &self.chemistry.elements;
        let lot = self.take_lot(b, from)?;
        let mass_kg = lot.mass_kg(elements).map_err(met)?;
        let mut handed_mol: BTreeMap<String, f64> = lot.element_mol(elements).map_err(met)?;
        for (record, kg) in lot.unresolved_kg() {
            *handed_mol
                .entry(format!("unresolved:{record}"))
                .or_insert(0.0) += kg;
        }
        self.advance(b, HAND_OVER_S)?;
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::HandedOver {
                mass_kg,
                handed_mol,
                duration_s: HAND_OVER_S,
            },
        )));
        Ok(())
    }

    pub(crate) fn sample_lot(
        &self,
        b: &mut Bench,
        from: &str,
        to: &str,
        mass_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let elements = &self.chemistry.elements;
        let source = self.take_lot(b, from)?;
        let available = source.mass_kg(elements).map_err(met)?;
        if !(mass_kg.is_finite() && mass_kg > 0.0) || mass_kg > available {
            return Err(LabError::Invalid("requested mass exceeds the lot".into()));
        }
        let (taken, rest) = source.split(mass_kg / available).map_err(met)?;
        if mass_kg < available {
            b.lots.insert(from.into(), rest);
        }
        self.put_lot(b, to, taken)?;
        r.warnings.push(Warning::IdealDispensing);
        // MET1c: the balance is read when the weighing ends (the step's time,
        // as the research notebook requires of every reading).
        self.advance(b, SAMPLING_S)?;
        if let Some(i) = b.instruments.get(BALANCE) {
            r.measurements.push(crate::instruments::measure(
                mass_kg,
                Unit::Kilogram,
                to,
                BALANCE,
                b.elapsed_s,
                i,
                rng,
            )?);
        }
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::Sample {
                mass_kg,
                duration_s: SAMPLING_S,
            },
        )));
        Ok(())
    }

    /// MET1c: weigh a whole lot (reading only; the lot is unchanged).
    pub(crate) fn weigh_lot(
        &self,
        b: &mut Bench,
        lot: &str,
        instrument: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        // ORG1c: organic lots are weighed here too.
        let mass_kg = match (b.lots.get(lot), b.organic_lots.get(lot)) {
            (Some(found), _) => found.mass_kg(&self.chemistry.elements).map_err(met)?,
            (None, Some(found)) => found
                .mass_kg(&crate::organic::ledger()?, &self.chemistry.elements)
                .map_err(|e| LabError::Chemistry(e.to_string()))?,
            (None, None) => return Err(LabError::MissingVessel(lot.into())),
        };
        let i = b
            .instruments
            .get(instrument)
            .ok_or_else(|| LabError::MissingEquipment(instrument.into()))?;
        if i.kind != InstrumentKind::Balance {
            return Err(LabError::Invalid("weigh a lot on a balance".into()));
        }
        r.measurements.push(crate::instruments::measure(
            mass_kg,
            Unit::Kilogram,
            lot,
            instrument,
            b.elapsed_s,
            i,
            rng,
        )?);
        // MET1c-2: a solid product is looked at and tried with a magnet.
        if let Some(found) = b.lots.get(lot)
            && let Some((color, magnetic)) = appearance(found, &self.chemistry.elements)
        {
            r.observations.push(Observation {
                vessel: lot.into(),
                kind: ObservationKind::LotAppearance { color, magnetic },
            });
        }
        Ok(())
    }

    /// MET1c-2: wash glassware: contents and wash water to the drain, papers
    /// replaced, vessels back at room temperature. The heat they held is
    /// counted as escaped (the bench's heat ledger stays closed).
    pub(crate) fn wash_glassware(
        &self,
        b: &mut Bench,
        vessels: &[String],
        water: &str,
        water_kg: f64,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        if vessels.is_empty() || vessels.iter().any(|v| v == water) {
            return Err(LabError::Invalid("wash some glassware".into()));
        }
        let elements = &self.chemistry.elements;
        let before = self.chemistry.bench_enthalpy(b)?;
        let mut discarded = BTreeMap::new();
        let count = |inventory: &[ChemicalAmount], map: &mut BTreeMap<String, f64>| {
            for a in inventory {
                let f = chemifacta_core::formula::Formula::parse(&a.formula, elements)
                    .map_err(core_error)?;
                for (e, n) in f.composition() {
                    add(map, e, f64::from(*n) * a.mol);
                }
            }
            Ok::<(), LabError>(())
        };
        // The water: from the stock bottle, all to the drain.
        let mut stock = self.vessel(b, water)?.clone();
        let needed = nonnegative(water_kg, "wash water")? / crate::chemistry::WATER_MOLAR_KG;
        let held: f64 = stock
            .inventory
            .iter()
            .filter(|a| a.formula == "H2O" && a.phase == Phase::Liquid)
            .map(|a| a.mol)
            .sum();
        if needed > held {
            return Err(LabError::Invalid("not enough wash water".into()));
        }
        let used = vec![amount("H2O", Phase::Liquid, needed)];
        count(&used, &mut discarded)?;
        for a in &mut stock.inventory {
            if a.formula == "H2O" && a.phase == Phase::Liquid {
                let take = a.mol.min(needed);
                a.mol -= take;
            }
        }
        stock.inventory.retain(|a| a.mol > 0.0);
        b.vessels.insert(water.into(), stock);
        for id in vessels {
            let mut v = self.vessel(b, id)?.clone();
            count(&v.inventory, &mut discarded)?;
            v.inventory.clear();
            v.temperature_k = REFERENCE_K;
            v.equilibrium_ph = None;
            v.mixed = false;
            b.vessels.insert(id.clone(), v);
        }
        b.escaped_enthalpy_j += before - self.chemistry.bench_enthalpy(b)?;
        let duration_s = GLASS_WASH_S * vessels.len() as f64;
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::Washed {
                discarded_mol: discarded,
                duration_s,
            },
        )));
        self.advance(b, duration_s)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn fire_crucible(
        &self,
        b: &mut Bench,
        charge: &str,
        pack: Option<&str>,
        flux: Option<&str>,
        product: &str,
        pack_residue: Option<&str>,
        settings: &FurnaceSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        nonnegative(settings.hold_s, "hold time")?;
        let elements = &self.chemistry.elements;
        let mut lot = self.take_lot(b, charge)?;
        if let Some(id) = flux {
            // The flux is mixed into the charge (composition-preserving: the
            // components are added; the charge keeps its material name).
            let mut added = self.take_lot(b, id)?;
            added.material = lot.material.clone();
            lot = lot.merged(&added).map_err(met)?;
        }
        let pack_lot = match (settings.atmosphere, pack) {
            (FurnaceAtmosphere::Charcoal, Some(id)) => Some(self.take_lot(b, id)?),
            (FurnaceAtmosphere::Air, None) => None,
            _ => {
                return Err(LabError::Invalid(
                    "packing carbon is used exactly when packed in charcoal".into(),
                ));
            }
        };
        let air_mol = FURNACE_AIR_MOL_PER_S * settings.hold_s;
        let heating = match settings.heating {
            FurnaceHeating::Temperature { kelvin } => Heating::Isothermal {
                temperature_k: finite(kelvin, "furnace temperature")?,
            },
            FurnaceHeating::ChargeFuel => Heating::FuelFired {
                external_heat_j: 0.0,
            },
        };
        let result = reduction::fire(
            thermo()?,
            &CrucibleCharge {
                charge: lot,
                pack: pack_lot,
                air_mol,
                gas_mol: BTreeMap::new(),
                pressure_pa: 101_325.0,
            },
            heating,
            elements,
        )
        .map_err(met)?;
        let mut exchange = BTreeMap::new();
        add(
            &mut exchange,
            "O",
            2.0 * air_mol * reduction::AIR_OXYGEN_MOLE_FRACTION,
        );
        add(
            &mut exchange,
            "N",
            2.0 * air_mol * (1.0 - reduction::AIR_OXYGEN_MOLE_FRACTION),
        );
        for (s, n) in &result.off_gas_mol {
            for (e, a) in s.composition() {
                add(&mut exchange, e, -a * n);
            }
        }
        self.put_lot(b, product, result.product.clone())?;
        match (pack_residue, &result.pack_residue) {
            (Some(id), Some(lot)) => self.put_lot(b, id, lot.clone())?,
            (None, None) => {}
            _ => return Err(LabError::Invalid("pack residue container required".into())),
        }
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        let duration_s = FURNACE_HEAT_UP_S + settings.hold_s + COOLING_S;
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::Furnace {
                settings: *settings,
                air_mol,
                result: Box::new(result),
                duration_s,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, duration_s)
    }

    pub(crate) fn carbonize_in_retort(
        &self,
        b: &mut Bench,
        charge: &str,
        products: [&str; 4],
        settings: &RetortSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let lot = self.take_lot(b, charge)?;
        let result = retort::carbonize(&lot, settings, &self.chemistry.elements).map_err(met)?;
        for (id, product) in products.iter().zip([
            &result.coke,
            &result.tar_and_loss,
            &result.liquor,
            &result.gas,
        ]) {
            self.put_lot(b, id, product.clone())?;
        }
        r.warnings.push(Warning::ReactionHeatUnevaluated);
        let duration_s = settings.program_seconds() + COOLING_S;
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::Retort {
                result: Box::new(result),
                duration_s,
            },
        )));
        self.advance(b, duration_s)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn digest_in_acid(
        &self,
        b: &mut Bench,
        sample: &str,
        acid: &str,
        beaker: &str,
        acid_m3: f64,
        seconds: f64,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        nonnegative(seconds, "digestion time")?;
        if !self.vessel(b, beaker)?.inventory.is_empty() {
            return Err(LabError::Invalid("the beaker must be clean".into()));
        }
        let stock = self.vessel(b, acid)?.clone();
        let volume = self.chemistry.volume(&stock.inventory)?;
        if !(acid_m3.is_finite() && acid_m3 > 0.0) || acid_m3 > volume {
            return Err(LabError::Invalid("acid volume exceeds the stock".into()));
        }
        let lot = self.take_lot(b, sample)?;
        let f = acid_m3 / volume;
        let mut taken = Vec::new();
        let mut left = stock.clone();
        left.inventory.clear();
        for a in &stock.inventory {
            taken.push(amount(&a.formula, a.phase, a.mol * f));
            left.inventory
                .push(amount(&a.formula, a.phase, a.mol * (1.0 - f)));
        }
        b.vessels.insert(acid.into(), left);
        let free_h: f64 = self
            .chemistry
            .mixture(&taken)?
            .amount(&self.chemistry.species("H+", Phase::Aqueous)?)
            .0;
        let d = assay::digest(&lot, free_h).map_err(met)?;
        if d.fraction_dissolved < 1.0 {
            return Err(LabError::Invalid(
                "acid insufficient to digest the sample".into(),
            ));
        }
        let mut inventory = taken;
        for (c, n) in &d.dissolved {
            inventory.push(amount(c.formula(), Phase::Aqueous, *n));
        }
        inventory.push(amount("H2O", Phase::Liquid, d.water_formed_mol));
        for (s, n) in &d.residue {
            inventory.push(amount(s.formula(), Phase::Solid, *n));
        }
        let mut v = self.vessel(b, beaker)?.clone();
        v.inventory = self
            .chemistry
            .normalize(&self.net_components(&inventory)?)?;
        v.equilibrium_ph = None;
        b.vessels.insert(beaker.into(), v);
        let mut exchange = BTreeMap::new();
        add(&mut exchange, "H", -2.0 * d.hydrogen_mol);
        add(&mut exchange, "C", -d.carbon_dioxide_mol);
        add(&mut exchange, "O", -2.0 * d.carbon_dioxide_mol);
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::Digestion {
                digestion: d,
                duration_s: seconds,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.iron_equilibrium(b, beaker, r)?;
        self.advance(b, seconds)
    }

    /// Net H+ (negative totals become hydroxide) so the inventory holds no
    /// negative amounts before speciation.
    fn net_components(
        &self,
        inventory: &[ChemicalAmount],
    ) -> Result<Vec<ChemicalAmount>, LabError> {
        let mut h = 0.0;
        let mut out = Vec::new();
        for a in inventory {
            if a.formula == "H+" && a.phase == Phase::Aqueous {
                h += a.mol;
            } else {
                out.push(a.clone());
            }
        }
        if h >= 0.0 {
            out.push(amount("H+", Phase::Aqueous, h));
        } else {
            // H+ deficit: take water apart into OH- (charge and elements kept).
            out.push(amount("OH-", Phase::Aqueous, -h));
            out.push(amount("H2O", Phase::Liquid, h));
        }
        let mut merged: BTreeMap<(String, String), f64> = BTreeMap::new();
        for a in out {
            *merged
                .entry((a.formula.clone(), format!("{:?}", a.phase)))
                .or_insert(0.0) += a.mol;
        }
        let back: Vec<ChemicalAmount> = inventory
            .iter()
            .map(|a| (a.formula.clone(), a.phase))
            .chain([
                ("H+".to_owned(), Phase::Aqueous),
                ("OH-".to_owned(), Phase::Aqueous),
                ("H2O".to_owned(), Phase::Liquid),
            ])
            .filter_map(|(f, p)| {
                merged
                    .remove(&(f.clone(), format!("{p:?}")))
                    .map(|n| amount(&f, p, n))
            })
            .filter(|a| a.mol != 0.0)
            .collect();
        if back.iter().any(|a| a.mol < 0.0) {
            return Err(LabError::Invalid(
                "not enough water for the reaction".into(),
            ));
        }
        Ok(back)
    }

    pub(crate) fn ignite_precipitate(
        &self,
        b: &mut Bench,
        paper: &str,
        crucible: &str,
        temperature_k: f64,
        seconds: f64,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        nonnegative(seconds, "ignition time")?;
        if finite(temperature_k, "ignition temperature")? < assay::MINIMUM_IGNITION_K {
            return Err(LabError::Invalid(
                "too cool to ignite to constant mass".into(),
            ));
        }
        let pot = self.vessel(b, crucible)?;
        if pot.spec.kind != VesselKind::Crucible || !pot.inventory.is_empty() {
            return Err(LabError::Invalid("ignite into a clean crucible".into()));
        }
        let p = self.vessel(b, paper)?.clone();
        if p.spec.kind != VesselKind::FilterPaper {
            return Err(LabError::Invalid(
                "ignite the solids on a filter paper".into(),
            ));
        }
        let mix = self.chemistry.mixture(&p.inventory)?;
        let mut exchange = BTreeMap::new();
        let mut solids = Vec::new();
        let hydroxide = self.chemistry.species("Fe(OH)3", Phase::Solid)?;
        let mut ferric = 0.0;
        let mut trace_kg = 0.0;
        for (s, n) in mix.amounts() {
            if *s == hydroxide {
                ferric += n.0;
                continue;
            }
            match s.phase() {
                chemifacta_core::species::Phase::Solid => {
                    if *s == self.chemistry.species("C", Phase::Solid)? {
                        // Carbon burns off with the paper.
                        add(&mut exchange, "C", -n.0);
                        continue;
                    }
                    solids.push((s.clone(), n.0));
                }
                _ => {
                    // Retained liquor: water, ammonium chloride and free acid
                    // or ammonia leave as vapour; anything else would stay.
                    if !self.volatile(s)? {
                        let kg = s
                            .formula()
                            .molar_mass(&self.chemistry.elements)
                            .map_err(|e| LabError::Chemistry(e.to_string()))?
                            .0;
                        trace_kg += n.0 * kg;
                    }
                    for (e, a) in s.formula().composition() {
                        add(&mut exchange, e, -f64::from(*a) * n.0);
                    }
                }
            }
        }
        // MET1c [simplification]: salts left from the liquor are refused
        // (wash first) unless they are below IGNITION_TRACE_KG, 1 % of the
        // balance's 0.1 mg division, which is taken as driven off with the
        // liquor (a single wash never removes the last trace exactly).
        if trace_kg > IGNITION_TRACE_KG {
            return Err(LabError::Invalid(
                "wash the precipitate before ignition".into(),
            ));
        }
        if mix.total_charge().map_err(core_error)?.0.abs() > 1e-6 {
            return Err(LabError::Invalid("charged residue on the paper".into()));
        }
        // 2 Fe(OH)3 -> Fe2O3 + 3 H2O(g)
        add(&mut exchange, "H", -3.0 * ferric);
        add(&mut exchange, "O", -1.5 * ferric);
        let mut out = Vec::new();
        for (s, n) in solids {
            out.push(ChemicalAmount {
                formula: crate::chemistry::formula_of(&s),
                phase: Phase::Solid,
                mol: n,
            });
        }
        if ferric > 0.0 {
            out.push(amount("Fe2O3", Phase::Solid, ferric / 2.0));
        }
        let mut cleared = p.clone();
        cleared.inventory.clear();
        b.vessels.insert(paper.into(), cleared);
        let mut pot = self.vessel(b, crucible)?.clone();
        pot.inventory = self.chemistry.normalize(&out)?;
        b.vessels.insert(crucible.into(), pot);
        let duration_s = seconds + COOLING_S;
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::Ignition {
                ferric_hydroxide_mol: ferric,
                temperature_k,
                duration_s,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, duration_s)
    }

    fn volatile(&self, s: &CoreSpecies) -> Result<bool, LabError> {
        for (f, p) in [
            ("H2O", Phase::Liquid),
            ("H+", Phase::Aqueous),
            ("OH-", Phase::Aqueous),
            ("Cl-", Phase::Aqueous),
            ("NH3", Phase::Aqueous),
            ("NH4+", Phase::Aqueous),
        ] {
            if *s == self.chemistry.species(f, p)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// NOTE2d: the blank of the iron analysis: the reagents carried through
    /// the digestion, the filtration and the ignition with no sample, and
    /// the crucible weighed before and after.
    pub(crate) fn blank_iron(
        &self,
        b: &mut Bench,
        balance: &str,
        sample_kg: f64,
        seconds: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let i = b
            .instruments
            .get(balance)
            .ok_or_else(|| LabError::MissingEquipment(balance.into()))?
            .clone();
        if i.kind != InstrumentKind::Balance {
            return Err(LabError::Invalid("weighings need a balance".into()));
        }
        let factor = assay::gravimetric_factor(&self.chemistry.elements).map_err(met)?;
        self.advance(b, seconds)?;
        r.measurements.push(crate::blank::gravimetric(
            factor,
            sample_kg,
            &i,
            b.elapsed_s,
            CRUCIBLE,
            ANALYSIS,
            rng,
        )?);
        Ok(())
    }

    pub(crate) fn calculate_iron_fraction(
        &self,
        b: &Bench,
        balance: &str,
        residue_kg: f64,
        sample_kg: f64,
    ) -> Result<Measurement, LabError> {
        self.metallurgy()?;
        let i = b
            .instruments
            .get(balance)
            .ok_or_else(|| LabError::MissingEquipment(balance.into()))?;
        if i.kind != InstrumentKind::Balance {
            return Err(LabError::Invalid("weighings need a balance".into()));
        }
        if !(residue_kg.is_finite()
            && residue_kg >= 0.0
            && sample_kg.is_finite()
            && sample_kg > 0.0)
        {
            return Err(LabError::Invalid("weighings must be positive".into()));
        }
        let factor = assay::gravimetric_factor(&self.chemistry.elements).map_err(met)?;
        let value = residue_kg * factor / sample_kg;
        // Each mass is the difference of two readings (filled and tared).
        let u = ((i.random_half_width / 3.0_f64.sqrt()).hypot(i.resolution / 12.0_f64.sqrt()))
            .hypot(i.systematic_bias)
            * 2.0_f64.sqrt();
        let bound = 2.0 * (i.random_half_width + 0.5 * i.resolution + i.systematic_bias.abs());
        let rel_u = (u / residue_kg.max(1e-300)).hypot(u / sample_kg);
        let rel_bound = bound / residue_kg.max(1e-300) + bound / sample_kg;
        Ok(Measurement {
            vessel: CRUCIBLE.into(),
            instrument: ANALYSIS.into(),
            time_s: b.elapsed_s,
            value,
            unit: Unit::Fraction,
            // MET1c: one balance division of the residue, as a fraction (a
            // research record needs a positive resolution).
            resolution: factor * i.resolution / sample_kg,
            standard_uncertainty: value * rel_u,
            maximum_error: value * rel_bound,
            calibration: i.calibration,
        })
    }

    /// MET3S.1: a mass fraction worked from two of the player's weighings
    /// (`mass_kg` of what is weighed over `sample_kg`, times `factor` to the
    /// element), with the balance's uncertainty as the iron fraction has it.
    pub(crate) fn calculate_assay_fraction(
        &self,
        b: &Bench,
        balance: &str,
        mass_kg: f64,
        sample_kg: f64,
        factor: f64,
        instrument: &str,
    ) -> Result<Measurement, LabError> {
        self.metallurgy()?;
        let i = b
            .instruments
            .get(balance)
            .ok_or_else(|| LabError::MissingEquipment(balance.into()))?;
        if i.kind != InstrumentKind::Balance {
            return Err(LabError::Invalid("weighings need a balance".into()));
        }
        if !(mass_kg.is_finite() && mass_kg >= 0.0 && sample_kg.is_finite() && sample_kg > 0.0) {
            return Err(LabError::Invalid("weighings must be positive".into()));
        }
        let value = mass_kg * factor / sample_kg;
        let u = ((i.random_half_width / 3.0_f64.sqrt()).hypot(i.resolution / 12.0_f64.sqrt()))
            .hypot(i.systematic_bias)
            * 2.0_f64.sqrt();
        let bound = 2.0 * (i.random_half_width + 0.5 * i.resolution + i.systematic_bias.abs());
        let rel_u = (u / mass_kg.max(1e-300)).hypot(u / sample_kg);
        let rel_bound = bound / mass_kg.max(1e-300) + bound / sample_kg;
        Ok(Measurement {
            vessel: CRUCIBLE.into(),
            instrument: instrument.into(),
            time_s: b.elapsed_s,
            value,
            unit: Unit::Fraction,
            resolution: factor * i.resolution / sample_kg,
            standard_uncertainty: value * rel_u,
            maximum_error: value * rel_bound,
            calibration: i.calibration,
        })
    }

    /// MET3S.1: the lead of a weighed lead sulfate precipitate, as a mass
    /// fraction of the weighed sample.
    pub(crate) fn calculate_lead_fraction(
        &self,
        b: &Bench,
        balance: &str,
        pbso4_kg: f64,
        sample_kg: f64,
    ) -> Result<Measurement, LabError> {
        let e = &self.chemistry.elements;
        let pb =
            chemifacta_core::metallurgy::lot::species_molar_mass_formula("Pb", e).map_err(met)?;
        let sulfate = chemifacta_core::metallurgy::lot::species_molar_mass_formula("PbSO4", e)
            .map_err(met)?;
        self.calculate_assay_fraction(b, balance, pbso4_kg, sample_kg, pb / sulfate, LEAD_ANALYSIS)
    }

    /// MET3S.1: the silver of a weighed bead [simplification: the bead is
    /// taken as silver], as a mass fraction of the weighed sample.
    pub(crate) fn calculate_silver_fraction(
        &self,
        b: &Bench,
        balance: &str,
        bead_kg: f64,
        sample_kg: f64,
    ) -> Result<Measurement, LabError> {
        self.calculate_assay_fraction(b, balance, bead_kg, sample_kg, 1.0, SILVER_ANALYSIS)
    }

    /// Speciation of one vessel with the PHREEQC iron selection at 298.15 K.
    pub(crate) fn iron_equilibrium(
        &self,
        b: &mut Bench,
        id: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        let model = assay::model().map_err(met)?;
        let mut v = self.vessel(b, id)?.clone();
        v.equilibrium_ph = None;
        let lookup = self.iron_species(model)?;
        let mix = self.chemistry.mixture(&v.inventory)?;
        let water = self.chemistry.species("H2O", Phase::Liquid)?;
        let mut totals = Totals::default();
        let mut inert = Vec::new();
        let mut any_iron = false;
        for (s, n) in mix.amounts() {
            if *s == water {
                totals.water_mol += n.0;
            } else if let Some((nu, w)) = lookup.get(s) {
                for (c, k) in nu {
                    *totals.comps.entry(*c).or_insert(0.0) += k * n.0;
                }
                totals.water_mol += w * n.0;
                any_iron = true;
            } else if s.phase() == chemifacta_core::species::Phase::Solid {
                inert.push(ChemicalAmount {
                    formula: crate::chemistry::formula_of(s),
                    phase: Phase::Solid,
                    mol: n.0,
                });
            } else {
                return Err(LabError::Invalid(format!(
                    "{} is outside the iron assay solution model",
                    crate::chemistry::formula_of(s)
                )));
            }
        }
        if !any_iron || totals.water_mol <= 0.0 || v.temperature_k != REFERENCE_K {
            if v.temperature_k != REFERENCE_K {
                r.warnings.push(Warning::EquilibriumOutsideRange {
                    vessel: id.into(),
                    temperature_k: v.temperature_k,
                });
            }
            b.vessels.insert(id.into(), v);
            return Ok(());
        }
        let s = model.speciate(&totals).map_err(met)?;
        let mut inventory = vec![amount("H2O", Phase::Liquid, s.water_mol)];
        for (f, n) in &s.aqueous {
            inventory.push(amount(f, Phase::Aqueous, *n));
        }
        if s.ferric_hydroxide_mol > 0.0 {
            inventory.push(amount("Fe(OH)3", Phase::Solid, s.ferric_hydroxide_mol));
        }
        inventory.extend(inert);
        v.inventory = self.chemistry.normalize(&inventory)?;
        v.equilibrium_ph = Some(s.ph);
        b.vessels.insert(id.into(), v);
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        r.warnings.push(Warning::IdealActivity);
        if s.concentrated {
            r.warnings.push(Warning::ConcentratedSolutionExtrapolation);
        }
        Ok(())
    }

    fn iron_species(
        &self,
        model: &assay::IronAqueousModel,
    ) -> Result<BTreeMap<CoreSpecies, Stoichiometry>, LabError> {
        let mut out = BTreeMap::new();
        for f in model.aqueous_formulas() {
            let (nu, w) = model
                .decompose(&f, "aq")
                .ok_or_else(|| LabError::Chemistry(f.clone()))?;
            out.insert(self.chemistry.species(&f, Phase::Aqueous)?, (nu, w));
        }
        let (nu, w) = model
            .decompose("Fe(OH)3", "s")
            .ok_or_else(|| LabError::Chemistry("Fe(OH)3".into()))?;
        out.insert(self.chemistry.species("Fe(OH)3", Phase::Solid)?, (nu, w));
        out.entry(self.chemistry.species("OH-", Phase::Aqueous)?)
            .or_insert((vec![(Comp::H, -1.0)], 1.0));
        Ok(out)
    }
}

/// Weigh `mass_kg` of a lot into another container.
pub fn sample(lab: &mut Lab, from: &str, to: &str, mass_kg: f64) -> Result<StepResult, LabError> {
    lab.execute(Operation::SampleLot {
        from: from.into(),
        to: to.into(),
        mass_kg,
    })
}

/// Run the crucible furnace on the standard containers.
pub fn fire(lab: &mut Lab, settings: FurnaceSettings) -> Result<StepResult, LabError> {
    let packed = settings.atmosphere == FurnaceAtmosphere::Charcoal;
    lab.execute(Operation::FireCrucible {
        charge: CHARGE.into(),
        pack: packed.then(|| PACK.into()),
        product: PRODUCT.into(),
        pack_residue: packed.then(|| PACK_RESIDUE.into()),
        settings,
        flux: None,
    })
}

/// Run the retort on the standard containers.
pub fn carbonize(lab: &mut Lab, settings: RetortSettings) -> Result<StepResult, LabError> {
    lab.execute(Operation::CarbonizeInRetort {
        charge: RETORT_CHARGE.into(),
        coke: COKE.into(),
        tar: TAR.into(),
        liquor: LIQUOR.into(),
        gas: GAS.into(),
        settings,
    })
}

/// The whole assay on the standard bench up to the ignited, weighed residue
/// (helper for tests and scripted runs; players run the steps).
pub fn assay_steps(acid_m3: f64, ammonia_m3: f64) -> Vec<Operation> {
    vec![
        Operation::DigestInAcid {
            sample: ASSAY_SAMPLE.into(),
            acid: ACID.into(),
            beaker: BEAKER.into(),
            acid_m3,
            seconds: 3600.0,
        },
        Operation::Filter {
            from: BEAKER.into(),
            filtrate: FILTRATE.into(),
            paper: RESIDUE_PAPER.into(),
        },
        Operation::Transfer {
            from: AMMONIA.into(),
            to: FILTRATE.into(),
            fraction: ammonia_m3 / AMMONIA_STOCK_M3,
            selection: Selection::Liquid,
        },
        Operation::Filter {
            from: FILTRATE.into(),
            filtrate: WASTE.into(),
            paper: PRECIPITATE_PAPER.into(),
        },
        Operation::IgnitePrecipitate {
            paper: PRECIPITATE_PAPER.into(),
            crucible: CRUCIBLE.into(),
            temperature_k: 1173.15,
            seconds: 1800.0,
        },
        Operation::Measure {
            vessel: CRUCIBLE.into(),
            instrument: BALANCE.into(),
            tare_kg: VesselSpec::beaker(3e-5).tare_kg,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_follow_inputs() {
        let op = Operation::DigestInAcid {
            sample: "a".into(),
            acid: "b".into(),
            beaker: "c".into(),
            acid_m3: 1e-5,
            seconds: 1200.0,
        };
        assert_eq!(operation_seconds(&op), Some(1200.0));
        assert_eq!(
            operation_seconds(&Operation::Mix { vessel: "x".into() }),
            None
        );
    }
}
