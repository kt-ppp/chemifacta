extends VBoxContainer
## NUC1S (docs/design/nuc1-nuclear.md, 「核の画面の文言」): the radiation bench
## 「放射能」. A Control of its own, so that the 「化学の実験」 screen can take
## it as one tab. Three columns as the other benches': detectors and samples
## (left), operations, readings and the exposure record (centre), the research
## notebook (right, the shared `StudyColumn`). The native NuclearSession owns
## the bench and returns readings with their uncertainties: never the true
## count rate or the amount of a nuclide.

const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const SavedText = preload("res://scripts/saved_text.gd")

const KEY := "radiation"
const DAY_S := 86400.0
const DETECTORS := ["electroscope", "ionization_chamber", "geiger_counter"]
const DETECTOR_NAMES := {"electroscope": "nuc_panel.detector.electroscope", "ionization_chamber": "nuc_panel.detector.ionization_chamber", "geiger_counter": "nuc_panel.detector.geiger_counter"}
const UNIT_NAMES := {
	"per_second": "nuc_panel.unit.per_second", "PerSecond": "nuc_panel.unit.per_second",
	"volt_per_second": "nuc_panel.unit.volt_per_second", "VoltPerSecond": "nuc_panel.unit.volt_per_second",
	"ampere": "nuc_panel.unit.ampere", "Ampere": "nuc_panel.unit.ampere",
}
## The elements a separation may carry into the solid.
const ELEMENTS := ["U", "Th", "Pa", "Ac", "Ra", "Po", "Bi", "Pb"]
const ABSORBERS := {"paper": "nuc_panel.absorber.paper", "card": "nuc_panel.absorber.card", "aluminium_foil": "nuc_panel.absorber.aluminium_foil"}
const REFUSALS := {
	"measure.not_equipped": "nuc_panel.refusal.not_equipped", "measure.unknown_instrument": "nuc_panel.refusal.not_equipped",
	"measure.invalid_parameter": "nuc_panel.refusal.input", "measure.dead_time_saturated": "nuc_panel.refusal.dead_time",
	"measure.count_window_too_long": "nuc_panel.refusal.window", "measure.insufficient_data": "nuc_panel.refusal.points",
	"measure.unknown_sample": "nuc_panel.refusal.unknown_sample", "measure.lot": "nuc_panel.refusal.unknown_sample",
	"measure.sample_exists": "nuc_panel.refusal.sample_exists", "measure.invalid_exposure": "nuc_panel.refusal.exposure",
	"nuclear.out_of_scope": "nuc_panel.refusal.out_of_scope", "nuclear.invalid_amount": "nuc_panel.refusal.amount",
	"nuclear.insufficient": "nuc_panel.refusal.insufficient", "nuclear.invalid_duration": "nuc_panel.refusal.duration",
	"radiochem.invalid_input": "nuc_panel.refusal.input", "radiochem.missing_material": "nuc_panel.refusal.material",
	"radiochem.data": "nuc_panel.refusal.data",
}
## What a value out of range names.
const RANGES := {
	"gap": "nuc_panel.range.gap", "absorber": "nuc_panel.range.absorber", "source_fraction": "nuc_panel.range.source_fraction",
	"voltage": "nuc_panel.range.voltage", "live_time": "nuc_panel.range.live_time", "alpha_energy": "nuc_panel.range.alpha_energy",
	"absorbers": "nuc_panel.range.absorbers", "count": "nuc_panel.range.count", "gamma_high_z_absorber": "nuc_panel.range.absorber",
	"gamma_energy": "nuc_panel.range.gamma_energy", "points": "nuc_panel.range.points",
}
const ACTIONS := {
	"install": "nuc_panel.op.install", "receive": "nuc_panel.op.receive", "separate": "nuc_panel.op.separate",
	"measure": "nuc_panel.op.measure", "background": "nuc_panel.op.background", "wait": "nuc_panel.op.wait", "fit": "nuc_panel.op.fit",
}
const OPERATIONS := {
	"InstallNuclearDetector": "nuc_panel.op.install", "ReceiveNuclearSample": "nuc_panel.op.receive",
	"SeparateNuclearSample": "nuc_panel.op.separate", "MeasureNuclearSample": "nuc_panel.op.measure",
	"MeasureNuclearBackground": "nuc_panel.op.background", "WaitNuclear": "nuc_panel.op.wait", "FitNuclearHalfLife": "nuc_panel.op.fit",
}
const TARGETS := ["count", "half_life"]

