//! Backend-only, source-backed unknown sample presets (checked 2026-10-27).
//!
//! Composition origin: Millero, Feistel, Wright & McDougall (2008),
//! DOI <https://doi.org/10.1016/j.dsr.2007.10.001>. The numeric subset was
//! verified in coauthor Feistel's primary paper (2008), Tables 15–16, pp.1665–1666:
//! <https://www.teos-10.org/pubs/Feistel_2008.pdf>,
//! DOI <https://doi.org/10.1016/j.dsr.2008.07.004>.
//! At 25 °C and 101325 Pa, the retained solute mole fractions are Na+ 0.4188071,
//! Mg²+ 0.0471678, Ca²+ 0.0091823, K+ 0.0091159, Cl− 0.4874839,
//! SO₄²− 0.0252152, HCO₃− 0.0015340, CO₃²− 0.0002134, CO₂ 0.0000086.
//! Reference salinity is 35.16504 g/kg-solution; mean salt molar mass is
//! 31.4038218 g/mol. Conversion uses
//! `n_i = X_i * [0.03516504 / (1 - 0.03516504)] / 0.0314038218 * water_kg`.
//!
//! This is a reduced composition, not certified Standard Seawater: Sr²+, Br−,
//! borate/boric acid, F−, and initial OH− are omitted. Cl− is adjusted to the
//! retained cation/anion charge balance; original and adjusted amounts are
//! recorded separately. No pH, density, kinetics, atmospheric equilibration, or
//! exact reduced-sample salinity is inferred. Carbon species are initial
//! component bookkeeping, not a claim that these free species are at equilibrium.
//! Water uses LAB's existing molar mass convention, not the salt mean molar mass.
//!
//! Rights: the consulted paper says ©2008 Elsevier, all rights reserved; no open
//! redistribution licence was identified. Only the minimal factual numbers are
//! retained here; no paper, image, or prose is redistributed or relicensed.
//! TEOS-10's disclaimer is <https://www.teos-10.org/disclaimer.htm>.
//!
//! Atmospheric scenario candidate (not automatically applied): NOAA GML selects
//! 280 ppm dry-air CO₂ as representative of preindustrial air, citing Law Dome
//! ice-core observations (Etheridge et al., 1996):
//! <https://gml.noaa.gov/ccgg/trends/weekly.html>.
//! With the explicit scenario assumption of dry air at 101325 Pa, ideal-gas
//! partial pressure is `280e-6 * 101325 = 28.371 Pa`. Humid air requires the
//! dry-air pressure, not uncorrected total pressure. This Earth reference does
//! not determine the alien planet's atmosphere or contemporary CO₂.
//! NOAA's terms <https://www.noaa.gov/office-education/outreach-communication/faq>
//! describe most NOAA content as public domain, require source attribution and
//! checking third-party credits, and prohibit implied endorsement or presenting
//! modifications as official material. Credit: NOAA Global Monitoring Laboratory.
//!
//! Only [`UnknownSample::player_view`] is a presentation boundary. Keep the
//! source metadata, charge adjustment, and [`Vessel`] behind the backend boundary;
//! even the source title would disclose the identity of this unknown sample.

use serde::Serialize;

use crate::{
    LabError,
    chemistry::WATER_MOLAR_KG,
    model::{ChemicalAmount, Phase, Vessel, VesselSpec},
};

const REFERENCE_SALT_KG_PER_KG_SOLUTION: f64 = 0.03516504;
const REFERENCE_SALT_MOLAR_KG: f64 = 0.0314038218;

/// Dry-air, preindustrial Earth reference, not an automatic Vessel gas boundary.
pub const PREINDUSTRIAL_CO2_DRY_AIR_MOLE_FRACTION: f64 = 280e-6;
/// Scenario assumption: dry air at one standard atmosphere, without humidity.
pub const PREINDUSTRIAL_CO2_PARTIAL_PRESSURE_PA: f64 =
    PREINDUSTRIAL_CO2_DRY_AIR_MOLE_FRACTION * 101325.0;

/// Provenance is backend metadata: titles and URLs can reveal sample identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleSource {
    pub citation: &'static str,
    pub url: &'static str,
    pub checked_on: &'static str,
    pub usage: &'static str,
}

pub const SEAWATER_COMPOSITION_SOURCE: SampleSource = SampleSource {
    citation: "Feistel (2008), Tables 15–16, pp.1665–1666; Reference Composition from Millero et al. (2008)",
    url: "https://www.teos-10.org/pubs/Feistel_2008.pdf",
    checked_on: "2026-10-27",
    usage: "©2008 Elsevier; all rights reserved; no open licence identified; minimal numeric facts only, no article redistribution",
};

