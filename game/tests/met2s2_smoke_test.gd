extends SceneTree
## MET2S-2 (docs/process/MET2-screens.md): the copper works', market and location screens
## through the screens only. The four works (names, descriptions, the form, the build, the
## settings, the readings of real days from the fixture, the stop reasons in words), the
## sales of the cement copper, the blister and the anode slime, the markets of the refined
## copper and the bluestone, and the three location comparisons. With an output directory
## argument, saves the docs/godot/met2s2-*.png screenshots.
const W2 = preload("res://tests/w2_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
var WorksPanelScript: GDScript
const Bar = preload("res://scripts/sandbox_bar.gd")
const FIXTURE := "res://tests/fixtures/met2s2-views.json"
## The test planet's (seed 8141) hills city of region 3, the works' site.
const HILLS_CITY := Vector2(20000, 30000)
const KINDS := ["wet_copper_works", "fire_refinery", "electrolytic_refinery", "copper_smelter_works"]
const SHOTS := 8
var checks := 0
var failures := 0
var output := ""
var shots: Array[String] = []
var sandbox: Node
var region: Node


func _initialize() -> void:
	run.call_deferred()


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		push_error("FAIL: MET2S2 " + message)
		print("FAIL: MET2S2 " + message)
	return value


func settle(frames: int = 6) -> void:
	for _i in frames:
		await process_frame


func screen(scene: String) -> void:
	check(change_scene_to_file("res://scenes/%s.tscn" % scene) == OK, "navigate " + scene)
	await settle(12)


func scroll_top_to(control: Control) -> void:
	var scroll: Node = control.get_parent()
	while scroll != null and not scroll is ScrollContainer:
		scroll = scroll.get_parent()
	await settle()
	if scroll != null:
		var box := scroll as ScrollContainer
		box.scroll_vertical = maxi(0, box.scroll_vertical + int(control.global_position.y - box.global_position.y) - 6)
	await settle()


func shot(file_name: String) -> void:
	if output.is_empty(): return
	if DisplayServer.get_name() == "headless": return
	await settle(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	shots.append(file_name)
	print("MET2S2 capture: ", file_name)


func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	for child: Node in node.get_children(): text += visible_text(child)
	return text


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d MET2S2 screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER MET2S2 checks=%d failures=%d" % [checks, failures])
	if failures == 0: print("MET2S2 PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


func choose(control: OptionButton, data: Variant) -> void:
	for index in control.item_count:
		if control.get_item_metadata(index) == data:
			control.select(index)
			return


func fixture() -> Dictionary:
	var file := FileAccess.open(FIXTURE, FileAccess.READ)
	if file == null: return {}
	var parsed: Variant = JSON.parse_string(file.get_as_text())
	return parsed if parsed is Dictionary else {}


func run() -> void:
	var args := OS.get_cmdline_user_args()
	output = args[0] if not args.is_empty() else ""
	root.size = Vector2i(1280, 720)
	WorksPanelScript = load("res://scripts/works_panel.gd")
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	names_and_texts()
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): finish(); return
	sandbox.background_compute = false
	if not check(sandbox.borrow_loan("long").get("ok", false), "a long loan"): finish(); return
	for kind in ["medium", "short"]:
		sandbox.borrow_loan(kind)
	check(sandbox.session.call("fixture_credit_in", region.session, 20000000).get("ok", false), "funds for the four works")
	if not check(W3.survey_parties(sandbox, [4, 5, 6]), "survey parties"): finish(); return
	check(sandbox.establish_base(2, "factory_site").get("ok", false), "factory site in region 2")
	check(sandbox.establish_base(3, "factory_site").get("ok", false), "factory site in region 3")
	await works_flow()
	await readings_flow()
	await location_flow()
	finish()


# --- names, texts and marks --------------------------------------------------

func names_and_texts() -> void:
	var names := {"wet_copper_works": "湿式銅工場", "fire_refinery": "火の精錬所", "electrolytic_refinery": "電解精錬所", "copper_smelter_works": "銅の製錬所（乾式）"}
	for kind: String in KINDS:
		check(WorksPanelScript.kind_name(kind) == names[kind], "the name of " + kind)
		check(WorksPanelScript.KINDS.has(kind) and WorksPanelScript.KIND_DESCRIPTION_KEYS.has(kind) and WorksPanelScript.RATE_KEYS.has(kind), "the form knows " + kind)
		check(tr(str(WorksPanelScript.KIND_DESCRIPTION_KEYS[kind])) != str(WorksPanelScript.KIND_DESCRIPTION_KEYS[kind]), "the description of " + kind)
	check(tr("works.copper.description.wet_copper_works") == "酸化銅の鉱石を薄い硫酸で浸出し、液に鉄くずを入れてセメント銅を沈めます。", "the wet works' description")
	check(tr(WorksPanelScript.RATE_KEYS["wet_copper_works"]) == "1 日に浸出する鉱石 %s t" and tr(WorksPanelScript.RATE_KEYS["fire_refinery"]) == "1 日に精製する銅 %s t" and tr(WorksPanelScript.RATE_KEYS["electrolytic_refinery"]) == "1 日に精製する銅 %s t" and tr(WorksPanelScript.RATE_KEYS["copper_smelter_works"]) == "1 日に処理する鉱石 %s t", "the amounts' texts")
	var items := {"cement_copper": "セメント銅", "anode_copper": "陽極銅", "blister_copper": "粗銅", "refined_copper": "精製した銅", "anode_slime": "陽極の泥", "bluestone": "胆礬（硫酸銅）", "nickel_vitriol": "ニッケル礬（硫酸ニッケル）"}
	for item: String in items: check(WorksPanelScript.item_name(item) == items[item], "the warehouse names " + item)
	# The legend ends with the four marks, each the form's.
	var legend := tr("works.legend")
	check(legend.ends_with("▢ 湿式銅工場　◫ 火の精錬所　⊠ 電解精錬所　◊ 銅の製錬所（乾式）　▧ 銀の精錬所"), "the legend's copper marks")
	# The market names and the sales.
	check(tr("works.market_item.refined_copper") == "精製した銅" and tr("works.market_item.bluestone") == "胆礬", "the markets' names")
	var inventory_script: GDScript = load("res://scripts/regional_inventory.gd")
	check(inventory_script.PETROLEUM_WARES.has("refined_copper") and inventory_script.PETROLEUM_WARES.has("bluestone"), "the two markets are the inventory's")
	check(tr("regional_inventory.copper_sale.heading_refiner") == "外の精錬所に売る" and tr("regional_inventory.copper_sale.heading_slime") == "陽極の泥を商人に売る", "the sales' headings")
	check(tr("regional_inventory.copper_sale.note_refiner") == "含まれる銅から精錬の差し引きを引いた値段で買い取られます。1 日に売れる量には上限があり、多く売るほど値段が下がります。" and tr("regional_inventory.copper_sale.note_slime") == "含まれる銀と金の値打ちの一部で買い取られます。", "the sales' notes")
	# The refusals in words.
	var refusals := {"no_cement_copper": "倉庫にセメント銅がありません。", "no_blister_copper": "倉庫に粗銅がありません。", "no_refined_copper": "倉庫に精製した銅がありません。", "no_bluestone": "倉庫に胆礬がありません。", "no_anode_slime": "倉庫に陽極の泥がありません。", "no_acid_works_here": "同じ場所に、ガスを受ける硫酸の工場がありません。", "invalid_gas_route": "反射炉のガスは送れません。"}
	for code: String in refusals:
		check(WorksPanelScript.error_text({"error": {"kind": "works", "code": code}}) == refusals[code], "the refusal " + code)
	# The stop reasons in the designed words.
	var reasons := {"no_anode_copper": "倉庫に陽極銅がないため、止まっています。", "no_pig_iron": "倉庫に鉄くずがないため、止まっています。", "no_sand": "倉庫に珪砂がないため、止まっています。"}
	var cu_kinds := {"no_anode_copper": "electrolytic_refinery", "no_pig_iron": "wet_copper_works", "no_sand": "copper_smelter_works"}
	var more := {"no_copper_charge": ["fire_refinery", "倉庫にセメント銅も粗銅もないため、止まっています。"], "flux_out_of_reach": ["copper_smelter_works", "この鉄の融剤では、どの比でもスラグを流せる組成にできません。珪酸の少ない鉄の融剤（焼鉱など）を使ってください。"], "furnace_out_of_range": ["copper_smelter_works", "この装入は、模型で計算できる範囲の外です。鉱石と融剤を見直してください。"]}
	for code: String in more:
		var label_class := "WarningLabel" if code == "furnace_out_of_range" else "MutedLabel"
		check(WorksPanelScript.reason_lines({"status": "stopped", "reason": code, "kind": more[code][0]}, 3) == [[more[code][1], label_class]], "the stop reason " + code)
	for code: String in reasons:
		check(WorksPanelScript.reason_lines({"status": "stopped", "reason": code, "kind": cu_kinds[code]}, 3) == [[reasons[code], "MutedLabel"]], "the stop reason " + code)
	# The location comparison's texts.
	check(tr("location_study.build_controls.copper_wet") == "セメント銅（湿式）" and tr("location_study.build_controls.copper_electrolytic") == "精製した銅（電解精錬）" and tr("location_study.build_controls.copper_dry") == "粗銅（乾式）", "the routes' names")
	check(tr("location_study.build_details.copper_button_wet") == "この場所に湿式銅工場を建てる" and tr("location_study.build_details.copper_button_electrolytic") == "この場所に電解精錬所を建てる" and tr("location_study.build_details.copper_button_dry") == "この場所に銅の製錬所を建てる", "the build buttons")
	check(tr("location_study.wet_copper.note") == "硫酸と鉄くずは、都市の市場で買ったときの値段で数えています。", "the wet copper's note")


# --- the works ---------------------------------------------------------------

## The test planet's (seed 8141) arid plateau: the atacamite and the chalcopyrite deposits,
## its city.
const ATACAMITE := Vector2(23750, 7500)
const CHALCOPYRITE := Vector2(21750, 7250)
const ARID_CITY := Vector2(20000, 30000)
var works_ids := {}
var arid_view: Control
var upkeep := {}


func works_flow() -> void:
	var session: RefCounted = sandbox.session
	check(W3.finish_expeditions(sandbox, [5, 6]), "the reports of regions 5 and 6 arrive")
	check(sandbox.establish_base(6, "factory_site").get("ok", false), "factory site in region 6")
	check(region.set_region(6).get("ok", false), "show region 6")
	var due := 0
	for at: Vector2 in [ATACAMITE, CHALCOPYRITE]:
		var surveyed: Dictionary = region.survey(at)
		if not check(surveyed.get("ok", false), "the deposit at %s is surveyed %s" % [at, JSON.stringify(surveyed)]): return
		due = maxi(due, int(surveyed.due_day))
	check(W2.advance_until(sandbox, due + 1), "the survey reports arrive")
	region.refresh_view()
	# The four works of the form, built at the plateau's city.
	await screen("region_map")
	arid_view = current_scene
	arid_view.set_mode("resources")
	arid_view.select_position(ARID_CITY)
	await settle()
	var panel: VBoxContainer = arid_view.works_panel
	var works_script: GDScript = panel.get_script()
	for code: String in KINDS:
		choose(panel.kind_choice, code)
		panel.kind_choice.item_selected.emit(panel.kind_choice.selected)
		await settle()
		check(panel.kind_note.text == tr(works_script.KIND_DESCRIPTION_KEYS[code]) and panel.form.visible, "the form of " + code)
		check(not panel.quote.is_empty() and str(panel.quote.get("kind", "")) == code, "the estimate of " + code + " " + panel.quote_error.text)
		var built: Dictionary = panel.build()
		if not check(built.get("ok", false), "the " + code + " is built " + JSON.stringify(built.get("error", {}))): return
		works_ids[code] = int(built.works_id)
		for w: Dictionary in session.call("works_in", region.session, 6).get("works", []):
			if int(w.works_id) == int(built.works_id): upkeep[code] = int(w.get("upkeep_per_day", 0))
		check(int(upkeep.get(code, 0)) > 0, "the upkeep of " + code + " is counted: " + str(upkeep.get(code)))
	# Days of running: the warehouse is empty, so each works stops with its reason in words.
	check(sandbox.advance_days(2).get("ok", false), "two days")
	var read: Dictionary = session.call("works_in", region.session, 6)
	var by_kind := {}
	for w: Dictionary in read.get("works", []): by_kind[str(w.kind)] = w
	for code: String in KINDS:
		check(by_kind.has(code), "the works " + code + " is listed")
		if not by_kind.has(code): continue
		var lines: Array = works_script.reason_lines(by_kind[code], 3)
		print("MET2S2 ", code, " reason=", by_kind[code].get("reason"), " lines=", lines)
		check(not lines.is_empty() and str(lines[0][0]) != "" and str(by_kind[code].get("status", "")) != "working", "the works " + code + " says why it stops: " + str(by_kind[code].get("reason")))
	# The electrolytic refinery's blister purchase and the smelter's settings.
	var refinery := int(works_ids["electrolytic_refinery"])
	check(session.call("set_electrolytic_blister_purchase_in", region.session, 6, refinery, true).get("ok", false), "the blister purchase is set")
	var after := {}
	for w: Dictionary in session.call("works_in", region.session, 6).get("works", []):
		if int(w.works_id) == refinery: after = w
	check(bool(after.get("electrolytic", {}).get("buy_blister", false)), "the purchase is read back " + str(after.get("electrolytic")))
	var smelter := int(works_ids["copper_smelter_works"])
	var gas: Dictionary = session.call("set_copper_smelter_in", region.session, 6, smelter, "iron_ore", "calculated", 0.0, true, false)
	check(not gas.get("ok", true) and works_script.error_text(gas) == "同じ場所に、ガスを受ける硫酸の工場がありません。", "a gas route without an acid works is refused in words: " + str(gas))
	var set_ok: Dictionary = session.call("set_copper_smelter_in", region.session, 6, smelter, "cinder", "fixed", 0.4, false, false)
	check(set_ok.get("ok", false), "the flux and the air are set " + JSON.stringify(set_ok.get("error", {})))
	for w: Dictionary in session.call("works_in", region.session, 6).get("works", []):
		if int(w.works_id) == smelter: after = w
	var state: Dictionary = after.get("copper_smelter", {})
	check(str(state.get("iron_flux", "")) == "cinder" and str(state.roast_air.mode) == "fixed" and is_equal_approx(float(state.roast_air.ratio), 0.4), "the settings are read back " + str(state))
	var bad: Dictionary = session.call("set_copper_smelter_in", region.session, 6, smelter, "iron_ore", "fixed", -1.0, false, false)
	check(not bad.get("ok", true), "a negative air ratio is refused " + str(bad))
	check(session.call("set_copper_smelter_in", region.session, 6, smelter, "iron_ore", "calculated", 0.0, false, false).get("ok", false), "back to the calculated air")
	# The refusals of the sales with an empty warehouse, in words.
	for entry: Array in [["cement_copper", "倉庫にセメント銅がありません。"], ["blister_copper", "倉庫に粗銅がありません。"], ["anode_slime", "倉庫に陽極の泥がありません。"]]:
		var quote: Dictionary = session.call("quote_copper_sale_in", region.session, 6, entry[0], 100.0)
		check(not quote.get("ok", true) and works_script.error_text(quote) == entry[1], "the quote of " + entry[0] + " is refused in words: " + str(quote))
		var sold: Dictionary = session.call("sell_copper_item_in", region.session, 6, entry[0], 100.0)
		check(not sold.get("ok", true) and works_script.error_text(sold) == entry[1], "the sale of " + entry[0] + " is refused in words")
	for entry: Array in [["refined_copper", "倉庫に精製した銅がありません。"], ["bluestone", "倉庫に胆礬がありません。"]]:
		var quote: Dictionary = session.call("quote_ware_in", region.session, 6, entry[0])
		check(not quote.get("ok", true) and works_script.error_text(quote) == entry[1], "the market of " + entry[0] + " answers in words: " + str(quote))
	# The items of the trade (as arrived from another region): the sale goes through.
	for entry: Array in [["cement_copper", 300.0], ["blister_copper", 200.0], ["anode_copper", 100.0]]:
		check(session.call("fixture_receive_copper_item_in", region.session, 6, entry[0], entry[1]).get("ok", false), "the warehouse holds " + entry[0])
	arid_view.inventory.refresh()
	await settle()
	var inventory_text := visible_text(arid_view.inventory)
	check(inventory_text.contains("外の精錬所に売る") and inventory_text.contains("含まれる銅から精錬の差し引きを引いた値段で買い取られます。"), "the sale to the outside refiners is offered")
	check(arid_view.inventory.find_child("WarehouseSell_cement_copper", true, false) != null and arid_view.inventory.find_child("WarehouseSell_blister_copper", true, false) != null, "the sale buttons")
	for token in ["%s", "%d", "RUST_", "works.item."]:
		check(not inventory_text.contains(token), "no internal text " + token + " in the warehouse")
	check(not inventory_text.contains("TODO"), "no TODO text on the warehouse screen")
	var sell_button: Control = arid_view.inventory.find_child("WarehouseSell_cement_copper", true, false)
	if sell_button != null: await scroll_top_to(sell_button)
	await shot("met2s2-market.png")
	var funds_before := float(sandbox.state().funds)
	var sale: Dictionary = arid_view.inventory.sell_copper_item("cement_copper", 300.0)
	check(sale.get("ok", false) and float(sale.mass_kg) > 0.0 and float(sale.mass_kg) <= 300.0, "the cement copper is sold " + JSON.stringify(sale))
	check(arid_view.inventory.status.text.contains("セメント銅"), "the sale is told in words: " + arid_view.inventory.status.text)
	await settle()
	check(float(sandbox.state().funds) >= funds_before, "the funds do not fall by a sale")


# --- the readings of real days (the fixture) --------------------------------

func readings_flow() -> void:
	var views := fixture()
	if not check(views.has("wet_copper") and views.has("fire_refinery") and views.has("electrolytic") and views.has("copper_smelter") and views.has("copper_smelter_gas"), "the fixture holds the real days of the four works"): return
	var theme: Theme = load("res://themes/instrument.tres")
	var host := PanelContainer.new()
	host.name = "ReadingsHost"
	host.theme = theme
	# The region map's right column (x 968..1268, as the lead works' details).
	host.position = Vector2(968, 186)
	host.custom_minimum_size = Vector2(300, 0)
	host.size = Vector2(300, 0)
	root.add_child(host)
	# The settings and the last days' records, in the shapes of `works_in`.
	var cases := [
		["wet_copper_works", "wet_copper", {}, "met2s2-wet-readings.png"],
		["fire_refinery", "fire_refinery", {}, "met2s2-fire-readings.png"],
		["electrolytic_refinery", "electrolytic", {"electrolytic": {"buy_blister": true}}, "met2s2-electrolytic-readings.png"],
		["copper_smelter_works", "copper_smelter_gas", {"copper_smelter": {"iron_flux": "iron_ore", "roast_air": {"mode": "calculated"}, "gas_route": {"roaster": true, "converter": true}, "last_slag": []}}, "met2s2-smelter-readings.png"],
	]
	for entry: Array in cases:
		var kind := str(entry[0])
		var record: Dictionary = views[str(entry[1])]
		var key := str(entry[1]).trim_suffix("_gas")
		var works := {"works_id": 41, "kind": kind, "x_m": 20000, "z_m": 30000, "t_per_day": 10.0, "status": "working", "reason": null, "last": {"day": 3, "outputs_t": {}, "input_t": 0.0}}
		works.last[key] = record
		works.last["wages_silver"] = int(record.get("wages_silver", 0))
		works.last["haul_silver"] = int(record.get("haul_silver", 0))
		works["upkeep_per_day"] = int(upkeep.get(kind, 0))
		works.merge(entry[2])
		for child in host.get_children(): child.queue_free()
		var details := VBoxContainer.new()
		details.name = "ReadingsDetails"
		details.add_theme_constant_override("separation", 6)
		host.add_child(details)
		WorksPanelScript.add_details(details, works, {}, 6)
		await settle(4)
		var text := visible_text(details)
		print("MET2S2 readings ", kind, ": ", text.replace("\n", " | "))
		for token in ["TODO", "%s", "%d", "RUST_", "works."]:
			check(not text.contains(token), "no internal text " + token + " in the readings of " + kind)
		check(text.contains("1 日の費用 %s 銀" % Bar.grouped(str(int(record.get("wages_silver", 0)) + int(record.get("haul_silver", 0)) + int(upkeep.get(kind, 0))))) and int(record.get("wages_silver", 0)) > 0, "the daily cost of " + kind + " counts the wages: " + text)
		var t: Callable = WorksPanelScript.tonnes
		match kind:
			"wet_copper_works":
				check(text.contains(tr("works.copper.wet.cement") % [t.call(float(record.cement_t)), "%.1f" % float(record.cement_copper_percent)]), "the cement copper line")
				check(text.contains(tr("works.copper.wet.acid") % t.call(float(record.acid_t))) and text.contains(tr("works.copper.wet.iron") % t.call(float(record.iron_t))), "the acid and scrap iron lines")
				check(text.contains(tr("works.copper.wet.river") % Bar.mass_number(float(record.copper_to_river_kg))), "the copper to the river line")
				check(float(record.cement_copper_percent) > 30.0 and float(record.cement_copper_percent) < 80.0, "the cake's copper is the model's, between 30 and 80 %%: %s" % record.cement_copper_percent)
			"fire_refinery":
				check(text.contains(tr("works.copper.fire.anode") % t.call(float(record.anode_t))), "the anode copper line")
				check(text.contains(tr("works.copper.fire.slag") % [t.call(float(record.slag_t)), Bar.mass_number(float(record.copper_in_slag_kg))]), "the slag line")
				check(text.contains(tr("works.copper.fire.coal") % t.call(float(record.coal_t))), "the coal line")
			"electrolytic_refinery":
				check(text.contains(tr("works.copper.elec.refined") % t.call(float(record.refined_t))) and text.contains(tr("works.copper.elec.slime") % Bar.mass_number(float(record.slime_kg))) and text.contains(tr("works.copper.elec.bluestone") % Bar.mass_number(float(record.bluestone_kg))), "the refined copper, slime and bluestone lines")
				check(text.contains(tr("works.copper.elec.kwh") % Bar.mass_number(float(record.kwh))) and text.contains(tr("works.copper.elec.volts") % ("%.2f" % float(record.voltage_v))), "the direct current and the voltage lines")
				check(details.find_child("WorksCuBuy_41", true, false) is CheckBox and (details.find_child("WorksCuBuy_41", true, false) as CheckBox).button_pressed and text.contains(tr("works.copper.buy_blister")), "the blister purchase switch")
				check(text.contains(tr("works.copper.note_slime")), "the slime note")
			"copper_smelter_works":
				check(text.contains(tr("works.copper.smelter.blister") % t.call(float(record.blister_t))) and text.contains(tr("works.copper.smelter.matte") % [t.call(float(record.matte_t)), "%.1f" % float(record.matte_grade_percent)]), "the blister and matte lines")
				check(text.contains(tr("works.copper.smelter.so2") % ["%.3f" % float(record.so2_t), "%.3f" % float(record.so2_sent_t), "%.3f" % float(record.so2_air_t)]), "the SO2 line")
				check(text.contains("硫酸の工場へ送りました") and text.contains("反射炉のガスは薄いので、大気へ出しています"), "the gas sentences")
				check(text.contains(tr("works.copper.gas_roaster")) and text.contains(tr("works.copper.gas_converter")) and text.contains(tr("works.copper.iron_flux")) and text.contains(tr("works.copper.roast_air")), "the settings' headings")
				check(text.contains("硫酸の工場へ送れるのは、SO₂ が 4 % 以上の焙焼炉と転炉のガスだけです（Lunge（1903）の記録）。") and text.contains("炉の熱は計算していません。燃料は操業の記録の比で使います。"), "the smelter's notes")
				check(details.find_child("WorksCu_41Flux", true, false) != null and details.find_child("WorksCu_41Apply", true, false) != null, "the smelter's settings are laid out")
		await shot(str(entry[3]))
	host.queue_free()


func location_flow() -> void:
	# The supplies surveyed and analysed (a test shortcut, as the planet crate's site tests do),
	# so the comparisons show costs.
	check(sandbox.establish_base(5, "factory_site").get("ok", false), "factory site in region 5")
	for entry: Array in [[2, false], [3, true], [5, false], [6, false]]:
		var done: Dictionary = sandbox.session.call("fixture_survey_all_in", region.session, int(entry[0]), bool(entry[1]))
		check(done.get("ok", false), "region %d surveyed and analysed %s" % [entry[0], JSON.stringify(done)])
	check(region.set_region(6).get("ok", false), "region 6 again")
	await screen("location_study")
	var study: Control = current_scene
	var notes := {"wet_copper_works": "location_study.wet_copper.note", "electrolytic_refinery": "location_study.copper_refinery.note", "copper_smelter_works": "location_study.dry_copper.note"}
	var per_t := {"wet_copper_works": "セメント銅 1 t あたり", "electrolytic_refinery": "精製した銅 1 t あたり", "copper_smelter_works": "粗銅 1 t あたり"}
	var buttons := {"wet_copper_works": "この場所に湿式銅工場を建てる", "electrolytic_refinery": "この場所に電解精錬所を建てる", "copper_smelter_works": "この場所に銅の製錬所を建てる"}
	var shot_names := {"wet_copper_works": "met2s2-location-wet.png", "electrolytic_refinery": "met2s2-location-electrolytic.png", "copper_smelter_works": "met2s2-location-dry.png"}
	for code: String in ["wet_copper_works", "electrolytic_refinery", "copper_smelter_works"]:
		var found := false
		for index in study.route.item_count:
			if str(study.route.get_item_metadata(index)) == code:
				found = true
				study.route.select(index)
				study._sync_route()
				if code == "electrolytic_refinery": choose(study.elec_power, "steam")
				study.refresh()
				await settle()
		check(found, "the route " + code)
		var band: String = study.notice.text
		check(band.get_slice(" ／ ", 2) == per_t[code], "the band names " + per_t[code] + ": " + band)
		var copper_button := study.find_child("LocationCopperBuild", true, false) as Button
		check(copper_button != null and copper_button.visible and copper_button.text == buttons[code], "the build button of " + code)
		var shown := visible_text(study)
		print("MET2S2 comparison ", code, " selected=", JSON.stringify(study.selected()).left(400), " energy=", study.energy.text, " recovery=", study.recovery_note.text, " legend=", study.legend.text)
		for token in ["TODO", "%s", "%d", "RUST_", "location_study."]:
			check(not shown.contains(token), "no internal text " + token + " in " + code)
		check(not shown.contains(tr("location_study.render_stage.recovery_estimate").get_slice("：", 0)) and not shown.contains(tr("location_study.build_controls.knowledge_text")), code + " shows nothing of the ammonia or the limestone report check")
		var selected: Dictionary = study.selected()
		if selected.has("total_cost_per_t"):
			check(study.energy.text.begins_with(per_t[code]) and study.energy.text.contains(tr(notes[code])), code + " shows its unit and its note: " + study.energy.text)
		else:
			var reasons := ["この地点の鉄の融剤では、スラグを流せる組成にできません。", "銅の費用は、鉱石と融剤を分析するまで見積もれません。", "この地点の水車では、直流が足りません。", "川の落差と流量のある地点ではありません。", "道が届いていません。", "石炭が届きません。", "鉱石が届きません。"]
			check(reasons.any(func(r: String): return study.legend.text == r or study.recovery_note.text == r), code + " says why there is no cost: " + study.legend.text + " / " + study.recovery_note.text)
		if code == "copper_smelter_works":
			check(selected.has("iron_groups") and selected.has("copper_works"), "the dry copper comparison has a cost: " + JSON.stringify(selected).left(300))
			print("MET2S2 priced band=", band, " energy=", study.energy.text.replace("\n", " | "))
		await shot(shot_names[code])
	# The build button takes its works to the map.
	var request: Dictionary = study.request_copper_build() if not study.selected().is_empty() else {}
	check(request.is_empty() or str(request.get("kind", "")) == "copper_smelter_works", "the build request names the works")
