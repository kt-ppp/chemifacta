## PERF4c (docs/perf/PERF4.md 7): the engine drops a compiled shader with the
## last material that uses it, and a screen's materials go with the screen, so
## each visit compiled them again in its first 3D frame (about 0.25 s).
## The materials of a world's last visit are held here until its next one ends.
## They are only held, never used again: no old value can be shown.
extends RefCounted

static var _kept: Dictionary = {}


static func keep(key: String, world: Node) -> void:
	var found: Dictionary = {}
	for node: GeometryInstance3D in world.find_children("*", "GeometryInstance3D", true, false):
		_add(found, node.material_override)
		_add(found, node.material_overlay)
		var mesh: Mesh = null
		if node is MeshInstance3D:
			mesh = node.mesh
			for index in node.get_surface_override_material_count():
				_add(found, node.get_surface_override_material(index))
		elif node is MultiMeshInstance3D and node.multimesh != null:
			mesh = node.multimesh.mesh
		if mesh != null:
			for index in mesh.get_surface_count():
				_add(found, mesh.surface_get_material(index))
	if not found.is_empty():
		_kept[key] = found.keys()


static func count(key: String) -> int:
	return (_kept.get(key, []) as Array).size()


static func _add(found: Dictionary, material: Material) -> void:
	if material != null:
		found[material] = true
