extends Node3D
## Presentation only. Never generates/changes authoritative terrain or inventory.
const Rig = preload("res://scripts/region_camera.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const FONT = preload("res://assets/fonts/NotoSansJP.ttf")
static var SITE_NAMES: Dictionary:
	get:
		return {"CentralLaboratory":str(TranslationServer.translate("region_world.site_names.central_laboratory")),"FieldStation":str(TranslationServer.translate("region_world.site_names.field_station")),"PilotPlant":str(TranslationServer.translate("region_world.site_names.pilot_plant")),"IndustrialPlant":str(TranslationServer.translate("region_world.site_names.industrial_plant"))}
var camera: Camera3D
var data: Dictionary
var chunks: Array = []
var markers: Node3D
## FIX14: the colour and the drawn point of the town intake's mark.
const INTAKE := Color("5AA8E6")
var intake_site := Vector3.INF
var water: MeshInstance3D
var low_quality := true
var lake_level := 320.0
var extent := 40000.0
var side := 161
var spacing := 250.0
var heights := PackedFloat32Array()
var detail := FastNoiseLite.new()
var material: ShaderMaterial
var environment: Environment
var metrics := {"mesh_generation_ms":0.0,"mesh_cpu_bytes":0,"mesh_vertices":0,"chunks":0}
var site_position := Vector3.INF
var _last_camera := Vector3.INF
var _last_distance := -1.0
var _water_level := -1.0
var _factory_snapshot := ""
var _forest := PackedByteArray()
## PERF4: the terrain's chunk meshes depend only on the height grid, its spacing,
## extent and lake level, and the quality (segments); they are kept by those (the
## grid itself is compared, the hash only finds the entry) and reused when the
## screen opens again. At most MESH_CACHE_LIMIT entries, the oldest used dropped.
const MESH_CACHE_LIMIT := 3
static var _mesh_cache: Dictionary = {}

## PERF4c: hold the materials so their shaders stay compiled for the next visit.
func _exit_tree() -> void:
	preload("res://scripts/material_keeper.gd").keep("region", self)

func _ready() -> void:
	detail.seed = 104729
	detail.frequency = 0.003
	detail.fractal_octaves = 3
	_environment()
	camera = Rig.new()
	add_child(camera)
	markers = Node3D.new()
	add_child(markers)

func _environment() -> void:
	var world := WorldEnvironment.new()
	environment = Environment.new()
	environment.background_mode = Environment.BG_SKY
	var sky := Sky.new()
	var atmosphere := ProceduralSkyMaterial.new()
	atmosphere.sky_top_color = Color("3d709d")
	atmosphere.sky_horizon_color = Color("b6c8cf")
	atmosphere.ground_horizon_color = Color("b6c8cf")
	atmosphere.ground_bottom_color = Color("65533c")
	atmosphere.sky_energy_multiplier = 0.65
	sky.sky_material = atmosphere
	environment.sky = sky
	environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	environment.ambient_light_color = Color("91afd0")
	environment.ambient_light_energy = 0.26
	environment.reflected_light_source = Environment.REFLECTION_SOURCE_SKY
	environment.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	environment.fog_enabled = true
	environment.fog_mode = Environment.FOG_MODE_DEPTH
	environment.fog_light_color = Color("6d91b2")
	environment.fog_light_energy = 0.50
	environment.fog_depth_begin = 16000
	environment.fog_depth_end = 72000
	environment.fog_sky_affect = 0.12
	world.environment = environment
	add_child(world)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-28,-42,0)
	sun.light_color = Color("ffe0ad")
	sun.light_energy = 1.1
	sun.shadow_enabled = true
	sun.directional_shadow_max_distance = 5000
	sun.directional_shadow_mode = DirectionalLight3D.SHADOW_PARALLEL_4_SPLITS
	sun.shadow_normal_bias = 0.7
	add_child(sun)

