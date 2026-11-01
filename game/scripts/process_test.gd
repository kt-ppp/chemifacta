extends SceneTree
const Archive = preload("res://scripts/workspace_archive.gd")
## Acceptance across GDScript -> gdext -> deterministic process -> public notebook/save.
const Data = preload("res://scripts/facility_data.gd")
const PATH := "user://m9-workspace.json"
var failures := 0
var checks := 0

func _initialize() -> void:
	call_deferred("run")

func check(ok: bool, text: String) -> void:
	checks += 1
	if not ok:
		failures += 1
		printerr("FAIL: M9 " + text)

func run() -> void:
	check(ClassDB.class_exists("ProcessSession"),"ProcessSession registered")
	if not ClassDB.class_exists("ProcessSession"):
		quit(1)
		return
	var data := Data.new()
	data.create_standard()
	check(data.layout.units.size() == 11 and data.layout.pipes.size() == 11,"standard is connected with explicit purge recycle")
	check(data.set_condition("u11","purge_fraction",0.4).ok,"set low purge")
	var low: Dictionary = data.solve_process()
	check(low.get("ok",false),"standard solve: " + str(low.get("error","")))
	if not low.get("ok",false):
		quit(1)
		return
	var low_metrics: Dictionary = low.snapshot.metrics
	check(low.snapshot.source == "simulation" and data.results.streams.size() == 11,"real stream DTOs reach renderer")
	check(low_metrics.product_kg_h > 0 and low_metrics.purity > 0,"positive product and convention purity")
	check(low.balances.overall.closes,"overall elements mass charge heat close")
	for id: String in low.balances.units:
		check(low.balances.units[id].closes,"unit balance " + id)
	check(not low.warnings.is_empty(),"model approximations declared")
	check(data.set_condition("u11","purge_fraction",0.8).ok and data.results.is_empty() and data.process_session == null,"changed conditions invalidate calculated state")
	var high: Dictionary = data.solve_process()
	check(high.get("ok",false),"higher purge solves")
	if not high.get("ok",false):
		quit(1)
		return
	var high_metrics: Dictionary = high.snapshot.metrics
	check(high_metrics.purity > low_metrics.purity,"higher purge raises purity")
	check(high_metrics.recovery < low_metrics.recovery,"higher purge reduces NaCl recovery")
	check(high_metrics.purge_kg_h > low_metrics.purge_kg_h,"bittern discharge rises")
	print("M9 TRADEOFF p=0.4 purity=%.6f recovery=%.6f -> p=0.8 purity=%.6f recovery=%.6f" % [low_metrics.purity,low_metrics.recovery,high_metrics.purity,high_metrics.recovery])
	var repeat: Dictionary = data.solve_process()
	check(repeat == high,"deterministic complete public result")
	var before: String = data.export_json()
	for pair: Array in [["purge_fraction",-0.1],["purge_fraction",1.1],["purge_fraction",NAN],["unknown",0.5]]:
		check(not data.set_condition("u11",pair[0],pair[1]).ok and data.export_json() == before,"invalid condition atomic " + str(pair))
	var copy := Data.new()
	check(copy.restore_json(before).ok and copy.export_json() == before,"layout and settings roundtrip without calculated truth")
	check(copy.results.is_empty() and copy.process_report.is_empty(),"save stores inputs only")
	var broken := JSON.parse_string(before) as Dictionary
	broken.operating_conditions.units["missing"] = {"purge_fraction":0.5}
	check(not copy.restore_json(JSON.stringify(broken)).ok and copy.export_json() == before,"bad settings restore atomic")
	copy.layout.pipes.remove_at(0)
	var incomplete: Dictionary = copy.solve_process()
	check(not incomplete.get("ok",false) and incomplete.has("reason"),"disconnected graph returns reason")
	var session: RefCounted = ClassDB.instantiate("ProcessSession")
	var invalid: Dictionary = session.solve_layout("{}","{}")
	check(not invalid.ok and invalid.has("reason"),"malformed graph returns reason")
	copy.create_standard()
	copy.set_condition("u11","purge_fraction",0.4)
	copy.set_condition("u9","wash_water_kg_h",0.0036)
	var washed: Dictionary = copy.solve_process()
	check(washed.get("ok",false),"wash-water experiment solves")
	if washed.get("ok",false):
		var wm: Dictionary = washed.snapshot.metrics
		check(wm.purity > low_metrics.purity,"wash raises convention purity in reference case")
		check(wm.recovery < low_metrics.recovery,"washing loses salt in reference case")
		check(wm.wastewater_kg_h > low_metrics.wastewater_kg_h,"washing increases wastewater")
		print("M9 WASH water=0.0036 kg/h purity=%.6f recovery=%.6f wastewater=%.6f kg/h" % [wm.purity,wm.recovery,wm.wastewater_kg_h])
	var ws := root.get_node("NotebookWorkspace")
	var fw := root.get_node("FacilityWorkspace")
	fw.data = data
	ws.start_free()
	var recorded: Dictionary = ws.record_process(data)
	check(recorded.get("ok",false),"public process operation recorded to notebook " + str(recorded.get("error","")))
	var notebook_state: Dictionary = ws.notebook.get_state()
	check(notebook_state.records.size() == 1,"one new process notebook record")
	if notebook_state.records.size() == 1:
		var record: Dictionary = notebook_state.records[0]
		check(record.metadata.notes.contains("計算"),"record explicitly calculated")
		check(record.steps.all(func(step): return step.report.measurements.is_empty()),"no fabricated calibrated measurements")
	check(ws.save_workspace(PATH).ok,"bundle saves notebook and facility")
	var saved: String = FileAccess.get_file_as_string(PATH)
	var payload: Dictionary = Archive.decode(saved).payload
	check(payload.has("facility_json") and payload.facility_json == before,"bundle contains layout and operating settings")
	data.set_condition("u11","purge_fraction",0.1)
	check(ws.load_workspace(PATH).ok and fw.data.export_json() == before,"bundle restores process settings")
	check(ws.notebook.get_state().records.size() == 1,"process notebook survives save/load")
	var note_before: Dictionary = ws.notebook.get_state()
	var facility_before: String = fw.data.export_json()
	payload.facility_json = "{bad"
	write(Archive.encode(JSON.stringify(payload)).json)
	check(not ws.load_workspace(PATH).ok,"reject corrupt bundled facility")
	check(ws.notebook.get_state() == note_before and fw.data.export_json() == facility_before,"whole bundle restore atomic")
	payload = Archive.decode(saved).payload
	payload.erase("facility_json")
	payload.erase("economy_json")
	payload.erase("world_json")
	payload.erase("economic_revision")
	payload.schema = 1 # Historical scientific-only bundles carry no old money.
	write(JSON.stringify(payload))
	check(ws.load_workspace(PATH).ok,"legacy bundle without facility loads")
	check(fw.data.export_json() == facility_before,"legacy load retains facility")
	var scale_data := Data.new()
	scale_data.create_standard()
	check(scale_data.set_scale("LAB").ok and is_equal_approx(scale_data.settings().fresh_water_kg_h,0.0036),"LAB preset volume scales feed")
	check(scale_data.set_scale("INDUSTRY").ok and is_equal_approx(scale_data.settings().fresh_water_kg_h,3600),"INDUSTRY preset volume scales feed")
	check(scale_data.set_scale("PILOT").ok and is_equal_approx(scale_data.settings().fresh_water_kg_h,3.6),"scale roundtrip")
	DirAccess.remove_absolute(ProjectSettings.globalize_path(PATH))
	print("M9 PROCESS PASS %d checks" % checks if failures == 0 else "FAIL: M9 PROCESS %d" % failures)
	quit(0 if failures == 0 else 1)

func write(text: String) -> void:
	var file := FileAccess.open(PATH,FileAccess.WRITE)
	file.store_string(text)
	file.close()
