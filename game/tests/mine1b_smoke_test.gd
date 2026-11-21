extends SceneTree
## MINE1b: the 「採掘所」 section of the 資源の調査 map mode (before a mine, after,
## why it stopped), the ◇ with the green frame and its legend, the procurement
## lines of a works' detail and the whole-number quantities a day. With a
## directory argument it also saves the mine1b-*.png screenshots (1280x720).
const Fixture = preload("res://tests/m14_fixture.gd")
var MinePanel: GDScript
var words: Dictionary
var Inventory: GDScript
var checks := 0
var failures := 0
var output := ""
var shots: Array[String] = []
var sandbox: Node
var region: Node
var works := -1

func _initialize() -> void:
	call_deferred("run")

func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: MINE1B " + message)
	return value

func settle(frames: int = 6) -> void:
	for index in range(frames): await process_frame

func screen(scene: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "open " + scene)
	await settle()

func shot(name: String) -> void:
	if output.is_empty(): return
	await settle()
	await RenderingServer.frame_post_draw
	var file := "mine1b-%s.png" % name
	check(root.get_texture().get_image().save_png(output.path_join(file)) == OK, "save " + file)
	shots.append(file)
	print("MINE1B capture: ", file)

func scroll_to(control: Control) -> void:
	var scroll: Node = control.get_parent()
	while scroll != null and not scroll is ScrollContainer: scroll = scroll.get_parent()
	await settle()
	if scroll != null: (scroll as ScrollContainer).ensure_control_visible(control)
	await settle()

func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	for child in node.get_children(): text += visible_text(child)
	return text

func clean(node: Node, where: String) -> void:
	var text := visible_text(node)
	for token in ["TODO", "RUST_", "mine.", "regional_inventory.", "factory_operation.", "{", "%s", "%d", "%%", "nan", "inf"]:
		check(not text.contains(token), where + " shows no internal text " + token)

func finish() -> void:
	if not output.is_empty():
		check(shots.size() == 7, "seven MINE1b screenshots (%d)" % shots.size())
	print("MINE1B PASS %d checks" % checks if failures == 0 else "FAIL: MINE1B %d/%d" % [failures, checks])
	quit(0 if failures == 0 else 1)

func panel() -> VBoxContainer:
	return current_scene.mine_panel

func text_of(name: String) -> String:
	var node := panel().find_child(name, true, false)
	return (node as Label).text if node is Label and (node as Label).visible else ""

func button_of(name: String) -> Button:
	return panel().find_child(name, true, false) as Button

func select(at: Vector2) -> void:
	current_scene.select_position(at)
	await settle()

func run() -> void:
	var arguments := OS.get_cmdline_user_args()
	output = arguments[0] if not arguments.is_empty() else ""
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	words = JSON.parse_string(FileAccess.get_file_as_string("res://tests/fixtures/mine1b_text.json"))
	Inventory = load("res://scripts/regional_inventory.gd")
	MinePanel = load("res://scripts/mine_panel.gd")
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): finish(); return
	statics()
	var study := Fixture.comparison(region)
	check(Fixture.survey_sources(sandbox, region, study).get("ok", false), "regional surveys")
	await before_a_mine()
	await works_and_warehouse(study)
	await built_mine()
	await stopped_mine()
	await removal()
	finish()

