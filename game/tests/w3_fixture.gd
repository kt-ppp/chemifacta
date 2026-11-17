extends RefCounted
## W3 test helpers: open regions 2 and 3, survey the port's sources from the
## regional screens and build a factory there. Every step is a player
## operation; source positions come from the explicit fully surveyed demo
## comparison of the region's own map (test only, as in the M14 fixture).
const W2 = preload("res://tests/w2_fixture.gd")


## Survey parties to regions 2 and 3 (optionally dispatching additional
## regions on day 1 so later phases need not wait), then wait for 2 and 3.
static func survey_parties(sandbox: Node, also_send: Array = []) -> bool:
	for number in [2, 3]:
		if not sandbox.send_expedition(number).get("ok", false):
			return false
	for number: int in also_send:
		if not sandbox.send_expedition(number).get("ok", false):
			return false
	var latest := 0
	for number in [2, 3]:
		latest = maxi(latest, int(W2.region(sandbox.planet_state(), number).expedition.arrival_day))
	return W2.advance_until(sandbox, latest)


## Wait for any pending expeditions in `numbers` and confirm reports arrived.
static func finish_expeditions(sandbox: Node, numbers: Array) -> bool:
	var planet: Dictionary = sandbox.planet_state()
	var latest := int(sandbox.state().day)
	for number: int in numbers:
		var item: Dictionary = W2.region(planet, number)
		var expedition: Variant = item.get("expedition")
		if expedition is Dictionary and expedition.has("arrival_day"):
			latest = maxi(latest, int(expedition.arrival_day))
	if not W2.advance_until(sandbox, latest):
		return false
	planet = sandbox.planet_state()
	for number: int in numbers:
		if str(W2.region(planet, number).get("stage", "")) not in ["surveyed", "established"]:
			return false
	return true


## Positions of the sources a fully surveyed comparison of the shown region
## would use (the sea or lake, and deposits). Test only.
static func source_positions(region: Node) -> Array:
	var industry: RefCounted = ClassDB.instantiate("IndustrySession")
	var opened: Dictionary = industry.call("start_comparison_surveyed", region.view_session())
	if not opened.get("ok", false):
		return []
	var study: Dictionary = industry.evaluate({"route": "solvay", "recovery_after": 0.995})
	var seen: Dictionary = {}
	var result: Array = []
	for source: Dictionary in study.get("map", {}).get("supplies", []):
		if source.get("source_kind") not in ["surveyed_deposit", "surveyed_lake"]: continue
		var at := Vector2(float(source.x_m), float(source.z_m))
		# Water is sampled in the water body itself, not at the road terminal.
		if source.get("source_kind") == "surveyed_lake" and not study.map.lakes.is_empty():
			at = Vector2(float(study.map.lakes[0].x_m), float(study.map.lakes[0].z_m))
		if seen.has(at): continue
		seen[at] = true
		result.append({"material": str(source.get("material", "")), "at": at})
	# The salt source of a plant is the region's water body (the sea in the
	# port); sample it even when the demo listing shows only deposits.
	if not study.get("map", {}).get("lakes", []).is_empty():
		var lake := Vector2(float(study.map.lakes[0].x_m), float(study.map.lakes[0].z_m))
		if not seen.has(lake):
			result.append({"material": "water_body", "at": lake})
	return result


## The shown region's soda ash in its warehouse (kg).
static func warehouse_kg(sandbox: Node, number: int = -1) -> float:
	for lot: Dictionary in sandbox.regional_state(number).get("warehouse", []):
		if lot.get("component") == "Na2CO3":
			return float(lot.get("mass_kg", 0))
	return 0.0


static func market(state: Dictionary, component: String) -> Dictionary:
	for item: Dictionary in state.get("market", []):
		if item.component == component:
			return item
	return {}


static func merchant(state: Dictionary) -> Dictionary:
	for item: Dictionary in state.get("exports", []):
		if item.component == "Na2CO3":
			return item
	return {}


## The first open order of a region's city for a component.
static func city_order(state: Dictionary, number: int, component: String) -> Dictionary:
	for order: Dictionary in state.get("orders", []):
		if int(order.get("region", 1)) == number and order.component == component and order.state in ["offered", "accepted"]:
			return order
	return {}


## Comparison candidate of an ammonia-process plant closest to the city.
static func city_candidate(result: Dictionary, city: Vector2) -> int:
	var best := INF
	var id := -1
	for candidate: Dictionary in result.get("after", {}).get("candidates", []):
		# A site where the ammonia process stands: its route, or (CH1c-2: the
		# actual screen shows costs) the cheaper known route with the ammonia
		# process unestimated beside it (「？」).
		if candidate.has("route") and candidate.route != "solvay" and not "solvay" in candidate.get("unestimated_routes", []): continue
		var gap := city.distance_to(Vector2(float(candidate.x_m), float(candidate.z_m)))
		if gap < best:
			best = gap
			id = int(candidate.id)
	return id
