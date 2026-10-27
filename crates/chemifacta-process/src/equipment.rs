use crate::{ProcessError, ProcessModel, model::require};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scale {
    Lab,
    Pilot,
    Industry,
}

/// Upright cylindrical vessel. Bottom heating surface is used for the pan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dimensions {
    pub diameter_m: f64,
    pub height_m: f64,
    pub fill_fraction: f64,
}
impl Dimensions {
    pub fn preset(scale: Scale) -> Self {
        let length = match scale {
            Scale::Lab => 0.1,
            Scale::Pilot => 1.0,
            Scale::Industry => 10.0,
        };
        Self {
            diameter_m: length,
            height_m: length,
            fill_fraction: 0.7,
        }
    }
    pub fn validate(&self) -> Result<(), ProcessError> {
        require(
            [self.diameter_m, self.height_m]
                .iter()
                .all(|v| v.is_finite() && *v > 0.0)
                && self.fill_fraction.is_finite()
                && (0.0..=1.0).contains(&self.fill_fraction)
                && self.fill_fraction > 0.0,
            "invalid cylinder dimensions",
        )?;
        require(
            self.volume_m3().is_finite()
                && self.heating_area_m2().is_finite()
                && self.volume_m3() > 0.0
                && self.heating_area_m2() > 0.0,
            "cylinder numeric range",
        )
    }
    pub fn heating_area_m2(&self) -> f64 {
        std::f64::consts::PI * self.diameter_m.powi(2) / 4.0
    }
    pub fn volume_m3(&self) -> f64 {
        self.heating_area_m2() * self.height_m
    }
    pub fn liquid_depth_m(&self) -> f64 {
        self.height_m * self.fill_fraction
    }
    pub fn working_volume_m3(&self) -> f64 {
        self.volume_m3() * self.fill_fraction
    }
    /// Dimensional estimate L/v for one circulation, not a measured mixing law.
    pub fn mixing_time_s(&self, velocity_m_s: f64) -> Result<f64, ProcessError> {
        self.validate()?;
        require(
            velocity_m_s.is_finite() && velocity_m_s > 0.0,
            "positive mixing velocity required",
        )?;
        let t = self.diameter_m / velocity_m_s;
        require(t.is_finite(), "mixing time overflow")?;
        Ok(t)
    }
    pub fn equipment_cost(&self, model: &ProcessModel) -> Result<f64, ProcessError> {
        self.validate()?;
        let p = &model.parameters;
        let cost =
            p.reference_cost * (self.volume_m3() / p.reference_volume_m3).powf(p.cost_exponent);
        require(cost.is_finite(), "cost overflow")?;
        Ok(cost)
    }
    /// Isothermal energy-limited surface evaporation over seconds. Fuel limit
    /// can only lower this heat-transfer bound. Density/Cp/L are model proxies.
    pub fn evaporated_fraction(
        &self,
        model: &ProcessModel,
        seconds: f64,
        delta_t_k: f64,
    ) -> Result<f64, ProcessError> {
        self.validate()?;
        require(
            seconds.is_finite() && seconds >= 0.0 && delta_t_k.is_finite() && delta_t_k >= 0.0,
            "invalid heat-transfer duration/driving temperature",
        )?;
        let p = &model.parameters;
        let f = p.heat_transfer_w_m2_k * self.heating_area_m2() * delta_t_k * seconds
            / (p.water_density_kg_m3 * self.working_volume_m3() * p.latent_heat_j_kg);
        require(f.is_finite(), "heat-transfer overflow")?;
        Ok(f.min(1.0))
    }
}