pub const PREINDUSTRIAL_CO2_SOURCE: SampleSource = SampleSource {
    citation: "NOAA Global Monitoring Laboratory, Trends in CO2: weekly; 280 ppm preindustrial dry-air reference, citing Etheridge et al. (1996)",
    url: "https://gml.noaa.gov/ccgg/trends/weekly.html",
    checked_on: "2026-10-27",
    usage: "NOAA public-domain guidance, subject to third-party credits; credit NOAA GML, identify modifications, do not imply endorsement; https://www.noaa.gov/office-education/outreach-communication/faq",
};

/// The label is intentionally generic: a stable code, never display text (the
/// game names samples from its own catalog). Source and approximation details
/// are available separately for model inspection and developer documentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleMetadata {
    pub label: &'static str,
    pub source: SampleSource,
    pub simplifications: &'static [&'static str],
}

const SEAWATER_METADATA: SampleMetadata = SampleMetadata {
    label: "sample-a",
    source: SEAWATER_COMPOSITION_SOURCE,
    simplifications: &[
        "Reduced Reference Composition at practical salinity 35, retaining Na/K/Mg/Ca/Cl/sulfate/inorganic carbon only",
        "Sr, Br, borate/boric acid, F and initial OH are omitted; no organic matter, biology or trace contaminants",
        "Chloride is adjusted for charge neutrality after omission; this is a model modification, not a new measurement",
        "Amounts are scaled by solvent-water kg, not solution kg or litres; reduced-sample mass and salinity differ from the full reference",
        "Initial free species are component bookkeeping; pH, density and gas equilibrium are not precomputed",
    ],
};

/// Backend audit of the explicit counter-ion change; amounts are mol in the
/// constructed Vessel. This modifies initial data, never a running experiment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChargeAdjustment {
    pub formula: &'static str,
    pub reference_mol: f64,
    pub adjusted_mol: f64,
    pub delta_mol: f64,
}

/// Safe presentation data. Do not add provenance, a preset ID identifying the
/// material, inventory, true pH, or charge/element totals here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct UnknownSampleView {
    pub label: &'static str,
}

/// Scenario-construction backend data. This deliberately has no Serialize
/// implementation; UI consumers receive only [`UnknownSampleView`].
#[derive(Debug, Clone, PartialEq)]
pub struct UnknownSample {
    vessel: Vessel,
    metadata: SampleMetadata,
    charge_adjustment: ChargeAdjustment,
}

impl UnknownSample {
    pub fn player_view(&self) -> UnknownSampleView {
        UnknownSampleView {
            label: self.metadata.label,
        }
    }

    /// Backend only. A source citation also reveals the identity of the sample.
    pub fn metadata(&self) -> &SampleMetadata {
        &self.metadata
    }

    /// Backend only; never hand this inventory to an unknown-sample UI.
    pub fn vessel(&self) -> &Vessel {
        &self.vessel
    }

    pub fn charge_adjustment(&self) -> ChargeAdjustment {
        self.charge_adjustment
    }

    /// Move the inventory into a Bench. Callers configure bath, gas boundary,
    /// model options and opaque vessel ID as part of their scenario.
    pub fn into_vessel(self) -> Vessel {
        self.vessel
    }
}

/// Build an unknown sample from the reduced standard-seawater composition.
///
/// `solvent_water_kg` is solvent mass, not total solution mass. The caller owns
/// the VesselSpec and subsequent settings; Lab initialization validates the
/// apparatus and capacity. Construction runs no equilibrium, consumes no RNG,
/// and uses [`Vessel::empty`] without assigning fields added by later models.
pub fn standard_seawater_unknown(
    spec: VesselSpec,
    solvent_water_kg: f64,
) -> Result<UnknownSample, LabError> {
    if !solvent_water_kg.is_finite() || solvent_water_kg <= 0.0 {
        return Err(LabError::Invalid(
            "sample solvent-water mass must be finite and positive".into(),
        ));
    }
    let salt_mol = solvent_water_kg
        * (REFERENCE_SALT_KG_PER_KG_SOLUTION / (1.0 - REFERENCE_SALT_KG_PER_KG_SOLUTION))
        / REFERENCE_SALT_MOLAR_KG;
    let water_mol = solvent_water_kg / WATER_MOLAR_KG;
    if !salt_mol.is_finite() || !water_mol.is_finite() {
        return Err(LabError::Invalid("sample amount overflow".into()));
    }

    // Exact reference mole-fraction numerators in units of 1e-7 (Table 15).
    // Cl is last so its adjustment cancels the retained charge in fixed order.
    let solutes = [
        ("Na+", 4_188_071, 1),
        ("Mg^2+", 471_678, 2),
        ("Ca^2+", 91_823, 2),
        ("K+", 91_159, 1),
        ("SO4^2-", 252_152, -2),
        ("HCO3-", 15_340, -1),
        ("CO3^2-", 2_134, -2),
        ("CO2", 86, 0),
    ];
    let mut vessel = Vessel::empty(spec);
    vessel.inventory.push(ChemicalAmount {
        formula: "H2O".into(),
        phase: Phase::Liquid,
        mol: water_mol,
    });
    let mut retained_charge_mol = 0.0;
    for (formula, numerator, charge) in solutes {
        let mol = salt_mol * (f64::from(numerator) * 1e-7);
        if mol <= 0.0 {
            return Err(LabError::Invalid("sample amount underflow".into()));
        }
        vessel.inventory.push(ChemicalAmount {
            formula: formula.into(),
            phase: Phase::Aqueous,
            mol,
        });
        retained_charge_mol += f64::from(charge) * mol;
    }
    let reference_chloride_mol = salt_mol * 0.4874839;
    vessel.inventory.push(ChemicalAmount {
        formula: "Cl-".into(),
        phase: Phase::Aqueous,
        mol: retained_charge_mol,
    });
    Ok(UnknownSample {
        vessel,
        metadata: SEAWATER_METADATA,
        charge_adjustment: ChargeAdjustment {
            formula: "Cl-",
            reference_mol: reference_chloride_mol,
            adjusted_mol: retained_charge_mol,
            delta_mol: retained_charge_mol - reference_chloride_mol,
        },
    })
}

