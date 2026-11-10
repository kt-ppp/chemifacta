//! CH1a lead-chamber process flowsheet (sulfuric acid). Same generic
//! Flowsheet/SteadyState machinery as M12b; chemistry from
//! `chemifacta_core::sulfuric_acid`. Glover-type and Gay-Lussac-type towers
//! are optional, so all four configurations can be built and compared.
//!
//! Flows are mol/s. Reported masses are kg/day or kg per tonne of H2SO4
//! (100 % basis) in the product acid.

use std::collections::{BTreeMap, BTreeSet};

use chemifacta_core::{
    species::Phase,
    sulfuric_acid::{
        ChamberConditions, GloverConditions, NitrousAbsorberConditions, RoasterConditions,
        SulfurSource,
    },
};

use crate::{
    Dimensions, Flowsheet, MolarFlow, Node, ProcessError, ProcessModel, Scale, SolveOptions,
    SteadyState, Stream, Unit,
    chemical_unit::ChemicalUnit as C,
    model::{chemistry, fraction, require},
    soda::LocationLoad,
};

const SECONDS_PER_DAY: f64 = 86_400.0;

#[derive(Debug, Clone, PartialEq)]
pub struct LeadChamberSettings {
    pub source: SulfurSource,
    /// Sulfur content of the feed, kg S per day.
    pub sulfur_kg_per_day: f64,
    pub roaster: RoasterConditions,
    /// Fresh NaNO3 per 100 kg sulfur fed (kg/kg x 100).
    pub nitre_per_100_sulfur: f64,
    /// mol H2SO4 per mol NaNO3 charged to the nitre pot.
    pub nitre_acid_ratio: f64,
    /// H2SO4 mass fraction of the nitre-pot acid. The pot acid is an explicit
    /// feed (bought or taken from stock): a self-fed loop has the trivial
    /// zero steady state (no acid -> no nitre gas -> no acid).
    pub nitre_acid_mass_fraction: f64,
    pub chamber: ChamberConditions,
    pub glover: Option<GloverConditions>,
    pub absorber: Option<NitrousAbsorberConditions>,
    /// Fraction of the strong acid stream sent round the absorber.
    pub absorber_acid_fraction: f64,
    /// Fraction of the chamber acid run down the Glover tower; the rest
    /// bypasses it into the product (the tower's heat is finite).
    pub glover_feed_fraction: f64,
    /// Start-up nitre (per 100 S) used to build the circulating stock before
    /// the specified supply, when an absorber recycles nitrous gas. The
    /// recycle has two steady states (a starved chamber whose exit gas holds
    /// only NO cannot recover nitre); plants were started with extra nitre.
    pub startup_nitre_per_100_sulfur: f64,
}

impl LeadChamberSettings {
    /// Game defaults [暫定]: no towers, 8 kg nitre per 100 kg S, 1.2 m3
    /// chamber per kg S/day, 50 C, steam 4x theoretical. Not tuned to history.
    pub fn default_for(model: &ProcessModel, source: SulfurSource) -> Result<Self, ProcessError> {
        let sulfuric = model.sulfuric.as_ref().ok_or_else(|| {
            ProcessError::Invalid("lead chamber requires ProcessModel::lead_chamber".into())
        })?;
        let mut roaster = RoasterConditions::default_for(sulfuric);
        if source == SulfurSource::Sulfur {
            roaster.unburnt_pyrite_fraction = 0.0;
        }
        Ok(Self {
            source,
            sulfur_kg_per_day: 1000.0,
            roaster,
            nitre_per_100_sulfur: 8.0,
            nitre_acid_ratio: 1.0,
            nitre_acid_mass_fraction: 0.78,
            chamber: ChamberConditions {
                volume_m3: 1200.0,
                ..ChamberConditions::default()
            },
            glover: None,
            absorber: None,
            absorber_acid_fraction: 0.5,
            glover_feed_fraction: 1.0,
            startup_nitre_per_100_sulfur: 15.0,
        })
    }

