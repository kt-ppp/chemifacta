extends Control
const Bar = preload("res://scripts/sandbox_bar.gd")
## Additive ledger: five requested categories plus explicit heat/emissions.
const KEYS := ["raw", "fuel", "makeup", "waste", "other", "transport"]
static var NAMES: Array:
	get:
		return [str(TranslationServer.translate("location_cost_chart.names.names")), str(TranslationServer.translate("location_cost_chart.names.names_2")), str(TranslationServer.translate("location_cost_chart.names.names_3")), str(TranslationServer.translate("location_cost_chart.names.names_4")), str(TranslationServer.translate("location_cost_chart.names.names_5")), str(TranslationServer.translate("location_cost_chart.names.names_6"))]
const COLORS := [Color("3BC4B0"), Color("F0B44A"), Color("8E9CFF"), Color("E3769C"), Color("A8D46F"), Color("5FB4F0")]
## MET1d-3: ironmaking's rows (the existing names: 原料・燃料・処分・輸送・
## 人件費・維持費・建設費).
const IRON_KEYS := ["raw", "fuel", "waste", "transport", "wages", "upkeep", "capital"]
static var IRON_NAMES: Array:
	get:
		return [str(TranslationServer.translate("location_cost_chart.names.names")), str(TranslationServer.translate("location_cost_chart.names.names_2")), str(TranslationServer.translate("location_cost_chart.names.names_4")), str(TranslationServer.translate("location_cost_chart.names.names_6")), str(TranslationServer.translate("ledger.categories.wages")), str(TranslationServer.translate("ledger.categories.upkeep")), str(TranslationServer.translate("location_study.iron.capital"))]
const IRON_COLORS := [Color("3BC4B0"), Color("F0B44A"), Color("E3769C"), Color("5FB4F0"), Color("8E9CFF"), Color("A8D46F"), Color("C9A0F0")]
## ELEC2d.1: the salt electrolysis works' 「陽極の取り替え」 beside the upkeep.
const ANODE_ROW := 6
const ANODE_COLOR := Color("C9C26B")
var groups: Dictionary = {}
var total := 0.0
var keys: Array = KEYS
var names: Array = []
var colors: Array = COLORS

const FONT_SIZE := 12
const ROW := 24.0
const LEGEND_TOP := 49.0
const SWATCH := 10.0 # swatch 6 px + gap 4 px
const GAP := 8.0 # between a name and its amount

func _ready() -> void:
	custom_minimum_size.y = _height(2)
	resized.connect(_relayout)

func set_costs(item: Dictionary) -> void:
	# NUC1S: a study with its own rows: [code, name key, amount].
	if item.has("named_groups"):
		keys = []
		names = []
		groups = {}
		colors = IRON_COLORS.duplicate()
		colors.append(ANODE_COLOR)
		for row: Array in item.named_groups:
			keys.append(row[0])
			names.append(str(TranslationServer.translate(row[1])))
			groups[row[0]] = row[2]
		total = float(item.get("total_cost_per_t", 0.0))
		_relayout()
		return
	var iron := item.has("iron_groups")
	groups = item.get("iron_groups", {}) if iron else item.get("cost_groups", {})
	keys = IRON_KEYS if iron else KEYS
	names = IRON_NAMES if iron else NAMES
	colors = IRON_COLORS if iron else COLORS
	if iron and groups.has("anodes"):
		keys = IRON_KEYS.duplicate()
		names = IRON_NAMES.duplicate()
		colors = IRON_COLORS.duplicate()
		keys.insert(ANODE_ROW, "anodes")
		names.insert(ANODE_ROW, str(TranslationServer.translate("location_study.caustic.anodes")))
		colors.insert(ANODE_ROW, ANODE_COLOR)
	# POLY1d-3: the regenerated-cellulose comparisons' third row is the water's
	# treatment (「水の処理」), not a disposal.
	if iron and groups.has("water_treatment"):
		keys = keys.duplicate()
		names = names.duplicate()
		keys[IRON_KEYS.find("waste")] = "water_treatment"
		names[IRON_KEYS.find("waste")] = str(TranslationServer.translate("location_study.cellulose.water_treatment"))
	total = float(item.get("total_cost_per_t", 0.0))
	_relayout()

## P4a: the amounts are whole silver per tonne (「1,738」).
func amount_text(index: int) -> String:
	return Bar.grouped(str(roundi(float(groups.get(keys[index], 0.0)))))

## Two legend columns when every name and amount fits a half width; one
## column otherwise, so no name is cut (P4a).
func columns() -> int:
	var font := get_theme_default_font()
	if font == null or size.x <= 0.0: return 2
	var widest := 0.0
	if names.is_empty(): names = NAMES
	for index in range(keys.size()):
		widest = maxf(widest, SWATCH + font.get_string_size(names[index], HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x + GAP + font.get_string_size(amount_text(index), HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x)
	return 2 if widest <= size.x * 0.5 - 6 else 1

func _height(count: int) -> float:
	return LEGEND_TOP + ceili(float(keys.size()) / count) * ROW - 15.0

func _relayout() -> void:
	var height := _height(columns())
	if not is_equal_approx(custom_minimum_size.y, height):
		custom_minimum_size.y = height
	queue_redraw()

func _draw() -> void:
	var font := get_theme_default_font()
	var x := 0.0
	if names.is_empty(): names = NAMES
	for index in range(keys.size()):
		var amount := float(groups.get(keys[index], 0.0))
		var width := amount / maxf(total, 0.000001) * size.x
		if width > 0: draw_rect(Rect2(x, 2, width, 26), colors[index])
		x += width
	var count := columns()
	var column_width := size.x / count - (6 if count == 2 else 0)
	for index in range(keys.size()):
		var y := LEGEND_TOP + (index / count) * ROW
		var left := (index % count) * (size.x * 0.5 + 2)
		var amount := amount_text(index)
		var amount_width := font.get_string_size(amount, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		draw_rect(Rect2(left, y - 9, 6, 6), colors[index])
		draw_string(font, Vector2(left + SWATCH, y), names[index], HORIZONTAL_ALIGNMENT_LEFT, maxf(column_width - SWATCH - GAP - amount_width, 1.0), FONT_SIZE, Color("E4EAF1"))
		draw_string(font, Vector2(left + column_width - amount_width, y), amount, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE, Color("E4EAF1"))
