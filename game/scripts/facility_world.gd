extends Node3D
## Presentation only. Geometry uses metres; all operating values come from FacilityData.
const CameraRig = preload("res://scripts/facility_camera.gd")
const Data = preload("res://scripts/facility_data.gd")
const FONT = preload("res://assets/fonts/NotoSansJP.ttf")
const FLOW_COLORS := {"brine": Color("36cbbb"), "NaCl": Color("f0ce63"), "water": Color("60a9ff"), "bittern": Color("c58aef")}
var camera: Camera3D
var content: Node3D
var selection: Node3D
var preview: Node3D
var show_grid := false
var grid: Node3D
var tag_layer: CanvasLayer
var tags: Array = []

func _ready() -> void:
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
	tag_layer = CanvasLayer.new()
	add_child(tag_layer)

func material(color: Color, unshaded: bool = false) -> StandardMaterial3D:
	var mat := StandardMaterial3D.new()
	mat.albedo_color = color
	mat.roughness = 0.8
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED if unshaded else BaseMaterial3D.SHADING_MODE_PER_PIXEL
	return mat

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
	mesh.radial_segments = 24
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
	var world := WorldEnvironment.new()
	var env := Environment.new()
	env.background_mode = Environment.BG_SKY
	var sky := Sky.new()
	var sky_mat := ProceduralSkyMaterial.new()
	sky_mat.sky_top_color = Color("7797ac")
	sky_mat.sky_horizon_color = Color("c9cec6")
	sky_mat.ground_horizon_color = Color("c9cec6")
	sky_mat.ground_bottom_color = Color("77796e")
	sky.sky_material = sky_mat
	env.sky = sky
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color("bac9d2")
	env.ambient_light_energy = 0.28
	# Standard depth fog works on Compatibility and Forward+, no volumetric fog/SSAO/SSR.
	env.fog_enabled = true
	env.fog_light_color = Color("bcc6c4")
	env.fog_density = 0.00065
	env.tonemap_mode = Environment.TONE_MAPPER_LINEAR
	env.tonemap_exposure = 0.8
	world.environment = env
	add_child(world)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-34, -38, 0)
	sun.light_color = Color("fff0d2")
	sun.light_energy = 0.70
	sun.shadow_enabled = true
	sun.directional_shadow_max_distance = 650
	sun.directional_shadow_mode = DirectionalLight3D.SHADOW_PARALLEL_4_SPLITS
	add_child(sun)

func shore(z: float) -> float:
	return -91 + sin(z * 0.016) * 9 + sin(z * 0.039) * 4

func height_at(x: float, z: float) -> float:
	var bank := x - shore(z)
	if bank < 0:
		return maxf(-8, bank * 0.28)
	var outside := maxf(maxf(absf(z) - 155, x - 170), 0)
	var hills := outside * (0.65 + 0.22 * sin(x * 0.021 + z * 0.015))
	hills += maxf(0, outside - 55) * (0.16 + 0.16 * sin(z * 0.023) * sin(x * 0.017))
	return minf(bank * 0.10, 0) + hills

