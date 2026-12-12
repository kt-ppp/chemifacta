extends VBoxContainer
## ELEC4-5S (docs/design/elec1-electrochemistry.md, 「ELEC4-5 の画面の文言」): the
## tab 「電解の材料」 of the electricity screen. Three columns as the other
## benches': materials (left), operations and results (centre), the research
## notebook (right, the shared `StudyColumn`). The native PotMaterialsSession
## owns the bench and returns only codes, readings and what is seen: never a
## lot's composition. Every step with hydrogen fluoride carries its warning.

const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const UncertaintyText = preload("res://scripts/uncertainty_text.gd")

const KEY := "pot-materials"
const KG_STEP := 0.001
const MATERIALS := {
	"petroleum_coke": "potm_panel.material.petroleum_coke", "oven_coke": "potm_panel.material.oven_coke",
	"pitch": "potm_panel.material.pitch", "fluorspar": "potm_panel.material.fluorspar",
	"sulfuric_acid": "potm_panel.material.sulfuric_acid", "water": "potm_panel.material.water",
	"alumina": "potm_panel.material.alumina", "soda_ash": "potm_panel.material.soda_ash",
	"calcined": "potm_panel.look.calcined_coke", "green": "potm_panel.look.green_block",
	"anode": "salt_panel.name.carbon_anode", "acid": "potm_panel.material.hydrofluoric_acid",
	"residue": "potm_panel.look.residue", "liquor": "potm_panel.look.liquor",
	"cryolite": "potm_panel.material.cryolite", "fluoride": "potm_panel.material.aluminium_fluoride",
}
const LOOKS := {
	"raw_coke": "potm_panel.look.raw_coke", "calcined_coke": "potm_panel.look.calcined_coke",
	"pitch": "potm_panel.look.pitch", "green_block": "potm_panel.look.green_block",
	"underbaked_block": "potm_panel.look.underbaked_block", "anode": "potm_panel.look.anode",
	"fluorspar": "potm_panel.look.fluorspar", "sulfuric_acid": "potm_panel.look.sulfuric_acid",
	"hydrofluoric_acid": "potm_panel.look.hydrofluoric_acid", "residue": "potm_panel.look.residue",
	"liquor": "potm_panel.look.liquor", "cryolite": "potm_panel.look.cryolite",
	"aluminium_fluoride": "potm_panel.look.aluminium_fluoride",
}
## The appearances of a stored record, as the session's codes.
const STORED_LOOKS := {
	"RawCoke": "raw_coke", "CalcinedCoke": "calcined_coke", "Pitch": "pitch", "GreenBlock": "green_block",
	"UnderbakedBlock": "underbaked_block", "Anode": "anode", "Fluorspar": "fluorspar", "SulfuricAcid": "sulfuric_acid",
	"HydrofluoricAcid": "hydrofluoric_acid", "Residue": "residue", "Liquor": "liquor", "Cryolite": "cryolite",
	"AluminiumFluoride": "aluminium_fluoride",
}
## Containers the bench can look at (water, alumina and soda ash have no look).
const NO_LOOK := ["water", "alumina", "soda_ash"]
const REFUSALS := {
	"short": "elec_panel.refusal.short", "occupied": "elec_panel.refusal.occupied_or_collector",
	"invalid_setting": "elec_panel.refusal.invalid_setting",
}
## The buttons, by the step kind (the work's action key is `potm_<kind>`).
const ACTIONS := {
	"calcine": "potm_panel.op.calcine", "mix": "potm_panel.op.mix", "bake": "potm_panel.op.bake",
	"assay_carbon": "potm_panel.op.assay_carbon", "make_acid": "potm_panel.op.make_acid",
	"precipitate": "potm_panel.op.precipitate", "fluorinate": "potm_panel.op.fluorinate",
	"assay_solid": "potm_panel.op.assay_solid", "assay_acid": "potm_panel.op.assay_acid",
	"observe": "ceramics_panel.observe",
}
const OPERATIONS := {
	"CalcineCoke": "potm_panel.op.calcine", "MixAnodePaste": "potm_panel.op.mix", "BakeAnode": "potm_panel.op.bake",
	"AssayAnodeCarbon": "potm_panel.op.assay_carbon", "MakeHydrofluoricAcid": "potm_panel.op.make_acid",
	"PrecipitateCryolite": "potm_panel.op.precipitate", "FluorinateAlumina": "potm_panel.op.fluorinate",
	"AssayFluorideSolid": "potm_panel.op.assay_solid", "AssayHydrofluoricAcid": "potm_panel.op.assay_acid",
}
## What a prediction may be about (the analyses), by instrument.
const TARGETS := ["ash", "sulfur", "volatile", "cryolite", "aluminium_fluoride", "alumina", "hydrofluoric"]
const READING_KEYS := {"ash": "potm_panel.reading.ash", "sulfur": "potm_panel.reading.sulfur", "volatile": "potm_panel.reading.volatile", "cryolite": "potm_panel.reading.cryolite", "aluminium_fluoride": "potm_panel.reading.aluminium_fluoride", "alumina": "potm_panel.reading.alumina", "hydrofluoric": "potm_panel.reading.hydrofluoric"}
const NAME_KEYS := {"ash": "potm_panel.instrument.ash", "sulfur": "potm_panel.instrument.sulfur", "volatile": "potm_panel.instrument.volatile", "cryolite": "potm_panel.instrument.cryolite", "aluminium_fluoride": "potm_panel.instrument.aluminium_fluoride", "alumina": "potm_panel.instrument.alumina", "hydrofluoric": "potm_panel.instrument.hydrofluoric"}
const INSTRUMENTS := {
	"potm-assay-ash": "ash", "potm-assay-sulfur": "sulfur", "potm-assay-volatile": "volatile",
	"potm-assay-cryolite": "cryolite", "potm-assay-aluminium-fluoride": "aluminium_fluoride",
	"potm-assay-alumina": "alumina", "potm-assay-hydrofluoric": "hydrofluoric",
}

