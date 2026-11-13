extends SceneTree
## NAME1: real title/ledger interactions and native/session persistence.
const SAVE := "user://name1-test.json"
var checks := 0
var failures := 0
var sandbox: Node
var capture_dir := ""

func _initialize() -> void:
	call_deferred("run")

func check(condition: bool, message: String) -> void:
	checks += 1
	if not condition:
		failures += 1
		printerr("FAIL: NAME1 " + message)

func frames() -> void:
	for _index in range(6): await process_frame

func find(node_name: String) -> Node:
	return current_scene.find_child(node_name, true, false)

func click(node_name: String) -> void:
	var button := find(node_name) as Button
	check(button != null and button.is_visible_in_tree(), "visible action " + node_name)
	if button != null: button.pressed.emit()
	await frames()

func visible_text(node: Node) -> void:
	if node is Control and node.is_visible_in_tree():
		if node is Label or node is Button or node is LineEdit:
			var text: String = node.text
			for forbidden in ["TODO", "institution.name.", "institution_name", "sandbox", "invalid institution name"]:
				check(not text.contains(forbidden), "no internal wording " + str(node.get_path()))
		var in_scroll := false
		var parent := node.get_parent()
		while parent != null:
			if parent is ScrollContainer: in_scroll = true
			parent = parent.get_parent()
		if not in_scroll:
			var rect: Rect2 = node.get_global_rect()
			check(rect.position.x >= -1 and rect.position.y >= -1 and rect.end.x <= root.size.x + 1 and rect.end.y <= root.size.y + 1, "viewport bounds " + str(node.get_path()))
	for child in node.get_children(): visible_text(child)

func capture(file_name: String) -> void:
	visible_text(current_scene)
	if capture_dir.is_empty(): return
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join(file_name + ".png")) == OK, "capture " + file_name)

