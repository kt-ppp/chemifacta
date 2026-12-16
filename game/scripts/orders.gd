extends "res://scripts/legacy_challenge.gd"
## Optional orders use the sandbox economy; legacy ChallengeSession is untouched.
const Bar = preload("res://scripts/sandbox_bar.gd")
static var ORDER_STATES: Dictionary:
	get:
		return {"offered": str(TranslationServer.translate("orders.order_states.offered")), "accepted": str(TranslationServer.translate("orders.order_states.accepted")), "delivered": str(TranslationServer.translate("orders.order_states.delivered")), "expired": str(TranslationServer.translate("orders.order_states.expired")), "declined": str(TranslationServer.translate("orders.order_states.declined"))}
var selected_order: Variant = null
var _cards: VBoxContainer
var _detail: VBoxContainer
var _detail_scroll: ScrollContainer
var _refresh_pending := false


func _ready() -> void:
	# PERF4b: the parts are added while the screen is hidden (docs/perf/PERF4.md 6).
	View.build_hidden(self, _build_screen)


func _build_screen() -> void:
	NotebookWorkspace.ensure_sessions()
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for edge in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + edge, 12)
	add_child(margin)
	View.add_sandbox_bar(self, "orders", margin)
	var shell := View.column(margin)
	var header := View.row(shell)
	View.screen_title(header, tr("orders.ready.label"))
	var space := Control.new()
	space.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(space)
	View.button(header, tr("orders.ready.button"), save_game)
	status_label = View.label("", "MutedLabel", true)
	status_label.name = "OrderStatus"
	shell.add_child(status_label)
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 16)
	var list_panel := PanelContainer.new()
	list_panel.custom_minimum_size.x = 360
	body.add_child(list_panel)
	var list_scroll := View.scrollbox(list_panel)
	list_scroll.name = "OrderListScroll"
	_cards = View.column(list_scroll)
	var detail_panel := PanelContainer.new()
	detail_panel.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	body.add_child(detail_panel)
	_detail_scroll = View.scrollbox(detail_panel)
	_detail_scroll.name = "OrderDetailScroll"
	_detail = View.column(_detail_scroll)
	shell.add_child(View.label(tr("orders.ready.label_2"), "WarningLabel", true))
	var source := Bar.workspace(self)
	if source != null and source.has_signal("changed"):
		source.connect("changed", _queue_refresh)
	refresh()


func _queue_refresh() -> void:
	if not _refresh_pending:
		_refresh_pending = true
		_flush_refresh.call_deferred()


func _flush_refresh() -> void:
	if is_inside_tree() and _refresh_pending:
		refresh()


func refresh() -> void:
	# PERF4b: rebuilt while these boxes are hidden (docs/perf/PERF4.md 6).
	View.build_hidden([_cards, _detail], _refresh_rows)


