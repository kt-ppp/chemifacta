extends SceneTree
## PH3i.1: screenshots of the routes screen (docs/process/PH3i.md) at 1280x720.
## Usage: --script res://tests/ph3i1_shots_probe.gd -- <output dir>

var output := ""
var tutorial: Node
var sandbox: Node
var region: Node
var research: Node
var failed := false


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	output = args[0] if not args.is_empty() else ""
	create_timer(600.0).timeout.connect(func():
		printerr("FAIL: PH3I1 probe timed out")
		quit(1))
	call_deferred("_run")


func frames(count: int = 16) -> void:
	for _i in count:
		await process_frame


func find(node_name: String, from: Node = null) -> Node:
	return (from if from != null else current_scene).find_child(node_name, true, false)


func shot(file_name: String) -> void:
	if output.is_empty() or DisplayServer.get_name() == "headless":
		return
	await frames(8)
	await RenderingServer.frame_post_draw
	root.get_texture().get_image().save_png(output.path_join(file_name))
	print("PH3I shot: ", output.path_join(file_name))


func press(node_name: String, from: Node = null) -> void:
	var button := find(node_name, from) as BaseButton
	if button == null:
		printerr("FAIL: no button ", node_name)
		failed = true
		return
	button.pressed.emit()
	await frames(12)


func click_row(node: Node) -> void:
	var click := InputEventMouseButton.new()
	click.button_index = MOUSE_BUTTON_LEFT
	click.pressed = true
	node.gui_input.emit(click)
	await frames(12)


func scene(name: String) -> void:
	change_scene_to_file("res://scenes/%s.tscn" % name)
	await frames(30)


func run_the_tutorial() -> void:
	tutorial.done.erase("great_works")
	await scene("great_works")
	tutorial.start("great_works", true)
	await frames(20)
	await press("TutorialNext", tutorial.overlay.bubble)
	await press("TutorialNext", tutorial.overlay.bubble)
	await press("GreatWorkPick", find("GreatWork_p1_salt_store"))
	await frames(40)
	await press("TutorialNext", tutorial.overlay.bubble)
	await shot("tut-material.png")
	var slot := find("RouteSlot_brine", find("RouteBand_salt_open_pan_0")) as Control
	await click_row(slot)
	await shot("brine.png")


func good(code: String, file_name: String) -> void:
	var button := find("RoutesGood_" + code)
	if button == null:
		printerr("FAIL: no page ", code)
		failed = true
		return
	(button as BaseButton).pressed.emit()
	await frames(12)
	await shot(file_name)


func _run() -> void:
	await frames()
	tutorial = root.get_node("Tutorial")
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	research = root.get_node("NotebookWorkspace")
	tutorial.running = true
	for id: String in ["first_camera", "first_lab", "first_experiment", "first_records", "first_split",
			"first_survey", "first_build", "first_warehouse", "first_ledger", "first_orders", "first_planet"]:
		tutorial.done[id] = true
	sandbox.background_compute = false
	sandbox.start_new(123)
	await scene("routes")
	await good("caustic_soda", "caustic-soda.png")
	await good("hydrochloric_acid", "hydrochloric-acid.png")
	await good("tuber", "tuber.png")
	await good("crude_oil", "crude-oil.png")
	await good("brine", "brine-list.png")
	await run_the_tutorial()
	if failed:
		quit(1)
		return
	print("PH3I1 PASS")
	quit()