var session: RefCounted
var status: Label
var pending_line: Label
var container_list: VBoxContainer
var coke_choice: OptionButton
var filler_choice: OptionButton
var block_choice: OptionButton
var carbon_choice: OptionButton
var acid_choice: OptionButton
var solid_choice: OptionButton
var look_choice: OptionButton
var target_choice: OptionButton
var inputs: Dictionary = {}
var results: VBoxContainer
var records: VBoxContainer
var study_column: StudyColumn
var _operations_scroll: ScrollContainer
var _target := "ash"
var _working := false
var _preparing: Label
var _pending_text := ""
var _shown_results := ""


func _ready() -> void:
	add_theme_constant_override("separation", 8)
	session = NotebookWorkspace.ensure_pot_materials()
	session.open_bench()
	var body := View.row(self)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	_build_samples(body)
	_build_operations(body)
	_build_notebook(body)
	status = View.label("", "DangerLabel", true)
	status.name = "PotmStatus"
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
	return ["PotmNotebookScroll", "PotmSamplesScroll", "PotmOperationsScroll"]


# --- names and lines -----------------------------------------------------------

static func _t(key: String) -> String:
	return str(TranslationServer.translate(key))


static func container_name(tag: String, number: Variant) -> String:
	var name := _t(MATERIALS[tag]) if MATERIALS.has(tag) else tag
	return name if number == null else "%s %d" % [name, int(number)]


## The name of a stored record's container (`potm-green-1`, `potm-oven-coke`);
## empty for any other.
static func vessel_name(id: String) -> String:
	if not id.begins_with("potm-"): return ""
	var rest := id.substr(5)
	var dash := rest.rfind("-")
	if dash > 0 and rest.substr(dash + 1).is_valid_int():
		return container_name(rest.substr(0, dash), int(rest.substr(dash + 1)))
	return container_name(rest.replace("-", "_"), null)


