extends RefCounted
## Layout/result boundary. Chemistry is calculated only by Rust ProcessSession.
## Coordinates are metres; rotation is 0/90/180/270 degrees about local Y.

const Conditions = preload("res://scripts/process_conditions.gd")
const GRID_M := 10.0
const MIN_X := -40.0
const MAX_X := 150.0
const MIN_Z := -140.0
const MAX_Z := 140.0
const OVERLAYS := ["normal", "flow", "temperature", "energy"]
static var TYPES: Dictionary:
	get:
		return {
			"intake": {
				"label": str(TranslationServer.translate("facility_data.types.label")), "color": Color(0.40, 0.55, 0.59),
				"ports": {
					"in": {"direction": "in", "kind": "material", "offset": Vector3(-8, 2, 0)},
					"out": {"direction": "out", "kind": "material", "offset": Vector3(8, 2, 0)},
					# UI-only placeholder for an external fuel/heat utility, not heat from brine.
					"heat": {"direction": "out", "kind": "heat", "offset": Vector3(0, 2, 8)},
				},
			},
			"clarifier": {
				"label": str(TranslationServer.translate("facility_data.types.label_2")), "color": Color(0.48, 0.55, 0.48),
				"ports": {
					"in": {"direction": "in", "kind": "material", "offset": Vector3(-8, 2, 0)},
					"out": {"direction": "out", "kind": "material", "offset": Vector3(8, 2, 0)},
				},
			},
			"evaporator": {
				"label": str(TranslationServer.translate("facility_data.types.label_3")), "color": Color(0.61, 0.51, 0.39),
				"ports": {
					"in": {"direction": "in", "kind": "material", "offset": Vector3(-8, 2, 0)},
					"out": {"direction": "out", "kind": "material", "offset": Vector3(8, 2, 0)},
					"recycle": {"direction": "in", "kind": "material", "offset": Vector3(-8, 2, -6)},
					"heat": {"direction": "in", "kind": "heat", "offset": Vector3(0, 2, -8)},
				},
			},
			"crystallizer": {
				"label": str(TranslationServer.translate("facility_data.types.label_4")), "color": Color(0.49, 0.57, 0.62),
				"ports": {
					"in": {"direction": "in", "kind": "material", "offset": Vector3(-8, 2, 0)},
					"out": {"direction": "out", "kind": "material", "offset": Vector3(8, 2, 0)},
				},
			},
			"centrifuge": {
				"label": str(TranslationServer.translate("facility_data.types.label_5")), "color": Color(0.56, 0.53, 0.61),
				"ports": {
					"in": {"direction": "in", "kind": "material", "offset": Vector3(-8, 2, 0)},
					"out": {"direction": "out", "kind": "material", "offset": Vector3(8, 2, 0)},
					"mother_liquor": {"direction": "out", "kind": "material", "offset": Vector3(8, 2, 6)},
				},
			},
			"washer": {
				"label": str(TranslationServer.translate("facility_data.types.label_6")), "color": Color(0.43, 0.58, 0.55),
				"ports": {
					"in": {"direction": "in", "kind": "material", "offset": Vector3(-8, 2, 0)},
					"out": {"direction": "out", "kind": "material", "offset": Vector3(8, 2, 0)},
				},
			},
			"dryer": {
				"label": str(TranslationServer.translate("facility_data.types.label_7")), "color": Color(0.63, 0.53, 0.44),
				"ports": {
					"in": {"direction": "in", "kind": "material", "offset": Vector3(-8, 2, 0)},
					"out": {"direction": "out", "kind": "material", "offset": Vector3(8, 2, 0)},
					"heat": {"direction": "in", "kind": "heat", "offset": Vector3(0, 2, -8)},
				},
			},
			"purge": {
				"label": str(TranslationServer.translate("facility_data.types.label_8")), "color": Color(0.57, 0.47, 0.43),
				"ports": {
					"in": {"direction": "in", "kind": "material", "offset": Vector3(-8, 2, 0)},
					"out": {"direction": "out", "kind": "material", "offset": Vector3(8, 2, 0)},
				},
			},
		}