func build(dto: Dictionary, lightweight: bool = true) -> void:
	data = dto
	low_quality = lightweight
	heights = dto.elevations_m
	side = int(dto.side)
	spacing = float(dto.spacing_m)
	extent = float(dto.extent_m)
	lake_level = float(dto.lake_level_m)
	var started := Time.get_ticks_usec()
	for chunk in chunks:
		remove_child(chunk.node)
		chunk.node.free()
	chunks.clear()
	metrics = {"mesh_generation_ms":0.0,"mesh_cpu_bytes":0,"mesh_vertices":0,"chunks":64}
	material = ShaderMaterial.new()
	material.shader = preload("res://assets/shaders/region_ground.gdshader")
	material.set_shader_parameter("lake_level",lake_level)
	material.set_shader_parameter("shore",shore_kind(dto))
	_forest = PackedByteArray()
	_show_forest(dto)
	var chunk_size := extent / 8.0
	# Store three independently bounded meshes per chunk; distance only changes display.
	var cached := _cached_meshes(lightweight)
	for z in range(8):
		for x in range(8):
			var instance := MeshInstance3D.new()
			instance.name = "Terrain_%d_%d" % [x,z]
			instance.material_override = material
			add_child(instance)
			var meshes: Array[ArrayMesh] = []
			if cached.is_empty():
				for segments in ([20,10,5] if lightweight else [40,20,10]):
					meshes.append(_chunk_mesh(Vector2(x,z)*chunk_size,chunk_size,segments))
			else:
				meshes.assign(cached.meshes[z*8+x])
			chunks.append({"node":instance,"meshes":meshes,"center":Vector3((x+0.5)*chunk_size,0,(z+0.5)*chunk_size),"lod":-1})
	if cached.is_empty():
		_keep_meshes(lightweight)
	else:
		metrics.mesh_vertices = cached.vertices
		metrics.mesh_cpu_bytes = cached.bytes
	metrics.mesh_generation_ms = (Time.get_ticks_usec()-started)/1000.0
	_build_water()
	_build_markers()
	camera.extent_m = extent
	camera.ground_height = height_at
	camera.focus = Vector3(extent*0.5,0,extent*0.5)
	camera.distance = extent * 1.18
	camera.update_pose()
	_last_distance = -1
	update_lod()

func _mesh_key(lightweight: bool) -> String:
	return "%d|%s|%s|%s|%s|%d" % [side, spacing, extent, lake_level, lightweight, hash(heights)]

## The kept chunk meshes of the present grid, or {} when none match.
func _cached_meshes(lightweight: bool) -> Dictionary:
	var key := _mesh_key(lightweight)
	var entry: Dictionary = _mesh_cache.get(key, {})
	if entry.is_empty() or entry.heights != heights:
		return {}
	_mesh_cache.erase(key)
	_mesh_cache[key] = entry
	return entry

func _keep_meshes(lightweight: bool) -> void:
	var all: Array = []
	for chunk in chunks:
		all.append(chunk.meshes)
	var key := _mesh_key(lightweight)
	_mesh_cache.erase(key)
	_mesh_cache[key] = {"heights": heights.duplicate(), "meshes": all, "vertices": metrics.mesh_vertices, "bytes": metrics.mesh_cpu_bytes}
	while _mesh_cache.size() > MESH_CACHE_LIMIT:
		_mesh_cache.erase(_mesh_cache.keys()[0])

func height_at(x: float, z: float, visual: bool = true) -> float:
	if heights.is_empty():
		return 0
	var gx := clampf(x / spacing,0,side-1.00001)
	var gz := clampf(z / spacing,0,side-1.00001)
	var ix := int(gx)
	var iz := int(gz)
	var h := lerpf(lerpf(heights[iz*side+ix],heights[iz*side+ix+1],gx-ix),lerpf(heights[(iz+1)*side+ix],heights[(iz+1)*side+ix+1],gx-ix),gz-iz)
	if visual:
		# Visual-only, zero at simulation grid vertices and lake margin.
		var envelope := sin((gx-ix)*PI) * sin((gz-iz)*PI)
		h += detail.get_noise_2d(x,z) * 5.0 * envelope * smoothstep(lake_level+2,lake_level+24,h)
	return h

