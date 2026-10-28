use serde::{Deserialize, Serialize};

use crate::{Chemical, Error, Phase, Result, Stock, ensure};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub x_m: i64,
    pub z_m: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirModel {
    pub wind_x_m_s: f64,
    pub wind_z_m_s: f64,
    pub minimum_distance_m: f64,
    pub maximum_distance_m: f64,
    pub sigma_y_intercept_m: f64,
    pub sigma_y_slope: f64,
    pub sigma_z_intercept_m: f64,
    pub sigma_z_slope: f64,
    pub hcl_dry_removal_s: f64,
    pub so2_dry_removal_s: f64,
    pub wet_removal_per_mm_day_s: f64,
}
impl AirModel {
    pub fn bundled() -> Result<Self> {
        Self::from_toml(include_str!("../../../data/environment/model.toml"))
    }
    pub fn from_toml(text: &str) -> Result<Self> {
        let model: Self = toml::from_str(text).map_err(|e| Error::Invalid(e.to_string()))?;
        model.validate()?;
        Ok(model)
    }
    pub(crate) fn validate(&self) -> Result<()> {
        let values = [
            self.wind_x_m_s,
            self.wind_z_m_s,
            self.minimum_distance_m,
            self.maximum_distance_m,
            self.sigma_y_intercept_m,
            self.sigma_y_slope,
            self.sigma_z_intercept_m,
            self.sigma_z_slope,
            self.hcl_dry_removal_s,
            self.so2_dry_removal_s,
            self.wet_removal_per_mm_day_s,
        ];
        ensure(values.iter().all(|x| x.is_finite()), "nonfinite air model")?;
        ensure(
            (0.5..=20.0).contains(&self.speed())
                && self.minimum_distance_m >= 1.0
                && self.maximum_distance_m > self.minimum_distance_m
                && self.maximum_distance_m <= 50_000.0,
            "air model wind/distance range",
        )?;
        ensure(
            self.sigma_y_intercept_m > 0.0
                && self.sigma_z_intercept_m > 0.0
                && self.sigma_y_slope > 0.0
                && self.sigma_z_slope > 0.0,
            "plume spreads",
        )?;
        ensure(
            [
                self.hcl_dry_removal_s,
                self.so2_dry_removal_s,
                self.wet_removal_per_mm_day_s,
            ]
            .iter()
            .all(|v| (0.0..=0.01).contains(v)),
            "removal rate range",
        )
    }
    pub fn speed(&self) -> f64 {
        self.wind_x_m_s.hypot(self.wind_z_m_s)
    }
    fn xy(&self, source: Point, receptor: Point) -> (f64, f64) {
        let dx = receptor.x_m as f64 - source.x_m as f64;
        let dz = receptor.z_m as f64 - source.z_m as f64;
        (
            (dx * self.wind_x_m_s + dz * self.wind_z_m_s) / self.speed(),
            (-dx * self.wind_z_m_s + dz * self.wind_x_m_s) / self.speed(),
        )
    }
    fn removal(&self, chemical: &Chemical, rain_mm_day: f64, wet: bool) -> f64 {
        let dry = if chemical.is("HCl") {
            self.hcl_dry_removal_s
        } else if chemical.is("SO2") {
            self.so2_dry_removal_s
        } else {
            return 0.0;
        };
        dry * if wet { 1.0 } else { 0.25 } + self.wet_removal_per_mm_day_s * rain_mm_day
    }
    /// Simplified reflected Gaussian at z=0. H=0 only; positive downwind
    /// distances 50 m..50 km by default. None means outside model range.
    /// This is a steady daily-rate diagnostic, never an additional air stock.
    pub fn ground_ug_m3(
        &self,
        plume: &Plume,
        receptor: Point,
        formula: &str,
    ) -> Result<Option<f64>> {
        self.validate()?;
        plume.validate()?;
        Chemical::new(formula, Phase::Gas)?;
        let (x, y) = self.xy(plume.source, receptor);
        if x < self.minimum_distance_m || x > self.maximum_distance_m {
            return Ok(None);
        }
        let sy = self.sigma_y_intercept_m + self.sigma_y_slope * x;
        let sz = self.sigma_z_intercept_m + self.sigma_z_slope * x;
        let mut concentration = 0.0;
        for (c, m) in plume.emitted.entries() {
            if c.is(formula) {
                let k = self.removal(c, plume.rain_mm_day, true);
                concentration += (m.0 as f64 / 86400.0)
                    / (std::f64::consts::PI * self.speed() * sy * sz)
                    * (-0.5 * (y / sy).powi(2) - k * x / self.speed()).exp();
            }
        }
        ensure(concentration.is_finite(), "air concentration overflow")?;
        Ok(Some(concentration))
    }
    pub(crate) fn deposit(
        &self,
        plume: &Plume,
        surfaces: &[Surface],
    ) -> Result<(Vec<(SurfaceTarget, Stock)>, Stock)> {
        let mut deposited = Vec::new();
        let mut remaining = plume.emitted.clone();
        for (c, m) in plume.emitted.entries() {
            if !c.is("HCl") && !c.is("SO2") {
                continue;
            }
            let mut weights = Vec::new();
            for surface in surfaces {
                let (x, y) = self.xy(plume.source, surface.position);
                if x < self.minimum_distance_m || x > self.maximum_distance_m {
                    continue;
                }
                let sy = self.sigma_y_intercept_m + self.sigma_y_slope * x;
                let k = self.removal(c, plume.rain_mm_day, surface.wet);
                // First-order column loss, quadrature over actual surface areas.
                let weight = k / self.speed()
                    * (-k * x / self.speed() - 0.5 * (y / sy).powi(2)).exp()
                    / ((2.0 * std::f64::consts::PI).sqrt() * sy)
                    * surface.area_m2 as f64;
                ensure(weight.is_finite() && weight >= 0.0, "deposition overflow")?;
                if weight > 0.0 {
                    weights.push((surface.target, weight));
                }
            }
            let sum: f64 = weights.iter().map(|(_, w)| w).sum();
            ensure(sum.is_finite(), "deposition sum overflow")?;
            // Coarse-grid quadrature may exceed unity: bound the finite budget.
            // Integer allocation leaves all rounding residue in exported air.
            let mut budget = m.0;
            for (target, weight) in weights {
                let amount = ((m.0 as f64 * weight / sum.max(1.0)).floor() as u128).min(budget);
                if amount != 0 {
                    let mut stock = Stock::default();
                    stock.add_one(Chemical::new(c.formula(), Phase::Aqueous)?, amount)?;
                    deposited.push((target, stock));
                    remaining.remove(c, amount)?;
                    budget -= amount;
                }
            }
        }
        Ok((deposited, remaining))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Copy, Serialize, Deserialize)]
pub enum SurfaceTarget {
    Water(u32),
    Land(u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Surface {
    pub position: Point,
    pub area_m2: u64,
    pub wet: bool,
    pub target: SurfaceTarget,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plume {
    pub facility_id: u64,
    pub source: Point,
    pub emitted: Stock,
    pub rain_mm_day: f64,
}
impl Plume {
    pub(crate) fn validate(&self) -> Result<()> {
        self.emitted.validate()?;
        ensure(
            self.emitted
                .entries()
                .keys()
                .all(|c| c.phase() == Phase::Gas),
            "nongas plume",
        )?;
        ensure(
            self.rain_mm_day.is_finite() && (0.0..=1000.0).contains(&self.rain_mm_day),
            "invalid daily rain",
        )
    }
}
