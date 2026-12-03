extends "res://tests/sandbox_smoke_test.gd"
## TEST1: final third of the sandbox suite (dyeing, hp, rubber, ui4, ui3).

const SUITE_PARTS := ["dyeing", "hp", "rubber", "ui4", "ui3"]
const COUNTS_COMMON_START := false


func suite_parts() -> PackedStringArray:
	return PackedStringArray(SUITE_PARTS)


func counts_common_start() -> bool:
	return COUNTS_COMMON_START


func pass_marker() -> String:
	return "S SANDBOX 3 PASS"
