extends Control
## Player-authored records, evidence and predictions; no simulation truth reads.

const Graph = preload("res://scripts/notebook_graph.gd")
const SandboxBar = preload("res://scripts/sandbox_bar.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const UncertaintyText = preload("res://scripts/uncertainty_text.gd")
const AdvText = preload("res://scripts/adv_text.gd")
## TXT5: the units whose reading is an amount that can be absent (a heat, a
## fraction, a concentration): below twice its uncertainty it shows 「検出されず」.
const DETECTION_UNITS := ["Joule", "Fraction", "Percent", "KilogramPerCubicMetre", "GramPerKilogramLiquor", "MolPerLitre", "MolPerKilogramWater", "KilogramPerTonne", "MilligramKohPerGram", "KilowattHour", "Coulomb"]
static var STAGES: Dictionary:
	get:
		return {
			"Unobserved": str(TranslationServer.translate("research_notebook.stages.unobserved")), "Observed": str(TranslationServer.translate("research_notebook.stages.observed")), "Candidate": str(TranslationServer.translate("research_notebook.stages.candidate")),
			"Verified": str(TranslationServer.translate("research_notebook.stages.verified")), "Reproducible": str(TranslationServer.translate("research_notebook.stages.reproducible")), "IndustrialEstablished": str(TranslationServer.translate("research_notebook.stages.industrial_established")),
		}
static var REASONS: Dictionary:
	get:
		return {
			"PredictedPilotAgreement": str(TranslationServer.translate("research_notebook.reasons.predicted_pilot_agreement")), "PilotRecordRequired": str(TranslationServer.translate("research_notebook.reasons.pilot_record_required")), "ReproducibilityRequired": str(TranslationServer.translate("research_notebook.reasons.reproducibility_required")),
			"NoHypothesis": str(TranslationServer.translate("research_notebook.reasons.no_hypothesis")), "NotSupporting": str(TranslationServer.translate("research_notebook.reasons.not_supporting")),
			"PredictionNotPrior": str(TranslationServer.translate("research_notebook.reasons.prediction_not_prior")), "BaselineNotPrior": str(TranslationServer.translate("research_notebook.reasons.baseline_not_prior")),
			"PredictionMismatch": str(TranslationServer.translate("research_notebook.reasons.prediction_mismatch")), "NotIndependent": str(TranslationServer.translate("research_notebook.reasons.not_independent")),
			"SameMethodWithoutValidControl": str(TranslationServer.translate("research_notebook.reasons.same_method_without_valid_control")), "InvalidControl": str(TranslationServer.translate("research_notebook.reasons.invalid_control")),
			"UncalibratedMeasurement": str(TranslationServer.translate("research_notebook.reasons.uncalibrated_measurement")), "BaselineNotSupporting": str(TranslationServer.translate("research_notebook.reasons.baseline_not_supporting")),
			"BaselineNotValidated": str(TranslationServer.translate("research_notebook.reasons.baseline_not_validated")), "ConditionsDiffer": str(TranslationServer.translate("research_notebook.reasons.conditions_differ")),
			"ObservableMismatch": str(TranslationServer.translate("research_notebook.reasons.observable_mismatch")), "QuantitativeComparisonRequired": str(TranslationServer.translate("research_notebook.reasons.quantitative_comparison_required")),
			"UnitMismatch": str(TranslationServer.translate("research_notebook.reasons.unit_mismatch")), "OutsideUncertainty": str(TranslationServer.translate("research_notebook.reasons.outside_uncertainty")),
			"IndustrialAdapterRequired": str(TranslationServer.translate("research_notebook.reasons.industrial_adapter_required")),
			"RelevantObservable": str(TranslationServer.translate("research_notebook.reasons.relevant_observable")), "SupportsHypothesis": str(TranslationServer.translate("research_notebook.reasons.supports_hypothesis")),
			"ContradictsClaim": str(TranslationServer.translate("research_notebook.reasons.contradicts_claim")), "IndependentPredictedValidation": str(TranslationServer.translate("research_notebook.reasons.independent_predicted_validation")),
			"IndependentAgreementWithinUncertainty": str(TranslationServer.translate("research_notebook.reasons.independent_agreement_within_uncertainty")),
			# NOTE2d (docs/design/note2-verification.md): rule version 2.
			"SameSample": str(TranslationServer.translate("research_notebook.reasons.same_sample")), "LineageUnknown": str(TranslationServer.translate("research_notebook.reasons.lineage_unknown")),
			"MissingBlank": str(TranslationServer.translate("research_notebook.reasons.missing_blank")), "MissingControl": str(TranslationServer.translate("research_notebook.reasons.missing_control")),
			"PredictionTooWide": str(TranslationServer.translate("research_notebook.reasons.prediction_too_wide")), "MeasurandUnknown": str(TranslationServer.translate("research_notebook.reasons.measurand_unknown")),
			"NotAfterValidation": str(TranslationServer.translate("research_notebook.reasons.not_after_validation")), "SameDay": str(TranslationServer.translate("research_notebook.reasons.same_day")),
			"RepeatedSameSample": str(TranslationServer.translate("research_notebook.reasons.repeated_same_sample")),
		}


## Whether a recorded step is a blank test.
static func is_blank(operation: Variant) -> bool:
	return operation is Dictionary and operation.has("Blank")


## 「空試験　…」: a line about a blank test.
static func blank_text(text: String) -> String:
	return str(TranslationServer.translate("study_column.blank_line")) % text


## A limitation of an assessed evidence, as it is shown.
static func limitation_text(limitation: String, explanation: Dictionary, claim: Dictionary, celsius: bool = false) -> String:
	if limitation == "PredictionTooWide":
		var unit := ""
		for linked: Dictionary in claim.get("evidence", {}).values():
			if int(linked.id) != int(explanation.evidence) or not linked.role is Dictionary or not linked.role.has("Validation"): continue
			for registered: Dictionary in claim.get("predictions", {}).values():
				if int(registered.prediction.id) == int(linked.role.Validation.prediction) and registered.prediction.expected.has("Measurement"):
					unit = str(registered.prediction.expected.Measurement.unit)
		return str(REASONS[limitation]) % limit_text(float(explanation.get("widest", 0.0)), unit, celsius)
	return str(REASONS.get(limitation, TranslationServer.translate("research_notebook.render_claim_detail.text_3")))


## A width in a prediction's unit, as the screens enter it (`celsius`: a
## screen that enters temperatures in degrees Celsius, where a width in
## kelvin is the same number).
static func limit_text(amount: float, unit: String, celsius: bool = false) -> String:
	if celsius and unit == "Kelvin": return significant(amount, 3) + " ℃"
	match unit:
		"Fraction": return significant(amount * 100.0, 3) + " %"
		"Kilogram": return significant(amount * 1000.0, 3) + " g"
		"Pascal": return significant(amount / 1.0e6, 3) + " MPa"
		"CubicMetre": return significant(amount * 1.0e6, 3) + " mL"
	return (significant(amount, 3) + " " + str(UNITS.get(unit, unit))).strip_edges()
static var UNITS: Dictionary:
	get:
		return Graph.UNITS
var notebook: RefCounted
var state: Dictionary = {}
## RT1b-2: start and finish days of research work records, by record id.
var research_dates: Dictionary = {}
var selected_records: Array = []
## W3 「現地の記録」: expedition reports (codes from the planet), listed by
## day with the experiment records. Not observations: never evidence.
var field_records: Array = []
var selected_field := 0
var selected_record := 0
var selected_claim := 0
var graph: Control
var status_label: Label
var _record_rows: VBoxContainer
var _detail_rows: VBoxContainer
var _claim_rows: VBoxContainer
var _assessment: Label
var _hypothesis: LineEdit
var _sample_filter: OptionButton
var _template_filter: OptionButton
var _x_axis: OptionButton
var _y_axis: OptionButton
var _legend: VBoxContainer
var _datum: OptionButton
var _role: OptionButton
var _baseline: OptionButton
var _prediction: OptionButton
var _control: OptionButton
var _stance: OptionButton
var _rationale: LineEdit
var _expanded_steps: Dictionary = {}
var _prediction_rows: VBoxContainer
var _sample_rows: VBoxContainer


func _ready() -> void:
	# PERF4b: the parts are added while the screen is hidden (docs/perf/PERF4.md 6).
	build_hidden(self, _build_screen)


func _build_screen() -> void:
	NotebookWorkspace.ensure_sessions()
	notebook = NotebookWorkspace.notebook
	_build_ui()
	refresh()
	if NotebookWorkspace.focus_record > 0:
		select_record(NotebookWorkspace.focus_record)
		NotebookWorkspace.focus_record = 0


func _build_ui() -> void:
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for side in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, 12)
	add_child(margin)
	add_sandbox_bar(self, "research_notebook", margin)
	var shell := column(margin)
	var header := row(shell)
	screen_title(header, tr("research_notebook.build_ui.label"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	button(header, tr("routes.screen.title"), func(): load("res://scripts/routes_panel.gd").open(self)).name = "OpenRoutes"
	button(header, tr("research_notebook.build_ui.text"), func(): load("res://scripts/recovery_panel.gd").open(self, "notebook")).name = "OpenAmmoniaRecovery"
	button(header, tr("sulfuric_panel.title"), func(): load("res://scripts/sulfuric_panel.gd").open(self, "notebook")).name = "OpenSulfuricAcid"
	button(header, tr("incident_log.title"), func(): load("res://scripts/incident_panel.gd").open(self)).name = "OpenIncidentLog"
	button(header, tr("research_notebook.build_ui.text_2"), func(): get_tree().change_scene_to_file("res://scenes/formula_lab.tscn"))
	button(header, tr("research_notebook.build_ui.text_3"), func(): _result(NotebookWorkspace.save_workspace(), tr("research_notebook.build_ui.text_4")))
	button(header, tr("research_notebook.build_ui.text_5"), _load_workspace)
	status_label = label(tr("research_notebook.build_ui.status_label"), "MutedLabel")
	status_label.custom_minimum_size.y = 28
	shell.add_child(status_label)
	var body := row(shell)
	body.add_theme_constant_override("separation", 16)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	var left := panel(body, tr("research_notebook.build_ui.left"), 312)
	var filters := row(left)
	_sample_filter = option(column(filters), tr("research_notebook.build_ui.sample_filter"))
	_sample_filter.name = "SampleFilter"
	_template_filter = option(column(filters), tr("research_notebook.build_ui.template_filter"))
	_template_filter.name = "TemplateFilter"
	_sample_filter.item_selected.connect(func(_i: int): _render_records())
	_template_filter.item_selected.connect(func(_i: int): _render_records())
	var scroll := scrollbox(left)
	scroll.custom_minimum_size.y = 228
	scroll.size_flags_stretch_ratio = 0.42
	_record_rows = column(scroll)
	left.add_child(label(tr("research_notebook.build_ui.label_2"), "SectionTitle"))
	var detail_scroll := scrollbox(left)
	detail_scroll.name = "RecordDetailScroll"
	_detail_rows = column(detail_scroll)
	var center := panel(body, tr("research_notebook.build_ui.center"))
	center.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var axes := row(center)
	_x_axis = option(column(axes), tr("research_notebook.build_ui.x_axis"))
	_y_axis = option(column(axes), tr("research_notebook.build_ui.y_axis"))
	# A long instrument name must not widen the middle column past the screen.
	_x_axis.clip_text = true
	_y_axis.clip_text = true
	_x_axis.item_selected.connect(func(_i: int): update_graph())
	_y_axis.item_selected.connect(func(_i: int): update_graph())
	graph = Graph.new()
	graph.name = "ComparisonGraph"
	graph.custom_minimum_size = Vector2(200, 160)
	graph.size_flags_vertical = Control.SIZE_EXPAND_FILL
	center.add_child(graph)
	var legend_scroll := scrollbox(center)
	legend_scroll.custom_minimum_size.y = 72
	legend_scroll.size_flags_vertical = Control.SIZE_FILL
	_legend = column(legend_scroll)
	center.add_child(label(tr("research_notebook.build_ui.label_3"), "NoteLabel", true))
	var samples_scroll := scrollbox(center)
	samples_scroll.custom_minimum_size.y = 48
	samples_scroll.size_flags_vertical = Control.SIZE_FILL
	_sample_rows = column(samples_scroll)
	button(center, tr("research_notebook.build_ui.text_6"), _sample_dialog)
	var right := panel(body, tr("research_notebook.build_ui.right"), 336)
	var controls := scrollbox(right)
	controls.name = "ClaimControlsScroll"
	var fields := column(controls)
	_claim_rows = column(fields)
	button(fields, tr("research_notebook.build_ui.text_7"), _claim_dialog)
	fields.add_child(label(tr("research_notebook.build_ui.label_4"), "SectionTitle"))
	_hypothesis = edit(fields, tr("research_notebook.build_ui.hypothesis"))
	button(fields, tr("research_notebook.build_ui.text_8"), func():
		if _result(notebook.set_hypothesis(selected_claim, _hypothesis.text), tr("research_notebook.build_ui.text_9")):
			refresh())
	button(fields, tr("research_notebook.build_ui.text_10"), _prediction_dialog)
	_prediction_rows = column(fields)
	fields.add_child(label(tr("research_notebook.build_ui.label_5"), "SectionTitle"))
	_datum = option(fields, tr("research_notebook.build_ui.datum"))
	_stance = option(fields, tr("research_notebook.build_ui.stance"))
	for entry in [[tr("research_notebook.build_ui.text_11"), "Supports"], [tr("research_notebook.build_ui.text_12"), "Contradicts"], [tr("research_notebook.build_ui.text_13"), "Related"]]:
		add_option(_stance, entry[0], entry[1])
	_role = option(fields, tr("research_notebook.build_ui.role"))
	for entry in [[tr("research_notebook.build_ui.text_14"), "Observation"], [tr("research_notebook.build_ui.text_15"), "Validation"], [tr("research_notebook.build_ui.text_16"), "Reproduction"],
			[tr("study_column.role_negative"), "Negative"], [tr("study_column.role_positive"), "Positive"]]:
		add_option(_role, entry[0], entry[1])
	_baseline = option(fields, tr("research_notebook.build_ui.baseline"))
	_prediction = option(fields, tr("research_notebook.build_ui.prediction"))
	_control = option(fields, tr("research_notebook.build_ui.control"))
	_control.clip_text = true
	_control.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	_datum.item_selected.connect(func(_i: int): _render_controls())
	_prediction.item_selected.connect(func(_i: int): _render_controls())
	_role.item_selected.connect(func(_i: int): _render_controls())
	_rationale = edit(fields, tr("research_notebook.build_ui.rationale"))
	button(fields, tr("research_notebook.build_ui.text_17"), link_selected_evidence)
	_assessment = label(tr("research_notebook.build_ui.assessment"), "NoteLabel", true)
	_assessment.name = "ClaimAssessment"
	fields.add_child(_assessment)
	right.add_child(label(tr("research_notebook.build_ui.label_6"), "WarningLabel", true))


func refresh() -> void:
	notebook = NotebookWorkspace.notebook
	_co2_scales.clear()
	_bench_samples.clear()
	if notebook == null:
		status_label.text = tr("research_notebook.refresh.status_label_text")
		return
	state = notebook.get_state()
	if not state.get("ok", false):
		_result(state)
		return
	research_dates = {}
	if SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_record_dates"):
		var dates: Dictionary = SandboxWorkspace.session.research_record_dates()
		research_dates = dates.get("records", {}) if dates.get("ok", false) else {}
	clear(_sample_rows)
	for sample: Dictionary in state.samples:
		_sample_rows.add_child(label(str(sample.label) + tr("research_notebook.refresh.label"), "AccentLabel"))
		_sample_rows.add_child(label("; ".join(sample.identification_candidates) if not sample.identification_candidates.is_empty() else tr("research_notebook.refresh.label_2"), "NoteLabel", true))
	var sample_value: Variant = value(_sample_filter)
	var template_value: Variant = value(_template_filter)
	_sample_filter.clear()
	_template_filter.clear()
	add_option(_sample_filter, tr("research_notebook.refresh.option"), 0)
	add_option(_template_filter, tr("research_notebook.refresh.option_2"), 0)
	for sample: Dictionary in state.samples:
		add_option(_sample_filter, str(sample.label), sample.id)
	# UI1: the samples of the panels' records, by the names the panels show.
	var kinds: Array[String] = []
	for record: Dictionary in state.get("records", []):
		var code := sample_code(record)
		if not code.is_empty() and not record.metadata.get("sample_id") and not kinds.has(code): kinds.append(code)
	for code: String in PANEL_SAMPLE_CODES:
		if kinds.has(code): add_option(_sample_filter, panel_sample_name(code), SAMPLE_KIND_PREFIX + code)
	for template: Dictionary in state.templates:
		add_option(_template_filter, "#%d %s" % [int(template.id), SavedText.display(template.title)], template.id)
	choose(_sample_filter, sample_value)
	choose(_template_filter, template_value)
	if selected_record == 0 and not state.records.is_empty():
		selected_record = int(state.records[0].metadata.id)
		selected_records = [selected_record]
	if selected_claim == 0 and not state.claims.is_empty():
		selected_claim = int(state.claims[0].id)
	_render_records()
	_render_axes()
	_render_claims()
	_render_detail()
	update_graph()


func _render_records() -> void:
	# PERF4b: rebuilt while these boxes are hidden (docs/perf/PERF4.md 6).
	build_hidden([_record_rows], _render_records_rows)


func _render_records_rows() -> void:
	clear(_record_rows)
	var found := 0
	var sandbox := get_node_or_null("/root/SandboxWorkspace")
	field_records = sandbox.call("field_records") if sandbox != null and sandbox.has_method("field_records") else []
	var filtered := not is_all(value(_sample_filter)) or int(value(_template_filter)) > 0
	var pending_fields: Array = [] if filtered else field_records.duplicate()
	for record: Dictionary in state.get("records", []):
		var meta: Dictionary = record.metadata
		if not is_all(value(_sample_filter)) and not sample_matches(record, value(_sample_filter)):
			continue
		if int(value(_template_filter)) > 0 and int(meta.get("template_id", 0)) != int(value(_template_filter)):
			continue
		# Field records of earlier days come first (date order).
		while not pending_fields.is_empty() and int(pending_fields[0].day) <= int(meta.date.day):
			_render_field_entry(pending_fields.pop_front())
			found += 1
		found += 1
		var line := row(_record_rows)
		var include := CheckBox.new()
		include.tooltip_text = tr("research_notebook.render_records.include_tooltip_text")
		include.button_pressed = selected_records.has(int(meta.id))
		include.toggled.connect(func(enabled: bool):
			if enabled and not selected_records.has(int(meta.id)):
				selected_records.append(int(meta.id))
			elif not enabled:
				selected_records.erase(int(meta.id))
			update_graph())
		line.add_child(include)
		var date: Dictionary = meta.date
		var entry_text: String = tr("research_notebook.render_records.entry") % [int(meta.id), int(date.day), int(date.second_of_day) / 3600, (int(date.second_of_day) % 3600) / 60, SavedText.display(meta.purpose), sample_label(meta, record), record.steps.size()]
		var worked: Variant = research_dates.get(str(int(meta.id)))
		if worked is Dictionary:
			entry_text = tr("research_work.notebook.entry") % [int(meta.id), tr("research_work.notebook.dates") % [int(worked.started_day), int(worked.completed_day)], SavedText.display(meta.purpose), sample_label(meta, record), record.steps.size()]
		var entry := button(line, entry_text, select_record.bind(int(meta.id)))
		entry.name = "Record_%d" % int(meta.id)
		entry.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		entry.alignment = HORIZONTAL_ALIGNMENT_LEFT
		# Wrap instead of trimming: the sample and step count end the last line.
		entry.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		entry.tooltip_text = method_tooltip(meta)
		entry.toggle_mode = true
		entry.set_pressed_no_signal(selected_field == 0 and selected_record == int(meta.id))
	for record: Dictionary in pending_fields:
		_render_field_entry(record)
		found += 1
	if found == 0:
		_record_rows.add_child(label(tr("research_notebook.render_records.label"), "MutedLabel", true))


## 「#%03d 第 %d 日 ▤ %sの踏査」: no checkbox, it is not an observation.
func _render_field_entry(record: Dictionary) -> void:
	var line := row(_record_rows)
	var spacer := Control.new()
	spacer.custom_minimum_size = Vector2(24, 0)
	line.add_child(spacer)
	var entry := button(line, field_title(record), select_field.bind(int(record.number)))
	entry.name = "FieldRecord_%d" % int(record.number)
	entry.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	entry.alignment = HORIZONTAL_ALIGNMENT_LEFT
	entry.toggle_mode = true
	entry.set_pressed_no_signal(selected_field == int(record.number))


static func field_title(record: Dictionary) -> String:
	return str(TranslationServer.translate("research_notebook.field_record.entry")) % [int(record.number), int(record.day), str(TranslationServer.translate(str(record.name_key)))]


## The report sentence, written from the stored codes (W3 design 6).
static func field_text(record: Dictionary) -> String:
	return load("res://scripts/planet.gd").report_sentence(str(record.name_key), record)


## RES2b: the journeys of the samples taken in the region of the record, one
## block each; a line only for what has happened.
func _add_sample_trips(field: Dictionary) -> void:
	var sandbox := get_node_or_null("/root/SandboxWorkspace")
	if sandbox == null or not sandbox.has_method("remote_sample_trips"): return
	for trip: Dictionary in sandbox.call("remote_sample_trips"):
		if int(trip.region) != int(field.region): continue
		for line in sample_trip_lines(trip):
			var row := label(line, "NoteLabel", true)
			row.name = "SampleTrip_%d_%d" % [int(trip.region), int(trip.id)]
			_detail_rows.add_child(row)


## The lines of one sample's journey (stored as days and silver; the sentences
## are made here).
static func sample_trip_lines(trip: Dictionary) -> Array[String]:
	var lines: Array[String] = [str(TranslationServer.translate("metallurgy_panel.sample_survey")) % [
		str(TranslationServer.translate("metallurgy_panel.name.field_sample")),
		str(TranslationServer.translate(str(RegionWorkspace.region_info(int(trip.region)).get("name_key", "")))), int(trip.day)]]
	if trip.has("sent_day"): lines.append(str(TranslationServer.translate("research_notebook.field_record.sent")) % int(trip.sent_day))
	if trip.has("arrive_day"): lines.append(str(TranslationServer.translate("research_notebook.field_record.arrived")) % int(trip.arrive_day))
	if trip.has("received_day"): lines.append(str(TranslationServer.translate("research_notebook.field_record.received")) % int(trip.received_day))
	if trip.has("silver"): lines.append(str(TranslationServer.translate("research_notebook.field_record.freight")) % SandboxBar.grouped(str(int(trip.silver))))
	return lines


func select_field(number: int) -> void:
	selected_field = number
	_expanded_steps.clear()
	_render_records()
	_render_detail()


func select_record(id: int) -> void:
	selected_record = id
	selected_field = 0
	_expanded_steps.clear()
	_render_records()
	_render_detail()


func _render_detail() -> void:
	# PERF4b: rebuilt while these boxes are hidden (docs/perf/PERF4.md 6).
	build_hidden([_detail_rows], _render_detail_rows)


func _render_detail_rows() -> void:
	clear(_detail_rows)
	_datum.clear()
	if selected_field > 0:
		for field: Dictionary in field_records:
			if int(field.number) == selected_field:
				var title := label(field_title(field), "AccentLabel", true)
				title.name = "FieldRecordTitle"
				_detail_rows.add_child(title)
				_detail_rows.add_child(label(tr("research_notebook.field_record.kind"), "NoteLabel"))
				var body := label(field_text(field), "", true)
				body.name = "FieldRecordText"
				_detail_rows.add_child(body)
				_add_sample_trips(field)
				return
		selected_field = 0
	var record := record_by_id(selected_record)
	if record.is_empty():
		_detail_rows.add_child(label(tr("research_notebook.render_detail.label"), "MutedLabel"))
		return
	var meta: Dictionary = record.metadata
	_detail_rows.add_child(label("#%03d  %s" % [int(meta.id), SavedText.display(meta.purpose)], "AccentLabel", true))
	var worked: Variant = research_dates.get(str(int(meta.id)))
	if worked is Dictionary:
		var dates := label(tr("research_work.notebook.dates") % [int(worked.started_day), int(worked.completed_day)], "NoteLabel", true)
		dates.name = "ResearchRecordDates"
		_detail_rows.add_child(dates)
		if bool(worked.get("cancelled", false)):
			var cancelled := label(tr("research_work.notebook.cancelled"), "NoteLabel", true)
			cancelled.name = "ResearchRecordCancelled"
			_detail_rows.add_child(cancelled)
	_detail_rows.add_child(label(method_line(meta, sample_label(meta, record)), "NoteLabel", true))
	if not str(meta.notes).is_empty():
		_detail_rows.add_child(label(SavedText.display_lines(meta.notes), "NoteLabel", true))
	for index in range(record.steps.size()):
		var step: Dictionary = record.steps[index]
		var report: Dictionary = step.report
		var text := "%02d  t=%.0f s  %s" % [index + 1, float(report.time_s), operation_text(step.operation)]
		var details: Array[String] = []
		for key: String in lime_parameters(step.operation):
			var q: Dictionary = lime_parameters(step.operation)[key]
			details.append(parameter_name(key) + "：" + str(snappedf(float(q.value), 0.001)) + " " + str(UNITS.get(q.unit, "")))
		for datum_index in range(report.measurements.size()):
			var reading: Dictionary = shown_reading(int(meta.id), report.measurements[datum_index])
			var reading_text := quantity_text(reading)
			var weighed_name := lead_reading_name(step.operation, str(reading.get("vessel", "")))
			if not weighed_name.is_empty(): reading_text = weighed_name + "　" + reading_text
			if is_blank(step.operation): reading_text = blank_text(reading_text)
			details.append(reading_text + " ／ " + (tr("research_notebook.render_detail.text") if reading.calibration == "Calibrated" else tr("research_notebook.render_detail.text_2")))
			details.append(tr("research_notebook.render_detail.text_3") % [float(reading.resolution), float(reading.maximum_error), str(UNITS.get(reading.unit, reading.unit))])
			add_option(_datum, "%02d %s" % [index + 1, reading_text], {"record": meta.id, "step": index, "datum": {"Measurement": datum_index}})
		for datum_index in range(report.observations.size()):
			var observation: Dictionary = report.observations[datum_index]
			var observed := observation_text(observation.kind, str(observation.get("vessel", "")))
			details.append(observed)
			add_option(_datum, "%02d %s" % [index + 1, observed], {"record": meta.id, "step": index, "datum": {"Observation": datum_index}})
		if report.get("indicator") is Dictionary:
			details.append(tr("research_notebook.render_detail.text_4") + color_name(str(report.indicator.get("color", tr("research_notebook.render_detail.text_5")))))
			add_option(_datum, tr("research_notebook.render_detail.option") % (index + 1), {"record": meta.id, "step": index, "datum": "Indicator"})
		var notices: Array = report.get("notices", [])
		if not details.is_empty():
			text += "\n" + details[0]
		if not notices.is_empty():
			text += "  △ %d" % notices.size()
		var step_button := button(_detail_rows, text, toggle_step.bind(index))
		step_button.name = "NotebookStep_%d" % index
		step_button.alignment = HORIZONTAL_ALIGNMENT_LEFT
		step_button.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		step_button.tooltip_text = "\n".join(details) + "\n" + notice_text(notices)
		if _expanded_steps.has(index):
			_detail_rows.add_child(label("\n".join(details), "MonoLabel", true))
			if not notices.is_empty():
				_detail_rows.add_child(label("△ " + notice_text(notices), "WarningLabel", true))


func toggle_step(index: int) -> void:
	if _expanded_steps.has(index):
		_expanded_steps.erase(index)
	else:
		_expanded_steps[index] = true
	_render_detail()


func _render_axes() -> void:
	_x_axis.get_popup().max_size = Vector2i(600, 420)
	var old_x: Variant = value(_x_axis)
	var old_y: Variant = value(_y_axis)
	_x_axis.clear()
	_y_axis.clear()
	var conditions: Dictionary = {}
	var measurements: Dictionary = {}
	for record: Dictionary in state.records:
		for key: String in lime_conditions(record):
			conditions[key] = {"quantity": lime_conditions(record)[key]}
		for key: String in record.procedure.conditions:
			conditions[key] = record.procedure.conditions[key]
		for step: Dictionary in record.steps:
			# R3c.1: a pilot's concentration readings have their own names.
			var pilot := pilot_step(step.operation)
			for reading: Dictionary in step.report.measurements:
				var works := works_readout(str(reading.vessel))
				if not works.is_empty():
					# UI1: one choice per works and kind of reading, whatever the day.
					var works_key := "works/%d/%d/%s/%s" % [works.region, works.factory, works.kind, reading.instrument]
					if not measurements.has(works_key):
						measurements[works_key] = {"works": works, "instrument": str(reading.instrument), "vessels": []}
					if not measurements[works_key].vessels.has(str(reading.vessel)): measurements[works_key].vessels.append(str(reading.vessel))
					continue
				var key := str(reading.vessel) + "/" + str(reading.instrument) + ("/pilot" if pilot else "")
				measurements[key] = {"name": reading_name(str(reading.instrument), pilot), "value": {"vessel": reading.vessel, "instrument": reading.instrument}}
				# MET3S: a lead or silver weighing is named by what it weighs.
				var weighed_name := lead_reading_name(step.operation, str(reading.vessel))
				if not weighed_name.is_empty(): measurements[key]["label"] = weighed_name
	for key: String in conditions:
		var unit := str(UNITS.get(conditions[key].quantity.unit, ""))
		add_option(_x_axis, condition_label(key) + (" / " + unit if not unit.is_empty() else ""), key)
	var all_works: Array[String] = []
	for key: String in measurements:
		if measurements[key].has("works"):
			var id := "%d/%d" % [measurements[key].works.region, measurements[key].works.factory]
			if not all_works.has(id): all_works.append(id)
	# Several works: each choice starts with the works' name (the region
	# screen's); two works of the same name get their number.
	var works_names := {}
	for key: String in measurements:
		if measurements[key].has("works"):
			var works: Dictionary = measurements[key].works
			works_names["%d/%d" % [works.region, works.factory]] = works_display_name(works)
	var name_count := {}
	for works_id: String in works_names: name_count[works_names[works_id]] = int(name_count.get(works_names[works_id], 0)) + 1
	for works_id: String in works_names:
		if int(name_count[works_names[works_id]]) > 1: works_names[works_id] += " #" + works_id.get_slice("/", 1)
	for key: String in measurements:
		var entry: Dictionary = measurements[key]
		if not entry.has("works"):
			if entry.has("label"):
				add_option(_y_axis, str(entry.label), entry.value)
				continue
			add_option(_y_axis, vessel_name(str(entry.value.vessel)) + " ／ " + str(entry.name), entry.value)
			continue
		var works: Dictionary = entry.works
		var title := works_axis_name(str(entry.instrument), str(entry.vessels[0]))
		if all_works.size() > 1:
			title = tr("research_notebook.works_axis.named") % [works_names["%d/%d" % [works.region, works.factory]], title]
		add_option(_y_axis, title, {"vessel": entry.vessels[0], "instrument": entry.instrument, "vessels": entry.vessels})
	choose(_x_axis, old_x)
	choose(_y_axis, old_y)


## UI1: the graph's series of one reading. A works' reading (its day-by-day
## readout vessels in `vessels`) is every selected day of that works as points.
func _graph_series(ids: Array[int], measurement: Dictionary) -> Dictionary:
	if str(value(_x_axis)).get_slice(".", 2) in ["lime_milk_fraction", "lime_tanks", "lime_residence"]:
		return _lime_graph_series(ids, measurement)
	if not measurement.has("vessels"):
		return notebook.graph_series(ids, {"condition": value(_x_axis), "measurement": measurement})
	var by_vessel := {}
	for record: Dictionary in state.get("records", []):
		if not ids.has(int(record.metadata.id)): continue
		for step: Dictionary in record.steps:
			for reading: Dictionary in step.report.measurements:
				if str(reading.instrument) == str(measurement.instrument) and measurement.vessels.has(str(reading.vessel)):
					if not by_vessel.has(str(reading.vessel)): by_vessel[str(reading.vessel)] = []
					if not by_vessel[str(reading.vessel)].has(int(record.metadata.id)): by_vessel[str(reading.vessel)].append(int(record.metadata.id))
	var merged: Dictionary = {}
	var failure: Dictionary = {}
	var points: Array = []
	for vessel: String in by_vessel:
		var vessel_ids: Array[int] = []
		for id: Variant in by_vessel[vessel]: vessel_ids.append(int(id))
		var response: Dictionary = notebook.graph_series(vessel_ids, {"condition": value(_x_axis), "measurement": {"vessel": vessel, "instrument": measurement.instrument}})
		if not response.get("ok", false):
			if failure.is_empty(): failure = response
			continue
		if merged.is_empty(): merged = response.duplicate(true)
		else: points.append_array(response.series.points)
	if merged.is_empty():
		return failure if not failure.is_empty() else notebook.graph_series(ids, {"condition": value(_x_axis), "measurement": {"vessel": measurement.vessel, "instrument": measurement.instrument}})
	merged.series.points.append_array(points)
	# Day order: the order of the selected records.
	merged.series.points.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return ids.find(int(a.record)) < ids.find(int(b.record)))
	return merged


func update_graph() -> void:
	clear(_legend)
	if notebook == null or value(_x_axis) == null or value(_y_axis) == null or selected_records.is_empty():
		graph.clear_plot(tr("research_notebook.update_graph.text"))
		return
	var ids: Array[int] = []
	for id: Variant in selected_records:
		ids.append(int(id))
	var response: Dictionary = _graph_series(ids, value(_y_axis))
	if not response.get("ok", false):
		graph.clear_plot(str(response.error.message))
		return
	graph.set_series(_shown_series(response.series, value(_y_axis)), condition_label(str(value(_x_axis))))
	var drawn: Array = []
	for point: Dictionary in response.series.points:
		if drawn.has(point.record):
			continue
		drawn.append(point.record)
		var legend_label := label("● #%03d  %s" % [int(point.record), SavedText.display(record_by_id(int(point.record)).metadata.purpose)], "NoteLabel")
		legend_label.add_theme_color_override("font_color", Color(Graph.SERIES_COLORS[(drawn.size() - 1) % 6]))
		legend_label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		_legend.add_child(legend_label)


func _render_claims() -> void:
	# PERF4b: rebuilt while these boxes are hidden (docs/perf/PERF4.md 6).
	build_hidden([_claim_rows], _render_claims_rows)


func _render_claims_rows() -> void:
	clear(_claim_rows)
	for claim: Dictionary in state.claims:
		var response: Dictionary = notebook.assess_claim(int(claim.id))
		var stage := str(response.get("assessment", {}).get("stage", "Unobserved"))
		var entry := button(_claim_rows, str(STAGES.get(stage, stage)) + "\n" + str(claim.statement), select_claim.bind(int(claim.id)))
		entry.name = "Claim_%d" % int(claim.id)
		entry.alignment = HORIZONTAL_ALIGNMENT_LEFT
		# Wrap instead of trimming: the sample and step count end the last line.
		entry.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		entry.tooltip_text = str(claim.statement)
		entry.toggle_mode = true
		entry.set_pressed_no_signal(selected_claim == int(claim.id))
		if stage in ["Verified", "Reproducible"]:
			entry.add_theme_color_override("font_color", Color("6CC96B"))
	_render_claim_detail()


## N2d.1: 「対照なし」 for a claim of rule version 2 (a screen with no claim
## yet makes one); version 1 keeps its own wording.
static func no_control_text(claim: Dictionary) -> String:
	if not claim.is_empty() and str(claim.get("rules", "V1")) == "V1":
		return str(TranslationServer.translate("research_notebook.render_controls.option"))
	return str(TranslationServer.translate("study_column.no_control"))


func _render_controls() -> void:
	var kept: Variant = value(_control)
	_control.clear()
	var claim := claim_by_id(selected_claim)
	add_option(_control, no_control_text(claim), null)
	if str(claim.get("rules", "V1")) == "V2":
		# NOTE2d: the controls the validation of the chosen datum could take;
		# the same run's blank is chosen for the player.
		if value(_datum) == null or value(_prediction) == null: return
		var response: Dictionary = notebook.control_candidates(selected_claim, int(value(_prediction)), value(_datum))
		var automatic := 0
		for candidate: Dictionary in response.get("controls", []):
			var record := record_by_id(int(candidate.source.record))
			var step: Dictionary = record.steps[int(candidate.source.step)]
			var datum: Variant = candidate.source.datum
			var text := ""
			if datum is Dictionary and datum.has("Measurement"):
				text = blank_text(quantity_text(shown_reading(int(candidate.source.record), step.report.measurements[int(datum.Measurement)])))
			elif datum is Dictionary and datum.has("Observation"):
				var seen: Dictionary = step.report.observations[int(datum.Observation)]
				text = tr("study_column.role_negative" if str(candidate.kind) == "Negative" else "study_column.role_positive") + " " + observation_text(seen.kind, str(seen.get("vessel", "")))
			add_option(_control, tr("research_notebook.render_controls.option_2") % [int(candidate.source.record), int(candidate.source.step) + 1, text], candidate)
			if automatic == 0 and str(candidate.get("kind", "")) == "Blank": automatic = _control.item_count - 1
		_control.select(automatic)
	else:
		for record: Dictionary in state.records:
			for step in range(record.steps.size()):
				for index in range(record.steps[step].report.measurements.size()):
					var reading: Dictionary = shown_reading(int(record.metadata.id), record.steps[step].report.measurements[index])
					add_option(_control, tr("research_notebook.render_controls.option_2") % [int(record.metadata.id), step + 1, quantity_text(reading)], {"record": record.metadata.id, "step": step, "datum": {"Measurement": index}})
	if kept != null: choose(_control, kept)


func select_claim(id: int) -> void:
	selected_claim = id
	_render_claims()


func _render_claim_detail() -> void:
	# PERF4b: rebuilt while these boxes are hidden (docs/perf/PERF4.md 6).
	build_hidden([_prediction_rows], _render_claim_detail_rows)


func _render_claim_detail_rows() -> void:
	_baseline.clear()
	_prediction.clear()
	clear(_prediction_rows)
	var claim := claim_by_id(selected_claim)
	_hypothesis.text = str(claim.get("hypothesis", "")) if claim.get("hypothesis") != null else ""
	if claim.is_empty():
		_assessment.text = tr("research_notebook.render_claim_detail.assessment_text")
		_render_controls()
		return
	for evidence: Dictionary in claim.evidence.values():
		if evidence.stance == "Supports":
			add_option(_baseline, tr("research_notebook.render_claim_detail.option") % [int(evidence.id), int(evidence.source.record)], evidence.id)
	for registered: Dictionary in claim.predictions.values():
		var prediction: Dictionary = registered.prediction
		add_option(_prediction, "#%d %s" % [int(prediction.id), SavedText.display(prediction.statement)], prediction.id)
		_prediction_rows.add_child(label(tr("research_notebook.render_claim_detail.label") % [int(prediction.id), SavedText.display(prediction.statement)], "NoteLabel", true))
	var result: Dictionary = notebook.assess_claim(selected_claim)
	var assessment: Dictionary = result.get("assessment", {})
	var lines: Array[String] = [str(STAGES.get(str(assessment.get("stage", "")), ""))]
	for explanation: Dictionary in assessment.get("explanations", []):
		lines.append(tr("research_notebook.render_claim_detail.text") % [int(explanation.evidence), int(explanation.source.record), int(explanation.source.step) + 1])
		for contribution: String in explanation.contributions:
			lines.append("✓ " + str(REASONS.get(contribution, tr("research_notebook.render_claim_detail.text_2"))))
		for limitation: String in explanation.limitations:
			lines.append("△ " + limitation_text(limitation, explanation, claim))
	_assessment.text = "\n".join(lines)
	_render_controls()


func link_selected_evidence() -> void:
	var claim := claim_by_id(selected_claim)
	if claim.is_empty() or value(_datum) == null:
		_result(NotebookWorkspace.failure(tr("research_notebook.link_selected_evidence.error")))
		return
	var role: Variant = "Observation"
	if value(_role) == "Validation":
		if value(_baseline) == null or value(_prediction) == null:
			_result(NotebookWorkspace.failure(tr("research_notebook.link_selected_evidence.error_2")))
			return
		var control: Variant = value(_control)
		if control is Dictionary and not control.has("expected"):
			# A claim of rule version 1 compares the control with the
			# prediction's own result.
			var picked: Dictionary = notebook.picked_control(selected_claim, int(value(_prediction)), control)
			if not picked.get("ok", false):
				_result(picked)
				return
			control = picked.control
		role = {"Validation": {"prediction": value(_prediction), "baseline": value(_baseline), "control": control}}
	elif value(_role) == "Reproduction":
		if value(_baseline) == null:
			_result(NotebookWorkspace.failure(tr("research_notebook.link_selected_evidence.error_3")))
			return
		role = {"Reproduction": {"baseline": value(_baseline)}}
	var stance: Variant = value(_stance)
	if value(_role) in ["Negative", "Positive"]:
		# NOTE2d: a control neither supports nor contradicts the claim.
		role = {"Control": {"kind": value(_role)}}
		stance = "Related"
	var id := NotebookWorkspace.next_id(claim.evidence.values())
	if _result(notebook.link_evidence(selected_claim, {"id": id, "source": value(_datum), "stance": stance, "rationale": _rationale.text, "role": role}), tr("research_notebook.link_selected_evidence.text")):
		refresh()


func _claim_dialog() -> void:
	var dialog := form_dialog(tr("research_notebook.claim_dialog.dialog"))
	var content: VBoxContainer = dialog.get_meta("content")
	var statement := edit(content, tr("research_notebook.claim_dialog.statement"))
	dialog.confirmed.connect(func():
		var id := NotebookWorkspace.next_id(state.claims)
		if _result(notebook.add_claim(id, statement.text), tr("research_notebook.claim_dialog.text")):
			selected_claim = id
			refresh()
			dialog.queue_free())
	dialog.popup_centered(Vector2i(560, 160))


func _prediction_dialog() -> void:
	var claim := claim_by_id(selected_claim)
	if claim.is_empty():
		_result(NotebookWorkspace.failure(tr("research_notebook.prediction_dialog.error")))
		return
	var dialog := form_dialog(tr("research_notebook.prediction_dialog.dialog"))
	var content: VBoxContainer = dialog.get_meta("content")
	content.add_child(label(tr("research_notebook.prediction_dialog.label"), "WarningLabel", true))
	var statement := edit(content, tr("research_notebook.prediction_dialog.statement"))
	var kind := option(content, tr("research_notebook.prediction_dialog.kind"))
	for entry in [[tr("research_notebook.prediction_dialog.text"), "Measurement"], [tr("research_notebook.prediction_dialog.text_2"), "PrecipitateAppeared"], [tr("research_notebook.prediction_dialog.text_3"), "SolidPresent"], [tr("research_notebook.prediction_dialog.text_4"), "NoVisibleChange"]]:
		add_option(kind, entry[0], entry[1])
	var unit := option(content, tr("research_notebook.prediction_dialog.unit"))
	for entry in [["pH", "Ph"], [tr("research_notebook.prediction_dialog.text_5"), "Kelvin"], [tr("research_notebook.prediction_dialog.text_6"), "Kilogram"], [tr("research_notebook.prediction_dialog.text_7"), "CubicMetre"],
		[tr("research_notebook.prediction_dialog.volt"), "Volt"], [tr("research_notebook.prediction_dialog.ampere"), "Ampere"], [tr("research_notebook.prediction_dialog.coulomb"), "Coulomb"],
		[tr("research_notebook.prediction_dialog.joule"), "Joule"], [tr("research_notebook.prediction_dialog.ohm"), "Ohm"],
		[tr("research_notebook.prediction_dialog.theoretical_stages"), "TheoreticalStages"]]:
		add_option(unit, entry[0], entry[1])
	var predicted := number(content, tr("research_notebook.prediction_dialog.predicted"), -100000, 100000, 0.001, 7)
	var bound := number(content, tr("research_notebook.prediction_dialog.bound"), 0, 100000, 0.001, 0.1)
	# NOTE2d: the widest the bound may be, compared with the claim's first
	# evidence.
	var limit := label("", "MutedLabel", true)
	limit.name = "PredictionBoundLimit"
	content.add_child(limit)
	var show_limit := func():
		limit.text = ""
		if value(kind) == "Measurement":
			var first := {}
			for linked: Dictionary in claim.get("evidence", {}).values():
				if first.is_empty() or int(linked.id) < int(first.id): first = linked
			var response: Dictionary = notebook.prediction_limit(predicted.value, str(value(unit)), first.get("source", {}))
			if response.get("ok", false):
				limit.text = tr("study_column.tolerance_limit") % limit_text(float(response.limit), str(value(unit)))
		limit.visible = not limit.text.is_empty()
	predicted.value_changed.connect(func(_v: float): show_limit.call())
	unit.item_selected.connect(func(_i: int): show_limit.call())
	kind.item_selected.connect(func(_i: int): show_limit.call())
	show_limit.call()
	dialog.confirmed.connect(func():
		var expected: Dictionary
		if value(kind) == "Measurement":
			expected = {"Measurement": quantity(predicted.value, str(value(unit)), 0, bound.value)}
		elif value(kind) == "NoVisibleChange":
			expected = {"Observation": "NoVisibleChange"}
		else:
			expected = {"Observation": {str(value(kind)): {"color": "White"}}}
		var predictions: Array = []
		for registered: Dictionary in claim.predictions.values():
			predictions.append(registered.prediction)
		if _result(notebook.register_prediction(selected_claim, {"id": NotebookWorkspace.next_id(predictions), "statement": statement.text, "expected": expected}), tr("research_notebook.prediction_dialog.text_8")):
			refresh()
			dialog.queue_free())
	dialog.popup_centered(Vector2i(560, 440))


func _sample_dialog() -> void:
	var dialog := form_dialog(tr("research_notebook.sample_dialog.dialog"))
	var content: VBoxContainer = dialog.get_meta("content")
	var choice := option(content, tr("research_notebook.sample_dialog.choice"))
	add_option(choice, tr("research_notebook.sample_dialog.option"), 0)
	for sample: Dictionary in state.samples:
		add_option(choice, sample.label, sample.id)
	var sample_name := edit(content, tr("research_notebook.sample_dialog.sample_name"))
	var candidates := edit(content, tr("research_notebook.sample_dialog.candidates"))
	content.add_child(label(tr("research_notebook.sample_dialog.label"), "NoteLabel", true))
	choice.item_selected.connect(func(_index: int):
		for sample: Dictionary in state.samples:
			if sample.id == value(choice):
				sample_name.text = sample.label
				candidates.text = "; ".join(sample.identification_candidates))
	dialog.confirmed.connect(func():
		var guesses: Array[String] = []
		for guess: String in candidates.text.split(";"):
			if not guess.strip_edges().is_empty():
				guesses.append(guess.strip_edges())
		var id := int(value(choice))
		if id == 0:
			id = NotebookWorkspace.next_id(state.samples)
		if _result(notebook.set_sample({"id": id, "label": sample_name.text, "identification_candidates": guesses}), tr("research_notebook.sample_dialog.text")):
			refresh()
			dialog.queue_free())
	dialog.popup_centered(Vector2i(560, 280))


func _load_workspace() -> void:
	if _result(NotebookWorkspace.load_workspace(), tr("research_notebook.load_workspace.text")):
		selected_record = 0
		selected_claim = 0
		selected_records.clear()
		refresh()


func _result(response: Dictionary, success: String = "") -> bool:
	var ok := bool(response.get("ok", false))
	status_label.text = success if ok else str(response.get("error", {}).get("message", tr("research_notebook.result.text")))
	status_label.theme_type_variation = "SuccessLabel" if ok else "DangerLabel"
	status_label.tooltip_text = status_label.text
	return ok


func record_by_id(id: int) -> Dictionary:
	for record: Dictionary in state.get("records", []):
		if int(record.metadata.id) == id:
			return record
	return {}


func claim_by_id(id: int) -> Dictionary:
	for claim: Dictionary in state.get("claims", []):
		if int(claim.id) == id:
			return claim
	return {}


## The sample of a record: the player's sample, else (a record of the ammonia
## recovery, pre-heater or sulfuric acid panel) the name the panel shows for
## it, else 「試料の指定なし」.
func sample_label(metadata: Dictionary, record: Dictionary = {}) -> String:
	for sample: Dictionary in state.get("samples", []):
		if sample.id == metadata.get("sample_id"):
			return str(sample.label)
	var code := sample_code(record)
	if not code.is_empty():
		return panel_sample_name(code)
	# RT1b-2: a research job's specimen, stored as 「試料 {番号}」.
	var aliquot := str(metadata.get("aliquot", ""))
	if aliquot.begins_with(SavedText.WORK_SPECIMEN) and aliquot.trim_prefix(SavedText.WORK_SPECIMEN).is_valid_int():
		return SavedText.display(aliquot)
	return tr("research_notebook.sample_label.text")


## UI1: the filter's all-records entry (0).
static func is_all(filter: Variant) -> bool:
	return filter == null or (not filter is String and int(filter) <= 0)


## UI1: does `record` pass the sample filter (a sample's ID, or 「kind:code」 of a
## panel's sample)?
func sample_matches(record: Dictionary, filter: Variant) -> bool:
	if filter is String:
		return filter == SAMPLE_KIND_PREFIX + sample_code(record) and not record.metadata.get("sample_id")
	return int(record.metadata.get("sample_id", 0)) == int(filter)


## UI1: the aliquot names the panels and the works' daily readouts give their
## records themselves (`r1-3`, `r3a-2`, `ch1c1-5`, `factory-1-day-4`, ...) are
## internal and never shown. A bench aliquot the player named is shown.
const INTERNAL_ALIQUOT_PREFIXES := ["r1-", "r3a-", "ch1c1-", "factory-", "limestone-factory-", "acid-factory-"]

static func is_internal_aliquot(aliquot: String) -> bool:
	for prefix: String in INTERNAL_ALIQUOT_PREFIXES:
		if aliquot.begins_with(prefix): return true
	return aliquot.begins_with("region-") and aliquot.contains("factory-")


## 「{試料} ／ 手法：{手法}」 (the aliquot's line only for a name the player gave).
static func method_line(meta: Dictionary, sample: String) -> String:
	if is_internal_aliquot(str(meta.aliquot)):
		return str(TranslationServer.translate("research_notebook.render_detail.label_3")) % [sample, SavedText.display(meta.method)]
	# Panel work's aliquot is its stored work name: shown in words too.
	return str(TranslationServer.translate("research_notebook.render_detail.label_2")) % [sample, SavedText.display(meta.method), SavedText.display(meta.aliquot)]


static func method_tooltip(meta: Dictionary) -> String:
	if is_internal_aliquot(str(meta.aliquot)):
		return str(TranslationServer.translate("research_notebook.render_records.entry_tooltip_text_2")) % [SavedText.display(meta.purpose), SavedText.display(meta.method)]
	return str(TranslationServer.translate("research_notebook.render_records.entry_tooltip_text")) % [SavedText.display(meta.purpose), SavedText.display(meta.method), SavedText.display(meta.aliquot)]


const SAMPLE_KIND_PREFIX := "kind:"
## The panels' samples, in the order of the filter's entries.
const PANEL_SAMPLE_CODES := ["standard", "liquor", "sulfur", "pyrite", "absorber"]
const PANEL_SAMPLE_KEYS := {
	"standard": "recovery_panel.preheater.sample_standard", "liquor": "recovery_panel.preheater.sample_liquor",
	"sulfur": "sulfuric_panel.source_sulfur", "pyrite": "sulfuric_panel.source_pyrite",
	"absorber": "sulfuric_panel.sample_absorber"}
var _bench_samples := {}

static func panel_sample_name(code: String) -> String:
	return str(TranslationServer.translate(str(PANEL_SAMPLE_KEYS.get(code, "research_notebook.sample_label.text"))))


## UI1: which sample a panel's record is of, read from what the record keeps
## (its operations; nothing is stored for it): 「standard」 (the ammonium chloride
## standard), 「liquor」 (the mother liquor), 「sulfur」, 「pyrite」, 「absorber」 (the
## gas of the nitrous absorber test); 「bench」 for a pre-heater bench record,
## whose sample (standard or liquor) `sample_code` asks the session; empty when
## the record does not say.
static func panel_sample_code(record: Dictionary) -> String:
	var code := ""
	for step: Dictionary in record.get("steps", []):
		var operation: Variant = step.get("operation")
		if not operation is Dictionary: continue
		if operation.has("RecoverAmmoniaPilot") or operation.has("RunAmmoniaTestTower") or operation.has("DistillAmmonia") or operation.has("CalculateAmmoniaRecovery"):
			return "standard"
		if operation.has("RunPreheaterPilot"):
			return "liquor"
		if operation.has("RunLeadChamberPilot"):
			return "pyrite" if str(operation.RunLeadChamberPilot.get("conditions", {}).get("source", "")) == "Pyrite" else "sulfur"
		if operation.has("BurnInBellJar"):
			return "sulfur"
		if operation.has("TestNitrousAbsorber"):
			return "absorber"
		if operation.has("DistillWithoutLime") or operation.has("DistillWithLime"):
			code = "bench"
	return code


## UI1.1: the sample code of a record, a pre-heater bench record's from the
## session (the replay's initial flask; asked once per record per refresh).
func sample_code(record: Dictionary) -> String:
	var code := panel_sample_code(record)
	if code != "bench": return code
	var key := "%d/%s/%d" % [int(record.metadata.id), str(record.metadata.aliquot), record.steps.size()]
	if not _bench_samples.has(key):
		var asked := ""
		if notebook != null:
			asked = str(NotebookWorkspace.ensure_preheater().bench_sample(notebook, int(record.metadata.id)))
		_bench_samples[key] = asked
	return str(_bench_samples[key])


## Procedure parameter names (`step.<index>.<name>` and declared conditions).
const PARAMETER_KEYS := {
	"packing_height_m": "research_notebook.parameter_name.packing_height_m",
	"lime_ratio": "research_notebook.parameter_name.lime_ratio",
	"lime_milk_fraction": "research_notebook.parameter_name.lime_milk",
	"lime_tanks": "research_notebook.parameter_name.lime_tanks",
	"lime_residence": "research_notebook.parameter_name.lime_residence",
	"stages": "research_notebook.parameter_name.stages",
	"steam_ratio": "research_notebook.parameter_name.steam_ratio",
	"endpoint_volume_m3": "research_notebook.parameter_name.endpoint_volume_m3",
	"fraction": "research_notebook.condition_label.text_2",
	"mass_kg": "research_notebook.parameter_name.mass_kg",
	"temperature_k": "research_notebook.condition_label.text_3",
	"power_w": "research_notebook.parameter_name.power_w",
	"evaporation_fraction": "research_notebook.parameter_name.evaporation_fraction",
	"seconds": "research_notebook.parameter_name.seconds",
	"water_kg": "research_notebook.parameter_name.water_kg",
	"wash_water_kg": "research_notebook.parameter_name.wash_water_kg",
	"tare_kg": "research_notebook.condition_label.text_4",
	"sulfur_kg": "sulfuric_panel.reagent_sulfur",
	"nitre_kg": "sulfuric_panel.reagent_nitre",
	"air_ratio": "sulfuric_panel.parameter_air",
	"nitre_per_100_sulfur": "sulfuric_panel.instrument_nitre",
	"chamber_volume_m3": "sulfuric_panel.parameter_chamber",
}


static func condition_label(key: String) -> String:
	if key in ["base_volume", "added_volume"]:
		return str(TranslationServer.translate("research_notebook.condition_label.text"))
	var parts := key.split(".")
	if parts.size() == 3 and parts[0] == "step" and parts[1].is_valid_int():
		# Steps are listed from 1 in the record details ("01", "02", …).
		return str(TranslationServer.translate("research_notebook.condition_label.text_5")) % [int(parts[1]) + 1, parameter_name(parts[2])]
	return parameter_name(key)


static func parameter_name(name: String) -> String:
	return str(TranslationServer.translate(PARAMETER_KEYS[name])) if PARAMETER_KEYS.has(name) else name


static func quantity(value_number: float, unit: String, uncertainty: float = 0, bound: float = 0) -> Dictionary:
	return {"value": value_number, "unit": unit, "standard_uncertainty": uncertainty, "maximum_error": bound}


## R3b.1: the pilot's 「予熱部で追い出した二酸化炭素」 is stored in kg/day and
## shown per kg of mother liquor, like the pilot's result line (display only:
## the stored reading is unchanged). The factor comes from the pre-heater
## session's own conversion; a record without it keeps the stored unit.
var _co2_scales: Dictionary = {}

func co2_scale(record_id: int) -> float:
	if not _co2_scales.has(record_id):
		var scale := NAN
		var preheater: RefCounted = NotebookWorkspace.preheater
		if preheater != null:
			var response: Dictionary = preheater.pilot_co2_scale(record_id)
			if response.get("ok", false): scale = float(response.scale)
		_co2_scales[record_id] = scale
	return float(_co2_scales[record_id])


func shown_reading(record_id: int, reading: Dictionary) -> Dictionary:
	if str(reading.get("instrument", "")) != "pilot-preheater-co2" or str(reading.get("unit", "")) != "KilogramPerDay":
		return reading
	var scale := co2_scale(record_id)
	if is_nan(scale): return reading
	var shown := reading.duplicate()
	for key: String in ["value", "standard_uncertainty", "maximum_error", "resolution"]:
		if shown.has(key): shown[key] = float(shown[key]) * scale
	shown["unit"] = "GramPerKilogramLiquor"
	return shown


## The graph's y series in the same unit (all points converted, or none).
func _shown_series(series: Dictionary, measurement: Variant) -> Dictionary:
	if not measurement is Dictionary or str(measurement.get("instrument", "")) != "pilot-preheater-co2" or str(series.get("y_unit", "")) != "KilogramPerDay":
		return series
	var points: Array = []
	for point: Dictionary in series.get("points", []):
		var scale := co2_scale(int(point.record))
		if is_nan(scale): return series
		var converted: Dictionary = point.duplicate(true)
		for key: String in ["value", "standard_uncertainty", "maximum_error"]:
			if converted.y.has(key): converted.y[key] = float(converted.y[key]) * scale
		points.append(converted)
	var shown := series.duplicate()
	shown["points"] = points
	shown["y_unit"] = "GramPerKilogramLiquor"
	return shown


static func quantity_text(reading: Dictionary) -> String:
	# NUC1S: a detector's reading is far below the resolution rule's digits.
	if str(reading.get("instrument", "")).begins_with("nuc-"):
		var radiation: GDScript = load("res://scripts/nuclear_view.gd")
		return str(radiation.reading_line(reading))
	if str(reading.get("instrument", "")).begins_with("potm-assay-"):
		var materials: GDScript = load("res://scripts/pot_materials_view.gd")
		return str(materials.reading_line(reading))
	if str(reading.get("instrument", "")).begins_with("al-assay-"):
		var smelter: GDScript = load("res://scripts/aluminium_view.gd")
		return str(smelter.reading_line(reading))
	if str(reading.get("instrument", "")) == "resin-electrometer":
		var resin: GDScript = load("res://scripts/resin_view.gd")
		return str(TranslationServer.translate("resin_panel.reading.resistance")) % str(resin._scientific_text(float(reading.get("value", 0))))
	if str(reading.get("instrument", "")).begins_with("pharma-") or str(reading.get("instrument", "")).begins_with("food-"):
		var ferm2: GDScript = load("res://scripts/ferm2_view.gd")
		return str(ferm2.reading_line(reading, ""))
	if str(reading.get("instrument", "")) in ["ferm-polarimeter", "ferm-balling-scale", "ferm-refractometer", "ferm-ethanol-fraction", "ferm-acetic-fraction", "ferm-reducing-sugar"]:
		var ferm: GDScript = load("res://scripts/fermentation_panel.gd")
		return str(ferm.reading_line(reading, ""))
	# ADV1S: the field-j benches' analyses, in their panels' words.
	if AdvText.INSTRUMENTS.has(str(reading.get("instrument", ""))):
		return AdvText.reading_line(reading)
	var unit := str(reading.get("unit", ""))
	var resolution := float(reading.get("resolution", 0.001))
	var digits := clampi(int(ceil(-log(maxf(resolution, 0.000001)) / log(10.0))), 0, 6)
	var value := float(reading.get("value", 0))
	var uncertainty := float(reading.get("standard_uncertainty", 0))
	if unit in DETECTION_UNITS and UncertaintyText.is_below(value, uncertainty):
		return UncertaintyText.not_detected(uncertainty, str(UNITS.get(unit, unit)))
	if unit == "Kelvin":
		# TXT4: temperatures are shown in ℃ (an offset; the uncertainty is the same).
		return "%.*f ± %.*f ℃" % [digits, value - 273.15, mini(digits + 1, 6), uncertainty]
	var measured := "%.*f ± %.*f" % [digits, value, mini(digits + 1, 6), uncertainty]
	return "pH " + measured if unit == "Ph" else measured + " " + str(UNITS.get(unit, unit))


static func operation_text(operation: Variant) -> String:
	if is_blank(operation):
		return blank_text(operation_text(operation.Blank.of))
	if not operation is Dictionary or operation.is_empty():
		return str(TranslationServer.translate("research_notebook.operation_text.text"))
	var kind := str(operation.keys()[0])
	var data: Dictionary = operation[kind] if operation[kind] is Dictionary else {}
	var field_j := AdvText.operation_text(kind, data)
	if not field_j.is_empty(): return field_j
	match kind:
		"RunAmmoniaTestTower": return str(TranslationServer.translate("research_notebook.operation_text.text_2"))
		"RecordAmmoniaFactory": return str(TranslationServer.translate("research_notebook.operation_text.text_3"))
		"DistillAmmonia": return str(TranslationServer.translate("research_notebook.operation_text.text_4"))
		"RecoverAmmoniaPilot": return str(TranslationServer.translate("research_notebook.build_ui.text"))
		"CalculateAmmoniaRecovery": return str(TranslationServer.translate("research_notebook.operation_text.text_5"))
		# R3b: the pre-heater study (docs/design/r3-preheater.md).
		"DistillWithoutLime": return str(TranslationServer.translate("recovery_panel.preheater.distill_without_lime"))
		"DistillWithLime": return str(TranslationServer.translate("recovery_panel.preheater.distill_with_lime"))
		"CalculateAmmoniaAmount": return str(TranslationServer.translate("recovery_panel.preheater.calculate"))
		"RunPreheaterPilot": return str(TranslationServer.translate("recovery_panel.ready.run_pilot"))
		"BurnInBellJar": return str(TranslationServer.translate("sulfuric_panel.burn"))
		"TestSulfatePrecipitate": return str(TranslationServer.translate("sulfuric_panel.add_acid"))
		"CalculateSulfateFraction": return str(TranslationServer.translate("sulfuric_panel.calculate"))
		"RunLeadChamberPilot": return str(TranslationServer.translate("recovery_panel.ready.run_pilot"))
		# CH1c-2: a lead-chamber works' production day (CH1b).
		"RecordLeadChamberFactory": return str(TranslationServer.translate("research_notebook.operation_text.lead_chamber_factory"))
		# R3c: an ammonia-route works' limestone per t of product.
		"RecordLimestoneFactory": return str(TranslationServer.translate("research_notebook.operation_text.limestone_factory"))
		"TestNitrousAbsorber": return str(TranslationServer.translate("sulfuric_panel.tab_absorber"))
		"Transfer": return str(TranslationServer.translate("research_notebook.operation_text.text_6")) % [_vessel_or_default(data, "from"), _vessel_or_default(data, "to"), float(data.get("fraction", 0))]
		"SetBath":
			# Without a temperature the bath was removed: a sentence of its own.
			if data.get("temperature_k") == null:
				return str(TranslationServer.translate("research_notebook.operation_text.text_9"))
			return str(TranslationServer.translate("research_notebook.operation_text.text_8")) % str(data.temperature_k)
		"Calibrate": return str(TranslationServer.translate("research_notebook.operation_text.text_10")) % (instrument_name(str(data.instrument)) if data.has("instrument") else str(TranslationServer.translate("research_notebook.operation_text.text_11")))
		"Measure": return str(TranslationServer.translate("research_notebook.operation_text.text_12")) % [vessel_name(str(data.get("vessel", ""))), instrument_name(str(data.get("instrument", "")))]
		"Observe": return str(TranslationServer.translate("research_notebook.operation_text.text_13")) % _vessel_or_default(data, "vessel")
		"Mix": return str(TranslationServer.translate("research_notebook.operation_text.text_14")) % _vessel_or_default(data, "vessel")
		"Advance": return str(TranslationServer.translate("research_notebook.operation_text.text_15")) % float(data.get("seconds", 0))
		"SetHeater": return str(TranslationServer.translate("research_notebook.operation_text.text_16")) % float(data.get("power_w", 0))
		"WeighAdd": return str(TranslationServer.translate("research_notebook.operation_text.text_17")) % float(data.get("mass_kg", 0))
		"FlameTest": return vessel_name(str(data.get("vessel", ""))) + str(TranslationServer.translate("research_notebook.operation_text.text_18"))
		"FilterWet": return str(TranslationServer.translate("research_notebook.operation_text.text_19"))
		"WashCrystals": return str(TranslationServer.translate("research_notebook.operation_text.text_20")) % (float(data.get("wash_water_kg", 0)) * 1000)
		"EvaporateFor": return str(TranslationServer.translate("research_notebook.operation_text.text_21")) % [float(data.get("seconds", 0)), float(data.get("power_w", 0))]
		"Filter": return str(TranslationServer.translate("research_notebook.operation_text.text_22"))
		"Indicate": return str(TranslationServer.translate("research_notebook.operation_text.text_23"))
		"Evaporate": return str(TranslationServer.translate("research_notebook.operation_text.text_24")) % float(data.get("water_kg", 0))
		"Dry": return str(TranslationServer.translate("research_notebook.operation_text.text_25"))
		# MET1c 「冶金の実験」: the panel's buttons.
		"SampleLot": return str(TranslationServer.translate("metallurgy_panel.weigh"))
		"ReceiveLot": return str(TranslationServer.translate("metallurgy_panel.receive"))
		"HandOverLot":
			# FIX6: records name both benches; older ones have no keys.
			if data.get("source") == null or data.get("destination") == null:
				return str(TranslationServer.translate("adv_panel.transfer.button"))
			return str(TranslationServer.translate("adv_panel.transfer.route")) % [SavedText.panel_name(str(data.source)), SavedText.panel_name(str(data.destination))]
		"FireCrucible": return str(TranslationServer.translate("metallurgy_panel.crucible.fire"))
		"WeighLot": return str(TranslationServer.translate("metallurgy_panel.assay.weigh"))
		"CarbonizeInRetort": return str(TranslationServer.translate("metallurgy_panel.retort.run"))
		"DigestInAcid": return str(TranslationServer.translate("metallurgy_panel.assay.digest"))
		"IgnitePrecipitate": return str(TranslationServer.translate("metallurgy_panel.assay.ignite"))
		"CalculateIronFraction": return str(TranslationServer.translate("metallurgy_panel.assay.calculate"))
		# MET3S: the lead and silver items of the same panel.
		"FireLeadFurnace": return str(TranslationServer.translate("metallurgy_panel.lead.fire"))
		"AssayLead": return str(TranslationServer.translate("metallurgy_panel.lead_assay.button"))
		"CalculateLeadFraction": return str(TranslationServer.translate("metallurgy_panel.lead_assay.calculate"))
		"CalculateSilverFraction": return str(TranslationServer.translate("metallurgy_panel.cupel.calculate"))
		"Cupel": return str(TranslationServer.translate("metallurgy_panel.cupel.button"))
		"ReduceLitharge": return str(TranslationServer.translate("metallurgy_panel.reduce.button"))
		"PattinsonStep": return str(TranslationServer.translate("metallurgy_panel.pattinson.button"))
		# MET4S: the zinc tab.
		"RoastZincOre": return str(TranslationServer.translate("metallurgy_panel.zn.roast.button"))
		"DistilZinc": return str(TranslationServer.translate("metallurgy_panel.zn.retort.button"))
		"AssayZinc": return str(TranslationServer.translate("metallurgy_panel.zn.assay.button"))
		"CalculateZincFraction": return str(TranslationServer.translate("metallurgy_panel.zn.assay.calculate"))
		"ParkesDesilver": return str(TranslationServer.translate("metallurgy_panel.zn.parkes.button"))
		"DistilZincCrust": return str(TranslationServer.translate("metallurgy_panel.zn.crust.button"))
		"DezincLead": return str(TranslationServer.translate("metallurgy_panel.zn.dezinc.button"))
		# MET5S: the tin and mercury tabs.
		"CalcineTinOre": return str(TranslationServer.translate("metallurgy_panel.tin.calcine.button"))
		"SmeltTin": return str(TranslationServer.translate("metallurgy_panel.tin.smelt.button"))
		"SmeltTinSlag": return str(TranslationServer.translate("metallurgy_panel.tin.slag.button"))
		"RefineTin": return str(TranslationServer.translate("metallurgy_panel.tin.refine.button"))
		"CastBronze": return str(TranslationServer.translate("metallurgy_panel.tin.bronze.button"))
		"DipTinplate": return str(TranslationServer.translate("metallurgy_panel.tin.plate.button"))
		"AssayTin": return str(TranslationServer.translate("metallurgy_panel.tin.assay.button"))
		"CalculateTinFraction": return str(TranslationServer.translate("metallurgy_panel.tin.assay.calculate"))
		"RoastCinnabar": return str(TranslationServer.translate("metallurgy_panel.hg.roast.button"))
		"AssayMercury": return str(TranslationServer.translate("metallurgy_panel.hg.assay.button"))
		"CalculateMercuryFraction": return str(TranslationServer.translate("metallurgy_panel.hg.assay.calculate"))
		"GrindEthiops": return str(TranslationServer.translate("metallurgy_panel.hg.grind.button"))
		"SublimeVermilion": return str(TranslationServer.translate("metallurgy_panel.hg.sublime.button"))
		"PatioHeap": return str(TranslationServer.translate("metallurgy_panel.patio.heap.button"))
		"DistilAmalgam": return str(TranslationServer.translate("metallurgy_panel.patio.distil.button"))
		# CER1c 「窯業の実験」: the panel's buttons.
		"AddToBatch": return str(TranslationServer.translate("ceramics_panel.glass.weigh_batch"))
		"MeltBatch": return str(TranslationServer.translate("ceramics_panel.glass.melt"))
		"FormGlass", "MouldSpecimens": return str(TranslationServer.translate("ceramics_panel.form"))
		"AnnealGlass":
			if str(data.get("cooling", "")) == "InAir": return str(TranslationServer.translate("ceramics_panel.glass.cool_in_air"))
			return str(TranslationServer.translate("ceramics_panel.glass.anneal"))
		"ObserveGlass", "ObserveLime", "ObservePorcelain": return str(TranslationServer.translate("ceramics_panel.observe"))
		"CalcineLot": return str(TranslationServer.translate("ceramics_panel.lime.calcine"))
		"SlakeLime": return str(TranslationServer.translate("ceramics_panel.lime.slake"))
		"AddToMortar": return str(TranslationServer.translate("ceramics_panel.lime.mortar"))
		# GEO1d-3b 「磁器」: the porcelain bench's buttons.
		"AddToBody": return str(TranslationServer.translate("ceramics_panel.porcelain.weigh_body"))
		"AddToGlaze": return str(TranslationServer.translate("ceramics_panel.porcelain.weigh_glaze"))
		"FireBody": return str(TranslationServer.translate("ceramics_panel.porcelain.fire_body"))
		"GlazePiece": return str(TranslationServer.translate("ceramics_panel.porcelain.fire_glaze"))
		"TestAbsorption": return str(TranslationServer.translate("ceramics_panel.porcelain.absorption"))
		"CureSpecimens": return str(TranslationServer.translate("ceramics_panel.lime.cure"))
		"TestStrength": return str(TranslationServer.translate("ceramics_panel.lime.test"))
		# ACID2c 「酸と肥料の実験」: the panel's buttons.
		"GenerateHclGas": return str(TranslationServer.translate("fertilizer_panel.hcl.generate"))
		"AbsorbHclGas": return str(TranslationServer.translate("fertilizer_panel.hcl.absorb"))
		"MixSuperphosphate": return str(TranslationServer.translate("fertilizer_panel.superphosphate.mix"))
		"CureSuperphosphate": return str(TranslationServer.translate("fertilizer_panel.superphosphate.cure"))
		"CombineAmmoniaFeeds": return str(TranslationServer.translate("fertilizer_panel.ammonium_sulfate.combine"))
		"CrystallizeAmmoniumSulfate": return str(TranslationServer.translate("fertilizer_panel.ammonium_sulfate.crystallize"))
		"ExtractPhosphorus": return str(TranslationServer.translate("fertilizer_panel.analysis.extract"))
		"PrecipitatePhosphorus": return str(TranslationServer.translate("fertilizer_panel.analysis.precipitate"))
		"IgnitePyrophosphate": return str(TranslationServer.translate("fertilizer_panel.analysis.ignite"))
		"CalculatePhosphorusFraction": return str(TranslationServer.translate("fertilizer_panel.analysis.calculate"))
		"TitrateFertilizerAcid": return str(TranslationServer.translate("fertilizer_panel.titrate"))
		"ObserveFertilizer": return str(TranslationServer.translate("fertilizer_panel.observe"))
		"AnalyzeWater": return str(TranslationServer.translate("water_panel.record.operation"))
		# FAT1c 「油脂の実験」: the panel's buttons.
		"AddToSoapPot": return str(TranslationServer.translate("metallurgy_panel.assay.weigh"))
		"CausticizeLye": return str(TranslationServer.translate("soap_panel.causticize"))
		"SaponifyKettle": return str(TranslationServer.translate("soap_panel.saponify"))
		"SaltOutSoap": return str(TranslationServer.translate("soap_panel.salt_out"))
		"TakeOutSoap": return str(TranslationServer.translate("soap_panel.take_out"))
		"DoseSoapSolution": return str(TranslationServer.translate("soap_panel.dose"))
		"TitrateLot": return str(TranslationServer.translate("soap_panel.titrate"))
		"ObserveSoap": return str(TranslationServer.translate("ceramics_panel.observe"))
		# ELEC1c 「電気の実験」: the panel's buttons.
		"PrepareElectroSolution": return str(TranslationServer.translate("elec_panel.prepare_solution"))
		"AssembleDaniellCell": return str(TranslationServer.translate("elec_panel.assemble_daniell"))
		"AssembleElectrolysisCell": return str(TranslationServer.translate("elec_panel.assemble_electrolysis"))
		"MeasureOpenCircuitVoltage": return str(TranslationServer.translate("elec_panel.measure_voltage"))
		"DischargeDaniellBattery": return str(TranslationServer.translate("elec_panel.discharge"))
		"ElectrolyzeWithBattery": return str(TranslationServer.translate("elec_panel.electrolyze_battery"))
		"ElectrolyzeWithPowerSupply": return str(TranslationServer.translate("elec_panel.electrolyze_supply"))
		"WeighElectroElectrode": return str(TranslationServer.translate("elec_panel.weigh_electrodes"))
		"CalculateElectrodeMassChange": return str(TranslationServer.translate("elec_panel.weigh_electrodes"))
		"CalculateCurrentEfficiency": return str(TranslationServer.translate("elec_panel.copper.word.efficiency"))
		"MeasureElectroGasVolume": return str(TranslationServer.translate("elec_panel.measure_gas"))
		"DisassembleElectroCell":
			# MET2S-1: the refining cell is taken apart with its own button's words.
			if str(data.get("cell", "")).contains("-refcell-"): return str(TranslationServer.translate("elec_panel.copper.refine.disassemble"))
			return str(TranslationServer.translate("elec_panel.disassemble"))
		# MET2S-1 「電気の実験」の銅と「冶金の実験」の硫化銅.
		"ChargeWetCopperTank": return str(TranslationServer.translate("elec_panel.copper.wet.charge"))
		"AddToWetCopperTank": return str(TranslationServer.translate("elec_panel.copper.wet.add"))
		"RunWetCopperTank": return str(TranslationServer.translate("elec_panel.copper.wet.run"))
		"SeparateWetCopperTank": return str(TranslationServer.translate("elec_panel.copper.wet.separate"))
		"AssayWetCopperLiquor": return str(TranslationServer.translate("elec_panel.copper.wet.assay_liquor"))
		"AssayWetCopperSolid": return str(TranslationServer.translate("elec_panel.copper.wet.assay_solid"))
		"ChargeCopperHearth": return str(TranslationServer.translate("elec_panel.copper.fire.charge"))
		"AddToCopperHearth": return str(TranslationServer.translate("elec_panel.copper.fire.add"))
		"BlowCopperHearth": return str(TranslationServer.translate("elec_panel.copper.fire.blow" if bool(data.get("air", true)) else "elec_panel.copper.fire.hold"))
		"PoleCopperHearth": return str(TranslationServer.translate("elec_panel.copper.fire.pole"))
		"SkimCopperHearth": return str(TranslationServer.translate("elec_panel.copper.fire.skim"))
		"SampleCopperHearth": return str(TranslationServer.translate("elec_panel.copper.fire.sample"))
		"CastCopperAnode": return str(TranslationServer.translate("elec_panel.copper.fire.cast"))
		"AssayCopperSample": return str(TranslationServer.translate("elec_panel.copper.fire.assay"))
		"PrepareRefiningBath": return str(TranslationServer.translate("elec_panel.copper.refine.bath"))
		"AssembleRefiningCell": return str(TranslationServer.translate("elec_panel.copper.refine.assemble"))
		"RunRefiningCell": return str(TranslationServer.translate("elec_panel.copper.refine.run"))
		"AssayRefiningBath": return str(TranslationServer.translate("elec_panel.copper.refine.assay_bath"))
		"AssayRefiningSolid": return str(TranslationServer.translate("elec_panel.copper.refine.assay_solid"))
		"FireCopperRoast": return str(TranslationServer.translate("metallurgy_panel.cu.roast.button"))
		"FireCopperMatteFurnace": return str(TranslationServer.translate("metallurgy_panel.cu.matte.button"))
		"BlowCopperConverter": return str(TranslationServer.translate("metallurgy_panel.cu.converter.button"))
		"ObserveElectro": return str(TranslationServer.translate("ceramics_panel.observe"))
		# ORG1e 「有機の実験」: the panel's buttons.
		"PourOrganic": return str(TranslationServer.translate("organic_panel.weigh"))
		"DistillCoalTar", "DistillSpirit": return str(TranslationServer.translate("organic_panel.distill"))
		"SampleAtTotalReflux": return str(TranslationServer.translate("organic_panel.reflux"))
		"MeasureSpiritStrength": return str(TranslationServer.translate("organic_panel.measure_strength"))
		"CalculateStillStages": return str(TranslationServer.translate("organic_panel.calculate_stages"))
		"ObserveOrganic": return str(TranslationServer.translate("ceramics_panel.observe"))
		# ORG1d-2 「有機の実験」の染色: the tab's buttons.
		"CutCloth": return str(TranslationServer.translate("dyeing_panel.op.cut"))
		"OilCloth": return str(TranslationServer.translate("dyeing_panel.op.oil"))
		"MordantCloth": return str(TranslationServer.translate("dyeing_panel.op.mordant"))
		"DyeCloth": return str(TranslationServer.translate("dyeing_panel.op.dye"))
		"SoapCloth": return str(TranslationServer.translate("dyeing_panel.work.soap"))
		"TestLightFastness": return str(TranslationServer.translate("dyeing_panel.op.light_test"))
		"TestWashingFastness": return str(TranslationServer.translate("dyeing_panel.op.washing_test"))
		"TestRubbingFastness": return str(TranslationServer.translate("dyeing_panel.op.rubbing_test"))
		"ObserveDye": return str(TranslationServer.translate("dyeing_panel.op.observe"))
		"ReceiveDyePaste": return str(TranslationServer.translate("petroleum_lab.op.receive"))
		# ELEC2c 「食塩の電気分解」: the tab's buttons.
		"PrepareSaltBrine": return str(TranslationServer.translate("salt_panel.prepare_brine"))
		"AssembleDiaphragmCell": return str(TranslationServer.translate("salt_panel.assemble"))
		"RunDiaphragmCell": return str(TranslationServer.translate("salt_panel.run"))
		"AnalyseCellGas": return str(TranslationServer.translate("salt_panel.analyse_gas"))
		"TitrateCatholyte": return str(TranslationServer.translate("salt_panel.titrate"))
		"AbsorbChlorine": return str(TranslationServer.translate("salt_panel.absorb"))
		"AssayAvailableChlorine": return str(TranslationServer.translate("salt_panel.assay"))
		# HP1c 「高圧の実験」: the screen's operations.
		"HpWashGas": return str(TranslationServer.translate("hp_panel.op.wash"))
		"HpDeoxidizeGas": return str(TranslationServer.translate("hp_panel.op.deoxidize"))
		"HpBurnHydrogen": return str(TranslationServer.translate("hp_panel.op.burn"))
		"HpMixGases": return str(TranslationServer.translate("lab_bench.build_bench.button_2"))
		"HpDryGas": return str(TranslationServer.translate("hp_panel.op.dry"))
		"HpCompressGas": return str(TranslationServer.translate("hp_panel.op.compress"))
		"HpRunSynthesisTube": return str(TranslationServer.translate("hp_panel.op.synthesis"))
		"HpTitrateAmmonia": return str(TranslationServer.translate("hp_panel.op.titrate"))
		"HpMeasureGasWater": return str(TranslationServer.translate("hp_panel.op.water"))
		"HpAnalyseGas": return str(TranslationServer.translate("hp_panel.op.analyse"))
		"HpWeighLot": return str(TranslationServer.translate("organic_panel.weigh"))
		"HpObserve": return str(TranslationServer.translate("ceramics_panel.observe"))
		# HP1f-1.2 「石炭のガス」: the tab's operations.
		"CoalRunGenerator":
			var screen: GDScript = load("res://scripts/high_pressure_panel.gd")
			return str(TranslationServer.translate("hp_panel.op.generate")) + "　" + str(TranslationServer.translate(screen.GENERATOR_KEYS.get(str(data.get("generator", "")), "")))
		"CoalShiftGas": return str(TranslationServer.translate("hp_panel.op.shift"))
		"CoalScrubGas": return str(TranslationServer.translate("hp_panel.op.scrub"))
		"CoalCopperWash": return str(TranslationServer.translate("hp_panel.op.copper"))
		"CoalRegenerateLiquor": return str(TranslationServer.translate("hp_panel.op.regenerate"))
		"CoalAnalyseGas": return str(TranslationServer.translate("hp_panel.op.analyse"))
		"CoalMeasureCarbonMonoxide": return str(TranslationServer.translate("hp_panel.op.coal_trace"))
		# HP1f-2.2 「空気の分離」「コークス炉ガス」: the tabs' operations.
		"AirLiquefy": return str(TranslationServer.translate("hp_panel.op.air_liquefy"))
		"AirBoilOff": return str(TranslationServer.translate("hp_panel.op.air_boil_off"))
		"AirRunPlant": return str(TranslationServer.translate("hp_panel.op.air_plant"))
		"CokeWaterWash": return str(TranslationServer.translate("hp_panel.op.coke_water_wash"))
		"CokeAmmoniaWash": return str(TranslationServer.translate("hp_panel.op.coke_ammonia_wash"))
		"CokeSeparate": return str(TranslationServer.translate("hp_panel.op.coke_separate"))
		# POLY1b-2 「高分子の実験」のゴム: the screen's operations.
		"PourRubber": return str(TranslationServer.translate("rubber_panel.op.pour"))
		"WeighRubber": return str(TranslationServer.translate("organic_panel.weigh"))
		"CoagulateLatex": return str(TranslationServer.translate("rubber_panel.op.coagulate"))
		"MillSulphur": return str(TranslationServer.translate("rubber_panel.op.mill"))
		"CureRubber":
			var rubber: GDScript = load("res://scripts/rubber_view.gd")
			return str(TranslationServer.translate("rubber_panel.op.cure")) + "　" + str(rubber.cure_conditions_text(float(data.get("temperature_k", 273.15)) - 273.15, float(data.get("minutes", 0.0))))
		"AssayCombinedSulphur": return str(TranslationServer.translate("rubber_panel.op.assay"))
		"SwellRubber": return str(TranslationServer.translate("rubber_panel.op.swell"))
		"StretchRubber": return str(TranslationServer.translate("rubber_panel.op.stretch"))
		"ObserveRubber": return str(TranslationServer.translate("ceramics_panel.observe"))
		# POLY1c-3 「高分子の実験」の樹脂: the screen's operations.
		"PourResin": return str(TranslationServer.translate("rubber_panel.op.pour"))
		"WeighResin": return str(TranslationServer.translate("organic_panel.weigh"))
		"DistillWoodResin": return str(TranslationServer.translate("resin_panel.op.distill"))
		"OxidizeMethanolResin": return str(TranslationServer.translate("resin_panel.op.oxidize"))
		"MakeHexaResin": return str(TranslationServer.translate("resin_panel.op.hexa"))
		"CondensePhenolicResin": return str(TranslationServer.translate("resin_panel.op.condense"))
		"CompoundPhenolicResin": return str(TranslationServer.translate("resin_panel.op.compound"))
		"CurePhenolicResin":
			var resin: GDScript = load("res://scripts/resin_view.gd")
			return str(TranslationServer.translate("resin_panel.op.cure")) + "　" + str(resin.conditions_text({"temperature_c": float(data.get("temperature_k", 273.15)) - 273.15, "pressure_atm": float(data.get("pressure_pa", 101325.0)) / 101325.0, "minutes": float(data.get("minutes", 0.0))}))
		"CoagulateMilkResin": return str(TranslationServer.translate("resin_panel.op.milk"))
		"HardenCaseinResin": return str(TranslationServer.translate("resin_panel.op.harden"))
		"TestResinSolvent": return str(TranslationServer.translate("resin_panel.op.solvent"))
		"TestResinHeat": return str(TranslationServer.translate("resin_panel.op.heat"))
		# The measuring of a piece: one combined operation.
		"MeasureResinPiece": return str(TranslationServer.translate("resin_panel.op.measure"))
		"ObserveResin": return str(TranslationServer.translate("ceramics_panel.observe"))
		# POLY1d-3 「高分子の実験」の再生セルロース: the screen's operations.
		"PourCellulose": return str(TranslationServer.translate("rubber_panel.op.pour"))
		"WeighCellulose": return str(TranslationServer.translate("organic_panel.weigh"))
		"MakeCs2Cellulose":
			return str(TranslationServer.translate("rayon_panel.op.make_cs2_electric" if str(data.get("route", "")) == "electric_furnace" else "rayon_panel.op.make_cs2_retort"))
		"CookPulpCellulose":
			return str(TranslationServer.translate("rayon_panel.op.cook_soda" if str(data.get("method", "")) == "soda" else "rayon_panel.op.cook_sulfite"))
		"PurifyPulpCellulose": return str(TranslationServer.translate("rayon_panel.op.purify_pulp"))
		"SteepAgeCellulose": return str(TranslationServer.translate("rayon_panel.op.steep_and_age"))
		"XanthateCellulose": return str(TranslationServer.translate("rayon_panel.op.xanthate"))
		"DissolveRipenCellulose": return str(TranslationServer.translate("rayon_panel.op.dissolve_and_ripen"))
		"SpinViscoseRayonCellulose": return str(TranslationServer.translate("rayon_panel.op.spin_viscose_rayon"))
		"CastCellophaneCellulose": return str(TranslationServer.translate("rayon_panel.op.cast_cellophane"))
		"PrepareCuprammoniumCellulose": return str(TranslationServer.translate("rayon_panel.op.prepare_cuprammonium"))
		"SpinCuprammoniumCellulose": return str(TranslationServer.translate("rayon_panel.op.spin_cuprammonium"))
		"MeasureCellulose", "TestCelluloseIdentification": return str(TranslationServer.translate("rayon_panel.op.test_properties"))
		"ObserveCellulose": return str(TranslationServer.translate("ceramics_panel.observe"))
		# HP1e-3 「硝酸」: the tab's operations.
		"NitricRetort": return str(TranslationServer.translate("nitric_panel.op.retort"))
		"NitricOxidizeAmmonia": return str(TranslationServer.translate("nitric_panel.op.oxidize"))
		"NitricAbsorbGas": return str(TranslationServer.translate("nitric_panel.op.absorb"))
		"NitricSodaBottle": return str(TranslationServer.translate("nitric_panel.op.soda"))
		"NitricTitrate": return str(TranslationServer.translate("nitric_panel.op.titrate"))
		"NitricHydrometer": return str(TranslationServer.translate("nitric_panel.op.hydrometer"))
		"NitricVentGas": return str(TranslationServer.translate("nitric_panel.op.vent"))
		"NitricWeighLot": return str(TranslationServer.translate("nitric_panel.op.weigh"))
		"NitricObserve": return str(TranslationServer.translate("nitric_panel.op.observe"))
		"NitricPour": return str(TranslationServer.translate("nitric_panel.op.pour"))
		# PET1c-2 「石油の実験」: the screen's operations.
		"ReceivePetroleum": return str(TranslationServer.translate("petroleum_lab.op.receive"))
		"PourPetroleum": return str(TranslationServer.translate("petroleum_lab.op.pour"))
		"WeighPetroleum": return str(TranslationServer.translate("petroleum_lab.op.weigh"))
		"RetortShale": return str(TranslationServer.translate("petroleum_lab.op.retort"))
		"DistillPetroleum": return str(TranslationServer.translate("petroleum_lab.op.distill"))
		"WashOilAcid": return str(TranslationServer.translate("petroleum_lab.op.wash_acid"))
		"WashOilSoda": return str(TranslationServer.translate("petroleum_lab.op.wash_soda"))
		"PressParaffin": return str(TranslationServer.translate("petroleum_lab.op.press"))
		"FireTestOil": return str(TranslationServer.translate("petroleum_lab.op.fire_test"))
		"MeasureOilGravity": return str(TranslationServer.translate("petroleum_lab.op.gravity"))
		"ObservePetroleum": return str(TranslationServer.translate("petroleum_lab.op.observe"))
		# FERM1-3 「発酵と糖の実験」: the screen's operations.
		"PourFerm": return str(TranslationServer.translate("rubber_panel.op.pour"))
		"WeighFerm": return str(TranslationServer.translate("organic_panel.weigh"))
		"ObserveFerm": return str(TranslationServer.translate("ceramics_panel.observe"))
		"PressJuiceFerm": return str(TranslationServer.translate("ferm_panel.op.extract_juice"))
		"MashMaltFerm": return str(TranslationServer.translate("ferm_panel.op.saccharify_malt"))
		"CookAcidFerm": return str(TranslationServer.translate("ferm_panel.op.saccharify_acid"))
		"FermentAlcoholFerm": return str(TranslationServer.translate("ferm_panel.op.ferment_alcohol"))
		"FermentAceticFerm": return str(TranslationServer.translate("ferm_panel.op.ferment_acetic"))
		"StripBeerFerm": return str(TranslationServer.translate("ferm_panel.op.send_to_still"))
		"TestFerm": return str(TranslationServer.translate("ferm_panel.op.tests_heading"))
	# ELEC4S 「アルミニウム」, NUC1S 「放射能」.
	var smelter: GDScript = load("res://scripts/aluminium_view.gd")
	if smelter.OPERATIONS.has(kind): return str(TranslationServer.translate(smelter.OPERATIONS[kind]))
	var materials: GDScript = load("res://scripts/pot_materials_view.gd")
	if materials.OPERATIONS.has(kind): return str(TranslationServer.translate(materials.OPERATIONS[kind]))
	var radiation: GDScript = load("res://scripts/nuclear_view.gd")
	if radiation.OPERATIONS.has(kind): return str(TranslationServer.translate(radiation.OPERATIONS[kind]))
	# FERM2-4 「医薬の実験」「食品の実験」.
	var ferm2_name := ferm2_operation_name(kind)
	if not ferm2_name.is_empty(): return ferm2_name
	return str(TranslationServer.translate("research_notebook.operation_text.text_26"))


## FERM2-4: the name of a pharmaceutical or food bench operation (`PourPharma`,
## `DefecateFood`, ...); empty for any other.
static func ferm2_operation_name(kind: String) -> String:
	var base := kind.trim_suffix("Pharma").trim_suffix("Food")
	if base == kind: return ""
	var keys := {"Pour": "rubber_panel.op.pour", "Weigh": "organic_panel.weigh", "Observe": "ferm2_panel.look", "Test": "ferm2_panel.tests.run", "Carboxylate": "ferm2_panel.op.carboxylate", "Acidify": "ferm2_panel.op.acidify", "Recrystallise": "ferm2_panel.op.recrystallise", "Dry": "ferm2_panel.op.dry", "AcetylateAniline": "ferm2_panel.op.acetanilide", "AcetylateSalicylic": "ferm2_panel.op.aspirin", "Drown": "ferm2_panel.op.drown", "Esterify": "ferm2_panel.op.ester", "Ether": "ferm2_panel.op.ether", "Chloroform": "ferm2_panel.op.chloroform", "Rectify": "ferm2_panel.op.rectify", "Melt": "ferm2_panel.op.melt", "Defecate": "ferm2_panel.op.defecate", "Carbonate": "ferm2_panel.op.carbonate", "Evaporate": "ferm2_panel.op.evaporate", "FilterChar": "ferm2_panel.op.filter", "SweetenOff": "ferm2_panel.op.sweeten_off", "Revivify": "ferm2_panel.op.revivify", "Crystallise": "ferm2_panel.op.crystallise"}
	return str(TranslationServer.translate(keys[base])) if keys.has(base) else ""


static func _vessel_or_default(data: Dictionary, field: String) -> String:
	return vessel_name(str(data[field])) if data.has(field) else str(TranslationServer.translate("research_notebook.operation_text.text_7"))


static func observation_text(kind: Variant, vessel: String = "") -> String:
	var name := str(kind)
	var color := ""
	if kind is Dictionary and not kind.is_empty():
		name = str(kind.keys()[0])
		# MET1c-2: a metallurgy lot seen when weighed: 「%s：%s。%s。」.
		if name == "LotAppearance" and kind[name] is Dictionary:
			return lot_appearance_text(vessel_name(vessel), kind[name])
		# CER1c: what is seen of a glass and of a lime lot (the panel's lines).
		if name == "Glass" and kind[name] is Dictionary:
			return glass_observation_text(vessel_name(vessel), kind[name])
		if name == "Lime" and kind[name] is Dictionary:
			return lime_observation_text(vessel_name(vessel), kind[name])
		if name == "Porcelain" and kind[name] is Dictionary:
			return porcelain_observation_text(vessel_name(vessel), kind[name])
		if name == "Fertilizer":
			return fertilizer_observation_text(vessel_name(vessel), kind[name])
		# FAT1c: what is seen on the soap bench (lot, hardness test, endpoint at once).
		if name == "Soap" and kind[name] is Dictionary:
			return soap_observation_text(vessel_name(vessel), kind[name])
		# ELEC1c: what is seen on the electricity bench (cell or lot).
		if name == "Electro" and kind[name] is Dictionary:
			return elec_observation_text(vessel_name(vessel), kind[name])
		# HP1c: what is seen at the high-pressure bench.
		if name == "HighPressure":
			return high_pressure_observation_text(vessel_name(vessel), kind[name])
		# HP1e-3: what is seen at the nitric acid bench.
		if name == "Nitric":
			var nitric_screen: GDScript = load("res://scripts/nitric_view.gd")
			return str(nitric_screen.seen_text(vessel_name(vessel), kind[name]))
		# POLY1b-2: what a rubber trial or look shows.
		if name == "Rubber" and kind[name] is Dictionary:
			var rubber: GDScript = load("res://scripts/rubber_view.gd")
			return str(rubber.seen_text(vessel_name(vessel), str(kind[name].get("trial", "")), str(kind[name].get("code", ""))))
		# POLY1c-3: what a resin look, cure or trial shows.
		if name == "Resin" and kind[name] is Dictionary:
			var resin_screen: GDScript = load("res://scripts/resin_view.gd")
			var resin_id := str(kind[name].get("lot", vessel))
			var resin_tag := ""
			if resin_id.split("-").size() == 4: resin_tag = resin_id.split("-")[1]
			return str(resin_screen.seen_text(vessel_name(vessel), str(kind[name].get("trial", "")), str(kind[name].get("appearance_code", "")), str(kind[name].get("verdict_code", "")), resin_tag))
		# POLY1d-3: what a regenerated-cellulose look, work or test shows.
		if name == "Cellulose" and kind[name] is Dictionary:
			var rayon_screen: GDScript = load("res://scripts/rayon_view.gd")
			return str(rayon_screen.seen_text(vessel_name(vessel), str(kind[name].get("trial", "")), str(kind[name].get("appearance_code", "")), str(kind[name].get("verdict_code", ""))))
		# PET1c-2: what is seen at the petroleum bench.
		if name == "Petroleum" and kind[name] is Dictionary:
			var petroleum: GDScript = load("res://scripts/petroleum_lab_panel.gd")
			return str(petroleum.seen_text(vessel_name(vessel), kind[name].get("codes", [])))
		# FERM2-4: what is seen at the pharmaceutical and the food bench.
		if (name == "Pharma" or name == "Food") and kind[name] is Dictionary:
			var ferm2_screen: GDScript = load("res://scripts/ferm2_view.gd")
			return str(ferm2_screen.seen_text(vessel_name(vessel), str(kind[name].get("trial", "")), str(kind[name].get("appearance_code", "")), str(kind[name].get("verdict_code", ""))))
		# FERM1-3: what is seen at the fermentation bench.
		if name == "Ferm" and kind[name] is Dictionary:
			var ferm_screen: GDScript = load("res://scripts/fermentation_panel.gd")
			return str(ferm_screen.seen_text(vessel_name(vessel), str(kind[name].get("trial", "")), str(kind[name].get("appearance_code", "")), str(kind[name].get("verdict_code", ""))))
		# ORG1d-2: a cloth, a bath or a fastness test of the dyeing bench.
		if name == "Dye" and kind[name] is Dictionary:
			return dye_observation_text(vessel_name(vessel), kind[name])
		# ORG1e: what is seen of a lot on the organic bench.
		if name == "Organic" and kind[name] is Dictionary:
			return organic_observation_text(vessel_name(vessel), kind[name])
		if kind[name] is Dictionary and kind[name].has("color"):
			color = "（" + color_name(str(kind[name].color)) + "）"
	return str({"WhitePrecipitateFormed": str(TranslationServer.translate("recovery_panel.preheater.observation.white_precipitate")), "NoPrecipitateFormed": str(TranslationServer.translate("recovery_panel.preheater.observation.no_precipitate")), "PungentGasEvolving": str(TranslationServer.translate("research_notebook.observation_text.pungent_gas_evolving")), "GasEvolutionStopped": str(TranslationServer.translate("research_notebook.observation_text.gas_evolution_stopped")), "PrecipitateAppeared": str(TranslationServer.translate("research_notebook.observation_text.precipitate_appeared")), "SolidPresent": str(TranslationServer.translate("research_notebook.observation_text.solid_present")), "Turbid": str(TranslationServer.translate("research_notebook.observation_text.turbid")), "SolidDisappeared": str(TranslationServer.translate("research_notebook.observation_text.solid_disappeared")), "NoVisibleChange": str(TranslationServer.translate("research_notebook.prediction_dialog.text_4")), "SolventLevelFell": str(TranslationServer.translate("research_notebook.observation_text.solvent_level_fell")), "FlameColor": str(TranslationServer.translate("research_notebook.observation_text.flame_color")), "FlameMasked": str(TranslationServer.translate("research_notebook.observation_text.flame_masked")),
		"BlueFlame": str(TranslationServer.translate("sulfuric_panel.observation.blue_flame")), "PungentGasFilled": str(TranslationServer.translate("sulfuric_panel.observation.pungent_gas_filled")),
		"ReddishBrownGas": str(TranslationServer.translate("sulfuric_panel.observation.reddish_brown_gas")), "LiquidDropsOnGlass": str(TranslationServer.translate("sulfuric_panel.observation.liquid_drops_on_glass")),
		"WhiteCrystalsOnGlass": str(TranslationServer.translate("sulfuric_panel.observation.white_crystals_on_glass")), "PrecipitateDissolvedInAcid": str(TranslationServer.translate("sulfuric_panel.observation.precipitate_dissolved")),
		"PrecipitateRemainedInAcid": str(TranslationServer.translate("sulfuric_panel.observation.precipitate_remained")), "ChamberCrystals": str(TranslationServer.translate("sulfuric_panel.water_short"))}.get(name, str(TranslationServer.translate("research_notebook.observation_text.text")))) + color


## MET1c-2 「%s：%s。%s。」 (name: colour. what a magnet does.).
static func lot_appearance_text(name: String, seen: Dictionary) -> String:
	var magnet := str(TranslationServer.translate("metallurgy_panel.magnetic" if bool(seen.get("magnetic", false)) else "metallurgy_panel.not_magnetic"))
	return str(TranslationServer.translate("metallurgy_panel.observation")) % [name, color_name(str(seen.get("color", ""))), magnet]


## CER1c: 「%s：%s。%s。」 — the name, then each thing seen (as many as there
## are), in the pieces of the catalog's line `key`.
static func ceramics_line(key: String, name: String, parts: Array) -> String:
	var pieces := str(TranslationServer.translate(key)).split("%s")
	if parts.is_empty() or pieces.size() < 4: return ""
	return pieces[0] + name + pieces[1] + pieces[2].join(PackedStringArray(parts)) + pieces[pieces.size() - 1]


const GLASS_STATES := {"NotReacted": "ceramics_panel.glass.state.not_reacted", "PartlyMelted": "ceramics_panel.glass.state.partly_melted",
	"Melted": "ceramics_panel.glass.state.melted", "Unjudged": "ceramics_panel.glass.state.unjudged"}
const GLASS_COLORS := {"Colorless": "ceramics_panel.glass.color.colorless", "PaleGreen": "ceramics_panel.glass.color.pale_green",
	"Green": "ceramics_panel.glass.color.green", "DarkGreen": "ceramics_panel.glass.color.dark_green"}
const GLASS_STONES := {"None": "ceramics_panel.glass.stones.none", "Few": "ceramics_panel.glass.stones.few", "Many": "ceramics_panel.glass.stones.many"}
const GLASS_BUBBLES := {"None": "ceramics_panel.glass.bubbles.none", "Few": "ceramics_panel.glass.bubbles.few", "Many": "ceramics_panel.glass.bubbles.many"}
const GLASS_SHAPES := {"Lump": "ceramics_panel.glass.shape.lump", "Formed": "ceramics_panel.glass.shape.formed",
	"TooFluid": "ceramics_panel.glass.shape.too_fluid", "TooStiff": "ceramics_panel.glass.shape.too_stiff"}
const LIME_UNBURNT := {"None": "ceramics_panel.lime.unburnt.none", "Few": "ceramics_panel.lime.unburnt.few", "Many": "ceramics_panel.lime.unburnt.many"}
const LIME_UNSLAKED := {"None": "ceramics_panel.lime.unslaked.none", "Few": "ceramics_panel.lime.unslaked.few", "Many": "ceramics_panel.lime.unslaked.many"}
const LIME_FORMS := {"Dry": "ceramics_panel.lime.form.dry", "Damp": "ceramics_panel.lime.form.damp", "Putty": "ceramics_panel.lime.form.putty"}
const LIME_REASONS := {"NoSeries": "ceramics_panel.lime.reason.no_series", "Binder": "ceramics_panel.lime.reason.binder",
	"Cracked": "ceramics_panel.lime.reason.cracked", "Curing": "ceramics_panel.lime.reason.curing", "OutsideSeries": "ceramics_panel.lime.reason.outside_series"}


static func _seen(table: Dictionary, value: Variant) -> String:
	return str(TranslationServer.translate(table[str(value)])) if value != null and table.has(str(value)) else ""


## 「%s：%s。%s。%s。」 (name: state. colour. grains. bubbles.), then the
## shape and how it cooled (cer1c-screens.md 結果).
static func glass_observation_text(name: String, seen: Dictionary) -> String:
	var parts: Array = []
	for part in [_seen(GLASS_STATES, seen.get("state")), _seen(GLASS_COLORS, seen.get("color")),
			_seen(GLASS_STONES, seen.get("stones")), _seen(GLASS_BUBBLES, seen.get("bubbles"))]:
		if not part.is_empty(): parts.append(part)
	# A batch that did not react is still a powder: no shape, nothing cooled.
	if str(seen.get("state", "")) != "NotReacted":
		var shape := _seen(GLASS_SHAPES, seen.get("shape"))
		if not shape.is_empty(): parts.append(shape)
		if bool(seen.get("cooled", false)):
			if bool(seen.get("cracked", false)): parts.append(str(TranslationServer.translate("ceramics_panel.glass.cooling.cracked")))
			if bool(seen.get("slumped", false)): parts.append(str(TranslationServer.translate("ceramics_panel.glass.cooling.slumped")))
			if not bool(seen.get("cracked", false)) and not bool(seen.get("slumped", false)):
				parts.append(str(TranslationServer.translate("ceramics_panel.glass.cooling.cooled")))
	return ceramics_line("ceramics_panel.glass.observation", name, parts)


const PORCELAIN_CONDITIONS := {"Raw": "ceramics_panel.porcelain.condition.raw", "Underfired": "ceramics_panel.porcelain.condition.underfired",
	"Mature": "ceramics_panel.porcelain.condition.mature", "Bloated": "ceramics_panel.porcelain.condition.bloated", "Slumped": "ceramics_panel.porcelain.condition.slumped"}
const PORCELAIN_RINGS := {"Dull": "ceramics_panel.porcelain.ring.dull", "Clear": "ceramics_panel.porcelain.ring.clear"}
const PORCELAIN_GLOSSES := {"Bare": "ceramics_panel.porcelain.gloss.bare", "Rough": "ceramics_panel.porcelain.gloss.rough",
	"Matt": "ceramics_panel.porcelain.gloss.matt", "Glossy": "ceramics_panel.porcelain.gloss.glossy"}


## GEO1d-3b 「%s：%s。%s。%s。%s。」 (name: state. sound. light. glaze.) of a fired piece.
static func porcelain_observation_text(name: String, seen: Dictionary) -> String:
	var parts: Array = []
	for part in [_seen(PORCELAIN_CONDITIONS, seen.get("condition")), _seen(PORCELAIN_RINGS, seen.get("ring")),
			str(TranslationServer.translate("ceramics_panel.porcelain.light.through" if bool(seen.get("translucent", false)) else "ceramics_panel.porcelain.light.blocked")),
			_seen(PORCELAIN_GLOSSES, seen.get("gloss"))]:
		if not part.is_empty(): parts.append(part)
	return ceramics_line("ceramics_panel.porcelain.observation", name, parts)


## 「%s：%s。%s。」 of a burnt lot, a slaked lime, a specimen or a strength test.
static func lime_observation_text(name: String, seen: Dictionary) -> String:
	if seen.is_empty(): return ""
	var kind := str(seen.keys()[0])
	var data: Dictionary = seen[kind] if seen[kind] is Dictionary else {}
	var parts: Array = []
	var say := func(key: String): parts.append(str(TranslationServer.translate(key)))
	match kind:
		"Burnt":
			var unburnt := _seen(LIME_UNBURNT, data.get("unburnt"))
			if not unburnt.is_empty(): parts.append(unburnt)
		"Slaked":
			parts.append(_seen(LIME_UNSLAKED, data.get("unslaked")))
			if bool(data.get("grit", false)): say.call("ceramics_panel.lime.grit")
			parts.append(_seen(LIME_FORMS, data.get("form")))
			if bool(data.get("heated", false)): say.call("ceramics_panel.lime.heated")
		"Specimen":
			if bool(data.get("in_mould", false)): say.call("ceramics_panel.lime.specimen.in_mould")
			elif bool(data.get("under_water", false)): say.call("ceramics_panel.lime.specimen.under_water")
			elif bool(data.get("dry", false)): say.call("ceramics_panel.lime.specimen.dry")
			if bool(data.get("firm", false)): say.call("ceramics_panel.lime.specimen.firm")
			# The core's crack is the swelling of lime slaking late.
			if bool(data.get("cracked", false)):
				say.call("ceramics_panel.lime.specimen.swollen")
				say.call("ceramics_panel.lime.specimen.cracked")
			if bool(data.get("broken", false)): say.call("ceramics_panel.lime.specimen.broken")
		"Strength":
			var front := front_text(data)
			return strength_text(name, data) + ("" if front.is_empty() else "\n" + front)
	return ceramics_line("metallurgy_panel.observation", name, parts.filter(func(p): return not str(p).is_empty()))


const SOAP_OIL := {"None": "soap_panel.obs.oil_none", "Few": "soap_panel.obs.oil_few", "Many": "soap_panel.obs.oil_many"}
const SOAP_LATHER := {"None": "soap_panel.obs.lather_none", "Breaks": "soap_panel.obs.lather_breaks", "Persists": "soap_panel.obs.lather_persists"}
const SOAP_AT_ONCE := {"Saponification": "soap_panel.obs.at_once_saponification", "Acid": "soap_panel.obs.at_once_acid", "FreeAlkali": "soap_panel.obs.at_once_free_alkali"}


## FAT1c: 「%s：%s。%s。」 for Lot, Lather or TitratedAtOnce.
static func soap_observation_text(name: String, seen: Dictionary) -> String:
	if seen.is_empty(): return ""
	var kind := str(seen.keys()[0])
	var data: Variant = seen[kind]
	var parts: Array = []
	var say := func(key: String): parts.append(str(TranslationServer.translate(key)))
	match kind:
		"Lot":
			if data is Dictionary:
				var oil := _seen(SOAP_OIL, data.get("oil"))
				if not oil.is_empty(): parts.append(oil)
				if bool(data.get("soap", false)): say.call("soap_panel.obs.soap")
				if bool(data.get("two_layers", false)): say.call("soap_panel.obs.two_layers")
				if bool(data.get("curd", false)): say.call("soap_panel.obs.curd")
				if bool(data.get("sediment", false)): say.call("soap_panel.obs.sediment")
		"Lather":
			if data is Dictionary:
				var lather := _seen(SOAP_LATHER, data.get("lather"))
				if not lather.is_empty(): parts.append(lather)
				if bool(data.get("curd", false)): say.call("soap_panel.obs.hard_curd")
		"TitratedAtOnce":
			if data is Dictionary:
				var at_once := _seen(SOAP_AT_ONCE, data.get("method"))
				if not at_once.is_empty(): parts.append(at_once)
	return ceramics_line("metallurgy_panel.observation", name, parts.filter(func(p): return not str(p).is_empty()))


const ELEC_APPEARANCE := {
	"SilveryWhiteMetal": "elec_panel.obs.silvery_white_metal",
	"RedBrownMetal": "elec_panel.obs.red_brown_metal",
	"BlueGrayMetal": "elec_panel.obs.blue_gray_metal",
	"DullBlackRod": "elec_panel.obs.dull_black_rod",
	"DeepBlueLiquid": "elec_panel.obs.deep_blue_liquid",
	"PaleBlueLiquid": "elec_panel.obs.pale_blue_liquid",
	"ColorlessLiquid": "elec_panel.obs.colorless_liquid",
	"BlueCrystals": "elec_panel.obs.blue_crystals",
	"WhiteCrystals": "elec_panel.obs.white_crystals",
	"ColorlessGas": "elec_panel.obs.colorless_gas",
}
const ELEC_GAS_RATE := {
	"None": "elec_panel.obs.gas_none",
	"GentleBubbling": "elec_panel.obs.gas_gentle",
	"BriskBubbling": "elec_panel.obs.gas_brisk",
	"VigorousBubbling": "elec_panel.obs.gas_vigorous",
}


static func elec_appearance(code: Variant) -> String:
	return _seen(ELEC_APPEARANCE, code)


static func elec_gas_rate(code: Variant) -> String:
	return _seen(ELEC_GAS_RATE, code)


static func elec_cell_lines(cell: Dictionary) -> Array[String]:
	var fmt := str(TranslationServer.translate("fertilizer_panel.observation.line"))
	var lines: Array[String] = []
	for spec: Array in [
		["elec_panel.obs.catholyte", ELEC_APPEARANCE, "catholyte_color"],
		["elec_panel.obs.anolyte", ELEC_APPEARANCE, "anolyte_color"],
		["elec_panel.obs.anode", ELEC_APPEARANCE, "anode_metal"],
		["elec_panel.obs.cathode", ELEC_APPEARANCE, "cathode_metal"],
		["elec_panel.obs.cathode_gas", ELEC_GAS_RATE, "cathode_gas"],
		["elec_panel.obs.anode_gas", ELEC_GAS_RATE, "anode_gas"],
	]:
		var seen_text := _seen(spec[1], cell.get(spec[2]))
		if not seen_text.is_empty():
			lines.append(fmt % [str(TranslationServer.translate(spec[0])), seen_text])
	if bool(cell.get("fresh_copper_deposit", false)):
		lines.append(str(TranslationServer.translate("elec_panel.obs.fresh_copper_deposit")))
	if bool(cell.get("depleted", false)):
		lines.append(str(TranslationServer.translate("elec_panel.obs.depleted")))
	return lines


## ELEC1c: 「%s：%s。」 of a lot, or each side of a Daniell / electrolysis cell.
static func elec_observation_text(name: String, seen: Dictionary) -> String:
	if seen.is_empty(): return ""
	# ELEC4S: what is seen at the aluminium cell.
	if seen.has("SmelterLot") or seen.has("SmelterCell") or seen.has("SmelterEvent"):
		var smelter: GDScript = load("res://scripts/aluminium_view.gd")
		return str(smelter.seen_text(name, seen))
	# ELEC4-5S: what is seen on the bench of the cell's materials.
	if seen.has("PotMaterialsLot"):
		var materials: GDScript = load("res://scripts/pot_materials_view.gd")
		return str(materials.seen_text(name, seen))
	# ADV1S: the field-j benches' looks and events.
	if AdvText.owns(seen):
		return " ".join(PackedStringArray(AdvText.observation_lines(name, seen)))
	# ELEC2c: what is seen at the salt cell.
	if seen.has("SaltLot") or seen.has("SaltEvent") or seen.has("DiaphragmCell"):
		return salt_observation_text(name, seen)
	var lot: Variant = seen.get("Lot", seen.get("lot"))
	if lot is Dictionary:
		var appearance := elec_appearance(lot.get("appearance"))
		if appearance.is_empty(): return ""
		return str(TranslationServer.translate("fertilizer_panel.observation.line")) % [name, appearance]
	var cell: Variant = seen.get("Cell", seen.get("cell"))
	if cell is Dictionary:
		var lines := elec_cell_lines(cell)
		if lines.is_empty(): return ""
		return (name + "\n" if not name.is_empty() else "") + "\n".join(lines)
	return ""


## A strength test: 「引張の強さ %s MPa」「圧縮の強さ %s MPa」 when the
## series gives a stress, 「引張の破断の荷重 %s N」 when it gives a load, else
## 「強さは評価できません（%s）。」 with the reason.
static func strength_text(name: String, data: Dictionary) -> String:
	var pieces := str(TranslationServer.translate("metallurgy_panel.observation")).split("%s")
	var head := pieces[0] + name + pieces[1]
	var compression := str(data.get("mode", "")) == "compression"
	if data.get("stress_mpa") != null:
		return head + str(TranslationServer.translate("ceramics_panel.lime.strength.compression_mpa" if compression else "ceramics_panel.lime.strength.tension_mpa")) % significant(float(data.stress_mpa), 3) + pieces[pieces.size() - 1]
	if data.get("load_n") != null and not compression:
		return head + str(TranslationServer.translate("ceramics_panel.lime.strength.tension_n")) % significant(float(data.load_n), 3) + pieces[pieces.size() - 1]
	var why := _seen(LIME_REASONS, data.get("unevaluated"))
	if why.is_empty(): why = str(TranslationServer.translate(LIME_REASONS.NoSeries))
	return head + str(TranslationServer.translate("ceramics_panel.lime.strength.unevaluated")) % why


## CER1c-2: the carbonated depth the indicator shows on a broken face
## (「壊した面にフェノールフタレインを吹くと、…」), empty when none was read.
static func front_text(data: Dictionary) -> String:
	if data.get("front_mm") == null: return ""
	return str(TranslationServer.translate("ceramics_panel.lime.front")) % ("%.1f" % float(data.front_mm))


const FERTILIZER_VIEWS := {
	"GranularSolid": "fertilizer_panel.observation.granular_ore",
	"FinePowder": "fertilizer_panel.observation.white_powder",
	"FriableCake": "fertilizer_panel.observation.porous_solid",
	"WetStickyPaste": "fertilizer_panel.observation.sticky_paste",
	"CrystallineSalt": "fertilizer_panel.observation.white_crystals",
	"ClearLiquid": "fertilizer_panel.observation.clear_liquid",
	"FumingLiquid": "fertilizer_panel.observation.fuming_acid",
	"AmmoniacalLiquor": "fertilizer_panel.observation.ammonia_liquor",
	"PungentGas": "fertilizer_panel.observation.pungent_gas",
}


## ACID2c: 「%s：%s。」 of a fertilizer lot, titration or crystallization.
static func fertilizer_observation_text(name: String, seen: Variant) -> String:
	if seen is String:
		if seen == "TitratedAtOnce":
			return str(TranslationServer.translate("fertilizer_panel.observation.titrated_at_once"))
		if seen == "UndersaturatedMotherLiquor":
			return str(TranslationServer.translate("fertilizer_panel.observation.undersaturated"))
		if FERTILIZER_VIEWS.has(seen):
			return str(TranslationServer.translate("fertilizer_panel.observation.line")) % [name, str(TranslationServer.translate(FERTILIZER_VIEWS[seen]))]
	if seen is Dictionary:
		var inner: Variant = seen.get("Lot", seen)
		var code := str(inner.get("state", "")) if inner is Dictionary else str(inner)
		if FERTILIZER_VIEWS.has(code):
			return str(TranslationServer.translate("fertilizer_panel.observation.line")) % [name, str(TranslationServer.translate(FERTILIZER_VIEWS[code]))]
	return ""


## `value` to `digits` significant figures (204.6 -> "205", 0.2110 -> "0.211").
static func significant(value: float, digits: int) -> String:
	if value == 0.0: return "0"
	var decimals := clampi(digits - 1 - int(floor(log(absf(value)) / log(10.0))), 0, 6)
	return String.num(value, decimals)


static func color_name(color: String) -> String:
	return str({"RedBrown": str(TranslationServer.translate("research_notebook.color_name.red_brown")), "Black": str(TranslationServer.translate("research_notebook.color_name.black")), "Grey": str(TranslationServer.translate("research_notebook.color_name.grey")), "SilverGrey": str(TranslationServer.translate("research_notebook.color_name.silver_grey")),"White": str(TranslationServer.translate("research_notebook.color_name.white")), "Colorless": str(TranslationServer.translate("research_notebook.color_name.colorless")), "Red": str(TranslationServer.translate("research_notebook.color_name.red")), "Orange": str(TranslationServer.translate("research_notebook.color_name.orange")), "YellowOrange": str(TranslationServer.translate("research_notebook.color_name.yellow_orange")), "Yellow": str(TranslationServer.translate("research_notebook.color_name.yellow")), "Green": str(TranslationServer.translate("research_notebook.color_name.green")), "Blue": str(TranslationServer.translate("research_notebook.color_name.blue")), "RedViolet": str(TranslationServer.translate("research_notebook.color_name.red_violet")), "Violet": str(TranslationServer.translate("research_notebook.color_name.violet")), "OrangeRed": str(TranslationServer.translate("research_notebook.color_name.orange_red"))}.get(color, str(TranslationServer.translate("research_notebook.color_name.text"))))


## UI1: a works' daily readout vessel (`factory-2-day-5`, `limestone-factory-…`,
## `acid-factory-…`, with `region-N-` in front outside the home region): its
## region, works number and kind (`ammonia`, `limestone`, `acid`); empty for any
## other vessel.
static func works_readout(vessel: String) -> Dictionary:
	var matched := WORKS_READOUT.search(vessel)
	if matched == null: return {}
	var region := int(matched.get_string(1)) if not matched.get_string(1).is_empty() else 1
	var kind := "acid" if matched.get_string(2) == "acid-" else ("limestone" if matched.get_string(2) == "limestone-" else "ammonia")
	return {"region": region, "factory": int(matched.get_string(3)), "kind": kind}


static var WORKS_READOUT := _works_pattern()

static func _works_pattern() -> RegEx:
	var pattern := RegEx.new()
	pattern.compile("^(?:region-(\\d+)-)?(acid-|limestone-)?factory-(\\d+)-day-\\d+$")
	return pattern


## 「工場の実績（回収率）」 / 「工場の実績（石灰石）」; a lead-chamber works' readout is
## 「鉛室 ／ {読み}」 as before.
static func works_axis_name(instrument: String, vessel: String) -> String:
	var name := reading_name(instrument, false)
	if works_readout(vessel).get("kind", "") == "acid":
		return vessel_name(vessel) + " ／ " + name
	return name


## The works' name as the region screen shows it (「アンモニア法の工場（セラン盆地）」).
static func works_display_name(works: Dictionary) -> String:
	var method := "lead_chamber" if works.kind == "acid" else "solvay"
	var tree := Engine.get_main_loop() as SceneTree
	var sandbox: Node = tree.root.get_node_or_null("SandboxWorkspace") if tree != null else null
	if sandbox != null and sandbox.active:
		for factory: Dictionary in sandbox.regional_state(int(works.region)).get("factories", []):
			if int(factory.id) == int(works.factory): method = str(factory.get("method_code", method))
	var regional := load("res://scripts/regional_inventory.gd")
	var regions: Node = tree.root.get_node_or_null("RegionWorkspace") if tree != null else null
	var place := str(regions.region_name(int(works.region))) if regions != null else ""
	return str(TranslationServer.translate("factory_operation.factory_name")) % [regional.method_name(method), place]


## MET1c: the metallurgy bench's glassware and stocks (each assay has a set
## of its own: `met-beaker-2` ...).
static func metallurgy_vessel(id: String) -> String:
	# MET3S: the two bullions the panel's bench holds.
	if id == "silver-bullion-poor": return str(TranslationServer.translate("metallurgy_panel.name.poorlead"))
	if id == "silver-bullion-rich": return str(TranslationServer.translate("metallurgy_panel.name.richlead"))
	if not id.begins_with("met-"): return ""
	var base := id
	var tail := id.get_slice("-", id.get_slice_count("-") - 1)
	if tail.is_valid_int(): base = id.trim_suffix("-" + tail)
	match base:
		# MET1c-2: the lots by their containers' roles (as the panel names them).
		"met-product": return str(TranslationServer.translate("metallurgy_panel.name.crucible"))
		"met-residue": return str(TranslationServer.translate("metallurgy_panel.name.pack_residue"))
		"met-coke": return str(TranslationServer.translate("metallurgy_panel.name.coke"))
		# MET1d-1: the 500 ℃ assay's solid is semicoke, wood's is charcoal.
		"met-semicoke": return str(TranslationServer.translate("metallurgy_panel.name.char"))
		"met-woodchar": return str(TranslationServer.translate("metallurgy_panel.name.charcoal"))
		"met-ammonia": return str(TranslationServer.translate("metallurgy_panel.vessel.ammonia"))
		"met-hydrochloric-acid": return str(TranslationServer.translate("RUST_LAB_REAGENT_ACID"))
		"met-wash-water": return str(TranslationServer.translate("RUST_LAB_REAGENT_WATER"))
		"met-beaker": return str(TranslationServer.translate("research_notebook.vessel_name.beaker"))
		"met-filtrate": return str(TranslationServer.translate("research_notebook.vessel_name.filtrate"))
		"met-waste": return str(TranslationServer.translate("research_notebook.vessel_name.waste"))
		"met-residue-paper", "met-precipitate-paper": return str(TranslationServer.translate("RUST_LAB_VESSEL_FILTER"))
		"met-crucible": return str(TranslationServer.translate("metallurgy_panel.apparatus.crucible"))
		# MET3S: the lead and silver benches' lots, named by their roles.
		"met-lbullion": return str(TranslationServer.translate("metallurgy_panel.name.lbullion"))
		"met-lresidue": return str(TranslationServer.translate("metallurgy_panel.name.lresidue"))
		"met-ldust": return str(TranslationServer.translate("metallurgy_panel.name.ldust"))
		"met-ldore": return str(TranslationServer.translate("metallurgy_panel.name.ldore"))
		"met-llitharge": return str(TranslationServer.translate("metallurgy_panel.name.llitharge"))
		"met-lhearth": return str(TranslationServer.translate("metallurgy_panel.name.lhearth"))
		"met-lreduced": return str(TranslationServer.translate("metallurgy_panel.name.lreduced"))
		"met-lredresidue": return str(TranslationServer.translate("metallurgy_panel.name.lredresidue"))
		"met-lcrystal": return str(TranslationServer.translate("metallurgy_panel.name.lcrystal"))
		"met-lenriched": return str(TranslationServer.translate("metallurgy_panel.name.lenriched"))
		"met-lskim": return str(TranslationServer.translate("metallurgy_panel.name.lskim"))
		# MET4S: the zinc lots and stocks.
		"met-zroasted": return str(TranslationServer.translate("metallurgy_panel.zn.name.roasted"))
		"met-zspelter": return str(TranslationServer.translate("metallurgy_panel.zn.name.spelter"))
		"met-zpowder": return str(TranslationServer.translate("metallurgy_panel.zn.name.blue_powder"))
		"met-zresidue": return str(TranslationServer.translate("metallurgy_panel.zn.name.retort_residue"))
		"met-zcharge": return str(TranslationServer.translate("metallurgy_panel.zn.name.charge"))
		"met-zcrust": return str(TranslationServer.translate("metallurgy_panel.zn.name.crust"))
		"met-zlead": return str(TranslationServer.translate("metallurgy_panel.zn.name.desilvered"))
		"met-zrecovered": return str(TranslationServer.translate("metallurgy_panel.zn.name.recovered"))
		"met-zrecpowder": return str(TranslationServer.translate("metallurgy_panel.zn.name.recovered_powder"))
		"met-zbullion": return str(TranslationServer.translate("metallurgy_panel.zn.name.retort_bullion"))
		"met-zdross": return str(TranslationServer.translate("metallurgy_panel.zn.name.dross"))
		"met-zrefined": return str(TranslationServer.translate("metallurgy_panel.zn.name.refined"))
		"met-zskim": return str(TranslationServer.translate("metallurgy_panel.zn.name.skimmings"))
		"zinc-blende": return str(TranslationServer.translate("metallurgy_panel.zn.name.blende"))
		"zinc-blende-poor": return str(TranslationServer.translate("metallurgy_panel.zn.name.blende_poor"))
		"zinc-calamine": return str(TranslationServer.translate("metallurgy_panel.zn.name.calamine"))
		"zinc-charcoal": return str(TranslationServer.translate("metallurgy_panel.name.charcoal"))
		"zinc-spelter-stock": return str(TranslationServer.translate("metallurgy_panel.zn.name.spelter"))
		"zinc-parkes-bullion": return str(TranslationServer.translate("metallurgy_panel.zn.name.parkes_bullion"))
	return ""


## MET3S: the readings of the lead and silver items by what they weigh:
## 「硫酸鉛の質量」「粗鉛の質量」「銀の粒の質量」 (empty for any other step).
static func lead_reading_name(operation: Variant, vessel: String) -> String:
	if not operation is Dictionary: return ""
	if operation.has("AssayLead"): return str(TranslationServer.translate("metallurgy_panel.reading.pbso4"))
	if operation.has("AssayZinc"): return str(TranslationServer.translate("metallurgy_panel.zn.reading.zno"))
	if operation.has("AssayTin"): return str(TranslationServer.translate("metallurgy_panel.tin.reading.sno2"))
	if operation.has("AssayMercury"): return str(TranslationServer.translate("metallurgy_panel.hg.reading.hg"))
	if operation.has("WeighLot"):
		var base := vessel.rsplit("-", true, 1)[0] if vessel.begins_with("met-") else vessel
		if base == "met-lbullion": return str(TranslationServer.translate("metallurgy_panel.reading.bullion"))
		if base == "met-ldore": return str(TranslationServer.translate("metallurgy_panel.reading.bead"))
	return ""


## CER1c: the ceramics benches' stocks and lots (`cer-melt-4`,
## `lime-specimen-9-2` ...), named as the panel names them.
static func ceramics_vessel(id: String) -> String:
	if not (id.begins_with("cer-") or id.begins_with("lime-") or id.begins_with("por-")): return ""
	var stocks := {"por-kaolin": "ceramics_panel.name.kaolin", "por-flint": "ceramics_panel.name.flint", "por-potash-feldspar": "ceramics_panel.name.potash_feldspar",
		"por-soda-feldspar": "ceramics_panel.name.soda_feldspar", "por-mica": "ceramics_panel.name.mica", "por-whiting": "ceramics_panel.name.whiting","cer-sand": "ceramics_panel.name.sand", "cer-soda-ash": "ceramics_panel.name.soda_ash", "cer-limestone": "ceramics_panel.name.limestone",
		"cer-cullet": "ceramics_panel.name.cullet", "lime-limestone": "ceramics_panel.name.limestone", "lime-clayey-limestone": "ceramics_panel.name.clayey_limestone",
		"lime-quicklime": "ceramics_panel.name.quicklime", "lime-hydrate": "ceramics_panel.name.slaked_lime", "lime-sand": "ceramics_panel.name.lime_sand", "lime-water": "ceramics_panel.name.water"}
	if stocks.has(id): return str(TranslationServer.translate(stocks[id]))
	var parts := id.split("-")
	if parts.size() < 3: return ""
	# GEO1d-3b: the porcelain bench's body, glaze and piece (its `piece` is not the glass's).
	if parts[0] == "por":
		match parts[1]:
			"body": return str(TranslationServer.translate("ceramics_panel.name.body"))
			"glaze": return str(TranslationServer.translate("ceramics_panel.name.glaze"))
			"piece": return str(TranslationServer.translate("ceramics_panel.name.porcelain_piece"))
			"field": return str(TranslationServer.translate("metallurgy_panel.name.field_sample"))
		return ""
	match parts[1]:
		"batch": return str(TranslationServer.translate("ceramics_panel.glass.batch"))
		"melt": return str(TranslationServer.translate("metallurgy_panel.name.crucible"))
		"piece": return str(TranslationServer.translate("ceramics_panel.tab.glass"))
		"charge": return str(TranslationServer.translate("metallurgy_panel.name.weighed"))
		"burnt": return str(TranslationServer.translate("ceramics_panel.name.burnt"))
		"slaked": return str(TranslationServer.translate("ceramics_panel.name.slaked"))
		"mortar": return str(TranslationServer.translate("ceramics_panel.name.mortar"))
		"field": return str(TranslationServer.translate("metallurgy_panel.name.field_sample"))
		"specimen":
			if parts.size() >= 4 and parts[3].is_valid_int():
				return str(TranslationServer.translate("ceramics_panel.name.specimen_number")) % int(parts[3])
			return str(TranslationServer.translate("ceramics_panel.name.specimen"))
	return ""


## ACID2c: the acids and fertilizer bench's stocks and lots (`fert-salt`,
## `fert-superphosphate-5` ...), named as the panel names them.
static func fertilizer_vessel(id: String) -> String:
	if not id.begins_with("fert-"): return ""
	var stocks := {
		"fert-salt": "fertilizer_panel.name.salt",
		"fert-chamber-acid": "fertilizer_panel.name.chamber_acid",
		"fert-strong-acid": "fertilizer_panel.name.strong_acid",
		"fert-water": "fertilizer_panel.name.water",
		"fert-bone-ash": "fertilizer_panel.name.bone_ash",
		"fert-sc-phosphate-rock": "fertilizer_panel.name.sc_phosphate_rock",
		"fert-fl-phosphate-rock": "fertilizer_panel.name.fl_phosphate_rock",
		"fert-ammonia-liquor": "fertilizer_panel.name.ammonia_liquor",
		"fert-salt-cake": "fertilizer_panel.name.salt_cake",
		"fert-hcl-gas": "fertilizer_panel.name.hcl_gas",
		"fert-hydrochloric-acid": "fertilizer_panel.name.hydrochloric_acid",
		"fert-tail-gas": "fertilizer_panel.name.tail_gas",
		"fert-superphosphate": "fertilizer_panel.name.superphosphate",
		"fert-ammonium-sulfate": "fertilizer_panel.name.ammonium_sulfate",
		"fert-mother-liquor": "fertilizer_panel.name.mother_liquor",
		"fert-phosphate-extract": "fertilizer_panel.name.extract",
		"fert-phosphate-precipitate": "fertilizer_panel.name.precipitate",
		"fert-ignited-pyrophosphate": "fertilizer_panel.name.ignited",
		"fert-titration": "fertilizer_panel.titrate",
		"fert-assay-sample": "metallurgy_panel.name.weighed",
	}
	if stocks.has(id): return str(TranslationServer.translate(stocks[id]))
	var parts := id.split("-")
	if parts.size() < 3: return ""
	match parts[1]:
		"salt_cake": return str(TranslationServer.translate("fertilizer_panel.name.salt_cake"))
		"hcl_gas": return str(TranslationServer.translate("fertilizer_panel.name.hcl_gas"))
		"hydrochloric_acid": return str(TranslationServer.translate("fertilizer_panel.name.hydrochloric_acid"))
		"tail_gas": return str(TranslationServer.translate("fertilizer_panel.name.tail_gas"))
		"superphosphate": return str(TranslationServer.translate("fertilizer_panel.name.superphosphate"))
		"ammonium_sulfate": return str(TranslationServer.translate("fertilizer_panel.name.ammonium_sulfate"))
		"mother_liquor": return str(TranslationServer.translate("fertilizer_panel.name.mother_liquor"))
		"extract": return str(TranslationServer.translate("fertilizer_panel.name.extract"))
		"precipitate": return str(TranslationServer.translate("fertilizer_panel.name.precipitate"))
		"ignited": return str(TranslationServer.translate("fertilizer_panel.name.ignited"))
		"field": return str(TranslationServer.translate("metallurgy_panel.name.field_sample"))
		"received": return str(TranslationServer.translate("metallurgy_panel.name.weighed"))
	return ""


## FAT1c: the soap bench's stocks and containers (`soap-pot-1`,
## `soap-soap-8` ...), named as the panel names them.
static func soap_vessel(id: String) -> String:
	if not id.begins_with("soap-"): return ""
	var stocks := {"soap-tallow": "soap_panel.name.tallow", "soap-olive-oil": "soap_panel.name.olive_oil",
		"soap-coconut-oil": "soap_panel.name.coconut_oil", "soap-soda-ash": "ceramics_panel.name.soda_ash",
		"soap-slaked-lime": "ceramics_panel.name.slaked_lime", "soap-salt": "soap_panel.name.salt",
		"soap-water": "ceramics_panel.name.water", "soap-hard-water": "soap_panel.name.hard_water",
		"soap-magnesia-water": "soap_panel.name.magnesia_water", "soap-soap-test": "soap_panel.name.soap_test",
		"soap-pot": "soap_panel.into.pot", "soap-lye": "soap_panel.name.lye",
		"soap-mud": "soap_panel.name.mud", "soap-kettle": "soap_panel.into.kettle",
		"soap-soap": "soap_panel.name.soap", "soap-spent-lye": "soap_panel.name.spent",
		"soap-bottle": "soap_panel.into.bottle", "soap-solution": "soap_panel.name.solution",
		"soap-titration": "soap_panel.instrument.titration_sample", "soap-blank": "soap_panel.instrument.blank"}
	if stocks.has(id): return str(TranslationServer.translate(stocks[id]))
	var parts := id.split("-")
	if parts.size() < 3: return ""
	match parts[1]:
		"pot": return str(TranslationServer.translate("soap_panel.into.pot"))
		"lye": return str(TranslationServer.translate("soap_panel.name.lye"))
		"mud": return str(TranslationServer.translate("soap_panel.name.mud"))
		"kettle": return str(TranslationServer.translate("soap_panel.into.kettle"))
		"soap": return str(TranslationServer.translate("soap_panel.name.soap"))
		"spent": return str(TranslationServer.translate("soap_panel.name.spent"))
		"bottle": return str(TranslationServer.translate("soap_panel.into.bottle"))
		"received": return str(TranslationServer.translate("metallurgy_panel.name.weighed"))
	return ""


## ELEC1c: the electricity bench's stocks, containers and cells (`elec-cell-1`, …).
static func elec_vessel(id: String) -> String:
	if not id.begins_with("elec-"): return ""
	var stocks := {
		"elec-zinc-plate": "elec_panel.name.zinc_plate",
		"elec-copper-plate": "elec_panel.name.copper_plate",
		"elec-platinum-strip": "elec_panel.name.platinum_strip",
		"elec-graphite-rod": "elec_panel.name.graphite_rod",
		"elec-cuso4-1m": "elec_panel.name.cuso4_1m",
		"elec-cuso4-05m": "elec_panel.name.cuso4_05m",
		"elec-cuso4-005m": "elec_panel.name.cuso4_005m",
		"elec-znso4-1m": "elec_panel.name.znso4_1m",
		"elec-h2so4-1m": "elec_panel.name.h2so4_1m",
		"elec-na2so4-05m": "elec_panel.name.na2so4_05m",
		"elec-k2so4-05m": "elec_panel.name.k2so4_05m",
		"elec-kcl-1m": "elec_panel.name.kcl_1m",
		"elec-water": "elec_panel.name.water",
		"elec-chalcanthite": "elec_panel.name.chalcanthite",
		"elec-goslarite": "elec_panel.name.goslarite",
	}
	if stocks.has(id): return str(TranslationServer.translate(stocks[id]))
	var parts := id.split("-")
	if parts.size() < 3: return ""
	match parts[1]:
		"daniell": return str(TranslationServer.translate("elec_panel.tab.battery"))
		"cell": return str(TranslationServer.translate("elec_panel.tab.electrolysis"))
		"cathode_gas": return str(TranslationServer.translate("elec_panel.obs.cathode_gas"))
		"anode_gas": return str(TranslationServer.translate("elec_panel.obs.anode_gas"))
		"used_anode": return str(TranslationServer.translate("elec_panel.obs.anode"))
		"used_cathode": return str(TranslationServer.translate("elec_panel.obs.cathode"))
		"used_anolyte", "used_catholyte": return str(TranslationServer.translate("elec_panel.name.used_liquid"))
		"prepared": return str(TranslationServer.translate("regional_inventory.phase.aqueous"))
	return ""


static func vessel_name(id: String) -> String:
	# NOTE2d: the place a blank test's reading names.
	if id == "blank": return blank_text("").strip_edges()
	if id.begins_with("potm-"):
		var materials: GDScript = load("res://scripts/pot_materials_view.gd")
		return str(materials.vessel_name(id))
	if id.begins_with("al-"):
		var smelter: GDScript = load("res://scripts/aluminium_view.gd")
		return str(smelter.vessel_name(id))
	if id.begins_with("nuc-"):
		var radiation: GDScript = load("res://scripts/nuclear_view.gd")
		var sample := str(radiation.vessel_name(id))
		if not sample.is_empty(): return sample
	var metallurgy := metallurgy_vessel(id)
	if not metallurgy.is_empty(): return metallurgy
	var ceramics := ceramics_vessel(id)
	if not ceramics.is_empty(): return ceramics
	var fertilizer := fertilizer_vessel(id)
	if not fertilizer.is_empty(): return fertilizer
	var soap := soap_vessel(id)
	if not soap.is_empty(): return soap
	var elec := elec_vessel(id)
	if not elec.is_empty(): return elec
	var organic := organic_vessel(id)
	if not organic.is_empty(): return organic
	var salt := salt_vessel(id)
	if not salt.is_empty(): return salt
	var high_pressure := high_pressure_vessel(id)
	if not high_pressure.is_empty(): return high_pressure
	var nitric := nitric_vessel(id)
	if not nitric.is_empty(): return nitric
	var rubber := rubber_vessel(id)
	if not rubber.is_empty(): return rubber
	var resin := resin_vessel(id)
	if not resin.is_empty(): return resin
	var cellulose := cellulose_vessel(id)
	if not cellulose.is_empty(): return cellulose
	var petroleum := petroleum_vessel(id)
	if not petroleum.is_empty(): return petroleum
	var ferm := ferm_vessel(id)
	if not ferm.is_empty(): return ferm
	var ferm2 := ferm2_vessel(id)
	if not ferm2.is_empty(): return ferm2
	var dyeing := dye_vessel(id)
	if not dyeing.is_empty(): return dyeing
	var field_j := AdvText.vessel_name(id)
	if not field_j.is_empty(): return field_j
	# CH1c-2: a lead-chamber works' daily readout (「鉛室」).
	if id.begins_with("acid-factory-") or (id.begins_with("region-") and id.contains("-acid-factory-")):
		return str(TranslationServer.translate("sulfuric_panel.lead_chamber"))
	# R3c.1: an ammonia-route works' daily readouts (the recovery, R3c's
	# limestone): 「工場」, never the readout's internal name.
	if id.begins_with("factory-") or id.begins_with("limestone-factory-") or (id.begins_with("region-") and id.contains("-factory-")):
		return str(TranslationServer.translate("regional_inventory.ready.label"))
	if (SandboxWorkspace.active or NotebookWorkspace.is_challenge()) and id.begins_with("unknown-"):
		return str(TranslationServer.translate("research_notebook.vessel_name.text")) + id.trim_prefix("unknown-").to_upper()
	return str({"recovery-flask": str(TranslationServer.translate("research_notebook.vessel_name.recovery_flask")), "recovery-absorber": str(TranslationServer.translate("research_notebook.vessel_name.recovery_absorber")), "recovery-lime": str(TranslationServer.translate("research_notebook.vessel_name.recovery_lime")), "recovery-titrant": str(TranslationServer.translate("research_notebook.vessel_name.recovery_titrant")), "paper": str(TranslationServer.translate("research_notebook.vessel_name.paper")), "gypsum-paper": str(TranslationServer.translate("research_notebook.vessel_name.gypsum_paper")), "unknown-a": str(TranslationServer.translate("research_notebook.vessel_name.unknown_a")), "unknown-b": str(TranslationServer.translate("research_notebook.vessel_name.unknown_b")), "beaker": str(TranslationServer.translate("research_notebook.vessel_name.beaker")), "filtrate": str(TranslationServer.translate("research_notebook.vessel_name.filtrate")), "waste": str(TranslationServer.translate("research_notebook.vessel_name.waste")), "test-a": str(TranslationServer.translate("research_notebook.vessel_name.test_a")), "test-b": str(TranslationServer.translate("research_notebook.vessel_name.test_b")), "test-c": str(TranslationServer.translate("research_notebook.vessel_name.test_c")), "filter-paper": str(TranslationServer.translate("RUST_LAB_VESSEL_FILTER")), "acid": str(TranslationServer.translate("RUST_LAB_REAGENT_ACID")), "base": str(TranslationServer.translate("RUST_LAB_REAGENT_SODIUM_HYDROXIDE")), "water": str(TranslationServer.translate("RUST_LAB_REAGENT_WATER")), "salt": str(TranslationServer.translate("RUST_LAB_REAGENT_SALT")), "silver": str(TranslationServer.translate("RUST_LAB_REAGENT_SILVER_NITRATE")), "barium-chloride": str(TranslationServer.translate("RUST_LAB_REAGENT_BARIUM_CHLORIDE")), "sodium-carbonate": str(TranslationServer.translate("RUST_LAB_REAGENT_SODIUM_CARBONATE")), "sodium-hydroxide": str(TranslationServer.translate("RUST_LAB_REAGENT_SODIUM_HYDROXIDE_SOLUTION")), "silver-nitrate": str(TranslationServer.translate("RUST_LAB_REAGENT_SILVER_NITRATE")), "saturated-brine": str(TranslationServer.translate("RUST_LAB_REAGENT_SATURATED_BRINE")),
		"recovery-absorber-fixed": str(TranslationServer.translate("recovery_panel.preheater.bottle_fixed")), "recovery-barium": str(TranslationServer.translate("recovery_panel.preheater.gas_wash_reagent")),
		"recovery-filter": str(TranslationServer.translate("RUST_LAB_VESSEL_FILTER")), "recovery-filtrate": str(TranslationServer.translate("RUST_LAB_VESSEL_FILTRATE")),
		"sulfuric-sulfur": str(TranslationServer.translate("sulfuric_panel.reagent_sulfur")), "sulfuric-nitre": str(TranslationServer.translate("sulfuric_panel.reagent_nitre")),
		"sulfuric-water": str(TranslationServer.translate("RUST_LAB_REAGENT_WATER")), "sulfuric-bell-jar": str(TranslationServer.translate("sulfuric_panel.apparatus_jar")),
		"sulfuric-spoon": str(TranslationServer.translate("sulfuric_panel.apparatus_spoon")), "sulfuric-jar-water": str(TranslationServer.translate("sulfuric_panel.vessel_jar_water")),
		"sulfuric-test-tube": str(TranslationServer.translate("RUST_LAB_VESSEL_TEST_A")), "sulfuric-barium-chloride": str(TranslationServer.translate("RUST_LAB_REAGENT_BARIUM_CHLORIDE")),
		"sulfuric-dilute-hcl": str(TranslationServer.translate("RUST_LAB_REAGENT_ACID")), "sulfuric-titrant": str(TranslationServer.translate("sulfuric_panel.reagent_titrant")),
		"lead-chamber-pilot": str(TranslationServer.translate("sulfuric_panel.lead_chamber")), "nitrous-test-tower": str(TranslationServer.translate("sulfuric_panel.absorber"))}.get(id, str(TranslationServer.translate("research_notebook.vessel_name.text_2")) % id.trim_prefix("beaker-") if id.begins_with("beaker-") else id))


## ELEC2c: the salt bench's stocks, containers `ca-<tag>-<n>` (brines, gases,
## cell liquors and powders `ca-<tag>-<n>-<k>`, called by their number `k`) and
## reading places; empty for any other vessel.
## HP1c: a high-pressure bench container or reading place. The screen's
## script is loaded at run time (it preloads this one).
static func high_pressure_vessel(id: String) -> String:
	# HP1f-1.2: and the coal gas bench's ("cg-..." and its "coal-..." places).
	# HP1f-2.2: and the air separation's and the coke-oven gas bench's places and stocks.
	if not (id.begins_with("hp-") or id.begins_with("cg-") or id.begins_with("coal-") or id.begins_with("air-") or id.begins_with("coke-")): return ""
	var screen: GDScript = load("res://scripts/high_pressure_panel.gd")
	var place: String = screen.place_name(id)
	return place if not place.is_empty() else str(screen.id_name(id))


## HP1e-3: a nitric acid bench container or reading place. The view's script
## is loaded at run time (it preloads this one).
static func nitric_vessel(id: String) -> String:
	if not id.begins_with("nitric-"): return ""
	var view: GDScript = load("res://scripts/nitric_view.gd")
	return str(view.id_name(id))


## PET1c-2: a petroleum bench container. The screen's script is loaded at
## run time (it preloads this one).
static func petroleum_vessel(id: String) -> String:
	if not id.begins_with("petroleum-"): return ""
	var panel: GDScript = load("res://scripts/petroleum_lab_panel.gd")
	return str(panel.id_name(id))


## POLY1b-2: a rubber bench container. The view's script is loaded at run
## time (it preloads this one).
static func rubber_vessel(id: String) -> String:
	if not id.begins_with("rubber-"): return ""
	var view: GDScript = load("res://scripts/rubber_view.gd")
	return str(view.id_name(id))


## POLY1c-3: a resin bench container.
static func resin_vessel(id: String) -> String:
	if not id.begins_with("resin-"): return ""
	var view: GDScript = load("res://scripts/resin_view.gd")
	return str(view.id_name(id))


## FERM1-3: a fermentation bench container.
static func ferm_vessel(id: String) -> String:
	if not id.begins_with("ferm-"): return ""
	var panel: GDScript = load("res://scripts/fermentation_panel.gd")
	return str(panel.id_name(id))


## FERM2-4: a pharmaceutical or food bench container.
static func ferm2_vessel(id: String) -> String:
	if not (id.begins_with("pf-") or id.begins_with("pharma-") or id.begins_with("food-")): return ""
	var panel: GDScript = load("res://scripts/ferm2_view.gd")
	return str(panel.id_name(id))


## POLY1d-3: a regenerated-cellulose bench container.
static func cellulose_vessel(id: String) -> String:
	if not id.begins_with("cellulose-"): return ""
	var view: GDScript = load("res://scripts/rayon_view.gd")
	return str(view.id_name(id))


static func high_pressure_observation_text(name: String, seen: Variant) -> String:
	var screen: GDScript = load("res://scripts/high_pressure_panel.gd")
	var code := ""
	if seen is Dictionary and seen.has("Gas"):
		code = "gas_ammonia_smell" if bool(seen.Gas.get("smells_of_ammonia", false)) else "gas_no_smell"
	elif seen is Dictionary and seen.has("Liquid"):
		code = "liquid_boils_off" if bool(seen.Liquid.get("boils_off", true)) else "liquid"
	elif str(seen) == "Solid":
		code = "solid"
	elif str(seen) == "DrainWater":
		code = "drain_water"
	if not screen.SEEN.has(code): return ""
	return name + "　" + str(TranslationServer.translate(screen.SEEN[code]))


static func salt_vessel(id: String) -> String:
	if not id.begins_with("ca-"): return ""
	var named := {"ca-cell": "salt_panel.section.cell", "ca-salt": "salt_panel.name.salt", "ca-water": "salt_panel.name.water",
		"ca-slaked-lime": "salt_panel.name.slaked_lime", "ca-magnetite-anode": "salt_panel.name.magnetite_anode",
		"ca-carbon-anode": "salt_panel.name.carbon_anode", "ca-iron-cathode": "salt_panel.name.iron_cathode",
		"ca-alkali-titration": "saved_text.salt.catholyte", "ca-chloride-titration": "saved_text.salt.catholyte",
		"ca-catholyte-whole": "salt_panel.name.catholyte", "ca-bleach-titration": "saved_text.salt.chlorine"}
	if named.has(id): return str(TranslationServer.translate(named[id]))
	if id.begins_with("ca-gas-"): return str(TranslationServer.translate("saved_text.salt.gas"))
	var parts := id.split("-")
	var tagged := {"brine": "salt_panel.name.brine", "anode": "salt_panel.name.anode", "cathode": "salt_panel.name.cathode",
		"anolyte": "salt_panel.name.anolyte", "catholyte": "salt_panel.name.catholyte", "anodegas": "salt_panel.name.anode_gas",
		"cathodegas": "salt_panel.name.cathode_gas", "powder": "salt_panel.name.powder", "offgas": "salt_panel.name.off_gas"}
	var numbered := {"brine": "salt_panel.name.brine_numbered", "anodegas": "salt_panel.name.anode_gas_numbered",
		"cathodegas": "salt_panel.name.cathode_gas_numbered", "anolyte": "salt_panel.name.anolyte_numbered",
		"catholyte": "salt_panel.name.catholyte_numbered", "powder": "salt_panel.name.powder_numbered"}
	if parts.size() >= 4 and numbered.has(parts[1]) and parts[3].is_valid_int():
		return str(TranslationServer.translate(numbered[parts[1]])) % int(parts[3])
	if parts.size() >= 3 and tagged.has(parts[1]): return str(TranslationServer.translate(tagged[parts[1]]))
	return ""


const SALT_LOOKS := {
	"ColorlessLiquid": "salt_panel.obs.colorless_liquid", "YellowishLiquid": "salt_panel.obs.yellowish_liquid",
	"WhiteCrystals": "salt_panel.obs.white_crystals", "WhitePowder": "salt_panel.obs.white_powder",
	"GreenishYellowGas": "salt_panel.obs.greenish_yellow_gas", "ColorlessGas": "salt_panel.obs.colorless_gas",
	"BlackCastSolid": "salt_panel.obs.black_solid", "IronSheet": "salt_panel.obs.iron_sheet",
}


## 「%s：%s。%s。」 of a look at a salt lot, or of the event seen at a step.
static func salt_observation_text(name: String, seen: Dictionary) -> String:
	var lot: Variant = seen.get("SaltLot")
	if lot is Dictionary:
		var parts: Array = []
		if SALT_LOOKS.has(str(lot.get("look", ""))):
			parts.append(str(TranslationServer.translate(SALT_LOOKS[str(lot.look)])))
		for mark: Array in [["undissolved_crystals", "salt_panel.obs.undissolved_crystals"], ["black_particles", "salt_panel.obs.black_particles"], ["damp", "salt_panel.obs.damp"]]:
			if bool(lot.get(mark[0], false)): parts.append(str(TranslationServer.translate(mark[1])))
		return ceramics_line("metallurgy_panel.observation", name, parts)
	var cell: Variant = seen.get("DiaphragmCell")
	if cell is Dictionary:
		var lines := salt_cell_lines(cell, null)
		return (name + "\n" if not name.is_empty() else "") + "\n".join(lines)
	var event: Variant = seen.get("SaltEvent")
	if event is String and event == "TitratedAtOnce":
		return str(TranslationServer.translate("salt_panel.obs.titrated_at_once"))
	if event is Dictionary:
		if event.has("GasResidue"):
			return str(TranslationServer.translate("salt_panel.obs.gas_burns" if bool(event.GasResidue.get("burns", false)) else "salt_panel.obs.gas_not_burns"))
		if event.has("SupplyStopped"):
			var stopped := {"AnodeConsumed": "salt_panel.stopped.anode_consumed", "SaltExhausted": "salt_panel.stopped.salt_exhausted",
				"WaterExhausted": "salt_panel.stopped.water_exhausted", "ConcentrationRange": "salt_panel.stopped.concentration_range",
				"ActivityRange": "salt_panel.stopped.concentration_range", "Boiling": "salt_panel.stopped.boiling"}
			var why := str(event.SupplyStopped)
			return str(TranslationServer.translate(stopped[why])) if stopped.has(why) else ""
	return ""


## The salt cell as seen: its liquor in the anode box, the marks, the charge
## the ammeter and clock counted (when given) and its temperature.
static func salt_cell_lines(cell: Dictionary, charge_c: Variant) -> Array:
	var lines: Array = []
	var anolyte := str(cell.get("anolyte", ""))
	if SALT_LOOKS.has(anolyte):
		lines.append(ceramics_line("metallurgy_panel.observation", str(TranslationServer.translate("salt_panel.name.anolyte")), [str(TranslationServer.translate(SALT_LOOKS[anolyte]))]))
	for mark: Array in [["anode_crumbling", "salt_panel.obs.anode_crumbling"], ["salt_in_anode_box", "salt_panel.obs.salt_in_anode_box"], ["salt_in_cathode_chamber", "salt_panel.obs.salt_in_cathode_chamber"]]:
		if bool(cell.get(mark[0], false)): lines.append(str(TranslationServer.translate(mark[1])))
	if charge_c != null:
		lines.append(str(TranslationServer.translate("elec_panel.reading.charge")) % significant(float(charge_c), 4))
	if cell.get("temperature_k") != null:
		lines.append(str(TranslationServer.translate("salt_panel.obs.temperature")) % ("%.1f" % (float(cell.temperature_k) - 273.15)))
	return lines


## ORG1d-2: the dyeing bench's words, by the codes of the dyeing core.
## Stocks have fixed IDs (`dye-<code>`); what is made on the bench is
## `dyeing-<tag>-<n>-<k>`, numbered `k` in the order made.
const DYE_STOCKS := {
	"dye-wool": "dyeing_panel.name.wool_stock", "dye-cotton": "dyeing_panel.name.cotton_stock",
	"dye-madder": "dyeing_panel.name.madder", "dye-alizarin-paste": "dyeing_panel.name.alizarin_paste",
	"dye-aluminium-sulphate": "dyeing_panel.name.aluminium_sulphate", "dye-potash-alum": "dyeing_panel.name.potash_alum",
	"dye-green-vitriol": "dyeing_panel.name.green_vitriol", "dye-tartar": "dyeing_panel.name.tartar",
	"dye-lime-acetate": "dyeing_panel.name.lime_acetate", "dye-chalk": "dyeing_panel.name.chalk",
	"dye-olive-oil": "dyeing_panel.name.olive_oil", "dye-soap": "dyeing_panel.name.soap",
	"dye-soda-crystals": "dyeing_panel.name.soda_crystals", "dye-water": "organic_panel.name.water",
	"dye-soda-ash": "ceramics_panel.name.soda_ash", "dye-waste": "dyeing_panel.name.waste",
}
const DYE_MADE := {
	"cloth": "dyeing_panel.name.cloth", "piece": "dyeing_panel.name.piece",
	"oil": "dyeing_panel.name.oil_liquor", "mordant": "dyeing_panel.name.mordant_liquor",
	"bath": "dyeing_panel.name.dye_bath", "soap": "dyeing_panel.name.soap_liquor",
}
const DYE_NUMBERED := {"cloth": "dyeing_panel.name.cloth_numbered", "piece": "dyeing_panel.name.piece_numbered"}
const DYE_FIBRES := {"wool": "dyeing_panel.fibre.wool", "cotton": "dyeing_panel.fibre.cotton"}
const DYE_MORDANTS := {"none": "dyeing_panel.mordant.none", "alum": "dyeing_panel.mordant.alum", "iron": "dyeing_panel.mordant.iron"}
const DYE_STUFFS := {"madder": "dyeing_panel.name.madder", "alizarin_paste": "dyeing_panel.name.alizarin_paste"}
const DYE_SHADES := {
	"pale_brown_drab_stain": "dyeing_panel.shade.pale_brown_drab_stain",
	"fugitive_orange_brown": "dyeing_panel.shade.fugitive_orange_brown",
	"brownish_red": "dyeing_panel.shade.brownish_red",
	"brighter_brownish_red": "dyeing_panel.shade.brighter_brownish_red",
	"very_bluish_red": "dyeing_panel.shade.very_bluish_red",
	"poor_dull_red": "dyeing_panel.shade.poor_dull_red",
	"dark_brown": "dyeing_panel.shade.dark_brown",
	"purplish_brown": "dyeing_panel.shade.purplish_brown",
	"hardly_dyed": "dyeing_panel.shade.hardly_dyed",
	"red_before_clearing": "dyeing_panel.shade.red_before_clearing",
	"turkey_red": "dyeing_panel.shade.turkey_red",
	"turkey_red_brilliant": "dyeing_panel.shade.turkey_red_brilliant",
	"purple_or_lilac": "dyeing_panel.shade.purple_or_lilac",
	"not_described": "dyeing_panel.shade.not_described",
}
const DYE_BATHS := {
	"oil_emulsion": "dyeing_panel.bath.oil_emulsion", "mordant": "dyeing_panel.bath.mordant",
	"dye_bath": "dyeing_panel.bath.dye_bath", "soap": "dyeing_panel.bath.soap", "waste": "dyeing_panel.bath.waste",
}
const DYE_TESTS := {"light": "dyeing_panel.test.light", "washing": "dyeing_panel.test.washing", "rubbing": "dyeing_panel.test.rubbing"}
const DYE_STATEMENTS := {
	"light_fugitive": "dyeing_panel.statement.light_fugitive",
	"light_fast": "dyeing_panel.statement.light_fast",
	"fast_to_milling_with_soap": "dyeing_panel.statement.fast_to_milling_with_soap",
	"fast_to_boiling_soap": "dyeing_panel.statement.fast_to_boiling_soap",
	"bluer_by_milling": "dyeing_panel.statement.bluer_by_milling",
	"prone_to_rub": "dyeing_panel.statement.prone_to_rub",
	"fast_to_boiling_alkali": "dyeing_panel.statement.fast_to_boiling_alkali",
}
## The old books, as cited beside what they say.
const DYE_BOOKS := {"hummel-1885": "Hummel 1885", "knecht-1893": "Knecht 1893", "matthews-1920": "Matthews 1920"}


static func _dye_word(table: Dictionary, code: String) -> String:
	return str(TranslationServer.translate(table[code])) if table.has(code) else ""


## A made container's name: cloths and test pieces carry their number, and so
## do the baths (「染浴 2」); `number` null gives the kind alone.
static func dye_made_name(tag: String, number: Variant = null) -> String:
	if number == null: return _dye_word(DYE_MADE, tag)
	if DYE_NUMBERED.has(tag):
		return str(TranslationServer.translate(DYE_NUMBERED[tag])) % int(number)
	var kind := _dye_word(DYE_MADE, tag)
	return str(TranslationServer.translate("dyeing_panel.name.liquor_numbered")) % [kind, int(number)] if not kind.is_empty() else ""


## A dyeing bench container's name; empty for any other vessel.
static func dye_vessel(id: String) -> String:
	if DYE_STOCKS.has(id): return str(TranslationServer.translate(DYE_STOCKS[id]))
	if not id.begins_with("dyeing-"): return ""
	var parts := id.split("-")
	if parts.size() < 4 or not parts[3].is_valid_int(): return ""
	return dye_made_name(parts[1], int(parts[3]))


## 「Hummel 1885 p. 346」: the book and the page of a statement.
static func dye_citation(source: Variant, locator: Variant) -> String:
	var book := str(DYE_BOOKS.get(str(source), ""))
	var place := str(locator) if locator != null else ""
	var at := place.find("pp. ")
	if at < 0: at = place.find("p. ")
	if at >= 0: place = place.substr(at)
	return (book + " " + place).strip_edges()


## 「色：茶色がかった赤（Hummel 1885 pp. 345-346）」.
static func dye_colour_line(shade: Variant) -> String:
	if not shade is Dictionary: return ""
	var word := _dye_word(DYE_SHADES, str(shade.get("shade", "")))
	var line: String
	if shade.get("source") == null:
		line = str(TranslationServer.translate("dyeing_panel.result.colour_unsourced")) % word
	else:
		line = str(TranslationServer.translate("dyeing_panel.result.colour")) % [word, dye_citation(shade.source, shade.get("locator"))]
	if bool(shade.get("brightened", false)):
		line += str(TranslationServer.translate("dyeing_panel.result.brightened"))
	return line


## What a cloth is by what was done to it: 「木綿・油・明礬・茜の根」.
static func dye_cloth_state(fibre: String, oiled: bool, mordant: String, dyestuff: String) -> String:
	var parts: Array[String] = [_dye_word(DYE_FIBRES, fibre)]
	if oiled: parts.append(str(TranslationServer.translate("dyeing_panel.name.olive_oil")))
	if not mordant.is_empty(): parts.append(_dye_word(DYE_MORDANTS, mordant))
	if not dyestuff.is_empty(): parts.append(_dye_word(DYE_STUFFS, dyestuff))
	return str(TranslationServer.translate("dyeing_panel.state_separator")).join(PackedStringArray(parts))


static func _dye_pair(name: String, text: String) -> String:
	return str(TranslationServer.translate("dyeing_panel.result.pair")) % [name, text]


## 「染浴 1：色はほとんど残っていない、根の残りがある」; the kind of liquid is
## named where the container's name does not say it.
static func dye_bath_line(name: String, seen: Dictionary) -> String:
	var parts: Array[String] = []
	var kind := _dye_word(DYE_BATHS, str(seen.get("kind", "")))
	if not kind.is_empty() and not name.begins_with(kind): parts.append(kind)
	parts.append(str(TranslationServer.translate("dyeing_panel.bath.coloured" if bool(seen.get("coloured", false)) else "dyeing_panel.bath.clear")))
	if bool(seen.get("root_residue", false)):
		parts.append(str(TranslationServer.translate("dyeing_panel.bath.root_residue")))
	return _dye_pair(name, str(TranslationServer.translate("dyeing_panel.list_separator")).join(PackedStringArray(parts)))


## What the old books say of a tested piece, one line per statement.
static func dye_fastness_lines(result: Dictionary) -> Array:
	var test := _dye_word(DYE_TESTS, str(result.get("test", "")))
	if not bool(result.get("documented_conditions", false)):
		return [_dye_pair(test, str(TranslationServer.translate("dyeing_panel.statement.other_conditions")))]
	var lines: Array = []
	for statement: Dictionary in result.get("statements", []):
		lines.append(str(TranslationServer.translate("dyeing_panel.result.fastness")) % [test, _dye_word(DYE_STATEMENTS, str(statement.get("code", ""))), dye_citation(statement.get("source"), statement.get("locator"))])
	if lines.is_empty():
		lines.append(_dye_pair(test, str(TranslationServer.translate("dyeing_panel.statement.none"))))
	return lines


## A dyeing observation as the notebook shows it.
static func dye_observation_text(name: String, seen: Dictionary) -> String:
	if seen.get("cloth") is Dictionary:
		var cloth: Dictionary = seen.cloth
		var line := dye_colour_line(cloth.get("shade"))
		if not line.is_empty(): return name + "　" + line
		var mordant := str(cloth.mordant) if cloth.get("mordant") != null else ""
		return _dye_pair(name, dye_cloth_state(str(cloth.get("fibre", "")), bool(cloth.get("oiled", false)), mordant, ""))
	if seen.get("liquor") is Dictionary:
		return dye_bath_line(name, seen.liquor)
	if seen.get("fastness") is Dictionary:
		var lines := dye_fastness_lines(seen.fastness)
		lines.append(str(TranslationServer.translate("dyeing_panel.note.test_result")))
		return name + "\n" + "\n".join(PackedStringArray(lines))
	return ""


## ORG1e: the organic bench's containers, `organic-<tag>-<n>` (receivers,
## still residues, flasks and samples `organic-<tag>-<n>-<k>`; TXT1: a residue
## saved before numbering has no `k`); empty for any other vessel.
static func organic_vessel(id: String) -> String:
	if not id.begins_with("organic-"): return ""
	var named := {"organic-retort-tar": "organic_panel.name.retort_tar", "organic-ethanol": "organic_panel.name.ethanol",
		"organic-water": "organic_panel.name.water", "organic-still-holdup": "organic_panel.name.holdup",
		"organic-still-calculation": "organic_panel.still"}
	if named.has(id): return str(TranslationServer.translate(named[id]))
	var parts := id.split("-")
	if parts.size() < 3: return ""
	if parts[1] == "residue" and parts.size() < 4: return str(TranslationServer.translate("organic_panel.product.residue"))
	var numbered := {"flask": "organic_panel.name.flask_numbered", "sample": "organic_panel.name.sample_numbered",
		"cut": "organic_panel.name.receiver", "residue": "organic_panel.product.residue_numbered"}
	if numbered.has(parts[1]) and parts.size() >= 4 and parts[3].is_valid_int():
		return str(TranslationServer.translate(numbered[parts[1]])) % int(parts[3])
	return ""


## ORG1e: 「%s：%s。%s。」 of a lot seen on the organic bench.
static func organic_observation_text(name: String, seen: Dictionary) -> String:
	var parts: Array = []
	var appearance := str(seen.get("appearance", ""))
	if ORGANIC_APPEARANCE.has(appearance):
		parts.append(str(TranslationServer.translate(ORGANIC_APPEARANCE[appearance])))
	var floats: Variant = seen.get("floats_on_water")
	if floats is bool:
		parts.append(str(TranslationServer.translate("organic_panel.obs.floats" if floats else "organic_panel.obs.sinks")))
	if bool(seen.get("crystals_on_cooling", false)):
		parts.append(str(TranslationServer.translate("organic_panel.obs.crystals")))
	return ceramics_line("metallurgy_panel.observation", name, parts)


const ORGANIC_APPEARANCE := {
	"clear_liquid": "organic_panel.obs.clear_liquid", "black_tar": "organic_panel.obs.black_tar",
	"tar_oil": "organic_panel.obs.tar_oil", "green_oil": "organic_panel.obs.green_oil",
	"tar_residue": "organic_panel.obs.tar_residue", "black_pitch": "organic_panel.obs.black_pitch",
}


## R3c.1: a pilot batch (R2's standard sample, the mother liquor).
static func pilot_step(operation: Variant) -> bool:
	return operation is Dictionary and (operation.has("RecoverAmmoniaPilot") or operation.has("RunPreheaterPilot"))

## A reading's name: a pilot's concentration meter reads the feed liquor
## 「供給液の濃度」 and the absorber liquid 「吸収液の濃度」 (R3c.1); the small
## test tower keeps 「入口の濃度」「出口の濃度」.
static func reading_name(id: String, pilot: bool) -> String:
	if pilot and id == "test-tower-inlet-concentration":
		return str(TranslationServer.translate("research_notebook.instrument_name.pilot_feed_concentration"))
	if id == "pilot-recovered-concentration":
		return str(TranslationServer.translate("research_notebook.instrument_name.pilot_absorber_concentration"))
	return instrument_name(id)

static func instrument_name(id: String) -> String:
	if id.begins_with("potm-assay-"):
		var materials: GDScript = load("res://scripts/pot_materials_view.gd")
		return str(materials.instrument_name(id))
	if id.begins_with("al-assay-"): return str(TranslationServer.translate("al_panel.instrument.alumina" if id == "al-assay-alumina" else "al_panel.instrument.ratio"))
	if id.begins_with("nuc-"):
		var radiation: GDScript = load("res://scripts/nuclear_view.gd")
		return str(radiation.instrument_name(id))
	if AdvText.INSTRUMENTS.has(id): return str(TranslationServer.translate(AdvText.INSTRUMENTS[id]))
	return str({"test-tower-inlet-concentration": str(TranslationServer.translate("research_notebook.instrument_name.test_tower_inlet_concentration")), "test-tower-outlet-concentration": str(TranslationServer.translate("research_notebook.instrument_name.test_tower_outlet_concentration")), "test-tower-inferred-stage-efficiency": str(TranslationServer.translate("research_notebook.instrument_name.test_tower_inferred_stage_efficiency")), "test-tower-inferred-hetp": str(TranslationServer.translate("research_notebook.instrument_name.test_tower_inferred_hetp")), "test-tower-measured-stripping-recovery": str(TranslationServer.translate("research_notebook.instrument_name.test_tower_measured_stripping_recovery")), "pilot-measured-total-recovery": str(TranslationServer.translate("research_notebook.instrument_name.test_tower_measured_stripping_recovery")), "factory-total-ammonia-recovery": str(TranslationServer.translate("research_notebook.operation_text.text_3")), "factory-limestone-per-t": str(TranslationServer.translate("research_notebook.operation_text.limestone_factory")), "pilot-recovered-concentration": str(TranslationServer.translate("research_notebook.instrument_name.test_tower_outlet_concentration")), "recovery-volume": str(TranslationServer.translate("research_notebook.instrument_name.recovery_volume")), "recovery-ph": str(TranslationServer.translate("research_notebook.instrument_name.recovery_ph")), "recovery-back-titration": str(TranslationServer.translate("research_notebook.instrument_name.test_tower_measured_stripping_recovery")), "client-inspection-mass": str(TranslationServer.translate("research_notebook.instrument_name.client_inspection_mass")), "balance": str(TranslationServer.translate("research_notebook.instrument_name.balance")), "ph-meter": str(TranslationServer.translate("research_notebook.instrument_name.recovery_ph")), "thermometer": str(TranslationServer.translate("research_notebook.instrument_name.thermometer")), "cylinder": str(TranslationServer.translate("research_notebook.instrument_name.cylinder")), "volume-meter": str(TranslationServer.translate("RUST_LAB_INSTRUMENT_VOLUME")),
		"recovery-ammonia-back-titration": str(TranslationServer.translate("research_notebook.preheater.instrument_ammonia")), "recovery-balance": str(TranslationServer.translate("research_notebook.instrument_name.balance")),
		"pilot-preheater-co2": str(TranslationServer.translate("research_notebook.preheater.instrument_co2")), "pilot-lime-stage-carbonate": str(TranslationServer.translate("research_notebook.preheater.instrument_carbonate")),
		"pilot-limestone-per-t": str(TranslationServer.translate("research_notebook.preheater.instrument_limestone")),
		"sulfuric-volume": str(TranslationServer.translate("research_notebook.instrument_name.recovery_volume")), "sulfuric-ph": str(TranslationServer.translate("research_notebook.instrument_name.recovery_ph")),
		"sulfuric-titration-analysis": str(TranslationServer.translate("sulfuric_panel.instrument_conversion")), "lead-chamber-pilot-conversion": str(TranslationServer.translate("sulfuric_panel.instrument_conversion")),
		"lead-chamber-pilot-acid-strength": str(TranslationServer.translate("sulfuric_panel.instrument_acid_strength")), "lead-chamber-pilot-nitre": str(TranslationServer.translate("sulfuric_panel.instrument_nitre")),
		"lead-chamber-pilot-exit-so2": str(TranslationServer.translate("sulfuric_panel.instrument_exit_so2")), "lead-chamber-pilot-exit-nox": str(TranslationServer.translate("sulfuric_panel.instrument_exit_nox")),
		"nitrous-test-inlet": str(TranslationServer.translate("sulfuric_panel.instrument_inlet")), "nitrous-test-outlet": str(TranslationServer.translate("sulfuric_panel.instrument_outlet")),
		"nitrous-test-recovery": str(TranslationServer.translate("research_notebook.instrument_name.test_tower_measured_stripping_recovery")),
		# CH1c-2: the works' readouts and the pilot's absorber.
		"factory-lead-chamber-conversion": str(TranslationServer.translate("sulfuric_panel.instrument_conversion")), "factory-lead-chamber-nitre": str(TranslationServer.translate("sulfuric_panel.instrument_nitre")),
		"lead-chamber-pilot-absorber-inlet-nox": str(TranslationServer.translate("sulfuric_panel.instrument_inlet")), "lead-chamber-pilot-nox-recovery": str(TranslationServer.translate("sulfuric_panel.instrument_nox_recovery")),
		# MET1c: the metallurgy bench's balance, pH meter and calculated iron fraction.
		"met-balance": str(TranslationServer.translate("research_notebook.instrument_name.balance")), "met-ph": str(TranslationServer.translate("research_notebook.instrument_name.recovery_ph")),
		"met-iron-analysis": str(TranslationServer.translate("metallurgy_panel.instrument.iron")),
		"met-lead-analysis": str(TranslationServer.translate("metallurgy_panel.instrument.lead")),
		"met-silver-analysis": str(TranslationServer.translate("metallurgy_panel.instrument.silver")),
		"met-zinc-analysis": str(TranslationServer.translate("metallurgy_panel.zn.instrument")),
		"met-tin-analysis": str(TranslationServer.translate("metallurgy_panel.tin.instrument")),
		"met-mercury-analysis": str(TranslationServer.translate("metallurgy_panel.hg.instrument")),
		# CER1c: the ceramics benches' balances.
		"cer-balance": str(TranslationServer.translate("research_notebook.instrument_name.balance")), "lime-balance": str(TranslationServer.translate("research_notebook.instrument_name.balance")),
		# ACID2c: the acids and fertilizer bench's instruments.
		"fert-balance": str(TranslationServer.translate("research_notebook.instrument_name.balance")),
		"fert-burette": str(TranslationServer.translate("research_notebook.instrument_name.recovery_volume")),
		"fert-thermometer": str(TranslationServer.translate("research_notebook.instrument_name.thermometer")),
		"fert-phosphorus-analysis": str(TranslationServer.translate("saved_text.fertilizer.rationale_phosphorus")),
		# FAT1c: the soap bench's balance, burette and analytical titration values.
		"soap-balance": str(TranslationServer.translate("research_notebook.instrument_name.balance")), "soap-burette": str(TranslationServer.translate("soap_panel.instrument.burette")),
		"soap-saponification-value": str(TranslationServer.translate("soap_panel.method.saponification")), "soap-acid-value": str(TranslationServer.translate("soap_panel.method.acid")),
		"soap-free-alkali": str(TranslationServer.translate("soap_panel.method.free_alkali")),
		# ELEC1c: the electricity bench's instruments.
		"elec-voltmeter": str(TranslationServer.translate("elec_panel.instrument.voltmeter")),
		"elec-ammeter": str(TranslationServer.translate("elec_panel.instrument.ammeter")),
		"elec-balance": str(TranslationServer.translate("elec_panel.instrument.balance")),
		"elec-thermometer": str(TranslationServer.translate("elec_panel.instrument.thermometer")),
		"elec-gas-burette": str(TranslationServer.translate("elec_panel.instrument.gas_burette")),
		# ORG1e: the organic bench's instruments and derived readings.
		"dye-balance": str(TranslationServer.translate("research_notebook.instrument_name.balance")),
		"organic-balance": str(TranslationServer.translate("research_notebook.instrument_name.balance")),
		"organic-thermometer": str(TranslationServer.translate("research_notebook.instrument_name.thermometer")),
		# MET2S-1: the copper items' analysis readings (the word of the element or the liquor's part).
		"cw-liquor-copper": str(TranslationServer.translate("elec_panel.copper.word.copper")), "cw-liquor-acid": str(TranslationServer.translate("elec_panel.copper.word.acid")),
		"cw-liquor-iron-ii": str(TranslationServer.translate("elec_panel.copper.word.iron_ii")), "cw-liquor-iron-iii": str(TranslationServer.translate("elec_panel.copper.word.iron_iii")),
		"cw-liquor-chloride": str(TranslationServer.translate("elec_panel.copper.word.chloride")),
		"cw-solid-copper": str(TranslationServer.translate("elec_panel.copper.word.copper")), "cw-solid-iron": str(TranslationServer.translate("elec_panel.copper.word.iron")),
		"cw-solid-chlorine": str(TranslationServer.translate("elec_panel.copper.word.chlorine")), "cw-solid-silicon": str(TranslationServer.translate("elec_panel.copper.word.silicon")),
		"cf-sample-copper": str(TranslationServer.translate("elec_panel.copper.word.copper")), "cf-sample-iron": str(TranslationServer.translate("elec_panel.copper.word.iron")),
		"cf-sample-nickel": str(TranslationServer.translate("elec_panel.copper.word.nickel")), "cf-sample-lead": str(TranslationServer.translate("elec_panel.copper.word.lead")),
		"cf-sample-arsenic": str(TranslationServer.translate("elec_panel.copper.word.arsenic")), "cf-sample-antimony": str(TranslationServer.translate("elec_panel.copper.word.antimony")),
		"cf-sample-silver": str(TranslationServer.translate("elec_panel.copper.word.silver")), "cf-sample-gold": str(TranslationServer.translate("elec_panel.copper.word.gold")),
		"cf-sample-silicon": str(TranslationServer.translate("elec_panel.copper.word.silicon")), "cf-sample-oxygen": str(TranslationServer.translate("elec_panel.copper.word.oxygen")),
		"cr-bath-copper": str(TranslationServer.translate("elec_panel.copper.word.copper")), "cr-bath-acid": str(TranslationServer.translate("elec_panel.copper.word.acid")),
		"cr-bath-arsenic": str(TranslationServer.translate("elec_panel.copper.word.arsenic")), "cr-bath-nickel": str(TranslationServer.translate("elec_panel.copper.word.nickel")),
		"cr-bath-iron": str(TranslationServer.translate("elec_panel.copper.word.iron")), "cr-bath-chloride": str(TranslationServer.translate("elec_panel.copper.word.chloride")),
		"cr-solid-copper": str(TranslationServer.translate("elec_panel.copper.word.copper")), "cr-solid-silver": str(TranslationServer.translate("elec_panel.copper.word.silver")),
		"cr-solid-gold": str(TranslationServer.translate("elec_panel.copper.word.gold")), "cr-solid-arsenic": str(TranslationServer.translate("elec_panel.copper.word.arsenic")),
		"cr-solid-antimony": str(TranslationServer.translate("elec_panel.copper.word.antimony")), "cr-solid-nickel": str(TranslationServer.translate("elec_panel.copper.word.nickel")),
		"cr-solid-iron": str(TranslationServer.translate("elec_panel.copper.word.iron")), "cr-solid-lead": str(TranslationServer.translate("elec_panel.copper.word.lead")),
		"cr-anode-loss": str(TranslationServer.translate("elec_panel.copper.word.anode_loss")), "cr-cathode-gain": str(TranslationServer.translate("elec_panel.copper.word.cathode_gain")),
		"cr-current-efficiency": str(TranslationServer.translate("elec_panel.copper.word.efficiency")),
		"organic-hydrometer": str(TranslationServer.translate("saved_text.organic.gravity")),
		"organic-ethanol-fraction": str(TranslationServer.translate("saved_text.organic.gravity")),
		"organic-still-stages": str(TranslationServer.translate("saved_text.organic.stages")),
		# ELEC2c: the salt bench's burette and the values read from it.
		# POLY1b-2: the rubber bench's instruments and determination.
		"rubber-balance": str(TranslationServer.translate("research_notebook.instrument_name.balance")),
		"rubber-thermometer": str(TranslationServer.translate("research_notebook.instrument_name.thermometer")),
		# PET1c-2: the petroleum bench's instruments.
		"petroleum-balance": str(TranslationServer.translate("research_notebook.instrument_name.balance")),
		"petroleum-thermometer": str(TranslationServer.translate("research_notebook.instrument_name.thermometer")),
		"petroleum-hydrometer": str(TranslationServer.translate("saved_text.organic.gravity")),
		"petroleum-fire-tester": str(TranslationServer.translate("saved_text.petroleum.fire_test")),
		"rubber-sulphur-assay": str(TranslationServer.translate("saved_text.rubber.assay")),
		# POLY1c-3: the resin bench's instruments (the readings' own words say what is measured).
		"resin-balance": str(TranslationServer.translate("research_notebook.instrument_name.balance")),
		"resin-thermometer": str(TranslationServer.translate("research_notebook.instrument_name.thermometer")),
		"resin-water-absorption": str(TranslationServer.translate("resin_panel.op.absorption")),
		"resin-tensile-tester": str(TranslationServer.translate("resin_panel.op.strength")),
		"resin-density-meter": str(TranslationServer.translate("resin_panel.op.strength")),
		"resin-electrometer": str(TranslationServer.translate("resin_panel.op.insulation")),
		# FERM2-4: the pharmaceutical and food benches' instruments (the test's name).
		"pharma-balance": str(TranslationServer.translate("research_notebook.instrument_name.balance")), "food-balance": str(TranslationServer.translate("research_notebook.instrument_name.balance")),
		"pharma-thermometer": str(TranslationServer.translate("research_notebook.instrument_name.thermometer")), "food-thermometer": str(TranslationServer.translate("research_notebook.instrument_name.thermometer")),
		"pharma-melting-point-apparatus": str(TranslationServer.translate("ferm2_panel.test.melting_point")), "pharma-hydrometer": str(TranslationServer.translate("ferm2_panel.test.gravity")),
		"pharma-ash-balance": str(TranslationServer.translate("ferm2_panel.test.ash_residue")), "pharma-burette": str(TranslationServer.translate("ferm2_panel.test.acid_titration")),
		"food-refractometer": str(TranslationServer.translate("ferm2_panel.test.brix")), "food-polarimeter": str(TranslationServer.translate("ferm2_panel.test.polarisation")),
		"food-alkalinity-titration": str(TranslationServer.translate("ferm2_panel.test.alkalinity")), "food-reducing-sugar-test": str(TranslationServer.translate("ferm2_panel.test.reducing")),
		"food-burette": str(TranslationServer.translate("ferm2_panel.test.bicarbonate_titration")), "food-colorimeter": str(TranslationServer.translate("ferm2_panel.test.colour")),
		"food-ash-balance": str(TranslationServer.translate("ferm2_panel.test.ash")), "food-moisture-balance": str(TranslationServer.translate("ferm2_panel.test.moisture")),
		"food-char-test": str(TranslationServer.translate("ferm2_panel.test.char_activity")),
		"pharma-calorimeter": str(TranslationServer.translate("ferm2_panel.reading.heat").split(" ")[0]), "food-calorimeter": str(TranslationServer.translate("ferm2_panel.reading.heat").split(" ")[0]),
		# FERM1-3: the fermentation bench's instruments and derived values.
		"ferm-balance": str(TranslationServer.translate("research_notebook.instrument_name.balance")),
		"ferm-thermometer": str(TranslationServer.translate("research_notebook.instrument_name.thermometer")),
		"ferm-polarimeter": str(TranslationServer.translate("ferm_panel.op.polarimeter")),
		"ferm-burette": str(TranslationServer.translate("nitric_panel.instrument.burette")),
		"ferm-hydrometer": str(TranslationServer.translate("nitric_panel.instrument.hydrometer")),
		"ferm-balling-scale": str(TranslationServer.translate("ferm_panel.op.balling")),
		"ferm-refractometer": str(TranslationServer.translate("ferm_panel.instrument.refractometer")),
		"ferm-calorimeter": str(TranslationServer.translate("ferm_panel.instrument.calorimeter")),
		"ferm-ethanol-fraction": str(TranslationServer.translate("ferm_panel.predict.target_ethanol")),
		"ferm-acetic-fraction": str(TranslationServer.translate("ferm_panel.predict.target_acetic")),
		"ferm-reducing-sugar": str(TranslationServer.translate("ferm_panel.predict.target_sugar")),
		# HP1c: the high-pressure bench's instruments and derived values.
		"hp-balance": str(TranslationServer.translate("research_notebook.instrument_name.balance")),
		"hp-analytical-balance": str(TranslationServer.translate("research_notebook.instrument_name.balance")),
		"hp-thermometer": str(TranslationServer.translate("research_notebook.instrument_name.thermometer")),
		"hp-burette": str(TranslationServer.translate("soap_panel.instrument.burette")),
		"hp-gas-meter": str(TranslationServer.translate("hp_panel.instrument.gas_meter")),
		"hp-electricity-meter": str(TranslationServer.translate("hp_panel.instrument.electricity_meter")),
		"hp-steam-meter": str(TranslationServer.translate("hp_panel.instrument.steam_meter")),
		"hp-ammonia-fraction": str(TranslationServer.translate("saved_text.hp.titrate")),
		"hp-water-fraction": str(TranslationServer.translate("saved_text.hp.water")),
		"hp-carbon-dioxide-fraction": str(TranslationServer.translate("saved_text.salt.gas")),
		"hp-oxygen-fraction": str(TranslationServer.translate("saved_text.salt.gas")),
		"hp-hydrogen-fraction": str(TranslationServer.translate("saved_text.salt.gas")),
		"hp-residue-fraction": str(TranslationServer.translate("saved_text.salt.gas")),
		"coal-carbon-monoxide-fraction": str(TranslationServer.translate("saved_text.salt.gas")),
		"coal-trace-carbon-monoxide-fraction": str(TranslationServer.translate("saved_text.coal.monoxide")),
		# HP1e-3: the nitric acid bench's instruments and derived values.
		"nitric-balance": str(TranslationServer.translate("nitric_panel.instrument.balance")),
		"nitric-burette": str(TranslationServer.translate("nitric_panel.instrument.burette")),
		"nitric-hydrometer": str(TranslationServer.translate("nitric_panel.instrument.hydrometer")),
		"nitric-thermometer": str(TranslationServer.translate("nitric_panel.instrument.thermometer")),
		"nitric-acid-fraction": str(TranslationServer.translate("saved_text.nitric.titrate")),
		"nitric-free-acid-fraction": str(TranslationServer.translate("saved_text.nitric.cake_titrate")),
		"nitric-density-fraction": str(TranslationServer.translate("saved_text.organic.gravity")),
		"ca-burette": str(TranslationServer.translate("research_notebook.instrument_name.recovery_volume")),
		"ca-sodium-hydroxide-fraction": str(TranslationServer.translate("saved_text.salt.catholyte")),
		"ca-sodium-chloride-fraction": str(TranslationServer.translate("saved_text.salt.catholyte")),
		"ca-sodium-hydroxide-concentration": str(TranslationServer.translate("saved_text.salt.catholyte")),
		"ca-sodium-chloride-concentration": str(TranslationServer.translate("saved_text.salt.catholyte")),
		"ca-current-efficiency": str(TranslationServer.translate("saved_text.salt.catholyte")),
		"ca-available-chlorine": str(TranslationServer.translate("saved_text.salt.chlorine")),
		"ca-gas-chlorine-share": str(TranslationServer.translate("saved_text.salt.gas")),
		"ca-gas-carbon-dioxide-share": str(TranslationServer.translate("saved_text.salt.gas")),
		"ca-gas-oxygen-share": str(TranslationServer.translate("saved_text.salt.gas")),
		"ca-gas-residue-share": str(TranslationServer.translate("saved_text.salt.gas"))}.get(id, id))


static func notice_text(notices: Array) -> String:
	var texts: Array[String] = []
	for notice: Variant in notices:
		var key := str(notice.keys()[0]) if notice is Dictionary and not notice.is_empty() else str(notice)
		texts.append(str({"HydrofluoricAcidHazard": str(TranslationServer.translate("potm_panel.warning.hydrofluoric")), "ZincVapourHazard": str(TranslationServer.translate("metallurgy_panel.zn.hazard.zinc_vapour")), "ArsenicFumeHazard": str(TranslationServer.translate("metallurgy_panel.tin.hazard.arsenic_fume")), "MercuryVapourHazard": str(TranslationServer.translate("metallurgy_panel.hg.hazard.mercury_vapour")), "CarbonMonoxideHazard": str(TranslationServer.translate("metallurgy_panel.zn.hazard.carbon_monoxide")), "LeadFumeHazard": str(TranslationServer.translate("metallurgy_panel.zn.hazard.lead_fume")), "SulfurDioxideHazard": str(TranslationServer.translate("metallurgy_panel.zn.hazard.sulfur_dioxide")), "QuantitativeAcidTrapStrippingRecovery": str(TranslationServer.translate("research_notebook.notice_text.quantitative_acid_trap_stripping_recovery")), "ApproximateModel": str(TranslationServer.translate("research_notebook.notice_text.approximate_model")), "NoKinetics": str(TranslationServer.translate("research_notebook.notice_text.no_kinetics")), "ReactionHeatUnevaluated": str(TranslationServer.translate("research_notebook.notice_text.reaction_heat_unevaluated")), "UncalibratedInstrument": str(TranslationServer.translate("research_notebook.notice_text.uncalibrated_instrument")), "PhUnavailable": str(TranslationServer.translate("research_notebook.notice_text.ph_unavailable")), "EquilibriumUnavailable": str(TranslationServer.translate("research_notebook.notice_text.equilibrium_unavailable")), "IdealFilter": str(TranslationServer.translate("research_notebook.notice_text.ideal_filter")), "ColorModelUnavailable": str(TranslationServer.translate("research_notebook.notice_text.color_model_unavailable")), "IndicatorProbeApproximation": str(TranslationServer.translate("research_notebook.notice_text.indicator_probe_approximation")), "GasReactionsNotModeled": str(TranslationServer.translate("research_notebook.notice_text.gas_reactions_not_modeled")), "DryResidueUnidentified": str(TranslationServer.translate("research_notebook.notice_text.dry_residue_unidentified")), "EvaporationApproximation": str(TranslationServer.translate("research_notebook.notice_text.evaporation_approximation")), "RetainedMotherLiquorApproximation": str(TranslationServer.translate("research_notebook.notice_text.retained_mother_liquor_approximation")), "WashDisplacementApproximation": str(TranslationServer.translate("research_notebook.notice_text.wash_displacement_approximation")), "FlameProbeApproximation": str(TranslationServer.translate("research_notebook.notice_text.flame_probe_approximation")), "ConcentratedSolutionExtrapolation": str(TranslationServer.translate("research_notebook.notice_text.concentrated_solution_extrapolation"))}.get(key, str(TranslationServer.translate("research_notebook.notice_text.text")))))
	return "\n".join(texts)


func form_dialog(title_text: String) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.title = title_text
	dialog.ok_button_text = tr("research_notebook.form_dialog.ok_button_text")
	dialog.cancel_button_text = tr("research_notebook.form_dialog.cancel_button_text")
	dialog.dialog_hide_on_ok = false
	dialog.theme = theme
	style_dialog(dialog, theme)
	dialog.max_size = Vector2i(1000, 680)
	add_child(dialog)
	var scroll := scrollbox(dialog)
	scroll.custom_minimum_size = Vector2(520, 80)
	var content := column(scroll)
	content.custom_minimum_size.x = 520
	dialog.set_meta("content", content)
	dialog.canceled.connect(func(): dialog.queue_free())
	return dialog


static func style_dialog(dialog: AcceptDialog, ui_theme: Theme) -> void:
	dialog.add_theme_stylebox_override("panel", ui_theme.get_stylebox("panel", "PanelContainer"))
	var frame: StyleBoxFlat = ui_theme.get_stylebox("panel", "PanelContainer").duplicate()
	frame.bg_color = Color("222A35")
	frame.expand_margin_top = 32
	dialog.add_theme_stylebox_override("embedded_border", frame)
	dialog.add_theme_color_override("title_color", Color("E4EAF1"))


## Screen heading "CHEMIFACTA／<title>": one row, no space around "／".
static func screen_title(parent: Control, title: String) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.name = "ScreenHeading"
	row.add_theme_constant_override("separation", 0)
	row.add_child(label("CHEMIFACTA", "PanelTitle"))
	row.add_child(label(str(TranslationServer.translate("research_notebook.screen_title.separator")) + title, "ScreenTitle"))
	parent.add_child(row)
	return row


static func label(text: String, variation: String = "", wrap: bool = false) -> Label:
	var control := Label.new()
	control.text = text
	control.theme_type_variation = variation
	if wrap:
		control.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	return control


static func add_sandbox_bar(screen: Control, active: String, margin: MarginContainer = null) -> Control:
	return SandboxBar.install(screen, active, margin)


static func column(parent: Node) -> VBoxContainer:
	var control := VBoxContainer.new()
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(control)
	return control


static func row(parent: Node) -> HBoxContainer:
	var control := HBoxContainer.new()
	parent.add_child(control)
	return control


static func panel(parent: Node, title: String, width: int = 0) -> VBoxContainer:
	var control := PanelContainer.new()
	control.custom_minimum_size.x = width
	parent.add_child(control)
	var content := column(control)
	content.add_child(label(title, "PanelTitle"))
	return content


static func scrollbox(parent: Node) -> ScrollContainer:
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.follow_focus = true
	parent.add_child(scroll)
	return scroll


static func button(parent: Node, text: String, action: Callable) -> Button:
	var control := Button.new()
	control.text = text
	control.custom_minimum_size.y = 28
	control.pressed.connect(action)
	parent.add_child(control)
	return control


static func edit(parent: Node, placeholder: String) -> LineEdit:
	var control := LineEdit.new()
	control.placeholder_text = placeholder
	control.max_length = 512
	control.custom_minimum_size.y = 32
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(control)
	return control


static func option(parent: Node, title: String) -> OptionButton:
	parent.add_child(label(title, "NoteLabel"))
	var control := OptionButton.new()
	control.fit_to_longest_item = false
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	control.custom_minimum_size = Vector2(100, 28)
	parent.add_child(control)
	return control


static func add_option(control: OptionButton, text: String, data: Variant) -> void:
	control.add_item(text)
	control.set_item_metadata(control.item_count - 1, data)


static func value(control: OptionButton) -> Variant:
	return control.get_item_metadata(control.selected) if control.selected >= 0 else null


static func choose(control: OptionButton, data: Variant) -> void:
	for index in range(control.item_count):
		if control.get_item_metadata(index) == data:
			control.select(index)
			return


static func number(parent: Node, title: String, minimum: float, maximum: float, step: float, initial: float) -> SpinBox:
	var line := row(parent)
	var text := label(title, "MutedLabel")
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(text)
	var control := SpinBox.new()
	control.min_value = minimum
	control.max_value = maximum
	control.step = step
	control.value = initial
	control.custom_minimum_size = Vector2(160, 32)
	line.add_child(control)
	return control


## PERF4b (docs/perf/PERF4.md 6): add Label/Button parts to a hidden node, show it
## when done. A text-bearing Label added to a visible tree costs about 5 ms; the
## same under a hidden parent about 0.08 ms. `nodes` is one CanvasItem or an Array
## of them (the containers a rebuild clears and fills). They are shown again in
## the same call (no frame is drawn in between), also when `build` returns early.
## One that was hidden before stays hidden. A hidden control loses the keyboard
## focus it had, so name only containers whose children the rebuild replaces, and
## call `grab_focus` after. Code that asks `is_visible_in_tree` for the parts it
## adds sees false until the end.
static func build_hidden(nodes: Variant, build: Callable) -> void:
	var held: Array = []
	for item: Variant in (nodes if nodes is Array else [nodes]):
		if item is CanvasItem and is_instance_valid(item) and (item as CanvasItem).visible:
			(item as CanvasItem).visible = false
			held.append(item)
	build.call()
	for item: Variant in held:
		if is_instance_valid(item) and not (item as CanvasItem).visible:
			(item as CanvasItem).visible = true


static func clear(parent: Node) -> void:
	for child: Node in parent.get_children():
		parent.remove_child(child)
		child.queue_free()


static func lime_parameters(operation: Dictionary) -> Dictionary:
	for body: Variant in operation.values():
		if not body is Dictionary or not body.get("conditions") is Dictionary: continue
		var stage: Variant = body.conditions.get("lime_stage")
		if not stage is Dictionary: continue
		return {"lime_milk_fraction": quantity(float(stage.solids_mass_fraction) * 100.0, "Percent"),
			"lime_tanks": quantity(float(stage.tanks), "Count"),
			"lime_residence": quantity(float(stage.residence_time_s), "Second")}
	return {}

static func lime_conditions(record: Dictionary) -> Dictionary:
	var values := {}
	for index in range(record.steps.size()):
		for key: String in lime_parameters(record.steps[index].operation):
			values["step.%d.%s" % [index, key]] = lime_parameters(record.steps[index].operation)[key]
	return values

func _lime_graph_series(ids: Array[int], measurement: Dictionary) -> Dictionary:
	var points: Array = []
	var x_unit := ""
	var y_unit := ""
	for id: int in ids:
		var record := record_by_id(id)
		var inputs := lime_conditions(record)
		if not inputs.has(str(value(_x_axis))): continue
		var x: Dictionary = inputs[str(value(_x_axis))]
		for index in range(record.steps.size()):
			var readings: Array = record.steps[index].report.measurements
			for datum in range(readings.size()):
				var reading: Dictionary = readings[datum]
				if str(reading.instrument) != str(measurement.instrument): continue
				if measurement.has("vessels"):
					if not measurement.vessels.has(str(reading.vessel)): continue
				elif str(reading.vessel) != str(measurement.vessel): continue
				if not y_unit.is_empty() and y_unit != str(reading.unit):
					return {"ok": false, "error": {"message": tr("notebook_graph.draw.legend")}}
				x_unit = str(x.unit)
				y_unit = str(reading.unit)
				points.append({"record": id, "step": index, "measurement": datum, "x": x,
					"y": quantity(float(reading.value), y_unit, float(reading.standard_uncertainty), float(reading.maximum_error))})
	return {"ok": true, "series": {"x_unit": x_unit, "y_unit": y_unit, "points": points}}