    /// Same plant with a Glover-type tower and a 10 m packed absorber, 4 kg
    /// nitre per 100 kg S [暫定].
    pub fn with_towers(model: &ProcessModel, source: SulfurSource) -> Result<Self, ProcessError> {
        let sulfuric = model.sulfuric.as_ref().ok_or_else(|| {
            ProcessError::Invalid("lead chamber requires ProcessModel::lead_chamber".into())
        })?;
        Ok(Self {
            nitre_per_100_sulfur: 4.0,
            glover: Some(GloverConditions::default_for(sulfuric)),
            absorber: Some(NitrousAbsorberConditions::default()),
            glover_feed_fraction: 0.5,
            ..Self::default_for(model, source)?
        })
    }

    fn validate(&self) -> Result<(), ProcessError> {
        require(
            self.sulfur_kg_per_day.is_finite() && self.sulfur_kg_per_day > 0.0,
            "sulfur feed must be positive",
        )?;
        require(
            self.nitre_per_100_sulfur.is_finite()
                && (0.0..=100.0).contains(&self.nitre_per_100_sulfur)
                && self.nitre_acid_ratio.is_finite()
                && (0.0..=5.0).contains(&self.nitre_acid_ratio)
                && fraction(self.absorber_acid_fraction)
                && self.absorber_acid_fraction < 1.0
                && fraction(self.glover_feed_fraction)
                && self.startup_nitre_per_100_sulfur.is_finite()
                && (0.0..=100.0).contains(&self.startup_nitre_per_100_sulfur)
                && self.nitre_acid_mass_fraction.is_finite()
                && self.nitre_acid_mass_fraction > 0.0
                && self.nitre_acid_mass_fraction <= 1.0,
            "nitre 0-100 per 100 S, acid ratio 0-5, absorber acid fraction [0, 1), pot acid strength (0, 1]",
        )
    }

    /// mol S per second fed.
    pub fn sulfur_mol_s(&self, model: &ProcessModel) -> Result<f64, ProcessError> {
        Ok(self.sulfur_kg_per_day / SECONDS_PER_DAY / model.molar_mass("S")?)
    }
    pub fn nitre_mol_s(&self, model: &ProcessModel) -> Result<f64, ProcessError> {
        Ok(self.nitre_per_100_sulfur / 100.0 * self.sulfur_kg_per_day
            / SECONDS_PER_DAY
            / model.molar_mass("NaNO3")?)
    }

