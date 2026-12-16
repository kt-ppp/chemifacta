extends SceneTree
## PH3h: screenshots of the routes screen (docs/process/PH3h.md). Needs a
## window. Arguments after `--`: output directory, a prefix, and `wide` to
## switch off the content scaling (a 1920×1080 layout).
const Fixture = preload("res://tests/notebook_fixture.gd")

var output := ""
var prefix := ""
var sandbox: Node
var research: Node
var failed := false


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	output = args[0]
	prefix = args[1]
	if args.size() > 2 and args[2] == "wide":
		root.content_scale_mode = Window.CONTENT_SCALE_MODE_DISABLED
	run.call_deferred()


func frames(count: int = 16) -> void:
	for _i in count:
		await process_frame


func find(node_name: String, from: Node = null) -> Node:
	return (from if from != null else current_scene).find_child(node_name, true, false)


func panel() -> Node:
	var found := current_scene.find_child("ToolPanelLayer", false, false)
	return null if found == null else found.find_child("RoutesPanel", true, false)


func press(node_name: String, from: Node = null) -> void:
	var button := find(node_name, from) as BaseButton
	if button == null:
		printerr("FAIL: no button ", node_name)
		failed = true
		return
	button.pressed.emit()
	await frames()


func shot(file_name: String) -> void:
	await frames(8)
	await RenderingServer.frame_post_draw
	root.get_texture().get_image().save_png(output.path_join(prefix + "-" + file_name + ".png"))
	print("capture: ", prefix + "-" + file_name)


## One picture of each route of the good shown.
func each_route(tag: String) -> void:
	var screen := panel()
	var scroll := find("RoutesScroll", screen) as ScrollContainer
	scroll.scroll_vertical = 0
	var index := 0
	for node: Node in find("RoutesCards", screen).get_children():
		if not node.name.begins_with("RouteRow_"):
			continue
		scroll.scroll_vertical = int((node as Control).position.y) - 4
		await shot("%s-%d-%s" % [tag, index, str(node.name).trim_prefix("RouteRow_")])
		index += 1


func run() -> void:
	await frames()
	sandbox = root.get_node("SandboxWorkspace")
	research = root.get_node("NotebookWorkspace")
	sandbox.background_compute = false
	sandbox.start_new(123)
	change_scene_to_file("res://scenes/research_notebook.tscn")
	await frames(30)
	await press("OpenRoutes")
	for good in ["soda_ash", "pig_iron", "salt", "sulfuric_acid", "preserved_food", "aluminium"]:
		await press("RoutesGood_" + good, panel())
		await each_route(good)
	await press("RoutesGood_salt", panel())
	await press("RouteSelect_salt_open_pan", panel())
	await frames()
	await each_route("salt-chosen")
	# Keyboard focus on the first stage's progress, the mouse over the second
	# route's, and the second stream of the first diagram lit.
	var screen := panel()
	var scroll := find("RoutesScroll", screen) as ScrollContainer
	scroll.scroll_vertical = 0
	await frames(4)
	var first := find("RouteStep_salt_open_pan_salt_evaporate", screen) as Control
	first.grab_focus()
	var diagram := find("RouteBand_salt_open_pan_0", screen)
	diagram.call("_set_hover", 1)
	var second := find("RouteStep_salt_solar_pond_salt_evaporate", screen)
	if second == null:
		second = find("RouteStep_salt_purified_salt_evaporate", screen)
	if second != null:
		scroll.ensure_control_visible(second)
		await frames(4)
		root.warp_mouse((second as Control).global_position + Vector2(60.0, 10.0))
	await frames(8)
	await shot("focus-hover")
	quit(1 if failed else 0)
