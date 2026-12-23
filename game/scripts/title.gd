extends Control
## Name the institution before starting the shared sandbox.
const View = preload("res://scripts/research_notebook.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const Loading = preload("res://scripts/loading_screen.gd")
const Premises = preload("res://scripts/premises_panel.gd")
var status_label: Label
var intro := false
var _shell: VBoxContainer
var _name_input: LineEdit
var _name_error: Label


func _ready() -> void:
	# PERF4b: the parts are added while the screen is hidden (docs/perf/PERF4.md 6).
	View.build_hidden(self, _build_screen)


func _build_screen() -> void:
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for side in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, 48)
	add_child(margin)
	View.add_sandbox_bar(self, "title", margin)
	margin.add_theme_constant_override("margin_top", 84)
	_shell = View.column(margin)
	show_title()


func show_title() -> void:
	intro = false
	View.clear(_shell)
	_shell.add_child(View.label("CHEMIFACTA", "ScreenTitle"))
	var center := CenterContainer.new()
	center.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_shell.add_child(center)
	var panel := PanelContainer.new()
	panel.custom_minimum_size.x = 400
	center.add_child(panel)
	var actions := View.column(panel)
	var start := View.button(actions, tr("title.show_title.button"), show_name)
	start.name = "StartChallenge" # Retained for existing automation.
	start.theme_type_variation = "AccentButton"
	actions.add_child(View.label(tr("title.show_title.label"), "MutedLabel", true))
	var resume := View.button(actions, tr("title.show_title.button_2"), continue_game)
	resume.name = "ContinueGame"
	resume.disabled = not _has_save()
	if resume.disabled:
		var missing_save := View.label(tr("title.show_title.missing_save"), "NoteLabel")
		missing_save.name = "NoSaveNotice"
		actions.add_child(missing_save)
	View.button(actions, tr("title.show_title.button_3"), func():
		NotebookWorkspace.start_free()
		get_tree().change_scene_to_file("res://scenes/lab_bench.tscn"))
	View.button(actions, tr("title.show_title.button_4"), func(): get_tree().change_scene_to_file("res://scenes/formula_lab.tscn"))
	View.button(actions, tr("tutorial.ui.settings"), show_settings).name = "OpenSettings"
	View.button(actions, tr("premises.title"), func(): Premises.open(self)).name = "OpenPremises"
	status_label = View.label("", "NoteLabel", true)
	actions.add_child(status_label)


func _has_save() -> bool:
	var workspace := Bar.workspace(self)
	if workspace != null and workspace.has_method("has_save"):
		return bool(workspace.call("has_save"))
	var path: String = NotebookWorkspace.SAVE_PATH
	if workspace != null:
		path = str(workspace.get_script().get_script_constant_map().get("SAVE_PATH", path))
	return FileAccess.file_exists(path)


func show_name() -> void:
	View.clear(_shell)
	_shell.add_child(View.label("CHEMIFACTA", "ScreenTitle"))
	var center := CenterContainer.new()
	center.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_shell.add_child(center)
	var panel := PanelContainer.new()
	panel.custom_minimum_size.x = 400
	center.add_child(panel)
	var actions := View.column(panel)
	actions.add_child(View.label(tr("institution.name.heading"), "ScreenTitle"))
	_name_input = View.edit(actions, "")
	_name_input.name = "InstitutionNameInput"
	_name_input.text = tr("institution.name.default")
	_name_input.text_submitted.connect(func(_value: String): start_new())
	_name_error = View.label(tr("RUST_ECONOMY_ERROR_INSTITUTION_NAME"), "DangerLabel", true)
	_name_error.name = "InstitutionNameError"
	_name_error.visible = false
	actions.add_child(_name_error)
	actions.add_child(View.label(tr("institution.name.help"), "MutedLabel", true))
	_tutorial_toggle(actions, "TutorialToggle")
	actions.add_child(View.label(tr("tutorial.ui.show_tutorial_note"), "MutedLabel", true))
	var start := View.button(actions, tr("institution.name.start"), start_new)
	start.name = "ConfirmInstitutionName"
	start.theme_type_variation = "AccentButton"
	View.button(actions, tr("institution.name.back"), show_title).name = "CancelInstitutionName"
	status_label = View.label("", "NoteLabel", true)
	actions.add_child(status_label)
	_name_input.grab_focus()
	_name_input.select_all()


## TUT1: 「チュートリアルを表示する」, the same switch on the new-game screen
## and in the settings.
func _tutorial_toggle(parent: Node, node_name: String) -> void:
	var tutorial := get_node_or_null("/root/Tutorial")
	if tutorial == null:
		return
	var toggle := CheckButton.new()
	toggle.name = node_name
	toggle.set_pressed_no_signal(tutorial.enabled)
	toggle.toggled.connect(tutorial.set_enabled)
	parent.add_child(toggle)
	toggle.text = tr("tutorial.ui.show_tutorial")


func show_settings() -> void:
	var dialog := AcceptDialog.new()
	dialog.name = "SettingsDialog"
	dialog.title = tr("tutorial.ui.settings")
	dialog.theme = theme
	dialog.ok_button_text = tr("tutorial.ui.settings_close")
	View.style_dialog(dialog, theme)
	var rows := VBoxContainer.new()
	rows.custom_minimum_size.x = 320
	dialog.add_child(rows)
	_tutorial_toggle(rows, "TutorialSetting")
	var tutorial := get_node_or_null("/root/Tutorial")
	if tutorial != null:
		var restarted := View.label(tr("tutorial.ui.restarted"), "MutedLabel", true)
		restarted.name = "TutorialRestarted"
		restarted.visible = false
		var restart := View.button(rows, tr("tutorial.ui.restart"), func():
			(rows.get_node("TutorialSetting") as CheckButton).button_pressed = true
			tutorial.restart()
			restarted.visible = true)
		restart.name = "TutorialRestart"
		rows.add_child(restarted)
	dialog.confirmed.connect(dialog.queue_free)
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered()


func start_new() -> void:
	# Automation also goes through the naming screen; no implicit direct start.
	if not is_instance_valid(_name_input) or not _name_input.is_inside_tree():
		show_name()
		return
	# A second press while the loading screen is on does not start again.
	if Loading.busy:
		return
	# The name is checked here, before the loading screen is shown (UI4).
	var begun := Bar.invoke(self, "begin_new", [123, _name_input.text, 8141, true])
	_name_error.visible = begun.get("error", {}).get("kind", "") == "institution_name"
	if _name_error.visible: return
	if _result(begun):
		_load(begun.stages, func():
			var tutorial := get_node_or_null("/root/Tutorial")
			if tutorial != null and tutorial.enabled:
				tutorial.restart())


func continue_game() -> void:
	if Loading.busy:
		return
	_load([{"key": "save", "run": func() -> Dictionary: return Bar.invoke(self, "load_workspace")}])


## UI4: the stages, the screens' reading and the 3D preparation behind the loading
## screen, then the region screen. `before_change` runs once the game is made.
func _load(stages: Array, before_change: Callable = Callable()) -> void:
	Loading.begin(self, stages, "res://scenes/region.tscn", before_change, _result)


func _result(response: Dictionary) -> bool:
	if not response.get("ok", false):
		status_label.text = str(response.get("error", {}).get("message", tr("title.result.text")))
		status_label.theme_type_variation = "DangerLabel"
		return false
	return true