## Port IDs stay in layouts and save data; screens show these catalog names.
const PORT_KEYS := {
	"in": "facility_data.port_name.in", "out": "facility_data.port_name.out",
	"mother_liquor": "facility_data.port_name.mother_liquor", "heat": "facility_data.port_name.heat",
	"steam": "facility_data.port_name.steam", "product": "facility_data.port_name.product",
	"waste": "facility_data.port_name.waste", "vapor": "facility_data.port_name.vapor",
	"fuel": "facility_data.port_name.fuel", "recycle": "facility_data.port_name.recycle",
}


static func port_name(port: Variant) -> String:
	var id := str(port)
	return str(TranslationServer.translate(PORT_KEYS[id])) if PORT_KEYS.has(id) else id

var layout: Dictionary = {"schema_version": 1, "units": [], "pipes": []}
var results: Dictionary = {}
var overlay: String = "normal"
var operating_conditions: Dictionary = {}
var process_report: Dictionary = {}
var process_session: RefCounted
var _next_unit := 1
var _next_pipe := 1


func add_unit(type: String, x: float, z: float, rotation: int = 0) -> Dictionary:
	if not TYPES.has(type):
		return _error(tr("facility_data.add_unit.error"))
	if not _in_bounds(x, z):
		return _error(tr("facility_data.add_unit.error_2"))
	if rotation not in [0, 90, 180, 270]:
		return _error(tr("facility_data.add_unit.error_3"))
	var snapped_x := snappedf(x, GRID_M)
	var snapped_z := snappedf(z, GRID_M)
	for unit: Dictionary in layout.units:
		if maxf(absf(unit.x - snapped_x), absf(unit.z - snapped_z)) < 20:
			return _error(tr("facility_data.add_unit.error_4"))
	var id := "u%d" % _next_unit
	while _id_exists(id):
		_next_unit += 1
		id = "u%d" % _next_unit
	_next_unit += 1
	layout.units.append({"id": id, "type": type, "x": snapped_x, "z": snapped_z, "rotation": rotation})
	invalidate_results()
	return {"ok": true, "id": id}


func remove_unit(id: String) -> Dictionary:
	for index in range(layout.units.size()):
		if layout.units[index].id != id:
			continue
		layout.units.remove_at(index)
		operating_conditions.get("units", {}).erase(id)
		for pipe_index in range(layout.pipes.size() - 1, -1, -1):
			var pipe: Dictionary = layout.pipes[pipe_index]
			if pipe.from_unit == id or pipe.to_unit == id:
				layout.pipes.remove_at(pipe_index)
		invalidate_results()
		return {"ok": true, "id": id}
	return _error(tr("facility_data.remove_unit.error"))


func rotate_unit(id: String) -> Dictionary:
	for unit: Dictionary in layout.units:
		if unit.id == id:
			unit.rotation = (int(unit.rotation) + 90) % 360
			invalidate_results()
			return {"ok": true, "id": id}
	return _error(tr("facility_data.remove_unit.error"))


func connect_ports(from_id: String, from_port: String, to_id: String, to_port: String) -> Dictionary:
	var id := "p%d" % _next_pipe
	while _id_exists(id):
		_next_pipe += 1
		id = "p%d" % _next_pipe
	var pipe := {"id": id, "from_unit": from_id, "from_port": from_port, "to_unit": to_id, "to_port": to_port}
	var units_by_id := {}
	for unit: Dictionary in layout.units:
		units_by_id[unit.id] = unit
	var checked := _validate_pipe(pipe, units_by_id, layout.pipes)
	if not checked.ok:
		return checked
	_next_pipe += 1
	layout.pipes.append(pipe)
	invalidate_results()
	return {"ok": true, "id": id}


func get_unit(id: String) -> Dictionary:
	for unit: Dictionary in layout.units:
		if unit.id == id:
			return unit.duplicate(true)
	return {}


