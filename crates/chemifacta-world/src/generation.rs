use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenerationConfig {
    pub side: u32,
    pub spacing_m: u32,
    pub floor_elevation_mm: u32,
    pub ring_slope_mm: u32,
    pub quadratic_slope_mm: u32,
    pub noise_amplitude_mm: u32,
    pub initial_lake_depth_mm: u32,
    pub mean_temperature_millikelvin: u32,
    pub annual_precipitation_mm: u32,
    pub annual_evaporation_mm: u32,
    pub seasonal_temperature_amplitude_millikelvin: u32,
    pub runoff_per_mille: u32,
    /// Generation rule (W1). Defaults to the original salt-lake basin.
    #[serde(default, skip_serializing_if = "RegionKind::is_salt_lake_basin")]
    pub kind: RegionKind,
    /// Fixed trading-city population; `None` keeps the M10 seeded draw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub population: Option<u64>,
    /// Coastal port only: constant sea surface above the model datum (mm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sea_level_mm: Option<u32>,
    /// Coastal port only: sea-floor depth below sea level at the open edge (mm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shelf_depth_mm: Option<u32>,
}

impl GenerationConfig {
    pub fn bundled() -> Result<Self, WorldError> {
        Self::from_toml(include_str!("../../../data/world/region.toml"))
    }
    pub fn from_toml(text: &str) -> Result<Self, WorldError> {
        let result: Self = toml::from_str(text).map_err(|e| WorldError::Invalid(e.to_string()))?;
        result.validate()?;
        Ok(result)
    }
    pub fn validate(&self) -> Result<(), WorldError> {
        require(
            self.side >= 97 && self.side <= 321 && self.side % 2 == 1,
            "generation side must be odd, 97..321",
        )?;
        require(
            self.spacing_m >= 100 && self.spacing_m <= 1000,
            "generation spacing 100..1000 m",
        )?;
        require(
            self.floor_elevation_mm <= 2_000_000
                && self.ring_slope_mm >= 2000
                && self.ring_slope_mm <= 20_000
                && self.quadratic_slope_mm <= 100,
            "terrain parameters",
        )?;
        // The alluvial plain's flow-through floodplain lake is shallow (W1.2).
        let min_lake_depth = if self.kind == RegionKind::AlluvialPlain {
            2_000
        } else {
            10_000
        };
        require(
            self.noise_amplitude_mm < self.ring_slope_mm
                && self.initial_lake_depth_mm >= min_lake_depth
                && self.initial_lake_depth_mm <= 70_000,
            "noise / lake depth",
        )?;
        require(
            self.mean_temperature_millikelvin >= 270_000
                && self.mean_temperature_millikelvin <= 310_000
                && self.seasonal_temperature_amplitude_millikelvin <= 15_000,
            "climate temperature",
        )?;
        // Humid coasts shed a larger share of rain as runoff than dry basins.
        let max_runoff = if matches!(
            self.kind,
            RegionKind::CoastalPort | RegionKind::AlluvialPlain
        ) {
            600
        } else {
            100
        };
        require(self.runoff_per_mille <= max_runoff, "runoff fraction")?;
        require(
            self.population
                .is_none_or(|p| (1_000..=10_000_000).contains(&p)),
            "city population",
        )?;
        match self.kind {
            RegionKind::SaltLakeBasin | RegionKind::CoalIronHills | RegionKind::AridPlateau => {
                require(
                    self.sea_level_mm.is_none() && self.shelf_depth_mm.is_none(),
                    "closed basin has no sea",
                )?;
                require(
                    (50..=500).contains(&self.annual_precipitation_mm)
                        && (800..=2500).contains(&self.annual_evaporation_mm),
                    "dry basin climate",
                )
            }
            RegionKind::CoastalPort => {
                let (Some(level), Some(shelf)) = (self.sea_level_mm, self.shelf_depth_mm) else {
                    return Err(WorldError::Invalid(
                        "coast needs sea level and shelf".into(),
                    ));
                };
                require(
                    (5_000..=200_000).contains(&shelf)
                        && shelf + 1_000 <= level
                        && level <= 500_000,
                    "coastal sea level / shelf depth",
                )?;
                // The in-region sea must lose more water to evaporation than it
                // gains from rain (the catchment check is in generation). The
                // open-ocean boundary then supplies only standard seawater to
                // hold the constant sea level; it never needs an outflow, whose
                // proportional split overflows integer arithmetic at sea volume.
                require(
                    (300..=3000).contains(&self.annual_precipitation_mm)
                        && (200..=2500).contains(&self.annual_evaporation_mm)
                        && self.annual_precipitation_mm < self.annual_evaporation_mm,
                    "coastal sea must be net evaporative",
                )
            }
            RegionKind::VolcanicField => {
                require(
                    self.sea_level_mm.is_none() && self.shelf_depth_mm.is_none(),
                    "closed basin has no sea",
                )?;
                // A closed caldera lake must lose more to evaporation than rain
                // adds on its surface, as in every closed basin.
                require(
                    (50..=1500).contains(&self.annual_precipitation_mm)
                        && (600..=2500).contains(&self.annual_evaporation_mm)
                        && self.annual_precipitation_mm < self.annual_evaporation_mm,
                    "closed volcanic basin climate",
                )
            }
            RegionKind::AlluvialPlain => {
                require(
                    self.sea_level_mm.is_none() && self.shelf_depth_mm.is_none(),
                    "river plain has no sea",
                )?;
                // Open basin: the annual-budget check (runoff exceeds the lake's
                // net evaporation, so the lake overflows) is in generation.
                require(
                    (300..=3000).contains(&self.annual_precipitation_mm)
                        && (200..=2500).contains(&self.annual_evaporation_mm)
                        && self.runoff_per_mille >= 50,
                    "humid river plain climate",
                )
            }
        }
    }
}

/// SplitMix64 with explicit wrapping arithmetic, no platform RNG or floats.
pub(crate) fn mix(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

struct Random(u64);
impl Random {
    fn below(&mut self, exclusive: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        // All callers use a fixed, nonzero bound.
        mix(self.0) % exclusive
    }
}

/// One finite deposit generation rule. Masses, grades and depths are fictional
/// scenario values unless docs/planet/W1.md cites a source (none do yet).
struct DepositRule {
    mineral: Mineral,
    depth_mm: u32,
    hardness_mpa: u32,
    /// Target in 40 km reference coordinates; the nearest host cell is used.
    reference: (u32, u32),
    mass_min_g: u64,
    mass_span_g: u64,
    grade_min_ppm: u64,
    grade_span_ppm: u64,
    /// Remainder of the deposit mass (W1: always SiO2).
    gangue: Substance,
    /// Only cells on a mapped river channel may host it (W1.2 river sand).
    on_channel: bool,
    /// MET1d-2b: share of the gangue that is kaolinite clay, ppm (the rest
    /// stays the gangue substance; the gram remainder too).
    clay_ppm_of_gangue: u64,
    /// MET3a-2: a trace substance taken from the gangue, ppm of the principal
    /// (no random draw; None for every rule that predates MET3a-2).
    trace: Option<(Substance, u64)>,
    /// MET3a-2: the deposit's random draws come from their own stream, so the
    /// deposits and the cities drawn before it keep their values.
    own_stream: bool,
    /// MET2b-2: companion substances of the gangue, ppm of the deposit mass
    /// (no random draw; the quartz gangue keeps the rest). Empty for every
    /// rule that predates MET2b-2.
    companions: &'static [(Substance, u64)],
    /// NUC1d: the principal is several substances in fixed shares (ppm of the
    /// principal mass, sum 1 000 000; the first takes the floor remainder).
    /// Empty for every rule that predates NUC1d.
    principal_parts: &'static [(Substance, u64)],
    /// ELEC4d: the rest of a deposit with `principal_parts` as several
    /// substances (ppm of that rest, sum 1 000 000; the first takes the floor
    /// remainder). Empty: the rest is `gangue`.
    gangue_parts: &'static [(Substance, u64)],
    /// FIX6: whether the deposit may leave its snapped cell so that the map can
    /// find it. The random draws are those of any rule; only the cell differs.
    placement: Placement,
}

/// FIX6 / FIX6b: where a deposit goes after snapping to its host. A moved
/// deposit takes the host cell nearest its target that is dry, off every river
/// channel and at least `DEPOSIT_SPACING_M` from the deposits placed before it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Placement {
    /// The snapped cell, whatever else lies there.
    Snapped,
    /// FIX6b: moved only if the snapped cell is on a river channel or its
    /// surface circle meets that of a deposit placed before it.
    ClearIfHidden,
    /// FIX6: always spaced, even when the snapped cell would be visible.
    Apart,
    /// FIX9: moved only if the snapped cell is on a river channel (a river
    /// through the centre hides it from the survey). The overlap rule of
    /// `ClearIfHidden` is not applied, and the deposit counts as placed from
    /// the start, so the deposits of FIX6 / FIX6b are settled as before.
    ClearIfOnChannel,
}

/// FIX6 (provisional): least distance between the centre of a moved deposit and
/// the centres of the deposits placed before it, m. Twice the sum of two
/// surface radii.
const DEPOSIT_SPACING_M: u64 = 500;

/// FIX6 rule kept clear of the other deposits and of the rivers.
const fn apart(rule: DepositRule) -> DepositRule {
    DepositRule {
        placement: Placement::Apart,
        ..rule
    }
}

