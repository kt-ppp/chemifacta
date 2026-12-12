extends VBoxContainer
## ELEC4S (docs/design/elec1-electrochemistry.md, 「ELEC4 の画面の文言」): the
## tab 「アルミニウム」 of the electricity screen. Three columns as the other
## benches': materials and cells (left), operations and results (centre), the
## research notebook (right, the shared `StudyColumn`). The native
## AluminiumSession owns the bench and returns only codes, readings and what is
## seen: never the bath's composition.

const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const SavedText = preload("res://scripts/saved_text.gd")

const KEY := "aluminium"
const KG_STEP := 0.001
const MATERIALS := {
	"cryolite": "al_panel.material.cryolite", "aluminium_fluoride": "al_panel.material.aluminium_fluoride",
	"fluorspar": "al_panel.material.fluorspar", "alumina": "al_panel.material.alumina",
	"carbon_anode": "salt_panel.name.carbon_anode", "used_anode": "salt_panel.name.carbon_anode",
	"bath": "al_panel.material.bath", "metal": "al_panel.material.aluminium", "sample": "organic_panel.name.sample",
}
const LOOKS := {
	"white_powder": "al_panel.look.white_powder", "pale_glassy_grains": "al_panel.look.pale_glassy_grains",
	"black_carbon_block": "al_panel.look.black_carbon_block", "grey_white_heap": "al_panel.look.grey_white_heap",
	"glowing_molten": "al_panel.look.glowing_molten", "silver_metal": "al_panel.look.silver_metal",
	"bubbling": "al_panel.look.bubbling", "fuming": "al_panel.look.fuming", "sparking": "al_panel.look.sparking",
}
## `SmelterLook` and `SmelterStop` of a stored record, as the session's codes.
const STORED_LOOKS := {
	"WhitePowder": "white_powder", "PaleGlassyGrains": "pale_glassy_grains", "BlackCarbonBlock": "black_carbon_block",
	"GreyWhiteHeap": "grey_white_heap", "GlowingMolten": "glowing_molten", "SilverMetal": "silver_metal",
}
const STORED_STOPS := {"AnodeEffect": "anode_effect", "Frozen": "frozen", "TooHot": "too_hot", "AnodeConsumed": "anode_consumed", "RatioRange": "ratio_range"}
const STOPS := {
	"anode_effect": "al_panel.stop.anode_effect", "frozen": "al_panel.stop.frozen", "too_hot": "al_panel.stop.too_hot",
	"anode_consumed": "al_panel.stop.anode_consumed", "ratio_range": "al_panel.stop.ratio_range",
}
const REFUSALS := {
	"short": "elec_panel.refusal.short", "occupied": "elec_panel.refusal.occupied_or_collector",
	"current_limit": "elec_panel.refusal.current_limit", "invalid_setting": "elec_panel.refusal.invalid_setting",
}
## The buttons, by the step kind (the work's action key is `al_<kind>`).
const ACTIONS := {
	"prepare_bath": "al_panel.op.prepare_bath", "assemble": "al_panel.op.assemble", "heat": "al_panel.op.heat",
	"run": "al_panel.op.run", "feed": "al_panel.op.feed", "tap": "al_panel.op.tap", "sample": "al_panel.op.sample",
	"assay_alumina": "al_panel.op.assay_alumina", "assay_ratio": "al_panel.op.assay_ratio",
	"observe": "ceramics_panel.observe", "disassemble": "elec_panel.disassemble",
}
const OPERATIONS := {
	"PrepareSmelterBath": "al_panel.op.prepare_bath", "AssembleSmelter": "al_panel.op.assemble",
	"HeatSmelter": "al_panel.op.heat", "RunSmelter": "al_panel.op.run", "FeedSmelter": "al_panel.op.feed",
	"TapSmelterMetal": "al_panel.op.tap", "SampleSmelterBath": "al_panel.op.sample",
	"AssaySmelterBath": "saved_text.aluminium.assay",
}
## What a prediction may be about, and the instrument that reads it.
const TARGETS := ["voltage", "alumina", "ratio"]
const TARGET_INSTRUMENTS := {"voltage": "elec-voltmeter", "alumina": "al-assay-alumina", "ratio": "al-assay-ratio"}

