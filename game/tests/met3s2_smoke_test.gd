extends SceneTree
## MET3S-2 (docs/process/MET3-screens.md): the silver refinery's, the mint's and the location
## comparison's screens through the screens only. The refinery's name, form, build, settings,
## readings of real days and stop reasons in words, the silver bullion sale to the mint (the day's
## room), the litharge market and the poor lead's sale, the names of the items, the mark of the
## map, and the location comparison "銀地金" (not assayed: no cost; assayed: the cost per kg of
## silver bullion). With an output directory argument, saves the docs/godot/met3s2-*.png
## screenshots.
const W2 = preload("res://tests/w2_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
## The hills' galena deposit (test planet, seed 8141), their coal and city.
const GALENA := Vector2(29750, 22500)
const HILLS_COAL := Vector2(12500, 30000)
const HILLS_CITY := Vector2(20000, 30000)
const SHOTS := 5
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
		push_error("FAIL: MET3S2 " + message)
		print("FAIL: MET3S2 " + message)
	return value


func settle(frames: int = 6) -> void:
	for _i in frames:
		await process_frame


func screen(scene: String) -> void:
	check(change_scene_to_file("res://scenes/%s.tscn" % scene) == OK, "navigate " + scene)
	await settle(12)


## Scroll so that `control` is at the top of its scroll box (for the captures).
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
	print("MET3S2 capture: ", file_name)


func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	for child: Node in node.get_children(): text += visible_text(child)
	return text


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d MET3S2 screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER MET3S2 checks=%d failures=%d" % [checks, failures])
	if failures == 0: print("MET3S2 PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


func choose(control: OptionButton, data: Variant) -> void:
	for index in control.item_count:
		if control.get_item_metadata(index) == data:
			control.select(index)
			return


func run() -> void:
	var args := OS.get_cmdline_user_args()
	output = args[0] if not args.is_empty() else ""
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): finish(); return
	sandbox.background_compute = false
	if not check(sandbox.borrow_loan("long").get("ok", false), "a long loan"): finish(); return
	if not check(W3.survey_parties(sandbox, [4, 5, 6]), "survey parties"): finish(); return
	check(sandbox.establish_base(2, "factory_site").get("ok", false), "factory site in region 2")
	check(sandbox.establish_base(3, "factory_site").get("ok", false), "factory site in region 3")
	names_and_texts()
	await works_flow()
	finish()


# --- names, texts and marks --------------------------------------------------

func names_and_texts() -> void:
	var works_script: GDScript = load("res://scripts/works_panel.gd")
	check(works_script.kind_name("silver_refinery") == "銀の精錬所", "the name of the refinery")
	check(works_script.KINDS.has("silver_refinery") and works_script.KIND_DESCRIPTION_KEYS.has("silver_refinery") and works_script.RATE_KEYS.has("silver_refinery"), "the form knows the refinery")
	check(tr(str(works_script.KIND_DESCRIPTION_KEYS["silver_refinery"])) == "銀を含む粗鉛を鍋で冷やして結晶を分け（Pattinson）、銀の多い鉛を灰吹きして銀地金を得ます。電解精錬所の陽極の泥も、硫酸で煮て銅を除いてから灰吹きに足せます。", "the description")
	var items := {"silver_bullion": "銀地金", "litharge": "リサージ（酸化鉛）", "poor_lead": "貧鉛（銀の少ない鉛）", "cupel_hearth_lead": "炉床に吸われた鉛", "lead_skimmings": "鉛の浮き滓"}
	for item: String in items: check(works_script.item_name(item) == items[item], "the warehouse names " + item)
	var legend := tr("works.legend")
	check(legend.ends_with("◊ 銅の製錬所（乾式）　▧ 銀の精錬所"), "the legend's silver mark at the end")
	check(tr("works.market_item.litharge") == "リサージ" and tr("regional_inventory.litharge_market.incumbents_title") == "リサージ" and tr("regional_inventory.litharge_market.note_buyers") == "陶工・ガラス職人・絵具の職人が買います。", "the litharge market's words")
	check(tr("regional_inventory.mint_sale.heading") == "造幣局に売る" and tr("regional_inventory.mint_sale.note") == "造幣局は銀を通貨の平価（1 銀＝純銀 0.1392 g）で買います。1 日に買う量には上限があり、超えた分は買いません。" and tr("regional_inventory.mint_sale.room") == "今日の残り %s kg", "the mint's words")
	var inventory_script: GDScript = load("res://scripts/regional_inventory.gd")
	check(inventory_script.PETROLEUM_WARES.has("litharge"), "the litharge market is the inventory's")
	check(works_script.reason_lines({"status": "stopped", "reason": "no_raw_lead", "kind": "silver_refinery"}, 3) == [["倉庫に粗鉛がないため、止まっています。", "MutedLabel"]], "the stop reason: no raw lead")
	check(works_script.reason_lines({"status": "stopped", "reason": "no_fuel", "kind": "silver_refinery"}, 3) == [[tr("works.reason.no_fuel"), "MutedLabel"]], "the stop reason: no fuel (the works' own)")
	check(tr("works.silver.rate") == "1 日に処理する粗鉛 %s t" and tr("works.item.rich_lead") == "富鉛（銀の多い鉛）" and tr("works.silver.error.settings") == "設定が範囲の外です。値を見直してください。" and tr("works.silver.error.no_silver_bullion") == "倉庫に銀地金がありません。" and tr("works.silver.error.no_litharge") == "倉庫にリサージがありません。" and tr("works.silver.error.no_poor_lead") == "倉庫に貧鉛がありません。" and tr("regional_inventory.mint_sale.status") == "銀地金 %s kg を造幣局に売り、%s 銀を受け取りました（今日の残り %s kg）。" and tr("location_study.silver_bullion.no_coal") == "石炭を調べていないため、見積もれません。", "the eight sentences")
	check(tr("works.silver.reason.no_acid") == "倉庫に硫酸がないため、泥を煮られません。" and tr("works.silver.reason.no_slime") == "倉庫に陽極の泥がありません。" and tr("works.silver.reason.limit") == "銀が 2.25 % に達したので、これ以上の段は進めません。", "the other stops")
	check(tr("works.silver.note_poor_lead") == "Pattinson の段を重ねても、貧鉛には銀が少し残ります。" and tr("works.silver.note_litharge_price") == "リサージの値段は、1833 年の製錬所の書簡の、鉛との値段の比によります。" and tr("works.silver.note_slime") == "泥を硫酸で煮ると、銅は胆礬として倉庫に、ヒ素は液として捨てられます。", "the notes")
	check(tr("works.silver.steps") == "Pattinson の段の数 %d" and tr("works.silver.crystal_share") == "結晶にする割合 %d %%" and tr("works.silver.cupel") == "灰吹きをする" and tr("works.silver.reduce_litharge") == "リサージを鉛に戻す" and tr("works.silver.slime_share") == "陽極の泥を足す割合 %d %%" and tr("works.silver.boil_slime") == "泥を硫酸で煮てから足す", "the settings' words")
	check(tr("location_study.build_controls.silver_bullion") == "銀地金" and tr("location_study.build_details.silver_button") == "この場所に銀の精錬所を建てる" and tr("location_study.silver_bullion.per_kg") == "銀地金 1 kg あたり" and tr("location_study.silver_bullion.not_assayed") == "粗鉛の含銀量を分析するまで見積もれません。" and tr("location_study.silver_bullion.note") == "粗鉛は市の鉛の値段で数えています。泥の処理と造幣局の上限は入れていません。", "the comparison's words")
	check(tr("location_study.build_ui.notice_silver").ends_with(" ／ 銀地金 1 kg あたり"), "the band ends with the unit")


# --- the works ---------------------------------------------------------------

func works_flow() -> void:
	var session: RefCounted = sandbox.session
	check(region.set_region(3).get("ok", false), "show region 3")
	var galena_survey: Dictionary = region.survey(GALENA)
	var coal_survey: Dictionary = region.survey(HILLS_COAL)
	if not check(galena_survey.get("ok", false) and coal_survey.get("ok", false), "the galena and the coal are surveyed " + JSON.stringify(galena_survey)): return
	var due := maxi(int(galena_survey.due_day), int(coal_survey.due_day)) + 1
	check(W2.advance_until(sandbox, due), "the survey reports arrive")
	region.refresh_view()
	var mines: Array = []
	for at: Vector2 in [GALENA, HILLS_COAL]:
		var site: Dictionary = session.call("mine_site_in", region.session, 3, int(at.x), int(at.y))
		if not check(site.get("ok", false), "the deposit at %s %s" % [at, JSON.stringify(site.get("error", {}))]): return
		var mine: Dictionary = session.call("build_mine_in", region.session, 3, int(site.deposit_id), 2.0)
		if not check(mine.get("ok", false), "a mine at %s %s" % [at, JSON.stringify(mine.get("error", {}))]): return
		mines.append(int(mine.mine_id))
	session.call("set_mine_output_in", region.session, 3, int(mines[1]), "lots")
	check(sandbox.advance_days(2).get("ok", false), "two days of digging")
	for id: int in mines: session.call("move_mine_yard_in", region.session, 3, id)
	# The comparison, before any assay of the raw lead.
	await screen("location_study")
	var study: Control = current_scene
	var found := false
	for index in study.route.item_count:
		if str(study.route.get_item_metadata(index)) == "silver_bullion":
			found = true
			study.route.select(index)
			study._sync_route()
			study.refresh()
			await settle()
	if not check(found, "the silver bullion route is offered"): return
	check(study.notice.text == tr("location_study.build_ui.notice_silver") and study.notice.text.ends_with("銀地金 1 kg あたり"), "the band names 1 kg of silver bullion: " + study.notice.text)
	print("MET3S2 unassayed selected=", JSON.stringify(study.selected()).left(300), " legend=", study.legend.text)
	check(not study.selected().has("total_cost_per_t"), "without an assay no site has a cost")
	check(visible_text(study).contains("粗鉛の含銀量を分析するまで見積もれません。"), "the reason is told: not assayed")
	check(not study.silver_assay_record().get("found", true), "no 灰吹き of the furnace's bullion on the bench: no assay record")
	# The comparison with the player's assay (300 g per tonne).
	region.silver_assay_g_per_t = 300.0
	study.refresh()
	await settle()
	print("MET3S2 assayed selected=", JSON.stringify(study.selected()).left(400), " energy=", study.energy.text, " legend=", study.legend.text)
	check(study.selected().has("total_cost_per_t") and float(study.selected().total_cost_per_t) > 0.0 and bool(study.selected().get("unit_kg", false)), "an assayed raw lead has a cost per kg of silver: " + JSON.stringify(study.selected()).left(300))
	check(study.selected_total.text.ends_with(" 銀/kg"), "the total is per kg: " + study.selected_total.text)
	check(study.energy.text.begins_with("銀地金 1 kg あたり") and study.energy.text.contains("粗鉛は市の鉛の値段で数えています。泥の処理と造幣局の上限は入れていません。"), "the unit and the note: " + study.energy.text)
	check(study.energy.text.contains("損益分岐の含銀量 ") and study.energy.text.contains(" g/t（これより銀の多い粗鉛なら、銀の精錬で利益が出ます）"), "the break-even content: " + study.energy.text)
	check(study.result.get("after", {}).has("silver_assay") and study.energy.text.contains(tr("location_study.silver_bullion.assay_used").get_slice("%s", 0)), "the record used is shown: " + study.energy.text)
	await shot("met3s2-location-comparison.png")
	check(study.lead_build_button.visible and study.lead_build_button.text == "この場所に銀の精錬所を建てる", "the build button")
	# The works' forms in the map: a lead reverberatory works feeds the refinery's raw lead.
	await screen("region_map")
	var view: Control = current_scene
	view.set_mode("resources")
	view.select_position(HILLS_CITY)
	await settle()
	var panel: VBoxContainer = view.works_panel
	var works_script: GDScript = panel.get_script()
	var ids := {}
	for code: String in ["lead_reverberatory_works", "silver_refinery"]:
		choose(panel.kind_choice, code)
		panel.kind_choice.item_selected.emit(panel.kind_choice.selected)
		await settle()
		check(panel.kind_note.text == tr(works_script.KIND_DESCRIPTION_KEYS[code]) and panel.form.visible, "the form of " + code)
		check(not panel.quote.is_empty() and str(panel.quote.get("kind", "")) == code, "the estimate of " + code + " " + panel.quote_error.text)
		var built: Dictionary = panel.build()
		if not check(built.get("ok", false), "the " + code + " is built " + JSON.stringify(built.get("error", {}))): return
		ids[code] = int(built.works_id)
	var legend := tr("works.legend")
	check(legend.contains("▧ " + tr("works.name.silver_refinery")), "the legend's mark")
	await scroll_top_to(panel.kind_choice)
	await shot("met3s2-works-build.png")
	# Days of running: the reverberatory makes raw lead, the refinery works it.
	for _round in 3:
		check(sandbox.advance_days(3).get("ok", false), "three days")
		for id: int in mines: session.call("move_mine_yard_in", region.session, 3, id)
	var read: Dictionary = session.call("works_in", region.session, 3)
	var refinery := {}
	for w: Dictionary in read.get("works", []):
		if str(w.kind) == "silver_refinery": refinery = w
	check(not refinery.is_empty(), "the refinery is listed")
	print("MET3S2 refinery ", JSON.stringify(refinery).left(900))
	print("MET3S2 store ", JSON.stringify(read.get("store", [])))
	# The settings: written and read back; a wrong value is refused in words.
	var id := int(ids["silver_refinery"])
	var set_ok: Dictionary = session.call("set_silver_refinery_in", region.session, 3, id, 6, 0.6, true, true, 0.0)
	check(set_ok.get("ok", false), "the settings are set " + JSON.stringify(set_ok.get("error", {})))
	var after: Dictionary = {}
	for w: Dictionary in session.call("works_in", region.session, 3).get("works", []):
		if int(w.works_id) == id: after = w
	var settings: Dictionary = after.get("silver_refinery", {}).get("settings", {})
	check(int(settings.get("pattinson_steps", -1)) == 6 and is_equal_approx(float(settings.get("crystal_share", 0.0)), 0.6) and bool(settings.get("reduce_litharge", false)), "the settings are read back " + str(settings))
	var bad: Dictionary = session.call("set_silver_refinery_in", region.session, 3, id, 16, 0.6, true, false, 0.0)
	check(not bad.get("ok", true), "16 steps are refused")
	check(session.call("set_silver_refinery_in", region.session, 3, id, 8, 2.0 / 3.0, true, false, 0.0).get("ok", false), "back to the default settings")
	# The factory list: the form's settings, the readings and the notes.
	view.inventory.select_factory(id)
	await settle()
	check(view.inventory.find_child("WorksSilver_%d" % id + "Steps", true, false) != null and view.inventory.find_child("WorksSilver_%d" % id + "Cupel", true, false) != null and view.inventory.find_child("WorksSilver_%d" % id + "Apply", true, false) != null, "the settings are in the works' details")
	var shown := visible_text(view.inventory)
	print("MET3S2 details: ", shown.replace("\n", " | "))
	check(shown.contains("Pattinson の段の数") and shown.contains("結晶にする割合") and shown.contains("灰吹きをする") and shown.contains("リサージを鉛に戻す") and shown.contains("陽極の泥を足す割合") and shown.contains("泥を硫酸で煮てから足す"), "the settings' labels")
	check(shown.contains("Pattinson の段を重ねても、貧鉛には銀が少し残ります。") and shown.contains("リサージの値段は、1833 年の製錬所の書簡の、鉛との値段の比によります。") and shown.contains("泥を硫酸で煮ると、銅は胆礬として倉庫に、ヒ素は液として捨てられます。"), "the three notes")
	var last: Variant = after.get("last")
	var record: Variant = (last as Dictionary).get("silver_refinery") if last is Dictionary else null
	if check(record is Dictionary, "the refinery has run (a record of its last day): " + str(after.get("status")) + " " + str(after.get("reason"))):
		check(shown.contains("粗鉛の銀：未分析") and shown.contains("銀地金 ") and shown.contains(" kg/日") and shown.contains("リサージ ") and shown.contains("貧鉛 ") and shown.contains("石炭 "), "the readings")
		# The raw lead's silver is told nowhere before the player's assay.
		check(not shown.contains("ppm") and not shown.contains("g/t"), "no silver content is told")
	var readings: Control = view.inventory.find_child("WorksSilverRaw_%d" % id, true, false)
	if readings != null: await scroll_top_to(readings)
	await shot("met3s2-works-details.png")
	# The warehouse: the names, the mint and the poor lead.
	var items := {}
	for entry: Dictionary in session.call("works_in", region.session, 3).get("store", []): items[str(entry.item)] = float(entry.kg)
	print("MET3S2 warehouse ", JSON.stringify(items))
	if items.has("silver_bullion"):
		var room_node: Control = view.inventory.find_child("MintSaleRoom", true, false)
		check(room_node != null and (room_node as Label).text.begins_with("今日の残り ") and (room_node as Label).text.ends_with(" kg"), "the day's room is told: " + str((room_node as Label).text if room_node != null else ""))
		check(view.inventory.find_child("WarehouseSell_silver_bullion", true, false) != null and view.inventory.find_child("MintSaleHeading", true, false) != null and view.inventory.find_child("MintSaleNote", true, false) != null, "the mint's sale: heading, note, button")
		var heading: Control = view.inventory.find_child("MintSaleHeading", true, false)
		if heading != null: await scroll_top_to(heading)
		await shot("met3s2-mint.png")
		var sold: Dictionary = view.inventory.sell_silver_bullion(items["silver_bullion"])
		check(sold.get("ok", false) and float(sold.mass_kg) > 0.0 and int(sold.amount) > 0, "the bullion is sold to the mint " + JSON.stringify(sold).left(200))
		check(view.inventory.status.text.begins_with("銀地金 ") and view.inventory.status.text.contains(" kg を造幣局に売り、") and view.inventory.status.text.contains("（今日の残り ") and not view.inventory.status.text.contains("TODO"), "the sale's sentence: " + view.inventory.status.text)
	else:
		check(false, "the refinery made silver bullion")
	if items.has("litharge"):
		var market_title: Control = view.inventory.find_child("LithargeIncumbentsTitle", true, false)
		check(market_title != null and view.inventory.find_child("WarehouseSell_litharge", true, false) != null, "the litharge market and its sale button")
		check(visible_text(view.inventory).contains("陶工・ガラス職人・絵具の職人が買います。"), "the litharge market's note")
		if market_title != null: await scroll_top_to(market_title)
		await shot("met3s2-litharge.png")
	else:
		check(false, "the refinery made litharge")
	if items.has("poor_lead"):
		check(view.inventory.find_child("WarehouseSell_poor_lead", true, false) != null, "the poor lead's sale button")
	finish_check_text(view)


func finish_check_text(view: Control) -> void:
	var text := visible_text(view.inventory)
	check(not text.contains("RUST_") and not text.contains("works.silver"), "no raw key is shown")
