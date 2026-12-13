extends SceneTree
## Native sandbox captures; fixture operations are never shown as a recipe.
const Fixture = preload("res://tests/challenge_fixture.gd")
var output := ""
var view: Control
var sandbox: Node
var failed := false
var checks := 0


func _initialize() -> void:
	call_deferred("run")


func check(condition: bool, message: String) -> bool:
	checks += 1
	if not condition:
		printerr("FAIL: " + message)
		failed = true
	return condition


func frames() -> void:
	for _frame in range(8):
		await process_frame


func show_screen(scene: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "open " + scene)
	await frames()
	view = current_scene
	check_bar()
	check_bounds(view)


func check_bar() -> void:
	var bar := view.get_node_or_null("SandboxBar") as Control
	if not check(bar != null, "common bar exists"):
		return
	check(bar.size.y == 36 and bar.position == Vector2.ZERO, "bar is 36px high at top")
	check(bar.navigation_buttons.size() == 10, "all ten destinations are present")
	for node_name in ["SandboxDay", "SandboxFunds", "SandboxTodayBalance"]:
		check(bar.find_child(node_name, true, false) != null, "bar field " + node_name)


func check_bounds(node: Node) -> void:
	if node is Control and node.is_visible_in_tree():
		var in_scroll := false
		var ancestor := node.get_parent()
		while ancestor != null:
			if ancestor is ScrollContainer:
				in_scroll = true
			ancestor = ancestor.get_parent()
		if not in_scroll:
			var rect: Rect2 = node.get_global_rect()
			check(rect.position.x >= -1 and rect.position.y >= -1 and rect.end.x <= 1281 and rect.end.y <= 721, "1280x720 bounds " + str(node.get_path()))
	for child in node.get_children():
		check_bounds(child)


func capture(name: String) -> void:
	await frames()
	await RenderingServer.frame_post_draw
	var path := output.path_join("s-" + name + ".png")
	check(root.get_texture().get_image().save_png(path) == OK, "save " + path)
	print("Screenshot: " + path)


func run() -> void:
	var arguments := OS.get_cmdline_user_args()
	if arguments.is_empty() or DisplayServer.get_name() == "headless":
		printerr("FAIL: capture requires a graphical display and output path")
		quit(1)
		return
	output = arguments[0]
	sandbox = root.get_node("SandboxWorkspace")
	root.size = Vector2i(1280, 720)
	Input.warp_mouse(Vector2(1270, 710))
	if not check(ClassDB.class_exists("EconomySession"), "native EconomySession loaded"):
		quit(1)
		return
	await show_screen("title")
	check(view.find_child("StartChallenge", true, false) != null, "new sandbox action")
	await capture("title")
	view.show_name()
	view.start_new()
	await frames()
	view = current_scene
	check(view.scene_file_path == "res://scenes/region.tscn", "new game goes directly to region")
	check_bar()
	check_bounds(view)
	var reference: RefCounted = ClassDB.instantiate("EconomySession")
	reference.start(123)
	check(sandbox.state().funds == reference.get_state().funds and sandbox.state().day == 1, "native configured starting funds and date")
	await capture("bar")
	await show_screen("orders")
	check(view.state.id == "salt" and view.state.state == "offered", "initial salt order offered")
	await capture("orders-offered")
	check(view.accept_selected().get("ok", false), "accept salt order")
	await frames()
	check(view.state.state == "accepted" and view.state.remaining_days == 60, "accepted salt deadline")
	await capture("orders-accepted")
	if not check(_prepare_submission().get("ok", false), "prepare physical submission"):
		quit(1)
		return
	_select_submission()
	var submitted: Dictionary = view.submit_selected()
	check(submitted.get("ok", false), "native order submission")
	await frames()
	check(view.state.state == "delivered", "order delivered")
	check(view.find_child("InspectionReport1", true, false) != null, "M6 inspection report displayed")
	check_bounds(view)
	await capture("inspection")
	await show_screen("ledger")
	check(view.state.ledger.size() > 0, "native account entries displayed")
	check(view.state.month_income == sandbox.state().orders[0].reward, "native reward credited")
	await capture("ledger")
	# Every navigation destination and the supplementary formula lab is rendered.
	for scene in ["region_map", "location_study", "facility", "lab_bench", "research_notebook", "formula_lab"]:
		await show_screen(scene)
	print("S3 CAPTURE %s / %d checks" % ["PASS" if not failed else "FAIL", checks])
	quit(1 if failed else 0)


func _select_submission() -> void:
	for index in range(view._vessel.item_count):
		if view._vessel.get_item_metadata(index) == "test-c":
			view._vessel.select(index)
			return
	check(false, "pooled submission is a delivery source")


func _prepare_submission() -> Dictionary:
	# Work in validated 1 kg batches and pool physical product in test-c.
	# Use only finite, recorded public operations, including actual reagent costs.
	for operation: Dictionary in Fixture.sandbox_operations():
		var response: Dictionary = sandbox.perform_lab(operation)
		if not response.get("ok", false):
			printerr("FAIL: submission preparation " + str(operation.keys()) + " " + str(response))
			return response
	return {"ok": true}