var session: RefCounted
var status: Label
var pending_line: Label
var detector_list: VBoxContainer
var sample_list: VBoxContainer
var detector_choice: OptionButton
var sample_choice: OptionButton
var inputs: Dictionary = {}
var element_checks: Dictionary = {}
var absorber_checks: Dictionary = {}
var floor_check: CheckBox
var results: VBoxContainer
var exposure_box: VBoxContainer
var records: VBoxContainer
var target_choice: OptionButton
var study_column: StudyColumn
var _operations_scroll: ScrollContainer
var _target := "count"
var _working := false
var _preparing: Label
var _pending_text := ""
var _shown_results := ""


func _ready() -> void:
	add_theme_constant_override("separation", 8)
	size_flags_vertical = Control.SIZE_EXPAND_FILL
	session = NotebookWorkspace.ensure_radiation()
	session.open_bench()
	var body := View.row(self)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	_build_samples(body)
	_build_operations(body)
	_build_notebook(body)
	status = View.label("", "DangerLabel", true)
	status.name = "NucStatus"
	add_child(status)
	SandboxWorkspace.changed.connect(_world_changed)
	refresh()


func _world_changed() -> void:
	if is_inside_tree() and not _working: refresh()


func _bench() -> Dictionary:
	var bench: Variant = session.get_state().get("bench")
	return bench if bench is Dictionary else {}


func keep_names() -> Array:
	return ["NucNotebookScroll", "NucSamplesScroll", "NucOperationsScroll"]


# --- names and lines -----------------------------------------------------------

static func _t(key: String) -> String:
	return str(TranslationServer.translate(key))


static func sample_name(tag: String, number: Variant) -> String:
	var n := int(number) if number != null else 0
	match tag:
		"uranium": return "U %d" % n
		"thorium": return "Th %d" % n
		"solid": return _t("nuc_panel.sample.solid") % n
		"liquid": return _t("nuc_panel.sample.liquid") % n
	return tag


## The name of a stored record's sample (`nuc-uranium-1`); empty for any other.
static func vessel_name(id: String) -> String:
	if not id.begins_with("nuc-"): return ""
	var rest := id.substr(4)
	var dash := rest.rfind("-")
	if dash <= 0 or not rest.substr(dash + 1).is_valid_int(): return ""
	return sample_name(rest.substr(0, dash), int(rest.substr(dash + 1)))


static func instrument_name(id: String) -> String:
	var code := id.trim_prefix("nuc-").replace("-", "_")
	return _t(DETECTOR_NAMES[code]) if DETECTOR_NAMES.has(code) else id


## Three significant figures; very small and very large with a power of ten.
static func number_text(value: float, digits: int = 3) -> String:
	if value == 0.0 or not is_finite(value): return "0"
	var magnitude := absf(value)
	if magnitude >= 0.001 and magnitude < 100000.0: return View.significant(value, digits)
	var power := int(floor(log(magnitude) / log(10.0)))
	var mantissa := value / pow(10.0, power)
	if absf(mantissa) >= 9.995:
		mantissa /= 10.0
		power += 1
	# No bundled font has the superscript minus.
	if power < 0: return "%.*f×10^−%d" % [digits - 1, mantissa, -power]
	const RAISED := {"0": "⁰", "1": "¹", "2": "²", "3": "³", "4": "⁴", "5": "⁵", "6": "⁶", "7": "⁷", "8": "⁸", "9": "⁹"}
	var raised := ""
	for digit in str(power): raised += str(RAISED[digit])
	return "%.*f×10%s" % [digits - 1, mantissa, raised]


## A length of time in the unit that reads best for `like` (itself, unless it
## is another time's uncertainty: both then read in the same unit).
static func time_text(seconds: float, like: float = NAN, digits: int = 3) -> String:
	var magnitude := absf(seconds if is_nan(like) else like)
	if magnitude >= 730.0 * DAY_S: return _t("nuc_panel.time.years") % number_text(seconds / (365.25 * DAY_S), digits)
	if magnitude >= 2.0 * DAY_S: return _t("nuc_panel.input.days") % number_text(seconds / DAY_S, digits)
	if magnitude >= 7200.0: return _t("nuc_panel.time.hours") % number_text(seconds / 3600.0, digits)
	return _t("nuc_panel.time.seconds") % number_text(seconds, digits)


