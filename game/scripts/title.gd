extends Control
## Start directly in the shared sandbox; requests are optional orders.
const View = preload("res://scripts/research_notebook.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
var status_label: Label
var intro := false
var _shell: VBoxContainer


func _ready() -> void:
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
	var start := View.button(actions, tr("title.show_title.button"), start_new)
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
	status_label = View.label("", "NoteLabel", true)
	actions.add_child(status_label)
	_shell.add_child(View.label(tr("title.show_title.label_2"), "WarningLabel", true))


func _has_save() -> bool:
	var workspace := Bar.workspace(self)
	if workspace != null and workspace.has_method("has_save"):
		return bool(workspace.call("has_save"))
	var path: String = NotebookWorkspace.SAVE_PATH
	if workspace != null:
		path = str(workspace.get_script().get_script_constant_map().get("SAVE_PATH", path))
	return FileAccess.file_exists(path)


func start_new() -> void:
	var result := Bar.invoke(self, "start_new", [123])
	if _result(result):
		get_tree().change_scene_to_file("res://scenes/region.tscn")


func continue_game() -> void:
	var result := Bar.invoke(self, "load_workspace")
	if _result(result):
		get_tree().change_scene_to_file("res://scenes/region.tscn")


func _result(response: Dictionary) -> bool:
	if not response.get("ok", false):
		status_label.text = str(response.get("error", {}).get("message", tr("title.result.text")))
		status_label.theme_type_variation = "DangerLabel"
		return false
	return true
