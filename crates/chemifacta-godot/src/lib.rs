//! Thin Godot adapter. Parsing, element data and all chemistry stay in core.

use chemifacta_core::{
    element::{Element, ElementTable, WeightClassification},
    formula::Formula,
};
use godot::prelude::*;

mod adv_session;
mod aluminium_session;
mod background;
mod blank_view;
mod cellulose_lab_session;
mod ceramics_porcelain;
mod ceramics_session;
mod challenge_session;
mod chlor_alkali_session;
mod dyeing_session;
mod economy_session;
mod elec_session;
mod ferm_lab_session;
mod fertilizer_session;
mod glass_session;
mod high_pressure_session;
mod industry_session;
mod lab_session;
mod lime_session;
mod metallurgy_session;
mod nitric_session;
mod notebook_session;
mod nuclear_session;
mod organic_session;
mod petroleum_lab_session;
mod pharma_food_session;
mod planet_view;
mod pot_materials_session;
mod preheater_session;
mod process_session;
mod recovery_session;
mod regional_view;
mod resin_lab_session;
mod rubber_lab_session;
mod scenario;
mod soap_session;
mod sulfuric_session;
mod translation;
mod tutorial_data;
mod water_bench_session;
mod world_session;

struct ChemifactaExtension;

// SAFETY: registration uses godot-rust's generated entry point and lifecycle.
#[gdextension]
unsafe impl ExtensionLibrary for ChemifactaExtension {
    /// UI3: a calculation whose screen closed before it finished must end
    /// before the cdylib is unloaded (`background`).
    fn on_stage_deinit(stage: InitStage) {
        if stage == InitStage::Scene {
            background::join_abandoned();
        }
    }
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
struct ChemCore {
    elements: Result<ElementTable, String>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for ChemCore {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            elements: ElementTable::builtin().map_err(|error| error.to_string()),
            base,
        }
    }
}

#[godot_api]
impl ChemCore {
    /// Positions are zero-based, relative to the original, untrimmed input.
    /// A valid composition with undefined weights is ok; its mass is null.
    #[func]
    fn parse_formula(&self, input: GString) -> VarDictionary {
        let original = input.to_string();
        let trimmed = original.trim();
        let mut result = VarDictionary::new();
        result.set("ok", false);
        result.set("input", &input);
        result.set("formula", trimmed);
        let elements = match &self.elements {
            Ok(elements) => elements,
            Err(message) => {
                result.set("error", &error_dict("element_data", message, None, None));
                return result;
            }
        };
        let formula = match Formula::parse(&original, elements) {
            Ok(formula) => formula,
            Err(error) => {
                let leading_bytes = original.len() - original.trim_start().len();
                let byte = (leading_bytes + error.position).min(original.len());
                // A core offset can point past an error token; count complete UTF-8
                // characters without slicing at a potentially invalid boundary.
                let character = original
                    .char_indices()
                    .take_while(|(i, _)| *i < byte)
                    .count();
                result.set(
                    "error",
                    &error_dict("formula", &error.message, Some(byte), Some(character)),
                );
                return result;
            }
        };
        let mut composition = VarDictionary::new();
        for (symbol, count) in formula.composition() {
            composition.set(symbol.as_str(), i64::from(*count));
        }
        result.set("ok", true);
        result.set("composition", &composition);
        result.set("charge", formula.charge_number());
        result.set("molar_mass_unit", "g/mol");
        match formula.molar_mass(elements) {
            Ok(mass) => {
                result.set("molar_mass_g_mol", mass.0 * 1000.0);
                result.set("molar_mass_error", &Variant::nil());
            }
            Err(error) => {
                result.set("molar_mass_g_mol", &Variant::nil());
                result.set("molar_mass_error", error.to_string());
            }
        }
        result.set("source", elements.source.as_str());
        result
    }

    #[func]
    fn list_elements(&self) -> VarDictionary {
        let mut result = VarDictionary::new();
        let elements = match &self.elements {
            Ok(elements) => elements,
            Err(message) => {
                result.set("ok", false);
                result.set("error", &error_dict("element_data", message, None, None));
                return result;
            }
        };
        let mut sorted: Vec<_> = elements.iter().collect();
        sorted.sort_by_key(|element| element.atomic_number);
        let mut rows = Array::<VarDictionary>::new();
        for element in sorted {
            rows.push(&element_dict(element));
        }
        result.set("ok", true);
        result.set("elements", &rows);
        result.set("dataset", elements.dataset.as_str());
        result.set("source", elements.source.as_str());
        result.set("accessed", elements.accessed.as_str());
        result.set("license_note", elements.license_note.as_str());
        result
    }
}

fn element_dict(element: &Element) -> VarDictionary {
    let mut row = VarDictionary::new();
    row.set("atomic_number", i64::from(element.atomic_number));
    row.set("symbol", element.symbol.as_str());
    row.set("name", element.name.as_str());
    row.set("atomic_weight", &nullable(element.atomic_weight));
    row.set("uncertainty", &nullable(element.uncertainty));
    row.set(
        "classification",
        match element.classification {
            WeightClassification::Measured => "measured",
            WeightClassification::Conventional => "conventional",
            WeightClassification::Undefined => "undefined",
        },
    );
    row.set("source", element.source.as_str());
    row.set("notes", &nullable(element.notes.as_deref()));
    row
}

fn error_dict(
    kind: &str,
    message: &str,
    byte: Option<usize>,
    character: Option<usize>,
) -> VarDictionary {
    let mut error = VarDictionary::new();
    error.set("kind", kind);
    error.set("message", message);
    error.set("position_byte", &nullable(byte.map(|value| value as i64)));
    error.set(
        "position_char",
        &nullable(character.map(|value| value as i64)),
    );
    error
}

fn nullable<T: ToGodot>(value: Option<T>) -> Variant {
    value.map_or_else(Variant::nil, |value| value.to_variant())
}
