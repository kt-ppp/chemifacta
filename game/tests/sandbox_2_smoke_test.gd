extends "res://tests/sandbox_smoke_test.gd"
## TEST1: second third of the sandbox suite (elec, salt, organic, note2).

const SUITE_PARTS := ["elec", "salt", "organic", "note2"]
const COUNTS_COMMON_START := false


func suite_parts() -> PackedStringArray:
	return PackedStringArray(SUITE_PARTS)


func counts_common_start() -> bool:
	return COUNTS_COMMON_START


func pass_marker() -> String:
	return "S SANDBOX 2 PASS"
