extends SceneTree
## PH3c (docs/design/ph3-routes.md): the screen 「製法」, its three ways in,
## choosing a route, the card following the route's steps and the table filled
## from the player's own record. With an output directory argument, saves the
## `ph3-*.png` screenshots.
const Fixture = preload("res://tests/notebook_fixture.gd")
const SALT := "p1_salt_store"
const CHIP := "RouteStep_salt_open_pan_salt_evaporate"

var checks := 0
var failed := false
var output := ""
var sandbox: Node
var research: Node
var region: Node


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty():
		output = args[0]
	run.call_deferred()


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failed = true
		printerr("FAIL: PH3 " + message)
	return value


func frames(count: int = 16) -> void:
	for _i in count:
		await process_frame


func find(node_name: String, from: Node = null) -> Node:
	return (from if from != null else current_scene).find_child(node_name, true, false)


func press(node_name: String, from: Node = null) -> bool:
	var button := find(node_name, from) as BaseButton
	if not check(button != null and button.is_visible_in_tree() and not button.disabled, "button " + node_name):
		return false
	button.pressed.emit()
	await frames()
	return true


func text(node_name: String, from: Node = null) -> String:
	var node := find(node_name, from)
	if node is RichTextLabel:
		return (node as RichTextLabel).get_parsed_text()
	return str(node.get("text")) if node != null else ""


func plain(value: String) -> String:
	return value.replace("[b]", "").replace("[/b]", "")


