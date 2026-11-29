//! CH1b: the lead-chamber (sulfuric acid) works for the screens of CH1c-2.
//!
//! Every function returns numbers and codes only; the screen builds the
//! sentences from its catalog (design phase4-sulfuric-acid.md). Predictions
//! and site costs come from the player's records (`predict_lead_chamber`),
//! never from the true model: a quote shows the works' rating, cost and
//! sources, not the acid the true model would make.
use super::*;
use crate::planet_view::Refusal;
use chemifacta_economy::regional::{
    AcidSupply, FactoryDesign, FactoryProduct, FactorySize, LeadChamberPilotConditions,
};
use chemifacta_lab::{Calibration, Measurement, Unit};
use chemifacta_planet::RegionNumber;
use chemifacta_research::sulfuric_acid::{
    FACTORY_CONVERSION, FACTORY_NITRE, LeadChamberPrediction, LeadChamberQuery,
};

/// Readouts of one actual production day of a lead-chamber works (R1's
/// factory rule: committed output only, never a quote or a waiting day).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FactoryAcidMeasurement {
    factory_id: u64,
    day: u64,
    #[serde(default = "home_region", skip_serializing_if = "is_home_region")]
    region: u32,
    conditions: LeadChamberPilotConditions,
    sulfur_kg_per_day: f64,
    conversion: Measurement,
    nitre: Measurement,
}

/// The works' instruments [暫定, game assumptions as R1's]: 「硫酸になった割合」
/// read to 0.001, the nitre fed per kg sulfur to 0.0001 (both fractions,
/// calibrated, rectangular quantization uncertainty).
const CONVERSION_RESOLUTION: f64 = 0.001;
const NITRE_RESOLUTION: f64 = 0.0001;

fn reading(vessel: &str, instrument: &str, value: f64, resolution: f64) -> Measurement {
    Measurement {
        vessel: vessel.into(),
        instrument: instrument.into(),
        time_s: 86_400.0,
        value: (value / resolution).round() * resolution,
        unit: Unit::Fraction,
        resolution,
        standard_uncertainty: resolution / 12.0_f64.sqrt(),
        maximum_error: resolution / 2.0,
        calibration: Calibration::Calibrated,
    }
}

impl FactoryAcidMeasurement {
    fn aliquot(&self) -> String {
        if self.region == HOME_REGION {
            format!("acid-factory-{}-day-{}", self.factory_id, self.day)
        } else {
            format!(
                "region-{}-acid-factory-{}-day-{}",
                self.region, self.factory_id, self.day
            )
        }
    }
    fn view(&self) -> Value {
        json!({"factory_id":self.factory_id,"region":self.region,"day":self.day,
            "conversion":self.conversion.value,"maximum_error":self.conversion.maximum_error,
            "nitre_per_100_sulfur":self.nitre.value*100.0})
    }
    fn validate(&self, current_day: u64) -> Result<(), String> {
        self.conditions.validate().map_err(err)?;
        let input = || crate::translation::source("RUST_COMMON_ERROR_INPUT").to_string();
        let expected = |m: &Measurement, instrument: &str, resolution: f64| {
            m.vessel == self.aliquot()
                && m.instrument == instrument
                && m.time_s == 86_400.0
                && m.unit == Unit::Fraction
                && m.value.is_finite()
                && m.value >= 0.0
                && m.resolution == resolution
                && m.maximum_error == resolution / 2.0
                && m.standard_uncertainty == resolution / 12.0_f64.sqrt()
                && m.calibration == Calibration::Calibrated
        };
        if self.factory_id == 0
            || self.region == 0
            || self.day == 0
            || self.day >= current_day
            || !self.sulfur_kg_per_day.is_finite()
            || self.sulfur_kg_per_day <= 0.0
            || !expected(&self.conversion, FACTORY_CONVERSION, CONVERSION_RESOLUTION)
            || !expected(&self.nitre, FACTORY_NITRE, NITRE_RESOLUTION)
        {
            return Err(input());
        }
        Ok(())
    }
}

pub(crate) fn validate_history(
    history: &[FactoryAcidMeasurement],
    current_day: u64,
) -> Result<(), String> {
    let mut previous = None;
    for m in history {
        m.validate(current_day)?;
        let key = (m.day, m.region, m.factory_id);
        if previous.is_some_and(|old| old >= key) {
            return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
        }
        previous = Some(key);
    }
    Ok(())
}

