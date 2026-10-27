extends SceneTree
## Standalone M8 boundary checks. All filesystem writes use the test-only path.

const Data = preload("res://scripts/facility_data.gd")
const TEST_PATH := "user://m8-test.json"
var failures: Array[String] = []
var checks := 0


func _initialize() -> void:
	call_deferred("_run")


func _check(condition: bool, message: String) -> void:
	checks += 1
	if not condition:
		failures.append(message)
		printerr("FAIL: " + message)


func _run() -> void:
	_test_catalog_and_placement()
	_test_connections()
	_test_persistence()
	_test_results()
	_test_edit_cleanup()
	if FileAccess.file_exists(TEST_PATH):
		_check(DirAccess.remove_absolute(ProjectSettings.globalize_path(TEST_PATH)) == OK, "Remove only the isolated test save")
	if failures.is_empty():
		print("M8 DATA PASS: %d checks; layout, ports, persistence, snapshots, overlays and deterministic UI mock" % checks)
	quit(0 if failures.is_empty() else 1)


func _test_catalog_and_placement() -> void:
	var data := Data.new()
	_check(Data.TYPES.keys() == ["intake", "clarifier", "evaporator", "crystallizer", "centrifuge", "washer", "dryer", "purge"], "Stable type order")
	for type: String in Data.TYPES:
		var info: Dictionary = Data.TYPES[type]
		_check(info.label is String and not info.label.is_empty() and info.color is Color, "Label and Color for " + type)
		_check(info.ports["in"] == {"direction": "in", "kind": "material", "offset": Vector3(-8, 2, 0)}, "Local material input for " + type)
		_check(info.ports["out"] == {"direction": "out", "kind": "material", "offset": Vector3(8, 2, 0)}, "Local material output for " + type)
	_check(Data.TYPES.centrifuge.ports.mother_liquor.offset == Vector3(8, 2, 6), "Mother-liquor branch offset")
	_check(Data.TYPES.evaporator.ports.recycle.offset == Vector3(-8, 2, -6), "Recycle input offset")
	_check(Data.TYPES.intake.ports.heat.direction == "out" and Data.TYPES.intake.ports.heat.kind == "heat", "Explicit mock utility output")
	for type: String in ["evaporator", "dryer"]:
		_check(Data.TYPES[type].ports.heat.direction == "in" and Data.TYPES[type].ports.heat.kind == "heat", "Heat input for " + type)
	var unit := data.add_unit("intake", -40, -140)
	_check(unit.ok and data.get_unit(unit.id).x == -40 and data.get_unit(unit.id).z == -140, "Inclusive minimum plot boundary")
	_check(data.add_unit("dryer", 150, 140, 270).ok, "Inclusive maximum plot boundary")
	var snapped := data.add_unit("washer", 13, -23)
	_check(snapped.ok and data.get_unit(snapped.id).x == 10 and data.get_unit(snapped.id).z == -20, "Placement snaps to 10m")
	var before: String = data.export_json()
	for args: Array in [["bad", 0, 0, 0], ["washer", 11, -22, 0], ["washer", 20, -20, 0], ["washer", 20, -10, 0], ["washer", -40.01, 0, 0], ["washer", 150.01, 0, 0], ["washer", 0, -140.01, 0], ["washer", 0, 140.01, 0], ["washer", INF, 0, 0], ["washer", 0, NAN, 0], ["washer", 0, 0, 45], ["washer", 0, 0, -90]]:
		_check(not data.add_unit(args[0], args[1], args[2], args[3]).ok and data.export_json() == before, "Invalid placement is atomic: " + str(args))
	var copy: Dictionary = data.get_unit(unit.id)
	copy.x = 80
	_check(data.get_unit(unit.id).x == -40, "get_unit returns a detached copy")
	_check(data.get_unit("missing").is_empty(), "Missing lookup returns an empty dictionary")
	_check(not data.remove_unit("missing").ok and not data.rotate_unit("missing").ok and data.export_json() == before, "Missing edit IDs reject without mutation")


