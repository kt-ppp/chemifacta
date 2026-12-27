extends SceneTree
const T = preload("res://tests/text_check.gd")
var failures := 0
var checks := 0
var view: Control

func _initialize() -> void:
	call_deferred("run")

func check(ok: bool, context: String) -> void:
	checks += 1
	if not ok:
		failures += 1
		printerr("FAIL: "+context)

func run() -> void:
	root.size = Vector2i(1280,720)
	# M8 editor regression deliberately uses the legacy mock fixture.
	var legacy = load("res://scripts/facility_data.gd").new()
	legacy.create_demo()
	legacy.apply_results(legacy.mock_results())
	root.get_node("FacilityWorkspace").data = legacy
	view = load("res://scenes/facility.tscn").instantiate()
	root.add_child(view)
	await process_frame
	await process_frame
	check(view.data.layout.units.size()==8,"demo units")
	for mode in ["normal","flow","temperature","energy"]:
		view.set_overlay(mode)
		check(view.data.overlay==mode,"overlay "+mode)
		check(view.overlay_buttons[mode].button_pressed,"overlay button "+mode)
		var models := 0
		for part in view.world.content.get_children():
			if part is MeshInstance3D and part.material_override in [view.world._model_material,view.world._muted_material]:
				models += 1
				check(part.material_override.vertex_color_use_as_albedo == (mode == "normal"), "model color "+mode)
		check(models == 1 and view.world.tags.size() == 8,"batched units and labels "+mode)
	check(view.surface.size.x>=620 and view.surface.size.y>=320,"3D viewport minimum")
	for child in view.find_children("*","Button",true,false):
		check(child.get_global_rect().end.x<=1280.1,"button inside 1280: "+child.text)
	check(view.metrics.get_global_rect().end.y<=720,"metrics visible")
	view.set_camera_view(true)
	check(view.world.camera.pitch>deg_to_rad(85),"near top camera")
	view.set_camera_view(false)
	check(is_equal_approx(view.world.camera.pitch,deg_to_rad(36)),"oblique camera")
	view.world.camera.focus = Vector3(9000,0,-9000)
	view.world.camera.distance = 9000
	view.world.camera.update_pose()
	check(view.world.camera.focus.x==170 and view.world.camera.focus.z == -150,"camera bounds")
	check(view.world.camera.distance==430,"zoom bounds")
	var first: String = view.data.layout.units[0].id
	var second: String = view.data.layout.units[1].id
	view.select_unit(first)
	view.rotate_selected()
	check(view.data.get_unit(first).rotation == 90,"rotate UI")
	check(view.world.port_position(view.data.get_unit(first),"out").is_equal_approx(Vector3(-30,2,-28)), "rotated outlet")
	view.port_clicked(first,"out")
	view.select_unit(second)
	view.port_clicked(second,"in")
	check(not view.status.text.is_empty(),"connection feedback")
	var before: String = view.data.export_json()
	var malformed := {"source":"simulation","units":{first:{"temperature_k":-1}}}
	check(not view.apply_results(malformed).get("ok",false),"view rejects invalid results")
	check(view.data.export_json()==before,"results do not change layout")
	var node = view.world.camera
	node.focus = Vector3(38,0,0)
	node.distance = 245
	node.update_pose()
	var at := Vector3(view.data.get_unit(second).x,5,view.data.get_unit(second).z)
	var screen: Vector2 = node.unproject_position(at)
	check(view.world.pick_unit(screen,view.data)==second,"projected picking")
	view.select_unit(second)
	view.delete_selected()
	check(view.data.get_unit(second).is_empty(),"delete UI")
	for pipe in view.data.layout.pipes:
		check(pipe.from_unit != second and pipe.to_unit != second,"delete cleans pipes")
	# Exercise editor input against a real projected empty grid cell.
	var unit_count: int = view.data.layout.units.size()
	view.type_select.select(5)
	view.find_child("PlaceUnit",true,false).pressed.emit()
	view.rotate_selected()
	var click := InputEventMouseButton.new()
	click.button_index = MOUSE_BUTTON_LEFT
	click.position = view.surface.global_position + view.world.camera.unproject_position(Vector3(-20,0,-70))
	click.global_position = click.position
	click.pressed = true
	Input.parse_input_event(click)
	await process_frame
	click = click.duplicate()
	click.pressed = false
	Input.parse_input_event(click)
	await process_frame
	check(view.data.layout.units.size()==unit_count+1,"place via viewport mouse event")
	var placed: Dictionary = view.data.layout.units[-1]
	check(placed.type=="washer" and placed.x==-20 and placed.z==-70 and placed.rotation==90,"placement type, snap and rotation")
	view.cancel_tool()
	view.select_unit(placed.id)
	view.start_connection()
	view.select_unit(first)
	var pipes_before: int = view.data.layout.pipes.size()
	view.port_clicked(first,"in")
	check(view.data.layout.pipes.size()==pipes_before+1 and view.pending_port.is_empty(),"connect via two selected ports")
	view.select_unit(placed.id)
	view.delete_selected()
	var result: Dictionary = view.data.mock_results()
	result.source = "simulation"
	check(view.apply_results(result).ok and T.has_all(view.source_label.text, "facility.render_metrics.text"),"simulation result boundary and provenance label")
	view.find_child("Overlay_flow",true,false).pressed.emit()
	check(view.data.overlay=="flow","overlay button emits editor action")
	view.world.camera.distance = 175
	var zoom_event := InputEventMouseButton.new()
	zoom_event.button_index = MOUSE_BUTTON_WHEEL_UP
	zoom_event.pressed = true
	view.world.camera.handle_event(zoom_event)
	check(view.world.camera.distance<175,"wheel zoom")
	var original_focus: Vector3 = view.world.camera.focus
	view.world.camera.pan(Vector2(10000,-10000))
	check(view.world.camera.focus.x<=170 and view.world.camera.focus.z>=-150,"drag pan clamps")
	view.world.camera.focus = original_focus
	view.world.camera.update_pose()
	# Autoload keeps a layout through scene navigation without altering research state.
	var stored: String = view.data.export_json()
	root.remove_child(view)
	view.queue_free()
	await process_frame
	view = load("res://scenes/facility.tscn").instantiate()
	root.add_child(view)
	await process_frame
	check(view.data.export_json()==stored,"scene navigation preserves layout")
	print("M8 VIEW PASS %d checks" % checks if failures==0 else "FAIL: M8 VIEW %d" % failures)
	quit(0 if failures==0 else 1)
