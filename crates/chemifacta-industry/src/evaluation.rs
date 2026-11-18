use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use chemifacta_logistics::{
    Catalog, DailyFlow, FlowDirection, FreightRequest, Grams, LogisticsError, Network, NodeId,
    RouteMetric, SiteEvaluation,
};
use chemifacta_process::{
    ProcessModel,
    soda::{LocationLoad, SodaMetrics, SodaRoute, SodaSettings},
    unit::Balance,
};
use chemifacta_world::{
    DepositId, LakeId, PlayerKnowledge, Position, Property, Substance, SurveyTarget,
};

use crate::{AcidSupply, AcidSynthesis, Costs, IndustryError, require};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Material {
    Salt,
    Brine,
    Limestone,
    ReducingCarbon,
    FuelCarbon,
    Water,
    SulfuricAcid,
    Sulfur,
    Ammonia,
    CarbonDioxide,
    Product,
    SolidWaste,
    LiquidWaste,
    RecoveredAcid,
    /// CH1b: pyrite ore (FeS2), a sulfur source of the lead-chamber process.
    Pyrite,
    /// CH1b: soda nitre (NaNO3), from a nitratine deposit or a city merchant.
    Nitre,
}
impl Material {
    pub fn cargo(self) -> &'static str {
        match self {
            Self::Sulfur => "sulfur",
            Self::Salt => "salt",
            Self::Brine => "brine",
            Self::Limestone => "limestone",
            Self::ReducingCarbon | Self::FuelCarbon => "coal",
            Self::Water => "water",
            Self::SulfuricAcid => "sulfuric_acid",
            Self::RecoveredAcid => "recovered_hydrochloric_acid",
            Self::Ammonia => "ammonia_pressure",
            Self::CarbonDioxide => "carbon_dioxide",
            Self::Product => "soda_ash",
            Self::SolidWaste => "soda_residue",
            Self::LiquidWaste => "soda_effluent",
            Self::Pyrite => "pyrite",
            Self::Nitre => "sodium_nitrate",
        }
    }
    pub fn direction(self) -> FlowDirection {
        match self {
            Self::Product | Self::SolidWaste | Self::LiquidWaste | Self::RecoveredAcid => {
                FlowDirection::Shipment
            }
            _ => FlowDirection::Procurement,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin {
    /// Only assayed principal-component content makes a deposit eligible.
    Deposit(DepositId),
    /// Brine/salt require both a NaCl assay and bulk salinity; purification is external.
    Lake(LakeId),
    /// A mapped river intake or a publicly known city/treatment terminal.
    Public,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Terminal {
    pub material: Material,
    pub node: NodeId,
    pub origin: Origin,
}
impl Terminal {
    pub fn known(&self, knowledge: &PlayerKnowledge) -> bool {
        let (target, substance) = match self.origin {
            // SALT1b-2: the city merchant's salt is public.
            Origin::Public => {
                return !matches!(
                    self.material,
                    Material::Brine
                        | Material::Limestone
                        | Material::Sulfur
                        | Material::ReducingCarbon
                        | Material::FuelCarbon
                        | Material::Pyrite
                );
            }
            // OPS1: a factory's water intake on a mapped lake or sea shore.
            Origin::Lake(_) if self.material == Material::Water => return true,
            Origin::Lake(id) if matches!(self.material, Material::Brine | Material::Salt) => {
                return knowledge
                    .estimate(SurveyTarget::Lake(id), Property::BulkSaltMgPerWaterLiter)
                    .is_some_and(|e| e.value > 0)
                    && knowledge
                        .estimate(
                            SurveyTarget::Lake(id),
                            Property::MassFractionPpm(Substance::NaCl),
                        )
                        .is_some_and(|e| e.value > 0);
            }
            Origin::Deposit(id) if self.material == Material::Sulfur => {
                (SurveyTarget::Deposit(id), Substance::S)
            }
            Origin::Deposit(id) if self.material == Material::Limestone => {
                (SurveyTarget::Deposit(id), Substance::CaCO3)
            }
            // CH1b: an assayed pyrite or nitratine deposit.
            Origin::Deposit(id) if self.material == Material::Pyrite => {
                (SurveyTarget::Deposit(id), Substance::FeS2)
            }
            Origin::Deposit(id) if self.material == Material::Nitre => {
                (SurveyTarget::Deposit(id), Substance::NaNO3)
            }
            Origin::Deposit(id)
                if matches!(
                    self.material,
                    Material::ReducingCarbon | Material::FuelCarbon
                ) =>
            {
                (SurveyTarget::Deposit(id), Substance::C)
            }
            _ => return false,
        };
        knowledge
            .estimate(target, Property::MassFractionPpm(substance))
            .is_some_and(|e| e.value > 0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Demand {
    pub material: Material,
    pub mass_kg_per_t: f64,
    /// Every transported process boundary is assigned exactly once.
    pub boundary_ports: Vec<String>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessPlan {
    pub route: SodaRoute,
    pub settings: SodaSettings,
    pub metrics: SodaMetrics,
    pub balance: Balance,
    pub all_unit_balances_close: bool,
    pub demands: Vec<Demand>,
    pub acid_supply: AcidSupply,
    pub acid_synthesis: Option<AcidSynthesis>,
}
impl ProcessPlan {
    pub fn solve(
        model: &ProcessModel,
        route: SodaRoute,
        settings: SodaSettings,
    ) -> Result<Self, IndustryError> {
        let (graph, state, metrics) = settings.solve(model, route)?;
        require(
            state.balance.closes(1e-8, 1e-8),
            "process boundary does not close",
        )?;
        let mut all_unit_balances_close = true;
        for node in &graph.nodes {
            let inputs: Vec<_> = node
                .inputs
                .iter()
                .map(|p| state.streams[p].clone())
                .collect();
            all_unit_balances_close &= state.units[&node.id]
                .balance(model, &inputs)?
                .closes(1e-8, 1e-8);
        }
        require(
            all_unit_balances_close,
            "process unit balance does not close",
        )?;
        let mut grouped: BTreeMap<Material, Demand> = BTreeMap::new();
        for load in &metrics.location_loads {
            if !load.transport_required || load.mass_kg_per_t_product == 0.0 {
                continue;
            }
            let material = classify(route, load)?;
            let demand = grouped.entry(material).or_insert(Demand {
                material,
                mass_kg_per_t: 0.0,
                boundary_ports: Vec::new(),
            });
            demand.mass_kg_per_t += load.mass_kg_per_t_product;
            demand.boundary_ports.push(load.port.clone());
        }
        Ok(Self {
            route,
            settings,
            balance: state.balance,
            all_unit_balances_close,
            demands: grouped.into_values().collect(),
            metrics,
            acid_supply: if route == SodaRoute::Leblanc {
                AcidSupply::Purchased
            } else {
                AcidSupply::NotRequired
            },
            acid_synthesis: None,
        })
    }
}
impl ProcessPlan {
    /// Replace purchased acid with an explicitly closed upstream synthesis.
    /// Original M12b metrics stay inspectable; upstream boundaries are separate.
    pub fn with_onsite_acid(mut self, model: &ProcessModel) -> Result<Self, IndustryError> {
        require(
            self.route == SodaRoute::Leblanc && self.acid_synthesis.is_none(),
            "local acid only for an unadapted Leblanc plan",
        )?;
        let acid = AcidSynthesis::evaluate(model, self.metrics.raw_materials_kg_per_t["H2SO4"])?;
        self.demands
            .retain(|d| d.material != Material::SulfuricAcid);
        self.demands.push(Demand {
            material: Material::Sulfur,
            mass_kg_per_t: acid.sulfur_kg_per_t,
            boundary_ports: vec!["onsite-acid:sulfur".into()],
        });
        if let Some(water) = self
            .demands
            .iter_mut()
            .find(|d| d.material == Material::Water)
        {
            water.mass_kg_per_t += acid.water_kg_per_t;
            water.boundary_ports.push("onsite-acid:water".into());
        } else {
            self.demands.push(Demand {
                material: Material::Water,
                mass_kg_per_t: acid.water_kg_per_t,
                boundary_ports: vec!["onsite-acid:water".into()],
            });
        }
        self.demands.sort_by_key(|d| d.material);
        self.acid_supply = AcidSupply::OnsiteSulfur;
        self.acid_synthesis = Some(acid);
        Ok(self)
    }
}

pub fn classify(route: SodaRoute, load: &LocationLoad) -> Result<Material, IndustryError> {
    let port = load.port.as_str();
    let material = if load.incoming {
        if port.ends_with(":fuel") {
            Material::FuelCarbon
        } else {
            match port {
                "salt-intake:feed" if route == SodaRoute::Solvay => Material::Brine,
                "raw-brine-intake:feed" => Material::Brine,
                "salt-intake:feed" => Material::Salt,
                "brine-water-intake:feed" => Material::Brine,
                // SALT1b-3: an ammonia works dissolving solid salt.
                "salt-dissolver:feed" => Material::Salt,
                "dissolving-water-intake:feed" => Material::Water,
                "limestone-intake:feed" => Material::Limestone,
                "reducing-carbon-intake:feed" => Material::ReducingCarbon,
                "sulfuric-acid-intake:feed" => Material::SulfuricAcid,
                "ammonia-makeup:feed" => Material::Ammonia,
                "co2-makeup:feed" => Material::CarbonDioxide,
                "hcl-water-intake:feed"
                | "leach-water-intake:feed"
                | "slaking-water-intake:feed"
                | "ammonia-stripper:feed"
                | "purification-wash-water-intake:feed" => Material::Water,
                _ => {
                    return Err(IndustryError::Invalid(format!(
                        "unmapped incoming boundary: {port}"
                    )));
                }
            }
        }
    } else {
        match port {
            "product" => Material::Product,
            "cas-residue" | "crystallizer-residue" => Material::SolidWaste,
            "cacl2-effluent" | "calciner-water" | "purification-sludge" => Material::LiquidWaste,
            "hydrochloric-acid" => Material::RecoveredAcid,
            // These must have an explicit destination if a nonzero surplus occurs.
            "ammonia-surplus" => Material::Ammonia,
            "co2-surplus" => Material::CarbonDioxide,
            _ => {
                return Err(IndustryError::Invalid(format!(
                    "unmapped outgoing boundary: {port}"
                )));
            }
        }
    };
    // A nonzero gaseous surplus must not accidentally be treated as procurement.
    require(
        load.incoming == (material.direction() == FlowDirection::Procurement),
        "unsupported nonzero surplus boundary",
    )?;
    Ok(material)
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransportContribution {
    pub demand: Demand,
    pub counterparty: NodeId,
    pub flow: DailyFlow,
    pub distance_km: f64,
    pub cost_per_t: f64,
    pub energy_gj_per_t: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct CandidateEvaluation {
    pub acid_supply: AcidSupply,
    pub acid_rejected_heat_upper_bound_gj_per_t: f64,
    pub site: NodeId,
    pub position: Position,
    pub route: SodaRoute,
    /// Additive decomposition: raw materials, fuel, makeup, waste, heat, freight.
    pub costs: BTreeMap<String, f64>,
    pub total_cost_per_t: f64,
    pub transport: Vec<TransportContribution>,
    pub logistics: SiteEvaluation,
    pub product_t_per_day: f64,
    pub fuel_energy_gj_per_t: f64,
    pub external_heating_gj_per_t: f64,
    pub transport_energy_gj_per_t: f64,
    pub total_energy_gj_per_t: f64,
    /// Process CO2, HCl, NH3 loss, etc.; no invented transport emissions factor.
    pub process_byproducts_kg_per_t: BTreeMap<String, f64>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct RejectedCandidate {
    pub site: NodeId,
    pub reason: String,
}
#[derive(Debug, Clone, PartialEq)]
pub struct EvaluationSet {
    pub candidates: Vec<CandidateEvaluation>,
    pub rejected: Vec<RejectedCandidate>,
}
impl EvaluationSet {
    pub fn best(&self) -> Option<&CandidateEvaluation> {
        self.candidates.first()
    }
}

pub struct Evaluator<'a> {
    pub network: &'a Network,
    pub catalog: &'a Catalog,
    pub knowledge: &'a PlayerKnowledge,
    pub terminals: &'a [Terminal],
    pub costs: &'a Costs,
    /// Evaluate steady production at this throughput, normalize all results to 1 t.
    pub product_t_per_day: f64,
}
impl Evaluator<'_> {
    pub fn evaluate(
        &self,
        plan: &ProcessPlan,
        candidates: &[NodeId],
    ) -> Result<EvaluationSet, IndustryError> {
        self.costs.validate()?;
        require(
            self.product_t_per_day.is_finite()
                && self.product_t_per_day > 0.0
                && self.product_t_per_day <= 1e6,
            "production rate",
        )?;
        require(!candidates.is_empty(), "no candidate sites")?;
        let sites: BTreeSet<_> = candidates.iter().copied().collect();
        require(sites.len() == candidates.len(), "duplicate candidate site")?;
        for site in &sites {
            require(
                self.network.nodes().contains_key(site),
                "missing candidate node",
            )?;
        }
        for terminal in self.terminals {
            require(
                self.network.nodes().contains_key(&terminal.node),
                "missing terminal node",
            )?;
            self.catalog.cargo(terminal.material.cargo())?;
        }
        let mut result = EvaluationSet {
            candidates: Vec::new(),
            rejected: Vec::new(),
        };
        for site in sites {
            match self.evaluate_one(plan, site) {
                Ok(e) => result.candidates.push(e),
                Err(IndustryError::Logistics(LogisticsError::NoRoute)) => result.rejected.push(RejectedCandidate { site, reason: "no known supplier/destination or insufficient compatible route capacity".into() }),
                Err(e) => return Err(e),
            }
        }
        result.candidates.sort_by(|a, b| {
            a.total_cost_per_t
                .total_cmp(&b.total_cost_per_t)
                .then(a.site.cmp(&b.site))
        });
        Ok(result)
    }
    /// The daily freight of `demands` at `site`: the nearest known source or
    /// destination of each material (a terminal at the site itself first).
    fn freight(
        &self,
        demands_in: &[Demand],
        site: NodeId,
    ) -> Result<(Vec<DailyFlow>, Vec<Demand>, SiteEvaluation), IndustryError> {
        let mut flows = Vec::new();
        let mut demands = Vec::new();
        for demand in demands_in {
            let grams = demand.mass_kg_per_t * 1000.0 * self.product_t_per_day;
            require(
                grams.is_finite() && grams > 0.0 && grams.ceil() <= 1e15,
                "freight mass range",
            )?;
            let suppliers: Vec<_> = self
                .terminals
                .iter()
                .filter(|t| t.material == demand.material && t.known(self.knowledge))
                .collect();
            // A known terminal at this node is an exact distance-zero lower
            // bound. Avoid searching every other on-site disposal alternative.
            let mut selected = suppliers
                .iter()
                .any(|t| t.node == site)
                .then_some((0, site));
            if selected.is_none() {
                for terminal in suppliers {
                    let (from, to) = match demand.material.direction() {
                        FlowDirection::Procurement => (terminal.node, site),
                        FlowDirection::Shipment => (site, terminal.node),
                    };
                    let request = FreightRequest {
                        from,
                        to,
                        cargo: demand.material.cargo().into(),
                        amount: Grams(grams.ceil() as u64),
                        metric: RouteMetric::Distance,
                    };
                    match self.network.route(self.catalog, &request) {
                        Ok(q) => {
                            let key = (q.length_mm, terminal.node);
                            if selected.is_none_or(|old| key < old) {
                                selected = Some(key);
                            }
                        }
                        Err(LogisticsError::NoRoute) => {}
                        Err(e) => return Err(e.into()),
                    }
                }
            }
            let (_, counterparty) = selected.ok_or(LogisticsError::NoRoute)?;
            flows.push(DailyFlow {
                id: format!("{:?}", demand.material),
                counterparty,
                direction: demand.material.direction(),
                cargo: demand.material.cargo().into(),
                grams_per_day: Grams(grams.ceil() as u64),
            });
            demands.push(demand.clone());
        }
        let logistics = self.network.evaluate_site(self.catalog, site, &flows)?;
        Ok((flows, demands, logistics))
    }
    /// Resolve freight flows, per-tonne transport contributions, and logistics
    /// evaluation for `demands_in` at `site`.
    pub fn evaluate_demands(
        &self,
        demands_in: &[Demand],
        site: NodeId,
    ) -> Result<(Position, Vec<TransportContribution>, SiteEvaluation), IndustryError> {
        let (flows, demands, logistics) = self.freight(demands_in, site)?;
        let mut transport = Vec::with_capacity(demands.len());
        for (flow, demand) in flows.into_iter().zip(demands) {
            let quote = &logistics.routes[&flow.id];
            let cost_per_t = quote.cost_microcredits as f64 / 1e6 / self.product_t_per_day;
            transport.push(TransportContribution {
                demand,
                counterparty: flow.counterparty,
                flow,
                distance_km: quote.length_mm as f64 / 1e6,
                cost_per_t,
                energy_gj_per_t: quote.energy_joules as f64 / 1e9 / self.product_t_per_day,
            });
        }
        Ok((self.network.nodes()[&site].position, transport, logistics))
    }
    fn evaluate_one(
        &self,
        plan: &ProcessPlan,
        site: NodeId,
    ) -> Result<CandidateEvaluation, IndustryError> {
        let (position, transport, logistics) = self.evaluate_demands(&plan.demands, site)?;
        let mut costs = quantity_costs(plan, self.costs);
        for t in &transport {
            *costs
                .entry(format!("transport:{:?}", t.demand.material))
                .or_default() += t.cost_per_t;
        }
        let total_cost_per_t: f64 = costs.values().sum();
        require(total_cost_per_t.is_finite(), "total cost overflow")?;
        let transport_energy_gj_per_t =
            logistics.energy_joules_per_day as f64 / 1e9 / self.product_t_per_day;
        Ok(CandidateEvaluation {
            acid_supply: plan.acid_supply,
            acid_rejected_heat_upper_bound_gj_per_t: plan
                .acid_synthesis
                .as_ref()
                .map_or(0.0, |a| a.rejected_heat_upper_bound_gj_per_t),
            site,
            position,
            route: plan.route,
            costs,
            total_cost_per_t,
            transport,
            logistics,
            product_t_per_day: self.product_t_per_day,
            fuel_energy_gj_per_t: plan.metrics.fuel_energy_gj_per_t,
            external_heating_gj_per_t: plan.metrics.external_heating_gj_per_t,
            transport_energy_gj_per_t,
            total_energy_gj_per_t: plan.metrics.fuel_energy_gj_per_t
                + plan.metrics.external_heating_gj_per_t
                + transport_energy_gj_per_t,
            process_byproducts_kg_per_t: plan.metrics.byproducts_kg_per_t.clone(),
        })
    }
}
/// CH1b: one candidate site of a lead-chamber works, per tonne of H2SO4
/// (100 % basis) in the product acid.
#[derive(Debug, Clone, PartialEq)]
pub struct LeadChamberCandidate {
    pub site: NodeId,
    pub position: Position,
    /// Additive decomposition: raw materials, heat, waste, freight.
    pub costs: BTreeMap<String, f64>,
    pub total_cost_per_t: f64,
    pub transport: Vec<TransportContribution>,
    pub logistics: SiteEvaluation,
    pub acid_t_per_day: f64,
    /// The nitre is bought from a city merchant (not a surveyed deposit).
    pub nitre_from_merchant: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct LeadChamberEvaluation {
    pub candidates: Vec<LeadChamberCandidate>,
    pub rejected: Vec<RejectedCandidate>,
}

impl Evaluator<'_> {
    /// CH1b: `evaluate` for a lead-chamber plan. `product_t_per_day` is the
    /// works' H2SO4 (100 %) a day. Nitre from a city merchant costs
    /// `nitre_merchant_per_kg` (the region's import price); from a deposit,
    /// the deposit price. Construction and wages are not included (as for
    /// the soda routes).
    pub fn evaluate_lead_chamber(
        &self,
        plan: &crate::lead_chamber::LeadChamberPlan,
        candidates: &[NodeId],
        nitre_merchant_per_kg: f64,
    ) -> Result<LeadChamberEvaluation, IndustryError> {
        self.costs.validate()?;
        require(
            self.product_t_per_day.is_finite()
                && self.product_t_per_day > 0.0
                && self.product_t_per_day <= 1e6
                && nitre_merchant_per_kg.is_finite()
                && nitre_merchant_per_kg >= 0.0,
            "production rate / merchant price",
        )?;
        require(!candidates.is_empty(), "no candidate sites")?;
        let sites: BTreeSet<_> = candidates.iter().copied().collect();
        require(sites.len() == candidates.len(), "duplicate candidate site")?;
        for site in &sites {
            require(
                self.network.nodes().contains_key(site),
                "missing candidate node",
            )?;
        }
        for terminal in self.terminals {
            require(
                self.network.nodes().contains_key(&terminal.node),
                "missing terminal node",
            )?;
            self.catalog.cargo(terminal.material.cargo())?;
        }
        let mut result = LeadChamberEvaluation {
            candidates: Vec::new(),
            rejected: Vec::new(),
        };
        for site in sites {
            match self.evaluate_lead_chamber_at(plan, site, nitre_merchant_per_kg) {
                Ok(e) => result.candidates.push(e),
                Err(IndustryError::Logistics(LogisticsError::NoRoute)) => {
                    result.rejected.push(RejectedCandidate {
                        site,
                        reason: "no known supplier/destination or insufficient compatible route capacity".into(),
                    })
                }
                Err(e) => return Err(e),
            }
        }
        result.candidates.sort_by(|a, b| {
            a.total_cost_per_t
                .total_cmp(&b.total_cost_per_t)
                .then(a.site.cmp(&b.site))
        });
        Ok(result)
    }
    fn evaluate_lead_chamber_at(
        &self,
        plan: &crate::lead_chamber::LeadChamberPlan,
        site: NodeId,
        nitre_merchant_per_kg: f64,
    ) -> Result<LeadChamberCandidate, IndustryError> {
        use crate::lead_chamber as lc;
        let (flows, demands, logistics) = self.freight(&plan.demands, site)?;
        let nitre_from_merchant = flows.iter().any(|f| {
            f.id == format!("{:?}", Material::Nitre)
                && self.terminals.iter().any(|t| {
                    t.material == Material::Nitre
                        && t.node == f.counterparty
                        && t.origin == Origin::Public
                        && t.known(self.knowledge)
                })
                && !self.terminals.iter().any(|t| {
                    t.material == Material::Nitre
                        && t.node == f.counterparty
                        && matches!(t.origin, Origin::Deposit(_))
                        && t.known(self.knowledge)
                })
        });
        let kg = |port: &str| {
            plan.loads
                .iter()
                .filter(|l| l.port == port)
                .map(|l| l.mass_kg_per_t_product)
                .sum::<f64>()
        };
        let c = self.costs;
        let mut costs = BTreeMap::new();
        match plan.settings.source {
            chemifacta_core::sulfuric_acid::SulfurSource::Sulfur => costs.insert(
                "raw:sulfur".to_string(),
                kg(lc::SULFUR_PORT) * c.sulfur_per_kg,
            ),
            chemifacta_core::sulfuric_acid::SulfurSource::Pyrite => costs.insert(
                "raw:pyrite".to_string(),
                kg(lc::SULFUR_PORT) * c.pyrite_per_kg,
            ),
        };
        let nitre_price = if nitre_from_merchant {
            nitre_merchant_per_kg
        } else {
            c.nitre_per_kg
        };
        costs.insert("raw:nitre".into(), kg(lc::NITRE_PORT) * nitre_price);
        costs.insert(
            "raw:sulfuric-acid".into(),
            kg(lc::POT_ACID_PORT) * c.sulfuric_acid_per_kg,
        );
        costs.insert(
            "raw:water".into(),
            kg(lc::STEAM_WATER_PORT) * c.water_per_kg,
        );
        costs.insert(
            "heat:external".into(),
            plan.external_heating_gj_per_t() * c.external_heat_per_gj,
        );
        costs.insert(
            "waste:solid".into(),
            kg(lc::RESIDUE_PORT) * c.solid_waste_per_kg,
        );
        let mut transport = Vec::new();
        for (flow, demand) in flows.into_iter().zip(demands) {
            let quote = &logistics.routes[&flow.id];
            let cost_per_t = quote.cost_microcredits as f64 / 1e6 / self.product_t_per_day;
            costs.insert(format!("transport:{:?}", demand.material), cost_per_t);
            transport.push(TransportContribution {
                demand,
                counterparty: flow.counterparty,
                flow,
                distance_km: quote.length_mm as f64 / 1e6,
                cost_per_t,
                energy_gj_per_t: quote.energy_joules as f64 / 1e9 / self.product_t_per_day,
            });
        }
        let total_cost_per_t: f64 = costs.values().sum();
        require(total_cost_per_t.is_finite(), "total cost overflow")?;
        Ok(LeadChamberCandidate {
            site,
            position: self.network.nodes()[&site].position,
            costs,
            total_cost_per_t,
            transport,
            logistics,
            acid_t_per_day: self.product_t_per_day,
            nitre_from_merchant,
        })
    }
}
impl Evaluator<'_> {
    /// SALT1b-2: the freight of `demands` at `site` by the same counterparty
    /// rule (the nearest known terminal of each material), for a quote
    /// without a cost comparison (a saltworks). `product_t_per_day` is the
    /// works' product a day.
    pub fn transport_at(
        &self,
        demands: &[Demand],
        site: NodeId,
    ) -> Result<(Position, Vec<TransportContribution>), IndustryError> {
        require(
            self.product_t_per_day.is_finite()
                && self.product_t_per_day > 0.0
                && self.product_t_per_day <= 1e6,
            "production rate",
        )?;
        require(
            self.network.nodes().contains_key(&site),
            "missing candidate node",
        )?;
        let (flows, demands, logistics) = self.freight(demands, site)?;
        let mut transport = Vec::new();
        for (flow, demand) in flows.into_iter().zip(demands) {
            let quote = &logistics.routes[&flow.id];
            let cost_per_t = quote.cost_microcredits as f64 / 1e6 / self.product_t_per_day;
            transport.push(TransportContribution {
                demand,
                counterparty: flow.counterparty,
                flow,
                distance_km: quote.length_mm as f64 / 1e6,
                cost_per_t,
                energy_gj_per_t: quote.energy_joules as f64 / 1e9 / self.product_t_per_day,
            });
        }
        Ok((self.network.nodes()[&site].position, transport))
    }
}
fn quantity_costs(plan: &ProcessPlan, c: &Costs) -> BTreeMap<String, f64> {
    let r = &plan.metrics.raw_materials_kg_per_t;
    let mut costs = BTreeMap::new();
    // SALT1b-3: bought salt (the sulfate route's salt, an ammonia works'
    // dissolved salt) is paid by its whole delivered mass, impurities and
    // water included, at the salt price; its water is not water bought. The
    // ammonia route's lake brine stays priced by its NaCl (BAL6).
    let load = |port: &str| {
        plan.metrics
            .location_loads
            .iter()
            .filter(|l| l.incoming && l.port == port)
            .fold((0.0, 0.0), |(total, water), l| {
                let w = l
                    .species_kg_per_t_product
                    .iter()
                    .filter(|(s, _)| {
                        let c = s.formula().composition();
                        s.phase() == chemifacta_core::species::Phase::Liquid
                            && c.len() == 2
                            && c.get("H") == Some(&2)
                            && c.get("O") == Some(&1)
                    })
                    .map(|(_, kg)| kg)
                    .sum::<f64>();
                (total + l.mass_kg_per_t_product, water + w)
            })
    };
    let (salt_kg, salt_water_kg, salt) = match plan.route {
        SodaRoute::Leblanc => {
            let (kg, water) = load("salt-intake:feed");
            (kg, water, c.salt_per_kg)
        }
        SodaRoute::Solvay => match load("salt-dissolver:feed") {
            (kg, water) if kg > 0.0 => (kg, water, c.salt_per_kg),
            _ => (r["NaCl"], 0.0, c.brine_salt_per_kg),
        },
    };
    costs.insert("raw:salt".into(), salt_kg * salt);
    for (key, raw, price) in [
        ("raw:limestone", "CaCO3", c.limestone_per_kg),
        ("raw:sulfuric-acid", "H2SO4", c.sulfuric_acid_per_kg),
        ("raw:reducing-carbon", "reducing-carbon", c.carbon_per_kg),
        ("fuel:carbon", "fuel-carbon", c.carbon_per_kg),
        ("makeup:ammonia", "NH3-makeup", c.ammonia_per_kg),
        ("raw:water", "water", c.water_per_kg),
        ("makeup:co2", "CO2-makeup", c.co2_per_kg),
    ] {
        costs.insert(key.into(), r[raw] * price);
    }
    *costs.get_mut("raw:water").expect("raw water") -= salt_water_kg * c.water_per_kg;
    if let Some(acid) = &plan.acid_synthesis {
        costs.insert("raw:sulfuric-acid".into(), 0.0);
        costs.insert("raw:sulfur".into(), acid.sulfur_kg_per_t * c.sulfur_per_kg);
        *costs.get_mut("raw:water").unwrap() += acid.water_kg_per_t * c.water_per_kg;
    }
    for (material, key, price) in [
        (Material::SolidWaste, "waste:solid", c.solid_waste_per_kg),
        (Material::LiquidWaste, "waste:liquid", c.liquid_waste_per_kg),
    ] {
        costs.insert(
            key.into(),
            plan.demands
                .iter()
                .filter(|d| d.material == material)
                .map(|d| d.mass_kg_per_t)
                .sum::<f64>()
                * price,
        );
    }
    costs.insert(
        "emission:HCl".into(),
        plan.metrics.byproducts_kg_per_t["HCl-emitted"] * c.hcl_emission_per_kg,
    );
    costs.insert(
        "heat:external".into(),
        plan.metrics.external_heating_gj_per_t * c.external_heat_per_gj,
    );
    // Recovered acid is shipped to a receiver; no assumed sale credit.
    costs
}