/// The readouts of today's produced lead-chamber works of `region`.
pub(crate) fn measure_factory_acid(
    runtime: &RegionalIndustry,
    produced: &[u64],
    region: u32,
) -> Result<Vec<FactoryAcidMeasurement>, String> {
    let mut measurements = Vec::new();
    for &id in produced {
        let factory = runtime
            .factories()
            .get(&id)
            .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?;
        let Some(design) = factory.lead_chamber else {
            continue;
        };
        let model = chemifacta_process::ProcessModel::lead_chamber().map_err(err)?;
        let (_, _, metrics) = design
            .settings(&model)
            .map_err(regional_error)?
            .solve(&model)
            .map_err(err)?;
        let mut m = FactoryAcidMeasurement {
            factory_id: id,
            day: runtime.day(),
            region,
            conditions: design.conditions,
            sulfur_kg_per_day: design.sulfur_kg_per_day,
            conversion: reading(
                "",
                FACTORY_CONVERSION,
                metrics.sulfur_to_acid_fraction,
                CONVERSION_RESOLUTION,
            ),
            nitre: reading(
                "",
                FACTORY_NITRE,
                metrics.nitre_per_100_sulfur / 100.0,
                NITRE_RESOLUTION,
            ),
        };
        let aliquot = m.aliquot();
        m.conversion.vessel.clone_from(&aliquot);
        m.nitre.vessel = aliquot;
        m.validate(runtime.day() + 1)?;
        measurements.push(m);
    }
    measurements.sort_by_key(|m| (m.day, m.region, m.factory_id));
    Ok(measurements)
}