func _chunk_mesh(origin: Vector2, width: float, segments: int) -> ArrayMesh:
	var vertices := PackedVector3Array()
	var normals := PackedVector3Array()
	var indices := PackedInt32Array()
	var step := width / segments
	for z in range(segments+1):
		for x in range(segments+1):
			var p := origin + Vector2(x,z) * step
			vertices.append(Vector3(p.x,height_at(p.x,p.y),p.y))
			normals.append(Vector3(height_at(p.x-8,p.y)-height_at(p.x+8,p.y),16,height_at(p.x,p.y-8)-height_at(p.x,p.y+8)).normalized())
	for z in range(segments):
		for x in range(segments):
			var i := z*(segments+1)+x
			# Godot front faces wind clockwise as seen from above.
			indices.append_array(PackedInt32Array([i,i+1,i+segments+1,i+1,i+segments+2,i+segments+1]))
	# Downward skirts cover T junctions where neighbouring LOD edge heights differ.
	var edge: Array[int] = []
	for x in range(segments+1): edge.append(x)
	for z in range(1,segments+1): edge.append(z*(segments+1)+segments)
	for x in range(segments-1,-1,-1): edge.append(segments*(segments+1)+x)
	for z in range(segments-1,0,-1): edge.append(z*(segments+1))
	for j in range(edge.size()):
		var a := edge[j]
		var b := edge[(j+1)%edge.size()]
		var v := vertices.size()
		vertices.append(vertices[a]-Vector3.UP*80)
		vertices.append(vertices[b]-Vector3.UP*80)
		normals.append(normals[a])
		normals.append(normals[b])
		indices.append_array(PackedInt32Array([a,v,b,b,v,v+1]))
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = vertices
	arrays[Mesh.ARRAY_NORMAL] = normals
	arrays[Mesh.ARRAY_INDEX] = indices
	metrics.mesh_vertices += vertices.size()
	metrics.mesh_cpu_bytes += vertices.size()*24 + indices.size()*4
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES,arrays)
	return mesh

func update_lod() -> void:
	for chunk in chunks:
		var at: Vector3 = chunk.center
		at.y = height_at(at.x,at.z,false)
		var distance: float = camera.position.distance_to(at)
		var lod := 0 if distance < 6500 else (1 if distance < 22000 else 2)
		if lod != chunk.lod:
			chunk.node.mesh = chunk.meshes[lod]
			chunk.lod = lod
	_last_camera = camera.position
	_last_distance = camera.distance

func _process(_delta: float) -> void:
	if not chunks.is_empty() and (camera.position.distance_squared_to(_last_camera)>40000 or absf(camera.distance-_last_distance)>100):
		update_lod()
	if camera != null:
		# Same near clarity / distant blue atmosphere as M8.1, scaled to region.
		environment.fog_depth_begin = maxf(2500,camera.distance*0.6)
		environment.fog_depth_end = maxf(22000,camera.distance*2.8)

