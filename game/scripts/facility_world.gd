extends Node3D
## Presentation only. Geometry uses metres; all operating values come from FacilityData.
const CameraRig = preload("res://scripts/facility_camera.gd")
const Models = preload("res://scripts/model_library.gd")
const Data = preload("res://scripts/facility_data.gd")
const FONT = preload("res://assets/fonts/NotoSansJP.ttf")
const FLOW_COLORS := {"brine": Color("36cbbb"), "NaCl": Color("f0ce63"), "water": Color("60a9ff"), "bittern": Color("c58aef")}
var camera: Camera3D
var content: Node3D
var selection: Node3D
var preview: Node3D
var show_grid := false
var grid: Node3D
var tag_layer: Node3D
var environment: Environment
var sun: DirectionalLight3D
var ground_material: ShaderMaterial
var water_material: ShaderMaterial
var grain: NoiseTexture2D
var msdf_font: FontFile
var label_font: FontVariation
var _model_material := Models.material()
var _muted_material := StandardMaterial3D.new()
var overlay_active := false
var material_cache: Dictionary = {}
var max_flow_kg_s := 0.0
var tags: Array = []

## PERF4c: hold the materials so their shaders stay compiled for the next visit.
func _exit_tree() -> void:
	preload("res://scripts/material_keeper.gd").keep("facility", self)

func _ready() -> void:
	_muted_material.albedo_color = Color("797e7b")
	_build_environment()
	_build_terrain()
	_build_grid()
	content = Node3D.new()
	add_child(content)
	selection = Node3D.new()
	add_child(selection)
	preview = Node3D.new()
	add_child(preview)
	camera = CameraRig.new()
	add_child(camera)
	tag_layer = Node3D.new()
	msdf_font = FONT.duplicate()
	msdf_font.multichannel_signed_distance_field = true
	msdf_font.msdf_pixel_range = 16
	msdf_font.msdf_size = 64
	label_font = FontVariation.new()
	label_font.base_font = msdf_font
	label_font.variation_embolden = 0.65
	add_child(tag_layer)

func material(color: Color, unshaded: bool = false) -> StandardMaterial3D:
	var tint := color
	if overlay_active and not unshaded:
		var gray := color.get_luminance()
		tint = color.lerp(Color(gray,gray,gray) * 0.47, 0.82)
	var key := str(tint)+str(unshaded)
	if material_cache.has(key):
		return material_cache[key]
	var mat := StandardMaterial3D.new()
	mat.albedo_color = tint
	mat.roughness = 0.65
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED if unshaded else BaseMaterial3D.SHADING_MODE_PER_PIXEL
	material_cache[key] = mat
	return mat

func _model(parent: Node3D, id: String, at: Vector3 = Vector3.ZERO) -> MeshInstance3D:
	var instance := MeshInstance3D.new()
	instance.mesh = Models.mesh("unit_" + id)
	instance.material_override = _muted_material if overlay_active else _model_material
	instance.position = at
	parent.add_child(instance)
	return instance

func shape(parent: Node3D, mesh: Mesh, at: Vector3, color: Color, unshaded: bool = false) -> MeshInstance3D:
	var instance := MeshInstance3D.new()
	instance.mesh = mesh
	instance.material_override = material(color, unshaded)
	instance.position = at
	parent.add_child(instance)
	return instance

func box(parent: Node3D, at: Vector3, size: Vector3, color: Color, unshaded: bool = false) -> MeshInstance3D:
	var mesh := BoxMesh.new()
	mesh.size = size
	return shape(parent, mesh, at, color, unshaded)

func cylinder(parent: Node3D, at: Vector3, radius: float, height: float, color: Color, top: float = -1) -> MeshInstance3D:
	var mesh := CylinderMesh.new()
	mesh.bottom_radius = radius
	mesh.top_radius = radius if top < 0 else top
	mesh.height = height
	mesh.radial_segments = 12
	return shape(parent, mesh, at, color)

