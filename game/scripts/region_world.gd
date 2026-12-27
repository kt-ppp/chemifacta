extends Node3D
## Presentation only. Never generates/changes authoritative terrain or inventory.
const Models = preload("res://scripts/model_library.gd")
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
var _intake_line: MeshInstance3D
var _intake_hut := Vector3.INF
var water: MeshInstance3D
var _margin: MeshInstance3D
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
var _woods: Dictionary[Vector2i, Node3D] = {}
var _channels := PackedByteArray()
static var _grain: Texture2D
var _reserved: Dictionary = {}
var _model_material := Models.material()
var _label_font := FontVariation.new()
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
	_label_font.base_font = FONT
	_label_font.variation_embolden = 0.65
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
	atmosphere.ground_bottom_color = Color("516875")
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
	# One seamless octave stack, sampled at several scales by both surfaces.
	if _grain == null:
		var noise := FastNoiseLite.new()
		noise.seed = 3721
		noise.frequency = 0.068
		noise.fractal_octaves = 5
		var tile := noise.get_seamless_image(256, 256)
		tile.generate_mipmaps()
		_grain = ImageTexture.create_from_image(tile)
	material.set_shader_parameter("grain", _grain)
	material.set_shader_parameter("lightweight", lightweight)
	material.set_shader_parameter("spacing", spacing)
	material.set_shader_parameter("forest_extent", extent)
	var grid := Image.create_from_data(side, side, false, Image.FORMAT_RF, heights.to_byte_array())
	material.set_shader_parameter("elevations", ImageTexture.create_from_image(grid))
	_build_channels()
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
			# Keep model shadows, avoid terrain self-shadow bands at shallow angles.
			instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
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
	_build_margin()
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
	# Derive the slope from neighbouring vertices. Only the outermost row
	# of each chunk needs samples outside its own array.
	var stride := segments + 1
	for z in stride:
		for x in stride:
			var i := z * stride + x
			var p := vertices[i]
			var west := vertices[i-1].y if x > 0 else height_at(p.x-step, p.z)
			var east := vertices[i+1].y if x < segments else height_at(p.x+step, p.z)
			var north := vertices[i-stride].y if z > 0 else height_at(p.x, p.z-step)
			var south := vertices[i+stride].y if z < segments else height_at(p.x, p.z+step)
			normals.append(Vector3(west-east, 2.0*step, north-south).normalized())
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
		for start in [a, b]:
			var p := vertices[start]
			var outside := minf(p.x, p.z) <= 0 or maxf(p.x, p.z) >= extent
			p.y = -110.0 if outside else p.y - 80.0
			vertices.append(p)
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
	_update_woods()
	_update_intake_line()
	_last_camera = camera.position
	_last_distance = camera.distance

func _process(_delta: float) -> void:
	if not chunks.is_empty() and (camera.position.distance_squared_to(_last_camera)>40000 or absf(camera.distance-_last_distance)>100):
		update_lod()
	if camera != null:
		# Same near clarity / distant blue atmosphere as M8.1, scaled to region.
		environment.fog_depth_begin = maxf(2500,camera.distance*0.6)
		environment.fog_depth_end = maxf(22000,camera.distance*2.8)

## A non-interactive backing sheet beneath the relief, visible beyond its edges.
func _build_margin() -> void:
	if _margin == null:
		_margin = MeshInstance3D.new()
		_margin.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(_margin)
	var plane := PlaneMesh.new()
	plane.size = Vector2.ONE * (extent + 200000.0)
	_margin.mesh = plane
	_margin.position = Vector3(extent * 0.5, -100.0, extent * 0.5)
	var mat := ShaderMaterial.new()
	mat.shader = preload("res://assets/shaders/region_margin.gdshader")
	mat.set_shader_parameter("grain", _grain)
	mat.set_shader_parameter("extent", extent)
	mat.render_priority = 1
	_margin.material_override = mat


