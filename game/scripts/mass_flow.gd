extends Control
## PH3h (docs/design/ph3h-mass-flow.md): a mass-balance flow diagram of one
## facility. What goes in comes from the left, the facility is the box in the
## middle, the product and the by-products go out to the right. A stream's
## width is its weight in a day. Only the streams and the box are drawn; the
## names and weights are Labels (for screen readers and tests).
##
## model = {
##   "rows": [{"key", "side": "in"|"out", "kind": "raw"|"fuel"|"target"|"byproduct",
##             "name", "tip", "amount": float or null}],
##   "scale": the weight (t) whose stream is 60 px wide, 0 where there are no numbers,
##   "box_name": the facility's (or the step's) name,
##   "day": "1 日" where there are numbers, else "",
## }

const INK := Color("E4EAF1")
const NOTE := Color("93A1B0")
const TARGET := Color("3BC4B0")
const KIND_COLOURS := {"raw": Color("7F93A8"), "fuel": Color("C0704A"),
	"target": Color("3BC4B0"), "byproduct": Color("5B6878")}
const NAME_COLOURS := {"raw": INK, "fuel": INK, "target": TARGET, "byproduct": NOTE}
const BOX_FILL := Color("1A2029")
const BOX_EDGE := Color("3A4756")
const TEXT_W := 210.0
const BOX_W := 148.0
const ROW_H := 24.0
const FULL_PX := 60.0
const MIN_PX := 2.0
const WEIGHT_W := 58.0
const GAP := 6.0
const MIN_FLOW := 80.0
const SAMPLES := 48

var model: Dictionary = {}
var _rows: Array[Dictionary] = []
var _hover := -1
var _height := 0.0
var _box_h := 0.0
var _box_name: Label
var _box_day: Label
var _box_stack: VBoxContainer
var _box_style: StyleBoxFlat


func setup(value: Dictionary) -> void:
	model = value
	mouse_filter = Control.MOUSE_FILTER_PASS
	_box_style = StyleBoxFlat.new()
	_box_style.bg_color = BOX_FILL
	_box_style.border_color = BOX_EDGE
	_box_style.set_border_width_all(1)
	_box_style.set_corner_radius_all(8)
	var numbered: bool = float(model.scale) > 0.0
	for entry: Dictionary in model.rows:
		var amount: Variant = entry.get("amount")
		var thick := 0.0
		if numbered and amount != null:
			thick = maxf(MIN_PX, float(amount) / float(model.scale) * FULL_PX)
		_rows.append({"entry": entry, "thick": thick,
			"height": maxf(ROW_H, thick + 6.0) if thick > 0.0 else ROW_H})
	var stacks := {"in": 0.0, "out": 0.0}
	var thick_sums := {"in": 0.0, "out": 0.0}
	for row: Dictionary in _rows:
		stacks[row.entry.side] += row.height
		thick_sums[row.entry.side] += row.thick
	_box_h = maxf(52.0, maxf(float(thick_sums["in"]), float(thick_sums["out"])) + 16.0)
	_height = maxf(_box_h, maxf(float(stacks["in"]), float(stacks["out"])))
	custom_minimum_size = Vector2(2.0 * TEXT_W + BOX_W + 2.0 * MIN_FLOW, _height)
	# Where each stream is on the text side and at the box edge (these do not
	# depend on the width).
	for side: String in ["in", "out"]:
		var top: float = (_height - stacks[side]) / 2.0
		var stack_top: float = (_height - _box_h) / 2.0 + (_box_h - thick_sums[side]) / 2.0
		for row: Dictionary in _rows:
			if row.entry.side != side:
				continue
			row.text_y = top + row.height / 2.0
			row.box_y = stack_top + row.thick / 2.0 if numbered else _height / 2.0
			top += row.height
			stack_top += row.thick
	_build_labels()
	resized.connect(_layout)
	_layout()


func _label(parent: Control, size: int, colour: Color, mono: bool = false) -> Label:
	var label := Label.new()
	parent.add_child(label)
	if mono:
		label.theme_type_variation = "MonoLabel"
	label.add_theme_font_size_override("font_size", size)
	label.add_theme_color_override("font_color", colour)
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return label


func _build_labels() -> void:
	for index in _rows.size():
		var entry: Dictionary = _rows[index].entry
		var holder := Control.new()
		holder.name = "RouteSlot_" + str(entry.key)
		holder.mouse_filter = Control.MOUSE_FILTER_PASS
		holder.tooltip_text = str(entry.tip)
		holder.mouse_entered.connect(_set_hover.bind(index))
		holder.mouse_exited.connect(_clear_hover.bind(index))
		add_child(holder)
		_rows[index].holder = holder
		var left: bool = entry.side == "in"
		var name_label := _label(holder, 13, NAME_COLOURS[entry.kind])
		name_label.name = "SlotName"
		name_label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		name_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT if left else HORIZONTAL_ALIGNMENT_LEFT
		name_label.text = str(entry.name)
		_rows[index].name_label = name_label
		if entry.get("amount") != null:
			var weight := _label(holder, 13, INK, true)
			weight.name = "SlotAmount"
			weight.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT if left else HORIZONTAL_ALIGNMENT_LEFT
			weight.text = str(entry.weight)
			_rows[index].weight_label = weight
	_box_stack = VBoxContainer.new()
	_box_stack.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_box_stack.alignment = BoxContainer.ALIGNMENT_CENTER
	_box_stack.add_theme_constant_override("separation", 0)
	add_child(_box_stack)
	_box_name = _label(_box_stack, 13, INK)
	_box_name.name = "FlowBoxName"
	_box_name.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_box_name.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_box_name.max_lines_visible = 2
	_box_name.text = str(model.box_name)
	if not str(model.day).is_empty():
		_box_day = _label(_box_stack, 12, NOTE)
		_box_day.name = "FlowBoxDay"
		_box_day.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		_box_day.text = str(model.day)