func _test_connections() -> void:
	var data := Data.new()
	var intake: String = data.add_unit("intake", 0, 0).id
	var evaporator: String = data.add_unit("evaporator", 30, 0).id
	var dryer: String = data.add_unit("dryer", 60, 0).id
	var clarifier: String = data.add_unit("clarifier", 90, 0).id
	_check(data.connect_ports(intake, "out", evaporator, "in").ok, "Connect material output to input")
	_check(data.connect_ports(intake, "heat", evaporator, "heat").ok, "Material and heat independently connect the same two units")
	_check(data.connect_ports(intake, "heat", dryer, "heat").ok, "Output fanout supports explicit utility branches")
	var before: String = data.export_json()
	for ports: Array in [[intake, "out", intake, "in"], [intake, "in", clarifier, "out"], [intake, "out", clarifier, "out"], [intake, "heat", clarifier, "in"], [intake, "out", evaporator, "heat"], [intake, "out", evaporator, "in"], [clarifier, "out", evaporator, "in"], ["missing", "out", clarifier, "in"], [intake, "out", "missing", "in"], [intake, "unknown", clarifier, "in"], [intake, "out", clarifier, "unknown"]]:
		var result: Dictionary = data.connect_ports(ports[0], ports[1], ports[2], ports[3])
		_check(not result.ok and result.has("error") and data.export_json() == before, "Reject invalid/duplicate connection atomically: " + str(ports))


func _test_persistence() -> void:
	var data := Data.new()
	data.create_demo()
	_check(data.layout.units.size() == 8 and data.layout.pipes.size() == 10, "Demo has eight units and material/recycle/purge/heat links")
	var ids: Array = data.layout.units.map(func(unit: Dictionary): return unit.id)
	_check(data.get_unit(ids[0]).x == -30 and data.get_unit(ids[7]).z == 30, "Demo uses the readable two-row plot")
	var mock: Dictionary = data.mock_results()
	_check(data.set_overlay("energy").ok and data.apply_results(mock).ok, "Prepare saved overlay and transient results")
	var saved: String = data.export_json()
	var payload: Dictionary = JSON.parse_string(saved)
	_check(payload.schema_version == 1 and payload.overlay == "energy" and not payload.has("results") and not saved.contains("source"), "JSON saves layout/overlay without results")
	_check(data.save_layout(TEST_PATH).ok, "Save isolated layout file")
	_check(data.add_unit("intake", -40, -140).ok and data.set_overlay("normal").ok, "Change live state after saving")
	_check(data.load_layout(TEST_PATH).ok and data.export_json() == saved and data.results.is_empty(), "Load restores layout/overlay and discards transient results")
	_check(data.mock_results() == mock, "Mock is deterministic across JSON/file roundtrip")
	_check(data.add_unit("washer", -40, -140).id not in ids, "Restored ID allocator avoids collisions")
	_check(data.restore_json(saved).ok, "Restore baseline after allocator check")
	for mode: String in Data.OVERLAYS:
		_check(data.set_overlay(mode).ok, "Accept overlay " + mode)
		var restored := Data.new()
		_check(restored.restore_json(data.export_json()).ok and restored.overlay == mode, "Overlay roundtrip " + mode)
	var overlay_before: String = data.overlay
	_check(not data.set_overlay("unknown").ok and data.overlay == overlay_before, "Reject unknown overlay atomically")
	_check(data.apply_results(mock).ok, "Keep live results during invalid restores")
	for text: String in ["{", "null", "[]", "true", "{}"]:
		_reject_text(data, text, "Malformed/root-shape JSON " + text)
	for field: String in ["schema_version", "units", "pipes"]:
		var invalid: Dictionary = payload.duplicate(true)
		invalid.erase(field)
		_reject_layout(data, invalid, "Missing " + field)
	for value: Variant in [2, 1.5, true, "1", null]:
		var invalid: Dictionary = payload.duplicate(true)
		invalid.schema_version = value
		_reject_layout(data, invalid, "Invalid schema " + str(value))
	for field: String in ["units", "pipes"]:
		var invalid: Dictionary = payload.duplicate(true)
		invalid[field] = {}
		_reject_layout(data, invalid, "Wrong collection type " + field)
	var invalid: Dictionary = payload.duplicate(true)
	invalid.overlay = "unknown"
	_reject_layout(data, invalid, "Invalid saved overlay")
	invalid = payload.duplicate(true)
	invalid.results = mock
	_reject_layout(data, invalid, "Results cannot enter the saved layout")
	for field: String in ["id", "type", "x", "z", "rotation"]:
		invalid = payload.duplicate(true)
		invalid.units[0].erase(field)
		_reject_layout(data, invalid, "Missing unit field " + field)
	for pair: Array in [["id", ""], ["id", 1], ["id", " x "], ["id", "x\ny"], ["type", "unknown"], ["type", null], ["x", -50], ["x", 160], ["x", 1], ["x", true], ["x", "0"], ["z", 150], ["z", -150], ["z", 1], ["rotation", 1.5], ["rotation", 360], ["rotation", true]]:
		invalid = payload.duplicate(true)
		invalid.units[0][pair[0]] = pair[1]
		_reject_layout(data, invalid, "Invalid unit " + str(pair))
	invalid = payload.duplicate(true)
	invalid.units.append(invalid.units[0].duplicate(true))
	_reject_layout(data, invalid, "Duplicate unit ID")
	invalid.units[-1].id = "unique_unit"
	_reject_layout(data, invalid, "Duplicate occupied cell")
	invalid = payload.duplicate(true)
	invalid.units[1].x = invalid.units[0].x + 10
	invalid.units[1].z = invalid.units[0].z
	_reject_layout(data, invalid, "Overlapping physical footprints")
	for pair: Array in [["id", ""], ["id", 1], ["id", ids[0]], ["from_unit", "missing"], ["from_unit", 1], ["from_port", "unknown"], ["from_port", "in"], ["to_unit", "missing"], ["to_port", "out"], ["to_port", null]]:
		invalid = payload.duplicate(true)
		invalid.pipes[0][pair[0]] = pair[1]
		_reject_layout(data, invalid, "Invalid saved pipe " + str(pair))
	invalid = payload.duplicate(true)
	invalid.pipes[0].to_unit = invalid.pipes[0].from_unit
	_reject_layout(data, invalid, "Saved self connection")
	invalid = payload.duplicate(true)
	invalid.pipes[0].from_port = "heat"
	_reject_layout(data, invalid, "Saved heat/material mismatch")
	invalid = payload.duplicate(true)
	invalid.pipes.append(invalid.pipes[0].duplicate(true))
	_reject_layout(data, invalid, "Duplicate pipe ID")
	invalid.pipes[-1].id = "unique_pipe"
	_reject_layout(data, invalid, "Duplicate input connection")
	_write_test_file("{invalid")
	var before: String = data.export_json()
	var results_before: Dictionary = data.results.duplicate(true)
	_check(not data.load_layout(TEST_PATH).ok and data.export_json() == before and data.results == results_before, "File load validates atomically")
	var no_overlay: Dictionary = payload.duplicate(true)
	no_overlay.erase("overlay")
	_check(data.restore_json(JSON.stringify(no_overlay)).ok and data.overlay == "normal", "Base layout contract defaults missing overlay to normal")
	_check(data.restore_json('{"schema_version":1,"units":[],"pipes":[]}').ok, "Empty layouts are valid")


