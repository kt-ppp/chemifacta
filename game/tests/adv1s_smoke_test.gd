extends "res://tests/sandbox_smoke_test.gd"
## ADV1S (docs/process/ADV1S.md): the field-j benches and works through their
## screens. Each of the seven tabs runs its work from its own buttons, as
## research that takes days; a refused step changes nothing; the benches
## survive a save, and a save without them loads. The four works are built on
## the map, the location study compares silicon, and the markets and the
## sentences read as the design has them. With a directory as the first
## argument it saves docs/godot/adv1s-*.png.

const HOME := 1
const KEYS := ["lead-acid", "dry-cell", "nickel", "photo", "silicon", "cuprous"]
const KINDS := ["accumulator_works", "photo_works", "silicon_furnace_works", "chlorosilane_works"]
const WARES := ["accumulator", "photo_paper", "silicon_metal", "silicon_carbide", "chlorosilane"]

var regions: Node


func run() -> void:
	root.size = Vector2i(1280, 720)
	var arguments := OS.get_cmdline_user_args()
	if not arguments.is_empty(): capture_dir = arguments[0]
	sandbox = root.get_node("SandboxWorkspace")
	workspace = root.get_node("NotebookWorkspace")
	regions = root.get_node("RegionWorkspace")
	check(sandbox.start_new().get("ok", false), "ADV1S new sandbox")
	for loan in ["long", "medium", "small", "large"]:
		check(sandbox.borrow_loan(loan).get("ok", false), "ADV1S loan " + loan)
	PanelWork = load("res://scripts/research_panel_work.gd")
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	sandbox.research_time = true
	sandbox.background_compute = false
	await lead_acid_flow()
	await dry_cell_flow()
	await nickel_flow()
	await nickel_iron_flow()
	await photo_flow()
	await dry_plate_flow()
	await silicon_flow()
	await cuprous_flow()
	save_flow()
	sandbox.research_time = false
	sentences()
	await study_flow()
	await works_flow()
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SAVE))
	if failures == 0: print("ADV1S PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


func shot(name: String) -> void:
	if capture_dir.is_empty() or DisplayServer.get_name() == "headless": return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("adv1s-" + name + ".png")) == OK, "ADV1S capture " + name)


func clean(node: Node, where: String) -> void:
	var text := met1c_text(node)
	for token in ["TODO", "adv_panel.", "works.adv", "saved_text.", "location_study.", "RUST_", "auto:", "%s", "%d", "{", "null"]:
		check(not text.contains(token), "ADV1S %s shows no internal text %s" % [where, token])


# --- benches -------------------------------------------------------------------

func open_bench(entry: String, panel_name: String, tab: String) -> Control:
	await navigate("lab_bench")
	check(BenchMenu.choose(current_scene, entry), "ADV1S %s opens from the menu" % entry)
	await frames()
	var panel: Control = current_scene.find_child(panel_name, true, false)
	check(panel != null, "ADV1S %s is there" % panel_name)
	if panel == null: return null
	var button: Button = panel.find_child(tab, true, false)
	check(button != null, "ADV1S the tab " + tab)
	if button == null: return null
	button.pressed.emit()
	await frames()
	var view: Control = panel.find_child(tab + "View", true, false)
	check(view != null and view.visible, "ADV1S the view of " + tab)
	if view == null: return null
	for col in ["AdvSamplesScroll", "AdvOperationsScroll", "AdvNotebookScroll"]:
		var scroll: Control = view.find_child(col, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281 and scroll.get_global_rect().end.y <= 721 and scroll.size.x > 200 and scroll.size.y > 300, "ADV1S %s column fits: %s %s" % [tab, col, str(scroll.get_global_rect()) if scroll != null else ""])
	check(met1c_text(view).contains(tr(view.TABS[view.tab][2])), "ADV1S the description of " + tab)
	clean(view, tab + " bench")
	return view


func press(view: Control, button: String) -> void:
	var control: Button = view.find_child(button, true, false)
	check(control != null and not control.disabled, "ADV1S %s can be pressed" % button)
	if control != null: control.pressed.emit()


