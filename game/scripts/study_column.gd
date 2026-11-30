extends RefCounted
## NOTE2d (docs/research/NOTE2d.md): the research column every experiment
## screen shares — its claim (whose sentence is the hypothesis), the prior
## prediction and the widest it may be, which reading is linked and as what,
## the baseline and the control it is compared with, the claim's stage and
## why the newest evidence does not count yet. Also what the screens share
## about blank tests.

const View = preload("res://scripts/research_notebook.gd")

const ROLES := ["observation", "validation", "reproduction", "negative", "positive"]
const CONTROL_ROLES := {"negative": "Negative", "positive": "Positive"}
## How many of the screen's newest records the reading choice lists.
const SHOWN_RECORDS := 6

## {names, claim_id, set_claim, result, own, source, rationale?, line?, number?,
## celsius?}
var spec: Dictionary
var claim: LineEdit
var predicted_label: Label
var predicted: SpinBox
var tolerance_title: Label
var tolerance: SpinBox
var limit_line: Label
var predict_button: Button
var role: OptionButton
var reading: OptionButton
var baseline: OptionButton
var control: OptionButton
var study_line: Label
var study_limits: Label
var _baseline_box: VBoxContainer
var _control_box: VBoxContainer
## The player's own choices (empty: the automatic ones), made under a role.
var _picked := {}
var _picked_role := ""


func _init(screen: Dictionary) -> void:
	spec = screen


## The column's controls, in order, under `parent`.
func build(parent: Control) -> void:
	var names: Dictionary = spec.names
	claim = LineEdit.new()
	claim.name = names.claim
	claim.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(claim)
	View.button(parent, _t("recovery_panel.ready.button_7"), create_claim).name = names.add
	predicted_label = View.label("", "NoteLabel", true)
	predicted_label.name = names.get("predicted_label", str(names.predicted) + "Label")
	parent.add_child(predicted_label)
	predicted = SpinBox.new()
	predicted.name = names.predicted
	predicted.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(predicted)
	tolerance_title = View.label(_t("recovery_panel.ready.tolerance"), "NoteLabel", true)
	parent.add_child(tolerance_title)
	tolerance = SpinBox.new()
	tolerance.name = names.tolerance
	tolerance.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(tolerance)
	limit_line = View.label("", "MutedLabel", true)
	limit_line.name = str(names.tolerance) + "Limit"
	parent.add_child(limit_line)
	var number: Dictionary = spec.get("number", {})
	if not number.is_empty():
		configure(predicted, number.spin)
		configure(tolerance, number.tolerance)
	predicted.value_changed.connect(func(_v: float): _render_prediction())
	predict_button = View.button(parent, _t("recovery_panel.ready.button_8"), predict)
	predict_button.name = names.predict
	role = View.option(parent, _t("recovery_panel.ready.option"))
	role.name = names.role
	for key: String in ROLES:
		View.add_option(role, role_text(key), key)
	role.item_selected.connect(func(_i: int): _render_choices())
	reading = View.option(parent, _t("research_notebook.build_ui.datum"))
	reading.name = str(names.role) + "Reading"
	reading.item_selected.connect(func(_i: int): _pick("reading", reading))
	_baseline_box = View.column(parent)
	baseline = View.option(_baseline_box, _t("research_notebook.build_ui.baseline"))
	baseline.name = str(names.role) + "Baseline"
	baseline.item_selected.connect(func(_i: int): _pick("baseline", baseline))
	_control_box = View.column(parent)
	control = View.option(_control_box, _t("research_notebook.build_ui.control"))
	control.name = str(names.role) + "Control"
	control.item_selected.connect(func(_i: int): _pick("control", control))
	# A reading's text can be long (a dyed colour): it is cut short on the
	# button, so the column keeps its width. The list shows it whole.
	for choice: OptionButton in [reading, baseline, control]:
		choice.clip_text = true
		choice.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	View.button(parent, _t("recovery_panel.ready.button_9"), link_evidence).name = names.link
	study_line = View.label("", "NoteLabel", true)
	study_line.name = names.stage
	parent.add_child(study_line)
	study_limits = View.label("", "MutedLabel", true)
	study_limits.name = names.limits
	study_limits.visible = false
	parent.add_child(study_limits)
	_render_prediction()