func _test_results() -> void:
	var data := Data.new()
	data.create_demo()
	var before: String = data.export_json()
	var snapshot: Dictionary = data.mock_results()
	_check(snapshot == data.mock_results() and snapshot.source == "mock" and data.results.is_empty() and data.export_json() == before, "Mock is deterministic and has no side effects")
	_check(data.apply_results(snapshot).ok, "Accept complete mock snapshot")
	var first_unit: String = data.layout.units[0].id
	var first_pipe: String = data.layout.pipes[0].id
	snapshot.units[first_unit].temperature_k = 999
	_check(data.results.units[first_unit].temperature_k != 999, "Applied results detach caller-owned nested dictionaries")
	for field: String in ["source", "streams", "units", "metrics"]:
		var invalid: Dictionary = data.mock_results()
		invalid.erase(field)
		_reject_snapshot(data, invalid, "Missing snapshot " + field)
	for value: Variant in ["", "estimate", true, null, {}]:
		var invalid: Dictionary = data.mock_results()
		invalid.source = value
		_reject_snapshot(data, invalid, "Invalid source " + str(value))
	for field: String in ["streams", "units", "metrics"]:
		var invalid: Dictionary = data.mock_results()
		invalid[field] = []
		_reject_snapshot(data, invalid, "Wrong snapshot collection " + field)
	for field: String in ["flow_kg_s", "temperature_k", "heat_kw"]:
		for value: Variant in [-1, INF, -INF, NAN, true, "1", null]:
			var invalid: Dictionary = data.mock_results()
			invalid.streams[first_pipe][field] = value
			_reject_snapshot(data, invalid, "Invalid stream " + field + "=" + str(value))
	for field: String in ["temperature_k", "throughput_kg_s", "heat_kw"]:
		for value: Variant in [-1, INF, NAN, true, "1", null]:
			var invalid: Dictionary = data.mock_results()
			invalid.units[first_unit][field] = value
			_reject_snapshot(data, invalid, "Invalid unit result " + field + "=" + str(value))
	for field: String in ["product_kg_h", "fuel_kw", "purge_kg_h"]:
		for value: Variant in [-1, INF, NAN, true, "1", null]:
			var invalid: Dictionary = data.mock_results()
			invalid.metrics[field] = value
			_reject_snapshot(data, invalid, "Invalid metric " + field + "=" + str(value))
	for section: String in ["streams", "units"]:
		var key: String = first_pipe if section == "streams" else first_unit
		for field: String in data.mock_results()[section][key]:
			var invalid: Dictionary = data.mock_results()
			invalid[section][key].erase(field)
			_reject_snapshot(data, invalid, "Missing " + section + " field " + field)
		for value: Variant in [null, [], "invalid"]:
			var invalid: Dictionary = data.mock_results()
			invalid[section][key] = value
			_reject_snapshot(data, invalid, "Malformed " + section + " record")
		var invalid: Dictionary = data.mock_results()
		invalid[section]["unknown"] = invalid[section][key].duplicate(true)
		_reject_snapshot(data, invalid, "Unknown " + section + " ID")
	for value: Variant in ["", "  ", 1, null, {}]:
		var invalid: Dictionary = data.mock_results()
		invalid.units[first_unit].state = value
		_reject_snapshot(data, invalid, "Invalid state label")
		invalid = data.mock_results()
		invalid.streams[first_pipe].main_component = value
		_reject_snapshot(data, invalid, "Invalid main component label")
	var sparse := {"source": "simulation", "streams": {}, "units": {}, "metrics": {"product_kg_h": 0, "fuel_kw": 0, "purge_kg_h": 0}}
	_check(data.apply_results(sparse).ok and data.results.source == "simulation" and data.results.units.is_empty(), "Sparse simulation snapshot accepts missing unit/stream records and zero values")
	_check(data.export_json() == before, "Applying snapshots never changes layout JSON")


