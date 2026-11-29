extends SceneTree
## PET1b: draw every branch of the petroleum panel from fixed replies, so each
## catalog line is formatted at least once (a placeholder that does not match
## its arguments is a script error), and check the commands it sends. The
## native views and rules are tested in Rust.

const PANEL_PATH := "res://scripts/petroleum_panel.gd"


## Stands in for the native session: fixed replies, and a record of calls.
class FakeSession:
	extends RefCounted
	var view: Dictionary = {}
	var refuse := {}
	var calls: Array = []

	func _answer(method: String, args: Array, reply: Dictionary) -> Dictionary:
		calls.append([method, args])
		return refuse.get(method, reply)

	func petroleum_in(_world: Variant, _region: int) -> Dictionary:
		return view

	func quote_drill_in(_world: Variant, _region: int, x: int, z: int, depth: float) -> Dictionary:
		return _answer("quote_drill_in", [x, z, depth], {"ok": true, "setup_silver": 2000,
			"metres_silver": 12000, "days": 100, "crew": 4, "wages_per_day": 400, "fuel_per_day": 110})

	func quote_well_in(_world: Variant, _region: int, hole: int) -> Dictionary:
		return _answer("quote_well_in", [hole], {"ok": true, "construction_silver": 1500, "crew": 1,
			"daily_silver": 120})

	func quote_pit_in(_world: Variant, _region: int, bed: int, rate: float) -> Dictionary:
		return _answer("quote_pit_in", [bed, rate], {"ok": true, "construction_silver": 182624,
			"crew": 1, "daily_silver": 1100})

	func observe_petroleum_in(_world: Variant, _region: int, x: int, z: int) -> Dictionary:
		return _answer("observe_petroleum_in", [x, z], {"ok": true, "result_days": 2})

	func map_petroleum_in(_world: Variant, _region: int, x: int, z: int) -> Dictionary:
		return _answer("map_petroleum_in", [x, z], {"ok": true, "result_days": 22})

	func start_drill_in(_world: Variant, _region: int, x: int, z: int, depth: float) -> Dictionary:
		return _answer("start_drill_in", [x, z, depth], {"ok": true, "rig_id": 1})

	func build_well_in(_world: Variant, _region: int, hole: int) -> Dictionary:
		return _answer("build_well_in", [hole], {"ok": true})

	func build_pit_in(_world: Variant, _region: int, bed: int, rate: float) -> Dictionary:
		return _answer("build_pit_in", [bed, rate], {"ok": true})

	func set_pit_rate_in(_world: Variant, _region: int, pit: int, rate: float) -> Dictionary:
		return _answer("set_pit_rate_in", [pit, rate], {"ok": true, "from_day": 9})

	func change_petroleum_in(_world: Variant, _region: int, id: int, action: String) -> Dictionary:
		return _answer("change_petroleum_in", [id, action], {"ok": true})


var failures := 0
var checks := 0


func _initialize() -> void:
	call_deferred("run")


func check(value: bool, message: String) -> void:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: " + message)


func reading(value: float, uncertainty: float) -> Dictionary:
	return {"value": value, "uncertainty": uncertainty}


func point(x: int, z: int) -> Dictionary:
	return {"x_m": x, "z_m": z}