/// FIX6b rule moved only when it would be hidden.
const fn clear_if_hidden(rule: DepositRule) -> DepositRule {
    DepositRule {
        placement: Placement::ClearIfHidden,
        ..rule
    }
}

/// FIX9 rule moved only when a river channel crosses its centre.
const fn clear_if_on_channel(rule: DepositRule) -> DepositRule {
    DepositRule {
        placement: Placement::ClearIfOnChannel,
        ..rule
    }
}

/// NUC1d rule whose principal is several substances.
const fn with_parts(rule: DepositRule, parts: &'static [(Substance, u64)]) -> DepositRule {
    DepositRule {
        principal_parts: parts,
        ..rule
    }
}

/// ELEC4d rule with the rest of the deposit in fixed shares.
const fn with_gangue_parts(rule: DepositRule, parts: &'static [(Substance, u64)]) -> DepositRule {
    DepositRule {
        gangue_parts: parts,
        ..rule
    }
}

/// MET2b-2 rule with companion substances (ppm of the deposit mass).
const fn with_companions(
    rule: DepositRule,
    companions: &'static [(Substance, u64)],
) -> DepositRule {
    DepositRule { companions, ..rule }
}

/// MET3a-2 rule with a trace substance (ppm of the principal mass).
const fn with_trace(rule: DepositRule, substance: Substance, ppm: u64) -> DepositRule {
    DepositRule {
        trace: Some((substance, ppm)),
        ..rule
    }
}

/// MET3a-2 rule drawn from its own random stream.
const fn own_stream(rule: DepositRule) -> DepositRule {
    DepositRule {
        own_stream: true,
        ..rule
    }
}

/// MET1d-2b rule with part of its quartz gangue as kaolinite clay.
const fn with_clay(rule: DepositRule, clay_ppm_of_gangue: u64) -> DepositRule {
    DepositRule {
        clay_ppm_of_gangue,
        ..rule
    }
}

/// W1.2 rule with an explicit gangue and an optional channel restriction.
const fn deposit_with(rule: DepositRule, gangue: Substance, on_channel: bool) -> DepositRule {
    DepositRule {
        gangue,
        on_channel,
        ..rule
    }
}

const fn deposit(
    mineral: Mineral,
    depth_mm: u32,
    hardness_mpa: u32,
    reference: (u32, u32),
    mass: (u64, u64),
    grade: (u64, u64),
) -> DepositRule {
    DepositRule {
        mineral,
        depth_mm,
        hardness_mpa,
        reference,
        mass_min_g: mass.0,
        mass_span_g: mass.1,
        grade_min_ppm: grade.0,
        grade_span_ppm: grade.1,
        gangue: Substance::SiO2,
        on_channel: false,
        clay_ppm_of_gangue: 0,
        trace: None,
        own_stream: false,
        companions: &[],
        principal_parts: &[],
        gangue_parts: &[],
        placement: Placement::Snapped,
    }
}

/// M10 salt-lake basin (unchanged): limestone, coal, native sulfur.
const SALT_LAKE_DEPOSITS: [DepositRule; 3] = [
    deposit(
        Mineral::Limestone,
        0,
        75,
        (26500, 23000),
        (1_000_000_000_000, 4_000_000_000_000),
        (850_000, 120_000),
    ),
    deposit(
        Mineral::Coal,
        25_000,
        15,
        (14000, 29000),
        (1_000_000_000_000, 4_000_000_000_000),
        (550_000, 200_000),
    ),
    deposit(
        Mineral::NativeSulfur,
        5000,
        35,
        (26000, 11500),
        (1_000_000_000_000, 4_000_000_000_000),
        (250_000, 300_000),
    ),
];

/// W1 coal-and-iron hills (provisional): thick, shallow coal; hematite ironstone
/// in the northern red sandstones; pyrite in the coal measures.
/// MET1d-2b (SLAG1a decision 3, provisional): 12 % of the ironstone's quartz
/// gangue is kaolinite, after the low side of the alumina of ordinary
/// Clinton-type ores (USGS Bulletin 400 pp.27, 34); applies to newly
/// generated worlds (saved deposits keep their composition).
const COAL_HILLS_DEPOSITS: [DepositRule; 9] = [
    deposit(
        Mineral::Limestone,
        0,
        75,
        (27000, 23000),
        (500_000_000_000, 1_500_000_000_000),
        (800_000, 150_000),
    ),
    // FIX9: coal, hematite, pyrite and pyrolusite move only if a river channel
    // crosses their centre (the other host rocks of FIX6b's note).
    clear_if_on_channel(deposit(
        Mineral::Coal,
        10_000,
        15,
        (15000, 27000),
        (3_000_000_000_000, 5_000_000_000_000),
        (650_000, 200_000),
    )),
    clear_if_on_channel(with_clay(
        deposit(
            Mineral::Hematite,
            5_000,
            90,
            (19000, 9000),
            (500_000_000_000, 1_500_000_000_000),
            (350_000, 250_000),
        ),
        HEMATITE_CLAY_PPM_OF_GANGUE,
    )),
    clear_if_on_channel(deposit(
        Mineral::Pyrite,
        30_000,
        60,
        (11000, 22000),
        (200_000_000_000, 800_000_000_000),
        (150_000, 200_000),
    )),
    // MET3a-2 (provisional): galena of the carbonate hills, a trace of silver
    // sulfide (about 0.1 % Ag of the galena; the sources give 0.01-0.3 %),
    // drawn from its own stream after the four rules above.
    // FIX6b: its target, like the next two of the carbonate hills (uraninite
    // and bauxite), can snap to a cell already taken, so it is moved if hidden.
    clear_if_hidden(own_stream(with_trace(
        deposit(
            Mineral::Galena,
            5_000,
            120,
            (22000, 20000),
            (1_000_000_000_000, 2_000_000_000_000),
            (150_000, 150_000),
        ),
        Substance::SilverSulfide,
        1_150,
    ))),
    // NUC1d (provisional): uraninite in a hydrothermal vein of the carbonate
    // hills beside the galena, low grade (UO2 0.1-2 % of the vein material,
    // vein 10-100 kt), drawn from the same own stream after the galena so the
    // five older deposits keep their values.
    clear_if_hidden(own_stream(deposit(
        Mineral::Uraninite,
        30_000,
        130,
        (23000, 18000),
        (10_000_000_000, 90_000_000_000),
        (1_000, 19_000),
    ))),
    // ADV1f (provisional): a bedded pyrolusite ore in the northern sandstones
    // (MnO2 60-80 %, 2 % hematite, 100-400 kt), drawn from the same own stream
    // after the uraninite so the six older deposits keep their values.
    clear_if_on_channel(own_stream(with_companions(
        deposit(
            Mineral::Pyrolusite,
            8_000,
            40,
            (13000, 8000),
            (100_000_000_000, 300_000_000_000),
            (600_000, 200_000),
        ),
        &PYROLUSITE_COMPANIONS,
    ))),
    // ELEC4d (provisional): karst bauxite in the hollows of the carbonate
    // hills, near the surface, 0.2-2 Mt; the aluminium minerals are 70-80 % of
    // it. Drawn from the same own stream after the pyrolusite (ADV1f), so the
    // seven older deposits keep their values.
    clear_if_hidden(own_stream(with_gangue_parts(
        with_parts(
            deposit(
                Mineral::Bauxite,
                3_000,
                40,
                (27000, 24000),
                (200_000_000_000, 1_800_000_000_000),
                (700_000, 100_000),
            ),
            &BAUXITE_PARTS,
        ),
        &BAUXITE_GANGUE_PARTS,
    ))),
    // MET4 (provisional): zinc blende of the carbonate hills (a lead-zinc ground
    // like the galena's), ZnS 50-70 %, 5 % pyrite, quartz gangue, 0.5-1.5 Mt. Drawn
    // from the same own stream after the bauxite, so the eight older deposits keep
    // their values. FIX6: its target often snaps to the same edge cell of the
    // hills as an older deposit's, so it takes the nearest cell clear of them.
    apart(own_stream(with_companions(
        deposit(
            Mineral::Sphalerite,
            5_000,
            100,
            (24000, 18000),
            (500_000_000_000, 1_000_000_000_000),
            (500_000, 200_000),
        ),
        &SPHALERITE_COMPANIONS,
    ))),
];

/// MET4 (provisional): pyrite of the zinc ore, ppm of the deposit mass.
const SPHALERITE_COMPANIONS: [(Substance, u64); 1] = [(Substance::FeS2, 50_000)];

/// ELEC4d (provisional): the aluminium minerals of the bauxite, ppm (gibbsite
/// to boehmite 65 : 10).
pub const BAUXITE_PARTS: [(Substance, u64); 2] = [
    (Substance::Gibbsite, 866_667),
    (Substance::Boehmite, 133_333),
];

/// ELEC4d (provisional): the rest of the bauxite, ppm (iron oxide, kaolinite
/// and anatase 18 : 5 : 2).
pub const BAUXITE_GANGUE_PARTS: [(Substance, u64); 3] = [
    (Substance::Fe2O3, 720_000),
    (Substance::Kaolinite, 200_000),
    (Substance::Anatase, 80_000),
];

/// ADV1f (provisional): hematite of the manganese ore, ppm of the deposit
/// mass. A little iron is what dry-cell makers accepted (Bureau of Standards
/// Circular 79, 2nd ed., p.11: 1 per cent is not unusual, 2 to 3 in some cases).
const PYROLUSITE_COMPANIONS: [(Substance, u64); 1] = [(Substance::Fe2O3, 20_000)];

