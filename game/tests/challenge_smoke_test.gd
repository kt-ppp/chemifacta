extends SceneTree
const T = preload("res://tests/text_check.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Archive = preload("res://scripts/workspace_archive.gd")
## M6 full Godot boundary: challenge, wet separation, assays, notebook and save.
const Fixture = preload("res://tests/challenge_fixture.gd")
const WORKSPACE_PATH := "user://m6-workspace-test.json"
## Merchant findings: the report shows legacy_challenge.quality_findings.*;
## the research notebook stores the original and shows saved_text.challenge.finding_*.
var FINDING_TEXT := {"bitter": str(TranslationServer.translate("legacy_challenge.quality_findings.bitter")), "hygroscopic": str(TranslationServer.translate("legacy_challenge.quality_findings.hygroscopic")), "cloudy_when_dissolved": str(TranslationServer.translate("legacy_challenge.quality_findings.cloudy_when_dissolved"))}
const NOTEBOOK_FINDING_KEYS := {"bitter": "saved_text.challenge.finding_bitter", "hygroscopic": "saved_text.challenge.finding_hygroscopic", "cloudy_when_dissolved": "saved_text.challenge.finding_cloudy"}
const PRIVATE_ASSAY_TEXT := ["components", "analyte", "calcium", "magnesium", "potassium", "sulfate", "insoluble_and_other", "依頼主成分分析", "カルシウム", "マグネシウム", "カリウム", "硫酸", "不溶・その他", "Ca ", "Mg ", "K ", "SO₄"]
var failures := 0
var checks := 0
var workspace: Node
var notebook_view: GDScript


func _initialize() -> void:
	call_deferred("_run")


func check(condition: bool, message: String) -> void:
	checks += 1
	if not condition:
		failures += 1
		printerr("FAIL: " + message)


func safe_keys(value: Variant) -> bool:
	if value is Dictionary:
		for key: Variant in value:
			if str(key) in ["inventory", "composition", "truth", "equilibrium_ph", "elements_mol", "enabled_solids", "rng_state", "submissions", "components", "analyte", "mass_fraction", "calcium", "magnesium", "potassium", "sulfate", "insoluble_and_other"]:
				return false
			if not safe_keys(value[key]):
				return false
	elif value is Array:
		for item: Variant in value:
			if not safe_keys(item):
				return false
	return true


func frames() -> void:
	for i in range(5):
		await process_frame


func new_view(scene: String) -> Control:
	var packed: PackedScene = load("res://scenes/" + scene + ".tscn")
	var view: Control = packed.instantiate()
	root.add_child(view)
	return view


func _run() -> void:
	workspace = root.get_node("NotebookWorkspace")
	notebook_view = load("res://scripts/research_notebook.gd")
	root.size = Vector2i(1280, 720)
	check(ClassDB.class_exists("ChallengeSession"), "ChallengeSession registered")
	if failures:
		quit(1)
		return
	check(not FileAccess.file_exists(workspace.SAVE_PATH), "Test starts without a workspace save")
	var title := new_view("title")
	await frames()
	_check_layout(title)
	check(title.find_child("StartChallenge", true, false) != null, "Title exposes new challenge")
	check(title.find_child("ContinueGame", true, false).disabled, "Continue disabled without a save")
	var missing_save := title.find_child("NoSaveNotice", true, false) as Label
	check(missing_save != null and missing_save.text == str(TranslationServer.translate("title.show_title.missing_save")) and missing_save.is_visible_in_tree(), "Title explains why continuation is unavailable")
	check(not title.intro, "Title has no forced request introduction")
	check(workspace.start_challenge(12345).ok, "Scientific challenge fixture starts independently of optional orders")
	_check_layout(title)
	check(workspace.intro_page == 0, "Legacy fixture initializes its recorded intro field without displaying it")
	title.queue_free()
	workspace.intro_page = 3
	var challenge := new_view("legacy_challenge")
	await frames()
	check(challenge.state.inspections.is_empty(), "Fresh challenge has no inspections")
	check(challenge.state.conditions.minimum_nacl_mass_fraction == 0.97 and challenge.state.conditions.minimum_mass_kg == 0.001, "Public conditions are configured limits")
	_check_layout(challenge)
	var before: Dictionary = workspace.challenge.get_player_state()
	check(not challenge.submit_vessel("unknown-a").ok, "Wet sample rejected")
	check(workspace.challenge.get_player_state() == before, "Invalid submission atomic")
	var flame: Dictionary = Fixture.execute(workspace.lab, {"FlameTest": {"vessel": "unknown-a"}})
	check(flame.get("ok", false), "Flame test executes")
	check(safe_keys(flame), "Flame output has no identities or truth")
	check(Fixture.execute(workspace.lab, {"EvaporateFor": {"vessel": "test-a", "seconds": 0.5, "power_w": 1}}).get("ok", false), "Timed evaporation is exposed")
	check(Fixture.execute(workspace.lab, {"Mix": {"vessel": "unknown-a"}}).ok, "Mix initial brine")
	check(Fixture.execute(workspace.lab, {"Dry": {"vessel": "unknown-a"}}).ok, "Whole sample dry")
	var failed: Dictionary = challenge.submit_vessel("unknown-a")
	check(failed.get("ok", false) and not failed.report.passed, "Whole dried brine fails client assay")
	check(failed.report.reasons.has("MeasuredNaclFractionBelowMinimum"), "Failure states measured purity deficit")
	check(not failed.report.get("quality_findings", []).is_empty(), "Whole dried brine produces merchant quality findings")
	_check_public_report(failed.report)
	_check_private_assay_text(workspace.notebook.get_state().records[0], "Failed inspection notebook")
	for finding: String in failed.report.get("quality_findings", []):
		var shown_notes := SavedText.display_lines(workspace.notebook.get_state().records[0].metadata.notes)
		check(shown_notes.contains(str(TranslationServer.translate(str(NOTEBOOK_FINDING_KEYS.get(finding, "untranslated finding"))))), "Notebook keeps merchant quality finding " + finding)
		check(T.has_all(shown_notes, "saved_text.challenge.quality_line") and T.has_all(shown_notes, "saved_text.challenge.inspection_summary"), "Notebook shows the inspection in catalog wording")
	check(workspace.notebook.get_state().records.size() == 1, "Failed assay saved in research notebook")
	check(safe_keys(challenge.state), "Client view excludes hidden composition")
	await frames()
	_check_layout(challenge)
	_check_report_display(challenge, failed.report)
	challenge.queue_free()
	check(workspace.start_challenge(12345).ok, "Start clean challenge")
	workspace.intro_page = 3
	var lab: RefCounted = workspace.lab
	var operations := new_view("lab_bench")
	await frames()
	operations.select_vessel("unknown-a")
	check(operations.perform({"Mix": {"vessel": "unknown-a"}}).ok, "Mix on actual bench")
	operations._show_operation_tab(1)
	operations._select_option(operations._heat_mode, "evaporate_amount")
	operations._sync_heat_mode()
	operations._evap_water.value = 905
	operations.find_child("SetHeaterButton", true, false).pressed.emit()
	check(operations.last_result.ok, "Panel amount evaporation executes")
	operations._show_operation_tab(0)
	operations._select_option(operations._paper, "gypsum-paper")
	operations._select_option(operations._filtrate, "filtrate")
	operations._select_option(operations._filter_mode, "ideal")
	operations.find_child("FilterButton", true, false).pressed.emit()
	check(operations.last_result.ok, "Panel selects first paper and filtrate")
	operations.select_vessel("filtrate")
	operations._show_operation_tab(1)
	operations._evap_water.value = 20
	operations.find_child("SetHeaterButton", true, false).pressed.emit()
	check(operations.last_result.ok, "Panel controls second evaporation")
	operations._show_operation_tab(0)
	operations._select_option(operations._paper, "paper")
	operations._select_option(operations._filtrate, "beaker")
	operations._select_option(operations._filter_mode, "wet")
	operations.find_child("FilterButton", true, false).pressed.emit()
	check(operations.last_result.ok, "Panel wet filtration uses selected receiver and paper")
	var unwashed: RefCounted = ClassDB.instantiate("LabSession")
	check(unwashed.replay_record_json(lab.export_record_json().json).ok, "Wet cake replay")
	check(Fixture.execute(unwashed, {"Dry": {"vessel": "paper"}}).ok, "Dry unwashed cake")
	var unwashed_client: RefCounted = ClassDB.instantiate("ChallengeSession")
	unwashed_client.start(12345)
	check(not unwashed_client.submit(unwashed, "paper").report.passed, "Retained mother liquor affects assay")
	operations._select_option(operations._wash_source, "saturated-brine")
	operations._select_option(operations._wash_waste, "waste")
	operations._wash_amount.value = 4
	operations.find_child("WashCrystalsButton", true, false).pressed.emit()
	check(operations.last_result.ok and operations.player_state.log[-1].operation.WashCrystals.wash_water_kg == 0.004, "Panel wash converts mL into solvent kg")
	operations.select_vessel("paper")
	operations._show_operation_tab(1)
	operations._select_option(operations._heat_mode, "dry")
	operations._sync_heat_mode()
	operations.find_child("SetHeaterButton", true, false).pressed.emit()
	check(operations.last_result.ok, "Panel dries retained cake")
	operations.queue_free()
	await frames()
	challenge = new_view("legacy_challenge")
	await frames()
	challenge._vessel.select(0)
	for index in range(challenge._vessel.item_count):
		if challenge._vessel.get_item_metadata(index) == "paper":
			challenge._vessel.select(index)
	challenge.find_child("SubmitChallenge", true, false).pressed.emit()
	var passed: Dictionary = {"ok": challenge.state.completed, "report": challenge.state.inspections[-1]}
	check(passed.get("ok", false) and passed.report.passed, "Fractionated filtered washed dried salt passes")
	check(passed.report.nacl_mass_fraction.value >= 0.97 and passed.report.mass_kg.value >= 0.001, "Acceptance uses client measurements")
	_check_public_report(passed.report)
	_check_private_assay_text(workspace.notebook.get_state().records[0], "Passed inspection notebook")
	check(workspace.notebook.get_state().records.size() == 2 and workspace.notebook.get_state().templates.size() == 1, "Assay and successful procedure kept in notebook")
	check(challenge.state.completed, "Completion shown")
	for step: Dictionary in workspace.notebook.get_state().records[-1].steps:
		check(not notebook_view.operation_text(step.operation).contains(T.phrase("research_notebook.operation_text.text_26")), "M6 procedure operations readable in notebook")
	check(notebook_view.observation_text({"FlameColor": {"color": "Yellow"}}).contains(str(TranslationServer.translate("research_notebook.color_name.yellow"))), "Notebook keeps flame color observation")
	check(notebook_view.instrument_name("client-inspection-mass") == str(TranslationServer.translate("research_notebook.instrument_name.client_inspection_mass")), "External inspection instrument has player label")
	check(challenge._vessel.get_item_metadata(challenge._vessel.selected) == "paper", "Submitted vessel remains selected after refresh")
	await frames()
	_check_layout(challenge)
	_check_report_display(challenge, passed.report)
	# Render all public findings without any component-assay field.
	var all_findings: Dictionary = passed.report.duplicate(true)
	all_findings.attempt = 999
	all_findings.quality_findings = FINDING_TEXT.keys()
	challenge._render_report(all_findings)
	await frames()
	_check_report_display(challenge, all_findings)
	challenge.refresh()
	await frames()
	var duplicate: Dictionary = challenge.submit_vessel("paper")
	check(duplicate.get("ok", false) and duplicate.report.reward.credited_funds == 0, "Repeat submission does not duplicate reward")
	# Relevant public claim can be attached; no text-to-truth grading occurs.
	check(workspace.notebook.add_claim(1, "この条件の工程で提出物が基準を満たした").ok, "Add public claim")
	check(workspace.challenge.submit_with_notebook(lab, "paper", workspace.notebook, {"claim_id": 1}).ok, "Notebook submission adapter exposed")
	var saved_lab: String = lab.export_record_json().json
	var saved_note: String = workspace.notebook.export_json().json
	var saved_quest: Dictionary = workspace.challenge.get_player_state()
	workspace.hints_closed = true
	check(workspace.save_workspace(WORKSPACE_PATH).ok, "Combined save")
	var saved_file := FileAccess.get_file_as_string(WORKSPACE_PATH)
	var saved_payload: Dictionary = Archive.decode(saved_file).payload
	check(safe_keys(JSON.parse_string(saved_payload.challenge_json)), "Challenge replay file exposes no hidden inventories")
	_check_private_assay_text(JSON.parse_string(saved_payload.challenge_json), "Challenge replay archive")
	workspace.start_free()
	check(workspace.load_workspace(WORKSPACE_PATH).ok, "Combined restore")
	check(workspace.lab.export_record_json().json == saved_lab and workspace.notebook.export_json().json == saved_note and workspace.challenge.get_player_state() == saved_quest and workspace.hints_closed and workspace.intro_page == 3, "All three sessions and hints restored exactly")
	var lab_before: RefCounted = workspace.lab
	var challenge_before: RefCounted = workspace.challenge
	saved_payload.challenge_json = "{}"
	var file := FileAccess.open(WORKSPACE_PATH, FileAccess.WRITE)
	file.store_string(JSON.stringify(saved_payload))
	file.close()
	check(not workspace.load_workspace(WORKSPACE_PATH).ok and workspace.lab == lab_before and workspace.challenge == challenge_before, "Corrupt challenge restore preserves complete live workspace")
	file = FileAccess.open(WORKSPACE_PATH, FileAccess.WRITE)
	file.store_string(saved_file)
	file.close()
	challenge.queue_free()
	await frames()
	var bench := new_view("lab_bench")
	await frames()
	bench.select_vessel("unknown-a")
	bench._show_operation_tab(2)
	var observed: Dictionary = bench.perform({"FlameTest": {"vessel": "unknown-a"}})
	check(observed.get("ok", false), "Bench flame observation")
	check(bench._observation_text({"vessel": "unknown-a", "kind": {"FlameColor": {"color": "Yellow"}}}).contains(str(TranslationServer.translate("lab_bench.color_names.yellow"))), "Flame uses color words")
	check(T.has_all(bench._observation_text({"vessel": "unknown-a", "kind": "FlameMasked"}), "lab_bench.observation_text.text_11"), "Masking does not reveal hidden species")
	check(T.has_all(bench._notice_text("RetainedMotherLiquorApproximation"), "lab_bench.notice_text.retained_mother_liquor_approximation"), "Wet filter warning localized")
	await frames()
	await _check_measurement_layout(bench)
	# Let the automatic end scroll settle before expanding a tall first entry.
	bench._toggle_log_entry(0)
	await frames()
	_check_log_heading(bench, 0)
	_check_layout(bench)
	bench._show_operation_tab(1)
	bench._select_option(bench._heat_mode, "evaporate")
	bench._sync_heat_mode()
	check(T.has_all(bench._heat_note.text, "lab_bench.sync_heat_mode.evaporate") and not bench._bath_actions.visible and not bench._stop_heat.visible, "Timed evaporation explains model and avoids heater-only controls")
	await frames()
	_check_layout(bench)
	bench.queue_free()
	await frames()
	check(workspace.save_workspace().ok, "Save in title continuation slot (isolated XDG)")
	workspace.start_free()
	check(change_scene_to_file("res://scenes/title.tscn") == OK, "Open actual title scene")
	await frames()
	check(not current_scene.find_child("ContinueGame", true, false).disabled, "Continue enabled for saved bundle")
	check(current_scene.find_child("NoSaveNotice", true, false) == null, "Saved title does not claim save is missing")
	current_scene.find_child("ContinueGame", true, false).pressed.emit()
	await frames()
	check(current_scene.scene_file_path == "res://scenes/region.tscn" and workspace.challenge.get_player_state() == saved_quest, "Continue button restores challenge and navigates")
	_check_layout(current_scene)
	DirAccess.remove_absolute(ProjectSettings.globalize_path(workspace.SAVE_PATH))
	DirAccess.remove_absolute(ProjectSettings.globalize_path(WORKSPACE_PATH))
	if failures == 0:
		print("M6-UI PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


func _check_private_assay_text(value: Variant, context: String) -> void:
	var text := JSON.stringify(value)
	for token: String in PRIVATE_ASSAY_TEXT:
		check(not text.contains(token), context + " excludes " + token)


func _check_public_report(report: Dictionary) -> void:
	check(safe_keys(report), "Public inspection excludes internal component measurements")
	check(report.get("quality_findings") is Array, "Quality findings use a public string array")
	for finding: Variant in report.get("quality_findings", []):
		check(finding is String and FINDING_TEXT.has(finding), "Quality finding is a supported snake_case observation")
	_check_private_assay_text(report, "Public inspection")


func _control_text(node: Node) -> String:
	var text := ""
	if node is Label or node is Button:
		text = node.text + "\n" + node.tooltip_text
	for child: Node in node.get_children():
		text += "\n" + _control_text(child)
	return text


func _check_report_display(challenge: Control, report: Dictionary) -> void:
	var card := challenge.find_child("InspectionReport%d" % int(report.attempt), true, false)
	check(card != null, "Client report card exists")
	if card == null:
		return
	var text := _control_text(card)
	check(text.contains(str(TranslationServer.translate("legacy_challenge.render_report.label"))) and T.has_all(text, "legacy_challenge.render_report.label_5") and T.has_all(text, "legacy_challenge.render_report.mass"), "Client report shows quality, uncertainty and submitted quantity")
	check(text.contains((str(TranslationServer.translate("legacy_challenge.render_report.purity")) % "NaCl").strip_edges()), "Client purity explicitly states its dry-submission basis")
	_check_private_assay_text(text, "Client report labels and tooltips")
	for finding: String in report.get("quality_findings", []):
		check(text.contains(str(FINDING_TEXT.get(finding, "untranslated finding"))), "Merchant finding localized: " + finding)
	if report.get("quality_findings", []).is_empty():
		check(T.has_all(text, "legacy_challenge.render_report.label_2"), "Empty findings have readable merchant response")
	_check_vertical_children(card)


func _check_vertical_children(container: Control) -> void:
	var previous: Control
	for child: Node in container.get_children():
		if child is Control and child.is_visible_in_tree():
			if previous != null:
				check(previous.get_global_rect().end.y <= child.get_global_rect().position.y + 1, "Report rows do not overlap")
			previous = child


func _check_measurement_layout(bench: Control) -> void:
	var note := bench.find_child("IndicatorProbeNote", true, false) as Label
	var measure := bench.find_child("MeasureButton", true, false) as Button
	var page: Control = bench._operation_pages[2]
	check(note != null and page.get_global_rect().encloses(note.get_global_rect()), "Indicator explanation is fully visible on measurement tab")
	check(note.get_global_rect().position.y >= page.get_child(0).get_global_rect().end.y, "Indicator explanation stays below scrollable fields")
	check(note.get_global_rect().end.y <= measure.get_global_rect().position.y, "Indicator explanation does not overlap measure button")
	check(note.size.y >= note.get_minimum_size().y, "Indicator explanation keeps its full line height")
	for history_open: bool in [true, false]:
		bench._history_scroll.visible = history_open
		await frames()
		check(page.get_global_rect().encloses(note.get_global_rect()) and note.get_global_rect().end.y <= measure.get_global_rect().position.y, "Indicator explanation remains readable with history toggled")


func _check_log_heading(bench: Control, index: int) -> void:
	var heading := bench.find_child("LogEntry%d" % index, true, false) as Button
	check(heading != null and bench._log_scroll.get_global_rect().encloses(heading.get_global_rect()), "Expanded notebook heading is fully inside its scroll viewport")
	check(heading.size.y >= heading.get_minimum_size().y, "Expanded notebook heading keeps its font and padding height")


func _check_layout(node: Node) -> void:
	if node is Control and node.is_visible_in_tree():
		var clipped := false
		var parent := node.get_parent()
		while parent != null:
			if parent is ScrollContainer:
				clipped = true
			parent = parent.get_parent()
		if not clipped:
			var rect: Rect2 = node.get_global_rect()
			check(rect.position.x >= -1 and rect.position.y >= -1 and rect.end.x <= 1281 and rect.end.y <= 721, "1280x720 M6 bounds " + str(node.get_path()))
	for child: Node in node.get_children():
		_check_layout(child)
