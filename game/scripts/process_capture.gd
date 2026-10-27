extends SceneTree
var view: Control
var output := ""
var failed := false

func _initialize() -> void:
	call_deferred("run")

func capture(name: String) -> void:
	for frame in range(12):
		await process_frame
	await RenderingServer.frame_post_draw
	var path := output.path_join("m9-"+name+".png")
	if root.get_texture().get_image().save_png(path) != OK:
		printerr("FAIL: screenshot " + path)
		failed = true
	else:
		print("Screenshot: " + path)

func run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.is_empty() or DisplayServer.get_name() == "headless":
		printerr("FAIL: display and output directory required")
		quit(1)
		return
	output = args[0]
	root.size = Vector2i(1600,1000)
	view = load("res://scenes/facility.tscn").instantiate()
	root.add_child(view)
	await process_frame
	var deadline := Time.get_ticks_msec() + 60000
	while view.runner != null and Time.get_ticks_msec() < deadline:
		await create_timer(0.05).timeout
	if view.data.process_report.is_empty():
		printerr("FAIL: process calculation " + view.status.text)
		quit(1)
		return
	view.world.camera.focus = Vector3(40,0,0)
	view.world.camera.distance = 190
	view.world.camera.update_pose()
	view.select_unit("u11")
	view.set_overlay("flow")
	await capture("flow")
	view.select_unit("u6")
	await capture("conditions")
	view.right_rows.get_parent().scroll_vertical = 190
	await capture("fuel")
	view.select_unit("u9")
	await capture("wash")
	view.show_balances()
	await capture("balances")
	print("M9 CAPTURE PASS" if not failed else "FAIL: M9 capture")
	quit(1 if failed else 0)