func _refresh_rows() -> void:
	if not is_inside_tree():
		return
	_refresh_pending = false
	var previous_vessel: Variant = View.value(_vessel) if is_instance_valid(_vessel) else null
	var previous_scroll := _detail_scroll.scroll_vertical
	View.clear(_cards)
	View.clear(_detail)
	_vessel = null
	state = {}
	var data := Bar.read_state(self)
	var orders: Array = data.get("orders", [])
	if orders.is_empty():
		_cards.add_child(View.label(tr("orders.refresh.label"), "MutedLabel", true))
		return
	for order: Dictionary in orders:
		if order.get("id") == selected_order:
			state = order.duplicate(true)
	if state.is_empty():
		state = orders[0].duplicate(true)
		selected_order = state.get("id")
	for order: Dictionary in orders:
		_render_card(order)
	_request = View.column(_detail)
	_request.add_child(View.label(SavedText.order(state.get("title", "")), "PanelTitle", true))
	_request.add_child(View.label(SavedText.order(state.get("client", "")), "MutedLabel", true))
	# W3: the city where the order is delivered (its region's warehouse).
	var destination := View.label(destination_text(state), "MonoLabel", true)
	destination.name = "OrderDestination"
	_request.add_child(destination)
	_request.add_child(View.label(_state_text(state), _state_variation(state)))
	_request.add_child(HSeparator.new())
	_request.add_child(View.label(SavedText.order(state.get("request", "")), "", true))
	_request.add_child(HSeparator.new())
	_request.add_child(View.label(tr("orders.refresh.label_2") % [str(state.get("component", "NaCl")), _number(float(state.get("minimum_purity", 0)) * 100)], "MonoLabel", true))
	_request.add_child(View.label(tr("orders.refresh.label_3") % quantity(float(state.get("minimum_mass_kg", 0))), "MonoLabel"))
	_request.add_child(View.label(tr("orders.refresh.label_4") % int(state.get("deadline_days", 0)), "MonoLabel"))
	_request.add_child(View.label(tr("orders.refresh.label_5") + Bar.money(int(state.get("reward", 0))), "MonoLabel"))
	_submission = View.column(_detail)
	var order_state := str(state.get("state", "offered"))
	if order_state == "offered":
		var actions := View.row(_submission)
		var accept := View.button(actions, tr("orders.refresh.button"), accept_selected)
		accept.name = "AcceptOrder"
		accept.theme_type_variation = "AccentButton"
		View.button(actions, tr("orders.refresh.button_2"), decline_selected).name = "DeclineOrder"
	elif order_state == "accepted":
		_vessel = View.option(_submission, tr("orders.refresh.option"))
		_vessel.name = "SubmissionVessel"
		for item: Dictionary in _delivery_sources():
			View.add_option(_vessel, str(item.get("label", item.get("id", ""))), item.get("id"))
		View.choose(_vessel, previous_vessel)
		var submit := View.button(_submission, tr("orders.refresh.button_3"), submit_selected)
		submit.name = "SubmitChallenge" # Retained for M6 capture/test helpers.
		submit.theme_type_variation = "AccentButton"
		submit.disabled = _vessel.item_count == 0
		# P4a: an order of another region's city is delivered only from that
		# region's warehouse; say so while it holds no lot for the order.
		var source := Bar.workspace(self)
		var where := int(state.get("region", 1))
		if where != 1 and source != null and source.has_method("warehouse_meets") and not source.call("warehouse_meets", state):
			var note := View.label(source.call("wrong_region_text", where), "MutedLabel", true)
			note.name = "OrderWarehouseNote"
			_submission.add_child(note)
		elif submit.disabled:
			_submission.add_child(View.label(tr("orders.refresh.label_6"), "MutedLabel", true))
	_history = View.column(_detail)
	var reports: Array = state.get("inspections", []).duplicate()
	reports.reverse()
	for report: Dictionary in reports:
		_render_report(report)
	_detail_scroll.set_deferred("scroll_vertical", previous_scroll)


func _render_card(order: Dictionary) -> void:
	var id: Variant = order.get("id")
	var card := View.button(_cards, "%s\n%s\n%s\n%s" % [SavedText.order(order.get("title", "")), SavedText.order(order.get("client", "")), Bar.money(int(order.get("reward", 0))), _state_text(order)], select_order.bind(id))
	card.name = "OrderCard_" + str(id)
	card.alignment = HORIZONTAL_ALIGNMENT_LEFT
	card.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	card.clip_text = true
	card.tooltip_text = card.text
	card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	card.toggle_mode = true
	card.set_pressed_no_signal(id == selected_order)
	for button_state in ["normal", "hover", "pressed", "disabled"]:
		var style: StyleBoxFlat = card.get_theme_stylebox(button_state, "Button").duplicate()
		style.bg_color = Color("1F5F57") if id == selected_order else Color("222A35")
		style.border_color = Color("3BC4B0") if id == selected_order or button_state == "hover" else Color("2E3A48")
		style.content_margin_left = 12
		style.content_margin_right = 12
		style.content_margin_top = 12
		style.content_margin_bottom = 12
		card.add_theme_stylebox_override(button_state, style)


