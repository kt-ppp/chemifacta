//! MINE1 (docs/design/mines.md, docs/economy/MINE1.md): mines at surveyed
//! deposits. A mine digs a set mass of ore a day from its deposit (the
//! deposit's remaining stock goes down), separates the ore's principal
//! component completely at the mine (a simplification: no leaching,
//! crystallizing or roasting is modelled) and hauls it over the region's
//! freight network to the regional warehouse (the depot at the city). The
//! rest of the ore is the mine's residue, returned to the land at the mine
//! and paid as solid waste. Mines follow the OPS1 rules: upkeep every day,
//! wages while working or reassembling, pause, resume after the crew is
//! reassembled. The values are in data/economy/mines.toml (with sources).
use super::{
    Chemical, LedgerCategory, Material, NodeId, OperationSettings, Phase, Position, RegionalError,
    RegionalIndustry, Result, Stock, bundled_costs, charge_value, ensure, error, mass, merge,
    subtract, world_stock,
};
use chemifacta_industry::Origin;
use chemifacta_logistics::{FreightRequest, Grams as FreightGrams, RouteMetric};
use chemifacta_world::{DepositId, Grams, Mineral, Property, Region, SurveyTarget};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Mine ids live apart from factory (world facility) ids: environmental
/// releases are keyed by id.
pub const MINE_ID_BASE: u64 = 2_000_000_000;
/// Standard gravity, m/s².
const GRAVITY: f64 = 9.806_65;
/// Heat to raise boiler feed water at 298.15 K to saturated steam at
/// 373.15 K, J/kg (steam tables: h_g(100 °C) 2,675.6 kJ/kg − h_f(25 °C)
/// 104.8 kJ/kg; the same basis as PROC1's boiler).
const STEAM_HEAT_J_PER_KG: f64 = 2_570_800.0;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MineSettings {
    pub schema_version: u32,
    pub classification: String,
    pub source: String,
    pub limitations: String,
    pub working_days_per_year: u64,
    pub max_ore_grams_per_day: u64,
    pub upkeep_per_mille_per_year: u64,
    pub labour: MineLabour,
    pub construction: MineConstruction,
    pub power: MinePower,
    /// CER1d: the sand pit's washing.
    pub washing: MineWashing,
}
/// CER1d (coordinator's answer to question 2, case A): a river-sand pit
/// always washes its sand [simplification: no choice; the water is not
/// counted]. Shares of the dug sand [provisional].
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MineWashing {
    /// Share of the clay fines (kaolinite) washed out.
    pub sand_kaolinite_removed: f64,
    /// Share of the quartz kept (the rest leaves with the fines).
    pub sand_quartz_recovery: f64,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MineLabour {
    pub underground_coal_t_per_person_day: f64,
    pub underground_other_t_per_person_day: f64,
    pub quarry_limestone_t_per_person_day: f64,
    pub quarry_caliche_t_per_person_day: f64,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MineConstruction {
    pub shaft_pair_silver_per_m: u64,
    pub plant_silver_per_t_per_day: u64,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MinePower {
    pub water_t_per_t_ore: f64,
    pub pump_efficiency: f64,
    pub winding_efficiency: f64,
}
impl MineSettings {
    pub fn from_toml(text: &str) -> Result<Self> {
        let settings: Self = toml::from_str(text).map_err(error)?;
        settings.validate()?;
        Ok(settings)
    }
    pub fn bundled() -> Result<&'static Self> {
        static SETTINGS: std::sync::OnceLock<MineSettings> = std::sync::OnceLock::new();
        if let Some(settings) = SETTINGS.get() {
            return Ok(settings);
        }
        let settings = Self::from_toml(include_str!("../../../../data/economy/mines.toml"))?;
        let _ = SETTINGS.set(settings);
        Ok(SETTINGS.get().expect("initialized mine settings"))
    }
    pub fn validate(&self) -> Result<()> {
        let positive = |x: f64| x.is_finite() && x > 0.0;
        let fraction = |x: f64| positive(x) && x <= 1.0;
        let l = &self.labour;
        let p = &self.power;
        let w = &self.washing;
        ensure(
            (0.0..=1.0).contains(&w.sand_kaolinite_removed)
                && w.sand_quartz_recovery > 0.0
                && w.sand_quartz_recovery <= 1.0,
            "invalid mine washing settings",
        )?;
        ensure(
            self.schema_version == 1
                && self.classification == "historical_back_calculation"
                && !self.source.trim().is_empty()
                && !self.limitations.trim().is_empty(),
            "invalid mine settings provenance/schema",
        )?;
        ensure(
            (1..=366).contains(&self.working_days_per_year)
                && (1..=10_000_000_000).contains(&self.max_ore_grams_per_day)
                && self.upkeep_per_mille_per_year <= 1000
                && [
                    l.underground_coal_t_per_person_day,
                    l.underground_other_t_per_person_day,
                    l.quarry_limestone_t_per_person_day,
                    l.quarry_caliche_t_per_person_day,
                ]
                .into_iter()
                .all(positive)
                && p.water_t_per_t_ore.is_finite()
                && p.water_t_per_t_ore >= 0.0
                && fraction(p.pump_efficiency)
                && fraction(p.winding_efficiency),
            "invalid mine settings",
        )
    }
    /// Tonnes of ore one person digs a day.
    pub fn t_per_person_day(&self, mineral: Mineral) -> f64 {
        let l = &self.labour;
        match (mining_method(mineral), mineral) {
            (Some(MiningMethod::Underground), Mineral::Coal) => l.underground_coal_t_per_person_day,
            (Some(MiningMethod::Underground), _) => l.underground_other_t_per_person_day,
            (_, Mineral::Nitratine) => l.quarry_caliche_t_per_person_day,
            _ => l.quarry_limestone_t_per_person_day,
        }
    }
    /// The crew of a mine digging `ore_grams_per_day`: whole persons, at
    /// least one.
    pub fn crew(&self, mineral: Mineral, ore_grams_per_day: u64) -> Result<u64> {
        self.crew_with_explosive(
            mineral,
            ore_grams_per_day,
            super::works::explosives::ExplosiveChoice::None,
        )
    }
    /// ACID2e: crew with optional blasting explosive multiplier.
    pub fn crew_with_explosive(
        &self,
        mineral: Mineral,
        ore_grams_per_day: u64,
        explosive: super::works::explosives::ExplosiveChoice,
    ) -> Result<u64> {
        let tonnes = ore_grams_per_day as f64 / 1e6;
        let mult = if explosive.is_none() {
            1.0
        } else {
            super::works::explosives::ExplosivesSettings::bundled()?
                .productivity_multiplier(explosive, mineral)
        };
        let rate = self.t_per_person_day(mineral) * mult;
        let crew = (tonnes / rate).ceil().max(1.0);
        ensure(crew.is_finite() && crew < 1e12, "mine crew overflow")?;
        Ok(crew as u64)
    }
    /// ACID2e: maximum ore rate with optional blasting explosive multiplier.
    pub fn max_ore_grams_with_explosive(
        &self,
        mineral: Mineral,
        explosive: super::works::explosives::ExplosiveChoice,
    ) -> Result<u64> {
        if explosive.is_none() {
            return Ok(self.max_ore_grams_per_day);
        }
        let mult = super::works::explosives::ExplosivesSettings::bundled()?
            .productivity_multiplier(explosive, mineral);
        Ok((self.max_ore_grams_per_day as f64 * mult).round() as u64)
    }
    /// Construction cost: the surface plant per tonne of ore a day, and for
    /// an underground mine a pair of shafts down to the deposit.
    pub fn construction_silver(
        &self,
        method: MiningMethod,
        depth_mm: u32,
        ore_grams_per_day: u64,
    ) -> Result<u64> {
        let c = &self.construction;
        let plant =
            u128::from(ore_grams_per_day) * u128::from(c.plant_silver_per_t_per_day) / 1_000_000;
        let shafts = match method {
            MiningMethod::Open => 0,
            MiningMethod::Underground => {
                u128::from(depth_mm) * u128::from(c.shaft_pair_silver_per_m) / 1000
            }
        };
        u64::try_from(plant + shafts).map_err(error)
    }
    /// Daily upkeep of a mine built for `construction_silver`.
    pub fn upkeep_per_day(&self, construction_silver: u64) -> Result<u64> {
        let days = OperationSettings::bundled()?.days_per_year;
        let year = u128::from(construction_silver) * u128::from(self.upkeep_per_mille_per_year);
        Ok((year / (1000 * u128::from(days))) as u64)
    }
    /// The fuel heat (GJ) of the engine house for one day's ore: winding the
    /// ore and pumping the mine's water up `depth_mm` (physical work /
    /// machine efficiency), as indicated work of PROC1's steam engine, its
    /// steam raised at PROC1's boiler efficiency. Open working: none.
    pub fn power_heat_gj(
        &self,
        method: MiningMethod,
        depth_mm: u32,
        ore_grams_per_day: u64,
    ) -> Result<f64> {
        if method == MiningMethod::Open || depth_mm == 0 || ore_grams_per_day == 0 {
            return Ok(0.0);
        }
        let fuel = chemifacta_process::soda::FuelData::builtin()?;
        let p = &self.power;
        let ore_kg = ore_grams_per_day as f64 / 1000.0;
        let lift = GRAVITY * f64::from(depth_mm) / 1000.0;
        let work = ore_kg * lift * (1.0 / p.winding_efficiency)
            + ore_kg * p.water_t_per_t_ore * lift / p.pump_efficiency;
        let steam_heat = work * fuel.steam_kg_per_indicated_j() * STEAM_HEAT_J_PER_KG;
        Ok(steam_heat / fuel.ammonia.boiler_efficiency / 1e9)
    }
}

/// Open working (quarries) or shafts down to the deposit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MiningMethod {
    Open,
    Underground,
}
impl MiningMethod {
    pub fn code(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Underground => "underground",
        }
    }
}
/// What a mine does with its ore (MET1b-2). `Separated` is the MINE1 rule
/// (principal component to the warehouse, residue to the land);
/// `Lots` keeps the whole ore at the mine as a composition-preserving lot
/// for the metallurgy and carbonization processes (MET1a decision 1). The
/// deposit is debited once either way.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MineOutput {
    #[default]
    Separated,
    Lots,
}
impl MineOutput {
    pub fn is_separated(&self) -> bool {
        *self == Self::Separated
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::Separated => "separated",
            Self::Lots => "lots",
        }
    }
}
/// Ore kept at a mine as dug (MET1b-2): the integer mass bookkeeping in the
/// existing substances (`stock`) and the same ore as a composition-
/// preserving lot (`lot`, for the new processes). One material, two views.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MineYard {
    pub stock: Stock,
    pub lot: chemifacta_core::metallurgy::lot::Lot,
    /// MET1d-3 (Q1 B): where a warehouse lot lies (the mine it was moved
    /// from); None is the warehouse's point (the city: lots received from
    /// other regions, and saves from before MET1d-3). A yard's lot lies at
    /// its mine and keeps None.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Position>,
}
/// Whether a mineral's ore can be kept as a composition-preserving lot.
pub fn lot_supported(mineral: Mineral) -> bool {
    matches!(
        mineral,
        Mineral::Coal
            | Mineral::Hematite
            | Mineral::Pyrite
            | Mineral::Limestone
            | Mineral::RiverSand
            | Mineral::Atacamite
            | Mineral::Galena
            | Mineral::Chalcopyrite
            | Mineral::Uraninite
            | Mineral::Monazite
            | Mineral::Pyrolusite
            | Mineral::Millerite
            | Mineral::Bauxite
            | Mineral::Sphalerite
            | Mineral::Cassiterite
            | Mineral::CassiteriteSand
            | Mineral::Cinnabar
            // MET6: silver ore for the patio works.
            | Mineral::Acanthite
            // GEO1d-4: the pegmatite, for the porcelain bench and kiln.
            | Mineral::Pegmatite
    )
}
/// The dug ore as a composition-preserving lot. Coal takes the deposit's
/// measured seam mixture (MET1b-2 stage 2) at the dug mass (the deposit's
/// C + SiO2 grams are only the purchase bookkeeping of the existing plants);
/// other ores keep their mineral and gangue.
pub fn ore_lot(
    region: &Region,
    deposit: DepositId,
    mineral: Mineral,
    ore: &chemifacta_world::MassInventory,
) -> Result<chemifacta_core::metallurgy::lot::Lot> {
    use chemifacta_core::metallurgy::lot::Lot;
    let elements = chemifacta_core::element::ElementTable::builtin().map_err(error)?;
    let kg = ore.total()?.0 as f64 / 1000.0;
    ensure(kg > 0.0, "empty ore lot")?;
    if mineral == Mineral::Coal {
        let a = region
            .coal_analysis(deposit, &elements)?
            .ok_or_else(|| error("coal deposit without analysis"))?;
        let reported = a.carbon + a.hydrogen + a.oxygen + a.nitrogen + a.sulfur + a.ash;
        let ash = region.coal_ash(deposit, &elements)?;
        return Ok(chemifacta_world::coal_lot(
            &a,
            ash.as_ref(),
            kg / reported,
            &elements,
        )?);
    }
    let material = match mineral {
        Mineral::Hematite => "material.hematite_ore",
        Mineral::Pyrite => "material.pyrite_ore",
        Mineral::Limestone => "material.limestone_ore",
        // CER1d: river sand as dug (its quartz and kaolinite fines; washing
        // and sorting are not modelled).
        Mineral::RiverSand => "material.river_sand",
        // MET2a-2: the copper oxide ore as dug (the lump; grinding is the wet
        // works' step) [simplification].
        Mineral::Atacamite => "material.atacamite_ore_lump",
        // MET3a-2: the galena ore as dug (the lump; the blast furnace takes it
        // as it is) [simplification].
        Mineral::Galena => "material.galena_ore",
        // MET2b-2: the copper sulfide ore as dug (the lump; the roast takes it
        // as it is) [simplification].
        Mineral::Chalcopyrite => "material.chalcopyrite_ore",
        // NUC1d: the uranium ore and the monazite sand as dug; the nuclides of
        // their series are added below at secular equilibrium (no deposit age).
        Mineral::Uraninite => "material.uraninite_ore",
        Mineral::Monazite => "material.monazite_sand",
        // ADV1f: the manganese and nickel ores as dug (no dressing yet).
        Mineral::Pyrolusite => "material.manganese_ore",
        Mineral::Millerite => "material.nickel_sulfide_ore",
        // ELEC4d: bauxite as dug (the lump; crushing and grinding are the
        // alumina works' step) [simplification].
        Mineral::Bauxite => chemifacta_core::bayer::BAUXITE,
        // MET4: the zinc blende as dug (the lump; the roast takes it as it is)
        // [simplification].
        Mineral::Sphalerite => chemifacta_core::metallurgy::zinc::BLENDE_RECORD,
        // MET5: the tin ore and the cinnabar ore as dug (the stamps and washing are the
        // smelter's step) [simplification].
        // GEO1c: the stream tin is dug as the same tin ore item [simplification: the smelter's
        // dressing is the same].
        Mineral::Cassiterite | Mineral::CassiteriteSand => {
            chemifacta_core::metallurgy::tin::LODE_RECORD
        }
        Mineral::Cinnabar => chemifacta_core::metallurgy::mercury::ORE_RECORD,
        // MET6: the silver ore as dug (the patio takes it ground; the stamps and arrastras are the
        // works' step) [simplification].
        Mineral::Acanthite => chemifacta_core::metallurgy::amalgam::ORE_RECORD,
        // GEO1d-4: the pegmatite as dug (the lump; grinding and washing are the kiln's step)
        // [simplification].
        Mineral::Pegmatite => PEGMATITE_RECORD,
        _ => return Err(error("no composition-preserving lot for this mineral")),
    };
    let mut components = Vec::new();
    for (substance, grams) in ore.components() {
        components.push(ore_component(
            *substance,
            grams.0 as f64 / 1000.0,
            &elements,
        )?);
    }
    let lot = Lot::new(material, &format!("deposit-{}", deposit.0), components);
    let series = match mineral {
        Mineral::Uraninite => Some(chemifacta_core::nuclear::ore::OreSeries::Uranium),
        Mineral::Monazite => Some(chemifacta_core::nuclear::ore::OreSeries::Thorium),
        _ => None,
    };
    let Some(series) = series else {
        return Ok(lot);
    };
    let table = chemifacta_core::nuclear::NuclideTable::builtin().map_err(error)?;
    lot.with_series_nuclides(&table, series, &elements)
        .map_err(error)
}
/// MET3a-2.1: the substances an ore sample's analysis can report (those the
/// ore lots carry), in a fixed order. MET2b-2 added the chalcopyrite, after
/// the eight older ones (the order of an analysis of an older ore is kept).
const ANALYSED_SUBSTANCES: [chemifacta_world::Substance; 27] = [
    chemifacta_world::Substance::Fe2O3,
    chemifacta_world::Substance::SiO2,
    chemifacta_world::Substance::Kaolinite,
    chemifacta_world::Substance::CaCO3,
    chemifacta_world::Substance::Atacamite,
    chemifacta_world::Substance::Galena,
    chemifacta_world::Substance::SilverSulfide,
    chemifacta_world::Substance::FeS2,
    chemifacta_world::Substance::Chalcopyrite,
    // NUC1d, after the nine older ones.
    chemifacta_world::Substance::Uraninite,
    chemifacta_world::Substance::CePO4,
    chemifacta_world::Substance::LaPO4,
    chemifacta_world::Substance::NdPO4,
    chemifacta_world::Substance::ThSiO4,
    // ADV1f, after the fourteen older ones.
    chemifacta_world::Substance::Pyrolusite,
    chemifacta_world::Substance::Millerite,
    // ELEC4d, after the sixteen older ones.
    chemifacta_world::Substance::Gibbsite,
    chemifacta_world::Substance::Boehmite,
    chemifacta_world::Substance::Anatase,
    // MET4, after the nineteen older ones.
    chemifacta_world::Substance::Sphalerite,
    // MET5, after the twenty older ones.
    chemifacta_world::Substance::Cassiterite,
    chemifacta_world::Substance::Arsenopyrite,
    chemifacta_world::Substance::Cinnabar,
    // MET6, after the twenty-three older ones.
    chemifacta_world::Substance::Chlorargyrite,
    // GEO1d-4, after the twenty-four older ones.
    chemifacta_world::Substance::Microcline,
    chemifacta_world::Substance::Albite,
    chemifacta_world::Substance::Muscovite,
];
/// GEO1d-4: the ledger record of the dug pegmatite (data/ledger/geo1d.toml).
pub const PEGMATITE_RECORD: &str = "material.pegmatite_ore";
/// MET3a-2.1: the composition of a deposit's ore *as analysed*: one kg of the
/// ore as the surveys' sample analyses report it (each substance's grade, ppm
/// of the sample), or None when the deposit was not analysed completely: no
/// grade reported, or the grades leave more of the ore unaccounted for than
/// their measurement uncertainties allow. The truth of the deposit is not
/// read; nothing is guessed for the part that was not analysed.
pub fn analysed_ore_lot(
    region: &Region,
    deposit: DepositId,
) -> Result<Option<chemifacta_core::metallurgy::lot::Lot>> {
    let elements = chemifacta_core::element::ElementTable::builtin().map_err(error)?;
    let target = SurveyTarget::Deposit(deposit);
    let (mut sum, mut uncertainty) = (0u64, 0u64);
    let mut grades = Vec::new();
    for substance in ANALYSED_SUBSTANCES {
        let Some(est) = region
            .knowledge()
            .estimate(target, Property::MassFractionPpm(substance))
        else {
            continue;
        };
        if est.value == 0 {
            continue;
        }
        sum += est.value;
        uncertainty += est.absolute_uncertainty;
        grades.push((substance, est.value));
    }
    if grades.is_empty() || sum.abs_diff(1_000_000) > uncertainty {
        return Ok(None);
    }
    let mut components = Vec::new();
    for (substance, ppm) in grades {
        components.push(ore_component(substance, ppm as f64 / 1e6, &elements)?);
    }
    Ok(Some(chemifacta_core::metallurgy::lot::Lot::new(
        "material.analysed_ore",
        &format!("analysis-deposit-{}", deposit.0),
        components,
    )))
}
/// One component of an ore lot: `kg` of a substance in the lot's own form.
fn ore_component(
    substance: chemifacta_world::Substance,
    kg: f64,
    elements: &chemifacta_core::element::ElementTable,
) -> Result<chemifacta_core::metallurgy::lot::Component> {
    use chemifacta_core::metallurgy::{
        lot::{Component, species_molar_mass},
        thermo::Species,
    };
    let g = kg;
    let phase = |species: Species| -> Result<Component> {
        Ok(Component::Phase {
            species,
            mol: g / species_molar_mass(species, elements).map_err(error)?,
        })
    };
    Ok(match substance {
        chemifacta_world::Substance::Fe2O3 => phase(Species::Hematite)?,
        chemifacta_world::Substance::SiO2 => phase(Species::Quartz)?,
        // GEO1d-4: the feldspars and the white mica of the pegmatite (USGS B2131 species).
        chemifacta_world::Substance::Microcline => phase(Species::Microcline)?,
        chemifacta_world::Substance::Albite => phase(Species::Albite)?,
        chemifacta_world::Substance::Muscovite => phase(Species::Muscovite)?,
        chemifacta_world::Substance::Kaolinite => phase(Species::Kaolinite)?,
        chemifacta_world::Substance::CaCO3 => phase(Species::Calcite)?,
        // MET2a-2: atacamite, a ledger substance (MET2a-1, no
        // thermodynamic data: its identity and molar mass only).
        chemifacta_world::Substance::Atacamite => Component::Chemical {
            record: "substance.atacamite".into(),
            formula: "Cu2Cl(OH)3".into(),
            phase: "s".into(),
            mol: g / chemifacta_core::metallurgy::lot::species_molar_mass_formula(
                "Cu2Cl(OH)3",
                elements,
            )
            .map_err(error)?,
        },
        // MET3a-2: galena and its trace of silver sulfide (ledger substances
        // of MET3a-1; the molar masses only).
        chemifacta_world::Substance::Galena => Component::Chemical {
            record: "substance.galena".into(),
            formula: "PbS".into(),
            phase: "s".into(),
            mol: g / chemifacta_core::metallurgy::lot::species_molar_mass_formula("PbS", elements)
                .map_err(error)?,
        },
        chemifacta_world::Substance::SilverSulfide => Component::Chemical {
            record: "substance.silver_sulfide".into(),
            formula: "Ag2S".into(),
            phase: "s".into(),
            mol: g / chemifacta_core::metallurgy::lot::species_molar_mass_formula("Ag2S", elements)
                .map_err(error)?,
        },
        // MET2b-2: chalcopyrite, a ledger substance (the roast's heat uses its
        // USGS rows, data/ledger/met2b2.toml).
        chemifacta_world::Substance::Chalcopyrite => Component::Chemical {
            record: "substance.chalcopyrite".into(),
            formula: "CuFeS2".into(),
            phase: "s".into(),
            mol: g / chemifacta_core::metallurgy::lot::species_molar_mass_formula(
                "CuFeS2", elements,
            )
            .map_err(error)?,
        },
        // MET4: sphalerite (the roast's heat uses its USGS rows).
        chemifacta_world::Substance::Sphalerite => Component::Chemical {
            record: "substance.sphalerite".into(),
            formula: "ZnS".into(),
            phase: "s".into(),
            mol: g / chemifacta_core::metallurgy::lot::species_molar_mass_formula("ZnS", elements)
                .map_err(error)?,
        },
        // MET5: cassiterite, arsenopyrite and cinnabar.
        chemifacta_world::Substance::Cassiterite
        | chemifacta_world::Substance::Arsenopyrite
        | chemifacta_world::Substance::Cinnabar
        | chemifacta_world::Substance::Chlorargyrite => {
            let (record, formula) = match substance {
                chemifacta_world::Substance::Cassiterite => ("substance.cassiterite", "SnO2"),
                chemifacta_world::Substance::Arsenopyrite => ("substance.arsenopyrite", "FeAsS"),
                chemifacta_world::Substance::Chlorargyrite => ("substance.chlorargyrite", "AgCl"),
                _ => ("substance.cinnabar", "HgS"),
            };
            Component::Chemical {
                record: record.into(),
                formula: formula.into(),
                phase: "s".into(),
                mol: g / chemifacta_core::metallurgy::lot::species_molar_mass_formula(
                    formula, elements,
                )
                .map_err(error)?,
            }
        }
        // NUC1d: uraninite (UO2) and the monazite parts; ledger substances of
        // NUC1d (the molar masses only).
        chemifacta_world::Substance::Uraninite => {
            nuc1d_component("substance.uraninite", "UO2", g, elements)?
        }
        chemifacta_world::Substance::CePO4 => {
            nuc1d_component("substance.cerium_phosphate", "CePO4", g, elements)?
        }
        chemifacta_world::Substance::LaPO4 => {
            nuc1d_component("substance.lanthanum_phosphate", "LaPO4", g, elements)?
        }
        chemifacta_world::Substance::NdPO4 => {
            nuc1d_component("substance.neodymium_phosphate", "NdPO4", g, elements)?
        }
        chemifacta_world::Substance::ThSiO4 => {
            nuc1d_component("substance.thorite", "ThSiO4", g, elements)?
        }
        // ADV1f: pyrolusite (MnO2) and millerite (NiS), ledger substances.
        chemifacta_world::Substance::Pyrolusite => Component::Chemical {
            record: "substance.pyrolusite".into(),
            formula: "MnO2".into(),
            phase: "s".into(),
            mol: g / chemifacta_core::metallurgy::lot::species_molar_mass_formula("MnO2", elements)
                .map_err(error)?,
        },
        chemifacta_world::Substance::Millerite => Component::Chemical {
            record: "substance.millerite".into(),
            formula: "NiS".into(),
            phase: "s".into(),
            mol: g / chemifacta_core::metallurgy::lot::species_molar_mass_formula("NiS", elements)
                .map_err(error)?,
        },
        // ELEC4d: the bauxite's minerals, ledger substances (molar masses; the
        // Bayer model has its own heats).
        chemifacta_world::Substance::Gibbsite => {
            nuc1d_component("substance.gibbsite", "Al(OH)3", g, elements)?
        }
        chemifacta_world::Substance::Boehmite => {
            nuc1d_component("substance.boehmite", "AlO(OH)", g, elements)?
        }
        chemifacta_world::Substance::Anatase => {
            nuc1d_component("substance.anatase", "TiO2", g, elements)?
        }
        chemifacta_world::Substance::FeS2 => Component::Chemical {
            record: "species.legacy_071".into(),
            formula: "FeS2".into(),
            phase: "s".into(),
            mol: g / chemifacta_core::metallurgy::lot::species_molar_mass_formula("FeS2", elements)
                .map_err(error)?,
        },
        _ => return Err(error("ore component without a lot mapping")),
    })
}
/// NUC1d (and ELEC4d): `kg` of a ledger substance as a solid chemical component.
fn nuc1d_component(
    record: &str,
    formula: &str,
    kg: f64,
    elements: &chemifacta_core::element::ElementTable,
) -> Result<chemifacta_core::metallurgy::lot::Component> {
    Ok(chemifacta_core::metallurgy::lot::Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: "s".into(),
        mol: kg
            / chemifacta_core::metallurgy::lot::species_molar_mass_formula(formula, elements)
                .map_err(error)?,
    })
}
/// CER1d: the dug river sand split into the washed sand and the fines
/// washed out (data/economy/mines.toml [washing], whole µg).
fn washed_sand(raw: &Stock) -> Result<(Stock, Stock)> {
    let w = &MineSettings::bundled()?.washing;
    // The stock's chemicals carry normalized formulas.
    let kaolinite = Chemical::new(
        chemifacta_world::Substance::Kaolinite.formula(),
        Phase::Solid,
    )?;
    let silica = Chemical::new(chemifacta_world::Substance::SiO2.formula(), Phase::Solid)?;
    let (kaolinite, silica) = (kaolinite.formula(), silica.formula());
    let mut fines = Vec::new();
    for (c, m) in raw.entries() {
        let share = if c.formula() == kaolinite {
            w.sand_kaolinite_removed
        } else if c.formula() == silica {
            1.0 - w.sand_quartz_recovery
        } else {
            0.0
        };
        let take = ((m.0 as f64) * share).floor() as u128;
        if take > 0 {
            fines.push((c.clone(), chemifacta_environment::Micrograms(take.min(m.0))));
        }
    }
    let fines = Stock::new(fines)?;
    let mut washed = raw.clone();
    subtract(&mut washed, &fines)?;
    Ok((washed, fines))
}
/// CER1d: a washed sand stock as a lot (quartz and the kaolinite left).
fn sand_lot(stock: &Stock, deposit: DepositId) -> Result<chemifacta_core::metallurgy::lot::Lot> {
    use chemifacta_core::metallurgy::{
        lot::{Component, Lot, species_molar_mass},
        thermo::Species,
    };
    let elements = chemifacta_core::element::ElementTable::builtin().map_err(error)?;
    let kaolinite = Chemical::new(
        chemifacta_world::Substance::Kaolinite.formula(),
        Phase::Solid,
    )?;
    let silica = Chemical::new(chemifacta_world::Substance::SiO2.formula(), Phase::Solid)?;
    let (kaolinite, silica) = (kaolinite.formula(), silica.formula());
    let mut components = Vec::new();
    for (c, m) in stock.entries() {
        let kg = m.0 as f64 / 1e9;
        if kg <= 0.0 {
            continue;
        }
        let species = if c.formula() == silica {
            Species::Quartz
        } else if c.formula() == kaolinite {
            Species::Kaolinite
        } else {
            return Err(error("sand component without a lot mapping"));
        };
        components.push(Component::Phase {
            species,
            mol: kg / species_molar_mass(species, &elements).map_err(error)?,
        });
    }
    ensure(!components.is_empty(), "empty sand lot")?;
    Ok(Lot::new(
        "material.river_sand",
        &format!("deposit-{}", deposit.0),
        components,
    ))
}
/// MET1d (decision Q1 A): the dug coal of a deposit of several seams, seam
/// by seam: the mass bookkeeping `raw` split by the seams' shares (the last
/// seam takes the rounding) and each share as a lot of its seam's own
/// analysis. Empty for other deposits (one lot of the run-of-mine analysis).
pub fn seam_lots(
    region: &Region,
    deposit: DepositId,
    mineral: Mineral,
    raw: &Stock,
) -> Result<Vec<(String, Stock, chemifacta_core::metallurgy::lot::Lot)>> {
    if mineral != Mineral::Coal {
        return Ok(Vec::new());
    }
    let seams = region.coal_seams(deposit)?;
    if seams.len() < 2 {
        return Ok(Vec::new());
    }
    let elements = chemifacta_core::element::ElementTable::builtin().map_err(error)?;
    let mut rest = raw.clone();
    let mut out = Vec::new();
    for (i, seam) in seams.iter().enumerate() {
        let share = if i + 1 == seams.len() {
            rest.clone()
        } else {
            let part = super::portion(raw, u128::from(seam.share_ppm), 1_000_000)?;
            subtract(&mut rest, &part)?;
            part
        };
        let kg = mass(&share)? as f64 / 1e9;
        if kg <= 0.0 {
            continue;
        }
        let a = seam.analysis(&elements)?;
        let reported = a.carbon + a.hydrogen + a.oxygen + a.nitrogen + a.sulfur + a.ash;
        let lot = chemifacta_world::coal_lot(
            &a,
            seam.ash_analysis()?.as_ref(),
            kg / reported,
            &elements,
        )?;
        out.push((seam.seam.clone(), share, lot));
    }
    Ok(out)
}
/// MET1d-2 (coordinator's decision Q3 A): minerals that are mined only as
/// whole-ore lots for the new processes (no principal-component cargo):
/// hematite ironstone for the blast furnace; CER1d (coordinator's answer Q3
/// f): river sand for the glassworks, its grade the deposit's composition.
pub fn lots_only(mineral: Mineral) -> bool {
    matches!(
        mineral,
        Mineral::Hematite
            | Mineral::RiverSand
            | Mineral::Atacamite
            | Mineral::Galena
            | Mineral::Chalcopyrite
            | Mineral::Uraninite
            | Mineral::Monazite
            | Mineral::Pyrolusite
            | Mineral::Millerite
            // ELEC4d: bauxite for the alumina works.
            | Mineral::Bauxite
            // MET4: zinc blende for the zinc smelter.
            | Mineral::Sphalerite
            // MET5: tin ore and cinnabar for their works.
            | Mineral::Cassiterite
            | Mineral::CassiteriteSand
            | Mineral::Cinnabar
            // GEO1d-4: the pegmatite for the porcelain bench.
            | Mineral::Pegmatite
    )
}
/// The feed material (and freight cargo) of a mineral's principal
/// component; None for minerals no process takes.
pub fn mineral_material(mineral: Mineral) -> Option<Material> {
    match mineral {
        Mineral::Limestone => Some(Material::Limestone),
        Mineral::Coal => Some(Material::FuelCarbon),
        Mineral::NativeSulfur => Some(Material::Sulfur),
        Mineral::Pyrite => Some(Material::Pyrite),
        Mineral::Nitratine => Some(Material::Nitre),
        _ => None,
    }
}
/// How a mineral is worked: coal seams, pyrite and native sulfur by shafts
/// (their deposits lie under cover, M10 depth), limestone and caliche open.
pub fn mining_method(mineral: Mineral) -> Option<MiningMethod> {
    match mineral {
        // NUC1e: the uraninite vein lies about 30 m down (NUC1d), worked underground
        // [provisional].
        // ADV1f: the nickel ore lies about 40 m down, worked underground
        // [provisional].
        Mineral::Coal
        | Mineral::Pyrite
        | Mineral::NativeSulfur
        | Mineral::Uraninite
        | Mineral::Millerite => Some(MiningMethod::Underground),
        // MET1d-2: the shallow (5 m) hematite ironstone is quarried
        // [provisional].
        // CER1d: the channel sand lies at the surface (depth 0) and is dug
        // open [provisional: the quarry labour rate by analogy].
        // MET2a-2: the atacamite of the arid plateau is at the surface in the
        // oxidised zone, worked open [provisional].
        Mineral::Limestone
        | Mineral::Nitratine
        | Mineral::Hematite
        | Mineral::RiverSand
        | Mineral::Atacamite
        // MET3a-2: the galena lies at 5 m in the carbonate hills, quarried
        // [provisional].
        | Mineral::Galena
        // MET2b-2: the chalcopyrite lies under 10 m of the oxidised zone in
        // the volcanic rocks, quarried [provisional].
        | Mineral::Chalcopyrite
        // NUC1e: the monazite of the shore's heavy sand is dug open [provisional].
        | Mineral::Monazite
        // ELEC4d: the karst bauxite lies at 3 m, quarried [provisional].
        | Mineral::Bauxite
        // MET4: the zinc blende lies at 5 m like the galena, quarried
        // [provisional].
        | Mineral::Sphalerite
        // MET5: tin ore and cinnabar, quarried [provisional].
        | Mineral::Cassiterite
        // GEO1c: the stream tin lies at the surface, dug open [provisional].
        | Mineral::CassiteriteSand
        | Mineral::Cinnabar
        // GEO1d-4: the pegmatite at the surface, quarried [provisional].
        | Mineral::Pegmatite
        // MET6: the silver vein, quarried [provisional].
        | Mineral::Acanthite
        // ADV1f: the manganese beds lie at 8 m, quarried [provisional].
        | Mineral::Pyrolusite => Some(MiningMethod::Open),
        _ => None,
    }
}