func _build_water() -> void:
	if water != null:
		remove_child(water)
		water.free()
	var vertices := PackedVector3Array()
	# Clip every simulation triangle against actual lake elevation; no circular lake proxy.
	for z in range(side-1):
		for x in range(side-1):
			var a := Vector3(x*spacing,heights[z*side+x],z*spacing)
			var b := Vector3((x+1)*spacing,heights[z*side+x+1],z*spacing)
			var c := Vector3(x*spacing,heights[(z+1)*side+x],(z+1)*spacing)
			var d := Vector3((x+1)*spacing,heights[(z+1)*side+x+1],(z+1)*spacing)
			for triangle in [[a,b,c],[b,d,c]]:
				var clipped: Array[Vector3] = []
				for i in range(3):
					var p: Vector3 = triangle[i]
					var q: Vector3 = triangle[(i+1)%3]
					if p.y <= lake_level: clipped.append(p)
					if (p.y <= lake_level) != (q.y <= lake_level):
						clipped.append(p.lerp(q,(lake_level-p.y)/(q.y-p.y)))
				for i in range(1,clipped.size()-1):
					for p in [clipped[0],clipped[i],clipped[i+1]]:
						vertices.append(Vector3(p.x,lake_level+0.4,p.z))
	water = MeshInstance3D.new()
	water.name = "LakeSurface"
	if not vertices.is_empty():
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = vertices
		var normals := PackedVector3Array()
		normals.resize(vertices.size())
		normals.fill(Vector3.UP)
		arrays[Mesh.ARRAY_NORMAL] = normals
		var mesh := ArrayMesh.new()
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES,arrays)
		water.mesh = mesh
	var mat := ShaderMaterial.new()
	mat.shader = preload("res://assets/shaders/region_water.gdshader")
	mat.set_shader_parameter("sea",bool(data.get("water_body",{}).get("sea",false)))
	water.material_override = mat
	water.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(water)
	_water_level = lake_level

## W3.1: the shore band of the region's water body (display only):
## 1 salt lake (white evaporite band), 2 sea (sand beach), 0 none.
static func shore_kind(dto: Dictionary) -> int:
	var water: Dictionary = dto.get("water_body", {})
	if bool(water.get("sea", false)): return 2
	return 1 if bool(water.get("salt_lake", false)) else 0

## FIX13: the woodland mask of the ground shader (display only).
func _show_forest(dto: Dictionary) -> void:
	var shares: PackedByteArray = dto.get("forest", PackedByteArray())
	if shares == _forest or shares.size() != side * side:
		return
	_forest = shares
	var image := Image.create(side-1,side-1,false,Image.FORMAT_R8)
	for z in range(side-1):
		for x in range(side-1):
			image.set_pixel(x,z,Color(shares[z*side+x]/100.0,0,0))
	material.set_shader_parameter("forest_mask",ImageTexture.create_from_image(image))
	material.set_shader_parameter("forest_extent",extent)

func update_public_state(dto: Dictionary) -> void:
	data = dto
	lake_level = float(dto.lake_level_m)
	material.set_shader_parameter("lake_level",lake_level)
	material.set_shader_parameter("shore",shore_kind(dto))
	_show_forest(dto)
	if not is_equal_approx(_water_level,lake_level):
		_build_water()
	if _marker_snapshot() != _factory_snapshot:
		_build_markers()

func _mat(color: Color) -> StandardMaterial3D:
	var mat := StandardMaterial3D.new()
	mat.albedo_color = color
	mat.roughness = 0.85
	return mat

func _box(at: Vector3, size: Vector3, color: Color) -> void:
	var instance := MeshInstance3D.new()
	var mesh := BoxMesh.new()
	mesh.size = size
	instance.mesh = mesh
	instance.position = at
	instance.material_override = _mat(color)
	markers.add_child(instance)

func _label(at: Vector3, text: String, tint: Color, offset: Vector2 = Vector2.ZERO) -> void:
	var label := Label3D.new()
	label.text = text
	label.font = FONT
	label.font_size = 26
	label.outline_size = 8
	label.modulate = tint
	label.no_depth_test = true
	label.fixed_size = true
	label.pixel_size = 0.001
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.position = at
	label.offset = offset
	markers.add_child(label)

