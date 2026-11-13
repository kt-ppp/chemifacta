//! R2 internals. Equations: AIChE (1958) two-film NTU method as implemented
//! by the authors of ChemSep, The ChemSep Book, ch.18, eqs.18.5-18.9:
//! https://www.chemsep.org/book/docs/sample.pdf
//! Onda, Takeuchi & Okumoto (1968), JCEJ 1:56-62, eqs.1-3:
//! https://doi.org/10.1252/jcej.1.56 (primary scan at
//! https://semspub.epa.gov/work/09/1429.pdf).
//! The equations are empirical; all nominal loads, pure-water transport
//! proxies, tray geometry, turndown and HOG-as-HETP closure below are explicit
//! ENGINEERING ESTIMATES. They are not an NH3/brine industrial calibration.
use super::{
    AbsorberConditions, BrineDatabase, RecoveryConditions, RecoveryError, Temperature, require,
};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ContactorDesign {
    SieveTray,
    BubbleCapTray,
    /// Uniformly irrigated ceramic random packing; coke is not calibrated.
    Packed {
        height_m: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ContactorPerformance {
    /// Per actual tray; unity for a theoretical packing equivalent stage.
    pub stage_efficiency: f64,
    pub equivalent_stages: f64,
    pub hetp_m: Option<f64>,
}

impl RecoveryConditions {
    pub fn contactor_performance(&self) -> Result<ContactorPerformance, RecoveryError> {
        let mut result = performance(
            self.contactor,
            self.temperature_k,
            self.stages,
            self.stage_efficiency,
            self.steam_ratio_kg_per_kg_water / 0.3,
            1.0,
        )?;
        if let Some(hetp) = &mut result.hetp_m {
            require(
                self.contact_time_s.is_finite() && self.contact_time_s >= 0.0,
                "invalid packing contact time",
            )?;
            let approach = -(-self.contact_time_s / super::CONTACT_TIME_SCALE_S).exp_m1();
            if approach > 0.0 {
                *hetp /= approach;
                result.equivalent_stages *= approach;
            } else {
                result.stage_efficiency = 0.0;
                result.equivalent_stages = 0.0;
            }
        }
        Ok(result)
    }
    pub fn residence_seconds(&self) -> Result<f64, RecoveryError> {
        // Geometric imposed time is player-known and never depends on a
        // hidden efficiency/HETP. For packing, contact_time_s is seconds/m.
        let n = match self.contactor {
            Some(ContactorDesign::Packed { height_m }) => height_m,
            _ => f64::from(self.stages),
        };
        // A campaign cannot finish before the independently imposed physical
        // solid/liquid contact. The two contacts run in the same still, so
        // their minimum durations overlap rather than being added twice.
        let mut seconds = (n * self.contact_time_s).max(self.lime_stage.residence_time_s);
        if self.preheater_stages > 0 {
            // R3: the pre-heater trays hold the liquor as long as a tray.
            seconds += f64::from(self.preheater_stages) * self.contact_time_s;
        }
        require(
            seconds.is_finite() && seconds >= 0.0,
            "invalid contact residence time",
        )?;
        Ok(seconds)
    }
}
impl AbsorberConditions {
    pub fn contactor_performance(&self) -> Result<ContactorPerformance, RecoveryError> {
        performance(
            self.contactor,
            self.temperature_k,
            self.stages,
            self.stage_efficiency,
            1.0,
            self.water_ratio_kg_per_kg_feed_water,
        )
    }
}

fn performance(
    design: Option<ContactorDesign>,
    t: f64,
    n: u32,
    legacy: f64,
    gas_load: f64,
    liquid_load: f64,
) -> Result<ContactorPerformance, RecoveryError> {
    let Some(design) = design else {
        return Ok(ContactorPerformance {
            stage_efficiency: legacy,
            equivalent_stages: f64::from(n) * legacy,
            hetp_m: None,
        });
    };
    // Conservative SOFTWARE envelope, not a claim about original fit ranges.
    require(
        t.is_finite() && (298.15..=373.15).contains(&t),
        "R2 transport estimate requires 298.15..373.15 K",
    )?;
    require(
        gas_load.is_finite()
            && (0.0..=2.0).contains(&gas_load)
            && liquid_load.is_finite()
            && (0.0..=4.0).contains(&liquid_load),
        "R2 nominal loading outside software envelope",
    )?;
    if let ContactorDesign::Packed { height_m } = design {
        require(
            height_m.is_finite() && (0.0..=20.0).contains(&height_m),
            "R2 packed height must be 0..20 m",
        )?;
    }
    // Pa.s, kg/m3, N/m, m2/s. Temperature dependence is an estimate of
    // pure water/air transport; electrolyte and steam/NH3 corrections unknown.
    let mu_l = 0.00089 * (-0.0153 * (t - 298.15)).exp();
    let rho_l = 997.0 - 0.55 * (t - 298.15);
    let mu_g = 1.85e-5 * (t / 298.15).powf(0.7);
    let rho_g = 101325.0 * 0.02897 / (8.314462618 * t);
    let d_g = 2.3e-5 * (t / 298.15).powf(1.75);
    let d_l = 1.6e-9 * (t / 298.15) * 0.00089 / mu_l;
    let sigma = 0.072 - 0.00016 * (t - 298.15);
    let u_g = 0.5 * gas_load;
    let l_mass = 5.0 * liquid_load;
    static DATA: OnceLock<Result<BrineDatabase, String>> = OnceLock::new();
    let data = DATA
        .get_or_init(|| BrineDatabase::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(super::chemistry)?;
    let h = data
        .henry_mol_kg_atm("nh3", Temperature(t))
        .map_err(super::chemistry)?;
    if matches!(design, ContactorDesign::Packed { .. }) {
        let ContactorDesign::Packed { height_m } = design else {
            unreachable!()
        };
        // A dry bed has no transfer. Do not evaluate negative powers at zero.
        if gas_load == 0.0 || liquid_load == 0.0 {
            return Ok(ContactorPerformance {
                stage_efficiency: 0.0,
                equivalent_stages: 0.0,
                hetp_m: Some(1.0),
            });
        }
        // 25 mm ceramic Raschig rings, nominal area 190 m2/m3 (estimate).
        let a: f64 = 190.0;
        let dp: f64 = 0.025;
        let re_l = l_mass / (a * mu_l);
        let fr_l = l_mass.powi(2) * a / (rho_l.powi(2) * 9.80665);
        let we_l = l_mass.powi(2) / (rho_l * sigma * a);
        let aw = a * -(-1.45
            * (0.061 / sigma).powf(0.75)
            * re_l.powf(0.1)
            * fr_l.powf(-0.05)
            * we_l.powf(0.2))
        .exp_m1();
        let k_l = 0.0051
            * (mu_l * 9.80665 / rho_l).cbrt()
            * (l_mass / (aw * mu_l)).powf(2.0 / 3.0)
            * (mu_l / (rho_l * d_l)).powf(-0.5)
            * (a * dp).powf(0.4);
        // k_G*RT converted to a gas concentration driving-force velocity.
        let k_g = 5.23
            * a
            * d_g
            * (rho_g * u_g / (a * mu_g)).powf(0.7)
            * (mu_g / (rho_g * d_g)).cbrt()
            * (a * dp).powi(-2);
        let partition = h * rho_l * 8.314462618 * t / 101325.0;
        let overall_g = 1.0 / (1.0 / k_g + 1.0 / (partition * k_l));
        // HOG is not generally HETP. Setting HETP=HOG is a declared
        // local-driving-force closure for the R1 cross-current surrogate.
        let hetp = u_g / (overall_g * aw);
        let stages = height_m / hetp;
        require(
            hetp.is_finite() && hetp > 0.0 && stages.is_finite() && stages <= 4096.0,
            "R2 packing correlation outside numerical envelope",
        )?;
        return Ok(ContactorPerformance {
            stage_efficiency: 1.0,
            equivalent_stages: stages,
            hetp_m: Some(hetp),
        });
    }
    if gas_load == 0.0 || liquid_load == 0.0 {
        return Ok(ContactorPerformance {
            stage_efficiency: 0.0,
            equivalent_stages: 0.0,
            hetp_m: None,
        });
    }
    // AIChE gas/liquid transfer units. Geometry at nominal module scale,
    // then repeated/scaled modules: these are estimates, not chosen sliders.
    let weir_h = if design == ContactorDesign::BubbleCapTray {
        0.10
    } else {
        0.04
    };
    let f = u_g * rho_g.sqrt();
    let q_per_w = 0.005 * liquid_load;
    let ng = (0.776 + 4.57 * weir_h - 0.238 * f + 104.8 * q_per_w) / (mu_g / (rho_g * d_g)).sqrt();
    let nl = 19700.0 * d_l.sqrt() * (0.4 * f + 0.17) * 5.0;
    let m = 1.0 / (h * 0.018015);
    let lambda = m * 0.3 * gas_load / liquid_load;
    let no = 1.0 / (1.0 / ng + lambda / nl);
    let mut eta = -(-no).exp_m1();
    // Estimated sieve weeping below 40% nominal load; caps retain a liquid
    // seal down to 10%. These cutoffs are not empirical fit guarantees.
    let minimum = if design == ContactorDesign::BubbleCapTray {
        0.1
    } else {
        0.4
    };
    eta *= (gas_load / minimum).min(1.0);
    require(
        eta.is_finite() && (0.0..=1.0).contains(&eta),
        "R2 tray correlation failed",
    )?;
    Ok(ContactorPerformance {
        stage_efficiency: eta,
        equivalent_stages: f64::from(n) * eta,
        hetp_m: None,
    })
}

/// R1 trays retain every arithmetic operation. Packing interpolates residual
/// NH3 between adjacent integer-stage solutions at the same TOTAL inventories.
/// This explicit equivalent-stage closure is continuous at zero and at integer
/// transitions; a vanishing bed never grants one full ideal equilibrium stage.
pub(super) fn fractional_stages(
    actual: u32,
    p: &ContactorPerformance,
    calculate: impl Fn(u32) -> f64,
) -> f64 {
    if p.hetp_m.is_none() {
        return calculate(actual);
    }
    let low = p.equivalent_stages.floor() as u32;
    let fraction = p.equivalent_stages - f64::from(low);
    let a = calculate(low);
    if fraction == 0.0 {
        a
    } else {
        a + fraction * (calculate(low + 1) - a)
    }
}