static func look_line(name: String, code: String) -> String:
	if not LOOKS.has(code): return ""
	var line := _t("fertilizer_panel.observation.line") % [name, _t(LOOKS[code])]
	return line + _t("potm_panel.look.underbaked_note") if code == "underbaked_block" else line


## What a stored record's observation says.
static func seen_text(name: String, seen: Dictionary) -> String:
	var lot: Variant = seen.get("PotMaterialsLot")
	if not lot is Dictionary: return ""
	return look_line(name, str(STORED_LOOKS.get(str(lot.get("Carbon", lot.get("Fluoride", ""))), "")))


static func reading_line(reading: Dictionary) -> String:
	var instrument := str(reading.get("instrument", ""))
	if INSTRUMENTS.has(instrument):
		var value := float(reading.get("value", 0.0)) * 100.0
		var uncertainty := float(reading.get("standard_uncertainty", 0.0)) * 100.0
		if UncertaintyText.is_below(value, uncertainty):
			return "%s %s" % [_t(NAME_KEYS[INSTRUMENTS[instrument]]), UncertaintyText.not_detected(uncertainty, "%")]
		return _t(READING_KEYS[INSTRUMENTS[instrument]]) % ("%.1f ± %.1f" % [value, uncertainty])
	return "%s %s" % [View.instrument_name(instrument), View.quantity_text(reading)]


static func instrument_name(id: String) -> String:
	return _t(NAME_KEYS[INSTRUMENTS[id]]) if INSTRUMENTS.has(id) else id


# --- the left column -----------------------------------------------------------

func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ceramics_panel.column.samples"), 250)
	var scroll := View.scrollbox(frame)
	scroll.name = "PotmSamplesScroll"
	var left := View.column(scroll)
	left.add_theme_constant_override("separation", 5)
	var description := View.label(tr("potm_panel.description"), "NoteLabel", true)
	description.name = "PotmDescription"
	left.add_child(description)
	container_list = View.column(left)
	container_list.name = "PotmContainers"
	container_list.add_theme_constant_override("separation", 3)
	left.add_child(HSeparator.new())
	for note: String in ["potm_panel.note.underbaked", "potm_panel.note.ash"]:
		left.add_child(View.label(tr(note), "MutedLabel", true))


func _render_sources() -> void:
	var lots: Array = _bench().get("lots", [])
	View.clear(container_list)
	for item: Dictionary in lots:
		var line := View.label("%s　%s" % [container_name(str(item.tag), item.get("number")), tr("ferm2_panel.set.kg") % ("%.3f" % float(item.kg))], "MonoLabel", true)
		line.name = "PotmContainer_%s" % str(item.id)
		container_list.add_child(line)
	_fill(coke_choice, lots, ["petroleum_coke", "oven_coke"])
	_fill(filler_choice, lots, ["calcined"])
	_fill(block_choice, lots, ["green", "anode"])
	_fill(carbon_choice, lots, ["petroleum_coke", "oven_coke", "calcined", "green", "anode"])
	_fill(acid_choice, lots, ["acid"])
	_fill(solid_choice, lots, ["cryolite", "fluoride"])
	_fill(look_choice, lots.filter(func(item: Dictionary): return not str(item.tag) in NO_LOOK), [])


## Refill a choice, keeping what was chosen; the last container is taken up when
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
	spin.name = "Potm_" + key
	var text: Label = spin.get_parent().get_child(0)
	var show_value := func(value: float) -> void:
		var shown: Variant = int(round(value)) if integer else String.num(value, digits)
		text.text = title % shown if title.contains("%") else title
	show_value.call(spin.value)
	spin.value_changed.connect(show_value)
	inputs[key] = spin
	return spin


func _mass(parent: Control, key: String, material: String, initial: float) -> void:
	_field(parent, key, tr(MATERIALS[material]), 0.0, 100.0, KG_STEP, initial).suffix = "kg"


func _choice(parent: Control, title: String, node_name: String) -> OptionButton:
	var choice := View.option(parent, title)
	choice.name = node_name
	choice.clip_text = true
	choice.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	return choice


