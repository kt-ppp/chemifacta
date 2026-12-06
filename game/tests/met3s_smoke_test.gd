extends SceneTree
## MET3S (docs/process/MET3-screens.md): the lead and silver screens through
## the screens only. The bench's 灰吹き, リサージの還元 and Pattinson の鍋
## (weighed sample, readings, notes, refusals, nothing of the composition before
## the player's own reading), the research notebook's names, the lead works
## (build, settings, readings, stop reasons), the lead market and its sale, and
## the location comparison. With an output directory argument, saves the
## docs/godot/met3-*.png screenshots.
const W2 = preload("res://tests/w2_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
const BenchMenu = preload("res://tests/bench_menu.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
## The hills' galena deposit (test planet, seed 8141).
const GALENA := Vector2(29750, 22500)
const HILLS_COAL := Vector2(12500, 30000)
const HILLS_CITY := Vector2(20000, 30000)
const SHOTS := 11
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
		push_error("FAIL: MET3S " + message)
		print("FAIL: MET3S " + message)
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
	print("MET3S capture: ", file_name)


func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	for child: Node in node.get_children(): text += visible_text(child)
	return text


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d MET3S screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER MET3S checks=%d failures=%d" % [checks, failures])
	if failures == 0: print("MET3S PASS / %d checks" % checks)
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
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): finish(); return
	sandbox.background_compute = false
	sandbox.research_time = true
	if not check(sandbox.borrow_loan("long").get("ok", false), "a long loan"): finish(); return
	if not check(W3.survey_parties(sandbox, [4, 5, 6]), "survey parties"): finish(); return
	check(sandbox.establish_base(2, "factory_site").get("ok", false), "factory site in region 2")
	check(sandbox.establish_base(3, "factory_site").get("ok", false), "factory site in region 3")
	await bench_flow()
	sandbox.research_time = false
	await works_flow()
	finish()


# --- the bench ---------------------------------------------------------------

func bench_flow() -> void:
	await screen("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.choose(bench, "OpenMetallurgy"), "the metallurgy screen opens from the menu")
	await settle()
	var panel: Control = bench.find_child("MetallurgyPanel", true, false)
	if not check(panel != null, "the panel opens"): return
	# The five items, laid out like the crucible's (title, button, notes).
	for entry: Array in [["FireLead", "metallurgy_panel.lead.fire"], ["AssayLead", "metallurgy_panel.lead_assay.button"],
			["Cupel", "metallurgy_panel.cupel.button"], ["ReduceLitharge", "metallurgy_panel.reduce.button"], ["Pattinson", "metallurgy_panel.pattinson.button"]]:
		var button := panel.find_child(str(entry[0]), true, false) as Button
		check(button != null and button.text == tr(str(entry[1])), "the item's button " + str(entry[0]))
	for key: String in ["metallurgy_panel.lead.title", "metallurgy_panel.lead_assay.title", "metallurgy_panel.cupel.title", "metallurgy_panel.reduce.title", "metallurgy_panel.pattinson.title"]:
		check(visible_text(panel).contains(tr(key)), "the title " + key)
	check(visible_text(panel).contains(tr("metallurgy_panel.lead.safety")) and visible_text(panel).contains(tr("metallurgy_panel.silver.safety")), "the safety notes")
	# Nothing of the composition before a reading of the player's own.
	var text := visible_text(panel)
	check(not text.contains(tr("metallurgy_panel.cupel.reading").split("%s")[0]) and not panel.lead_line.visible, "no silver or lead amounts before an analysis")
	for token in ["TODO", "met-", "material.", "metallurgy_panel.", "RUST_", "%s", "%d", "{", "silver-"]:
		check(not text.contains(token), "no internal text " + token)
	# The rich bullion is on the bench by its name; its silver is not.
	check(pick(panel, tr("metallurgy_panel.name.richlead")), "the rich lead is listed")
	check(not panel.sources.get_item_text(panel.sources.selected).contains("1.5"), "its silver is not in its item text")
	# 灰吹き: the weighing and the cupellation in one work.
	panel.grams.value = 1.0
	check(panel.weigh().get("draft", false), "the weighing goes into the draft")
	check(panel.lead_step("cupel").get("draft", false), "the cupellation joins the draft")
	check(panel.draft.size() == 2 and panel.draft_action(panel._draft_steps()) == "cupel", "the work is named by the cupellation")
	for action: String in ["cupel", "fire_lead_furnace", "assay_lead", "reduce_litharge", "pattinson"]:
		check(SavedText.WORK_ACTIONS.has(action), "the action is named for the notebook: " + action)
	await settle()
	check(panel.draft_estimate.visible, "the draft has its estimate")
	await shot("met3-bench-cupel-draft.png")
	if not await deliver(panel, "the cupellation"): return
	var products: Array = panel.results.get_children().filter(func(n): return str(n.name).begins_with("MetallurgyProduct_"))
	check(products.size() == 3 and str(products[0].text).begins_with(tr("metallurgy_panel.name.ldore")), "the silver bead, litharge and hearth lead are weighed " + str(products.size()))
	var reading := panel.find_child("SilverFraction", true, false) as Label
	check(reading != null and reading.text.begins_with(tr("metallurgy_panel.cupel.reading").split("%s")[0]), "the silver fraction line from the bead's weighing")
	if reading != null:
		var percent := float(reading.text.get_slice(" ", 1).trim_suffix("%"))
		check(absf(percent - 1.5) < 0.1, "the silver is the bullion's 1.5 % within the weighing error: " + reading.text)
	check(visible_text(panel.results).contains(tr("metallurgy_panel.silver.note_vanished")), "the result's own note")
	check(not visible_text(panel.results).contains(tr("metallurgy_panel.silver.note_heat")) and not visible_text(panel.results).contains(tr("metallurgy_panel.silver.safety")), "the item's notes are not repeated under the result")
	await shot("met3-bench-cupel-result.png")
	# リサージの還元: the litharge with the bench's charcoal.
	check(pick(panel, tr("metallurgy_panel.name.llitharge")), "the litharge is listed")
	panel.grams.value = 0.5
	panel.weigh()
	check(panel.lead_step("reduce_litharge").get("draft", false), "the reduction joins the draft")
	if await deliver(panel, "the reduction"):
		check(visible_text(panel.results).contains(tr("metallurgy_panel.name.lreduced")), "the reduced lead is named")
		await shot("met3-bench-reduce-result.png")
	# Pattinson の鍋: a cold pot is refused with its limit, then the step.
	check(pick(panel, tr("metallurgy_panel.name.richlead")), "the rich lead again")
	panel.grams.value = 100.0
	panel.weigh()
	panel.pattinson_pot.value = 260
	check(panel.lead_step("pattinson").get("draft", false), "the cold step is drafted")
	var refused: Dictionary = panel.request_draft()
	var cold_text := tr("metallurgy_panel.refusal.pot_cold").split("%d")[0]
	check(not refused.get("ok", true) and str(panel.status.text).begins_with(cold_text), "a pot too cold is refused: " + str(panel.status.text))
	panel.clear_draft()
	check(pick(panel, tr("metallurgy_panel.name.poorlead")), "the poor lead, whose crystals form at 315 C")
	panel.grams.value = 100.0
	panel.weigh()
	panel.pattinson_pot.value = 315
	panel.lead_step("pattinson")
	if await deliver(panel, "the Pattinson step"):
		var text_after := visible_text(panel.results)
		check(text_after.contains(tr("metallurgy_panel.name.lcrystal")) and text_after.contains(tr("metallurgy_panel.name.lenriched")), "the crystals and the enriched lead are weighed: " + text_after.replace("\n", " | "))
		check(text_after.contains(tr("metallurgy_panel.pattinson.note_liquor")) and not text_after.contains(tr("metallurgy_panel.pattinson.note_limit")), "the Pattinson result keeps only its own note")
		check(visible_text(panel).count(tr("metallurgy_panel.pattinson.note_limit")) == 1, "the Pattinson limit shows once")
		await shot("met3-bench-pattinson-result.png")
	# The notebook has the runs by name.
	var names := []
	for item: Dictionary in workspace.notebook.get_state().records: names.append(SavedText.display(item.metadata.method))
	check(names.size() >= 3, "the notebook has the runs " + str(names))
	panel.clear_draft()
	await shot("met3-bench-lead-items.png")


# --- the works, the market and the comparison --------------------------------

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
	# The comparison: the band and the routes.
	await screen("location_study")
	var study: Control = current_scene
	for code: String in ["lead_blast_furnace_works", "lead_reverberatory_works"]:
		var found := false
		for index in study.route.item_count:
			if str(study.route.get_item_metadata(index)) == code:
				found = true
				study.route.select(index)
				study._sync_route()
				study.refresh()
				await settle()
		check(found, "the route " + code)
		check(study.notice.text == tr("location_study.build_ui.notice_lead_works") and study.notice.text.get_slice(" ／ ", 2).contains("1 t"), "the band names 1 t of lead: " + study.notice.text)
		print("MET3S comparison ", code, " selected=", JSON.stringify(study.selected()).left(300), " explanation=", study.explanation.text, " recovery=", study.recovery_note.text, " branches=", study.branches.text, " comparison=", study.comparison.text, " legend=", study.legend.text)
		# No sentence of the ammonia comparison, nor the limestone survey
		# report's check box, belongs to a lead works.
		var shown := visible_text(study)
		check(not shown.contains(tr("location_study.render_stage.recovery_estimate").get_slice("：", 0)) and not shown.contains(tr("location_study.render_stage.legend_text")) and not shown.contains(tr("location_study.build_controls.knowledge_text")), code + " shows nothing of the ammonia or the limestone report check: " + shown.replace("\n", " | ").left(600))
		if code == "lead_blast_furnace_works": await shot("met3-location-blast-furnace.png")
	check(study.selected().has("total_cost_per_t"), "the reverberatory works' best site has a cost: " + JSON.stringify(study.selected()).left(300))
	await shot("met3-location-comparison.png")
	# The works' form in the map.
	await screen("region_map")
	var view: Control = current_scene
	view.set_mode("resources")
	view.select_position(HILLS_CITY)
	await settle()
	var panel: VBoxContainer = view.works_panel
	var works_script: GDScript = panel.get_script()
	for code: String in ["lead_reverberatory_works", "lead_blast_furnace_works"]:
		choose(panel.kind_choice, code)
		panel.kind_choice.item_selected.emit(panel.kind_choice.selected)
		await settle()
		check(panel.kind_note.text == tr(works_script.KIND_DESCRIPTION_KEYS[code]) and panel.form.visible, "the form of " + code)
		check(not panel.quote.is_empty() and str(panel.quote.get("kind", "")) == code, "the estimate of " + code + " " + panel.quote_error.text)
		var built: Dictionary = panel.build()
		if not check(built.get("ok", false), "the " + code + " is built " + JSON.stringify(built.get("error", {}))): return
	var legend := tr("works.legend")
	check(legend.contains("◔ " + tr("works.name.lead_reverberatory_works")) and legend.contains("◕ " + tr("works.name.lead_blast_furnace_works")), "the legend's marks")
	await scroll_top_to(panel.kind_choice)
	await shot("met3-works-build.png")
	# Days of running: the works have their readings, or stop with their reasons.
	check(sandbox.advance_days(3).get("ok", false), "three days")
	for id: int in mines: session.call("move_mine_yard_in", region.session, 3, id)
	check(sandbox.advance_days(2).get("ok", false), "two more days")
	var read: Dictionary = session.call("works_in", region.session, 3)
	var blast := {}
	var reverb := {}
	for w: Dictionary in read.get("works", []):
		if str(w.kind) == "lead_blast_furnace_works": blast = w
		if str(w.kind) == "lead_reverberatory_works": reverb = w
	check(not blast.is_empty() and not reverb.is_empty(), "the lead works are listed")
	print("MET3S reverberatory ", JSON.stringify(reverb))
	print("MET3S blast ", JSON.stringify(blast))
	for code: String in ["no_ore", "no_fuel"]:
		check(works_script.reason_lines({"status": "stopped", "reason": code, "kind": "lead_reverberatory_works"}, 3) == [[tr("works.reason." + code), "MutedLabel"]], "the reverberatory's reason " + code)
	for code: String in ["no_iron_flux", "flux_not_analysed", "flux_out_of_reach"]:
		check(works_script.reason_lines({"status": "stopped", "reason": code, "kind": "lead_blast_furnace_works"}, 3) == [[tr("works.reason." + code), "MutedLabel"]], "the blast furnace's reason " + code)
	var slag := [{"oxide": "SiO2", "percent": 30.0}, {"oxide": "FeO", "percent": 41.5}, {"oxide": "CaO", "percent": 12.0}]
	var lines: Array = works_script.reason_lines({"status": "stopped", "reason": "slag_out_of_range", "kind": "lead_blast_furnace_works", "lead_blast": {"last_slag": slag}}, 3)
	check(lines == [[tr("works.reason.slag_out_of_range") % ["30.0", "41.5", "12.0"], "WarningLabel"]], "the slag out of its range: " + str(lines))
	# The blast furnace's settings: the iron flux and the ratios.
	var id := int(blast.get("works_id", -1))
	var set_ok: Dictionary = session.call("set_lead_blast_flux_in", region.session, 3, id, "cinder", "fixed", 0.3, 0.2)
	check(set_ok.get("ok", false), "the flux is set " + JSON.stringify(set_ok.get("error", {})))
	var after: Dictionary = {}
	for w: Dictionary in session.call("works_in", region.session, 3).get("works", []):
		if int(w.works_id) == id: after = w
	check(str(after.get("lead_blast", {}).get("iron_flux", "")) == "cinder" and str(after.lead_blast.ratios.mode) == "fixed" and is_equal_approx(float(after.lead_blast.ratios.iron_flux), 0.3), "the settings are read back " + str(after.get("lead_blast")))
	var bad: Dictionary = session.call("set_lead_blast_flux_in", region.session, 3, id, "iron_ore", "fixed", -1.0, 0.2)
	check(not bad.get("ok", true) and works_script.error_text(bad) == tr("works.lead.error.flux"), "a negative ratio is refused in words")
	check(session.call("set_lead_blast_flux_in", region.session, 3, id, "iron_ore", "calculated", 0.0, 0.0).get("ok", false), "back to the calculated ratios")
	# The factory list shows the works and their settings.
	view.inventory.select_factory(id)
	await settle()
	check(view.inventory.find_child("WorksLead_%d" % id + "Flux", true, false) != null, "the flux choice in the works' details")
	check(visible_text(view.inventory).contains(tr("works.lead.note_silver")) and visible_text(view.inventory).contains(tr("works.lead.note_slag")), "the notes of the blast furnace")
	var flux_choice: Control = view.inventory.find_child("WorksLead_%d" % id + "Flux", true, false)
	var flux_heading: Control = flux_choice.get_parent().get_child(flux_choice.get_index() - 1) if flux_choice.get_index() > 0 else flux_choice
	check(flux_heading is Label and (flux_heading as Label).text == tr("works.lead.iron_flux"), "the heading above the iron flux choice")
	await scroll_top_to(flux_heading)
	await shot("met3-works-details.png")
	# The reverberatory works after its days: the readings.
	view.inventory.select_factory(int(reverb.works_id))
	await settle()
	var reverb_text := visible_text(view.inventory)
	print("MET3S reverberatory details: ", reverb_text.replace("\n", " | "))
	await scroll_top_to(view.inventory.find_child("WorksLead_%d" % int(reverb.works_id) + "Flux", true, false) if view.inventory.find_child("WorksLead_%d" % int(reverb.works_id) + "Flux", true, false) != null else view.inventory)
	await shot("met3-works-reverberatory.png")
	# The market: the ware, and the names.
	var quote: Dictionary = session.call("quote_ware_in", region.session, 3, "lead")
	check(quote.get("ok", false) or str(quote.get("error", {}).get("code", "")) == "no_lead_bullion", "the lead market answers " + JSON.stringify(quote))
	check(works_script.error_text({"error": {"kind": "works", "code": "no_lead_bullion"}}) == tr("works.lead.error.no_bullion"), "no bullion is said in words")
	check(works_script.item_name("lead_bullion") == tr("works.item.lead_bullion"), "the warehouse names the bullion")
	check(tr("RUST_WORLD_MINERAL_GALENA") != "RUST_WORLD_MINERAL_GALENA" and tr("RUST_PLANET_CARGO_LEAD_BULLION") != "RUST_PLANET_CARGO_LEAD_BULLION", "the mineral's and the cargo's names")
	var sell: Node = view.inventory.find_child("WarehouseSell_lead_bullion", true, false)
	if sell != null and sell is Control: await scroll_top_to(sell)
	await shot("met3-market.png")