var session: RefCounted
var status: Label
var pending_line: Label
var container_list: VBoxContainer
var cell_choice: OptionButton
var bath_choice: OptionButton
var feed_choice: OptionButton
var sample_choice: OptionButton
var look_choice: OptionButton
var target_choice: OptionButton
var inputs: Dictionary = {}
var results: VBoxContainer
var records: VBoxContainer
var study_column: StudyColumn
var _operations_scroll: ScrollContainer
var _target := "voltage"
var _working := false
var _preparing: Label
var _pending_text := ""
var _shown_results := ""
var _lot_items: Array = []


func _ready() -> void:
	add_theme_constant_override("separation", 8)
	session = NotebookWorkspace.ensure_aluminium()
	session.open_bench()
	var body := View.row(self)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	_build_samples(body)
	_build_operations(body)
	_build_notebook(body)
	status = View.label("", "DangerLabel", true)
	status.name = "AlStatus"
	add_child(status)
	SandboxWorkspace.changed.connect(_world_changed)
	refresh()


func _world_changed() -> void:
	if is_inside_tree() and not _working: refresh()


func _state() -> Dictionary:
	return session.get_state()


func _bench() -> Dictionary:
	var bench: Variant = _state().get("bench")
	return bench if bench is Dictionary else {}


func _limits() -> Dictionary:
	var limits: Variant = _state().get("limits")
	return limits if limits is Dictionary else {}


func keep_names() -> Array:
	return ["AlNotebookScroll", "AlSamplesScroll", "AlOperationsScroll"]


# --- names and lines -----------------------------------------------------------

static func container_name(tag: String, number: Variant) -> String:
	if tag == "cell":
		return "%s %d" % [_t("salt_panel.section.cell"), int(number)]
	var name := _t(MATERIALS[tag]) if MATERIALS.has(tag) else tag
	return name if number == null else "%s %d" % [name, int(number)]


## The name of a stored record's container (`al-bath-1`); empty for any other.
static func vessel_name(id: String) -> String:
	if not id.begins_with("al-"): return ""
	var rest := id.substr(3)
	var dash := rest.rfind("-")
	if dash > 0 and rest.substr(dash + 1).is_valid_int():
		return container_name(rest.substr(0, dash), int(rest.substr(dash + 1)))
	return container_name(rest.replace("-", "_"), null)


static func _t(key: String) -> String:
	return str(TranslationServer.translate(key))


static func look_line(name: String, codes: Array) -> String:
	var seen: Array[String] = []
	for code: String in codes:
		if LOOKS.has(code): seen.append(_t(LOOKS[code]))
	if seen.is_empty(): return ""
	return _t("fertilizer_panel.observation.line") % [name, "／".join(PackedStringArray(seen))]


## What a stored record's observation of the smelter says.
static func seen_text(name: String, seen: Dictionary) -> String:
	if seen.has("SmelterLot"):
		return look_line(name, [STORED_LOOKS.get(str(seen.SmelterLot.look), "")])
	if seen.has("SmelterCell"):
		var cell: Dictionary = seen.SmelterCell
		var codes: Array = [STORED_LOOKS.get(str(cell.bath), "")]
		if cell.get("metal_pad", false): codes.append("silver_metal")
		for code: String in ["bubbling", "fuming", "sparking"]:
			if cell.get(code, false): codes.append(code)
		return look_line(name, codes)
	if seen.has("SmelterEvent"):
		var stop := str(STORED_STOPS.get(str(seen.SmelterEvent.get("RunStopped", "")), ""))
		return _t(STOPS[stop]) if STOPS.has(stop) else ""
	return ""