func _build_water() -> void:
	if water != null:
		remove_child(water)
		water.free()
	# One level surface. The shader reads the same public heights as the
	# ground, so a change in triangle size cannot punch holes in the shallows.
	var lo := Vector2i(side, side)
	var hi := Vector2i(-1, -1)
	for i in heights.size():
		if heights[i] <= lake_level:
			@warning_ignore("integer_division")
			var cell := Vector2i(i % side, i / side)
			lo = lo.min(cell)
			hi = hi.max(cell)
	water = MeshInstance3D.new()
	water.name = "LakeSurface"
	if hi.x >= 0:
		lo = (lo - Vector2i.ONE).max(Vector2i.ZERO)
		hi = (hi + Vector2i.ONE).min(Vector2i.ONE * (side - 1))
		var surface := PlaneMesh.new()
		surface.size = Vector2(hi - lo) * spacing
		water.mesh = surface
		var center := Vector2(hi + lo) * spacing * 0.5
		water.position = Vector3(center.x, lake_level, center.y)
	var mat := ShaderMaterial.new()
	mat.shader = preload("res://assets/shaders/region_water.gdshader")
	for key in ["grain", "elevations", "spacing", "lake_level", "shore"]:
		mat.set_shader_parameter(key, material.get_shader_parameter(key))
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
	var grid := Image.create_from_data(side, side, false, Image.FORMAT_R8, shares)
	var image := grid.get_region(Rect2i(0, 0, side - 1, side - 1))
	image.generate_mipmaps()
	material.set_shader_parameter("forest_mask",ImageTexture.create_from_image(image))

func update_public_state(dto: Dictionary) -> void:
	data = dto
	lake_level = float(dto.lake_level_m)
	material.set_shader_parameter("lake_level",lake_level)
	material.set_shader_parameter("shore",shore_kind(dto))
	_show_forest(dto)
	if not is_equal_approx(_water_level,lake_level):
		_build_water()
	else:
		water.material_override.set_shader_parameter("shore", shore_kind(dto))
	if _marker_snapshot() != _factory_snapshot:
		_build_markers()
		_update_woods()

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
	label.font = _label_font
	label.font_size = 27
	label.outline_size = 7
	label.outline_modulate = Color("14242d")
	label.modulate = tint if tint == INTAKE else tint.lightened(0.28)
	label.no_depth_test = true
	label.shaded = false
	label.fixed_size = true
	label.pixel_size = 0.001
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.position = at
	# At regional scale the intake dot may sit directly over the town
	# and its site. Leave it a line of its own without moving any target.
	if tint != INTAKE and intake_site.is_finite() and at.distance_to(intake_site) < 1000.0:
		offset.y += 28.0
	label.offset = offset * 1.28
	markers.add_child(label)

## Match the near terrain triangles, including their diagonal. height_at()
## alone is bilinear, and can leave objects in mid-air between grid points.
func _surface_y(p: Vector2) -> float:
	var step := extent / (160.0 if low_quality else 320.0)
	var origin := (p / step).floor() * step
	var f := (p - origin) / step
	var left := height_at(origin.x, origin.y + step)
	var right := height_at(origin.x + step, origin.y)
	if f.x + f.y <= 1.0:
		return height_at(origin.x, origin.y) * (1.0 - f.x - f.y) + f.x * right + f.y * left
	return height_at(origin.x + step, origin.y + step) * (f.x + f.y - 1.0) + (1.0 - f.x) * left + (1.0 - f.y) * right


func _foundation(p: Vector2, half_size: Vector2) -> float:
	var high := _surface_y(p)
	for corner in [Vector2.ONE, Vector2(-1, 1), Vector2(1, -1), -Vector2.ONE]:
		high = maxf(high, _surface_y(p + corner * half_size))
	return high + 0.35


func _place(id: String, p: Vector2) -> void:
	var node := MeshInstance3D.new()
	node.mesh = Models.mesh(id)
	node.material_override = _model_material
	var size := node.mesh.get_aabb().size
	# The city anchor can also be a river endpoint. Keep the masonry plinth.
	var top := _foundation(p, Vector2(size.x, size.z) * 0.5)
	node.position = Vector3(p.x, maxf(top, height_at(p.x, p.y, false) + 1.6), p.y)
	markers.add_child(node)


func _batch(parent: Node3D, id: String, poses: Array) -> void:
	if poses.is_empty():
		return
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.use_colors = true
	mm.mesh = Models.mesh(id)
	mm.instance_count = poses.size()
	for i in poses.size():
		var pose: Transform3D = poses[i]
		mm.set_instance_transform(i, pose)
		var tone := 0.66 + 0.34 * fposmod(pose.origin.x, 7.0) / 7.0
		mm.set_instance_color(i, Color(tone, tone, tone))
	var node := MultiMeshInstance3D.new()
	node.multimesh = mm
	node.material_override = _model_material
	parent.add_child(node)


