extends "res://scripts/region_map.gd"
## Same public terrain projection as M10-G; overlay contains known routes only.
signal candidate_selected(id: int)
const LOW := Color("3BC4B0")
const HIGH := Color("E3769C")
var candidates: Array = []
var selected_id := -1
var best_id := -1
var minimum_cost := 0.0
var maximum_cost := 1.0
var label_hits: Array[Dictionary] = []
var flow_filter := "all"

func set_flow_filter(key: String) -> void:
	flow_filter = key
	queue_redraw()

func _map_rect() -> Rect2:
	var available := Vector2(maxf(size.x - 56, 0), maxf(size.y - 64, 0))
	var edge := minf(available.x, available.y)
	return Rect2(Vector2(40, 24) + (available - Vector2.ONE * edge) * 0.5, Vector2.ONE * edge)

func set_study(stage: Dictionary, selection: int) -> void:
	candidates = stage.get("candidates", [])
	best_id = int(stage.best_id) if stage.get("best_id") != null else -1
	selected_id = selection
	minimum_cost = INF
	maximum_cost = -INF
	for item: Dictionary in candidates:
		if not item.has("total_cost_per_t"): continue
		minimum_cost = minf(minimum_cost, float(item.total_cost_per_t))
		maximum_cost = maxf(maximum_cost, float(item.total_cost_per_t))
	queue_redraw()

func _draw_settlements() -> void:
	# Source labels come from selected evaluated flows, not hidden deposits.
	pass

func _draw_selection() -> void:
	pass

func _draw() -> void:
	super._draw()
	label_hits.clear()
	if _side < 2: return
	var selected: Dictionary = {}
	for item: Dictionary in candidates:
		if int(item.id) == selected_id: selected = item
	# Transport polylines are the exact link paths used by the evaluator.
	var index := 0
	for flow: Dictionary in selected.get("flows", []):
		if flow_filter != "all" and flow.get("material_code", flow.get("material")) != flow_filter: continue
		var points := PackedVector2Array()
		for point: Dictionary in flow.get("points", []):
			points.append(_screen(_position(point)))
		if points.size() < 2: continue
		var color: Color = [Color("3BC4B0"),Color("F0B44A"),Color("8E9CFF"),Color("E3769C"),Color("A8D46F"),Color("5FB4F0")][index % 6]
		draw_polyline(points, Color("11151B"), 5.0, true)
		draw_polyline(points, color, 2.0, true)
		var source := points[0]
		draw_circle(source, 4.0, color, true, -1, true)
		var source_name: String = str({"salt":tr("location_map.draw.salt"),"brine":tr("location_map.draw.brine"),"limestone":tr("location_map.draw.limestone"),"fuel_carbon":tr("location_map.draw.fuel_carbon"),"reducing_carbon":tr("location_map.draw.reducing_carbon"),"sulfur":tr("location_map.draw.sulfur"),"sulfuric_acid":tr("location_map.draw.sulfuric_acid"),"tallow":tr("works.item.tallow"),"coconut_oil":tr("works.item.coconut_oil"),"soda_ash":tr("RUST_REGIONAL_MATERIAL_SODA"),"quicklime":tr("works.item.quicklime"),"coal":tr("works.kiln_fuel.coal"),"wood":tr("works.item.wood"),"charcoal":tr("works.item.charcoal")}.get(flow.get("material_code", flow.get("material")),""))
		# P4c: the lead chamber's flows carry their own (catalog) material name
		# for what the map has no short name of (nitre, pyrite).
		if source_name.is_empty() and flow.has("material_code"): source_name = str(flow.material)
		if not source_name.is_empty() and flow.get("direction") == "incoming":
			_place_label(source, source_name, color)
		index += 1
	var ordered := candidates.duplicate()
	ordered.sort_custom(func(a: Dictionary, b: Dictionary):
		var a_priority := 0 if int(a.id) == selected_id else (1 if int(a.id) == best_id else 2)
		var b_priority := 0 if int(b.id) == selected_id else (1 if int(b.id) == best_id else 2)
		return a_priority < b_priority if a_priority != b_priority else int(a.id) < int(b.id))
	var used: Array[Rect2] = _label_boxes.duplicate()
	# Infeasible mapped candidates keep an explicit cross, never a fake cost.
	for candidate: Dictionary in _data.get("candidates", []):
		var feasible := false
		for item: Dictionary in candidates:
			if int(item.id) == int(candidate.id): feasible = true
		if feasible: continue
		var center := _screen(_position(candidate))
		draw_line(center-Vector2(3,3),center+Vector2(3,3),MUTED,1,true)
		draw_line(center-Vector2(3,-3),center+Vector2(3,-3),MUTED,1,true)
	for item: Dictionary in ordered:
		var center := _screen(_position(item))
		var fraction := inverse_lerp(minimum_cost, maximum_cost, float(item.get("total_cost_per_t", 0))) if maximum_cost > minimum_cost else 0.0
		var color := LOW.lerp(HIGH, fraction)
		var amount := Bar.grouped("%.0f" % float(item.total_cost_per_t)) if item.has("total_cost_per_t") else "#%d" % int(item.id)
		# LOC1: 「？」 where the ammonia process is not estimated (no record of
		# the conditions): alone without a known process, else beside the
		# cheaper known value.
		# HP1f-1.1: 「×」 where the point itself lacks water or a road.
		if item.get("unestimated", false):
			amount = "×" if item.has("site_shortage") else "？"
			color = MUTED
		elif not item.get("unestimated_routes", []).is_empty():
			amount += " ？"
		var label_width := maxf(36, get_theme_default_font().get_string_size(amount, HORIZONTAL_ALIGNMENT_LEFT, -1, 12).x + 6)
		var box := Rect2(center - Vector2(label_width / 2, 10), Vector2(label_width, 20))
		var label_found := false
		for offset: Vector2 in [Vector2(-18,-10),Vector2(-18,-34),Vector2(-18,14),Vector2(8,-10),Vector2(-44,-10),Vector2(-18,-58),Vector2(-18,38),Vector2(26,-34),Vector2(-62,14)]:
			var proposed := Rect2(center + offset,Vector2(label_width,20))
			if not _map_rect().grow(10).encloses(proposed): continue
			var collision := false
			for previous in used:
				if previous.grow(2).intersects(proposed): collision = true
			if not collision:
				box = proposed
				label_found = true
				break
		if not label_found:
			# Every feasible candidate keeps a number; rare congestion remains visible.
			box = Rect2(center - Vector2(label_width / 2,10),Vector2(label_width,20))
		used.append(box)
		if box.get_center().distance_to(center) > 12:
			draw_line(center,box.get_center(),color,1,true)
			draw_circle(center,2,color,true,-1,true)
		if int(item.id) == best_id:
			draw_rect(box.grow(4), Color("F0B44A"), false, 2.0)
		if int(item.id) == selected_id:
			draw_rect(box.grow(7), Color("E4EAF1"), false, 2.0)
		draw_rect(box, Color("11151B"))
		draw_rect(box, color, false, 2.0)
		draw_string(get_theme_default_font(), box.position + Vector2(1, 15), amount, HORIZONTAL_ALIGNMENT_CENTER, label_width - 2, 12, color)
		label_hits.append({"rect":box.grow(4),"id":int(item.id)})
	if candidates.is_empty():
		draw_rect(Rect2(_map_rect().position + Vector2(8, 60), Vector2(_map_rect().size.x - 16, 76)), Color("1A2029"))
		draw_string(get_theme_default_font(), _map_rect().position + Vector2(20, 86), tr("location_map.draw.legend"), HORIZONTAL_ALIGNMENT_LEFT, _map_rect().size.x - 32, 14, WARNING)

