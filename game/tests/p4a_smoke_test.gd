extends SceneTree
## P4a: small screen fixes. Tool panels under the screen heading (dimmed
## screen, only 「閉じる」 closes across representative 2 screens x 2 resolutions),
## whole-silver costs and an uncut legend in the location study, and amounts per
## hour on the facility screen. (The titration reading moved to ch1c1_smoke_test;
## 「塩湖施設へ」 and the region-2 order warehouse checks moved to w3_smoke_test.)
const MARGIN := 12.0
var checks := 0
var failures := 0
var output := ""
var shots: Array[String] = []
var sandbox: Node
var region: Node
var notes: Node


func _initialize() -> void:
	call_deferred("run")


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: P4A " + message)
	return value


func settle(frames: int = 6) -> void:
	for index in range(frames): await process_frame


func screen(scene: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "open " + scene)
	await settle()


func shot(name: String) -> void:
	if output.is_empty(): return
	await settle()
	await RenderingServer.frame_post_draw
	var file := "p4a-%s.png" % name
	check(root.get_texture().get_image().save_png(output.path_join(file)) == OK, "save " + file)
	shots.append(file)
	print("P4A capture: ", file)


func finish() -> void:
	if not output.is_empty():
		check(shots.size() == 4, "four P4a screenshots (%d)" % shots.size())
	print("P4A PASS / %d checks" % checks if failures == 0 else "FAIL: P4A %d / %d" % [failures, checks])
	quit(0 if failures == 0 else 1)


func visible_text(node: Node) -> String:
	if node is CanvasItem and not (node as CanvasItem).is_visible_in_tree(): return ""
	var text := ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	for child in node.get_children(): text += visible_text(child)
	return text


func run() -> void:
	var arguments := OS.get_cmdline_user_args()
	output = arguments[0] if not arguments.is_empty() else ""
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	notes = root.get_node("NotebookWorkspace")
	# 3. The location study (explicit surveyed comparison; no sandbox yet).
	await location_costs()
	await facility_money()
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): finish(); return
	# 1. Tool panels under the heading on representative 2 screens x 2 resolutions.
	await panel_placement("lab_bench", "recovery_panel.gd", "lab", "recovery-panel")
	await panel_placement("research_notebook", "sulfuric_panel.gd", "notebook", "notebook-panel")
	await wider_screen()
	finish()


## The panel's top is the bottom of the heading row; 12 px on the other sides;
## the area under the heading is dimmed and keeps the panel open on a click.
func panel_placement(scene: String, script: String, context: String, capture: String) -> Control:
	await screen(scene)
	var view: Control = current_scene
	var panel: Control = load("res://scripts/" + script).open(view, context)
	await settle()
	var heading := view.find_child("ScreenHeading", true, false) as Control
	if not check(heading != null, scene + " has a screen heading"): return panel
	var row: Control = heading.get_parent() if heading.get_parent() is HBoxContainer else heading
	var bottom := row.get_global_rect().end.y
	var area := root.get_visible_rect().size
	var rect := panel.get_global_rect()
	var where := "%s %s (%s)" % [scene, panel.name, area]
	check(bottom > 48.0 and bottom < 110.0, where + ": heading row bottom %.1f px" % bottom)
	check(is_equal_approx(rect.position.y, bottom), where + ": panel top %.1f at the heading bottom %.1f" % [rect.position.y, bottom])
	check(is_equal_approx(rect.position.x, MARGIN) and is_equal_approx(rect.end.x, area.x - MARGIN) and is_equal_approx(rect.end.y, area.y - MARGIN), where + ": 12 px left, right and bottom (%s)" % rect)
	var heading_rect := heading.get_global_rect()
	check(heading_rect.end.y <= rect.position.y + 0.5, where + ": the heading is not covered")
	var layer := panel.get_parent()
	var dim := layer.get_node_or_null("ToolPanelDim") as ColorRect
	check(dim != null and dim.mouse_filter == Control.MOUSE_FILTER_STOP and is_equal_approx(dim.color.a, 0.6) and dim.color.to_html(false) == "11151b", where + ": bg at 60 % under the heading")
	if dim != null:
		check(is_equal_approx(dim.get_global_rect().position.y, bottom) and is_equal_approx(dim.get_global_rect().end.y, area.y), where + ": the dim covers the area under the heading")
	# A click outside the panel (left margin) does not close it.
	for pressed in [true, false]:
		var click := InputEventMouseButton.new()
		click.button_index = MOUSE_BUTTON_LEFT
		click.pressed = pressed
		click.position = Vector2(MARGIN * 0.5, (bottom + area.y) * 0.5)
		click.global_position = click.position
		root.push_input(click)
	await settle(3)
	check(is_instance_valid(panel) and panel.is_inside_tree(), where + ": a click outside keeps the panel open")
	if not capture.is_empty():
		await shot(capture)
	return panel