func _flow_width() -> float:
	return maxf(MIN_FLOW, (size.x - 2.0 * TEXT_W - BOX_W) / 2.0)


func _box_left() -> float:
	return TEXT_W + _flow_width()


func _layout() -> void:
	var flow := _flow_width()
	for row: Dictionary in _rows:
		var holder: Control = row.holder
		var left: bool = row.entry.side == "in"
		holder.position = Vector2(0.0 if left else TEXT_W + 2.0 * flow + BOX_W, row.text_y - row.height / 2.0)
		holder.size = Vector2(TEXT_W, row.height)
		var name_label: Label = row.name_label
		var weight: Label = row.get("weight_label")
		var weight_w := WEIGHT_W if weight != null else 0.0
		var name_w := TEXT_W - GAP - weight_w - (GAP if weight != null else 0.0)
		if left:
			if weight != null:
				weight.position = Vector2(TEXT_W - GAP - WEIGHT_W, 0.0)
				weight.size = Vector2(WEIGHT_W, row.height)
			name_label.position = Vector2(0.0, 0.0)
		else:
			if weight != null:
				weight.position = Vector2(GAP, 0.0)
				weight.size = Vector2(WEIGHT_W, row.height)
			name_label.position = Vector2(GAP + weight_w + (GAP if weight != null else 0.0), 0.0)
		name_label.size = Vector2(name_w, row.height)
	_box_stack.position = Vector2(_box_left() + 6.0, (_height - _box_h) / 2.0 + 4.0)
	_box_stack.size = Vector2(BOX_W - 12.0, _box_h - 8.0)
	queue_redraw()


func _set_hover(index: int) -> void:
	if _hover != index:
		_hover = index
		queue_redraw()


func _clear_hover(index: int) -> void:
	if _hover == index:
		_hover = -1
		queue_redraw()


## The y of stream `row` at `u` (0 at its start, 1 at its end): level at both
## ends, smooth between.
static func _bend(from_y: float, to_y: float, u: float) -> float:
	return lerpf(from_y, to_y, u * u * (3.0 - 2.0 * u))


## The stream's two ends: where it leaves (or reaches) the text and the box.
func _ends(row: Dictionary) -> PackedFloat32Array:
	var flow := _flow_width()
	if row.entry.side == "in":
		return PackedFloat32Array([TEXT_W, row.text_y, _box_left(), row.box_y])
	return PackedFloat32Array([_box_left() + BOX_W, row.box_y, 2.0 * flow + TEXT_W + BOX_W, row.text_y])


func _draw() -> void:
	draw_style_box(_box_style, Rect2(_box_left(), (_height - _box_h) / 2.0, BOX_W, _box_h))
	for index in _rows.size():
		var row: Dictionary = _rows[index]
		var ends := _ends(row)
		var colour: Color = KIND_COLOURS[row.entry.kind]
		if row.thick <= 0.0:
			_draw_dotted(ends, colour)
			continue
		colour.a = 0.85 if index == _hover else 0.55
		var path := PackedVector2Array()
		for step in SAMPLES + 1:
			var u := float(step) / SAMPLES
			path.append(Vector2(lerpf(ends[0], ends[2], u), _bend(ends[1], ends[3], u)))
		draw_polyline(path, colour, row.thick, true)


## No numbers: a thin dotted line from the text to the box's middle.
func _draw_dotted(ends: PackedFloat32Array, colour: Color) -> void:
	colour.a = 0.55
	var count := SAMPLES * 2
	for step in range(0, count, 4):
		var from := Vector2(lerpf(ends[0], ends[2], float(step) / count), _bend(ends[1], ends[3], float(step) / count))
		var last := mini(step + 2, count)
		var to := Vector2(lerpf(ends[0], ends[2], float(last) / count), _bend(ends[1], ends[3], float(last) / count))
		draw_line(from, to, colour, 2.0, true)


## The stream under a point, or -1.
func _stream_at(point: Vector2) -> int:
	for index in _rows.size():
		var row: Dictionary = _rows[index]
		if row.thick <= 0.0:
			continue
		var ends := _ends(row)
		if point.x < ends[0] or point.x > ends[2]:
			continue
		var u := (point.x - ends[0]) / (ends[2] - ends[0])
		if absf(point.y - _bend(ends[1], ends[3], u)) <= maxf(row.thick / 2.0, 3.0):
			return index
	return -1


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		var found := _stream_at((event as InputEventMouseMotion).position)
		if found != _hover:
			_hover = found
			queue_redraw()


func _get_tooltip(at_position: Vector2) -> String:
	var found := _stream_at(at_position)
	return "" if found < 0 else str(_rows[found].entry.tip)


func _notification(what: int) -> void:
	if what == NOTIFICATION_MOUSE_EXIT and _hover != -1:
		_hover = -1
		queue_redraw()
