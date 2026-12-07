//! A sheet of paper or a glass plate with a light-sensitive layer, and what is done to it:
//! coating, exposing (with a step wedge), immersing in a bath (development, fixing, rinsing) and
//! reading the density of its zones.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    chem::{
        LightSource, arrhenius, density, developable_fraction, development_thermo,
        equilibrate_silver, liquid_volume_l,
    },
    emulsion::PlateLayer,
    params::{Params, params},
    species::{Inv, Sp},
};
use crate::{
    electro::{Error, GAS_CONSTANT},
    element::ElementTable,
    metallurgy::lot::Lot,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Substrate {
    Paper,
    Glass,
}

/// One step of the wedge: a part of the layer with its own exposure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    /// Everything in this part of the layer: the silver salts and silver, and the liquid the layer holds.
    pub inv: Inv,
    /// Exposure received, lux seconds.
    pub exposure_ls: f64,
    /// Silver chloride this part started with (sets how much surface its grains have left).
    pub agcl_initial_mol: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhotoSheet {
    pub substrate: Substrate,
    pub area_m2: f64,
    /// Mean diameter of the silver chloride grains made when the layer was coated, um.
    pub grain_diameter_um: f64,
    pub zones: Vec<Zone>,
    /// ADV1f-3: the gelatin layer of a dry plate. Omitted when absent, so the sheets of ADV1c
    /// keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<PlateLayer>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoatReport {
    pub grain_diameter_um: f64,
    pub liquid_kg: f64,
    pub silver_chloride_mol: f64,
    pub free_silver_mol: f64,
    pub free_chloride_mol: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExposeReport {
    pub illuminance_lx: f64,
    pub exposure_ls: Vec<f64>,
    pub printed_out_silver_mol: f64,
    /// Chlorine given off by the light, mol Cl2 (leaves the bench by the hood).
    pub chlorine_mol: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImmerseReport {
    pub duration_s: f64,
    /// Silver laid down in each zone by development, mol.
    pub developed_mol: Vec<f64>,
    /// Silver chloride of each zone dissolved by a ligand, mol.
    pub dissolved_mol: Vec<f64>,
    /// Heat of the development reaction, J (negative: given off), from USGS B2131.
    pub development_enthalpy_j: f64,
    pub carried_kg: f64,
}

pub(super) fn check_bath(inv: &Inv, elements: &ElementTable, p: &Params) -> Result<f64, Error> {
    let liquid = inv.liquid_mass_kg(elements)?;
    if !(liquid.is_finite()
        && (p.validity.minimum_bath_kg..=p.validity.maximum_bath_kg).contains(&liquid))
    {
        return Err(Error::Range(
            "the bath is outside the sizes the bench takes",
        ));
    }
    let v = liquid / p.sheet.liquid_density_kg_per_l;
    for (s, n) in &inv.0 {
        if s.is_liquid() && *s != Sp::Water && *n / v > p.validity.maximum_molarity {
            return Err(Error::Range(
                "a dissolved species is stronger than the model stands",
            ));
        }
    }
    Ok(v)
}

impl PhotoSheet {
    /// A bare plate of glass with one zone, for the silver mirror.
    pub fn plate(p: &Params) -> Self {
        Self {
            substrate: Substrate::Glass,
            area_m2: p.sheet.area_m2,
            grain_diameter_um: p.coating.grain_diameter_um,
            zones: vec![Zone {
                inv: Inv::default(),
                exposure_ls: 0.0,
                agcl_initial_mol: 0.0,
            }],
            layer: None,
        }
    }

    pub fn zone_area_m2(&self) -> f64 {
        self.area_m2 / self.zones.len() as f64
    }

    pub fn substrate_mass_kg(&self, p: &Params) -> f64 {
        match self.substrate {
            Substrate::Paper => p.sheet.paper_mass_kg,
            Substrate::Glass => p.sheet.glass_mass_kg,
        }
    }

    pub fn liquid_capacity_kg(&self, p: &Params) -> f64 {
        self.area_m2
            * match self.substrate {
                Substrate::Paper => p.sheet.paper_liquid_kg_per_m2,
                Substrate::Glass => p.sheet.glass_liquid_kg_per_m2,
            }
    }

    /// Everything in the layer as one inventory.
    pub fn total(&self) -> Inv {
        let mut t = Inv::default();
        for z in &self.zones {
            t.merge(&z.inv);
        }
        t
    }

    pub fn lot(&self) -> Lot {
        self.total().lot("material.photo_sheet", "")
    }

    /// Mass of the sheet: the substrate and what is in the layer, kg.
    pub fn mass_kg(&self, elements: &ElementTable, p: &Params) -> Result<f64, Error> {
        let gelatin = self.layer.as_ref().map_or(0.0, |l| l.gelatin_kg);
        Ok(self.substrate_mass_kg(p) + self.total().mass_kg(elements)? + gelatin)
    }

    pub fn silver_mol(&self, zone: usize) -> f64 {
        self.zones[zone].inv.get(Sp::Ag)
    }

    /// True optical density of a zone (what the densitometer would show without error).
    pub fn zone_density(
        &self,
        zone: usize,
        elements: &ElementTable,
        p: &Params,
    ) -> Result<f64, Error> {
        let g_per_m2 =
            self.silver_mol(zone) * Sp::Ag.kg_per_mol(elements)? * 1000.0 / self.zone_area_m2();
        Ok(density(g_per_m2, self.substrate == Substrate::Paper, p))
    }

    /// Coat paper or glass with a salt solution and a silver nitrate solution (the layer takes both).
    pub fn coat(
        substrate: Substrate,
        salt: &Inv,
        silver: &Inv,
        elements: &ElementTable,
    ) -> Result<(Self, CoatReport), Error> {
        let p = params()?;
        if salt.0.keys().chain(silver.0.keys()).any(|s| s.is_solid()) {
            return Err(Error::Input("the layer is coated from solutions only"));
        }
        let mut sheet = Self {
            substrate,
            area_m2: p.sheet.area_m2,
            grain_diameter_um: p.coating.grain_diameter_um,
            zones: Vec::new(),
            layer: None,
        };
        let silver_kg = silver.liquid_mass_kg(elements)?;
        let mut total = salt.clone();
        total.merge(silver);
        let liquid_kg = total.liquid_mass_kg(elements)?;
        if !(liquid_kg > 0.0 && liquid_kg <= sheet.liquid_capacity_kg(p)) {
            return Err(Error::Range("the layer cannot hold that much liquid"));
        }
        let ag_total = total.get(Sp::AgPlus);
        if ag_total <= 0.0 {
            return Err(Error::Input("a light-sensitive layer needs silver nitrate"));
        }
        let strength = ag_total / silver_kg.max(1e-12);
        sheet.grain_diameter_um = p.coating.grain_diameter_um
            * (strength / p.coating.reference_silver_mol_per_kg)
                .powf(p.coating.grain_strength_exponent);
        // Silver chloride forms in the layer; the ion in excess stays dissolved [the solubility
        // product is neglected for the layer's own liquid: simplification].
        let formed = total.get(Sp::AgPlus).min(total.get(Sp::ClMinus));
        total.add(Sp::AgPlus, -formed);
        total.add(Sp::ClMinus, -formed);
        total.add(Sp::AgCl, formed);
        let n = p.sheet.zones;
        sheet.zones = (0..n)
            .map(|_| Zone {
                inv: total.scaled(1.0 / n as f64),
                exposure_ls: 0.0,
                agcl_initial_mol: formed / n as f64,
            })
            .collect();
        let report = CoatReport {
            grain_diameter_um: sheet.grain_diameter_um,
            liquid_kg,
            silver_chloride_mol: formed,
            free_silver_mol: total.get(Sp::AgPlus),
            free_chloride_mol: total.get(Sp::ClMinus),
        };
        Ok((sheet, report))
    }

    /// Expose to a light, through the wedge (each zone gets 10^-step less than the one before) or
    /// without it. The light turns silver chloride to silver at once (printing-out) and makes
    /// grains developable.
    pub fn expose(
        &mut self,
        source: LightSource,
        seconds: f64,
        wedge: bool,
    ) -> Result<ExposeReport, Error> {
        let p = params()?;
        if !(seconds.is_finite() && seconds > 0.0 && seconds <= p.validity.maximum_exposure_s) {
            return Err(Error::Range("exposure time outside the bench"));
        }
        let lx = source.illuminance_lx(p)?;
        let e0 = lx * seconds;
        if e0 > p.validity.maximum_exposure_ls {
            return Err(Error::Range("exposure outside the model"));
        }
        let mut report = ExposeReport {
            illuminance_lx: lx,
            exposure_ls: Vec::new(),
            printed_out_silver_mol: 0.0,
            chlorine_mol: 0.0,
        };
        for (i, z) in self.zones.iter_mut().enumerate() {
            let e = if wedge {
                e0 * 10f64.powf(-p.sheet.wedge_density_step * i as f64)
            } else {
                e0
            };
            z.exposure_ls += e;
            // A dry plate only takes the latent image (its printing-out is left out
            // [simplification]).
            if self.layer.is_some() {
                report.exposure_ls.push(e);
                continue;
            }
            let agcl = z.inv.get(Sp::AgCl);
            let dn = agcl * (1.0 - (-e / p.photolysis.printing_out_exposure_ls).exp());
            z.inv.add(Sp::AgCl, -dn);
            z.inv.add(Sp::Ag, dn);
            report.exposure_ls.push(e);
            report.printed_out_silver_mol += dn;
            report.chlorine_mol += dn / 2.0;
        }
        Ok(report)
    }

    /// Hold the sheet in a bath. The liquid of the layer mixes into the bath; development (silver
    /// from the bath on the zones, in proportion to their developable grains) and the dissolving of
    /// silver chloride by thiosulphate, ammonia or strong salt run side by side; the sheet leaves
    /// with the share of the bath its layer holds.
    pub fn immerse(
        &mut self,
        bath: &mut Inv,
        seconds: f64,
        t_k: f64,
        elements: &ElementTable,
    ) -> Result<ImmerseReport, Error> {
        if self.layer.is_some() {
            return self.immerse_plate(bath, seconds, t_k, elements);
        }
        let p = params()?;
        let v = &p.validity;
        if !(seconds.is_finite() && seconds > 0.0 && seconds <= v.maximum_immersion_s) {
            return Err(Error::Range("immersion time outside the bench"));
        }
        if !(t_k.is_finite() && (v.minimum_k..=v.maximum_k).contains(&t_k)) {
            return Err(Error::Range("temperature outside the model"));
        }
        if bath.0.keys().any(|s| matches!(s, Sp::Hno3 | Sp::Iron)) {
            return Err(Error::Input("not a photographic bath"));
        }
        if bath.get(Sp::BrMinus) > 0.0 {
            return Err(Error::Input(
                "a bromide bath is outside the model of the chloride layer",
            ));
        }
        check_bath(bath, elements, p)?;
        // The layer's liquid mixes into the bath.
        for z in &mut self.zones {
            for sp in Sp::ALL {
                if sp.is_liquid() {
                    let n = z.inv.get(sp);
                    if n > 0.0 {
                        bath.add(sp, n);
                        z.inv.set(sp, 0.0);
                    }
                }
            }
        }
        let vol = liquid_volume_l(bath, elements, p)?;
        equilibrate_silver(bath, vol, p)?;

        let nz = self.zones.len();
        let area_zone = self.zone_area_m2();
        let ag_m3 = p.molar_volume.agcl_m3_per_mol;
        let thermo = development_thermo()?;
        let k_dev = arrhenius(
            p.development.rate_mol_per_s_m2_per_molar2,
            p.development.activation_j_per_mol,
            t_k,
        );
        let k_fix = arrhenius(
            p.fixing.dissolution_mol_per_s_m2_per_molar,
            p.fixing.activation_j_per_mol,
            t_k,
        );
        let k_eq = thermo.k(t_k);
        let ksp = 10f64.powf(p.equilibrium.ksp_agcl_log10);
        let (b_s, b_n, b_c) = (
            10f64.powf(p.equilibrium.thiosulfate_log10_beta2),
            10f64.powf(p.equilibrium.ammine_log10_beta2),
            10f64.powf(p.equilibrium.chloro_log10_beta2),
        );
        let sites_f: Vec<f64> = self
            .zones
            .iter()
            .map(|z| developable_fraction(z.exposure_ls, self.grain_diameter_um, p))
            .collect();
        let steps = ((seconds / v.max_substep_s).ceil() as usize).max(1);
        if steps > v.max_steps {
            return Err(Error::Range("the immersion would need too many steps"));
        }
        let dt = seconds / steps as f64;
        let mut developed = vec![0.0; nz];
        let mut dissolved = vec![0.0; nz];
        let mut dh = 0.0;
        for _ in 0..steps {
            let snap = bath.clone();
            let c = |s: Sp| snap.get(s) / vol;
            // --- development: Ag+ + Fe2+ = Ag + Fe3+ ---
            let (a, f2, f3) = (c(Sp::AgPlus), c(Sp::Fe2), c(Sp::Fe3));
            let drive = a * f2 - f3 / k_eq;
            if drive > 0.0 {
                let mut xi: Vec<f64> = Vec::with_capacity(nz);
                for (i, z) in self.zones.iter().enumerate() {
                    let ag_m2 = z.inv.get(Sp::Ag) / area_zone;
                    let boost = p.development.autocatalysis_gain * ag_m2
                        / (ag_m2 + p.development.autocatalysis_reference_mol_per_m2);
                    let sites = (sites_f[i] + p.latent.fog_share) * (1.0 + boost);
                    xi.push(k_dev * area_zone * sites * drive * dt);
                }
                let tot: f64 = xi.iter().sum();
                // Not past the equilibrium extent of the bath.
                let b = k_eq * (a + f2) + 1.0;
                let cc = k_eq * a * f2 - f3;
                let disc = (b * b - 4.0 * k_eq * cc).max(0.0);
                let xi_eq = (b - disc.sqrt()) / (2.0 * k_eq) * vol;
                let cap = xi_eq.min(bath.get(Sp::AgPlus)).min(bath.get(Sp::Fe2));
                let scale = if tot > cap { cap / tot } else { 1.0 };
                for (i, x) in xi.iter().enumerate() {
                    let x = x * scale;
                    if x > 0.0 {
                        self.zones[i].inv.add(Sp::Ag, x);
                        developed[i] += x;
                        bath.add(Sp::AgPlus, -x);
                        bath.add(Sp::Fe2, -x);
                        bath.add(Sp::Fe3, x);
                        dh += x * thermo.dh_j_per_mol;
                    }
                }
            }
            // --- fixing: AgCl + ligand -> complex ---
            let (s, am, cl) = (c(Sp::S2O3), c(Sp::Nh3), c(Sp::ClMinus));
            let (q_s, q_n, q_c) = (
                c(Sp::AgS2O3Two) * cl / (s * s).max(1e-30),
                c(Sp::AgNh3Two) * cl / (am * am).max(1e-30),
                c(Sp::AgCl2) / cl.max(1e-30),
            );
            let driving = [
                (s, (1.0 - q_s / (ksp * b_s)).max(0.0)),
                (am, (1.0 - q_n / (ksp * b_n)).max(0.0)),
                (cl, (1.0 - q_c / (ksp * b_c)).max(0.0)),
            ];
            for (i, z) in self.zones.iter_mut().enumerate() {
                let n = z.inv.get(Sp::AgCl);
                if n <= 0.0 || z.agcl_initial_mol <= 0.0 {
                    continue;
                }
                let surface = 6.0 * ag_m3 * n.powf(2.0 / 3.0) * z.agcl_initial_mol.powf(1.0 / 3.0)
                    / (self.grain_diameter_um * 1e-6);
                let mut want = [0.0_f64; 3];
                for (w, (conc, frac)) in want.iter_mut().zip(driving) {
                    *w = k_fix * conc * frac * surface * dt;
                }
                let mut total: f64 = want.iter().sum();
                if total > n {
                    let f = n / total;
                    for w in &mut want {
                        *w *= f;
                    }
                    total = n;
                }
                // Thiosulphate: AgCl + 2 S2O3 -> Ag(S2O3)2 + Cl; ammonia: AgCl + 2 NH3 ->
                // Ag(NH3)2 + Cl; chloride: AgCl + Cl -> AgCl2.
                let want_s = want[0].min(bath.get(Sp::S2O3) / 2.0);
                let want_n = want[1].min(bath.get(Sp::Nh3) / 2.0);
                let want_c = want[2].min(bath.get(Sp::ClMinus));
                z.inv.add(Sp::AgCl, -(want_s + want_n + want_c));
                bath.add(Sp::S2O3, -2.0 * want_s);
                bath.add(Sp::AgS2O3Two, want_s);
                bath.add(Sp::Nh3, -2.0 * want_n);
                bath.add(Sp::AgNh3Two, want_n);
                bath.add(Sp::ClMinus, want_s + want_n - want_c);
                bath.add(Sp::AgCl2, want_c);
                dissolved[i] += want_s + want_n + want_c;
                let _ = total;
            }
            equilibrate_silver(bath, vol, p)?;
        }
        // The sheet leaves carrying a share of the bath's liquid.
        let carry_kg = self.liquid_capacity_kg(p);
        let liquid_kg = bath.liquid_mass_kg(elements)?;
        if carry_kg >= liquid_kg {
            return Err(Error::Range(
                "the bath is smaller than the liquid the sheet carries",
            ));
        }
        let share = carry_kg / liquid_kg;
        for sp in Sp::ALL {
            if sp.is_liquid() {
                let n = bath.get(sp);
                if n > 0.0 {
                    let take = n * share;
                    bath.set(sp, n - take);
                    for z in &mut self.zones {
                        z.inv.add(sp, take / nz as f64);
                    }
                }
            }
        }
        let _ = GAS_CONSTANT;
        Ok(ImmerseReport {
            duration_s: seconds,
            developed_mol: developed,
            dissolved_mol: dissolved,
            development_enthalpy_j: dh,
            carried_kg: carry_kg,
        })
    }
}

/// Fit of a characteristic curve (density against the logarithm of exposure, as Hurter and
/// Driffield 1890 plotted it).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FitCurve {
    pub fog: f64,
    pub d_max: f64,
    /// Steepest slope between neighbouring points, density per unit of log10 exposure.
    pub gamma: f64,
    /// log10 of the exposure at which the density is 0.1 above the fog (None if never reached).
    pub speed_log_e: Option<f64>,
}

/// Points are (log10 exposure, density), in increasing exposure.
pub fn characteristic_curve(points: &[(f64, f64)]) -> Option<FitCurve> {
    if points.len() < 3
        || points.iter().any(|p| !p.0.is_finite() || !p.1.is_finite())
        || points.windows(2).any(|w| w[1].0 <= w[0].0)
    {
        return None;
    }
    let fog = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let d_max = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let gamma = points
        .windows(2)
        .map(|w| (w[1].1 - w[0].1) / (w[1].0 - w[0].0))
        .fold(f64::NEG_INFINITY, f64::max);
    let target = fog + 0.1;
    let mut speed = None;
    for w in points.windows(2) {
        if w[0].1 < target && w[1].1 >= target {
            let f = (target - w[0].1) / (w[1].1 - w[0].1);
            speed = Some(w[0].0 + f * (w[1].0 - w[0].0));
            break;
        }
    }
    Some(FitCurve {
        fog,
        d_max,
        gamma,
        speed_log_e: speed,
    })
}

/// Escaped gases of a step as formula -> mol, for balance checks.
pub fn gases(cl2: f64) -> BTreeMap<String, f64> {
    let mut m = BTreeMap::new();
    if cl2 > 0.0 {
        m.insert("Cl2".to_owned(), cl2);
    }
    m
}