func _build_markers() -> void:
	_factory_snapshot = _marker_snapshot()
	for node in markers.get_children():
		markers.remove_child(node)
		node.free()
	# Rivers use public paths. Width is cartographic, not an inferred discharge.
	var river_mesh := SurfaceTool.new()
	river_mesh.begin(Mesh.PRIMITIVE_TRIANGLES)
	var river_vertices := 0
	for river in data.rivers:
		var path: Array = river.path
		for i in range(path.size()-1):
			var a2: Vector2 = path[i]
			var b2: Vector2 = path[i+1]
			if height_at(a2.x,a2.y,false)<=lake_level and height_at(b2.x,b2.y,false)<=lake_level:
				continue
			var offset := (b2-a2).orthogonal().normalized() * 17.0
			var points: Array[Vector3] = []
			for p in [a2+offset,b2+offset,a2-offset,b2-offset]:
				points.append(Vector3(p.x,maxf(lake_level,height_at(p.x,p.y,false))+1.0,p.y))
			for j in [0,1,2,1,3,2]:
				river_mesh.add_vertex(points[j])
				river_vertices += 1
	if river_vertices > 0:
		river_mesh.generate_normals()
		var river := MeshInstance3D.new()
		river.mesh = river_mesh.commit()
		var mat := _mat(Color("438b99"))
		mat.cull_mode = BaseMaterial3D.CULL_DISABLED
		river.material_override = mat
		markers.add_child(river)
	_build_intake()
	var rng := RandomNumberGenerator.new()
	rng.seed = 8191
	for city in data.cities:
		var center := Vector2(city.x_m,city.z_m)
		var mm := MultiMesh.new()
		mm.transform_format = MultiMesh.TRANSFORM_3D
		var building := BoxMesh.new()
		building.size = Vector3.ONE
		mm.mesh = building
		mm.instance_count = 240 if not low_quality else 120
		var instance := MultiMeshInstance3D.new()
		instance.multimesh = mm
		instance.material_override = _mat(Color("9c8870"))
		markers.add_child(instance)
		for i in range(mm.instance_count):
			var p := center + Vector2(rng.randf_range(-480,480),rng.randf_range(-480,480))
			var h := rng.randf_range(6,24)
			var scale := Vector3(rng.randf_range(10,30),h,rng.randf_range(12,32))
			mm.set_instance_transform(i,Transform3D(Basis.IDENTITY.scaled(scale),Vector3(p.x,height_at(p.x,p.y)+h*0.5,p.y)))
		_label(Vector3(center.x,height_at(center.x,center.y)+70,center.y),tr("region_world.build_markers.label") % [RegionWorkspace.city_name(), Bar.grouped(str(int(city.population)))],Color("f0d19c"),Vector2(0,24))
	for site in data.sites:
		if _regional_factory_at(Vector2(float(site.x_m), float(site.z_m))): continue
		if int(site.id)==2 and data.facility_marker.is_finite():
			continue # The pilot site's model/label is the M8/M9 facility below.
		var at := Vector3(site.x_m,height_at(site.x_m,site.z_m),site.z_m)
		_box(at+Vector3.UP*10,Vector3(38,20,28),Color("a6ae9c"))
		_label(at+Vector3.UP*60,str(SITE_NAMES.get(site.kind,tr("region_world.build_markers.label_2"))),Color("a4d5cd"))
	for facility in data.facilities:
		if _regional_factory_at(Vector2(float(facility.x_m), float(facility.z_m))): continue
		if int(facility.id)==1 and int(facility.site_id)==2:
			continue
		var at := Vector3(facility.x_m,height_at(facility.x_m,facility.z_m),facility.z_m)
		_box(at+Vector3.UP*6,Vector3(18,12,18),Color("859996"))
		_label(at+Vector3.UP*30,tr("region_world.build_markers.label_3") % facility.id,Color("a4d5cd"))
	for factory: Dictionary in data.get("regional_factories", []):
		var at := Vector3(float(factory.x_m), height_at(float(factory.x_m), float(factory.z_m)), float(factory.z_m))
		_box(at+Vector3.UP*4, Vector3(120, 8, 100), Color("474337"))
		_box(at+Vector3.UP*20, Vector3(50, 40, 32), Color("859996"))
		_box(at+Vector3(35, 30, 0), Vector3(12, 60, 12), Color("9a775b"))
		# CH1c-2: a lead-chamber works reads 「鉛室法」.
		var code: Variant = factory.get("method_code", factory.get("method"))
		var method_label := tr("RUST_INDUSTRY_ROUTE_SALTWORKS") if code == "saltworks" else (tr("RUST_INDUSTRY_ROUTE_LEAD_CHAMBER") if code == "lead_chamber" else (tr("region_world.build_markers.label_5") if code in ["solvay", "ammonia"] else tr("region_world.build_markers.label_6")))
		_label(at+Vector3.UP*80, tr("region_world.build_markers.label_4") + method_label, Color("63e2cc"))
	_build_great_work()
	# Location is the saved Rust facility; local operating contents stay in M8/M9.
	var p: Vector2 = data.facility_marker
	if not p.is_finite():
		site_position = Vector3.INF
		return
	site_position = Vector3(p.x,height_at(p.x,p.y),p.y)
	_box(site_position+Vector3(0,1,0),Vector3(210,2,300),Color("474337"))
	_box(site_position+Vector3(25,12,0),Vector3(36,24,22),Color("9a775b"))
	_box(site_position+Vector3(-20,3,40),Vector3(46,6,28),Color("9aa3a2"))
	for dx in [-45,0,45]:
		var tank := MeshInstance3D.new()
		var cylinder := CylinderMesh.new()
		cylinder.top_radius = 10
		cylinder.bottom_radius = 10
		cylinder.height = 18
		tank.mesh = cylinder
		tank.position = site_position+Vector3(dx,10,-60)
		tank.material_override = _mat(Color("748d8e"))
		markers.add_child(tank)
	_label(site_position+Vector3.UP*45,tr("region_world.build_markers.label_7"),Color("63e2cc"),Vector2(0,24))