func choose(view: Control, node_name: String, id: String) -> void:
	var control: OptionButton = view.find_child(node_name, true, false)
	check(control != null, "ADV1S the choice " + node_name)
	if control == null: return
	for index in control.item_count:
		if str(control.get_item_metadata(index)) == id:
			control.select(index)
			control.item_selected.emit(index)
			return
	check(false, "ADV1S %s offers %s" % [node_name, id])


func put(view: Control, node_name: String, value: float) -> void:
	var control: SpinBox = view.find_child(node_name, true, false)
	check(control != null, "ADV1S the value " + node_name)
	if control != null: control.value = value


## Scrolls whatever holds `control` so that a capture shows it.
func bring(control: Control) -> void:
	if control == null: return
	var node: Node = control.get_parent()
	while node != null:
		if node is ScrollContainer:
			await frames()
			(node as ScrollContainer).scroll_vertical += int(control.get_global_rect().position.y - (node as ScrollContainer).get_global_rect().position.y) - 8
		node = node.get_parent()
	await frames()


## Requests the draft as research work and passes the days to its result.
func work(view: Control, what: String, steps: int) -> bool:
	check(view.draft.size() == steps, "ADV1S %s drafts %d steps: %d" % [what, steps, view.draft.size()])
	var response: Dictionary = view.request_draft()
	check(response.get("ok", false), "ADV1S %s is requested: %s" % [what, view.status.text])
	if not response.get("ok", false):
		view.clear_draft()
		return false
	var job: Dictionary = PanelWork.pending(view.key)
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "ADV1S %s is done today" % what)
	else:
		check(job.get("expected_day") != null, "ADV1S %s is pending" % what)
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "ADV1S days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending(view.key).is_empty(), "ADV1S %s has arrived" % what)
	var results := met1c_text(view.results)
	check(not results.is_empty(), "ADV1S %s shows results" % what)
	check(not met1c_text(view.records).is_empty(), "ADV1S %s is in the notebook" % what)
	for word in ["含量", "組成"]:
		check(not results.contains(word), "ADV1S %s names no %s before analysis" % [what, word])
	clean(view, what)
	return true


func claim(view: Control) -> void:
	(view.find_child("AdvClaim", true, false) as LineEdit).text = "adv1s " + view.key
	press(view, "AdvAddClaim")
	await frames()
	check(view.session.get_state().get("claim") != null, "ADV1S the claim: " + view.status.text)
	press(view, "AdvEvidence")
	await frames()
	check(view.status.text.is_empty(), "ADV1S the evidence is linked: " + view.status.text)


func lead_acid_flow() -> void:
	var view := await open_bench("OpenElectro", "ElecPanel", "TabLeadAcid")
	if view == null: return
	press(view, "Adv_la_acid")
	press(view, "Adv_la_paste")
	press(view, "Adv_la_paste")
	press(view, "Adv_adv_assemble")
	press(view, "Adv_adv_charge")
	put(view, "AdvCutoff", 1.8)
	press(view, "Adv_adv_discharge")
	press(view, "Adv_la_hydrometer")
	press(view, "AdvObserveCell")
	press(view, "AdvDisassemble")
	press(view, "Adv_la_titrate")
	if await work(view, "the accumulator", 10):
		await claim(view)
		await shot("lead-acid")


func dry_cell_flow() -> void:
	var view := await open_bench("OpenElectro", "ElecPanel", "TabDryCell")
	if view == null: return
	check(met1c_text(view).contains(tr("adv_panel.receive.note")), "ADV1S the ore note")
	check((view.find_child("AdvReceiveWarehouse", true, false) as Button).disabled, "ADV1S no warehouse ore, no carrying in")
	var before: String = view.session.export_json()
	var refused: Dictionary = view.session.receive_survey_sample(regions.session, 999999)
	check(not refused.get("ok", false) and not view.refusal_text(refused).is_empty(), "ADV1S an unknown sample is refused: " + view.refusal_text(refused))
	check(view.session.export_json() == before, "ADV1S the refusal changed nothing")
	press(view, "Adv_dc_liquid")
	press(view, "Adv_adv_assemble")
	press(view, "Adv_adv_discharge")
	press(view, "Adv_dc_rest")
	press(view, "AdvObserveCell")
	press(view, "Adv_dc_assay")
	if await work(view, "the dry cell", 6):
		await shot("dry-cell")