static func _with_unit(value: float, unit: String) -> String:
	return "%s %s" % [number_text(value), _t(UNIT_NAMES[unit])] if UNIT_NAMES.has(unit) else number_text(value)


## A stored reading of a detector: a count, or a fitted half-life.
static func reading_line(reading: Dictionary, _vessel: String = "") -> String:
	var value := float(reading.get("value", 0.0))
	var uncertainty := float(reading.get("standard_uncertainty", reading.get("uncertainty", 0.0)))
	var unit := str(reading.get("unit", ""))
	if unit in ["Second", "second"]:
		return _t("nuc_panel.reading.half_life") % time_text(value) + "　" + _t("nuc_panel.reading.uncertainty") % time_text(uncertainty, value, 2)
	return _t("nuc_panel.reading.value") % _with_unit(value, unit) + "　" + _t("nuc_panel.reading.uncertainty") % number_text(uncertainty, 2)


# --- the left column -----------------------------------------------------------

func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ceramics_panel.column.samples"), 250)
	var scroll := View.scrollbox(frame)
	scroll.name = "NucSamplesScroll"
	var left := View.column(scroll)
	left.add_theme_constant_override("separation", 5)
	var description := View.label(tr("nuc_panel.description"), "NoteLabel", true)
	description.name = "NucDescription"
	left.add_child(description)
	detector_list = View.column(left)
	detector_list.name = "NucDetectors"
	sample_list = View.column(left)
	sample_list.name = "NucSamples"
	left.add_child(HSeparator.new())
	for note: String in ["nuc_panel.note.random", "nuc_panel.note.geiger", "nuc_panel.note.background"]:
		left.add_child(View.label(tr(note), "MutedLabel", true))


func _render_sources() -> void:
	var bench := _bench()
	View.clear(detector_list)
	for code: String in bench.get("detectors", []):
		detector_list.add_child(View.label(tr(DETECTOR_NAMES[code]), "MonoLabel", true))
	View.clear(sample_list)
	var keep: Variant = View.value(sample_choice)
	sample_choice.clear()
	for item: Dictionary in bench.get("samples", []):
		var shown := sample_name(str(item.tag), item.get("number"))
		var line := View.label(shown, "MonoLabel", true)
		line.name = "NucSample_%s" % str(item.id)
		sample_list.add_child(line)
		View.add_option(sample_choice, shown, str(item.id))
	if keep != null: View.choose(sample_choice, keep)
	if sample_choice.selected < 0 and sample_choice.item_count > 0: sample_choice.select(sample_choice.item_count - 1)


# --- the centre column ---------------------------------------------------------

## A titled number whose title (one `%s` or `%d`) follows the value.
func _field(parent: Control, key: String, title: String, minimum: float, maximum: float, step: float, initial: float) -> SpinBox:
	var spin := View.number(parent, "", minimum, maximum, step, initial)
	spin.name = "Nuc_" + key
	var text: Label = spin.get_parent().get_child(0)
	var show_value := func(value: float) -> void:
		text.text = title % (int(round(value)) if title.contains("%d") else String.num(value, 6))
	show_value.call(spin.value)
	spin.value_changed.connect(show_value)
	inputs[key] = spin
	return spin


func _check(parent: Control, text: String, node_name: String) -> CheckBox:
	var check := CheckBox.new()
	check.name = node_name
	check.text = text
	parent.add_child(check)
	return check


