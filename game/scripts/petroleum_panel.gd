extends VBoxContainer
## PET1b (docs/process/PET1b.md, docs/design/pet1b-screens.md): the 「油」
## section of the 資源の調査 map mode,
## under the mines' and works' sections: looking at the selected point
## (observation, geological map), the results near it, drilling at it, the
## region's boreholes and wells, and the beds found. The native session keeps
## the rules and returns numbers and codes only; this panel builds the lines.
## The map's marks are drawn by region_map.gd from the same `petroleum_in`.
const View = preload("res://scripts/research_notebook.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const NEAR_NOTE_M := 600.0
const NEAR_MAP_M := 2000.0
const SHOWN_NOTES := 3
const SHOWN_HOLES := 8
const DEPTH_MIN := 10
const DEPTH_DEFAULT := 300
const RATE_MIN := 0.5
const RATE_MAX := 500.0
const RATE_DEFAULT := 4.0

const BED_KEYS := {"oil_shale": "pet.bed.oil_shale", "cannel_coal": "pet.bed.cannel_coal"}
const STATUS_KEYS := {"running": "regional_inventory.refresh.running", "paused": "factory_operation.status.paused",
	"reassembling": "factory_operation.status.reassembling", "stopped_funds": "factory_operation.status.stopped_funds",
	"exhausted": "pet.status.exhausted"}
const HOLE_KEYS := {"drilling": "pet.hole.drilling", "analysing": "pet.hole.analysing",
	"abandoned": "pet.hole.abandoned"}
const RESULT_KEYS := {"dry": "pet.result.dry", "water": "pet.result.water", "gas": "pet.result.gas",
	"oil": "pet.result.oil"}
const ERROR_KEYS := {"not_on_land": "pet.error.not_on_land", "invalid_depth": "pet.error.invalid_depth",
	"not_discovered": "pet.error.not_discovered", "results_pending": "pet.error.results_pending",
	"no_oil": "pet.error.no_oil", "already_working": "pet.error.already_working",
	"invalid_rate": "RUST_COMMON_ERROR_DATA", "unknown_facility": "RUST_COMMON_ERROR_DATA",
	"factory_site": "pet.error.factory_site"}

signal changed

var heading: Label
var signs_line: Label
var observe_button: Button
var map_button: Button
var results: VBoxContainer
var depth_spin: SpinBox
var drill_quote: Label
var drill_start: Button
var drill_error: Label
var holes_box: VBoxContainer
var beds_box: VBoxContainer
var result: Label
## The last `petroleum_in` of the shown region.
var data: Dictionary = {}
## The rates typed in the beds' inputs, by bed id (kept across redraws).
var bed_rates: Dictionary = {}


func _init() -> void:
	name = "PetroleumPanel"
	add_theme_constant_override("separation", 8)
	heading = View.label(tr("pet.panel.heading"), "SectionTitle")
	heading.name = "PetroleumHeading"
	add_child(heading)
	signs_line = View.label(tr("pet.panel.signs"), "NoteLabel", true)
	signs_line.name = "PetroleumSigns"
	add_child(signs_line)
	observe_button = View.button(self, "", observe)
	observe_button.name = "PetroleumObserve"
	map_button = View.button(self, "", draw_map)
	map_button.name = "PetroleumMapButton"
	results = _box("PetroleumResults")
	add_child(View.label(tr("pet.drill.heading"), "SectionTitle"))
	var row := View.row(self)
	row.add_theme_constant_override("separation", 8)
	var label := View.label(tr("pet.drill.depth"), "")
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(label)
	depth_spin = _spin(row, "PetroleumDrillDepth", DEPTH_MIN, 600, 10, DEPTH_DEFAULT, "m")
	depth_spin.value_changed.connect(func(_value: float): _render_drill_quote())
	drill_quote = View.label("", "", true)
	drill_quote.name = "PetroleumDrillQuote"
	add_child(drill_quote)
	drill_start = View.button(self, tr("pet.drill.start"), start_drill)
	drill_start.name = "PetroleumDrillStart"
	drill_error = View.label("", "DangerLabel", true)
	drill_error.name = "PetroleumDrillError"
	add_child(drill_error)
	holes_box = _box("PetroleumHoles")
	beds_box = _box("PetroleumBeds")
	result = View.label("", "MutedLabel", true)
	result.name = "PetroleumResult"
	add_child(result)
	result.visible = false
	var note := View.label(tr("pet.panel.note"), "MutedLabel", true)
	note.name = "PetroleumNote"
	add_child(note)


func _box(node_name: String) -> VBoxContainer:
	var box := VBoxContainer.new()
	box.name = node_name
	box.add_theme_constant_override("separation", 6)
	add_child(box)
	return box


func _spin(parent: Control, node_name: String, low: float, high: float, step: float, value: float, suffix: String) -> SpinBox:
	var spin := SpinBox.new()
	spin.name = node_name
	spin.min_value = low
	spin.max_value = high
	spin.step = step
	spin.value = value
	spin.suffix = " " + suffix
	spin.custom_minimum_size = Vector2(110, 28)
	parent.add_child(spin)
	return spin


func session() -> RefCounted:
	return SandboxWorkspace.session


## The catalog sentence of a refusal `{"error": {"kind": "petroleum", …}}`;
## any other refusal carries the catalog text the native session chose.
static func error_text(refused: Dictionary) -> String:
	var error: Dictionary = refused.get("error", {})
	var code := str(error.get("code", "")) if str(error.get("kind", "")) == "petroleum" else ""
	if code == "funds":
		return str(TranslationServer.translate("mine.error.funds")) % Bar.grouped(str(int(error.get("required", 0))))
	if ERROR_KEYS.has(code):
		return str(TranslationServer.translate(ERROR_KEYS[code]))
	return str(error.get("message", TranslationServer.translate("region.result.text")))


func refresh() -> void:
	if session() == null or not SandboxWorkspace.active: return
	data = session().call("petroleum_in", RegionWorkspace.session, RegionWorkspace.region)
	if not data.get("ok", false):
		_show_error(data)
		return
	signs_line.visible = bool(data.get("signs", false))
	observe_button.text = tr("pet.observe.button") % int(data.get("analysis_days", 2))
	var mapping: Dictionary = data.get("mapping", {})
	map_button.text = tr("pet.map.button") % [Bar.grouped(str(int(mapping.get("silver", 0)))),
		int(mapping.get("days", 0)) + int(data.get("analysis_days", 2))]
	depth_spin.max_value = float(data.get("max_depth_m", 600))
	_render_results()
	_render_drill_quote()
	_render_holes()
	_render_beds()


func _clear(box: Control) -> void:
	for child in box.get_children():
		box.remove_child(child)
		child.queue_free()


func _line(box: Control, text: String, variation: String = "") -> Label:
	var line := View.label(text, variation, true)
	box.add_child(line)
	return line


static func _at(item: Dictionary) -> Vector2:
	var p: Dictionary = item.get("position", item.get("center", {}))
	return Vector2(float(p.get("x_m", 0)), float(p.get("z_m", 0)))


static func _km(value: float) -> String:
	return "%.1f" % (value / 1000.0)


## Whole kilograms with the game's thousands separator (「1,235 kg」).
static func _whole(value: float) -> String:
	return Bar.grouped("%.0f" % value)


static func _reading(r: Dictionary, digits: int) -> Array:
	return [String.num(float(r.get("value", 0)), digits), String.num(float(r.get("uncertainty", 0)), digits)]


## 「比重」: the bridge gives kg/m³; the line shows the ratio to water
## (0.801), the water taken as 1,000 kg/m³.
static func _gravity(r: Dictionary) -> Array:
	return ["%.3f" % (float(r.get("value", 0)) / 1000.0), "%.3f" % (float(r.get("uncertainty", 0)) / 1000.0)]


## The notes taken near the selected point and the maps that cover it,
## newest first.
func _render_results() -> void:
	_clear(results)
	var known: Dictionary = data.get("known", {})
	var at: Vector2 = RegionWorkspace.selected
	var shown := 0
	var notes: Array = known.get("notes", []).duplicate()
	notes.reverse()
	for note: Dictionary in notes:
		var p := _at(note)
		if shown >= SHOWN_NOTES or at.distance_to(p) > NEAR_NOTE_M: continue
		shown += 1
		_line(results, tr("pet.note.header") % [_km(p.x), _km(p.y), int(note.day)], "MonoLabel")
		var findings: Variant = note.get("findings")
		if not findings is Array:
			_line(results, tr("pet.note.pending") % int(note.due_day), "WarningLabel")
		elif (findings as Array).is_empty():
			_line(results, tr("pet.note.nothing"), "MutedLabel")
		else:
			for finding: Dictionary in findings:
				_line(results, finding_text(finding))
	var maps: Array = known.get("maps", []).duplicate()
	maps.reverse()
	for sheet: Dictionary in maps:
		var p := _at(sheet)
		if at.distance_to(p) > NEAR_MAP_M: continue
		_line(results, tr("pet.map.header") % [_km(p.x), _km(p.y), int(sheet.day)], "MonoLabel")
		var found: Variant = sheet.get("result")
		if not found is Dictionary:
			_line(results, tr("pet.map.pending") % int(sheet.due_day), "WarningLabel")
			break
		var anticlines: Array = found.get("anticlines", [])
		if anticlines.is_empty():
			_line(results, tr("pet.map.no_anticline"), "MutedLabel")
		for fold: Dictionary in anticlines:
			var q := _at(fold)
			_line(results, tr("pet.map.anticline") % [_km(q.x), _km(q.y), int(fold.radius_m),
				roundi(float(fold.depth_min_m)), roundi(float(fold.depth_max_m))])
		for outcrop: Dictionary in found.get("outcrops", []):
			var q := _at(outcrop)
			_line(results, tr("pet.map.outcrop") % [tr(BED_KEYS.get(str(outcrop.bed), "")), _km(q.x), _km(q.y)])
		# The newest map over the point is enough.
		break


static func finding_text(finding: Dictionary) -> String:
	match str(finding.get("type", "")):
		"outcrop":
			return str(TranslationServer.translate("pet.note.outcrop")) % ([str(TranslationServer.translate(BED_KEYS.get(str(finding.bed), "")))]
				+ _reading(finding.oil_l_per_t, 0) + _reading(finding.ammonium_sulfate_kg_per_t, 0) + _reading(finding.residue_percent, 1))
		"oil_seep":
			return str(TranslationServer.translate("pet.note.oil_seep")) % (_gravity(finding.density_kg_per_m3) + _reading(finding.sulfur_percent, 2))
		"bitumen":
			return str(TranslationServer.translate("pet.note.bitumen")) % _reading(finding.bitumen_percent, 1)
		"gas_seep":
			return str(TranslationServer.translate("pet.note.gas_seep"))
	return ""


func observe() -> Dictionary:
	return _command("observe_petroleum_in", _point_args(), "pet.result.observing")


func draw_map() -> Dictionary:
	return _command("map_petroleum_in", _point_args(), "pet.result.mapping")


func _point_args() -> Array:
	var at: Vector2 = RegionWorkspace.selected
	return [roundi(at.x), roundi(at.y)]


## A command of the native session on the shown region. `done_key` is the line
## after success, with the result's days.
func _command(method: String, args: Array, done_key: String = "") -> Dictionary:
	var call_args: Array = [RegionWorkspace.session, RegionWorkspace.region]
	call_args.append_array(args)
	var done: Dictionary = session().callv(method, call_args)
	if not done.get("ok", false):
		_show_error(done)
		return done
	result.text = tr(done_key) % int(done.get("result_days", 0)) if not done_key.is_empty() else ""
	result.theme_type_variation = "MutedLabel"
	result.visible = not result.text.is_empty()
	RegionWorkspace.refresh_view()
	SandboxWorkspace.changed.emit()
	changed.emit()
	refresh()
	return done


func _render_drill_quote() -> void:
	if session() == null or not SandboxWorkspace.active: return
	var args := _point_args()
	var quote: Dictionary = session().call("quote_drill_in", RegionWorkspace.session, RegionWorkspace.region, args[0], args[1], depth_spin.value)
	var ok: bool = quote.get("ok", false)
	drill_quote.visible = ok
	drill_start.disabled = not ok
	drill_error.visible = not ok
	drill_error.text = "" if ok else error_text(quote)
	if ok:
		drill_quote.text = tr("pet.drill.quote") % [Bar.grouped(str(int(quote.setup_silver))),
			Bar.grouped(str(int(quote.metres_silver))), int(quote.days), int(quote.crew),
			Bar.grouped(str(int(quote.wages_per_day) + int(quote.fuel_per_day)))]


func start_drill() -> Dictionary:
	var args := _point_args()
	args.append(depth_spin.value)
	return _command("start_drill_in", args)


func _change(id: int, action: String) -> Dictionary:
	return _command("change_petroleum_in", [id, action])


func _action(box: Control, text: String, node_name: String, action: Callable) -> Button:
	var button := View.button(box, text, action)
	button.name = node_name
	return button


func _status_lines(box: Control, item: Dictionary) -> void:
	var code := str(item.get("status", ""))
	_line(box, tr(STATUS_KEYS.get(code, "mine.status.stopped")), "MonoLabel")
	if code == "stopped_funds":
		_line(box, tr("factory_operation.reason.operating_funds"), "WarningLabel")
	elif code == "reassembling" and item.get("reassembly_until") != null:
		_line(box, tr("factory_operation.reason.reassembling") % int(item.reassembly_until), "NoteLabel")


## The region's boreholes, newest first, with their rigs and wells.
func _render_holes() -> void:
	_clear(holes_box)
	var holes: Array = data.get("known", {}).get("holes", []).duplicate()
	holes.reverse()
	for index in mini(holes.size(), SHOWN_HOLES):
		var hole: Dictionary = holes[index]
		var id := int(hole.id)
		var p := _at(hole)
		_line(holes_box, tr("pet.hole.line") % [id, _km(p.x), _km(p.y), roundi(float(hole.drilled_m)),
			roundi(float(hole.target_depth_m))], "MonoLabel")
		var state := str(hole.get("state", ""))
		if state != "reported":
			_line(holes_box, tr(HOLE_KEYS.get(state, "pet.hole.drilling")), "NoteLabel")
		if state == "analysing":
			_line(holes_box, tr("pet.note.pending") % int(hole.due_day), "WarningLabel")
		for rig: Dictionary in data.get("rigs", []):
			if int(rig.hole_id) == id:
				_status_lines(holes_box, rig)
				_action(holes_box, tr("pet.drill.cancel"), "PetroleumCancel%d" % id, _change.bind(int(rig.rig_id), "cancel_drill"))
		if state != "reported": continue
		_line(holes_box, tr(RESULT_KEYS.get(str(hole.result), "pet.result.dry")))
		if hole.get("flow_test_kg_per_day") != null:
			var flow: Dictionary = hole.flow_test_kg_per_day
			_line(holes_box, tr("pet.hole.flow_test") % [_whole(float(flow.value)), _whole(float(flow.uncertainty))])
		if hole.get("crude") != null:
			var crude: Dictionary = hole.crude
			_line(holes_box, tr("pet.hole.crude") % (_gravity(crude.density_kg_per_m3) + _reading(crude.sulfur_percent, 2)))
			if bool(crude.get("wax_on_cooling", false)):
				_line(holes_box, tr("pet.hole.wax"))
		if str(hole.result) != "oil": continue
		var well := _well(hole.get("well_id"))
		if well.is_empty():
			var quote: Dictionary = session().call("quote_well_in", RegionWorkspace.session, RegionWorkspace.region, id)
			if quote.get("ok", false):
				_line(holes_box, tr("pet.well.quote") % [Bar.grouped(str(int(quote.construction_silver))),
					int(quote.crew), Bar.grouped(str(int(quote.daily_silver)))])
				_action(holes_box, tr("pet.well.build"), "PetroleumWellBuild%d" % id, _command.bind("build_well_in", [id]))
			else:
				_line(holes_box, error_text(quote), "DangerLabel")
		else:
			_render_well(well)
	# Oil left in the tanks of removed wells.
	for tank: Dictionary in data.get("tanks", []):
		if _well(tank.get("well_id")).is_empty():
			var p := _at(tank)
			_line(holes_box, tr("pet.tank.left") % [_km(p.x), _km(p.y), "%.1f" % float(tank.t)])
			_send_button(holes_box, "PetroleumTankSend%d" % int(tank.well_id), "crude", int(tank.well_id), float(tank.t))


func _well(well_id: Variant) -> Dictionary:
	if well_id == null: return {}
	for well: Dictionary in data.get("wells", []):
		if int(well.well_id) == int(well_id):
			return well
	return {}


func _render_well(well: Dictionary) -> void:
	var id := int(well.well_id)
	_status_lines(holes_box, well)
	_line(holes_box, tr("pet.well.output") % [_whole(float(well.last_oil_kg)), _whole(float(well.last_water_kg)),
		"%.1f" % float(well.produced_oil_t)])
	for tank: Dictionary in data.get("tanks", []):
		if int(tank.well_id) == id:
			_line(holes_box, tr("pet.well.tank") % ("%.1f" % float(tank.t)))
			_send_button(holes_box, "PetroleumWellSend%d" % id, "crude", id, float(tank.t))
	var buttons := View.row(holes_box)
	var paused := str(well.get("status", "")) == "paused"
	_action(buttons, tr("factory_operation.button.resume") if paused else tr("factory_operation.button.pause"),
		("PetroleumWellResume%d" if paused else "PetroleumWellPause%d") % id,
		_change.bind(id, "resume_well" if paused else "pause_well"))
	_action(buttons, tr("mine.button.remove"), "PetroleumWellRemove%d" % id, _confirm_remove.bind(id, "remove_well"))


func _render_beds() -> void:
	_clear(beds_box)
	var beds: Array = data.get("known", {}).get("beds", [])
	if beds.is_empty(): return
	_line(beds_box, tr("pet.pit.heading"), "SectionTitle")
	for bed: Dictionary in beds:
		var id := int(bed.bed_id)
		var p := _at(bed)
		_line(beds_box, tr("pet.pit.bed") % [tr(BED_KEYS.get(str(bed.bed), "")), _km(p.x), _km(p.y)], "MonoLabel")
		var pit := _pit(bed.get("pit_id"))
		var row := View.row(beds_box)
		var label := View.label(tr("mine.panel.rate"), "")
		label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_child(label)
		var value := float(bed_rates.get(id, RATE_DEFAULT))
		if not pit.is_empty() and not bed_rates.has(id):
			var change: Variant = pit.get("rate_change")
			value = float((change as Dictionary).t_per_day) if change is Dictionary else float(pit.t_per_day)
		var spin := _spin(row, "PetroleumPitRate%d" % id, RATE_MIN, RATE_MAX, 0.5, value, tr("mine.panel.unit"))
		if pit.is_empty():
			var quote_line := _line(beds_box, "")
			var build := _action(beds_box, tr("pet.pit.build"), "PetroleumPitBuild%d" % id, func():
				_command("build_pit_in", [id, spin.value]))
			var update := func(typed: float):
				bed_rates[id] = typed
				var quote: Dictionary = session().call("quote_pit_in", RegionWorkspace.session, RegionWorkspace.region, id, typed)
				var ok: bool = quote.get("ok", false)
				build.disabled = not ok
				quote_line.theme_type_variation = "" if ok else "DangerLabel"
				quote_line.text = tr("pet.pit.quote") % [Bar.grouped(str(int(quote.construction_silver))),
					int(quote.crew), Bar.grouped(str(int(quote.daily_silver)))] if ok else error_text(quote)
			spin.value_changed.connect(update)
			update.call(value)
			continue
		var pit_id := int(pit.pit_id)
		_action(row, tr("mine.rate.apply"), "PetroleumPitApply%d" % id, func():
			var typed := spin.value
			bed_rates.erase(id)
			_command("set_pit_rate_in", [pit_id, typed]))
		spin.value_changed.connect(func(typed: float): bed_rates[id] = typed)
		_status_lines(beds_box, pit)
		var pile := 0.0
		for item: Dictionary in data.get("piles", []):
			if int(item.pit_id) == pit_id:
				pile = float(item.t)
		_line(beds_box, tr("pet.pit.output") % ["%.1f" % float(pit.mined_t), "%.1f" % pile])
		_send_button(beds_box, "PetroleumPitSend%d" % pit_id, "rock", pit_id, pile)
		var buttons := View.row(beds_box)
		var paused := str(pit.get("status", "")) == "paused"
		_action(buttons, tr("factory_operation.button.resume") if paused else tr("factory_operation.button.pause"),
			("PetroleumPitResume%d" if paused else "PetroleumPitPause%d") % id,
			_change.bind(pit_id, "resume_pit" if paused else "pause_pit"))
		_action(buttons, tr("mine.button.remove"), "PetroleumPitRemove%d" % id, _confirm_remove.bind(pit_id, "remove_pit"))


func _pit(pit_id: Variant) -> Dictionary:
	if pit_id == null: return {}
	for pit: Dictionary in data.get("pits", []):
		if int(pit.pit_id) == int(pit_id):
			return pit
	return {}


## PET1c-2: 「実験台へ送る」 under a tank or pile that holds something.
func _send_button(box: Control, node_name: String, kind: String, id: int, tonnes: float) -> void:
	if tonnes <= 0.0: return
	var bench: GDScript = load("res://scripts/petroleum_lab_panel.gd")
	_action(box, tr("petroleum_lab.send"), node_name, func():
		bench.open_send_dialog(self, RegionWorkspace.region, kind, id, tonnes * 1000.0, _sent.bind()))


func _sent(reply: Dictionary) -> void:
	var bench: GDScript = load("res://scripts/petroleum_lab_panel.gd")
	var ok: bool = reply.get("ok", false)
	result.text = str(bench.sent_text(reply) if ok else bench.send_error_text(reply))
	result.theme_type_variation = "MutedLabel" if ok else "DangerLabel"
	result.visible = true
	changed.emit()
	refresh()


## 「撤去」 of a well or pit (the oil and rock stay where they are).
func _confirm_remove(id: int, action: String) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "PetroleumRemoveConfirmation"
	dialog.title = tr("mine.button.remove")
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = tr("pet.confirm.remove")
	dialog.get_ok_button().text = tr("mine.button.remove")
	dialog.get_cancel_button().text = tr("mine.panel.cancel")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		_change(id, action)
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(520, 160))
	return dialog


func _show_error(refused: Dictionary) -> void:
	result.text = error_text(refused)
	result.theme_type_variation = "DangerLabel"
	result.visible = true