/// ADV1f (provisional): pyrite of the nickel sulfide ore, ppm of the deposit
/// mass; the quartz gangue is the remainder.
const MILLERITE_COMPANIONS: [(Substance, u64); 1] = [(Substance::FeS2, 200_000)];

/// MET1d-2b: kaolinite share of the region 3 ironstone's gangue, ppm.
pub const HEMATITE_CLAY_PPM_OF_GANGUE: u64 = 120_000;

/// MET5 (provisional): arsenopyrite and hematite of the tin lode, ppm of the deposit mass.
const CASSITERITE_COMPANIONS: [(Substance, u64); 2] = [
    (Substance::Arsenopyrite, 20_000),
    (Substance::Fe2O3, 30_000),
];
/// MET5 (provisional): pyrite of the mercury ore, ppm of the deposit mass.
const CINNABAR_COMPANIONS: [(Substance, u64); 1] = [(Substance::FeS2, 20_000)];
/// MET6 (provisional): chlorargyrite of the oxidised zone (about 15 % of the silver) and pyrite of
/// the silver ore, ppm of the deposit mass.
const ACANTHITE_COMPANIONS: [(Substance, u64); 2] =
    [(Substance::Chlorargyrite, 300), (Substance::FeS2, 20_000)];

/// W1 coastal port (provisional): limestone cliffs on the eastern coast and a
/// small, thinner inland coal measure.
const COAST_DEPOSITS: [DepositRule; 6] = [
    deposit(
        Mineral::Limestone,
        0,
        70,
        (31000, 25000),
        (1_000_000_000_000, 3_000_000_000_000),
        (880_000, 100_000),
    ),
    deposit(
        Mineral::Coal,
        40_000,
        15,
        (9000, 13000),
        (500_000_000_000, 1_500_000_000_000),
        (500_000, 200_000),
    ),
    // NUC1d (provisional): monazite heavy sand of the low coastal plain (1-5 %
    // of the sand, 100-1000 kt of sand), its own stream (the coast had none),
    // so the limestone and the coal keep their values.
    own_stream(with_parts(
        deposit(
            Mineral::Monazite,
            0,
            2,
            (30000, 16000),
            (100_000_000_000, 900_000_000_000),
            (10_000, 40_000),
        ),
        &MONAZITE_PARTS,
    )),
    // MET5 (provisional): cassiterite lode, SnO2 1.5-4 %, 0.5-2 Mt. The monazite sand of this
    // coast means a granite hinterland. Drawn from the own stream after the monazite, so the
    // three older deposits keep their values.
    apart(own_stream(with_companions(
        deposit(
            Mineral::Cassiterite,
            5_000,
            120,
            (12000, 30000),
            (500_000_000_000, 1_500_000_000_000),
            (15_000, 25_000),
        ),
        &CASSITERITE_COMPANIONS,
    ))),
    // GEO1c (provisional): stream tin, the lode's debris on the coastal plain below the massif,
    // SnO2 0.3-1 % of the gravel (washed placers hold far less; this is scaled to the game's
    // tonnages [simplification]), 0.1-0.5 Mt, quartz sand with a little iron oxide. The arsenopyrite
    // of the lode is gone (weathered away, Louis 1911 p.12). Drawn from the own stream after the
    // lode, so the older deposits keep their values.
    apart(own_stream(with_companions(
        deposit(
            Mineral::CassiteriteSand,
            0,
            1,
            (12000, 30000),
            (100_000_000_000, 400_000_000_000),
            (3_000, 7_000),
        ),
        &CASSITERITE_SAND_COMPANIONS,
    ))),
    // GEO1d-4 (provisional): a pegmatite of the granite massif, feldspar 55-75 % of the rock
    // (potash feldspar with a quarter of soda feldspar, as the perthite of a pegmatite), the rest
    // quartz with a quarter of white mica; 0.2-0.6 Mt, quarried at the surface (weathered).
    // Real pegmatite bodies are small and their mix is irregular; the shares are scenario values
    // [simplification]. Drawn from the own stream after the stream tin, so the older deposits
    // keep their values.
    apart(own_stream(with_gangue_parts(
        with_parts(
            deposit(
                Mineral::Pegmatite,
                0,
                100,
                (14000, 27000),
                (200_000_000_000, 600_000_000_000),
                (550_000, 200_000),
            ),
            &PEGMATITE_FELDSPARS,
        ),
        &PEGMATITE_REST,
    ))),
];

/// GEO1d-4 (provisional): the feldspars of the pegmatite, ppm of the principal (potash feldspar
/// first, taking the floor remainder).
const PEGMATITE_FELDSPARS: [(Substance, u64); 2] = [
    (Substance::Microcline, 750_000),
    (Substance::Albite, 250_000),
];
/// GEO1d-4 (provisional): the rest of the pegmatite, ppm of that rest (quartz first).
const PEGMATITE_REST: [(Substance, u64); 2] =
    [(Substance::SiO2, 750_000), (Substance::Muscovite, 250_000)];

/// GEO1c (provisional): iron oxide of the stream tin (the black sand of the washings), ppm of the
/// deposit mass.
const CASSITERITE_SAND_COMPANIONS: [(Substance, u64); 1] = [(Substance::Fe2O3, 20_000)];

/// NUC1d (provisional): the parts of the monazite, ppm of its mass. Thorium
/// as ThSiO4 gives ThO2 7 wt% of the mineral (USGS Minerals Yearbook 2018 and
/// 2019: beach-sand monazite concentrates 3-14 wt% ThO2); the phosphates of Ce,
/// La and Nd take the rest in the ratio 0.45 : 0.24 : 0.17 of the rare earths
/// (the other rare earths are left out: simplification).
pub const MONAZITE_PARTS: [(Substance, u64); 4] = [
    (Substance::CePO4, 478_000),
    (Substance::LaPO4, 255_000),
    (Substance::NdPO4, 181_000),
    (Substance::ThSiO4, 86_000),
];

/// W1.2 volcanic field (provisional): fumarolic native sulfur at shallow depth
/// and a surface pumice bed (fixed oxide composition, see PUMICE_PPM).
const VOLCANIC_DEPOSITS: [DepositRule; 4] = [
    deposit(
        Mineral::NativeSulfur,
        2_000,
        35,
        (25000, 12000),
        (300_000_000_000, 1_200_000_000_000),
        (300_000, 300_000),
    ),
    deposit(
        Mineral::Pumice,
        0,
        5,
        (13000, 25000),
        (2_000_000_000_000, 6_000_000_000_000),
        (0, 0),
    ),
    // MET5 (provisional): cinnabar vein of the hot-spring ground, HgS 2-9 %, 0.1-0.5 Mt, on
    // its own stream (the field had none), so the sulfur and the pumice keep their values.
    apart(own_stream(with_companions(
        deposit(
            Mineral::Cinnabar,
            5_000,
            60,
            (28000, 24000),
            (100_000_000_000, 400_000_000_000),
            (20_000, 70_000),
        ),
        &CINNABAR_COMPANIONS,
    ))),
    // MET6 (provisional): epithermal silver vein, Ag2S 0.10-0.30 % (the ores worked by the patio
    // process held 0.09-0.23 % silver, Schnabel 1898 p.633), 0.5-2 Mt. Drawn from the own stream
    // after the cinnabar, so the older deposits keep their values.
    apart(own_stream(with_companions(
        deposit(
            Mineral::Acanthite,
            10_000,
            110,
            (18000, 8000),
            (500_000_000_000, 1_500_000_000_000),
            (1_000, 2_000),
        ),
        &ACANTHITE_COMPANIONS,
    ))),
];

/// W1.2 alluvial plain (provisional): backswamp kaolinitic clay (quartz silt
/// gangue) and channel quartz sand (kaolinite fines), both on alluvium.
const PLAIN_DEPOSITS: [DepositRule; 2] = [
    deposit(
        Mineral::Clay,
        1_000,
        2,
        (11000, 21000),
        (2_000_000_000_000, 6_000_000_000_000),
        (400_000, 350_000),
    ),
    deposit_with(
        deposit(
            Mineral::RiverSand,
            0,
            1,
            (20000, 17000),
            (1_000_000_000_000, 3_000_000_000_000),
            (750_000, 200_000),
        ),
        Substance::Kaolinite,
        true,
    ),
];

/// W1.2 arid plateau (provisional): nitratine caliche in alluvial fill, borax
/// in the playa evaporites, atacamite in the oxidised zone of volcanic rocks.
const ARID_DEPOSITS: [DepositRule; 5] = [
    deposit(
        Mineral::Nitratine,
        1_000,
        20,
        (12000, 26000),
        (2_000_000_000_000, 4_000_000_000_000),
        (60_000, 90_000),
    ),
    deposit(
        Mineral::Borax,
        1_000,
        5,
        (24000, 22000),
        (500_000_000_000, 1_500_000_000_000),
        (150_000, 250_000),
    ),
    deposit(
        Mineral::Atacamite,
        20_000,
        60,
        (22000, 8000),
        (2_000_000_000_000, 6_000_000_000_000),
        (15_000, 35_000),
    ),
    // MET2b-2 (provisional): chalcopyrite under the atacamite's oxidised zone,
    // with pyrite, calcite and clay as companions and a trace of silver
    // sulfide; its own random stream after the three rules above, so the
    // three older deposits keep their values.
    own_stream(with_companions(
        with_trace(
            deposit(
                Mineral::Chalcopyrite,
                10_000,
                120,
                (21000, 9000),
                (1_000_000_000_000, 3_000_000_000_000),
                (150_000, 100_000),
            ),
            Substance::SilverSulfide,
            CHALCOPYRITE_SILVER_PPM_OF_PRINCIPAL,
        ),
        &CHALCOPYRITE_COMPANIONS,
    )),
    // ADV1f (provisional): nickel sulfide in the volcanic rocks (NiS 3-8 %,
    // 20 % pyrite, 500-1500 kt), the same own stream after the chalcopyrite.
    own_stream(with_companions(
        deposit(
            Mineral::Millerite,
            40_000,
            100,
            (14000, 7000),
            (500_000_000_000, 1_000_000_000_000),
            (30_000, 50_000),
        ),
        &MILLERITE_COMPANIONS,
    )),
];

