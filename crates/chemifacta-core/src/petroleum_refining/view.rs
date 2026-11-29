//! What the eye sees: observation codes of petroleum lots and bench rock.
//! The screen words them; they say nothing that cannot be seen or smelt.

use super::{Class, Cut, PetroleumLot, distill, retort, stock, treat};

/// Codes for a lot on the bench.
pub fn observe(lot: &PetroleumLot) -> Vec<&'static str> {
    if lot.parts.is_empty() {
        return vec![match lot.record.as_str() {
            stock::SODA_RECORD => "soda",
            stock::WATER_RECORD => "water",
            retort::LIQUOR_RECORD => "ammonia_liquor",
            treat::SPENT_SODA_RECORD => "spent_soda",
            _ => "acid",
        }];
    }
    if lot.record == treat::SLUDGE_RECORD {
        return vec!["acid_tar"];
    }
    let has_wax = lot.class_kg(Class::Wax) > 0.0;
    let with_wax = |code| {
        if has_wax {
            vec![code, "wax_on_cooling"]
        } else {
            vec![code]
        }
    };
    // Oil still holding its gas has not been through a still.
    if lot.parts.iter().any(|p| p.cut == Cut::Gas) && lot.record != distill::LOSS_RECORD {
        let crude = lot.parts.iter().all(|p| p.origin.is_crude());
        return with_wax(if crude {
            "crude_dark"
        } else {
            "retort_oil_green"
        });
    }
    match lot.record.as_str() {
        treat::SCALE_RECORD => return vec!["wax_scale"],
        treat::PRESSED_RECORD => return vec!["pressed_oil"],
        _ => {}
    }
    let only = |cuts: &[Cut]| lot.parts.iter().all(|p| cuts.contains(&p.cut));
    if only(&[Cut::Naphtha]) {
        vec!["light_clear_liquid"]
    } else if only(&[Cut::Naphtha, Cut::Kerosene]) {
        vec![if lot.class_kg(Class::Tar) > 0.0 {
            "burning_oil_discoloured"
        } else if lot.chemical_kg("H2SO4") > 0.0 {
            "burning_oil_sour"
        } else {
            "burning_oil_clear_pale"
        }]
    } else if only(&[Cut::Middle, Cut::Heavy]) {
        with_wax("heavy_oil")
    } else if only(&[Cut::Coke]) {
        vec!["still_coke"]
    } else if lot.parts.iter().all(|p| p.cut.is_distillable()) {
        with_wax("mixed_distillate")
    } else {
        vec!["black_residue"]
    }
}

/// Codes for rock, fresh or spent.
pub fn observe_rock(material: &str) -> Vec<&'static str> {
    vec![match material {
        retort::OIL_SHALE_RECORD => "oil_shale",
        retort::CANNEL_RECORD => "cannel_coal",
        _ => "spent_shale",
    }]
}
