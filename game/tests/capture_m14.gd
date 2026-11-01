extends SceneTree
## Capture uses the same real transactions as the headless integration test.
const Fixture = preload("res://tests/m14_fixture.gd")
var output := ""
var failed := false
var checks := 0
var sandbox: Node
var region: Node

func _initialize() -> void:
	call_deferred("run")

func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failed = true
		printerr("FAIL: M14 capture " + message)
	return value

func frames() -> void:
	for index in range(8): await process_frame

func screen(scene: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "open " + scene)
	await frames()
	var bar := current_scene.get_node_or_null("SandboxBar") as Control
	check(bar != null and bar.size.y == 36, "shared status bar " + scene)

func capture(suffix: String) -> void:
	await frames()
	await RenderingServer.frame_post_draw
	check_bounds(current_scene)
	var path := output.path_join("m14-" + suffix + ".png")
	check(root.get_texture().get_image().save_png(path) == OK, "save " + suffix)
	print("Screenshot: " + path)

func check_bounds(node: Node) -> void:
	if node is Control and node.is_visible_in_tree():
		var in_scroll := false
		var ancestor := node.get_parent()
		while ancestor != null:
			if ancestor is ScrollContainer: in_scroll = true
			ancestor = ancestor.get_parent()
		if not in_scroll:
			var rect: Rect2 = node.get_global_rect()
			check(rect.position.x >= -1 and rect.position.y >= -1 and rect.end.x <= 1281 and rect.end.y <= 721, "1280x720 bounds " + str(node.get_path()))
	for child in node.get_children(): check_bounds(child)

func reveal_inventory(warehouse: bool) -> void:
	var inventory: VBoxContainer = current_scene.inventory
	var scroll := inventory.get_parent()
	while scroll != null and not scroll is ScrollContainer: scroll = scroll.get_parent()
	if scroll != null:
		if warehouse: scroll.ensure_control_visible(inventory.warehouse_rows)
		else: scroll.scroll_vertical = roundi(inventory.position.y)
	await frames()

func run() -> void:
	var arguments := OS.get_cmdline_user_args()
	if arguments.is_empty() or DisplayServer.get_name() == "headless":
		printerr("FAIL: capture requires graphical display and output path")
		quit(1)
		return
	output = arguments[0]
	root.size = Vector2i(1280, 720)
	root.gui_embed_subwindows = true
	Input.warp_mouse(Vector2(1270, 710))
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	check(sandbox.start_new().ok, "free start")
	var salt := Fixture.finish_salt_order(sandbox)
	if not check(salt.get("ok", false) and salt.get("report", {}).get("passed", false), "order1 salt delivery"): quit(1); return
	await screen("ledger")
	if not check(current_scene.request_loan("long").get("ok", false), "long factory loan quote"): quit(1); return
	await capture("loan-confirmation")
	current_scene.find_child("LoanBorrowConfirmation", true, false).confirmed.emit()
	await frames()
	check(sandbox.state().loans.size() == 1, "long factory loan recorded")
	var study := Fixture.comparison(region)
	if not check(study.get("ok", false), "actual region comparison"): quit(1); return
	var id := Fixture.shore_candidate(study)
	if not check(Fixture.survey_sources(sandbox, region, study).ok, "survey real resources"): quit(1); return
	await screen("location_study")
	current_scene.route.select(2)
	current_scene.refresh()
	current_scene.select_candidate(id)
	if not check(current_scene.request_construction().get("ok", false), "construction quote"): quit(1); return
	var picker := current_scene.find_child("FactoryCapacity", true, false) as OptionButton
	check(picker != null and picker.item_count == 4, "four design capacities")
	picker.select(1)
	picker.item_selected.emit(1)
	await capture("construction-confirmation")
	current_scene.find_child("FactoryConstructionConfirmation", true, false).confirmed.emit()
	await frames()
	check(sandbox.accept_order("soda_ash").ok, "accept order2")
	# Keep another screen visible while all regional simulation continues.
	await screen("ledger")
	var soda_order := Fixture.order(sandbox.state(), "soda_ash")
	var required_mass := float(soda_order.minimum_mass_kg) * 1.01
	var days := 0
	while Fixture.warehouse_mass(sandbox) < required_mass and days < int(soda_order.deadline_days):
		if not check(sandbox.advance_days(1).ok, "daily regional production"): quit(1); return
		days += 1
	if not check(Fixture.warehouse_mass(sandbox) >= required_mass, "warehouse required order quantity"): quit(1); return
	await screen("region")
	var factory: Dictionary = sandbox.regional_state().factories[0]
	current_scene.world.camera.focus = Vector3(float(factory.x_m), 0, float(factory.z_m))
	current_scene.world.camera.distance = 950
	current_scene.world.camera.update_pose()
	current_scene.world.update_lod()
	await reveal_inventory(false)
	await capture("regional-factory")
	await reveal_inventory(true)
	await capture("warehouse")
	current_scene.set_display(true)
	current_scene.set_mode("environment")
	for mode in ["water", "air", "land"]:
		current_scene.set_environment_mode(mode)
		var points: Array = current_scene.map.environment_data.get("points", [])
		if not points.is_empty():
			var selected: Dictionary = points[0]
			var highest := -INF
			for point: Dictionary in points:
				var value: Variant = point.get({"water":"chloride_mg_l", "air":"hcl_ug_m3", "land":"mass_kg"}[mode])
				if value != null and float(value) > highest:
					highest = float(value)
					selected = point
			current_scene.select_position(Vector2(float(selected.x_m), float(selected.z_m)))
		var scroll: Node = current_scene.details.get_parent()
		while scroll != null and not scroll is ScrollContainer: scroll = scroll.get_parent()
		if scroll != null: scroll.scroll_vertical = 0
		await capture("environment-" + mode)
	await screen("orders")
	current_scene.select_order("soda_ash")
	var funds := int(sandbox.state().funds)
	var delivered: Dictionary = current_scene.submit_vessel("warehouse")
	check(delivered.get("ok", false) and delivered.get("report", {}).get("passed", false), "order2 inspection passes")
	check(int(sandbox.state().funds) == funds + int(soda_order.reward), "configured order2 reward")
	await capture("delivery-result")
	var original: RefCounted = sandbox.session
	var independent := Fixture.arrears_session()
	if check(independent != null, "independent arrears economy"):
		await screen("ledger")
		sandbox.session = independent
		sandbox.changed.emit()
		await capture("loan-arrears")
		sandbox.session = original
		sandbox.changed.emit()
	print("M14 CAPTURE PASS / %d checks" % checks if not failed else "FAIL: M14 capture")
	quit(1 if failed else 0)
