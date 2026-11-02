extends VBoxContainer
## Read-only regional DTOs; all material transfers remain native transactions.
const View = preload("res://scripts/research_notebook.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const Formula = preload("res://scripts/formula_display.gd")
const ContactorPicker = preload("res://scripts/contactor_picker.gd")
var selected_factory := -1
var status: Label
var factory_rows: VBoxContainer
var factory_details: VBoxContainer
var warehouse_rows: VBoxContainer
var _market_receipt := ""
var _export_receipt := ""

func _ready() -> void:
	name = "RegionalInventory"
	add_child(View.label("工場", "SectionTitle"))
	factory_rows = View.column(self)
	factory_rows.name = "RegionalFactories"
	factory_details = View.column(self)
	factory_details.name = "RegionalFactoryDetails"
	add_child(HSeparator.new())
	add_child(View.label("倉庫", "SectionTitle"))
	warehouse_rows = View.column(self)
	warehouse_rows.name = "WarehouseRows"
	status = View.label("", "NoteLabel", true)
	status.name = "WarehouseStatus"
	add_child(status)
	SandboxWorkspace.changed.connect(refresh)
	refresh()

func refresh() -> void:
	if not is_inside_tree() or warehouse_rows == null: return
	var state: Dictionary = SandboxWorkspace.session.call("get_regional_state_known") if SandboxWorkspace.active else {}
	View.clear(factory_rows)
	View.clear(factory_details)
	View.clear(warehouse_rows)
	var factories: Array = state.get("factories", [])
	if selected_factory < 0 and not factories.is_empty(): selected_factory = int(factories[0].id)
	for factory: Dictionary in factories:
		var id := int(factory.id)
		var method := method_name(str(factory.get("method", "")))
		var condition := str({"running":"運転中", "waiting":"原料待ち", "waiting_materials":"原料待ち", "stopped":"停止中", "運転中":"運転中", "原料待ち":"原料待ち", "停止中":"停止中"}.get(factory.get("status", ""), "停止中"))
		var button := View.button(factory_rows, "%s · %s" % [method, condition], select_factory.bind(id))
		button.name = "RegionalFactory_%d" % id
		button.toggle_mode = true
		button.set_pressed_no_signal(id == selected_factory)
		if id != selected_factory: continue
		factory_details.add_child(View.label("東 %.2f km・南 %.2f km" % [float(factory.get("x_m", 0))/1000.0, float(factory.get("z_m", 0))/1000.0], "MonoLabel"))
		factory_details.add_child(View.label("製品 %s %s/日" % [Formula.format_formula(str(factory.get("component", "Na2CO3")), 0), quantity(float(factory.get("product_kg_per_day", 0)))], "MonoLabel", true))
		for history: Dictionary in state.get("recovery_history", []):
			if int(history.factory_id) == id:
				var actual := View.label(str(history.display), "MonoLabel", true)
				actual.name = "FactoryRecoveryActual_%d" % id
				factory_details.add_child(actual)
		for stream: Dictionary in factory.get("inputs", []):
			factory_details.add_child(View.label("原料 %s %s/日" % [stream_name(stream), quantity(float(stream.get("kg_per_day", 0)))], "NoteLabel", true))
		for stream: Dictionary in factory.get("emissions", []):
			factory_details.add_child(View.label("排出 %s %s/日" % [stream_name(stream), quantity(float(stream.get("kg_per_day", 0)))], "NoteLabel", true))
		if factory.get("ammonia_recovery_conditions") is Dictionary:
			var conditions: Dictionary = factory.ammonia_recovery_conditions
			factory_details.add_child(View.label("アンモニア回収の運転条件", "SectionTitle"))
			factory_details.add_child(View.label("消石灰 化学量論の %.2f 倍\n温度 %.1f ℃\n%s" % [float(conditions.lime_stoichiometric_ratio), float(conditions.temperature_k)-273.15, ContactorPicker.design_text(conditions.get("contactor")) + ("" if conditions.get("contactor") is Dictionary else "\n段数 %d" % int(conditions.stages))], "NoteLabel", true))
			factory_details.add_child(View.label("アンモニアの吸収\n" + ContactorPicker.design_text(conditions.absorber.get("contactor")), "NoteLabel", true))
		if factory.get("operating_cost_per_day") != null:
			factory_details.add_child(View.label("運転費 %s/日" % Bar.money(int(factory.get("operating_cost_per_day", 0))), "MonoLabel", true))
		for missing: Variant in factory.get("missing_materials", []):
			factory_details.add_child(View.label("%s が届いていません（%d 日）。輸送路と調達先を確かめてください。" % [str(missing), int(factory.get("waiting_days", 0))], "WarningLabel", true))
	var lots: Array = state.get("warehouse", [])
	if lots.is_empty():
		warehouse_rows.add_child(View.label("倉庫は空です。", "MutedLabel"))
	else:
		warehouse_rows.add_child(View.label("品目       量       品質", "MutedLabel"))
	for lot: Dictionary in lots:
		var component := str(lot.get("component", "Na2CO3"))
		var purity: Variant = lot.get("purity")
		var quality := "%.2f%%" % (float(purity) * 100.0) if purity != null else "品質：未検査"
		warehouse_rows.add_child(View.label("%s  %s  %s" % [Formula.format_formula(component, 0), quantity(float(lot.get("mass_kg", 0))), quality], "MonoLabel", true))
		var button := View.button(warehouse_rows, "市場で売る", sell_market.bind(component))
		button.name = "WarehouseSell_" + component
		if component == "Na2CO3":
			var export_button := View.button(warehouse_rows, "輸出商に売る", sell_export.bind(component))
			export_button.name = "WarehouseExport_" + component
	var receipt: Variant = SandboxWorkspace.state().get("latest_market_sale") if SandboxWorkspace.active else null
	if receipt is Dictionary and JSON.stringify(receipt) != _market_receipt:
		_market_receipt = JSON.stringify(receipt)
		status.text = "%s %s を %sで売りました。" % [receipt.component, quantity(float(receipt.mass_kg)), Bar.money(int(receipt.amount))]
	var export_receipt: Variant = SandboxWorkspace.state().get("latest_export_sale") if SandboxWorkspace.active else null
	if export_receipt is Dictionary and JSON.stringify(export_receipt) != _export_receipt:
		_export_receipt = JSON.stringify(export_receipt)
		status.text = "%s %s を %s 銀で輸出商に売りました。" % [export_receipt.component, quantity(float(export_receipt.mass_kg)), Bar.grouped(str(int(export_receipt.amount)))]

func sell_export(component: String) -> Dictionary:
	var quote: Dictionary = SandboxWorkspace.session.call("export_quote_component", component)
	if not quote.get("ok", false):
		status.text = str(quote.get("error", {}).get("message", ""))
		return quote
	var dialog := ConfirmationDialog.new()
	dialog.name = "WarehouseExportConfirmation"
	dialog.title = "輸出商に売る"
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = "%s %s を輸出商に売ります。買い取り価格 %s 銀/kg（地域の市場より安くなります）。" % [quote.component, quantity(float(quote.mass_kg.value)), str(float(quote.base_price_per_kg)).trim_suffix(".0")]
	dialog.get_ok_button().text = "輸出商に売る"
	dialog.get_cancel_button().text = "閉じる"
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.session.call("sell_export_component", component)
		status.text = "" if sale.get("ok", false) else str(sale.get("error", {}).get("message", ""))
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 200))
	return quote

