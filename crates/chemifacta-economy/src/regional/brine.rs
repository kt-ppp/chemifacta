//! PROC5: true raw source composition and future-template migration. Existing
//! lots retain their chemical inventories; retired ports can receive old lots.
use super::*;
use chemifacta_core::brine_purification::PurificationSettings;
use chemifacta_process::brine_purification::BrinePurificationDesign;

/// Canonical raw store: all supported dissolved salt components use ions.
/// Split each integer salt mass between its ions; retain the exact ug total,
/// including existing ionic pollution. No phase/impurity is separated here.
pub(super) fn canonical_brine_stock(stock: &Stock) -> Result<Stock> {
    let model = process_model()?;
    let mut out = stock.clone();
    for (salt, cation, k, anion) in [
        ("HCl", "H+", 1.0, "Cl-"),
        ("NH4Cl", "NH4+", 1.0, "Cl-"),
        ("NaOH", "Na+", 1.0, "OH-"),
        ("KOH", "K+", 1.0, "OH-"),
        ("NaCl", "Na+", 1.0, "Cl-"),
        ("KCl", "K+", 1.0, "Cl-"),
        ("MgCl2", "Mg^2+", 1.0, "Cl-"),
        ("CaCl2", "Ca^2+", 1.0, "Cl-"),
        ("Na2SO4", "Na+", 2.0, "SO4^2-"),
        ("Na2CO3", "Na+", 2.0, "CO3^2-"),
    ] {
        let c = Chemical::new(salt, Phase::Aqueous)?;
        let m = stock.mass(&c).0;
        if m == 0 {
            continue;
        }
        subtract(&mut out, &Stock::new([(c, Micrograms(m))])?)?;
        let first = ((m as f64 * k * model.molar_mass(cation)? / model.molar_mass(salt)?).round()
            as u128)
            .min(m);
        merge(
            &mut out,
            &Stock::new([
                (Chemical::new(cation, Phase::Aqueous)?, Micrograms(first)),
                (Chemical::new(anion, Phase::Aqueous)?, Micrograms(m - first)),
            ])?,
        )?;
    }
    ensure(mass(stock)? == mass(&out)?, "raw ion representation mass")?;
    Ok(out)
}

