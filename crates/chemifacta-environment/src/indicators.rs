use crate::{Environment, Error, Phase, Point, Result, Stock, material::elements};
use serde::{Deserialize, Serialize};

pub const CHLORIDE_SOURCE: &str = "https://www.who.int/docs/default-source/wash-documents/wash-chemicals/chloride-background-document.pdf";
pub const PH_SOURCE: &str =
    "https://www.epa.gov/sdwa/secondary-drinking-water-standards-guidance-nuisance-chemicals";
pub const HCL_SOURCE: &str = "https://iris.epa.gov/ChemicalLanding/&substance_nmbr=396";
/// CH1b: WHO global air quality guidelines (2021), ISBN 9789240034228,
/// recommended AQG levels: SO2 24-hour 40 ug/m3; NO2 24-hour 25 ug/m3
/// (annual 10). Values confirmed on secondary reports of the publication
/// (the PDF was not reachable by an automated request; docs/economy/CH1b-sources.md).
pub const WHO_AQG_SOURCE: &str = "https://www.who.int/publications/i/item/9789240034228";
pub const CALCIUM_SOURCE: &str = "https://cdn.who.int/media/docs/default-source/wash-documents/wash-chemicals/hardness-fs-new.pdf";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Indicator {
    pub value: Option<f64>,
    pub unit: String,
    pub lower_reference: Option<f64>,
    pub upper_reference: Option<f64>,
    /// None means unavailable value OR no applicable numerical reference.
    pub outside_reference: Option<bool>,
    pub source: String,
    pub interpretation: String,
}
fn indicator(
    value: Option<f64>,
    unit: &str,
    lower: Option<f64>,
    upper: Option<f64>,
    source: &str,
    note: &str,
) -> Indicator {
    Indicator {
        value,
        unit: unit.into(),
        lower_reference: lower,
        upper_reference: upper,
        outside_reference: value.and_then(|v| {
            (lower.is_some() || upper.is_some())
                .then_some(lower.is_some_and(|l| v < l) || upper.is_some_and(|u| v > u))
        }),
        source: source.into(),
        interpretation: note.into(),
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaterIndicators {
    pub chloride: Indicator,
    pub calcium: Indicator,
    pub ph: Indicator,
    pub model_notes: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CityIndicators {
    pub city_id: u32,
    pub water_node: u32,
    pub water: WaterIndicators,
    pub hcl_air: Indicator,
}

pub fn water_indicators(stock: &Stock) -> Result<WaterIndicators> {
    stock.validate()?;
    let liters = stock.water_liters();
    let mut chloride_mg = 0.0;
    let mut calcium_mg = 0.0;
    let mut acid = 0.0;
    let mut ionic = 0.0;
    let mut charge = 0.0;
    let mut charged_amount = 0.0;
    let mut ph_supported = true;
    let mut chloride_supported = true;
    let mut notes = vec!["Modelled dissolved equivalents per solvent-water L; not an instrument measurement. Solubility/activity and solute volume are omitted.".into()];
    for (c, m) in stock.iter() {
        if c.phase() == Phase::Solid {
            ph_supported = false;
            notes.push("Solid/suspended inventory is retained; dissolution, precipitation and sorption are unmodelled.".into());
            continue;
        }
        if c.is("H2O") {
            continue;
        }
        let parsed = c.parsed();
        let mol = m.0 as f64 / 1e9 / c.molar_mass_kg();
        if let Some(n) = parsed.composition().get("Ca") {
            calcium_mg += mol
                * f64::from(*n)
                * elements()
                    .get("Ca")
                    .expect("Ca")
                    .atomic_weight
                    .expect("Ca weight")
                * 1000.0;
        }
        let known_chloride = ["Cl-", "HCl", "NaCl", "KCl", "CaCl2", "MgCl2", "NH4Cl"]
            .iter()
            .any(|f| c.is(f));
        if let Some(n) = parsed.composition().get("Cl") {
            if known_chloride {
                chloride_mg += mol
                    * f64::from(*n)
                    * elements()
                        .get("Cl")
                        .expect("Cl")
                        .atomic_weight
                        .expect("Cl weight")
                    * 1000.0;
            } else {
                chloride_supported = false;
            }
        }
        let factor = if c.is("NaCl") || c.is("KCl") || c.is("HCl") || c.is("NaOH") || c.is("KOH") {
            1.0
        } else if c.is("CaCl2") || c.is("MgCl2") {
            3.0
        } else if ["H+", "OH-", "Cl-", "Na+", "K+", "Mg^2+", "Ca^2+"]
            .iter()
            .any(|f| c.is(f))
        {
            0.5 * f64::from(parsed.charge_number()).powi(2)
        } else if c.is("C3H8O3") {
            // Glycerol does not appreciably ionize in river water (pKa ~ 14):
            // include dissolved glycerol without blocking aqueous pH [simplification].
            0.0
        } else {
            ph_supported = false;
            0.0
        };
        ionic += mol * factor;
        charge += mol * f64::from(parsed.charge_number());
        charged_amount += mol * f64::from(parsed.charge_number()).abs();
        if c.is("HCl") || c.is("H+") {
            acid += mol;
        }
        if c.is("OH-") || c.is("NaOH") || c.is("KOH") {
            acid -= mol;
        }
    }
    let wet = liters > 0.0;
    let dilute = wet && ionic / liters <= 0.01;
    let neutral_charge = charge.abs() <= (charged_amount * 1e-6).max(1e-12);
    let ph = if wet && dilute && ph_supported && neutral_charge {
        // Ideal dilute 25 C strong acid/base model. Stable positive root of
        // h - Kw/h = acid equivalents/L. This diagnostic changes no stocks.
        let a = acid / liters;
        let root = (a * a + 4e-14).sqrt();
        let h = if a >= 0.0 {
            (a + root) / 2.0
        } else {
            2e-14 / (root - a)
        };
        Some(-h.log10())
    } else {
        None
    };
    if !wet {
        notes.push("Dry compartment: water concentrations and pH are unavailable.".into());
    }
    if !dilute || !ph_supported || !neutral_charge {
        notes.push("pH unavailable: requires electroneutral, unbuffered strong electrolytes, ionic strength <=0.01 mol/L, fixed 298.15 K; carbonate/NHx/SOx/sulfide/unknown chemistry is outside scope.".into());
    }
    if !chloride_supported {
        notes.push("Chlorine-bearing compounds without a chloride model present; chloride concentration unavailable.".into());
    }
    let report = WaterIndicators {
        chloride: indicator(
            (wet && chloride_supported).then(|| chloride_mg / liters),
            "mg/L",
            None,
            Some(250.0),
            CHLORIDE_SOURCE,
            "WHO approximate taste acceptability marker, not a health-based limit; depends on counter-ion.",
        ),
        calcium: indicator(
            wet.then(|| calcium_mg / liters),
            "mg/L",
            None,
            None,
            CALCIUM_SOURCE,
            "WHO supplies no numerical health-based calcium/hardness guideline; no exceedance classification.",
        ),
        ph: indicator(
            ph,
            "pH",
            Some(6.5),
            Some(8.5),
            PH_SOURCE,
            "US EPA nonmandatory secondary operational/aesthetic range; ideal unbuffered 25 C estimate, not real river pH.",
        ),
        model_notes: notes,
    };
    for value in [report.chloride.value, report.calcium.value, report.ph.value]
        .into_iter()
        .flatten()
    {
        if !value.is_finite() {
            return Err(Error::Overflow);
        }
    }
    Ok(report)
}

/// FAT1d: dissolved calcium and magnesium molality `(Ca, Mg)` in mol / kg water.
pub fn water_hardness_mol_per_kg(stock: &Stock) -> Result<Option<(f64, f64)>> {
    let water_kg = stock.water_mass().0 as f64 / 1e9;
    if water_kg <= 0.0 {
        return Ok(None);
    }
    let (mut ca_mol, mut mg_mol) = (0.0_f64, 0.0_f64);
    for (c, m) in stock.iter() {
        if c.phase() == Phase::Solid {
            continue;
        }
        let formula = c.formula();
        if !formula.contains("Ca") && !formula.contains("Mg") {
            continue;
        }
        let parsed = c.parsed();
        let comp = parsed.composition();
        let ca = comp.get("Ca").copied().unwrap_or(0);
        let mg = comp.get("Mg").copied().unwrap_or(0);
        if ca == 0 && mg == 0 {
            continue;
        }
        let mol = (m.0 as f64 / 1e9) / c.molar_mass_kg();
        ca_mol += mol * f64::from(ca);
        mg_mol += mol * f64::from(mg);
    }
    Ok(Some((ca_mol / water_kg, mg_mol / water_kg)))
}

/// FAT1d: water hardness expressed as mg CaCO3 per L (per kg solvent H2O).
pub fn water_hardness_caco3_mg_l(stock: &Stock) -> Result<Option<f64>> {
    let Some((ca, mg)) = water_hardness_mol_per_kg(stock)? else {
        return Ok(None);
    };
    static CACO3_KG_PER_MOL: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    let caco3_kg_per_mol = match CACO3_KG_PER_MOL.get() {
        Some(&v) => v,
        None => {
            let v = crate::material::Chemical::new("CaCO3", Phase::Solid)?.molar_mass_kg();
            *CACO3_KG_PER_MOL.get_or_init(|| v)
        }
    };
    // 1 mol CaCO3 = caco3_kg_per_mol * 1e6 mg -> mol/kg * caco3_kg_per_mol * 1e6 = mg/L.
    Ok(Some((ca + mg) * caco3_kg_per_mol * 1e6))
}

impl Environment {
    pub fn water_indicators(&self, id: u32) -> Result<WaterIndicators> {
        water_indicators(
            self.water_node_stock(id)
                .ok_or_else(|| Error::Invalid("missing water indicator node".into()))?,
        )
    }
    /// FAT1d: hardness as mg CaCO3 / L (per kg solvent H2O) at water node `id`.
    pub fn water_hardness_caco3_mg_l(&self, id: u32) -> Result<Option<f64>> {
        water_hardness_caco3_mg_l(
            self.water_node_stock(id)
                .ok_or_else(|| Error::Invalid("missing water indicator node".into()))?,
        )
    }
    pub fn hcl_air_indicator(&self, position: Point) -> Result<Indicator> {
        Ok(indicator(
            self.air_ug_m3(position, "HCl")?,
            "ug/m3",
            None,
            Some(20.0),
            HCL_SOURCE,
            "EPA IRIS chronic inhalation RfC 0.02 mg/m3 = 20 ug/m3; comparison to modelled daily stationary rate is screening only, not an acute limit or a chronic exposure assessment.",
        ))
    }
    /// CH1b: sulfur dioxide at ground level (the same plume model as HCl,
    /// with SO2's dry and wet removal).
    pub fn so2_air_indicator(&self, position: Point) -> Result<Indicator> {
        Ok(indicator(
            self.air_ug_m3(position, "SO2")?,
            "ug/m3",
            None,
            Some(40.0),
            WHO_AQG_SOURCE,
            "WHO 2021 AQG level, 24-hour mean 40 ug/m3 (99th percentile); comparison to the modelled steady daily rate is screening only.",
        ))
    }
    /// CH1b: nitrogen dioxide at ground level. The air model removes no NO2
    /// and does not convert NO to NO2 in the plume (a conservative and
    /// incomplete screening value).
    pub fn no2_air_indicator(&self, position: Point) -> Result<Indicator> {
        Ok(indicator(
            self.air_ug_m3(position, "NO2")?,
            "ug/m3",
            None,
            Some(25.0),
            WHO_AQG_SOURCE,
            "WHO 2021 AQG level, 24-hour mean 25 ug/m3 (annual 10); NO is not oxidised in the modelled plume and NO2 is not removed: screening only.",
        ))
    }
    /// Ground concentration of `formula` from today's plumes (None: near a
    /// source or beyond the model's range downwind).
    fn air_ug_m3(&self, position: Point, formula: &str) -> Result<Option<f64>> {
        let mut concentration = 0.0;
        let mut unavailable = false;
        for plume in &self.last_plumes {
            if !plume.emitted.iter().map(|(c, _)| c).any(|c| c.is(formula)) {
                continue;
            }
            match self.air.ground_ug_m3(plume, position, formula)? {
                Some(c) => concentration += c,
                None => {
                    // Upwind means zero contribution in this steady plume;
                    // near-source and beyond-range downwind are unavailable.
                    let dx = position.x_m as f64 - plume.source.x_m as f64;
                    let dz = position.z_m as f64 - plume.source.z_m as f64;
                    if dx * self.air.wind_x_m_s + dz * self.air.wind_z_m_s >= 0.0 {
                        unavailable = true;
                    }
                }
            }
        }
        Ok((!unavailable).then_some(concentration))
    }
    pub fn city_indicators(&self) -> Result<Vec<CityIndicators>> {
        self.intakes
            .iter()
            .map(|intake| {
                Ok(CityIndicators {
                    city_id: intake.city_id,
                    water_node: intake.water_node,
                    water: self.water_indicators(intake.water_node)?,
                    hcl_air: self.hcl_air_indicator(
                        self.water_node_position(intake.water_node)
                            .ok_or_else(|| Error::Invalid("missing intake node".into()))?,
                    )?,
                })
            })
            .collect()
    }
}