/// A mine's rate change waiting for the crew to be re-formed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RateChange {
    pub ore_grams_per_day: u64,
    pub crew_count: u64,
    /// The first day the new rate is dug.
    pub from_day: u64,
}
/// Why a mine did not dig on its last day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MineReason {
    /// 「鉱床を掘り尽くしました。」
    Exhausted,
    /// The silver left today did not cover the day's wages and costs.
    OperatingFunds,
    /// The road from the mine to the warehouse is full today.
    FreightCapacity,
    /// No open road between the mine and the warehouse today.
    NoRoute,
    /// ACID2e: stopped because of accident damage.
    Damaged,
}
impl MineReason {
    pub fn code(self) -> &'static str {
        match self {
            Self::Exhausted => "exhausted",
            Self::OperatingFunds => "operating_funds",
            Self::FreightCapacity => "freight_capacity",
            Self::NoRoute => "no_route",
            Self::Damaged => "damaged",
        }
    }
}
/// The state shown for a mine (OPS1's states).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MineStatus {
    Running,
    Paused,
    Reassembling,
    Stopped(MineReason),
}
impl MineStatus {
    pub fn code(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Reassembling => "reassembling",
            Self::Stopped(MineReason::OperatingFunds) => "stopped_funds",
            Self::Stopped(_) => "stopped",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mine {
    pub id: u64,
    pub deposit: DepositId,
    pub mineral: Mineral,
    pub method: MiningMethod,
    /// The deposit's depth (M10), mm.
    pub depth_mm: u32,
    /// The mine's point on the freight network (the deposit's surveyed point).
    pub site: NodeId,
    pub position: Position,
    pub ore_grams_per_day: u64,
    pub crew_count: u64,
    pub construction_silver: u64,
    pub start_day: u64,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crew_ready_day: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_change: Option<RateChange>,
    /// Ore dug so far, g (the only quantity of the deposit the player sees).
    pub mined_grams: u64,
    /// Why the mine did not dig on its last day (None: it dug, or it is
    /// paused or reassembling).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<MineReason>,
    /// MET1b-2: separated principal component (MINE1) or whole-ore lots.
    #[serde(default, skip_serializing_if = "MineOutput::is_separated")]
    pub output: MineOutput,
    /// PH1g: a lots mine whose yard goes to the warehouse at the end of each
    /// day's digging (「置き場から払い出す」 without the hand work). Set only
    /// by a new action of the player under a great work that takes lots, so
    /// older saves keep their yards. Omitted when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto_issue: bool,
    /// ACID2e: blasting explosive selected for this mine (None keeps old behaviour).
    #[serde(
        default,
        skip_serializing_if = "super::works::explosives::ExplosiveChoice::is_none"
    )]
    pub explosive: super::works::explosives::ExplosiveChoice,
    /// ACID2e: true when blasting explosive was chosen but magazines had none today.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub missing_explosive: bool,
    /// ACID2e: damaged by an accident and awaiting repair.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damaged: Option<super::works::explosives::DamageLevel>,
}
impl Mine {
    pub fn material(&self) -> Result<Material> {
        mineral_material(self.mineral).ok_or_else(|| error("mine mineral"))
    }
    pub fn status(&self, today: u64) -> MineStatus {
        if !self.enabled {
            MineStatus::Paused
        } else if self.crew_ready_day.is_some_and(|d| today < d) {
            MineStatus::Reassembling
        } else if let Some(reason) = self.reason {
            MineStatus::Stopped(reason)
        } else {
            MineStatus::Running
        }
    }
}
/// Principal component of a mine's ore on its way to the warehouse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MineTransit {
    pub mine: u64,
    pub cargo: String,
    pub stock: Stock,
}
/// Why a mine cannot be built or changed (codes for the screen).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MineRefusal {
    /// 「この地点には、まだ見つけた鉱床がありません。…」
    NotSurveyed,
    /// The deposit's mineral is used by no process (no cargo).
    UnsupportedMineral,
    /// A mine already works this deposit.
    AlreadyMined,
    /// The rate is zero or above the limit.
    InvalidRate,
    /// No road joins the deposit and the warehouse.
    NoRoute,
    /// The region has no city warehouse.
    NoWarehouse,
    UnknownMine,
}
impl MineRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotSurveyed => "not_surveyed",
            Self::UnsupportedMineral => "unsupported_mineral",
            Self::AlreadyMined => "already_mined",
            Self::InvalidRate => "invalid_rate",
            Self::NoRoute => "no_route",
            Self::NoWarehouse => "no_warehouse",
            Self::UnknownMine => "unknown_mine",
        }
    }
}
/// The estimate shown before a mine is built (「採掘所を建てる」).
#[derive(Debug, Clone, PartialEq)]
pub struct MineQuote {
    pub deposit: DepositId,
    pub mineral: Mineral,
    /// The principal component's material; None for a lots-only mine
    /// (MET1d-2: hematite).
    pub material: Option<Material>,
    pub method: MiningMethod,
    pub depth_mm: u32,
    pub site: NodeId,
    pub position: Position,
    pub warehouse: NodeId,
    pub ore_grams_per_day: u64,
    pub construction_silver: u64,
    pub crew_count: u64,
    /// The principal component's mass fraction the player's survey gives
    /// (ppm), and the product a day it implies (g).
    pub surveyed_grade_ppm: u64,
    pub product_grams_per_day: u64,
    pub wages_per_day: u64,
    pub upkeep_per_day: u64,
    pub power_per_day: u64,
    pub freight_per_day: u64,
    pub disposal_per_day: u64,
    /// The freight trip from the mine to the warehouse, days.
    pub freight_days: u64,
}
impl MineQuote {
    /// 「1 日の費用 … 銀（人件費・維持費・動力・運賃）」 (and the residue's
    /// disposal).
    pub fn daily_silver(&self) -> u64 {
        self.wages_per_day
            .saturating_add(self.upkeep_per_day)
            .saturating_add(self.power_per_day)
            .saturating_add(self.freight_per_day)
            .saturating_add(self.disposal_per_day)
    }
}
/// What a mine did on a day (report only; never saved).
#[derive(Debug, Clone, PartialEq)]
pub struct MineDay {
    pub status: MineStatus,
    pub ore_grams: u64,
    pub wages_paid: bool,
    /// ACID2e: kg of blasting explosive actually used today.
    pub explosive_kg: f64,
}