func segment(parent: Node3D, a: Vector3, b: Vector3, radius: float, color: Color, glowing: bool = false) -> void:
	if a.distance_squared_to(b) < 0.001:
		return
	var mesh := CylinderMesh.new()
	mesh.top_radius = radius
	mesh.bottom_radius = radius
	mesh.height = a.distance_to(b)
	mesh.radial_segments = 8
	var instance := shape(parent, mesh, (a + b) * 0.5, color, glowing)
	instance.quaternion = Quaternion(Vector3.UP, (b - a).normalized())

func _build_environment() -> void:
	var noise := FastNoiseLite.new()
	noise.seed = 8141
	noise.frequency = 0.035
	noise.fractal_octaves = 4
	grain = NoiseTexture2D.new()
	grain.width = 512
	grain.height = 512
	grain.seamless = true
	grain.noise = noise
	var world := WorldEnvironment.new()
	environment = Environment.new()
	environment.background_mode = Environment.BG_SKY
	var sky := Sky.new()
	var sky_mat := ProceduralSkyMaterial.new()
	sky_mat.sky_top_color = Color("3d709d")
	sky_mat.sky_horizon_color = Color("b6c8cf")
	sky_mat.ground_horizon_color = Color("b6c8cf")
	sky_mat.ground_bottom_color = Color("65533c")
	sky_mat.sky_energy_multiplier = 0.65
	sky.sky_material = sky_mat
	environment.sky = sky
	environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	environment.ambient_light_color = Color("91afd0")
	environment.ambient_light_energy = 0.23
	environment.reflected_light_source = Environment.REFLECTION_SOURCE_SKY
	# Depth fog starts behind the entire editable yard. No milky veil over the plant.
	environment.fog_enabled = true
	environment.fog_mode = Environment.FOG_MODE_DEPTH
	environment.fog_light_color = Color("6d91b2")
	environment.fog_light_energy = 0.55
	environment.fog_sun_scatter = 0.05
	environment.fog_depth_begin = 290
	environment.fog_depth_end = 1000
	environment.fog_depth_curve = 1.2
	environment.fog_sky_affect = 0.15
	var forward := RenderingServer.get_current_rendering_method() == "forward_plus"
	environment.tonemap_mode = Environment.TONE_MAPPER_ACES if forward else Environment.TONE_MAPPER_FILMIC
	environment.tonemap_exposure = 1.0
	if forward:
		environment.ssao_enabled = true
		environment.ssao_radius = 2.3
		environment.ssao_intensity = 1.6
		environment.ssao_detail = 0.6
		environment.glow_enabled = true
		environment.glow_intensity = 0.12
		environment.glow_bloom = 0.02
	world.environment = environment
	add_child(world)
	sun = DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-28, -42, 0)
	sun.light_color = Color("ffe0ad")
	sun.light_energy = 1.5 if forward else 1.1
	sun.light_angular_distance = 0.65
	sun.shadow_enabled = true
	sun.shadow_bias = 0.025
	sun.shadow_normal_bias = 0.7
	sun.shadow_blur = 1.3
	sun.directional_shadow_max_distance = 360
	sun.directional_shadow_mode = DirectionalLight3D.SHADOW_PARALLEL_4_SPLITS
	sun.directional_shadow_blend_splits = true
	add_child(sun)

func set_evening(enabled: bool) -> void:
	# Presentation preset only: does not advance simulation time.
	sun.rotation_degrees.x = -17 if enabled else -28
	sun.light_color = Color("ffb67b") if enabled else Color("ffe0ad")

func shore(z: float) -> float:
	return -91 + sin(z * 0.016) * 9 + sin(z * 0.039) * 4

func height_at(x: float, z: float) -> float:
	var bank := x - shore(z)
	if bank < 0:
		return maxf(-8, bank * 0.28)
	var outside := maxf(maxf(absf(z) - 155, x - 170), 0)
	var hills := outside * (0.30 + 0.14 * sin(x * 0.021 + z * 0.015))
	hills += maxf(0, outside - 55) * (0.09 + 0.09 * sin(z * 0.023) * sin(x * 0.017))
	var relief := (sin(x * 0.037 + sin(z * 0.021) * 2.0) + cos(z * 0.045)) * minf(outside * 0.06, 8.0)
	return minf(bank * 0.10, 0) + hills + relief

