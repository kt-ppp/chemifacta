extends Control
## Account book and institution name. Amounts and monthly totals come from the economy.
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
			"upkeep": str(TranslationServer.translate("ledger.categories.upkeep")), "Upkeep": str(TranslationServer.translate("ledger.categories.upkeep")),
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
## Ledger entries on screen and their rows, oldest first (W4.1). Each update
## changes only the rows that differ: entries booked since the last update,
## and the old entries merged into summary rows. Rebuilding every row on each
## day overflowed Godot's message queue when many days ran with this screen
## open (docs/godot/W3_1.md).
var _shown: Array = []
var _row_nodes: Array = []
var _next_row_id := 0
var _loans_shown: Array = []
## A change arrived while the screen was hidden; update when it is shown.
var _pending := false
var _building := false
var _institution_label: Label
var _institution_input: LineEdit
var _institution_edit: Button
var _institution_confirm: Button
var _institution_cancel: Button
var _institution_error: Label
var _institution_notice: Label


func _ready() -> void:
	# PERF4b: the parts are added while the screen is hidden (docs/perf/PERF4.md 6).
	# `refresh` runs inside that, so it does not defer for the hidden root.
	_building = true
	View.build_hidden(self, _build_screen)
	_building = false


func _build_screen() -> void:
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for edge in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + edge, 12)
	add_child(margin)
	View.add_sandbox_bar(self, "ledger", margin)
	var shell := View.column(margin)
	View.screen_title(shell, tr("ledger.ready.label"))
	_build_institution_name(shell)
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
	visibility_changed.connect(_on_visibility_changed)
	refresh()


func _build_institution_name(parent: Node) -> void:
	var line := View.row(parent)
	_institution_label = View.label("", "SectionTitle")
	_institution_label.name = "InstitutionName"
	# Player text stays literal even when it happens to equal a catalog key.
	_institution_label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_institution_label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	_institution_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(_institution_label)
	_institution_input = View.edit(line, "")
	_institution_input.name = "InstitutionNameInput"
	_institution_input.visible = false
	_institution_input.text_submitted.connect(func(_value: String): confirm_institution_name())
	_institution_edit = View.button(line, tr("institution.name.edit"), edit_institution_name)
	_institution_edit.name = "EditInstitutionName"
	_institution_confirm = View.button(line, tr("institution.name.confirm"), confirm_institution_name)
	_institution_confirm.name = "ConfirmInstitutionName"
	_institution_cancel = View.button(line, tr("institution.name.cancel"), cancel_institution_name)
	_institution_cancel.name = "CancelInstitutionName"
	_institution_confirm.visible = false
	_institution_cancel.visible = false
	_institution_error = View.label(tr("RUST_ECONOMY_ERROR_INSTITUTION_NAME"), "DangerLabel", true)
	_institution_error.name = "InstitutionNameError"
	_institution_error.visible = false
	parent.add_child(_institution_error)
	_institution_notice = View.label("", "NoteLabel", true)
	_institution_notice.name = "InstitutionNameNotice"
	_institution_notice.visible = false
	parent.add_child(_institution_notice)


func edit_institution_name() -> void:
	_institution_input.text = _institution_label.text
	_set_name_editing(true)
	_institution_input.grab_focus()
	_institution_input.select_all()
	_institution_notice.visible = false


func _set_name_editing(editing: bool) -> void:
	_institution_label.visible = not editing
	_institution_edit.visible = not editing
	_institution_input.visible = editing
	_institution_confirm.visible = editing
	_institution_cancel.visible = editing
	_institution_error.visible = false


func cancel_institution_name() -> void:
	_set_name_editing(false)
	_institution_edit.grab_focus()


func confirm_institution_name() -> void:
	var result := Bar.invoke(self, "set_institution_name", [_institution_input.text])
	if not result.get("ok", false):
		_institution_error.text = str(result.get("error", {}).get("message", tr("RUST_ECONOMY_ERROR_INSTITUTION_NAME")))
		_institution_error.visible = true
		return
	_set_name_editing(false)
	refresh()
	_institution_notice.text = tr("institution.name.changed") % _institution_label.text
	_institution_notice.visible = true
	_institution_edit.grab_focus()


func _on_visibility_changed() -> void:
	if _pending and is_visible_in_tree():
		refresh()


## Updates only while shown, and only what changed.
func refresh() -> void:
	if not _building and not is_visible_in_tree():
		_pending = true
		return
	_pending = false
	state = Bar.read_state(self)
	_institution_label.text = str(state.get("institution_name", tr("institution.name.default")))
	_institution_label.tooltip_text = _institution_label.text
	var loans := [state.get("loans", []), state.get("loan_quotes", []), int(state.get("arrears_total", 0))]
	if loans != _loans_shown:
		_loans_shown = loans
		_render_loans()
	var income := int(state.get("month_income", 0))
	var expenses := absi(int(state.get("month_expenses", 0)))
	_income.text = Bar.money(income, true)
	_expenses.text = Bar.money(-expenses, true)
	_net.text = Bar.money(income - expenses, true)
	_income.add_theme_color_override("font_color", Color("6CC96B"))
	_expenses.add_theme_color_override("font_color", Color("E3564C"))
	_net.add_theme_color_override("font_color", Color("E3564C") if income < expenses else Color("6CC96B"))
	var entries: Array = state.get("ledger", [])
	render_entries(entries)
	var summarized: bool = not entries.is_empty() and entries[0].get("summary") is Dictionary
	_summary_note.visible = summarized
	_summary_note.text = tr("ledger.summary_note") % maxi(int(state.get("day", 1)) - (DETAIL_DAYS - 1), 1) if summarized else ""


