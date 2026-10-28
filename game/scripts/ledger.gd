extends Control
## Read-only account book. Amounts and monthly totals come from the economy.
const View = preload("res://scripts/research_notebook.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const CATEGORIES := {
	"sale": "販売", "order_reward": "発注報酬", "construction": "建設",
	"fuel_materials": "燃料・原料", "wages": "人件費", "reagents": "試薬", "survey": "調査",
	"fuel_and_raw_material": "燃料・原料", "labor": "人件費", "reagent": "試薬",
	"Sale": "販売", "OrderReward": "発注報酬", "Construction": "建設",
	"FuelMaterials": "燃料・原料", "Wages": "人件費", "Reagents": "試薬", "Survey": "調査",
	"FuelAndRawMaterial": "燃料・原料", "Labor": "人件費", "Reagent": "試薬",
}
var state: Dictionary = {}
var _income: Label
var _expenses: Label
var _net: Label
var _rows: VBoxContainer
var _scroll: ScrollContainer


func _ready() -> void:
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for edge in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + edge, 12)
	add_child(margin)
	View.add_sandbox_bar(self, "ledger", margin)
	var shell := View.column(margin)
	shell.add_child(View.label("帳簿", "ScreenTitle"))
	var totals := View.row(shell)
	totals.add_theme_constant_override("separation", 16)
	_income = _summary(totals, "今月の収入", "MonthIncome")
	_expenses = _summary(totals, "今月の支出", "MonthExpenses")
	_net = _summary(totals, "差引", "MonthNet")
	var table := PanelContainer.new()
	table.size_flags_vertical = Control.SIZE_EXPAND_FILL
	shell.add_child(table)
	var content := View.column(table)
	var heading := View.row(content)
	heading.custom_minimum_size.y = 28
	_cells(heading, "日付", "項目", "内容", "金額", "MutedLabel")
	_scroll = View.scrollbox(content)
	_scroll.name = "LedgerScroll"
	_rows = View.column(_scroll)
	_rows.name = "LedgerRows"
	_rows.add_theme_constant_override("separation", 0)
	var source := Bar.workspace(self)
	if source != null and source.has_signal("changed"):
		source.connect("changed", refresh)
	refresh()


func refresh() -> void:
	state = Bar.read_state(self)
	var income := int(state.get("month_income", 0))
	var expenses := absi(int(state.get("month_expenses", 0)))
	_income.text = Bar.money(income, true)
	_expenses.text = Bar.money(-expenses, true)
	_net.text = Bar.money(income - expenses, true)
	_income.add_theme_color_override("font_color", Color("6CC96B"))
	_expenses.add_theme_color_override("font_color", Color("E3564C"))
	_net.add_theme_color_override("font_color", Color("E3564C") if income < expenses else Color("6CC96B"))
	var previous_scroll := _scroll.scroll_vertical
	View.clear(_rows)
	var entries: Array = state.get("ledger", []).duplicate()
	entries.reverse()
	for index in range(entries.size()):
		var entry: Dictionary = entries[index]
		var row_panel := PanelContainer.new()
		row_panel.name = "LedgerEntry%d" % index
		row_panel.theme_type_variation = "DataRow" if index % 2 == 0 else "DataRowAlt"
		row_panel.custom_minimum_size.y = 28
		_rows.add_child(row_panel)
		var line := View.row(row_panel)
		var amount := int(entry.get("amount", 0))
		var category := str(entry.get("category", ""))
		var category_label := str(CATEGORIES.get(category, category if category in CATEGORIES.values() else "その他"))
		var amount_label := _cells(line, "第 %d 日" % int(entry.get("day", 1)), category_label, str(entry.get("description", "")), Bar.money(amount, true))
		amount_label.add_theme_color_override("font_color", Color("E3564C") if amount < 0 else Color("6CC96B"))
	_scroll.set_deferred("scroll_vertical", previous_scroll)


func _summary(parent: Node, title: String, node_name: String) -> Label:
	var content := View.panel(parent, title)
	content.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var number := View.label("", "MonoLabel")
	number.name = node_name
	number.add_theme_font_size_override("font_size", 20)
	content.add_child(number)
	return number


func _cells(parent: HBoxContainer, day: String, category: String, description: String, amount: String, variation: String = "") -> Label:
	parent.add_theme_constant_override("separation", 16)
	for cell in [[day, 112], [category, 144], [description, 0], [amount, 200]]:
		var text := View.label(str(cell[0]), "MonoLabel" if cell[0] == amount else variation)
		text.custom_minimum_size.x = cell[1]
		text.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		text.tooltip_text = str(cell[0])
		if cell[1] == 0:
			text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		parent.add_child(text)
	var last := parent.get_child(3) as Label
	last.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	return last
