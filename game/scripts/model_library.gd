extends RefCounted
## 地域の造形はここで一度だけ読み、パーツの色を頂点に移す。
## 1 種 1 サーフェス。町と森はそのまま MultiMesh で共有できる。

const SITES := {"CentralLaboratory": "academy", "FieldStation": "field_station"}
const FACTORIES := {
	"ammonia": "soda_ammonia", "solvay": "soda_ammonia",
	"sulfate": "soda_sulfate", "lead_chamber": "lead_chamber", "saltworks": "saltworks"
}
# 採掘所と、模型のある WorksKind。ほかの種類は模型ができてから足す。
const STANDING := {"mine": "mine", "logging_camp": "logging_camp"}
const HOUSES := ["house", "townhouse", "kilnhouse"]
const TREES := ["fan_tree", "spire_tree"]
# 同じ GLB から小さな部品だけを省いた遠景用のインデックスを作る。
const SILHOUETTE := ["foot", "walls", "lower", "upper", "wall", "shade",
	"eaves", "roof", "vent", "cap"]

static var _meshes: Dictionary[String, ArrayMesh] = {}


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