func set_overlay(value: String) -> Dictionary:
	if value not in OVERLAYS:
		return _error(tr("facility_data.set_overlay.error"))
	overlay = value
	return {"ok": true}


func export_json() -> String:
	# Presentation preference round-trips, but transient results never do.
	var payload: Dictionary = layout.duplicate(true)
	payload["overlay"] = overlay
	if not operating_conditions.is_empty():
		payload["operating_conditions"] = operating_conditions.duplicate(true)
	return JSON.stringify(payload)


func restore_json(text: String) -> Dictionary:
	var json := JSON.new()
	if json.parse(text) != OK:
		return _error(tr("facility_data.restore_json.error"))
	var checked := _validate_layout(json.data)
	if not checked.ok:
		return checked
	layout = checked.layout
	operating_conditions = checked.operating_conditions
	overlay = checked.overlay
	invalidate_results()
	_next_unit = 1
	_next_pipe = 1
	return {"ok": true}


func save_layout(path: String) -> Dictionary:
	var temporary := path + ".tmp"
	var file := FileAccess.open(temporary, FileAccess.WRITE)
	if file == null:
		return _error(tr("facility_data.save_layout.error") % error_string(FileAccess.get_open_error()))
	file.store_string(export_json())
	file.flush()
	var error := file.get_error()
	file.close()
	if error != OK:
		return _error(tr("facility_data.save_layout.error_2") % error_string(error))
	var renamed := DirAccess.rename_absolute(ProjectSettings.globalize_path(temporary), ProjectSettings.globalize_path(path))
	if renamed != OK:
		DirAccess.remove_absolute(ProjectSettings.globalize_path(temporary))
		return _error(tr("facility_data.save_layout.error_3") % error_string(renamed))
	return {"ok": true}


func load_layout(path: String) -> Dictionary:
	var file := FileAccess.open(path, FileAccess.READ)
	if file == null:
		return _error(tr("facility_data.load_layout.error") % error_string(FileAccess.get_open_error()))
	var text := file.get_as_text()
	file.close()
	return restore_json(text)


func apply_results(snapshot: Dictionary) -> Dictionary:
	if not _keys_match(snapshot, ["source", "streams", "units", "metrics"]):
		return _error(tr("facility_data.apply_results.error"))
	if snapshot.source not in ["mock", "simulation"]:
		return _error(tr("facility_data.apply_results.error_2"))
	if not snapshot.streams is Dictionary or not snapshot.units is Dictionary or not snapshot.metrics is Dictionary:
		return _error(tr("facility_data.apply_results.error_3"))
	var pipe_ids := {}
	for pipe: Dictionary in layout.pipes:
		pipe_ids[pipe.id] = true
	for id: Variant in snapshot.streams:
		var stream: Variant = snapshot.streams[id]
		if not pipe_ids.has(id) or not stream is Dictionary:
			return _error(tr("facility_data.apply_results.error_4"))
		if not _keys_match(stream, ["flow_kg_s", "temperature_k", "main_component", "heat_kw"]):
			return _error(tr("facility_data.apply_results.error_5"))
		if not _valid_text(stream.main_component) or not _nonnegative_fields(stream, ["flow_kg_s", "temperature_k", "heat_kw"]):
			return _error(tr("facility_data.apply_results.error_6"))
	for id: Variant in snapshot.units:
		var unit_result: Variant = snapshot.units[id]
		if not id is String or get_unit(id).is_empty() or not unit_result is Dictionary:
			return _error(tr("facility_data.apply_results.error_7"))
		if not _keys_match(unit_result, ["temperature_k", "state", "throughput_kg_s", "heat_kw"]):
			return _error(tr("facility_data.apply_results.error_8"))
		if not _valid_text(unit_result.state) or not _nonnegative_fields(unit_result, ["temperature_k", "throughput_kg_s", "heat_kw"]):
			return _error(tr("facility_data.apply_results.error_9"))
	if not _keys_match(snapshot.metrics, ["product_kg_h", "fuel_kw", "purge_kg_h"]) or not _nonnegative_fields(snapshot.metrics, ["product_kg_h", "fuel_kw", "purge_kg_h"]):
		return _error(tr("facility_data.apply_results.error_10"))
	# Commit only after every field was checked, with no aliases to the caller.
	invalidate_results()
	results = snapshot.duplicate(true)
	return {"ok": true}