## Sentences and formats that need no screen.
func statics() -> void:
	for pair: Array in [[593.4, "593 kg"], [1234.6, "1,235 kg"], [10.0, "10 kg"], [9.996, "10.00 kg"], [3.249, "3.25 kg"], [0.4, "0.40 kg"], [0.0, "0.00 kg"], [0.0000004, "0.00 kg"], [953.9, "954 kg"], [1234567.0, "1,234,567 kg"]]:
		check(Inventory.quantity(pair[0]) == pair[1], "mass %s kg is %s: %s" % [pair[0], pair[1], Inventory.quantity(pair[0])])
	var refusals := {"not_surveyed": "mine.panel.no_deposit", "unsupported_mineral": "mine.error.unsupported_mineral", "already_mined": "mine.error.already_mined", "no_route": "mine.error.no_route", "factory_site": "mine.error.factory_site", "invalid_rate": "RUST_COMMON_ERROR_DATA"}
	for code: String in refusals:
		check(MinePanel.error_text({"error": {"kind": "mine", "code": code}}) == tr(refusals[code]), "refusal " + code)
	check(MinePanel.error_text({"error": {"kind": "mine", "code": "funds", "required": 456560}}) == words.funds_456560, "refusal funds: " + MinePanel.error_text({"error": {"kind": "mine", "code": "funds", "required": 456560}}))
	check(MinePanel.error_text({"error": {"kind": "mine", "code": "no_route"}}) == words.no_route_build, "the build-time no_route sentence")
	var exhausted: Array = MinePanel.reason_lines({"status": "stopped", "reason": "exhausted", "cargo": "limestone"}, 3)
	check(exhausted.size() == 1 and exhausted[0][0] == words.exhausted, "exhausted reason")
	var capacity: Array = MinePanel.reason_lines({"status": "stopped", "reason": "freight_capacity", "cargo": "limestone"}, 3)
	check(capacity.size() == 1 and capacity[0][0] == words.freight_capacity, "freight capacity reason: " + str(capacity))
	var no_route: Array = MinePanel.reason_lines({"status": "stopped", "reason": "no_route", "cargo": "coal"}, 3)
	check(no_route.size() == 1 and no_route[0][0] == words.no_route_reason, "no route reason")
	var funds: Array = MinePanel.reason_lines({"status": "stopped_funds", "reason": "operating_funds", "cargo": "coal"}, 3)
	check(funds.size() == 1 and funds[0][0] == tr("factory_operation.reason.operating_funds"), "operating funds reason")
	check(MinePanel.reason_lines({"status": "running", "reason": null}, 3).is_empty(), "a running mine has no reason")
	var lines: Array[String] = Inventory.supply_lines([
		{"cargo": "limestone", "supply": "depot"}, {"cargo": "coal", "supply": "deposit"},
		{"cargo": "coal", "supply": "deposit"}, {"cargo": "sodium_nitrate", "supply": "merchant", "silver_per_kg": 25.86},
		{"cargo": "water", "supply": "natural"}, {"cargo": "sulfuric_acid", "supply": "warehouse"}], words.city)
	check(lines == [words.supply_limestone_warehouse, words.supply_coal_deposit, words.supply_nitre_merchant], "supply lines: " + str(lines))

## A point with no found deposit, a found deposit before building: the
## description, the form (rate, estimate, note), a refusal for lack of funds.
func before_a_mine() -> void:
	await screen("region_map")
	current_scene.set_mode("resources")
	await settle()
	check(panel().visible, "the mine section shows in the resource survey mode")
	check(text_of("MineHeading") == words.heading, "heading")
	await select(Vector2(1000, 1000))
	check(text_of("MineNote") == words.no_deposit, "no deposit sentence: " + text_of("MineNote"))
	check(not button_of("MineStart").visible, "no build button without a deposit")
	check(current_scene.legend.text.contains(words.legend), "the legend names the mine's symbol")
	await select(Vector2(28500, 25000))
	check(text_of("MineDescription") == words.description, "description: " + text_of("MineDescription"))
	check(button_of("MineStart").visible and button_of("MineStart").text == words.start, "the build button")
	check(not panel().find_child("MineForm", true, false).visible, "the form is closed first")
	clean(panel(), "mine section (description)")
	await scroll_to(button_of("MineStart"))
	await shot("before-description")
	button_of("MineStart").pressed.emit()
	await settle()
	panel().form_rate.value = 10.0
	await settle()
	var quote: Dictionary = sandbox.session.call("quote_mine_in", region.session, 1, 1, 10.0)
	check(quote.get("ok", false), "native quote")
	check(text_of("MineQuoteLine0") == words.construction % Inventory.Bar.grouped(str(int(quote.construction_silver))), "construction line: " + text_of("MineQuoteLine0"))
	check(text_of("MineQuoteLine1") == words.crew % int(quote.crew), "crew line: " + text_of("MineQuoteLine1"))
	check(text_of("MineQuoteLine2") == words.daily % Inventory.Bar.grouped(str(int(quote.daily_silver))), "daily line: " + text_of("MineQuoteLine2"))
	check(text_of("MineQuoteLine3") == words.item % float(quote.surveyed_grade_percent), "item line: " + text_of("MineQuoteLine3"))
	check(text_of("MineQuoteNote") == words.note, "note")
	check(button_of("MineBuild").text == words.build and button_of("MineCancel").text == words.cancel, "the two buttons")
	clean(panel(), "mine section (form)")
	await scroll_to(button_of("MineBuild"))
	await shot("before-form")
	# Without the silver the construction is refused with the amount.
	var refused: Dictionary = panel().build()
	check(not refused.get("ok", true), "building without funds is refused")
	check(text_of("MineQuoteError") == words.funds % Inventory.Bar.grouped(str(int(quote.construction_silver))), "funds refusal: " + text_of("MineQuoteError"))
	# 「やめる」 closes the form again.
	button_of("MineCancel").pressed.emit()
	await settle()
	check(button_of("MineStart").visible and not panel().find_child("MineForm", true, false).visible, "cancel closes the form")
	check(sandbox.borrow_loan("long").get("ok", false), "construction finance")

