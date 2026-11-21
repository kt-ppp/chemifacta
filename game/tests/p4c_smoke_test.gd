extends SceneTree
## P4c: the line under the location comparison (no timing, no price caveat),
## the lead chamber comparison's routes on the map, and a lead chamber works'
## detail (operating conditions, the recorded days' acid yield). With a
## directory argument it also saves the p4c-*.png screenshots (1280x720).
const Fixture = preload("res://tests/m14_fixture.gd")
var Inventory: GDScript
var View: GDScript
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
		printerr("FAIL: P4C " + message)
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
	var file := "p4c-%s.png" % name
	check(root.get_texture().get_image().save_png(output.path_join(file)) == OK, "save " + file)
	shots.append(file)
	print("P4C capture: ", file)

func scroll_to(control: Control) -> void:
	var scroll: Node = control.get_parent()
	while scroll != null and not scroll is ScrollContainer: scroll = scroll.get_parent()
	await settle()
	if scroll != null: (scroll as ScrollContainer).ensure_control_visible(control)
	await settle()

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
	for token in ["TODO", "RUST_", "location_study.", "regional_inventory.", "lead_chamber", "{", "%s", "%d", "%%"]:
		check(not text.contains(token), where + " shows no internal text " + token)

func finish() -> void:
	if not output.is_empty():
		check(shots.size() == 3, "three P4c screenshots (%d)" % shots.size())
	print("P4C PASS %d checks" % checks if failures == 0 else "FAIL: P4C %d/%d" % [failures, checks])
	quit(0 if failures == 0 else 1)

## MET1c: 「焼鉱を倉庫に残す」 only for a pyrite-fired works. Region 1 has no
## pyrite deposit to build one at, so the part the detail adds for such a
## works is put into the sulfur works' detail (its wording and layout); the
## native session refuses it for the sulfur works, and the screen says so.
func met1c_cinder(_sulfur_site: int) -> void:
	var inventory: VBoxContainer = current_scene.inventory
	var works := -1
	for factory: Dictionary in sandbox.regional_state().get("factories", []):
		if factory.get("method_code") == "lead_chamber":
			works = int(factory.id)
			check(not bool(factory.get("pyrite_fired", true)) and not bool(factory.get("keep_cinder", true)), "MET1c the sulfur works has no cinder")
	check(inventory.find_child("FactoryKeepCinder_%d" % works, true, false) == null, "MET1c a sulfur-fired works shows no cinder check")
	check(load("res://scripts/mine_panel.gd").item_name("pyrites-cinder") == tr("metallurgy_panel.name.cinder"), "MET1c the warehouse item is named")
	var keep: CheckBox = inventory.add_keep_cinder({"pyrite_fired": true, "keep_cinder": false}, works)
	await settle()
	var note := inventory.find_child("FactoryKeepCinderNote_%d" % works, true, false) as Label
	check(keep.text == tr("factory_operation.keep_cinder") and note != null and note.text == tr("factory_operation.keep_cinder_note") and note.theme_type_variation == "MutedLabel", "MET1c the keep-cinder wording")
	clean(inventory, "MET1c keep cinder")
	if not output.is_empty():
		await scroll_to(note)
		await settle()
		await RenderingServer.frame_post_draw
		check(root.get_texture().get_image().save_png(output.path_join("met1c-lead-chamber-cinder.png")) == OK, "save met1c-lead-chamber-cinder.png")
	var refused: Dictionary = inventory.set_keep_cinder(true, works)
	check(not refused.get("ok", true) and not inventory.status.text.is_empty(), "MET1c a sulfur works cannot keep cinder")


func run() -> void:
	var arguments := OS.get_cmdline_user_args()
	output = arguments[0] if not arguments.is_empty() else ""
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	notes = root.get_node("NotebookWorkspace")
	Inventory = load("res://scripts/regional_inventory.gd")
	View = load("res://scripts/research_notebook.gd")
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): finish(); return
	# RT1b-2: the panels' chemistry at once (research work is covered in r1).
	sandbox.research_time = false
	check(sandbox.borrow_loan("long").get("ok", false), "construction finance")
	var study := Fixture.comparison(region)
	check(Fixture.survey_sources(sandbox, region, study).get("ok", false), "regional surveys")
	check(Inventory.lead_chamber_lines({}, 1).is_empty(), "no lines for a works the state does not list")
	var site := await comparison_status_and_routes()
	if site < 0: finish(); return
	await works_detail(site)
	await met1c_cinder(site)
	finish()