func mock_results() -> Dictionary:
	# Fixed illustration values for overlay/UI testing only. They do not solve
	# a process or assert chemistry, mass balance, energy balance or convergence.
	var snapshot := {"source": "mock", "streams": {}, "units": {}, "metrics": {"product_kg_h": 0.0, "fuel_kw": 0.0, "purge_kg_h": 0.0}}
	var temperatures := [293.15, 295.15, 363.15, 313.15, 308.15, 298.15, 343.15, 303.15]
	for unit: Dictionary in layout.units:
		var index: int = TYPES.keys().find(unit.type)
		var heat := 180.0 if unit.type == "evaporator" else (45.0 if unit.type == "dryer" else 0.0)
		snapshot.units[unit.id] = {"temperature_k": temperatures[index], "state": tr("facility_data.mock_results.state"), "throughput_kg_s": 0.8 + index * 0.15, "heat_kw": heat}
		if unit.type == "dryer":
			snapshot.metrics.product_kg_h += 180.0
		if unit.type == "purge":
			snapshot.metrics.purge_kg_h += 36.0
		snapshot.metrics.fuel_kw += heat
	for pipe: Dictionary in layout.pipes:
		var from_unit := get_unit(pipe.from_unit)
		var heat_pipe: bool = TYPES[from_unit.type].ports[pipe.from_port].kind == "heat"
		var component := "heat" if heat_pipe else ("bittern" if pipe.from_port == "mother_liquor" else ("brine" if from_unit.type in ["intake", "clarifier", "evaporator"] else "NaCl"))
		var flow := 0.3 if component == "bittern" else (2.4 if from_unit.type in ["intake", "clarifier"] else (1.5 if from_unit.type == "evaporator" else 0.8))
		snapshot.streams[pipe.id] = {"flow_kg_s": 0.0 if heat_pipe else flow, "temperature_k": 393.15 if heat_pipe else snapshot.units[pipe.from_unit].temperature_k, "main_component": component, "heat_kw": 60.0 if heat_pipe else 0.0}
	return snapshot


func create_demo() -> void:
	operating_conditions = {}
	layout = {"schema_version": 1, "units": [], "pipes": []}
	invalidate_results()
	overlay = "normal"
	_next_unit = 1
	_next_pipe = 1
	var positions := [Vector2(-30, -20), Vector2(0, -20), Vector2(40, -20), Vector2(80, -20), Vector2(80, 20), Vector2(40, 20), Vector2(0, 20), Vector2(120, 30)]
	var ids: Array[String] = []
	for index in range(TYPES.size()):
		var position: Vector2 = positions[index]
		ids.append(add_unit(TYPES.keys()[index], position.x, position.y, 180 if index in [4, 5, 6] else 0).id)
	for index in range(6):
		connect_ports(ids[index], "out", ids[index + 1], "in")
	connect_ports(ids[4], "mother_liquor", ids[7], "in")
	connect_ports(ids[4], "mother_liquor", ids[2], "recycle")
	connect_ports(ids[0], "heat", ids[2], "heat")
	connect_ports(ids[0], "heat", ids[6], "heat")


