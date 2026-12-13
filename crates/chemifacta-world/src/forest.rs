//! MET1b-2: forests per terrain cell (MET1b-2a decision 4).
//!
//! Each cell has a woodland area, a standing-stock capacity (dry wood) and a
//! normal annual net growth, all derived from the generation rule (region
//! kind, geology, channels, generated lake level, city) and the provisional
//! inputs of data/world/forest.toml; none of it is saved. A forest is mature
//! (at capacity) until it is cut. Cutting is recorded per cell (day and stock
//! left); the stock then regrows linearly at the normal growth up to the
//! capacity, in whole grams with exact integer arithmetic. The stock on any
//! day is a function of that record, so hidden regions and visible regions
//! give the same stock on the same day, in any order of queries. The growth
//! between cuts is a boundary inflow (no atmosphere/soil carbon account yet).

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        carbonization,
        lot::{Lot, WoodAnalysis},
    },
};
use serde::{Deserialize, Serialize};

use crate::{Cell, Geology, Grams, Position, Region, RegionKind, WorldError, require};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ForestData {
    schema_version: u32,
    classification: String,
    source: String,
    dry_ratio_per_mille: u32,
    wood: WoodRule,
    geology_woodland_ppm: BTreeMap<String, u32>,
    kinds: BTreeMap<String, KindForest>,
}

/// MET1d decision 1 [provisional]: the wood of the cells from the climate.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct WoodRule {
    /// Precipitation / open-water evaporation (per mille) from which the
    /// moist-site wood grows.
    moist_ratio_per_mille: u32,
    moist: String,
    dry: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct KindForest {
    stock_kg_per_ha: u64,
    growth_kg_per_ha_per_year: u64,
}

fn data() -> Result<&'static ForestData, WorldError> {
    static D: OnceLock<Result<ForestData, String>> = OnceLock::new();
    D.get_or_init(|| {
        let d: ForestData = toml::from_str(include_str!("../../../data/world/forest.toml"))
            .map_err(|e| e.to_string())?;
        if d.schema_version != 1
            || d.classification != "provisional"
            || d.source.is_empty()
            || d.geology_woodland_ppm.values().any(|v| *v > 1_000_000)
            || RegionKind::ALL
                .iter()
                .any(|k| !d.kinds.contains_key(k.code()))
            || [&d.wood.moist, &d.wood.dry]
                .iter()
                .any(|w| wood_analysis(w).is_err())
        {
            return Err("forest data".into());
        }
        Ok(d)
    })
    .as_ref()
    .map_err(|e| WorldError::Invalid(e.clone()))
}

fn geology_code(g: Geology) -> &'static str {
    match g {
        Geology::Evaporite => "evaporite",
        Geology::Alluvium => "alluvium",
        Geology::CarbonateHills => "carbonate_hills",
        Geology::CoalBearingSediments => "coal_bearing_sediments",
        Geology::Sandstone => "sandstone",
        Geology::Volcanic => "volcanic",
        Geology::Granite => "granite",
    }
}

/// A cut recorded for one cell: the day and the dry stock left, g.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForestCut {
    pub day: u64,
    pub stock_g: u64,
}

/// Forest of one cell on a given day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForestCell {
    pub cell: Cell,
    pub woodland_m2: u64,
    /// Mature dry standing stock, g.
    pub capacity_g: u64,
    /// Normal net growth, g per year (365 days).
    pub growth_g_per_year: u64,
    /// Dry standing stock today, g.
    pub stock_g: u64,
}

/// Dry wood cut from a cell, with the earth-analogue wood sample whose
/// analysis it carries (data/metallurgy/wood-char-usgs.toml).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WoodHarvest {
    pub cell: Cell,
    pub dry_wood: Grams,
    pub wood_sample: String,
    pub day: u64,
}

/// Region totals of the forest account (all g of dry wood).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForestAudit {
    pub capacity_g: u128,
    pub stock_g: u128,
    pub harvested_g: u128,
    /// Growth recorded at cuts plus the growth since each last cut.
    pub growth_g: u128,
    pub balanced: bool,
}

/// The analysis of a tabulated wood sample (USGS SIR 2004-5292).
pub fn wood_analysis(sample: &str) -> Result<WoodAnalysis, WorldError> {
    carbonization::wood_data()
        .map_err(|e| WorldError::Invalid(e.to_string()))?
        .woods
        .iter()
        .find(|w| w.sample == sample)
        .map(|w| w.analysis())
        .ok_or_else(|| WorldError::Invalid(format!("wood sample {sample}")))
}

