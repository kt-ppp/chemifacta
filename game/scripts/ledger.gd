extends Control
## Read-only account book. Amounts and monthly totals come from the economy.
const View = preload("res://scripts/research_notebook.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const CATEGORIES := {
	"export": "輸出", "Export": "輸出",
	"transport": "輸送", "Transport": "輸送", "disposal": "処分", "Disposal": "処分",
	"loan": "借入", "Loan": "借入", "loan_principal": "返済", "LoanPrincipal": "返済",
	"loan_interest": "利息", "LoanInterest": "利息", "repayment": "返済", "Repayment": "返済", "interest": "利息", "Interest": "利息",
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
var _loan_rows: VBoxContainer
var _loan_status: Label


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
	var loans := View.panel(shell, "借入")
	var loan_scroll := View.scrollbox(loans)
	loan_scroll.name = "LoanScroll"
	loan_scroll.custom_minimum_size.y = 136
	_loan_rows = View.column(loan_scroll)
	_loan_rows.name = "LoanRows"
	_loan_status = View.label("", "DangerLabel", true)
	loans.add_child(_loan_status)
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
	_render_loans()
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

func _render_loans() -> void:
	View.clear(_loan_rows)
	var active: Dictionary = {}
	for loan: Dictionary in state.get("loans", []): active[str(loan.kind)] = loan
	for quote: Dictionary in state.get("loan_quotes", []):
		var kind := str(quote.kind)
		var rows := View.column(_loan_rows)
		var line := View.row(rows)
		line.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var text: Label
		if active.has(kind):
			var loan: Dictionary = active[kind]
			text = View.label("%s 残り %s・1 日 %sを返済中" % [str(loan.get("name", quote.get("name", ""))), Bar.money(int(loan.get("remaining_balance", 0))), Bar.money(int(loan.get("daily_payment", 0)))], "MonoLabel", true)
			line.add_child(text)
			if int(loan.get("arrears", 0)) > 0:
				line.add_child(View.label("未払 " + Bar.money(int(loan.arrears)), "DangerLabel"))
			View.button(line, "繰り上げ返済", request_loan.bind(kind, true)).name = "RepayLoan_" + kind
		else:
			text = View.label("%s %s・年利 %s%%・%d 年で返済" % [str(quote.get("name", "")), Bar.money(int(quote.get("principal", 0))), _rate(quote), int(quote.get("repayment_years", 0))], "MonoLabel", true)
			line.add_child(text)
			var borrow := View.button(line, "借りる", request_loan.bind(kind, false))
			borrow.name = "BorrowLoan_" + kind
			borrow.disabled = not quote.get("can_borrow", true) or int(state.get("arrears_total", 0)) > 0
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL

func request_loan(kind: String, repayment: bool = false) -> Dictionary:
	var quote: Dictionary = {}
	for row: Dictionary in state.get("loans" if repayment else "loan_quotes", []):
		if str(row.kind) == kind: quote = row.duplicate(true)
	if quote.is_empty(): return {"ok": false}
	var dialog := ConfirmationDialog.new()
	dialog.name = "LoanRepaymentConfirmation" if repayment else "LoanBorrowConfirmation"
	dialog.title = "繰り上げ返済" if repayment else "借入"
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 400)
	if repayment:
		dialog.dialog_text = "残り %sをまとめて返済します。" % Bar.money(int(quote.get("remaining_balance", 0)))
	else:
		dialog.dialog_text = "%sを年利 %s%% で借ります。%d 年間、毎日 %sを返済します。" % [Bar.money(int(quote.get("principal", 0))), _rate(quote), int(quote.get("repayment_years", 0)), Bar.money(int(quote.get("daily_payment", 0)))]
	dialog.get_ok_button().text = "繰り上げ返済" if repayment else "借りる"
	dialog.get_cancel_button().text = "閉じる"
	View.style_dialog(dialog, theme)
	dialog.confirmed.connect(func():
		var result := Bar.invoke(self, "repay_loan" if repayment else "borrow_loan", [kind])
		_loan_status.text = "" if result.get("ok", false) else str(result.get("error", {}).get("message", "この操作はいまはできません。"))
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 200))
	return {"ok": true, "quote": quote}

func _rate(quote: Dictionary) -> String:
	return str(float(quote.get("annual_interest_percent", 0))).trim_suffix(".0")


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
