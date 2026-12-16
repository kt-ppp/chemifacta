extends CanvasLayer
## P4a: the full-screen tool panels (「アンモニアの回収」「硫酸の製造」) sit
## under the screen heading. Top = the bottom of the screen's heading row
## (below the top bar), 12 px on the other sides. The area below the heading
## is dimmed (bg at 60 %) and takes the clicks, so only 「閉じる」 closes the
## panel; the top bar and the heading row stay visible.
## P4b: while a panel is open, the buttons of the heading row (save, load,
## reset, the buttons opening a panel, ...) are disabled (the theme's disabled
## look) and come back when the panel closes. The top bar (screens, region,
## day speed) stays usable; changing screens frees the screen and its panel.
const MARGIN := 12.0
## Used only when the screen has no 「CHEMIFACTA／…」 heading row.
const FALLBACK_TOP := 92.0
const DIM := Color(0.0667, 0.0824, 0.1059, 0.6) # bg #11151B at 60 %
var screen: Node
var panel: Control
var dim: ColorRect
## Heading-row buttons this panel disabled (they were enabled when it opened).
var disabled_buttons: Array[BaseButton] = []


## Mount `content` over `parent` (the screen). Opening a tool panel replaces
## the one already open on that screen.
static func mount(parent: Node, content: Control) -> CanvasLayer:
	var previous := parent.get_node_or_null("ToolPanelLayer")
	if previous != null:
		previous.name = "ToolPanelLayerClosed"
		previous.queue_free()
	var layer: CanvasLayer = load("res://scripts/overlay_panel.gd").new()
	layer.name = "ToolPanelLayer"
	layer.layer = 20
	layer.screen = parent
	layer.panel = content
	if previous != null:
		# The replacement keeps the heading disabled; only the last panel to
		# close gives the buttons back.
		layer.disabled_buttons = previous.disabled_buttons.duplicate()
		previous.disabled_buttons.clear()
	parent.add_child(layer)
	return layer


func _ready() -> void:
	dim = ColorRect.new()
	dim.name = "ToolPanelDim"
	dim.color = DIM
	dim.mouse_filter = Control.MOUSE_FILTER_STOP
	add_child(dim)
	# PERF4b: the panel's parts are added while it is hidden (docs/perf/PERF4.md 6).
	preload("res://scripts/research_notebook.gd").build_hidden(panel, func() -> void: add_child(panel))
	_disable_heading()
	_tell_screen(true)
	place()
	get_viewport().size_changed.connect(_on_size_changed)
	# The screen's containers settle a frame later on first show.
	_on_size_changed()


func _on_size_changed() -> void:
	place()
	if is_inside_tree() and not get_tree().process_frame.is_connected(place):
		get_tree().process_frame.connect(place, CONNECT_ONE_SHOT)


## UI1: a screen with `tool_panel_changed(open)` learns when a panel is open (a
## panel that replaces another keeps it open).
func _tell_screen(open: bool) -> void:
	if screen != null and is_instance_valid(screen) and screen.has_method("tool_panel_changed"):
		screen.call("tool_panel_changed", open)


func _exit_tree() -> void:
	var current := screen.get_node_or_null("ToolPanelLayer") if screen != null and is_instance_valid(screen) else null
	_tell_screen(current != null and current != self)
	for button in disabled_buttons:
		if is_instance_valid(button):
			button.disabled = false
	disabled_buttons = []


## The row holding the screen heading (with the buttons on its right), or null.
func heading_row() -> Control:
	if screen == null or not is_instance_valid(screen):
		return null
	var heading := screen.find_child("ScreenHeading", true, false) as Control
	if heading == null:
		return null
	return heading.get_parent() if heading.get_parent() is HBoxContainer else heading


func _disable_heading() -> void:
	var row := heading_row()
	if row == null:
		return
	for node in row.find_children("*", "BaseButton", true, false):
		var button := node as BaseButton
		if not button.disabled:
			button.disabled = true
			disabled_buttons.append(button)


## Bottom of the row holding the screen heading, in canvas coordinates.
func heading_bottom() -> float:
	var row := heading_row()
	if row == null or not row.is_visible_in_tree():
		return FALLBACK_TOP
	return row.get_global_rect().end.y


func place() -> void:
	if dim == null or panel == null or not is_instance_valid(panel):
		return
	var top := heading_bottom()
	dim.set_anchors_preset(Control.PRESET_FULL_RECT)
	dim.offset_left = 0
	dim.offset_top = top
	dim.offset_right = 0
	dim.offset_bottom = 0
	panel.set_anchors_preset(Control.PRESET_FULL_RECT)
	panel.offset_left = MARGIN
	panel.offset_top = top
	panel.offset_right = -MARGIN
	panel.offset_bottom = -MARGIN