/// MET2b-2 (provisional): silver sulfide in the chalcopyrite deposit, ppm of
/// the chalcopyrite. 100 g Ag per tonne of ore at a 20 % chalcopyrite grade is
/// 0.05 % of the chalcopyrite as Ag, 0.0574 % as Ag2S, below the sources'
/// 4.3 oz/ton (147 g/t) example of a roasted ore (docs/process/MET2b-2.md Q1).
pub const CHALCOPYRITE_SILVER_PPM_OF_PRINCIPAL: u64 = 574;

/// MET2b-2 (provisional): companions of the chalcopyrite deposit, ppm of the
/// deposit mass: pyrite 18 %, calcite 4 %, kaolinite clay 3 %; the quartz
/// gangue is the remainder.
const CHALCOPYRITE_COMPANIONS: [(Substance, u64); 3] = [
    (Substance::FeS2, 180_000),
    (Substance::CaCO3, 40_000),
    (Substance::Kaolinite, 30_000),
];

/// Rhyolitic pumice, mass ppm (sum 1,000,000): Le Maitre (1976) average
/// rhyolite (J. Petrology 17, 589-637; values via the GERM Reservoir Database)
/// SiO2 72.82, Al2O3 13.27, Na2O 3.55, K2O 4.30, CaO 1.14, total Fe as Fe2O3
/// 2.71 (Fe2O3 1.48 + FeO 1.11 x 1.1113), renormalised after dropping TiO2,
/// MnO, MgO, P2O5, H2O and CO2 (2.29 wt%). See docs/planet/W1_2.md.
pub(crate) const PUMICE_PPM: [(Substance, u64); 6] = [
    (Substance::SiO2, 744_630),
    (Substance::Al2O3, 135_694),
    (Substance::Na2O, 36_301),
    (Substance::K2O, 43_970),
    (Substance::CaO, 11_657),
    (Substance::Fe2O3, 27_748),
];

fn deposit_rules(kind: RegionKind) -> &'static [DepositRule] {
    match kind {
        RegionKind::SaltLakeBasin => &SALT_LAKE_DEPOSITS,
        RegionKind::CoalIronHills => &COAL_HILLS_DEPOSITS,
        RegionKind::CoastalPort => &COAST_DEPOSITS,
        RegionKind::VolcanicField => &VOLCANIC_DEPOSITS,
        RegionKind::AlluvialPlain => &PLAIN_DEPOSITS,
        RegionKind::AridPlateau => &ARID_DEPOSITS,
    }
}

impl RegionKind {
    /// Finite deposit minerals the kind's generation rule places, in deposit
    /// id order.
    pub fn deposit_minerals(self) -> Vec<Mineral> {
        deposit_rules(self).iter().map(|r| r.mineral).collect()
    }
    /// The volcanic field's generation rule places a hot spring (W1.2).
    pub fn has_hot_springs(self) -> bool {
        self == RegionKind::VolcanicField
    }
}

/// Hot-spring water (data/world/hot_spring.toml), provenance checked.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HotSpringData {
    classification: String,
    source: String,
    temperature_millikelvin: u32,
    discharge_liters_per_day: u64,
    mg_per_kg_water: BTreeMap<String, u64>,
}

/// Cited hot-spring analysis as neutral salts, mg per kg of solvent water,
/// with its temperature (mK) and provisional discharge (L/day).
pub fn hot_spring_water() -> Result<(BTreeMap<Substance, u32>, u32, u64), WorldError> {
    let data: HotSpringData = toml::from_str(include_str!("../../../data/world/hot_spring.toml"))
        .map_err(|e| WorldError::Invalid(e.to_string()))?;
    require(
        !data.classification.is_empty() && !data.source.is_empty(),
        "hot spring provenance",
    )?;
    require(
        (273_150..=373_150).contains(&data.temperature_millikelvin)
            && (1..=100_000_000).contains(&data.discharge_liters_per_day),
        "hot spring temperature / discharge",
    )?;
    let mut result = BTreeMap::new();
    for (formula, mg) in data.mg_per_kg_water {
        let substance = Substance::ALL
            .into_iter()
            .find(|s| s.formula() == formula && s.is_salt())
            .ok_or(WorldError::Invalid("hot spring salt".into()))?;
        require(mg > 0 && mg < 400_000, "hot spring concentration")?;
        result.insert(substance, mg as u32);
    }
    require(!result.is_empty(), "hot spring salts")?;
    Ok((
        result,
        data.temperature_millikelvin,
        data.discharge_liters_per_day,
    ))
}

/// Standard seawater (data/world/seawater.toml), mg per kg of solvent water.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Seawater {
    classification: String,
    reference_salinity_mg_per_kg_solution: u64,
    mg_per_kg_water: BTreeMap<String, u64>,
}

/// Standard seawater major salts as neutral salts, mg per kg of solvent water
/// (data/world/seawater.toml; Millero et al. 2008 reference composition).
pub fn seawater_mg_per_kg_water() -> Result<BTreeMap<Substance, u64>, WorldError> {
    let data: Seawater = toml::from_str(include_str!("../../../data/world/seawater.toml"))
        .map_err(|e| WorldError::Invalid(e.to_string()))?;
    require(
        !data.classification.is_empty() && data.reference_salinity_mg_per_kg_solution > 0,
        "seawater provenance",
    )?;
    let mut result = BTreeMap::new();
    for (formula, mg) in data.mg_per_kg_water {
        let substance = Substance::ALL
            .into_iter()
            .find(|s| s.formula() == formula && s.is_salt())
            .ok_or(WorldError::Invalid("seawater salt".into()))?;
        require(mg > 0 && mg < 400_000, "seawater concentration")?;
        result.insert(substance, mg);
    }
    require(result.len() == 5, "seawater major salts")?;
    Ok(result)
}

pub(crate) fn generate(seed: u64, config: &GenerationConfig) -> Result<RegionTruth, WorldError> {
    config.validate()?;
    if !config.kind.generation_implemented() {
        return Err(WorldError::Unsupported(config.kind.code()));
    }
    let coast = config.kind == RegionKind::CoastalPort;
    let mut rng = Random(seed);
    let center = Cell {
        x: config.side / 2 - (config.side - 1) / 40 + rng.below(9) as u32 * (config.side - 1) / 160,
        z: config.side / 2 - (config.side - 1) / 40 + rng.below(9) as u32 * (config.side - 1) / 160,
    };
    let plain = config.kind == RegionKind::AlluvialPlain;
    // A coast drains to its deepest sea-floor cell on the open southern edge;
    // a river plain to its floodplain lake just inside the southern outlet.
    let center = if coast {
        Cell {
            x: center.x,
            z: config.side - 1,
        }
    } else if plain {
        crate::landscape::plain_root(seed, config)
    } else {
        center
    };
    let mut terrain = Terrain {
        side: config.side,
        spacing_m: config.spacing_m,
        elevations_mm: std::sync::Arc::new(Vec::new()),
        geology: std::sync::Arc::new(Vec::new()),
        downstream: std::sync::Arc::new(Vec::new()),
        sea_level_mm: if coast { config.sea_level_mm } else { None },
        sorted_bed_mm: std::sync::Arc::new(Vec::new()),
        sorted_bed_q: std::sync::Arc::new(Vec::new()),
    };
    // 1. Fault ranges, piedmont fans, terraces and deterministic erosion.
    if coast {
        crate::landscape::sculpt_coast(&mut terrain, center, seed, config);
    } else if plain {
        crate::landscape::sculpt_plain(&mut terrain, center, seed, config);
    } else {
        crate::landscape::sculpt(&mut terrain, center, seed, config);
    }
    let floor = terrain
        .elevation_mm(center)
        .ok_or(WorldError::Missing("basin minimum"))?;
    let scale = (config.side - 1) / 160;
    let scale = scale.max(1);
    let sea = config.sea_level_mm.unwrap_or(0);
    // 3. Fictional lithology follows low depositional basin, east sedimentary
    // hills, southwest buried coal basin, and northern volcanic highlands.
    let mut geology_vec = Vec::with_capacity(terrain.elevations_mm.len());
    for cell in terrain.cells().collect::<Vec<_>>() {
        let height = terrain
            .elevation_mm(cell)
            .ok_or(WorldError::Missing("terrain cell"))?;
        let geology = if config.kind == RegionKind::CoalIronHills {
            coal_hills_geology(cell, height, floor, center, scale)
        } else if config.kind == RegionKind::VolcanicField {
            volcanic_geology(cell, height, floor, center, scale)
        } else if config.kind == RegionKind::AridPlateau {
            arid_geology(cell, height, floor, center, scale)
        } else if plain {
            crate::landscape::plain_geology(cell, height, seed, config)
        } else if coast {
            coast_geology(cell, height, sea, center, scale, config.side)
        } else if height < floor + 50_000 {
            Geology::Evaporite
        } else if height < floor + 110_000 {
            Geology::Alluvium
        } else if cell.z + 25 * scale < center.z {
            Geology::Volcanic
        } else if cell.x > center.x + 18 * scale
            && cell.z + 12 * scale > center.z
            && cell.z < center.z + 35 * scale
        {
            Geology::CarbonateHills
        } else if cell.x + 12 * scale < center.x && cell.z > center.z + 14 * scale {
            Geology::CoalBearingSediments
        } else {
            Geology::Sandstone
        };
        geology_vec.push(geology);
    }
    terrain.geology = std::sync::Arc::new(geology_vec);
    terrain.rebuild()?;
    let (initial_level, stock) = if coast {
        coast_sea(&terrain, sea)?
    } else if plain {
        // Full to the outlet sill; salts are set from the inflow in finish().
        let spill = terrain.spill_elevation_mm()?;
        let water = terrain.lake_geometry(WaterLiters(0))?.capacity;
        require(water.0 > 0, "floodplain lake below the outlet sill")?;
        (
            spill,
            WaterParcel {
                water,
                salts: MassInventory::default(),
            },
        )
    } else {
        basin_lake(&terrain, config, floor)?
    };
    let water = stock.water;
    let lake_area = terrain.lake_geometry(water)?.surface_area_m2;
    let catchment_area = u64::from(terrain.extent_m())
        .pow(2)
        .checked_sub(lake_area)
        .ok_or(WorldError::Overflow)?;
    if coast {
        // Annual sea budget: evaporation must exceed rain on the sea plus all
        // catchment runoff, so the ocean boundary is a pure inflow (see above).
        let sea_loss = u128::from(lake_area)
            * u128::from(config.annual_evaporation_mm - config.annual_precipitation_mm)
            * 1000;
        let runoff = u128::from(catchment_area)
            * u128::from(config.annual_precipitation_mm)
            * u128::from(config.runoff_per_mille);
        require(
            sea_loss > runoff,
            "coastal runoff exceeds sea evaporation deficit",
        )?;
    }
    let lake = Lake {
        id: LakeId(1),
        minimum: center,
        initial_stock: stock.clone(),
        stock,
        precipitation_remainder: 0,
        evaporation_remainder: 0,
    };
    finish(
        seed,
        config,
        rng,
        terrain,
        center,
        floor,
        initial_level,
        lake,
        catchment_area,
    )
}