func _gui_input(event: InputEvent) -> void:
	if not event is InputEventMouseButton or not event.pressed or event.button_index != MOUSE_BUTTON_LEFT: return
	for index in range(label_hits.size() - 1, -1, -1):
		if label_hits[index].rect.has_point(event.position):
			candidate_selected.emit(int(label_hits[index].id))
			accept_event()
			return

func _get_tooltip(at_position: Vector2) -> String:
	for hit: Dictionary in label_hits:
		if not hit.rect.has_point(at_position): continue
		for item: Dictionary in candidates:
			if int(item.id) == int(hit.id):
				if not item.has("total_cost_per_t"):
					return tr("location_map.get_tooltip.text") % [int(item.id), float(item.x_m)/1000.0, float(item.z_m)/1000.0]
				# ORG1f-2: the dye comparison's, per kg of alizarin.
				if bool(item.get("unit_kg", false)):
					return "%s\n%s" % [tr("location_study.render_stage.selected_title_text_2") % [int(item.id), tr("location_study.build_controls.silver_bullion" if str(item.get("route", "")) == "silver_bullion" else "location_study.build_controls.dyestuff"), float(item.x_m)/1000.0, float(item.z_m)/1000.0], tr("location_study.dyestuff.total") % Bar.grouped(str(roundi(float(item.total_cost_per_t))))]
				var code := str(item.get("route", ""))
				var route_label := tr("RUST_INDUSTRY_ROUTE_SALTWORKS") if code == "saltworks" else (tr("RUST_INDUSTRY_ROUTE_LEAD_CHAMBER") if code == "lead_chamber" else (tr("location_map.get_tooltip.text_3") if code == "leblanc" else tr("location_map.get_tooltip.text_4")))
				return tr("location_map.get_tooltip.text_2") % [int(item.id), route_label,Bar.grouped(str(roundi(float(item.total_cost_per_t)))),float(item.x_m)/1000.0,float(item.z_m)/1000.0]
	return tr("location_map.get_tooltip.text_5")
