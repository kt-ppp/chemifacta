extends Control
## Read-only account book. Amounts and monthly totals come from the economy.
const View = preload("res://scripts/research_notebook.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const SavedText = preload("res://scripts/saved_text.gd")
static var CATEGORIES: Dictionary:
	get:
		return {
			"export": str(TranslationServer.translate("ledger.categories.export")), "Export": str(TranslationServer.translate("ledger.categories.export")),
			"transport": str(TranslationServer.translate("ledger.categories.transport")), "Transport": str(TranslationServer.translate("ledger.categories.transport")), "disposal": str(TranslationServer.translate("ledger.categories.disposal")), "Disposal": str(TranslationServer.translate("ledger.categories.disposal")),
			"loan": str(TranslationServer.translate("ledger.categories.loan")), "Loan": str(TranslationServer.translate("ledger.categories.loan")), "loan_principal": str(TranslationServer.translate("ledger.categories.loan_principal")), "LoanPrincipal": str(TranslationServer.translate("ledger.categories.loan_principal")),
			"loan_interest": str(TranslationServer.translate("ledger.categories.loan_interest")), "LoanInterest": str(TranslationServer.translate("ledger.categories.loan_interest")), "repayment": str(TranslationServer.translate("ledger.categories.loan_principal")), "Repayment": str(TranslationServer.translate("ledger.categories.loan_principal")), "interest": str(TranslationServer.translate("ledger.categories.loan_interest")), "Interest": str(TranslationServer.translate("ledger.categories.loan_interest")),
			"sale": str(TranslationServer.translate("ledger.categories.sale")), "order_reward": str(TranslationServer.translate("ledger.categories.order_reward")), "construction": str(TranslationServer.translate("ledger.categories.construction")),
			"fuel_materials": str(TranslationServer.translate("ledger.categories.fuel_materials")), "wages": str(TranslationServer.translate("ledger.categories.wages")), "reagents": str(TranslationServer.translate("ledger.categories.reagents")), "survey": str(TranslationServer.translate("ledger.categories.survey")),
			"fuel_and_raw_material": str(TranslationServer.translate("ledger.categories.fuel_materials")), "labor": str(TranslationServer.translate("ledger.categories.wages")), "reagent": str(TranslationServer.translate("ledger.categories.reagents")),
			"Sale": str(TranslationServer.translate("ledger.categories.sale")), "OrderReward": str(TranslationServer.translate("ledger.categories.order_reward")), "Construction": str(TranslationServer.translate("ledger.categories.construction")),
			"FuelMaterials": str(TranslationServer.translate("ledger.categories.fuel_materials")), "Wages": str(TranslationServer.translate("ledger.categories.wages")), "Reagents": str(TranslationServer.translate("ledger.categories.reagents")), "Survey": str(TranslationServer.translate("ledger.categories.survey")),
			"FuelAndRawMaterial": str(TranslationServer.translate("ledger.categories.fuel_materials")), "Labor": str(TranslationServer.translate("ledger.categories.wages")), "Reagent": str(TranslationServer.translate("ledger.categories.reagents")),
		}
var state: Dictionary = {}
var _income: Label
var _expenses: Label
var _net: Label
var _rows: VBoxContainer
var _scroll: ScrollContainer
var _loan_rows: VBoxContainer
var _loan_status: Label
var _summary_note: Label
## The economy keeps day D - 89 through today as booked (W4).
const DETAIL_DAYS := 90


func _ready() -> void:
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for edge in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + edge, 12)
	add_child(margin)
	View.add_sandbox_bar(self, "ledger", margin)
	var shell := View.column(margin)
	shell.add_child(View.label(tr("ledger.ready.label"), "ScreenTitle"))
	var totals := View.row(shell)
	totals.add_theme_constant_override("separation", 16)
	_income = _summary(totals, tr("ledger.ready.income"), "MonthIncome")
	_expenses = _summary(totals, tr("ledger.ready.expenses"), "MonthExpenses")
	_net = _summary(totals, tr("ledger.ready.net"), "MonthNet")
	var loans := View.panel(shell, tr("ledger.categories.loan"))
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
	_summary_note = View.label("", "MutedLabel", true)
	_summary_note.name = "LedgerSummaryNote"
	_summary_note.visible = false
	content.add_child(_summary_note)
	var heading := View.row(content)
	heading.custom_minimum_size.y = 28
	_cells(heading, tr("ledger.ready.text"), tr("ledger.ready.text_2"), tr("ledger.ready.text_3"), tr("ledger.ready.text_4"), "MutedLabel")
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
	var entries: Array = state.get("ledger", []).duplicate()
	# Only entries booked to a planet region need the planet's names.
	var names := region_names() if entries.any(func(e): return e.get("region") is Dictionary) else {}
	View.clear(_rows)
	var summarized := false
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
		var category_label := str(CATEGORIES.get(category, category if category in CATEGORIES.values() else tr("ledger.refresh.category_label")))
		category_label = region_item(category_label, entry.get("region"), names)
		var description := SavedText.ledger(entry.get("description", ""))
		var summary: Variant = entry.get("summary")
		if summary is Dictionary:
			# Summary rows lead with Σ so they never rely on color alone.
			summarized = true
			description = "Σ " + tr("ledger.summary_row") % [description, int(summary.get("first_day", 0)), int(summary.get("last_day", 0)), int(summary.get("count", 0))]
		var amount_label := _cells(line, tr("ledger.refresh.amount_label") % int(entry.get("day", 1)), category_label, description, Bar.money(amount, true))
		amount_label.add_theme_color_override("font_color", Color("E3564C") if amount < 0 else Color("6CC96B"))
	_summary_note.visible = summarized
	_summary_note.text = tr("ledger.summary_note") % maxi(int(state.get("day", 1)) - (DETAIL_DAYS - 1), 1) if summarized else ""
	_scroll.set_deferred("scroll_vertical", previous_scroll)