func _button(parent: Control, kind: String, node_name: String) -> void:
	View.button(parent, tr(ACTIONS[kind]), run_step.bind(kind)).name = node_name


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("ferm2_panel.operations"), 430)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_operations_scroll = View.scrollbox(frame)
	_operations_scroll.name = "NucOperationsScroll"
	var centre := View.column(_operations_scroll)
	centre.add_theme_constant_override("separation", 6)
	pending_line = View.label("", "WarningLabel", true)
	pending_line.name = "NucPending"
	pending_line.visible = false
	centre.add_child(pending_line)

	detector_choice = View.option(centre, tr("elec_panel.instrument_section"))
	detector_choice.name = "NucDetector"
	for code: String in DETECTORS:
		View.add_option(detector_choice, tr(DETECTOR_NAMES[code]), code)
	View.choose(detector_choice, "geiger_counter")
	_button(centre, "install", "NucRun_install")
	centre.add_child(HSeparator.new())

	_field(centre, "age_years", tr("nuc_panel.input.age"), 0.0, 4.5e9, 1.0, 10000000.0)
	_field(centre, "uranium_mol", tr("nuc_panel.input.uranium"), 0.000001, 10.0, 0.000001, 0.001)
	View.button(centre, tr("nuc_panel.op.receive"), run_step.bind("receive_uranium")).name = "NucRun_receive_uranium"
	_field(centre, "thorium_mol", tr("nuc_panel.input.thorium"), 0.000001, 10.0, 0.000001, 0.001)
	View.button(centre, tr("nuc_panel.op.receive"), run_step.bind("receive_thorium")).name = "NucRun_receive_thorium"
	centre.add_child(HSeparator.new())

	sample_choice = View.option(centre, tr("organic_panel.name.sample"))
	sample_choice.name = "NucSample"
	centre.add_child(View.label(tr("nuc_panel.separate.elements"), "MutedLabel", true))
	var elements := HFlowContainer.new()
	centre.add_child(elements)
	for symbol: String in ELEMENTS:
		element_checks[symbol] = _check(elements, symbol, "NucElement_" + symbol)
	_button(centre, "separate", "NucRun_separate")
	centre.add_child(HSeparator.new())

	_field(centre, "seconds", tr("nuc_panel.input.seconds"), 1.0, 1000000.0, 1.0, 600.0)
	_field(centre, "gap_cm", tr("nuc_panel.input.gap"), 0.0, 50.0, 0.1, 0.5)
	centre.add_child(View.label(tr("nuc_panel.range.absorber"), "MutedLabel"))
	var absorbers := HFlowContainer.new()
	centre.add_child(absorbers)
	for code: String in ABSORBERS:
		absorber_checks[code] = _check(absorbers, tr(ABSORBERS[code]), "NucAbsorber_" + code)
	_field(centre, "voltage_v", tr("nuc_panel.input.voltage"), 0.0, 2000.0, 10.0, 300.0)
	var line := View.row(centre)
	_button(line, "measure", "NucRun_measure")
	_button(line, "background", "NucRun_background")
	centre.add_child(HSeparator.new())

	_field(centre, "days", tr("nuc_panel.input.days"), 0.01, 100000.0, 0.01, 1.0)
	_button(centre, "wait", "NucRun_wait")
	floor_check = _check(centre, tr("nuc_panel.fit.floor"), "NucFloor")
	_button(centre, "fit", "NucRun_fit")
	centre.add_child(HSeparator.new())
	results = View.column(centre)
	results.name = "NucResults"
	results.add_theme_constant_override("separation", 4)
	centre.add_child(HSeparator.new())
	exposure_box = View.column(centre)
	exposure_box.name = "NucExposure"
	exposure_box.add_theme_constant_override("separation", 3)


func _chosen(choice: OptionButton) -> String:
	var value: Variant = View.value(choice)
	return str(value) if value != null else ""


## The step of `kind` as the session reads it.
func step_of(kind: String) -> Dictionary:
	var number := func(key: String) -> float: return (inputs[key] as SpinBox).value
	var step := {"kind": kind}
	match kind:
		"install":
			step["instrument"] = _chosen(detector_choice)
		"receive_uranium", "receive_thorium":
			var stock := kind.trim_prefix("receive_")
			return {"kind": "receive", "stock": stock, "mol": number.call(stock + "_mol"), "age_years": number.call("age_years")}
		"separate":
			step["sample"] = _chosen(sample_choice)
			step["precipitate"] = ELEMENTS.filter(func(symbol: String): return element_checks[symbol].button_pressed)
		"measure", "background":
			step["instrument"] = _chosen(detector_choice)
			if kind == "measure": step["sample"] = _chosen(sample_choice)
			step["seconds"] = number.call("seconds")
			step["gap_cm"] = number.call("gap_cm")
			step["voltage_v"] = number.call("voltage_v")
			step["absorbers"] = ABSORBERS.keys().filter(func(code: String): return absorber_checks[code].button_pressed)
		"wait":
			step["days"] = number.call("days")
		"fit":
			step["instrument"] = _chosen(detector_choice)
			step["sample"] = _chosen(sample_choice)
			step["with_floor"] = floor_check.button_pressed
	return step


# --- research work -------------------------------------------------------------

