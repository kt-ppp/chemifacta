extends Control
## Client request and measured assay history, using only ChallengeView.
const View = preload("res://scripts/research_notebook.gd")
const SavedText = preload("res://scripts/saved_text.gd")
static var QUALITY_FINDINGS: Dictionary:
	get:
		return {
			"bitter": str(TranslationServer.translate("legacy_challenge.quality_findings.bitter")),
			"hygroscopic": str(TranslationServer.translate("legacy_challenge.quality_findings.hygroscopic")),
			"cloudy_when_dissolved": str(TranslationServer.translate("legacy_challenge.quality_findings.cloudy_when_dissolved")),
		}
var state: Dictionary = {}
var status_label: Label
var _request: VBoxContainer
var _history: VBoxContainer
var _submission: VBoxContainer
var _vessel: OptionButton
var _claim: OptionButton
var _hint: Control


func _ready() -> void:
	# PERF4b: the parts are added while the screen is hidden (docs/perf/PERF4.md 6).
	View.build_hidden(self, _build_screen)


func _build_screen() -> void:
	NotebookWorkspace.ensure_sessions()
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for side in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, 12)
	add_child(margin)
	View.add_sandbox_bar(self, "orders", margin)
	var shell := View.column(margin)
	var header := View.row(shell)
	View.screen_title(header, tr("legacy_challenge.ready.label"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, tr("legacy_challenge.ready.button"), func(): get_tree().change_scene_to_file("res://scenes/formula_lab.tscn"))
	View.button(header, tr("legacy_challenge.ready.button_2"), save_game)
	status_label = View.label(tr("legacy_challenge.ready.status_label"), "MutedLabel")
	status_label.custom_minimum_size.y = 28
	shell.add_child(status_label)
	var body := View.row(shell)
	body.add_theme_constant_override("separation", 16)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_request = View.column(View.scrollbox(View.panel(body, tr("legacy_challenge.ready.request"), 320)))
	_submission = View.column(View.scrollbox(View.panel(body, tr("legacy_challenge.ready.submission"), 280)))
	var results := View.panel(body, tr("legacy_challenge.ready.results"))
	results.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_history = View.column(View.scrollbox(results))
	refresh()


func refresh() -> void:
	var previous_vessel := str(View.value(_vessel)) if is_instance_valid(_vessel) else ""
	var previous_claim: int = int(View.value(_claim)) if is_instance_valid(_claim) else 0
	for rows in [_request, _submission, _history]:
		for child in rows.get_children():
			rows.remove_child(child)
			child.queue_free()
	if NotebookWorkspace.challenge == null:
		_request.add_child(View.label(tr("legacy_challenge.refresh.label"), "MutedLabel", true))
		View.button(_request, tr("legacy_challenge.refresh.button"), func(): get_tree().change_scene_to_file("res://scenes/title.tscn"))
		return
	state = NotebookWorkspace.challenge.get_player_state()
	if not state.get("ok", false):
		_result(state)
		return
	state = state.get("state", state)
	_request.add_child(View.label(SavedText.order(state.title), "PanelTitle"))
	_request.add_child(View.label(tr("legacy_challenge.refresh.label_2") + SavedText.order(state.client), "MutedLabel", true))
	_request.add_child(View.label(str(state.request), "", true))
	_request.add_child(HSeparator.new())
	_request.add_child(View.label(tr("legacy_challenge.refresh.label_3"), "SectionTitle"))
	_request.add_child(View.label(tr("legacy_challenge.refresh.label_4") % [float(state.conditions.minimum_nacl_mass_fraction) * 100, float(state.conditions.minimum_mass_kg) * 1000], "MonoLabel", true))
	_request.add_child(View.label(tr("legacy_challenge.refresh.label_5"), "MutedLabel", true))
	_request.add_child(View.label(tr("legacy_challenge.refresh.label_6") + SavedText.display(state.provisional_note), "WarningLabel", true))
	_vessel = View.option(_submission, tr("legacy_challenge.refresh.option"))
	_vessel.name = "SubmissionVessel"
	var lab_state: Dictionary = NotebookWorkspace.lab.get_player_state()
	for vessel: Dictionary in lab_state.get("state", lab_state).get("vessels", []):
		if str(vessel.role) != "reagent" or str(vessel.id) == "unknown-a":
			View.add_option(_vessel, str(vessel.label), str(vessel.id))
	View.choose(_vessel, previous_vessel)
	_claim = View.option(_submission, tr("legacy_challenge.refresh.option_2"))
	View.add_option(_claim, tr("legacy_challenge.refresh.option_3"), 0)
	for claim: Dictionary in NotebookWorkspace.notebook.get_state().get("claims", []):
		View.add_option(_claim, str(claim.statement), int(claim.id))
	View.choose(_claim, previous_claim)
	var submit := View.button(_submission, tr("legacy_challenge.refresh.button_2"), submit_selected)
	submit.name = "SubmitChallenge"
	submit.theme_type_variation = "AccentButton"
	_submission.add_child(View.label(tr("legacy_challenge.refresh.label_7"), "NoteLabel", true))
	_submission.add_child(View.label(tr("legacy_challenge.refresh.label_8"), "MutedLabel", true))
	_submission.add_child(HSeparator.new())
	_submission.add_child(View.label(tr("legacy_challenge.refresh.label_9") if state.completed else tr("legacy_challenge.refresh.label_10"), "SuccessLabel" if state.completed else "MutedLabel"))
	_submission.add_child(View.label(tr("legacy_challenge.refresh.label_11") % preload("res://scripts/sandbox_bar.gd").grouped(str(int(state.total_funds))), "MonoLabel"))
	_submission.add_child(View.label(tr("legacy_challenge.refresh.label_12"), "NoteLabel", true))
	if state.inspections.is_empty():
		_history.add_child(View.label(tr("legacy_challenge.refresh.label_13"), "SectionTitle"))
		_history.add_child(View.label(tr("legacy_challenge.refresh.label_14"), "MutedLabel", true))
	var reports: Array = state.inspections.duplicate()
	reports.reverse()
	for report: Dictionary in reports:
		_render_report(report)
	if not NotebookWorkspace.hints_closed:
		_hint = View.panel(_request, tr("legacy_challenge.refresh.hint"))
		_hint.add_child(View.label(tr("legacy_challenge.refresh.label_15"), "MutedLabel", true))
		View.button(_hint, tr("legacy_challenge.refresh.button_3"), func():
			NotebookWorkspace.hints_closed = true
			_hint.get_parent().hide())


func _render_report(report: Dictionary) -> void:
	var is_order := state.has("component")
	var component := str(state.get("component", "NaCl"))
	var purity_reading: Dictionary = report.get("mass_fraction", report.get("component_mass_fraction", report.get("nacl_mass_fraction", {})))
	var mass_reading: Dictionary = report.get("mass_kg", {})
	var minimum_purity := float(state.get("minimum_purity", state.get("conditions", {}).get("minimum_nacl_mass_fraction", 0)))
	var minimum_mass := float(state.get("minimum_mass_kg", state.get("conditions", {}).get("minimum_mass_kg", 0)))
	var mass_factor := 1.0 if is_order and minimum_mass >= 1.0 else 1000.0
	var mass_unit := "kg" if mass_factor == 1.0 else "g"
	var box := View.panel(_history, "#%03d  %s" % [int(report.attempt), tr("legacy_challenge.render_report.box") if report.passed else tr("legacy_challenge.render_report.box_2")])
	box.name = "InspectionReport%d" % int(report.attempt)
	box.get_child(0).theme_type_variation = "SuccessLabel" if report.passed else "DangerLabel"
	var purity := View.label(tr("legacy_challenge.render_report.purity") % component + _reading(purity_reading, 100, tr("legacy_challenge.render_report.purity_2"), 2), "MonoLabel", true)
	purity.tooltip_text = _reading_details(purity_reading, 100, tr("legacy_challenge.render_report.purity_2"))
	box.add_child(purity)
	var mass := View.label(tr("legacy_challenge.render_report.mass") + _reading(mass_reading, mass_factor, mass_unit, 3), "MonoLabel", true)
	mass.tooltip_text = _reading_details(mass_reading, mass_factor, mass_unit)
	box.add_child(mass)
	box.add_child(View.label(tr("legacy_challenge.render_report.label"), "SectionTitle"))
	var findings: Array = report.get("quality_findings", [])
	if findings.is_empty():
		box.add_child(View.label(tr("legacy_challenge.render_report.label_2"), "MutedLabel", true))
	for finding: String in findings:
		box.add_child(View.label(tr("legacy_challenge.render_report.finding_item") % str(QUALITY_FINDINGS.get(finding, tr("legacy_challenge.render_report.label_3"))), "MutedLabel", true))
	if not report.passed:
		for reason: String in report.reasons:
			var text := tr("legacy_challenge.render_report.text") % [float(mass_reading.get("value", 0)) * mass_factor, mass_unit, minimum_mass * mass_factor, mass_unit] if reason == "MeasuredMassBelowMinimum" else tr("legacy_challenge.render_report.text_2") % [component, float(purity_reading.get("value", 0)) * 100, minimum_purity * 100]
			box.add_child(View.label("× " + text, "DangerLabel", true))
	elif not is_order:
		box.add_child(View.label(tr("legacy_challenge.render_report.label_4"), "MutedLabel", true))
	box.add_child(View.label(tr("legacy_challenge.render_report.label_5"), "NoteLabel", true))


func _reading(value: Dictionary, factor: float, unit: String, decimals: int) -> String:
	var pattern := "%." + str(decimals) + "f ± %." + str(decimals) + "f %s"
	return pattern % [float(value.value) * factor, float(value.standard_uncertainty) * factor, unit]


func _reading_details(value: Dictionary, factor: float, unit: String) -> String:
	return tr("legacy_challenge.reading_details.text") % [float(value.resolution) * factor, unit, float(value.standard_uncertainty) * factor, unit, float(value.maximum_error) * factor, unit]


func submit_selected() -> Dictionary:
	if NotebookWorkspace.challenge == null or _vessel.item_count == 0:
		return NotebookWorkspace.failure(tr("legacy_challenge.submit_selected.error"))
	return submit_vessel(str(View.value(_vessel)), int(View.value(_claim)))


func submit_vessel(vessel: String, claim_id: int = 0) -> Dictionary:
	var workspace := NotebookWorkspace
	var response: Dictionary
	if claim_id > 0:
		response = workspace.challenge.submit_with_notebook(workspace.lab, vessel, workspace.notebook, {"claim_id": claim_id})
	else:
		response = workspace.challenge.submit(workspace.lab, vessel)
	if not response.get("ok", false):
		_result(response)
		return response
	var report: Dictionary = response.report
	var id: int = workspace.next_id(workspace.notebook.get_state().records)
	var metadata := {"id": id, "date": {"day": workspace.day, "second_of_day": 0}, "purpose": SavedText.challenge_inspection_purpose(int(report.attempt)), "method": SavedText.CHALLENGE_INSPECTION_METHOD, "aliquot": vessel, "conditions": {}, "notes": SavedText.CHALLENGE_INSPECTION_NOTES, "sample_id": null, "template_id": null}
	var recorded: Dictionary = workspace.notebook.insert_challenge_record(workspace.challenge, int(report.attempt), metadata)
	if not recorded.get("ok", false):
		_result(recorded)
		return recorded
	workspace.record_links[str(id)] = {"sample_id": 0, "template_id": 0}
	if report.passed:
		var next: int = workspace.next_id(workspace.notebook.get_state().records)
		metadata.id = next
		metadata.purpose = SavedText.challenge_procedure_purpose(int(report.attempt))
		metadata.method = SavedText.CHALLENGE_PROCEDURE_METHOD
		metadata.notes = SavedText.CHALLENGE_PROCEDURE_NOTES
		var saved: Dictionary = workspace.record_current(metadata)
		if saved.get("ok", false):
			var template: int = workspace.next_id(workspace.notebook.get_state().templates)
			saved = workspace.notebook.save_template(template, next, SavedText.challenge_procedure_title(int(report.attempt)))
		if not saved.get("ok", false):
			_result(saved)
			return saved
	refresh()
	View.choose(_vessel, vessel)
	View.choose(_claim, claim_id)
	status_label.text = tr("legacy_challenge.submit_vessel.status_label_text") + (tr("legacy_challenge.submit_vessel.text") if report.passed else tr("legacy_challenge.submit_vessel.text_2"))
	status_label.theme_type_variation = "SuccessLabel" if report.passed else "WarningLabel"
	return response


func save_game() -> void:
	_result(NotebookWorkspace.save_workspace(), tr("legacy_challenge.save_game.text"))


func _result(response: Dictionary, success: String = "") -> void:
	status_label.text = success if response.get("ok", false) else str(response.get("error", {}).get("message", tr("legacy_challenge.result.text")))
	status_label.theme_type_variation = "MutedLabel" if response.get("ok", false) else "DangerLabel"
