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


## TXT4/TXT5: a reading whose size does not reach twice its standard
## uncertainty is not shown as a number (it can come out negative); the screen
## says it was not detected. Display only: the notebook keeps the value.
static func is_below(value: float, uncertainty: float) -> bool:
	return uncertainty > 0.0 and absf(value) < 2.0 * uncertainty


## Twice the uncertainty as a limit (「0.0034」, large ones without decimals).
static func limit_number(uncertainty: float) -> String:
	var limit := 2.0 * uncertainty
	if limit >= 100.0: return "%.0f" % limit
	# Two significant digits (0.0034, 5.5, 12).
	var places := clampi(1 - int(floor(log(limit) / log(10.0) + 1e-9)), 0, 6)
	return "%.*f" % [places, limit]


## 「検出されず（<limit with its unit> 未満）」.
static func not_detected(uncertainty: float, unit: String = "") -> String:
	var limit := limit_number(uncertainty)
	if not unit.is_empty(): limit += " " + unit
	return str(TranslationServer.translate("uncertainty_text.not_detected")) % limit