impl WoodHarvest {
    /// MET1d: the cut wood as a composition-preserving lot (dry wood, the
    /// tabulated analysis of its earth-analogue sample).
    /// MET1d-2b: the ash is split by the sample's ash analysis where one was
    /// decided (pine: the provisional stand-in of Gutierrez et al. 2022);
    /// poplar keeps its whole ash unresolved.
    pub fn lot(&self, elements: &ElementTable) -> Result<Lot, WorldError> {
        let invalid = |e: chemifacta_core::metallurgy::Error| WorldError::Invalid(e.to_string());
        let lot = Lot::wood(
            &wood_analysis(&self.wood_sample)?,
            self.dry_wood.0 as f64 / 1000.0,
            elements,
        )
        .map_err(invalid)?;
        match chemifacta_core::metallurgy::ash::for_sample(&self.wood_sample).map_err(invalid)? {
            Some(a) => lot.with_ash(&a, elements).map_err(invalid),
            None => Ok(lot),
        }
    }
}

fn stock_on(capacity: u64, growth: u64, cut: Option<&ForestCut>, day: u64) -> u64 {
    match cut {
        None => capacity,
        Some(c) => {
            let grown = u128::from(growth) * u128::from(day.saturating_sub(c.day)) / 365;
            (u128::from(c.stock_g) + grown).min(u128::from(capacity)) as u64
        }
    }
}

impl Region {
    /// Earth-analogue wood sample of this region's forests, from its climate
    /// (MET1d decision 1 [provisional]: precipitation / open-water
    /// evaporation at least `moist_ratio_per_mille` gives the moist-site
    /// wood).
    pub fn forest_wood_sample(&self) -> Result<String, WorldError> {
        let rule = &data()?.wood;
        let climate = &self.truth.climate;
        let moist = u64::from(climate.annual_precipitation_mm) * 1000
            >= u64::from(climate.annual_evaporation_mm) * u64::from(rule.moist_ratio_per_mille);
        Ok(if moist { &rule.moist } else { &rule.dry }.clone())
    }

    fn forest_context(&self) -> Result<(u32, BTreeSet<Cell>, Cell, bool), WorldError> {
        let lake = self
            .truth
            .lakes
            .first()
            .ok_or(WorldError::Missing("lake"))?;
        let level = self
            .truth
            .terrain
            .lake_geometry(lake.initial_stock.water)?
            .surface_elevation_mm;
        let channels: BTreeSet<Cell> = self
            .truth
            .rivers
            .iter()
            .flat_map(|r| r.path.iter().copied())
            .collect();
        let city = self
            .truth
            .cities
            .first()
            .and_then(|c| self.truth.terrain.cell_at(c.position))
            .ok_or(WorldError::Missing("city"))?;
        let climate = &self.truth.climate;
        let dry = u64::from(climate.annual_precipitation_mm) * 1000
            < u64::from(climate.annual_evaporation_mm) * u64::from(data()?.dry_ratio_per_mille);
        Ok((level, channels, city, dry))
    }

    fn forest_cell_with(
        &self,
        cell: Cell,
        context: &(u32, BTreeSet<Cell>, Cell, bool),
    ) -> Result<ForestCell, WorldError> {
        let (level, channels, city, dry) = context;
        let terrain = &self.truth.terrain;
        let index = terrain
            .index(cell)
            .ok_or(WorldError::Missing("forest cell"))?;
        let d = data()?;
        let kind = &d.kinds[self.truth.kind.code()];
        let height = terrain.elevations_mm[index];
        let geology = terrain.geology[index];
        let riparian = || {
            channels.contains(&cell)
                || [(1_i64, 0_i64), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|(dx, dz)| {
                        let x = i64::from(cell.x) + dx;
                        let z = i64::from(cell.z) + dz;
                        x >= 0
                            && z >= 0
                            && channels.contains(&Cell {
                                x: x as u32,
                                z: z as u32,
                            })
                    })
        };
        let share = if height < *level || cell == *city || (*dry && !riparian()) {
            0
        } else {
            u64::from(
                d.geology_woodland_ppm
                    .get(geology_code(geology))
                    .copied()
                    .unwrap_or(0),
            )
        };
        let area = u64::from(terrain.spacing_m).pow(2) * share / 1_000_000;
        // kg/ha x m2 / 10_000 m2/ha x 1000 g/kg = kg/ha x m2 / 10.
        let capacity = kind.stock_kg_per_ha * area / 10;
        let growth = kind.growth_kg_per_ha_per_year * area / 10;
        let stock = stock_on(
            capacity,
            growth,
            self.truth.forest_cuts.get(&(index as u32)),
            self.truth.day,
        );
        Ok(ForestCell {
            cell,
            woodland_m2: area,
            capacity_g: capacity,
            growth_g_per_year: growth,
            stock_g: stock,
        })
    }

    /// Forest of one cell today.
    pub fn forest_cell(&self, cell: Cell) -> Result<ForestCell, WorldError> {
        let context = self.forest_context()?;
        self.forest_cell_with(cell, &context)
    }