func _button(parent: Control, kind: String) -> void:
	View.button(parent, tr(ACTIONS[kind]), run_step.bind(kind)).name = "PotmRun_" + kind


func _hazard(parent: Control, node_name: String) -> void:
	var warning := View.label(tr("potm_panel.warning.hydrofluoric"), "DangerLabel", true)
	warning.name = node_name
	parent.add_child(warning)


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("ferm2_panel.operations"), 430)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_operations_scroll = View.scrollbox(frame)
	_operations_scroll.name = "PotmOperationsScroll"
	var centre := View.column(_operations_scroll)
	centre.add_theme_constant_override("separation", 6)
	pending_line = View.label("", "WarningLabel", true)
	pending_line.name = "PotmPending"
	pending_line.visible = false
	centre.add_child(pending_line)
	var limits := _limits()
	var range_of := func(key: String) -> Array: return limits.get(key, [0.0, 1.0, 0.0])
	var sample_kg: Array = limits.get("sample_kg", [0.001, 0.2])
	var sample := func(key: String) -> void:
		_field(centre, key, tr("ferm2_panel.field.kg"), float(sample_kg[0]), float(sample_kg[1]), KG_STEP, 0.01)

	coke_choice = _choice(centre, tr("al_panel.input.feed"), "PotmCoke")
	_field(centre, "calcine_kg", tr("ferm2_panel.field.kg"), 0.0, 100.0, KG_STEP, 1.0)
	var r: Array = range_of.call("calcine_c")
	_field(centre, "calcine_c", tr("potm_panel.input.temperature"), float(r[0]), float(r[1]), 1.0, float(r[2]), true)
	r = range_of.call("calcine_hours")
	_field(centre, "calcine_hours", tr("potm_panel.input.hours"), float(r[0]), float(r[1]), 0.5, float(r[2]))
	_button(centre, "calcine")
	centre.add_child(HSeparator.new())

	filler_choice = _choice(centre, tr("al_panel.input.feed"), "PotmFiller")
	_field(centre, "mix_kg", tr("ferm2_panel.field.kg"), 0.0, 100.0, KG_STEP, 0.5)
	r = range_of.call("binder_percent")
	_field(centre, "binder_percent", tr("potm_panel.input.binder"), float(r[0]), float(r[1]), 0.5, float(r[2]))
	_button(centre, "mix")
	centre.add_child(HSeparator.new())

	block_choice = _choice(centre, tr("al_panel.input.feed"), "PotmBlock")
	r = range_of.call("bake_c")
	_field(centre, "bake_c", tr("potm_panel.input.peak"), float(r[0]), float(r[1]), 1.0, float(r[2]), true)
	r = range_of.call("bake_hours")
	_field(centre, "bake_hours", tr("potm_panel.input.hours"), float(r[0]), float(r[1]), 1.0, float(r[2]))
	_button(centre, "bake")
	centre.add_child(HSeparator.new())

	carbon_choice = _choice(centre, tr("organic_panel.name.sample"), "PotmCarbonSample")
	sample.call("carbon_kg")
	_button(centre, "assay_carbon")
	centre.add_child(HSeparator.new())

	_hazard(centre, "PotmHazardAcid")
	_mass(centre, "acid_spar_kg", "fluorspar", 0.5)
	_mass(centre, "acid_sulfuric_kg", "sulfuric_acid", 1.0)
	_mass(centre, "acid_water_kg", "water", 1.5)
	_button(centre, "make_acid")
	centre.add_child(HSeparator.new())

	acid_choice = _choice(centre, tr("potm_panel.material.hydrofluoric_acid"), "PotmAcid")
	_hazard(centre, "PotmHazardCryolite")
	_mass(centre, "precipitate_acid_kg", "acid", 1.0)
	_mass(centre, "precipitate_alumina_kg", "alumina", 0.1)
	_mass(centre, "precipitate_soda_kg", "soda_ash", 0.3)
	_button(centre, "precipitate")
	sample.call("acid_sample_kg")
	_button(centre, "assay_acid")
	centre.add_child(HSeparator.new())

	_hazard(centre, "PotmHazardTube")
	_mass(centre, "tube_spar_kg", "fluorspar", 0.5)
	_mass(centre, "tube_sulfuric_kg", "sulfuric_acid", 1.0)
	_mass(centre, "tube_alumina_kg", "alumina", 0.2)
	r = range_of.call("tube_c")
	_field(centre, "tube_c", tr("potm_panel.input.tube"), float(r[0]), float(r[1]), 1.0, float(r[2]), true)
	_button(centre, "fluorinate")
	centre.add_child(HSeparator.new())

	solid_choice = _choice(centre, tr("organic_panel.name.sample"), "PotmSolidSample")
	sample.call("solid_kg")
	_button(centre, "assay_solid")
	centre.add_child(HSeparator.new())

	look_choice = _choice(centre, tr("lab_bench.vessel_name.text"), "PotmLookLot")
	_button(centre, "observe")
	centre.add_child(HSeparator.new())
	results = View.column(centre)
	results.name = "PotmResults"
	results.add_theme_constant_override("separation", 4)