## FIX14: the town's water intake: a blue dot beside the river with a short
## line to it.
func _build_intake() -> void:
	intake_site = Vector3.INF
	var intake: Dictionary = data.get("intake", {})
	if intake.is_empty():
		return
	var at: Vector2 = intake.position
	var flow: Vector2 = intake.downstream - at
	var side := flow.orthogonal().normalized() if flow.length() > 0.01 else Vector2.UP
	if not data.cities.is_empty() and side.dot(Vector2(float(data.cities[0].x_m), float(data.cities[0].z_m)) - at) < 0.0:
		side = -side
	var beside := at + side * 260.0
	var river := Vector3(at.x, maxf(lake_level, height_at(at.x, at.y)) + 8.0, at.y)
	var dot := Vector3(beside.x, maxf(lake_level, height_at(beside.x, beside.y)) + 30.0, beside.y)
	var line := MeshInstance3D.new()
	var mesh := BoxMesh.new()
	mesh.size = Vector3(24, 6, river.distance_to(dot))
	line.mesh = mesh
	var material_line := _mat(INTAKE)
	material_line.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	line.material_override = material_line
	line.transform = Transform3D(Basis.looking_at(dot - river, Vector3.UP), (river + dot) * 0.5)
	line.name = "TownIntakeLine"
	markers.add_child(line)
	_label(dot, "●", INTAKE)
	(markers.get_child(markers.get_child_count() - 1) as Label3D).font_size = 18
	intake_site = dot


## The intake under a click: on its dot or on the river end of its line.
func intake_hit(position: Vector2) -> bool:
	if not intake_site.is_finite():
		return false
	var at: Vector2 = data.intake.position
	for point: Vector3 in [intake_site, Vector3(at.x, height_at(at.x, at.y), at.y)]:
		if not camera.is_position_behind(point) and camera.unproject_position(point).distance_to(position) < 12.0:
			return true
	return false