func nickel_flow() -> void:
	var view := await open_bench("OpenChemistry", "ChemPanel", "TabNickel")
	if view == null: return
	# A roast below its window is refused with the window and changes nothing.
	var before: String = view.session.export_json()
	put(view, "AdvRoastTemperature", 450)
	press(view, "Adv_ni_roast")
	var refused: Dictionary = view.request_draft()
	check(not refused.get("ok", false) and view.status.text == tr("adv_panel.refusal.roast_temperature") % ["500", "727"], "ADV1S the cold roast is refused: " + view.status.text)
	check(view.session.export_json() == before and PanelWork.pending("nickel").is_empty(), "ADV1S the cold roast changed nothing")
	view.clear_draft()
	put(view, "AdvRoastTemperature", 627)
	press(view, "Adv_ni_roast")
	press(view, "Adv_ni_smelt")
	choose(view, "AdvAssay", "auto:matte")
	press(view, "Adv_ni_assay")
	if await work(view, "the nickel matte", 3):
		await shot("nickel")


func nickel_iron_flow() -> void:
	var view := await open_bench("OpenElectro", "ElecPanel", "TabNickelIron")
	if view == null: return
	press(view, "Adv_adv_assemble")
	press(view, "Adv_adv_charge")
	put(view, "AdvCutoff", 1.0)
	press(view, "Adv_adv_discharge")
	press(view, "AdvObserveCell")
	press(view, "AdvDisassemble")
	if await work(view, "the nickel-iron cell", 5):
		await shot("nickel-iron")


func photo_flow() -> void:
	var view := await open_bench("OpenChemistry", "ChemPanel", "TabPhoto")
	if view == null: return
	check(met1c_text(view).contains(tr("adv_panel.warning.ammoniacal_silver")), "ADV1S the silver warning")
	press(view, "Adv_ph_dissolve")
	choose(view, "AdvPart0", "ph-water")
	put(view, "AdvPart0Grams", 100)
	choose(view, "AdvPart1", "auto:nitrate")
	put(view, "AdvPart1Grams", 100)
	press(view, "Adv_ph_mix")
	press(view, "Adv_ph_coat")
	press(view, "Adv_ph_expose")
	choose(view, "AdvPart0", "ph-copperas")
	choose(view, "AdvPart1", "ph-water")
	put(view, "AdvPart1Grams", 50)
	press(view, "Adv_ph_mix")
	press(view, "Adv_ph_immerse")
	choose(view, "AdvPart0", "ph-thiosulfate")
	press(view, "Adv_ph_mix")
	choose(view, "AdvBath", "auto:fix")
	put(view, "AdvMinutes", 15)
	press(view, "Adv_ph_immerse")
	for step in [1, 5, 10]:
		put(view, "AdvStep", step)
		press(view, "Adv_ph_density")
	press(view, "Adv_ph_weigh")
	press(view, "AdvObserveSheet")
	if await work(view, "the paper print", 13):
		check(view.find_child("AdvCurveGamma", true, false) != null, "ADV1S the curve has its gamma")
		await shot("photo")
	choose(view, "AdvPart0", "auto:nitrate")
	put(view, "AdvPart0Grams", 40)
	choose(view, "AdvPart1", "ph-ammonia")
	put(view, "AdvPart1Grams", 20)
	choose(view, "AdvPart2", "ph-water")
	put(view, "AdvPart2Grams", 100)
	press(view, "Adv_ph_mix")
	choose(view, "AdvPart0", "auto:mix")
	put(view, "AdvPart0Grams", 100)
	choose(view, "AdvPart1", "ph-formaldehyde")
	put(view, "AdvPart1Grams", 5)
	put(view, "AdvPart2Grams", 20)
	press(view, "Adv_ph_mix")
	press(view, "Adv_ph_mirror")
	press(view, "Adv_ph_read_mirror")
	choose(view, "AdvRecoverBath", "auto:mix")
	press(view, "Adv_ph_recover")
	if await work(view, "the silver mirror", 5):
		await shot("mirror")


