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
	var found := current_scene.find_child("ToolPanelLayer", false, false)
	return null if found == null else found.find_child("RoutesPanel", true, false)


func close_panel() -> void:
	if panel() != null:
		await press("CloseRoutesPanel", panel())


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
	for column in 4:
		var cell := "RouteCell_salt_open_pan_salt_evaporate_%d" % column
		check(text(cell, screen) == tr("routes.table.unknown"), "nothing known yet: " + cell + " " + text(cell, screen))
	check(find("RouteRecord_salt_open_pan_salt_evaporate", screen) == null, "no record yet")
	check(text("RouteSource_salt_open_pan", screen).begins_with(tr("routes.screen.source").get_slice("%s", 0)), "a source")
	check(find("RouteSource_salt_purified", screen) == null, "no unconfirmed source")
	check(text("RouteReactions_salt_open_pan", screen) == tr("routes.screen.reactions"), "the heading of the reactions")
	check(text("RoutesNote", screen) == tr("routes.screen.note"), "the note")
	await shot("ph3-routes.png")
	await press("RouteSelect_salt_open_pan", screen)
	await frames()
	screen = panel()
	var chosen := find("RouteSelect_salt_open_pan", screen) as Button
	check(chosen.disabled and chosen.text == tr("routes.screen.selected"), "chosen")
	check(not (find("RouteSelect_salt_solar_pond", screen) as Button).disabled, "the others stay")
	await close_panel()
	var step := card_step()
	check(step.get("default_route") == null and find("GreatWorkRouteNote") == null, "a chosen route has no note")
	check(str(step.get("code", "")) == "experiment" and str(step.route_step.key) == "salt_evaporate", "try it on the bench: " + str(step))
	check(text("GreatWorkNext").contains(tr("sandbox_bar.navigation.text_5")), "names the screen: " + text("GreatWorkNext"))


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
	var link := find("RouteRecord_salt_open_pan_salt_evaporate", screen) as Button
	check(link != null and link.text == tr("routes.table.record") % id, "the record is linked")
	# The table of the second picture: the record's row and the sources.
	(find("RoutesScroll", screen) as ScrollContainer).ensure_control_visible(find("RouteSelect_salt_open_pan", screen))
	await shot("ph3-tried.png")
	link.pressed.emit()
	await frames(30)
	check(current_scene.scene_file_path.ends_with("research_notebook.tscn") and int(current_scene.selected_record) == id, "the record opens")


## The notebook's button and a good's row on 「大事業」.
func the_other_ways_in() -> void:
	await press("OpenRoutes")
	var screen := panel()
	if not check(screen != null, "the routes screen opens from the notebook"):
		return
	await press("RoutesGood_sulfuric_acid", screen)
	screen = panel()
	check(find("Route_sulfuric_contact", screen) != null, "a route of a good no great work asks for")
	check(find("RouteNoFacility_sulfuric_contact", screen) != null, "it has no facility")
	check(find("RouteSelect_sulfuric_contact", screen) == null, "and is not chosen")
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


## A step's chip opens its experiment screen.
func an_experiment_screen() -> void:
	await press("RouteStep_preserve_salted_preserve_salt", panel())
	await frames(40)
	check(current_scene.scene_file_path.ends_with("lab_bench.tscn"), "the lab bench")
	var chem := find("ChemPanel")
	check(chem != null and str(chem.active_tab) == "provisions", "on the provisions bench")