static func reading_line(reading: Dictionary, _vessel: String = "") -> String:
	var value := float(reading.get("value", 0.0))
	var uncertainty := float(reading.get("standard_uncertainty", 0.0))
	match str(reading.get("instrument", "")):
		"al-assay-alumina":
			return _t("al_panel.reading.alumina") % ("%.2f ± %.2f" % [value * 100.0, uncertainty * 100.0])
		"al-assay-ratio":
			return _t("al_panel.reading.ratio") % ("%.3f ± %.3f" % [value, uncertainty])
		"elec-voltmeter":
			return _t("al_panel.reading.voltage") % ("%.3f ± %.3f" % [value, uncertainty])
		"elec-ammeter":
			return _t("al_panel.reading.current") % ("%.2f ± %.2f" % [value, uncertainty])
		"elec-thermometer":
			return _t("al_panel.reading.temperature") % int(round(value - 273.15))
	return "%s %s" % [View.instrument_name(str(reading.get("instrument", ""))), View.quantity_text(reading)]


# --- the left column -----------------------------------------------------------

func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ceramics_panel.column.samples"), 250)
	var scroll := View.scrollbox(frame)
	scroll.name = "AlSamplesScroll"
	var left := View.column(scroll)
	left.add_theme_constant_override("separation", 5)
	var description := View.label(tr("al_panel.description"), "NoteLabel", true)
	description.name = "AlDescription"
	left.add_child(description)
	container_list = View.column(left)
	container_list.name = "AlContainers"
	container_list.add_theme_constant_override("separation", 3)
	left.add_child(HSeparator.new())
	for note: String in ["al_panel.note.ratio", "al_panel.note.anode_effect", "al_panel.note.heating", "al_panel.note.fume"]:
		left.add_child(View.label(tr(note), "MutedLabel", true))


func _render_sources() -> void:
	var bench := _bench()
	_lot_items = bench.get("lots", [])
	View.clear(container_list)
	for item: Dictionary in _lot_items:
		var line := View.label("%s　%s" % [container_name(str(item.tag), item.get("number")), tr("ferm2_panel.set.kg") % ("%.3f" % float(item.kg))], "MonoLabel", true)
		line.name = "AlContainer_%s" % str(item.id)
		container_list.add_child(line)
	for item: Dictionary in bench.get("cells", []):
		var line := View.label(container_name("cell", item.get("number")), "MonoLabel", true)
		line.name = "AlContainer_%s" % str(item.id)
		container_list.add_child(line)
	_fill(bath_choice, _lot_items, ["bath"])
	_fill(feed_choice, _lot_items, ["alumina", "cryolite", "aluminium_fluoride", "fluorspar"])
	_fill(sample_choice, _lot_items, ["sample"])
	_fill(look_choice, _lot_items, [])
	_fill(cell_choice, bench.get("cells", []), [])


## Refill a choice, keeping what was chosen; a new container is taken up when
## nothing was.
func _fill(choice: OptionButton, items: Array, tags: Array) -> void:
	var keep: Variant = View.value(choice)
	choice.clear()
	for item: Dictionary in items:
		if tags.is_empty() or str(item.tag) in tags:
			View.add_option(choice, container_name(str(item.tag), item.get("number")), str(item.id))
	if keep != null: View.choose(choice, keep)
	if choice.selected < 0 and choice.item_count > 0: choice.select(choice.item_count - 1)


# --- the centre column ---------------------------------------------------------

## A titled number: `key` names the input, `title` is a text with one `%s` (or
## `%d`) that follows the value.
func _field(parent: Control, key: String, title: String, minimum: float, maximum: float, step: float, initial: float, integer: bool = false) -> SpinBox:
	var digits := clampi(int(ceil(-log(step) / log(10.0) - 1e-9)), 0, 4)
	var spin := View.number(parent, "", minimum, maximum, step, initial)
	spin.name = "Al_" + key
	var text: Label = spin.get_parent().get_child(0)
	var show_value := func(value: float) -> void:
		var shown: Variant = int(round(value)) if integer else String.num(value, digits)
		text.text = title % shown if title.contains("%") else title
	show_value.call(spin.value)
	spin.value_changed.connect(show_value)
	inputs[key] = spin
	return spin