## ADV1f-3S: bittern to a developed and read dry plate on the photographic tab.
func dry_plate_flow() -> void:
	var view := await open_bench("OpenChemistry", "ChemPanel", "TabPhoto")
	if view == null: return
	for note in ["dry_plate", "gelatin", "ripening"]:
		check(met1c_text(view).contains(tr("adv_panel.note." + note)), "ADV1S the dry plate's note " + note)
	check(met1c_text(view).contains(tr("adv_panel.warning.acid_gas")), "ADV1S the chlorine warning")
	var supplies := met1c_text(view.container_list)
	for key in ["adv_panel.name.bittern", "adv_panel.name.potassium_carbonate", "adv_panel.name.potassium_oxalate", "adv_panel.name.gelatin"]:
		check(supplies.contains(tr(key)), "ADV1S the supply " + key)

	# Silver with oxalate is refused with its own sentence and changes nothing.
	var before: String = view.session.export_json()
	choose(view, "AdvPart0", "auto:nitrate")
	put(view, "AdvPart0Grams", 10)
	choose(view, "AdvPart1", "dp-oxalate")
	put(view, "AdvPart1Grams", 50)
	put(view, "AdvPart2Grams", 0)
	press(view, "Adv_ph_mix")
	var refused: Dictionary = view.request_draft()
	check(not refused.get("ok", false) and view.status.text == tr("adv_panel.refusal.silver_oxalate"), "ADV1S silver with oxalate: " + view.status.text)
	check(view.session.export_json() == before and PanelWork.pending("photo").is_empty(), "ADV1S the refused mix changed nothing")
	view.clear_draft()

	press(view, "Adv_dp_strip")
	press(view, "Adv_dp_salt")
	if not await work(view, "the bromide", 2): return
	# Before the analysis the salt is what it looks like.
	var lines: Array = view.results.find_children("*Reading_*", "Label", true, false).map(func(label: Node): return (label as Label).text)
	check(lines.all(func(line: String): return not line.begins_with(tr("adv_panel.reading.bromine").split("%")[0])), "ADV1S no bromine before the analysis")
	press(view, "Adv_dp_assay")
	if not await work(view, "the bromide analysis", 1): return
	lines = view.results.find_children("*Reading_*", "Label", true, false).map(func(label: Node): return (label as Label).text)
	for word in ["bromine", "chlorine"]:
		check(lines.any(func(line: String): return line.begins_with(tr("adv_panel.reading." + word).split("%")[0])), "ADV1S the analysis reads " + word)
	put(view, "AdvSilverGrams", 20)
	put(view, "AdvNitricGrams", 65)
	press(view, "Adv_ph_dissolve")
	press(view, "Adv_dp_emulsify")
	press(view, "Adv_dp_ripen")
	press(view, "AdvObserveEmulsion")
	press(view, "Adv_dp_wash")
	press(view, "Adv_dp_coat")
	if not await work(view, "the emulsion", 6): return
	var seen := met1c_text(view.results)
	check(seen.contains(tr("adv_panel.tint.orange")) or seen.contains(tr("adv_panel.tint.violet")) or seen.contains(tr("adv_panel.tint.green")), "ADV1S the emulsion's colour")
	await bring(view.find_child("AdvDryPlateDescription", true, false))
	await shot("dry-plate")

	choose(view, "AdvSheet", "auto:dry-plate")
	choose(view, "AdvLight", "candle")
	put(view, "AdvSeconds", 100)
	press(view, "Adv_ph_expose")
	choose(view, "AdvPart0", "dp-oxalate")
	put(view, "AdvPart0Grams", 75)
	choose(view, "AdvPart1", "ph-copperas")
	put(view, "AdvPart1Grams", 25)
	put(view, "AdvPart2Grams", 0)
	press(view, "Adv_ph_mix")
	choose(view, "AdvBathSheet", "auto:dry-plate")
	choose(view, "AdvBath", "auto:mix")
	put(view, "AdvMinutes", 5)
	put(view, "AdvTemperature", 18)
	press(view, "Adv_ph_immerse")
	choose(view, "AdvPart0", "ph-thiosulfate")
	put(view, "AdvPart0Grams", 100)
	choose(view, "AdvPart1", "ph-water")
	put(view, "AdvPart1Grams", 50)
	press(view, "Adv_ph_mix")
	choose(view, "AdvBath", "auto:fix")
	put(view, "AdvMinutes", 15)
	press(view, "Adv_ph_immerse")
	choose(view, "AdvReadSheet", "auto:dry-plate")
	for step in [1, 5, 10]:
		put(view, "AdvStep", step)
		press(view, "Adv_ph_density")
	if not await work(view, "the dry plate", 8): return
	check(view.find_child("AdvCurveGamma", true, false) != null, "ADV1S the plate's curve")
	check(view.find_child("AdvDryPlateSpeedNote", true, false) != null, "ADV1S the plate's speed note")
	check(met1c_text(view.container_list).contains(tr("adv_panel.name.oxalate_developer")), "ADV1S the developer is named")
	var methods: Array = view._own_records().map(func(record: Dictionary): return str(record.metadata.method))
	var saved: GDScript = load("res://scripts/saved_text.gd")
	for method: String in [saved.BROMINE_STRIP, saved.BROMIDE_ASSAY]:
		check(method in methods, "ADV1S the record method " + method)
	await bring(view.find_child("AdvCurveSection", true, false))
	await shot("dry-plate-curve")