func _test_edit_cleanup() -> void:
	var data := Data.new()
	data.create_demo()
	var first: String = data.layout.units[0].id
	var before_units: Array = data.layout.units.duplicate(true)
	var before_pipes: Array = data.layout.pipes.duplicate(true)
	_check(data.apply_results(data.mock_results()).ok, "Prepare result invalidation check")
	for step in range(1, 5):
		_check(data.rotate_unit(first).ok and data.get_unit(first).rotation == (step * 90) % 360, "Rotate in quarter turns " + str(step))
	_check(data.layout.units == before_units and data.layout.pipes == before_pipes and data.results.is_empty(), "Full rotation restores unit and preserves port-ID connections while clearing results")
	_check(data.apply_results(data.mock_results()).ok and data.remove_unit(first).ok, "Remove connected unit")
	_check(data.get_unit(first).is_empty() and data.layout.units.size() == 7 and data.layout.pipes.size() == 7 and data.results.is_empty(), "Removal deletes all three incident material/utility pipes and clears stale results")
	for pipe: Dictionary in data.layout.pipes:
		_check(pipe.from_unit != first and pipe.to_unit != first, "No dangling endpoint after deletion")
	var restored := Data.new()
	_check(restored.restore_json(data.export_json()).ok, "Edited layout remains valid")
	data.create_demo()
	_check(data.apply_results(data.mock_results()).ok and data.add_unit("washer", -40, -140).ok and data.results.is_empty(), "Placement clears stale snapshots")
	_check(data.apply_results(data.mock_results()).ok, "Prepare connection invalidation check")
	var last: String = data.layout.units[-1].id
	_check(data.connect_ports(last, "out", data.layout.units[0].id, "in").ok and data.results.is_empty(), "Connection change clears stale snapshots")
	data.create_demo()
	_check(data.layout.units.size() == 8 and data.layout.units[0].id == "u1" and data.overlay == "normal" and data.results.is_empty(), "create_demo deterministically resets all state")


func _reject_layout(data: RefCounted, candidate: Dictionary, message: String) -> void:
	_reject_text(data, JSON.stringify(candidate), message)


func _reject_text(data: RefCounted, text: String, message: String) -> void:
	var before: String = data.export_json()
	var results_before: Dictionary = data.results.duplicate(true)
	var result: Dictionary = data.restore_json(text)
	_check(not result.ok and result.has("error") and data.export_json() == before and data.results == results_before, message + " rejects without changing layout/overlay/results")


func _reject_snapshot(data: RefCounted, snapshot: Dictionary, message: String) -> void:
	var before: Dictionary = data.results.duplicate(true)
	var layout_before: String = data.export_json()
	var result: Dictionary = data.apply_results(snapshot)
	_check(not result.ok and result.has("error") and data.results == before and data.export_json() == layout_before, message + " rejects atomically")


func _write_test_file(text: String) -> void:
	var file := FileAccess.open(TEST_PATH, FileAccess.WRITE)
	_check(file != null, "Open test-only layout file")
	if file != null:
		file.store_string(text)
		file.close()
