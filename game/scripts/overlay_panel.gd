extends CanvasLayer
## P4a: the full-screen tool panels (「アンモニアの回収」「硫酸の製造」) sit
## under the screen heading. Top = the bottom of the screen's heading row
## (below the top bar), 12 px on the other sides. The area below the heading
## is dimmed (bg at 60 %) and takes the clicks, so only 「閉じる」 closes the
## panel; the top bar and the heading row stay visible and usable.
const MARGIN := 12.0
## Used only when the screen has no 「CHEMIFACTA／…」 heading row.
const FALLBACK_TOP := 92.0
const DIM := Color(0.0667, 0.0824, 0.1059, 0.6) # bg #11151B at 60 %
var screen: Node
var panel: Control
var dim: ColorRect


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
	parent.add_child(layer)
	return layer


func _ready() -> void:
	dim = ColorRect.new()
	dim.name = "ToolPanelDim"
	dim.color = DIM
	dim.mouse_filter = Control.MOUSE_FILTER_STOP
	add_child(dim)
	add_child(panel)
	place()
	get_viewport().size_changed.connect(_on_size_changed)
	# The screen's containers settle a frame later on first show.
	_on_size_changed()


func _on_size_changed() -> void:
	place()
	if is_inside_tree() and not get_tree().process_frame.is_connected(place):
		get_tree().process_frame.connect(place, CONNECT_ONE_SHOT)


## Bottom of the row holding the screen heading, in canvas coordinates.
func heading_bottom() -> float:
	if screen == null or not is_instance_valid(screen):
		return FALLBACK_TOP
	var heading := screen.find_child("ScreenHeading", true, false) as Control
	if heading == null or not heading.is_visible_in_tree():
		return FALLBACK_TOP
	var row: Control = heading.get_parent() if heading.get_parent() is HBoxContainer else heading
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