func _validate_layout(candidate: Variant) -> Dictionary:
	if not candidate is Dictionary or not candidate.has_all(["schema_version", "units", "pipes"]):
		return _error(tr("facility_data.validate_layout.error"))
	for key: Variant in candidate:
		if key not in ["schema_version", "units", "pipes", "overlay", "operating_conditions"]:
			return _error(tr("facility_data.validate_layout.error_2"))
	if not _number(candidate.schema_version) or candidate.schema_version != 1:
		return _error(tr("facility_data.validate_layout.error_3"))
	if not candidate.units is Array or not candidate.pipes is Array:
		return _error(tr("facility_data.validate_layout.error_4"))
	var candidate_overlay: Variant = candidate.get("overlay", "normal")
	if candidate_overlay not in OVERLAYS:
		return _error(tr("facility_data.set_overlay.error"))
	var validated := {"schema_version": 1, "units": [], "pipes": []}
	var units_by_id := {}
	var ids := {}
	var cells := {}
	for raw: Variant in candidate.units:
		if not raw is Dictionary or not _keys_match(raw, ["id", "type", "x", "z", "rotation"]):
			return _error(tr("facility_data.validate_layout.error_5"))
		if not _valid_text(raw.id) or ids.has(raw.id):
			return _error(tr("facility_data.validate_layout.error_6"))
		if not raw.type is String or not TYPES.has(raw.type):
			return _error(tr("facility_data.add_unit.error"))
		if not _number(raw.x) or not _number(raw.z) or not _in_bounds(float(raw.x), float(raw.z)):
			return _error(tr("facility_data.validate_layout.error_7"))
		if fmod(float(raw.x), GRID_M) != 0.0 or fmod(float(raw.z), GRID_M) != 0.0:
			return _error(tr("facility_data.validate_layout.error_8"))
		# JSON parses all numbers as floats; compare against float enum values.
		if not _number(raw.rotation) or float(raw.rotation) not in [0.0, 90.0, 180.0, 270.0]:
			return _error(tr("facility_data.validate_layout.error_9"))
		var cell := Vector2i(int(raw.x), int(raw.z))
		if cells.has(cell):
			return _error(tr("facility_data.validate_layout.error_10"))
		for existing: Dictionary in validated.units:
			if maxf(absf(existing.x - raw.x), absf(existing.z - raw.z)) < 20:
				return _error(tr("facility_data.validate_layout.error_11"))
		var unit := {"id": raw.id, "type": raw.type, "x": float(raw.x), "z": float(raw.z), "rotation": int(raw.rotation)}
		validated.units.append(unit)
		units_by_id[unit.id] = unit
		ids[unit.id] = true
		cells[cell] = true
	for raw: Variant in candidate.pipes:
		if not raw is Dictionary or not _keys_match(raw, ["id", "from_unit", "from_port", "to_unit", "to_port"]):
			return _error(tr("facility_data.validate_layout.error_12"))
		if not _valid_text(raw.id) or ids.has(raw.id):
			return _error(tr("facility_data.validate_layout.error_13"))
		var checked := _validate_pipe(raw, units_by_id, validated.pipes)
		if not checked.ok:
			return checked
		validated.pipes.append(raw.duplicate(true))
		ids[raw.id] = true
	var settings: Variant = candidate.get("operating_conditions", {})
	if not settings is Dictionary:
		return _error(tr("facility_data.validate_layout.error_14"))
	if not settings.is_empty():
		var condition_check := Conditions.validate(settings, validated)
		if not condition_check.ok:
			return condition_check
	return {"ok": true, "layout": validated, "overlay": candidate_overlay, "operating_conditions": settings.duplicate(true)}


func _validate_pipe(pipe: Dictionary, units_by_id: Dictionary, existing: Array) -> Dictionary:
	for key: String in ["from_unit", "from_port", "to_unit", "to_port"]:
		if not _valid_text(pipe[key]):
			return _error(tr("facility_data.validate_pipe.error"))
	if pipe.from_unit == pipe.to_unit:
		return _error(tr("facility_data.validate_pipe.error_2"))
	if not units_by_id.has(pipe.from_unit) or not units_by_id.has(pipe.to_unit):
		return _error(tr("facility_data.validate_pipe.error_3"))
	var from_ports: Dictionary = TYPES[units_by_id[pipe.from_unit].type].ports
	var to_ports: Dictionary = TYPES[units_by_id[pipe.to_unit].type].ports
	if not from_ports.has(pipe.from_port) or not to_ports.has(pipe.to_port):
		return _error(tr("facility_data.validate_pipe.error_4"))
	var from: Dictionary = from_ports[pipe.from_port]
	var to: Dictionary = to_ports[pipe.to_port]
	if from.direction != "out" or to.direction != "in":
		return _error(tr("facility_data.validate_pipe.error_5"))
	if from.kind != to.kind:
		return _error(tr("facility_data.validate_pipe.error_6"))
	for previous: Dictionary in existing:
		if previous.to_unit == pipe.to_unit and previous.to_port == pipe.to_port:
			return _error(tr("facility_data.validate_pipe.error_7"))
	return {"ok": true}