## A soda works first draws limestone and coal from the deposits; after a
## limestone mine its limestone comes from the warehouse.
func works_and_warehouse(study: Dictionary) -> void:
	check(sandbox.build_factory(Fixture.shore_candidate(study), "solvay", 0.995, 0.25).get("ok", false), "soda works built")
	for factory: Dictionary in sandbox.regional_state().get("factories", []): works = int(factory.id)
	await screen("region_map")
	current_scene.set_mode("resources")
	await select(Vector2(28500, 25000))
	var supplied: Dictionary = sandbox.session.call("factory_supplies_in", region.session, 1, works)
	var before: Array[String] = Inventory.supply_lines(supplied.supplies, region.city_name(1))
	check(before.has(words.supply_limestone_deposit) and before.has(words.supply_coal_deposit), "before a mine: limestone and coal from the deposits: " + str(before))
	check(before.any(func(line: String) -> bool: return line.begins_with(words.ammonia_prefix) and line.contains(words.ammonia_merchant_tail)), "the merchant's ammonia with its price: " + str(before))
	# Build the limestone mine through the section.
	button_of("MineStart").pressed.emit()
	await settle()
	panel().form_rate.value = 10.0
	await settle()
	var built: Dictionary = panel().build()
	if not check(built.get("ok", false), "limestone mine built: " + str(built.get("error"))): return
	check(text_of("MineResult") == words.built, "built sentence: " + text_of("MineResult"))
	check(sandbox.advance_days(3).get("ok", false), "three days")
	await settle()
	current_scene.refresh()
	var inventory: VBoxContainer = current_scene.inventory
	inventory.select_factory(works)
	await settle()
	supplied = sandbox.session.call("factory_supplies_in", region.session, 1, works)
	var after: Array[String] = Inventory.supply_lines(supplied.supplies, region.city_name(1))
	check(after.has(words.supply_limestone_warehouse) and after.has(words.supply_coal_deposit), "after the mine: limestone from the warehouse, coal still from the deposit: " + str(after))
	var shown: Array[String] = []
	for index in range(8):
		var label := inventory.find_child("FactorySupply_%d_%d" % [works, index], true, false) as Label
		if label != null: shown.append(label.text)
	check(shown == after, "the works' detail lists the procurement lines: " + str(shown))
	var ore := inventory.find_child("WarehouseOre_limestone", true, false) as Label
	if check(ore != null, "the mined limestone is in the warehouse list"):
		check(ore.text.begins_with(words.ore_prefix) and ore.text.ends_with(" kg") and not ore.text.contains("."), "ore row is whole kg: " + ore.text)
	# Quantities a day are whole kg with separators.
	var product := ""
	for child in inventory.factory_details.get_children():
		if child is Label and (child as Label).text.begins_with(words.product_prefix): product = (child as Label).text
	check(product.ends_with(words.per_day) and not product.contains("."), "the product quantity a day is a whole number: " + product)
	for child in inventory.factory_details.get_children():
		if child is Label and ((child as Label).text.begins_with(words.input_prefix) or (child as Label).text.begins_with(words.emission_prefix)):
			var amount := (child as Label).text.get_slice(" ", 2) if (child as Label).text.count(" ") >= 3 else ""
			check((child as Label).text.ends_with(words.per_day) and (not amount.contains(".") or (float(amount.replace(",", "")) < 10.0 and amount.length() - amount.find(".") == 3)), "quantity a day is whole kg from 10, two decimals below: " + (child as Label).text)
	clean(inventory, "works detail")
	await scroll_to(inventory.find_child("FactorySupply_%d_%d" % [works, shown.size() - 1], true, false))
	await shot("supply-lines")
	await scroll_to(ore if ore != null else inventory)
	await shot("warehouse-ore")

