extends SceneTree
## M6 full Godot boundary: challenge, wet separation, assays, notebook and save.
const Fixture = preload("res://tests/challenge_fixture.gd")
const WORKSPACE_PATH := "user://m6-workspace-test.json"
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
			if str(key) in ["inventory", "composition", "truth", "equilibrium_ph", "elements_mol", "enabled_solids", "rng_state", "submissions"]:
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
	var title := new_view("title")
	await frames()
	_check_layout(title)
	check(title.find_child("StartChallenge", true, false) != null, "Title exposes new challenge")
	title.start_new()
	await frames()
	check(title.intro and workspace.intro_page == 0 and workspace.is_challenge(), "New game enters request scene")
	_check_layout(title)
	title.advance_intro()
	await frames()
	check(workspace.intro_page == 1, "Request has multiple pages")
	title.queue_free()
	workspace.intro_page = 3
	var challenge := new_view("challenge")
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
	check(workspace.notebook.get_state().records.size() == 1, "Failed assay saved in research notebook")
	check(safe_keys(challenge.state), "Client view excludes hidden composition")
	await frames()
	_check_layout(challenge)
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
	challenge = new_view("challenge")
	await frames()
	challenge._vessel.select(0)
	for index in range(challenge._vessel.item_count):
		if challenge._vessel.get_item_metadata(index) == "paper":
			challenge._vessel.select(index)
	challenge.find_child("SubmitChallenge", true, false).pressed.emit()
	var passed: Dictionary = {"ok": challenge.state.completed, "report": challenge.state.inspections[-1]}
	check(passed.get("ok", false) and passed.report.passed, "Fractionated filtered washed dried salt passes")
	check(passed.report.nacl_mass_fraction.value >= 0.97 and passed.report.mass_kg.value >= 0.001, "Acceptance uses client measurements")
	check(workspace.notebook.get_state().records.size() == 2 and workspace.notebook.get_state().templates.size() == 1, "Assay and successful procedure kept in notebook")
	check(challenge.state.completed, "Completion shown")
	for step: Dictionary in workspace.notebook.get_state().records[-1].steps:
		check(not notebook_view.operation_text(step.operation).contains("未対応"), "M6 procedure operations readable in notebook")
	check(notebook_view.observation_text({"FlameColor": {"color": "Yellow"}}).contains("黄色"), "Notebook keeps flame color observation")
	check(notebook_view.instrument_name("client-inspection-mass") == "依頼主の天秤", "External inspection instrument has player label")
	check(challenge._vessel.get_item_metadata(challenge._vessel.selected) == "paper", "Submitted vessel remains selected after refresh")
	await frames()
	_check_layout(challenge)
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
	var saved_payload: Dictionary = JSON.parse_string(saved_file)
	check(safe_keys(JSON.parse_string(saved_payload.challenge_json)), "Challenge replay file exposes no hidden inventories")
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
	check(bench._observation_text({"vessel": "unknown-a", "kind": {"FlameColor": {"color": "Yellow"}}}).contains("黄色"), "Flame uses color words")
	check(bench._observation_text({"vessel": "unknown-a", "kind": "FlameMasked"}).contains("判定できません"), "Masking does not reveal hidden species")
	check(bench._notice_text("RetainedMotherLiquorApproximation").contains("近似"), "Wet filter warning localized")
	bench._show_operation_tab(1)
	bench._select_option(bench._heat_mode, "evaporate")
	bench._sync_heat_mode()
	check(bench._heat_note.text.contains("全容器") and not bench._bath_actions.visible and not bench._stop_heat.visible, "Timed evaporation explains model and avoids heater-only controls")
	await frames()
	_check_layout(bench)
	bench.queue_free()
	await frames()
	check(workspace.save_workspace().ok, "Save in title continuation slot (isolated XDG)")
	workspace.start_free()
	check(change_scene_to_file("res://scenes/title.tscn") == OK, "Open actual title scene")
	await frames()
	check(not current_scene.find_child("ContinueGame", true, false).disabled, "Continue enabled for saved bundle")
	current_scene.find_child("ContinueGame", true, false).pressed.emit()
	await frames()
	check(current_scene.scene_file_path == "res://scenes/challenge.tscn" and workspace.challenge.get_player_state() == saved_quest, "Continue button restores challenge and navigates")
	_check_layout(current_scene)
	DirAccess.remove_absolute(ProjectSettings.globalize_path(workspace.SAVE_PATH))
	DirAccess.remove_absolute(ProjectSettings.globalize_path(WORKSPACE_PATH))
	if failures == 0:
		print("M6-UI PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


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