## Each public path step is one cardinal grid edge. RGBA records the
## -X, -Z, +X, +Z arms at each end, including every branch at confluences.
## Repeated downstream paths are idempotent. The water is shaded directly
## on the visible terrain triangles, at every LOD.
func _build_channels() -> void:
	_channels = PackedByteArray()
	_channels.resize(side * side * 4)
	for river in data.rivers:
		var path: Array = river.path
		for i in range(1, path.size()):
			var a := Vector2i((path[i - 1] / spacing).round())
			var b := Vector2i((path[i] / spacing).round())
			var arm := 0 if a.x != b.x else 1
			if a.x < b.x or a.y < b.y:
				arm += 2
			_channels[(a.y * side + a.x) * 4 + arm] = 255
			_channels[(b.y * side + b.x) * 4 + (arm ^ 2)] = 255
	var image := Image.create_from_data(side, side, false, Image.FORMAT_RGBA8, _channels)
	material.set_shader_parameter("channels", ImageTexture.create_from_image(image))


## Same distance to a straight, junction or rounded bend as in region_ground.
func _channel_distance(p: Vector2) -> float:
	var cell := (p / spacing).round()
	var i := (int(cell.y) * side + int(cell.x)) * 4
	var neg := Vector2(_channels[i], _channels[i + 1]) / 255.0
	var pos := Vector2(_channels[i + 2], _channels[i + 3]) / 255.0
	var q := p - cell * spacing
	if neg + pos == Vector2.ONE:
		var at: Vector2 = data.get("intake", {}).get("position", Vector2.INF)
		var r := 12.0 if (cell * spacing).distance_to(at) < 1.0 else spacing * 0.39
		var delta := Vector2.ONE * r - q * (pos - neg)
		return absf(delta.max(Vector2.ZERO).length() - r)
	if neg == Vector2.ZERO and pos == Vector2.ZERO:
		return INF
	var nearest := q.clamp(-neg * spacing, pos * spacing)
	return minf(q.distance_to(Vector2(nearest.x, 0)), q.distance_to(Vector2(0, nearest.y)))


func _clear(p: Vector2, radius: float) -> bool:
	if minf(p.x, p.y) < radius or maxf(p.x, p.y) > extent - radius:
		return false
	# 17 m half-width, up to 4.5 m of variation and 4.25 m of drift.
	if _channel_distance(p) < 26.0 + radius:
		return false
	for center: Vector2 in _reserved:
		if center.distance_to(p) < float(_reserved[center]) + radius:
			return false
	return true


## Four streets enter the central square. Leave small breaks between blocks.
func _town(center: Vector2) -> void:
	var rng := RandomNumberGenerator.new()
	rng.seed = hash([data.seed, center])
	var lots := [[], [], []]
	for ring in range(8):
		var r := 82.0 + 25.0 * ring
		var count := floori(TAU * r / 25.0)
		for i in count:
			var angle := TAU * (i + 0.38 * (ring % 2)) / count
			var direction := Vector2.from_angle(angle)
			var p := center + direction * (r + rng.randf_range(-0.9, 0.9))
			var kind := rng.randi_range(0, 2)
			var scale := rng.randf_range(0.91, 1.02)
			var height := rng.randf_range(0.88, 1.24)
			if minf(absf(p.x - center.x), absf(p.y - center.y)) < 18.0 or rng.randf() < 0.075:
				continue
			if (low_quality and ring >= 5) or not _clear(p, 13.0):
				continue
			var y := _surface_y(p)
			if y < lake_level + 2.0:
				continue
			var basis := Basis(Vector3.UP, -angle - PI / 2).scaled(Vector3(scale, height, scale))
			var top := _foundation(p, Vector2.ONE * 14.0)
			lots[kind].append(Transform3D(basis, Vector3(p.x, top, p.y)))
	for i in lots.size():
		_batch(markers, Models.HOUSES[i], lots[i])