## Region names by planet region number, from the native planet view.
func region_names() -> Dictionary:
	var source := Bar.workspace(self)
	if source == null or not source.has_method("planet_state"):
		return {}
	var planet: Dictionary = source.call("planet_state")
	var names := {}
	for region: Dictionary in planet.get("regions", []):
		names[int(region.region)] = tr(str(region.name_key))
	return names


## 「輸送（{地域名} → {地域名}）」「建設（{地域名}）」: entries the economy
## books to a planet region carry it; institution-wide and region-1 entries
## (the economy's default attribution) do not.
static func region_item(label: String, region: Variant, names: Dictionary) -> String:
	if not region is Dictionary or names.is_empty():
		return label
	var origin := str(names.get(int(region.get("region", 1)), ""))
	if region.get("destination") != null:
		return str(TranslationServer.translate("ledger.region.route")) % [label, origin, str(names.get(int(region.destination), ""))]
	return str(TranslationServer.translate("ledger.region.single")) % [label, origin]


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
			text = View.label(tr("ledger.render_loans.text") % [_loan_name(kind), Bar.money(int(loan.get("remaining_balance", 0))), Bar.money(int(loan.get("daily_payment", 0)))], "MonoLabel", true)
			line.add_child(text)
			if int(loan.get("arrears", 0)) > 0:
				line.add_child(View.label(tr("ledger.render_loans.label") + Bar.money(int(loan.arrears)), "DangerLabel"))
			View.button(line, tr("ledger.render_loans.button"), request_loan.bind(kind, true)).name = "RepayLoan_" + kind
		else:
			text = View.label(tr("ledger.render_loans.text_2") % [_loan_name(kind), Bar.money(int(quote.get("principal", 0))), _rate(quote), int(quote.get("repayment_years", 0))], "MonoLabel", true)
			line.add_child(text)
			var borrow := View.button(line, tr("ledger.render_loans.button_2"), request_loan.bind(kind, false))
			borrow.name = "BorrowLoan_" + kind
			borrow.disabled = not quote.get("can_borrow", true) or int(state.get("arrears_total", 0)) > 0
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL

func _loan_name(kind: String) -> String:
	var key := "ledger.loan_names." + kind
	var name := tr(key)
	return kind if name == key else name

func request_loan(kind: String, repayment: bool = false) -> Dictionary:
	var quote: Dictionary = {}
	for row: Dictionary in state.get("loans" if repayment else "loan_quotes", []):
		if str(row.kind) == kind: quote = row.duplicate(true)
	if quote.is_empty(): return {"ok": false}
	var dialog := ConfirmationDialog.new()
	dialog.name = "LoanRepaymentConfirmation" if repayment else "LoanBorrowConfirmation"
	dialog.title = tr("ledger.render_loans.button") if repayment else tr("ledger.categories.loan")
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 400)
	if repayment:
		dialog.dialog_text = tr("ledger.request_loan.dialog_dialog_text") % Bar.money(int(quote.get("remaining_balance", 0)))
	else:
		dialog.dialog_text = tr("ledger.request_loan.dialog_dialog_text_2") % [Bar.money(int(quote.get("principal", 0))), _rate(quote), int(quote.get("repayment_years", 0)), Bar.money(int(quote.get("daily_payment", 0)))]
	dialog.get_ok_button().text = tr("ledger.render_loans.button") if repayment else tr("ledger.render_loans.button_2")
	dialog.get_cancel_button().text = tr("ledger.request_loan.button")
	View.style_dialog(dialog, theme)
	dialog.confirmed.connect(func():
		var result := Bar.invoke(self, "repay_loan" if repayment else "borrow_loan", [kind])
		_loan_status.text = "" if result.get("ok", false) else str(result.get("error", {}).get("message", tr("ledger.request_loan.text")))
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
	for cell in [[day, 112], [category, 264], [description, 0], [amount, 200]]:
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
