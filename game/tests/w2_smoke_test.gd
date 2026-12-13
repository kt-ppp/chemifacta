extends SceneTree
## W2: the planet screen and operations between regions, end to end. Open the
## planet screen, send a survey party to region 2, advance to its report, place
## a factory site, send soda ash from the region-1 warehouse to region 2, see
## it arrive, then save and load the workspace and get the same planet.
const T = preload("res://tests/text_check.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const Archive = preload("res://scripts/workspace_archive.gd")
const W2 = preload("res://tests/w2_fixture.gd")
const Words = preload("res://scripts/great_works_text.gd")
const SAVE := "user://w2-test.json"
const OLD_SAVE := "user://w2-single-region.json"
var failures := 0
var checks := 0
var sandbox: Node
var region: Node
var notebook: Node


func _initialize() -> void:
	call_deferred("run")


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: W2 " + message)
	return value


func screen(scene: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "navigate " + scene)
	for index in range(6): await process_frame


func planet() -> Dictionary:
	return sandbox.planet_state()


func finish() -> void:
	for path in [SAVE, OLD_SAVE]:
		DirAccess.remove_absolute(ProjectSettings.globalize_path(path))
	print("W2 PASS / %d checks" % checks if failures == 0 else "FAIL: W2 %d / %d" % [failures, checks])
	quit(0 if failures == 0 else 1)


func run() -> void:
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	notebook = root.get_node("NotebookWorkspace")
	if not check(sandbox.start_new().ok, "new sandbox"): finish(); return
	single_region_save()
	await screen("planet")
	var view: Control = current_scene
	# Screen scripts use the autoloads, so they are reached through the scene.
	for key: String in view.NAME_KEYS:
		check(tr(key) != key, "catalogued planet name " + key)
	check(view.find_child("ScreenHeading", true, false) != null, "planet heading")
	var nav := view.find_child("SandboxNav_planet", true, false) as Button
	var region_nav := view.find_child("SandboxNav_region", true, false) as Button
	check(nav != null and nav.button_pressed and nav.text == tr("sandbox_bar.navigation.planet") and nav.get_index() + 1 == region_nav.get_index(), "planet button left of the region button")
	check(view.panel.get_child(0) is Label and view.panel.get_child(0).text == tr("planet.panel.none"), "no region selected")
	check(view.transit_rows.get_child(0).text == tr("planet.table.empty"), "empty freight table")
	var state := planet()
	check(state.regions.size() == 6 and state.routes.size() == 8, "six regions and eight routes")
	check(W2.region(state, 1).stage == "established" and W2.region(state, 2).stage == "rumor", "region 1 established, others rumour")
	# Rumour panel and the survey party.
	view.select_region(2)
	var quote: Dictionary = W2.region(state, 2).expedition_quote
	check(int(quote.cost) == 400 + 2 * 460 and int(quote.days) == 2 * 12 + 10, "expedition quote from the planet settings")
	var send := view.find_child("SendExpedition", true, false) as Button
	check(send != null and send.text == tr("planet.panel.send_expedition") % [Bar.grouped(str(int(quote.cost))), int(quote.days)], "expedition button wording")
	check(T.has_all(_panel_text(view), "planet.panel.rumor_note"), "rumour explanation")
	check(sandbox.borrow_loan("medium").ok, "loan for the expansion")
	var funds := int(sandbox.state().funds)
	send.pressed.emit()
	for index in range(3): await process_frame
	state = planet()
	var expedition: Dictionary = W2.region(state, 2).expedition
	check(int(sandbox.state().funds) == funds - int(quote.cost), "expedition paid now")
	check(int(expedition.arrival_day) == 1 + int(quote.days), "report due on the quoted day")
	check(view.find_child("ExpeditionPending", true, false).text == tr("planet.panel.expedition_pending") % int(expedition.arrival_day), "pending wording")
	var survey_entries := W2.region_entries(sandbox.state(), "survey")
	check(survey_entries.size() == 1 and int(survey_entries[0].region.region) == 2, "survey cost booked to region 2")
	check(not sandbox.send_expedition(2).get("ok", true), "a second party to the same region is refused")
	# Region 1 production while the party travels.
	var built: Dictionary = W2.factory(sandbox, region)
	if not check(built.get("ok", false), "region-1 factory"): finish(); return
	if not check(W2.advance_until(sandbox, int(expedition.arrival_day)), "advance to the report day"): finish(); return
	state = planet()
	var port := W2.region(state, 2)
	check(port.stage == "surveyed" and port.report is Dictionary and int(port.report.day) == int(expedition.arrival_day), "report arrived on its day")
	check(port.report.climate == "humid" and port.report.geology.size() == 2 and port.report.resources == ["seawater", "limestone", "coal", "thorium_ore", "tin_ore", "feldspar_ore"], "report is the planet-layer summary")
	for hidden in ["deposit", "grade", "depth", "reserve", "x_m"]:
		check(not JSON.stringify(port.report).contains(hidden), "report hides " + hidden)
	await screen("planet")
	view = current_scene
	check(view.notices.text == view.survey_sentence(port) and T.has_all(view.notices.text, "planet.notice.surveyed"), "survey sentence among the day's notices")
	view.select_region(2)
	check(view.find_child("ReportTitle", true, false).text == tr("planet.panel.report_title") % int(port.report.day), "report heading")
	check(view.find_child("BaseCards", true, false).get_child_count() == 3, "three base cards")
	var site_card := view.find_child("BaseCard_factory_site", true, false) as Button
	site_card.pressed.emit()
	funds = int(sandbox.state().funds)
	var site_cost := 20000
	(view.find_child("EstablishBase", true, false) as Button).pressed.emit()
	for index in range(3): await process_frame
	state = planet()
	port = W2.region(state, 2)
	check(port.stage == "established" and port.bases.size() == 1 and port.bases[0].kind == "factory_site", "factory site placed")
	check(int(sandbox.state().funds) == funds - site_cost, "factory site cost")
	check(view.status.text == tr("planet.notice.established") % [tr("planet.region.coastal_port"), tr("planet.base.factory_site"), int(sandbox.state().day)], "placed wording")
	var construction := W2.region_entries(sandbox.state(), "construction")
	check(construction.size() == 1 and int(construction[0].region.region) == 2, "construction booked to region 2")
	check(sandbox.planet_audit().get("balanced", false), "planet balance with region 2")
	# W3: region 2 now opens in the regional screens (driven in the W3 test).
	check(view.find_child("ViewRegion", true, false) != null and bool(view.region(2).get("can_view", false)), "region 2 screen available (W3)")
	# Send soda ash from the region-1 warehouse.
	view.select_region(1)
	var home := W2.region(state, 1)
	var soda := W2.source(home, "soda_ash")
	if not check(not soda.is_empty() and float(soda.kg) > 20.0, "region-1 warehouse has soda ash"): finish(); return
	var dialog: ConfirmationDialog = view.open_send_dialog(1)
	for index in range(3): await process_frame
	var destination := dialog.find_child("ShipDestination", true, false) as OptionButton
	var mode := dialog.find_child("ShipMode", true, false) as OptionButton
	var cargo := dialog.find_child("ShipCargo", true, false) as OptionButton
	var amount := dialog.find_child("ShipAmount", true, false) as SpinBox
	var quote_label := dialog.find_child("ShipQuote", true, false) as Label
	check(destination.item_count == 1 and destination.get_item_text(0) == tr("planet.region.coastal_port"), "only established destinations")
	check(cargo.item_count >= 1 and cargo.get_item_text(0) == str(soda.label), "cargo from the source warehouse")
	check(is_equal_approx(amount.value, snappedf(float(soda.kg), 0.001)), "amount defaults to the stock")
	mode.select(1)
	mode.item_selected.emit(1)
	check(T.has_all(quote_label.text, "RUST_PLANET_ERROR_NO_ROUTE") and quote_label.text.contains(tr("RUST_PLANET_ROUTE_SEA")) and dialog.get_ok_button().disabled, "no sea route between regions 1 and 2")
	mode.select(0)
	mode.item_selected.emit(0)
	amount.value = float(soda.kg) + 10.0
	check(quote_label.text == tr("RUST_PLANET_ERROR_AMOUNT") and dialog.get_ok_button().disabled, "more than the stock is refused")
	amount.value = 40.0
	var shipment_quote: Dictionary = view.update_quote()
	# 460 km of road at 32 km a day (BAL4: a waggon's 20 miles a day).
	var road_days := 15
	check(shipment_quote.get("ok", false) and int(shipment_quote.days) == road_days and quote_label.text == tr("planet.ship.quote") % [road_days, Bar.grouped(str(int(shipment_quote.cost)))], "road quote: 460 km at 32 km a day")
	funds = int(sandbox.state().funds)
	var day := int(sandbox.state().day)
	dialog.confirmed.emit()
	for index in range(3): await process_frame
	state = planet()
	check(state.shipments.size() == 1 and int(state.shipments[0].arrival_day) == day + road_days and is_equal_approx(float(state.shipments[0].kg), 40.0), "lot in transit")
	check(int(sandbox.state().funds) == funds - int(shipment_quote.cost), "freight paid now")
	check(is_equal_approx(W2.warehouse_kg(W2.region(state, 1), "soda_ash") + 40.0, W2.warehouse_kg(home, "soda_ash")), "lot left the region-1 warehouse")
	check(view.status.text == tr("planet.notice.sent") % [str(soda.label), "40", tr("planet.region.coastal_port"), day + road_days], "sent wording")
	check(view.transit_rows.get_child_count() == 1, "freight table row")
	var row_text := _texts(view.transit_rows)
	check(row_text.contains(str(soda.label)) and row_text.contains(tr("planet.region.salt_basin")) and row_text.contains(tr("planet.region.coastal_port")) and row_text.contains(tr("RUST_PLANET_ROUTE_ROAD")) and row_text.contains(tr("planet.day") % (day + road_days)), "freight table columns")
	var freight := W2.region_entries(sandbox.state(), "transport")
	check(freight.size() == 1 and int(freight[0].region.region) == 1 and int(freight[0].region.destination) == 2, "freight booked to the route")
	await screen("ledger")
	var ledger_text := _texts(current_scene)
	check(ledger_text.contains(current_scene.region_item(tr("ledger.categories.transport"), freight[0].region, {1: tr("planet.region.salt_basin"), 2: tr("planet.region.coastal_port")})), "ledger: transport with both region names")
	check(ledger_text.contains(tr("ledger.region.single") % [tr("ledger.categories.construction"), tr("planet.region.coastal_port")]), "ledger: construction with the region name")
	check(ledger_text.contains(tr("ledger.region.single") % [tr("ledger.categories.survey"), tr("planet.region.coastal_port")]), "ledger: survey with the region name")
	# Arrival in the region-2 depot.
	if not check(W2.advance_until(sandbox, day + road_days), "advance to arrival"): finish(); return
	state = planet()
	check(state.shipments.is_empty() and is_equal_approx(W2.warehouse_kg(W2.region(state, 2), "soda_ash"), 40.0), "lot entered the region-2 depot on its arrival day")
	await screen("planet")
	view = current_scene
	check(view.notices.text.contains(tr("planet.notice.arrived") % [tr("planet.region.salt_basin"), str(soda.label), "40"]), "arrival wording")
	check(sandbox.planet_audit().get("balanced", false), "planet balance after arrival")
	# A second lot still on the road when saving.
	check(sandbox.send_shipment(1, 2, "road", str(W2.source(W2.region(state, 1), "soda_ash").source), 25.0).get("ok", false), "second lot")
	check(planet().shipments.size() == 1, "second lot in transit")
	save_and_load()
	await standing()
	await standing_for_great_work()
	finish()


## LOG1: a 定期便 made in the send dialog, listed, run a day, stopped, resumed
## and removed; the great work card's step points at it.
func standing() -> void:
	await screen("planet")
	var view := current_scene
	view.select_region(1)
	check(view.panel.find_child("StandingEmpty", true, false) != null, "no standing shipment yet")
	# The card's [地図で示す]: region 1 with 「別の地域へ送る」 framed, and the
	# dialog opening on the destination and the good.
	view.pending_send = {"code": "ship_standing", "item": "soda_ash", "need": null, "region": 1, "to": 2}
	view.show_pending_send()
	for index in range(3): await process_frame
	var frame: Control = view.find_child("StandingGuideFrame", true, false)
	check(frame != null and frame.visible, "send button framed")
	var dialog: ConfirmationDialog = view.open_send_dialog(1)
	for index in range(3): await process_frame
	var destination: OptionButton = dialog.find_child("ShipDestination", true, false)
	var cargo: OptionButton = dialog.find_child("ShipCargo", true, false)
	check(destination.get_item_id(destination.selected) == 2 and str(cargo.get_item_metadata(cargo.selected).cargo) == "soda_ash", "destination and good chosen")
	var rule: OptionButton = dialog.find_child("StandingRule", true, false)
	var amount: SpinBox = dialog.find_child("StandingAmount", true, false)
	amount.value = 10.0
	var ten := tr("planet.standing.rule_daily") % (tr("planet.kg") % "10")
	check(rule.get_item_text(0) == ten, "rule wording: " + rule.get_item_text(0))
	var made: Dictionary = view.make_standing()
	check(made.get("ok", false) and not dialog.visible, "standing shipment made: %s" % str(made))
	for index in range(3): await process_frame
	var state := planet()
	if not check(state.standing.size() == 1, "one standing shipment"): return
	var id := int(state.standing[0].id)
	var row := tr("planet.standing.row") % [str(state.standing[0].cargo_label), tr("planet.region.coastal_port"), ten, tr("planet.standing.running")]
	check(_texts(view.panel).contains(row), "list row: " + row)
	var lots: int = state.shipments.size()
	check(sandbox.advance_days(1).ok, "a day with a standing shipment")
	check(planet().shipments.size() == lots + 1, "a lot set out by itself")
	check(sandbox.planet_audit().get("balanced", false), "planet balance with a standing shipment")
	view.set_standing_paused(id, true)
	for index in range(3): await process_frame
	check(_texts(view.panel).contains(tr("planet.standing.stopped")) and _texts(view.panel).contains(tr("planet.standing.resume")), "stopped")
	view.set_standing_paused(id, false)
	for index in range(3): await process_frame
	check(_texts(view.panel).contains(tr("planet.standing.running")), "resumed")
	view.remove_standing(id)
	for index in range(3): await process_frame
	check(planet().standing.is_empty() and view.panel.find_child("StandingEmpty", true, false) != null, "removed")
	var card: String = Words.step_text({"code": "ship_standing", "item": "soda_ash", "need": null,
		"from_key": "planet.region.salt_basin", "to_key": "planet.region.coastal_port"})
	check(card == tr("great_work.step.ship_standing") % [tr("planet.region.salt_basin"), tr("great_work.item.soda_ash"), tr("planet.region.coastal_port")], "card sentence: " + card)


## LOG1b: 「大事業「%s」に要る分だけ送る」 is offered for a good of the chosen
## great work sent to its region, and is the card's choice. (The sending and
## stopping are Rust tests: no phase 1 work takes a good this game can send.)
func standing_for_great_work() -> void:
	await screen("planet")
	var view := current_scene
	view.state.great_work = {"work": "p1_salt_store", "region": 2, "goods": ["soda_ash"]}
	view.pending_send = {"code": "ship_standing", "item": "soda_ash", "need": null, "region": 1, "to": 2}
	view.show_pending_send()
	var dialog: ConfirmationDialog = view.open_send_dialog(1)
	for index in range(3): await process_frame
	var rule: OptionButton = dialog.find_child("StandingRule", true, false)
	var amount: SpinBox = dialog.find_child("StandingAmount", true, false)
	var name_of := tr("great_work.work.salt_store.name")
	var words := tr("planet.standing.rule_great_work") % name_of
	if not check(rule.item_count == 3 and rule.get_item_text(rule.selected) == words and not amount.editable, "the card's rule: " + rule.get_item_text(rule.selected)): return
	view.state.great_work = null
	var cargo: OptionButton = dialog.find_child("ShipCargo", true, false)
	cargo.item_selected.emit(cargo.selected)
	check(rule.item_count == 2 and str(rule.get_item_metadata(rule.selected)) == "daily" and amount.editable, "no great work rule without the work")
	view.state.great_work = {"work": "p1_salt_store", "region": 2, "goods": ["soda_ash"]}
	cargo.item_selected.emit(cargo.selected)
	rule.select(2)
	rule.item_selected.emit(2)
	# The game has chosen no great work: the session refuses.
	var made: Dictionary = view.make_standing()
	check(not made.get("ok", false) and planet().standing.is_empty(), "refused without a chosen work: %s" % str(made))
	dialog.hide()
	check(view.standing_rule_text("great_work", 0.0, "p1_salt_store") == words, "list wording")
	view.state.notices = [{"kind": "standing_met", "day": 1, "work": "p1_salt_store", "cargo_label": tr("great_work.item.soda_ash")}]
	check(view.notice_lines() == [tr("planet.notice.standing_met") % [name_of, tr("great_work.item.soda_ash")]], "stopped wording: %s" % str(view.notice_lines()))


## A one-region game saves the pre-W2 document (no planet) and loads it
## through the W1 migration as a planet with only region 1.
func single_region_save() -> void:
	check(notebook.save_workspace(OLD_SAVE).ok, "single-region save")
	var archive := Archive.decode(FileAccess.get_file_as_string(OLD_SAVE))
	var economy: String = archive.get("payload", {}).get("economy_json", "")
	check(economy.contains("\"regional_json\"") and not economy.contains("planet_json"), "pre-W2 economy document")
	check(notebook.load_workspace(OLD_SAVE).ok, "pre-W2 document loads")
	var state := planet()
	check(state.get("ok", false) and state.regions.size() == 6 and state.shipments.is_empty(), "migrated planet")
	check(W2.region(state, 1).stage == "established" and state.regions.filter(func(r): return r.stage == "rumor").size() == 5, "only region 1 established after migration")
	check(sandbox.planet_audit().get("balanced", false), "migrated planet balance")


func save_and_load() -> void:
	var before := planet()
	var funds := int(sandbox.state().funds)
	var world: String = region.session.save_json()
	if not check(notebook.save_workspace(SAVE).ok, "planet save"): return
	var archive := Archive.decode(FileAccess.get_file_as_string(SAVE))
	var economy: String = archive.get("payload", {}).get("economy_json", "")
	check(economy.contains("planet_json") and not economy.contains("\"regional_json\""), "planet document replaces the region-1 runtime")
	check(sandbox.advance_days(1).ok, "advance after save")
	var next := W2.comparable(planet())
	var next_funds := int(sandbox.state().funds)
	if not check(notebook.load_workspace(SAVE).ok, "planet load"): return
	check(W2.comparable(planet()) == W2.comparable(before) and int(sandbox.state().funds) == funds and region.session.save_json() == world, "same planet after load")
	check(planet().shipments.size() == 1 and W2.region(planet(), 2).stage == "established", "regions, freight and knowledge restored")
	check(sandbox.advance_days(1).ok, "advance after load")
	check(W2.comparable(planet()) == next and int(sandbox.state().funds) == next_funds, "same next day after load")
	check(sandbox.planet_audit().get("balanced", false), "planet balance after load")


func _panel_text(view: Control) -> String:
	return _texts(view.panel)


func _texts(node: Node) -> String:
	var lines: Array = []
	_collect(node, lines)
	return "\n".join(lines)


func _collect(node: Node, lines: Array) -> void:
	if node is Label:
		lines.append(node.text)
	elif node is Button:
		lines.append(node.text)
	for child in node.get_children():
		_collect(child, lines)
