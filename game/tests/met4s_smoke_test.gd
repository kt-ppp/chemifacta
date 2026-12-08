extends SceneTree
## MET4S (docs/process/MET4S.md): the zinc tab of the metallurgy screen, the zinc smelter, the
## silver refinery's Parkes route and the zinc market through the screens. With an output
## directory argument, saves the docs/godot/met4s-*.png screenshots.
const W2 = preload("res://tests/w2_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
const BenchMenu = preload("res://tests/bench_menu.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
## The default seed of a new game; the points are those of its region 3.
const REGION_SEED := 8141
const GALENA := Vector2(29750, 22500)
const HILLS_COAL := Vector2(12500, 30000)
const HILLS_CITY := Vector2(20000, 30000)
const SHOTS := 6
## The hills' zinc blende deposit (FIX6: 750 m south of the uranium deposit it lay under).
const BLENDE := Vector2(30000, 20500)
var checks := 0
var failures := 0
var output := ""
var shots: Array[String] = []
var sandbox: Node
var region: Node
var workspace: Node
var PanelWork: GDScript


func _initialize() -> void:
	run.call_deferred()


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		push_error("FAIL: MET4S " + message)
		print("FAIL: MET4S " + message)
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
	print("MET4S capture: ", file_name)


func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	for child: Node in node.get_children(): text += visible_text(child)
	return text


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d MET4S screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER MET4S checks=%d failures=%d" % [checks, failures])
	if failures == 0: print("MET4S PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


func choose(control: OptionButton, data: Variant) -> void:
	for index in control.item_count:
		if control.get_item_metadata(index) == data:
			control.select(index)
			return


## The panel's source with the item text beginning with `name`.
func pick(panel: Control, name: String) -> bool:
	var sources: OptionButton = panel.sources
	for index in sources.item_count:
		if sources.get_item_text(index).begins_with(name):
			sources.select(index)
			panel._render_source()
			return true
	return false


## Requests the drafted work and passes the days to its result.
func deliver(panel: Control, what: String) -> bool:
	var response: Dictionary = panel.request_draft()
	if not check(response.get("ok", false), what + " is requested " + str(panel.status.text)): return false
	var job: Dictionary = PanelWork.pending("metallurgy")
	if not job.is_empty():
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), what + " days pass")
	panel.refresh()
	await settle(4)
	return check(PanelWork.pending("metallurgy").is_empty(), what + " has arrived")


func run() -> void:
	var args := OS.get_cmdline_user_args()
	output = args[0] if not args.is_empty() else ""
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	workspace = root.get_node("NotebookWorkspace")
	PanelWork = load("res://scripts/research_panel_work.gd")
	if not check(sandbox.start_new(123, null, REGION_SEED).get("ok", false), "new sandbox"): finish(); return
	sandbox.background_compute = false
	sandbox.research_time = true
	if not check(sandbox.borrow_loan("long").get("ok", false), "a long loan"): finish(); return
	if not check(W3.survey_parties(sandbox, [4, 5, 6]), "survey parties"): finish(); return
	check(sandbox.establish_base(3, "factory_site").get("ok", false), "factory site in region 3")
	await bench_flow()
	sandbox.research_time = false
	await works_flow()
	finish()


## Weighs `grams` of the source named `name`, runs `kind` on it and passes the days.
func operate(panel: Control, name: String, grams: float, kind: String) -> bool:
	if not check(pick(panel, name), "listed: " + name): return false
	panel.grams.value = grams
	panel.weigh()
	check(panel.lead_step(kind).get("draft", false), kind + " joins the draft")
	return await deliver(panel, kind)


func zn(key: String) -> String:
	return tr("metallurgy_panel.zn." + key)


func bench_flow() -> void:
	await screen("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.choose(bench, "OpenMetallurgy"), "the metallurgy screen opens from the menu")
	await settle()
	var panel: Control = bench.find_child("MetallurgyPanel", true, false)
	if not check(panel != null, "the panel opens"): return
	check(panel.operation_tabs.get_tab_title(1) == "亜鉛" and panel.operation_tabs.current_tab == 0, "the zinc tab is beside the older items")
	check(not (panel.find_child("RoastZinc", true, false) as Control).is_visible_in_tree(), "the zinc items wait on their tab")
	panel.operation_tabs.current_tab = 1
	await settle()
	check((panel.find_child("RoastZinc", true, false) as Control).is_visible_in_tree() and not (panel.find_child("FireLead", true, false) as Control).is_visible_in_tree(), "the tab shows the zinc items only")
	var text := visible_text(panel)
	check(text.contains("亜鉛の鉱石を焼いて酸化物にし、炭と一緒にレトルトで熱して"), "the tab's description")
	for entry: Array in [["RoastZinc", "鉱石を焙焼する"], ["DistilZinc", "レトルトで蒸留する"], ["AssayZinc", "亜鉛を分析する"], ["ParkesDesilver", "亜鉛で銀を集める"], ["DistilZincCrust", "泡から亜鉛を蒸留する"], ["DezincLead", "鉛から亜鉛を除く"]]:
		var button := panel.find_child(str(entry[0]), true, false) as Button
		check(button != null and button.text == str(entry[1]), "the button " + str(entry[0]))
	for hazard: String in ["zinc_vapour", "carbon_monoxide", "lead_fume", "sulfur_dioxide"]:
		check(text.contains(zn("hazard." + hazard)), "the hazard " + hazard)
	check(not panel.zinc_line.visible, "no zinc fraction before an assay")
	for token in ["met-", "material.", "metallurgy_panel.", "RUST_", "%s", "%d", "{", "zinc-"]:
		check(not text.contains(token), "no internal text " + token)
	for name: String in ["閃亜鉛鉱", "品位の低い閃亜鉛鉱", "菱亜鉛鉱", "亜鉛の地金", "銀を含む粗鉛"]:
		check(pick(panel, name), "the stock " + name)
	for action: String in ["roast_zinc", "distil_zinc", "assay_zinc", "parkes", "distil_crust", "dezinc"]:
		check(SavedText.WORK_ACTIONS.has(action), "the action is named for the notebook: " + action)
	await shot("met4s-bench-tab.png")
	if not await operate(panel, "閃亜鉛鉱", 100.0, "roast_zinc"): return
	check(visible_text(panel.results).contains("焙焼した鉱石"), "the roasted ore is weighed: " + visible_text(panel.results))
	if not await operate(panel, "焙焼した鉱石", 50.0, "distil_zinc"): return
	var made := visible_text(panel.results)
	check(made.contains("亜鉛の地金") and made.contains("亜鉛の青い粉") and made.contains("レトルトの残り") and not made.contains("%"), "the retort's products by weight only: " + made.replace("\n", " | "))
	if not await operate(panel, "亜鉛の地金（", 0.5, "assay_zinc"): return
	check(panel.zinc_line.visible and panel.zinc_line.text.begins_with("亜鉛の割合 ") and panel.zinc_line.text.ends_with(" %"), "the zinc fraction from the weighings: " + panel.zinc_line.text)
	await shot("met4s-bench-assay.png")
	# Parkes: too much zinc for a small sample is refused, then the three pots.
	check(pick(panel, "銀を含む粗鉛"), "the bullion")
	panel.grams.value = 100.0
	panel.weigh()
	panel.parkes_zinc.value = 20.0
	panel.lead_step("parkes")
	var refused: Dictionary = panel.request_draft()
	check(not refused.get("ok", true) and panel.status.text == zn("refusal.parkes_zinc_much"), "too much zinc is refused: " + panel.status.text)
	panel.clear_draft()
	panel.parkes_zinc.value = 1.8
	if not await operate(panel, "銀を含む粗鉛", 100.0, "parkes"): return
	made = visible_text(panel.results)
	check(made.contains("銀を含む亜鉛の泡") and made.contains("銀を除いた鉛"), "the crust and the lead: " + made.replace("\n", " | "))
	if await operate(panel, "銀を含む亜鉛の泡", 1.0, "distil_crust"):
		made = visible_text(panel.results)
		check(made.contains("取り戻した亜鉛") and made.contains("泡から残った銀と鉛"), "the retort of the crust: " + made.replace("\n", " | "))
	if await operate(panel, "銀を除いた鉛", 50.0, "dezinc"):
		made = visible_text(panel.results)
		check(made.contains("精製した鉛") and made.contains("すくい取ったかす"), "the dezinced lead: " + made.replace("\n", " | "))
		await shot("met4s-bench-dezinc.png")
	var records := visible_text(panel.records)
	check(not records.is_empty() and not records.contains("metallurgy_panel."), "the notebook names the works: " + records.replace("\n", " | ").left(300))


func works_flow() -> void:
	var session: RefCounted = sandbox.session
	var works_script: GDScript = load("res://scripts/works_panel.gd")
	check(works_script.kind_name("zinc_smelter_works") == "亜鉛の製錬所" and works_script.KINDS.has("zinc_smelter_works"), "the smelter's name")
	check(tr("works.legend").contains("♣ 亜鉛の製錬所"), "the legend's mark")
	check(works_script.reason_lines({"status": "stopped", "reason": "no_coke", "kind": "silver_refinery"}, 3) == [["倉庫にコークスがないため、止まっています。", "MutedLabel"]], "the stop reason: no coke")
	check(works_script.reason_lines({"status": "stopped", "reason": "no_ore", "kind": "zinc_smelter_works"}, 3) == [[tr("works.reason.no_ore"), "MutedLabel"]], "the stop reason: no ore")
	check(works_script.error_text({"ok": false, "error": {"kind": "works", "code": "no_zinc"}}) == "亜鉛の在庫がありません。", "the sale's refusal")
	check(region.set_region(3).get("ok", false), "show region 3")
	var due := 0
	for at: Vector2 in [GALENA, BLENDE, HILLS_COAL]:
		var survey: Dictionary = region.survey(at)
		if not check(survey.get("ok", false), "survey %s %s" % [at, JSON.stringify(survey)]): return
		due = maxi(due, int(survey.due_day) + 1)
	check(W2.advance_until(sandbox, due), "the survey reports arrive")
	region.refresh_view()
	var mines: Array = []
	for at: Vector2 in [GALENA, BLENDE, HILLS_COAL]:
		var site: Dictionary = session.call("mine_site_in", region.session, 3, int(at.x), int(at.y))
		if not check(site.get("ok", false), "the deposit at %s %s" % [at, JSON.stringify(site.get("error", {}))]): return
		if at == BLENDE: check(str(site.get("mineral")) == "sphalerite", "the survey found the zinc blende: " + str(site.get("mineral")))
		var mine: Dictionary = session.call("build_mine_in", region.session, 3, int(site.deposit_id), 4.0)
		if not check(mine.get("ok", false), "a mine at %s %s" % [at, JSON.stringify(mine.get("error", {}))]): return
		mines.append(int(mine.mine_id))
	session.call("set_mine_output_in", region.session, 3, int(mines[2]), "lots")
	check(sandbox.advance_days(2).get("ok", false), "two days of digging")
	for id: int in mines: session.call("move_mine_yard_in", region.session, 3, id)
	await screen("region_map")
	var view: Control = current_scene
	view.set_mode("resources")
	view.select_position(HILLS_CITY)
	await settle()
	var panel: VBoxContainer = view.works_panel
	var ids := {}
	for code: String in ["zinc_smelter_works", "lead_reverberatory_works", "silver_refinery", "coke_ovens"]:
		choose(panel.kind_choice, code)
		panel.kind_choice.item_selected.emit(panel.kind_choice.selected)
		await settle()
		# Small works: the loan pays for all four.
		(panel._rate_rows[code] as SpinBox).value = 2.0
		await settle()
		if code == "zinc_smelter_works":
			check(panel.kind_note.text.begins_with("閃亜鉛鉱を焙焼し") and not panel.quote.is_empty(), "the smelter's form and estimate " + panel.quote_error.text)
		var built: Dictionary = panel.build()
		if not check(built.get("ok", false), "the " + code + " is built " + JSON.stringify(built.get("error", {}))): return
		ids[code] = int(built.works_id)
	# The silver refinery's route, through its own controls.
	var id := int(ids["silver_refinery"])
	var prefix := "WorksSilver_%d" % id
	view.inventory.select_factory(id)
	await settle()
	var route := view.inventory.find_child(prefix + "Route", true, false) as OptionButton
	var zinc := view.inventory.find_child(prefix + "Zinc", true, false) as SpinBox
	var steps := view.inventory.find_child(prefix + "Steps", true, false) as SpinBox
	if not check(route != null and zinc != null and steps != null, "the route's controls"): return
	check(str(route.get_item_metadata(route.selected)) == "pattinson" and not zinc.is_visible_in_tree() and steps.is_visible_in_tree(), "Pattinson is the start")
	choose(route, "parkes")
	route.item_selected.emit(route.selected)
	check(zinc.is_visible_in_tree() and not steps.is_visible_in_tree() and route.get_item_text(route.selected) == "亜鉛で集める（Parkes 法）", "Parkes shows the zinc")
	zinc.value = 18
	(view.inventory.find_child(prefix + "Apply", true, false) as Button).pressed.emit()
	await settle()
	var read_works := func(wanted: int) -> Dictionary:
		for w: Dictionary in session.call("works_in", region.session, 3).get("works", []):
			if int(w.works_id) == wanted: return w
		return {}
	check(is_equal_approx(float(read_works.call(id).get("silver_refinery", {}).get("settings", {}).get("parkes_zinc_per_lead", 0.0)), 0.018), "the route is set: " + str(read_works.call(id).get("silver_refinery")))
	var ran := false
	for _round in 8:
		check(sandbox.advance_days(2).get("ok", false), "two days")
		for mine: int in mines: session.call("move_mine_yard_in", region.session, 3, mine)
		var last: Variant = read_works.call(id).get("last")
		if last is Dictionary and (last as Dictionary).get("silver_refinery", {}).get("parkes") != null:
			ran = true
			break
	check(ran, "a Parkes day ran: " + str(read_works.call(id).get("status")) + " " + str(read_works.call(id).get("reason")))
	view.inventory.select_factory(id)
	await settle()
	var shown := visible_text(view.inventory)
	for part: String in ["銀の集め方", "亜鉛（自分の倉庫）", "亜鉛（商人から）", "銀を含む泡 ", "取り戻した亜鉛 ", "コークス ", "亜鉛は、同じ地域の製錬所の在庫を先に使い、足りない分を商人から買います。"]:
		check(shown.contains(part), "the Parkes details: " + part)
	check(not shown.contains("g/t") and not shown.contains("works.silver"), "no silver content and no key")
	var head_row: Control = view.inventory.find_child(prefix + "Route", true, false)
	if head_row != null: await scroll_top_to(head_row)
	await shot("met4s-silver-parkes.png")
	view.inventory.select_factory(int(ids["zinc_smelter_works"]))
	await settle()
	shown = visible_text(view.inventory)
	var smelter: Dictionary = read_works.call(int(ids["zinc_smelter_works"]))
	for part: String in ["鉱石 ", "亜鉛 ", "青い粉 ", "レトルトの残り ", "焙焼の石炭 ", "還元の石炭 ", "加熱の石炭 ", "二酸化硫黄 ", "一酸化炭素 ", "亜鉛の煙 ", "亜鉛の取れ高 "]:
		check(shown.contains(part), "the smelter's line " + part + str(smelter.get("status")) + " " + str(smelter.get("reason")))
	var first: Control = view.inventory.find_child("WorksZincOre_%d" % int(ids["zinc_smelter_works"]), true, false)
	if first != null: await scroll_top_to(first)
	await shot("met4s-zinc-smelter.png")
	# The zinc market.
	var sell := view.inventory.find_child("WarehouseSell_zinc", true, false) as Button
	if not check(sell != null and view.inventory.find_child("ZincIncumbentsTitle", true, false) != null, "the zinc market and its sale button"): return
	var quote: Dictionary = view.inventory.sell_petroleum("zinc")
	check(quote.get("ok", false), "the zinc market quotes " + JSON.stringify(quote))
	var dialog: ConfirmationDialog = root.find_child("PetroleumSaleConfirmation", true, false)
	if check(dialog != null, "the sale's confirmation"):
		dialog.confirmed.emit()
		dialog.queue_free()
		await settle()
		check(view.inventory.status.text.contains("亜鉛") and not view.inventory.status.text.contains("TODO"), "the sale is told: " + view.inventory.status.text)
	var title: Control = view.inventory.find_child("ZincIncumbentsTitle", true, false)
	if title != null: await scroll_top_to(title)
	await shot("met4s-market.png")
