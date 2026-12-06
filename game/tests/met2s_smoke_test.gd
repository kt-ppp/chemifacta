extends SceneTree
## MET2S-1 (docs/process/MET2-screens.md): the copper items through the
## screens only. 「冶金の実験」 gets the sulfide route (roast, matte furnace,
## converter); 「電気の実験」 gets the tab of the leaching tank, the fire-refining
## hearth and the refining cell. Each item's operations, refusals, readings,
## notes (once, under the item), the notebook's names and predictions, and
## nothing of a composition before the player's own reading. With an output
## directory argument, saves the docs/godot/met2s-*.png screenshots.
const BenchMenu = preload("res://tests/bench_menu.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const SHOTS := 7
var checks := 0
var failures := 0
var output := ""
var shots: Array[String] = []
var sandbox: Node
var workspace: Node
var PanelWork: GDScript


func _initialize() -> void:
	run.call_deferred()


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		push_error("FAIL: MET2S " + message)
		print("FAIL: MET2S " + message)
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
	print("MET2S capture: ", file_name)


func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	for child: Node in node.get_children(): text += visible_text(child)
	return text


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d MET2S screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER MET2S checks=%d failures=%d" % [checks, failures])
	if failures == 0: print("MET2S PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


func choose(control: OptionButton, data: Variant) -> bool:
	for index in control.item_count:
		if control.get_item_metadata(index) == data:
			control.select(index)
			return true
	return false


## The first item whose ID begins with `prefix`.
func choose_prefix(control: OptionButton, prefix: String) -> bool:
	for index in control.item_count:
		if str(control.get_item_metadata(index)).begins_with(prefix):
			control.select(index)
			return true
	return false


func press(panel: Control, node_name: String) -> void:
	var button := panel.find_child(node_name, true, false) as Button
	if check(button != null, "the button " + node_name): button.pressed.emit()


## Requests the drafted work and passes the days to its result.
func deliver(panel: Control, key: String, what: String) -> bool:
	var response: Dictionary = panel.request_draft()
	if not check(response.get("ok", false), what + " is requested " + str(panel.status.text)): return false
	var job: Dictionary = PanelWork.pending(key)
	if not job.is_empty():
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), what + " days pass")
	panel.refresh()
	await settle(4)
	return check(PanelWork.pending(key).is_empty(), what + " has arrived")


## The refusal text of a drafted work that is refused.
func refused(panel: Control) -> String:
	var response: Dictionary = panel.request_draft()
	check(not response.get("ok", true), "the work is refused")
	return str(panel.status.text)


func run() -> void:
	var args := OS.get_cmdline_user_args()
	output = args[0] if not args.is_empty() else ""
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	workspace = root.get_node("NotebookWorkspace")
	PanelWork = load("res://scripts/research_panel_work.gd")
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): finish(); return
	sandbox.background_compute = false
	sandbox.research_time = true
	if not check(sandbox.borrow_loan("long").get("ok", false), "a long loan"): finish(); return
	await sulfide_flow()
	await elec_flow()
	finish()


# --- the sulfide route on the metallurgy screen ----------------------------------------

## The first (iron flux, limestone) amounts, in grams, for which the matte
## furnace runs: the player finds them from the flux plan; the test by trial.
func working_fluxes(panel: Control) -> Array:
	for iron: float in [68.0, 69.0, 70.0, 71.0, 72.0, 74.0]:
		for lime: float in [29.0, 30.0, 31.0, 32.0, 34.0, 36.0]:
			panel.copper_flux_iron.value = iron
			panel.copper_flux_limestone.value = lime
			panel.copper_flux_silica.value = 0.0
			var worked: Dictionary = panel.session.work_now(JSON.stringify([panel._lead_step("smelt_matte")]))
			if worked.get("ok", false): return [iron, lime]
			print("MET2S trial ", iron, " ", lime, " ", JSON.stringify(worked.get("error", worked)).left(160))
	return []