static func configure(box: SpinBox, range_spec: Dictionary) -> void:
	box.min_value = float(range_spec.min)
	box.max_value = float(range_spec.max)
	box.step = float(range_spec.step)
	box.suffix = str(range_spec.get("suffix", ""))
	box.value = float(range_spec.value)


static func role_text(key: String) -> String:
	match key:
		"observation": return _t("recovery_panel.ready.text_3")
		"validation": return _t("recovery_panel.ready.text_4")
		"reproduction": return _t("recovery_panel.ready.text_5")
		"negative": return _t("study_column.role_negative")
		"positive": return _t("study_column.role_positive")
	return ""


static func _t(key: String) -> String:
	return str(TranslationServer.translate(key))


# --- the claim ----------------------------------------------------------------

## A screen's claim, with its sentence as the hypothesis: the screens have no
## hypothesis field of their own (NOTE2c, moved from N2b).
static func add_claim(notebook: RefCounted, id: int, statement: String) -> Dictionary:
	var response: Dictionary = notebook.add_claim(id, statement)
	if not response.get("ok", false): return response
	return notebook.set_hypothesis(id, statement)


func create_claim() -> Dictionary:
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null or claim.text.strip_edges().is_empty(): return {"ok": false}
	var id := NotebookWorkspace.next_id(notebook.get_state().get("claims", []))
	var response: Dictionary = add_claim(notebook, id, claim.text)
	if response.get("ok", false):
		claim.text = ""
		spec.set_claim.call(id)
	_picked = {}
	spec.result.call({"ok": true} if response.get("ok", false) else response)
	return response


func claim_item() -> Dictionary:
	var id: int = spec.claim_id.call()
	if id == 0 or NotebookWorkspace.notebook == null: return {}
	for item: Dictionary in NotebookWorkspace.notebook.get_state().get("claims", []):
		if int(item.id) == id: return item
	return {}


static func _evidence_ids(item: Dictionary) -> Array:
	var ids: Array = item.get("evidence", {}).values().map(func(e: Dictionary): return int(e.id))
	ids.sort()
	return ids


static func _evidence(item: Dictionary, id: int) -> Dictionary:
	for linked: Dictionary in item.get("evidence", {}).values():
		if int(linked.id) == id: return linked
	return {}


## The claim's first evidence, what a validation is compared with ({} none).
static func first_evidence(item: Dictionary) -> Dictionary:
	var ids := _evidence_ids(item)
	return _evidence(item, ids[0]) if not ids.is_empty() else {}


static func latest_prediction(item: Dictionary) -> Variant:
	var latest: Variant = null
	for registered: Dictionary in item.get("predictions", {}).values():
		if latest == null or int(registered.prediction.id) > int(latest): latest = int(registered.prediction.id)
	return latest


## NOTE2d: under a study screen's tolerance, the widest it may be for a
## prediction of `shown` (the input's unit times `scale` is stored), against
## the claim's first reading in `note` (the screen's study state).
static func study_limit(line: Label, box: SpinBox, shown: float, scale: float, note: Dictionary) -> void:
	line.text = ""
	if NotebookWorkspace.notebook != null:
		var source := {}
		var assessment: Variant = note.get("assessment")
		if assessment is Dictionary and not assessment.get("explanations", []).is_empty():
			source = assessment.explanations[0].source
		var response: Dictionary = NotebookWorkspace.notebook.prediction_limit(shown * scale, "", source)
		if response.get("ok", false):
			line.text = _t("study_column.tolerance_limit") % stepped_limit(float(response.limit) / scale, box)
	line.visible = box.visible and not line.text.is_empty()


# --- the prediction -----------------------------------------------------------