func fixture() -> Dictionary:
	var findings := [
		{"type": "outcrop", "bed_id": 1, "bed": "oil_shale", "oil_l_per_t": reading(122, 3),
			"ammonium_sulfate_kg_per_t": reading(19, 2), "residue_percent": reading(75.5, 0.5)},
		{"type": "oil_seep", "density_kg_per_m3": reading(832, 3), "sulfur_percent": reading(0.15, 0.05)},
		{"type": "bitumen", "bitumen_percent": reading(11.5, 0.5)},
		{"type": "gas_seep"},
	]
	var notes := [
		{"id": 1, "position": point(20000, 20000), "day": 1, "due_day": 3, "findings": findings},
		{"id": 2, "position": point(20100, 20000), "day": 4, "due_day": 6, "findings": []},
		{"id": 3, "position": point(20200, 20000), "day": 7, "due_day": 9, "findings": null},
	]
	var maps := [
		{"id": 1, "center": point(20500, 20000), "radius_m": 2000, "day": 2, "due_day": 24,
			"result": {"anticlines": [{"position": point(21000, 19500), "radius_m": 900,
					"depth_min_m": 210.0, "depth_max_m": 390.0}],
				"outcrops": [{"bed_id": 2, "bed": "cannel_coal", "position": point(21500, 20500)}]}},
	]
	var base := {"position": point(20000, 20100), "start_day": 3, "target_depth_m": 600.0}
	var holes: Array = []
	var states := [
		{"state": "abandoned", "drilled_m": 30.0},
		{"state": "drilling", "drilled_m": 90.0},
		{"state": "analysing", "drilled_m": 300.0, "due_day": 12},
		{"state": "reported", "result": "dry", "drilled_m": 600.0, "flow_test_kg_per_day": null, "crude": null},
		{"state": "reported", "result": "oil", "drilled_m": 250.0, "flow_test_kg_per_day": reading(1900, 190),
			"crude": {"density_kg_per_m3": reading(801, 2), "sulfur_percent": reading(0.15, 0.05),
				"wax_on_cooling": true}},
		{"state": "reported", "result": "oil", "drilled_m": 260.0, "flow_test_kg_per_day": reading(1500, 150),
			"crude": {"density_kg_per_m3": reading(871, 2), "sulfur_percent": reading(0.15, 0.05),
				"wax_on_cooling": false}},
	]
	for index in states.size():
		var hole: Dictionary = base.duplicate()
		hole.merge(states[index])
		hole["id"] = index + 1
		hole["well_id"] = 4000000002 if index == 5 else null
		holes.append(hole)
	return {"ok": true, "signs": true, "analysis_days": 2, "max_depth_m": 600,
		"mapping": {"radius_m": 2000, "silver": 3000, "days": 20},
		"known": {"notes": notes, "maps": maps, "holes": holes, "beds": [
			{"bed_id": 1, "bed": "oil_shale", "position": point(20000, 20000), "pit_id": null},
			{"bed_id": 2, "bed": "cannel_coal", "position": point(21500, 20500), "pit_id": 4000000003},
			{"bed_id": 3, "bed": "oil_shale", "position": point(18000, 20500), "pit_id": 4000000004},
		]},
		"rigs": [{"rig_id": 4000000001, "hole_id": 2, "status": "stopped_funds"}],
		"wells": [{"well_id": 4000000002, "hole_id": 6, "position": point(20000, 20100),
			"status": "reassembling", "reassembly_until": 14, "last_oil_kg": 1450.0,
			"last_water_kg": 160.0, "produced_oil_t": 31.5, "produced_water_t": 3.4}],
		"tanks": [{"well_id": 4000000002, "position": point(20000, 20100), "t": 31.5},
			{"well_id": 4000000009, "position": point(19000, 20100), "t": 2.0}],
		"pits": [{"pit_id": 4000000003, "bed_id": 2, "bed": "cannel_coal", "status": "paused",
			"t_per_day": 4.0, "mined_t": 120.0, "rate_change": {"t_per_day": 6.0, "crew": 2, "from_day": 15},
			"reassembly_until": null},
			{"pit_id": 4000000004, "bed_id": 3, "bed": "oil_shale", "status": "exhausted",
				"t_per_day": 2.0, "mined_t": 9.0, "rate_change": null, "reassembly_until": null}],
		"piles": [{"pit_id": 4000000003, "bed": "cannel_coal", "position": point(21500, 20500), "t": 120.0}]}


func texts(node: Node, out: Array) -> Array:
	if node is Label or node is Button:
		if (node as Control).visible:
			out.append(str(node.get("text")))
	for child in node.get_children():
		texts(child, out)
	return out


func count(lines: Array, key: String) -> int:
	var found := 0
	for line: String in lines:
		if line.contains("TODO(%s)" % key):
			found += 1
	return found