pub(super) fn refusal(r: MineRefusal) -> RegionalError {
    RegionalError::Mine(r)
}

impl RegionalIndustry {
    pub fn mines(&self) -> &BTreeMap<u64, Mine> {
        &self.mines
    }
    /// The regional warehouse's point: the city (the first city merchant's
    /// point on the public map).
    pub(super) fn warehouse_node(&self, region: &Region) -> Result<NodeId> {
        let topology = self.public_topology(region)?;
        topology
            .terminals
            .iter()
            .find(|t| t.material == Material::Product && t.origin == Origin::Public)
            .map(|t| t.node)
            .ok_or_else(|| refusal(MineRefusal::NoWarehouse))
    }
    /// Where a mine of `deposit` would stand: the deposit's surveyed point on
    /// today's public map (a known deposit terminal).
    fn mine_terminal(&self, region: &Region, deposit: DepositId) -> Result<NodeId> {
        let topology = self.public_topology(region)?;
        topology
            .terminals
            .iter()
            .find(|t| t.origin == Origin::Deposit(deposit) && t.known(region.knowledge()))
            .map(|t| t.node)
            .ok_or_else(|| refusal(MineRefusal::NotSurveyed))
    }
    /// The deposit the player has found nearest `position` within its
    /// surface footprint (M10), if any.
    pub fn surveyed_deposit_at(&self, region: &Region, position: Position) -> Option<DepositId> {
        region
            .truth()
            .deposits()
            .iter()
            .filter(|d| {
                let dx = i64::from(d.position.x_m) - i64::from(position.x_m);
                let dz = i64::from(d.position.z_m) - i64::from(position.z_m);
                dx * dx + dz * dz <= i64::from(d.surface_radius_m).pow(2)
            })
            .find(|d| self.mine_site(region, d.id, d.mineral).is_ok())
            .map(|d| d.id)
    }
    /// PH1d: where the deposits of `mineral` lie that the player has found
    /// (a mine of each can be built), in the order of the region's deposits.
    pub fn found_deposits(&self, region: &Region, mineral: Mineral) -> Vec<Position> {
        region
            .truth()
            .deposits()
            .iter()
            .filter(|d| d.mineral == mineral && self.mine_site(region, d.id, d.mineral).is_ok())
            .map(|d| d.position)
            .collect()
    }
    /// Where a mine of `deposit` stands on the freight network. A lots-only
    /// mine (MET1d-2: hematite) sends nothing by road, so it needs no
    /// deposit terminal: the player must have assayed the deposit's mineral,
    /// and the warehouse's node stands for it [simplification].
    fn mine_site(&self, region: &Region, deposit: DepositId, mineral: Mineral) -> Result<NodeId> {
        if !lots_only(mineral) {
            return self.mine_terminal(region, deposit);
        }
        let known = region
            .knowledge()
            .estimate(
                SurveyTarget::Deposit(deposit),
                Property::MassFractionPpm(mineral.principal_component()),
            )
            .is_some_and(|e| e.value > 0);
        if !known {
            return Err(refusal(MineRefusal::NotSurveyed));
        }
        self.warehouse_node(region)
    }
    /// 「採掘所を建てる」の見積り (read only).
    pub fn quote_mine(
        &self,
        region: &Region,
        economy: &crate::Economy,
        deposit: DepositId,
        ore_grams_per_day: u64,
    ) -> Result<MineQuote> {
        self.check_region(region)?;
        let settings = MineSettings::bundled()?;
        let truth = region
            .truth()
            .deposits()
            .iter()
            .find(|d| d.id == deposit)
            .ok_or_else(|| refusal(MineRefusal::NotSurveyed))?;
        let material = mineral_material(truth.mineral);
        if material.is_none() && !lots_only(truth.mineral) {
            return Err(refusal(MineRefusal::UnsupportedMineral));
        }
        let method =
            mining_method(truth.mineral).ok_or_else(|| refusal(MineRefusal::UnsupportedMineral))?;
        // The deposit's point exists only once the lead-chamber cargo is
        // adopted (pyrite, nitre): quote on the adopted catalogue.
        let adopted;
        let this = match self.adopting_process_cargo()? {
            Some(next) => {
                adopted = next;
                &adopted
            }
            None => self,
        };
        let site = this.mine_site(region, deposit, truth.mineral)?;
        ensure(
            !self.mines.values().any(|m| m.deposit == deposit),
            "already mined",
        )
        .map_err(|_| refusal(MineRefusal::AlreadyMined))?;
        if ore_grams_per_day == 0 || ore_grams_per_day > settings.max_ore_grams_per_day {
            return Err(refusal(MineRefusal::InvalidRate));
        }
        let warehouse = this.warehouse_node(region)?;
        let substance = truth.mineral.principal_component();
        let grade = region
            .knowledge()
            .estimate(
                SurveyTarget::Deposit(deposit),
                Property::MassFractionPpm(substance),
            )
            .map_or(0, |e| e.value.min(1_000_000));
        // A lots-only mine keeps the whole ore at its yard: nothing goes to
        // the warehouse, nothing is disposed of.
        let product = if material.is_some() {
            u64::try_from(u128::from(ore_grams_per_day) * u128::from(grade) / 1_000_000)
                .map_err(error)?
        } else {
            0
        };
        let costs = bundled_costs()?;
        let (freight, freight_days) = if site == warehouse || product == 0 {
            (0, 0)
        } else {
            let topology = this.planning_topology(region)?;
            let request = FreightRequest {
                from: site,
                to: warehouse,
                cargo: material.map(|m| m.cargo()).unwrap_or_default().into(),
                amount: FreightGrams(product),
                metric: RouteMetric::Cost,
            };
            let route = topology
                .network
                .route(&topology.catalog, &request)
                .map_err(|_| refusal(MineRefusal::NoRoute))?;
            (
                route.cost_microcredits.div_ceil(1_000_000),
                route.duration_seconds.div_ceil(86_400),
            )
        };
        let construction =
            settings.construction_silver(method, truth.depth_mm, ore_grams_per_day)?;
        let crew = settings.crew(truth.mineral, ore_grams_per_day)?;
        let residue = if material.is_some() {
            ore_grams_per_day - product
        } else {
            0
        };
        Ok(MineQuote {
            deposit,
            mineral: truth.mineral,
            material,
            method,
            depth_mm: truth.depth_mm,
            site,
            position: if material.is_none() {
                truth.position
            } else {
                this.logistics.network().nodes().get(&site).map_or_else(
                    || {
                        this.public_topology(region)
                            .ok()
                            .and_then(|t| t.network.nodes().get(&site).map(|n| n.position))
                            .unwrap_or(truth.position)
                    },
                    |n| n.position,
                )
            },
            warehouse,
            ore_grams_per_day,
            construction_silver: construction,
            crew_count: crew,
            surveyed_grade_ppm: grade,
            product_grams_per_day: product,
            wages_per_day: economy.labor_quote(crew)?,
            upkeep_per_day: settings.upkeep_per_day(construction)?,
            power_per_day: charge_value(
                settings.power_heat_gj(method, truth.depth_mm, ore_grams_per_day)?
                    * costs.external_heat_per_gj,
            )?,
            freight_per_day: freight,
            disposal_per_day: charge_value(residue as f64 / 1000.0 * costs.solid_waste_per_kg)?,
            freight_days,
        })
    }
    /// MET1d-3 (decision 3): the day's cost of a lots-only working of
    /// `deposit` digging `ore_grams_per_day` (wages, upkeep, construction /
    /// 10 years, engine-house fuel), as `quote_mine` counts them; no
    /// freight and no residue (the whole ore is kept as lots).
    pub fn mine_day_cost(
        &self,
        region: &Region,
        economy: &crate::Economy,
        deposit: DepositId,
        ore_grams_per_day: u64,
    ) -> Result<super::works::DayCost> {
        let settings = MineSettings::bundled()?;
        let truth = region
            .truth()
            .deposits()
            .iter()
            .find(|d| d.id == deposit)
            .ok_or_else(|| refusal(MineRefusal::NotSurveyed))?;
        let method =
            mining_method(truth.mineral).ok_or_else(|| refusal(MineRefusal::UnsupportedMineral))?;
        let grams = ore_grams_per_day.clamp(1, settings.max_ore_grams_per_day);
        let construction = settings.construction_silver(method, truth.depth_mm, grams)?;
        let crew = settings.crew(truth.mineral, grams)?;
        Ok(super::works::DayCost {
            wages: economy.labor_quote(crew)? as f64,
            upkeep: settings.upkeep_per_day(construction)? as f64,
            capital: construction as f64 / super::works::CAPITAL_DAYS,
            power: settings.power_heat_gj(method, truth.depth_mm, grams)?
                * bundled_costs()?.external_heat_per_gj,
        })
    }
    /// 「建設する」: build a mine (its construction cost is booked now).
    pub fn build_mine_in(
        &mut self,
        region: &Region,
        deposit: DepositId,
        ore_grams_per_day: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_mine(region, economy, deposit, ore_grams_per_day)?;
        let mut next = self
            .adopting_process_cargo()?
            .unwrap_or_else(|| self.clone());
        next.refresh_public(region)?;
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Construction,
            quote.construction_silver,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        let id = next.next_mine_id()?;
        next.mines.insert(
            id,
            Mine {
                id,
                deposit,
                mineral: quote.mineral,
                method: quote.method,
                depth_mm: quote.depth_mm,
                site: quote.site,
                position: quote.position,
                ore_grams_per_day,
                crew_count: quote.crew_count,
                construction_silver: quote.construction_silver,
                start_day: account.day() + 1,
                enabled: true,
                crew_ready_day: None,
                rate_change: None,
                mined_grams: 0,
                reason: None,
                auto_issue: false,
                output: if lots_only(quote.mineral) {
                    MineOutput::Lots
                } else {
                    MineOutput::Separated
                },
                explosive: super::works::explosives::ExplosiveChoice::None,
                missing_explosive: false,
                damaged: None,
            },
        );
        next.validate(region)?;
        *self = next;
        *economy = account;
        Ok(id)
    }
    fn next_mine_id(&self) -> Result<u64> {
        self.mines
            .keys()
            .copied()
            .chain(self.mine_transit.values().map(|t| t.mine))
            .max()
            .unwrap_or(MINE_ID_BASE)
            .checked_add(1)
            .ok_or_else(|| error("mine id overflow"))
    }
    fn mine_mut(&mut self, id: u64) -> Result<&mut Mine> {
        self.mines
            .get_mut(&id)
            .ok_or_else(|| refusal(MineRefusal::UnknownMine))
    }
    /// 「1 日に掘る量」を変える: the crew is re-formed for OPS1's reassembly
    /// days; the mine digs the old rate until then. Returns the first day of
    /// the new rate.
    pub fn set_mine_rate(&mut self, id: u64, ore_grams_per_day: u64) -> Result<u64> {
        let settings = MineSettings::bundled()?;
        let today = self.day + 1;
        let days = OperationSettings::bundled()?.crew_reassembly_days;
        let mine = self.mine_mut(id)?;
        let max_rate = settings.max_ore_grams_with_explosive(mine.mineral, mine.explosive)?;
        if ore_grams_per_day == 0 || ore_grams_per_day > max_rate {
            return Err(refusal(MineRefusal::InvalidRate));
        }
        let crew = settings.crew_with_explosive(mine.mineral, ore_grams_per_day, mine.explosive)?;
        let from_day = today + days;
        if ore_grams_per_day == mine.ore_grams_per_day {
            mine.rate_change = None;
            return Ok(today);
        }
        mine.rate_change = Some(RateChange {
            ore_grams_per_day,
            crew_count: crew,
            from_day,
        });
        Ok(from_day)
    }
    /// ACID2e: select blasting explosive for a mine (None restores baseline behaviour).
    pub fn set_mine_explosive(
        &mut self,
        id: u64,
        choice: super::works::explosives::ExplosiveChoice,
    ) -> Result<()> {
        let settings = MineSettings::bundled()?;
        let mine = self.mine_mut(id)?;
        mine.explosive = choice;
        let max_rate = settings.max_ore_grams_with_explosive(mine.mineral, choice)?;
        if mine.ore_grams_per_day > max_rate {
            mine.ore_grams_per_day = max_rate;
        }
        mine.crew_count =
            settings.crew_with_explosive(mine.mineral, mine.ore_grams_per_day, choice)?;
        if let Some(change) = &mut mine.rate_change {
            if change.ore_grams_per_day > max_rate {
                change.ore_grams_per_day = max_rate;
            }
            change.crew_count =
                settings.crew_with_explosive(mine.mineral, change.ore_grams_per_day, choice)?;
        }
        if choice.is_none() {
            mine.missing_explosive = false;
        }
        Ok(())
    }
    /// MET1b-2: choose whether the mine separates its ore (MINE1) or keeps
    /// whole-ore lots at its yard. Applies from the next day's digging.
    pub fn set_mine_output(&mut self, id: u64, output: MineOutput) -> Result<()> {
        let mine = self.mine_mut(id)?;
        if (output == MineOutput::Lots && !lot_supported(mine.mineral))
            || (output == MineOutput::Separated && lots_only(mine.mineral))
        {
            return Err(refusal(MineRefusal::UnsupportedMineral));
        }
        mine.output = output;
        mine.auto_issue = false;
        Ok(())
    }
    /// PH1g: keep the mine's ore as dug and issue its yard to the warehouse
    /// every day.
    pub fn set_mine_auto_issue(&mut self, id: u64) -> Result<()> {
        self.set_mine_output(id, MineOutput::Lots)?;
        self.mine_mut(id)?.auto_issue = true;
        Ok(())
    }
    /// The ore kept at a mine's yard (MET1b-2), if any.
    pub fn mine_yard(&self, id: u64) -> Option<&MineYard> {
        self.mine_yards.get(&id)
    }
    /// MET1c: whole-ore lots in the regional warehouse, by mine id.
    pub fn depot_lots(&self) -> &BTreeMap<u64, MineYard> {
        &self.depot_lots
    }
    /// MET1c 「置き場から払い出す」: the whole yard of mine `id` goes to the
    /// regional warehouse as a lot, mixed (components added, by mass) with
    /// the lot already there from the same mine. Returns the µg moved. Only
    /// the place changes: the regional account is the same.
    pub fn move_mine_yard_to_depot(&mut self, id: u64) -> Result<u128> {
        // MET1d-3 (Q1 B): the lots stay where they lie, at the mine.
        let place = self.mines.get(&id).map(|m| m.position);
        let yard = self.mine_yards.remove(&id).map(|y| MineYard { place, ..y });
        let seams = self.mine_seam_yards.remove(&id).unwrap_or_default();
        ensure(yard.is_some() || !seams.is_empty(), "mine yard is empty")?;
        let mut moved = 0u128;
        if let Some(yard) = yard {
            moved += mass(&yard.stock)?;
            let lot = match self.depot_lots.remove(&id) {
                Some(mut held) => {
                    merge(&mut held.stock, &yard.stock)?;
                    held.lot = held.lot.merged(&yard.lot).map_err(error)?;
                    held
                }
                None => yard,
            };
            self.depot_lots.insert(id, lot);
        }
        // MET1d: each seam's lot joins the same seam's lot in the warehouse.
        for (seam, yard) in seams {
            let yard = MineYard { place, ..yard };
            moved += mass(&yard.stock)?;
            let held = self.depot_seam_lots.entry(id).or_default();
            let lot = match held.remove(&seam) {
                Some(mut h) => {
                    merge(&mut h.stock, &yard.stock)?;
                    h.lot = h.lot.merged(&yard.lot).map_err(error)?;
                    h
                }
                None => yard,
            };
            held.insert(seam, lot);
        }
        Ok(moved)
    }
    /// MET1d: the seam lots in the regional warehouse, by mine id and seam.
    pub fn depot_seam_lots(&self) -> &BTreeMap<u64, BTreeMap<String, MineYard>> {
        &self.depot_seam_lots
    }
    /// MET1d: the seam lots kept at a mine's yard.
    pub fn mine_seam_yard(&self, id: u64) -> Option<&BTreeMap<String, MineYard>> {
        self.mine_seam_yards.get(&id)
    }
    /// MET1d: issue `take` µg of the warehouse lot of seam `seam` of mine
    /// `id` (it leaves the regional account as an issued lot).
    pub fn issue_depot_seam_lot(
        &mut self,
        id: u64,
        seam: &str,
        take: u128,
    ) -> Result<chemifacta_core::metallurgy::lot::Lot> {
        let held = self
            .depot_seam_lots
            .get(&id)
            .and_then(|m| m.get(seam))
            .ok_or_else(|| error("no such warehouse lot"))?
            .clone();
        let (lot, rest) = issue_part(&held, take)?;
        merge(&mut self.lots_issued, &lot.0)?;
        let seams = self.depot_seam_lots.get_mut(&id).expect("held seam lots");
        match rest {
            Some(rest) => {
                seams.insert(seam.to_owned(), rest);
            }
            None => {
                seams.remove(seam);
                if seams.is_empty() {
                    self.depot_seam_lots.remove(&id);
                }
            }
        }
        Ok(lot.1)
    }
    /// MET1c: issue `take` µg of the warehouse lot of mine `id` as a
    /// composition-preserving lot (it leaves the regional account as an
    /// issued lot, like `issue_mine_lot`).
    pub fn issue_depot_lot(
        &mut self,
        id: u64,
        take: u128,
    ) -> Result<chemifacta_core::metallurgy::lot::Lot> {
        let held = self
            .depot_lots
            .get(&id)
            .ok_or_else(|| error("no such warehouse lot"))?
            .clone();
        let total = mass(&held.stock)?;
        ensure(take > 0 && take <= total, "issue exceeds the warehouse lot")?;
        let portion = super::portion(&held.stock, take, total)?;
        let fraction = mass(&portion)? as f64 / total as f64;
        let (lot, rest_lot) = held.lot.split(fraction).map_err(error)?;
        let mut rest = held.stock.clone();
        subtract(&mut rest, &portion)?;
        merge(&mut self.lots_issued, &portion)?;
        if mass(&rest)? == 0 {
            self.depot_lots.remove(&id);
        } else {
            self.depot_lots.insert(
                id,
                MineYard {
                    stock: rest,
                    lot: rest_lot,
                    place: held.place,
                },
            );
        }
        Ok(lot)
    }
    /// Issue `grams` of a mine's yard ore as a composition-preserving lot
    /// to a new process or a laboratory (it leaves the regional account as
    /// issued lots; the same ore is never counted twice).
    pub fn issue_mine_lot(
        &mut self,
        id: u64,
        grams: u64,
    ) -> Result<chemifacta_core::metallurgy::lot::Lot> {
        let yard = self
            .mine_yards
            .get(&id)
            .ok_or_else(|| error("mine yard is empty"))?
            .clone();
        let total = mass(&yard.stock)?;
        let take = u128::from(grams) * 1_000_000;
        ensure(take > 0 && take <= total, "issue exceeds the mine yard")?;
        let portion = super::portion(&yard.stock, take, total)?;
        let fraction = mass(&portion)? as f64 / total as f64;
        let (lot, rest_lot) = yard.lot.split(fraction).map_err(error)?;
        let mut rest = yard.stock.clone();
        subtract(&mut rest, &portion)?;
        merge(&mut self.lots_issued, &portion)?;
        if mass(&rest)? == 0 {
            self.mine_yards.remove(&id);
        } else {
            self.mine_yards.insert(
                id,
                MineYard {
                    stock: rest,
                    lot: rest_lot,
                    place: None,
                },
            );
        }
        Ok(lot)
    }
    /// 「休止」: the crew is disbanded; upkeep only.
    pub fn pause_mine(&mut self, id: u64) -> Result<()> {
        let mine = self.mine_mut(id)?;
        mine.enabled = false;
        mine.crew_ready_day = None;
        mine.reason = None;
        Ok(())
    }
    /// 「再開」: the crew is reassembled (OPS1), returns the first day it digs.
    pub fn resume_mine(&mut self, id: u64) -> Result<u64> {
        let today = self.day + 1;
        let days = OperationSettings::bundled()?.crew_reassembly_days;
        let mine = self.mine_mut(id)?;
        if mine.enabled {
            return Ok(mine.crew_ready_day.unwrap_or(today).max(today));
        }
        let ready = today + days;
        mine.enabled = true;
        mine.reason = None;
        mine.crew_ready_day = (days > 0).then_some(ready);
        Ok(ready)
    }
    /// 「撤去」: the mine is removed (its construction cost is not returned).
    /// Ore already on its way still reaches the warehouse.
    pub fn remove_mine(&mut self, id: u64) -> Result<()> {
        self.mines
            .remove(&id)
            .map(|_| ())
            .ok_or_else(|| refusal(MineRefusal::UnknownMine))
    }
    /// The upkeep of every mine today.
    pub(super) fn mine_upkeep(&self) -> Result<u64> {
        let settings = MineSettings::bundled()?;
        self.mines.values().try_fold(0u64, |sum, m| {
            sum.checked_add(settings.upkeep_per_day(m.construction_silver)?)
                .ok_or_else(|| error("upkeep overflow"))
        })
    }
    /// One day of every mine, in id order, after the factories ordered their
    /// lots (OPS1: the factories' feeds come first on the shared budget).
    #[allow(clippy::too_many_arguments)] // One day's shared accounts.
    pub(super) fn run_mines(
        &mut self,
        region: &mut Region,
        next_day: u64,
        labor_rate: u64,
        funds: &mut u64,
        charges: &mut Vec<(LedgerCategory, u64, String)>,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        crews: &mut u64,
        closed: &std::collections::BTreeSet<chemifacta_logistics::LinkId>,
    ) -> Result<BTreeMap<u64, MineDay>> {
        let settings = MineSettings::bundled()?;
        let costs = bundled_costs()?;
        let mut days = BTreeMap::new();
        let ids: Vec<u64> = self.mines.keys().copied().collect();
        if ids.is_empty() {
            return Ok(days);
        }
        let warehouse = self.warehouse_node(region)?;
        for id in ids {
            let mut mine = self.mines[&id].clone();
            if let Some(change) = mine.rate_change
                && next_day >= change.from_day
            {
                mine.ore_grams_per_day = change.ore_grams_per_day;
                mine.crew_count = change.crew_count;
                mine.rate_change = None;
            }
            let reassembling = mine.crew_ready_day.is_some_and(|d| next_day < d);
            if !reassembling {
                mine.crew_ready_day = None;
            }
            let wages = mine
                .crew_count
                .checked_mul(labor_rate)
                .ok_or_else(|| error("labor overflow"))?;
            let mut day = MineDay {
                status: MineStatus::Paused,
                ore_grams: 0,
                wages_paid: false,
                explosive_kg: 0.0,
            };
            if !mine.enabled {
                mine.reason = None;
                mine.missing_explosive = false;
            } else if mine.damaged.is_some() {
                mine.reason = Some(MineReason::Damaged);
                mine.missing_explosive = false;
                day.status = MineStatus::Stopped(MineReason::Damaged);
            } else if reassembling {
                // OPS1: a reassembling crew draws its wages when covered.
                mine.reason = None;
                if wages <= *funds {
                    *funds -= wages;
                    *crews += mine.crew_count;
                    day.wages_paid = true;
                    day.status = MineStatus::Reassembling;
                } else {
                    mine.reason = Some(MineReason::OperatingFunds);
                    day.status = MineStatus::Stopped(MineReason::OperatingFunds);
                }
            } else {
                let mut ex_plan: Option<(
                    super::works::explosives::ExplosiveKind,
                    super::works::explosives::MineExplosivePlan,
                )> = None;
                let mut grams_cap = None;
                if let Some(ex_kind) = mine.explosive.kind() {
                    let deposit = region
                        .truth()
                        .deposits()
                        .iter()
                        .find(|d| d.id == mine.deposit)
                        .ok_or_else(|| error("mine deposit missing"))?;
                    let remaining = deposit.remaining()?.0;
                    let target_grams = mine.ore_grams_per_day.min(remaining);
                    if remaining > 0 && target_grams > 0 {
                        let ex_s = super::works::explosives::ExplosivesSettings::bundled()?;
                        let kg_per_t = ex_s.blasting_kg_per_t(mine.explosive, mine.method);
                        let need_kg = (target_grams as f64 / 1e6) * kg_per_t;
                        if let Some((parts, haul_silver)) =
                            self.plan_mine_explosive(region, mine.position, ex_kind, need_kg)?
                        {
                            ex_plan = Some((ex_kind, (parts, haul_silver)));
                        } else {
                            let base_grams = (mine.crew_count as f64
                                * settings.t_per_person_day(mine.mineral)
                                * 1e6)
                                .round() as u64;
                            grams_cap = Some(base_grams.max(1));
                        }
                    }
                }
                match self.dig(region, &mine, grams_cap, warehouse, closed)? {
                    Err(reason) => {
                        mine.reason = Some(reason);
                        mine.missing_explosive = false;
                        day.status = MineStatus::Stopped(reason);
                    }
                    Ok(dug) => {
                        let power = charge_value(
                            settings.power_heat_gj(mine.method, mine.depth_mm, dug.ore_grams)?
                                * costs.external_heat_per_gj,
                        )?;
                        let disposal = charge_value(
                            mass(&dug.residue)? as f64 / 1e9 * costs.solid_waste_per_kg,
                        )?;
                        let ex_haul = ex_plan.as_ref().map_or(0, |p| p.1.1);
                        let total = wages
                            .saturating_add(power)
                            .saturating_add(disposal)
                            .saturating_add(dug.freight)
                            .saturating_add(ex_haul);
                        if total > *funds {
                            mine.reason = Some(MineReason::OperatingFunds);
                            mine.missing_explosive = false;
                            day.status = MineStatus::Stopped(MineReason::OperatingFunds);
                        } else {
                            *funds -= total;
                            *crews += mine.crew_count;
                            for (category, value, text) in [
                                // The engine house burns coal: the
                                // existing original 「炭」.
                                (
                                    LedgerCategory::FuelAndRawMaterial,
                                    power,
                                    crate::saved::material(Material::FuelCarbon),
                                ),
                                (
                                    LedgerCategory::Transport,
                                    dug.freight.saturating_add(ex_haul),
                                    crate::saved::LEDGER_TRANSPORT,
                                ),
                                (
                                    LedgerCategory::Disposal,
                                    disposal,
                                    crate::saved::LEDGER_DISPOSAL,
                                ),
                            ] {
                                if value > 0 {
                                    charges.push((category, value, text.into()));
                                }
                            }
                            if let Some((ex_kind, (parts, _))) = ex_plan {
                                let taken_kg = self.take_mine_explosive(
                                    mine.id,
                                    mine.position,
                                    ex_kind,
                                    &parts,
                                    next_day,
                                )?;
                                day.explosive_kg = taken_kg;
                                mine.missing_explosive = false;
                            } else {
                                mine.missing_explosive = !mine.explosive.is_none();
                            }
                            day.ore_grams = dug.ore_grams;
                            self.commit_dig(region, &mut mine, dug, next_day, emissions)?;
                            mine.reason = None;
                            day.status = MineStatus::Running;
                            day.wages_paid = true;
                        }
                    }
                }
            }
            self.mines.insert(id, mine);
            days.insert(id, day);
            // PH1g: the yard goes to the warehouse before the works run.
            if self.mines[&id].auto_issue
                && (self.mine_yards.contains_key(&id) || self.mine_seam_yards.contains_key(&id))
            {
                self.move_mine_yard_to_depot(id)?;
            }
        }
        Ok(days)
    }
    /// Prepare one day's digging on copies: the ore from the deposit, its
    /// principal component and residue, and the lot dispatched to the
    /// warehouse. A refusal (exhausted deposit, no road) changes nothing.
    fn dig(
        &self,
        region: &Region,
        mine: &Mine,
        grams_cap: Option<u64>,
        warehouse: NodeId,
        closed: &std::collections::BTreeSet<chemifacta_logistics::LinkId>,
    ) -> Result<std::result::Result<Dug, MineReason>> {
        let deposit = region
            .truth()
            .deposits()
            .iter()
            .find(|d| d.id == mine.deposit)
            .ok_or_else(|| error("mine deposit missing"))?;
        let substance = mine.mineral.principal_component();
        let remaining = deposit.remaining()?.0;
        if deposit.stock.amount(substance).0 == 0 || remaining == 0 {
            return Ok(Err(MineReason::Exhausted));
        }
        let target = grams_cap
            .map_or(mine.ore_grams_per_day, |c| mine.ore_grams_per_day.min(c))
            .max(1);
        let grams = target.min(remaining);
        let mut world = region.clone();
        let ore = world.extract_ore(mine.deposit, Grams(grams))?;
        let raw = world_stock(&ore, Phase::Solid)?;
        if mine.output == MineOutput::Lots && mine.mineral == Mineral::RiverSand {
            // CER1d: the pit washes its sand: the clay fines and some quartz
            // are released at the pit (as a separating mine's residue); the
            // washed sand stays at the yard.
            let (washed, fines) = washed_sand(&raw)?;
            return Ok(Ok(Dug {
                world,
                ore,
                ore_grams: grams,
                yard: Some(sand_lot(&washed, mine.deposit)?),
                lot: washed,
                residue: fines,
                logistics: None,
                shipment: None,
                freight: 0,
                cargo: String::new(),
                yard_seams: Vec::new(),
            }));
        }
        if mine.output == MineOutput::Lots {
            // The whole ore stays at the mine yard: no separation, no
            // residue, no freight (the new processes take it there).
            // MET1d (decision Q1 A): a coal deposit of several seams is dug
            // seam by seam, each seam's share kept as its own lot.
            let seams = seam_lots(region, mine.deposit, mine.mineral, &raw)?;
            let lot = if seams.is_empty() {
                Some(ore_lot(region, mine.deposit, mine.mineral, &ore)?)
            } else {
                None
            };
            return Ok(Ok(Dug {
                world,
                ore,
                ore_grams: grams,
                lot: raw,
                residue: Stock::default(),
                logistics: None,
                shipment: None,
                freight: 0,
                cargo: mineral_material(mine.mineral)
                    .map(|m| m.cargo())
                    .unwrap_or_default()
                    .into(),
                yard: lot,
                yard_seams: seams,
            }));
        }
        let formula = Chemical::new(substance.formula(), Phase::Solid)?;
        let principal = raw.mass(&formula);
        let mut residue = raw.clone();
        let lot = Stock::new([(formula, principal)])?;
        subtract(&mut residue, &lot)?;
        let material = mine.material()?;
        let mut logistics = None;
        let mut freight = 0;
        let mut shipment = None;
        if principal.0 > 0 && mine.site != warehouse {
            let mut next = self.logistics.clone();
            let request = FreightRequest {
                from: mine.site,
                to: warehouse,
                cargo: material.cargo().into(),
                amount: FreightGrams(
                    u64::try_from(principal.0.div_ceil(1_000_000)).map_err(error)?,
                ),
                metric: RouteMetric::Cost,
            };
            next.deposit(request.from, &request.cargo, request.amount)?;
            let id = match next.dispatch_avoiding(&request, closed) {
                Ok(id) => id,
                Err(chemifacta_logistics::LogisticsError::Capacity) => {
                    return Ok(Err(MineReason::FreightCapacity));
                }
                Err(chemifacta_logistics::LogisticsError::NoRoute) => {
                    return Ok(Err(MineReason::NoRoute));
                }
                Err(e) => return Err(e.into()),
            };
            freight = next.shipments()[&id]
                .quote
                .cost_microcredits
                .div_ceil(1_000_000);
            shipment = Some(id);
            logistics = Some(next);
        }
        Ok(Ok(Dug {
            world,
            ore,
            ore_grams: grams,
            lot,
            residue,
            logistics,
            shipment,
            freight,
            cargo: material.cargo().into(),
            yard: None,
            yard_seams: Vec::new(),
        }))
    }
    fn commit_dig(
        &mut self,
        region: &mut Region,
        mine: &mut Mine,
        dug: Dug,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<()> {
        *region = dug.world;
        self.industrial_ore = chemifacta_world::MassInventory::new(
            self.industrial_ore
                .components()
                .iter()
                .chain(dug.ore.components())
                .map(|(s, m)| (*s, *m)),
        )?;
        if mass(&dug.residue)? > 0 {
            emissions.push(self.emission_at(
                mine.id,
                mine.position,
                "mine-residue",
                dug.residue,
                day,
            )?);
        }
        if !dug.yard_seams.is_empty() {
            let held = self.mine_seam_yards.entry(mine.id).or_default();
            for (seam, stock, lot) in dug.yard_seams {
                let yard = match held.remove(&seam) {
                    Some(mut y) => {
                        merge(&mut y.stock, &stock)?;
                        y.lot = y.lot.merged(&lot).map_err(error)?;
                        y
                    }
                    None => MineYard {
                        stock,
                        lot,
                        place: None,
                    },
                };
                held.insert(seam, yard);
            }
            mine.mined_grams = mine
                .mined_grams
                .checked_add(dug.ore_grams)
                .ok_or_else(|| error("mined overflow"))?;
            return Ok(());
        }
        if let Some(lot) = dug.yard {
            let yard = match self.mine_yards.remove(&mine.id) {
                Some(mut y) => {
                    merge(&mut y.stock, &dug.lot)?;
                    y.lot = y.lot.merged(&lot).map_err(error)?;
                    y
                }
                None => MineYard {
                    stock: dug.lot,
                    lot,
                    place: None,
                },
            };
            self.mine_yards.insert(mine.id, yard);
            mine.mined_grams = mine
                .mined_grams
                .checked_add(dug.ore_grams)
                .ok_or_else(|| error("mined overflow"))?;
            return Ok(());
        }
        match (dug.logistics, dug.shipment) {
            (Some(logistics), Some(id)) => {
                self.logistics = logistics;
                self.mine_transit.insert(
                    id,
                    MineTransit {
                        mine: mine.id,
                        cargo: dug.cargo,
                        stock: dug.lot,
                    },
                );
            }
            _ if mass(&dug.lot)? > 0 => {
                let mut stock = self.depot.get(&dug.cargo).cloned().unwrap_or_default();
                merge(&mut stock, &dug.lot)?;
                self.depot.insert(dug.cargo, stock);
            }
            _ => {}
        }
        mine.mined_grams = mine
            .mined_grams
            .checked_add(dug.ore_grams)
            .ok_or_else(|| error("mined overflow"))?;
        Ok(())
    }
    /// A mine lot arrived at the warehouse: what reached it enters the depot;
    /// the handling loss is released at the warehouse.
    pub(super) fn arrive_mine_lot(
        &mut self,
        id: u64,
        shipment: &chemifacta_logistics::Shipment,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<()> {
        let transit = self
            .mine_transit
            .remove(&id)
            .ok_or_else(|| error("arrival has no physical lot"))?;
        let request = &shipment.quote.request;
        let lost = super::portion(
            &transit.stock,
            u128::from(shipment.quote.handling_residue_grams),
            u128::from(request.amount.0),
        )?;
        let mut delivered = transit.stock;
        subtract(&mut delivered, &lost)?;
        self.logistics.withdraw(
            request.to,
            &request.cargo,
            FreightGrams(request.amount.0 - shipment.quote.handling_residue_grams),
        )?;
        if mass(&lost)? > 0 {
            let position = self.logistics.network().nodes()[&request.to].position;
            emissions.push(self.emission_at(
                transit.mine,
                position,
                &format!("handling:{id}"),
                lost,
                day,
            )?);
        }
        if mass(&delivered)? > 0 {
            let mut stock = self.depot.get(&transit.cargo).cloned().unwrap_or_default();
            merge(&mut stock, &delivered)?;
            self.depot.insert(transit.cargo, stock);
        }
        Ok(())
    }
    pub(super) fn validate_mines(&self, region: &Region) -> Result<()> {
        let settings = MineSettings::bundled()?;
        let mut deposits = std::collections::BTreeSet::new();
        for (id, m) in &self.mines {
            let deposit = region
                .truth()
                .deposits()
                .iter()
                .find(|d| d.id == m.deposit)
                .ok_or_else(|| error("mine deposit"))?;
            ensure(
                *id == m.id
                    && *id > MINE_ID_BASE
                    && deposits.insert(m.deposit)
                    && deposit.mineral == m.mineral
                    && deposit.depth_mm == m.depth_mm
                    && mining_method(m.mineral) == Some(m.method)
                    && (mineral_material(m.mineral).is_some()
                        || (lots_only(m.mineral) && m.output == MineOutput::Lots))
                    && m.ore_grams_per_day > 0
                    && m.ore_grams_per_day
                        <= settings.max_ore_grams_with_explosive(m.mineral, m.explosive)?
                    && m.crew_count
                        == settings.crew_with_explosive(
                            m.mineral,
                            m.ore_grams_per_day,
                            m.explosive,
                        )?
                    && m.rate_change.is_none_or(|c| {
                        let max_r = settings
                            .max_ore_grams_with_explosive(m.mineral, m.explosive)
                            .unwrap_or(0);
                        c.ore_grams_per_day > 0
                            && c.ore_grams_per_day <= max_r
                            && settings
                                .crew_with_explosive(m.mineral, c.ore_grams_per_day, m.explosive)
                                .is_ok_and(|n| n == c.crew_count)
                    }),
                "mine state",
            )?;
        }
        let elements = chemifacta_core::element::ElementTable::builtin().map_err(error)?;
        for (id, y) in self.mine_yards.iter().chain(&self.depot_lots) {
            ensure(*id > MINE_ID_BASE && mass(&y.stock)? > 0, "mine yard")?;
            y.lot.validate(&elements).map_err(error)?;
        }
        for (id, seams) in self.mine_seam_yards.iter().chain(&self.depot_seam_lots) {
            ensure(*id > MINE_ID_BASE && !seams.is_empty(), "mine seam yard")?;
            for y in seams.values() {
                ensure(mass(&y.stock)? > 0, "mine seam yard")?;
                y.lot.validate(&elements).map_err(error)?;
            }
        }
        for (id, t) in &self.mine_transit {
            let shipment = self
                .logistics
                .shipments()
                .get(id)
                .ok_or_else(|| error("mine shipment reference"))?;
            ensure(
                shipment.quote.request.cargo == t.cargo
                    && !self.transit.contains_key(id)
                    && t.mine > MINE_ID_BASE,
                "mine shipment",
            )?;
        }
        Ok(())
    }
}
/// `take` µg of a held lot: (the issued mass bookkeeping and lot, the rest
/// or None when nothing is left). Proportional in both views.
#[allow(clippy::type_complexity)] // The two views of one lot and its rest.
pub(super) fn issue_part(
    held: &MineYard,
    take: u128,
) -> Result<(
    (Stock, chemifacta_core::metallurgy::lot::Lot),
    Option<MineYard>,
)> {
    let total = mass(&held.stock)?;
    ensure(take > 0 && take <= total, "issue exceeds the warehouse lot")?;
    let portion = super::portion(&held.stock, take, total)?;
    let fraction = mass(&portion)? as f64 / total as f64;
    let (lot, rest_lot) = held.lot.split(fraction).map_err(error)?;
    let mut rest = held.stock.clone();
    subtract(&mut rest, &portion)?;
    let rest = (mass(&rest)? > 0).then_some(MineYard {
        stock: rest,
        lot: rest_lot,
        place: held.place,
    });
    Ok(((portion, lot), rest))
}
/// One day's digging prepared on copies (`dig`), committed by `commit_dig`.
pub(super) struct Dug {
    world: Region,
    ore: chemifacta_world::MassInventory,
    ore_grams: u64,
    lot: Stock,
    residue: Stock,
    logistics: Option<chemifacta_logistics::LogisticsState>,
    shipment: Option<u64>,
    pub(super) freight: u64,
    cargo: String,
    /// MET1b-2: the whole ore kept as a composition-preserving lot.
    yard: Option<chemifacta_core::metallurgy::lot::Lot>,
    /// MET1d: the ore of a deposit of several coal seams, seam by seam
    /// (seam code, mass bookkeeping, lot).
    yard_seams: Vec<(String, Stock, chemifacta_core::metallurgy::lot::Lot)>,
}