func _choice(parent: Control, title: String, node_name: String) -> OptionButton:
	var choice := View.option(parent, title)
	choice.name = node_name
	choice.clip_text = true
	choice.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	return choice


func _button(parent: Control, kind: String, node_name: String) -> void:
	View.button(parent, tr(ACTIONS[kind]), run_step.bind(kind)).name = node_name


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("ferm2_panel.operations"), 430)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_operations_scroll = View.scrollbox(frame)
	_operations_scroll.name = "AlOperationsScroll"
	var centre := View.column(_operations_scroll)
	centre.add_theme_constant_override("separation", 6)
	pending_line = View.label("", "WarningLabel", true)
	pending_line.name = "AlPending"
	pending_line.visible = false
	centre.add_child(pending_line)
	var limits := _limits()
	var gap: Array = limits.get("gap_cm", [1.0, 10.0, 3.0])
	var sample_kg: Array = limits.get("sample_kg", [0.005, 0.1])

	for powder: Array in [["cryolite_kg", "cryolite", 5.0], ["aluminium_fluoride_kg", "aluminium_fluoride", 0.62], ["fluorspar_kg", "fluorspar", 0.35], ["alumina_kg", "alumina", 0.25]]:
		_field(centre, powder[0], tr(MATERIALS[powder[1]]), 0.0, 100.0, KG_STEP, powder[2]).suffix = "kg"
	_button(centre, "prepare_bath", "AlRun_prepare_bath")
	centre.add_child(HSeparator.new())

	bath_choice = _choice(centre, tr("al_panel.material.bath"), "AlBath")
	_field(centre, "bath_kg", tr("al_panel.material.bath"), 0.0, 100.0, KG_STEP, 6.2).suffix = "kg"
	_field(centre, "anode_kg", tr("salt_panel.name.carbon_anode"), 0.0, 100.0, KG_STEP, 2.0).suffix = "kg"
	_field(centre, "gap_cm", tr("al_panel.input.gap"), float(gap[0]), float(gap[1]), 0.1, float(gap[2]))
	_button(centre, "assemble", "AlRun_assemble")
	centre.add_child(HSeparator.new())

	cell_choice = _choice(centre, tr("salt_panel.section.cell"), "AlCell")
	_field(centre, "target_c", tr("al_panel.input.temperature"), 20.0, float(limits.get("target_c", 1100.0)), 1.0, 967.0, true)
	_button(centre, "heat", "AlRun_heat")
	_field(centre, "current_a", tr("al_panel.input.current"), 0.0, float(limits.get("current_a", 200.0)), 0.5, 40.0)
	_field(centre, "hours", tr("al_panel.input.hours"), 0.1, float(limits.get("hours", 48.0)), 0.1, 1.0)
	_button(centre, "run", "AlRun_run")
	feed_choice = _choice(centre, tr("al_panel.input.feed"), "AlFeedLot")
	_field(centre, "feed_kg", tr("ferm2_panel.field.kg"), 0.0, 100.0, KG_STEP, 0.1)
	_button(centre, "feed", "AlRun_feed")
	_button(centre, "tap", "AlRun_tap")
	_field(centre, "sample_kg", tr("ferm2_panel.field.kg"), float(sample_kg[0]), float(sample_kg[1]), KG_STEP, 0.02)
	_button(centre, "sample", "AlRun_sample")
	var line := View.row(centre)
	View.button(line, tr("ceramics_panel.observe"), run_step.bind("observe_cell")).name = "AlRun_observe_cell"
	_button(line, "disassemble", "AlRun_disassemble")
	centre.add_child(HSeparator.new())

	sample_choice = _choice(centre, tr("organic_panel.name.sample"), "AlSample")
	_button(centre, "assay_alumina", "AlRun_assay_alumina")
	_button(centre, "assay_ratio", "AlRun_assay_ratio")
	centre.add_child(HSeparator.new())
	look_choice = _choice(centre, tr("lab_bench.vessel_name.text"), "AlLookLot")
	_button(centre, "observe", "AlRun_observe")
	centre.add_child(HSeparator.new())
	results = View.column(centre)
	results.name = "AlResults"
	results.add_theme_constant_override("separation", 4)