## PERF4: the ground's mesh is a pure function of `height_at` (fixed formulas,
## no seed, no world state), so it is made once and reused when the screen is
## opened again. One mesh; nothing in the world can change it.
static var _terrain_mesh: ArrayMesh

func _terrain_mesh_built() -> ArrayMesh:
	if _terrain_mesh != null:
		return _terrain_mesh
	var mesh := SurfaceTool.new()
	mesh.begin(Mesh.PRIMITIVE_TRIANGLES)
	var step := 8.0
	for iz in range(-112, 113):
		for ix in range(-112, 113):
			var x := ix * step
			var z := iz * step
			var points := [Vector3(x,height_at(x,z),z), Vector3(x+step,height_at(x+step,z),z), Vector3(x,height_at(x,z+step),z+step), Vector3(x+step,height_at(x+step,z+step),z+step)]
			for index in [0,1,2,1,3,2]:
				mesh.add_vertex(points[index])
	mesh.generate_normals()
	_terrain_mesh = mesh.commit()
	return _terrain_mesh

func _build_terrain() -> void:
	var terrain := MeshInstance3D.new()
	terrain.mesh = _terrain_mesh_built()
	ground_material = ShaderMaterial.new()
	ground_material.shader = preload("res://assets/shaders/salt_ground.gdshader")
	ground_material.set_shader_parameter("grain",grain)
	terrain.material_override = ground_material
	add_child(terrain)
	var water := PlaneMesh.new()
	water.size = Vector2(8000,8000)
	var lake := shape(self,water,Vector3(0,-1.2,0),Color.WHITE)
	water_material = ShaderMaterial.new()
	water_material.shader = preload("res://assets/shaders/salt_water.gdshader")
	water_material.set_shader_parameter("grain",grain)
	lake.material_override = water_material
	box(self,Vector3(46,0.065,66),Vector3(270,0.1,9),Color("363735"))
	for x in range(-80,181,14):
		box(self,Vector3(x,0.13,66),Vector3(5,0.025,0.18),Color("b9af8a"))
	# Low scrub and stones: seeded placement, instanced meshes, no per-frame simulation.
	var rng := RandomNumberGenerator.new()
	rng.seed = 8101
	var scrub_mesh := SphereMesh.new()
	scrub_mesh.radius = 1.0
	scrub_mesh.height = 1.6
	scrub_mesh.radial_segments = 7
	scrub_mesh.rings = 3
	var scrub := MultiMeshInstance3D.new()
	scrub.multimesh = MultiMesh.new()
	scrub.multimesh.transform_format = MultiMesh.TRANSFORM_3D
	scrub.multimesh.use_colors = true
	scrub.multimesh.mesh = scrub_mesh
	scrub.multimesh.instance_count = 450
	var scrub_mat := material(Color.WHITE)
	scrub_mat.vertex_color_use_as_albedo = true
	scrub.material_override = scrub_mat
	add_child(scrub)
	for i in range(450):
		var x := rng.randf_range(-40,400)
		var z := rng.randf_range(-390,390)
		if x < 148 and absf(z) < 82:
			z += 110 * signf(z)
		var at := Vector3(x,height_at(x,z),z)
		var size := rng.randf_range(0.6,2.0)
		var basis := Basis.from_euler(Vector3(0,rng.randf()*TAU,0)).scaled(Vector3(size,size*0.65,size))
		scrub.multimesh.set_instance_transform(i,Transform3D(basis,at+Vector3.UP*size*0.45))
		scrub.multimesh.set_instance_color(i,Color("525735").lerp(Color("837243"),rng.randf()))
	for i in range(32):
		var x := rng.randf_range(165,360)
		var z := rng.randf_range(-280,280)
		var rock := cylinder(self,Vector3(x,height_at(x,z)+0.65,z),rng.randf_range(1,3),rng.randf_range(1,3),Color("80715a"),0.4)
		rock.rotation_degrees.z = rng.randf_range(-18,18)