/// Import the works' readouts not yet in `notebook` (by aliquot); a readout
/// whose record disagrees with it is refused. All or nothing.
pub(crate) fn import_acid_measurements(
    history: &[FactoryAcidMeasurement],
    notebook: &mut Notebook,
) -> Result<Vec<RecordId>, String> {
    let mut note = notebook.clone();
    let mut records = Vec::new();
    for m in history {
        let aliquot = m.aliquot();
        if let Some(existing) = note.records().find(|r| r.metadata.aliquot == aliquot) {
            if note.lead_chamber_factory(existing.metadata.id)
                != Some((&m.conditions, m.sulfur_kg_per_day))
            {
                return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
            }
            continue;
        }
        let id = RecordId(
            note.records()
                .map(|r| r.metadata.id.0)
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?,
        );
        note.insert_lead_chamber_factory(
            m.conditions,
            m.sulfur_kg_per_day,
            m.conversion.clone(),
            m.nitre.clone(),
            RecordMetadata {
                id,
                date: GameDateTime {
                    day: m.day,
                    second_of_day: 0,
                },
                purpose: crate::translation::saved::SULFURIC_PURPOSE.into(),
                method: crate::translation::saved::SULFURIC_METHOD_PILOT.into(),
                aliquot,
                conditions: Default::default(),
                notes: String::new(),
            },
        )
        .map_err(err)?;
        records.push(id);
    }
    *notebook = note;
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chemifacta_economy::regional::{FactoryDesign, MerchantPrices};
    use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};

    /// CH1c-2: no nitre or no steam makes no acid (the refusal's rule), and
    /// a merchant's acid lot carries the merchant's unit price.
    #[test]
    fn conditions_without_acid_and_the_merchant_price() {
        let default = LeadChamberPilotConditions::default();
        assert!(!makes_no_acid(&default));
        assert!(makes_no_acid(&LeadChamberPilotConditions {
            nitre_per_100_sulfur: 0.0,
            ..default
        }));
        assert!(makes_no_acid(&LeadChamberPilotConditions {
            steam_ratio: 0.0,
            ..default
        }));
        assert!(!makes_no_acid(&LeadChamberPilotConditions {
            steam_ratio: 0.5,
            ..default
        }));
        assert_eq!(
            no_acid(),
            crate::translation::source("RUST_SULFURIC_ERROR_NO_ACID")
        );
        assert_ne!(no_acid(), "RUST_SULFURIC_ERROR_NO_ACID");
        let merchant = acid_supply_code_with(AcidSupply::Merchant, None);
        assert_eq!(merchant["kind"], "merchant");
        assert_eq!(
            merchant["silver_per_kg"],
            json!(
                chemifacta_industry::Costs::bundled()
                    .unwrap()
                    .sulfuric_acid_per_kg
            )
        );
        let region_merchant = acid_supply_code_with(AcidSupply::Merchant, Some(99.564));
        assert_eq!(region_merchant["silver_per_kg"], json!(99.564));
        assert_eq!(
            acid_supply_code_with(AcidSupply::Depot, None),
            json!({"kind":"depot"})
        );
    }

    /// CH1b: a works' production days are read, saved and imported once;
    /// the notebook then predicts the works' conditions from them.
    #[test]
    fn works_days_become_prediction_bases() {
        let mut region = chemifacta_world::Region::generate(0x4348454d).unwrap();
        for report in fully_surveyed_knowledge(&region).unwrap().reports() {
            region.apply_survey(report.clone()).unwrap();
        }
        let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
        let city = region.truth().cities()[0].position;
        let site = topology
            .network
            .nodes()
            .values()
            .find(|n| n.position == city)
            .unwrap()
            .id;
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        let mut economy = Economy::new(3).unwrap();
        economy
            .credit(
                chemifacta_economy::LedgerCategory::Sale,
                50_000_000,
                "test capital",
            )
            .unwrap();
        let conditions = LeadChamberPilotConditions::default();
        let id = runtime
            .build_design_in(
                &mut region,
                site,
                FactoryDesign::LeadChamber(conditions),
                FactorySize::Pilot,
                0.25,
                None,
                Some(MerchantPrices::with_import_freight(10.026).unwrap()),
                &mut economy,
                chemifacta_economy::LedgerRegion::HOME,
            )
            .unwrap();
        let mut history = Vec::new();
        for _ in 0..4 {
            let report = runtime.advance_day(&mut region, &mut economy).unwrap();
            // A quote or a waiting day is never read.
            let read = measure_factory_acid(&runtime, &report.produced, HOME_REGION).unwrap();
            assert_eq!(read.len(), report.produced.len());
            history.extend(read);
        }
        assert!(!history.is_empty());
        assert!(history.iter().all(|m| m.factory_id == id));
        validate_history(&history, runtime.day() + 1).unwrap();
        assert!(validate_history(&history, runtime.day()).is_err());
        let mut notebook = Notebook::default();
        let query = LeadChamberQuery::pilot(&conditions);
        assert_eq!(
            notebook.predict_lead_chamber(&query),
            LeadChamberPrediction::Unmeasured
        );
        let first = import_acid_measurements(&history, &mut notebook).unwrap();
        assert_eq!(first.len(), history.len());
        // Importing again adds nothing.
        assert!(
            import_acid_measurements(&history, &mut notebook)
                .unwrap()
                .is_empty()
        );
        match notebook.predict_lead_chamber(&query) {
            LeadChamberPrediction::Estimate { conversion, .. } => {
                assert!((conversion - history[0].conversion.value).abs() < 1e-12)
            }
            other => panic!("{other:?}"),
        }
        // A record that disagrees with the readout is refused.
        let mut changed = history.clone();
        changed[0].sulfur_kg_per_day *= 2.0;
        assert!(import_acid_measurements(&changed, &mut notebook).is_err());
    }
}

fn conditions_arg(input: &GString) -> Result<LeadChamberPilotConditions, String> {
    let conditions: LeadChamberPilotConditions =
        serde_json::from_str(&input.to_string()).map_err(err)?;
    conditions.validate().map_err(err)?;
    Ok(conditions)
}

/// CH1c-2: conditions under which the chamber makes no sulfuric acid (no
/// nitre to carry the oxidation, or no steam to take up the acid); the
/// works is refused with 「この条件では硫酸ができません。…」 instead of the
/// common input error.
fn makes_no_acid(conditions: &LeadChamberPilotConditions) -> bool {
    conditions.nitre_per_100_sulfur <= 0.0 || conditions.steam_ratio <= 0.0
}

fn no_acid() -> String {
    crate::translation::source("RUST_SULFURIC_ERROR_NO_ACID").into()
}

fn region_arg(region: i64) -> Result<RegionNumber, String> {
    region_number(region)
}

