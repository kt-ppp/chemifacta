extends RefCounted
## 地域の造形はここで一度だけ読み、パーツの色を頂点に移す。
## 1 種 1 サーフェス。町と森はそのまま MultiMesh で共有できる。

const SITES := {"CentralLaboratory": "academy", "FieldStation": "field_station"}
const FACTORIES := {
	"ammonia": "soda_ammonia", "solvay": "soda_ammonia",
	"sulfate": "soda_sulfate", "lead_chamber": "lead_chamber", "saltworks": "saltworks"
}
# 採掘所と WorksKind。
const STANDING := {
	"mine": "mine", "logging_camp": "logging_camp",
	"charcoal_kiln": "charcoal_kiln",
	"coke_ovens": "coke_ovens",
	"blast_furnace": "blast_furnace",
	"glassworks": "glassworks",
	"lime_kiln": "lime_kiln",
	"porcelain_kiln": "porcelain_kiln",
	"soap_works": "soap_works",
	"superphosphate_works": "superphosphate_works",
	"ammonium_sulfate_works": "ammonium_sulfate_works",
	"power_house": "power_house",
	"chlor_alkali_works": "chlor_alkali_works",
	"ammonia_works": "ammonia_works",
	"nitric_works": "nitric_works",
	"shale_retort_works": "shale_retort_works",
	"refinery": "refinery",
	"tar_distillery": "tar_distillery",
	"alizarin_works": "alizarin_works",
	"rubber_works": "rubber_works",
	"powder_magazine": "powder_magazine",
	"wood_distillery": "wood_distillery",
	"formalin_works": "formalin_works",
	"tar_phenol_works": "tar_phenol_works",
	"synthetic_phenol_works": "synthetic_phenol_works",
	"phenolic_resin_works": "phenolic_resin_works",
	"casein_plastic_works": "casein_plastic_works",
	"starch_sugar_works": "starch_sugar_works",
	"alcohol_distillery": "alcohol_distillery",
	"vinegar_works": "vinegar_works",
	"pharma_works": "pharma_works",
	"solvent_works": "solvent_works",
	"sugar_refinery": "sugar_refinery",
	"accumulator_works": "accumulator_works",
	"photo_works": "photo_works",
	"silicon_furnace_works": "silicon_furnace_works",
	"chlorosilane_works": "chlorosilane_works",
	"pulp_mill": "pulp_mill",
	"carbon_disulfide_works": "carbon_disulfide_works",
	"viscose_works": "viscose_works",
	"cuprammonium_works": "cuprammonium_works",
	"wet_copper_works": "wet_copper_works",
	"fire_refinery": "fire_refinery",
	"electrolytic_refinery": "electrolytic_refinery",
	"lead_reverberatory_works": "lead_reverberatory_works",
	"zinc_smelter_works": "zinc_smelter_works",
	"tin_smelter_works": "tin_smelter_works",
	"bronze_foundry": "bronze_foundry",
	"tinplate_works": "tinplate_works",
	"mercury_works": "mercury_works",
	"silver_patio_works": "silver_patio_works",
	"uranium_works": "uranium_works",
	"monazite_works": "monazite_works",
	"radium_room": "radium_room",
	"lead_blast_furnace_works": "lead_blast_furnace_works",
	"copper_smelter_works": "copper_smelter_works",
	"silver_refinery": "silver_refinery",
	"aluminium_works": "aluminium_works",
	"alumina_works": "alumina_works",
	"anode_works": "anode_works",
	"fluoride_works": "fluoride_works",
	"glue_works": "glue_works",
	"preserving_works": "preserving_works",
}
const HOUSES := ["house", "townhouse", "kilnhouse"]
const TREES := ["fan_tree", "spire_tree"]
# 同じ GLB から小さな部品だけを省いた遠景用のインデックスを作る。
const SILHOUETTE := ["foot", "walls", "lower", "upper", "wall", "shade",
	"eaves", "roof", "vent", "cap"]

static var _meshes: Dictionary[String, ArrayMesh] = {}


