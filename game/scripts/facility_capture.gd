extends SceneTree
var view: Control
var output: String
var failed := false
var suffix := ""
var timings: Array = []

func _initialize() -> void:
	call_deferred("run")

func capture(name: String) -> void:
	for frame in range(8):
		await process_frame
	await RenderingServer.frame_post_draw
	var path := output.path_join("m81-"+name+suffix+".png")
	if root.get_texture().get_image().save_png(path) != OK:
		printerr("FAIL: screenshot "+path)
		failed = true
	else:
		print("Screenshot: "+path)
	var samples: Array[float] = []
	var previous := Time.get_ticks_usec()
	for frame in range(24):
		await process_frame
		var now := Time.get_ticks_usec()
		samples.append((now - previous) / 1000.0)
		previous = now
	samples.sort()
	var total := 0.0
	for value in samples:
		total += value
	var result := {"view":name,"mean_frame_ms":snappedf(total/samples.size(),0.01),"median_frame_ms":snappedf(samples[samples.size()/2],0.01),"p95_frame_ms":snappedf(samples[22],0.01),"viewport_px":[view.viewport.size.x,view.viewport.size.y],"draw_calls":view.viewport.get_render_info(Viewport.RENDER_INFO_TYPE_VISIBLE,Viewport.RENDER_INFO_DRAW_CALLS_IN_FRAME),"objects":view.viewport.get_render_info(Viewport.RENDER_INFO_TYPE_VISIBLE,Viewport.RENDER_INFO_OBJECTS_IN_FRAME)}
	timings.append(result)
	print("M81 FRAME "+JSON.stringify(result))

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
	# M9's real process result supplies the colors; never fabricate streams.
	if view.has_method("calculate_process"):
		await process_frame
		var deadline := Time.get_ticks_msec() + 90000
		while view.runner != null and Time.get_ticks_msec() < deadline:
			await create_timer(0.05).timeout
		if view.data.process_report.is_empty():
			printerr("FAIL: process results unavailable for capture: "+view.status.text)
			quit(1)
			return
	view.set_overlay("normal")
	await capture("normal")
	view.world.camera.focus = Vector3(42,0,-14)
	view.world.camera.distance = 110
	view.world.camera.update_pose()
	await capture("close")
	view.world.camera.focus = Vector3(38,0,0)
	view.world.camera.distance = 175
	view.world.camera.update_pose()
	view.set_camera_view(true)
	await capture("top")
	view.set_camera_view(false)
	view.set_overlay("flow")
	var panel_toggle: Button = view.find_child("ToggleFacilityPanel",true,false)
	panel_toggle.button_pressed = true
	panel_toggle.pressed.emit()
	await capture("flow")
	view.set_overlay("temperature")
	await capture("temperature")
	view.set_overlay("normal")
	view.select_unit(str(view.data.layout.units[2].id))
	await capture("selected")
	view.set_overlay("energy")
	await capture("energy")
	view.set_overlay("normal")
	view.world.set_evening(true)
	await capture("evening")
	view.select_unit("")
	panel_toggle.button_pressed = false
	panel_toggle.pressed.emit()
	view.world.set_evening(false)
	view.world.camera.pitch = deg_to_rad(25)
	view.world.camera.distance = 290
	view.world.camera.update_pose()
	await capture("landscape")
	var report := {"renderer":RenderingServer.get_current_rendering_method(),"adapter":RenderingServer.get_video_adapter_name(),"cpu":OS.get_processor_name(),"window_px":[root.size.x,root.size.y],"samples_per_view":24,"note":"Wall frame intervals after 8 warmup frames; includes software renderer, present and OS scheduling; not hardware GPU timings or Web measurements.","views":timings}
	var file := FileAccess.open(output.path_join("m81-frame-times"+suffix+".json"),FileAccess.WRITE)
	file.store_string(JSON.stringify(report,"\t"))
	print("M81 CAPTURE PASS" if not failed else "FAIL: M81 capture")
	quit(1 if failed else 0)