## The record's datum an evidence reference names (null: none).
static func datum_of(source: Dictionary) -> Variant:
	if NotebookWorkspace.notebook == null or source.is_empty(): return null
	for record: Dictionary in NotebookWorkspace.notebook.get_state().get("records", []):
		if int(record.metadata.id) != int(source.record): continue
		var step: Dictionary = record.steps[int(source.step)]
		var datum: Variant = source.datum
		if datum is Dictionary and datum.has("Observation"):
			return {"Observation": step.report.observations[int(datum.Observation)]}
		if datum is Dictionary and datum.has("Measurement"):
			return {"Measurement": step.report.measurements[int(datum.Measurement)]}
		if str(datum) == "Indicator":
			return {"Indicator": step.report.indicator}
	return null


## What the prediction will be compared with: the claim's first evidence,
## else the reading the screen would link.
func _baseline_source() -> Dictionary:
	var first := first_evidence(claim_item())
	if not first.is_empty(): return first.source
	var source: Dictionary = spec.source.call()
	return source.get("source", {})


## A claim on something seen predicts the same sight again.
func _predicts_sight() -> bool:
	var found: Variant = datum_of(_baseline_source())
	if spec.get("number", {}).is_empty(): return true
	return found is Dictionary and (found.has("Observation") or found.has("Indicator"))


func _render_prediction() -> void:
	if predicted == null: return
	var sight := _predicts_sight()
	predicted.visible = not sight
	tolerance.visible = not sight
	tolerance_title.visible = not sight
	var number: Dictionary = spec.get("number", {})
	predict_button.visible = true
	if sight:
		limit_line.visible = false
		var found: Variant = datum_of(_baseline_source())
		var text := ""
		if found is Dictionary and found.has("Observation"):
			text = View.observation_text(found.Observation.kind, str(found.Observation.get("vessel", "")))
		predicted_label.text = text
		predicted_label.visible = not text.is_empty()
		return
	predicted_label.text = str(number.label.call(predicted.value))
	predicted_label.visible = true
	limit_line.text = ""
	if NotebookWorkspace.notebook != null:
		var scale := float(number.scale.call())
		var source := _baseline_source()
		var response: Dictionary = NotebookWorkspace.notebook.prediction_limit(stored_value(predicted.value), str(number.unit.call()), source)
		if response.get("ok", false):
			limit_line.text = _t("study_column.tolerance_limit") % stepped_limit(float(response.limit) / scale, tolerance)
	limit_line.visible = not limit_line.text.is_empty()


## The stored value of what the input shows: times the screen's scale, plus
## its offset (a temperature entered in degrees Celsius is stored in kelvin).
## A tolerance is a width: scaled only.
func stored_value(shown: float) -> float:
	var number: Dictionary = spec.number
	var offset: float = float(number.offset.call()) if number.has("offset") else 0.0
	return shown * float(number.scale.call()) + offset


## A limit in the input's unit, rounded down to its step so that entering it
## passes.
static func stepped_limit(limit: float, box: SpinBox) -> String:
	var step := box.step if box.step > 0.0 else 0.01
	var digits := clampi(int(ceil(-log(step) / log(10.0) - 1e-9)), 0, 6)
	var floored := floorf(limit / step + 1e-6) * step
	var text := "%.*f" % [digits, floored] if floored > 0.0 else View.significant(limit, 3)
	return text + box.suffix


func predict() -> Dictionary:
	var item := claim_item()
	if item.is_empty(): return spec.result.call(NotebookWorkspace.failure(_t("research_notebook.prediction_dialog.error")))
	var predictions: Array = []
	for registered: Dictionary in item.get("predictions", {}).values():
		predictions.append(registered.prediction)
	var statement := str(item.statement)
	var expected := {}
	if _predicts_sight():
		var found: Variant = datum_of(_baseline_source())
		if found is Dictionary and found.has("Observation"):
			expected = {"Observation": found.Observation.kind}
		elif found is Dictionary and found.has("Indicator"):
			expected = {"IndicatorColor": found.Indicator.color}
		else:
			return spec.result.call(NotebookWorkspace.failure(_t("research_notebook.link_selected_evidence.error")))
	else:
		var number: Dictionary = spec.number
		var scale := float(number.scale.call())
		statement = str(number.statement.call(predicted.value))
		expected = {"Measurement": View.quantity(stored_value(predicted.value), str(number.unit.call()), 0, tolerance.value * scale)}
	_picked = {}
	return spec.result.call(NotebookWorkspace.notebook.register_prediction(int(item.id), {
		"id": NotebookWorkspace.next_id(predictions), "statement": statement, "expected": expected}))


