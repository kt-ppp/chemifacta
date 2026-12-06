//! ELEC3d.1: the game's currency in silver and the parity price of silver bullion
//! (data/economy/precious-metals.toml). A kilogram of silver is worth `1000 / grams_per_coin` coins.
//! The copper trade reads it for the silver of anode slime and blister; MET3b-2's sale of silver to
//! the mint will read the same value.
use serde::Deserialize;

use crate::{EconomyError, require};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Currency {
    silver_grams_per_coin: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema_version: u32,
    currency: Currency,
    /// MET3b-2: the mint's terms, read by `silver_trade`.
    #[allow(dead_code)]
    mint: toml::Value,
}

/// Coins ("銀") one kilogram of fine silver is worth at the currency's parity.
pub fn silver_parity_per_kg() -> Result<f64, EconomyError> {
    let f: File = toml::from_str(include_str!("../../../data/economy/precious-metals.toml"))
        .map_err(|e| EconomyError::Invalid(e.to_string()))?;
    require(f.schema_version == 1, "precious metals schema")?;
    let g = f.currency.silver_grams_per_coin;
    require(
        g.is_finite() && (0.01..=100.0).contains(&g),
        "invalid silver content of the coin",
    )?;
    Ok(1000.0 / g)
}
