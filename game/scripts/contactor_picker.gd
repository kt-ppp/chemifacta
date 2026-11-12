extends VBoxContainer
## R2 hardware choice. This control contains no performance prediction.
signal changed
const View = preload("res://scripts/research_notebook.gd")
static var LABELS: Array:
	get:
		return [str(TranslationServer.translate("contactor_picker.labels.labels")), str(TranslationServer.translate("contactor_picker.labels.labels_2")), str(TranslationServer.translate("contactor_picker.labels.labels_3")), str(TranslationServer.translate("contactor_picker.labels.labels_4"))]
static var DESCRIPTIONS: Array:
	get:
		return ["", str(TranslationServer.translate("contactor_picker.descriptions.descriptions")), str(TranslationServer.translate("contactor_picker.descriptions.descriptions_2")), str(TranslationServer.translate("contactor_picker.descriptions.descriptions_3"))]
var picker: OptionButton
## When set (before entering the tree), the first item means "no tower" with
## this label and can be chosen (CH1c-1 「使わない」). Otherwise it is the
## legacy, disabled "default (no record)" item.
var none_label := ""
## CH1c-2: when set (with `none_label`), the three designs read as this
## format of their names (「使う（%s）」: 「使う（充填塔）」).
var use_format := ""
var description: Label
var height_caption: Label
var height: SpinBox

static func design_text(value: Variant) -> String:
	if value == "SieveTray": return str(TranslationServer.translate("contactor_picker.labels.labels_2"))
	if value == "BubbleCapTray": return str(TranslationServer.translate("contactor_picker.labels.labels_3"))
	if value is Dictionary and value.has("Packed"):
		return str(TranslationServer.translate("contactor_picker.design_text.text")) % float(value.Packed.height_m)
	return str(TranslationServer.translate("contactor_picker.labels.labels"))

func _ready() -> void:
	picker = View.option(self, tr("contactor_picker.ready.option"))
	for label: String in LABELS: picker.add_item(label)
	# Legacy hardware remains readable in old archives; new choices use one of
	# the three physical designs. Loading a legacy record can still select it.
	if none_label.is_empty():
		picker.set_item_disabled(0, true)
	else:
		picker.set_item_text(0, none_label)
	if not use_format.is_empty():
		for index in range(1, LABELS.size()): picker.set_item_text(index, use_format % LABELS[index])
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
	height_caption.text = tr("contactor_picker.render.height_caption_text") % height.value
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
