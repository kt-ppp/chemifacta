extends SceneTree
## CH1c-2.1: the soda ash comparison of the sandbox is costed over the
## region's own freight network (built pipelines and wagonways included), as
## its note says; the two price notes; the lead chamber's operating-limit
## note. With a directory argument it also saves the ch1c2_1-*.png
## screenshots (1280x720).
const Fixture = preload("res://tests/m14_fixture.gd")
var View: GDScript
var checks := 0
var failures := 0
var output := ""
var shots: Array[String] = []
var sandbox: Node
var region: Node

func _initialize() -> void:
	call_deferred("run")

func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: CH1C2_1 " + message)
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
	var file := "ch1c2_1-%s.png" % name
	check(root.get_texture().get_image().save_png(output.path_join(file)) == OK, "save " + file)
	shots.append(file)
	print("CH1C2_1 capture: ", file)

func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	if node is OptionButton:
		for index in range((node as OptionButton).item_count): text += (node as OptionButton).get_item_text(index) + "\n"
	for child in node.get_children(): text += visible_text(child)
	return text

func clean(node: Node, where: String) -> void:
	var text := visible_text(node)
	for token in ["TODO", "RUST_", "location_study.", "lead_chamber", "{", "%s", "%d", "%%"]:
		check(not text.contains(token), where + " shows no internal text " + token)

func finish() -> void:
	if not output.is_empty():
		check(shots.size() == 3, "three CH1c-2.1 screenshots (%d)" % shots.size())
	print("CH1C2_1 PASS %d checks" % checks if failures == 0 else "FAIL: CH1C2_1 %d/%d" % [failures, checks])
	quit(0 if failures == 0 else 1)

## The transport cost (silver per tonne) of `route` at `site` on the shown
## soda comparison, or -1.
func transport_cost(view: Control, site: int, route: String) -> float:
	for row: Dictionary in view.result.after.alternatives:
		if int(row.id) == site and str(row.route) == route:
			return float(row.cost_groups.transport)
	return -1.0

func run() -> void:
	var arguments := OS.get_cmdline_user_args()
	output = arguments[0] if not arguments.is_empty() else ""
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	View = load("res://scripts/research_notebook.gd")
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): finish(); return
	# RT1b-2: the panels' chemistry at once (research work is covered in r1).
	sandbox.research_time = false
	for loan in ["small", "medium", "long"]:
		check(sandbox.borrow_loan(loan).get("ok", false), loan + " loan")
	var study := Fixture.comparison(region)
	check(Fixture.survey_sources(sandbox, region, study).get("ok", false), "regional surveys")
	var site := Fixture.shore_candidate(study)
	var shore := -1
	for source: Dictionary in study.map.supplies:
		if str(source.get("material", "")) == "salt" and str(source.get("source_kind", "")) == "surveyed_lake": shore = int(source.id)
	if not check(site >= 0 and shore >= 0, "the shore site and the shore point"): finish(); return
	await screen("location_study")
	var view: Control = current_scene
	View.choose(view.route, "leblanc")
	view.route.item_selected.emit(view.route.selected)
	view.refresh()
	await settle()
	# 1. The notes (the price estimate from the 19th-century sources).
	check(view.notice.text == tr("location_study.build_ui.notice") and view.notice.text.contains("Na₂CO₃"), "the soda ash price note: " + view.notice.text)
	check(view.find_child("LocationTransportNote", true, false).text == tr("location_study.transport_note"), "the transport note")
	# 2. Before the line: the shore site's freight over the region's network.
	var before := transport_cost(view, site, "leblanc")
	if not check(before > 0.0, "the shore site has a freight cost: %s" % before): finish(); return
	view.select_candidate(site)
	await settle()
	clean(view, "soda comparison before the line")
	await shot("soda-before")
	# 3. A wagonway from the lake's shore point to the shore site (solids).
	var funds := int(sandbox.state().funds)
	var built: Dictionary = sandbox.session.call("build_line_in", region.session, region.region, "wagonway", "", shore, site)
	if not check(built.get("ok", false), "the wagonway is built: " + JSON.stringify(built)): finish(); return
	check(int(sandbox.state().funds) < funds, "the line was paid")
	view.refresh()
	await settle()
	var after := transport_cost(view, site, "leblanc")
	check(after >= 0.0 and after < before, "the freight falls with the line: %s -> %s" % [before, after])
	view.select_candidate(site)
	await settle()
	clean(view, "soda comparison with the line")
	await shot("soda-with-line")
	# 4. The sulfuric acid note and its operating-limit note.
	View.choose(view.route, "lead_chamber")
	view.route.item_selected.emit(view.route.selected)
	view.refresh()
	await settle()
	check(view.notice.text == tr("location_study.build_ui.notice_acid") and view.notice.text.contains("H₂SO₄"), "the sulfuric acid price note: " + view.notice.text)
	var expected := tr("location_study.render_stage.above_operating_limit_lead")
	check(not view.limit_note.visible, "no limit note without an estimate")
	# The pilot day recorded in the notebook gives the estimate (CH1c-2).
	var notes: Node = root.get_node("NotebookWorkspace")
	var pilot: RefCounted = notes.ensure_sulfuric()
	var conditions: Dictionary = pilot.get_state().pilot_conditions
	conditions.chamber_volume_m3 = 4.0
	check(pilot.run_pilot(JSON.stringify(conditions), int(notes.day)).get("ok", false), "pilot day")
	check(pilot.record_pilot(notes.notebook).get("ok", false), "pilot day recorded")
	view.reload_lead_choices()
	var index := -1
	for item in range(view.lead_choice.item_count):
		if view.lead_choice.get_item_text(item).begins_with(tr("RUST_RECOVERY_CONDITIONS_PILOT").get_slice("{", 0)): index = item
	if not check(index > 0, "the recorded pilot day is a choice"): finish(); return
	view.lead_choice.select(index)
	view.lead_choice.item_selected.emit(index)
	view.refresh()
	await settle()
	var best: Variant = view.result.lead.best_id
	if not check(best != null, "a cheapest lead chamber site"): finish(); return
	view.select_candidate(int(best))
	await settle()
	check(not view.limit_note.visible, "no limit note within the limit")
	# The laboratory cannot record a conversion beyond the conditions' limit,
	# so the real stage is given the flag (the DTO's own is covered by the
	# Rust tests) and drawn again.
	var stage: Dictionary = view.result.lead
	stage.above_operating_limit = true
	view._render_stage()
	await settle()
	check(view.limit_note.visible and view.limit_note.theme_type_variation == "WarningLabel" and view.limit_note.text == expected, "the lead chamber limit note: " + view.limit_note.text)
	clean(view, "lead chamber limit note")
	await shot("lead-limit")
	stage.above_operating_limit = false
	view._render_stage()
	check(not view.limit_note.visible, "no limit note again within the limit")
	finish()