/// Change only a neutral-salt/ion representation, preserving integer mass.
/// Used after arrival, never to rewrite a booked in-transit pure-NaCl lot.
pub(super) fn neutral_brine_stock(stock: &Stock) -> Result<Stock> {
    let model = process_model()?;
    let mut out = stock.clone();
    let mut amounts = BTreeMap::new();
    for f in ["Na+", "K+", "Mg^2+", "Ca^2+", "Cl-", "SO4^2-"] {
        let c = Chemical::new(f, Phase::Aqueous)?;
        let m = stock.mass(&c).0;
        if m > 0 {
            subtract(&mut out, &Stock::new([(c, Micrograms(m))])?)?;
        }
        amounts.insert(f, m as f64 / 1e9 / model.molar_mass(f)?);
    }
    if amounts.values().all(|n| *n == 0.0) {
        return Ok(out);
    }
    let na = (amounts["Na+"] - 2.0 * amounts["SO4^2-"]).max(0.0);
    let added = kg_stock(
        [
            ("NaCl", na),
            ("KCl", amounts["K+"]),
            ("MgCl2", amounts["Mg^2+"]),
            ("CaCl2", amounts["Ca^2+"]),
            ("Na2SO4", amounts["SO4^2-"]),
        ]
        .into_iter()
        .map(|(f, n)| Ok((Chemical::new(f, Phase::Aqueous)?, n * model.molar_mass(f)?)))
        .collect::<Result<Vec<_>>>()?,
    )?;
    merge(&mut out, &added)?;
    // Independent ion masses were quantized to ug at the old boundary. Keep
    // the EXACT owned total; the correction is bounded by that representation.
    let before = mass(stock)?;
    let after = mass(&out)?;
    let correction = after.abs_diff(before);
    let ions = ["Na+", "K+", "Mg^2+", "Ca^2+", "Cl-", "SO4^2-"]
        .map(|f| Chemical::new(f, Phase::Aqueous))
        .into_iter()
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let other_charge = stock
        .entries()
        .keys()
        .filter(|c| !ions.contains(c))
        .any(|c| {
            model
                .species(c.formula(), chemifacta_core::species::Phase::Aqueous)
                .is_ok_and(|s| s.formula().charge_number() != 0)
        });
    if other_charge || correction as f64 > 16.0 + 64.0 * f64::EPSILON * before as f64 {
        // Effluent changes the counterions: retain every other ionic/solid
        // constituent rather than pretending all Ca and Mg are chlorides.
        let mut result = stock.clone();
        let n = amounts["Na+"].min(amounts["Cl-"]);
        for f in ["Na+", "Cl-"] {
            let c = Chemical::new(f, Phase::Aqueous)?;
            let ug = (n * model.molar_mass(f)? * 1e9).round() as u128;
            subtract(
                &mut result,
                &Stock::new([(
                    c,
                    Micrograms(ug.min(stock.mass(&Chemical::new(f, Phase::Aqueous)?).0)),
                )])?,
            )?;
        }
        merge(
            &mut result,
            &kg_stock([(
                Chemical::new("NaCl", Phase::Aqueous)?,
                n * model.molar_mass("NaCl")?,
            )])?,
        )?;
        let total = mass(&result)?;
        let c = Chemical::new("NaCl", Phase::Aqueous)?;
        if total > before {
            subtract(&mut result, &Stock::new([(c, Micrograms(total - before))])?)?;
        } else if total < before {
            merge(&mut result, &Stock::new([(c, Micrograms(before - total))])?)?;
        }
        return Ok(result);
    }
    ensure(
        correction as f64 <= 16.0 + 64.0 * f64::EPSILON * before as f64,
        "raw brine representation residual",
    )?;
    if before != after {
        let c = Chemical::new("NaCl", Phase::Aqueous)?;
        if after > before {
            subtract(&mut out, &Stock::new([(c, Micrograms(after - before))])?)?;
        } else {
            merge(&mut out, &Stock::new([(c, Micrograms(before - after))])?)?;
        }
    }
    Ok(out)
}
fn design_from_stock(
    stock: &Stock,
    conditions: PurificationSettings,
) -> Result<BrinePurificationDesign> {
    let raw = neutral_brine_stock(stock)?;
    let na = raw.mass(&Chemical::new("NaCl", Phase::Aqueous)?).0;
    ensure(na > 0, "raw source has no NaCl")?;
    let impurities_kg_per_kg_nacl = ["MgCl2", "CaCl2", "Na2SO4", "KCl"]
        .into_iter()
        .map(|f| {
            Ok((
                f.to_owned(),
                raw.mass(&Chemical::new(f, Phase::Aqueous)?).0 as f64 / na as f64,
            ))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    let standard = ["NaCl", "MgCl2", "CaCl2", "Na2SO4", "KCl", "H2O"]
        .map(|f| {
            Chemical::new(
                f,
                if f == "H2O" {
                    Phase::Liquid
                } else {
                    Phase::Aqueous
                },
            )
        })
        .into_iter()
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let extra_components_kg_per_kg_nacl = raw
        .entries()
        .iter()
        .filter(|(c, _)| !standard.contains(c))
        .map(|(c, m)| {
            (
                format!(
                    "{}@{}",
                    c.formula(),
                    match c.phase() {
                        Phase::Solid => "s",
                        Phase::Aqueous => "aq",
                        Phase::Liquid => "l",
                        Phase::Gas => "g",
                    }
                ),
                m.0 as f64 / na as f64,
            )
        })
        .collect();
    let model = process_model()?;
    let mut uncertainty = 0.0;
    let mut charge = 0.0;
    let mut boundary = chemifacta_core::mixture::Mixture::new();
    for c in raw.entries().keys() {
        let phase = match c.phase() {
            Phase::Solid => chemifacta_core::species::Phase::Solid,
            Phase::Aqueous => chemifacta_core::species::Phase::Aqueous,
            Phase::Liquid => chemifacta_core::species::Phase::Liquid,
            Phase::Gas => chemifacta_core::species::Phase::Gas,
        };
        let signed = model.species(c.formula(), phase)?.formula().charge_number() as f64;
        let z = signed.abs();
        let q = raw.mass(c).0 as f64 / 1e9 / model.molar_mass(c.formula())? * signed * 96485.33212;
        charge += q;
        boundary
            .set_amount(
                model.species(c.formula(), phase)?,
                chemifacta_core::units::AmountOfSubstance(
                    raw.mass(c).0 as f64 / 1e9 / model.molar_mass(c.formula())?,
                ),
            )
            .map_err(error)?;
        // One ug per ionic constituent covers independent rounding plus the
        // neutral-salt representation conversion; exact total ug stays owned.
        uncertainty += 1e-9 / model.molar_mass(c.formula())? * z * 96485.33212;
    }
    let ions =
        chemifacta_core::brine_purification::ionize(&boundary, &model.elements).map_err(error)?;
    let absolute_charge = ions
        .amounts()
        .iter()
        .map(|(s, n)| s.formula().charge_number().unsigned_abs() as f64 * n.0 * 96485.33212)
        .sum::<f64>();
    // Environmental transfers quantize individual ionic masses repeatedly.
    // Carry their measured residual only within the core's existing 2e-9
    // relative conservation precision; reject a macroscopically charged feed.
    ensure(
        charge.abs() <= uncertainty + 2e-9 * absolute_charge,
        &format!(
            "raw brine charge exceeds constituent/boundary precision: {charge} C, bound {} C",
            uncertainty + 2e-9 * absolute_charge
        ),
    )?;
    uncertainty += charge.abs();
    let d = BrinePurificationDesign {
        impurities_kg_per_kg_nacl,
        extra_components_kg_per_kg_nacl,
        charge_uncertainty_c_per_mol_nacl: uncertainty
            / (na as f64 / 1e9 / model.molar_mass("NaCl")?),
        conditions,
    };
    d.validate()?;
    Ok(d)
}
impl RegionalIndustry {
    pub(super) fn source_brine_design(&self) -> Result<BrinePurificationDesign> {
        let node = self
            .environment
            .lake_node()
            .ok_or_else(|| error("brine source"))?;
        design_from_stock(
            &self.environment.water_nodes()[&node].stock,
            PurificationSettings::bundled().map_err(error)?,
        )
    }
    /// Recompute future templates only. No money or historical observation is
    /// changed, no impurity is retroactively added to a pure-salt shipment.
    pub(super) fn adopt_brine_templates(&mut self, region: &Region, ids: &[u64]) -> Result<()> {
        for id in ids {
            let old = self.factories[id].clone();
            if old.method != FactoryMethod::Ammonia
                || region.truth().kind() == chemifacta_world::RegionKind::AridPlateau
            {
                continue;
            }
            let mut settings = old.soda_settings();
            // Old fuel rules cannot meter a shared lime supply. Their FUTURE
            // production adopts the existing current revision, not a new one.
            settings.fuel_model_revision = 3;
            settings.leblanc_furnace_efficiency = 0.0;
            settings.solvay_furnace_efficiency = 0.0;
            if settings.brine_purification.is_none() {
                settings.brine_purification = Some(self.source_brine_design()?);
            }
            let design = FactoryDesign::Soda {
                route: SodaRoute::Solvay,
                settings: Box::new(settings),
            };
            let mut quote = self.quote_build_design(
                region,
                old.site,
                design.clone(),
                old.size,
                old.capacity_factor,
                None,
                None,
            )?;
            if let Some(intake) = self.factory_intake(*id)?.map(|x| x.0)
                && quote.intakes.iter().any(|q| q.node == intake)
                && quote.intake.map(|i| quote.intakes[i].node) != Some(intake)
            {
                quote = self.quote_build_design(
                    region,
                    old.site,
                    design,
                    old.size,
                    old.capacity_factor,
                    Some(intake),
                    None,
                )?;
            }
            // Preserve a pre-BAL6 fixed hired crew, as the existing lime
            // migration does. Past costs and staff are not silently revoked.
            let ratings = CapacitySettings::bundled()?;
            let legacy = ratings.legacy_crew(old.size);
            if old.crew_per_shift == legacy.crew_per_shift
                && old.shifts_per_day == legacy.shifts_per_day
                && old.crew_count == legacy.crew_count()?
            {
                let labor = crate::EconomyConfig::bundled()?.labor_per_equipment_day;
                quote.operating_silver_per_day = quote
                    .operating_silver_per_day
                    .checked_sub(quote.crew_count * labor)
                    .and_then(|n| n.checked_add(old.crew_count * labor))
                    .ok_or_else(|| error("legacy crew cost overflow"))?;
                quote.crew_per_shift = old.crew_per_shift;
                quote.shifts_per_day = old.shifts_per_day;
                quote.crew_count = old.crew_count;
            }
            let mut previous = old.feeds.clone();
            let mut feeds = quote.feeds;
            for feed in &mut feeds {
                if let Some(i) = previous.iter().position(|f| f.port == feed.port) {
                    feed.stock = previous.remove(i).stock;
                }
            }
            // Retain obsolete input ports for the exact already-booked lots.
            // They make no future purchase and consume no material by magic.
            for mut feed in previous {
                feed.daily_stock = Stock::default();
                feeds.push(feed);
            }
            let f = self.factories.get_mut(id).expect("factory");
            if f.purification_installation.is_none() {
                f.purification_installation =
                    quote
                        .capacity
                        .purification_equipment
                        .clone()
                        .map(|equipment| PurificationInstallation {
                            equipment,
                            construction_silver: quote.construction_silver,
                        });
            }
            f.settings = stored(&quote.settings);
            f.brine_purification = quote.settings.brine_purification;
            f.product_kg_per_day = quote.product_kg_per_day;
            f.capacity = quote.capacity;
            f.crew_per_shift = quote.crew_per_shift;
            f.shifts_per_day = quote.shifts_per_day;
            f.crew_count = quote.crew_count;
            f.operating_silver_per_day = quote.operating_silver_per_day;
            f.equipment_count = quote.equipment_count;
            f.feeds = feeds;
            f.outputs = quote.outputs;
            f.process_cache = ProcessCache::default();
        }
        Ok(())
    }
    /// Actual held salt, including delivered legacy pure NaCl, determines the
    /// reacting batch. The source composition only determines NEW intakes.
    pub(super) fn refresh_brine_batches(&mut self, region: &Region) -> Result<()> {
        let ids: Vec<_> = self.factories.keys().copied().collect();
        let mut changed = Vec::new();
        for id in ids {
            let f = self.factories.get_mut(&id).expect("factory");
            let Some(current) = f.brine_purification.clone() else {
                continue;
            };
            let legacy: Vec<_> = f
                .feeds
                .iter()
                .enumerate()
                .filter(|(_, p)| p.port == "salt-intake:feed" && p.daily_stock.entries().is_empty())
                .map(|(i, _)| i)
                .collect();
            let Some(raw) = f
                .feeds
                .iter()
                .position(|p| p.port == "raw-brine-intake:feed")
            else {
                continue;
            };
            for i in legacy {
                let old = std::mem::take(&mut f.feeds[i].stock);
                merge(&mut f.feeds[raw].stock, &canonical_brine_stock(&old)?)?;
            }
            f.feeds[raw].stock = canonical_brine_stock(&f.feeds[raw].stock)?;
            if f.feeds[raw]
                .stock
                .mass(&Chemical::new("Na+", Phase::Aqueous)?)
                .0
                == 0
            {
                continue;
            }
            let actual = design_from_stock(&f.feeds[raw].stock, current.conditions)?;
            // Integer boundary inventories quantize each constituent separately.
            // Keep the current recipe while the held composition differs only
            // by that accumulated ug rounding; all residual stock stays owned.
            // A chemical change (including mixing legacy pure salt) is solved.
            let na = mass(&f.feeds[raw].stock)? as f64;
            let rounding = 16.0 * (f.produced_days + 2) as f64 + 64.0 * f64::EPSILON * na;
            let chemical_change = actual.impurities_kg_per_kg_nacl.iter().any(|(k, v)| {
                (v - current
                    .impurities_kg_per_kg_nacl
                    .get(k)
                    .copied()
                    .unwrap_or(0.0))
                .abs()
                    * na
                    > rounding
            });
            let chemical_change = chemical_change
                || actual
                    .extra_components_kg_per_kg_nacl
                    .iter()
                    .chain(current.extra_components_kg_per_kg_nacl.iter())
                    .any(|(k, _)| {
                        (actual
                            .extra_components_kg_per_kg_nacl
                            .get(k)
                            .copied()
                            .unwrap_or(0.0)
                            - current
                                .extra_components_kg_per_kg_nacl
                                .get(k)
                                .copied()
                                .unwrap_or(0.0))
                        .abs()
                            * na
                            > rounding
                    });
            // A disappearing trace constituent must never make an otherwise
            // stocked batch wait for an obsolete recipe. Re-solve its actual
            // held composition even inside the ug rounding envelope.
            let sodium = Chemical::new("Na+", Phase::Aqueous)?;
            let trace_shortage = f.feeds[raw].stock.mass(&sodium).0
                >= f.feeds[raw].daily_stock.mass(&sodium).0
                && !contains(&f.feeds[raw].stock, &f.feeds[raw].daily_stock);
            if chemical_change || trace_shortage {
                f.brine_purification = Some(actual);
                changed.push(id);
            }
        }
        self.refresh_existing_brine_templates(region, &changed)
    }
    /// Composition updates do not choose a new water intake or rebuild the
    /// public siting search. Keep the installed sources; evaluate the actual
    /// chemistry/capacity and re-quote only each changed daily freight lot.
    fn refresh_existing_brine_templates(&mut self, region: &Region, ids: &[u64]) -> Result<()> {
        let model = process_model()?;
        let ratings = CapacitySettings::bundled()?;
        let costs = bundled_costs()?;
        let labor = crate::EconomyConfig::bundled()?.labor_per_equipment_day;
        for id in ids {
            let old = self.factories[id].clone();
            let settings = old.soda_settings();
            let plan = old.solved()?;
            let capacity = ratings.evaluate_scaled(
                model,
                SodaRoute::Solvay,
                &settings,
                old.size,
                old.capacity_factor,
            )?;
            let mut crew = ratings.crew_scaled(
                model,
                SodaRoute::Solvay,
                &settings,
                old.size,
                old.capacity_factor,
                &capacity,
            )?;
            let legacy = ratings.legacy_crew(old.size);
            if old.crew_per_shift == legacy.crew_per_shift
                && old.shifts_per_day == legacy.shifts_per_day
                && old.crew_count == legacy.crew_count()?
            {
                crew = capacity::Crew {
                    crew_per_shift: legacy.crew_per_shift,
                    shifts_per_day: legacy.shifts_per_day,
                };
            }
            let mut previous = old.feeds.clone();
            let mut feeds = Vec::new();
            let mut outputs = BTreeMap::new();
            let mut missing = false;
            for load in &plan.loads {
                let stock = load_stock(load, capacity.product_kg_per_day)?;
                if mass(&stock)? == 0 {
                    continue;
                }
                if !load.incoming {
                    outputs.insert(load.port.clone(), stock);
                    continue;
                }
                if !load.transport_required {
                    continue;
                }
                let Some(i) = previous.iter().position(|p| p.port == load.port) else {
                    missing = true;
                    break;
                };
                let mut feed = previous.remove(i);
                feed.daily_stock = stock;
                let mut request = feed.route.request.clone();
                request.amount = FreightGrams(
                    u64::try_from(mass(&feed.daily_stock)?.div_ceil(1_000_000)).map_err(error)?,
                );
                feed.route = self
                    .logistics
                    .network()
                    .route(self.logistics.catalog(), &request)?;
                feeds.push(feed);
            }
            if missing {
                self.adopt_brine_templates(region, &[*id])?;
                continue;
            }
            for mut p in previous {
                p.daily_stock = Stock::default();
                feeds.push(p);
            }
            let mut operating = crew
                .crew_count()?
                .checked_mul(labor)
                .ok_or_else(|| error("labor overflow"))?;
            for feed in feeds.iter().filter(|p| !p.daily_stock.entries().is_empty()) {
                operating = operating
                    .checked_add(purchase_cost(feed, costs)?)
                    .and_then(|n| n.checked_add(feed.route.cost_microcredits.div_ceil(1_000_000)))
                    .ok_or_else(|| error("operating cost overflow"))?;
            }
            operating = operating
                .checked_add(disposal_cost(&outputs, costs)?)
                .and_then(|n| {
                    n.checked_add(
                        charge_value(
                            plan.external_heating_gj_per_t * capacity.product_kg_per_day / 1000.0
                                * costs.external_heat_per_gj,
                        )
                        .ok()?,
                    )
                })
                .ok_or_else(|| error("operating cost overflow"))?;
            let f = self.factories.get_mut(id).expect("factory");
            f.product_kg_per_day = capacity.product_kg_per_day;
            f.capacity = capacity;
            f.crew_per_shift = crew.crew_per_shift;
            f.shifts_per_day = crew.shifts_per_day;
            f.crew_count = crew.crew_count()?;
            f.feeds = feeds;
            f.outputs = outputs;
            f.operating_silver_per_day = operating;
            f.process_cache = ProcessCache::default();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_trace_counterion_is_not_erased_by_neutral_chloride_bookkeeping() {
        let stock = Stock::new([
            (
                Chemical::new("NaCl", Phase::Aqueous).unwrap(),
                Micrograms(10_000_000_000),
            ),
            (
                Chemical::new("NH4+", Phase::Aqueous).unwrap(),
                Micrograms(4),
            ),
            (Chemical::new("Cl-", Phase::Aqueous).unwrap(), Micrograms(8)),
        ])
        .unwrap();
        assert_eq!(neutral_brine_stock(&stock).unwrap(), stock);
    }
}