func silicon_flow() -> void:
	var view := await open_bench("OpenChemistry", "ChemPanel", "TabSilicon")
	if view == null: return
	for warning in ["monoxide", "hydrogen", "acid_gas", "chlorosilane"]:
		check(met1c_text(view).contains(tr("adv_panel.warning." + warning)), "ADV1S the warning " + warning)
	press(view, "Adv_si_furnace")
	press(view, "Adv_si_assay")
	press(view, "Adv_si_hcl")
	press(view, "Adv_si_rectify")
	press(view, "Adv_si_analyse")
	if await work(view, "the silicon", 5):
		await shot("silicon")


## ADV1f-4: both ways to cuprous oxide on the copper oxide tab.
func cuprous_flow() -> void:
	var view := await open_bench("OpenChemistry", "ChemPanel", "TabCuprous")
	if view == null: return
	for warning in ["adv_panel.warning.cuprous_furnace", "adv_panel.warning.cuprous_lye", "adv_panel.warning.cuprous_vapour", "adv_panel.warning.cuprous_hydrogen"]:
		check(met1c_text(view).contains(tr(warning)), "ADV1S the copper warning " + warning)
	check(met1c_text(view).contains(tr("adv_panel.note.cuprous")), "ADV1S no electrical properties")
	var supplies := met1c_text(view.container_list)
	for key in ["adv_panel.name.copper_plate", "adv_panel.name.vitriol_liquor", "adv_panel.name.rochelle_liquor", "works.item.caustic_liquor",
			"adv_panel.name.invert_sugar", "adv_panel.name.dilute_sulfuric", "adv_panel.name.hydrochloric", "fertilizer_panel.name.ammonia_liquor", "elec_panel.name.water"]:
		check(supplies.contains(tr(key)), "ADV1S the copper supply " + key)

	# A cold furnace is refused with the model's window and changes nothing.
	var before: String = view.session.export_json()
	put(view, "AdvOxidizeTemperature", 400)
	press(view, "Adv_cx_oxidize")
	var refused: Dictionary = view.request_draft()
	check(not refused.get("ok", false) and view.status.text == tr("metallurgy_panel.refusal.temperature_range") % [500, 1082], "ADV1S the cold plate: " + view.status.text)
	check(view.session.export_json() == before and PanelWork.pending("cuprous").is_empty(), "ADV1S the refused firing changed nothing")
	view.clear_draft()

	put(view, "AdvOxidizeTemperature", 1000)
	press(view, "Adv_cx_oxidize")
	choose(view, "AdvSources", "cx-plate")
	press(view, "AdvObserveLot")
	press(view, "Adv_cx_polish")
	press(view, "Adv_cx_weigh")
	if not await work(view, "the fired plate", 4): return
	check(met1c_text(view.results).contains(tr("adv_panel.cuprous.solid.black")), "ADV1S the black skin is seen")

	put(view, "AdvReduceTemperature", 95)
	put(view, "AdvReduceMinutes", 30)
	press(view, "Adv_cx_reduce")
	press(view, "Adv_cx_filter")
	choose(view, "AdvReagent", "cx-hydrochloric")
	put(view, "AdvDilution", 60)
	press(view, "Adv_cx_test")
	press(view, "Adv_cx_hydrogen")
	if not await work(view, "the red precipitate", 4): return
	var shown := met1c_text(view.results)
	check(shown.contains(tr("adv_panel.cuprous.sign.colourless")) and shown.contains(tr("adv_panel.cuprous.sign.white_on_dilution")), "ADV1S the test tube's signs: " + shown)
	check(view.results.find_children("*Reading_*", "Label", true, false).size() >= 2, "ADV1S the boat is weighed")
	for word in ["Cu₂O", "CuO"]:
		check(not shown.contains(word) and not met1c_text(view.container_list).contains(word), "ADV1S no formula before analysis " + word)
	var saved: GDScript = load("res://scripts/saved_text.gd")
	var methods: Array = view._own_records().map(func(record: Dictionary): return str(record.metadata.method))
	for method: String in [saved.COPPER_PLATE_OXIDATION, saved.COPPER_SUGAR_REDUCTION]:
		check(method in methods, "ADV1S the record method " + method)
	clean(view, "the copper oxide bench")
	await claim(view)
	await shot("cuprous")
	await bring(view.find_child("AdvDescription", true, false))
	await shot("cuprous-operations")