func _build_grid() -> void:
	grid = Node3D.new()
	add_child(grid)
	for x in range(-50,161,10):
		box(grid,Vector3(x,0.16,0),Vector3(0.09,0.035,300),Color("c7cbba"),true)
	for z in range(-150,151,10):
		box(grid,Vector3(55,0.16,z),Vector3(210,0.035,0.09),Color("c7cbba"),true)
	grid.visible = false

func clear(parent: Node) -> void:
	for child in parent.get_children():
		parent.remove_child(child)
		child.queue_free()

func port_position(unit: Dictionary, port: String) -> Vector3:
	var offset: Vector3 = Data.TYPES[unit.type].ports[port].offset
	return Vector3(unit.x,0,unit.z) + offset.rotated(Vector3.UP, deg_to_rad(float(unit.rotation)))

func rebuild(data: RefCounted) -> void:
	overlay_active = data.overlay != "normal"
	max_flow_kg_s = 0.0
	for stream in data.results.get("streams",{}).values():
		max_flow_kg_s = maxf(max_flow_kg_s,float(stream.get("flow_kg_s",0)))
	ground_material.set_shader_parameter("overlay_amount",0.88 if overlay_active else 0.0)
	water_material.set_shader_parameter("overlay_amount",0.85 if overlay_active else 0.0)
	clear(content)
	clear(tag_layer)
	tags.clear()
	for unit in data.layout.units:
		_build_unit(unit, data)
	for pipe in data.layout.pipes:
		_build_pipe(pipe, data)
	_batch_geometry()
	grid.visible = show_grid

func _batch_geometry() -> void:
	# Facility geometry is rebuilt only on edits/results, so combine static detail
	# by material rather than issuing one draw per rung, seam and pipe support.
	var batches: Dictionary = {}
	for instance in content.find_children("*","MeshInstance3D",true,false):
		var mat: Material = instance.material_override
		var key := mat.get_instance_id()
		if not batches.has(key):
			var surface := SurfaceTool.new()
			surface.begin(Mesh.PRIMITIVE_TRIANGLES)
			batches[key] = {"surface":surface,"material":mat}
		var transform: Transform3D = content.global_transform.affine_inverse() * instance.global_transform
		batches[key].surface.append_from(instance.mesh,0,transform)
		instance.get_parent().remove_child(instance)
		instance.queue_free()
	for batch in batches.values():
		var instance := MeshInstance3D.new()
		instance.mesh = batch.surface.commit()
		instance.material_override = batch.material
		content.add_child(instance)

func _build_unit(unit: Dictionary, data: RefCounted) -> void:
	var root := Node3D.new()
	root.position = Vector3(unit.x,0,unit.z)
	root.rotation_degrees.y = unit.rotation
	content.add_child(root)
	_model(root, "foundation")
	_model(root, unit.type)
	var state: Dictionary = data.results.get("units",{}).get(unit.id,{})
	# Small risers expose port direction; the UI also names every port.
	for port in Data.TYPES[unit.type].ports:
		var info: Dictionary = Data.TYPES[unit.type].ports[port]
		var p: Vector3 = info.offset
		var pc := Color("eeaf54") if info.kind == "heat" else (Color("58b9b2") if info.direction == "in" else Color("b6c578"))
		cylinder(root,p - Vector3.UP * 0.34,0.73,1.66,Color("36454a"))
		cylinder(root,p,0.89,0.8,pc)
		cylinder(root,p + Vector3.UP * 0.55,0.92,0.23,pc)
	if data.overlay == "temperature" or data.overlay == "energy":
		var color := temperature_color(float(state.temperature_k)) if state.has("temperature_k") else Color("7f8886")
		if data.overlay == "energy":
			color = Color("e59947") if float(state.get("heat_kw",0)) > 0 else Color("6f858b")
		box(root,Vector3(0,0.94,0),Vector3(18.2,0.32,17.2),color,true)
	var label := Label3D.new()
	label.text = {"intake":tr("facility_world.build_unit.intake"), "clarifier":tr("facility_world.build_unit.clarifier"), "evaporator":tr("facility_world.build_unit.evaporator"), "crystallizer":tr("facility_world.build_unit.crystallizer"), "centrifuge":tr("facility_world.build_unit.centrifuge"), "washer":tr("facility_world.build_unit.washer"), "dryer":tr("facility_world.build_unit.dryer"), "purge":tr("facility_world.build_unit.purge")}[unit.type]
	label.font = label_font
	label.font_size = 64
	label.outline_size = 8
	label.outline_modulate = Color("18212b")
	label.modulate = Color("f0f3ef")
	label.pixel_size = 0.00050
	label.fixed_size = true
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.no_depth_test = true
	label.shaded = false
	label.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	tag_layer.add_child(label)
	tags.append({"label":label,"at":Vector3(unit.x,22 if unit.type == "evaporator" else 17,unit.z)})
	if data.overlay == "energy" and float(state.get("heat_kw",0)) > 0:
		box(root,Vector3(0,12,-9),Vector3(12,0.6,1),Color("ffb348"),true)