## The step of `kind` as the session reads it.
func step_of(kind: String) -> Dictionary:
	var number := func(key: String) -> float: return (inputs[key] as SpinBox).value
	var chosen := func(choice: OptionButton) -> String:
		var value: Variant = View.value(choice)
		return str(value) if value != null else ""
	match kind:
		"prepare_bath":
			return {"kind": kind, "cryolite_kg": number.call("cryolite_kg"), "aluminium_fluoride_kg": number.call("aluminium_fluoride_kg"), "fluorspar_kg": number.call("fluorspar_kg"), "alumina_kg": number.call("alumina_kg")}
		"assemble":
			return {"kind": kind, "bath": chosen.call(bath_choice), "bath_kg": number.call("bath_kg"), "anode_kg": number.call("anode_kg"), "gap_cm": number.call("gap_cm")}
		"heat":
			return {"kind": kind, "cell": chosen.call(cell_choice), "target_c": number.call("target_c")}
		"run":
			return {"kind": kind, "cell": chosen.call(cell_choice), "current_a": number.call("current_a"), "hours": number.call("hours")}
		"feed":
			return {"kind": kind, "cell": chosen.call(cell_choice), "lot": chosen.call(feed_choice), "kg": number.call("feed_kg")}
		"tap", "disassemble":
			return {"kind": kind, "cell": chosen.call(cell_choice)}
		"sample":
			return {"kind": kind, "cell": chosen.call(cell_choice), "kg": number.call("sample_kg")}
		"assay_alumina", "assay_ratio":
			return {"kind": kind, "lot": chosen.call(sample_choice)}
		"observe_cell":
			return {"kind": "observe", "target": chosen.call(cell_choice)}
		"observe":
			return {"kind": kind, "target": chosen.call(look_choice)}
	return {"kind": kind}


# --- research work -------------------------------------------------------------

func run_step(kind: String) -> Dictionary:
	var text := JSON.stringify([step_of(kind)])
	var action := "al_" + ("observe" if kind == "observe_cell" else kind)
	if not Work.active():
		var worked: Dictionary = session.work_now(text)
		if worked.get("ok", false):
			worked = session.restore_json(str(worked.stages.back()), NotebookWorkspace.notebook)
		_worked(worked)
		return worked
	if SandboxWorkspace.background_compute:
		var begun := Work.start_request(session, KEY, "steps", [text], action, 1, func(response: Dictionary) -> void:
			_working = false
			if is_instance_valid(_preparing): _preparing.queue_free()
			_preparing = null
			if not is_inside_tree(): return
			Work.lock(self, false, keep_names())
			_worked(response))
		if begun.get("ok", false):
			_working = true
			Work.lock(self, true, keep_names())
			_preparing = Work.ResearchJobs.preparing_label(pending_line)
		else:
			status.text = refusal_text(begun)
		return begun
	var worked: Dictionary = session.work_now(text)
	if not worked.get("ok", false):
		_worked(worked)
		return worked
	var requested := SandboxWorkspace.research_request_panel(KEY, str(worked.before), worked.stages, action)
	if not requested.get("ok", false):
		requested["error"] = requested.get("error", {})
		requested.error["message"] = Work.ResearchJobs.refusal_text(requested)
	_worked(requested)
	return requested


static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	if REFUSALS.has(code): return _t(REFUSALS[code])
	if STOPS.has(code): return _t(STOPS[code])
	return str(error.get("message", ""))


func _worked(response: Dictionary) -> void:
	refresh()
	status.text = "" if response.get("ok", false) else refusal_text(response)


# --- the notebook --------------------------------------------------------------