/// M10 closed-basin lake: P * runoff * (region area - lake area) = (E - P) *
/// lake area, with inherited salts. Unchanged arithmetic from M10.1.
fn basin_lake(
    terrain: &Terrain,
    config: &GenerationConfig,
    floor: u32,
) -> Result<(u32, WaterParcel), WorldError> {
    // P * runoff * (region area - lake area) = (E - P) * lake area.
    // Pick the nearest discrete hypsometric area below the requested depth cap.
    let effective_rain =
        u64::from(config.annual_precipitation_mm) * u64::from(config.runoff_per_mille);
    let target_area = u64::from(terrain.extent_m()).pow(2) * effective_rain
        / (u64::from(config.annual_evaporation_mm - config.annual_precipitation_mm) * 1000
            + effective_rain)
            .max(1);
    let wet_cells = (target_area / u64::from(config.spacing_m).pow(2)).max(1) as usize;
    let shore = terrain.sorted_bed_mm[wet_cells.min(terrain.sorted_bed_mm.len() - 1)];
    let initial_level = (floor + config.initial_lake_depth_mm)
        .min(shore)
        .max(floor + 1);
    require(
        initial_level < terrain.spill_elevation_mm()?,
        "initial lake below basin rim",
    )?;
    let cell_area = u64::from(config.spacing_m).pow(2);
    let water = WaterLiters(
        terrain
            .elevations_mm
            .iter()
            .map(|&h| u64::from(initial_level.saturating_sub(h)) * cell_area)
            .sum(),
    );
    let geology_count = |g| terrain.geology.iter().filter(|&&v| v == g).count() as u64;
    let grid_count = terrain.geology.len() as u64;
    // Weathering source concentrations are scenario assumptions, not measured
    // solubilities. Evaporation concentrates the inherited closed-basin stock.
    let weathering = BTreeMap::from([
        (
            Substance::NaCl,
            20 + (geology_count(Geology::Evaporite)
                + geology_count(Geology::Sandstone)
                + geology_count(Geology::Granite))
                * 120
                / grid_count,
        ),
        (
            Substance::MgCl2,
            5 + geology_count(Geology::Volcanic) * 60 / grid_count,
        ),
        (
            Substance::CaCl2,
            5 + geology_count(Geology::CarbonateHills) * 100 / grid_count,
        ),
        (
            Substance::Na2SO4,
            5 + geology_count(Geology::Evaporite) * 100 / grid_count,
        ),
    ]);
    // Inherited salt inventory is referenced to the standard hydrological
    // footprint, independently of today's wetted area. Climate changes water
    // and concentration, without removing inherited salts during evaporation.
    let reference_cells =
        (u64::from(terrain.extent_m()).pow(2) * 2240 / 972240 / cell_area).max(1) as usize;
    let reference_level = terrain.sorted_bed_mm
        [reference_cells.min(terrain.sorted_bed_mm.len() - 1)]
    .min(floor + config.initial_lake_depth_mm)
    .max(floor + 1);
    let reference_water: u64 = terrain
        .elevations_mm
        .iter()
        .map(|&h| u64::from(reference_level.saturating_sub(h)) * cell_area)
        .sum();
    let concentration_factor =
        u64::from(config.annual_evaporation_mm) * 200 / u64::from(config.annual_precipitation_mm);
    let salts = MassInventory::new(
        weathering
            .iter()
            .map(|(&s, &mg)| {
                Ok((
                    s,
                    Grams(narrow(
                        u128::from(reference_water)
                            * u128::from(mg)
                            * u128::from(concentration_factor)
                            / 1000,
                    )?),
                ))
            })
            .collect::<Result<Vec<_>, WorldError>>()?,
    )?;
    let stock = WaterParcel { water, salts };
    stock.validate()?;
    Ok((initial_level, stock))
}

/// W1 coast: the region's part of the sea is full to the constant sea level,
/// with standard seawater composition (Millero et al. 2008, see seawater.toml).
fn coast_sea(terrain: &Terrain, sea: u32) -> Result<(u32, WaterParcel), WorldError> {
    let water = terrain.lake_geometry(WaterLiters(0))?.capacity;
    require(
        terrain.lake_geometry(water)?.surface_elevation_mm == sea,
        "sea filled to sea level",
    )?;
    // 1 L of solvent water = 1 kg in this hydrology model.
    let stock = crate::seawater(water)?;
    Ok((sea, stock))
}