## Show `entries` (the economy's ledger, oldest first; summary rows lead) by
## changing only the rows that differ from those shown. The rows kept in
## place are the longest run of shown entries found again in `entries`
## after the unchanged leading rows. Returns whether anything changed.
func render_entries(entries: Array) -> bool:
	var old := _shown
	var prefix := 0
	var common := mini(old.size(), entries.size())
	while prefix < common and old[prefix] == entries[prefix]:
		prefix += 1
	if prefix == old.size() and prefix == entries.size():
		return false
	# After the prefix: the shown rows that stay are a run ending at the last
	# shown entry (later rows are only appended), found at `found` in entries.
	var rest := old.size() - prefix
	var kept := 0
	var found := -1
	if rest > 0:
		var last: Dictionary = old[old.size() - 1]
		for at in range(prefix, entries.size()):
			if entries[at] != last:
				continue
			var length := 1
			while length < rest and at - length >= prefix and old[old.size() - 1 - length] == entries[at - length]:
				length += 1
			if length > kept:
				kept = length
				found = at
			if kept == rest:
				break
	var removed := rest - kept
	var inserted := (found - kept + 1 - prefix) if kept > 0 else entries.size() - prefix
	var previous_scroll := _scroll.scroll_vertical
	for index in range(prefix, prefix + removed):
		var gone: Node = _row_nodes[index]
		_rows.remove_child(gone)
		gone.free()
	var nodes: Array = _row_nodes.slice(0, prefix)
	var created := {}
	var names: Variant = null
	for index in range(prefix, entries.size()):
		var from_old := index - prefix - inserted
		if from_old >= 0 and from_old < kept:
			nodes.append(_row_nodes[prefix + removed + from_old])
			continue
		var entry: Dictionary = entries[index]
		# Only entries booked to a planet region need the planet's names
		# (OPS1: upkeep always names its region, region 1 included).
		if names == null and (entry.get("region") is Dictionary or _is_upkeep(entry)):
			names = region_names()
		var row := _row(entry, {} if names == null else names)
		created[index] = true
		nodes.append(row)
	# Children are newest first. Adding from the newest down, every newer
	# row is already in place, so a new row goes right after them.
	var total := nodes.size()
	for index in range(total - 1, -1, -1):
		if created.has(index):
			_rows.add_child(nodes[index])
			_rows.move_child(nodes[index], total - 1 - index)
	for index in range(prefix, total):
		var variation := "DataRow" if index % 2 == 0 else "DataRowAlt"
		var row: PanelContainer = nodes[index]
		if row.theme_type_variation != variation:
			row.theme_type_variation = variation
	_row_nodes = nodes
	_shown = entries
	_scroll.set_deferred("scroll_vertical", previous_scroll)
	return true


## Day, category, description and amount of an entry as the row shows them.
func row_text(entry: Dictionary, names: Dictionary) -> PackedStringArray:
	var category := str(entry.get("category", ""))
	var category_label := str(CATEGORIES.get(category, category if category in CATEGORIES.values() else tr("ledger.refresh.category_label")))
	var region: Variant = entry.get("region")
	# OPS1 「維持費（{地域名}）」: region-1 upkeep carries no stored region.
	if _is_upkeep(entry) and not region is Dictionary: region = {"region": 1}
	category_label = region_item(category_label, region, names)
	var description := SavedText.ledger(entry.get("description", ""))
	var summary: Variant = entry.get("summary")
	if summary is Dictionary:
		# Summary rows lead with Σ so they never rely on color alone.
		var first_day := int(summary.get("first_day", 0))
		var last_day := int(summary.get("last_day", 0))
		var count := int(summary.get("count", 0))
		if first_day == last_day:
			description = "Σ " + tr("ledger.summary_row_single") % [description, first_day, count]
		else:
			description = "Σ " + tr("ledger.summary_row") % [description, first_day, last_day, count]
	return PackedStringArray([tr("ledger.refresh.amount_label") % int(entry.get("day", 1)), category_label, description, Bar.money(int(entry.get("amount", 0)), true)])


## The texts of the rows on screen, newest first (tests compare them with
## `row_text` of the ledger).
func shown_texts() -> Array:
	var texts := []
	for row: Node in _rows.get_children():
		var line := row.get_child(0)
		texts.append(PackedStringArray(line.get_children().map(func(label: Label): return label.text)))
	return texts


func _row(entry: Dictionary, names: Dictionary) -> PanelContainer:
	var row_panel := PanelContainer.new()
	row_panel.name = "LedgerEntry%d" % _next_row_id
	_next_row_id += 1
	row_panel.custom_minimum_size.y = 28
	var line := View.row(row_panel)
	var text := row_text(entry, names)
	var amount := int(entry.get("amount", 0))
	var amount_label := _cells(line, text[0], text[1], text[2], text[3])
	amount_label.add_theme_color_override("font_color", Color("E3564C") if amount < 0 else Color("6CC96B"))
	return row_panel

static func _is_upkeep(entry: Dictionary) -> bool:
	return str(entry.get("category", "")) in ["upkeep", "Upkeep"]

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
	# PERF4b: rebuilt while these boxes are hidden (docs/perf/PERF4.md 6).
	View.build_hidden([_loan_rows], _render_loans_rows)


func _render_loans_rows() -> void:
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
