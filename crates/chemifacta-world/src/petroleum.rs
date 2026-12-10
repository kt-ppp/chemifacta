//! PET1b (docs/process/PET1b.md): oil shale, cannel coal and conventional oil.
//!
//! A planet's petroleum systems are a pure function of the planet seed, the
//! region numbers and kinds, and `data/world/petroleum.toml`: [`petroleum_plan`] decides
//! which regions hold what (every planet gets at least one surface organic bed
//! and one conventional system), and [`Region::petroleum_system`] places them
//! on that region's generated terrain. They use their own random stream, so
//! region generation and older saves are unchanged. Nothing is saved until the
//! player first observes, maps or drills the region: then the derived system
//! is copied into the region's [`PetroleumRecord`], which also holds what the
//! player has learned and what has been taken from the ground.
//!
//! All arithmetic that decides outcomes is integer, so a seed gives the same
//! result on every build.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
};
use serde::{Deserialize, Serialize};

use crate::{Cell, Geology, Position, Region, RegionKind, WorldError, generation::mix, require};

const PPM: u64 = 1_000_000;
/// Stream tags (ASCII of "PET..."): separate from every generation stream.
const TAG_BED_GUARANTEE: u64 = 0x5045_5442_4544_4701;
const TAG_CONV_GUARANTEE: u64 = 0x5045_5443_4f4e_5602;
const TAG_EXTRA: u64 = 0x5045_5445_5854_5203;
const TAG_REALIZE: u64 = 0x5045_5452_4541_4c04;
const TAG_MAP: u64 = 0x5045_544d_4150_5305;
const TAG_WELL: u64 = 0x5045_5457_454c_4c06;
/// Fixed-point scale of the integer decline factor.
const FIXED: u128 = 1_000_000_000_000_000_000;

pub const CRUDE_OIL_RECORD: &str = "material.crude_oil";
pub const BED_MINERAL_RECORD: &str = "material.organic_bed_mineral_matter";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BedKind {
    OilShale,
    CannelCoal,
}
impl BedKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::OilShale => "oil_shale",
            Self::CannelCoal => "cannel_coal",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrudeFamily {
    Paraffinic,
    Naphthenic,
    SourHeavy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeepKind {
    Oil,
    Bitumen,
    Gas,
}
impl SeepKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Oil => "oil_seep",
            Self::Bitumen => "bitumen",
            Self::Gas => "gas_seep",
        }
    }
}

/// What an anticline holds. Barren ones look the same on a map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Charge {
    Oil,
    Gas,
    Barren,
}

/// A surface bed of oil shale or cannel coal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrganicBed {
    pub id: u32,
    pub kind: BedKind,
    pub position: Position,
    pub radius_m: u32,
    pub thickness_mm: u32,
    /// Retort oil, litres per tonne, and ammonium sulfate a retort can win;
    /// both follow from the organic matter below.
    pub oil_l_per_t: u32,
    pub ammonium_sulfate_g_per_t: u32,
    /// Vitrinite reflectance of the organic matter, 0.01 %.
    pub ro_hundredths: u32,
    /// Mineral matter (mass), ppm.
    pub mineral_ppm: u32,
    /// Organic element mass fractions, ppm (sum 1 000 000).
    pub organic_ppm: BTreeMap<String, u32>,
    pub reserve_g: u64,
}

/// An anticline over a reservoir rock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Structure {
    pub id: u32,
    pub position: Position,
    pub radius_m: u32,
    pub crest_depth_mm: u32,
    pub relief_mm: u32,
    pub reservoir: Geology,
    pub thickness_mm: u32,
    pub porosity_ppm: u32,
    pub charge: Charge,
    /// Radius of oil (or gas for a gas field); 0 for barren.
    pub hydrocarbon_radius_m: u32,
    /// Gas cap radius of an oil field; 0 for none.
    pub gas_cap_radius_m: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<CrudeFamily>,
    /// Recoverable oil, g (0 unless an oil field).
    pub recoverable_g: u64,
}

/// A surface sign of a structure below.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seep {
    pub id: u32,
    pub position: Position,
    pub kind: SeepKind,
    pub structure: u32,
    pub radius_m: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceRock {
    LacustrineShale,
    MarineShale,
    CoalMeasures,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapRock {
    Evaporite,
    Shale,
}

/// Where a conventional system's oil or gas came from and what holds it in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConventionalOrigin {
    pub source_rock: SourceRock,
    pub cap_rock: CapRock,
    /// Vitrinite reflectance of the source rock, 0.01 %.
    pub source_ro_hundredths: u32,
}

/// One region's petroleum system (ground truth).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionPetroleum {
    /// Data version it was derived with.
    pub version: String,
    pub beds: Vec<OrganicBed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<ConventionalOrigin>,
    pub structures: Vec<Structure>,
    pub seeps: Vec<Seep>,
}

impl RegionPetroleum {
    pub fn bed(&self, id: u32) -> Option<&OrganicBed> {
        self.beds.iter().find(|b| b.id == id)
    }
    pub fn structure(&self, id: u32) -> Option<&Structure> {
        self.structures.iter().find(|s| s.id == id)
    }
    pub fn seep(&self, id: u32) -> Option<&Seep> {
        self.seeps.iter().find(|s| s.id == id)
    }
}

/// What a region is given by the planet rules, before placement.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RegionPlan {
    pub bed: Option<BedKind>,
    pub conventional: Option<ConventionalPlan>,
}