## The step of `kind` as the session reads it.
func step_of(kind: String) -> Dictionary:
	var number := func(key: String) -> float: return (inputs[key] as SpinBox).value
	var chosen := func(choice: OptionButton) -> String:
		var value: Variant = View.value(choice)
		return str(value) if value != null else ""
	match kind:
		"calcine":
			return {"kind": kind, "lot": chosen.call(coke_choice), "kg": number.call("calcine_kg"), "celsius": number.call("calcine_c"), "hours": number.call("calcine_hours")}
		"mix":
			return {"kind": kind, "lot": chosen.call(filler_choice), "kg": number.call("mix_kg"), "binder_percent": number.call("binder_percent")}
		"bake":
			return {"kind": kind, "lot": chosen.call(block_choice), "celsius": number.call("bake_c"), "hours": number.call("bake_hours")}
		"assay_carbon":
			return {"kind": kind, "lot": chosen.call(carbon_choice), "kg": number.call("carbon_kg")}
		"make_acid":
			return {"kind": kind, "spar_kg": number.call("acid_spar_kg"), "acid_kg": number.call("acid_sulfuric_kg"), "water_kg": number.call("acid_water_kg")}
		"precipitate":
			return {"kind": kind, "lot": chosen.call(acid_choice), "lot_kg": number.call("precipitate_acid_kg"), "alumina_kg": number.call("precipitate_alumina_kg"), "soda_kg": number.call("precipitate_soda_kg")}
		"assay_acid":
			return {"kind": kind, "lot": chosen.call(acid_choice), "kg": number.call("acid_sample_kg")}
		"fluorinate":
			return {"kind": kind, "spar_kg": number.call("tube_spar_kg"), "acid_kg": number.call("tube_sulfuric_kg"), "alumina_kg": number.call("tube_alumina_kg"), "celsius": number.call("tube_c")}
		"assay_solid":
			return {"kind": kind, "lot": chosen.call(solid_choice), "kg": number.call("solid_kg")}
		"observe":
			return {"kind": kind, "target": chosen.call(look_choice)}
	return {"kind": kind}


# --- research work -------------------------------------------------------------

func run_step(kind: String) -> Dictionary:
	var text := JSON.stringify([step_of(kind)])
	var action := "potm_" + kind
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
	return str(error.get("message", ""))


func _worked(response: Dictionary) -> void:
	refresh()
	status.text = "" if response.get("ok", false) else refusal_text(response)


# --- the notebook --------------------------------------------------------------

