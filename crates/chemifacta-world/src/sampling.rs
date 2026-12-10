//! SX1 surface screening. These templates/footprints are fictional scenario
//! approximations, not chemical/geological reference data. See data/world/README.md.
use crate::*;

const RIVER_HALF_WIDTH_M: u32 = 8;

impl Region {
    /// Backend-only routing for a sampling command. Never send this classification
    /// (especially an undiscovered Deposit ID) straight to a player-facing DTO.
    /// Lake cells use the same flat-cell shoreline as M10. Channels are an 8 m
    /// half-width corridor around their existing cartographic polylines.
    pub fn surface_target(&self, position: Position) -> Result<SurveyTarget, WorldError> {
        let terrain = &self.truth.terrain;
        let cell = terrain
            .cell_at(position)
            .ok_or_else(|| WorldError::Invalid("position outside region".into()))?;
        let lake = &self.truth.lakes[0];
        let geometry = terrain.lake_geometry(self.lake_water_projection())?;
        if geometry.surface_area_m2 > 0
            && terrain
                .elevation_mm(cell)
                .is_some_and(|h| h < geometry.surface_elevation_mm)
        {
            return Ok(SurveyTarget::Lake(lake.id));
        }
        if let Some(river) = self
            .truth
            .rivers
            .iter()
            .filter(|river| river_contains(terrain, river, position))
            .min_by_key(|river| river.id)
        {
            return Ok(SurveyTarget::River(river.id));
        }
        if let Some(deposit) = self
            .truth
            .deposits
            .iter()
            .filter(|deposit| {
                deposit.contains_surface(position) && !deposit.stock.components().is_empty()
            })
            .min_by_key(|deposit| {
                (
                    u128::from(deposit.position.x_m.abs_diff(position.x_m)).pow(2)
                        + u128::from(deposit.position.z_m.abs_diff(position.z_m)).pow(2),
                    deposit.id,
                )
            })
        {
            return Ok(SurveyTarget::Deposit(deposit.id));
        }
        Ok(SurveyTarget::Surface(cell))
    }

    /// Take a small retained surface aliquot at any in-region position. The
    /// selected material determines which quantity is used (1..=1000 g solid or
    /// 1..=10 L water). Knowledge changes only after analyse + apply_survey.
    /// Failed commands leave both stocks and ledgers unchanged.
    ///
    /// Background soil/rock and standalone river throughflow are outside M10's
    /// finite stocks: their matched boundary import/export is recorded, never
    /// debited from a nearby deposit or the lake. Delegated water must instead
    /// be withdrawn from its real Environment owner and passed to
    /// surface_water_sample().
    pub fn sample_surface(
        &mut self,
        position: Position,
        solid: Grams,
        water: WaterLiters,
    ) -> Result<FieldSample, WorldError> {
        let target = self.surface_target(position)?;
        match target {
            SurveyTarget::Surface(cell) => {
                require((1..=1000).contains(&solid.0), "surface solid sample size")?;
                let geology = self
                    .truth
                    .terrain
                    .geology_at(cell)
                    .ok_or(WorldError::Missing("surface geology"))?;
                let ore = background_composition(geology)?.withdraw(solid)?;
                let mut ledger = self.truth.ledger.clone();
                ledger.surface_solids_in.credit(&ore)?;
                ledger.surface_solids_extracted.credit(&ore)?;
                let sample = FieldSample {
                    target,
                    position,
                    day: self.truth.day,
                    ore: Some(ore),
                    water: None,
                    surface: Some(SurfaceObservation::Ground(geology)),
                };
                sample.validate()?;
                self.truth.ledger = ledger;
                Ok(sample)
            }
            SurveyTarget::Deposit(id) => {
                require((1..=1000).contains(&solid.0), "surface solid sample size")?;
                let deposit = self
                    .truth
                    .deposits
                    .iter()
                    .find(|d| d.id == id)
                    .ok_or(WorldError::Missing("deposit"))?;
                let mineral = deposit.mineral;
                // A nearly exhausted indication still yields its final aliquot;
                // later visits observe background material instead of failing.
                let amount = Grams(solid.0.min(deposit.remaining()?.0));
                let mut sample = self.sample_ore(id, amount)?;
                sample.position = position;
                sample.surface = Some(SurfaceObservation::Ore(mineral));
                Ok(sample)
            }
            SurveyTarget::Lake(_) | SurveyTarget::River(_) => {
                require((1..=10).contains(&water.0), "surface water sample size")?;
                require(
                    !self.water_is_delegated(),
                    "water inventory delegated to environment",
                )?;
                match target {
                    SurveyTarget::Lake(id) => {
                        let mut sample = self.sample_brine(id, water)?;
                        sample.position = position;
                        sample.surface = Some(SurfaceObservation::Water);
                        Ok(sample)
                    }
                    SurveyTarget::River(id) => {
                        let river = self
                            .truth
                            .rivers
                            .iter()
                            .find(|river| river.id == id)
                            .ok_or(WorldError::Missing("river"))?;
                        // Existing M10 weathering concentrations are an annual
                        // mean boundary composition, including before day 1.
                        // No second river reservoir or extra lake inflow is made.
                        let salts = MassInventory::new(
                            river
                                .weathering_mg_per_liter
                                .iter()
                                .map(|(&s, &c)| {
                                    Ok((
                                        s,
                                        Grams(narrow(u128::from(c) * u128::from(water.0) / 1000)?),
                                    ))
                                })
                                .collect::<Result<Vec<_>, WorldError>>()?,
                        )?;
                        let parcel = WaterParcel { water, salts };
                        let sample = self.surface_water_sample(position, parcel.clone())?;
                        let mut ledger = self.truth.ledger.clone();
                        ledger.river_samples_in.credit(&parcel)?;
                        ledger.river_samples_extracted.credit(&parcel)?;
                        self.truth.ledger = ledger;
                        Ok(sample)
                    }
                    _ => unreachable!(),
                }
            }
        }
    }