func run() -> void:
	root.size = Vector2i(1280, 720)
	var arguments := OS.get_cmdline_user_args()
	if not arguments.is_empty(): capture_dir = arguments[0]
	sandbox = root.get_node("SandboxWorkspace")
	var reference: RefCounted = ClassDB.instantiate("EconomySession")
	check(reference.start(123).ok, "native reference")
	var default_name: String = reference.get_state().institution_name
	check(default_name == str(TranslationServer.translate("institution.name.default")), "backend default agrees with catalog")
	var original: String = reference.export_json().json
	check(not JSON.parse_string(original).has("institution_name"), "default omitted from session save")
	check(reference.restore_json(original).ok and reference.get_state().institution_name == default_name, "old session without name reads default")
	check(reference.export_json().json == original, "default old save keeps exact bytes")
	for invalid in ["", " 　", "x".repeat(21), "x\ny", "x\ry", "x\ty", "x" + String.chr(1) + "y", "x" + String.chr(127) + "y", "x" + String.chr(133) + "y", "x" + String.chr(8232) + "y"]:
		check(not reference.set_institution_name(invalid).ok, "native rejects invalid input")
		check(reference.export_json().json == original, "invalid name leaves save bytes unchanged")
	check(reference.set_institution_name("x".repeat(20)).ok, "20 character limit accepted")
	check(reference.set_institution_name(default_name).ok and reference.export_json().json == original, "reset default restores original bytes")
	check(change_scene_to_file("res://scenes/title.tscn") == OK, "title")
	await frames()
	var before: String = sandbox.session.export_json().json
	await click("StartChallenge")
	check(current_scene.scene_file_path.ends_with("title.tscn"), "new game waits for a name")
	check(find("InstitutionNameInput").text == default_name, "default input")
	check(find("InstitutionNameInput").has_focus() and find("InstitutionNameInput").get_selected_text() == default_name, "focused and all selected")
	await capture("name1-new-game")
	await click("CancelInstitutionName")
	check(find("StartChallenge") != null and sandbox.session.export_json().json == before, "back preserves session")
	await click("StartChallenge")
	for invalid in ["", " 　", "x".repeat(21)]:
		find("InstitutionNameInput").text = invalid
		await click("ConfirmInstitutionName")
		check(find("InstitutionNameError").visible and find("InstitutionNameError").text == str(TranslationServer.translate("RUST_ECONOMY_ERROR_INSTITUTION_NAME")), "title validation message")
		check(sandbox.session.export_json().json == before and not sandbox.active, "invalid title name never starts or mutates")
	find("InstitutionNameInput").text = "  " + default_name + "  "
	# Exercise an actual Enter key event with the LineEdit focused.
	find("InstitutionNameInput").grab_focus()
	var enter := InputEventKey.new()
	enter.keycode = KEY_ENTER
	enter.pressed = true
	Input.parse_input_event(enter)
	await frames()
	check(current_scene.scene_file_path.ends_with("region.tscn") and sandbox.active, "Enter starts named sandbox")
	check(sandbox.state().institution_name == default_name, "trimmed start name")
	check(change_scene_to_file("res://scenes/ledger.tscn") == OK, "ledger")
	await frames()
	check(find("InstitutionName").text == default_name, "ledger names the institution")
	await capture("name1-ledger")
	await click("EditInstitutionName")
	check(find("InstitutionNameInput").get_selected_text() == default_name, "rename selected")
	await capture("name1-ledger-edit")
	find("InstitutionNameInput").text = "Cancelled"
	await click("CancelInstitutionName")
	check(find("InstitutionName").text == default_name and sandbox.state().institution_name == default_name, "cancel preserves name")
	await click("EditInstitutionName")
	before = sandbox.session.export_json().json
	for invalid in ["", "x".repeat(21)]:
		find("InstitutionNameInput").text = invalid
		await click("ConfirmInstitutionName")
		check(find("InstitutionNameError").visible and sandbox.session.export_json().json == before, "ledger rejects name unchanged")
	var renamed := default_name + " 2"
	find("InstitutionNameInput").text = "　" + renamed + "  "
	find("InstitutionNameInput").text_submitted.emit(find("InstitutionNameInput").text)
	await frames()
	check(find("InstitutionName").text == renamed and sandbox.state().institution_name == renamed, "rename trims and commits on Enter")
	check(find("InstitutionNameNotice").visible and find("InstitutionNameNotice").text == str(TranslationServer.translate("institution.name.changed")) % renamed, "existing note style notification")
	var named: Dictionary = JSON.parse_string(sandbox.session.export_json().json)
	var unchanged: Dictionary = JSON.parse_string(before)
	named.erase("institution_name")
	check(named == unchanged, "rename changes no calculation state")
	check(root.get_node("NotebookWorkspace").save_workspace(SAVE).ok, "save named workspace")
	check(sandbox.set_institution_name(default_name).ok, "change live name before load")
	check(root.get_node("NotebookWorkspace").load_workspace(SAVE).ok, "load named workspace")
	await frames()
	check(find("InstitutionName").text == renamed and sandbox.state().institution_name == renamed, "workspace restores name into ledger")
	check(sandbox.advance_days(1).ok and sandbox.state().institution_name == renamed, "daily simulation preserves metadata")
	check(change_scene_to_file("res://scenes/title.tscn") == OK, "title for restart")
	await frames()
	await click("StartChallenge")
	find("InstitutionNameInput").text = renamed
	await click("ConfirmInstitutionName")
	check(sandbox.state().institution_name == renamed, "button starts with custom name")
	check(change_scene_to_file("res://scenes/ledger.tscn") == OK, "ledger at larger viewport")
	await frames()
	# Godot normally translates Label text automatically. A valid player name
	# that equals a catalog key must still render the exact input, not its value.
	var literal_name := "ledger.ready.label"
	check(sandbox.set_institution_name(literal_name).ok, "catalog key is a valid literal name")
	await frames()
	check(find("InstitutionName").get_total_character_count() == literal_name.length(), "player name renders literally without automatic translation")
	check(sandbox.set_institution_name(renamed).ok, "restore ordinary name")
	root.size = Vector2i(1600, 900)
	await frames()
	visible_text(current_scene)
	await click("EditInstitutionName")
	visible_text(current_scene)
	print("NAME1 %s / %d checks" % ["PASS" if failures == 0 else "FAIL", checks])
	quit(0 if failures == 0 else 1)