func _build_notebook(parent: Control) -> void:
	var frame := View.panel(parent, tr("recovery_panel.ready.label_10"), 300)
	var scroll := View.scrollbox(frame)
	scroll.name = "PotmNotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)
	study_column = StudyColumn.new({
		"names": {"claim": "PotmClaim", "add": "PotmAddClaim", "predicted": "PotmPredicted", "tolerance": "PotmTolerance", "predict": "PotmPredict", "role": "PotmEvidenceRole", "link": "PotmEvidence", "stage": "PotmStage", "limits": "PotmLimits"},
		"claim_id": _claim_id,
		"set_claim": func(id: int): session.set_claim(id),
		"result": _notebook_result,
		"own": record_is_own,
		"source": evidence_source,
		"line": func(measured: Dictionary): return reading_line(measured),
		"number": number_spec("ash"),
	})
	study_column.build(right)
	target_choice = OptionButton.new()
	target_choice.name = "PotmPredictTarget"
	target_choice.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_child(target_choice)
	for instrument: String in INSTRUMENTS:
		View.add_option(target_choice, instrument_name(instrument), INSTRUMENTS[instrument])
	target_choice.item_selected.connect(func(_i: int): select_target(str(View.value(target_choice))))
	right.move_child(target_choice, study_column.predicted_label.get_index())
	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = "PotmRecords"
	records.add_theme_constant_override("separation", 6)


## The prediction's inputs, in percent. Its stored statement is the claim's own
## sentence.
func number_spec(target: String) -> Dictionary:
	var statement := func(_v: float) -> String: return str(study_column.claim_item().get("statement", ""))
	return {"spin": {"min": 0.0, "max": 100.0, "step": 0.1, "value": 1.0}, "tolerance": {"min": 0.1, "max": 20.0, "step": 0.1, "value": 0.5},
		"label": func(v: float): return _t(READING_KEYS[target]) % ("%.1f" % v), "statement": statement,
		"unit": func(): return "Fraction", "scale": func(): return 0.01}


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
	return method in [SavedText.ANODE_CALCINATION, SavedText.ANODE_BAKING, SavedText.ANODE_ASSAY, SavedText.HYDROFLUORIC_ACID, SavedText.CRYOLITE_SYNTHESIS, SavedText.ALUMINIUM_FLUORIDE_SYNTHESIS, SavedText.FLUORIDE_ASSAY]


## The newest record's reading of what the prediction names.
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_own(record): continue
		for step_index in range(record.steps.size() - 1, -1, -1):
			var measured: Array = record.steps[step_index].report.get("measurements", [])
			for datum in measured.size():
				if str(INSTRUMENTS.get(str(measured[datum].get("instrument", "")), "")) == _target:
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
		var kind := str(batch.action).trim_prefix("potm_")
		_add(results, tr(ACTIONS[kind]) if ACTIONS.has(kind) else "", "SectionTitle")
		for step: Dictionary in batch.steps:
			if step.get("hazard", false):
				_add(results, tr("potm_panel.warning.hydrofluoric"), "DangerLabel")
			var set_to: Variant = step.get("set")
			if set_to is Dictionary:
				var parts: Array[String] = []
				if set_to.has("celsius"): parts.append(tr("potm_panel.input.temperature") % int(round(float(set_to.celsius))))
				if set_to.has("peak_c"): parts.append(tr("potm_panel.input.peak") % int(round(float(set_to.peak_c))))
				if set_to.has("tube_c"): parts.append(tr("potm_panel.input.tube") % int(round(float(set_to.tube_c))))
				if set_to.has("binder_percent"): parts.append(tr("potm_panel.input.binder") % ("%.1f" % float(set_to.binder_percent)))
				if set_to.has("hours"): parts.append(tr("potm_panel.input.hours") % ("%.1f" % float(set_to.hours)))
				_add(results, "　".join(PackedStringArray(parts)), "MutedLabel")
			for reading: Dictionary in step.get("readings", []):
				var vessel: Dictionary = reading.vessel
				_add(results, "%s　%s" % [container_name(str(vessel.tag), vessel.get("number")), reading_line(reading)], "MonoLabel")
			for seen: Dictionary in step.get("seen", []):
				_add(results, look_line(container_name(str(seen.vessel.tag), seen.vessel.get("number")), str(seen.code)), "NoteLabel")
