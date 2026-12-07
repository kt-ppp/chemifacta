//! ADV1f-3: silver bromide in gelatin (ripening, washing), the glass dry plate coated from it, and
//! what a ferrous oxalate developer and a fixing bath do to the plate.
//!
//! The latent image is the same model as the silver chloride of ADV1c (no speed of its own for
//! silver bromide): the plate is faster because its grains grow in ripening, because ripening in
//! gelatin sensitises them (provisional), and because chemical development turns a whole grain
//! with a latent image to silver. Gelatin has a mass but no elemental composition.

use serde::{Deserialize, Serialize};

use super::{
    chem::{arrhenius, developable_fraction},
    dry_params::{DryParams, dry_params},
    params::params,
    sheet::{ImmerseReport, PhotoSheet, Substrate, Zone, check_bath},
    species::{Inv, Sp},
};
use crate::{
    electro::{Error, GAS_CONSTANT},
    element::ElementTable,
};

/// A batch of silver bromide emulsion in gelatin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Emulsion {
    /// Silver bromide, the dissolved salts and the water.
    pub inv: Inv,
    pub gelatin_kg: f64,
    pub grain_diameter_um: f64,
    /// Ripening done, as seconds at the reference temperature of the settings.
    pub ripening_s: f64,
}

/// What the plate carries beside its zones' amounts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlateLayer {
    pub gelatin_kg: f64,
    pub ripening_s: f64,
    /// The exposure counts this much (ripening sensitisation over the bromide left in the layer).
    pub speed_factor: f64,
    /// Share of the grains that develop without light.
    pub fog_share: f64,
    /// Salts left in the layer crystallised when it dried.
    pub crystals: bool,
    /// Silver bromide of each zone when coated, mol.
    pub bromide_mol: f64,
    /// Silver developed so far from grains with a latent image (or fogged in ripening), per zone.
    pub developed_latent_mol: Vec<f64>,
    /// Silver developed so far from grains without one, per zone.
    pub developed_other_mol: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmulsionReport {
    pub silver_bromide_mol: f64,
    pub excess_bromide_mol: f64,
    pub grain_diameter_um: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RipenReport {
    /// This ripening, as seconds at the reference temperature.
    pub reference_s: f64,
    pub grain_diameter_um: f64,
    pub sensitisation: f64,
    pub fog_share: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WashReport {
    /// Share of the dissolved salts that left with the wash water.
    pub removed_share: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlateReport {
    pub silver_bromide_mol: f64,
    pub silver_g_per_m2: f64,
    pub speed_factor: f64,
    pub fog_share: f64,
    /// Water dried off, mol.
    pub evaporated_water_mol: f64,
}

/// Ripening sensitisation after `s` seconds at the reference temperature.
pub fn sensitisation(s: f64, p: &DryParams) -> f64 {
    let r = &p.ripening;
    1.0 + (r.sensitisation_maximum - 1.0) * (1.0 - (-s / r.sensitisation_time_s).exp())
}

/// Share of the grains fogged after `s` seconds at the reference temperature.
pub fn ripening_fog(s: f64, p: &DryParams) -> f64 {
    let r = &p.ripening;
    (r.fog_share * (s / r.fog_time_s).exp()).min(1.0)
}

fn dissolved_ions(inv: &Inv) -> f64 {
    inv.0
        .iter()
        .filter(|(s, _)| s.is_liquid() && **s != Sp::Water)
        .map(|(_, n)| *n)
        .sum()
}

impl Emulsion {
    /// Potassium bromide (with any chloride in it) is dissolved in warm gelatin water and the
    /// silver nitrate run in. Silver bromide forms; the chloride stays dissolved [simplification:
    /// no mixed crystals]. The bromide must be in excess.
    pub fn make(
        gelatin_kg: f64,
        salt: &Inv,
        silver: &Inv,
        water: &Inv,
        t_k: f64,
        elements: &ElementTable,
    ) -> Result<(Self, EmulsionReport), Error> {
        let p = dry_params()?;
        let e = &p.emulsion;
        if !(t_k.is_finite() && (e.minimum_k..=e.maximum_k).contains(&t_k)) {
            return Err(Error::Range("temperature outside the emulsion's making"));
        }
        if salt
            .0
            .iter()
            .any(|(s, n)| *n > 0.0 && !matches!(s, Sp::KBr | Sp::KCl))
        {
            return Err(Error::Input("the bromide is potassium bromide salt"));
        }
        if silver
            .0
            .iter()
            .any(|(s, n)| *n > 0.0 && !matches!(s, Sp::AgPlus | Sp::No3 | Sp::HPlus | Sp::Water))
        {
            return Err(Error::Input("the silver is silver nitrate solution"));
        }
        if water.0.iter().any(|(s, n)| *n > 0.0 && *s != Sp::Water) {
            return Err(Error::Input("the gelatin is swollen in water"));
        }
        let mut inv = water.clone();
        inv.merge(silver);
        inv.add(Sp::KPlus, salt.get(Sp::KBr) + salt.get(Sp::KCl));
        inv.add(Sp::BrMinus, salt.get(Sp::KBr));
        inv.add(Sp::ClMinus, salt.get(Sp::KCl));
        let batch_kg = inv.mass_kg(elements)? + gelatin_kg;
        if !(e.minimum_batch_kg..=e.maximum_batch_kg).contains(&batch_kg) {
            return Err(Error::Range("batch outside the sizes the bench takes"));
        }
        if !(e.minimum_gelatin_fraction..=e.maximum_gelatin_fraction)
            .contains(&(gelatin_kg / batch_kg))
        {
            return Err(Error::Range("gelatin outside the strengths that set"));
        }
        let ag = inv.get(Sp::AgPlus);
        let br = inv.get(Sp::BrMinus);
        if ag <= 0.0 {
            return Err(Error::Input("a light-sensitive layer needs silver nitrate"));
        }
        if ag / batch_kg > e.maximum_silver_mol_per_kg {
            return Err(Error::Range("more silver than the gelatin can hold apart"));
        }
        if br <= ag {
            return Err(Error::Range("the bromide must be in excess of the silver"));
        }
        if br > e.maximum_bromide_ratio * ag {
            return Err(Error::Range("bromide excess outside the model"));
        }
        inv.set(Sp::AgPlus, 0.0);
        inv.add(Sp::BrMinus, -ag);
        inv.add(Sp::AgBr, ag);
        let grain = e.fresh_grain_um
            * (ag / batch_kg / e.reference_silver_mol_per_kg).powf(e.grain_silver_exponent);
        let report = EmulsionReport {
            silver_bromide_mol: ag,
            excess_bromide_mol: br - ag,
            grain_diameter_um: grain,
        };
        Ok((
            Self {
                inv,
                gelatin_kg,
                grain_diameter_um: grain,
                ripening_s: 0.0,
            },
            report,
        ))
    }

    pub fn mass_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        Ok(self.inv.mass_kg(elements)? + self.gelatin_kg)
    }

    /// Keep the emulsion warm: the grains grow, the gelatin sensitises them and, kept too long,
    /// fogs them.
    pub fn ripen(&mut self, t_k: f64, seconds: f64) -> Result<RipenReport, Error> {
        let p = dry_params()?;
        let e = &p.emulsion;
        let r = &p.ripening;
        if !(t_k.is_finite() && (e.minimum_k..=e.maximum_k).contains(&t_k)) {
            return Err(Error::Range("temperature outside the ripening"));
        }
        if !(seconds.is_finite() && seconds > 0.0 && seconds <= r.maximum_duration_s) {
            return Err(Error::Range("time outside the ripening"));
        }
        let rate =
            (-r.activation_j_per_mol / GAS_CONSTANT * (1.0 / t_k - 1.0 / r.reference_k)).exp();
        let s = seconds * rate;
        self.ripening_s += s;
        self.grain_diameter_um =
            (self.grain_diameter_um.powi(3) + r.grain_growth_um3_per_s * s).cbrt();
        Ok(RipenReport {
            reference_s: s,
            grain_diameter_um: self.grain_diameter_um,
            sensitisation: sensitisation(self.ripening_s, p),
            fog_share: ripening_fog(self.ripening_s, p),
        })
    }

    /// Shred the set jelly into cold water: the soluble salts leave, the silver bromide stays.
    /// Returns the washings. The jelly keeps its own amount of water [simplification].
    pub fn wash(
        &mut self,
        water: &Inv,
        seconds: f64,
        elements: &ElementTable,
    ) -> Result<(Inv, WashReport), Error> {
        let p = dry_params()?;
        if water.0.iter().any(|(s, n)| *n > 0.0 && *s != Sp::Water) {
            return Err(Error::Input("the jelly is washed in water"));
        }
        if !(seconds.is_finite() && seconds > 0.0 && seconds <= p.washing.maximum_duration_s) {
            return Err(Error::Range("time outside the washing"));
        }
        let held = self.inv.get(Sp::Water) * Sp::Water.kg_per_mol(elements)?;
        let wash = water.mass_kg(elements)?;
        if !(wash > 0.0 && held > 0.0) {
            return Err(Error::Input("no water"));
        }
        let share =
            (1.0 - (-wash / held).exp()) * (1.0 - (-seconds / p.washing.time_constant_s).exp());
        let mut washings = water.clone();
        for s in Sp::ALL {
            if s.is_liquid() && s != Sp::Water {
                let n = self.inv.get(s);
                if n > 0.0 {
                    washings.add(s, n * share);
                    self.inv.set(s, n * (1.0 - share));
                }
            }
        }
        Ok((
            washings,
            WashReport {
                removed_share: share,
            },
        ))
    }

    /// Take `mass_kg` of the batch.
    pub fn take(&mut self, mass_kg: f64, elements: &ElementTable) -> Result<Self, Error> {
        let total = self.mass_kg(elements)?;
        if !(mass_kg.is_finite() && mass_kg > 0.0 && mass_kg <= total + 1e-12) {
            return Err(Error::Range("more emulsion than there is"));
        }
        let f = (mass_kg / total).min(1.0);
        let part = Self {
            inv: self.inv.scaled(f),
            gelatin_kg: self.gelatin_kg * f,
            ..self.clone()
        };
        self.inv = self.inv.scaled(1.0 - f);
        self.gelatin_kg *= 1.0 - f;
        Ok(part)
    }
}

impl PhotoSheet {
    /// Pour a portion of emulsion on a glass plate, let it set and dry. The water goes off.
    pub fn coat_dry_plate(
        portion: &Emulsion,
        elements: &ElementTable,
    ) -> Result<(Self, PlateReport), Error> {
        let p = dry_params()?;
        let sp = params()?;
        let area = sp.sheet.area_m2;
        let per_area = portion.mass_kg(elements)? / area;
        if !(p.plate.minimum_emulsion_kg_per_m2..=p.plate.maximum_emulsion_kg_per_m2)
            .contains(&per_area)
        {
            return Err(Error::Range("the plate cannot take that much emulsion"));
        }
        let mut dry = portion.inv.clone();
        let water = dry.get(Sp::Water);
        dry.set(Sp::Water, 0.0);
        let agbr = dry.get(Sp::AgBr);
        let gelatin = portion.gelatin_kg;
        let bromide_left = dry.get(Sp::BrMinus) / gelatin;
        let crystals = dissolved_ions(&dry) / gelatin > p.plate.crystal_salts_mol_per_kg_gelatin;
        let speed_factor = sensitisation(portion.ripening_s, p)
            / (1.0 + bromide_left / p.plate.desensitising_bromide_mol_per_kg_gelatin);
        let fog_share = ripening_fog(portion.ripening_s, p);
        let n = sp.sheet.zones;
        let zones = (0..n)
            .map(|_| Zone {
                inv: dry.scaled(1.0 / n as f64),
                exposure_ls: 0.0,
                agcl_initial_mol: 0.0,
            })
            .collect();
        let sheet = Self {
            substrate: Substrate::Glass,
            area_m2: area,
            grain_diameter_um: portion.grain_diameter_um,
            zones,
            layer: Some(PlateLayer {
                gelatin_kg: gelatin,
                ripening_s: portion.ripening_s,
                speed_factor,
                fog_share,
                crystals,
                bromide_mol: agbr / n as f64,
                developed_latent_mol: vec![0.0; n],
                developed_other_mol: vec![0.0; n],
            }),
        };
        let report = PlateReport {
            silver_bromide_mol: agbr,
            silver_g_per_m2: agbr * Sp::Ag.kg_per_mol(elements)? * 1000.0 / area,
            speed_factor,
            fog_share,
            evaporated_water_mol: water,
        };
        Ok((sheet, report))
    }

    /// A dry plate in a bath: ferrous oxalate reduces the grains (those with a latent image far
    /// sooner than the others), thiosulphate or ammonia dissolve the silver bromide left.
    pub(super) fn immerse_plate(
        &mut self,
        bath: &mut Inv,
        seconds: f64,
        t_k: f64,
        elements: &ElementTable,
    ) -> Result<ImmerseReport, Error> {
        let p = params()?;
        let dp = dry_params()?;
        let d = &dp.development;
        if !(seconds.is_finite() && seconds > 0.0 && seconds <= d.maximum_immersion_s) {
            return Err(Error::Range("immersion time outside the bench"));
        }
        if !(t_k.is_finite() && (d.minimum_k..=d.maximum_k).contains(&t_k)) {
            return Err(Error::Range("temperature outside what the gelatin stands"));
        }
        if bath.0.iter().any(|(s, n)| {
            *n > 0.0
                && matches!(
                    s,
                    Sp::Hno3 | Sp::Iron | Sp::AgPlus | Sp::Chlorine | Sp::Br2 | Sp::OhMinus
                )
        }) {
            return Err(Error::Input("not a bath for a dry plate"));
        }
        check_bath(bath, elements, p)?;
        let layer = self
            .layer
            .as_ref()
            .ok_or(Error::Input("not a dry plate"))?
            .clone();
        let nz = self.zones.len();
        // The layer's salts and water mix into the bath.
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
        let vol = bath.liquid_mass_kg(elements)? / p.sheet.liquid_density_kg_per_l;
        let a0 = layer.bromide_mol;
        let wanted: Vec<f64> = self
            .zones
            .iter()
            .map(|z| {
                let f = developable_fraction(
                    z.exposure_ls * layer.speed_factor,
                    self.grain_diameter_um,
                    p,
                );
                a0 * (f + (1.0 - f) * layer.fog_share)
            })
            .collect();
        let k_dev = arrhenius(d.rate_l_per_mol_s, d.activation_j_per_mol, t_k);
        let k_fix = arrhenius(
            p.fixing.dissolution_mol_per_s_m2_per_molar,
            p.fixing.activation_j_per_mol,
            t_k,
        );
        let ksp = ksp_agbr()?;
        let ligands = [
            (
                Sp::S2O3,
                Sp::AgS2O3Two,
                p.equilibrium.thiosulfate_log10_beta2,
            ),
            (Sp::Nh3, Sp::AgNh3Two, p.equilibrium.ammine_log10_beta2),
        ];
        let steps = ((seconds / p.validity.max_substep_s).ceil() as usize).max(1);
        if steps > p.validity.max_steps {
            return Err(Error::Range("the immersion would need too many steps"));
        }
        let dt = seconds / steps as f64;
        let mut latent = layer.developed_latent_mol.clone();
        let mut other = layer.developed_other_mol.clone();
        let mut developed = vec![0.0; nz];
        let mut dissolved = vec![0.0; nz];
        for _ in 0..steps {
            // --- development: AgBr + Fe(ox)2 + ox -> Ag + Br + Fe(ox)3 ---
            let iron = bath.get(Sp::FeOx2);
            if iron > 0.0 && bath.get(Sp::Oxalate) > 0.0 {
                let br = bath.get(Sp::BrMinus) / vol;
                let rate = k_dev * iron / vol;
                let fast = rate / (1.0 + br / d.bromide_restraint_molar);
                let slow =
                    rate * d.unexposed_rate_factor / (1.0 + br / d.fog_bromide_restraint_molar);
                let mut xi = Vec::with_capacity(nz);
                for (i, z) in self.zones.iter().enumerate() {
                    let n = z.inv.get(Sp::AgBr);
                    let untouched = a0 - latent[i] - other[i];
                    if n <= 0.0 || untouched <= 0.0 {
                        xi.push((0.0, 0.0));
                        continue;
                    }
                    let still = (n / untouched).min(1.0);
                    let with_image = ((wanted[i] - latent[i]).max(0.0) * still).min(n);
                    xi.push((
                        with_image * (1.0 - (-fast * dt).exp()),
                        (n - with_image) * (1.0 - (-slow * dt).exp()),
                    ));
                }
                let total: f64 = xi.iter().map(|x| x.0 + x.1).sum();
                let cap = iron.min(bath.get(Sp::Oxalate));
                let scale = if total > cap { cap / total } else { 1.0 };
                for (i, (x_l, x_o)) in xi.into_iter().enumerate() {
                    let (x_l, x_o) = (x_l * scale, x_o * scale);
                    let x = x_l + x_o;
                    if x > 0.0 {
                        self.zones[i].inv.add(Sp::AgBr, -x);
                        self.zones[i].inv.add(Sp::Ag, x);
                        latent[i] += x_l;
                        other[i] += x_o;
                        developed[i] += x;
                        bath.add(Sp::FeOx2, -x);
                        bath.add(Sp::Oxalate, -x);
                        bath.add(Sp::FeOx3, x);
                        bath.add(Sp::BrMinus, x);
                    }
                }
            }
            // --- fixing: AgBr + 2 L -> complex + Br ---
            for (ligand, complex, log_beta) in ligands {
                let l = bath.get(ligand);
                if l <= 0.0 {
                    continue;
                }
                let k = ksp * 10f64.powf(log_beta);
                let (c, br, lc) = (
                    bath.get(complex) / vol,
                    bath.get(Sp::BrMinus) / vol,
                    l / vol,
                );
                let drive = (1.0 - c * br / (k * lc * lc)).max(0.0);
                let want: Vec<f64> = self
                    .zones
                    .iter()
                    .map(|z| {
                        let n = z.inv.get(Sp::AgBr);
                        if n <= 0.0 || a0 <= 0.0 {
                            return 0.0;
                        }
                        let surface =
                            6.0 * dp.molar_volume.agbr_m3_per_mol * n.powf(2.0 / 3.0) * a0.cbrt()
                                / (self.grain_diameter_um * 1e-6);
                        (k_fix * lc * drive * surface * dt).min(n)
                    })
                    .collect();
                let total: f64 = want.iter().sum();
                if total <= 0.0 {
                    continue;
                }
                let cap = dissolving_limit(c, br, lc, k) * vol;
                let scale = if total > cap { cap / total } else { 1.0 };
                for (i, x) in want.into_iter().enumerate() {
                    let x = (x * scale).min(bath.get(ligand) / 2.0);
                    if x > 0.0 {
                        self.zones[i].inv.add(Sp::AgBr, -x);
                        bath.add(ligand, -2.0 * x);
                        bath.add(complex, x);
                        bath.add(Sp::BrMinus, x);
                        dissolved[i] += x;
                    }
                }
            }
        }
        // The plate leaves with the liquid its swollen layer holds.
        let carry_kg = self.area_m2 * dp.plate.liquid_kg_per_m2;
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
        if let Some(l) = &mut self.layer {
            l.developed_latent_mol = latent;
            l.developed_other_mol = other;
        }
        Ok(ImmerseReport {
            duration_s: seconds,
            developed_mol: developed,
            dissolved_mol: dissolved,
            // No public-domain enthalpy for the iron oxalate complexes [simplification].
            development_enthalpy_j: 0.0,
            carried_kg: carry_kg,
        })
    }
}

/// Solubility product of AgBr from the ledger's USGS B2131 rows, 298.15 K.
pub fn ksp_agbr() -> Result<f64, Error> {
    use crate::electro::{REFERENCE_K, ledger_scalar};
    let g = |x: &str| ledger_scalar(&format!("usgs.{x}.gibbs_formation_energy"));
    let dg = g("silver_ion")? + g("bromide_ion")? - g("bromargyrite")?;
    Ok((-dg / (GAS_CONSTANT * REFERENCE_K)).exp())
}

/// How much salt (mol/L) a bath can still dissolve by AgBr + 2 L = complex + Br before it is at
/// equilibrium: (c + x)(br + x) = k (l - 2x)^2.
fn dissolving_limit(c: f64, br: f64, l: f64, k: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, l / 2.0);
    for _ in 0..60 {
        let x = 0.5 * (lo + hi);
        if (c + x) * (br + x) > k * (l - 2.0 * x).powi(2) {
            hi = x;
        } else {
            lo = x;
        }
    }
    lo
}
