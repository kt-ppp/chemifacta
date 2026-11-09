extends VBoxContainer
## Read-only regional DTOs; all material transfers remain native transactions.
const View = preload("res://scripts/research_notebook.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const Formula = preload("res://scripts/formula_display.gd")
const ContactorPicker = preload("res://scripts/contactor_picker.gd")
## Factory status codes from the regional view -> catalog keys.
const STATUS_KEYS := {"running": "regional_inventory.refresh.running", "waiting": "regional_inventory.refresh.waiting", "stopped": "regional_inventory.refresh.stopped"}
var selected_factory := -1
## Planet region of this panel: 0 follows 「表示中の地域」 (the region screens);
## the facility screen fixes region 1, the central laboratory's pilot (W3).
var fixed_region := 0
var status: Label
var factory_rows: VBoxContainer
var factory_details: VBoxContainer
var warehouse_rows: VBoxContainer
var _market_receipt := ""
var _export_receipt := ""

func _ready() -> void:
	name = "RegionalInventory"
	add_child(View.label(tr("regional_inventory.ready.label"), "SectionTitle"))
	factory_rows = View.column(self)
	factory_rows.name = "RegionalFactories"
	factory_details = View.column(self)
	factory_details.name = "RegionalFactoryDetails"
	add_child(HSeparator.new())
	add_child(View.label(tr("regional_inventory.ready.label_2"), "SectionTitle"))
	warehouse_rows = View.column(self)
	warehouse_rows.name = "WarehouseRows"
	status = View.label("", "NoteLabel", true)
	status.name = "WarehouseStatus"
	add_child(status)
	SandboxWorkspace.changed.connect(refresh)
	refresh()

func refresh() -> void:
	if not is_inside_tree() or warehouse_rows == null: return
	# W3: the shown region's factories, warehouse and city.
	var state: Dictionary = SandboxWorkspace.regional_state(shown_region()) if SandboxWorkspace.active else {}
	View.clear(factory_rows)
	View.clear(factory_details)
	View.clear(warehouse_rows)
	var factories: Array = state.get("factories", [])
	if selected_factory < 0 and not factories.is_empty(): selected_factory = int(factories[0].id)
	for factory: Dictionary in factories:
		var id := int(factory.id)
		var method := method_name(str(factory.get("method_code", "")))
		var condition := tr(STATUS_KEYS.get(str(factory.get("status", "")), "regional_inventory.refresh.stopped"))
		var button := View.button(factory_rows, "%s · %s" % [method, condition], select_factory.bind(id))
		button.name = "RegionalFactory_%d" % id
		button.toggle_mode = true
		button.set_pressed_no_signal(id == selected_factory)
		if id != selected_factory: continue
		factory_details.add_child(View.label(tr("regional_inventory.refresh.label") % [float(factory.get("x_m", 0))/1000.0, float(factory.get("z_m", 0))/1000.0], "MonoLabel"))
		factory_details.add_child(View.label(tr("regional_inventory.refresh.label_2") % [Formula.format_formula(str(factory.get("component", "Na2CO3")), 0), quantity(float(factory.get("product_kg_per_day", 0)))], "MonoLabel", true))
		for history: Dictionary in state.get("recovery_history", []):
			if int(history.factory_id) == id:
				var actual := View.label(str(history.display), "MonoLabel", true)
				actual.name = "FactoryRecoveryActual_%d" % id
				factory_details.add_child(actual)
		for stream: Dictionary in factory.get("inputs", []):
			factory_details.add_child(View.label(tr("regional_inventory.refresh.label_3") % [stream_name(stream), quantity(float(stream.get("kg_per_day", 0)))], "NoteLabel", true))
		for stream: Dictionary in factory.get("emissions", []):
			factory_details.add_child(View.label(tr("regional_inventory.refresh.label_4") % [stream_name(stream), quantity(float(stream.get("kg_per_day", 0)))], "NoteLabel", true))
		if factory.get("ammonia_recovery_conditions") is Dictionary:
			var conditions: Dictionary = factory.ammonia_recovery_conditions
			factory_details.add_child(View.label(tr("regional_inventory.refresh.label_5"), "SectionTitle"))
			factory_details.add_child(View.label(tr("regional_inventory.refresh.label_6") % [float(conditions.lime_stoichiometric_ratio), float(conditions.temperature_k)-273.15, ContactorPicker.design_text(conditions.get("contactor")) + ("" if conditions.get("contactor") is Dictionary else tr("regional_inventory.refresh.label_7") % int(conditions.stages))], "NoteLabel", true))
			factory_details.add_child(View.label(tr("regional_inventory.refresh.label_8") + ContactorPicker.design_text(conditions.absorber.get("contactor")), "NoteLabel", true))
		if factory.get("operating_cost_per_day") != null:
			factory_details.add_child(View.label(tr("regional_inventory.refresh.label_9") % Bar.money(int(factory.get("operating_cost_per_day", 0))), "MonoLabel", true))
		for missing: Variant in factory.get("missing_materials", []):
			factory_details.add_child(View.label(tr("regional_inventory.refresh.label_10") % [str(missing), int(factory.get("waiting_days", 0))], "WarningLabel", true))
	var lots: Array = state.get("warehouse", [])
	if lots.is_empty():
		warehouse_rows.add_child(View.label(tr("regional_inventory.refresh.label_11"), "MutedLabel"))
	else:
		warehouse_rows.add_child(View.label(tr("regional_inventory.refresh.label_12"), "MutedLabel"))
	for lot: Dictionary in lots:
		var component := str(lot.get("component", "Na2CO3"))
		var purity: Variant = lot.get("purity")
		var quality := "%.2f%%" % (float(purity) * 100.0) if purity != null else tr("regional_inventory.refresh.text")
		warehouse_rows.add_child(View.label("%s  %s  %s" % [Formula.format_formula(component, 0), quantity(float(lot.get("mass_kg", 0))), quality], "MonoLabel", true))
		var button := View.button(warehouse_rows, tr("regional_inventory.refresh.button"), sell_market.bind(component))
		button.name = "WarehouseSell_" + component
		if component == "Na2CO3":
			var export_button := View.button(warehouse_rows, tr("regional_inventory.refresh.button_2"), sell_export.bind(component))
			export_button.name = "WarehouseExport_" + component
	var receipt: Variant = _latest_sale(false)
	if receipt is Dictionary and JSON.stringify(receipt) != _market_receipt:
		_market_receipt = JSON.stringify(receipt)
		status.text = tr("regional_inventory.refresh.status_text") % [Formula.format_formula(str(receipt.component), 0), quantity(float(receipt.mass_kg)), Bar.money(int(receipt.amount))]
	var export_receipt: Variant = _latest_sale(true)
	if export_receipt is Dictionary and JSON.stringify(export_receipt) != _export_receipt:
		_export_receipt = JSON.stringify(export_receipt)
		status.text = tr("regional_inventory.refresh.status_text_2") % [Formula.format_formula(str(export_receipt.component), 0), quantity(float(export_receipt.mass_kg)), Bar.grouped(str(int(export_receipt.amount)))]

func shown_region() -> int:
	return fixed_region if fixed_region > 0 else RegionWorkspace.region

## The shown region's newest arrived sale at its city (market or merchant).
func _latest_sale(exported: bool) -> Variant:
	if not SandboxWorkspace.active: return null
	for sale: Dictionary in SandboxWorkspace.state().get("latest_sales", []):
		if int(sale.get("region", 1)) == shown_region() and bool(sale.get("exported", false)) == exported:
			return sale
	return null

func sell_export(component: String) -> Dictionary:
	var quote: Dictionary = SandboxWorkspace.quote_sale(component, true, shown_region())
	if not quote.get("ok", false):
		status.text = str(quote.get("error", {}).get("message", ""))
		return quote
	var dialog := ConfirmationDialog.new()
	dialog.name = "WarehouseExportConfirmation"
	dialog.title = tr("regional_inventory.refresh.button_2")
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = tr("regional_inventory.sell_export.dialog_dialog_text") % [Formula.format_formula(str(quote.component), 0), quantity(float(quote.mass_kg.value)), str(float(quote.base_price_per_kg)).trim_suffix(".0")]
	dialog.get_ok_button().text = tr("regional_inventory.refresh.button_2")
	dialog.get_cancel_button().text = tr("regional_inventory.sell_export.button")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.sell(component, true, shown_region())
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
	var quote: Dictionary = SandboxWorkspace.quote_sale(component, false, shown_region())
	if not quote.get("ok", false):
		status.text = str(quote.get("error", {}).get("message", tr("regional_inventory.sell_market.text")))
		return quote
	var dialog := ConfirmationDialog.new()
	dialog.name = "WarehouseSaleConfirmation"
	dialog.title = tr("regional_inventory.refresh.button")
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = tr("regional_inventory.sell_market.dialog_dialog_text") % [Formula.format_formula(str(quote.component), 0), quantity(float(quote.mass_kg.value)), RegionWorkspace.city_name(shown_region()), Bar.money(int(quote.amount)), "%.2f%%" % (float(quote.purity.value)*100), int(quote.transport_days)]
	dialog.get_ok_button().text = tr("regional_inventory.refresh.button")
	dialog.get_cancel_button().text = tr("regional_inventory.sell_export.button")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.sell(component, false, shown_region())
		status.text = "" if sale.get("ok", false) else str(sale.get("error", {}).get("message", tr("regional_inventory.sell_market.text")))
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 200))
	return quote

static func method_name(method: String) -> String:
	return str(TranslationServer.translate("regional_inventory.method_name.text")) if method in ["solvay", "Solvay", "ammonia"] else str(TranslationServer.translate("regional_inventory.method_name.text_2"))

static func quantity(kg: float) -> String:
	return Bar.grouped("%.3f" % kg) + " kg"

static func stream_name(stream: Dictionary) -> String:
	return Formula.format_formula(str(stream.get("component", stream.get("material", ""))), 0)