## The distant forest is already in the ground shader. Keep only nearby
## cells, with a seed per cell so panning cannot change existing trees.
func _update_woods() -> void:
	var wanted := {}
	if not _forest.is_empty() and camera.distance < (1000.0 if low_quality else 1800.0):
		var center := Vector2i(Vector2(camera.focus.x, camera.focus.z) / spacing)
		var reach := 1 if low_quality else 2
		for z in range(maxi(0, center.y - reach), mini(side - 1, center.y + reach + 1)):
			for x in range(maxi(0, center.x - reach), mini(side - 1, center.x + reach + 1)):
				var share := _forest[z * side + x]
				if share > 0:
					wanted[Vector2i(x, z)] = share
	for cell: Vector2i in _woods.keys():
		if not wanted.has(cell):
			_woods[cell].free()
			_woods.erase(cell)
	for cell: Vector2i in wanted:
		if not _woods.has(cell):
			_grove(cell, wanted[cell])
		# Keep the close canopy and its shadows. Thin distant groves into
		# the existing forest mask without moving the remaining trees.
		var middle := (Vector2(cell) + Vector2.ONE * 0.5) * spacing
		var distance := camera.position.distance_to(Vector3(middle.x, _surface_y(middle), middle.y))
		var fraction := lerpf(1.0, 0.2, smoothstep(250.0, 640.0, distance))
		for node: MultiMeshInstance3D in _woods[cell].get_children():
			node.multimesh.visible_instance_count = roundi(node.multimesh.instance_count * fraction)
			node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON if distance < 420.0 else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF


func _grove(cell: Vector2i, share: int) -> void:
	var group := Node3D.new()
	markers.add_child(group)
	_woods[cell] = group
	var rng := RandomNumberGenerator.new()
	rng.seed = hash([data.seed, cell])
	var trees := [[], []]
	# Jittered plots keep trunks apart even across a cell boundary.
	var plots := maxi(1, roundi(spacing / 16.0))
	var density := share / (190.0 if low_quality else 95.0)
	for i in plots * plots:
		var jitter := Vector2(rng.randf(), rng.randf()) * 0.4 + Vector2.ONE * 0.3
		var plot := Vector2(i % plots, floori(float(i) / plots))
		var p := (Vector2(cell) + (plot + jitter) / plots) * spacing
		var size := rng.randf_range(0.65, 1.33)
		var yaw := rng.randf_range(-PI, PI)
		var kind := int(rng.randf() + 0.42 * detail.get_noise_2d(p.x, p.y) > 0.56)
		if rng.randf() >= density or not _clear(p, 10.0):
			continue
		var y := _surface_y(p)
		if y < lake_level + 3.0:
			continue
		var pose := Transform3D(Basis(Vector3.UP, yaw).scaled(Vector3.ONE * size), Vector3(p.x, y, p.y))
		trees[kind].append(pose)
	for i in trees.size():
		# A deterministic shuffle lets a prefix cover the whole cell.
		for j in range(trees[i].size() - 1, 0, -1):
			var k := rng.randi_range(0, j)
			var swap: Transform3D = trees[i][j]
			trees[i][j] = trees[i][k]
			trees[i][k] = swap
		_batch(group, Models.TREES[i], trees[i])