func run() -> void:
	var sandbox: Node = root.get_node("SandboxWorkspace")
	var regions: Node = root.get_node("RegionWorkspace")
	regions.ensure_data()
	var fake := FakeSession.new()
	fake.view = fixture()
	sandbox.session = fake
	sandbox.active = true
	regions.selected = Vector2(20000, 20000)
	var panel: VBoxContainer = load(PANEL_PATH).new()
	root.add_child(panel)
	panel.refresh()
	await process_frame
	var lines := texts(panel, [])
	for key in ["pet.panel.signs", "pet.observe.button", "pet.map.button", "pet.drill.quote", "pet.note.nothing",
			"pet.note.outcrop", "pet.note.oil_seep", "pet.note.bitumen", "pet.note.gas_seep", "pet.map.header",
			"pet.map.anticline", "pet.map.outcrop", "pet.hole.flow_test", "pet.hole.crude", "pet.hole.wax",
			"pet.well.quote", "pet.well.output", "pet.well.tank", "pet.tank.left", "pet.pit.heading",
			"pet.pit.quote", "pet.pit.output", "pet.status.exhausted"]:
		check(count(lines, key) >= 1, "line %s is drawn" % key)
	check(count(lines, "pet.hole.line") == 6, "every borehole has its line")
	check(count(lines, "pet.note.header") == 3, "three notes near the point")
	check(count(lines, "pet.note.pending") == 2, "a pending note and a pending borehole")
	for line: String in lines:
		check(not line.contains("%s") and not line.contains("%d"), "no unfilled placeholder: " + line)
	# Commands go to the native session with the shown ids and inputs.
	(panel.find_child("PetroleumObserve", true, false) as Button).pressed.emit()
	(panel.find_child("PetroleumMapButton", true, false) as Button).pressed.emit()
	(panel.find_child("PetroleumDrillStart", true, false) as Button).pressed.emit()
	await process_frame
	(panel.find_child("PetroleumCancel2", true, false) as Button).pressed.emit()
	await process_frame
	(panel.find_child("PetroleumWellBuild5", true, false) as Button).pressed.emit()
	await process_frame
	(panel.find_child("PetroleumWellPause4000000002", true, false) as Button).pressed.emit()
	await process_frame
	(panel.find_child("PetroleumPitBuild1", true, false) as Button).pressed.emit()
	await process_frame
	(panel.find_child("PetroleumPitApply2", true, false) as Button).pressed.emit()
	await process_frame
	(panel.find_child("PetroleumPitResume2", true, false) as Button).pressed.emit()
	await process_frame
	var sent: Array = []
	for call: Array in fake.calls:
		if not str(call[0]).begins_with("quote_"):
			sent.append("%s %s" % [call[0], str(call[1])])
	var wanted := ["observe_petroleum_in [20000, 20000]", "map_petroleum_in [20000, 20000]",
		"start_drill_in [20000, 20000, 300.0]", "change_petroleum_in [4000000001, \"cancel_drill\"]",
		"build_well_in [5]", "change_petroleum_in [4000000002, \"pause_well\"]", "build_pit_in [1, 4.0]",
		"set_pit_rate_in [4000000003, 6.0]", "change_petroleum_in [4000000003, \"resume_pit\"]"]
	check(sent == wanted, "commands: %s" % str(sent))
	# Removal asks first.
	var dialog: ConfirmationDialog = panel._confirm_remove(4000000002, "remove_well")
	check(dialog.dialog_text.contains("TODO(pet.confirm.remove)"), "removal is confirmed")
	dialog.queue_free()
	# Refusals use the catalog's sentences.
	for code in ["not_on_land", "invalid_depth", "not_discovered", "results_pending", "no_oil",
			"already_working", "factory_site"]:
		var text: String = panel.error_text({"error": {"kind": "petroleum", "code": code}})
		check(text.contains("TODO(pet.error.%s)" % code), "refusal %s" % code)
	var funds: String = panel.error_text({"error": {"kind": "petroleum", "code": "funds", "required": 12000}})
	check(funds.contains("12,000"), "funds refusal: " + funds)
	fake.refuse["quote_drill_in"] = {"ok": false, "error": {"kind": "petroleum", "code": "not_on_land"}}
	panel.refresh()
	check((panel.find_child("PetroleumDrillStart", true, false) as Button).disabled, "no drilling off land")
	# An empty region: nothing but the look and drill controls.
	fake.view = {"ok": true, "signs": false, "analysis_days": 12, "max_depth_m": 600,
		"mapping": {"radius_m": 2000, "silver": 3000, "days": 20},
		"known": {"notes": [], "maps": [], "holes": [], "beds": []},
		"rigs": [], "wells": [], "pits": [], "tanks": [], "piles": []}
	panel.refresh()
	await process_frame
	lines = texts(panel, [])
	check(count(lines, "pet.hole.line") == 0 and count(lines, "pet.pit.heading") == 0, "empty region")
	check(not (panel.find_child("PetroleumSigns", true, false) as Label).visible, "no signs, no line")
	# The report sentence adds the signs.
	var report := {"climate": "arid", "geology": [], "resources": [], "oil_signs": true}
	var planet_script: GDScript = load("res://scripts/planet.gd")
	check(planet_script.report_sentence("pet.panel.heading", report).contains("TODO(pet.report.signs)"),
		"report with signs")
	report["oil_signs"] = false
	check(not planet_script.report_sentence("pet.panel.heading", report).contains("TODO(pet.report.signs)"),
		"report without signs")
	panel.queue_free()
	sandbox.active = false
	sandbox.session = null
	if failures == 0:
		print("PET1B PASS (%d checks)" % checks)
	quit(0 if failures == 0 else 1)
