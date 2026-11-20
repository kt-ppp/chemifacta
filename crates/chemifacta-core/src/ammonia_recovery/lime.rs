//! PROC4: finite solid dissolution, acid/base equilibrium and ammonia transfer.
//! The population balance uses conservative upwind transfers in particle volume.
//! A steady mixed tank is an implicit reaction step of duration V/Q; batch
//! operation uses the same equations with successively refined time steps.
//! Pure-water solubility: IUPAC SDS 52 (1992), p.115 eq.2. The apparent
//! solubility product 4*s^3 is a concentration proxy, NOT a thermodynamic Ksp.
//! Its use in electrolytes, film transport without reaction enhancement, and
//! the kinetic defaults are explicitly unvalidated estimates (PROC4b.md).
#[cfg(test)]
use super::chemistry;
use super::{RecoveryError, preheater::Constants, require};
use crate::brine_data::BrineDatabase;
#[cfg(test)]
use crate::{
    element::ElementTable,
    mixture::Mixture,
    species::{Phase, Species},
    units::AmountOfSubstance,
};
use serde::{Deserialize, Serialize};

const WATER_MOLAR_KG: f64 = 0.018015;
const LIME_MOLAR_KG: f64 = 0.074092;
const LIME_MOLAR_DENSITY: f64 = 2244.0 / LIME_MOLAR_KG;
const MAX_PARTICLE_BINS: usize = 8;
const SIZE_CELLS: usize = 48;
const BATCH_STEPS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LimeParticleBin {
    pub diameter_m: f64,
    pub mass_fraction: f64,
}

