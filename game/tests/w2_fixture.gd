extends RefCounted
## W2 test helpers: a running region-1 factory and the shared clock. Every
## step uses the player's operations (surveys, construction, daily update).
const Fixture = preload("res://tests/m14_fixture.gd")


## Survey the shore sources and build a quarter-size ammonia-process pilot
## factory on the region-1 lake shore (same path as the M14 test).
static func factory(sandbox: Node, region: Node) -> Dictionary:
	var study := Fixture.comparison(region)
	if not study.get("ok", false): return study
	var id := Fixture.shore_candidate(study)
	if id < 0: return {"ok": false, "error": {"message": "no shore candidate"}}
	var surveyed := Fixture.survey_sources(sandbox, region, study)
	if not surveyed.get("ok", false): return surveyed
	return sandbox.build_factory(id, "solvay", 0.995, 0.25)


## Advance the shared clock until the economy day is `day`.
static func advance_until(sandbox: Node, day: int) -> bool:
	while int(sandbox.state().day) < day:
		if not sandbox.advance_days(1).get("ok", false):
			return false
		if int(sandbox.state().day) % 10 == 0:
			print("W2: day ", sandbox.state().day)
	return true


static func region(planet: Dictionary, number: int) -> Dictionary:
	for item: Dictionary in planet.get("regions", []):
		if int(item.region) == number:
			return item
	return {}


static func source(item: Dictionary, cargo: String) -> Dictionary:
	for row: Dictionary in item.get("sources", []):
		if row.cargo == cargo:
			return row
	return {}


static func warehouse_kg(item: Dictionary, cargo: String) -> float:
	for row: Dictionary in item.get("warehouse", []):
		if row.cargo == cargo:
			return float(row.kg)
	return 0.0


## Ledger entries booked to a planet region, newest last.
static func region_entries(state: Dictionary, category: String) -> Array:
	return state.get("ledger", []).filter(func(e): return e.get("category") == category and e.get("region") is Dictionary)


## The planet view without the screen's notices (not saved by design).
static func comparable(planet: Dictionary) -> String:
	var copy := planet.duplicate(true)
	copy.erase("notices")
	return JSON.stringify(copy)