    pub fn flowsheet(&self, model: &ProcessModel) -> Result<Flowsheet, ProcessError> {
        self.validate()?;
        require(
            model.sulfuric.is_some(),
            "lead chamber requires ProcessModel::lead_chamber",
        )?;
        let mut nodes = Vec::new();
        let node = |id: &str, unit: Unit, inputs: &[&str], outputs: &[&str]| Node {
            id: id.into(),
            unit,
            dimensions: Dimensions::preset(Scale::Industry),
            inputs: inputs.iter().map(|s| s.to_string()).collect(),
            outputs: outputs.iter().map(|s| s.to_string()).collect(),
        };
        let s_mol = self.sulfur_mol_s(model)?;
        let mut feed = model.empty_stream();
        match self.source {
            SulfurSource::Sulfur => {
                feed.set_flow(model.species("S", Phase::Solid)?, MolarFlow(s_mol))?
            }
            SulfurSource::Pyrite => {
                feed.set_flow(model.species("FeS2", Phase::Solid)?, MolarFlow(s_mol / 2.0))?
            }
        }
        let nitre = self.nitre_mol_s(model)?;
        feed.set_flow(model.species("NaNO3", Phase::Solid)?, MolarFlow(nitre))?;
        nodes.push(node("sulfur-feed", Unit::Intake(feed), &[], &["feed"]));
        let pot_acid = nitre * self.nitre_acid_ratio;
        let sulfuric = model
            .sulfuric
            .as_ref()
            .ok_or_else(|| ProcessError::Invalid("lead chamber model".into()))?;
        let mut acid_feed = model.empty_stream();
        acid_feed.set_flow(model.species("H2SO4", Phase::Liquid)?, MolarFlow(pot_acid))?;
        acid_feed.set_flow(
            model.species("H2O", Phase::Liquid)?,
            MolarFlow(sulfuric.water_for_mass_fraction(pot_acid, self.nitre_acid_mass_fraction)),
        )?;
        nodes.push(node(
            "nitre-pot-acid",
            Unit::Intake(acid_feed),
            &[],
            &["nitre-acid"],
        ));
        nodes.push(node(
            "roaster",
            Unit::Chemical(C::Roaster {
                conditions: self.roaster,
            }),
            &["feed", "nitre-acid"],
            &["burner-gas", "residue"],
        ));
        let chamber = |gas: &str, liquid: &str, out_gas: &str| {
            node(
                "chamber",
                Unit::Chemical(C::LeadChamber {
                    conditions: self.chamber,
                }),
                &[gas, liquid],
                &[out_gas, "chamber-acid"],
            )
        };
        let split = |input: &str, product: &str| {
            node(
                "absorber-split",
                Unit::Split {
                    purge_fraction: 1.0 - self.absorber_acid_fraction,
                },
                &[input],
                &[product, "absorber-acid"],
            )
        };
        let glover_split = || {
            node(
                "glover-split",
                Unit::Split {
                    purge_fraction: self.glover_feed_fraction,
                },
                &["chamber-acid"],
                &["chamber-to-glover", "glover-bypass"],
            )
        };
        let product_mix = |glover_product: &str| {
            node(
                "product-mixer",
                Unit::Chemical(C::MixAt {
                    temperature: chemifacta_core::units::Temperature(298.15),
                }),
                &[glover_product, "glover-bypass"],
                &["product-acid"],
            )
        };
        // Product take-off: everything to the first port.
        let rename = |input: &str, output: &str| {
            node(
                "product-take-off",
                Unit::Split {
                    purge_fraction: 1.0,
                },
                &[input],
                &[output, "unused-acid"],
            )
        };
        let empty = || {
            node(
                "no-acid-feed",
                Unit::Intake(model.empty_stream()),
                &[],
                &["no-acid"],
            )
        };
        match (self.glover, self.absorber) {
            (None, None) => {
                nodes.push(empty());
                nodes.push(chamber("burner-gas", "no-acid", "exit-gas"));
                nodes.push(rename("chamber-acid", "product-acid"));
            }
            (Some(glover), None) => {
                nodes.push(node(
                    "glover",
                    Unit::Chemical(C::Glover { conditions: glover }),
                    &["burner-gas", "chamber-to-glover"],
                    &["glover-gas", "glover-acid"],
                ));
                nodes.push(empty());
                nodes.push(chamber("glover-gas", "no-acid", "exit-gas"));
                nodes.push(glover_split());
                nodes.push(product_mix("glover-acid"));
            }
            (Some(glover), Some(absorber)) => {
                nodes.push(node(
                    "glover",
                    Unit::Chemical(C::Glover { conditions: glover }),
                    &["burner-gas", "glover-feed"],
                    &["glover-gas", "glover-acid"],
                ));
                nodes.push(empty());
                nodes.push(chamber("glover-gas", "no-acid", "chamber-gas"));
                nodes.push(node(
                    "absorber",
                    Unit::Chemical(C::NitrousAbsorber {
                        conditions: absorber,
                    }),
                    &["chamber-gas", "absorber-acid"],
                    &["exit-gas", "nitrous-vitriol"],
                ));
                nodes.push(glover_split());
                nodes.push(node(
                    "acid-mixer",
                    Unit::Chemical(C::MixAt {
                        temperature: chemifacta_core::units::Temperature(298.15),
                    }),
                    &["chamber-to-glover", "nitrous-vitriol"],
                    &["glover-feed"],
                ));
                nodes.push(split("glover-acid", "glover-product"));
                nodes.push(product_mix("glover-product"));
            }
            (None, Some(absorber)) => {
                // Without a Glover tower the vitriol is run into the chamber,
                // where dilute acid releases the nitrous gas.
                nodes.push(chamber("burner-gas", "nitrous-vitriol", "chamber-gas"));
                nodes.push(node(
                    "absorber",
                    Unit::Chemical(C::NitrousAbsorber {
                        conditions: absorber,
                    }),
                    &["chamber-gas", "absorber-acid"],
                    &["exit-gas", "nitrous-vitriol"],
                ));
                nodes.push(split("chamber-acid", "product-acid"));
            }
        }
        Ok(Flowsheet { nodes })
    }