/// Bounded, Copy distribution. JSON contains only the supplied bins.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Vec<LimeParticleBin>", into = "Vec<LimeParticleBin>")]
pub struct LimeParticleDistribution {
    bins: [LimeParticleBin; MAX_PARTICLE_BINS],
    len: u8,
}
impl TryFrom<Vec<LimeParticleBin>> for LimeParticleDistribution {
    type Error = String;
    fn try_from(bins: Vec<LimeParticleBin>) -> Result<Self, String> {
        Self::new(&bins).map_err(|e| e.to_string())
    }
}
impl From<LimeParticleDistribution> for Vec<LimeParticleBin> {
    fn from(d: LimeParticleDistribution) -> Self {
        d.bins().to_vec()
    }
}
impl LimeParticleDistribution {
    pub fn new(bins: &[LimeParticleBin]) -> Result<Self, RecoveryError> {
        require(
            !bins.is_empty() && bins.len() <= MAX_PARTICLE_BINS,
            "lime distribution needs 1..8 bins",
        )?;
        require(
            bins.iter().all(|b| {
                b.diameter_m.is_finite()
                    && (1e-9..=0.01).contains(&b.diameter_m)
                    && b.mass_fraction.is_finite()
                    && b.mass_fraction >= 0.0
            }) && (bins.iter().map(|b| b.mass_fraction).sum::<f64>() - 1.0).abs() < 1e-10,
            "lime diameters must be positive and mass fractions sum to one",
        )?;
        let mut out = Self {
            bins: [LimeParticleBin {
                diameter_m: 1e-6,
                mass_fraction: 0.0,
            }; MAX_PARTICLE_BINS],
            len: bins.len() as u8,
        };
        out.bins[..bins.len()].copy_from_slice(bins);
        Ok(out)
    }
    pub fn bins(&self) -> &[LimeParticleBin] {
        &self.bins[..usize::from(self.len)]
    }
}
impl Default for LimeParticleDistribution {
    fn default() -> Self {
        // Provisional geometric spacing, NOT fitted to historical lime use.
        Self::new(&[
            LimeParticleBin {
                diameter_m: 5e-6,
                mass_fraction: 0.5,
            },
            LimeParticleBin {
                diameter_m: 25e-6,
                mass_fraction: 0.35,
            },
            LimeParticleBin {
                diameter_m: 125e-6,
                mass_fraction: 0.15,
            },
        ])
        .expect("constant lime distribution")
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LimeFlow {
    Batch,
    #[default]
    MixedTanks,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LimeStageConditions {
    pub particles: LimeParticleDistribution,
    /// Dry Ca(OH)2 / (dry Ca(OH)2 + free liquid water), excluding inert solids.
    pub solids_mass_fraction: f64,
    pub tanks: u32,
    /// Total physical liquid hold-up / volumetric throughput, s (not s/tray).
    pub residence_time_s: f64,
    pub flow: LimeFlow,
}
impl Default for LimeStageConditions {
    fn default() -> Self {
        Self {
            particles: LimeParticleDistribution::default(),
            solids_mass_fraction: 0.25,
            tanks: 3,
            residence_time_s: 1800.0,
            flow: LimeFlow::MixedTanks,
        }
    }
}
impl LimeStageConditions {
    pub fn validate(&self) -> Result<(), RecoveryError> {
        LimeParticleDistribution::new(self.particles.bins())?;
        require(
            self.solids_mass_fraction.is_finite()
                && (0.01..=0.5).contains(&self.solids_mass_fraction)
                && (1..=128).contains(&self.tanks)
                && self.residence_time_s.is_finite()
                && (0.0..=1e7).contains(&self.residence_time_s),
            "invalid lime solids fraction, tank count or physical residence time",
        )
    }
    pub fn with_hydraulics(
        mut self,
        hold_up_m3: f64,
        flow_m3_s: f64,
    ) -> Result<Self, RecoveryError> {
        require(
            hold_up_m3.is_finite() && hold_up_m3 >= 0.0 && flow_m3_s.is_finite() && flow_m3_s > 0.0,
            "invalid lime V/Q",
        )?;
        self.residence_time_s = hold_up_m3 / flow_m3_s;
        self.validate()?;
        Ok(self)
    }
    /// Fresh liquid water accompanying slaked lime (already-hydrated solid).
    pub fn milk_water_kg(&self, lime_mol: f64) -> f64 {
        lime_mol * LIME_MOLAR_KG * (1.0 - self.solids_mass_fraction) / self.solids_mass_fraction
    }
}

/// Quality, not hidden true coefficients, is exposed to callers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LimeModelQuality {
    PureWaterReferenceEstimate,
    UnvalidatedElectrolyteExtrapolation,
}

/// Pure-water total solubility, mol/kg-water. SDS52 p.115 eq.2.
pub fn lime_solubility_mol_kg(temperature_k: f64) -> Result<f64, RecoveryError> {
    require(
        (298.15..=383.15).contains(&temperature_k),
        "lime solubility requires 25..110 C",
    )?;
    Ok((86.1534 - 3492.14 / temperature_k - 13.7494 * temperature_k.ln()).exp())
}

#[derive(Clone, Copy)]
pub(super) struct Liquid {
    pub(super) n: f64,
    pub(super) c: f64,
    pub(super) ca: f64,
    pub(super) oxygen: f64,
    pub(super) strong: f64,
}
#[allow(dead_code)]
#[derive(Clone, Copy)]
pub(super) struct Speciation {
    pub(super) water: f64,
    pub(super) nh4: f64,
    pub(super) nh3: f64,
    pub(super) co2: f64,
    pub(super) hco3: f64,
    pub(super) co3: f64,
    pub(super) h: f64,
    pub(super) oh: f64,
    pub(super) stripped: f64,
}
impl Liquid {
    fn at_h(&self, k: &Constants, h: f64, transfer: f64) -> Speciation {
        let alpha = 1.0 + k.ka1 / h + k.ka1 * k.ka2 / (h * h);
        let co2 = self.c / alpha;
        let hco3 = co2 * k.ka1 / h;
        let co3 = (self.c - co2 - hco3).max(0.0);
        let water = (self.oxygen - 3.0 * self.c + co2) / (1.0 + WATER_MOLAR_KG * k.kw / h);
        let kg = water * WATER_MOLAR_KG;
        let nh3 = self.n / (1.0 + h / k.kn + transfer);
        Speciation {
            water,
            nh4: nh3 * h / k.kn,
            nh3,
            co2,
            hco3,
            co3,
            h: h * kg,
            oh: k.kw / h * kg,
            stripped: transfer * nh3,
        }
    }
    fn equilibrate(&self, k: &Constants, transfer: f64) -> Speciation {
        let mut lo = -18.0_f64;
        let mut hi = 2.0_f64;
        for _ in 0..64 {
            let mid = 0.5 * (lo + hi);
            if mid == lo || mid == hi {
                break; // PERF3: see `bisection_settled`.
            }
            let s = self.at_h(k, 10f64.powf(mid), transfer);
            let charge = self.strong + 2.0 * self.ca + s.nh4 + s.h - s.oh - s.hco3 - 2.0 * s.co3;
            if charge > 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        self.at_h(k, 10f64.powf(0.5 * (lo + hi)), transfer)
    }
}

struct Population {
    radii: Vec<f64>,
    volumes: Vec<f64>,
    r_sq3: Vec<f64>,
    denom: Vec<f64>,
    mass: Vec<f64>,
}
impl Population {
    fn new(solid: f64, d: &LimeParticleDistribution, cells: usize) -> Self {
        let min = d
            .bins()
            .iter()
            .filter(|b| b.mass_fraction > 0.0)
            .map(|b| b.diameter_m / 2.0)
            .fold(f64::INFINITY, f64::min)
            / 16.0;
        let max = d
            .bins()
            .iter()
            .map(|b| b.diameter_m / 2.0)
            .fold(0.0, f64::max);
        let mut radii: Vec<f64> = (0..cells)
            .map(|i| min * (max / min).powf(i as f64 / (cells - 1) as f64))
            .collect();
        radii.extend(d.bins().iter().map(|b| b.diameter_m / 2.0));
        radii.sort_by(f64::total_cmp);
        radii.dedup_by(|a, b| (*a - *b).abs() < 1e-15);
        let mut mass = vec![0.0; radii.len()];
        for b in d.bins() {
            let i = radii
                .iter()
                .position(|r| (*r - b.diameter_m / 2.0).abs() < 1e-15)
                .unwrap();
            mass[i] += solid * b.mass_fraction;
        }
        let mut volumes = Vec::with_capacity(radii.len());
        let mut r_sq3 = Vec::with_capacity(radii.len());
        let mut denom = Vec::with_capacity(radii.len());
        for i in 0..radii.len() {
            let r = radii[i];
            let r_prev = if i > 0 { radii[i - 1] } else { 0.0 };
            let volume = r.powi(3);
            volumes.push(volume);
            r_sq3.push(3.0 * r * r);
            denom.push(LIME_MOLAR_DENSITY * (volume - r_prev.powi(3)));
        }
        Self {
            radii,
            volumes,
            r_sq3,
            denom,
            mass,
        }
    }
    fn total(&self) -> f64 {
        self.mass.iter().sum()
    }
    fn advance_into(
        &self,
        out: &mut [f64],
        dt: f64,
        ca: f64,
        oh: f64,
        (d, kr, ksp): (f64, f64, f64),
    ) {
        // PERF3 (1-D): a cell's flux depends only on its radius and the
        // shared liquid, so the fluxes of every cell that can hold particles
        // (the largest cell with mass and all smaller ones) are found first,
        // several abreast with the same operations (`dissolution_fluxes`).
        let cells = self
            .mass
            .iter()
            .rposition(|&m| m != 0.0)
            .map_or(0, |i| i + 1);
        let mut stack = [0.0; SIZE_CELLS + MAX_PARTICLE_BINS];
        let mut heap = Vec::new();
        let flux = if cells <= stack.len() {
            &mut stack[..cells]
        } else {
            heap.resize(cells, 0.0);
            &mut heap[..]
        };
        // Film and finite surface resistances; Ca/OH fluxes are 1:2.
        dissolution_fluxes(d, &self.radii[..cells], kr, ksp, ca, oh, flux);
        let mut number_in = 0.0;
        for i in (0..self.mass.len()).rev() {
            let volume = self.volumes[i];
            if self.mass[i] == 0.0 && number_in == 0.0 {
                out[i] = 0.0;
                continue;
            }
            let j = flux[i];
            let lambda = self.r_sq3[i] * j / self.denom[i];
            let n = (self.mass[i] / volume + number_in) / (1.0 + dt * lambda);
            out[i] = n * volume;
            number_in = dt * lambda * n;
        }
    }
    #[cfg(test)]
    fn advance(&self, dt: f64, ca: f64, oh: f64, t: f64, transport: f64, surface: f64) -> Vec<f64> {
        let d = transport * 1.4e-9 * (12000.0 / 8.314462618 * (1.0 / 298.15 - 1.0 / t)).exp();
        let kr = surface * 1e-3 * (13500.0 / 8.314462618 * (1.0 / 298.15 - 1.0 / t)).exp();
        let sat = lime_solubility_mol_kg(t).expect("validated lime temperature");
        let ksp = 4.0 * sat.powi(3); // apparent pure-water concentration proxy
        let mut out = vec![0.0; self.mass.len()];
        self.advance_into(&mut out, dt, ca, oh, (d, kr, ksp));
        out
    }
}
/// PERF3 (1-D): the flux of each cell of radius `radii[i]` (film
/// coefficient `d / r`) into `out[i]`, eight cells abreast. Every lane runs
/// exactly the operations of the scalar flux (all 48 steps: a settled
/// bisection keeps its midpoint, see `bisection_settled`), so each flux is
/// bit-identical; only the steps of independent cells overlap.
fn dissolution_fluxes(d: f64, radii: &[f64], kr: f64, ksp: f64, ca: f64, oh: f64, out: &mut [f64]) {
    const LANES: usize = 8;
    let saturated = ca * oh * oh >= ksp;
    let driving = (ksp - ca * oh * oh) / ksp;
    for (r, out) in radii.chunks(LANES).zip(out.chunks_mut(LANES)) {
        let mut zero = [true; LANES];
        let (mut c1, mut c2, mut c3) = ([1.0; LANES], [0.0; LANES], [0.0; LANES]);
        let (mut lo, mut hi) = ([0.0; LANES], [0.0; LANES]);
        for (l, r) in r.iter().enumerate() {
            let kl = d / r;
            if kl == 0.0 || saturated {
                continue;
            }
            zero[l] = false;
            let a = 1000.0 * kl;
            c1[l] = 1.0 / kr + (4.0 * ca * oh + oh * oh) / (a * ksp);
            c2[l] = (4.0 * ca + 4.0 * oh) / (a * a * ksp);
            c3[l] = 4.0 / (a * a * a * ksp);
            hi[l] = (driving / c1[l]).min(kr);
        }
        for _ in 0..48 {
            for l in 0..LANES {
                let j = 0.5 * (lo[l] + hi[l]);
                if ((c3[l] * j + c2[l]) * j + c1[l]) * j > driving {
                    hi[l] = j;
                } else {
                    lo[l] = j;
                }
            }
        }
        for (l, out) in out.iter_mut().enumerate() {
            *out = if zero[l] { 0.0 } else { 0.5 * (lo[l] + hi[l]) };
        }
    }
}

/// PERF3 (`bisection_settled`): the bisections of this module stop once the
/// midpoint equals an end of the bracket. Every later step would keep the
/// bracket or collapse it onto that end, so the final midpoint is the same
/// value: the early stop is bit-identical to running all the steps.
///
/// The scalar flux of one cell: the reference of [`dissolution_fluxes`].
#[cfg(test)]
fn dissolution_flux(kl: f64, kr: f64, ksp: f64, ca: f64, oh: f64) -> f64 {
    if kl == 0.0 || ca * oh * oh >= ksp {
        return 0.0;
    }
    // Expand around the bulk saturation state. Bracketing by J_surface
    // leaves a spurious positive flux floor near equilibrium; that error
    // becomes large for tiny particles or very long residence times.
    let a = 1000.0 * kl;
    let driving = (ksp - ca * oh * oh) / ksp;
    let c1 = 1.0 / kr + (4.0 * ca * oh + oh * oh) / (a * ksp);
    let c2 = (4.0 * ca + 4.0 * oh) / (a * a * ksp);
    let c3 = 4.0 / (a * a * a * ksp);
    let mut lo = 0.0;
    let mut hi = (driving / c1).min(kr);
    for _ in 0..48 {
        let j = 0.5 * (lo + hi);
        if j == lo || j == hi {
            break; // PERF3: see `bisection_settled`.
        }
        if ((c3 * j + c2) * j + c1) * j > driving {
            hi = j;
        } else {
            lo = j;
        }
    }
    0.5 * (lo + hi)
}

/// UI3 (PERF3b 9.4 (l)): the root of `g` on [0, `solid`], where
/// g(0) <= 0 <= g(`solid`) and g increases (the lime tanks' dissolved
/// amount), by Brent–Dekker: inverse quadratic and secant steps inside the
/// bracket, a halving when they would not shrink it. It stops when the
/// bracket is within 2 ulp of the estimate (the bisection it replaces ran to
/// the same precision or to `solid`·2⁻⁶⁴) or g is 0. The ends are the
/// bisection's: g(d) > 0 is the upper side.
fn dissolved_root(solid: f64, mut g: impl FnMut(f64) -> f64) -> f64 {
    let floor = solid * 2f64.powi(-64);
    let (mut a, mut fa) = (0.0, g(0.0));
    if fa > 0.0 {
        return 0.0;
    }
    let (mut b, mut fb) = (solid, g(solid));
    if fb <= 0.0 {
        return solid;
    }
    if fa == 0.0 {
        return 0.0;
    }
    let (mut c, mut fc) = (a, fa);
    let mut d = b - a;
    let mut e = d;
    for _ in 0..128 {
        if (fb > 0.0) == (fc > 0.0) {
            (c, fc) = (a, fa);
            d = b - a;
            e = d;
        }
        if fc.abs() < fb.abs() {
            (a, fa) = (b, fb);
            (b, fb) = (c, fc);
            (c, fc) = (a, fa);
        }
        let tol = 2.0 * f64::EPSILON * b.abs() + 0.5 * floor;
        let xm = 0.5 * (c - b);
        if xm.abs() <= tol || fb == 0.0 {
            break;
        }
        if e.abs() >= tol && fa.abs() > fb.abs() {
            let s = fb / fa;
            let (mut p, mut q) = if a == c {
                (2.0 * xm * s, 1.0 - s)
            } else {
                let q = fa / fc;
                let r = fb / fc;
                (
                    s * (2.0 * xm * q * (q - r) - (b - a) * (r - 1.0)),
                    (q - 1.0) * (r - 1.0) * (s - 1.0),
                )
            };
            if p > 0.0 {
                q = -q;
            } else {
                p = -p;
            }
            if 2.0 * p < (3.0 * xm * q - (tol * q).abs()).min((e * q).abs()) {
                e = d;
                d = p / q;
            } else {
                d = xm;
                e = d;
            }
        } else {
            d = xm;
            e = d;
        }
        (a, fa) = (b, fb);
        b += if d.abs() > tol { d } else { tol.copysign(xm) };
        fb = g(b);
    }
    b
}

#[allow(dead_code)]
#[derive(Clone, Copy)]
pub(super) struct TankOutcome {
    pub(super) liquid: Liquid,
    pub(super) last: Speciation,
    pub(super) unreacted_lime: f64,
    pub(super) consumed_mol: f64,
    pub(super) precipitated_mol: f64,
    pub(super) stripped_nh3_mol: f64,
    pub(super) reacted: bool,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn solve_tanks(
    mut liquid: Liquid,
    solid_lime: f64,
    data: &BrineDatabase,
    c: &LimeStageConditions,
    temperature_k: f64,
    transfer_number: f64,
    scales: [f64; 2],
) -> Result<TankOutcome, RecoveryError> {
    c.validate()?;
    require(
        (298.15..=373.15).contains(&temperature_k),
        "lime stage requires 25..100 C",
    )?;
    // PERF3 (1-D): exact-input memo of this pure function. The key holds
    // every input bit, the data only through the constants it gives at
    // `temperature_k` (the one place `data` is read), so a hit returns the
    // bits a recomputation would; shared by threads behind a mutex.
    let k = Constants::at(data, temperature_k)?;
    type LimeKey = ([u64; 16], LimeStageConditions);
    static CACHE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::VecDeque<(LimeKey, TankOutcome)>>,
    > = std::sync::OnceLock::new();
    let key: LimeKey = (
        [
            liquid.n.to_bits(),
            liquid.c.to_bits(),
            liquid.ca.to_bits(),
            liquid.oxygen.to_bits(),
            liquid.strong.to_bits(),
            solid_lime.to_bits(),
            temperature_k.to_bits(),
            transfer_number.to_bits(),
            scales[0].to_bits(),
            scales[1].to_bits(),
            k.kw.to_bits(),
            k.ka1.to_bits(),
            k.ka2.to_bits(),
            k.kn.to_bits(),
            k.henry_nh3.to_bits(),
            k.henry_co2.to_bits(),
        ],
        *c,
    );
    if let Some(hit) = CACHE
        .get_or_init(Default::default)
        .lock()
        .ok()
        .and_then(|cache| cache.iter().find(|(k, _)| *k == key).map(|(_, v)| *v))
    {
        return Ok(hit);
    }
    let mut population = Population::new(solid_lime, &c.particles, SIZE_CELLS);
    let mut precipitated = 0.0;
    let mut stripped = 0.0;
    let steps = if c.flow == LimeFlow::Batch {
        BATCH_STEPS
    } else {
        c.tanks as usize
    };
    let dt = c.residence_time_s / steps as f64;
    let theta = transfer_number / steps as f64;
    let mut last = liquid.equilibrate(&k, 0.0);
    if dt > 0.0 {
        let d_coeff = scales[0]
            * 1.4e-9
            * (12000.0 / 8.314462618 * (1.0 / 298.15 - 1.0 / temperature_k)).exp();
        let kr_coeff =
            scales[1] * 1e-3 * (13500.0 / 8.314462618 * (1.0 / 298.15 - 1.0 / temperature_k)).exp();
        let sat = lime_solubility_mol_kg(temperature_k).expect("validated lime temperature");
        let ksp_coeff = 4.0 * sat.powi(3);
        let rate_coeffs = (d_coeff, kr_coeff, ksp_coeff);
        let mut mass_buf = [0.0; SIZE_CELLS + MAX_PARTICLE_BINS];
        let n_cells = population.mass.len();
        for _ in 0..steps {
            let solid = population.total();
            let state = |dissolved: f64| {
                // PROC3's irreversible carbonate-first precipitation closure.
                // CaCO3 dissolution / film passivation is not modeled here.
                let y = liquid.c.min(liquid.ca + dissolved);
                let trial = Liquid {
                    ca: (liquid.ca + dissolved - y).max(0.0),
                    c: liquid.c - y,
                    oxygen: liquid.oxygen + 2.0 * dissolved - 3.0 * y,
                    ..liquid
                };
                (trial, trial.equilibrate(&k, theta), y)
            };
            // UI3 (PERF3b 9.4 (l)): the dissolved amount is the root of
            // g(d) = d - consumed(d) on [0, solid] (consumed falls as the
            // liquid's calcium rises), by Brent–Dekker instead of the 64
            // halvings: the same root to the bisection's precision.
            let dissolved = dissolved_root(solid, |d| {
                let (l, s, _) = state(d);
                let kg = s.water * WATER_MOLAR_KG;
                population.advance_into(
                    &mut mass_buf[..n_cells],
                    dt,
                    l.ca / kg,
                    s.oh / kg,
                    rate_coeffs,
                );
                d - (solid - mass_buf[..n_cells].iter().sum::<f64>())
            });
            let (mut l, s, y) = state(dissolved);
            let kg = s.water * WATER_MOLAR_KG;
            population.advance_into(
                &mut mass_buf[..n_cells],
                dt,
                l.ca / kg,
                s.oh / kg,
                rate_coeffs,
            );
            population.mass.copy_from_slice(&mass_buf[..n_cells]);
            // The scalar root and the population are reconciled at inventory
            // precision; no species or energy is removed by a utilization flag.
            let actual = solid - population.total();
            if (actual - dissolved).abs() >= 1e-9 * (1.0 + solid) {
                return Err(RecoveryError::Chemistry(format!(
                    "lime population root: actual={actual}, root={dissolved}, dt={dt}, solid={solid}, T={temperature_k}"
                )));
            }
            l.n -= s.stripped;
            liquid = l;
            last = s;
            stripped += s.stripped;
            precipitated += y;
        }
    }
    let unreacted_lime = if dt == 0.0 {
        solid_lime
    } else {
        population.total()
    };
    let out = TankOutcome {
        liquid,
        last,
        unreacted_lime,
        consumed_mol: if dt == 0.0 {
            0.0
        } else {
            solid_lime - unreacted_lime
        },
        precipitated_mol: precipitated,
        stripped_nh3_mol: stripped,
        reacted: dt > 0.0,
    };
    if let Ok(mut cache) = CACHE.get_or_init(Default::default).lock() {
        cache.push_front((key, out));
        cache.truncate(128);
    }
    Ok(out)
}

#[cfg(test)]
pub(super) struct Outcome {
    pub residual: Mixture,
    pub stripped_nh3_mol: f64,
    pub consumed_mol: f64,
    pub precipitated_mol: f64,
    pub quality: LimeModelQuality,
}

#[cfg(test)]
pub(super) fn run(
    input: &Mixture,
    data: &BrineDatabase,
    elements: &ElementTable,
    c: &LimeStageConditions,
    temperature_k: f64,
    transfer_number: f64,
    scales: [f64; 2],
) -> Result<Outcome, RecoveryError> {
    run_at_resolution(
        input,
        data,
        elements,
        c,
        temperature_k,
        transfer_number,
        SIZE_CELLS,
        BATCH_STEPS,
        scales,
    )
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn run_at_resolution(
    input: &Mixture,
    data: &BrineDatabase,
    elements: &ElementTable,
    c: &LimeStageConditions,
    temperature_k: f64,
    transfer_number: f64,
    size_cells: usize,
    batch_steps: usize,
    scales: [f64; 2],
) -> Result<Outcome, RecoveryError> {
    c.validate()?;
    require(
        (298.15..=373.15).contains(&temperature_k),
        "lime stage requires 25..100 C",
    )?;
    let sp = |f, p| Species::parse(f, p, elements).map_err(chemistry);
    let water = sp("H2O", Phase::Liquid)?;
    let nh4 = sp("NH4+", Phase::Aqueous)?;
    let nh3 = sp("NH3", Phase::Aqueous)?;
    let co2 = sp("CO2", Phase::Aqueous)?;
    let hc = sp("HCO3-", Phase::Aqueous)?;
    let co3 = sp("CO3^2-", Phase::Aqueous)?;
    let h = sp("H+", Phase::Aqueous)?;
    let oh = sp("OH-", Phase::Aqueous)?;
    let ca = sp("Ca^2+", Phase::Aqueous)?;
    let lime = sp("Ca(OH)2", Phase::Solid)?;
    let calcite = sp("CaCO3", Phase::Solid)?;
    let n = |s: &Species| input.amount(s).0;
    let acid_base = [&nh4, &nh3, &co2, &hc, &co3, &h, &oh, &ca];
    let strong = input
        .amounts()
        .iter()
        .filter(|(s, _)| s.phase() == Phase::Aqueous && !acid_base.contains(s))
        .map(|(s, a)| f64::from(s.formula().charge_number()) * a.0)
        .sum();
    let init_liquid = Liquid {
        n: n(&nh4) + n(&nh3),
        c: n(&co2) + n(&hc) + n(&co3),
        ca: n(&ca),
        oxygen: n(&water) + 2.0 * n(&co2) + 3.0 * (n(&hc) + n(&co3)) + n(&oh),
        strong,
    };
    let tank = if size_cells == SIZE_CELLS && batch_steps == BATCH_STEPS {
        solve_tanks(
            init_liquid,
            n(&lime),
            data,
            c,
            temperature_k,
            transfer_number,
            scales,
        )?
    } else {
        // Explicit custom-resolution entry used by grid-refinement tests in lime::tests.
        let mut population = Population::new(n(&lime), &c.particles, size_cells);
        let mut liquid = init_liquid;
        let mut precipitated = 0.0;
        let mut stripped = 0.0;
        let k = Constants::at(data, temperature_k)?;
        let steps = if c.flow == LimeFlow::Batch {
            batch_steps
        } else {
            c.tanks as usize
        };
        let dt = c.residence_time_s / steps as f64;
        let theta = transfer_number / steps as f64;
        let mut last = liquid.equilibrate(&k, 0.0);
        if dt > 0.0 {
            for _ in 0..steps {
                let solid = population.total();
                let state = |dissolved: f64| {
                    let y = liquid.c.min(liquid.ca + dissolved);
                    let trial = Liquid {
                        ca: (liquid.ca + dissolved - y).max(0.0),
                        c: liquid.c - y,
                        oxygen: liquid.oxygen + 2.0 * dissolved - 3.0 * y,
                        ..liquid
                    };
                    (trial, trial.equilibrate(&k, theta), y)
                };
                let (mut lo, mut hi) = (0.0, solid);
                for _ in 0..64 {
                    let d = 0.5 * (lo + hi);
                    let (l, s, _) = state(d);
                    let kg = s.water * WATER_MOLAR_KG;
                    let mass = population.advance(
                        dt,
                        l.ca / kg,
                        s.oh / kg,
                        temperature_k,
                        scales[0],
                        scales[1],
                    );
                    let consumed = solid - mass.iter().sum::<f64>();
                    if d > consumed {
                        hi = d;
                    } else {
                        lo = d;
                    }
                }
                let dissolved = 0.5 * (lo + hi);
                let (mut l, s, y) = state(dissolved);
                let kg = s.water * WATER_MOLAR_KG;
                population.mass = population.advance(
                    dt,
                    l.ca / kg,
                    s.oh / kg,
                    temperature_k,
                    scales[0],
                    scales[1],
                );
                let actual = solid - population.total();
                if (actual - dissolved).abs() >= 1e-9 * (1.0 + solid) {
                    return Err(RecoveryError::Chemistry(format!(
                        "lime population root: actual={actual}, root={dissolved}, dt={dt}, solid={solid}, T={temperature_k}"
                    )));
                }
                l.n -= s.stripped;
                liquid = l;
                last = s;
                stripped += s.stripped;
                precipitated += y;
            }
        }
        let unreacted_lime = if dt == 0.0 {
            n(&lime)
        } else {
            population.total()
        };
        TankOutcome {
            liquid,
            last,
            unreacted_lime,
            consumed_mol: if dt == 0.0 {
                0.0
            } else {
                n(&lime) - unreacted_lime
            },
            precipitated_mol: precipitated,
            stripped_nh3_mol: stripped,
            reacted: dt > 0.0,
        }
    };
    let liquid = tank.liquid;
    let last = tank.last;
    let stripped = tank.stripped_nh3_mol;
    let precipitated = tank.precipitated_mol;
    let mut residual = input.clone();
    if tank.reacted {
        for (s, a) in [
            (&water, last.water),
            (&nh4, last.nh4),
            (&nh3, last.nh3),
            (&co2, last.co2),
            (&hc, last.hco3),
            (&co3, last.co3),
            (&h, last.h),
            (&oh, last.oh),
            (&ca, liquid.ca),
            (&lime, tank.unreacted_lime),
            (&calcite, n(&calcite) + precipitated),
        ] {
            residual
                .set_amount(s.clone(), AmountOfSubstance(a.max(0.0)))
                .map_err(chemistry)?;
        }
    }
    let before = input.element_amounts().map_err(chemistry)?;
    let after = residual.element_amounts().map_err(chemistry)?;
    for (element, n) in before {
        let removed = match element.as_str() {
            "N" => stripped,
            "H" => 3.0 * stripped,
            _ => 0.0,
        };
        let remaining = after.get(&element).map_or(0.0, |a| a.0);
        require(
            (n.0 - remaining - removed).abs() <= 1e-9 * (1.0 + n.0.abs()),
            "lime-stage element balance outside numerical envelope",
        )?;
    }
    require(
        residual.total_charge().map_err(chemistry)?.0.abs()
            <= 1e-9 * (1.0 + liquid.n + liquid.c + liquid.ca + liquid.strong.abs()),
        "lime-stage charge balance outside speciation envelope",
    )?;
    // A neutral solute (e.g. NH3) is still outside the pure-water reference.
    let electrolyte = input
        .amounts()
        .iter()
        .any(|(s, a)| s.phase() == Phase::Aqueous && a.0 > 1e-10);
    Ok(Outcome {
        residual,
        stripped_nh3_mol: stripped,
        consumed_mol: tank.consumed_mol,
        precipitated_mol: precipitated,
        quality: if electrolyte {
            LimeModelQuality::UnvalidatedElectrolyteExtrapolation
        } else {
            LimeModelQuality::PureWaterReferenceEstimate
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PERF3: the batched fluxes are the scalar fluxes, bit for bit, for
    /// every chunk length, zero films, saturated and undersaturated liquids.
    #[test]
    fn batched_fluxes_are_the_scalar_fluxes_bit_for_bit() {
        let sat = lime_solubility_mol_kg(353.15).unwrap();
        let ksp = 4.0 * sat.powi(3);
        let radii: Vec<f64> = (0..37).map(|i| 3e-8 * 1.37f64.powi(i)).collect();
        for (ca, oh) in [
            (0.0, 0.0),
            (1e-4, 3e-3),
            (0.3 * sat, 0.6 * sat),
            (0.999 * sat, 2.0 * sat),
            (sat, 2.0 * sat),
            (2.0 * sat, 4.0 * sat),
        ] {
            for (d, kr) in [
                (0.0, 1e-3),
                (1.4e-9, 1e-6),
                (1.4e-9, 1e-3),
                (7.7e-9, 2.7e-2),
            ] {
                for n in 0..=radii.len() {
                    let mut out = vec![f64::NAN; n];
                    dissolution_fluxes(d, &radii[..n], kr, ksp, ca, oh, &mut out);
                    for (r, j) in radii[..n].iter().zip(&out) {
                        assert_eq!(
                            j.to_bits(),
                            dissolution_flux(d / r, kr, ksp, ca, oh).to_bits(),
                            "r {r} d {d} kr {kr} ca {ca} oh {oh} n {n}"
                        );
                    }
                }
            }
        }
    }

    /// PERF3: the pH bisection's early stop gives the bits of all 64 steps.
    #[test]
    fn settled_ph_bisection_is_the_full_bisection() {
        let data = BrineDatabase::builtin().unwrap();
        for t in [298.15, 333.15, 373.15] {
            let k = Constants::at(&data, t).unwrap();
            for (n, c, ca, strong) in [
                (0.0, 0.0, 0.0, 0.0),
                (1.2, 0.4, 0.0, -1.1),
                (2.5, 1.9, 0.01, -2.4),
                (0.3, 0.0, 0.6, -1.4),
                (1e-9, 1e-9, 0.0, 0.0),
            ] {
                for transfer in [0.0, 0.7] {
                    let liquid = Liquid {
                        n,
                        c,
                        ca,
                        oxygen: 55.5 + 3.0 * c,
                        strong,
                    };
                    let full = {
                        let (mut lo, mut hi) = (-18.0_f64, 2.0_f64);
                        for _ in 0..64 {
                            let mid = 0.5 * (lo + hi);
                            let s = liquid.at_h(&k, 10f64.powf(mid), transfer);
                            let charge = liquid.strong + 2.0 * liquid.ca + s.nh4 + s.h
                                - s.oh
                                - s.hco3
                                - 2.0 * s.co3;
                            if charge > 0.0 {
                                hi = mid;
                            } else {
                                lo = mid;
                            }
                        }
                        liquid.at_h(&k, 10f64.powf(0.5 * (lo + hi)), transfer)
                    };
                    let early = liquid.equilibrate(&k, transfer);
                    assert_eq!(early.h.to_bits(), full.h.to_bits());
                    assert_eq!(early.oh.to_bits(), full.oh.to_bits());
                    assert_eq!(early.nh3.to_bits(), full.nh3.to_bits());
                    assert_eq!(early.co3.to_bits(), full.co3.to_bits());
                    assert_eq!(early.stripped.to_bits(), full.stripped.to_bits());
                }
            }
        }
    }
    fn reference_feed(carbon: bool, lime: f64) -> Mixture {
        let e = ElementTable::builtin().unwrap();
        let mut m = Mixture::new();
        for (s, p, n) in [
            ("H2O", Phase::Liquid, 1.0 / WATER_MOLAR_KG),
            ("NH4+", Phase::Aqueous, 1.0 + if carbon { 0.1 } else { 0.0 }),
            ("Cl-", Phase::Aqueous, 1.0),
            ("HCO3-", Phase::Aqueous, if carbon { 0.1 } else { 0.0 }),
            ("Ca(OH)2", Phase::Solid, lime),
            ("CaCO3", Phase::Solid, 0.03),
        ] {
            m.set_amount(Species::parse(s, p, &e).unwrap(), AmountOfSubstance(n))
                .unwrap();
        }
        m
    }
    fn conserved(before: &Mixture, out: &Outcome) {
        let b = before.element_amounts().unwrap();
        let a = out.residual.element_amounts().unwrap();
        for (el, n) in b {
            let gas = match el.as_str() {
                "N" => out.stripped_nh3_mol,
                "H" => 3.0 * out.stripped_nh3_mol,
                _ => 0.0,
            };
            assert!(
                (n.0 - a[&el].0 - gas).abs() < 1e-8 * (1.0 + n.0.abs()),
                "{el}"
            );
        }
        assert!(out.residual.total_charge().unwrap().0.abs() < 1e-9);
    }
    #[test]
    fn boundaries_carbonate_and_batch_tank_share_balances() {
        let e = ElementTable::builtin().unwrap();
        let data = BrineDatabase::builtin().unwrap();
        for flow in [LimeFlow::Batch, LimeFlow::MixedTanks] {
            for carbon in [false, true] {
                for solid in [0.0, 0.3, 0.6, 1.0] {
                    let f = reference_feed(carbon, solid);
                    for seconds in [0.0, 1.0, 1800.0, 1e6] {
                        let c = LimeStageConditions {
                            flow,
                            residence_time_s: seconds,
                            ..Default::default()
                        };
                        let r = run(&f, &data, &e, &c, 373.15, 3.0, [1.0; 2]).unwrap();
                        conserved(&f, &r);
                        assert!(r.consumed_mol <= solid + 1e-10);
                        if seconds == 0.0 {
                            assert_eq!(r.residual, f);
                            assert_eq!(r.stripped_nh3_mol, 0.0);
                        }
                        assert_eq!(
                            r.quality,
                            LimeModelQuality::UnvalidatedElectrolyteExtrapolation
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn particle_volume_and_time_resolution_converge() {
        let e = ElementTable::builtin().unwrap();
        let data = BrineDatabase::builtin().unwrap();
        let f = reference_feed(true, 0.65);
        let c = LimeStageConditions {
            flow: LimeFlow::Batch,
            residence_time_s: 900.0,
            ..Default::default()
        };
        let evaluate = |grid, steps| {
            run_at_resolution(&f, &data, &e, &c, 373.15, 3.0, grid, steps, [1.0; 2]).unwrap()
        };
        let a = evaluate(48, 32);
        let b = evaluate(48, 64);
        let z = evaluate(48, 128);
        println!(
            "batch steps: {} {} {}",
            a.stripped_nh3_mol, b.stripped_nh3_mol, z.stripped_nh3_mol
        );
        assert!((b.stripped_nh3_mol - z.stripped_nh3_mol).abs() < 0.005);
        assert!(
            (b.stripped_nh3_mol - z.stripped_nh3_mol).abs()
                <= (a.stripped_nh3_mol - b.stripped_nh3_mol).abs() * 1.1
        );
        let a = evaluate(24, 128);
        let b = evaluate(48, 128);
        let z = evaluate(96, 128);
        println!(
            "particle grid: {} {} {}",
            a.stripped_nh3_mol, b.stripped_nh3_mol, z.stripped_nh3_mol
        );
        assert!((b.stripped_nh3_mol - z.stripped_nh3_mol).abs() < 0.01);
        for r in [&a, &b, &z] {
            conserved(&f, r);
        }
        let mut values = Vec::new();
        for tanks in [3, 6, 12, 24, 48, 96] {
            let c = LimeStageConditions {
                flow: LimeFlow::MixedTanks,
                tanks,
                ..c
            };
            values.push(
                run(&f, &data, &e, &c, 373.15, 3.0, [1.0; 2])
                    .unwrap()
                    .stripped_nh3_mol,
            );
        }
        println!("tanks to plug flow: {values:?}");
        assert!((values[5] - values[4]).abs() < (values[1] - values[0]).abs());
        assert!((values[5] - z.stripped_nh3_mol).abs() < 0.005);
    }
    #[test]
    fn film_limit_and_size_distribution_are_physical_not_research_flags() {
        let e = ElementTable::builtin().unwrap();
        let data = BrineDatabase::builtin().unwrap();
        let f = reference_feed(false, 0.7);
        let mut c = LimeStageConditions::default();
        let mut previous = 0.0;
        for diameter in [1e-3, 1e-4, 1e-5, 1e-6, 1e-8] {
            c.particles = LimeParticleDistribution::new(&[LimeParticleBin {
                diameter_m: diameter,
                mass_fraction: 1.0,
            }])
            .unwrap();
            let out = run(&f, &data, &e, &c, 373.15, 3.0, [1.0; 2]).unwrap();
            conserved(&f, &out);
            assert!(out.stripped_nh3_mol + 1e-9 >= previous);
            previous = out.stripped_nh3_mol;
        }
        let sat = lime_solubility_mol_kg(298.15).unwrap();
        let mut previous = 0.0;
        for kl in [0.0, 1e-8, 1e-5, 1.0, 1e8] {
            let j = dissolution_flux(kl, 1e-3, 4.0 * sat.powi(3), 0.0, 0.0);
            assert!(j >= previous && j <= 1e-3);
            previous = j;
        }
        assert!((previous - 1e-3).abs() < 1e-10);
        assert_eq!(
            dissolution_flux(1.0, 1e-3, 4.0 * sat.powi(3), sat, 2.0 * sat),
            0.0
        );
        assert!(
            LimeParticleDistribution::new(&[LimeParticleBin {
                diameter_m: 0.0,
                mass_fraction: 1.0
            }])
            .is_err()
        );
        assert!(
            LimeParticleDistribution::new(&[LimeParticleBin {
                diameter_m: 1e-5,
                mass_fraction: 0.5
            }])
            .is_err()
        );
        let t = LimeStageConditions::default()
            .with_hydraulics(3.0, 0.002)
            .unwrap();
        assert_eq!(t.residence_time_s, 1500.0);
    }
    #[test]
    fn provisional_population_conserves_and_dissolves_in_pure_water() {
        let e = ElementTable::builtin().unwrap();
        let data = BrineDatabase::builtin().unwrap();
        let mut f = Mixture::new();
        for (s, p, n) in [
            ("H2O", Phase::Liquid, 1.0 / WATER_MOLAR_KG),
            ("Ca(OH)2", Phase::Solid, 0.1),
        ] {
            f.set_amount(Species::parse(s, p, &e).unwrap(), AmountOfSubstance(n))
                .unwrap();
        }
        let mut c = LimeStageConditions {
            flow: LimeFlow::Batch,
            ..Default::default()
        };
        for t in [0.0, 30.0, 300.0, 1800.0, 1e6] {
            c.residence_time_s = t;
            let out = run(&f, &data, &e, &c, 298.15, 0.0, [1.0; 2]).unwrap();
            let before = f.element_amounts().unwrap();
            let after = out.residual.element_amounts().unwrap();
            for (element, n) in &before {
                assert!(
                    (n.0 - after[element].0).abs() < 1e-8,
                    "{element}: {}",
                    n.0 - after[element].0
                );
            }
            assert!(out.residual.total_charge().unwrap().0.abs() < 1e-8);
            // SDS52 p.115 reference solubility and quoted regression error;
            // this checks the equilibrium limit, not experimental kinetics.
            assert!(out.consumed_mol <= 0.020286 + 1.7e-4);
            if t >= 300.0 {
                assert!((out.consumed_mol - 0.020286).abs() < 1.7e-4);
            }
            assert_eq!(out.quality, LimeModelQuality::PureWaterReferenceEstimate);
            println!(
                "t={t}, lime consumed={}, precipitated={}, gas={}, quality={:?}",
                out.consumed_mol, out.precipitated_mol, out.stripped_nh3_mol, out.quality
            );
        }
        f.set_amount(
            Species::parse("NH3", Phase::Aqueous, &e).unwrap(),
            AmountOfSubstance(0.01),
        )
        .unwrap();
        let out = run(&f, &data, &e, &c, 298.15, 0.0, [1.0; 2]).unwrap();
        assert_eq!(
            out.quality,
            LimeModelQuality::UnvalidatedElectrolyteExtrapolation
        );
    }
}