func run_step(kind: String) -> Dictionary:
	var text := JSON.stringify([step_of(kind)])
	var action := "nuc_" + ("receive" if kind.begins_with("receive_") else kind)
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
	if code == "measure.out_of_range":
		var detail := str(error.get("detail", ""))
		if detail == "electroscope_discharged": return _t("nuc_panel.refusal.discharged")
		if detail == "sample_amount": return _t("nuc_panel.refusal.amount")
		if detail == "sample_age": return _t("nuc_panel.refusal.duration")
		return _t("nuc_panel.refusal.range") % _t(RANGES.get(detail, "nuc_panel.range.points"))
	if REFUSALS.has(code): return _t(REFUSALS[code])
	return str(error.get("message", ""))


func _worked(response: Dictionary) -> void:
	refresh()
	status.text = "" if response.get("ok", false) else refusal_text(response)


# --- the notebook --------------------------------------------------------------

func _build_notebook(parent: Control) -> void:
	var frame := View.panel(parent, tr("recovery_panel.ready.label_10"), 300)
	var scroll := View.scrollbox(frame)
	scroll.name = "NucNotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)
	study_column = StudyColumn.new({
		"names": {"claim": "NucClaim", "add": "NucAddClaim", "predicted": "NucPredicted", "tolerance": "NucTolerance", "predict": "NucPredict", "role": "NucEvidenceRole", "link": "NucEvidence", "stage": "NucStage", "limits": "NucLimits"},
		"claim_id": _claim_id,
		"set_claim": func(id: int): session.set_claim(id),
		"result": _notebook_result,
		"own": record_is_own,
		"source": evidence_source,
		"line": func(measured: Dictionary): return reading_line(measured),
		"number": number_spec("count"),
	})
	study_column.build(right)
	target_choice = OptionButton.new()
	target_choice.name = "NucPredictTarget"
	target_choice.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_child(target_choice)
	View.add_option(target_choice, tr("nuc_panel.detector.geiger_counter"), "count")
	View.add_option(target_choice, tr("saved_text.radiation.fit"), "half_life")
	target_choice.item_selected.connect(func(_i: int): select_target(str(View.value(target_choice))))
	right.move_child(target_choice, study_column.predicted_label.get_index())
	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = "NucRecords"
	records.add_theme_constant_override("separation", 6)


## The prediction's inputs: a count rate of the counter, or a half-life in
## days. Its stored statement is the claim's own sentence.
func number_spec(target: String) -> Dictionary:
	var statement := func(_v: float) -> String: return str(study_column.claim_item().get("statement", ""))
	if target == "half_life":
		return {"spin": {"min": 0.001, "max": 100000.0, "step": 0.001, "value": 3.6}, "tolerance": {"min": 0.001, "max": 1000.0, "step": 0.001, "value": 0.2},
			"label": func(v: float): return _t("nuc_panel.reading.half_life") % (_t("nuc_panel.input.days") % String.num(v, 3)), "statement": statement,
			"unit": func(): return "Second", "scale": func(): return DAY_S}
	return {"spin": {"min": 0.0, "max": 100000.0, "step": 0.1, "value": 10.0}, "tolerance": {"min": 0.1, "max": 10000.0, "step": 0.1, "value": 1.0},
		"label": func(v: float): return _t("nuc_panel.reading.value") % ("%s %s" % [String.num(v, 1), _t("nuc_panel.unit.per_second")]), "statement": statement,
		"unit": func(): return "PerSecond", "scale": func(): return 1.0}


func select_target(target: String) -> void:
	if target not in TARGETS: return
	_target = target
	View.choose(target_choice, target)
	study_column.spec["number"] = number_spec(target)
	StudyColumn.configure(study_column.predicted, study_column.spec.number.spin)
	StudyColumn.configure(study_column.tolerance, study_column.spec.number.tolerance)
	study_column.render()


func _claim_id() -> int:
	var id: Variant = session.get_state().get("claim")
	return int(id) if id != null else 0


func _notebook_result(response: Dictionary) -> Dictionary:
	refresh()
	status.text = "" if response.get("ok", false) else str(response.get("error", {}).get("message", ""))
	return response


static func record_is_own(record: Dictionary) -> bool:
	var method := str(record.metadata.get("method", ""))
	if method.begins_with(SavedText.WORK_PANEL_NAME.format({"panel": KEY, "action": ""})): return true
	return method in [SavedText.RADIATION_MEASURE, SavedText.RADIATION_BACKGROUND, SavedText.RADIATION_SEPARATE, SavedText.RADIATION_FIT]


