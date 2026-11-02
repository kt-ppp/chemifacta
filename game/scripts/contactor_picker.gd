extends VBoxContainer
## R2 hardware choice. This control contains no performance prediction.
signal changed
const View = preload("res://scripts/research_notebook.gd")
const LABELS := ["既定の条件（記録なし）", "穴あき棚段", "泡鐘棚段", "充填塔"]
const DESCRIPTIONS := ["", "穴をあけた板を何段も重ねた塔。安く作れる。", "板の穴に鐘形のふたをかぶせた塔。高価だが、気体と液体がよく触れ合う。", "コークスや陶器のかけらを詰めた塔。腐食に強い。"]
var picker: OptionButton
var description: Label
var height_caption: Label
var height: SpinBox

static func design_text(value: Variant) -> String:
	if value == "SieveTray": return "穴あき棚段"
	if value == "BubbleCapTray": return "泡鐘棚段"
	if value is Dictionary and value.has("Packed"):
		return "充填塔\n充填の高さ %.1f m" % float(value.Packed.height_m)
	return "既定の条件（記録なし）"

func _ready() -> void:
	picker = View.option(self, "塔の形式")
	for label: String in LABELS: picker.add_item(label)
	# Legacy hardware remains readable in old archives; new choices use one of
	# the three physical designs. Loading a legacy record can still select it.
	picker.set_item_disabled(0, true)
	description = View.label("", "NoteLabel", true)
	add_child(description)
	height_caption = View.label("", "NoteLabel")
	add_child(height_caption)
	height = SpinBox.new()
	height.min_value = 0.1
	height.max_value = 20.0
	height.step = 0.1
	height.value = 2.0
	height.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_child(height)
	picker.item_selected.connect(func(_index):
		_render()
		changed.emit())
	height.value_changed.connect(func(_value):
		_render()
		changed.emit())
	_render()

func _render() -> void:
	description.text = DESCRIPTIONS[picker.selected]
	height_caption.text = "充填の高さ %.1f m" % height.value
	height_caption.visible = picker.selected == 3
	height.visible = picker.selected == 3

func design() -> Variant:
	match picker.selected:
		1: return "SieveTray"
		2: return "BubbleCapTray"
		3: return {"Packed": {"height_m": height.value}}
	return null

func load_design(value: Variant) -> void:
	var index := 0
	if value is String:
		index = 1 if value == "SieveTray" else (2 if value == "BubbleCapTray" else 0)
	elif value is Dictionary and value.has("Packed"):
		index = 3
		height.set_value_no_signal(float(value.Packed.height_m))
	picker.select(index)
	_render()

func is_packed() -> bool:
	return picker.selected == 3
