extends RefCounted
## Reproducible test case; never shown as an in-game recipe or hint.

static func execute(lab: RefCounted, operation: Dictionary) -> Dictionary:
	return lab.execute_json(JSON.stringify(operation))


static func fractionate(lab: RefCounted, finish: bool = true) -> Dictionary:
	for operation: Dictionary in [
		{"Mix": {"vessel": "unknown-a"}},
		{"Evaporate": {"vessel": "unknown-a", "water_kg": 0.905}},
		{"Filter": {"from": "unknown-a", "filtrate": "filtrate", "paper": "gypsum-paper"}},
		{"Evaporate": {"vessel": "filtrate", "water_kg": 0.02}},
		{"FilterWet": {"from": "filtrate", "filtrate": "beaker", "paper": "paper", "retained_liquid_fraction": 0.05}},
	]:
		var response := execute(lab, operation)
		if not response.get("ok", false):
			return response
	if finish:
		return wash_and_dry(lab)
	return {"ok": true}


static func wash_and_dry(lab: RefCounted) -> Dictionary:
	var washed := execute(lab, {"WashCrystals": {"paper": "paper", "wash": "saturated-brine", "waste": "waste", "wash_water_kg": 0.004, "displacement_fraction": 0.98}})
	if not washed.get("ok", false):
		return washed
	return execute(lab, {"Dry": {"vessel": "paper"}})


static func sandbox_operations() -> Array:
	# Seven finite 1 kg samples. Keep each equilibrium evaluation at the
	# validated LAB scale; collect the real dry products for the 50 g order.
	var operations: Array = []
	for sample in ["unknown-a", "unknown-b", "unknown-c", "unknown-d", "unknown-e", "unknown-f", "unknown-g"]:
		operations.append_array([
			{"Mix": {"vessel": sample}},
			{"Evaporate": {"vessel": sample, "water_kg": 0.905}},
			{"Filter": {"from": sample, "filtrate": "filtrate", "paper": "gypsum-paper"}},
			{"Evaporate": {"vessel": "filtrate", "water_kg": 0.02}},
			{"FilterWet": {"from": "filtrate", "filtrate": "beaker", "paper": "paper", "retained_liquid_fraction": 0.05}},
			{"WashCrystals": {"paper": "paper", "wash": "saturated-brine", "waste": "waste", "wash_water_kg": 0.004, "displacement_fraction": 0.98}},
			{"Dry": {"vessel": "paper"}},
			{"Mix": {"vessel": "paper"}},
			{"Transfer": {"from": "paper", "to": "test-c", "fraction": 1.0, "selection": "Suspension"}},
		])
	return operations