    /// Wrap an already withdrawn external water parcel without extracting or
    /// copying any Region stock. Backend integration only: the caller must debit
    /// Environment once and retain this sample in its ownership/save audit.
    /// Neither raw composition nor hidden regional truth is returned to UI.
    pub fn surface_water_sample(
        &self,
        position: Position,
        parcel: WaterParcel,
    ) -> Result<FieldSample, WorldError> {
        let target = self.surface_target(position)?;
        require(
            matches!(target, SurveyTarget::Lake(_) | SurveyTarget::River(_)),
            "surface position is not water",
        )?;
        let sample = FieldSample {
            target,
            position,
            day: self.truth.day,
            ore: None,
            water: Some(parcel),
            surface: Some(SurfaceObservation::Water),
        };
        sample.validate()?;
        Ok(sample)
    }

    pub(crate) fn validate_survey_location(&self, report: &SurveyReport) -> Result<(), WorldError> {
        // Existing field/drilling evidence has its original acceptance rules.
        // New surface reports must refer to a real in-region sampling location.
        if report.surface.is_none() {
            return Ok(());
        }
        let cell = self
            .truth
            .terrain
            .cell_at(report.area.center)
            .ok_or_else(|| WorldError::Invalid("surface report outside region".into()))?;
        require(report.day <= self.truth.day, "surface report from future")?;
        require(
            match report.target {
                SurveyTarget::Surface(target) => target == cell,
                SurveyTarget::Deposit(id) => self
                    .truth
                    .deposits
                    .iter()
                    .any(|d| d.id == id && d.contains_surface(report.area.center)),
                SurveyTarget::Lake(id) => self.truth.lakes.iter().any(|l| l.id == id),
                SurveyTarget::River(id) => self.truth.rivers.iter().any(|r| {
                    r.id == id && river_contains(&self.truth.terrain, r, report.area.center)
                }),
            },
            "surface report target/location",
        )
    }
}

fn background_composition(geology: Geology) -> Result<MassInventory, WorldError> {
    // Six minimal fictional proxies using only M10's existing component set.
    // In particular SiO2 is a bookkeeping proxy for volcanic/sedimentary matrix,
    // not a claim that these rock types consist only of the named compounds.
    let entries = match geology {
        Geology::Evaporite => vec![
            (Substance::NaCl, Grams(550_000)),
            (Substance::Na2SO4, Grams(150_000)),
            (Substance::SiO2, Grams(300_000)),
        ],
        Geology::Alluvium => vec![
            (Substance::SiO2, Grams(700_000)),
            (Substance::CaCO3, Grams(300_000)),
        ],
        Geology::CarbonateHills => vec![
            (Substance::CaCO3, Grams(550_000)),
            (Substance::SiO2, Grams(450_000)),
        ],
        Geology::CoalBearingSediments => vec![
            (Substance::C, Grams(100_000)),
            (Substance::SiO2, Grams(900_000)),
        ],
        Geology::Sandstone => vec![
            (Substance::SiO2, Grams(900_000)),
            (Substance::CaCO3, Grams(100_000)),
        ],
        Geology::Volcanic => vec![
            (Substance::SiO2, Grams(980_000)),
            (Substance::S, Grams(20_000)),
        ],
        // GEO1d [provisional]: a granite's textbook mode by mass (quartz, potash feldspar,
        // sodic plagioclase counted as albite, white mica); no source gives this region's rock,
        // and a real granite's plagioclase carries calcium and its micas iron and magnesium
        // [simplification]. Replaces GEO1's quartz-and-kaolinite proxy.
        Geology::Granite => vec![
            (Substance::SiO2, Grams(300_000)),
            (Substance::Microcline, Grams(350_000)),
            (Substance::Albite, Grams(300_000)),
            (Substance::Muscovite, Grams(50_000)),
        ],
    };
    MassInventory::new(entries)
}