func temperature_color(kelvin: float) -> Color:
	var t := clampf((kelvin - 293.15) / 90.0,0,1)
	return Color("4da8ed").lerp(Color("f1c65e"),t*2) if t < 0.5 else Color("f1c65e").lerp(Color("ef644d"),(t-0.5)*2)

func _build_pipe(pipe: Dictionary, data: RefCounted) -> void:
	var source: Dictionary = data.get_unit(pipe.from_unit)
	var target: Dictionary = data.get_unit(pipe.to_unit)
	var is_heat: bool = Data.TYPES[source.type].ports[pipe.from_port].kind == "heat"
	var state: Dictionary = data.results.get("streams",{}).get(pipe.id,{})
	var color := Color("458e89") if not is_heat else Color("c78943")
	var radius := 0.48
	var glowing := false
	if data.overlay == "flow" and not is_heat:
		color = FLOW_COLORS.get(str(state.get("main_component","")),Color("b2c1bf"))
		var relative := float(state.get("flow_kg_s",0)) / max_flow_kg_s if max_flow_kg_s > 0 else 0.0
		radius = 0.26 + 1.34 * sqrt(clampf(relative,0,1))
		glowing = true
	elif data.overlay == "temperature":
		color = temperature_color(float(state.temperature_k)) if state.has("temperature_k") else Color("7f8886")
		glowing = true
	elif data.overlay == "energy":
		color = Color("ffae47") if is_heat else Color("78847e")
		radius = 0.95 if is_heat else 0.28
		glowing = is_heat
	var a := port_position(source,pipe.from_port)
	var b := port_position(target,pipe.to_port)
	var lane := -45.0 if is_heat else (minf(a.z,b.z) - 10 if absf(a.z-b.z)<1 else (a.z+b.z)*0.5)
	# Only the purge loop uses the outer lane. The first separator feeds the
	# next evaporator directly, without drawing over the return pipe.
	if target.type == "purge" or pipe.to_port == "recycle":
		lane = 47
	# Keep the two separator outlets and the evaporator's return visually
	# distinct. Carry the crossing run above the purge loop.
	var crossing: bool = source.type == "centrifuge" and target.type != "purge"
	var level := 6.0 if crossing else 2.0
	var start := a
	var end := b
	if target.type == "purge" and pipe.from_port == "mother_liquor":
		start += Vector3.RIGHT.rotated(Vector3.UP,deg_to_rad(source.rotation)) * 5.0
	if pipe.to_port == "recycle":
		end += Vector3.LEFT.rotated(Vector3.UP,deg_to_rad(target.rotation)) * 5.0
	start.y = level
	end.y = level
	var points := [start,Vector3(start.x,level,lane),Vector3(end.x,level,lane),end]
	if start != a:
		points.push_front(a)
	if end != b:
		points.append(b)
	var dashed: bool = data.overlay == "flow" and not is_heat and float(state.get("flow_kg_s",0)) <= 0
	for i in range(points.size()-1):
		var length: float = points[i].distance_to(points[i+1])
		if is_zero_approx(length):
			continue
		if dashed:
			var direction: Vector3 = (points[i+1]-points[i]).normalized()
			for dash in range(ceili(length/3.0)):
				segment(content,points[i]+direction*dash*3.0,points[i]+direction*minf(dash*3.0+1.5,length),radius,color,true)
		else:
			segment(content,points[i],points[i+1],radius,color,glowing)
			if i < points.size()-2 and not overlay_active:
				cylinder(content,points[i+1],0.69,1.1,Color("38454a"))
				cylinder(content,points[i+1]+Vector3.UP*0.58,0.72,0.18,Color("d8a45d"))
		if length > 9:
			var middle: Vector3 = (points[i]+points[i+1])*0.5
			if glowing and not dashed and data.overlay != "temperature":
				var arrow := cylinder(content,middle,2,3,color,0)
				arrow.quaternion = Quaternion(Vector3.UP,(points[i+1]-points[i]).normalized())
			if overlay_active:
				continue
			var count := ceili(length / 12.0)
			for step in count:
				var support: Vector3 = points[i].lerp(points[i+1],(step+0.5)/count)
				var saddle := _model(content, "saddle", support - Vector3.UP*2)
				if crossing:
					box(content, Vector3(support.x,2,support.z),Vector3(1.2,4,1.2),Color("434b49"))
				if is_equal_approx(points[i].x,points[i+1].x):
					saddle.rotation.y = PI * 0.5