#[cfg(test)]
mod tests {
    use chemifacta_core::{element::ElementTable, formula::Formula};

    use super::*;

    #[test]
    fn reference_basis_and_explicit_charge_adjustment() {
        let sample = standard_seawater_unknown(VesselSpec::beaker(0.002), 1.0).unwrap();
        let amount = |formula: &str| {
            sample
                .vessel()
                .inventory
                .iter()
                .find(|entry| entry.formula == formula)
                .unwrap()
                .mol
        };
        // Independently rounded conversion of the cited reference composition.
        assert!((amount("Na+") - 0.486_059_70).abs() < 1e-8);
        assert!((amount("Mg^2+") - 0.054_742_07).abs() < 1e-8);
        assert!((amount("H2O") * WATER_MOLAR_KG - 1.0).abs() < 1e-14);
        let adjustment = sample.charge_adjustment();
        assert_eq!(adjustment.formula, "Cl-");
        assert_eq!(adjustment.adjusted_mol, amount("Cl-"));
        assert!(adjustment.delta_mol > 0.0);
        // Omitted negative charge minus omitted Sr: 7520+900+610+71-1620.
        let salt_mol = 0.03516504 / 0.96483496 / 0.0314038218;
        assert!((adjustment.delta_mol - salt_mol * 7481e-7).abs() < 2e-16);

        let elements = ElementTable::builtin().unwrap();
        let net_charge: f64 = sample
            .vessel()
            .inventory
            .iter()
            .map(|entry| {
                let formula = Formula::parse(&entry.formula, &elements).unwrap();
                f64::from(formula.charge_number()) * entry.mol
            })
            .sum();
        assert!(net_charge.abs() < 1e-15);
        assert_eq!(sample.vessel().equilibrium_ph, None);
        assert_eq!(sample.vessel().bath_k, None);
        assert!(!sample.vessel().mixed);
    }

    #[test]
    fn scaling_and_repetition_preserve_inventory() {
        let spec = VesselSpec::beaker(0.002);
        let original = standard_seawater_unknown(spec.clone(), 1.0).unwrap();
        let repeated = standard_seawater_unknown(spec.clone(), 1.0).unwrap();
        assert_eq!(original, repeated);
        let half = standard_seawater_unknown(spec, 0.5).unwrap();
        for (whole, part) in original
            .vessel()
            .inventory
            .iter()
            .zip(&half.vessel().inventory)
        {
            assert_eq!(whole.formula, part.formula);
            assert_eq!(whole.phase, part.phase);
            assert_eq!(whole.mol * 0.5, part.mol);
        }
        assert_eq!(original.metadata().source, SEAWATER_COMPOSITION_SOURCE);
        assert!(!original.metadata().simplifications.is_empty());
    }

    #[test]
    fn unknown_player_view_contains_only_generic_label() {
        let sample = standard_seawater_unknown(VesselSpec::beaker(0.00025), 0.1).unwrap();
        let view = serde_json::to_value(sample.player_view()).unwrap();
        assert_eq!(view, serde_json::json!({ "label": "sample-a" }));
    }

    #[test]
    fn invalid_unrepresentable_water_amounts_are_rejected() {
        for mass in [
            0.0,
            -1.0,
            f64::NAN,
            f64::INFINITY,
            f64::MAX,
            f64::from_bits(1),
        ] {
            assert!(standard_seawater_unknown(VesselSpec::beaker(0.002), mass).is_err());
        }
    }

    #[test]
    fn co2_candidate_uses_dry_air_reference() {
        assert!((PREINDUSTRIAL_CO2_PARTIAL_PRESSURE_PA - 28.371).abs() < 1e-12);
        assert_eq!(PREINDUSTRIAL_CO2_SOURCE.checked_on, "2026-10-27");
    }
}