fn river_contains(terrain: &Terrain, river: &River, position: Position) -> bool {
    river.path.windows(2).any(|segment| {
        let (Some(a), Some(b)) = (terrain.position(segment[0]), terrain.position(segment[1]))
        else {
            return false;
        };
        let dx = i128::from(b.x_m) - i128::from(a.x_m);
        let dz = i128::from(b.z_m) - i128::from(a.z_m);
        let px = i128::from(position.x_m) - i128::from(a.x_m);
        let pz = i128::from(position.z_m) - i128::from(a.z_m);
        let length2 = dx * dx + dz * dz;
        let dot = px * dx + pz * dz;
        let radius2 = i128::from(RIVER_HALF_WIDTH_M).pow(2);
        if dot <= 0 {
            px * px + pz * pz <= radius2
        } else if dot >= length2 {
            (px - dx).pow(2) + (pz - dz).pow(2) <= radius2
        } else {
            (px * dz - pz * dx).pow(2) <= radius2 * length2
        }
    })
}

impl FieldSample {
    /// MET1b-2: a land sample as a composition-preserving metallurgy lot.
    /// MET1c: a land sample (ore or soil), not a water sample.
    pub fn is_land(&self) -> bool {
        self.ore.is_some()
    }

    /// A coal deposit's sample carries the deposit's measured seam mixture;
    /// other samples keep their minerals (hematite, quartz, calcite, pyrite,
    /// carbon, sulfur, pyrolusite, millerite). Water samples and other
    /// substances are refused.
    pub fn lot(
        &self,
        region: &Region,
    ) -> Result<chemifacta_core::metallurgy::lot::Lot, WorldError> {
        use chemifacta_core::{
            element::ElementTable,
            metallurgy::{
                lot::{Component, Lot, species_molar_mass, species_molar_mass_formula},
                thermo::Species,
            },
        };
        let ore = self
            .ore
            .as_ref()
            .ok_or_else(|| WorldError::Invalid("not a land sample".into()))?;
        let elements = ElementTable::builtin().map_err(|e| WorldError::Invalid(e.to_string()))?;
        let invalid = |e: chemifacta_core::metallurgy::Error| WorldError::Invalid(e.to_string());
        let kg = ore.total()?.0 as f64 / 1000.0;
        require(kg > 0.0, "empty sample")?;
        let mineral = match self.target {
            SurveyTarget::Deposit(id) => {
                if let Some(a) = region.coal_analysis(id, &elements)? {
                    let reported = a.carbon + a.hydrogen + a.oxygen + a.nitrogen + a.sulfur + a.ash;
                    let ash = region.coal_ash(id, &elements)?;
                    return crate::coal::coal_lot(&a, ash.as_ref(), kg / reported, &elements);
                }
                region
                    .truth
                    .deposits
                    .iter()
                    .find(|d| d.id == id)
                    .map(|d| d.mineral)
            }
            _ => None,
        };
        let material = match mineral {
            Some(Mineral::Hematite) => "material.hematite_ore",
            Some(Mineral::Pyrite) => "material.pyrite_ore",
            Some(Mineral::Limestone) => "material.limestone_ore",
            // ADV1f: the ores the dry-cell and nickel benches take.
            Some(Mineral::Pyrolusite) => "material.manganese_ore",
            Some(Mineral::Millerite) => "material.nickel_sulfide_ore",
            _ => "material.field_sample",
        };
        let mut components = Vec::new();
        for (substance, grams) in ore.components() {
            let kg = grams.0 as f64 / 1000.0;
            let phase = |species: Species| -> Result<Component, WorldError> {
                Ok(Component::Phase {
                    species,
                    mol: kg / species_molar_mass(species, &elements).map_err(invalid)?,
                })
            };
            let chemical = |record: &str, formula: &str| -> Result<Component, WorldError> {
                Ok(Component::Chemical {
                    record: record.into(),
                    formula: formula.into(),
                    phase: "s".into(),
                    mol: kg / species_molar_mass_formula(formula, &elements).map_err(invalid)?,
                })
            };
            components.push(match substance {
                Substance::Fe2O3 => phase(Species::Hematite)?,
                Substance::SiO2 => phase(Species::Quartz)?,
                Substance::Kaolinite => phase(Species::Kaolinite)?,
                Substance::Microcline => phase(Species::Microcline)?,
                Substance::Albite => phase(Species::Albite)?,
                Substance::Muscovite => phase(Species::Muscovite)?,
                Substance::CaCO3 => phase(Species::Calcite)?,
                Substance::C => phase(Species::Carbon)?,
                Substance::FeS2 => chemical("species.legacy_071", "FeS2")?,
                Substance::S => chemical("species.legacy_063", "S")?,
                Substance::Pyrolusite => chemical("substance.pyrolusite", "MnO2")?,
                Substance::Millerite => chemical("substance.millerite", "NiS")?,
                _ => {
                    return Err(WorldError::Invalid(
                        "sample component without a metallurgy lot mapping".into(),
                    ));
                }
            });
        }
        Ok(Lot::new(
            material,
            &format!("field-sample-day-{}", self.day),
            components,
        ))
    }
}