func _id_exists(id: String) -> bool:
	for entries: Array in [layout.units, layout.pipes]:
		for entry: Dictionary in entries:
			if entry.id == id:
				return true
	return false


func _in_bounds(x: float, z: float) -> bool:
	return is_finite(x) and is_finite(z) and x >= MIN_X and x <= MAX_X and z >= MIN_Z and z <= MAX_Z


func _number(value: Variant) -> bool:
	return (value is int or value is float) and is_finite(float(value))


func _nonnegative_fields(value: Dictionary, fields: Array) -> bool:
	for key: String in fields:
		if not _number(value[key]) or float(value[key]) < 0.0:
			return false
	return true


func _keys_match(value: Dictionary, keys: Array) -> bool:
	return value.size() == keys.size() and value.has_all(keys)


func _valid_text(value: Variant) -> bool:
	if not value is String or value.is_empty() or value.strip_edges() != value:
		return false
	for index in range(value.length()):
		if value.unicode_at(index) < 32:
			return false
	return true


func _error(message: String) -> Dictionary:
	return {"ok": false, "error": message}


func invalidate_results() -> void:
	process_session = null
	results = {}
	process_report = {}


func settings() -> Dictionary:
	return Conditions.defaults() if operating_conditions.is_empty() else operating_conditions.duplicate(true)


func unit_settings(id: String) -> Dictionary:
	var unit := get_unit(id)
	if unit.is_empty():
		return {}
	var config := settings()
	var value := Conditions.unit_defaults(unit.type, config.scale)
	value.merge(config.units.get(id, {}), true)
	return value


func set_condition(id: String, key: String, value: Variant) -> Dictionary:
	var candidate := settings()
	if not candidate.units.has(id):
		candidate.units[id] = {}
	candidate.units[id][key] = value
	var checked := Conditions.validate(candidate, layout)
	if not checked.ok:
		return checked
	operating_conditions = candidate
	invalidate_results()
	return {"ok": true}


func set_scale(scale: String) -> Dictionary:
	if scale not in Conditions.SCALES:
		return _error(tr("facility_data.set_scale.error"))
	var candidate := settings()
	var ratio: float = Conditions.LENGTH[scale] / Conditions.LENGTH[candidate.scale]
	candidate.fresh_water_kg_h *= pow(ratio, 3)
	# Volume-scaled feeds/fuel and area-scaled heat surfaces use the same physics.
	for id: String in candidate.units:
		for key: String in candidate.units[id]:
			if key.ends_with("kg_h"):
				candidate.units[id][key] *= pow(ratio, 3)
			elif key == "area_m2":
				candidate.units[id][key] *= pow(ratio, 2)
	candidate.scale = scale
	var checked := Conditions.validate(candidate, layout)
	if not checked.ok:
		return checked
	operating_conditions = candidate
	invalidate_results()
	return {"ok": true}


