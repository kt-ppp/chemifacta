extends SceneTree
var view: Control
var output := ""
var suffix := ""
var timings: Array = []
var failed := false

func _initialize() -> void:
	call_deferred("run")

func _rss_kib() -> int:
	if OS.get_name() != "Linux": return -1
	var contents: Array = []
	if OS.execute("cat",PackedStringArray(["/proc/%d/status" % OS.get_process_id()]),contents)!=0: return -1
	for line in str(contents[0]).split("\n"):
		if line.begins_with("VmRSS:"):
			return int(line.trim_prefix("VmRSS:").strip_edges().get_slice(" ",0))
	return -1

func capture(name: String) -> void:
	for i in range(8): await process_frame
	await RenderingServer.frame_post_draw
	var path := output.path_join("m101-"+name+suffix+".png")
	if root.get_texture().get_image().save_png(path)!=OK:
		failed = true
		printerr("FAIL: screenshot "+path)
	var samples: Array[float] = []
	var previous := Time.get_ticks_usec()
	for i in range(24):
		await process_frame
		var now := Time.get_ticks_usec()
		samples.append((now-previous)/1000.0)
		previous = now
	samples.sort()
	var total := 0.0
	for sample in samples: total += sample
	var item := {"view":name,"mean_frame_ms":snappedf(total/24,0.01),"median_frame_ms":snappedf(samples[12],0.01),"p95_frame_ms":snappedf(samples[22],0.01),"rss_kib":_rss_kib(),"tracked_static_bytes":OS.get_static_memory_usage(),"draw_calls":0 if view.show_map else view.viewport.get_render_info(Viewport.RENDER_INFO_TYPE_VISIBLE,Viewport.RENDER_INFO_DRAW_CALLS_IN_FRAME),"mesh":view.world.metrics.duplicate(true)}
	timings.append(item)
	print("M101 FRAME "+JSON.stringify(item))

func run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.is_empty() or DisplayServer.get_name()=="headless":
		printerr("FAIL: graphical display/output required")
		quit(1)
		return
	output = args[0]
	suffix = "-light" if args.size()>1 and args[1]=="light" else ""
	root.size = Vector2i(1280,720)
	Input.warp_mouse(Vector2(1270,710))
	view = load("res://scenes/region.tscn").instantiate()
	view.lightweight = not suffix.is_empty()
	root.add_child(view)
	await process_frame
	view.overview()
	await capture("overview")
	view.focus_facility()
	await capture("salt-close")
	view.world.camera.focus = Vector3(20000,0,19500)
	view.world.camera.distance = 13000
	view.world.camera.pitch = deg_to_rad(25)
	view.world.camera.yaw = 0.15
	view.world.camera.update_pose()
	await capture("landscape")
	view.world.camera.focus = Vector3(10500,0,17500)
	view.world.camera.distance = 9000
	view.world.camera.pitch = deg_to_rad(25)
	view.world.camera.yaw = 1.5
	view.world.camera.update_pose()
	await capture("relief-close")
	view.set_display(true)
	var workspace = root.get_node("RegionWorkspace")
	var lake: Dictionary = workspace.dto.lakes[0]
	view.select_position(Vector2(lake.x_m,lake.z_m))
	view.survey()
	view.advance(2)
	for key in ["terrain","water","geology"]:
		view.set_mode(key)
		if key == "cities":
			var city: Dictionary = workspace.dto.cities[0]
			view.select_position(Vector2(city.x_m,city.z_m))
		elif key == "geology":
			view.select_position(Vector2(30000,20000))
		else:
			view.select_position(Vector2(lake.x_m,lake.z_m))
		await capture("map-"+key)
	var report := {"renderer":RenderingServer.get_current_rendering_method(),"adapter":RenderingServer.get_video_adapter_name(),"cpu":OS.get_processor_name(),"window_px":[root.size.x,root.size.y],"samples_per_view":24,"note":"Wall intervals after 8 warmup frames; software rasterizer/present/OS included. RSS is whole process, tracked_static_bytes Godot allocator, mesh_cpu_bytes vertex/index lower bound. Web not measured.","views":timings}
	var file := FileAccess.open(output.path_join("m101-performance"+suffix+".json"),FileAccess.WRITE)
	if file==null:
		failed = true
	else:
		file.store_string(JSON.stringify(report,"\t"))
	print("M101 CAPTURE PASS" if not failed else "FAIL: M101 capture")
	quit(1 if failed else 0)