func save_flow() -> void:
	var held := {}
	for key: String in KEYS:
		held[key] = workspace.ensure_adv(key).export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "ADV1S the workspace saves")
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false), "ADV1S the workspace loads: " + str(loaded.get("error", "")))
	for key: String in KEYS:
		check(workspace.ensure_adv(key).export_json() == held[key], "ADV1S the %s bench is identical after reload" % key)
	var decoded: Dictionary = Archive.decode(FileAccess.get_file_as_string(SAVE))
	var payload: Dictionary = JSON.parse_string(str(decoded.payload)) if decoded.payload is String else decoded.payload
	for key: String in KEYS:
		check(payload.erase(key.replace("-", "_") + "_bench_json"), "ADV1S the save holds " + key)
	var older := FileAccess.open(SAVE, FileAccess.WRITE)
	older.store_string(str(Archive.encode(JSON.stringify(payload)).get("json", "")))
	older.close()
	loaded = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.ensure_adv("photo").get_state().get("bench") == null, "ADV1S a save without them loads with new benches")


# --- works ---------------------------------------------------------------------

func sentences() -> void:
	var panel_script: GDScript = load("res://scripts/works_panel.gd")
	for entry: Array in [
		["accumulator_works", "no_lead_feed"], ["accumulator_works", "no_litharge_feed"],
		["photo_works", "no_silver_feed"], ["photo_works", "no_nitric_acid_feed"],
		["silicon_furnace_works", "no_carbon_feed"], ["chlorosilane_works", "no_silicon_metal_feed"],
		["chlorosilane_works", "no_hydrochloric_acid_feed"],
	]:
		var lines: Array = panel_script.reason_lines({"kind": entry[0], "status": "stopped", "reason": entry[1]}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr("works.adv.reason." + str(entry[1])), "ADV1S stopped %s %s" % [entry[0], entry[1]])
	for code in ["lead", "litharge", "silver", "nitric_acid", "sand", "carbon", "silicon_metal", "hydrochloric_acid", "power"]:
		var lines: Array = panel_script.reason_lines({"kind": "silicon_furnace_works", "status": "running", "last": {"ferm": {"limit": code}}}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr("works.adv.limit") % tr("works.adv.limit." + code), "ADV1S short day " + code)
	for entry: Array in [["no_accumulator", "no_accumulator"], ["no_photo_paper", "no_photo_paper"], ["no_silicon_metal_stock", "no_silicon_metal"], ["no_silicon_carbide_stock", "no_silicon_carbide"], ["no_chlorosilane", "no_chlorosilane"]]:
		var shown: String = panel_script.error_text({"error": {"kind": "works", "code": entry[0]}})
		check(shown == tr("works.adv.error." + str(entry[1])), "ADV1S the refusal " + str(entry[0]) + ": " + shown)
	check(panel_script.error_text({"error": {"kind": "works", "code": "off_specification", "ware": "photo_paper"}}) == tr("works.adv.error.off_specification"), "ADV1S off the specification")
	check(panel_script.error_text({"error": {"kind": "works", "code": "off_specification", "ware": "aspirin"}}) == tr("works.ferm2.error.off_specification"), "ADV1S the pharmaceutical sentence stays")
	var planet_script: GDScript = load("res://scripts/planet.gd")
	for code in ["lead_ore", "uranium_ore", "thorium_ore", "manganese_ore", "nickel_ore", "aluminium_ore"]:
		check(planet_script.RESOURCES.has(code) and tr("planet.resource." + code) != "planet.resource." + code, "ADV1S the resource name " + code)