impl RegionPlan {
    /// Whether anything shows at the surface (an outcrop or a seep). This is
    /// all an expedition report may say before the region is established.
    pub fn has_surface_signs(&self) -> bool {
        self.bed.is_some() || self.conventional.is_some_and(|c| c.seep)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConventionalPlan {
    pub family: CrudeFamily,
    pub seep: bool,
    pub guaranteed: bool,
}

// ---------------------------------------------------------------------------
// Data
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BedWeight {
    pub region_kind: RegionKind,
    pub bed: BedKind,
    pub weight: u64,
    pub extra_ppm: u64,
    pub history_note: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConventionalWeight {
    pub region_kind: RegionKind,
    pub weight: u64,
    pub extra_ppm: u64,
    pub families: Vec<(CrudeFamily, u64)>,
    pub reservoir_surface: Vec<GeologyCode>,
    pub reservoir_rock: GeologyCode,
    pub source_rock: SourceRock,
    pub cap_rock: CapRock,
    pub crest_depth_m: [u64; 2],
    pub history_note: String,
}

/// Snake-case geology names used in the data file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeologyCode {
    Evaporite,
    Alluvium,
    CarbonateHills,
    CoalBearingSediments,
    Sandstone,
    Volcanic,
    Granite,
}
impl GeologyCode {
    pub fn geology(self) -> Geology {
        match self {
            Self::Evaporite => Geology::Evaporite,
            Self::Alluvium => Geology::Alluvium,
            Self::CarbonateHills => Geology::CarbonateHills,
            Self::CoalBearingSediments => Geology::CoalBearingSediments,
            Self::Sandstone => Geology::Sandstone,
            Self::Volcanic => Geology::Volcanic,
            Self::Granite => Geology::Granite,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BedRules {
    pub bed: BedKind,
    pub host: Vec<GeologyCode>,
    pub radius_m: [u64; 2],
    pub thickness_mm: [u64; 2],
    pub oil_conversion_ppm: [u64; 2],
    pub ammonia_recovery_ppm: [u64; 2],
    pub ro_hundredths: [u64; 2],
    pub mineral_ppm: [u64; 2],
    pub reserve_t: [u64; 2],
    pub organic: BTreeMap<String, f64>,
    pub record: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConventionalRules {
    pub barren_structures: [u64; 2],
    pub closure_radius_m: [u64; 2],
    pub relief_m: [u64; 2],
    pub thickness_mm: [u64; 2],
    pub porosity_ppm: [u64; 2],
    pub recoverable_decades_t: [u64; 2],
    pub oil_ppm: [u64; 2],
    pub gas_cap_ppm: u64,
    pub gas_cap_radius_ppm: u64,
    pub gas_only_ppm: u64,
    pub seep_ppm: u64,
    pub seep_kinds: Vec<(SeepKind, u64)>,
    pub seep_distance_ppm: [u64; 2],
    pub seep_radius_m: u32,
    pub bitumen_ppm: [u64; 2],
    pub oil_ro_hundredths: [u64; 2],
    pub gas_ro_hundredths: [u64; 2],
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FamilyRules {
    pub family: CrudeFamily,
    pub density_kg_per_m3: u64,
    pub wax_on_cooling: bool,
    pub fractions: BTreeMap<String, f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WellRules {
    pub initial_grams_per_day: [u64; 2],
    pub decline_days: [u64; 2],
    pub minimum_grams_per_day: u64,
    pub water_oil_initial_ppm: u64,
    pub water_oil_final_ppm: u64,
    pub brine_nacl_mg_per_kg_water: u64,
    pub flow_test_uncertainty_ppm: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObservationRules {
    pub oil_l_per_t_resolution: u64,
    pub ammonium_sulfate_resolution_kg_per_t: u64,
    pub retort_residue_resolution_ppm: u64,
    pub density_resolution_kg_per_m3: u64,
    pub crude_density_resolution_kg_per_m3: u64,
    pub sulfur_resolution_ppm: u64,
    pub bitumen_resolution_ppm: u64,
    pub seep_weathering_density_kg_per_m3: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MappingRules {
    pub radius_m: u32,
    pub days: u64,
    pub silver: u64,
    pub position_error_m: u64,
    pub radius_error_ppm: u64,
    pub depth_error_ppm: u64,
    pub outcrop_error_m: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrillingRules {
    pub max_depth_m: u64,
    pub millimetres_per_day: u64,
    pub setup_silver: u64,
    pub silver_per_metre: u64,
    pub crew: u64,
    pub fuel_silver_per_day: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WellOperationRules {
    pub construction_silver: u64,
    pub crew: u64,
    pub pump_fuel_silver_per_day: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PetroleumData {
    pub schema_version: u32,
    pub version: String,
    pub retort_oil_g_per_l: u64,
    pub classification: String,
    pub source: String,
    pub limitations: String,
    pub beds: Vec<BedWeight>,
    pub conventional: Vec<ConventionalWeight>,
    pub bed_rules: Vec<BedRules>,
    pub conventional_rules: ConventionalRules,
    pub families: Vec<FamilyRules>,
    pub wells: WellRules,
    pub observation: ObservationRules,
    pub mapping: MappingRules,
    pub drilling: DrillingRules,
    pub well_operation: WellOperationRules,
}

fn range(r: [u64; 2]) -> bool {
    r[0] <= r[1]
}

impl PetroleumData {
    pub fn from_toml(text: &str) -> Result<Self, WorldError> {
        let data: Self = toml::from_str(text).map_err(|e| WorldError::Invalid(e.to_string()))?;
        data.validate()?;
        Ok(data)
    }
    pub fn bundled() -> Result<&'static Self, WorldError> {
        static D: OnceLock<Result<PetroleumData, String>> = OnceLock::new();
        D.get_or_init(|| {
            Self::from_toml(include_str!("../../../data/world/petroleum.toml"))
                .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(|e| WorldError::Invalid(e.clone()))
    }
    fn validate(&self) -> Result<(), WorldError> {
        require(
            self.schema_version == 1
                && !self.version.is_empty()
                && self.classification == "provisional"
                && !self.source.is_empty()
                && !self.limitations.is_empty(),
            "petroleum data header",
        )?;
        require(
            self.beds.iter().any(|b| b.weight > 0)
                && self.conventional.iter().any(|c| c.weight > 0)
                && self
                    .beds
                    .iter()
                    .all(|b| b.extra_ppm <= PPM && !b.history_note.is_empty()),
            "petroleum planet rules",
        )?;
        for c in &self.conventional {
            require(
                c.extra_ppm <= PPM
                    && !c.families.is_empty()
                    && c.families.iter().map(|f| f.1).sum::<u64>() > 0
                    && !c.reservoir_surface.is_empty()
                    && range(c.crest_depth_m)
                    && c.crest_depth_m[0] > 0
                    && !c.history_note.is_empty(),
                "petroleum conventional rules",
            )?;
        }
        for b in &self.beds {
            require(
                self.bed_rules.iter().any(|r| r.bed == b.bed),
                "petroleum bed without rules",
            )?;
        }
        for r in &self.bed_rules {
            let sum: f64 = r.organic.values().sum();
            require(
                !r.host.is_empty()
                    && range(r.radius_m)
                    && range(r.thickness_mm)
                    && range(r.oil_conversion_ppm)
                    && r.oil_conversion_ppm[1] < PPM
                    && range(r.ammonia_recovery_ppm)
                    && r.ammonia_recovery_ppm[1] <= PPM
                    && range(r.ro_hundredths)
                    && r.organic.contains_key("N")
                    && range(r.mineral_ppm)
                    && r.mineral_ppm[1] < PPM
                    && range(r.reserve_t)
                    && r.reserve_t[0] > 0
                    && (sum - 1.0).abs() < 1e-9
                    && r.record.starts_with("material."),
                "petroleum bed rules",
            )?;
        }
        let c = &self.conventional_rules;
        require(
            range(c.barren_structures)
                && c.barren_structures[1] <= 8
                && range(c.closure_radius_m)
                && c.closure_radius_m[0] > 0
                && range(c.relief_m)
                && range(c.thickness_mm)
                && range(c.porosity_ppm)
                && range(c.recoverable_decades_t)
                && c.recoverable_decades_t[0] > 0
                && range(c.oil_ppm)
                && c.oil_ppm[1] <= PPM
                && c.gas_cap_ppm <= PPM
                && c.gas_cap_radius_ppm < c.oil_ppm[0]
                && c.gas_only_ppm <= PPM
                && c.seep_ppm <= PPM
                && c.seep_kinds.iter().map(|k| k.1).sum::<u64>() > 0
                && range(c.seep_distance_ppm)
                && c.seep_radius_m > 0
                && range(c.bitumen_ppm)
                && range(c.oil_ro_hundredths)
                && range(c.gas_ro_hundredths)
                && self.retort_oil_g_per_l > 0,
            "petroleum structure rules",
        )?;
        for family in [
            CrudeFamily::Paraffinic,
            CrudeFamily::Naphthenic,
            CrudeFamily::SourHeavy,
        ] {
            let rules: Vec<_> = self
                .families
                .iter()
                .filter(|f| f.family == family)
                .collect();
            require(
                rules.len() == 1
                    && (rules[0].fractions.values().sum::<f64>() - 1.0).abs() < 1e-9
                    && rules[0].density_kg_per_m3 > 0,
                "petroleum crude families",
            )?;
        }
        let w = &self.wells;
        let o = &self.observation;
        require(
            range(w.initial_grams_per_day)
                && w.initial_grams_per_day[0] > 0
                && range(w.decline_days)
                && w.decline_days[0] > 1
                && w.minimum_grams_per_day > 0
                && w.water_oil_initial_ppm <= w.water_oil_final_ppm
                && w.water_oil_final_ppm <= 100 * PPM
                && w.brine_nacl_mg_per_kg_water < 300_000
                && w.flow_test_uncertainty_ppm < PPM
                && o.oil_l_per_t_resolution > 0
                && o.ammonium_sulfate_resolution_kg_per_t > 0
                && o.retort_residue_resolution_ppm > 0
                && o.density_resolution_kg_per_m3 > 0
                && o.crude_density_resolution_kg_per_m3 > 0
                && o.sulfur_resolution_ppm > 0
                && o.bitumen_resolution_ppm > 0,
            "petroleum well and observation rules",
        )?;
        let m = &self.mapping;
        let d = &self.drilling;
        require(
            m.radius_m > 0
                && m.days > 0
                && m.radius_error_ppm < PPM
                && m.depth_error_ppm < PPM
                && d.max_depth_m > 0
                && d.millimetres_per_day > 0
                && d.crew > 0
                && self.well_operation.crew > 0,
            "petroleum survey and drilling rules",
        )
    }
    pub fn family(&self, family: CrudeFamily) -> &FamilyRules {
        self.families
            .iter()
            .find(|f| f.family == family)
            .expect("validated crude families")
    }
    pub fn bed_rules(&self, kind: BedKind) -> &BedRules {
        self.bed_rules
            .iter()
            .find(|r| r.bed == kind)
            .expect("validated bed rules")
    }
}

// ---------------------------------------------------------------------------
// Derivation
// ---------------------------------------------------------------------------

/// A small counter-based stream: every draw is `mix(base ^ mix(counter))`.
struct Stream {
    base: u64,
    counter: u64,
}
impl Stream {
    fn new(parts: &[u64]) -> Self {
        let base = parts
            .iter()
            .fold(0_u64, |acc, &p| mix(acc.rotate_left(17) ^ mix(p)));
        Self { base, counter: 0 }
    }
    fn next(&mut self) -> u64 {
        self.counter += 1;
        mix(self.base ^ mix(self.counter))
    }
    /// Uniform in `[lo, hi]` (both ends).
    fn within(&mut self, r: [u64; 2]) -> u64 {
        let span = r[1] - r[0] + 1;
        r[0] + self.next() % span
    }
    fn chance(&mut self, ppm: u64) -> bool {
        self.next() % PPM < ppm
    }
    fn weighted<T: Copy>(&mut self, items: &[(T, u64)]) -> T {
        let total: u64 = items.iter().map(|i| i.1).sum();
        let mut at = self.next() % total.max(1);
        for &(item, weight) in items {
            if at < weight {
                return item;
            }
            at -= weight;
        }
        items[items.len() - 1].0
    }
}

fn kind_tag(kind: RegionKind) -> u64 {
    // Stable codes, not the enum order.
    kind.code()
        .bytes()
        .fold(0_u64, |a, b| a.wrapping_mul(131).wrapping_add(u64::from(b)))
}

/// The planet's allocation of petroleum systems to its regions. `slots` are
/// (region number, kind) of every region of the planet.
pub fn petroleum_plan(
    planet_seed: u64,
    slots: &[(u32, RegionKind)],
) -> Result<BTreeMap<u32, RegionPlan>, WorldError> {
    let data = PetroleumData::bundled()?;
    let mut sorted = slots.to_vec();
    sorted.sort_unstable_by_key(|s| s.0);
    let mut plans: BTreeMap<u32, RegionPlan> = sorted
        .iter()
        .map(|s| (s.0, RegionPlan::default()))
        .collect();

    let bed_candidates: Vec<((u32, BedKind), u64)> = sorted
        .iter()
        .filter_map(|&(n, kind)| {
            data.beds
                .iter()
                .find(|b| b.region_kind == kind && b.weight > 0)
                .map(|b| ((n, b.bed), b.weight))
        })
        .collect();
    if !bed_candidates.is_empty() {
        let (n, bed) = Stream::new(&[planet_seed, TAG_BED_GUARANTEE]).weighted(&bed_candidates);
        plans.get_mut(&n).expect("slot").bed = Some(bed);
    }
    let conv_candidates: Vec<(u32, u64)> = sorted
        .iter()
        .filter_map(|&(n, kind)| {
            data.conventional
                .iter()
                .find(|c| c.region_kind == kind && c.weight > 0)
                .map(|c| (n, c.weight))
        })
        .collect();
    let guaranteed = (!conv_candidates.is_empty())
        .then(|| Stream::new(&[planet_seed, TAG_CONV_GUARANTEE]).weighted(&conv_candidates));

    for &(n, kind) in &sorted {
        let mut stream = Stream::new(&[planet_seed, TAG_EXTRA, u64::from(n), kind_tag(kind)]);
        let plan = plans.get_mut(&n).expect("slot");
        let bed_extra = stream.next();
        if plan.bed.is_none()
            && let Some(rule) = data.beds.iter().find(|b| b.region_kind == kind)
            && bed_extra % PPM < rule.extra_ppm
        {
            plan.bed = Some(rule.bed);
        }
        let Some(rule) = data.conventional.iter().find(|c| c.region_kind == kind) else {
            continue;
        };
        let extra = stream.chance(rule.extra_ppm);
        let family = stream.weighted(&rule.families);
        let seep = stream.chance(data.conventional_rules.seep_ppm);
        let is_guaranteed = guaranteed == Some(n);
        if is_guaranteed || extra {
            plan.conventional = Some(ConventionalPlan {
                family,
                // The guaranteed system can always be found from the surface
                // [design decision: PET1b.md].
                seep: is_guaranteed || seep,
                guaranteed: is_guaranteed,
            });
        }
    }
    Ok(plans)
}

/// Integer unit vectors of 16 directions, times 1000 (no trigonometry, so
/// placement is identical on every build).
const DIRECTIONS: [(i64, i64); 16] = [
    (1000, 0),
    (924, 383),
    (707, 707),
    (383, 924),
    (0, 1000),
    (-383, 924),
    (-707, 707),
    (-924, 383),
    (-1000, 0),
    (-924, -383),
    (-707, -707),
    (-383, -924),
    (0, -1000),
    (383, -924),
    (707, -707),
    (924, -383),
];

fn offset(base: Position, direction: usize, metres: u64, extent: u32) -> Position {
    let (dx, dz) = DIRECTIONS[direction % 16];
    let shift = |v: u32, d: i64| -> u32 {
        let moved = i64::from(v) + d * metres as i64 / 1000;
        moved.clamp(0, i64::from(extent)) as u32
    };
    Position {
        x_m: shift(base.x_m, dx),
        z_m: shift(base.z_m, dz),
    }
}

/// Horizontal distance squared, m².
pub fn distance_squared(a: Position, b: Position) -> u64 {
    let dx = u64::from(a.x_m.abs_diff(b.x_m));
    let dz = u64::from(a.z_m.abs_diff(b.z_m));
    dx * dx + dz * dz
}

struct Land {
    water_surface_mm: Option<u32>,
}

impl Region {
    /// The lake or sea surface of the region's generation (not today's), so
    /// placement does not depend on when it is derived.
    fn generation_water_surface(&self) -> Result<Option<u32>, WorldError> {
        let terrain = &self.truth.terrain;
        let water = self.initial_lake_water();
        let geometry = terrain.lake_geometry(water)?;
        Ok((geometry.surface_area_m2 > 0).then_some(geometry.surface_elevation_mm))
    }

    fn is_land(&self, land: &Land, cell: Cell) -> bool {
        match (land.water_surface_mm, self.truth.terrain.elevation_mm(cell)) {
            (Some(surface), Some(h)) => h >= surface,
            (None, Some(_)) => true,
            (_, None) => false,
        }
    }

    /// Whether a position stands on the granite massif of the coast (GEO1).
    fn on_granite(&self, position: Position) -> bool {
        let terrain = &self.truth.terrain;
        terrain
            .cell_at(position)
            .and_then(|cell| terrain.geology_at(cell))
            == Some(Geology::Granite)
    }

    /// A draw from `cells` that is not on the granite massif. Oil and organic
    /// beds do not lie in a plutonic intrusion (FIX12), but the massif is
    /// still counted in the list drawn from (see `host_cells`), so the draw
    /// and every position that does not fall on granite stay what they were
    /// before GEO1. A draw that falls on granite is drawn again.
    fn draw_off_granite(&self, stream: &mut Stream, cells: &[Position]) -> Position {
        for _ in 0..64 {
            let p = cells[(stream.next() % cells.len() as u64) as usize];
            if !self.on_granite(p) {
                return p;
            }
        }
        // Practically never (the massif is a small part of the region): the
        // first cell off the granite, or the last draw if all is granite.
        cells
            .iter()
            .copied()
            .find(|&p| !self.on_granite(p))
            .unwrap_or(cells[0])
    }

    /// Land cells of the given geology at least `margin_m` from the border;
    /// every land cell inside the margin when none has that geology. The
    /// granite massif (GEO1), which replaced part of the sandstone, counts as
    /// sandstone here: the list a draw is made from keeps its length and
    /// order, and the draw avoids the granite itself (`draw_off_granite`).
    fn host_cells(
        &self,
        land: &Land,
        hosts: &[GeologyCode],
        margin_m: u32,
    ) -> Result<Vec<Position>, WorldError> {
        let terrain = &self.truth.terrain;
        let extent = terrain.extent_m();
        let inside = |p: Position| {
            p.x_m >= margin_m
                && p.z_m >= margin_m
                && p.x_m.saturating_add(margin_m) <= extent
                && p.z_m.saturating_add(margin_m) <= extent
        };
        let mut all = Vec::new();
        let mut hosted = Vec::new();
        for cell in terrain.cells() {
            let Some(position) = terrain.position(cell) else {
                continue;
            };
            if !inside(position) || !self.is_land(land, cell) {
                continue;
            }
            all.push(position);
            if terrain.geology_at(cell).is_some_and(|g| {
                let g = if g == Geology::Granite {
                    Geology::Sandstone
                } else {
                    g
                };
                hosts.iter().any(|h| h.geology() == g)
            }) {
                hosted.push(position);
            }
        }
        let cells = if hosted.is_empty() { all } else { hosted };
        require(!cells.is_empty(), "no land for a petroleum system")?;
        Ok(cells)
    }

    /// This region's petroleum system as the planet rules give it: the saved
    /// copy once the region has been observed, otherwise derived now from the
    /// planet seed, the region number and kind and the data file.
    pub fn petroleum_system(
        &self,
        planet_seed: u64,
        number: u32,
        plan: &RegionPlan,
    ) -> Result<RegionPetroleum, WorldError> {
        if let Some(record) = &self.petroleum {
            return Ok(record.system.clone());
        }
        self.derive_petroleum(planet_seed, number, plan)
    }

    fn derive_petroleum(
        &self,
        planet_seed: u64,
        number: u32,
        plan: &RegionPlan,
    ) -> Result<RegionPetroleum, WorldError> {
        let data = PetroleumData::bundled()?;
        let kind = self.truth.kind;
        let mut system = RegionPetroleum {
            version: data.version.clone(),
            ..RegionPetroleum::default()
        };
        let land = Land {
            water_surface_mm: self.generation_water_surface()?,
        };
        let extent = self.truth.terrain.extent_m();
        let mut stream =
            Stream::new(&[planet_seed, TAG_REALIZE, u64::from(number), kind_tag(kind)]);
        if let Some(bed) = plan.bed {
            let rules = data.bed_rules(bed);
            let radius = stream.within(rules.radius_m) as u32;
            let cells = self.host_cells(&land, &rules.host, radius.min(extent / 8))?;
            let position = self.draw_off_granite(&mut stream, &cells);
            let mut organic = BTreeMap::new();
            let mut sum = 0_u32;
            for (i, (element, x)) in rules.organic.iter().enumerate() {
                let ppm = if i + 1 == rules.organic.len() {
                    PPM as u32 - sum
                } else {
                    (x * PPM as f64).round() as u32
                };
                sum += ppm;
                organic.insert(element.clone(), ppm);
            }
            let mineral = stream.within(rules.mineral_ppm);
            // The yields follow from what a tonne of the rock holds.
            let organic_g_per_t = PPM - mineral;
            let oil_g_per_t = organic_g_per_t * stream.within(rules.oil_conversion_ppm) / PPM;
            let nitrogen_g_per_t =
                organic_g_per_t * u64::from(organic.get("N").copied().unwrap_or(0)) / PPM;
            // (NH4)2SO4 from two nitrogen: 132.14 / 28.014.
            let sulfate_g_per_t =
                nitrogen_g_per_t * stream.within(rules.ammonia_recovery_ppm) / PPM * 132_140
                    / 28_014;
            system.beds.push(OrganicBed {
                id: 1,
                kind: bed,
                position,
                radius_m: radius,
                thickness_mm: stream.within(rules.thickness_mm) as u32,
                oil_l_per_t: (oil_g_per_t / data.retort_oil_g_per_l) as u32,
                ammonium_sulfate_g_per_t: sulfate_g_per_t as u32,
                ro_hundredths: stream.within(rules.ro_hundredths) as u32,
                mineral_ppm: mineral as u32,
                organic_ppm: organic,
                reserve_g: stream
                    .within(rules.reserve_t)
                    .checked_mul(1_000_000)
                    .ok_or(WorldError::Overflow)?,
            });
        }
        if let Some(conv) = plan.conventional {
            let rule = data
                .conventional
                .iter()
                .find(|c| c.region_kind == kind)
                .ok_or(WorldError::Missing("conventional petroleum rules"))?;
            let rules = &data.conventional_rules;
            let cells = self.host_cells(&land, &rule.reservoir_surface, 1500.min(extent / 8))?;
            let barren = stream.within(rules.barren_structures);
            let gas_only = !conv.guaranteed && stream.chance(rules.gas_only_ppm);
            system.origin = Some(ConventionalOrigin {
                source_rock: rule.source_rock,
                cap_rock: rule.cap_rock,
                source_ro_hundredths: stream.within(if gas_only {
                    rules.gas_ro_hundredths
                } else {
                    rules.oil_ro_hundredths
                }) as u32,
            });
            let place =
                |stream: &mut Stream, existing: &[Structure], radius: u32| -> Option<Position> {
                    for _ in 0..32 {
                        let p = cells[(stream.next() % cells.len() as u64) as usize];
                        if self.on_granite(p) {
                            continue;
                        }
                        if existing.iter().all(|s| {
                            distance_squared(p, s.position)
                                >= u64::from(radius + s.radius_m) * u64::from(radius + s.radius_m)
                        }) {
                            return Some(p);
                        }
                    }
                    None
                };
            for index in 0..=barren {
                let radius = stream.within(rules.closure_radius_m) as u32;
                let Some(position) = place(&mut stream, &system.structures, radius) else {
                    continue;
                };
                let charge = match index {
                    0 if gas_only => Charge::Gas,
                    0 => Charge::Oil,
                    _ => Charge::Barren,
                };
                // In the region of the guaranteed field every crest is within
                // today's drilling (all alike, so a map's depths say nothing
                // about which one holds the oil).
                let mut crest = stream.within(rule.crest_depth_m);
                if conv.guaranteed {
                    crest = crest.min(data.drilling.max_depth_m * 8 / 10);
                }
                let relief = stream.within(rules.relief_m);
                let fluid_ppm = stream.within(rules.oil_ppm);
                let cap = charge == Charge::Oil && stream.chance(rules.gas_cap_ppm);
                let recoverable_t = {
                    // Even over the decades: 1-10 times 10^4 or 10^5 t.
                    let decade = [
                        rules.recoverable_decades_t[0],
                        rules.recoverable_decades_t[1],
                    ][(stream.next() % 2) as usize];
                    decade * stream.within([1000, 10_000]) / 1000
                };
                let hydrocarbon = match charge {
                    Charge::Barren => 0,
                    _ => (u64::from(radius) * fluid_ppm / PPM) as u32,
                };
                system.structures.push(Structure {
                    id: system.structures.len() as u32 + 1,
                    position,
                    radius_m: radius,
                    crest_depth_mm: (crest * 1000) as u32,
                    relief_mm: (relief * 1000) as u32,
                    reservoir: rule.reservoir_rock.geology(),
                    thickness_mm: stream.within(rules.thickness_mm) as u32,
                    porosity_ppm: stream.within(rules.porosity_ppm) as u32,
                    charge,
                    hydrocarbon_radius_m: hydrocarbon,
                    gas_cap_radius_m: if cap {
                        (u64::from(radius) * rules.gas_cap_radius_ppm / PPM) as u32
                    } else {
                        0
                    },
                    family: (charge == Charge::Oil).then_some(conv.family),
                    recoverable_g: if charge == Charge::Oil {
                        recoverable_t * 1_000_000
                    } else {
                        0
                    },
                });
            }
            if conv.seep
                && let Some(target) = system
                    .structures
                    .iter()
                    .find(|s| s.charge != Charge::Barren)
                    .cloned()
            {
                let distance =
                    u64::from(target.radius_m) * stream.within(rules.seep_distance_ppm) / PPM;
                let first = (stream.next() % 16) as usize;
                let on_land = |p: Position| {
                    self.truth
                        .terrain
                        .cell_at(p)
                        .is_some_and(|c| self.is_land(&land, c))
                };
                let position = (0..16)
                    .map(|i| offset(target.position, first + i, distance, extent))
                    .find(|&p| on_land(p))
                    .unwrap_or(target.position);
                let kind = if target.charge == Charge::Gas {
                    SeepKind::Gas
                } else {
                    stream.weighted(&rules.seep_kinds)
                };
                system.seeps.push(Seep {
                    id: 1,
                    position,
                    kind,
                    structure: target.id,
                    radius_m: rules.seep_radius_m,
                });
            }
        }
        Ok(system)
    }
}

// ---------------------------------------------------------------------------
// Record: what has been observed and taken
// ---------------------------------------------------------------------------

/// A value measured on a sample, with its uncertainty (same unit).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reading {
    pub value: u64,
    pub uncertainty: u64,
}
impl Reading {
    fn quantized(value: u64, resolution: u64) -> Self {
        Self {
            value: value / resolution * resolution + resolution / 2,
            uncertainty: resolution / 2 + 1,
        }
    }
}

/// Retort test of an outcrop sample.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetortAssay {
    pub oil_l_per_t: Reading,
    pub ammonium_sulfate_kg_per_t: Reading,
    /// Mineral residue left in the retort, ppm of the sample.
    pub residue_ppm: Reading,
}

/// What a seep sample shows. Seep oil has lost its light parts, so it reads
/// heavier than the oil below [simplification].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum SeepAssay {
    Oil {
        density_kg_per_m3: Reading,
        sulfur_ppm: Reading,
    },
    Bitumen {
        bitumen_ppm: Reading,
    },
    /// A gas that burns; nothing more can be said.
    Gas,
}

/// Sample of crude from a well.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrudeAssay {
    pub density_kg_per_m3: Reading,
    pub sulfur_ppm: Reading,
    pub wax_on_cooling: bool,
}

/// One sign met at an observed point.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Finding {
    Outcrop {
        bed: u32,
        kind: BedKind,
        assay: RetortAssay,
    },
    Seep {
        seep: u32,
        assay: SeepAssay,
    },
}

/// A field observation of one point and its sample's results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldNote {
    pub id: u32,
    pub position: Position,
    pub day: u64,
    /// The day the results are in the player's hands.
    pub due_day: u64,
    pub findings: Vec<Finding>,
}

/// An anticline as a geological map shows it (estimates only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MappedAnticline {
    /// Which structure was seen (never shown to the player).
    pub structure: u32,
    pub position: Position,
    pub radius_m: u32,
    pub depth_min_mm: u32,
    pub depth_max_mm: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MappedOutcrop {
    pub bed: u32,
    pub kind: BedKind,
    pub position: Position,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeologicalMap {
    pub id: u32,
    pub center: Position,
    pub radius_m: u32,
    pub day: u64,
    pub due_day: u64,
    pub anticlines: Vec<MappedAnticline>,
    pub outcrops: Vec<MappedOutcrop>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoleResult {
    /// Reached the target depth without a reservoir.
    Dry,
    Water,
    /// Gas: the well is capped [simplification: gas is not produced].
    Gas,
    Oil,
}
impl HoleResult {
    pub fn code(self) -> &'static str {
        match self {
            Self::Dry => "dry",
            Self::Water => "water",
            Self::Gas => "gas",
            Self::Oil => "oil",
        }
    }
}

/// The pumping behaviour of an oil hole (never shown to the player).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WellBehaviour {
    pub structure: u32,
    pub initial_grams_per_day: u64,
    pub decline_days: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoleOutcome {
    /// The day drilling ended.
    pub day: u64,
    /// The day the results (flow test, crude sample) are in hand.
    pub due_day: u64,
    pub result: HoleResult,
    pub depth_mm: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub well: Option<WellBehaviour>,
    /// Bailing test of an oil strike, g a day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow_test: Option<Reading>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crude: Option<CrudeAssay>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrillHole {
    pub id: u32,
    pub position: Position,
    pub start_day: u64,
    pub target_depth_mm: u32,
    pub drilled_mm: u32,
    /// Days a sample takes to be analysed from this place.
    pub analysis_days: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<HoleOutcome>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub abandoned: bool,
    /// Days oil has been pumped through it. The decline belongs to the hole,
    /// so replacing its well does not restart it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pumped_days: u64,
}
impl DrillHole {
    pub fn is_open(&self) -> bool {
        self.outcome.is_none() && !self.abandoned
    }
}

fn is_zero(v: &u64) -> bool {
    *v == 0
}

/// A region's petroleum record: the copy of its system made at the first
/// observation, what the player has learned, and what has been taken out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PetroleumRecord {
    pub system: RegionPetroleum,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<FieldNote>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub maps: Vec<GeologicalMap>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<DrillHole>,
    /// Oil taken from each structure, g.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub produced_oil_g: BTreeMap<u32, u64>,
    /// Water that came up with the oil, by structure, g.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub produced_water_g: BTreeMap<u32, u64>,
    /// Rock dug from each surface bed, g.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub quarried_g: BTreeMap<u32, u64>,
}

/// Most notes, maps and holes a region keeps.
pub const MAX_PETROLEUM_NOTES: usize = 512;

impl PetroleumRecord {
    /// Surface beds the player knows of on `today` (observed or mapped).
    pub fn discovered_beds(&self, today: u64) -> BTreeMap<u32, Position> {
        let mut out = BTreeMap::new();
        for map in self.maps.iter().filter(|m| m.due_day <= today) {
            for o in &map.outcrops {
                out.entry(o.bed).or_insert(o.position);
            }
        }
        // A visit to the outcrop gives a better position than a map.
        for note in self.notes.iter().filter(|n| n.due_day <= today) {
            for f in &note.findings {
                if let Finding::Outcrop { bed, .. } = f {
                    out.insert(*bed, note.position);
                }
            }
        }
        out
    }
    pub fn hole(&self, id: u32) -> Option<&DrillHole> {
        self.holes.iter().find(|h| h.id == id)
    }
    pub fn oil_remaining_g(&self, structure: u32) -> u64 {
        self.system.structure(structure).map_or(0, |s| {
            s.recoverable_g
                .saturating_sub(self.produced_oil_g.get(&structure).copied().unwrap_or(0))
        })
    }
    pub fn bed_remaining_g(&self, bed: u32) -> u64 {
        self.system.bed(bed).map_or(0, |b| {
            b.reserve_g
                .saturating_sub(self.quarried_g.get(&bed).copied().unwrap_or(0))
        })
    }
    pub(crate) fn validate(&self) -> Result<(), WorldError> {
        let s = &self.system;
        let unique = |ids: Vec<u32>| {
            let mut sorted = ids.clone();
            sorted.sort_unstable();
            sorted.dedup();
            sorted.len() == ids.len()
        };
        require(
            !s.version.is_empty()
                && unique(s.beds.iter().map(|b| b.id).collect())
                && unique(s.structures.iter().map(|x| x.id).collect())
                && unique(s.seeps.iter().map(|x| x.id).collect())
                && unique(self.notes.iter().map(|n| n.id).collect())
                && unique(self.maps.iter().map(|m| m.id).collect())
                && unique(self.holes.iter().map(|h| h.id).collect())
                && self.notes.len() <= MAX_PETROLEUM_NOTES
                && self.maps.len() <= MAX_PETROLEUM_NOTES
                && self.holes.len() <= MAX_PETROLEUM_NOTES,
            "petroleum record ids",
        )?;
        require(
            s.structures.iter().all(|x| {
                x.radius_m > 0
                    && x.hydrocarbon_radius_m <= x.radius_m
                    && x.gas_cap_radius_m <= x.hydrocarbon_radius_m
                    && (x.charge == Charge::Oil) == x.family.is_some()
                    && (x.charge == Charge::Oil || x.recoverable_g == 0)
            }) && s.beds.iter().all(|b| {
                b.organic_ppm.values().map(|&v| u64::from(v)).sum::<u64>() == PPM
                    && u64::from(b.mineral_ppm) < PPM
            }) && s.seeps.iter().all(|p| s.structure(p.structure).is_some()),
            "petroleum system",
        )?;
        require(
            self.produced_oil_g
                .iter()
                .all(|(&id, &g)| s.structure(id).is_some_and(|x| g <= x.recoverable_g))
                && self
                    .produced_water_g
                    .keys()
                    .all(|&id| s.structure(id).is_some())
                && self
                    .quarried_g
                    .iter()
                    .all(|(&id, &g)| s.bed(id).is_some_and(|b| g <= b.reserve_g)),
            "petroleum extraction",
        )?;
        require(
            self.holes.iter().all(|h| {
                h.drilled_mm <= h.target_depth_mm
                    && !(h.abandoned && h.outcome.is_some())
                    && h.outcome.as_ref().is_none_or(|o| {
                        (o.result == HoleResult::Oil) == o.well.is_some()
                            && o.well.is_none_or(|w| {
                                s.structure(w.structure)
                                    .is_some_and(|x| x.charge == Charge::Oil)
                            })
                    })
            }),
            "petroleum boreholes",
        )
    }
}

// ---------------------------------------------------------------------------
// What the player knows
// ---------------------------------------------------------------------------

/// A field observation as the player has it: `findings` is None while the
/// sample is being analysed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownNote {
    pub id: u32,
    pub position: Position,
    pub day: u64,
    pub due_day: u64,
    pub findings: Option<Vec<Finding>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownAnticline {
    pub position: Position,
    pub radius_m: u32,
    pub depth_min_mm: u32,
    pub depth_max_mm: u32,
}

/// A geological map as the player has it (None while being drawn).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownMap {
    pub id: u32,
    pub center: Position,
    pub radius_m: u32,
    pub day: u64,
    pub due_day: u64,
    pub result: Option<(Vec<KnownAnticline>, Vec<MappedOutcrop>)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KnownHoleState {
    Drilling,
    Abandoned,
    /// Drilling ended; the results are not in yet.
    Analysing {
        due_day: u64,
    },
    Reported {
        result: HoleResult,
        flow_test: Option<Reading>,
        crude: Option<CrudeAssay>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownHole {
    pub id: u32,
    pub position: Position,
    pub start_day: u64,
    pub target_depth_mm: u32,
    pub drilled_mm: u32,
    pub state: KnownHoleState,
}

/// Everything the screen may show of a region's petroleum record on a given
/// day. It carries no structure and nothing not yet reported.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PetroleumKnown {
    pub notes: Vec<KnownNote>,
    pub maps: Vec<KnownMap>,
    pub holes: Vec<KnownHole>,
    /// Beds found so far: id, kind and where.
    pub beds: Vec<(u32, BedKind, Position)>,
}

impl Region {
    /// The player's knowledge of the region's petroleum on the region's day.
    pub fn petroleum_known(&self) -> PetroleumKnown {
        let Some(record) = self.petroleum.as_deref() else {
            return PetroleumKnown::default();
        };
        let today = self.truth.day;
        PetroleumKnown {
            notes: record
                .notes
                .iter()
                .map(|n| KnownNote {
                    id: n.id,
                    position: n.position,
                    day: n.day,
                    due_day: n.due_day,
                    findings: (n.due_day <= today).then(|| n.findings.clone()),
                })
                .collect(),
            maps: record
                .maps
                .iter()
                .map(|m| KnownMap {
                    id: m.id,
                    center: m.center,
                    radius_m: m.radius_m,
                    day: m.day,
                    due_day: m.due_day,
                    result: (m.due_day <= today).then(|| {
                        (
                            m.anticlines
                                .iter()
                                .map(|a| KnownAnticline {
                                    position: a.position,
                                    radius_m: a.radius_m,
                                    depth_min_mm: a.depth_min_mm,
                                    depth_max_mm: a.depth_max_mm,
                                })
                                .collect(),
                            m.outcrops.clone(),
                        )
                    }),
                })
                .collect(),
            holes: record
                .holes
                .iter()
                .map(|h| KnownHole {
                    id: h.id,
                    position: h.position,
                    start_day: h.start_day,
                    target_depth_mm: h.target_depth_mm,
                    drilled_mm: h.drilled_mm,
                    state: match &h.outcome {
                        None if h.abandoned => KnownHoleState::Abandoned,
                        None => KnownHoleState::Drilling,
                        Some(o) if o.due_day > today => {
                            KnownHoleState::Analysing { due_day: o.due_day }
                        }
                        Some(o) => KnownHoleState::Reported {
                            result: o.result,
                            flow_test: o.flow_test,
                            crude: o.crude.clone(),
                        },
                    },
                })
                .collect(),
            beds: record
                .discovered_beds(today)
                .into_iter()
                .filter_map(|(id, p)| record.system.bed(id).map(|b| (id, b.kind, p)))
                .collect(),
        }
    }
}

/// The oil a well gives on its `n`-th day of pumping (0 = the first), g:
/// `q0 * (1 - 1/tau)^n`, in integer fixed point.
pub fn well_rate_g(behaviour: &WellBehaviour, pumping_days: u64) -> u64 {
    let tau = u128::from(behaviour.decline_days.max(2));
    let mut factor = FIXED - FIXED / tau;
    let mut result = FIXED;
    let mut n = pumping_days;
    while n > 0 {
        if n & 1 == 1 {
            result = result * factor / FIXED;
        }
        n >>= 1;
        if n > 0 {
            factor = factor * factor / FIXED;
        }
    }
    (u128::from(behaviour.initial_grams_per_day) * result / FIXED) as u64
}

/// Water that comes up with `oil_g` when `produced_g` of `recoverable_g` has
/// already been taken, g.
pub fn produced_water_g(rules: &WellRules, oil_g: u64, produced_g: u64, recoverable_g: u64) -> u64 {
    let rise = u128::from(rules.water_oil_final_ppm - rules.water_oil_initial_ppm)
        * u128::from(produced_g.min(recoverable_g))
        / u128::from(recoverable_g.max(1));
    let ratio = u128::from(rules.water_oil_initial_ppm) + rise;
    (u128::from(oil_g) * ratio / u128::from(PPM)) as u64
}

/// Where a borehole at `position` ends with `target_depth_mm`: the depth it
/// stops at, what it strikes and in which structure.
fn borehole_end(
    system: &RegionPetroleum,
    position: Position,
    target_depth_mm: u32,
) -> (u32, HoleResult, Option<u32>) {
    let hit = system
        .structures
        .iter()
        .filter_map(|s| {
            let d2 = distance_squared(position, s.position);
            let r2 = u64::from(s.radius_m) * u64::from(s.radius_m);
            (d2 <= r2).then(|| {
                let top = u64::from(s.crest_depth_mm) + u64::from(s.relief_mm) * d2 / r2;
                (top as u32, d2, s)
            })
        })
        .min_by_key(|&(top, _, s)| (top, s.id));
    let Some((top, d2, s)) = hit else {
        return (target_depth_mm, HoleResult::Dry, None);
    };
    if top > target_depth_mm {
        return (target_depth_mm, HoleResult::Dry, None);
    }
    let within = |r: u32| r > 0 && d2 <= u64::from(r) * u64::from(r);
    let result = match s.charge {
        Charge::Oil if within(s.gas_cap_radius_m) => HoleResult::Gas,
        Charge::Oil if within(s.hydrocarbon_radius_m) => HoleResult::Oil,
        Charge::Gas if within(s.hydrocarbon_radius_m) => HoleResult::Gas,
        _ => HoleResult::Water,
    };
    (top, result, Some(s.id))
}

impl Region {
    /// The saved record (None until the region's oil was first looked for).
    pub fn petroleum(&self) -> Option<&PetroleumRecord> {
        self.petroleum.as_deref()
    }

    /// The record, copying `system` into it at the first call. Later calls
    /// keep the first copy whatever `system` says.
    fn petroleum_record_mut(&mut self, system: &RegionPetroleum) -> &mut PetroleumRecord {
        self.petroleum.get_or_insert_with(|| {
            Box::new(PetroleumRecord {
                system: system.clone(),
                notes: Vec::new(),
                maps: Vec::new(),
                holes: Vec::new(),
                produced_oil_g: BTreeMap::new(),
                produced_water_g: BTreeMap::new(),
                quarried_g: BTreeMap::new(),
            })
        })
    }

    fn record(&mut self) -> Result<&mut PetroleumRecord, WorldError> {
        self.petroleum
            .as_deref_mut()
            .ok_or(WorldError::Missing("petroleum record"))
    }

    fn require_land(&self, position: Position) -> Result<(), WorldError> {
        let land = Land {
            water_surface_mm: self.generation_water_surface()?,
        };
        require(
            self.truth
                .terrain
                .cell_at(position)
                .is_some_and(|c| self.is_land(&land, c)),
            "petroleum work needs land",
        )
    }

    /// Look at one point of the ground for outcrops and seeps, and sample
    /// what is there. The results arrive `result_days` days later (the due
    /// day counts completed days, like the region's day). Returns the note id.
    pub fn observe_petroleum(
        &mut self,
        system: &RegionPetroleum,
        position: Position,
        result_days: u64,
    ) -> Result<u32, WorldError> {
        self.require_land(position)?;
        let data = PetroleumData::bundled()?;
        let day = self.truth.day;
        let due_day = day.checked_add(result_days).ok_or(WorldError::Overflow)?;
        let record = self.petroleum_record_mut(system);
        require(
            record.notes.len() < MAX_PETROLEUM_NOTES,
            "petroleum note limit",
        )?;
        let o = &data.observation;
        let mut findings = Vec::new();
        for bed in &record.system.beds {
            if distance_squared(position, bed.position)
                <= u64::from(bed.radius_m) * u64::from(bed.radius_m)
            {
                findings.push(Finding::Outcrop {
                    bed: bed.id,
                    kind: bed.kind,
                    assay: RetortAssay {
                        oil_l_per_t: Reading::quantized(
                            u64::from(bed.oil_l_per_t),
                            o.oil_l_per_t_resolution,
                        ),
                        ammonium_sulfate_kg_per_t: Reading::quantized(
                            u64::from(bed.ammonium_sulfate_g_per_t) / 1000,
                            o.ammonium_sulfate_resolution_kg_per_t,
                        ),
                        residue_ppm: Reading::quantized(
                            u64::from(bed.mineral_ppm),
                            o.retort_residue_resolution_ppm,
                        ),
                    },
                });
            }
        }
        for seep in &record.system.seeps {
            if distance_squared(position, seep.position)
                > u64::from(seep.radius_m) * u64::from(seep.radius_m)
            {
                continue;
            }
            let structure = record
                .system
                .structure(seep.structure)
                .ok_or(WorldError::Missing("seep structure"))?;
            let assay = match (seep.kind, structure.family) {
                (SeepKind::Oil, Some(family)) => {
                    let f = data.family(family);
                    let sulfur = (f.fractions.get("S").copied().unwrap_or(0.0) * 1e6).round();
                    SeepAssay::Oil {
                        density_kg_per_m3: Reading::quantized(
                            f.density_kg_per_m3 + o.seep_weathering_density_kg_per_m3,
                            o.density_resolution_kg_per_m3,
                        ),
                        sulfur_ppm: Reading::quantized(sulfur as u64, o.sulfur_resolution_ppm),
                    }
                }
                (SeepKind::Bitumen, _) => {
                    let content = Stream::new(&[
                        TAG_MAP,
                        u64::from(seep.position.x_m),
                        u64::from(seep.position.z_m),
                    ])
                    .within(data.conventional_rules.bitumen_ppm);
                    SeepAssay::Bitumen {
                        bitumen_ppm: Reading::quantized(content, o.bitumen_resolution_ppm),
                    }
                }
                _ => SeepAssay::Gas,
            };
            findings.push(Finding::Seep {
                seep: seep.id,
                assay,
            });
        }
        let id = record.notes.len() as u32 + 1;
        record.notes.push(FieldNote {
            id,
            position,
            day,
            due_day,
            findings,
        });
        Ok(id)
    }

    /// Geological mapping around `center`: anticlines (barren ones look the
    /// same) and outcrops whose centre lies inside the mapped circle, with
    /// errors. The map is ready `result_days` days later.
    pub fn map_petroleum(
        &mut self,
        system: &RegionPetroleum,
        center: Position,
        result_days: u64,
    ) -> Result<u32, WorldError> {
        self.require_land(center)?;
        let data = PetroleumData::bundled()?;
        let day = self.truth.day;
        let extent = self.truth.terrain.extent_m();
        let due_day = day.checked_add(result_days).ok_or(WorldError::Overflow)?;
        let seed = self.truth.seed;
        let record = self.petroleum_record_mut(system);
        require(
            record.maps.len() < MAX_PETROLEUM_NOTES,
            "petroleum map limit",
        )?;
        let m = &data.mapping;
        let reach = u64::from(m.radius_m) * u64::from(m.radius_m);
        // The error depends on the map's centre and the object only.
        let noise = |object: u64| {
            Stream::new(&[
                seed,
                TAG_MAP,
                u64::from(center.x_m),
                u64::from(center.z_m),
                object,
            ])
        };
        let signed = |s: &mut Stream, limit: u64| s.within([0, 2 * limit]) as i64 - limit as i64;
        let shifted = |s: &mut Stream, p: Position, limit: u64| Position {
            x_m: (i64::from(p.x_m) + signed(s, limit)).clamp(0, i64::from(extent)) as u32,
            z_m: (i64::from(p.z_m) + signed(s, limit)).clamp(0, i64::from(extent)) as u32,
        };
        let scaled = |value: u64, error: i64| value as i64 * (PPM as i64 + error) / PPM as i64;
        let mut anticlines = Vec::new();
        for s in &record.system.structures {
            if distance_squared(center, s.position) > reach {
                continue;
            }
            let mut stream = noise(u64::from(s.id));
            let position = shifted(&mut stream, s.position, m.position_error_m);
            let radius = scaled(
                u64::from(s.radius_m),
                signed(&mut stream, m.radius_error_ppm),
            );
            // A depth band around a shifted estimate of the crest; the true
            // crest lies inside it.
            let error = signed(&mut stream, m.depth_error_ppm / 2);
            let estimate = scaled(u64::from(s.crest_depth_mm), error) as u64;
            let half = estimate * m.depth_error_ppm / PPM;
            anticlines.push(MappedAnticline {
                structure: s.id,
                position,
                radius_m: radius.max(1) as u32,
                depth_min_mm: estimate.saturating_sub(half) as u32,
                depth_max_mm: (estimate + half) as u32,
            });
        }
        // The system lists the filled structure first; the map must not.
        anticlines.sort_by_key(|a| (a.position.z_m, a.position.x_m, a.radius_m));
        let mut outcrops = Vec::new();
        for b in &record.system.beds {
            if distance_squared(center, b.position) > reach {
                continue;
            }
            let mut stream = noise(1 << 32 | u64::from(b.id));
            outcrops.push(MappedOutcrop {
                bed: b.id,
                kind: b.kind,
                position: shifted(&mut stream, b.position, m.outcrop_error_m),
            });
        }
        let id = record.maps.len() as u32 + 1;
        record.maps.push(GeologicalMap {
            id,
            center,
            radius_m: m.radius_m,
            day,
            due_day,
            anticlines,
            outcrops,
        });
        Ok(id)
    }

    /// Start a borehole at `position` down to `target_depth_mm`.
    pub fn start_borehole(
        &mut self,
        system: &RegionPetroleum,
        position: Position,
        target_depth_mm: u32,
        analysis_days: u64,
    ) -> Result<u32, WorldError> {
        self.require_land(position)?;
        let data = PetroleumData::bundled()?;
        require(
            target_depth_mm > 0 && u64::from(target_depth_mm) <= data.drilling.max_depth_m * 1000,
            "borehole depth outside the equipment's reach",
        )?;
        let day = self.truth.day;
        let record = self.petroleum_record_mut(system);
        require(
            record.holes.len() < MAX_PETROLEUM_NOTES,
            "petroleum borehole limit",
        )?;
        let id = record.holes.len() as u32 + 1;
        record.holes.push(DrillHole {
            id,
            position,
            start_day: day,
            target_depth_mm,
            drilled_mm: 0,
            analysis_days,
            outcome: None,
            abandoned: false,
            pumped_days: 0,
        });
        Ok(id)
    }

    /// The millimetres borehole `id` can still go today (0 when finished).
    pub fn borehole_next_mm(&self, id: u32, per_day_mm: u64) -> Result<u32, WorldError> {
        let record = self
            .petroleum
            .as_deref()
            .ok_or(WorldError::Missing("petroleum record"))?;
        let hole = record.hole(id).ok_or(WorldError::Missing("borehole"))?;
        if !hole.is_open() {
            return Ok(0);
        }
        let (end, _, _) = borehole_end(&record.system, hole.position, hole.target_depth_mm);
        Ok(u64::from(end.saturating_sub(hole.drilled_mm)).min(per_day_mm) as u32)
    }

    /// Drill borehole `id` by one day (`per_day_mm`) on planet day `day`.
    /// Returns true when it finished today.
    pub fn drill_borehole(
        &mut self,
        id: u32,
        per_day_mm: u64,
        day: u64,
    ) -> Result<bool, WorldError> {
        let step = self.borehole_next_mm(id, per_day_mm)?;
        let data = PetroleumData::bundled()?;
        let seed = self.truth.seed;
        let record = self.record()?;
        let system = &record.system;
        let hole = record
            .holes
            .iter_mut()
            .find(|h| h.id == id)
            .ok_or(WorldError::Missing("borehole"))?;
        require(hole.is_open(), "borehole already finished")?;
        hole.drilled_mm += step;
        let (end, result, structure) = borehole_end(system, hole.position, hole.target_depth_mm);
        if hole.drilled_mm < end {
            return Ok(false);
        }
        let mut well = None;
        let mut flow_test = None;
        let mut crude = None;
        if result == HoleResult::Oil {
            let s = structure
                .and_then(|id| system.structure(id))
                .ok_or(WorldError::Missing("struck structure"))?;
            let family = data.family(s.family.ok_or(WorldError::Missing("crude family"))?);
            // From the point drilled, not the hole's number.
            let mut stream = Stream::new(&[
                seed,
                TAG_WELL,
                u64::from(hole.position.x_m),
                u64::from(hole.position.z_m),
                u64::from(s.id),
            ]);
            let w = &data.wells;
            let d2 = distance_squared(hole.position, s.position);
            let r2 = (u64::from(s.hydrocarbon_radius_m) * u64::from(s.hydrocarbon_radius_m)).max(1);
            // Nearer the crest, better wells.
            let quality = PPM - (PPM / 2) * d2.min(r2) / r2;
            let [lo, hi] = w.initial_grams_per_day;
            let draw = stream.within([0, PPM]);
            let initial = lo + (hi - lo) * (draw * quality / PPM) / PPM;
            let behaviour = WellBehaviour {
                structure: s.id,
                initial_grams_per_day: initial,
                decline_days: stream.within(w.decline_days),
            };
            let u = w.flow_test_uncertainty_ppm;
            // Off by up to ±u of the true rate; the stated range, taken
            // from the reading, always holds the true rate.
            let error = stream.within([0, 2 * u]) as i64 - u as i64;
            let measured = (initial as i64 * (PPM as i64 + error) / PPM as i64) as u64;
            flow_test = Some(Reading {
                value: measured,
                uncertainty: measured * u / (PPM - u) + 1,
            });
            let sulfur = (family.fractions.get("S").copied().unwrap_or(0.0) * 1e6).round() as u64;
            let o = &data.observation;
            crude = Some(CrudeAssay {
                density_kg_per_m3: Reading::quantized(
                    family.density_kg_per_m3,
                    o.crude_density_resolution_kg_per_m3,
                ),
                sulfur_ppm: Reading::quantized(sulfur, o.sulfur_resolution_ppm),
                wax_on_cooling: family.wax_on_cooling,
            });
            well = Some(behaviour);
        }
        hole.outcome = Some(HoleOutcome {
            day,
            due_day: day.saturating_add(hole.analysis_days),
            result,
            depth_mm: end,
            well,
            flow_test,
            crude,
        });
        Ok(true)
    }

    /// Give up a borehole that has not finished.
    pub fn abandon_borehole(&mut self, id: u32) -> Result<(), WorldError> {
        let hole = self
            .record()?
            .holes
            .iter_mut()
            .find(|h| h.id == id)
            .ok_or(WorldError::Missing("borehole"))?;
        require(hole.is_open(), "borehole already finished")?;
        hole.abandoned = true;
        Ok(())
    }

    /// Pump up to `wanted_g` of oil through oil borehole `id`: takes it from
    /// the reservoir and returns (oil, water) in g.
    pub fn pump_oil(&mut self, id: u32, wanted_g: u64) -> Result<(u64, u64), WorldError> {
        let rules = &PetroleumData::bundled()?.wells;
        let record = self.record()?;
        let behaviour = record
            .hole(id)
            .and_then(|h| h.outcome.as_ref())
            .and_then(|o| o.well)
            .ok_or(WorldError::Missing("oil borehole"))?;
        let structure = behaviour.structure;
        let recoverable = record
            .system
            .structure(structure)
            .ok_or(WorldError::Missing("structure"))?
            .recoverable_g;
        let oil = wanted_g.min(record.oil_remaining_g(structure));
        if oil == 0 {
            return Ok((0, 0));
        }
        let produced = record.produced_oil_g.get(&structure).copied().unwrap_or(0);
        let water = produced_water_g(rules, oil, produced, recoverable);
        *record.produced_oil_g.entry(structure).or_default() += oil;
        let total = record.produced_water_g.entry(structure).or_default();
        *total = total.checked_add(water).ok_or(WorldError::Overflow)?;
        Ok((oil, water))
    }

    /// The oil oil borehole `id` gives on its next day of pumping, g: its
    /// rate after the days already pumped, capped by what is left. 0 once the
    /// rate has fallen below the smallest worth pumping or the reservoir is
    /// empty.
    pub fn well_next_oil_g(&self, id: u32) -> Result<u64, WorldError> {
        let record = self
            .petroleum
            .as_deref()
            .ok_or(WorldError::Missing("petroleum record"))?;
        let hole = record.hole(id).ok_or(WorldError::Missing("oil borehole"))?;
        let behaviour = hole
            .outcome
            .as_ref()
            .and_then(|o| o.well)
            .ok_or(WorldError::Missing("oil borehole"))?;
        let rate = well_rate_g(&behaviour, hole.pumped_days);
        if rate < PetroleumData::bundled()?.wells.minimum_grams_per_day {
            return Ok(0);
        }
        Ok(rate.min(record.oil_remaining_g(behaviour.structure)))
    }

    /// One day of pumping through oil borehole `id`: (oil, water) in g.
    /// Nothing is taken, and the day is not counted, once the well is spent.
    pub fn pump_well_day(&mut self, id: u32) -> Result<(u64, u64), WorldError> {
        let wanted = self.well_next_oil_g(id)?;
        if wanted == 0 {
            return Ok((0, 0));
        }
        let taken = self.pump_oil(id, wanted)?;
        let hole = self
            .record()?
            .holes
            .iter_mut()
            .find(|h| h.id == id)
            .ok_or(WorldError::Missing("oil borehole"))?;
        hole.pumped_days = hole
            .pumped_days
            .checked_add(1)
            .ok_or(WorldError::Overflow)?;
        Ok(taken)
    }

    /// Whether petroleum work (observing, mapping, drilling) can be done at
    /// `position`: on land inside the region.
    pub fn petroleum_land(&self, position: Position) -> bool {
        self.require_land(position).is_ok()
    }

    /// Dig up to `wanted_g` of rock from surface bed `bed`.
    pub fn quarry_bed(&mut self, bed: u32, wanted_g: u64) -> Result<u64, WorldError> {
        let record = self.record()?;
        require(record.system.bed(bed).is_some(), "unknown organic bed")?;
        let take = wanted_g.min(record.bed_remaining_g(bed));
        if take > 0 {
            *record.quarried_g.entry(bed).or_default() += take;
        }
        Ok(take)
    }
}

/// `grams` of crude from structure `structure` as a composition lot: only its
/// elements are known (a mixture, no molecules).
pub fn crude_lot(system: &RegionPetroleum, structure: u32, grams: u64) -> Result<Lot, WorldError> {
    let s = system
        .structure(structure)
        .ok_or(WorldError::Missing("structure"))?;
    let family = PetroleumData::bundled()?.family(s.family.ok_or(WorldError::Missing("crude"))?);
    Ok(Lot::new(
        CRUDE_OIL_RECORD,
        &format!("petroleum-structure-{structure}"),
        vec![Component::Matrix {
            record: CRUDE_OIL_RECORD.into(),
            mass_kg: grams as f64 / 1000.0,
            mass_fractions: family.fractions.clone(),
        }],
    ))
}

/// `grams` of bed rock: its organic matter by elements and its mineral matter
/// as an unreported material.
pub fn bed_lot(system: &RegionPetroleum, bed: u32, grams: u64) -> Result<Lot, WorldError> {
    let b = system.bed(bed).ok_or(WorldError::Missing("organic bed"))?;
    let record = &PetroleumData::bundled()?.bed_rules(b.kind).record;
    let kg = grams as f64 / 1000.0;
    let mineral = kg * f64::from(b.mineral_ppm) / 1e6;
    let lot = Lot::new(
        record,
        &format!("petroleum-bed-{bed}"),
        vec![
            Component::Matrix {
                record: record.clone(),
                mass_kg: kg - mineral,
                mass_fractions: b
                    .organic_ppm
                    .iter()
                    .map(|(e, &p)| (e.clone(), f64::from(p) / 1e6))
                    .collect(),
            },
            Component::Unresolved {
                record: BED_MINERAL_RECORD.into(),
                mass_kg: mineral,
            },
        ],
    );
    lot.validate(&ElementTable::builtin().map_err(|e| WorldError::Invalid(e.to_string()))?)
        .map_err(|e| WorldError::Invalid(e.to_string()))?;
    Ok(lot)
}