    /// FOR1: forest today of the cells whose middle is within `radius_m` of
    /// `center`, with that middle (row-major cell order).
    pub fn forest_cells_within(
        &self,
        center: Position,
        radius_m: u32,
    ) -> Result<Vec<(ForestCell, Position)>, WorldError> {
        let terrain = &self.truth.terrain;
        let spacing = terrain.spacing_m.max(1);
        let half = spacing / 2;
        let last = terrain.side.saturating_sub(1);
        let span = |c: u32| {
            (c.saturating_sub(radius_m) / spacing).min(last)
                ..=(c.saturating_add(radius_m) / spacing).min(last)
        };
        let reach = u64::from(radius_m) * u64::from(radius_m);
        let context = self.forest_context()?;
        let mut out = Vec::new();
        for z in span(center.z_m) {
            for x in span(center.x_m) {
                let cell = Cell { x, z };
                let Some(corner) = terrain.position(cell) else {
                    continue;
                };
                let middle = Position {
                    x_m: corner.x_m + half,
                    z_m: corner.z_m + half,
                };
                let dx = u64::from(middle.x_m.abs_diff(center.x_m));
                let dz = u64::from(middle.z_m.abs_diff(center.z_m));
                if dx * dx + dz * dz > reach || terrain.cell_at(middle) != Some(cell) {
                    continue;
                }
                out.push((self.forest_cell_with(cell, &context)?, middle));
            }
        }
        Ok(out)
    }

    /// Forest of every cell today (row-major cell order).
    pub fn forest_cells(&self) -> Result<Vec<ForestCell>, WorldError> {
        let context = self.forest_context()?;
        self.truth
            .terrain
            .cells()
            .map(|c| self.forest_cell_with(c, &context))
            .collect()
    }

    /// Cut `grams` of dry wood in a cell today. Refused (nothing changes)
    /// if the cell holds less.
    pub fn harvest_wood(&mut self, cell: Cell, grams: Grams) -> Result<WoodHarvest, WorldError> {
        require(grams.0 > 0, "harvest mass")?;
        let f = self.forest_cell(cell)?;
        if grams.0 > f.stock_g {
            return Err(WorldError::Insufficient);
        }
        let index = self
            .truth
            .terrain
            .index(cell)
            .ok_or(WorldError::Missing("forest cell"))? as u32;
        let grown = match self.truth.forest_cuts.get(&index) {
            Some(c) => f.stock_g - c.stock_g.min(f.stock_g),
            None => 0,
        };
        let mut ledger = self.truth.ledger.clone();
        ledger.forest_growth_g = crate::add(ledger.forest_growth_g, grown)?;
        ledger.wood_harvested_g = crate::add(ledger.wood_harvested_g, grams.0)?;
        self.truth.forest_cuts.insert(
            index,
            ForestCut {
                day: self.truth.day,
                stock_g: f.stock_g - grams.0,
            },
        );
        self.truth.ledger = ledger;
        Ok(WoodHarvest {
            cell,
            dry_wood: grams,
            wood_sample: self.forest_wood_sample()?,
            day: self.truth.day,
        })
    }

    /// Forest account: capacity - harvested + growth = stock today.
    pub fn forest_audit(&self) -> Result<ForestAudit, WorldError> {
        let cells = self.forest_cells()?;
        let capacity: u128 = cells.iter().map(|c| u128::from(c.capacity_g)).sum();
        let stock: u128 = cells.iter().map(|c| u128::from(c.stock_g)).sum();
        let mut pending = 0_u128;
        for (index, cut) in &self.truth.forest_cuts {
            let c = cells
                .get(*index as usize)
                .ok_or(WorldError::Missing("forest cut cell"))?;
            pending += u128::from(c.stock_g.saturating_sub(cut.stock_g));
        }
        let harvested = u128::from(self.truth.ledger.wood_harvested_g);
        let growth = u128::from(self.truth.ledger.forest_growth_g) + pending;
        Ok(ForestAudit {
            capacity_g: capacity,
            stock_g: stock,
            harvested_g: harvested,
            growth_g: growth,
            balanced: capacity + growth == stock + harvested,
        })
    }

    pub(crate) fn validate_forest(&self) -> Result<(), WorldError> {
        if self.truth.forest_cuts.is_empty() {
            return Ok(());
        }
        let context = self.forest_context()?;
        let cells = self.truth.terrain.elevations_mm.len();
        for (index, cut) in &self.truth.forest_cuts {
            require((*index as usize) < cells, "forest cut cell")?;
            require(cut.day <= self.truth.day, "forest cut from the future")?;
            let side = self.truth.terrain.side;
            let cell = Cell {
                x: index % side,
                z: index / side,
            };
            let f = self.forest_cell_with(cell, &context)?;
            require(cut.stock_g <= f.capacity_g, "forest cut above capacity")?;
        }
        Ok(())
    }
}