#[allow(clippy::too_many_arguments)] // One generation pipeline; split only for the water body.
fn finish(
    seed: u64,
    config: &GenerationConfig,
    mut rng: Random,
    terrain: Terrain,
    center: Cell,
    floor: u32,
    initial_level: u32,
    mut lake: Lake,
    catchment_area: u64,
) -> Result<RegionTruth, WorldError> {
    let coast = config.kind == RegionKind::CoastalPort;
    let cell_area = u64::from(config.spacing_m).pow(2);
    // Partition the actual drainage tree by the last tributary cell before
    // the minimum. Boundary nodes have half/quarter quadrature area, so total
    // catchment area is exactly extent² minus the initial lake footprint.
    let mut outlets: Vec<_> = terrain
        .cells()
        .filter(|&c| terrain.downstream(c) == Some(center))
        .collect();
    outlets.sort_unstable();
    require(!outlets.is_empty(), "basin tributaries")?;
    let mut order: Vec<_> = terrain.cells().collect();
    order.sort_unstable_by_key(|&c| (terrain.elevation_mm(c), c));
    let mut branches = vec![usize::MAX; terrain.elevations_mm.len()];
    let mut areas_quarters = vec![0_u64; outlets.len()];
    let mut sources = outlets.clone();
    let mut host_counts = vec![[0_u64; 6]; outlets.len()];
    for cell in order {
        let Some(next) = terrain.downstream(cell) else {
            continue;
        };
        let branch = if next == center {
            outlets
                .iter()
                .position(|&c| c == cell)
                .ok_or(WorldError::Missing("tributary outlet"))?
        } else {
            *branches
                .get(
                    terrain
                        .index(next)
                        .ok_or(WorldError::Missing("drainage cell"))?,
                )
                .ok_or(WorldError::Missing("drainage branch"))?
        };
        require(branch < outlets.len(), "ordered drainage tree")?;
        let index = terrain
            .index(cell)
            .ok_or(WorldError::Missing("catchment cell"))?;
        branches[index] = branch;
        if terrain.elevation_mm(cell) >= Some(initial_level) {
            let x_weight = if cell.x == 0 || cell.x + 1 == terrain.side {
                1
            } else {
                2
            };
            let z_weight = if cell.z == 0 || cell.z + 1 == terrain.side {
                1
            } else {
                2
            };
            let weight = cell_area * x_weight * z_weight;
            areas_quarters[branch] += weight;
            host_counts[branch][geology_index(
                terrain
                    .geology_at(cell)
                    .ok_or(WorldError::Missing("catchment geology"))?,
            )] += weight;
        }
        if terrain.elevation_mm(cell) > terrain.elevation_mm(sources[branch]) {
            sources[branch] = cell;
        }
    }
    let mut areas: Vec<_> = areas_quarters.iter().map(|a| a / 4).collect();
    let deficit = catchment_area
        .checked_sub(areas.iter().sum())
        .ok_or(WorldError::Invalid("catchment quadrature".into()))?;
    require(deficit <= areas.len() as u64, "catchment area rounding")?;
    for area in areas.iter_mut().take(deficit as usize) {
        *area += 1;
    }
    let mut rivers = Vec::new();
    for (i, source) in sources.into_iter().enumerate() {
        let mut path = vec![source];
        let mut cursor = source;
        while let Some(next) = terrain.downstream(cursor) {
            path.push(next);
            cursor = next;
        }
        require(cursor == center, "river must reach salt lake")?;
        rivers.push(River {
            id: i as u32 + 1,
            path,
            destination: lake.id,
            catchment_outlet: outlets[i],
            catchment_area_m2: areas[i],
            runoff_per_mille: config.runoff_per_mille,
            weathering_mg_per_liter: weathering_composition(&host_counts[i]),
            last_daily_flow: WaterParcel::default(),
            runoff_remainder: 0,
            solute_remainders: BTreeMap::new(),
        });
    }
    // Additional channel heads selected from the post-erosion drainage tree.
    // They share the terminal branch's hydrological budget (zero extra area),
    // avoiding duplicate runoff when several paths merge into a single trunk.
    let mut accumulation = vec![1_u64; terrain.elevations_mm.len()];
    let mut descending: Vec<_> = terrain.cells().collect();
    descending.sort_unstable_by_key(|&c| std::cmp::Reverse((terrain.elevation_mm(c), c)));
    for &cell in &descending {
        if let Some(next) = terrain.downstream(cell) {
            accumulation[terrain.index(next).unwrap()] +=
                accumulation[terrain.index(cell).unwrap()];
        }
    }
    let mut covered: std::collections::BTreeSet<_> =
        rivers.iter().flat_map(|r| r.path.iter().copied()).collect();
    let threshold = (1_500_000 / cell_area).max(4);
    let mut heads: Vec<_> = descending
        .into_iter()
        .filter(|&cell| accumulation[terrain.index(cell).unwrap()] >= threshold)
        .collect();
    heads.sort_unstable_by_key(|&cell| std::cmp::Reverse((terrain.elevation_mm(cell), cell)));
    for source in heads {
        if covered.contains(&source) {
            continue;
        }
        let mut path = vec![source];
        let mut cursor = source;
        let mut fresh = 0;
        while let Some(next) = terrain.downstream(cursor) {
            if !covered.contains(&cursor) {
                fresh += 1;
            }
            path.push(next);
            cursor = next;
        }
        if fresh * config.spacing_m < 1800 {
            continue;
        }
        let outlet = path[path.len() - 2];
        covered.extend(path.iter().copied());
        rivers.push(River {
            id: rivers.len() as u32 + 1,
            path,
            destination: lake.id,
            catchment_outlet: outlet,
            catchment_area_m2: 0,
            runoff_per_mille: config.runoff_per_mille,
            weathering_mg_per_liter: weathering_composition(&[0; 6]),
            last_daily_flow: WaterParcel::default(),
            runoff_remainder: 0,
            solute_remainders: BTreeMap::new(),
        });
        if rivers.len() >= 40 {
            break;
        }
    }
    // W1.2 volcanic field: one hot spring with its own spring-brook channel.
    let springs = if config.kind.has_hot_springs() {
        let spring = place_hot_spring(
            config,
            &terrain,
            initial_level,
            &branches,
            &areas,
            &covered,
            &mut rivers,
            lake.id,
        )?;
        covered.extend(rivers.last().into_iter().flat_map(|r| r.path.clone()));
        vec![spring]
    } else {
        Vec::new()
    };
    // W1.2 alluvial plain: the full floodplain lake holds the steady-state
    // flow-through concentration of its inflow (see open_lake_salts).
    if config.kind.has_open_outlet() {
        let salts = open_lake_salts(config, &terrain, &lake, &rivers)?;
        lake.stock.salts = salts;
        lake.stock.validate()?;
        lake.initial_stock = lake.stock.clone();
    }
    // 4. Resources are pre-existing finite stocks, not spawned by surveying.
    let rules = deposit_rules(config.kind);
    let mut deposits = Vec::new();
    // FIX6: (index in `deposits`, drawn target, placement) of the rules that may
    // move once every deposit and river is in place.
    let mut movable = Vec::new();
    let mut own = Random(seed ^ 0x4D45_5433_4C45_4144);
    for (i, rule) in rules.iter().enumerate() {
        let rng = if rule.own_stream { &mut own } else { &mut rng };
        let mineral = rule.mineral;
        let host = mineral.host_geology();
        // M10 kept every host cell; new kinds additionally require dry land
        // well above the water surface (no submerged or shoreline deposits).
        let candidates: Vec<_> = terrain
            .cells()
            .filter(|&c| terrain.geology_at(c) == Some(host))
            .filter(|&c| {
                config.kind.is_salt_lake_basin()
                    || terrain
                        .elevation_mm(c)
                        .is_some_and(|h| h > initial_level + 10_000)
            })
            .filter(|c| !rule.on_channel || covered.contains(c))
            .collect();
        require(!candidates.is_empty(), "missing mineral host")?;
        let reference = rule.reference;
        let target = Position {
            x_m: ((reference.0 + rng.below(2001) as u32) as u64 * u64::from(terrain.extent_m())
                / 40000) as u32,
            z_m: ((reference.1 + rng.below(2001) as u32) as u64 * u64::from(terrain.extent_m())
                / 40000) as u32,
        };
        let cell = *candidates
            .iter()
            .min_by_key(|&&cell| {
                let p = terrain.position(cell).unwrap();
                u64::from(p.x_m.abs_diff(target.x_m)).pow(2)
                    + u64::from(p.z_m.abs_diff(target.z_m)).pow(2)
            })
            .unwrap();
        let mass = rule.mass_min_g + rng.below(rule.mass_span_g + 1);
        let ppm = rule.grade_min_ppm + rng.below(rule.grade_span_ppm + 1);
        let stock = if !rule.principal_parts.is_empty() {
            // NUC1d: the principal in fixed parts; the first takes the rest.
            let principal = mass * ppm / 1_000_000;
            let mut parts: Vec<_> = rule
                .principal_parts
                .iter()
                .map(|&(s, p)| (s, Grams(principal * p / 1_000_000)))
                .collect();
            let assigned: u64 = parts.iter().map(|p| p.1.0).sum();
            parts[0].1.0 += principal - assigned;
            let rest = mass - principal;
            if rule.gangue_parts.is_empty() {
                parts.push((rule.gangue, Grams(rest)));
            } else {
                // ELEC4d: the rest in fixed parts; the first takes the remainder.
                let mut others: Vec<_> = rule
                    .gangue_parts
                    .iter()
                    .map(|&(s, p)| (s, Grams(rest * p / 1_000_000)))
                    .collect();
                let assigned: u64 = others.iter().map(|p| p.1.0).sum();
                others[0].1.0 += rest - assigned;
                parts.extend(others);
            }
            MassInventory::new(parts)?
        } else if mineral == Mineral::Pumice {
            // Fixed oxide composition; the floor remainder goes to SiO2.
            let mut parts: Vec<_> = PUMICE_PPM
                .iter()
                .map(|&(s, p)| (s, Grams(mass * p / 1_000_000)))
                .collect();
            let assigned: u64 = parts.iter().map(|p| p.1.0).sum();
            parts[0].1.0 += mass - assigned;
            MassInventory::new(parts)?
        } else if let Some((trace, trace_ppm)) = rule.trace {
            // MET3a-2: the principal and its trace; the gangue keeps the rest.
            let principal = mass * ppm / 1_000_000;
            let traced = principal * trace_ppm / 1_000_000;
            // MET2b-2: companions of the gangue, fixed shares of the mass.
            let companions: Vec<_> = rule
                .companions
                .iter()
                .map(|&(s, p)| (s, mass * p / 1_000_000))
                .collect();
            let companion_total: u64 = companions.iter().map(|c| c.1).sum();
            require(
                principal + traced + companion_total <= mass,
                "deposit companions exceed the mass",
            )?;
            let mut parts = vec![
                (mineral.principal_component(), Grams(principal)),
                (trace, Grams(traced)),
                (
                    rule.gangue,
                    Grams(mass - principal - traced - companion_total),
                ),
            ];
            parts.extend(companions.into_iter().map(|(s, g)| (s, Grams(g))));
            MassInventory::new(parts)?
        } else if !rule.companions.is_empty() {
            // ADV1f: companions without a trace; the gangue keeps the rest.
            let principal = mass * ppm / 1_000_000;
            let companions: Vec<_> = rule
                .companions
                .iter()
                .map(|&(s, p)| (s, mass * p / 1_000_000))
                .collect();
            let companion_total: u64 = companions.iter().map(|c| c.1).sum();
            require(
                principal + companion_total <= mass,
                "deposit companions exceed the mass",
            )?;
            let mut parts = vec![
                (mineral.principal_component(), Grams(principal)),
                (rule.gangue, Grams(mass - principal - companion_total)),
            ];
            parts.extend(companions.into_iter().map(|(s, g)| (s, Grams(g))));
            MassInventory::new(parts)?
        } else {
            let principal = mass * ppm / 1_000_000;
            let gangue = mass - principal;
            if rule.clay_ppm_of_gangue > 0 {
                // The floor remainder stays in the quartz; no random draw.
                let clay = gangue * rule.clay_ppm_of_gangue / 1_000_000;
                MassInventory::new([
                    (mineral.principal_component(), Grams(principal)),
                    (rule.gangue, Grams(gangue - clay)),
                    (Substance::Kaolinite, Grams(clay)),
                ])?
            } else {
                MassInventory::new([
                    (mineral.principal_component(), Grams(principal)),
                    (rule.gangue, Grams(gangue)),
                ])?
            }
        };
        if rule.placement != Placement::Snapped {
            movable.push((i, target, rule.placement));
        }
        deposits.push(Deposit {
            id: DepositId(i as u64 + 1),
            position: terrain
                .position(cell)
                .ok_or(WorldError::Missing("deposit position"))?,
            mineral,
            initial_stock: stock.clone(),
            stock,
            depth_mm: rule.depth_mm,
            model_uncertainty_ppm: 100_000 + rng.below(200_001) as u32,
            overburden_mm: rule.depth_mm,
            hardness_mpa: rule.hardness_mpa,
            surface_radius_m: crate::model::default_surface_radius_m(),
        });
    }
    // A port town sits on a river terrace close to the bay head, a few metres
    // above the sea; inland basins keep the M10.1 southern lowland rule.
    let (low, high, target) = if coast {
        (
            initial_level + 4_000,
            initial_level + 60_000,
            ((config.side - 1) * 175 / 320, (config.side - 1) * 180 / 320),
        )
    } else if config.kind.has_open_outlet() {
        // The river-plain city spreads along the trunk river mid-plain.
        (
            initial_level + 5_000,
            initial_level + 80_000,
            (
                crate::landscape::plain_axis_cell(seed, config, (config.side - 1) * 9 / 16),
                (config.side - 1) * 9 / 16,
            ),
        )
    } else {
        (
            initial_level + 20_000,
            floor + 230_000,
            ((config.side - 1) / 2, (config.side - 1) * 3 / 4),
        )
    };
    let city_river = terrain
        .cells()
        .filter(|&cell| accumulation[terrain.index(cell).unwrap()] >= (500_000 / cell_area).max(4))
        .filter(|&cell| {
            terrain
                .elevation_mm(cell)
                .is_some_and(|h| h > low && h < high)
        })
        .min_by_key(|cell| {
            let (target_x, target_z) = target;
            (
                cell.x.abs_diff(target_x).pow(2) + cell.z.abs_diff(target_z).pow(2),
                *cell,
            )
        })
        .ok_or(WorldError::Missing("city river"))?;
    // The urban centre can be inland from its riverfront (the settlement is
    // spatially aggregated). Keep the quarter-region trade anchor only when a
    // real drainage channel is within 1.5 km and the centre is dry lowland.
    let anchor = Cell {
        x: target.0,
        z: target.1,
    };
    let near_channel = u64::from(anchor.x.abs_diff(city_river.x)).pow(2)
        + u64::from(anchor.z.abs_diff(city_river.z)).pow(2);
    let city_cell = if near_channel * u64::from(config.spacing_m).pow(2) <= 1500 * 1500
        && terrain
            .elevation_mm(anchor)
            .is_some_and(|h| h > low && h < high)
    {
        anchor
    } else {
        city_river
    };
    if !covered.contains(&city_river) {
        let mut path = vec![city_river];
        let mut cursor = city_river;
        while let Some(next) = terrain.downstream(cursor) {
            path.push(next);
            cursor = next;
        }
        rivers.push(River {
            id: rivers.len() as u32 + 1,
            catchment_outlet: path[path.len() - 2],
            path,
            destination: lake.id,
            catchment_area_m2: 0,
            runoff_per_mille: config.runoff_per_mille,
            weathering_mg_per_liter: weathering_composition(&[0; 6]),
            last_daily_flow: WaterParcel::default(),
            runoff_remainder: 0,
            solute_remainders: BTreeMap::new(),
        });
    }
    place_clear(
        config,
        &terrain,
        initial_level,
        &rivers,
        &mut deposits,
        &movable,
    )?;
    let city_position = terrain
        .position(city_cell)
        .ok_or(WorldError::Missing("city position"))?;
    let population = match config.population {
        Some(population) => population,
        None => 15_000 + rng.below(35_001),
    };
    let city = City {
        id: 1,
        position: city_position,
        population,
        demand_grams_per_day: BTreeMap::from([
            (Substance::NaCl, Grams(population * 20)),
            (Substance::CaCO3, Grams(population * 100)),
        ]),
    };
    Ok(RegionTruth {
        kind: config.kind,
        seed,
        day: 0,
        terrain,
        climate: Climate {
            mean_temperature_millikelvin: config.mean_temperature_millikelvin,
            annual_precipitation_mm: config.annual_precipitation_mm,
            annual_evaporation_mm: config.annual_evaporation_mm,
            seasonal_temperature_amplitude_millikelvin: config
                .seasonal_temperature_amplitude_millikelvin,
        },
        lakes: vec![lake],
        rivers,
        deposits,
        springs,
        cities: vec![city],
        // The founding salt-lake region hosts the central laboratory (M10).
        // Regions of other kinds start without a player site: the planet layer
        // places a base when the player establishes one (W1).
        sites: if config.kind.is_salt_lake_basin() {
            vec![Site {
                id: SiteId(1),
                position: city_position,
                kind: SiteKind::CentralLaboratory,
                facility_ids: Vec::new(),
            }]
        } else {
            Vec::new()
        },
        facilities: Vec::new(),
        ledger: BoundaryLedger::default(),
        forest_cuts: BTreeMap::new(),
    })
}