    pub fn solve(
        &self,
        model: &ProcessModel,
    ) -> Result<(Flowsheet, SteadyState, LeadChamberMetrics), ProcessError> {
        let graph = self.flowsheet(model)?;
        let options = SolveOptions {
            max_iterations: 5000,
            ..SolveOptions::default()
        };
        let state = if self.absorber.is_some()
            && self.startup_nitre_per_100_sulfur > self.nitre_per_100_sulfur
        {
            let startup = Self {
                nitre_per_100_sulfur: self.startup_nitre_per_100_sulfur,
                ..self.clone()
            };
            let warm = startup.flowsheet(model)?.solve(model, options)?;
            graph.solve_from(model, options, &warm.streams)?
        } else {
            graph.solve(model, options)?
        };
        let metrics = metrics(self, model, &graph, &state)?;
        Ok((graph, state, metrics))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LeadChamberMetrics {
    pub sulfur_mol_s: f64,
    /// Product H2SO4 / S fed: "硫酸になった割合" (the nitre-pot acid ends in
    /// the nitre cake, so all product H2SO4 comes from the sulfur).
    pub sulfur_to_acid_fraction: f64,
    /// (Product H2SO4 - all nitre-pot H2SO4 fed) / S fed.
    pub net_acid_yield_fraction: f64,
    pub nitre_pot_acid_kg_per_day: f64,
    pub product_acid_mass_fraction: f64,
    pub product_solution_kg_per_day: f64,
    pub product_h2so4_kg_per_day: f64,
    pub nitre_kg_per_day: f64,
    /// Fresh NaNO3 per 100 kg S (the input setting): "硝石の消費".
    pub nitre_per_100_sulfur: f64,
    /// N returned by the absorber as NaNO3-equivalent per 100 kg S.
    pub nitre_recycled_per_100_sulfur: f64,
    /// Absorber captured N / N in its inlet gas; None without absorber.
    pub nox_recovery_fraction: Option<f64>,
    pub exit_so2_kg_per_day: f64,
    pub exit_no_kg_per_day: f64,
    pub exit_no2_kg_per_day: f64,
    /// NO + NO2 expressed as NO2 mass, kg/day.
    pub exit_nox_as_no2_kg_per_day: f64,
    /// N2O from the empirical chamber reduction (CH1a.1), kg/day.
    pub exit_n2o_kg_per_day: f64,
    pub residue_kg_per_day: f64,
    pub cinder_kg_per_day: f64,
    pub nitre_cake_kg_per_day: f64,
    pub steam_water_kg_per_day: f64,
    pub air_kg_per_day: f64,
    pub chamber_acid_mass_fraction: Option<f64>,
    pub chamber_residence_time_s: f64,
    pub chamber_crystals_kg_per_day: f64,
    /// Water short: nitrosylsulfuric acid accumulates ("白い結晶").
    pub water_short: bool,
    pub glover_acid_mass_fraction: Option<f64>,
    pub steam_raising_kw: f64,
    pub heat_rejected_kw: f64,
    pub raw_materials_kg_per_t: BTreeMap<String, f64>,
    pub byproducts_kg_per_t: BTreeMap<String, f64>,
    pub location_loads: Vec<LocationLoad>,
    pub iterations: usize,
    pub warnings: Vec<String>,
}

fn metrics(
    settings: &LeadChamberSettings,
    model: &ProcessModel,
    graph: &Flowsheet,
    state: &SteadyState,
) -> Result<LeadChamberMetrics, ProcessError> {
    let sulfuric = model
        .sulfuric
        .as_ref()
        .ok_or_else(|| ProcessError::Invalid("lead chamber model".into()))?;
    let stream = |id: &str| {
        state
            .streams
            .get(id)
            .ok_or_else(|| ProcessError::Invalid(format!("missing stream {id}")))
    };
    let mol = |s: &Stream, f: &str, p: Phase| -> Result<f64, ProcessError> {
        Ok(s.rates.amount(&model.species(f, p)?).0)
    };
    let kg_day = |s: &Stream, f: &str, p: Phase| -> Result<f64, ProcessError> {
        Ok(mol(s, f, p)? * model.molar_mass(f)? * SECONDS_PER_DAY)
    };
    let (l, g, s) = (Phase::Liquid, Phase::Gas, Phase::Solid);
    let s_mol = settings.sulfur_mol_s(model)?;
    let product = stream("product-acid")?;
    let nitre_acid = stream("nitre-acid")?;
    let exit = stream("exit-gas")?;
    let residue = stream("residue")?;
    let product_h2so4 = mol(product, "H2SO4", l)?;
    // The pot acid ends in the nitre cake, so product H2SO4 is all from S.
    let pot_h2so4 = mol(nitre_acid, "H2SO4", l)?;
    let chamber_acid = stream("chamber-acid")?;
    let unit = |id: &str| {
        state
            .units
            .get(id)
            .ok_or_else(|| ProcessError::Invalid(format!("missing unit {id}")))
    };
    let chamber = unit("chamber")?;
    let steam = chamber
        .source_feed
        .as_ref()
        .map_or(Ok(0.0), |f| mol(f, "H2O", l))?;
    let air = unit("roaster")?
        .source_feed
        .as_ref()
        .ok_or_else(|| ProcessError::Invalid("roaster air".into()))?;
    let (nox_recovery_fraction, recycled_n) = if settings.absorber.is_some() {
        let inlet = stream("chamber-gas")?;
        let n_in = mol(inlet, "NO", g)? + mol(inlet, "NO2", g)?;
        let n_out = mol(exit, "NO", g)? + mol(exit, "NO2", g)?;
        let captured = n_in - n_out;
        (
            Some(if n_in > 0.0 { captured / n_in } else { 0.0 }),
            captured,
        )
    } else {
        (None, 0.0)
    };
    let per_100 = |n_mol_s: f64| -> Result<f64, ProcessError> {
        Ok(
            n_mol_s * model.molar_mass("NaNO3")? * SECONDS_PER_DAY / settings.sulfur_kg_per_day
                * 100.0,
        )
    };
    let chamber_crystals = kg_day(chamber_acid, "NOHSO4", s)?;
    let product_mass = product.mass_flow(model)?.0 * SECONDS_PER_DAY;
    let product_kg = product_h2so4 * model.molar_mass("H2SO4")? * SECONDS_PER_DAY;
    let per_t = if product_kg > 0.0 {
        1000.0 / product_kg
    } else {
        0.0
    };
    let mut raw = BTreeMap::new();
    let feed_s = stream("feed")?;
    raw.insert(
        "sulfur-source".into(),
        (kg_day(feed_s, "S", s)? + kg_day(feed_s, "FeS2", s)?) * per_t,
    );
    raw.insert("NaNO3".into(), kg_day(feed_s, "NaNO3", s)? * per_t);
    raw.insert(
        "nitre-pot-acid".into(),
        nitre_acid.mass_flow(model)?.0 * SECONDS_PER_DAY * per_t,
    );
    raw.insert(
        "air".into(),
        air.mass_flow(model)?.0 * SECONDS_PER_DAY * per_t,
    );
    raw.insert(
        "steam-water".into(),
        steam * model.molar_mass("H2O")? * SECONDS_PER_DAY * per_t,
    );
    let mut by = BTreeMap::new();
    by.insert("SO2-emission".into(), kg_day(exit, "SO2", g)? * per_t);
    by.insert("NO-emission".into(), kg_day(exit, "NO", g)? * per_t);
    by.insert("NO2-emission".into(), kg_day(exit, "NO2", g)? * per_t);
    by.insert("N2O-emission".into(), kg_day(exit, "N2O", g)? * per_t);
    by.insert(
        "cinder".into(),
        (kg_day(residue, "Fe2O3", s)? + kg_day(residue, "FeS2", s)?) * per_t,
    );
    by.insert("nitre-cake".into(), kg_day(residue, "NaHSO4", s)? * per_t);
    by.insert("product-solution".into(), product_mass * per_t);
    let consumed: BTreeSet<_> = graph.nodes.iter().flat_map(|n| &n.inputs).collect();
    let mut location_loads = Vec::new();
    let per_t_s = per_t * SECONDS_PER_DAY;
    for node in &graph.nodes {
        let u = unit(&node.id)?;
        if let Some(feed) = &u.source_feed
            && !feed.rates.amounts().is_empty()
        {
            let port = match node.id.as_str() {
                "roaster" => "roaster:air".to_string(),
                "chamber" => "chamber:steam-water".to_string(),
                _ => format!("{}:feed", node.id),
            };
            location_loads.push(load(model, port, true, feed, per_t_s)?);
        }
        for id in &node.outputs {
            if !consumed.contains(id) {
                location_loads.push(load(model, id.clone(), false, stream(id)?, per_t_s)?);
            }
        }
    }
    let mut warnings: Vec<String> = Vec::new();
    for u in state.units.values() {
        for w in &u.warnings {
            if !warnings.contains(w) {
                warnings.push(w.clone());
            }
        }
    }
    let exit_no = kg_day(exit, "NO", g)?;
    let exit_no2 = kg_day(exit, "NO2", g)?;
    let steam_raising_kw = chamber.external_heat.0 / 1000.0;
    let heat_rejected_kw = state.units.values().map(|u| u.rejected_heat.0).sum::<f64>() / 1000.0;
    let result = LeadChamberMetrics {
        sulfur_mol_s: s_mol,
        sulfur_to_acid_fraction: product_h2so4 / s_mol,
        net_acid_yield_fraction: (product_h2so4 - pot_h2so4) / s_mol,
        nitre_pot_acid_kg_per_day: nitre_acid.mass_flow(model)?.0 * SECONDS_PER_DAY,
        product_acid_mass_fraction: sulfuric.acid_mass_fraction(&product.rates).unwrap_or(0.0),
        product_solution_kg_per_day: product_mass,
        product_h2so4_kg_per_day: product_kg,
        nitre_kg_per_day: kg_day(feed_s, "NaNO3", s)?,
        nitre_per_100_sulfur: settings.nitre_per_100_sulfur,
        nitre_recycled_per_100_sulfur: per_100(recycled_n)?,
        nox_recovery_fraction,
        exit_so2_kg_per_day: kg_day(exit, "SO2", g)?,
        exit_no_kg_per_day: exit_no,
        exit_no2_kg_per_day: exit_no2,
        exit_nox_as_no2_kg_per_day: (mol(exit, "NO", g)? + mol(exit, "NO2", g)?)
            * model.molar_mass("NO2")?
            * SECONDS_PER_DAY,
        exit_n2o_kg_per_day: kg_day(exit, "N2O", g)?,
        residue_kg_per_day: residue.mass_flow(model)?.0 * SECONDS_PER_DAY,
        cinder_kg_per_day: kg_day(residue, "Fe2O3", s)? + kg_day(residue, "FeS2", s)?,
        nitre_cake_kg_per_day: kg_day(residue, "NaHSO4", s)?,
        steam_water_kg_per_day: steam * model.molar_mass("H2O")? * SECONDS_PER_DAY,
        air_kg_per_day: air.mass_flow(model)?.0 * SECONDS_PER_DAY,
        chamber_acid_mass_fraction: sulfuric.acid_mass_fraction(&chamber_acid.rates),
        chamber_residence_time_s: chamber.residence_time_s.unwrap_or(0.0),
        chamber_crystals_kg_per_day: chamber_crystals,
        water_short: chamber_crystals > 0.0,
        glover_acid_mass_fraction: if settings.glover.is_some() {
            sulfuric.acid_mass_fraction(&stream("glover-acid")?.rates)
        } else {
            None
        },
        steam_raising_kw,
        heat_rejected_kw,
        raw_materials_kg_per_t: raw,
        byproducts_kg_per_t: by,
        location_loads,
        iterations: state.iterations,
        warnings,
    };
    require(
        result.sulfur_to_acid_fraction.is_finite()
            && result.product_solution_kg_per_day.is_finite(),
        "lead chamber metrics overflow",
    )?;
    Ok(result)
}

fn load(
    model: &ProcessModel,
    port: String,
    incoming: bool,
    stream: &Stream,
    per_t_s: f64,
) -> Result<LocationLoad, ProcessError> {
    let mut species_kg_per_t_product = BTreeMap::new();
    for (s, n) in stream.rates.amounts() {
        let mw = s
            .formula()
            .molar_mass(&model.elements)
            .map_err(chemistry)?
            .0;
        species_kg_per_t_product.insert(s.clone(), n.0 * mw * per_t_s);
    }
    Ok(LocationLoad {
        transport_required: !port.ends_with(":air") && port != "exit-gas",
        port,
        incoming,
        mass_kg_per_t_product: stream.mass_flow(model)?.0 * per_t_s,
        species_kg_per_t_product,
    })
}
