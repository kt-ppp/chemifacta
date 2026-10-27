extends SceneTree
var view: Control
var output: String
var failed := false
var suffix := ""

func _initialize() -> void:
	call_deferred("run")

func capture(name: String) -> void:
	for frame in range(8):
		await process_frame
	await RenderingServer.frame_post_draw
	var path := output.path_join("m8-"+name+suffix+".png")
	if root.get_texture().get_image().save_png(path) != OK:
		printerr("FAIL: screenshot "+path)
		failed = true
	else:
		print("Screenshot: "+path)

func run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.is_empty() or DisplayServer.get_name() == "headless":
		printerr("FAIL: graphical display and output directory required")
		quit(1)
		return
	output = args[0]
	suffix = "-forward" if args.size()>1 and args[1] == "forward" else ""
	root.size = Vector2i(1280,720)
	Input.warp_mouse(Vector2(1270,710))
	view = load("res://scenes/facility.tscn").instantiate()
	root.add_child(view)
	view.set_overlay("normal")
	await capture("normal")
	view.set_camera_view(true)
	await capture("top")
	view.set_camera_view(false)
	view.set_overlay("flow")
	await capture("flow")
	view.set_overlay("temperature")
	await capture("temperature")
	view.set_overlay("normal")
	view.select_unit(str(view.data.layout.units[2].id))
	await capture("selected")
	view.set_overlay("energy")
	await capture("energy")
	print("M8 CAPTURE PASS" if not failed else "FAIL: M8 capture")
	quit(1 if failed else 0)