func _build_notebook(parent: Control) -> void:
	var frame := View.panel(parent, tr("recovery_panel.ready.label_10"), 300)
	var scroll := View.scrollbox(frame)
	scroll.name = "AlNotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)
	study_column = StudyColumn.new({
		"names": {"claim": "AlClaim", "add": "AlAddClaim", "predicted": "AlPredicted", "tolerance": "AlTolerance", "predict": "AlPredict", "role": "AlEvidenceRole", "link": "AlEvidence", "stage": "AlStage", "limits": "AlLimits"},
		"claim_id": _claim_id,
		"set_claim": func(id: int): session.set_claim(id),
		"result": _notebook_result,
		"own": record_is_own,
		"source": evidence_source,
		"line": func(measured: Dictionary): return reading_line(measured),
		"number": number_spec("voltage"),
	})
	study_column.build(right)
	target_choice = OptionButton.new()
	target_choice.name = "AlPredictTarget"
	target_choice.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_child(target_choice)
	for target: String in TARGETS:
		View.add_option(target_choice, View.instrument_name(TARGET_INSTRUMENTS[target]), target)
	target_choice.item_selected.connect(func(_i: int): select_target(str(View.value(target_choice))))
	right.move_child(target_choice, study_column.predicted_label.get_index())
	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = "AlRecords"
	records.add_theme_constant_override("separation", 6)


## The prediction's inputs. Its stored statement is the claim's own sentence.
func number_spec(target: String) -> Dictionary:
	var statement := func(_v: float) -> String: return str(study_column.claim_item().get("statement", ""))
	match target:
		"alumina":
			return {"spin": {"min": 0.0, "max": 15.0, "step": 0.1, "value": 3.0}, "tolerance": {"min": 0.1, "max": 5.0, "step": 0.1, "value": 0.5},
				"label": func(v: float): return _t("al_panel.reading.alumina") % ("%.1f" % v), "statement": statement,
				"unit": func(): return "Fraction", "scale": func(): return 0.01}
		"ratio":
			return {"spin": {"min": 1.0, "max": 4.0, "step": 0.01, "value": 2.5}, "tolerance": {"min": 0.01, "max": 1.0, "step": 0.01, "value": 0.1},
				"label": func(v: float): return _t("al_panel.reading.ratio") % ("%.2f" % v), "statement": statement,
				"unit": func(): return "Ratio", "scale": func(): return 1.0}
	return {"spin": {"min": 0.0, "max": 40.0, "step": 0.01, "value": 4.5}, "tolerance": {"min": 0.01, "max": 5.0, "step": 0.01, "value": 0.3},
		"label": func(v: float): return _t("al_panel.reading.voltage") % ("%.2f" % v), "statement": statement,
		"unit": func(): return "Volt", "scale": func(): return 1.0}


func select_target(target: String) -> void:
	if target not in TARGETS: return
	_target = target
	View.choose(target_choice, target)
	study_column.spec["number"] = number_spec(target)
	StudyColumn.configure(study_column.predicted, study_column.spec.number.spin)
	StudyColumn.configure(study_column.tolerance, study_column.spec.number.tolerance)
	study_column.render()


func _claim_id() -> int:
	var id: Variant = _state().get("claim")
	return int(id) if id != null else 0


func _notebook_result(response: Dictionary) -> Dictionary:
	refresh()
	status.text = "" if response.get("ok", false) else str(response.get("error", {}).get("message", ""))
	return response


static func record_is_own(record: Dictionary) -> bool:
	var method := str(record.metadata.get("method", ""))
	if method.begins_with(SavedText.WORK_PANEL_NAME.format({"panel": KEY, "action": ""})): return true
	return method in [SavedText.ALUMINIUM_RUN, SavedText.ALUMINIUM_HEATING, SavedText.ALUMINIUM_BATH_ASSAY]


## The newest record's reading of what the prediction names.
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var wanted: String = TARGET_INSTRUMENTS[_target]
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_own(record): continue
		for step_index in range(record.steps.size() - 1, -1, -1):
			var measured: Array = record.steps[step_index].report.get("measurements", [])
			for datum in measured.size():
				if str(measured[datum].get("instrument", "")) == wanted:
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}}
	return {}