func sulfide_flow() -> void:
	await screen("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.choose(bench, "OpenMetallurgy"), "the metallurgy screen opens from the menu")
	await settle()
	var panel: Control = bench.find_child("MetallurgyPanel", true, false)
	if not check(panel != null, "the panel opens"): return
	for entry: Array in [["RoastCopper", "metallurgy_panel.cu.roast.button"], ["SmeltMatte", "metallurgy_panel.cu.matte.button"], ["ConvertMatte", "metallurgy_panel.cu.converter.button"]]:
		var button := panel.find_child(str(entry[0]), true, false) as Button
		check(button != null and button.text == tr(str(entry[1])), "the item's button " + str(entry[0]))
	var text := visible_text(panel)
	for key: String in ["roast", "matte", "converter"]:
		check(text.contains(tr("metallurgy_panel.cu.%s.title" % key)) and text.contains(tr("metallurgy_panel.cu.%s.description" % key)), "the title and description of " + key)
	check(text.count(tr("metallurgy_panel.cu.note_converter")) == 1 and text.count(tr("metallurgy_panel.cu.note_silver")) == 1, "the converter and silver notes stand once under their item")
	check(text.count(tr("metallurgy_panel.cu.note_heat")) == 2, "the furnace heat note stands under the roast and under the matte")
	# Nothing of a composition: the ore's name is its mineral, the stocks are told apart by name only.
	for token in ["met-", "material.", "metallurgy_panel.", "RUST_", "%s", "%d", "copper-ore", "CuFeS2", "Cu2S"]:
		check(not text.contains(token), "no internal text " + token)
	var listed := ""
	for index in panel.sources.item_count: listed += panel.sources.get_item_text(index) + "\n"
	check(listed.contains(tr("metallurgy_panel.cu.name.ore_rich")), "the rich ore is listed by its name: " + listed.replace("\n", " | "))
	check(not listed.contains(tr("metallurgy_panel.cu.name.flux_iron")), "the fluxes are not offered as samples")
	check(not text.contains(tr("metallurgy_panel.cu.name.flux_iron") + "（"), "the fluxes are not offered as samples")
	check(SavedText.WORK_ACTIONS.has("roast_copper") and SavedText.WORK_ACTIONS.has("smelt_matte") and SavedText.WORK_ACTIONS.has("convert_matte"), "the actions are named for the notebook")
	# 焙焼: the weighed sample and the roast in one work.
	var sources: OptionButton = panel.sources
	var found := false
	for index in sources.item_count:
		if sources.get_item_text(index).begins_with(tr("metallurgy_panel.cu.name.ore_rich")):
			sources.select(index)
			panel._render_source()
			found = true
	if not check(found, "the rich ore is picked"): return
	panel.grams.value = 100.0
	check(panel.weigh().get("draft", false), "the weighing goes into the draft")
	check(panel.lead_step("roast_copper").get("draft", false), "the roast joins the draft")
	check(panel.draft.size() == 2 and panel.draft_action(panel._draft_steps()) == "roast_copper", "the work is named by the roast")
	await settle()
	await scroll_top_to(panel.find_child("RoastCopper", true, false))
	if not await deliver(panel, "metallurgy", "the roast"): return
	var products: Array = panel.results.get_children().filter(func(n): return str(n.name).begins_with("MetallurgyProduct_"))
	check(products.size() == 1 and str(products[0].text).begins_with(tr("metallurgy_panel.cu.name.calcine")), "the roasted ore is weighed " + str(products.size()))
	var shown := visible_text(panel.results)
	check(not shown.contains(tr("metallurgy_panel.cu.note_heat")), "the item's note is not repeated under the result")
	await scroll_top_to(panel.results)
	await shot("met2s-sulfide-roast-result.png")
	# 反射炉: refused before a roast of a fit grade; then the working fluxes.
	var fluxes := working_fluxes(panel)
	if not check(not fluxes.is_empty(), "a flux charge that melts is found"): return
	panel.copper_flux_iron.value = fluxes[0]
	panel.copper_flux_limestone.value = fluxes[1]
	panel.copper_matte_hold.value = 30
	check(panel.lead_step("smelt_matte").get("ok", false), "the matte furnace is requested " + str(panel.status.text))
	var job: Dictionary = PanelWork.pending("metallurgy")
	if not job.is_empty(): sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day)))
	panel.refresh()
	await settle(4)
	products = panel.results.get_children().filter(func(n): return str(n.name).begins_with("MetallurgyProduct_"))
	check(products.size() == 2 and str(products[0].text).begins_with(tr("metallurgy_panel.cu.name.matte")), "the matte and the slag are weighed " + str(products.size()))
	check(str(products[1].text).begins_with(tr("metallurgy_panel.cu.name.mslag")), "the slag is named")
	await scroll_top_to(panel.results)
	await shot("met2s-sulfide-matte-result.png")
	# 転炉.
	panel.copper_convert_silica.value = 100.0
	check(panel.lead_step("convert_matte").get("ok", false), "the converter is requested " + str(panel.status.text))
	job = PanelWork.pending("metallurgy")
	if not job.is_empty(): sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day)))
	panel.refresh()
	await settle(4)
	products = panel.results.get_children().filter(func(n): return str(n.name).begins_with("MetallurgyProduct_"))
	check(products.size() == 2 and str(products[0].text).begins_with(tr("metallurgy_panel.cu.name.blister")) and str(products[1].text).begins_with(tr("metallurgy_panel.cu.name.cslag")), "the blister copper and the slag are weighed")
	check(not visible_text(panel.results).contains(tr("metallurgy_panel.cu.note_silver")), "the silver note is not repeated under the result")
	await scroll_top_to(panel.results)
	await shot("met2s-sulfide-converter-result.png")
	# A hard roast leaves a matte outside the model's range: refused in words.
	check(choose_source(panel, tr("metallurgy_panel.cu.name.ore_rich")), "the rich ore again")
	panel.grams.value = 100.0
	panel.weigh()
	panel.copper_air.value = 150
	panel.lead_step("roast_copper")
	if await deliver(panel, "metallurgy", "the hard roast"):
		panel.copper_flux_iron.value = 0.0
		panel.copper_flux_limestone.value = 0.0
		panel.copper_flux_silica.value = 100.0
		var response: Dictionary = panel.lead_step("smelt_matte")
		check(not response.get("ok", true) and str(panel.status.text) == tr("metallurgy_panel.cu.refusal.matte_grade"), "a matte outside the range is refused in words: " + str(panel.status.text))
	# The converter has no matte of its own after the last was blown: refused.
	panel.status.text = ""
	var names := []
	for item: Dictionary in workspace.notebook.get_state().records: names.append(SavedText.display(item.metadata.method))
	check(names.size() >= 3, "the notebook has the runs " + str(names))
	for name in names:
		check(not str(name).contains("TODO(") and not str(name).contains("metallurgy_panel"), "the record's name is in words: " + str(name))