## 「納め先：{都市名}（{地域名}）」.
static func destination_text(order: Dictionary) -> String:
	var where := int(order.get("region", 1))
	var workspace: Node = (Engine.get_main_loop() as SceneTree).root.get_node_or_null("/root/RegionWorkspace")
	var city: String = workspace.city_name(where) if workspace != null else ""
	var region: String = workspace.region_name(where) if workspace != null else ""
	return str(TranslationServer.translate("orders.refresh.destination")) % [city, region]


func select_order(id: Variant) -> void:
	selected_order = id
	_detail_scroll.scroll_vertical = 0
	refresh()


func accept_selected() -> Dictionary:
	var response := Bar.invoke(self, "accept_order", [selected_order])
	_result(response)
	refresh()
	return response


func decline_selected() -> Dictionary:
	var response := Bar.invoke(self, "decline_order", [selected_order])
	_result(response)
	refresh()
	return response


func submit_selected() -> Dictionary:
	if not is_instance_valid(_vessel) or _vessel.item_count == 0:
		return {"ok": false}
	var response := Bar.invoke(self, "submit_order", [selected_order, View.value(_vessel)])
	_result(response)
	refresh()
	if response.get("ok", false):
		_focus_report.call_deferred()
	return response


func submit_vessel(vessel: String, _claim_id: int = 0) -> Dictionary:
	var response := Bar.invoke(self, "submit_order", [selected_order, vessel])
	_result(response)
	refresh()
	if is_instance_valid(_vessel):
		View.choose(_vessel, vessel)
	if response.get("ok", false):
		_focus_report.call_deferred()
	return response


func _focus_report() -> void:
	if not is_inside_tree():
		return
	# Wait for the scroll range to reflect the newly inserted report.
	var tree := get_tree()
	await tree.process_frame
	await tree.process_frame
	if is_inside_tree() and is_instance_valid(_history) and _history.get_child_count() > 0:
		_detail_scroll.ensure_control_visible(_history.get_child(0))


func save_game() -> void:
	_result(Bar.invoke(self, "save_workspace"))


func _result(response: Dictionary, success: String = "") -> void:
	status_label.text = success if response.get("ok", false) else str(response.get("error", {}).get("message", tr("orders.result.text")))
	status_label.theme_type_variation = "MutedLabel" if response.get("ok", false) else "DangerLabel"


func _delivery_sources() -> Array:
	var source := Bar.workspace(self)
	if source != null and source.has_method("delivery_sources"):
		var items: Variant = source.call("delivery_sources", selected_order)
		if items is Array:
			return items
	var items: Array = []
	if NotebookWorkspace.lab != null:
		var lab_state: Dictionary = NotebookWorkspace.lab.get_player_state()
		for vessel: Dictionary in lab_state.get("state", lab_state).get("vessels", []):
			if str(vessel.get("role", "")) != "reagent" or str(vessel.get("id", "")) == "unknown-a":
				items.append({"id": vessel.get("id"), "label": vessel.get("label")})
	return items


static func _state_text(order: Dictionary) -> String:
	var value := str(order.get("state", "offered"))
	if value == "accepted":
		return str(TranslationServer.translate("orders.state_text.text")) % int(order.get("remaining_days", 0))
	return str(ORDER_STATES.get(value, str(TranslationServer.translate("orders.state_text.text_2"))))


static func _state_variation(order: Dictionary) -> String:
	return str({"offered": "MutedLabel", "accepted": "AccentLabel", "delivered": "SuccessLabel", "expired": "DangerLabel", "declined": "MutedLabel"}.get(str(order.get("state", "offered")), "WarningLabel"))


static func quantity(mass_kg: float) -> String:
	return Bar.mass_text(mass_kg) if mass_kg >= 1.0 else Bar.grouped(_number(mass_kg * 1000)) + " g"


static func _number(number: float) -> String:
	return ("%.3f" % number).trim_suffix("0").trim_suffix("0").trim_suffix("0").trim_suffix(".")