/// FIX6 / FIX6b: settles the movable deposits in deposit order (`movable`
/// holds the index, the drawn target and the placement of each). Each one is
/// compared only with the deposits that never move and the movable ones already
/// settled, so of two deposits on one cell the earlier keeps it. No random
/// draw.
fn place_clear(
    config: &GenerationConfig,
    terrain: &Terrain,
    initial_level: u32,
    rivers: &[River],
    deposits: &mut [Deposit],
    movable: &[(usize, Position, Placement)],
) -> Result<(), WorldError> {
    let distance2 = |a: Position, b: Position| {
        u64::from(a.x_m.abs_diff(b.x_m)).pow(2) + u64::from(a.z_m.abs_diff(b.z_m)).pow(2)
    };
    let channels: std::collections::BTreeSet<_> =
        rivers.iter().flat_map(|r| r.path.iter().copied()).collect();
    // FIX9: a `ClearIfOnChannel` deposit counts as placed from the start, as the
    // unmoved ones did before it was movable.
    let mut settled: Vec<bool> = (0..deposits.len())
        .map(|i| {
            movable
                .iter()
                .all(|m| m.0 != i || m.2 == Placement::ClearIfOnChannel)
        })
        .collect();
    for &(index, target, placement) in movable {
        let current = deposits[index].position;
        let radius = deposits[index].surface_radius_m;
        let on_channel = terrain
            .cell_at(current)
            .is_some_and(|c| channels.contains(&c));
        let hidden = on_channel
            || (placement != Placement::ClearIfOnChannel
                && deposits.iter().zip(&settled).any(|(other, &placed)| {
                    placed
                        && distance2(current, other.position)
                            <= u64::from(radius + other.surface_radius_m).pow(2)
                }));
        if placement == Placement::Apart || hidden {
            // Not compared with its own old cell.
            settled[index] = false;
            let host = deposits[index].mineral.host_geology();
            deposits[index].position = terrain
                .cells()
                .filter(|&c| terrain.geology_at(c) == Some(host))
                .filter(|&c| {
                    config.kind.is_salt_lake_basin()
                        || terrain
                            .elevation_mm(c)
                            .is_some_and(|h| h > initial_level + 10_000)
                })
                .filter(|c| !channels.contains(c))
                .filter_map(|c| terrain.position(c))
                .filter(|&p| {
                    deposits.iter().zip(&settled).all(|(other, &placed)| {
                        !placed || distance2(p, other.position) >= DEPOSIT_SPACING_M.pow(2)
                    })
                })
                .min_by_key(|&p| distance2(p, target))
                .ok_or(WorldError::Missing(
                    "mineral host apart from other deposits",
                ))?;
        }
        settled[index] = true;
    }
    Ok(())
}

/// W1 coal-and-iron hills (fictional lithology): a small evaporitic lake floor,
/// alluvial valley floors, eastern carbonate hills, northern red sandstone
/// uplands (hematite ironstone host) and broad coal measures elsewhere.
fn coal_hills_geology(cell: Cell, height: u32, floor: u32, center: Cell, scale: u32) -> Geology {
    if height < floor + 25_000 {
        Geology::Evaporite
    } else if height < floor + 80_000 {
        Geology::Alluvium
    } else if cell.x > center.x + 18 * scale
        && cell.z + 12 * scale > center.z
        && cell.z < center.z + 35 * scale
    {
        Geology::CarbonateHills
    } else if cell.z + 25 * scale < center.z {
        Geology::Sandstone
    } else {
        Geology::CoalBearingSediments
    }
}

