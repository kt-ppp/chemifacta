extends SceneTree
var checks := 0
var failures := 0

func _initialize() -> void:
	call_deferred("run")

func check(ok: bool, message: String) -> void:
	checks += 1
	if not ok:
		failures += 1
		printerr("FAIL: M10G "+message)

func run() -> void:
	root.size = Vector2i(1280,720)
	var workspace = root.get_node("RegionWorkspace")
	var generated: Dictionary = workspace.ensure_data()
	check(generated.get("ok",false),"generate")
	var session: WorldSession = workspace.session
	var view: Dictionary = session.get_view()
	check(int(view.terrain.side)==161 and int(view.terrain.extent_m)==40000,"40 km / 250 m grid")
	for forbidden in ["truth","deposits","stock","ledger","samples"]:
		check(not view.has(forbidden),"no hidden field "+forbidden)
	check(view.knowledge.reports.is_empty(),"initial knowledge unknown")
	check(view.facilities.size()==1 and workspace.dto.facility_marker==Vector2(view.facilities[0].x_m,view.facilities[0].z_m),"facility position belongs to Rust")
	var same := WorldSession.new()
	check(JSON.stringify(same.generate_region(8141))==JSON.stringify(view),"seed repeatability")
	var before := session.save_json()
	check(not session.request_survey(-1,0).ok,"negative coordinate rejected")
	check(not session.advance_days(-1).ok,"negative day rejected")
	check(session.save_json()==before,"invalid commands atomic")
	var lake: Dictionary = view.lakes[0]
	var position_m := Vector2(lake.x_m,lake.z_m)
	check(workspace.survey(position_m).ok,"request sample")
	check(workspace.dto.knowledge.is_empty() and workspace.dto.pending_surveys.size()==1,"survey delayed")
	var pending_save: String = session.save_json()
	check(same.load_json(pending_save).ok,"restore pending sample")
	check(same.save_json()==pending_save,"pending round trip")
	check(workspace.advance(1).ok and workspace.dto.knowledge.is_empty(),"one day still pending")
	check(workspace.advance(1).ok and workspace.dto.knowledge.size()==1,"two days report")
	var report: Dictionary = workspace.dto.knowledge[0]
	check(report.radius_m==0,"single sample has no regional coverage")
	check(report.measurements[0].uncertainty>0,"uncertainty retained")
	check(workspace.dto.pending_surveys.is_empty(),"completed task removed from pending")
	check(workspace.save_world().ok,"write region save")
	var completed_save := session.save_json()
	check(not session.load_json("{bad").ok and session.save_json()==completed_save,"invalid restore atomic")
	workspace.advance(1)
	check(workspace.load_world().ok and int(workspace.dto.day)==2,"file restore date")
	check(session.save_json()==completed_save,"all saved state preserved")
	var screen: Control = load("res://scenes/region.tscn").instantiate()
	root.add_child(screen)
	await process_frame
	await process_frame
	check(screen.world.chunks.size()==64,"3D chunks constructed")
	check(screen.world.metrics.mesh_vertices>100000,"sub-grid normal mesh")
	check(screen.world.water.mesh!=null,"lake mesh")
	check(screen.world.camera.distance>40000,"regional view")
	var public_before := session.save_json()
	screen.focus_facility()
	check(screen.world.camera.distance<2000,"facility zoom")
	check(screen.world.facility_hit(screen.world.camera.unproject_position(screen.world.site_position+Vector3.UP*30)),"facility screen picking")
	var near_count := 0
	for chunk in screen.world.chunks:
		if chunk.lod==0: near_count += 1
	check(near_count>0,"near chunk finer LOD")
	for key in screen.MODES:
		screen.set_display(true)
		screen.set_mode(key)
		check(screen.map.mode==key and screen.mode_buttons[key].button_pressed,"mode "+key)
		check(not screen.legend.text.is_empty(),"legend "+key)
		screen.select_position(position_m)
		check(not screen.details.text.is_empty(),"location "+key)
	check(session.save_json()==public_before,"views and LOD do not mutate world")
	screen.set_display(false)
	screen.set_lightweight(true)
	check(screen.world.metrics.mesh_vertices<100000,"light mesh budget")
	check(screen.quality_button.button_pressed,"light quality indicator")
	screen.set_display(true)
	await process_frame
	await process_frame
	for button in screen.find_children("*","Button",true,false):
		if button.is_visible_in_tree():
			check(button.get_global_rect().end.x<=1280.1,"button fits: "+button.text)
	check(screen.map.size.y>=360,"map visible at minimum window")
	root.remove_child(screen)
	screen.free()
	var map_screen: Control = load("res://scenes/region_map.tscn").instantiate()
	root.add_child(map_screen)
	await process_frame
	check(map_screen.show_map and map_screen.world.chunks.is_empty(),"map loads without 3D mesh")
	check(workspace.dto.knowledge.size()==1,"knowledge survives scene navigation")
	# Isolate navigation with M8's existing fixture; M9 calculations have their own suite.
	var local_data = load("res://scripts/facility_data.gd").new()
	local_data.create_demo()
	local_data.apply_results(local_data.mock_results())
	root.get_node("FacilityWorkspace").data = local_data
	# Exercise the real facility navigation action.
	current_scene = map_screen
	map_screen.select_position(workspace.dto.facility_marker)
	check(map_screen.find_child("OpenSaltFacility",true,false).visible,"selected facility action")
	map_screen.set_display(false)
	map_screen.focus_facility()
	var click := InputEventMouseButton.new()
	click.button_index = MOUSE_BUTTON_LEFT
	click.pressed = false
	click.position = map_screen.world.camera.unproject_position(map_screen.world.site_position+Vector3.UP*30)
	map_screen._viewport_input(click)
	await process_frame
	await process_frame
	check(current_scene != null and current_scene.name=="Facility","salt facility navigation")
	if current_scene != null:
		var facility := current_scene
		current_scene = null
		root.remove_child(facility)
		facility.free()
	DirAccess.remove_absolute(ProjectSettings.globalize_path(workspace.SAVE_PATH))
	print("M10G PASS: %d checks" % checks)
	quit(1 if failures else 0)