# --- what is linked -----------------------------------------------------------

func _pick(which: String, choice: OptionButton) -> void:
	_picked_role = str(View.value(role))
	_picked[which] = JSON.stringify(View.value(choice))
	if which == "reading": _picked.erase("control")
	_render_choices()


func _reading_line(measured: Dictionary) -> String:
	if spec.has("line"): return str(spec.line.call(measured))
	var instrument := str(measured.get("instrument", ""))
	var named := View.instrument_name(instrument)
	var text := View.quantity_text(measured)
	return text if named == instrument else named + " " + text


## The screen's newest readings and sights, newest first: {text, source}.
## Blank tests are controls, not evidence.
func _listed(sights_only: bool) -> Array:
	var found: Array = []
	if NotebookWorkspace.notebook == null: return found
	var records: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	var shown := 0
	for index in range(records.size() - 1, -1, -1):
		var record: Dictionary = records[index]
		if not spec.own.call(record): continue
		var id := int(record.metadata.id)
		for step_index in range(record.steps.size() - 1, -1, -1):
			var step: Dictionary = record.steps[step_index]
			if View.is_blank(step.operation): continue
			var measured: Array = step.report.get("measurements", [])
			if not sights_only:
				for datum in measured.size():
					found.append({"text": _t("research_notebook.render_controls.option_2") % [id, step_index + 1, _reading_line(measured[datum])],
						"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}})
			var seen: Array = step.report.get("observations", [])
			for datum in seen.size():
				var text := View.observation_text(seen[datum].kind, str(seen[datum].get("vessel", "")))
				if text.is_empty(): continue
				found.append({"text": _t("research_notebook.render_controls.option_2") % [id, step_index + 1, text],
					"source": {"record": record.metadata.id, "step": step_index, "datum": {"Observation": datum}}})
		shown += 1
		if shown >= SHOWN_RECORDS: break
	return found


static func _same_source(a: Dictionary, b: Dictionary) -> bool:
	return not a.is_empty() and not b.is_empty() and int(a.record) == int(b.record) \
		and int(a.step) == int(b.step) and JSON.stringify(a.datum) == JSON.stringify(b.datum)


## The reading choice's entries and the automatic one: the screen's own pick
## (a control: the newest sight).
func _render_choices() -> void:
	if role == null: return
	var chosen_role := str(View.value(role))
	if chosen_role != _picked_role:
		_picked = {}
		_picked_role = chosen_role
	var control_role := CONTROL_ROLES.has(chosen_role)
	var auto: Dictionary = {} if control_role else spec.source.call()
	var listed := _listed(control_role)
	var auto_source: Dictionary = auto.get("source", {})
	if not auto_source.is_empty() and not listed.any(func(entry: Dictionary): return _same_source(entry.source, auto_source)):
		listed.push_front({"text": _t("research_notebook.render_controls.option_2") % [int(auto_source.record), int(auto_source.step) + 1, ""], "source": auto_source})
	reading.clear()
	var automatic := -1
	for entry: Dictionary in listed:
		var rationale := str(auto.get("rationale", "")) if _same_source(entry.source, auto_source) else ""
		View.add_option(reading, entry.text, {"source": entry.source, "rationale": rationale})
		if automatic < 0 and (control_role or _same_source(entry.source, auto_source)):
			automatic = reading.item_count - 1
	_choose(reading, "reading", automatic)
	_render_baseline(chosen_role)
	_render_control(chosen_role)


func _choose(choice: OptionButton, which: String, automatic: int) -> void:
	if _picked.has(which):
		for index in choice.item_count:
			if JSON.stringify(choice.get_item_metadata(index)) == _picked[which]:
				choice.select(index)
				return
	if automatic >= 0 and automatic < choice.item_count: choice.select(automatic)
	elif choice.item_count > 0: choice.select(0)


func _render_baseline(chosen_role: String) -> void:
	_baseline_box.visible = chosen_role == "validation" or chosen_role == "reproduction"
	baseline.clear()
	var item := claim_item()
	if item.is_empty() or not _baseline_box.visible: return
	var wanted: Variant = null
	if chosen_role == "reproduction":
		wanted = reproduction_baseline(NotebookWorkspace.notebook, item)
	else:
		var first := first_evidence(item)
		wanted = int(first.id) if not first.is_empty() else null
	var automatic := -1
	for id: int in _evidence_ids(item):
		var linked := _evidence(item, id)
		if str(linked.stance) != "Supports": continue
		View.add_option(baseline, _t("research_notebook.render_claim_detail.option") % [id, int(linked.source.record)], id)
		if wanted != null and id == int(wanted): automatic = baseline.item_count - 1
	_choose(baseline, "baseline", automatic)


## The controls the validation could take; the automatic one is the same
## run's blank.
func _render_control(chosen_role: String) -> void:
	_control_box.visible = chosen_role == "validation"
	control.clear()
	if not _control_box.visible: return
	var item := claim_item()
	View.add_option(control, View.no_control_text(item), null)
	var picked: Variant = View.value(reading)
	var latest: Variant = latest_prediction(item) if not item.is_empty() else null
	var automatic := 0
	if latest != null and picked is Dictionary:
		var response: Dictionary = NotebookWorkspace.notebook.control_candidates(int(item.id), int(latest), picked.source)
		for candidate: Dictionary in response.get("controls", []):
			var found: Variant = datum_of(candidate.source)
			var text := ""
			if found is Dictionary and found.has("Measurement"):
				text = View.blank_text(_reading_line(found.Measurement))
			elif found is Dictionary and found.has("Observation"):
				text = role_text(str(candidate.kind).to_lower()) + " " + View.observation_text(found.Observation.kind, str(found.Observation.get("vessel", "")))
			View.add_option(control, _t("research_notebook.render_controls.option_2") % [int(candidate.source.record), int(candidate.source.step) + 1, text], candidate)
			if automatic == 0 and str(candidate.get("kind", "")) == "Blank": automatic = control.item_count - 1
	_choose(control, "control", automatic)


func link_evidence() -> Dictionary:
	_render_choices()
	var item := claim_item()
	var picked: Variant = View.value(reading)
	if item.is_empty() or not picked is Dictionary:
		return spec.result.call(NotebookWorkspace.failure(_t("research_notebook.link_selected_evidence.error")))
	var chosen_role := str(View.value(role))
	var source: Dictionary = picked.source
	var rationale := str(picked.rationale)
	if rationale.is_empty(): rationale = str(item.statement)
	var chosen: Variant = "Observation"
	var stance := "Supports"
	match chosen_role:
		"validation":
			var latest: Variant = latest_prediction(item)
			if View.value(baseline) == null or latest == null:
				return spec.result.call(NotebookWorkspace.failure(_t("research_notebook.link_selected_evidence.error_2")))
			chosen = {"Validation": {"prediction": latest, "baseline": View.value(baseline), "control": View.value(control)}}
		"reproduction":
			if View.value(baseline) == null:
				return spec.result.call(NotebookWorkspace.failure(_t("research_notebook.link_selected_evidence.error_3")))
			chosen = {"Reproduction": {"baseline": View.value(baseline)}}
		"negative", "positive":
			chosen = {"Control": {"kind": CONTROL_ROLES[chosen_role]}}
			stance = "Related"
	_picked = {}
	return spec.result.call(NotebookWorkspace.notebook.link_evidence(int(item.id), {
		"id": NotebookWorkspace.next_id(item.get("evidence", {}).values()), "source": source,
		"stance": stance, "rationale": rationale, "role": chosen}))


## The evidence a reproduction compares with: the newest validation that
## counted; else the newest validation; else the claim's first evidence (the
## reasons then say a validated baseline is missing). `null` with no evidence.
static func reproduction_baseline(notebook: RefCounted, claim_data: Dictionary) -> Variant:
	var counted := {}
	var assessment: Dictionary = notebook.assess_claim(int(claim_data.id)).get("assessment", {})
	for explanation: Dictionary in assessment.get("explanations", []):
		if explanation.contributions.has("IndependentPredictedValidation"):
			counted[int(explanation.evidence)] = true
	var validations: Array[int] = []
	var first: Variant = null
	for linked: Dictionary in claim_data.get("evidence", {}).values():
		var id := int(linked.id)
		if first == null or id < int(first): first = id
		if linked.role is Dictionary and linked.role.has("Validation"): validations.append(id)
	validations.sort()
	for index in range(validations.size() - 1, -1, -1):
		if counted.has(validations[index]): return validations[index]
	return validations.back() if not validations.is_empty() else first


# --- the stage ----------------------------------------------------------------

## 「△ <why>」 for each limitation of the claim's newest evidence, and the
## repeat note of a sample measured again.
static func limits_text(notebook: RefCounted, claim_data: Dictionary, celsius: bool = false) -> String:
	if notebook == null or claim_data.is_empty(): return ""
	var assessment: Dictionary = notebook.assess_claim(int(claim_data.id)).get("assessment", {})
	var newest: Dictionary = {}
	for explanation: Dictionary in assessment.get("explanations", []):
		if newest.is_empty() or int(explanation.evidence) > int(newest.evidence): newest = explanation
	var lines: PackedStringArray = []
	for limitation: String in newest.get("limitations", []):
		var line := "△ " + View.limitation_text(limitation, newest, claim_data, celsius)
		if not lines.has(line): lines.append(line)
	if newest.get("contributions", []).has("RepeatedSameSample"):
		lines.append(str(View.REASONS.get("RepeatedSameSample", "")))
	return "\n".join(lines)


static func render_limits(line: Label, notebook: RefCounted, claim_data: Dictionary, celsius: bool = false) -> void:
	line.text = limits_text(notebook, claim_data, celsius)
	line.visible = not line.text.is_empty()


## The prediction, the choices, the stage and the newest reasons.
func render() -> void:
	if study_line == null: return
	var notebook: RefCounted = NotebookWorkspace.notebook
	_render_prediction()
	_render_choices()
	var item := claim_item()
	study_line.text = ""
	if notebook != null and not item.is_empty():
		var assessed: Dictionary = notebook.assess_claim(int(item.id))
		var stage := str(assessed.get("assessment", {}).get("stage", "Unobserved"))
		study_line.text = str(View.STAGES.get(stage, "")) + "\n" + str(item.statement)
	study_line.visible = not study_line.text.is_empty()
	render_limits(study_limits, notebook, item, bool(spec.get("celsius", false)))


# --- blank tests --------------------------------------------------------------

## 「空試験も行う」 under an analysis; `note` adds what a blank test is (once
## per section).
static func blank_check(parent: Control, node_name: String, note: bool = true) -> CheckBox:
	var check := CheckBox.new()
	check.name = node_name
	check.text = _t("study_column.blank_check")
	parent.add_child(check)
	if note:
		var line := View.label(_t("study_column.blank_note"), "MutedLabel", true)
		line.name = node_name + "Note"
		parent.add_child(line)
	return check


## The blank of an analysis step of a draft.
static func blank_step(step: Dictionary) -> Dictionary:
	var of := step.duplicate(true)
	of.erase("name")
	of.erase("names")
	return {"kind": "blank", "of": of}


## A draft step's analysis (a blank's own).
static func kind_of(step: Dictionary) -> String:
	if str(step.get("kind", "")) == "blank": return str(step.get("of", {}).get("kind", ""))
	return str(step.get("kind", ""))