func study_flow() -> void:
	check(regions.set_region(HOME).get("ok", false), "ADV1S show home")
	regions.refresh_view()
	await navigate("location_study")
	var study: Control = current_scene
	study.View.choose(study.route, "silicon_metal")
	study.route.item_selected.emit(study.route.selected)
	study.refresh()
	for _i in range(900):
		await process_frame
		if study._iron_ticket < 0 and not study.result.is_empty(): break
	await frames()
	var shown := met1c_text(study)
	check(shown.contains(tr("location_study.build_controls.silicon_metal")), "ADV1S the silicon route")
	check(shown.contains(tr("location_study.build_ui.notice_silicon")), "ADV1S the silicon band")
	var stage: Dictionary = study.result.get(study.stage_key, {})
	check(bool(stage.get("silicon", false)) and not stage.get("candidates", []).is_empty(), "ADV1S silicon has candidates")
	var item: Dictionary = study.selected()
	if bool(item.get("unestimated", false)):
		check(shown.contains(tr("location_study.silicon.unestimated")), "ADV1S why silicon has no cost")
	else:
		check(shown.contains(tr("location_study.silicon.note")), "ADV1S the silicon note")
	clean(study, "the silicon study")
	await shot("study")
	var button: Button = study.find_child("LocationSiliconBuild", true, false)
	check(button != null and button.is_visible_in_tree() and button.text == tr("location_study.build_details.silicon_button"), "ADV1S the build button")
	if button == null or button.disabled: return
	button.pressed.emit()
	await frames()
	await frames()
	var panel: VBoxContainer = current_scene.works_panel if "works_panel" in current_scene else null
	check(panel != null and str(panel.current_kind()) == "silicon_furnace_works", "ADV1S the study opens the furnace's build form")


func land_near(near: Vector2) -> Vector2:
	for step in range(0, 60):
		for offset: Vector2 in [Vector2(step, 0), Vector2(-step, 0), Vector2(0, step), Vector2(0, -step)]:
			var at := near + offset * 250.0
			var site: Dictionary = sandbox.session.call("works_site_in", regions.session, HOME, roundi(at.x), roundi(at.y))
			if site.get("ok", false) and bool(site.get("land", false)):
				return at
	return Vector2.INF