func _render_records() -> void:
	View.clear(records)
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null: return
	var dates: Dictionary = SandboxWorkspace.session.research_record_dates() if SandboxWorkspace.active and SandboxWorkspace.session != null else {}
	var listed: Array = notebook.get_state().get("records", []).filter(record_is_own)
	listed.reverse()
	for record: Dictionary in listed.slice(0, 6):
		var box := View.column(records)
		box.add_theme_constant_override("separation", 2)
		var id := int(record.metadata.id)
		box.add_child(View.label("#%d  %s" % [id, SavedText.display(record.metadata.get("method", ""))], "NoteLabel", true))
		var span: Variant = dates.get("records", {}).get(str(id))
		if span is Dictionary:
			box.add_child(View.label(tr("research_work.notebook.dates") % [int(span.started_day), int(span.completed_day)], "MutedLabel"))
		for step: Dictionary in record.steps:
			box.add_child(View.label(View.operation_text(step.operation), "MutedLabel", true))
			for reading: Dictionary in step.report.get("measurements", []):
				box.add_child(View.label(reading_line(reading), "MonoLabel", true))
			for seen: Dictionary in step.report.get("observations", []):
				var line := View.observation_text(seen.kind, str(seen.vessel))
				if not line.is_empty(): box.add_child(View.label(line, "NoteLabel", true))
	study_column.render()


# --- the results ---------------------------------------------------------------

func refresh() -> void:
	if session == null or status == null: return
	var job := Work.pending(KEY)
	Work.lock(self, not job.is_empty() or _working, keep_names())
	pending_line.text = Work.pending_text(job) if not job.is_empty() else ""
	pending_line.visible = not pending_line.text.is_empty()
	if not job.is_empty(): status.text = pending_line.text
	elif status.text == _pending_text: status.text = ""
	_pending_text = pending_line.text
	_render_sources()
	var bench := _bench()
	_render_results(bench)
	var snapshot := JSON.stringify(bench.get("batches"))
	if snapshot != _shown_results and not _shown_results.is_empty():
		_scroll_to_results.call_deferred()
	_shown_results = snapshot
	_render_records()


func _scroll_to_results() -> void:
	for _i in range(2):
		if not is_inside_tree(): return
		await get_tree().process_frame
	if is_instance_valid(_operations_scroll) and is_instance_valid(results):
		_operations_scroll.scroll_vertical = maxi(0, int(results.position.y) - 8)


func _add(parent: Control, text: String, variation: String) -> void:
	if not text.is_empty(): parent.add_child(View.label(text, variation, true))


func _render_results(bench: Dictionary) -> void:
	View.clear(results)
	for batch: Dictionary in bench.get("batches", []):
		var kind := str(batch.action).trim_prefix("al_")
		_add(results, tr(ACTIONS[kind]) if ACTIONS.has(kind) else "", "SectionTitle")
		for step: Dictionary in batch.steps:
			var set_to: Variant = step.get("set")
			if set_to is Dictionary:
				if set_to.has("gap_cm"): _add(results, tr("al_panel.input.gap") % ("%.1f" % float(set_to.gap_cm)), "MutedLabel")
				if set_to.has("target_c"): _add(results, tr("al_panel.input.temperature") % int(round(float(set_to.target_c))), "MutedLabel")
				if set_to.has("current_a"):
					_add(results, tr("al_panel.input.current") % ("%.1f" % float(set_to.current_a)) + "　" + tr("al_panel.input.hours") % ("%.1f" % float(set_to.hours)), "MutedLabel")
			for reading: Dictionary in step.get("readings", []):
				_add(results, reading_line(reading), "MonoLabel")
			for seen: Dictionary in step.get("seen", []):
				_add(results, look_line(container_name(str(seen.vessel.tag), seen.vessel.get("number")), seen.codes), "NoteLabel")
			if step.get("stop") != null and STOPS.has(str(step.stop)):
				_add(results, tr(STOPS[str(step.stop)]), "WarningLabel")