## The status line under the comparison; the lead chamber's routes on the map.
func comparison_status_and_routes() -> int:
	await screen("location_study")
	var view: Control = current_scene
	# The soda comparison: counts and the converted rate only.
	var shown: Dictionary = view.result.get(view.stage_key, {})
	var expected := tr("location_study.refresh.status_text") % [shown.candidates.size(), view.result.map.candidates.size(), "0.1"]
	check(view.status.text == expected, "soda status line: " + view.status.text)
	check(view.status.text.count("／") == 2 and not view.status.text.contains(" ms"), "the soda status line has the three parts only: " + view.status.text)
	# The route filter chosen for the soda comparison does not hide the lead
	# chamber's lines.
	view.map.set_flow_filter("brine")
	# A pilot day in the notebook gives the lead chamber its estimate.
	var pilot: RefCounted = notes.ensure_sulfuric()
	var conditions: Dictionary = pilot.get_state().pilot_conditions
	conditions.chamber_volume_m3 = 4.0
	check(pilot.run_pilot(JSON.stringify(conditions), int(notes.day)).get("ok", false), "pilot day")
	check(pilot.record_pilot(notes.notebook).get("ok", false), "pilot day recorded")
	View.choose(view.route, "lead_chamber")
	view.route.item_selected.emit(view.route.selected)
	view.reload_lead_choices()
	var index := -1
	for item in range(view.lead_choice.item_count):
		if view.lead_choice.get_item_text(item).begins_with(tr("RUST_RECOVERY_CONDITIONS_PILOT").get_slice("{", 0)): index = item
	if not check(index > 0, "the recorded pilot day is a choice"): return -1
	view.lead_choice.select(index)
	view.lead_choice.item_selected.emit(index)
	view.refresh()
	await settle()
	var stage: Dictionary = view.result.lead
	var costed := 0
	for item: Dictionary in stage.candidates:
		if item.has("total_cost_per_t"): costed += 1
	var acid_t := float(stage.prediction.acid_kg_per_day_estimate) / 1000.0
	expected = tr("location_study.refresh.status_text") % [costed, stage.candidates.size(), "%.1f" % acid_t]
	check(costed > 0 and view.status.text == expected, "lead status line: " + view.status.text)
	check(view.status.text.count("／") == 2 and not view.status.text.contains(" ms"), "the lead status line has the three parts only: " + view.status.text)
	check(view.map.flow_filter == "all", "the soda route filter does not apply to the lead chamber")
	# The chosen candidate's routes: every freight line has a path on the map.
	var best := int(stage.best_id)
	view.select_candidate(best)
	await settle()
	var item: Dictionary = view.selected()
	var incoming := 0
	var drawn := 0
	for flow: Dictionary in item.flows:
		if str(flow.direction) == "incoming": incoming += 1
		var points: Array = flow.get("points", [])
		check(not points.is_empty() and flow.has("material_code"), "freight line %s has a path" % flow.material)
		if points.size() >= 2: drawn += 1
	check(incoming > 0 and drawn > 0, "the chosen site's procurement lines are drawn (%d of %d)" % [drawn, item.flows.size()])
	# The lines meet the site itself.
	var last: Dictionary = {}
	for flow: Dictionary in item.flows:
		if str(flow.direction) == "incoming" and flow.points.size() >= 2: last = flow.points[flow.points.size() - 1]
	check(not last.is_empty() and absf(float(last.x_m) - float(item.x_m)) < 1.0 and absf(float(last.z_m) - float(item.z_m)) < 1.0, "an incoming line ends at the site")
	check(view.map.selected_id == best, "the map shows the chosen candidate's lines")
	clean(view, "lead chamber routes")
	await shot("lead-routes")
	# Build the works at this site for the next part.
	check(sandbox.build_lead_chamber(best, view.lead_conditions(), 0.25).get("ok", false), "the works is built")
	return best

## The works' detail: the conditions at once, the yield after the days run.
func works_detail(site: int) -> void:
	var works: Dictionary = {}
	for factory: Dictionary in sandbox.regional_state().get("factories", []):
		if factory.get("method_code") == "lead_chamber": works = factory
	if not check(not works.is_empty(), "the lead chamber is listed"): return
	await screen("region_map")
	var inventory: VBoxContainer = current_scene.inventory
	inventory.select_factory(int(works.id))
	await settle()
	var conditions := inventory.find_child("FactoryLeadConditions_%d" % int(works.id), true, false) as Label
	var actual := inventory.find_child("FactoryLeadActual_%d" % int(works.id), true, false) as Label
	if not check(conditions != null and actual != null, "the works' detail has both lines"): return
	var state: Dictionary = sandbox.session.call("acid_state_in", region.session, region.region)
	var design: Dictionary = {}
	for work: Dictionary in state.works:
		if int(work.factory_id) == int(works.id): design = work
	check(conditions.text == tr("regional_inventory.lead_conditions") % ["%.1f" % float(design.chamber_volume_m3), "%.1f" % (float(design.conditions.chamber_temperature_k) - 273.15), "%.2f" % float(design.conditions.nitre_per_100_sulfur)], "the conditions line: " + conditions.text)
	check(actual.text == tr("regional_inventory.lead_actual_none"), "before any day: " + actual.text)
	clean(inventory, "works detail before running")
	await scroll_to(actual)
	await shot("works-before-running")
	# Four production days.
	check(sandbox.advance_days(4).get("ok", false), "the works runs four days")
	await settle()
	inventory.refresh()
	await settle()
	actual = inventory.find_child("FactoryLeadActual_%d" % int(works.id), true, false) as Label
	state = sandbox.session.call("acid_state_in", region.session, region.region)
	var readings: Array = []
	for reading: Dictionary in state.history:
		if int(reading.factory_id) == int(works.id): readings.append(reading)
	if not check(actual != null and readings.size() >= 2, "recorded days (%d)" % readings.size()): return
	var total := 0.0
	var first := 1 << 30
	var last := 0
	for reading: Dictionary in readings:
		total += float(reading.conversion)
		first = mini(first, int(reading.day))
		last = maxi(last, int(reading.day))
	check(actual.text == tr("regional_inventory.lead_actual") % ["%.1f" % (total / readings.size() * 100.0), first, last], "the yield line: " + actual.text)
	var mean := total / readings.size()
	check(mean > 0.3 and mean < 0.99, "the yield is a plausible fraction: %s" % mean)
	clean(inventory, "works detail after running")
	await scroll_to(actual)
	await shot("works-detail")