func works_flow() -> void:
	check(regions.set_region(HOME).get("ok", false), "ADV1S show home")
	regions.refresh_view()
	await navigate("region_map")
	var map_view: Control = current_scene
	map_view.set_mode("resources")
	await frames()
	var legend: String = tr("works.legend")
	for glyph: String in ["∥", "▱", "⬚", "⊖"]:
		check(legend.count(glyph) == 1 and map_view.get_theme_default_font().has_char(glyph.unicode_at(0)), "ADV1S the legend's glyph " + glyph)
	var at := land_near(Vector2(12000, 12000))
	check(at != Vector2.INF, "ADV1S a land point")
	if at == Vector2.INF: return
	map_view.select_position(at)
	await frames()
	var panel: VBoxContainer = map_view.works_panel
	var built := {}
	for kind: String in KINDS:
		var listed := false
		for index in panel.kind_choice.item_count:
			if panel.kind_choice.get_item_metadata(index) == kind:
				panel.kind_choice.select(index)
				panel.kind_choice.item_selected.emit(index)
				listed = true
		check(listed, "ADV1S the build form offers " + kind)
		panel.requote()
		await frames()
		check(panel.kind_note.text == tr("works.adv.description." + kind), "ADV1S the description of " + kind)
		var make: OptionButton = panel.ferm.adv_make
		check(make.item_count == (2 if kind in ["silicon_furnace_works", "chlorosilane_works"] else 1), "ADV1S the makes of " + kind)
		check(not panel.quote.is_empty(), "ADV1S %s is quoted: %s" % [kind, panel.quote_error.text])
		clean(panel, "the form of " + kind)
		if panel.quote.is_empty(): continue
		if kind == "silicon_furnace_works":
			await bring(panel.kind_choice)
			await shot("works-form")
		var reply: Dictionary = panel.build()
		check(reply.get("ok", false), "ADV1S build %s: %s" % [kind, JSON.stringify(reply.get("error", {}))])
		if reply.get("ok", false): built[kind] = int(reply.works_id)
		await frames()
	# Construction passes and the first days show why nothing is made.
	check(sandbox.advance_days(40).get("ok", false), "ADV1S forty days")
	await navigate("region_map")
	var inventory: VBoxContainer = current_scene.inventory
	for kind: String in built:
		inventory.select_factory(built[kind])
		await frames()
		var shown := met1c_text(inventory)
		check(shown.contains(tr("works.name." + kind)), "ADV1S the list names " + kind)
		clean(inventory, "the details of " + kind)
		if kind == "silicon_furnace_works":
			await bring(inventory.find_child("WorksFermCoal_%d" % built[kind], true, false) if inventory.find_child("WorksFermCoal_%d" % built[kind], true, false) != null else inventory)
			await shot("works-details")
	# ENV2S 「漏れへの備え」: only the chlorosilane works has the section.
	var all_works: Array = sandbox.session.works_in(regions.session, HOME).get("works", [])
	for w: Dictionary in all_works:
		var wid := int(w.works_id)
		if not built.values().has(wid): continue
		check(w.has("leak_safety") == (str(w.kind) == "chlorosilane_works"), "ENV2S the safeguards of %s: %s" % [w.kind, JSON.stringify(w.get("leak_safety"))])
		if str(w.kind) != "chlorosilane_works": continue
		inventory.select_factory(wid)
		await frames()
		for node: String in ["WorksLeakVentilationBtn", "WorksLeakSealingBtn", "WorksLeakNote"]:
			check(inventory.find_child("%s_%d" % [node, wid], true, false) != null, "ENV2S the chlorosilane works shows " + node)
		var heading_found := false
		for label: Label in inventory.find_children("*", "Label", true, false):
			if label.text == tr("works.leak.heading"): heading_found = true
		check(heading_found, "ENV2S the heading of the safeguards")
		var bought: Dictionary = sandbox.session.call("add_leak_safeguard_in", regions.session, HOME, wid, "sealing")
		check(bought.get("ok", false) and int(bought.silver) == int(w.leak_safety.sealing_silver), "ENV2S sealing bought: " + JSON.stringify(bought))
		var again: Dictionary = sandbox.session.call("add_leak_safeguard_in", regions.session, HOME, wid, "sealing")
		check(not again.get("ok", false), "ENV2S sealing twice is refused")
	# The markets' titles, and a sale with nothing in the warehouse.
	var read: Dictionary = sandbox.session.works_in(regions.session, HOME)
	for ware: String in WARES:
		inventory.petroleum_market_rows(read, ware)
		var title: Label = inventory.find_child(str(inventory.PETROLEUM_WARES[ware].node) + "IncumbentsTitle", true, false)
		check(title != null and title.text == tr("regional_inventory.%s_market.incumbents_title" % ware), "ADV1S the market of " + ware)
		var reply: Dictionary = inventory.sell_petroleum(ware)
		check(not reply.get("ok", false), "ADV1S nothing to sell of " + ware)
		var expected := tr("works.adv.error." + ("no_%s" % ware))
		check(inventory.status.text == expected, "ADV1S the empty sale of %s: %s" % [ware, inventory.status.text])
	await bring(inventory.find_child("AccumulatorIncumbentsTitle", true, false))
	await shot("markets")