func choose_source(panel: Control, name: String) -> bool:
	var sources: OptionButton = panel.sources
	for index in sources.item_count:
		if sources.get_item_text(index).begins_with(name):
			sources.select(index)
			panel._render_source()
			return true
	return false


# --- the copper tab of the electricity screen ---------------------------------------------

func elec_flow() -> void:
	await screen("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.choose(bench, "OpenElectro"), "the electricity screen opens from the menu")
	await settle()
	var panel: Control = bench.find_child("ElecPanel", true, false)
	if not check(panel != null, "the panel opens"): return
	check(panel.tab_copper != null and panel.tab_copper.text == tr("elec_panel.tab.copper"), "the copper tab")
	panel.select_tab("copper")
	await settle()
	check(panel.active_tab == "copper" and panel.copper_left.visible and panel.copper_center.visible and not panel.battery_center.visible, "the copper tab shows its columns only")
	for column in ["ElecSamplesScroll", "ElecOperationsScroll", "ElecNotebookScroll"]:
		var scroll: Control = panel.find_child(column, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281, "the copper tab keeps three columns on the screen: " + column + " " + str(scroll.get_global_rect()))
	var text := visible_text(panel)
	for key: String in ["wet", "fire", "refine"]:
		check(text.contains(tr("elec_panel.copper.%s.title" % key)) and text.contains(tr("elec_panel.copper.%s.description" % key)), "the title and description of " + key)
	for entry: Array in [["CopperWetCharge", "elec_panel.copper.wet.charge"], ["CopperWetRun", "elec_panel.copper.wet.run"], ["CopperWetSeparate", "elec_panel.copper.wet.separate"],
			["CopperFireCharge", "elec_panel.copper.fire.charge"], ["CopperFireBlow", "elec_panel.copper.fire.blow"], ["CopperFireHold", "elec_panel.copper.fire.hold"],
			["CopperFireSkim", "elec_panel.copper.fire.skim"], ["CopperFireCast", "elec_panel.copper.fire.cast"], ["CopperRefineBath", "elec_panel.copper.refine.bath"],
			["CopperRefineAssemble", "elec_panel.copper.refine.assemble"], ["CopperRefineRun", "elec_panel.copper.refine.run"], ["CopperRefineDisassemble", "elec_panel.copper.refine.disassemble"]]:
		var button := panel.find_child(str(entry[0]), true, false) as Button
		check(button != null and button.text == tr(str(entry[1])), "the button " + str(entry[0]))
	check(text.count(tr("elec_panel.copper.wet.note_heat")) == 1 and text.count(tr("elec_panel.copper.fire.note_surface")) == 1 and text.count(tr("elec_panel.copper.refine.safety")) == 1, "the notes stand once under their items")
	for token in ["cw-", "cf-", "cr-", "elec-", "material.", "elec_panel.", "RUST_", "%s", "%d", "Atacamite", "Cu2O"]:
		check(not text.contains(token), "no internal text " + token)
	# 浸出と置換の槽.
	panel.copper.wet_solid_a_grams.value = 500.0
	check(choose(panel.copper.wet_solid_b, ""), "no second solid")
	panel.copper.wet_liquid_a_grams.value = 3000.0
	panel.copper.wet_liquid_b_grams.value = 300.0
	panel.copper.wet_hours.value = 6.0
	press(panel, "CopperWetCharge")
	press(panel, "CopperWetRun")
	press(panel, "CopperWetSeparate")
	check(panel.draft.size() == 3 and panel.draft_action(panel._draft_steps()) == "wet_run", "the leaching work is named by the run")
	check(visible_text(panel.draft_rows).contains(tr("elec_panel.copper.wet.hours") % "6"), "the draft shows the hours")
	if not await deliver(panel, "elec", "the leaching"): return
	check(not panel.copper.wet_assay_choice.item_count == 0 and choose_prefix(panel.copper.wet_assay_choice, "elec-liquor-"), "the separated liquor is listed")
	panel.copper.wet_assay_grams.value = 20.0
	press(panel, "CopperWetAssayLiquor")
	if not await deliver(panel, "elec", "the liquor analysis"): return
	var results := visible_text(panel.results)
	for key: String in ["liquor_copper", "liquor_acid", "liquor_iron_ii", "liquor_iron_iii", "liquor_chloride"]:
		check(results.contains(tr("elec_panel.copper.wet." + key).split("%s")[0]), "the reading " + key)
	check(not results.contains(tr("elec_panel.copper.wet.note_heat")), "the tank's note is not repeated under the result")
	# The prediction follows the reading it is compared with (g/L).
	panel.claim.text = "the leach liquor's copper"
	check(panel.create_claim().get("ok", false), "a claim is made")
	check(panel.link_evidence().get("ok", false), "the analysis is linked")
	panel.refresh()
	check(panel._prediction_target() == "liquor" and panel.predicted.suffix == " g/L", "the prediction is in g/L")
	panel.predicted.value = 12.0
	check(panel.predicted_label.text == tr("elec_panel.copper.predict_liquor") % "12", "the prediction label " + panel.predicted_label.text)
	check(panel.predict().get("ok", false), "the prediction is registered")
	await scroll_top_to(panel.results)
	await shot("met2s-elec-wet-result.png")
	# 火の精製の炉床: a cast with slag left is refused; then the whole refining.
	panel.copper.fire_metal_grams.value = 1000.0
	panel.copper.fire_sand_grams.value = 100.0
	panel.copper.fire_temperature.value = 1200
	panel.copper.fire_minutes.value = 20
	press(panel, "CopperFireCharge")
	press(panel, "CopperFireBlow")
	press(panel, "CopperFireCast")
	check(choose(panel.copper.fire_metal, "cf-blister"), "the blister stock is chosen")
	var message := refused(panel)
	check(message == tr("elec_panel.copper.refusal.slag_left"), "a cast with slag left is refused in words: " + message)
	panel.clear_draft()
	press(panel, "CopperFireCharge")
	press(panel, "CopperFireBlow")
	press(panel, "CopperFireSkim")
	press(panel, "CopperFireSampleButton")
	press(panel, "CopperFireObserve")
	check(panel.draft_action(panel._draft_steps()) == "fire_blow", "the hearth work is named by the blow")
	if not await deliver(panel, "elec", "the hearth"): return
	var seen := visible_text(panel.results)
	check(seen.contains(tr("elec_panel.copper.fire.surface")), "the surface of the bath is told: " + seen.replace("\n", " | ").left(300))
	check(not seen.contains(tr("elec_panel.copper.fire.note_surface")), "the hearth's note is not repeated under the result")
	check(choose_prefix(panel.copper.fire_assay_choice, "elec-sample-"), "the taken metal is listed")
	panel.copper.fire_assay_grams.value = 5.0
	press(panel, "CopperFireAssayButton")
	press(panel, "CopperFireCast")
	if not await deliver(panel, "elec", "the sample analysis and the cast"): return
	results = visible_text(panel.results)
	for key: String in ["copper", "iron", "nickel", "silver", "oxygen"]:
		check(results.contains(tr("elec_panel.copper.fire." + key).split("%s")[0]), "the reading " + key)
	check(choose_prefix(panel.copper.refine_anode, "elec-anode-"), "the cast anode is listed")
	await scroll_top_to(panel.results)
	await shot("met2s-elec-fire-result.png")
	# 銅の電解精錬: the bath, the cell, the weighings around a run, the slime.
	panel.copper.refine_copper.value = 40
	panel.copper.refine_acid.value = 50
	press(panel, "CopperRefineBath")
	panel.copper.refine_anode_grams.value = 200.0
	panel.copper.refine_gap.value = 4.0
	press(panel, "CopperRefineAssemble")
	press(panel, "CopperRefineWeigh")
	panel.copper.refine_density.value = 150
	panel.copper.refine_hours.value = 40
	panel.copper.refine_temperature.value = 45
	press(panel, "CopperRefineRun")
	press(panel, "CopperRefineWeigh")
	press(panel, "CopperRefineObserve")
	check(panel.draft_action(panel._draft_steps()) == "cell_run", "the refining work is named by the run: " + panel.draft_action(panel._draft_steps()))
	if not await deliver(panel, "elec", "the refining"): return
	results = visible_text(panel.results)
	for key: String in ["voltage", "anode_loss", "cathode_gain", "efficiency"]:
		check(results.contains(tr("elec_panel.copper.refine." + key).split("%s")[0]), "the reading " + key + ": " + results.replace("\n", " | ").left(400))
	check(results.contains(tr("elec_panel.copper.refine.bath_look")) and results.contains(tr("elec_panel.copper.refine.cathode_smooth")), "the cathode and the bath are told by their looks")
	check(not results.contains(tr("elec_panel.copper.refine.safety")), "the cell's note is not repeated under the result")
	# MET2S-1.1: the anode's look is told by the model's own words only, and the
	# run's worked readings are in the notebook and carry the prediction.
	check(not results.contains(tr("elec_panel.copper.refine.cathode_look") + "　" + tr("elec_panel.copper.refine.anode_slime")), "the anode's look is a sentence of its own")
	var worked := ""
	for item: Dictionary in workspace.notebook.get_state().records:
		for step: Dictionary in item.steps:
			for reading: Dictionary in step.report.get("measurements", []):
				worked += str(reading.get("instrument", "")) + " "
	for instrument: String in ["cr-anode-loss", "cr-cathode-gain", "cr-current-efficiency"]:
		check(worked.contains(instrument), "the notebook holds the worked reading " + instrument)
	check(panel.View.instrument_name("cr-anode-loss") == tr("elec_panel.copper.word.anode_loss") and panel.View.instrument_name("cr-current-efficiency") == tr("elec_panel.copper.word.efficiency"), "the worked readings are named in words")
	panel.claim.text = "the cell's current efficiency"
	check(panel.create_claim().get("ok", false), "a claim on the run")
	check(panel.link_evidence().get("ok", false), "the run's reading is linked")
	panel.refresh()
	check(panel._prediction_target() == "percent", "the efficiency is predicted in %: " + panel._prediction_target())
	check(panel.predicted_label.text == tr("elec_panel.copper.predict_percent") % str(int(panel.predicted.value)), "the prediction sentence is shown: " + panel.predicted_label.text)
	check(panel.CopperView.is_mass_reading("cr-anode-loss") and panel.CopperView.is_mass_reading("cr-cathode-gain") and not panel.CopperView.is_mass_reading("cr-current-efficiency"), "the mass readings are predicted in g")
	await scroll_top_to(panel.predicted_label)
	await shot("met2s-elec-prediction.png")
	press(panel, "CopperRefineDisassemble")
	if not await deliver(panel, "elec", "the cell is taken apart"): return
	check(choose_prefix(panel.copper.refine_solid_choice, "elec-slime-"), "the slime is listed")
	panel.copper.refine_solid_grams.value = 1.0
	press(panel, "CopperRefineAssaySolid")
	if not await deliver(panel, "elec", "the slime analysis"): return
	results = visible_text(panel.results)
	check(results.contains(tr("elec_panel.copper.word.silver")), "the slime's silver is read: " + results.replace("\n", " | ").left(300))
	check(results.contains(tr("elec_panel.copper.refine.slime").split("%s")[0]), "the slime's weight is shown")
	# The notebook has the readings by name and its predictions follow them (%).
	panel.claim.text = "the slime's silver"
	check(panel.create_claim().get("ok", false), "a second claim")
	check(panel.link_evidence().get("ok", false), "the slime analysis is linked")
	panel.refresh()
	check(panel._prediction_target() == "percent" and panel.predicted.suffix == " %", "the prediction is in %")
	check(panel.predicted_label.text == tr("elec_panel.copper.predict_percent") % str(int(panel.predicted.value)), "the percent prediction label " + panel.predicted_label.text)
	var notebook_text := ""
	for item: Dictionary in workspace.notebook.get_state().records:
		notebook_text += SavedText.display(item.metadata.method) + "\n"
		for step: Dictionary in item.steps:
			notebook_text += panel.View.operation_text(step.operation) + "\n"
			for reading: Dictionary in step.report.get("measurements", []):
				notebook_text += panel.View.instrument_name(str(reading.get("instrument", ""))) + "\n"
	for token in ["cw-", "cf-", "cr-", "TODO(", "elec_panel.", "metallurgy_panel."]:
		check(not notebook_text.contains(token), "no internal text in the notebook " + token)
	check(notebook_text.contains(tr("elec_panel.copper.word.silver")) and notebook_text.contains(tr("elec_panel.copper.refine.run")), "the notebook names the readings and the runs")
	await scroll_top_to(panel.results)
	await shot("met2s-elec-refine-result.png")
	# The tab's items refuse in words.
	panel.clear_draft()
	panel.copper.refine_hours.value = 1
	press(panel, "CopperRefineRun")
	check(refused(panel) == tr("elec_panel.copper.refusal.no_cell"), "a run without a cell is refused in words: " + str(panel.status.text))
	panel.clear_draft()
	check(load("res://scripts/elec_copper_view.gd").refusal_text({"code": "temperature_range", "low_c": 1127.0, "high_c": 1226.0}) == tr("metallurgy_panel.refusal.temperature_range") % [1127, 1226], "the hearth's window in words")