func _build_terrain() -> void:
	var mesh := SurfaceTool.new()
	mesh.begin(Mesh.PRIMITIVE_TRIANGLES)
	var step := 8.0
	for iz in range(-60, 61):
		for ix in range(-60, 61):
			var x := ix * step
			var z := iz * step
			var points := [Vector3(x, height_at(x,z),z), Vector3(x+step,height_at(x+step,z),z), Vector3(x,height_at(x,z+step),z+step), Vector3(x+step,height_at(x+step,z+step),z+step)]
			var bank := x - shore(z)
			var color := Color("8d917b")
			if bank < 26:
				color = Color("c3c8b7")
			if bank < 1:
				color = Color("899d92")
			if points[0].y > 8:
				color = Color("8d9382").lerp(Color("b4b1a0"), clampf(points[0].y / 100, 0, 1))
			var variation := sin(x * 1.37 + z * 0.78) * 0.008
			color = color.lightened(variation)
			for index in [0,1,2,1,3,2]:
				mesh.set_color(color)
				mesh.add_vertex(points[index])
	mesh.generate_normals()
	var terrain := MeshInstance3D.new()
	terrain.mesh = mesh.commit()
	var mat := material(Color.WHITE)
	mat.vertex_color_use_as_albedo = true
	terrain.material_override = mat
	add_child(terrain)
	var water := PlaneMesh.new()
	water.size = Vector2(1600,1600)
	shape(self, water, Vector3(0,-1.2,0), Color("548b8d"))
	# Deterministic ripples and mineral bands add scale without textures or screen-space effects.
	for i in range(46):
		var z := -290.0 + i * 13
		var x := shore(z) - 12 - fmod(i * 17.0, 100)
		box(self, Vector3(x,-1.17,z), Vector3(12 + i % 5 * 4,0.025,0.23), Color("76a09c"))
	for i in range(90):
		var z := -240.0 + i * 5.4
		var x := shore(z) + 6 + sin(i * 2.3) * 4
		box(self, Vector3(x,0.07,z), Vector3(3 + i % 3,0.14,0.7), Color("eeecd9"))
	# Access road, a concrete apron and service-track stripes.
	box(self, Vector3(43,0.035,0), Vector3(190,0.07,104), Color("969b8c"))
	box(self, Vector3(46,0.065,66), Vector3(270,0.1,9), Color("858778"))
	for x in range(-80,181,14):
		box(self,Vector3(x,0.13,66),Vector3(5,0.025,0.18),Color("c8c4ad"))
	for i in range(45):
		var x := 175.0 + fmod(i * 27.0, 180)
		var z := -210.0 + fmod(i * 63.0, 410)
		var rock := cylinder(self,Vector3(x,height_at(x,z)+1,z), 1.2 + i%4, 2 + i%4, Color("898b7c"),0.4)
		rock.rotation_degrees.z = (i%4-2)*9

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
	clear(content)
	clear(tag_layer)
	tags.clear()
	for unit in data.layout.units:
		_build_unit(unit, data)
	for pipe in data.layout.pipes:
		_build_pipe(pipe, data)
	grid.visible = show_grid

