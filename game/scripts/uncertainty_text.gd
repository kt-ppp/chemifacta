extends RefCounted
## The decimals of a standard uncertainty (UI1): the first significant digit
## always shows, in 2 to 4 decimals, so a small ± never rounds to 0. The value
## beside it keeps its own decimals. The Rust twin is `translation.rs`
## `uncertainty_decimals` / `uncertainty_number`.

const MIN_DECIMALS := 2
const MAX_DECIMALS := 4


## Decimals that show the first significant digit of `uncertainty` (2..4).
static func decimals(uncertainty: float) -> int:
	if is_nan(uncertainty) or is_inf(uncertainty) or uncertainty <= 0.0:
		return MIN_DECIMALS
	return clampi(-int(floor(log(uncertainty) / log(10.0) + 1e-9)), MIN_DECIMALS, MAX_DECIMALS)


## `uncertainty` as text. `at_least` keeps a screen's existing minimum
## decimals (never more than 4).
static func number(uncertainty: float, at_least: int = MIN_DECIMALS) -> String:
	return "%.*f" % [mini(maxi(decimals(uncertainty), at_least), MAX_DECIMALS), uncertainty]
