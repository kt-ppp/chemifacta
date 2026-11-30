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
/// HP1d.1: a brine source as the ammonia process takes it, without the
/// dissolved species it has no data for (e.g. SO2(aq) from a kiln's flue
/// gas), which the daily intake passes back with the rest of the water
/// without reacting them (CER1d, question 3 case B) [simplification: their
/// reaction with the brine's ammonia is a trace and not counted]. A source
/// holding only species the process knows is returned unchanged.
fn process_source(liquor: &Stock) -> Result<Stock> {
    let (_, passed) = process_takes(&canonical_brine_stock(liquor)?)?;
    let mut taken = liquor.clone();
    if !passed.entries().is_empty() {
        subtract(&mut taken, &passed)?;
    }
    Ok(taken)
}
/// Net charge (C) of a stock's dissolved species at the integer boundary.
pub(super) fn stock_charge_c(stock: &Stock) -> Result<f64> {
    let model = process_model()?;
    let mut q = 0.0;
    for (c, m) in stock.entries() {
        if c.phase() != Phase::Aqueous || m.0 == 0 {
            continue;
        }
        let z = model
            .species(c.formula(), chemifacta_core::species::Phase::Aqueous)?
            .formula()
            .charge_number() as f64;
        if z != 0.0 {
            q += m.0 as f64 / 1e9 / model.molar_mass(c.formula())? * z * 96485.33212;
        }
    }
    Ok(q)
}

