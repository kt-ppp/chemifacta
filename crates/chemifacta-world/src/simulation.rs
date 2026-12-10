use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::*;

/// Version 3 (W4): the same archive with compact terrain and river columns
/// (`crate::archive`). Version 2 is still read.
const SAVE_VERSION: u32 = 3;
const LEGACY_SAVE_VERSION: u32 = 2;
const MAX_SAVE_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Region {
    pub(crate) truth: RegionTruth,
    knowledge: PlayerKnowledge,
    /// Water-only render projection; physical lake inventory is owned externally.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delegated_water: Option<WaterLiters>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delegated_initial_water: Option<WaterLiters>,
    /// PET1b: this region's petroleum system and what has been learned and
    /// taken from it. None (and absent from saves) until first looked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) petroleum: Option<Box<crate::PetroleumRecord>>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    #[serde(default)]
    ledger: Option<chemifacta_core::ledger::LedgerStamp>,
    version: u32,
    region: Region,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LakeDayBalance {
    pub lake: LakeId,
    pub before: WaterParcel,
    pub runoff: WaterParcel,
    pub precipitation: WaterLiters,
    pub evaporation: WaterLiters,
    pub spill: WaterParcel,
    pub after: WaterParcel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayReport {
    pub day: u64,
    pub temperature_millikelvin: u32,
    pub lakes: Vec<LakeDayBalance>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConservationAudit {
    pub initial_water: WaterLiters,
    pub current_water: WaterLiters,
    pub water_balanced: bool,
    pub salts_balanced: bool,
    pub ore_balanced: bool,
}

impl ConservationAudit {
    pub fn is_balanced(&self) -> bool {
        self.water_balanced && self.salts_balanced && self.ore_balanced
    }
}

#[derive(Debug, Clone)]
pub struct OreDebit {
    index: usize,
    remaining: MassInventory,
    ledger: MassInventory,
}

impl Region {
    pub fn generate(seed: u64) -> Result<Self, WorldError> {
        Self::generate_with(seed, &GenerationConfig::bundled()?)
    }
    pub fn generate_with(seed: u64, config: &GenerationConfig) -> Result<Self, WorldError> {
        let mut result = Self {
            truth: crate::generation::generate(seed, config)?,
            knowledge: PlayerKnowledge::default(),
            delegated_water: None,
            delegated_initial_water: None,
            petroleum: None,
        };
        result.validate()?;
        Ok(result)
    }
    /// Backend data is not a player-visible resource map. Give rendering/UI only
    /// terrain geometry and PlayerKnowledge until a measurement is available.
    pub fn truth(&self) -> &RegionTruth {
        &self.truth
    }
    /// Transfer physical ownership once. The caller must first initialize its
    /// environment from this region and persist the two states together.
    pub fn delegate_water(&mut self) -> Result<(), WorldError> {
        require(self.delegated_water.is_none(), "lake already delegated")?;
        self.delegated_water = Some(self.truth.lakes[0].stock.water);
        self.delegated_initial_water = Some(self.truth.lakes[0].initial_stock.water);
        for lake in &mut self.truth.lakes {
            lake.stock = WaterParcel::default();
            lake.initial_stock = WaterParcel::default();
        }
        self.truth.ledger.water_in = WaterLiters(0);
        self.truth.ledger.water_evaporated = WaterLiters(0);
        self.truth.ledger.water_extracted = WaterLiters(0);
        self.truth.ledger.water_spilled = WaterLiters(0);
        self.truth.ledger.salts_in = MassInventory::default();
        self.truth.ledger.salts_extracted = MassInventory::default();
        self.truth.ledger.salts_spilled = MassInventory::default();
        self.truth.ledger.ocean_in = WaterParcel::default();
        Ok(())
    }
    pub fn water_is_delegated(&self) -> bool {
        self.delegated_water.is_some()
    }
    pub fn lake_water_projection(&self) -> WaterLiters {
        self.delegated_water
            .unwrap_or(self.truth.lakes[0].stock.water)
    }
    pub fn project_lake_water(&mut self, water: WaterLiters) -> Result<(), WorldError> {
        require(self.water_is_delegated(), "lake not delegated")?;
        self.truth.terrain.lake_geometry(water)?;
        self.delegated_water = Some(water);
        Ok(())
    }
    /// The lake or sea water the region was generated with.
    pub(crate) fn initial_lake_water(&self) -> WaterLiters {
        self.delegated_initial_water
            .unwrap_or(self.truth.lakes[0].initial_stock.water)
    }
    pub fn knowledge(&self) -> &PlayerKnowledge {
        &self.knowledge
    }
    pub fn apply_survey(&mut self, report: SurveyReport) -> Result<(), WorldError> {
        self.validate_survey_location(&report)?;
        self.knowledge.apply(report)
    }

    pub fn preview_extract_ore(
        &self,
        id: DepositId,
        amount: Grams,
    ) -> Result<(MassInventory, OreDebit), WorldError> {
        let index = self
            .truth
            .deposits
            .iter()
            .position(|d| d.id == id)
            .ok_or(WorldError::Missing("deposit"))?;
        let mut remaining = self.truth.deposits[index].stock.clone();
        let parcel = remaining.withdraw(amount)?;
        let mut ledger = self.truth.ledger.ore_extracted.clone();
        ledger.credit(&parcel)?;
        Ok((
            parcel,
            OreDebit {
                index,
                remaining,
                ledger,
            },
        ))
    }

    pub fn apply_ore_debit(&mut self, debit: OreDebit) {
        self.truth.deposits[debit.index].stock = debit.remaining;
        self.truth.ledger.ore_extracted = debit.ledger;
    }

    pub fn extract_ore(
        &mut self,
        id: DepositId,
        amount: Grams,
    ) -> Result<MassInventory, WorldError> {
        let (parcel, debit) = self.preview_extract_ore(id, amount)?;
        self.apply_ore_debit(debit);
        Ok(parcel)
    }

    /// Well-mixed bulk brine/slurry approximation, with exact solvent and salt
    /// debits. The caller owns the returned physical parcel (ledger is a tally).
    pub fn extract_brine(
        &mut self,
        id: LakeId,
        amount: WaterLiters,
    ) -> Result<WaterParcel, WorldError> {
        require(
            !self.water_is_delegated(),
            "lake inventory delegated to environment",
        )?;
        let index = self
            .truth
            .lakes
            .iter()
            .position(|l| l.id == id)
            .ok_or(WorldError::Missing("lake"))?;
        let mut stock = self.truth.lakes[index].stock.clone();
        let parcel = stock.withdraw(amount)?;
        let mut ledger = self.truth.ledger.clone();
        ledger.water_extracted = WaterLiters(add(ledger.water_extracted.0, amount.0)?);
        ledger.salts_extracted.credit(&parcel.salts)?;
        self.truth.lakes[index].stock = stock;
        self.truth.ledger = ledger;
        Ok(parcel)
    }

    pub fn sample_ore(&mut self, id: DepositId, amount: Grams) -> Result<FieldSample, WorldError> {
        require(amount.0 > 0, "empty sample")?;
        let position = self
            .truth
            .deposits
            .iter()
            .find(|d| d.id == id)
            .ok_or(WorldError::Missing("deposit"))?
            .position;
        let ore = self.extract_ore(id, amount)?;
        Ok(FieldSample {
            target: SurveyTarget::Deposit(id),
            position,
            day: self.truth.day,
            ore: Some(ore),
            water: None,
            surface: None,
        })
    }
    pub fn sample_brine(
        &mut self,
        id: LakeId,
        amount: WaterLiters,
    ) -> Result<FieldSample, WorldError> {
        require(amount.0 > 0, "empty sample")?;
        let cell = self
            .truth
            .lakes
            .iter()
            .find(|l| l.id == id)
            .ok_or(WorldError::Missing("lake"))?
            .minimum;
        let position = self
            .truth
            .terrain
            .position(cell)
            .ok_or(WorldError::Missing("lake position"))?;
        let water = self.extract_brine(id, amount)?;
        Ok(FieldSample {
            target: SurveyTarget::Lake(id),
            position,
            day: self.truth.day,
            ore: None,
            water: Some(water),
            surface: None,
        })
    }

    pub fn place_site(&mut self, site: Site) -> Result<(), WorldError> {
        require(
            !self.truth.sites.iter().any(|s| s.id == site.id),
            "duplicate site",
        )?;
        require(
            site.facility_ids.is_empty(),
            "new site cannot reference unplaced facilities",
        )?;
        self.validate_land_position(site.position)?;
        self.truth.sites.push(site);
        self.truth.sites.sort_by_key(|s| s.id);
        Ok(())
    }
    pub fn place_facility(&mut self, facility: Facility) -> Result<(), WorldError> {
        require(
            !self.truth.facilities.iter().any(|f| f.id == facility.id),
            "duplicate facility",
        )?;
        self.validate_land_position(facility.position)?;
        let site = self
            .truth
            .sites
            .iter_mut()
            .find(|s| s.id == facility.site)
            .ok_or(WorldError::Missing("facility site"))?;
        site.facility_ids.push(facility.id);
        site.facility_ids.sort_unstable();
        self.truth.facilities.push(facility);
        self.truth.facilities.sort_by_key(|f| f.id);
        Ok(())
    }
    fn validate_land_position(&self, position: Position) -> Result<(), WorldError> {
        let cell = self
            .truth
            .terrain
            .cell_at(position)
            .ok_or(WorldError::Invalid("position outside region".into()))?;
        let height = self
            .truth
            .terrain
            .elevation_mm(cell)
            .ok_or(WorldError::Missing("position height"))?;
        for _lake in &self.truth.lakes {
            require(
                height
                    >= self
                        .truth
                        .terrain
                        .lake_geometry(self.lake_water_projection())?
                        .surface_elevation_mm,
                "position underwater",
            )?;
        }
        Ok(())
    }

    /// One game day everywhere, with no camera/visibility parameter. All
    /// fractional annual-rate remainders are retained in the saved state.
    /// Failure leaves the whole state unchanged.
    pub fn advance_day(&mut self) -> Result<DayReport, WorldError> {
        let day = add(self.truth.day, 1)?;
        if self.water_is_delegated() {
            self.truth.day = day;
            return Ok(DayReport {
                day,
                temperature_millikelvin: self.truth.climate.temperature_millikelvin(day),
                lakes: Vec::new(),
            });
        }
        let mut rivers = self.truth.rivers.clone();
        let mut lakes = self.truth.lakes.clone();
        let mut ledger = self.truth.ledger.clone();
        for river in &mut rivers {
            let numerator = u128::from(river.catchment_area_m2)
                * u128::from(self.truth.climate.annual_precipitation_mm)
                * u128::from(river.runoff_per_mille)
                + u128::from(river.runoff_remainder);
            let water = WaterLiters(narrow(numerator / 365_000)?);
            river.runoff_remainder = narrow(numerator % 365_000)?;
            let mut salts = MassInventory::default();
            for (&substance, &concentration) in &river.weathering_mg_per_liter {
                let numerator = u128::from(water.0) * u128::from(concentration)
                    + u128::from(
                        river
                            .solute_remainders
                            .get(&substance)
                            .copied()
                            .unwrap_or(0),
                    );
                salts.credit_one(substance, Grams(narrow(numerator / 1000)?))?;
                river
                    .solute_remainders
                    .insert(substance, narrow(numerator % 1000)?);
            }
            river.last_daily_flow = WaterParcel { water, salts };
        }
        let mut reports = Vec::new();
        for lake in &mut lakes {
            let before = lake.stock.clone();
            let geometry = self.truth.terrain.lake_geometry(before.water)?;
            let mut runoff = WaterParcel::default();
            for river in rivers.iter().filter(|r| r.destination == lake.id) {
                runoff.credit(&river.last_daily_flow)?;
            }
            let rain_numerator = u128::from(geometry.surface_area_m2)
                * u128::from(self.truth.climate.annual_precipitation_mm)
                + u128::from(lake.precipitation_remainder);
            let precipitation = WaterLiters(narrow(rain_numerator / 365)?);
            lake.precipitation_remainder = narrow(rain_numerator % 365)?;
            let evap_numerator = u128::from(geometry.surface_area_m2)
                * u128::from(self.truth.climate.annual_evaporation_mm)
                + u128::from(lake.evaporation_remainder);
            let potential_evaporation = narrow(evap_numerator / 365)?;
            lake.evaporation_remainder = narrow(evap_numerator % 365)?;
            lake.stock.credit(&runoff)?;
            lake.stock.credit(&WaterParcel {
                water: precipitation,
                salts: MassInventory::default(),
            })?;
            let evaporation = WaterLiters(potential_evaporation.min(lake.stock.water.0));
            lake.stock.water.0 -= evaporation.0;
            if self.truth.terrain.sea_level_mm.is_some() {
                // Open-ocean boundary: standard seawater refills to sea level.
                let deficit = geometry.capacity.0.saturating_sub(lake.stock.water.0);
                let inflow = seawater(WaterLiters(deficit))?;
                lake.stock.credit(&inflow)?;
                ledger.ocean_in.credit(&inflow)?;
            }
            let spill_amount = WaterLiters(lake.stock.water.0.saturating_sub(geometry.capacity.0));
            let spill = lake.stock.withdraw(spill_amount)?;
            ledger.water_in = WaterLiters(add(
                ledger.water_in.0,
                add(runoff.water.0, precipitation.0)?,
            )?);
            ledger.water_evaporated = WaterLiters(add(ledger.water_evaporated.0, evaporation.0)?);
            ledger.water_spilled = WaterLiters(add(ledger.water_spilled.0, spill.water.0)?);
            ledger.salts_in.credit(&runoff.salts)?;
            ledger.salts_spilled.credit(&spill.salts)?;
            reports.push(LakeDayBalance {
                lake: lake.id,
                before,
                runoff,
                precipitation,
                evaporation,
                spill,
                after: lake.stock.clone(),
            });
        }
        self.truth.day = day;
        self.truth.lakes = lakes;
        self.truth.rivers = rivers;
        self.truth.ledger = ledger;
        Ok(DayReport {
            day,
            temperature_millikelvin: self.truth.climate.temperature_millikelvin(day),
            lakes: reports,
        })
    }

    pub fn conservation_audit(&self) -> Result<ConservationAudit, WorldError> {
        let initial_water = self
            .truth
            .lakes
            .iter()
            .try_fold(0, |v, l| add(v, l.initial_stock.water.0))?;
        let current_water = self
            .truth
            .lakes
            .iter()
            .try_fold(0, |v, l| add(v, l.stock.water.0))?;
        let ledger = &self.truth.ledger;
        let water_balanced = u128::from(initial_water)
            + u128::from(ledger.water_in.0)
            + u128::from(ledger.ocean_in.water.0)
            + u128::from(ledger.river_samples_in.water.0)
            == u128::from(current_water)
                + u128::from(ledger.water_evaporated.0)
                + u128::from(ledger.water_extracted.0)
                + u128::from(ledger.water_spilled.0)
                + u128::from(ledger.river_samples_extracted.water.0);
        let mut salts_balanced = true;
        let mut ore_balanced = true;
        for substance in Substance::ALL {
            let initial: u128 = self
                .truth
                .lakes
                .iter()
                .map(|l| u128::from(l.initial_stock.salts.amount(substance).0))
                .sum();
            let current: u128 = self
                .truth
                .lakes
                .iter()
                .map(|l| u128::from(l.stock.salts.amount(substance).0))
                .sum();
            salts_balanced &= initial
                + u128::from(ledger.salts_in.amount(substance).0)
                + u128::from(ledger.ocean_in.salts.amount(substance).0)
                + u128::from(ledger.river_samples_in.salts.amount(substance).0)
                == current
                    + u128::from(ledger.salts_extracted.amount(substance).0)
                    + u128::from(ledger.salts_spilled.amount(substance).0)
                    + u128::from(ledger.river_samples_extracted.salts.amount(substance).0);
            let initial: u128 = self
                .truth
                .deposits
                .iter()
                .map(|d| u128::from(d.initial_stock.amount(substance).0))
                .sum();
            let current: u128 = self
                .truth
                .deposits
                .iter()
                .map(|d| u128::from(d.stock.amount(substance).0))
                .sum();
            ore_balanced &= initial + u128::from(ledger.surface_solids_in.amount(substance).0)
                == current
                    + u128::from(ledger.ore_extracted.amount(substance).0)
                    + u128::from(ledger.surface_solids_extracted.amount(substance).0);
        }
        Ok(ConservationAudit {
            initial_water: WaterLiters(initial_water),
            current_water: WaterLiters(current_water),
            water_balanced,
            salts_balanced,
            ore_balanced,
        })
    }

    pub fn save_json(&self) -> Result<Vec<u8>, WorldError> {
        self.save_version(SAVE_VERSION)
    }
    /// The version 2 archive of this region, byte for byte as written before
    /// W4 (fixtures that compare with the pre-W4 implementation).
    #[doc(hidden)]
    pub fn save_json_legacy(&self) -> Result<Vec<u8>, WorldError> {
        crate::archive::legacy(|| self.save_version(LEGACY_SAVE_VERSION))
    }
    fn save_version(&self, version: u32) -> Result<Vec<u8>, WorldError> {
        #[derive(Serialize)]
        struct SaveOut<'a> {
            #[serde(skip_serializing_if = "Option::is_none")]
            ledger: Option<chemifacta_core::ledger::LedgerStamp>,
            version: u32,
            region: &'a Region,
        }
        let bytes = serde_json::to_vec(&SaveOut {
            ledger: (version == SAVE_VERSION).then(chemifacta_core::ledger::LedgerStamp::current),
            version,
            region: self,
        })
        .map_err(|e| WorldError::Invalid(e.to_string()))?;
        require(bytes.len() <= MAX_SAVE_BYTES, "save exceeds 32 MiB")?;
        Ok(bytes)
    }
    pub fn load_json(bytes: &[u8]) -> Result<Self, WorldError> {
        require(bytes.len() <= MAX_SAVE_BYTES, "save exceeds 32 MiB")?;
        let mut saved: Save =
            serde_json::from_slice(bytes).map_err(|e| WorldError::Invalid(e.to_string()))?;
        if saved.ledger.as_ref().is_some_and(|h| h.validate().is_err()) {
            return Err(WorldError::SaveVersion);
        }
        if saved.version != SAVE_VERSION && saved.version != LEGACY_SAVE_VERSION {
            return Err(WorldError::SaveVersion);
        }
        saved.region.validate()?;
        Ok(saved.region)
    }

    fn validate(&mut self) -> Result<(), WorldError> {
        self.truth.terrain.rebuild()?;
        require(
            self.truth.kind.generation_implemented()
                && self.truth.terrain.sea_level_mm.is_some()
                    == (self.truth.kind == RegionKind::CoastalPort),
            "region kind / open sea boundary",
        )?;
        let terrain = &self.truth.terrain;
        let climate = &self.truth.climate;
        require(
            (250_000..=330_000).contains(&climate.mean_temperature_millikelvin)
                && climate.seasonal_temperature_amplitude_millikelvin <= 20_000
                && climate.annual_precipitation_mm <= 5000
                && climate.annual_evaporation_mm <= 5000,
            "saved climate",
        )?;
        require(
            self.truth.lakes.len() == 1,
            "supports one closed basin lake",
        )?;
        let lake = self
            .truth
            .lakes
            .first()
            .ok_or(WorldError::Missing("lake"))?;
        require(
            lake.minimum == terrain.minimum()?,
            "lake must occupy basin minimum",
        )?;
        lake.stock.validate()?;
        lake.initial_stock.validate()?;
        terrain.lake_geometry(lake.stock.water)?;
        terrain.lake_geometry(lake.initial_stock.water)?;
        require(
            lake.precipitation_remainder < 365 && lake.evaporation_remainder < 365,
            "lake rate remainder",
        )?;
        let mut river_ids = BTreeSet::new();
        let mut catchment = 0_u64;
        for river in &self.truth.rivers {
            require(
                river_ids.insert(river.id)
                    && river.destination == lake.id
                    && !river.path.is_empty(),
                "river identifiers",
            )?;
            require(
                river.path.len() <= terrain.elevations_mm().len()
                    && river.path.last() == Some(&lake.minimum),
                "river endpoint",
            )?;
            require(
                terrain.downstream(river.catchment_outlet) == Some(lake.minimum)
                    && river.path.contains(&river.catchment_outlet),
                "tributary outlet",
            )?;
            require(
                river
                    .path
                    .iter()
                    .all(|c| terrain.elevation_mm(*c).is_some()),
                "river cells",
            )?;
            for pair in river.path.windows(2) {
                require(
                    terrain.downstream(pair[0]) == Some(pair[1]),
                    "river drainage path",
                )?;
            }
            require(
                river.runoff_per_mille <= 1000 && river.runoff_remainder < 365_000,
                "river runoff",
            )?;
            require(
                river
                    .weathering_mg_per_liter
                    .iter()
                    .all(|(s, c)| s.is_salt() && *c <= 1_000_000),
                "river source composition",
            )?;
            require(
                river
                    .solute_remainders
                    .iter()
                    .all(|(s, r)| *r < 1000 && river.weathering_mg_per_liter.contains_key(s)),
                "solute rate remainder",
            )?;
            river.last_daily_flow.validate()?;
            catchment = add(catchment, river.catchment_area_m2)?;
        }
        require(
            self.delegated_water.is_some() == self.delegated_initial_water.is_some(),
            "delegated initial lake geometry",
        )?;
        if let Some(water) = self.delegated_water {
            terrain.lake_geometry(water)?;
            require(
                lake.stock == WaterParcel::default()
                    && lake.initial_stock == WaterParcel::default(),
                "delegated lake must not retain physical stock",
            )?;
        }
        let initial_lake_area = terrain
            .lake_geometry(
                self.delegated_initial_water
                    .unwrap_or(lake.initial_stock.water),
            )?
            .surface_area_m2;
        require(
            catchment
                <= u64::from(terrain.extent_m())
                    .pow(2)
                    .saturating_sub(initial_lake_area),
            "overlapping catchment area",
        )?;
        if let Some(petroleum) = &self.petroleum {
            petroleum.validate()?;
        }
        let mut deposit_ids = BTreeSet::new();
        for deposit in &self.truth.deposits {
            require(deposit_ids.insert(deposit.id), "duplicate deposit")?;
            let cell = terrain
                .cell_at(deposit.position)
                .ok_or(WorldError::Missing("deposit position"))?;
            require(
                terrain
                    .geology_at(cell)
                    .is_some_and(|g| deposit.mineral.accepts_host(g)),
                "mineral host geology",
            )?;
            require(
                deposit.mineral != Mineral::Coal || deposit.depth_mm > 0,
                "buried coal",
            )?;
            require(
                deposit.model_uncertainty_ppm <= 1_000_000
                    && deposit.overburden_mm <= deposit.depth_mm
                    && (1..=10_000).contains(&deposit.surface_radius_m)
                    && deposit.hardness_mpa > 0,
                "deposit engineering/model inputs",
            )?;
            deposit.stock.validate()?;
            deposit.initial_stock.validate()?;
            for (&s, &mass) in deposit.stock.components() {
                require(
                    mass.0 <= deposit.initial_stock.amount(s).0,
                    "deposit stock exceeds initial",
                )?;
            }
        }
        require(
            self.truth.kind.has_hot_springs() == !self.truth.springs.is_empty(),
            "hot springs only in a volcanic field",
        )?;
        let mut spring_ids = BTreeSet::new();
        for spring in &self.truth.springs {
            let river = self
                .truth
                .rivers
                .iter()
                .find(|r| r.id == spring.river)
                .ok_or(WorldError::Missing("spring brook"))?;
            require(
                spring_ids.insert(spring.id)
                    && terrain.cell_at(spring.position) == river.path.first().copied()
                    && river.catchment_area_m2 == 0
                    && river.weathering_mg_per_liter == spring.mg_per_liter
                    && spring.discharge_liters_per_day > 0
                    && spring
                        .mg_per_liter
                        .iter()
                        .all(|(s, c)| s.is_salt() && *c <= 1_000_000),
                "hot spring / spring brook",
            )?;
        }
        let mut city_ids = BTreeSet::new();
        for city in &self.truth.cities {
            require(
                city_ids.insert(city.id) && terrain.cell_at(city.position).is_some(),
                "city identifiers/position",
            )?;
        }
        let mut sites = BTreeSet::new();
        for site in &self.truth.sites {
            require(
                sites.insert(site.id) && terrain.cell_at(site.position).is_some(),
                "site identifiers/position",
            )?;
            let unique: BTreeSet<_> = site.facility_ids.iter().collect();
            require(
                unique.len() == site.facility_ids.len(),
                "duplicate facility reference",
            )?;
        }
        let mut facilities = BTreeSet::new();
        for facility in &self.truth.facilities {
            require(
                facilities.insert(facility.id) && terrain.cell_at(facility.position).is_some(),
                "facility identifiers/position",
            )?;
            require(
                self.truth
                    .sites
                    .iter()
                    .any(|s| s.id == facility.site && s.facility_ids.contains(&facility.id)),
                "facility site reference",
            )?;
        }
        for site in &self.truth.sites {
            require(
                site.facility_ids.iter().all(|id| {
                    self.truth
                        .facilities
                        .iter()
                        .any(|f| f.id == *id && f.site == site.id)
                }),
                "missing facility",
            )?;
        }
        for inventory in [
            &self.truth.ledger.salts_in,
            &self.truth.ledger.salts_extracted,
            &self.truth.ledger.salts_spilled,
            &self.truth.ledger.ore_extracted,
            &self.truth.ledger.surface_solids_in,
            &self.truth.ledger.surface_solids_extracted,
        ] {
            inventory.validate()?;
        }
        self.truth.ledger.river_samples_in.validate()?;
        self.truth.ledger.ocean_in.validate()?;
        require(
            self.truth.terrain.sea_level_mm.is_some() || self.truth.ledger.ocean_in.water.0 == 0,
            "ocean inflow only through a sea boundary",
        )?;
        self.truth.ledger.river_samples_extracted.validate()?;
        require(
            self.truth.ledger.surface_solids_in == self.truth.ledger.surface_solids_extracted
                && self.truth.ledger.river_samples_in == self.truth.ledger.river_samples_extracted,
            "surface sample boundary transfers",
        )?;
        require(
            self.conservation_audit()?.is_balanced(),
            "world conservation ledger",
        )?;
        self.knowledge.validate()?;
        for report in self.knowledge.reports() {
            self.validate_survey_location(report)?;
        }
        self.validate_forest()?;
        Ok(())
    }
}

/// Standard seawater parcel for `water` litres of solvent water (g floor).
pub fn seawater(water: WaterLiters) -> Result<WaterParcel, WorldError> {
    let salts = MassInventory::new(
        crate::seawater_mg_per_kg_water()?
            .into_iter()
            .map(|(s, mg)| {
                Ok((
                    s,
                    Grams(narrow(u128::from(water.0) * u128::from(mg) / 1000)?),
                ))
            })
            .collect::<Result<Vec<_>, WorldError>>()?,
    )?;
    let parcel = WaterParcel { water, salts };
    parcel.validate()?;
    Ok(parcel)
}