func shot(file_name: String) -> void:
	if output.is_empty() or DisplayServer.get_name() == "headless":
		return
	await frames(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	print("PH3 capture: ", file_name)


func card_step() -> Dictionary:
	var works: Dictionary = sandbox.session.call("great_works", region.session, research.notebook)
	var guidance: Variant = works.get("guidance")
	if not guidance is Dictionary or not guidance.get("step") is Dictionary:
		return {}
	return guidance.step


func panel() -> Node:
	return current_scene.find_child("RoutesPanel", true, false)


func close_panel() -> void:
	# PH3i: the screen is its own; 「戻る」 comes back to where it was opened from.
	if panel() != null and find("RoutesReturn") != null:
		await press("RoutesReturn")
		await frames(20)


func run() -> void:
	await frames()
	sandbox = root.get_node("SandboxWorkspace")
	research = root.get_node("NotebookWorkspace")
	region = root.get_node("RegionWorkspace")
	sandbox.background_compute = false
	check(sandbox.start_new(123).get("ok", false), "a new sandbox")

	await choose_a_route()
	await record_an_experiment()
	await the_other_ways_in()
	await an_experiment_screen()
	await the_pages_of_materials()
	await no_page_is_empty()

	if failed:
		printerr("PH3 FAIL: %d checks" % checks)
		quit(1)
		return
	print("PH3 PASS %d checks" % checks)
	quit()


## The card asks for a route; 「製法を見る」 shows them; one is chosen.
func choose_a_route() -> void:
	change_scene_to_file("res://scenes/great_works.tscn")
	await frames(30)
	await press("GreatWorkPick", find("GreatWork_" + SALT))
	check(str(card_step().get("code", "")) == "experiment" and str(card_step().get("default_route", "")) == "salt_open_pan", "the first route by default: " + str(card_step()))
	check(text("GreatWorkRouteNote") == plain(tr("great_work.guide.default_route") % tr("routes.route.salt_open_pan.name")), "says so: " + text("GreatWorkRouteNote"))
	check(find("GreatWorkShow") == null, "no place to show for a bench step")
	await press("GreatWorkRoutes")
	var screen := panel()
	if not check(screen != null, "the routes screen opens from the card"):
		return
	for key in ["salt_open_pan", "salt_solar_pond", "salt_purified"]:
		check(find("Route_" + key, screen) != null, "a route " + key)
	check(text(CHIP, screen).contains(tr("routes.state.untried")), "untried: " + text(CHIP, screen))
	check(int(find(CHIP, screen).get("reached")) == 0, "no circle filled")
	check(text("RoutesRecipeNote", screen) == tr("routes.recipe.note"), "the note on the numbers")
	check(find("RoutesNote", screen) == null and find("RoutesReturn") != null, "no note; a way back to the card's screen")
	bands_and_records(screen)
	await shot("ph3-routes.png")
	await details(screen)
	await press("RouteSelect_salt_open_pan", screen)
	await frames()
	screen = panel()
	check(find("RouteSelect_salt_open_pan", screen) == null, "no button for the chosen route")
	check(text("RouteActive_salt_open_pan", screen) == tr("routes.flow.chosen") and find("RouteActive_salt_solar_pond", screen) == null, "the words in its place")
	check((find("RouteRow_salt_open_pan", screen).get_child(0) as ColorRect).color.a > 0.0 and (find("RouteRow_salt_solar_pond", screen).get_child(0) as ColorRect).color.a == 0.0, "a line down the chosen one's edge")
	check(find("RouteSelect_salt_solar_pond", screen) == null or not (find("RouteSelect_salt_solar_pond", screen) as Button).disabled, "the others stay")
	await close_panel()
	var step := card_step()
	check(step.get("default_route") == null and find("GreatWorkRouteNote") == null, "a chosen route has no note")
	check(str(step.get("code", "")) == "experiment" and str(step.route_step.key) == "salt_evaporate", "try it on the bench: " + str(step))
	check(text("GreatWorkNext").contains(tr("sandbox_bar.navigation.text_5")), "names the screen: " + text("GreatWorkNext"))


## The band of a facility: its heading, its squares and a day's tonnes; no
## amounts where no facility does the band so.
func bands_and_records(screen: Node) -> void:
	check(text("RouteBandName_salt_open_pan_0", screen) == tr("routes.step.salt_evaporate.name"), "the band's steps: " + text("RouteBandName_salt_open_pan_0", screen))
	check(find("RouteBandNumber_salt_open_pan_0", screen) == null, "one stage, no number")
	var band := find("RouteBand_salt_open_pan_0", screen)
	check(text("FlowBoxName", band) == tr("RUST_INDUSTRY_ROUTE_SALTWORKS"), "the facility, in the box")
	check(text("FlowBoxDay", band) == tr("routes.recipe.day"), "a day")
	check(text("SlotName", find("RouteSlot_coal", band)) == tr("routes.recipe.fuel"), "every fuel reads as fuel, also where the form has no fuel choice")
	var brine := find("RouteSlot_brine", band)
	check(brine != null and text("SlotName", brine) == tr("routes.material.brine"), "brine goes in")
	check(brine != null and text("SlotAmount", brine) == "2.7 t", "its tonnes: " + text("SlotAmount", brine))
	check(find("RouteSlot_salt", band) != null and find("RouteSlot_coal", band) != null, "salt and the fuel")
	var pond := find("RouteBand_salt_solar_pond_0", screen)
	check(find("FlowBoxDay", pond) == null and text("FlowBoxName", pond) == tr("routes.step.salt_evaporate.name"), "no numbers for the ponds: the step's name alone in the box")
	check(find("SlotAmount", pond) == null, "names only")
	check(text("RouteSite_salt_open_pan_good", screen) == tr("routes.route.salt_open_pan.good_site"), "where it suits")
	check(text("RouteSite_salt_open_pan_bad", screen) == tr("routes.route.salt_open_pan.bad_site"), "and does not")
	check(find("RouteNoRecord_salt_open_pan", screen) == null, "nothing is said of a missing record")
	check(find("RouteTable_salt_open_pan", screen) == null and find("RouteRecord_salt_open_pan_salt_evaporate", screen) == null, "no table")
	check(find("RouteBand_salt_purified_1", screen) != null, "two facilities, two bands")


## 「くわしく」 is closed until pressed: the story, reactions and source.
func details(screen: Node) -> void:
	var box := find("RouteDetails_salt_open_pan", screen) as Control
	check(box != null and not box.visible, "closed")
	await press("RouteMore_salt_open_pan", screen)
	check(box.visible, "opened")
	check(text("RouteSource_salt_open_pan", screen).begins_with(tr("routes.screen.source").get_slice("%s", 0)), "a source")
	check(find("RouteSource_salt_purified", screen) == null, "no unconfirmed source")
	check(text("RouteReactions_salt_open_pan", screen) == tr("routes.screen.reactions"), "the heading of the reactions")
	await press("RouteMore_salt_open_pan", screen)
	check(not box.visible, "closed again")


## An evaporation in the notebook: the step is tried, the card asks for the
## pilot and the table links the record.
func record_an_experiment() -> void:
	var made := Fixture.new_lab()
	check(made.ok, "a bench")
	var lab: RefCounted = made.lab
	for operation: Dictionary in [
		{"Transfer": {"from": "acid", "to": "beaker-1", "fraction": 0.02, "selection": "Liquid"}},
		{"Evaporate": {"vessel": "beaker-1", "water_kg": 0.005}},
	]:
		var done: Dictionary = lab.execute_json(JSON.stringify(operation))
		check(done.ok, "an operation " + JSON.stringify(done.get("error", {})))
	research.ensure_sessions()
	var id: int = research.next_id(research.notebook.get_state().records)
	var recorded: Dictionary = research.notebook.insert_record(lab, Fixture.metadata_for(id, 1, "ph3", "ph3", 1.0))
	check(recorded.ok, "recorded " + JSON.stringify(recorded.get("error", {})))
	sandbox.changed.emit()
	await frames()
	var step := card_step()
	check(str(step.get("code", "")) == "pilot", "then the pilot: " + str(step))
	await press("GreatWorkRoutes")
	var screen := panel()
	check(text(CHIP, screen).contains(tr("routes.state.bench")), "tried: " + text(CHIP, screen))
	check(int(find(CHIP, screen).get("reached")) == 1, "one circle filled for the bench")
	check(find("RouteNoRecord_salt_open_pan", screen) == null, "a table now")
	check(text("RouteRecordsTitle_salt_open_pan", screen) == tr("routes.records.title"), "titled")
	var link := find("RouteRecord_salt_open_pan_salt_evaporate", screen) as Button
	check(link != null and link.text == tr("routes.table.record") % id, "the record is linked")
	# The table of the second picture: the record's row and the sources.
	(find("RoutesScroll", screen) as ScrollContainer).ensure_control_visible(find("Route_salt_open_pan", screen))
	await shot("ph3-tried.png")
	link.pressed.emit()
	await frames(30)
	check(current_scene.scene_file_path.ends_with("research_notebook.tscn") and int(current_scene.selected_record) == id, "the record opens")


## The notebook's button and a good's row on 「大事業」.
func the_other_ways_in() -> void:
	await press("SandboxNav_routes")
	var screen := panel()
	if not check(screen != null and find("RoutesReturn") == null, "the routes screen opens from the top bar, with no way back"):
		return
	await press("RoutesGood_sulfuric_acid", screen)
	screen = panel()
	check(find("Route_sulfuric_contact", screen) != null, "a route of a good no great work asks for")
	check(find("RouteNoFacility_sulfuric_contact", screen) != null, "it has no facility")
	check(find("RouteSelect_sulfuric_contact", screen) == null, "and is not chosen")
	check(find("FlowBoxDay", find("RouteBand_sulfuric_contact_0", screen)) == null, "its materials without numbers")
	check(find("RouteSlot_sulfur", find("RouteBand_sulfuric_contact_0", screen)) != null, "sulfur goes in")
	var scroll := find("RoutesScroll", screen) as ScrollContainer
	scroll.ensure_control_visible(find("Route_sulfuric_contact", screen))
	await shot("ph3f-no-facility.png")
	await press("RoutesGood_aluminium", screen)
	screen = panel()
	check(find("RouteBand_aluminium_hall_3", screen) != null, "four facilities, four bands")
	await shot("ph3f-four-bands.png")
	await press("RoutesGood_salt", screen)
	screen = panel()
	check(find("RouteBand_salt_open_pan_0_alt1", screen) == null, "the saltworks takes the lake's brine only: no band for the sea's")
	await shot("ph3g-salt.png")
	await press("RoutesGood_preserved_food", screen)
	screen = panel()
	var salted := find("RouteBands_preserve_salted", screen)
	for alt in [1, 2]:
		check(find("RouteBand_preserve_salted_0_alt%d" % alt, screen) != null, "a band for each food, salted: %d" % alt)
	check(find("RouteBand_preserve_salted_0_alt3", screen) == null, "and no more")
	check(find("RouteSlot_tuber", find("RouteBand_preserve_salted_0", screen)) != null, "the default food first: the tuber")
	check(find("RouteSlot_meat", find("RouteBand_preserve_salted_0_alt1", screen)) != null, "then the meat")
	check(find("RouteSlot_sweet_root", find("RouteBand_preserve_salted_0_alt2", screen)) != null, "then the sweet root")
	check(find("RouteBand_preserve_pickled_0_alt1", screen) != null and find("RouteBand_preserve_pickled_0_alt2", screen) == null, "the pickle takes two foods (meat is only salted)")
	check(text("RouteBandName_preserve_salted_0", screen) == tr("routes.step.preserve_salt.name"), "one heading for the bands")
	check(salted != null, "the bands of a route")
	(find("RoutesScroll", screen) as ScrollContainer).scroll_vertical = 0
	await shot("ph3g-preserved.png")
	(find("RoutesScroll", screen) as ScrollContainer).ensure_control_visible(find("Route_preserve_pickled", screen))
	await shot("ph3g-preserved-pickled.png")
	await press("RoutesGood_quicklime", screen)
	screen = panel()
	check(text("SlotName", find("RouteSlot_coal", find("RouteBand_lime_kiln_0", screen))) == tr("routes.recipe.fuel"), "a fuel the form lets you choose reads as fuel, not by name")
	await press("RoutesGood_pig_iron", screen)
	screen = panel()
	check(find("RouteBand_iron_hot_blast_1_alt1", screen) != null, "the stoved furnace on charcoal too")
	check(text("SlotName", find("RouteSlot_coke", find("RouteBand_iron_hot_blast_1", screen))) == tr("great_work.item.coke"), "the furnace's coke keeps its name")
	check(text("RouteBandNumber_iron_hot_blast_0", screen) == "1" and text("RouteBandNumber_iron_hot_blast_1", screen) == "2", "stages are numbered where there are several")
	check(text("SlotAmount", find("RouteSlot_slag", find("RouteBand_iron_hot_blast_1", screen))).ends_with(" t"), "a weight reads 「1.3 t」")
	check(load("res://scripts/routes_panel.gd")._weight(0.002) == "0.002 t" and load("res://scripts/routes_panel.gd")._weight(1.3) == "1.3 t", "a small weight keeps its digits")
	await press("RoutesGood_soda_ash", screen)
	screen = panel()
	check(find("RouteBand_soda_plant_ash_0_alt1", screen) != null and find("RouteBand_soda_plant_ash_0_alt2", screen) == null, "the plants' ash: a band each for the seaweed and the salt plant")
	check(text("SlotName", find("RouteSlot_halophyte", find("RouteBand_soda_plant_ash_0_alt1", screen))) == tr("routes.material.halophyte"), "the salt plant")
	check(text("RouteBandName_soda_leblanc_0", screen) == tr("routes.step.hcl_saltcake.name") + tr("routes.recipe.join") + tr("routes.step.black_ash.name"), "one works, one band")
	await shot("ph3f-soda.png")
	var search := find("RoutesSearch", screen) as LineEdit
	search.text = tr("great_work.item.soap")
	search.text_changed.emit(search.text)
	await frames()
	check(find("RoutesGood_soap", screen) != null and find("RoutesGood_salt", screen) == null, "the search")
	await close_panel()
	change_scene_to_file("res://scenes/great_works.tscn")
	await frames(30)
	var row := find("GreatWorkGood_preserved_food", find("GreatWork_" + SALT)) as Control
	if not check(row != null, "a good's row"):
		return
	var click := InputEventMouseButton.new()
	click.button_index = MOUSE_BUTTON_LEFT
	click.pressed = true
	row.gui_input.emit(click)
	await frames()
	screen = panel()
	check(screen != null and find("Route_preserve_salted", screen) != null, "the row opens its good")


func click_row(node: Node) -> void:
	var click := InputEventMouseButton.new()
	click.button_index = MOUSE_BUTTON_LEFT
	click.pressed = true
	node.gui_input.emit(click)
	await frames(10)


## PH3i: a row of a diagram opens that good's page, 「戻る」 comes back, the
## fuel page lists the fuels; a page without routes lists the ways to get it.
func the_pages_of_materials() -> void:
	change_scene_to_file("res://scenes/routes.tscn")
	await frames(30)
	await press("RoutesGood_quicklime")
	check(find("RoutesBack") == null, "the first page has no way back")
	await click_row(find("RouteSlot_limestone", find("RouteBand_lime_kiln_0")))
	var screen := panel()
	check(find("RoutesPageTitle", screen) != null and text("RoutesPageTitle", screen) == tr("great_work.resource.limestone"), "the limestone page: " + text("RoutesPageTitle", screen))
	check(find("RoutesSource_mine_0", screen) != null, "a way to dig it")
	check(text("RoutesBack", screen) == tr("routes.history") % tr("great_work.item.quicklime"), "the way back names the good: " + text("RoutesBack", screen))
	await shot("ph3i-limestone.png")
	await press("RoutesBack", screen)
	check(find("Route_lime_kiln", panel()) != null and find("RoutesBack") == null, "back on quicklime, no more way back")
	await click_row(find("RouteSlot_coal", find("RouteBand_lime_kiln_0")))
	check(find("RoutesFuel_coal") != null and find("RoutesFuel_charcoal") != null and find("RoutesFuel_wood") != null, "the fuel page lists the three fuels")
	await shot("ph3i-fuel.png")
	await press("RoutesFuel_coal")
	check(find("RoutesSource_mine_0", panel()) != null, "coal can be dug")
	check(tutorial_checks(panel()), "the history kept: the material page counts for the tutorial")
	# A good that has routes and is also a by-product shows both.
	await press("RoutesGood_salt")
	check(find("Route_salt_open_pan", panel()) != null, "salt: its routes")
	await shot("ph3i-routes.png")


## PH3i.1: every material in the list has a way to get it, and each kind of way
## reads as the design says; a material of a route not built yet is not listed
## and its row in a diagram is not pressable.
func no_page_is_empty() -> void:
	var screen := panel()
	var entries: Array = screen.data.get("goods", [])
	var materials := 0
	for entry: Dictionary in entries:
		if str(entry.group) != "material" or str(entry.item) == "fuel":
			continue
		materials += 1
		check(not (entry.sources as Array).is_empty(), "%s: a way in the data" % entry.item)
		check(screen.good_name(str(entry.item)) != str(entry.item), "%s has a name, not its code" % entry.item)
	check(materials >= 30, "the list has its materials: %d" % materials)
	for gone: String in ["sodium_metal", "seaweed", "halophyte", "madder_root", "catalyst", "copper_catalyst", "chlorine", "hydrogen_chloride"]:
		check(screen._entry(gone).is_empty(), "%s is not a page: its routes need a facility not built" % gone)
	check(not screen._entry("manganese_ore").is_empty(), "the manganese ore can be dug: it keeps its page")
	var kinds := {"brine": "pump", "caustic_soda": "auto", "hydrochloric_acid": "recover", "tuber": "order",
		"tallow": "feed", "ammonia_gas": "inside", "crude_oil": "well", "oil_shale": "rock"}
	for code: String in kinds:
		screen.show_good(code)
		await frames(2)
		var found := false
		for node: Node in screen.find_children("RoutesSource_*", "", true, false):
			found = found or String(node.name).begins_with("RoutesSource_%s_" % kinds[code])
		check(found, "%s: a %s row" % [code, kinds[code]])
	screen.show_good("brine")
	await frames(2)
	check(text("RoutesSourceText", screen).contains(tr("RUST_INDUSTRY_ROUTE_SALTWORKS")), "brine: the saltworks pumps it: " + text("RoutesSourceText", screen))
	await shot("ph3i1-brine.png")
	for code: String in ["caustic_soda", "hydrochloric_acid", "tuber", "crude_oil"]:
		screen.show_good(code)
		await shot("ph3i1-%s.png" % code.replace("_", "-"))


func tutorial_checks(screen: Node) -> bool:
	return screen.tutorial_check("routes_material_page")


## A step's chip opens its experiment screen.
func an_experiment_screen() -> void:
	await press("RouteStep_preserve_salted_preserve_salt", panel())
	await frames(40)
	check(current_scene.scene_file_path.ends_with("lab_bench.tscn"), "the lab bench")
	var chem := find("ChemPanel")
	check(chem != null and str(chem.active_tab) == "provisions", "on the provisions bench")
