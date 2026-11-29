//! What is seen on the rubber bench: codes the screen words. They say
//! nothing of the make-up that cannot be seen.

use super::{
    ACID_SPECIES, EBONITE_RECORD, EXTRACT_RECORD, LATEX_RECORD, MIX_RECORD, RAW_RECORD,
    SERUM_RECORD, SOFT_RECORD, SULPHUR_SPECIES,
};
use crate::organic::OrganicLot;

/// The code of a lot on the bench.
pub fn observe(lot: &OrganicLot) -> &'static str {
    match lot.material.as_str() {
        LATEX_RECORD => "latex",
        SERUM_RECORD => "serum",
        RAW_RECORD => "raw_rubber",
        MIX_RECORD => "sulphur_mix",
        SOFT_RECORD => "soft_rubber",
        EBONITE_RECORD => "ebonite",
        EXTRACT_RECORD => "acetone_extract",
        ACID_SPECIES => "acetic_acid",
        SULPHUR_SPECIES => "sulphur",
        _ => "unknown",
    }
}