func select_unit(unit: Dictionary) -> void:
	clear(selection)
	if unit.is_empty():
		return
	var c := Color("49dec3")
	for z in [-10,10]:
		box(selection,Vector3(unit.x,0.23,unit.z+z),Vector3(20,0.12,0.4),c,true)
	for x in [-10,10]:
		box(selection,Vector3(unit.x+x,0.23,unit.z),Vector3(0.4,0.12,20),c,true)

func show_preview(at: Vector3, valid: bool) -> void:
	clear(preview)
	var color := Color("42d5b5") if valid else Color("e56850")
	for z in [-9,9]:
		box(preview,at+Vector3(0,0.4,z),Vector3(18,0.2,0.5),color,true)
	for x in [-9,9]:
		box(preview,at+Vector3(x,0.4,0),Vector3(0.5,0.2,18),color,true)

func ground_at(screen: Vector2) -> Variant:
	return Plane(Vector3.UP,0).intersects_ray(camera.project_ray_origin(screen),camera.project_ray_normal(screen))

func pick_unit(screen: Vector2, data: RefCounted) -> String:
	var nearest := 28.0
	var found := ""
	for unit in data.layout.units:
		var at := Vector3(unit.x,5,unit.z)
		if camera.is_position_behind(at):
			continue
		var d := camera.unproject_position(at).distance_to(screen)
		if d < nearest:
			nearest = d
			found = unit.id
	return found

func _process(_delta: float) -> void:
	if not is_instance_valid(camera):
		return
	var occupied: Array[Rect2] = []
	var extent := get_viewport().get_visible_rect().size
	for tag in tags:
		var label: Label3D = tag.label
		label.visible = not camera.is_position_behind(tag.at)
		if not label.visible:
			continue
		var screen: Vector2 = camera.unproject_position(tag.at)
		var font_pixels: float = label.font_size * label.pixel_size * extent.y / (2 * tan(deg_to_rad(camera.fov * 0.5)))
		var size := Vector2(label.text.length()*font_pixels+12,font_pixels+10)
		var placed := false
		# At distant zoom, hide crowded names instead of detaching a stack of
		# labels far above a small facility. At working zoom allow small offsets.
		for attempt in range(1 if camera.distance > 260 else 5):
			var rect := Rect2(screen-size*0.5,size)
			var overlaps := false
			for prior in occupied:
				if rect.intersects(prior):
					overlaps = true
					break
			if not overlaps:
				occupied.append(rect)
				placed = true
				break
			screen.y -= size.y+2
		label.visible = placed and screen.x > size.x*0.5 and screen.x < extent.x-size.x*0.5 and screen.y > 20 and screen.y < extent.y-16
		var depth: float = (tag.at-camera.global_position).dot(-camera.global_basis.z)
		label.global_position = camera.project_position(screen,depth)
