extends RefCounted
## Test-only surveyed comparison coordinates. No truth/save inventory is read.
const Salt = preload("res://tests/challenge_fixture.gd")

static func finish_salt_order(sandbox: Node) -> Dictionary:
	var accepted: Dictionary = sandbox.accept_order("salt")
	if not accepted.get("ok", false): return accepted
	for operation: Dictionary in Salt.sandbox_operations():
		var performed: Dictionary = sandbox.perform_lab(operation)
		if not performed.get("ok", false): return performed
	return sandbox.submit_order("salt", "test-c")

static func arrears_session() -> RefCounted:
	# Independent real economy, with a funded equipment purchase and daily debt.
	# It never owns or advances the player's world or factories.
	var economy: RefCounted = ClassDB.instantiate("EconomySession")
	if not economy.start(123).get("ok", false): return null
	if not economy.call("borrow_loan", "large").get("ok", false): return null
	# Purchase actual equipment quoted in BAL2 silver, leaving less than one
	# daily installment. No fabricated ledger or serialized balance is used.
	var funds := int(economy.get_state().funds)
	var low := 0.001
	var high := 100.0
	for attempt in range(48):
		var middle := (low + high) / 2.0
		var quote: Dictionary = economy.call("quote_equipment_change", "[]", JSON.stringify([[middle, middle]]))
		if not quote.get("ok", false): return null
		if int(quote.amount) <= funds: low = middle
		else: high = middle
	if not economy.charge_equipment_change("[]", JSON.stringify([[low, low]])).get("ok", false): return null
	for day in range(10):
		if int(economy.get_state().get("arrears_total", 0)) > 0: return economy
		if not economy.advance_day(null, 0).get("ok", false): return null
	return null

static func order(state: Dictionary, id: String) -> Dictionary:
	for item: Dictionary in state.get("orders", []):
		if item.id == id: return item
	return {}

static func loan_quote(state: Dictionary, kind: String) -> Dictionary:
	for item: Dictionary in state.get("loan_quotes", []):
		if item.kind == kind: return item
	return {}


static func comparison(region: Node) -> Dictionary:
	var industry: RefCounted = ClassDB.instantiate("IndustrySession")
	var opened: Dictionary = industry.call("start_comparison", region.session)
	if not opened.get("ok", false): return opened
	return industry.evaluate({"route":"solvay", "recovery_after":0.995})

static func shore_candidate(study: Dictionary) -> int:
	var lake: Dictionary = study.map.lakes[0]
	var shore := Vector2(float(lake.x_m), float(lake.z_m))
	var nearest := INF
	var id := -1
	for candidate: Dictionary in study.after.candidates:
		var gap := shore.distance_to(Vector2(float(candidate.x_m), float(candidate.z_m)))
		if candidate.get("route") == "solvay" and gap < nearest:
			nearest = gap
			id = int(candidate.id)
	return id

static func survey_sources(sandbox: Node, region: Node, study: Dictionary) -> Dictionary:
	var seen: Dictionary = {}
	for source: Dictionary in study.map.supplies:
		if source.get("source_kind") not in ["surveyed_deposit", "surveyed_lake"]: continue
		var at := Vector2(float(source.x_m), float(source.z_m))
		# The brine freight terminal is on dry shore. Take the sample from the
		# publicly visible lake itself, not the road endpoint.
		if source.get("source_kind") == "surveyed_lake":
			var lake: Dictionary = study.map.lakes[0]
			at = Vector2(float(lake.x_m), float(lake.z_m))
		if seen.has(at): continue
		seen[at] = true
		print("M14 survey: ", source.material, " at ", at)
		var surveyed: Dictionary = region.survey(at)
		if not surveyed.get("ok", false): return surveyed
	return sandbox.advance_days(2)

static func warehouse_mass(sandbox: Node, component: String = "Na2CO3") -> float:
	for lot: Dictionary in sandbox.regional_state().get("warehouse", []):
		if lot.get("component") == component: return float(lot.get("mass_kg", 0))
	return 0.0

static func chlorides(sandbox: Node) -> Dictionary:
	return chlorides_in_view(sandbox.environment_view("water"))

static func chlorides_in_view(dto: Dictionary) -> Dictionary:
	var values: Dictionary = {}
	for point: Dictionary in dto.get("points", []):
		if point.get("chloride_mg_l") != null: values[str(point.id)] = float(point.chloride_mg_l)
	return values

static func chloride_rose(before: Dictionary, after: Dictionary) -> bool:
	for id: String in before:
		if after.has(id) and float(after[id]) > float(before[id]) + 0.000001: return true
	return false
