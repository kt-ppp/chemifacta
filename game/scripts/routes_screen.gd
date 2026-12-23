extends Control
## PH3i 「製法」, a screen of its own (docs/design/ph3i-materials-and-tut3.md 1):
## the top bar, the heading, and `routes_panel.gd` below. Opened from the bar, or
## from another screen at a good (then 「戻る」 at the heading's right goes back).

const View = preload("res://scripts/research_notebook.gd")
const PanelScript = preload("res://scripts/routes_panel.gd")

## What opens the screen sets these; the screen takes them once.
static var pending_item := ""
## The scene (file name without `.tscn`) 「戻る」 goes back to; empty: no button.
static var pending_back := ""

var panel: PanelContainer
var _back := ""


## Open 「製法」 at `item` from the screen `from`, which 「戻る」 comes back to.
static func open_at(from: Node, item: String) -> void:
	var scene := from.get_tree().current_scene
	pending_item = item
	pending_back = scene.scene_file_path.get_file().get_basename() if scene != null else ""
	from.get_tree().change_scene_to_file("res://scenes/routes.tscn")


func _ready() -> void:
	# PERF4b: the parts are added while the screen is hidden (docs/perf/PERF4.md 6).
	View.build_hidden(self, _build_screen)


func _build_screen() -> void:
	NotebookWorkspace.ensure_sessions()
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for edge in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + edge, 12)
	add_child(margin)
	View.add_sandbox_bar(self, "routes", margin)
	var shell := View.column(margin)
	shell.add_theme_constant_override("separation", 8)
	var header := View.row(shell)
	View.screen_title(header, tr("routes.screen.title"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	_back = pending_back
	if not _back.is_empty():
		var back := View.button(header, tr("routes.back"), _go_back)
		back.name = "RoutesReturn"
	panel = PanelScript.new()
	panel.name = "RoutesPanel"
	panel.item = pending_item
	panel.home_item = pending_item
	panel.size_flags_vertical = Control.SIZE_EXPAND_FILL
	shell.add_child(panel)
	pending_item = ""
	pending_back = ""


func _go_back() -> void:
	get_tree().change_scene_to_file("res://scenes/%s.tscn" % _back)