## The newest record's reading of what the prediction names.
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var wanted_unit := "Second" if _target == "half_life" else "PerSecond"
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_own(record): continue
		for step_index in range(record.steps.size() - 1, -1, -1):
			var step: Dictionary = record.steps[step_index]
			if step.operation is Dictionary and step.operation.has("MeasureNuclearBackground"): continue
			var measured: Array = step.report.get("measurements", [])
			for datum in measured.size():
				if str(measured[datum].get("unit", "")) == wanted_unit:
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
	study_column.render()


# --- the readings and the exposure record --------------------------------------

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
	_render_exposure(bench.get("exposure", {}))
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


func _step_lines(step: Dictionary) -> void:
	var kind := str(step.kind)
	var head: Array[String] = []
	if step.get("instrument") != null: head.append(tr(DETECTOR_NAMES[str(step.instrument)]))
	if step.get("sample") != null: head.append(sample_name(str(step.sample.tag), step.sample.get("number")))
	if kind == "separate":
		head.append("%s → %s ／ %s" % [", ".join(PackedStringArray(step.elements)), sample_name(str(step.solid.tag), step.solid.get("number")), sample_name(str(step.liquid.tag), step.liquid.get("number"))])
	if kind == "wait": head.append(tr("nuc_panel.input.days") % number_text(float(step.days)))
	_add(results, "　".join(PackedStringArray(head)), "MutedLabel")
	var reading: Variant = step.get("reading")
	if not reading is Dictionary: return
	_add(results, reading_line(reading), "MonoLabel")
	if kind == "fit":
		if step.get("chi2_per_dof") != null:
			_add(results, tr("nuc_panel.reading.chi2") % number_text(float(step.chi2_per_dof)) + "　" + tr("nuc_panel.reading.used") % int(step.used), "MonoLabel")
		return
	var parts: Array[String] = []
	if step.get("counts") != null: parts.append(tr("nuc_panel.reading.counts") % int(round(float(step.counts))))
	if step.get("live_s") != null: parts.append(tr("nuc_panel.reading.live") % number_text(float(step.live_s)))
	_add(results, "　".join(PackedStringArray(parts)), "MonoLabel")
	if step.get("net") != null:
		_add(results, tr("nuc_panel.reading.background") % number_text(float(step.background)) + "　" + tr("nuc_panel.reading.net") % [number_text(float(step.net)), number_text(float(step.net_uncertainty), 2)], "MonoLabel")


func _render_results(bench: Dictionary) -> void:
	View.clear(results)
	for batch: Dictionary in bench.get("batches", []):
		var kind := str(batch.action).trim_prefix("nuc_")
		_add(results, tr(ACTIONS[kind]) if ACTIONS.has(kind) else "", "SectionTitle")
		for step: Dictionary in batch.steps:
			_step_lines(step)


func _render_exposure(exposure: Dictionary) -> void:
	View.clear(exposure_box)
	_add(exposure_box, tr("nuc_panel.exposure.title"), "SectionTitle")
	var entries: Array = exposure.get("entries", [])
	if not entries.is_empty():
		var grid := GridContainer.new()
		grid.name = "NucExposureEntries"
		grid.columns = 5
		grid.add_theme_constant_override("h_separation", 10)
		exposure_box.add_child(grid)
		for key: String in ["nuc_panel.exposure.worker", "nuc_panel.exposure.place", "nuc_panel.exposure.start", "nuc_panel.exposure.duration"]:
			grid.add_child(View.label(tr(key), "MutedLabel"))
		grid.add_child(Control.new())
		for entry: Dictionary in entries:
			grid.add_child(View.label(tr("nuc_panel.exposure.experimenter"), "MonoLabel"))
			grid.add_child(View.label(tr("nuc_panel.exposure.bench"), "MonoLabel"))
			grid.add_child(View.label(time_text(float(entry.start_s)), "MonoLabel"))
			grid.add_child(View.label(time_text(float(entry.duration_s)), "MonoLabel"))
			grid.add_child(View.label(tr("nuc_panel.exposure.rate") % number_text(float(entry.msv_per_h), 1), "MonoLabel"))
	var total := View.label(tr("nuc_panel.exposure.year") % number_text(float(exposure.get("year_msv", 0.0)), 2), "NoteLabel", true)
	total.name = "NucExposureYear"
	exposure_box.add_child(total)
	if exposure.get("over_limit", false): _add(exposure_box, tr("nuc_panel.exposure.over"), "DangerLabel")
	var note := View.label(tr("nuc_panel.exposure.note"), "MutedLabel", true)
	note.name = "NucExposureNote"
	exposure_box.add_child(note)