func _build_markers() -> void:
	_factory_snapshot = _marker_snapshot()
	for node in markers.get_children():
		markers.remove_child(node)
		node.free()
	_woods.clear()
	_reserved.clear()
	for site in data.sites:
		_reserved[Vector2(site.x_m, site.z_m)] = 60.0
	for factory in data.get("regional_factories", []):
		_reserved[Vector2(factory.x_m, factory.z_m)] = 60.0
	for standing: Dictionary in data.get("standing", []):
		if Models.STANDING.has(standing.kind):
			_reserved[Vector2(standing.x_m, standing.z_m)] = 45.0
	if not data.cities.is_empty():
		var city: Dictionary = data.cities[0]
		material.set_shader_parameter("town", Vector2(city.x_m, city.z_m))
	_build_intake()
	for city in data.cities:
		var center := Vector2(city.x_m, city.z_m)
		_town(center)
		_reserved[center] = 280.0
		_label(Vector3(center.x,height_at(center.x,center.y)+70,center.y),tr("region_world.build_markers.label") % [RegionWorkspace.city_name(), Bar.grouped(str(int(city.population)))],Color("f0d19c"),Vector2(0,24))
	for site in data.sites:
		if _regional_factory_at(Vector2(float(site.x_m), float(site.z_m))): continue
		if int(site.id)==2 and data.facility_marker.is_finite():
			continue # The pilot site's model/label is the M8/M9 facility below.
		var at := Vector3(site.x_m,height_at(site.x_m,site.z_m),site.z_m)
		if Models.SITES.has(site.kind):
			_place(Models.SITES[site.kind], Vector2(at.x, at.z))
		else:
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
		# CH1c-2: a lead-chamber works reads 「鉛室法」.
		var code: Variant = factory.get("method_code", factory.get("method"))
		if not Models.FACTORIES.has(code):
			_label(at + Vector3.UP * 80, SITE_NAMES.IndustrialPlant, Color("63e2cc"))
			continue
		_place(Models.FACTORIES[code], Vector2(at.x, at.z))
		var method_label := tr("RUST_INDUSTRY_ROUTE_SALTWORKS") if code == "saltworks" else (tr("RUST_INDUSTRY_ROUTE_LEAD_CHAMBER") if code == "lead_chamber" else (tr("region_world.build_markers.label_5") if code in ["solvay", "ammonia"] else tr("region_world.build_markers.label_6")))
		_label(at+Vector3.UP*80, tr("region_world.build_markers.label_4") + method_label, Color("63e2cc"))
	for standing: Dictionary in data.get("standing", []):
		if Models.STANDING.has(standing.kind):
			_place(Models.STANDING[standing.kind], Vector2(standing.x_m, standing.z_m))
	_build_great_work()
	# Location is the saved Rust facility; local operating contents stay in M8/M9.
	var p: Vector2 = data.facility_marker
	if not p.is_finite():
		site_position = Vector3.INF
		return
	site_position = Vector3(p.x,height_at(p.x,p.y),p.y)
	_place("pilot", p)
	_label(site_position+Vector3.UP*45,tr("region_world.build_markers.label_7"),Color("63e2cc"),Vector2(0,24))

## FIX14: the town's water intake: a blue dot beside the river with a short
## line to it.
func _build_intake() -> void:
	intake_site = Vector3.INF
	_intake_line = null
	var intake: Dictionary = data.get("intake", {})
	material.set_shader_parameter("intake", intake.get("position", Vector2(-1000,-1000)))
	if intake.is_empty():
		return
	var at: Vector2 = intake.position
	var flow: Vector2 = intake.downstream - at
	var side := flow.orthogonal().normalized() if flow.length() > 0.01 else Vector2.UP
	if not data.cities.is_empty() and side.dot(Vector2(float(data.cities[0].x_m), float(data.cities[0].z_m)) - at) < 0.0:
		side = -side
	var beside := at + side * 260.0
	var bank := at + side * 10.0
	var hut := MeshInstance3D.new()
	hut.mesh = Models.mesh("intake")
	hut.material_override = _model_material
	hut.position = Vector3(bank.x, maxf(lake_level, _surface_y(bank)), bank.y)
	hut.rotation.y = atan2(-side.x, -side.y)
	markers.add_child(hut)
	_reserved[bank] = 16.0
	_intake_hut = hut.position + Vector3.UP * 8.0
	var river := hut.position + Vector3(side.x * 10.0, 5.0, side.y * 10.0)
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
	line.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_intake_line = line
	_update_intake_line()
	markers.add_child(line)
	_label(dot, "●", INTAKE)
	(markers.get_child(markers.get_child_count() - 1) as Label3D).font_size = 18
	intake_site = dot


func _update_intake_line() -> void:
	if _intake_line != null:
		var width := clampf(camera.distance / 11500.0, 0.035, 1.0)
		_intake_line.scale = Vector3(width, width, 1.0)


## Both original click targets and the intake structure itself.
func intake_hit(position: Vector2) -> bool:
	if not intake_site.is_finite():
		return false
	var at: Vector2 = data.intake.position
	for point: Vector3 in [intake_site, _intake_hut, Vector3(at.x, height_at(at.x, at.y), at.y)]:
		if not camera.is_position_behind(point) and camera.unproject_position(point).distance_to(position) < 12.0:
			return true
	return false


## What the markers were built from.
func _marker_snapshot() -> String:
	# Daily stocks and operating figures do not change the models.
	var places := []
	for factory: Dictionary in data.get("regional_factories", []):
		places.append([factory.x_m, factory.z_m, factory.get("method_code", factory.get("method"))])
	return JSON.stringify([places, data.get("standing", []), data.sites, data.facilities, _great_work(), str(data.get("intake", {}))])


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
	_reserved[place] = 160.0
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