## The built mine: state, rate change, ore dug, pause and resume.
func built_mine() -> void:
	await screen("region_map")
	current_scene.set_mode("resources")
	await select(Vector2(28500, 25000))
	check(current_scene.map._data.get("mines", []).size() == 1, "the map has one mine to draw")
	check(text_of("MineStatus") == words.running, "running: " + text_of("MineStatus"))
	var read: Dictionary = sandbox.session.call("mines_in", region.session, 1)
	var mine: Dictionary = read.mines[0]
	check(text_of("MineMined") == words.mined % MinePanel.Map._tonnes(float(mine.mined_t)) and float(mine.mined_t) > 0.0, "mined: " + text_of("MineMined"))
	check(not panel().find_child("MineStart", true, false).visible and not panel().find_child("MineDescription", true, false).visible, "the build parts are gone once built")
	check(button_of("MinePause") != null and button_of("MinePause").text == words.pause and button_of("MineRemove").text == words.remove, "pause and remove buttons")
	clean(panel(), "built mine")
	await scroll_to(button_of("MineRemove"))
	await shot("built")
	# The rate: another quantity starts after the crew is re-formed.
	panel().rate_spin.value = 20.0
	var changed_rate: Dictionary = panel().apply_rate()
	check(changed_rate.get("ok", false), "rate change accepted")
	check(text_of("MineResult") == words.rate_changed % int(changed_rate.days) and int(changed_rate.days) == 3, "rate change sentence: " + text_of("MineResult"))
	# 「休止」: the crew is let go; the OPS1 sentence says when it would restart.
	check(panel().toggle_pause().get("ok", false), "paused")
	await settle()
	check(text_of("MineStatus") == words.paused_status, "paused: " + text_of("MineStatus"))
	var reason := panel().find_child("MineReasons", true, false) as VBoxContainer
	check(reason.get_child_count() == 1 and (reason.get_child(0) as Label).text == words.paused_reason, "paused reason")
	check(button_of("MineResume") != null and button_of("MineResume").text == words.resume, "the pause button became the resume button")
	check(panel().toggle_pause().get("ok", false), "resumed")
	await settle()
	check(text_of("MineStatus") == words.reassembling_status, "reassembling: " + text_of("MineStatus"))
	mine = sandbox.session.call("mines_in", region.session, 1).mines[0]
	reason = panel().find_child("MineReasons", true, false) as VBoxContainer
	check(reason.get_child_count() == 1 and (reason.get_child(0) as Label).text == words.reassembling_reason % int(mine.reassembly_until), "reassembling reason")
	check(sandbox.advance_days(4).get("ok", false), "four days")
	await settle()
	current_scene.refresh()
	check(text_of("MineStatus") == words.running, "running again: " + text_of("MineStatus"))
	await met1c_yard()