## What the markers were built from.
func _marker_snapshot() -> String:
	return JSON.stringify([data.get("regional_factories", []), _great_work(), str(data.get("intake", {}))])


## PH1d: the building of the chosen great work when it stands in this region:
## stage 0 scaffold, 1 half built, 2 complete; `sign` for 3 days after.
func _great_work() -> Dictionary:
	var source := get_node_or_null("/root/SandboxWorkspace")
	if source == null or not bool(source.get("active")) or source.get("session") == null or not source.session.has_method("great_work_summary"):
		return {}
	var summary: Dictionary = source.session.call("great_work_summary")
	if summary.get("selected") == null or int(summary.region) != int(data.get("region", 1)):
		return {}
	var done: bool = summary.completed_day != null
	var stage := 2 if done else (1 if float(summary.progress) >= 1.0 / 3.0 else 0)
	return {"key": str(summary.selected), "stage": stage,
		"sign": done and int(summary.today) - int(summary.completed_day) < 3}


func _build_great_work() -> void:
	var work := _great_work()
	if work.is_empty() or data.cities.is_empty():
		return
	# Beside the city's houses, on dry land.
	var city := Vector2(float(data.cities[0].x_m), float(data.cities[0].z_m))
	var place := city + Vector2(720, 0)
	for offset: Vector2 in [Vector2(720, 0), Vector2(0, 720), Vector2(-720, 0), Vector2(0, -720)]:
		var at := city + offset
		if at.x > 150 and at.y > 150 and at.x < extent - 150 and at.y < extent - 150 and height_at(at.x, at.y, false) > lake_level + 1.0:
			place = at
			break
	var base := Vector3(place.x, height_at(place.x, place.y), place.y)
	var stage := int(work.stage)
	var top := 0.0
	match str(work.key):
		"p1_waterworks", "p2_iron_bridge":
			top = _arches(base, stage, Color("A8A296") if str(work.key) == "p1_waterworks" else Color("5d6670"))
		"p1_infirmary", "p2_town_sanitation":
			top = _courtyard(base, stage)
		_:
			top = _storehouse(base, stage)
	_label(base + Vector3.UP * (top + 30), load("res://scripts/great_works_text.gd").work_name(str(work.key)), Color("f0d19c"))
	if bool(work.sign):
		_label(base + Vector3.UP * (top + 30), "✓", Color("7CDB5A"), Vector2(0, 40))


## Wooden posts along a `width` × `depth` footprint, with two rows of beams.
func _scaffold(base: Vector3, width: float, depth: float, height: float) -> void:
	var wood := Color("8A6A48")
	for i in range(5):
		var x := -width * 0.5 + width * i / 4.0
		for z: float in [-depth * 0.5, depth * 0.5]:
			_box(base + Vector3(x, height * 0.5, z), Vector3(5, height, 5), wood)
	for y: float in [height * 0.55, height]:
		for z: float in [-depth * 0.5, depth * 0.5]:
			_box(base + Vector3(0, y, z), Vector3(width + 5, 4, 4), wood)
		for x: float in [-width * 0.5, width * 0.5]:
			_box(base + Vector3(x, y, 0), Vector3(4, 4, depth + 5), wood)


## A long storehouse with a gabled roof.
func _storehouse(base: Vector3, stage: int) -> float:
	_box(base + Vector3.UP, Vector3(240, 2, 110), Color("6b6658"))
	if stage < 2:
		_scaffold(base, 228, 98, 46)
	if stage == 0:
		return 46.0
	var height := 40.0 if stage == 2 else 20.0
	_box(base + Vector3.UP * (height * 0.5), Vector3(210, height, 80), Color("A8A296"))
	if stage < 2:
		return 46.0
	for side: float in [-1.0, 1.0]:
		_box(base + Vector3(0, 52, side * 21), Vector3(222, 5, 50), Color("6E4A3A"))
		(markers.get_child(markers.get_child_count() - 1) as Node3D).rotation.x = side * 0.52
	_box(base + Vector3(0, 66, 0), Vector3(224, 6, 6), Color("6E4A3A"))
	return 70.0