/// Where an acid port takes its next lot. CH1c-2 / BAL7b: a city merchant's
/// lot carries its unit price (H2SO4, silver/kg) for 「硫酸：{都市名} の商人から
/// 買います（{単価} 銀/kg）」, using the feed's resolved price when present.
/// ECON2b-1: a built works' merchant acid price: what it paid on its latest
/// day of buying from the market, else its feed's (the quote's mean price, or
/// before the markets the city's flat price).
pub(crate) fn factory_acid_price(factory: &chemifacta_economy::regional::Factory) -> Option<f64> {
    factory
        .merchant_price_paid(chemifacta_economy::MerchantChemical::SulfuricAcid)
        .or_else(|| acid_merchant_price(&factory.feeds))
}

pub(crate) fn acid_merchant_price(feeds: &[chemifacta_economy::regional::Feed]) -> Option<f64> {
    feeds
        .iter()
        .find(|f| f.material == chemifacta_industry::Material::SulfuricAcid)
        .and_then(|f| f.silver_per_kg)
}

pub(crate) fn acid_supply_code_with(supply: AcidSupply, price_per_kg: Option<f64>) -> Value {
    match supply {
        AcidSupply::Warehouse { factory } => json!({"kind":"warehouse","factory":factory}),
        AcidSupply::Depot => json!({"kind":"depot"}),
        AcidSupply::Merchant => {
            let silver = price_per_kg.map_or_else(
                || {
                    chemifacta_industry::Costs::bundled()
                        .map_or(Value::Null, |c| json!(c.sulfuric_acid_per_kg))
                },
                |p| json!(p),
            );
            json!({"kind":"merchant","silver_per_kg":silver})
        }
    }
}

fn prediction_view(prediction: &LeadChamberPrediction, sulfur_kg_per_day: f64) -> Value {
    match prediction {
        LeadChamberPrediction::Unmeasured => json!({"status":"unmeasured"}),
        LeadChamberPrediction::Unsupported => json!({"status":"unsupported"}),
        LeadChamberPrediction::Estimate {
            conversion,
            conversion_standard_uncertainty,
            conversion_maximum_error,
            nitre_per_100_sulfur,
            records,
            ..
        } => json!({"status":"estimate","conversion":conversion,
            "standard_uncertainty":conversion_standard_uncertainty,
            "maximum_error":conversion_maximum_error,
            "nitre_per_100_sulfur":nitre_per_100_sulfur,"records":records,
            // H2SO4 a day at the estimated conversion (98.079 / 32.06).
            "acid_kg_per_day_estimate":conversion*sulfur_kg_per_day*98.079/32.06}),
    }
}

fn estimate(prediction: &LeadChamberPrediction) -> Option<f64> {
    match prediction {
        LeadChamberPrediction::Estimate { conversion, .. } if *conversion > 0.0 => {
            Some(*conversion)
        }
        _ => None,
    }
}