## Amounts per hour on the facility screen: two decimals (「0.11 銀/h」).
func facility_money() -> void:
	# The standard facility (no sandbox yet), calculated on opening (M9).
	root.get_node("FacilityWorkspace").data = null
	await screen("facility")
	var view: Control = current_scene
	var deadline := Time.get_ticks_msec() + 45000
	await process_frame
	while view.runner != null and Time.get_ticks_msec() < deadline:
		await create_timer(0.01).timeout
	check(view.runner == null, "the facility calculation returns")
	await settle()
	var text: String = view.metrics.text
	var unit := tr("facility.money_text.per_hour").replace("%s", "")
	var hourly := RegEx.create_from_string("(-?[0-9][0-9,]*(\\.[0-9]+)?)" + unit)
	var found := hourly.search_all(text)
	if check(found.size() == 3, "fuel, revenue and margin per hour on the facility screen (%d)" % found.size()):
		for item in found:
			check(item.get_string(1).get_slice(".", 1).length() == 2, "two decimals per hour: " + item.get_string())
	if not output.is_empty():
		await shot("facility-per-hour")


## 1600×900: the same placement, the heading not covered.
func wider_screen() -> void:
	root.size = Vector2i(1600, 900)
	await settle()
	await panel_placement("lab_bench", "sulfuric_panel.gd", "lab", "")
	await panel_placement("research_notebook", "recovery_panel.gd", "notebook", "")
	root.size = Vector2i(1280, 720)
	await settle()


func location_costs() -> void:
	var view: Control = load("res://scenes/location_study.tscn").instantiate()
	root.add_child(view)
	await settle(8)
	if not check(not view.result.is_empty(), "the comparison is calculated"): view.free(); return
	# Without a recorded recovery the screen shows no costs. Show the same
	# explicit surveyed comparison (M12) evaluated with the recovery of the
	# default and improved operating conditions (as in location_test.gd).
	var industry: RefCounted = ClassDB.instantiate("IndustrySession")
	check(industry.start_demo(0x4348454d).get("ok", false), "surveyed comparison starts")
	var recovery: RefCounted = ClassDB.instantiate("RecoverySession")
	var operating: Dictionary = industry.evaluate({"before_conditions": JSON.stringify(recovery.get_state().default_conditions), "after_conditions": recovery.improved_conditions()})
	if not check(operating.get("ok", false), "comparison with operating conditions"): view.free(); return
	view.result = operating
	view.map.set_data(operating.map)
	view.set_stage("after")
	view._render_comparison()
	view._render_branches()
	var costed: Dictionary = {}
	for candidate: Dictionary in view.result.after.candidates:
		if candidate.has("total_cost_per_t") and int(candidate.id) == int(view.result.after.best_id):
			costed = candidate
	if not check(not costed.is_empty(), "a candidate with costs"): view.free(); return
	view.select_candidate(int(costed.id))
	await settle()
	var whole := RegEx.create_from_string("^-?[0-9]{1,3}(,[0-9]{3})* ")
	var total_text: String = view.selected_total.text
	check(whole.search(total_text) != null and not total_text.contains(".") and total_text == tr("location_study.render_stage.selected_total_text_2") % Bar_grouped(roundi(float(costed.total_cost_per_t))), "cost per t in whole silver: " + total_text)
	var silver := RegEx.create_from_string("[0-9.,]+ " + tr("sandbox_bar.money.text").strip_edges())
	for text in [view.flow_details.text, view.comparison.text, view.explanation.text]:
		for found in silver.search_all(text):
			check(not found.get_string().contains("."), "whole silver: " + found.get_string())
	var chart: Control = view.chart
	check(chart.visible and chart.total > 0.0, "the breakdown chart shows the costs")
	var font := chart.get_theme_default_font()
	var count: int = chart.columns()
	var column := chart.size.x / count - (6 if count == 2 else 0)
	for index in range(chart.KEYS.size()):
		var name_width := font.get_string_size(chart.NAMES[index], HORIZONTAL_ALIGNMENT_LEFT, -1, chart.FONT_SIZE).x
		var amount_width := font.get_string_size(chart.amount_text(index), HORIZONTAL_ALIGNMENT_LEFT, -1, chart.FONT_SIZE).x
		check(chart.SWATCH + name_width + chart.GAP + amount_width <= column + 0.5, "legend name not cut: " + chart.NAMES[index])
		check(not chart.amount_text(index).contains("."), "legend amount in whole silver: " + chart.amount_text(index))
	check(chart.get_global_rect().end.x <= 1280.1, "the chart fits 1280 px")
	await shot("location-costs")
	view.free()
	await settle(2)


func Bar_grouped(value: int) -> String:
	return preload("res://scripts/sandbox_bar.gd").grouped(str(value))