## A row of arches carrying a deck (the aqueduct, the bridge).
func _arches(base: Vector3, stage: int, colour: Color) -> float:
	var height := 56.0
	if stage < 2:
		_scaffold(base, 300, 44, height + 8)
	var pier := height * (0.0 if stage == 0 else (0.5 if stage == 1 else 1.0))
	for i in range(6):
		var x := -150.0 + 60.0 * i
		if stage == 0:
			_box(base + Vector3(x, 4, 0), Vector3(20, 8, 30), colour)
			continue
		_box(base + Vector3(x, pier * 0.5, 0), Vector3(16, pier, 28), colour)
	if stage < 2:
		return height + 8.0
	for i in range(5):
		var x := -120.0 + 60.0 * i
		for part: Array in [[-17.0, 44.0, 0.65], [0.0, 52.0, 0.0], [17.0, 44.0, -0.65]]:
			_box(base + Vector3(x + part[0], part[1], 0), Vector3(22, 8, 26), colour)
			(markers.get_child(markers.get_child_count() - 1) as Node3D).rotation.z = part[2]
	_box(base + Vector3(0, height + 3, 0), Vector3(324, 8, 32), colour)
	return height + 8.0


## Low wings around a courtyard (the infirmary, the bath house).
func _courtyard(base: Vector3, stage: int) -> float:
	_box(base + Vector3.UP, Vector3(190, 2, 170), Color("6b6658"))
	if stage < 2:
		_scaffold(base, 176, 156, 36)
	if stage == 0:
		return 36.0
	var height := 28.0 if stage == 2 else 14.0
	for wing: Array in [[Vector3(0, 0, -58), Vector3(164, 1, 36)], [Vector3(0, 0, 58), Vector3(164, 1, 36)],
			[Vector3(-64, 0, 0), Vector3(36, 1, 80)], [Vector3(64, 0, 0), Vector3(36, 1, 80)]]:
		var size: Vector3 = wing[1]
		_box(base + wing[0] + Vector3.UP * (height * 0.5), Vector3(size.x, height, size.z), Color("A8A296"))
		if stage == 2:
			_box(base + wing[0] + Vector3.UP * (height + 4), Vector3(size.x + 8, 8, size.z + 8), Color("6E4A3A"))
	return 36.0


func focus_facility() -> void:
	if not site_position.is_finite(): return
	camera.focus = site_position
	camera.distance = 950
	camera.pitch = deg_to_rad(35)
	camera.yaw = 0.5
	camera.update_pose()
	update_lod()

func _regional_factory_at(pos: Vector2) -> bool:
	for factory: Dictionary in data.get("regional_factories", []):
		if pos.distance_to(Vector2(float(factory.x_m), float(factory.z_m))) < 1.0: return true
	return false

func pick(position: Vector2) -> Vector2:
	var origin := camera.project_ray_origin(position)
	var direction := camera.project_ray_normal(position)
	var last := origin
	# Bounded raymarch followed by bisection; picks visual terrain only.
	for i in range(1,241):
		var at := origin + direction * (camera.far * i / 240.0)
		if at.x >= 0 and at.z >= 0 and at.x <= extent and at.z <= extent and at.y <= maxf(lake_level,height_at(at.x,at.z)):
			for j in range(18):
				var mid := (last+at)*0.5
				if mid.y > maxf(lake_level,height_at(mid.x,mid.z)):
					last = mid
				else:
					at = mid
			return Vector2(at.x,at.z)
		last = at
	return Vector2(-1,-1)

func facility_hit(position: Vector2) -> bool:
	return site_position.is_finite() and not camera.is_position_behind(site_position) and camera.unproject_position(site_position+Vector3.UP*30).distance_to(position)<30