## 地図上だけで敷地を分ける。採掘所・工場の公開順で、空いていれば元の位置を使う。
static func standing_layout(items: Array, reserved: Dictionary, extent: float) -> Dictionary[Vector2, String]:
	var layout: Dictionary[Vector2, String] = {}
	var occupied: Array[Rect2] = []
	for center: Vector2 in reserved:
		occupied.append(Rect2(center, Vector2.ZERO).grow(reserved[center]))
	for item: Dictionary in items:
		if not STANDING.has(item.kind):
			continue
		var id: String = STANDING[item.kind]
		var size := mesh(id).get_aabb().size
		var half := Vector2(size.x, size.z) * 0.5
		var origin := Vector2(item.x_m, item.z_m).clamp(half, Vector2.ONE * extent - half)
		var point := _free_plot(origin, half, occupied, extent)
		layout[point] = id
		occupied.append(Rect2(point - half, half * 2).grow(4.0))
	return layout


## 最大 64 × 44 m の模型に通路を加え、同じ地点から外へ渦巻き状に探す。
static func _free_plot(origin: Vector2, half: Vector2, occupied: Array[Rect2], extent: float) -> Vector2:
	var offset := Vector2.ZERO
	var direction := Vector2.RIGHT
	var steps := 1
	var land := Rect2(Vector2.ZERO, Vector2.ONE * extent)
	while steps <= 2 * ceili(extent / 52.0) + 2:
		for side in 2:
			for step in steps:
				var p := origin + offset * Vector2(72, 52)
				var plot := Rect2(p - half, half * 2)
				if land.encloses(plot) and not occupied.any(plot.intersects):
					return p
				offset += direction
			direction = Vector2(-direction.y, direction.x)
		steps += 1
	return origin


## 大事業の GLB は foot* が着工時、body* が途中で加わる部材。完成時は全て使う。
static func mesh(id: String, stage: int = 2) -> ArrayMesh:
	var key := id if stage == 2 else "%s:%d" % [id, stage]
	if _meshes.has(key):
		return _meshes[key]
	var scene := load("res://assets/models/%s.glb" % id) as PackedScene
	if scene == null:
		return null
	var root := scene.instantiate() as Node3D
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = PackedVector3Array()
	arrays[Mesh.ARRAY_NORMAL] = PackedVector3Array()
	arrays[Mesh.ARRAY_COLOR] = PackedColorArray()
	arrays[Mesh.ARRAY_INDEX] = PackedInt32Array()
	var far_indices := PackedInt32Array()
	_append(root, Transform3D.IDENTITY, arrays, far_indices, stage)
	root.free()
	var result := ArrayMesh.new()
	var lods := {}
	if id in HOUSES and not far_indices.is_empty():
		lods[1.25] = far_indices
	result.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], lods)
	result.resource_name = id
	_meshes[key] = result
	return result


## PERF4c で共有するのは形状だけ。表示色の設定は各画面に持たせる。
static func material() -> StandardMaterial3D:
	var finish := StandardMaterial3D.new()
	finish.vertex_color_use_as_albedo = true
	finish.vertex_color_is_srgb = true
	finish.roughness = 0.83
	return finish


static func _append(node: Node3D, parent: Transform3D, arrays: Array, far_indices: PackedInt32Array, stage: int) -> void:
	var pose := parent * node.transform
	if node is MeshInstance3D and node.mesh != null:
		if stage < 2 and not node.name.begins_with("foot") and not (stage == 1 and node.name.begins_with("body")):
			return
		var normal_basis := pose.basis.inverse().transposed()
		for i in node.mesh.get_surface_count():
			var source: Array = node.mesh.surface_get_arrays(i)
			var mat := node.get_active_material(i) as BaseMaterial3D
			var color := mat.albedo_color if mat != null else Color.WHITE
			var offset: int = arrays[Mesh.ARRAY_VERTEX].size()
			for v: Vector3 in source[Mesh.ARRAY_VERTEX]:
				arrays[Mesh.ARRAY_VERTEX].append(pose * v)
				arrays[Mesh.ARRAY_COLOR].append(color)
			for n: Vector3 in source[Mesh.ARRAY_NORMAL]:
				arrays[Mesh.ARRAY_NORMAL].append((normal_basis * n).normalized())
			var first: int = arrays[Mesh.ARRAY_INDEX].size()
			if source[Mesh.ARRAY_INDEX] == null:
				for j in source[Mesh.ARRAY_VERTEX].size():
					arrays[Mesh.ARRAY_INDEX].append(offset + j)
			else:
				for j: int in source[Mesh.ARRAY_INDEX]:
					arrays[Mesh.ARRAY_INDEX].append(offset + j)
			if str(node.name) in SILHOUETTE:
				far_indices.append_array(arrays[Mesh.ARRAY_INDEX].slice(first))
	for child in node.get_children():
		if child is Node3D:
			_append(child, pose, arrays, far_indices, stage)