func accept_process(response: Dictionary) -> Dictionary:
	if not response.get("ok", false):
		invalidate_results()
		return response
	var snapshot: Variant = response.get("snapshot")
	if not snapshot is Dictionary or not snapshot.get("metrics") is Dictionary or not snapshot.get("streams") is Dictionary or not snapshot.get("units") is Dictionary:
		invalidate_results()
		return _error(tr("facility_data.accept_process.error"))
	var metrics: Dictionary = snapshot.metrics
	var positive := ["product_kg_h", "fuel_kw", "purge_kg_h", "fuel_kg_h", "wastewater_kg_h", "co2_kg_h", "equipment_cost", "fuel_cost_h"]
	if not metrics.has_all(positive) or not _nonnegative_fields(metrics,positive):
		invalidate_results()
		return _error(tr("facility_data.accept_process.error_2"))
	for key: String in ["purity", "recovery", "specific_energy_mj_kg", "revenue_h", "margin_h"]:
		if not metrics.has(key) or (metrics[key] != null and (not _number(metrics[key]) or (key != "margin_h" and metrics[key] < 0))):
			invalidate_results()
			return _error(tr("facility_data.accept_process.error_3"))
	if not response.get("balances") is Dictionary or not response.balances.get("overall") is Dictionary or not response.balances.get("units") is Dictionary or not response.get("warnings") is Array or not response.get("boundary_streams") is Dictionary:
		invalidate_results()
		return _error(tr("facility_data.accept_process.error_4"))
	# Keep M8's renderer DTO strict; additional public metrics stay in the report.
	var display: Dictionary = snapshot.duplicate(true)
	for pipe: Dictionary in layout.pipes:
		if not display.streams.has(pipe.id):
			continue
		var stream: Dictionary = display.streams[pipe.id]
		var actual: String = str(stream.main_component)
		# M8 main_component is a palette key. Exact dominant species remains
		# in process_report.snapshot, displayed in the selected pipe details.
		if actual.begins_with("NaCl"):
			stream.main_component = "NaCl"
		elif get_unit(pipe.from_unit).type == "purge" or pipe.from_port == "mother_liquor":
			stream.main_component = "bittern"
		elif actual.begins_with("H2O"):
			stream.main_component = "brine" if get_unit(pipe.from_unit).type in ["intake", "clarifier", "evaporator", "crystallizer"] else "water"
	display.metrics = {}
	for key: String in ["product_kg_h", "fuel_kw", "purge_kg_h"]:
		display.metrics[key] = snapshot.metrics.get(key, -1)
	var checked := apply_results(display)
	if checked.ok:
		process_report = response.duplicate(true)
	else:
		invalidate_results()
	return checked


func solve_process() -> Dictionary:
	if not ClassDB.class_exists("ProcessSession"):
		return _error(tr("facility_data.solve_process.error"))
	var session: RefCounted = ClassDB.instantiate("ProcessSession")
	var response: Dictionary = session.solve_layout(JSON.stringify(layout), JSON.stringify(settings()))
	var accepted := accept_process(response)
	if accepted.ok:
		process_session = session
	return response if accepted.ok else accepted


func create_standard() -> void:
	create_demo()
	layout = {"schema_version": 1, "units": [], "pipes": []}
	_next_unit = 1
	_next_pipe = 1
	var types := ["intake", "clarifier", "evaporator", "crystallizer", "centrifuge", "evaporator", "crystallizer", "centrifuge", "washer", "dryer", "purge"]
	var positions := [Vector2(-30,-40), Vector2(0,-40), Vector2(40,-40), Vector2(80,-40), Vector2(120,-40), Vector2(120,0), Vector2(80,0), Vector2(40,0), Vector2(0,0), Vector2(-30,0), Vector2(80,40)]
	for index in range(types.size()):
		add_unit(types[index], positions[index].x, positions[index].y, 180 if index in [6,7,8,9] else 0)
	for index in range(1, 10):
		connect_ports("u%d" % index, "mother_liquor" if index == 5 else "out", "u%d" % (index+1), "in")
	connect_ports("u8", "mother_liquor", "u11", "in")
	connect_ports("u11", "out", "u6", "recycle")
	operating_conditions = Conditions.defaults()
	operating_conditions.units = {"u3": {"water_removal_fraction": 0.9}, "u5": {"retained_liquid_fraction": 0.001}}
	invalidate_results()