/// PROC5b.1 (C1): whether reusing `lot` would push the held integer-boundary
/// residual charge of `stock` past zero or away from it.
///
/// In the effluent representation the counterions stay ions, so a re-solved
/// daily lot carries its share `f` of the stock's residual `q_S` (charge
/// `q_T ≈ f·q_S`). Lots also bring a residual `δ` a day. Reused for `k` days
/// the lot removes `k·q_T`; past zero the residual swung the other way and
/// doubled at each later re-solve (region 2, day ~400, PROC5b.md 15). A lot
/// is kept while `|q_T| ≤ ε_T` (its own ug rounding,
/// `ε_T = Σ 1 ug·|z_i|·F / M_i`) or while `q_T·q_S > 0` and `|q_T| ≤ |q_S|`.
/// Otherwise the composition is re-solved, giving `|q_T| = f·|q_S| ≤ |q_S|`
/// for a stock holding at least one lot. Consumption then never increases
/// `|q_S|`; with incoming `δ` the residual settles near `δ/f` instead of
/// accumulating. A stock that does not yet hold a lot is not consumed.
pub(super) fn lot_overshoots_residual(stock: &Stock, lot: &Stock) -> Result<bool> {
    if !contains(stock, lot) {
        return Ok(false);
    }
    let model = process_model()?;
    let mut rounding = 0.0;
    for (c, m) in lot.entries() {
        if c.phase() != Phase::Aqueous || m.0 == 0 {
            continue;
        }
        let z = model
            .species(c.formula(), chemifacta_core::species::Phase::Aqueous)?
            .formula()
            .charge_number()
            .unsigned_abs() as f64;
        rounding += 1e-9 / model.molar_mass(c.formula())? * z * 96485.33212;
    }
    let q_lot = stock_charge_c(lot)?;
    let q_stock = stock_charge_c(stock)?;
    Ok(q_lot.abs() > rounding && (q_lot * q_stock <= 0.0 || q_lot.abs() > q_stock.abs()))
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
/// SALT1b-3: `design_from_stock` for the salt module (dissolved salt).
pub(super) fn design_from_stock_with(
    stock: &Stock,
    conditions: PurificationSettings,
) -> Result<BrinePurificationDesign> {
    design_from_stock(stock, conditions)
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
    let (charge, uncertainty, absolute_charge) = raw_charge(&raw)?;
    let model = process_model()?;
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
    let uncertainty = uncertainty + charge.abs();
    let d = BrinePurificationDesign {
        dissolved_salt: false,
        impurities_kg_per_kg_nacl,
        extra_components_kg_per_kg_nacl,
        charge_uncertainty_c_per_mol_nacl: uncertainty
            / (na as f64 / 1e9 / model.molar_mass("NaCl")?),
        conditions,
    };
    d.validate()?;
    Ok(d)
}

/// The signed boundary charge (C) of a neutral-represented raw brine stock,
/// the ug precision of its ionic constituents (C) and its absolute ionic
/// charge (C): `design_from_stock` accepts `|charge| <= precision + 2e-9 *
/// absolute`.
fn raw_charge(raw: &Stock) -> Result<(f64, f64, f64)> {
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
    Ok((charge, uncertainty, absolute_charge))
}

/// LOC2: Brine purification design built solely from the latest dissolved-salt
/// analysis (`DissolvedComponentMgPerWaterLiter`) in player knowledge.
#[derive(Debug, Clone, PartialEq)]
pub struct AnalyzedBrine {
    pub design: BrinePurificationDesign,
    pub day: u64,
}

struct AnalyzedBrineComponents {
    day: u64,
    nacl: u64,
    mgcl2: u64,
    cacl2: u64,
    na2so4: u64,
    kcl: Option<u64>,
}

fn latest_brine_components(
    knowledge: &chemifacta_world::PlayerKnowledge,
    lake: LakeId,
) -> Option<AnalyzedBrineComponents> {
    let report = knowledge
        .reports()
        .iter()
        .filter(|r| {
            r.target == SurveyTarget::Lake(lake)
                && r.measurements.iter().any(|m| {
                    matches!(
                        m.property,
                        chemifacta_world::Property::DissolvedComponentMgPerWaterLiter(_)
                    )
                })
        })
        .max_by_key(|r| (r.day, r.id))?;
    let find_salt = |target: Substance| -> Option<u64> {
        report.measurements.iter().find_map(|m| {
            (m.property == chemifacta_world::Property::DissolvedComponentMgPerWaterLiter(target))
                .then_some(m.estimate.value)
        })
    };
    Some(AnalyzedBrineComponents {
        day: report.day,
        nacl: find_salt(Substance::NaCl)?,
        mgcl2: find_salt(Substance::MgCl2)?,
        cacl2: find_salt(Substance::CaCl2)?,
        na2so4: find_salt(Substance::Na2SO4)?,
        kcl: find_salt(Substance::KCl),
    })
}

/// LOC2 (SALT1c): Convert the latest 4-salt dissolved component report in player
/// knowledge into a synthetic `Stock` per 1,000 kg of water (`1 mg/L H2O = 1 g`
/// per `1,000 kg H2O`). Returns `Ok(None)` until all four core salts are
/// measured; never reads the lake's true composition.
pub(super) fn analyzed_brine_stock(region: &Region) -> Result<Option<(Stock, u64)>> {
    let Some(c) = region
        .truth()
        .lakes()
        .iter()
        .find_map(|lake| latest_brine_components(region.knowledge(), lake.id))
    else {
        return Ok(None);
    };
    let mut entries = vec![(
        Chemical::new("H2O", Phase::Liquid)?,
        Micrograms(1_000_000_000_000),
    )];
    for (formula, mg_per_l) in [
        ("NaCl", c.nacl),
        ("MgCl2", c.mgcl2),
        ("CaCl2", c.cacl2),
        ("Na2SO4", c.na2so4),
    ]
    .into_iter()
    .chain(c.kcl.map(|k| ("KCl", k)))
    {
        if mg_per_l > 0 {
            entries.push((
                Chemical::new(formula, Phase::Aqueous)?,
                Micrograms(u128::from(mg_per_l) * 1_000_000),
            ));
        }
    }
    Ok(Some((Stock::new(entries)?, c.day)))
}

/// LOC2: Convert the latest `SurveyReport` containing dissolved salt component
/// measurements (`DissolvedComponentMgPerWaterLiter`) for `lake` into a
/// `BrinePurificationDesign` plus the analysis day.
///
/// Requires all four core salts (`NaCl` > 0, `MgCl2`, `CaCl2`, `Na2SO4`); if any
/// is absent (or `NaCl == 0`), returns `Ok(None)`. Optional components absent
/// from the report (`KCl`, unmeasured pollutants) are omitted.
pub fn design_from_knowledge(
    knowledge: &chemifacta_world::PlayerKnowledge,
    lake: LakeId,
    conditions: PurificationSettings,
) -> Result<Option<AnalyzedBrine>> {
    conditions.validate().map_err(error)?;
    let Some(c) = latest_brine_components(knowledge, lake) else {
        return Ok(None);
    };
    if c.nacl == 0 {
        return Ok(None);
    }
    let mut impurities_kg_per_kg_nacl = BTreeMap::from([
        ("MgCl2".to_owned(), c.mgcl2 as f64 / c.nacl as f64),
        ("CaCl2".to_owned(), c.cacl2 as f64 / c.nacl as f64),
        ("Na2SO4".to_owned(), c.na2so4 as f64 / c.nacl as f64),
    ]);
    if let Some(kcl) = c.kcl {
        impurities_kg_per_kg_nacl.insert("KCl".to_owned(), kcl as f64 / c.nacl as f64);
    }
    let design = BrinePurificationDesign {
        dissolved_salt: false,
        impurities_kg_per_kg_nacl,
        extra_components_kg_per_kg_nacl: BTreeMap::new(),
        charge_uncertainty_c_per_mol_nacl: 0.0,
        conditions,
    };
    design.validate()?;
    Ok(Some(AnalyzedBrine { design, day: c.day }))
}

/// LOC2: Analysed brine design for `region`'s lake from `region.knowledge()`,
/// never inspecting `lake.stock` or hidden water composition.
pub fn analyzed_brine_design(
    region: &Region,
    conditions: PurificationSettings,
) -> Result<Option<AnalyzedBrine>> {
    conditions.validate().map_err(error)?;
    for lake in region.truth().lakes() {
        if let Some(found) = design_from_knowledge(region.knowledge(), lake.id, conditions)? {
            return Ok(Some(found));
        }
    }
    Ok(None)
}
impl RegionalIndustry {
    pub(super) fn source_brine_design(&self, region: &Region) -> Result<BrinePurificationDesign> {
        self.source_brine_design_with(region, PurificationSettings::bundled().map_err(error)?)
    }
    /// Source brine composition from this region's water node combined with
    /// caller-selected `PurificationSettings`. Keeps composition private to
    /// the simulation boundary. SALT1b-2 (decision 4a): the lake's drawable
    /// liquor at the boundary (`region` gives the lake's temperature).
    /// HP1d.1: CER1d's intake rule for the design too (`process_source`), so
    /// a works can be built where flue gas has already reached the water.
    pub fn source_brine_design_with(
        &self,
        region: &Region,
        conditions: PurificationSettings,
    ) -> Result<BrinePurificationDesign> {
        conditions.validate().map_err(error)?;
        design_from_stock(
            &process_source(&self.lake_brine_view(region)?.liquor)?,
            conditions,
        )
    }
    /// Recompute future templates only. No money or historical observation is
    /// changed, no impurity is retroactively added to a pure-salt shipment.
    pub(super) fn adopt_brine_templates(&mut self, region: &Region, ids: &[u64]) -> Result<()> {
        for id in ids {
            let old = self.factories[id].clone();
            // SALT1b-2 (decision 4b): region 6's works too (its old pure-NaCl
            // intake retires like the other regions' did in PROC5).
            if old.method != FactoryMethod::Ammonia {
                continue;
            }
            let mut settings = old.soda_settings();
            // Old fuel rules cannot meter a shared lime supply. Their FUTURE
            // production adopts the existing current revision, not a new one.
            settings.fuel_model_revision = 3;
            settings.leblanc_furnace_efficiency = 0.0;
            settings.solvay_furnace_efficiency = 0.0;
            if settings.brine_purification.is_none() {
                settings.brine_purification = Some(self.source_brine_design(region)?);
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
                    PurificationInstallation::bought(&quote.capacity, quote.construction_silver);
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
            // SALT1b-3: an ammonia works dissolving salt keeps its ions at
            // the dissolver (`Factory::deliver`): the same refresh.
            let Some(raw) = f.feeds.iter().position(|p| {
                p.port == "raw-brine-intake:feed" || p.port == super::salt::SALT_DISSOLVER_PORT
            }) else {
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
            // PERF3 2-A: a kept recipe's lot no longer carries the held
            // stock's share of its residual charge (PROC5b.1 C1), so the
            // charge the arriving lots carry within their ug precision builds
            // up. Re-solve once it is half the precision the design accepts.
            let (q, precision, absolute) = raw_charge(&neutral_brine_stock(&f.feeds[raw].stock)?)?;
            let charge_drift = q.abs() > 0.5 * (precision + 2e-9 * absolute);
            let mut actual = design_from_stock(&f.feeds[raw].stock, current.conditions)?;
            actual.dissolved_salt = current.dissolved_salt;
            // Integer boundary inventories quantize each constituent separately.
            // Keep the current recipe while the held composition differs only
            // by that accumulated ug rounding or, PERF3 2-A, by no more than
            // `RECIPE_TOLERANCE` (of 1 kg per kg NaCl or of the ratio); all
            // residual stock stays owned. A chemical change (including mixing
            // legacy pure salt) or a surplus over one day's tolerance is solved.
            let na = mass(&f.feeds[raw].stock)? as f64;
            let rounding = 16.0 * (f.produced_days + 2) as f64 + 64.0 * f64::EPSILON * na;
            let ratio = |m: &BTreeMap<String, f64>, k: &str| m.get(k).copied().unwrap_or(0.0);
            let chemical_change = actual.impurities_kg_per_kg_nacl.iter().any(|(k, v)| {
                recipe_changed(
                    *v,
                    ratio(&current.impurities_kg_per_kg_nacl, k),
                    na,
                    rounding,
                )
            });
            let chemical_change = chemical_change
                || actual
                    .extra_components_kg_per_kg_nacl
                    .iter()
                    .chain(current.extra_components_kg_per_kg_nacl.iter())
                    .any(|(k, _)| {
                        recipe_changed(
                            ratio(&actual.extra_components_kg_per_kg_nacl, k),
                            ratio(&current.extra_components_kg_per_kg_nacl, k),
                            na,
                            rounding,
                        )
                    });
            // PERF3 2-A: the surplus the port collects beyond the recipe stays
            // within one day's tolerance (`recipe_surplus_exceeded`).
            let nacl = Chemical::new("NaCl", Phase::Aqueous)?;
            let held_nacl = neutral_brine_stock(&f.feeds[raw].stock)?.mass(&nacl).0 as f64;
            let daily_nacl = neutral_brine_stock(&f.feeds[raw].daily_stock)?
                .mass(&nacl)
                .0 as f64;
            let surplus = daily_nacl > 0.0
                && actual
                    .impurities_kg_per_kg_nacl
                    .keys()
                    .chain(actual.extra_components_kg_per_kg_nacl.keys())
                    .any(|k| {
                        let (held, recipe) = match actual.impurities_kg_per_kg_nacl.get(k) {
                            Some(&v) => (v, ratio(&current.impurities_kg_per_kg_nacl, k)),
                            None => (
                                ratio(&actual.extra_components_kg_per_kg_nacl, k),
                                ratio(&current.extra_components_kg_per_kg_nacl, k),
                            ),
                        };
                        recipe_surplus_exceeded(held, recipe, held_nacl, daily_nacl, rounding)
                    });
            // A disappearing trace constituent must never make an otherwise
            // stocked batch wait for an obsolete recipe. Re-solve its actual
            // held composition even inside the ug rounding envelope.
            let sodium = Chemical::new("Na+", Phase::Aqueous)?;
            let trace_shortage = f.feeds[raw].stock.mass(&sodium).0
                >= f.feeds[raw].daily_stock.mass(&sodium).0
                && !contains(&f.feeds[raw].stock, &f.feeds[raw].daily_stock);
            // PROC5b.1 (C1): never reuse a lot that would overshoot the held
            // integer-boundary residual (see `lot_overshoots_residual`).
            let overshoot =
                lot_overshoots_residual(&f.feeds[raw].stock, &f.feeds[raw].daily_stock)?;
            if chemical_change || surplus || charge_drift || trace_shortage || overshoot {
                f.brine_purification = Some(actual);
                changed.push(id);
            }
        }
        self.refresh_existing_brine_templates(region, &changed)
    }
    /// Composition updates do not choose a new water intake or rebuild the
    /// public siting search. Keep the installed sources; evaluate the actual
    /// chemistry/capacity and re-quote only each changed daily freight lot.
    pub(super) fn refresh_existing_brine_templates(
        &mut self,
        region: &Region,
        ids: &[u64],
    ) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let model = process_model()?;
        let ratings = CapacitySettings::bundled()?;
        let costs = bundled_costs()?;
        let labor = crate::EconomyConfig::bundled()?.labor_per_equipment_day;
        for id in ids {
            let old = self.factories[id].clone();
            let route = old
                .method
                .soda_route()
                .ok_or_else(|| error("template refresh of a non-soda works"))?;
            let settings = old.soda_settings();
            let plan = old.solved()?;
            let capacity =
                ratings.evaluate_scaled(model, route, &settings, old.size, old.capacity_factor)?;
            let mut crew = ratings.crew_scaled(
                model,
                route,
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
                // SALT1b-2/3: the merchant's lot follows the port's measure.
                if let Some(lot) = &feed.merchant_lot
                    && let Some(port) = super::salt::SaltPort::of(&feed)
                {
                    feed.merchant_lot = Some(port.lot(lot, &feed.daily_stock)?);
                }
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
                ensure(
                    route == SodaRoute::Solvay && settings.brine_purification.is_some(),
                    "factory input missing from its own plan",
                )?;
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
    /// PROC5b.1 A1: a soda train saved under the earlier heat rule (no
    /// direct-heat sizing) moves to the current one after loading, the way
    /// PROC5b.1 moved fixed-vessel trains. Future capacity, daily lots of the
    /// installed sources, crew (a pre-BAL6 fixed crew is kept) and running
    /// cost follow the current rule. Owned stocks, lots on their way, the
    /// ledger and past days are kept; nothing is charged retroactively. A
    /// purification train's upkeep basis records the current estimate, as
    /// PROC5b.1's migration does (PROC5b.md 13.2, 15).
    pub(super) fn adopt_direct_heat_rule(&mut self, region: &Region, ids: &[u64]) -> Result<()> {
        let model = process_model()?;
        let ratings = CapacitySettings::bundled()?;
        let mut moved = Vec::new();
        for id in ids {
            let f = &self.factories[id];
            if f.lead_chamber.is_some()
                || f.saltworks.is_some()
                || f.capacity.direct_heat_equipment.is_some()
            {
                continue;
            }
            let route = f
                .method
                .soda_route()
                .ok_or_else(|| error("direct-heat rule on a non-soda works"))?;
            let capacity = ratings.evaluate_scaled(
                model,
                route,
                &f.soda_settings(),
                f.size,
                f.capacity_factor,
            )?;
            if capacity.product_kg_per_day == f.product_kg_per_day {
                // Same design product: the daily lots and running cost stand.
                self.factories.get_mut(id).expect("factory").capacity = capacity;
            } else {
                moved.push(*id);
            }
        }
        self.refresh_existing_brine_templates(region, &moved)?;
        for id in ids {
            let f = &self.factories[id];
            let Some(route) = f.method.soda_route() else {
                continue;
            };
            if f.lead_chamber.is_some()
                || !chemifacta_industry::capital::purification_active(route, &f.soda_settings())
            {
                continue;
            }
            let construction = construction_silver(
                model,
                route,
                &f.soda_settings(),
                f.size,
                f.capacity_factor,
                f.capacity.purification_equipment.as_ref(),
                f.capacity
                    .direct_heat_equipment
                    .as_deref()
                    .unwrap_or_default(),
            )?;
            let f = self.factories.get_mut(id).expect("factory");
            f.purification_installation =
                PurificationInstallation::bought(&f.capacity, construction);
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

    /// The daily lot a design asks for (the process consumes this
    /// composition), as integer ug ions like `load_stock`.
    fn design_lot(d: &BrinePurificationDesign, nacl_kg: f64) -> Stock {
        let mut parts = vec![(Chemical::new("NaCl", Phase::Aqueous).unwrap(), nacl_kg)];
        for (f, r) in &d.impurities_kg_per_kg_nacl {
            parts.push((Chemical::new(f, Phase::Aqueous).unwrap(), nacl_kg * r));
        }
        for (key, r) in &d.extra_components_kg_per_kg_nacl {
            let (f, p) = key.rsplit_once('@').unwrap();
            let phase = if p == "s" {
                Phase::Solid
            } else {
                Phase::Aqueous
            };
            parts.push((Chemical::new(f, phase).unwrap(), nacl_kg * r));
        }
        canonical_brine_stock(&kg_stock(parts).unwrap()).unwrap()
    }
    fn salts(kg: f64) -> Stock {
        let mut s = kg_stock([
            (Chemical::new("NaCl", Phase::Aqueous).unwrap(), kg * 0.70),
            (Chemical::new("MgCl2", Phase::Aqueous).unwrap(), kg * 0.15),
            (Chemical::new("CaCl2", Phase::Aqueous).unwrap(), kg * 0.03),
            (Chemical::new("Na2SO4", Phase::Aqueous).unwrap(), kg * 0.10),
            (Chemical::new("KCl", Phase::Aqueous).unwrap(), kg * 0.02),
        ])
        .unwrap();
        // A trace effluent ion keeps the counterions as ions (effluent branch).
        merge(
            &mut s,
            &Stock::new([(Chemical::new("OH-", Phase::Aqueous).unwrap(), Micrograms(2))]).unwrap(),
        )
        .unwrap();
        s
    }
    /// Days of a 400 kg effluent-represented stock (two daily lots plus a
    /// 0.3 mg Cl- boundary residual, -0.82 C, inside the 2e-9 relative bound),
    /// refreshed every fifth day as a composition change would, and also on
    /// overshoot when `guard`. Deliveries carry a trace OH- without a
    /// counterion (-0.011 C a day). Returns |residual| for each day, or the
    /// design error that stops the day.
    fn run_effluent_stock(guard: bool, days: u64) -> std::result::Result<Vec<f64>, String> {
        let conditions = PurificationSettings::bundled().unwrap();
        let mut stock = canonical_brine_stock(&salts(400.0)).unwrap();
        merge(
            &mut stock,
            &Stock::new([(
                Chemical::new("Cl-", Phase::Aqueous).unwrap(),
                Micrograms(300),
            )])
            .unwrap(),
        )
        .unwrap();
        assert!(stock_charge_c(&stock).unwrap() < -0.8);
        let delivery = canonical_brine_stock(&salts(200.0)).unwrap();
        let mut lot = Stock::new([]).unwrap();
        let mut residuals = Vec::new();
        for day in 0..days {
            if day % 5 == 0 || (guard && lot_overshoots_residual(&stock, &lot).unwrap()) {
                let d =
                    design_from_stock(&stock, conditions).map_err(|e| format!("day {day}: {e}"))?;
                // One delivery's mass a day, so the stock holds two days.
                let per_kg_nacl = 1.0
                    + d.impurities_kg_per_kg_nacl.values().sum::<f64>()
                    + d.extra_components_kg_per_kg_nacl.values().sum::<f64>();
                lot = design_lot(&d, 200.0 / per_kg_nacl);
            }
            // As the factory does, wait a day when the integer lot is not held.
            if contains(&stock, &lot) {
                subtract(&mut stock, &lot).unwrap();
            }
            merge(&mut stock, &delivery).unwrap();
            residuals.push(stock_charge_c(&stock).unwrap().abs());
        }
        Ok(residuals)
    }
    /// PROC5b.1 C1 (PROC5b.md 14.9/15): the region 2 stop reproduced. A lot
    /// copying half of the residual and reused for five days swings it past
    /// zero by 1.5 times each refresh until the boundary check stops the day.
    #[test]
    fn a_reused_lot_amplified_the_effluent_residual_until_the_day_stopped() {
        let stopped = run_effluent_stock(false, 400).unwrap_err();
        assert!(stopped.contains("raw brine charge exceeds"), "{stopped}");
    }
    #[test]
    fn the_overshoot_guard_holds_the_effluent_residual_without_accumulating() {
        let r = run_effluent_stock(true, 1500).unwrap();
        let worst = |days: &[f64]| days.iter().copied().fold(0.0_f64, f64::max);
        // The -0.82 C start is consumed with the material, then the residual
        // stays at the incoming residual over the lot share: no later growth.
        let (early, late) = (worst(&r[50..750]), worst(&r[750..]));
        assert!(early < 0.25 && late < 0.25, "{early} {late} C");
        assert!(late <= early + 0.02, "{early} {late} C");
    }
    #[test]
    fn the_guard_keeps_a_lot_that_reduces_the_residual_without_overshoot() {
        let stock = canonical_brine_stock(&salts(400.0)).unwrap();
        let lot = canonical_brine_stock(&salts(200.0)).unwrap();
        // A neutral-to-rounding lot is always kept.
        assert!(!lot_overshoots_residual(&stock, &lot).unwrap());
        let excess = |ug: u128| {
            Stock::new([(
                Chemical::new("Cl-", Phase::Aqueous).unwrap(),
                Micrograms(ug),
            )])
            .unwrap()
        };
        let (mut held, mut half) = (stock.clone(), lot.clone());
        merge(&mut held, &excess(300)).unwrap();
        merge(&mut half, &excess(150)).unwrap();
        // Same sign and no larger than the held residual: kept.
        assert!(!lot_overshoots_residual(&held, &half).unwrap());
        // The held residual has been worked off: reusing the lot overshoots.
        assert!(lot_overshoots_residual(&stock, &half).unwrap());
        // A lot the stock cannot supply is not consumed today.
        assert!(!lot_overshoots_residual(&half, &held).unwrap());
    }

    fn water_report(
        id: u64,
        day: u64,
        center: Position,
        salts: &[(Substance, u64)],
    ) -> SurveyReport {
        use chemifacta_world::{
            Estimate, Measurement, Property, SurfaceObservation, SurveyArea, SurveyId, SurveyMethod,
        };
        SurveyReport {
            id: SurveyId(id),
            target: SurveyTarget::Lake(LakeId(1)),
            area: SurveyArea {
                center,
                radius_m: 0,
            },
            day,
            method: SurveyMethod::SampleAnalysis,
            surface: Some(SurfaceObservation::Water),
            measurements: salts
                .iter()
                .map(|&(s, val)| Measurement {
                    property: Property::DissolvedComponentMgPerWaterLiter(s),
                    estimate: Estimate {
                        value: val,
                        absolute_uncertainty: 50,
                    },
                })
                .collect(),
        }
    }

    #[test]
    fn loc2_design_from_knowledge_uses_latest_complete_analysis_and_ignores_omitted() {
        use chemifacta_world::{
            Estimate, Measurement, PlayerKnowledge, Property, SurveyArea, SurveyId, SurveyMethod,
        };
        let region = Region::generate(0x4348454d).unwrap();
        let center = region
            .truth()
            .terrain()
            .position(region.truth().lakes()[0].minimum)
            .unwrap();
        let conditions = PurificationSettings::bundled().unwrap();
        let mut knowledge = PlayerKnowledge::default();

        // Empty knowledge -> None.
        assert_eq!(
            design_from_knowledge(&knowledge, LakeId(1), conditions).unwrap(),
            None
        );

        // Bulk regional survey alone -> None.
        knowledge
            .apply(SurveyReport {
                id: SurveyId(1),
                target: SurveyTarget::Lake(LakeId(1)),
                area: SurveyArea {
                    center,
                    radius_m: 1_000,
                },
                day: 1,
                method: SurveyMethod::FieldMeasurement,
                surface: None,
                measurements: vec![Measurement {
                    property: Property::BulkSaltMgPerWaterLiter,
                    estimate: Estimate {
                        value: 100_000,
                        absolute_uncertainty: 500,
                    },
                }],
            })
            .unwrap();
        assert_eq!(
            design_from_knowledge(&knowledge, LakeId(1), conditions).unwrap(),
            None
        );

        // Missing any of the 4 required salts -> None.
        for incomplete in [
            vec![
                (Substance::MgCl2, 1_000),
                (Substance::CaCl2, 500),
                (Substance::Na2SO4, 200),
            ],
            vec![
                (Substance::NaCl, 100_000),
                (Substance::CaCl2, 500),
                (Substance::Na2SO4, 200),
            ],
            vec![
                (Substance::NaCl, 100_000),
                (Substance::MgCl2, 1_000),
                (Substance::Na2SO4, 200),
            ],
            vec![
                (Substance::NaCl, 100_000),
                (Substance::MgCl2, 1_000),
                (Substance::CaCl2, 500),
            ],
            vec![
                (Substance::NaCl, 0),
                (Substance::MgCl2, 1_000),
                (Substance::CaCl2, 500),
                (Substance::Na2SO4, 200),
            ],
        ] {
            let mut k = PlayerKnowledge::default();
            k.apply(water_report(10, 2, center, &incomplete)).unwrap();
            assert_eq!(
                design_from_knowledge(&k, LakeId(1), conditions).unwrap(),
                None,
                "{incomplete:?}"
            );
        }

        // Complete 4-salt analysis on day 2 with KCl.
        knowledge
            .apply(water_report(
                2,
                2,
                center,
                &[
                    (Substance::NaCl, 100_000),
                    (Substance::MgCl2, 2_000),
                    (Substance::CaCl2, 1_000),
                    (Substance::Na2SO4, 500),
                    (Substance::KCl, 300),
                ],
            ))
            .unwrap();
        let d2 = design_from_knowledge(&knowledge, LakeId(1), conditions)
            .unwrap()
            .unwrap();
        assert_eq!(d2.day, 2);
        assert_eq!(d2.design.impurities_kg_per_kg_nacl.len(), 4);
        assert!((d2.design.impurities_kg_per_kg_nacl["KCl"] - 0.003).abs() < 1e-12);
        assert!(d2.design.extra_components_kg_per_kg_nacl.is_empty());
        assert_eq!(d2.design.charge_uncertainty_c_per_mol_nacl, 0.0);

        // Newer bulk survey without components (day 3) does NOT override day 2 analysis.
        knowledge
            .apply(SurveyReport {
                id: SurveyId(3),
                target: SurveyTarget::Lake(LakeId(1)),
                area: SurveyArea {
                    center,
                    radius_m: 1_000,
                },
                day: 3,
                method: SurveyMethod::FieldMeasurement,
                surface: None,
                measurements: vec![Measurement {
                    property: Property::MassFractionPpm(Substance::NaCl),
                    estimate: Estimate {
                        value: 950_000,
                        absolute_uncertainty: 1_000,
                    },
                }],
            })
            .unwrap();
        assert_eq!(
            design_from_knowledge(&knowledge, LakeId(1), conditions).unwrap(),
            Some(d2)
        );

        // Newer component analysis on day 5 without KCl replaces day 2 (omits KCl).
        knowledge
            .apply(water_report(
                4,
                5,
                center,
                &[
                    (Substance::NaCl, 80_000),
                    (Substance::MgCl2, 4_000),
                    (Substance::CaCl2, 800),
                    (Substance::Na2SO4, 0),
                ],
            ))
            .unwrap();
        let d5 = design_from_knowledge(&knowledge, LakeId(1), conditions)
            .unwrap()
            .unwrap();
        assert_eq!(d5.day, 5);
        assert!(!d5.design.impurities_kg_per_kg_nacl.contains_key("KCl"));
        assert!((d5.design.impurities_kg_per_kg_nacl["MgCl2"] - 0.05).abs() < 1e-12);
        assert!((d5.design.impurities_kg_per_kg_nacl["CaCl2"] - 0.01).abs() < 1e-12);
        assert_eq!(d5.design.impurities_kg_per_kg_nacl["Na2SO4"], 0.0);

        // analyzed_brine_design depends only on knowledge, not true lake stock.
        let mut r1 = Region::generate(0x4348454d).unwrap();
        let mut r2 = Region::generate(0x52454732).unwrap();
        let c1 = r1
            .truth()
            .terrain()
            .position(r1.truth().lakes()[0].minimum)
            .unwrap();
        let c2 = r2
            .truth()
            .terrain()
            .position(r2.truth().lakes()[0].minimum)
            .unwrap();
        let salts = [
            (Substance::NaCl, 90_000),
            (Substance::MgCl2, 1_800),
            (Substance::CaCl2, 900),
            (Substance::Na2SO4, 450),
        ];
        r1.apply_survey(water_report(1, 0, c1, &salts)).unwrap();
        r2.apply_survey(water_report(1, 0, c2, &salts)).unwrap();
        assert_eq!(
            analyzed_brine_design(&r1, conditions).unwrap(),
            analyzed_brine_design(&r2, conditions).unwrap()
        );
    }
}