func _build_unit(unit: Dictionary, data: RefCounted) -> void:
	var root := Node3D.new()
	root.position = Vector3(unit.x,0,unit.z)
	root.rotation_degrees.y = unit.rotation
	content.add_child(root)
	var color: Color = Data.TYPES[unit.type].color
	var state: Dictionary = data.results.get("units",{}).get(unit.id,{})
	if data.overlay == "temperature":
		color = temperature_color(float(state.temperature_k)) if state.has("temperature_k") else Color("7f8886")
	elif data.overlay == "energy":
		color = Color("e59947") if float(state.get("heat_kw",0)) > 0 else Color("6f858b")
	var steel := Color("a5afaa")
	var dark := Color("545f5c")
	box(root,Vector3(0,0.38,0),Vector3(18,0.7,17),Color("c1bfb1"))
	match unit.type:
		"intake":
			box(root,Vector3(0,3,0),Vector3(10,5,9),color)
			box(root,Vector3(0,6,0),Vector3(12,0.6,11),dark)
			cylinder(root,Vector3(5,3,0),2.1,5,steel)
			segment(root,Vector3(-4,2,0),Vector3(-20,2,0),0.65,dark)
		"clarifier", "crystallizer":
			cylinder(root,Vector3(0,3.1,0),7.1,4.8,color)
			cylinder(root,Vector3(0,5.55,0),6.5,0.18,Color("617f7a"))
			if unit.type == "crystallizer":
				cylinder(root,Vector3(0,7.3,0),7.4,3.5,color,1.0)
				cylinder(root,Vector3(0,10,0),1.0,2,steel)
			else:
				box(root,Vector3(0,5.9,0),Vector3(15,0.45,0.7),steel)
				cylinder(root,Vector3(0,6.5,0),0.5,2,dark)
		"evaporator":
			box(root,Vector3(0,2,0),Vector3(16,3,14),Color("8c7965"))
			box(root,Vector3(0,3.7,0),Vector3(15,0.6,13),color)
			box(root,Vector3(0,4.05,0),Vector3(13,0.12,11),Color("b7b9a3"))
			cylinder(root,Vector3(6,8,-5),1.0,14,Color("827a6d"))
			box(root,Vector3(0,1.5,7.1),Vector3(6,1.4,0.3),Color("5b5145"))
		"centrifuge":
			cylinder(root,Vector3(0,3,0),5,4.5,color)
			cylinder(root,Vector3(0,5.7,0),5.3,1,steel,2)
			box(root,Vector3(6,2,0),Vector3(3,2.5,5),dark)
		"washer":
			box(root,Vector3(0,3,0),Vector3(14,4,8),color)
			for x in [-5,0,5]:
				segment(root,Vector3(x,5,-3),Vector3(x,7,0),0.3,steel)
				segment(root,Vector3(x,7,0),Vector3(x,5,3),0.3,steel)
		"dryer":
			box(root,Vector3(0,4,0),Vector3(16,6,11),color)
			var roof := box(root,Vector3(0,7.4,0),Vector3(17,0.7,12),dark)
			roof.rotation_degrees.z = 4
			cylinder(root,Vector3(-5,9,-3),0.8,5,steel)
			for x in [-5,0,5]:
				box(root,Vector3(x,3,5.6),Vector3(2.8,2,0.1),Color("4f605f"))
		"purge":
			box(root,Vector3(0,1,0),Vector3(18,1,17),color)
			box(root,Vector3(0,1.6,0),Vector3(16,0.3,15),Color("758b7d"))
			for z in [-8,8]:
				box(root,Vector3(0,1.9,z),Vector3(18,0.7,0.7),Color("aeab96"))
	# Small risers expose port direction; the UI also names every port.
	for port in Data.TYPES[unit.type].ports:
		var info: Dictionary = Data.TYPES[unit.type].ports[port]
		var p: Vector3 = info.offset
		var pc := Color("eeaf54") if info.kind == "heat" else (Color("58b9b2") if info.direction == "in" else Color("b6c578"))
		cylinder(root,p,0.9,1.0,pc)
	# Pixel-aligned 2D names stay legible on both renderers while following 3D positions.
	var label := Label.new()
	label.text = {"intake":"取水", "clarifier":"沈殿槽", "evaporator":"蒸発缶", "crystallizer":"晶析槽", "centrifuge":"遠心分離", "washer":"洗浄", "dryer":"乾燥", "purge":"パージ池"}[unit.type]
	label.add_theme_font_override("font",FONT)
	label.add_theme_font_size_override("font_size",12)
	label.add_theme_color_override("font_color",Color("E4EAF1"))
	var style := StyleBoxFlat.new()
	style.bg_color = Color("1A2029")
	style.bg_color.a = 0.88
	style.content_margin_left = 4
	style.content_margin_right = 4
	style.corner_radius_top_left = 2
	style.corner_radius_top_right = 2
	style.corner_radius_bottom_left = 2
	style.corner_radius_bottom_right = 2
	label.add_theme_stylebox_override("normal",style)
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	tag_layer.add_child(label)
	tags.append({"label":label,"at":Vector3(unit.x,13,unit.z)})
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
	var color := Color("687e7a") if not is_heat else Color("9e8061")
	var radius := 0.48
	var glowing := false
	if data.overlay == "flow" and not is_heat:
		color = FLOW_COLORS.get(str(state.get("main_component","")),Color("b2c1bf"))
		radius = clampf(sqrt(float(state.get("flow_kg_s",0))) * 0.55,0.3,1.6)
		glowing = true
	elif data.overlay == "temperature":
		color = temperature_color(float(state.temperature_k)) if state.has("temperature_k") else Color("7f8886")
	elif data.overlay == "energy":
		color = Color("ffae47") if is_heat else Color("78847e")
		radius = 0.95 if is_heat else 0.28
		glowing = is_heat
	var a := port_position(source,pipe.from_port)
	var b := port_position(target,pipe.to_port)
	var lane := -45.0 if is_heat else (minf(a.z,b.z) - 10 if absf(a.z-b.z)<1 else (a.z+b.z)*0.5)
	if pipe.from_port == "mother_liquor" or pipe.to_port == "recycle":
		lane = 47
	var points := [a,Vector3(a.x,2,lane),Vector3(b.x,2,lane),b]
	for i in range(3):
		segment(content,points[i],points[i+1],radius,color,glowing)
		if points[i].distance_to(points[i+1]) > 9:
			var middle: Vector3 = (points[i]+points[i+1])*0.5
			if glowing:
				var arrow := cylinder(content,middle,2,3,color,0)
				arrow.quaternion = Quaternion(Vector3.UP,(points[i+1]-points[i]).normalized())
			for fraction in [0.2,0.8]:
				var support: Vector3 = points[i].lerp(points[i+1],fraction)
				box(content,Vector3(support.x,0.6,support.z),Vector3(1.5,1.2,1.5),Color("858d81"))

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
	for tag in tags:
		var label: Label = tag.label
		label.visible = not camera.is_position_behind(tag.at)
		if label.visible:
			label.position = (camera.unproject_position(tag.at) - label.size * 0.5).round()
