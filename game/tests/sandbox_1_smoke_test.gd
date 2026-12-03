extends "res://tests/sandbox_smoke_test.gd"
## TEST1: first third of the sandbox suite (common start through fat1c).

const SUITE_PARTS := ["research_work", "metallurgy", "ceramics", "fertilizer", "fat1c"]
const COUNTS_COMMON_START := true


func suite_parts() -> PackedStringArray:
	return PackedStringArray(SUITE_PARTS)


func counts_common_start() -> bool:
	return COUNTS_COMMON_START


func pass_marker() -> String:
	return "S SANDBOX 1 PASS"
