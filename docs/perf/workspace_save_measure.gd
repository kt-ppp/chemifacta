extends SceneTree
const Archive = preload("res://scripts/workspace_archive.gd")
const Fixture = preload("res://tests/m14_fixture.gd")
const SAVE = "user://perf1-workspace.json"
var sandbox: Node
var notebook: Node
var region: Node
func _initialize() -> void:
	call_deferred("run")
func require(result: Dictionary, operation: String) -> bool:
	if not result.get("ok", false):
		printerr("FAIL: ", operation, " ", result)
		quit(1)
		return false
	return true
func measure(label: String) -> void:
	if not require(notebook.save_workspace(SAVE), "save"): return
	var text = FileAccess.get_file_as_string(SAVE)
	var archive: Dictionary = JSON.parse_string(text)
	print("PERF1_SIZE ", label, " workspace=", text.to_utf8_buffer().size(), " economy=", str(sandbox.session.export_json().json).to_utf8_buffer().size(), " world=", region.session.save_json().to_utf8_buffer().size(), " schema=", archive.schema)
	if archive.schema == 3:
		print("PERF1_ENVELOPE ", label, " raw=", archive.uncompressed_bytes, " compressed=", Marshalls.base64_to_raw(archive.data).size(), " base64=", archive.data.length(), " metadata=", text.to_utf8_buffer().size() - archive.data.length())
		var decoded: Dictionary = Archive.decode(text).payload
		for key in decoded:
			print("PERF1_RAW_FIELD ", label, " ", key, "=", JSON.stringify({key: decoded[key]}).to_utf8_buffer().size() - 2)
		var raw_file = FileAccess.open("/tmp/perf1-after-" + label + "-economy.json", FileAccess.WRITE)
		raw_file.store_string(sandbox.session.export_json().json)
		raw_file.close()
	for key in archive:
		print("PERF1_FIELD ", label, " ", key, "=", JSON.stringify({key: archive[key]}).to_utf8_buffer().size() - 2)
func run() -> void:
	sandbox = root.get_node("SandboxWorkspace")
	notebook = root.get_node("NotebookWorkspace")
	region = root.get_node("RegionWorkspace")
	if not require(sandbox.start_new(), "start"): return
	measure("fresh")
	if not require(Fixture.finish_salt_order(sandbox), "salt order"): return
	if not require(sandbox.borrow_loan("medium"), "loan"): return
	var study = Fixture.comparison(region)
	if not require(study, "comparison"): return
	if not require(Fixture.survey_sources(sandbox, region, study), "survey"): return
	if not require(sandbox.build_factory(Fixture.shore_candidate(study), "solvay", 0.995), "factory"): return
	var days = 0
	while Fixture.warehouse_mass(sandbox) < 200.0 and days < 100:
		if not require(sandbox.advance_days(1), "advance"): return
		days += 1
	measure("factory200kg-day%d" % int(sandbox.state().day))
	quit(0)