func select_factory(id: int) -> void:
	selected_factory = id
	refresh()

func sell_market(component: String) -> Dictionary:
	var quote: Dictionary = SandboxWorkspace.session.call("market_quote_component", component)
	if not quote.get("ok", false):
		status.text = str(quote.get("error", {}).get("message", "この操作はいまはできません。"))
		return quote
	var dialog := ConfirmationDialog.new()
	dialog.name = "WarehouseSaleConfirmation"
	dialog.title = "市場で売る"
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = "%s %s を交易都市の市場で売ります。推定価格 %s（品質 %s）。輸送に %d 日かかります。" % [quote.component, quantity(float(quote.mass_kg.value)), Bar.money(int(quote.amount)), "%.2f%%" % (float(quote.purity.value)*100), int(quote.transport_days)]
	dialog.get_ok_button().text = "市場で売る"
	dialog.get_cancel_button().text = "閉じる"
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.session.call("sell_market_component", component)
		status.text = "" if sale.get("ok", false) else str(sale.get("error", {}).get("message", "この操作はいまはできません。"))
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 200))
	return quote

static func method_name(method: String) -> String:
	return "アンモニア法" if method in ["solvay", "Solvay", "ammonia", "アンモニア法"] else "硫酸塩法"

static func quantity(kg: float) -> String:
	return "%.3f kg" % kg

static func stream_name(stream: Dictionary) -> String:
	return Formula.format_formula(str(stream.get("component", stream.get("material", ""))), 0)
