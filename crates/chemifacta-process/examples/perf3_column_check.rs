//! PERF3b: the physical ammonia still's flowsheet results at full precision
//! and the time of one solve, to compare numerical methods (docs/perf/PERF3b.md).
//! Run: `cargo run -p chemifacta-process --release --example perf3_column_check`.
use chemifacta_core::ammonia_recovery::{AbsorberConditions, ContactorDesign, RecoveryConditions};
use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};
fn r2() -> RecoveryConditions {
    let packed = Some(ContactorDesign::Packed { height_m: 4.0 });
    RecoveryConditions {
        contactor: packed,
        lime_stoichiometric_ratio: 1.1,
        temperature_k: 373.15,
        stages: 0,
        stage_efficiency: 0.65,
        steam_ratio_kg_per_kg_water: 0.3,
        contact_time_s: 1800.0,
        absorber: AbsorberConditions {
            contactor: packed,
            temperature_k: 298.15,
            stages: 0,
            stage_efficiency: 0.9,
            water_ratio_kg_per_kg_feed_water: 1.0,
        },
        ..RecoveryConditions::default()
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let model = ProcessModel::soda()?;
    let cases = [
        ("r1", RecoveryConditions::default()),
        (
            "r1:p4",
            RecoveryConditions {
                preheater_stages: 4,
                ..RecoveryConditions::default()
            },
        ),
        ("improved", RecoveryConditions::improved()),
        (
            "improved:p4",
            RecoveryConditions {
                preheater_stages: 4,
                ..RecoveryConditions::improved()
            },
        ),
        ("r2", r2()),
        (
            "r3d (r2:p5)",
            RecoveryConditions {
                preheater_stages: 5,
                ..r2()
            },
        ),
    ];
    for (name, conditions) in cases {
        let settings = SodaSettings {
            ammonia_recovery_conditions: Some(conditions),
            ..SodaSettings::default()
        };
        let started = std::time::Instant::now();
        let (_, _, k) = settings.solve(&model, SodaRoute::Solvay)?;
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        let r = &k.raw_materials_kg_per_t;
        println!(
            "PERF3_COLUMN {name}: ms={ms:.1} recovery={:?} stripping={:?} product_kg_s={:?} CaCO3={:?} NH3_makeup={:?} fuel_gj={:?} external_gj={:?} cooling_gj={:?}",
            k.ammonia_recovery_fraction,
            k.ammonia_stripping_recovery_fraction,
            k.product_kg_s,
            r.get("CaCO3"),
            r.get("NH3-makeup"),
            k.fuel_energy_gj_per_t,
            k.external_heating_gj_per_t,
            k.cooling_and_rejected_heat_gj_per_t,
        );
    }
    Ok(())
}
