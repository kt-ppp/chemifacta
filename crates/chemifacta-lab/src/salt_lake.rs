//! M6 scenario construction. Backend only; show opaque vessel labels in UI.
//! Unknown sample provenance and omissions are those of samples::standard_seawater_unknown.
use crate::*;

fn equilibrium_settings() -> EquilibriumSettings {
    EquilibriumSettings {
        enabled_solids: [
            "halite",
            "sylvite",
            "gypsum",
            "anhydrite",
            "epsomite",
            "carnallite",
            "mirabilite",
            "thenardite",
            "calcite",
        ]
        .map(str::to_owned)
        .to_vec(),
        ..Default::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reagent {
    BariumChloride,
    SodiumCarbonate,
    SodiumHydroxide,
    SilverNitrate,
    SaturatedBrine,
    Water,
}

/// Finite stock, at 25 C. Concentrations are scenario choices in mol/kg solvent,
/// not measured molarity. Saturated brine is the liquid equilibrated with excess
/// halite using the same Auto/Pitzer model and phase candidates as laboratory().
/// This describes initial stock preparation, not a material source during play.
pub fn reagent(reagent: Reagent, water_kg: f64) -> Result<Vessel, LabError> {
    if !water_kg.is_finite() || water_kg <= 0.0 {
        return Err(LabError::Invalid(
            "positive finite stock water mass required".into(),
        ));
    }
    let (concentration, species): (f64, &[(&str, f64)]) = match reagent {
        Reagent::BariumChloride => (0.1, &[("Ba^2+", 1.0), ("Cl-", 2.0)]),
        Reagent::SodiumCarbonate => (0.5, &[("Na+", 2.0), ("CO3^2-", 1.0)]),
        Reagent::SodiumHydroxide => (1.0, &[("Na+", 1.0), ("OH-", 1.0)]),
        Reagent::SilverNitrate => (0.1, &[("Ag+", 1.0), ("NO3-", 1.0)]),
        // Excess halite is removed after equilibrium during stock preparation.
        Reagent::SaturatedBrine => (8.0, &[("NaCl", 1.0)]),
        Reagent::Water => (0.0, &[]),
    };
    let mut v = Vessel::empty(VesselSpec::beaker(0.005));
    v.spec.kind = VesselKind::ReagentBottle;
    v.bath_k = Some(298.15);
    v.inventory.push(ChemicalAmount {
        formula: "H2O".into(),
        phase: Phase::Liquid,
        mol: water_kg / 0.018015,
    });
    v.inventory
        .extend(species.iter().map(|(f, n)| ChemicalAmount {
            formula: (*f).into(),
            phase: if reagent == Reagent::SaturatedBrine {
                Phase::Solid
            } else {
                Phase::Aqueous
            },
            mol: n * concentration * water_kg,
        }));
    if v.inventory.iter().any(|a| !a.mol.is_finite()) {
        return Err(LabError::Invalid("stock amount overflow".into()));
    }
    if reagent == Reagent::SaturatedBrine {
        let chemistry = chemistry::Chemistry::builtin()?;
        let (_, solution) =
            brine_adapter::evaluate(&chemistry, "saturated-brine", &v, &equilibrium_settings())?;
        let prepared = chemistry::from_mixture(&solution.map_err(LabError::Chemistry)?.inventory);
        if !prepared
            .iter()
            .any(|a| a.phase == Phase::Solid && a.mol > 0.0)
        {
            return Err(LabError::Chemistry(
                "saturated stock preparation requires excess halite".into(),
            ));
        }
        // Bottle the clear mother liquor, with the solver's water/speciation.
        // No empirical saturation value is imposed on a different model.
        v.inventory = prepared
            .into_iter()
            .filter(|a| a.phase != Phase::Solid)
            .collect();
    }
    Ok(v)
}

/// Source-backed reduced seawater, not a claim to measured alien-lake chemistry.
/// All stock/sample inventories are backend data; use player_view for results.
pub fn bench() -> Result<Bench, LabError> {
    let mut b = Bench::default();
    let mut sample =
        samples::standard_seawater_unknown(VesselSpec::beaker(0.005), 1.0)?.into_vessel();
    sample.bath_k = Some(298.15);
    b.vessels.insert("unknown-a".into(), sample);
    for id in ["beaker", "filtrate", "waste", "test-a", "test-b", "test-c"] {
        let mut v = Vessel::empty(VesselSpec::beaker(0.005));
        v.bath_k = Some(298.15);
        b.vessels.insert(id.into(), v);
    }
    for id in ["paper", "gypsum-paper"] {
        let mut v = Vessel::empty(VesselSpec::beaker(0.005));
        v.spec.kind = VesselKind::FilterPaper;
        v.spec.material = Material::Paper;
        v.bath_k = Some(298.15);
        b.vessels.insert(id.into(), v);
    }
    for (id, kind, kg) in [
        ("barium-chloride", Reagent::BariumChloride, 0.1),
        ("sodium-carbonate", Reagent::SodiumCarbonate, 0.1),
        ("sodium-hydroxide", Reagent::SodiumHydroxide, 0.1),
        ("silver-nitrate", Reagent::SilverNitrate, 0.1),
        ("saturated-brine", Reagent::SaturatedBrine, 0.1),
        ("water", Reagent::Water, 2.0),
    ] {
        b.vessels.insert(id.into(), reagent(kind, kg)?);
    }
    b.instruments.insert(
        "balance".into(),
        Instrument {
            kind: InstrumentKind::Balance,
            resolution: 0.00001,
            random_half_width: 0.00001,
            systematic_bias: 0.0,
            calibration: Calibration::Calibrated,
            uncalibrated_bias: 0.0,
        },
    );
    b.heaters.insert(
        "heater".into(),
        Heater {
            maximum_power_w: 1000.0,
            vessel: None,
            power_w: 0.0,
            evaporation_fraction: 0.0,
        },
    );
    Ok(b)
}

/// Ready-to-use M6 lab, with recorded internal phase configuration. No reactions
/// are unlocked: model candidates apply to all vessels regardless of progress.
pub fn laboratory(seed: u64) -> Result<Lab, LabError> {
    let mut lab = Lab::new_brine(bench()?, seed)?;
    let ids: Vec<_> = lab.state().vessels.keys().cloned().collect();
    for vessel in ids {
        lab.execute(Operation::ConfigureEquilibrium {
            vessel,
            settings: equilibrium_settings(),
        })?;
    }
    Ok(lab)
}