#[godot_api(secondary)]
impl EconomySession {
    /// CH1b: quote a lead-chamber works in region `region` at `candidate`.
    /// `conditions_json` is CH1c-1's `LeadChamberPilotConditions` (the pilot
    /// basis: chamber per 10 kg sulfur a day); the works burns the sulfur of
    /// its PILOT design factor. The prediction is the player's records'.
    #[func]
    #[allow(clippy::too_many_arguments)] // The factory quote inputs.
    fn quote_lead_chamber_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        candidate: i64,
        conditions_json: GString,
        capacity_factor: f64,
        notebook: Gd<NotebookSession>,
        intake: i64,
    ) -> VarDictionary {
        response(
            self.lead_chamber_quote_job(
                &world,
                region,
                candidate,
                &conditions_json,
                capacity_factor,
                &notebook,
                intake,
            )
            .and_then(|job| job()),
        )
    }

    /// CH1b: build the quoted lead-chamber works (`intake` < 0: the default).
    #[func]
    fn build_lead_chamber_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        candidate: i64,
        conditions_json: GString,
        capacity_factor: f64,
        intake: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        let inputs = (|| {
            Ok::<_, String>((
                region_arg(region)?,
                conditions_arg(&conditions_json)?,
                NodeId(u32::try_from(candidate).map_err(err)?),
                (intake >= 0)
                    .then(|| u32::try_from(intake).map(NodeId))
                    .transpose()
                    .map_err(err)?,
            ))
        })();
        let (n, conditions, candidate, intake) = match inputs {
            Ok(v) => v,
            Err(e) => return response(Err(e)),
        };
        if makes_no_acid(&conditions) {
            return response(Err(no_acid()));
        }
        let result = self.planet_command(world, |planet| {
            let id = planet
                .build_factory_design(
                    n,
                    candidate,
                    FactoryDesign::LeadChamber(conditions),
                    FactorySize::Pilot,
                    capacity_factor,
                    intake,
                )
                .map_err(|e| Refusal::from(planet_error(e)))?;
            let start_day = planet
                .region(n)
                .map_err(crate::planet_view::refusal)?
                .industry()
                .factories()[&id]
                .start_day;
            Ok(json!({"factory_id": id, "start_day": start_day, "region": n}))
        });
        match result {
            Ok(v) => dictionary(v),
            Err(Refusal::Player(message)) => failure("sandbox", &message),
            Err(Refusal::Internal(detail)) => response(Err(detail)),
        }
    }

    /// CH1b (LOC1's rule): the region's candidate sites of a lead-chamber
    /// works, costed per tonne of H2SO4 at the conversion the player's
    /// records give for `conditions_json`; without an estimate every site is
    /// `unestimated` (positions only).
    #[func]
    fn compare_lead_chamber_sites_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        conditions_json: GString,
        capacity_factor: f64,
        notebook: Gd<NotebookSession>,
    ) -> VarDictionary {
        response((|| {
            let n = region_arg(region)?;
            let conditions = conditions_arg(&conditions_json)?;
            if makes_no_acid(&conditions) {
                return Err(no_acid());
            }
            let prediction = notebook
                .bind()
                .recovery_notebook()
                .predict_lead_chamber(&LeadChamberQuery::pilot(&conditions));
            let planet = self.assembled(&world)?;
            let comparison = planet
                .compare_lead_chamber_sites(
                    n,
                    conditions,
                    FactorySize::Pilot,
                    capacity_factor,
                    estimate(&prediction),
                )
                .map_err(planet_error)?;
            // P4c: the routes of the chosen site's freight are drawn on the
            // map: the polylines follow the quoted legs over the region's own
            // network (the one the costs were routed over).
            let network = self.region_freight_network(&world, region)?;
            let sites = comparison
                .sites
                .iter()
                .map(|s| match &s.estimate {
                    None => Ok(json!({"candidate_id":s.site.0,"x_m":s.position.x_m,
                        "z_m":s.position.z_m,"unestimated":true})),
                    Some(e) => {
                        let transport = e
                            .transport
                            .iter()
                            .map(|t| {
                                let quote = e.logistics.routes.get(&t.flow.id).ok_or(
                                    crate::translation::source("RUST_INDUSTRY_ERROR_QUOTE_MISSING"),
                                )?;
                                Ok(json!({
                                    "material":crate::regional_view::material_label(t.demand.material),
                                    "material_code":crate::industry_session::material_name(t.demand.material),
                                    "kg_per_t":t.demand.mass_kg_per_t,
                                    "direction":match t.flow.direction {
                                        chemifacta_logistics::FlowDirection::Procurement => "incoming",
                                        chemifacta_logistics::FlowDirection::Shipment => "outgoing",
                                    },
                                    "distance_km":t.distance_km,"cost_per_t":t.cost_per_t,
                                    "points":crate::industry_session::route_points(&network, quote)?}))
                            })
                            .collect::<Result<Vec<_>, String>>()?;
                        Ok(json!({"candidate_id":s.site.0,"x_m":s.position.x_m,
                            "z_m":s.position.z_m,"unestimated":false,
                            "total_cost_per_t":e.total_cost_per_t,"costs":e.costs,
                            // CH1c-2: the breakdown's groups (as the soda sites).
                            "cost_groups":crate::industry_session::cost_groups(&e.costs),
                            "nitre_from_merchant":e.nitre_from_merchant,
                            "transport":transport}))
                    }
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(json!({"ok":true,"region":n,"sites":sites,
                "rejected":comparison.rejected.iter().map(|s| s.0).collect::<Vec<_>>(),
                "prediction":prediction_view(&prediction,
                    chemifacta_economy::regional::CapacitySettings::bundled()
                        .map_err(regional_error)?
                        .lead_chamber_sulfur_kg_per_day(FactorySize::Pilot, capacity_factor)
                        .map_err(regional_error)?),
                "reproduced":comparison.recorded.map(|r| matches!(r.1,
                    chemifacta_industry::lead_chamber::RecordedConversion::Reproduced)),
                // CH1c-2.1: the recorded 「硫酸になる割合」 is above what these
                // conditions reach; the costs are those of the limit.
                "above_operating_limit":comparison.recorded.map(|r| matches!(r.1,
                    chemifacta_industry::lead_chamber::RecordedConversion::AboveOperatingLimit)),
                // CH1c-2: 「製品：硫酸（{値}%）」 at the recorded conversion
                // (the plan the costs use; null without an estimate).
                "product_acid_mass_fraction":comparison.recorded.map(|r| r.2)}))
        })())
    }

    /// CH1b: the region's acid: each lead-chamber works (rating, chamber,
    /// warehouse) and where every acid-taking works takes its next lot.
    #[func]
    fn acid_state_in(&self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        response((|| {
            let n = region_arg(region)?;
            let planet = self.assembled(&world)?;
            let industry = planet.region(n).map_err(planet_error)?.industry();
            let mut works = Vec::new();
            let mut supplies = Vec::new();
            for (id, f) in industry.factories() {
                if let Some(design) = f.lead_chamber {
                    let stock = &industry.warehouse()[id];
                    let total = stock.total().map_err(err)?.0 as f64 / 1e9;
                    let acid = stock
                        .entries()
                        .iter()
                        .filter(|(c, _)| {
                            chemifacta_environment::Chemical::new(
                                "H2SO4",
                                chemifacta_environment::Phase::Liquid,
                            )
                            .is_ok_and(|h| h.formula() == c.formula())
                        })
                        .map(|(_, m)| m.0 as f64 / 1e9)
                        .sum::<f64>();
                    works.push(json!({"factory_id":id,"conditions":design.conditions,
                        "sulfur_kg_per_day":design.sulfur_kg_per_day,
                        "chamber_volume_m3":design.chamber_volume_m3(),
                        "warehouse_kg":total,"warehouse_h2so4_kg":acid}));
                }
                if let Some(supply) = industry.factory_acid_supply(*id).map_err(regional_error)? {
                    supplies.push(json!({"factory_id":id,"product":match f.product() {
                        FactoryProduct::SodaAsh => "soda_ash",
                        FactoryProduct::SulfuricAcid => "sulfuric_acid",
                        FactoryProduct::Salt => "salt",
                    },"acid_supply":acid_supply_code_with(supply, factory_acid_price(f))}));
                }
            }
            let depot = industry
                .depot()
                .get(chemifacta_industry::Material::SulfuricAcid.cargo())
                .map(|s| s.total().map(|m| m.0 as f64 / 1e9))
                .transpose()
                .map_err(err)?;
            Ok(
                json!({"ok":true,"region":n,"works":works,"acid_supplies":supplies,
                "depot_kg":depot.unwrap_or(0.0),
                "history":self.live()?.factory_acid_history.iter()
                    .filter(|m| m.region == n).map(FactoryAcidMeasurement::view)
                    .collect::<Vec<_>>()}),
            )
        })())
    }

    /// CH1b (CH1c1.md §11): import the lead-chamber works' readouts into the
    /// research notebook as prediction bases (each day once).
    #[func]
    fn record_factory_acid(&self, mut notebook: Gd<NotebookSession>) -> VarDictionary {
        response((|| {
            let mut note = notebook.bind().recovery_notebook().clone();
            let records = import_acid_measurements(&self.live()?.factory_acid_history, &mut note)?;
            notebook.bind_mut().commit_recovery_notebook(note);
            Ok(json!({"ok":true,"imported_count":records.len(),"records":records}))
        })())
    }

    /// CH1b (CH1c1.md §12): charge the reagents of one bench operation,
    /// `used_json` = `[{"formula": "S", "mol": 0.0156}, ...]` (the bench's
    /// `reagents_used` change), at the reagent prices (silver/mol).
    #[func]
    fn charge_sulfuric_reagents(&mut self, used_json: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        self.charge_used(used_json, false)
    }

    /// CH1b (CH1c1.md §12): charge one pilot run's raw materials (the pilot's
    /// `reagents_used`) per kg at the raw-material prices.
    #[func]
    fn charge_lead_chamber_pilot(&mut self, used_json: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        self.charge_used(used_json, true)
    }
}

impl EconomySession {
    fn charge_used(&mut self, used_json: GString, pilot: bool) -> VarDictionary {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Used {
            formula: String,
            mol: f64,
        }
        response((|| {
            let used: Vec<Used> = serde_json::from_str(&used_json.to_string()).map_err(err)?;
            let used: Vec<(String, f64)> = used.into_iter().map(|u| (u.formula, u.mol)).collect();
            let mut next = self.live()?.clone();
            let entries = if pilot {
                next.economy.charge_pilot_materials(&used)
            } else {
                next.economy.charge_sulfuric_reagents(&used)
            }
            .map_err(econ_error)?;
            next.validate()?;
            let charged: u64 = entries.iter().map(|e| e.amount.unsigned_abs()).sum();
            self.state = Some(next);
            Ok(json!({"ok":true,"charged":charged,"entries":entries,"state":self.player_view()?}))
        })())
    }
}

impl EconomySession {
    /// UI3: `quote_lead_chamber_in` as a job (`home_quote_job`): the planet,
    /// the day and the records' prediction are read now, the quote and its
    /// view by `job()`.
    #[allow(clippy::too_many_arguments)] // The factory quote inputs.
    pub(crate) fn lead_chamber_quote_job(
        &self,
        world: &Gd<WorldSession>,
        region: i64,
        candidate: i64,
        conditions_json: &GString,
        capacity_factor: f64,
        notebook: &Gd<NotebookSession>,
        intake: i64,
    ) -> Result<super::background::Job, String> {
        let n = region_arg(region)?;
        let conditions = conditions_arg(conditions_json)?;
        if makes_no_acid(&conditions) {
            return Err(no_acid());
        }
        let intake = (intake >= 0)
            .then(|| u32::try_from(intake).map(NodeId))
            .transpose()
            .map_err(err)?;
        let planet = self.assembled(world)?;
        let day = self.live()?.economy.player_view().day;
        let prediction = notebook
            .bind()
            .recovery_notebook()
            .predict_lead_chamber(&LeadChamberQuery::pilot(&conditions));
        Ok(Box::new(move || {
            let quote = planet
                .quote_factory_design(
                    n,
                    NodeId(u32::try_from(candidate).map_err(err)?),
                    FactoryDesign::LeadChamber(conditions),
                    FactorySize::Pilot,
                    capacity_factor,
                    intake,
                )
                .map_err(planet_error)?;
            let design = quote
                .lead_chamber
                .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?;
            let state = planet.region(n).map_err(planet_error)?;
            let sources: Vec<_> =
                crate::regional_view::quote_view(&quote, day, state.region())["sources"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|s| json!({"material":s["material"],"x_m":s["x_m"],"z_m":s["z_m"]}))
                    .collect();
            let nitre_price = quote
                .feeds
                .iter()
                .find_map(|f| f.silver_per_kg)
                .map_or(Value::Null, |p| json!(p));
            // Allowlist (as known_factory_quote): no true-model product.
            let mut view = json!({"ok":true,"region":n,"candidate_id":quote.candidate.0,
                "x_m":quote.position.x_m,"z_m":quote.position.z_m,
                "method_code":"lead_chamber","construction_cost":quote.construction_silver,
                "size":quote.size,"capacity_factor":quote.capacity_factor,
                "crew_count":quote.crew_count,"start_day":day+1,
                "sulfur_kg_per_day":design.sulfur_kg_per_day,
                "chamber_volume_m3":design.chamber_volume_m3(),
                "sources":sources,"nitre_merchant_price_per_kg":nitre_price,
                "acid_supply":quote.acid_supply.map_or(Value::Null, |supply| acid_supply_code_with(supply, acid_merchant_price(&quote.feeds))),
                "prediction":prediction_view(&prediction, design.sulfur_kg_per_day),
                "economics_available":false});
            crate::regional_view::add_intakes(&mut view, &quote);
            Ok(view)
        }))
    }
}