## MET1c: 「採掘したものの扱い」, the yard and 「置き場から払い出す」: the whole yard
## goes to the warehouse as a lot, listed under its name.
func met1c_yard() -> void:
	var mine: Dictionary = sandbox.session.call("mines_in", region.session, 1).mines[0]
	var box: Control = panel().find_child("MineOutputBox", true, false)
	check(box != null and box.visible == bool(mine.lot_supported), "MET1c the output choice for a mineral kept as a lot")
	if not bool(mine.lot_supported): return
	var choice: OptionButton = panel().find_child("MineOutput", true, false)
	check(choice.get_item_text(choice.selected) == tr("mine.output.separated"), "MET1c separated by default")
	check(panel().set_output("lots").get("ok", false), "MET1c the mine keeps whole ore at its yard")
	check(sandbox.advance_days(1).get("ok", false), "MET1c a day of digging")
	await settle()
	current_scene.refresh()
	mine = sandbox.session.call("mines_in", region.session, 1).mines[0]
	check(float(mine.yard_t) > 0.0 and text_of("MineYard") == tr("mine.output.yard") % MinePanel.Map._tonnes(float(mine.yard_t)), "MET1c the ore at the yard: " + text_of("MineYard"))
	check(button_of("MineYardIssue") != null and button_of("MineYardIssue").visible and button_of("MineYardIssue").text == tr("mine.output.issue"), "MET1c the issue button")
	clean(panel(), "MET1c yard")
	if not output.is_empty():
		await scroll_to(button_of("MineYardIssue"))
		await settle()
		await RenderingServer.frame_post_draw
		check(root.get_texture().get_image().save_png(output.path_join("met1c-mine-yard.png")) == OK, "save met1c-mine-yard.png")
	check(panel().move_yard().get("ok", false), "MET1c the yard goes to the warehouse")
	await settle()
	var read: Dictionary = sandbox.session.call("mines_in", region.session, 1)
	mine = read.mines[0]
	var lots: Array = Inventory.ore_lots(read)
	check(float(mine.yard_t) == 0.0 and lots.size() == 1 and str(lots[0].key) == "mine:%d" % int(mine.mine_id) and float(lots[0].kg) > 0.0, "MET1c the warehouse holds the yard's lot")
	check(not load("res://scripts/metallurgy_panel.gd").lot_name("", lots[0].material).is_empty(), "MET1c the lot has its name")
	check(panel().set_output("separated").get("ok", false), "MET1c back to separating")

## Spend silver on real equipment (as in ops1_smoke_test) until less than
## `keep` silver remains, avoiding a 30-day drain wait.
func spend_down_to(keep: int) -> bool:
	var funds := int(sandbox.state().funds) - keep
	if funds <= 0: return true
	var low := 0.001
	var high := 100.0
	for attempt in range(48):
		var middle := (low + high) / 2.0
		var quote: Dictionary = sandbox.session.call("quote_equipment_change", "[]", JSON.stringify([[middle, middle]]))
		if not quote.get("ok", false): return false
		if int(quote.amount) <= funds: low = middle
		else: high = middle
	return sandbox.session.call("charge_equipment_change", "[]", JSON.stringify([[low, low]])).get("ok", false)

## A second mine stops for lack of silver once funds drop below daily upkeep.
func stopped_mine() -> void:
	await select(Vector2(13500, 30750))
	button_of("MineStart").pressed.emit()
	await settle()
	var rate := 10.0
	var quote: Dictionary = sandbox.session.call("quote_mine_in", region.session, 1, 2, rate)
	if not check(quote.get("ok", false), "coal mine quote"): return
	panel().form_rate.value = rate
	await settle()
	var built: Dictionary = panel().build()
	if not check(built.get("ok", false), "coal mine built at %s t: %s" % [rate, str(built.get("error"))]): return
	if not check(spend_down_to(100), "spend silver on real equipment below daily mine cost"): return
	var stopped := false
	for day in range(3):
		check(sandbox.advance_days(1).get("ok", false), "a day")
		current_scene.refresh()
		if text_of("MineStatus") == words.stopped_funds_status:
			stopped = true
			break
	await settle()
	if not check(stopped, "the mine stopped for lack of silver"): return
	var reason := panel().find_child("MineReasons", true, false) as VBoxContainer
	check(reason.get_child_count() == 1 and (reason.get_child(0) as Label).text == tr("factory_operation.reason.operating_funds"), "the reason line says why it stopped")
	clean(panel(), "stopped mine")
	await scroll_to(button_of("MineRemove"))
	await shot("stopped")

## 「撤去」 asks first; the section returns to the build offer.
func removal() -> void:
	await select(Vector2(13500, 30750))
	var dialog: ConfirmationDialog = panel().confirm_remove()
	if not check(dialog != null, "remove confirmation"): return
	check(dialog.dialog_text == words.remove_confirm, "removal sentence: " + dialog.dialog_text)
	await settle()
	await shot("remove-confirmation")
	dialog.confirmed.emit()
	await settle()
	current_scene.refresh()
	check(sandbox.session.call("mines_in", region.session, 1).mines.size() == 1, "the coal mine is gone")
	check(button_of("MineStart") != null and button_of("MineStart").visible, "the build offer is back")