/// W1 coastal port (fictional lithology) in 125 m reference units: marine
/// sediment below sea level and a low coastal plain, an eastern limestone
/// plateau ending in sea cliffs, inland western coal measures, sandstone hills.
fn coast_geology(
    cell: Cell,
    height: u32,
    sea: u32,
    _center: Cell,
    _scale: u32,
    side: u32,
) -> Geology {
    let x = cell.x * 320 / (side - 1);
    let z = cell.z * 320 / (side - 1);
    if height < sea + 20_000 {
        Geology::Alluvium
    } else if x > 220 && z > 120 {
        Geology::CarbonateHills
    } else if x < 125 && z > 40 && z < 160 {
        Geology::CoalBearingSediments
    } else if in_granite_massif(x, z) {
        Geology::Granite
    } else {
        Geology::Sandstone
    }
}

/// GEO1 (provisional): the granite massif of the coast's north-western hinterland, an ellipse of
/// 38 x 18 reference units (about 4.75 x 2.25 km) centred on x 12.75 km, z 24.6 km of the 40 km
/// region. The tin lode of MET5 lay at x 9.5-15.75 km, z 23.5-25.5 km for planet seeds 0-299
/// (it is pulled to the sandstone nearest its drawn target, at the edge of the coastal plain), so
/// the massif covers the whole of that and the lode keeps its position. The sandstone around it
/// stands for the altered country rock of the contact zone [simplification: no separate rock].
/// `x` and `z` are in the 320-unit reference grid of `coast_geology`.
fn in_granite_massif(x: u32, z: u32) -> bool {
    let dx = i64::from(x) - 102;
    let dz = i64::from(z) - 197;
    dx * dx * 18 * 18 + dz * dz * 38 * 38 <= 38 * 38 * 18 * 18
}

/// W1.2 volcanic field (fictional lithology): lake-floor and fan sediments in
/// the caldera floor, a southern sandstone basement window, volcanic rocks
/// (lavas, tuffs, pumice) elsewhere.
fn volcanic_geology(cell: Cell, height: u32, floor: u32, center: Cell, scale: u32) -> Geology {
    if height < floor + 80_000 {
        Geology::Alluvium
    } else if cell.z > center.z + 30 * scale && cell.x + 30 * scale > center.x {
        Geology::Sandstone
    } else {
        Geology::Volcanic
    }
}

/// W1.2 arid plateau (fictional lithology): a broad salt flat (evaporite) on
/// the basin floor, a narrow alluvial apron, northern volcanic highlands and
/// sandstone elsewhere.
fn arid_geology(cell: Cell, height: u32, floor: u32, center: Cell, scale: u32) -> Geology {
    if height < floor + 95_000 {
        Geology::Evaporite
    } else if height < floor + 125_000 {
        Geology::Alluvium
    } else if cell.z + 40 * scale < center.z {
        Geology::Volcanic
    } else {
        Geology::Sandstone
    }
}

/// W1.2 hot spring: nearest suitable volcanic cell to a fixed reference point,
/// off every mapped channel, on a branch whose runoff carries at least twice
/// the spring discharge (the spring is groundwater of that runoff). Its
/// brook becomes a zero-area channel; its solute flux enters the branch's
/// weathering composition (integer mg/L, floor).
#[allow(clippy::too_many_arguments)] // One step of the generation pipeline.
fn place_hot_spring(
    config: &GenerationConfig,
    terrain: &Terrain,
    level: u32,
    branches: &[usize],
    areas: &[u64],
    covered: &std::collections::BTreeSet<Cell>,
    rivers: &mut Vec<River>,
    lake: LakeId,
) -> Result<HotSpring, WorldError> {
    let (water, temperature, discharge) = hot_spring_water()?;
    let daily_runoff = |area: u64| {
        u128::from(area)
            * u128::from(config.annual_precipitation_mm)
            * u128::from(config.runoff_per_mille)
            / 365_000
    };
    let target = Position {
        x_m: (22000_u64 * u64::from(terrain.extent_m()) / 40000) as u32,
        z_m: (15000_u64 * u64::from(terrain.extent_m()) / 40000) as u32,
    };
    let cell = terrain
        .cells()
        .filter(|&c| terrain.geology_at(c) == Some(Geology::Volcanic))
        .filter(|&c| terrain.elevation_mm(c).is_some_and(|h| h > level + 10_000))
        .filter(|c| !covered.contains(c))
        .filter(|&c| {
            terrain.index(c).is_some_and(|i| {
                branches
                    .get(i)
                    .and_then(|&b| areas.get(b))
                    .is_some_and(|&a| daily_runoff(a) >= 2 * u128::from(discharge))
            })
        })
        .min_by_key(|&c| {
            let p = terrain.position(c).unwrap();
            (
                u64::from(p.x_m.abs_diff(target.x_m)).pow(2)
                    + u64::from(p.z_m.abs_diff(target.z_m)).pow(2),
                c,
            )
        })
        .ok_or(WorldError::Missing("hot spring site"))?;
    let branch = branches[terrain
        .index(cell)
        .ok_or(WorldError::Missing("spring cell"))?];
    let runoff = daily_runoff(areas[branch]);
    let budget = rivers
        .get_mut(branch)
        .ok_or(WorldError::Missing("spring branch river"))?;
    for (&s, &mg) in &water {
        let extra = narrow(u128::from(discharge) * u128::from(mg) / runoff)?;
        let entry = budget.weathering_mg_per_liter.entry(s).or_insert(0);
        *entry = u32::try_from(u64::from(*entry) + extra).map_err(|_| WorldError::Overflow)?;
    }
    let mut path = vec![cell];
    let mut cursor = cell;
    while let Some(next) = terrain.downstream(cursor) {
        path.push(next);
        cursor = next;
    }
    let id = rivers.len() as u32 + 1;
    rivers.push(River {
        id,
        catchment_outlet: path[path.len() - 2],
        path,
        destination: lake,
        catchment_area_m2: 0,
        runoff_per_mille: config.runoff_per_mille,
        weathering_mg_per_liter: water.clone(),
        last_daily_flow: WaterParcel::default(),
        runoff_remainder: 0,
        solute_remainders: BTreeMap::new(),
    });
    Ok(HotSpring {
        id: 1,
        position: terrain
            .position(cell)
            .ok_or(WorldError::Missing("spring position"))?,
        river: id,
        discharge_liters_per_day: discharge,
        temperature_millikelvin: temperature,
        mg_per_liter: water,
    })
}

/// W1.2 open basin. Annual inflow Q_in = catchment runoff + rain on the lake;
/// outflow Q_out = Q_in - evaporation from the lake (must be positive: the lake
/// overflows every year). A fully mixed flow-through lake at steady state holds
/// C = (sum of runoff x weathering) / Q_out. Also guards the environment
/// model's integer proportional overflow split (lake mass x daily outflow).
fn open_lake_salts(
    config: &GenerationConfig,
    terrain: &Terrain,
    lake: &Lake,
    rivers: &[River],
) -> Result<MassInventory, WorldError> {
    let area = u128::from(terrain.lake_geometry(lake.stock.water)?.surface_area_m2);
    let p = u128::from(config.annual_precipitation_mm);
    let e = u128::from(config.annual_evaporation_mm);
    let mut runoff = 0_u128; // L/year
    let mut solutes: BTreeMap<Substance, u128> = BTreeMap::new(); // mg/year
    for river in rivers.iter().filter(|r| r.catchment_area_m2 > 0) {
        let q = u128::from(river.catchment_area_m2) * p * u128::from(river.runoff_per_mille) / 1000;
        runoff += q;
        for (&s, &mg) in &river.weathering_mg_per_liter {
            *solutes.entry(s).or_default() += q * u128::from(mg);
        }
    }
    let inflow = runoff + area * p;
    let outflow = inflow
        .checked_sub(area * e)
        .filter(|q| *q * 2 > inflow)
        .ok_or(WorldError::Invalid(
            "open basin: runoff does not overflow the lake".into(),
        ))?;
    let water = u128::from(lake.stock.water.0);
    let daily_ug = inflow / 365 * 1_000_000_000;
    require(
        (water * 1_000_000_000 + 2 * daily_ug)
            .checked_mul(2 * daily_ug)
            .and_then(|v| v.checked_mul(8))
            .is_some(),
        "floodplain lake too large for its daily throughflow",
    )?;
    MassInventory::new(
        solutes
            .into_iter()
            .map(|(s, mg)| Ok((s, Grams(narrow(water * mg / outflow / 1000)?))))
            .collect::<Result<Vec<_>, WorldError>>()?,
    )
}

fn geology_index(geology: Geology) -> usize {
    match geology {
        Geology::Evaporite => 0,
        Geology::Alluvium => 1,
        Geology::CarbonateHills => 2,
        Geology::CoalBearingSediments => 3,
        // GEO1 [simplification]: granite weathers like sandstone in the river chemistry until
        // the feldspars and micas have their own ledger rows (GEO1d).
        Geology::Sandstone | Geology::Granite => 4,
        Geology::Volcanic => 5,
    }
}

fn weathering_composition(counts: &[u64; 6]) -> BTreeMap<Substance, u32> {
    let total = counts.iter().sum::<u64>().max(1);
    BTreeMap::from([
        (
            Substance::NaCl,
            (20 + (counts[0] + counts[4]) * 120 / total) as u32,
        ),
        (Substance::MgCl2, (5 + counts[5] * 60 / total) as u32),
        (Substance::CaCl2, (5 + counts[2] * 100 / total) as u32),
        (Substance::Na2SO4, (5 + counts[0] * 100 / total) as u32),
    ])
}
