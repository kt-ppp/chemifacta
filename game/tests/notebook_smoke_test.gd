extends SceneTree
const T = preload("res://tests/text_check.gd")
const Archive = preload("res://scripts/workspace_archive.gd")
## Exercises the real LabSession -> NotebookRecord::from_lab -> NotebookSession
## boundary and the research workspace. Run with tools/test-godot.sh.

const Fixture := preload("res://tests/notebook_fixture.gd")
const Graph := preload("res://scripts/notebook_graph.gd")
const NOTE_PATH := "user://m52-notebook-integration.json"
const WORKSPACE_PATH := "user://m52-workspace-integration.json"
var checks := 0
var failures := 0
var notebook: RefCounted
var fixture: Dictionary


func _initialize() -> void:
	call_deferred("_run")


func check(condition: bool, message: String) -> void:
	checks += 1
	if not condition:
		failures += 1
		printerr("FAIL: " + message)


func safe_keys(value: Variant) -> bool:
	if value is Dictionary:
		for key: Variant in value:
			# before/after are legitimate public template condition differences.
			if str(key) in ["inventory", "composition", "truth", "true_ph", "equilibrium_ph", "elements_mol", "initial", "initial_state", "final_state", "seed", "manifest", "solver", "enabled_solids", "transition_fraction", "replay_archive"]:
				return false
			if not safe_keys(value[key]):
				return false
	elif value is Array:
		for item: Variant in value:
			if not safe_keys(item):
				return false
	return true


func _reject(target: RefCounted, method: String, args: Array, message: String) -> void:
	var before: String = target.export_json().json
	if method == "graph_series":
		args[0] = Fixture.graph_ids(args[0])
	var response: Dictionary = target.callv(method, args)
	check(not response.get("ok", true), message + " rejected")
	check(response.get("error", {}).get("kind") is String and response.get("error", {}).get("message") is String, message + " returns a classified error Dictionary")
	check(target.export_json().json == before, message + " preserves all notebook data and event ordering")
	check(safe_keys(response), message + " error contains no truth keys")


func _run() -> void:
	check(ClassDB.class_exists("LabSession") and ClassDB.class_exists("NotebookSession"), "Both Rust session classes registered")
	if failures:
		quit(1)
		return
	notebook = ClassDB.instantiate("NotebookSession")
	var empty: Dictionary = notebook.get_state()
	check(empty.ok and empty.records.is_empty() and empty.templates.is_empty() and empty.claims.is_empty() and empty.samples.is_empty(), "New notebook has empty public collections")
	fixture = Fixture.populate(notebook)
	check(fixture.get("ok", false), "Real LAB fixture populates: " + str(fixture.get("error", {})))
	if not fixture.get("ok", false):
		quit(1)
		return
	_test_records_and_assessments()
	_test_graph()
	_test_templates()
	_test_invalid_inputs()
	_test_save_restore()
	await _test_ui()
	await _test_successful_forms()
	for path in [NOTE_PATH, WORKSPACE_PATH, WORKSPACE_PATH + ".tmp"]:
		if FileAccess.file_exists(path):
			DirAccess.remove_absolute(ProjectSettings.globalize_path(path))
	if failures == 0:
		print("M5.2 PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


func _test_records_and_assessments() -> void:
	var state: Dictionary = notebook.get_state()
	check(state.records.size() == 4 and state.templates.size() == 2 and state.claims.size() == 2 and state.samples.size() == 1, "Fixture collections use real records and public knowledge")
	check(fixture.stages == ["Unobserved", "Observed", "Candidate", "Verified", "Reproducible"], "Baseline -> hypothesis -> prior prediction -> independent validation -> reproduction")
	check(fixture.assessments.verified.explanations[1].contributions.has("IndependentPredictedValidation"), "Validation explains its contribution")
	check(fixture.assessments.reproducible.explanations[2].contributions.has("IndependentAgreementWithinUncertainty"), "Reproduction explains uncertainty agreement")
	check(fixture.assessments.contradiction.stage == "Observed" and fixture.assessments.contradiction.contradictions == [2], "Contradictory evidence caps a separate claim at Observed")
	for record: Dictionary in state.records:
		var id: int = record.metadata.id
		check(typeof(record.metadata.id) == TYPE_INT, "Record ID remains an integer")
		var live: Dictionary = fixture.labs[id].get_player_state()
		check(record.steps.size() == live.log.size() and record.steps.size() == 6, "Record #%d retains every LAB operation" % id)
		for step in range(record.steps.size()):
			check(record.steps[step].operation == live.log[step].operation and record.steps[step].report == live.log[step].report, "Record #%d step %d is the real player-view report" % [id, step])
		var source: Dictionary = fixture.references[id]
		var reading: Dictionary = record.steps[source.step].report.measurements[source.datum.Measurement]
		check(reading.unit == "Ph" and reading.calibration == "Calibrated" and reading.standard_uncertainty > 0 and reading.maximum_error >= reading.standard_uncertainty and reading.resolution > 0, "Real calibrated pH includes unit, uncertainty and resolution")
	check(state.samples[0] == {"id": 1, "label": "未知試料 A", "identification_candidates": ["塩化物を含む可能性（未検証）"]}, "Unknown sample contains player candidates only")
	check(safe_keys(state), "Records, templates, claims, assessments and samples contain no truth keys")
	check(notebook.get_state() == state, "Reading the notebook is deterministic and does not mutate it")
	var repeated: RefCounted = ClassDB.instantiate("NotebookSession")
	var second := Fixture.populate(repeated)
	check(second.ok and repeated.export_json().json == notebook.export_json().json and second.series == fixture.series and second.assessments == fixture.assessments, "Fresh fixture sessions reproduce exact records, assessments and JSON without global state")


func _test_graph() -> void:
	for bounds: Array in [[0.0, 4.0, 1.0], [3.94, 16.06, 5.0], [1.58, 12.18, 5.0], [-0.31, 0.42, 0.2], [0.0011, 0.0026, 0.0005], [298.14, 298.16, 0.005]]:
		var axis := Graph.nice_axis(bounds[0], bounds[1])
		check(not axis.is_empty() and is_equal_approx(axis.step, bounds[2]), "Axis uses a readable 1/2/5 interval for " + str(bounds))
		check(not axis.is_empty() and axis.minimum <= bounds[0] and axis.maximum >= bounds[1] and axis.intervals <= 6, "Nice axis encloses the full padded measurement range with bounded tick count")
	check(Graph.tick_label(10.0, 5.0) == "10" and Graph.tick_label(0.0015, 0.0005) == "0.0015", "Tick precision keeps integers concise and small fractional ticks distinct")
	check(Graph.tick_label(-1e-16, 0.2) == "0", "Zero tick has no negative rounding artifact")
	check(Graph.nice_axis(1.0, 1.0).is_empty() and Graph.nice_axis(-1e308, 1e308).is_empty(), "Degenerate and overflowing axis ranges fail safely")
	var response: Dictionary = notebook.graph_series(fixture.graph_record_ids, fixture.graph_query)
	check(response.ok and response.series == fixture.series, "Graph extraction is deterministic")
	var series: Dictionary = response.series
	check(series.x_unit == "CubicMetre" and series.y_unit == "Ph" and series.points.size() == 3, "Three real pH points share the known volume condition")
	for index in range(series.points.size()):
		var point: Dictionary = series.points[index]
		check(point.record == fixture.graph_record_ids[index], "Graph preserves caller record order")
		check(is_equal_approx(point.x.value, [5e-6, 10e-6, 15e-6][index]) and point.x.maximum_error == 1e-7, "Graph preserves prescribed volume and its uncertainty")
		var source: Dictionary = fixture.references[point.record]
		var reading: Dictionary = fixture.records[point.record].steps[source.step].report.measurements[point.measurement]
		check(point.step == source.step and point.y.value == reading.value and point.y.standard_uncertainty == reading.standard_uncertainty and point.y.maximum_error == reading.maximum_error, "Graph is traceable to the exact measured datum")
	check(series.points[0].y.value < 3 and absf(series.points[1].y.value - 7) < 0.05 and series.points[2].y.value > 10, "Titration crosses acidic, neutral and alkaline measurements")
	response = notebook.graph_series(Fixture.graph_ids([4, 1, 2]), fixture.graph_query)
	check(response.ok and response.series.points[0].record == 4 and response.series.points[1].record == 1, "Graph never silently sorts or interpolates")
	check(safe_keys(series), "Graph exposes measured quantities only")
	_reject(notebook, "graph_series", [[1, 1], fixture.graph_query], "Duplicate graph records")
	_reject(notebook, "graph_series", [[999], fixture.graph_query], "Missing graph record")
	_reject(notebook, "graph_series", [[], fixture.graph_query], "Empty graph")
	_reject(notebook, "graph_series", [[1], {"condition": "missing", "measurement": {"vessel": null, "instrument": null}}], "Missing graph condition")
	_reject(notebook, "graph_series", [[1], {"condition": "base_volume", "measurement": {"vessel": "missing", "instrument": "ph-meter"}}], "Graph without matching measurements")
	var mixed: RefCounted = ClassDB.instantiate("NotebookSession")
	check(mixed.restore_json(notebook.export_json().json).ok, "Prepare mixed-unit graph case")
	var metadata: Dictionary = fixture.metadata[2].duplicate(true)
	metadata.id = 99
	metadata.conditions.base_volume.unit = "Kelvin"
	check(mixed.insert_record(fixture.labs[2], metadata).ok, "Player-declared condition retains its explicit unit")
	_reject(mixed, "graph_series", [[1, 99], fixture.graph_query], "Mixed graph units")


func _test_templates() -> void:
	var templates: Array = notebook.get_state().templates
	var parent: Dictionary = templates[0]
	var child: Dictionary = templates[1]
	check(parent.derivation == null and child.derivation.parent == 1, "Template derivation records its parent")
	check(parent.procedure.operations[2].Transfer.fraction == 0.02 and child.procedure.operations[2].Transfer.fraction == 0.03, "Derived operation changes without mutating the original")
	check(child.derivation.change.name == "step.2.fraction" and child.derivation.change.before.value == 0.02 and child.derivation.change.after.value == 0.03, "Template difference exposes the changed condition")
	check(child.procedure.conditions.base_volume == parent.procedure.conditions.base_volume, "External preparation declarations are not inferred from hidden inventory")
	var replay: RefCounted = Fixture.new_lab().lab
	# NOTE2d: a procedure run is the bench's next experiment (its next
	# number, from 12345), the same as running its steps on that number.
	var result: Dictionary = notebook.run_template(1, replay)
	check(result.ok and result.state == Fixture.titration(10.0, 12346).lab.get_player_state(), "Original template replays through LAB as the next experiment")
	result = notebook.run_template(2, replay)
	check(result.ok and result.state == Fixture.titration(15.0, 12347).lab.get_player_state(), "Derived template replays changed operations into a fresh scenario")
	var before: Dictionary = replay.get_player_state()
	check(not notebook.run_template(999, replay).ok and replay.get_player_state() == before, "Missing template preserves the active experiment")
	check(notebook.get_state().templates == templates, "Replaying templates does not mutate their definitions")
	var invalid_run: RefCounted = ClassDB.instantiate("NotebookSession")
	check(invalid_run.restore_json(notebook.export_json().json).ok, "Prepare an executable but over-capacity template")
	check(invalid_run.derive_template(3, 1, "容量を超える試行", "step.2.fraction", Fixture.quantity(0.6, "Fraction")).ok, "A legal fraction can still exceed this apparatus capacity")
	var replay_before: String = replay.export_record_json().json
	result = invalid_run.run_template(3, replay)
	check(not result.ok and result.error.kind == "capacity" and replay.get_player_state() == before and replay.export_record_json().json == replay_before, "Failed template execution preserves LAB state, history and reproducible RNG input")


func _test_invalid_inputs() -> void:
	_reject(notebook, "insert_record", [fixture.labs[1], fixture.metadata[1]], "Duplicate record")
	_reject(notebook, "insert_record", [ClassDB.instantiate("LabSession"), fixture.metadata[1]], "Uninitialized LAB")
	var metadata: Dictionary = fixture.metadata[1].duplicate(true)
	metadata.id = 90
	metadata.date.second_of_day = 86400
	_reject(notebook, "insert_record", [fixture.labs[1], metadata], "Invalid game time")
	metadata = fixture.metadata[1].duplicate(true)
	metadata.id = 1.5
	_reject(notebook, "insert_record", [fixture.labs[1], metadata], "Fractional ID")
	metadata.id = 90
	metadata.conditions.base_volume.value = NAN
	_reject(notebook, "insert_record", [fixture.labs[1], metadata], "Nonfinite quantity")
	_reject(notebook, "add_claim", [-1, "invalid"], "Negative claim ID")
	_reject(notebook, "add_claim", [1, "duplicate"], "Duplicate claim")
	_reject(notebook, "link_evidence", [1, Fixture.evidence(10, {"record": 999, "step": 0, "datum": {"Measurement": 0}}, "Supports", "Observation")], "Missing evidence record")
	_reject(notebook, "link_evidence", [1, Fixture.evidence(10, {"record": 1, "step": 999, "datum": {"Measurement": 0}}, "Supports", "Observation")], "Missing evidence step")
	_reject(notebook, "link_evidence", [1, Fixture.evidence(10, {"record": 1, "step": 5, "datum": {"Measurement": 99}}, "Supports", "Observation")], "Missing measurement datum")
	_reject(notebook, "derive_template", [3, 1, "invalid", "step.2.fraction", Fixture.quantity(1.1, "Fraction")], "Out-of-range transfer fraction")
	_reject(notebook, "derive_template", [3, 1, "invalid", "step.2.fraction", Fixture.quantity(0.03, "Kelvin")], "Changed condition unit")
	_reject(notebook, "derive_template", [3, 1, "invalid", "step.2.fraction", Fixture.quantity(INF, "Fraction")], "Infinite template quantity")
	_reject(notebook, "derive_template", [3, 1, "invalid", "step.2.fraction", Fixture.quantity(0.02, "Fraction")], "Unchanged derived condition")
	_reject(notebook, "register_prediction", [1, {"id": 10, "statement": "invalid", "expected": {"Measurement": Fixture.quantity(7, "Ph", -1)}}], "Negative prediction uncertainty")
	# Dictionary conversion must preserve integer IDs above the f64 exact range.
	var wide: RefCounted = ClassDB.instantiate("NotebookSession")
	var wide_id: int = 9007199254740993
	check(wide.add_claim(wide_id, "大きな不透明ID").ok and wide.get_state().claims[0].id == wide_id, "Integer IDs above 2^53 survive the binding")
	check(wide.restore_json(wide.export_json().json).ok and wide.get_state().claims[0].id == wide_id, "Large IDs survive JSON restore without float coercion")


func _test_save_restore() -> void:
	var exported: Dictionary = notebook.export_json()
	check(exported.ok and safe_keys(JSON.parse_string(exported.json)), "Notebook JSON contains no hidden state")
	var file := FileAccess.open(NOTE_PATH, FileAccess.WRITE)
	check(file != null, "Open notebook save file")
	if file == null:
		return
	file.store_string(exported.json)
	file.close()
	var restored: RefCounted = ClassDB.instantiate("NotebookSession")
	var result: Dictionary = restored.restore_json(FileAccess.get_file_as_string(NOTE_PATH))
	check(result.ok and result.state == notebook.get_state(), "Saved notebook restores all records, templates, claims, samples and assessments")
	check(restored.export_json().json == exported.json, "Notebook JSON round trip is byte exact")
	check(restored.graph_series(fixture.graph_record_ids, fixture.graph_query).series == fixture.series, "Graph and measurement uncertainty survive restore")
	for invalid in ["malformed", "{}", "[]", exported.json.substr(0, exported.json.length() / 2)]:
		_reject(restored, "restore_json", [invalid], "Malformed or incomplete save")
	var tampered: Dictionary = JSON.parse_string(exported.json)
	tampered.notebook.schema_version = 999
	_reject(restored, "restore_json", [JSON.stringify(tampered)], "Unsupported notebook schema")
	tampered = JSON.parse_string(exported.json)
	tampered.notebook.records["2"].record.steps[5].report.measurements[0].maximum_error = -1
	_reject(restored, "restore_json", [JSON.stringify(tampered)], "Corrupt saved measurement")
	tampered = JSON.parse_string(exported.json)
	tampered.notebook.claims["1"].evidence["2"].source.record = 999
	_reject(restored, "restore_json", [JSON.stringify(tampered)], "Broken saved evidence reference")
	# Later evidence must retain limitations; a post-result prediction cannot
	# substitute for a prior prediction, even when the observed value matches.
	check(restored.register_prediction(1, {"id": 2, "statement": "事後予測", "expected": {"Measurement": Fixture.quantity(7, "Ph", 0.05)}}).ok, "Register a deliberately late prediction")
	check(restored.link_evidence(1, Fixture.evidence(4, fixture.references[2], "Supports", {"Validation": {"prediction": 2, "baseline": 1, "control": null}})).ok, "Link late-prediction evidence for explanation")
	var assessment: Dictionary = restored.assess_claim(1).assessment
	check(assessment.explanations[3].limitations.has("PredictionNotPrior") and not assessment.explanations[3].contributions.has("IndependentPredictedValidation"), "Post-result prediction cannot validate")
	check(restored.link_evidence(1, Fixture.evidence(5, fixture.references[4], "Supports", {"Reproduction": {"baseline": 2}})).ok, "Link different-condition reproduction attempt")
	assessment = restored.assess_claim(1).assessment
	check(assessment.explanations[4].limitations.has("ConditionsDiffer") and not assessment.explanations[4].contributions.has("IndependentAgreementWithinUncertainty"), "Changed conditions cannot establish reproduction")
	check(restored.link_evidence(1, Fixture.evidence(6, fixture.references[4], "Contradicts", "Observation")).ok, "Link contradiction to formerly reproducible claim")
	assessment = restored.assess_claim(1).assessment
	check(assessment.stage == "Observed" and assessment.contradictions == [6], "Contradiction downgrades a reproducible claim with an explicit evidence ID")
	check(notebook.assess_claim(1).assessment.stage == "Reproducible", "Restored notebook mutations do not affect the source")


func _test_ui() -> void:
	check(ResourceLoader.exists("res://scenes/research_notebook.tscn"), "Research notebook scene exists")
	var workspace = root.get_node_or_null("NotebookWorkspace")
	check(workspace != null, "Shared notebook workspace autoload exists")
	if workspace == null or not ResourceLoader.exists("res://scenes/research_notebook.tscn"):
		return
	workspace.notebook = notebook
	workspace.lab = fixture.labs[2]
	workspace.record_links = {}
	workspace.active_template = 1
	workspace.active_sample = 1
	workspace.day = 1
	var metadata := Fixture.metadata_for(5, 4, "UI-分取-5", "pH定量測定", 10)
	var inserted: Dictionary = workspace.record_current(metadata, 1)
	check(inserted.ok and inserted.record.metadata.sample_id == 1 and inserted.record.metadata.template_id == 1, "Recording current LAB associates an existing sample and template")
	check(workspace.record_links.get("5", {}) == {"sample_id": 1, "template_id": 1}, "Workspace retains the record association")
	_test_workspace(workspace)
	notebook = workspace.notebook
	root.size = Vector2i(1280, 720)
	var scene: PackedScene = load("res://scenes/research_notebook.tscn")
	var view = scene.instantiate()
	root.add_child(view)
	for frame in range(4):
		await process_frame
	check(view.notebook == workspace.notebook and view.state.records.size() == 5, "UI reads the persisted real notebook")
	check(view.selected_record == 1, "UI initially selects the first real record")
	view.select_record(2)
	var measurement_button: Button = view.find_child("NotebookStep_5", true, false)
	check(measurement_button != null and measurement_button.text.contains("±") and measurement_button.text.contains("pH"), "Record details show measured pH and uncertainty")
	check(measurement_button != null and measurement_button.tooltip_text.contains(str(TranslationServer.translate("research_notebook.render_detail.text"))), "Measurement detail retains calibration")
	var collapsed_count: int = view._detail_rows.get_child_count()
	view.toggle_step(5)
	check(view._expanded_steps.has(5) and view._detail_rows.get_child_count() > collapsed_count, "Record step expands with its observations and notices")
	view.toggle_step(5)
	check(not view._expanded_steps.has(5) and view._detail_rows.get_child_count() == collapsed_count, "Record step collapses again")
	view.selected_records = [1, 2, 4]
	view.refresh()
	view.choose(view._x_axis, "base_volume")
	view.choose(view._y_axis, fixture.graph_query.measurement)
	view.update_graph()
	for frame in range(4):
		await process_frame
	check(view.graph.points == fixture.series.points and view.graph.x_unit == "CubicMetre" and view.graph.y_unit == "Ph", "Comparison UI plots the exact three measured GraphPoints")
	check(Graph.UNITS.get("MilligramKohPerGram", "") == "mg KOH/g", "Graph unit catalog includes saponification value unit")
	check(view.get_script().operation_text({"CausticizeLye": {}}) == str(TranslationServer.translate("soap_panel.causticize")) and view.get_script().operation_text({"TitrateLot": {}}) == str(TranslationServer.translate("soap_panel.titrate")), "Notebook names FAT1c bench operations")
	check(view.get_script().reading_name("soap-saponification-value", false) == str(TranslationServer.translate("soap_panel.method.saponification")) and view.get_script().reading_name("soap-burette", false) == str(TranslationServer.translate("soap_panel.instrument.burette")), "Notebook names FAT1c soap titration readings")
	check(Graph.UNITS.get("Volt", "") == "V" and Graph.UNITS.get("Ampere", "") == "A" and Graph.UNITS.get("Coulomb", "") == "C" and Graph.UNITS.get("Joule", "") == "J" and Graph.UNITS.get("Ohm", "") == "Ω", "Graph unit catalog includes ELEC1c electrical units")
	check(view.get_script().operation_text({"AssembleDaniellCell": {}}) == str(TranslationServer.translate("elec_panel.assemble_daniell")) and view.get_script().operation_text({"ElectrolyzeWithBattery": {}}) == str(TranslationServer.translate("elec_panel.electrolyze_battery")) and view.get_script().operation_text({"MeasureElectroGasVolume": {}}) == str(TranslationServer.translate("elec_panel.measure_gas")), "Notebook names ELEC1c bench operations")
	check(view.get_script().instrument_name("elec-voltmeter") == str(TranslationServer.translate("elec_panel.instrument.voltmeter")) and view.get_script().instrument_name("elec-gas-burette") == str(TranslationServer.translate("elec_panel.instrument.gas_burette")), "Notebook names ELEC1c instruments")
	check(view.get_script().vessel_name("elec-platinum-strip") == str(TranslationServer.translate("elec_panel.name.platinum_strip")) and view.get_script().vessel_name("elec-cell-1") == str(TranslationServer.translate("elec_panel.tab.electrolysis")), "Notebook names ELEC1c vessels and cells")
	var elec_seen: String = view.get_script().observation_text({"Electro": {"Cell": {"catholyte_color": "ColorlessLiquid", "anolyte_color": "ColorlessLiquid", "anode_metal": "SilveryWhiteMetal", "cathode_metal": "RedBrownMetal", "cathode_gas": "GentleBubbling", "anode_gas": "None", "fresh_copper_deposit": true, "depleted": false}}}, "elec-cell-1")
	check(Graph.UNITS.get("MolPerLitre", "") == "mol/L", "Graph unit catalog includes ELEC2c mol/L")
	check(view.get_script().operation_text({"RunDiaphragmCell": {}}) == str(TranslationServer.translate("salt_panel.run")) and view.get_script().operation_text({"TitrateCatholyte": {}}) == str(TranslationServer.translate("salt_panel.titrate")) and view.get_script().instrument_name("ca-current-efficiency") == str(TranslationServer.translate("saved_text.salt.catholyte")), "Notebook names ELEC2c operations and readings")
	check(view.get_script().vessel_name("ca-catholyte-7-2") == str(TranslationServer.translate("salt_panel.name.catholyte_numbered")) % 2 and view.get_script().vessel_name("ca-anodegas-3-1") == str(TranslationServer.translate("salt_panel.name.anode_gas_numbered")) % 1 and view.get_script().vessel_name("ca-anode-7") == str(TranslationServer.translate("salt_panel.name.anode")) and view.get_script().vessel_name("ca-slaked-lime") == str(TranslationServer.translate("salt_panel.name.slaked_lime")), "Notebook names ELEC2c containers by their numbers")
	check(view.get_script().observation_text({"Electro": {"SaltLot": {"look": "WhitePowder", "undissolved_crystals": false, "black_particles": false, "damp": true}}}, "ca-powder-9").contains(str(TranslationServer.translate("salt_panel.obs.damp"))), "Notebook formats a look at a salt lot")
	check(view.get_script().observation_text({"Electro": {"SaltEvent": {"SupplyStopped": "ActivityRange"}}}, "ca-cell") == str(TranslationServer.translate("salt_panel.stopped.concentration_range")), "Notebook tells why the supply cut out")
	check(view.get_script().observation_text({"Electro": {"DiaphragmCell": {"anode": "Carbon", "anode_crumbling": true, "anolyte": "YellowishLiquid", "salt_in_anode_box": true, "salt_in_cathode_chamber": false, "current_passed": true, "temperature_k": 358.15}}}, "ca-cell").contains(str(TranslationServer.translate("salt_panel.obs.anode_crumbling"))), "Notebook formats the salt cell as seen")
	check(Graph.UNITS.get("TheoreticalStages", "") == str(TranslationServer.translate("notebook_graph.units.theoretical_stages")) and Graph.UNITS.get("SpecificGravity", "?") == "", "Graph unit catalog includes ORG1e stage and specific gravity units")
	check(view.get_script().operation_text({"DistillSpirit": {}}) == str(TranslationServer.translate("organic_panel.distill")) and view.get_script().operation_text({"CalculateStillStages": {}}) == str(TranslationServer.translate("organic_panel.calculate_stages")) and view.get_script().instrument_name("organic-hydrometer") == str(TranslationServer.translate("saved_text.organic.gravity")), "Notebook names ORG1e operations and the hydrometer")
	check(view.get_script().vessel_name("organic-cut-3-2") == str(TranslationServer.translate("organic_panel.name.receiver")) % 2 and view.get_script().vessel_name("organic-flask-1-2") == str(TranslationServer.translate("organic_panel.name.flask_numbered")) % 2 and view.get_script().vessel_name("organic-sample-6-1") == str(TranslationServer.translate("organic_panel.name.sample_numbered")) % 1, "Notebook names ORG1e containers by their numbers")
	check(view.get_script().vessel_name("organic-residue-7-2") == str(TranslationServer.translate("organic_panel.product.residue_numbered")) % 2 and view.get_script().vessel_name("organic-residue-7") == str(TranslationServer.translate("organic_panel.product.residue")), "TXT1 the notebook numbers still residues (one saved before has none)")
	check(view.get_script().observation_text({"Organic": {"appearance": "green_oil", "floats_on_water": false, "crystals_on_cooling": true}}, "organic-cut-1-4").contains(str(TranslationServer.translate("organic_panel.obs.crystals"))), "Notebook formats ORG1e observations")
	check(view.get_script().operation_text({"MordantCloth": {}}) == str(TranslationServer.translate("dyeing_panel.op.mordant")) and view.get_script().operation_text({"SoapCloth": {}}) == str(TranslationServer.translate("dyeing_panel.work.soap")) and view.get_script().operation_text({"TestRubbingFastness": {}}) == str(TranslationServer.translate("dyeing_panel.op.rubbing_test")) and view.get_script().instrument_name("dye-balance") == str(TranslationServer.translate("research_notebook.instrument_name.balance")), "Notebook names ORG1d-2 operations and the balance")
	check(view.get_script().vessel_name("dyeing-cloth-3-2") == str(TranslationServer.translate("dyeing_panel.name.cloth_numbered")) % 2 and view.get_script().vessel_name("dyeing-bath-5-1") == str(TranslationServer.translate("dyeing_panel.name.liquor_numbered")) % [str(TranslationServer.translate("dyeing_panel.name.dye_bath")), 1] and view.get_script().vessel_name("dyeing-soap-9-1") == str(TranslationServer.translate("dyeing_panel.name.liquor_numbered")) % [str(TranslationServer.translate("dyeing_panel.name.soap_liquor")), 1] and view.get_script().vessel_name("dye-soap") == str(TranslationServer.translate("dyeing_panel.name.soap")) and view.get_script().vessel_name("dye-wool") == str(TranslationServer.translate("dyeing_panel.name.wool_stock")), "Notebook names ORG1d-2 containers and stocks")
	var dyed: String = view.get_script().observation_text({"Dye": {"cloth": {"fibre": "wool", "oiled": false, "mordant": "alum", "dyestuff": "madder", "soaped": true, "shade": {"shade": "brownish_red", "source": "hummel-1885", "locator": "section 276, pp. 345-346", "brightened": true}}}}, "dyeing-cloth-1-1")
	check(dyed.contains(str(TranslationServer.translate("dyeing_panel.result.colour")) % [str(TranslationServer.translate("dyeing_panel.shade.brownish_red")), "Hummel 1885 pp. 345-346"] + str(TranslationServer.translate("dyeing_panel.result.brightened"))), "Notebook formats a dyed cloth with its book and page: " + dyed)
	var tested: String = view.get_script().observation_text({"Dye": {"fastness": {"test": "washing", "documented_conditions": false, "statements": []}}}, "dyeing-piece-7-1")
	check(tested.contains(str(TranslationServer.translate("dyeing_panel.statement.other_conditions"))) and tested.contains(str(TranslationServer.translate("dyeing_panel.note.test_result"))), "Notebook says a test is the books' words")
	check(elec_seen.contains(str(TranslationServer.translate("elec_panel.obs.fresh_copper_deposit"))) and elec_seen.contains(str(TranslationServer.translate("elec_panel.obs.cathode")) + "：" + str(TranslationServer.translate("elec_panel.obs.red_brown_metal")) + "。"), "Notebook formats ELEC1c qualitative cell observations")
	check(view._legend.get_child_count() == 3, "Each compared record has a legend entry")
	check(view.graph.display_value(1e-6, "CubicMetre") == 1.0 and view.graph.display_value(7.0, "Ph") == 7.0, "Graph converts m³ to mL for display and keeps pH unchanged")
	check(T.has_all(view.graph._get_tooltip(Vector2(-1, -1)), "notebook_graph.get_tooltip.text_2"), "Graph describes its error-bar convention")
	var include: CheckBox = view._record_rows.get_child(0).get_child(0)
	include.button_pressed = false
	check(not view.selected_records.has(1) and view.graph.points.size() == 2, "Comparison checkbox removes a record from the real graph query")
	include.button_pressed = true
	check(view.selected_records.has(1) and view.graph.points.size() == 3, "Comparison checkbox adds the record back")
	view.choose(view._sample_filter, 1)
	view._render_records()
	check(view.find_child("Record_5", true, false) != null and view.find_child("Record_1", true, false) == null, "Sample filter uses record sample associations")
	view.choose(view._sample_filter, 0)
	view.choose(view._template_filter, 1)
	view._render_records()
	check(view.find_child("Record_5", true, false) != null and view.find_child("Record_1", true, false) == null, "Template filter uses record template associations")
	view.choose(view._template_filter, 0)
	view._render_records()
	view.select_claim(1)
	check(T.has_all(view._assessment.text, "research_notebook.stages.reproducible") and T.has_all(view._assessment.text, "research_notebook.reasons.independent_predicted_validation") and T.has_all(view._assessment.text, "research_notebook.reasons.independent_agreement_within_uncertainty"), "Claim UI explains verification and reproduction in Japanese")
	view.select_claim(2)
	check(T.has_all(view._assessment.text, "research_notebook.stages.observed") and T.has_all(view._assessment.text, "research_notebook.reasons.contradicts_claim") and view._assessment.text.contains(T.parts("research_notebook.render_claim_detail.text")[1] + "4"), "Contradiction UI identifies the conflicting record")
	view._hypothesis.text = "画面から修正した仮説"
	var update_button: Button = _button_with_text(view, str(TranslationServer.translate("research_notebook.build_ui.text_8")))
	check(update_button != null, "Hypothesis update action exists")
	if update_button != null:
		update_button.pressed.emit()
		check(view.claim_by_id(2).hypothesis == "画面から修正した仮説", "Hypothesis action updates the Rust notebook")
	view.select_record(4)
	view.select_claim(1)
	view.choose(view._datum, fixture.references[4])
	view.choose(view._role, "Observation")
	view.choose(view._stance, "Contradicts")
	view._rationale.text = ""
	var before: String = notebook.export_json().json
	view.link_selected_evidence()
	check(notebook.export_json().json == before and not view.status_label.text.is_empty(), "Evidence form reports missing rationale without changing the notebook")
	view._rationale.text = "過剰な塩基では中性の範囲を超えたため、主張の適用条件を再検討する"
	view.link_selected_evidence()
	check(notebook.assess_claim(1).assessment.stage == "Observed" and T.has_all(view._assessment.text, "research_notebook.reasons.contradicts_claim"), "Evidence form links the actual measurement and displays the downgraded claim")
	view.selected_records = []
	view.update_graph()
	check(view.graph.points.is_empty() and not view.graph.message.is_empty(), "Empty comparison has explanatory feedback")
	view.selected_records = [1, 2, 4]
	view.update_graph()
	for frame in range(4):
		await process_frame
	await _test_claim_layout(view)
	_check_layout(view)
	var note_before: String = workspace.notebook.export_json().json
	var lab_before: Dictionary = workspace.lab.get_player_state()
	await _test_dialog(view, func(): view._claim_dialog(), "Claim form")
	await _test_dialog(view, func(): view._prediction_dialog(), "Prediction form")
	await _test_dialog(view, func(): view._sample_dialog(), "Unknown-sample form")
	view.queue_free()
	await process_frame
	var lab_scene: PackedScene = load("res://scenes/lab_bench.tscn")
	var bench_view = lab_scene.instantiate()
	root.add_child(bench_view)
	for frame in range(4):
		await process_frame
	check(bench_view.session == workspace.lab and bench_view.session.get_player_state() == lab_before, "Returning to the bench keeps the active experiment")
	await _test_dialog(bench_view, func(): bench_view._notebook_forms.record_dialog(), "Record form")
	await _test_dialog(bench_view, func(): bench_view._notebook_forms.record_dialog(true), "Template-save form")
	await _test_dialog(bench_view, func(): bench_view._notebook_forms.derive_dialog(), "Template-derivation form")
	check(workspace.notebook.export_json().json == note_before and workspace.lab.get_player_state() == lab_before, "Canceling all forms preserves notebook, experiment and event ordering")
	bench_view.queue_free()
	await process_frame


func _test_claim_layout(view) -> void:
	var controls: ScrollContainer = view.find_child("ClaimControlsScroll", true, false)
	check(controls != null and controls.size.y > 0, "Claims and evidence have a usable scroll viewport")
	if controls == null:
		return
	var fields: VBoxContainer = controls.get_child(0)
	check(view._claim_rows.get_parent() == fields and view._hypothesis.get_parent() == fields, "Claim list, add action and evidence fields share one vertical scroll flow")
	check(_button_with_text(view, str(TranslationServer.translate("sandbox_bar.navigation.text_7"))) != null and _button_with_text(view, str(TranslationServer.translate("sandbox_bar.navigation.text_9"))) != null, "Notebook header exposes orders and title navigation")
	var before: String = view.notebook.export_json().json
	for id in range(100, 108):
		check(view.notebook.add_claim(id, "長い主張の全文を保持し、一覧の追加と仮説・証拠の入力が重ならずスクロールできることを確認する #%d" % id).ok, "Add long claim for notebook overflow regression")
	view.refresh()
	for frame in range(4):
		await process_frame
	var claim: Button = view.find_child("Claim_100", true, false)
	check(claim != null and claim.text.contains("\n") and claim.tooltip_text == view.claim_by_id(100).statement, "Long claim has a separate statement line and an unabridged tooltip")
	var previous_bottom := -INF
	for child: Control in fields.get_children():
		var rect := child.get_global_rect()
		check(rect.position.y >= previous_bottom, "Right panel vertical content does not overlap: " + str(child.name))
		previous_bottom = rect.end.y
	var add_claim: Button = _button_with_text(view, str(TranslationServer.translate("research_notebook.build_ui.text_7")))
	check(add_claim != null and add_claim.get_global_rect().position.y >= view._claim_rows.get_global_rect().end.y, "Add-claim button follows the complete list even when claims overflow")
	controls.ensure_control_visible(view._hypothesis)
	for frame in range(2):
		await process_frame
	var viewport: Rect2 = controls.get_global_rect()
	check(controls.scroll_vertical > 0 and view._hypothesis.get_global_rect().position.y >= viewport.position.y and view._hypothesis.get_global_rect().end.y <= viewport.end.y, "Hypothesis input remains reachable below an overflowing claim list at 1280x720")
	var link_button: Button = _button_with_text(view, str(TranslationServer.translate("research_notebook.build_ui.text_17")))
	controls.ensure_control_visible(link_button)
	for frame in range(2):
		await process_frame
	check(link_button.get_global_rect().position.y >= viewport.position.y and link_button.get_global_rect().end.y <= viewport.end.y, "Evidence action remains reachable by scrolling")
	check(view.notebook.restore_json(before).ok, "Restore notebook after layout stress test")
	view.refresh()
	controls.scroll_vertical = 0
	for frame in range(4):
		await process_frame


func _test_dialog(owner: Node, open_form: Callable, description: String) -> void:
	open_form.call()
	for frame in range(4):
		await process_frame
	var dialog: ConfirmationDialog
	for child: Node in owner.get_children():
		if child is ConfirmationDialog and child.visible:
			dialog = child
	check(dialog != null, description + " opens a real dialog")
	if dialog == null:
		return
	check(dialog.size.x > 0 and dialog.size.y > 0 and Rect2i(Vector2i.ZERO, Vector2i(1280, 720)).encloses(Rect2i(dialog.position, dialog.size)), description + " fits inside 1280x720: " + str(Rect2i(dialog.position, dialog.size)))
	var action: Button = dialog.get_ok_button()
	check(action.is_visible_in_tree() and Rect2(Vector2.ZERO, Vector2(dialog.size)).encloses(action.get_global_rect()), description + " keeps its confirmation button inside the dialog")
	var content: VBoxContainer = dialog.get_meta("content")
	check(content.get_parent() is ScrollContainer and content.get_parent().size.y > 0, description + " fields have a usable scroll viewport")
	if description in ["Claim form", "Prediction form", "Record form", "Template-save form"]:
		var required: LineEdit = _first_edit(content)
		check(required != null, description + " has a required text input")
		if required != null:
			required.text = "   "
			var workspace = root.get_node("NotebookWorkspace")
			var note_before: String = workspace.notebook.export_json().json
			var lab_before: Dictionary = workspace.lab.get_player_state()
			action.pressed.emit()
			for frame in range(2):
				await process_frame
			check(is_instance_valid(dialog) and dialog.visible, description + " stays open after invalid required input")
			check(is_instance_valid(required) and required.text == "   ", description + " preserves the input for correction")
			check(workspace.notebook.export_json().json == note_before and workspace.lab.get_player_state() == lab_before, description + " rejects invalid input without partial mutation")
			if not is_instance_valid(dialog):
				return
			if description in ["Record form", "Template-save form"]:
				var error_label: Label = dialog.find_child("FormError", true, false)
				check(error_label != null and error_label.is_visible_in_tree() and not error_label.text.is_empty(), description + " displays the input error inside its modal")
	dialog.canceled.emit()
	for frame in range(2):
		await process_frame
	check(not is_instance_valid(dialog), description + " closes cleanly on cancellation")


func _test_successful_forms() -> void:
	var workspace = root.get_node("NotebookWorkspace")
	workspace.notebook = ClassDB.instantiate("NotebookSession")
	workspace.lab = Fixture.titration(10).lab
	workspace.active_template = 0
	workspace.active_sample = 0
	workspace.record_links = {}
	var bench = load("res://scenes/lab_bench.tscn").instantiate()
	root.add_child(bench)
	bench._notebook_forms.record_dialog(true)
	await process_frame
	var dialog := _visible_dialog(bench)
	var edits := _direct_edits(dialog.get_meta("content"))
	edits[0].text = "UIから測定手順を記録する"
	edits[1].text = "試料 F"
	edits[4].text = "測定手順 F v1"
	dialog.get_ok_button().pressed.emit()
	for frame in range(3):
		await process_frame
	var state: Dictionary = workspace.notebook.get_state()
	check(not is_instance_valid(dialog) and state.records.size() == 1 and state.templates.size() == 1 and state.samples.size() == 1, "Template form successfully records the real experiment, sample and procedure")
	check(workspace.active_template == 1 and state.records[0].metadata.sample_id == 1, "Successful form retains sample and active template")
	bench._notebook_forms.derive_dialog()
	await process_frame
	dialog = _visible_dialog(bench)
	var content: VBoxContainer = dialog.get_meta("content")
	var choices: Array[OptionButton] = []
	for child: Node in content.get_children():
		if child is OptionButton:
			choices.append(child)
	var scalar: SpinBox = content.find_children("*", "SpinBox", true, false)[0]
	for index in range(choices[1].item_count):
		if choices[1].get_item_metadata(index).name == "step.2.fraction":
			choices[1].select(index)
			choices[1].item_selected.emit(index)
	check(is_equal_approx(scalar.value, 0.02) and scalar.max_value == 1, "Derivation form loads the original operation fraction")
	# Switching away from a fraction must enlarge the allowed range before
	# assigning a Kelvin value, otherwise SpinBox silently clamps it to one.
	for index in range(choices[1].item_count):
		if choices[1].get_item_metadata(index).name == "step.0.temperature_k":
			choices[1].select(index)
			choices[1].item_selected.emit(index)
	check(is_equal_approx(scalar.value, 298.15), "Fraction-to-temperature selection preserves the Kelvin value")
	for index in range(choices[1].item_count):
		if choices[1].get_item_metadata(index).name == "step.2.fraction":
			choices[1].select(index)
			choices[1].item_selected.emit(index)
	scalar.value = 0.03
	_direct_edits(content)[0].text = "測定手順 F v2"
	dialog.get_ok_button().pressed.emit()
	for frame in range(3):
		await process_frame
	state = workspace.notebook.get_state()
	check(not is_instance_valid(dialog) and state.templates.size() == 2 and workspace.active_template == 2, "Derivation form creates and runs a new version")
	check(state.templates[0].procedure.operations[2].Transfer.fraction == 0.02 and state.templates[1].procedure.operations[2].Transfer.fraction == 0.03, "Successful derived form changes exactly the chosen operation and preserves its parent")
	check(bench.session.get_player_state().log[2].operation.Transfer.fraction == 0.03, "Derived form executes the changed procedure through LabSession")
	bench._notebook_forms.record_dialog()
	await process_frame
	dialog = _visible_dialog(bench)
	_direct_edits(dialog.get_meta("content"))[0].text = "派生した条件で再測定"
	dialog.get_ok_button().pressed.emit()
	for frame in range(3):
		await process_frame
	state = workspace.notebook.get_state()
	check(not is_instance_valid(dialog) and state.records.size() == 2 and state.records[1].metadata.template_id == 2 and state.records[1].metadata.sample_id == 1, "Record form stores the derived experiment with its template and sample association")
	bench.queue_free()
	await process_frame
	var view = load("res://scenes/research_notebook.tscn").instantiate()
	root.add_child(view)
	view._claim_dialog()
	await process_frame
	dialog = _visible_dialog(view)
	_direct_edits(dialog.get_meta("content"))[0].text = "UIから追加した主張"
	dialog.get_ok_button().pressed.emit()
	for frame in range(3):
		await process_frame
	check(not is_instance_valid(dialog) and view.state.claims.size() == 1 and view.selected_claim == 1, "Claim form adds and selects the real Rust claim")
	view._prediction_dialog()
	await process_frame
	dialog = _visible_dialog(view)
	_direct_edits(dialog.get_meta("content"))[0].text = "次の独立した実験でpH7付近を予測する"
	dialog.get_ok_button().pressed.emit()
	for frame in range(3):
		await process_frame
	var predictions: Dictionary = workspace.notebook.get_state().claims[0].predictions
	check(not is_instance_valid(dialog) and predictions.size() == 1 and predictions["1"].prediction.expected.Measurement.unit == "Ph", "Prediction form registers a future quantitative expectation through Rust")
	view.queue_free()
	await process_frame


func _visible_dialog(owner: Node) -> ConfirmationDialog:
	for child: Node in owner.get_children():
		if child is ConfirmationDialog and child.visible:
			return child
	return null


func _direct_edits(content: Node) -> Array[LineEdit]:
	var result: Array[LineEdit] = []
	for child: Node in content.get_children():
		if child is LineEdit:
			result.append(child)
	return result


func _first_edit(node: Node) -> LineEdit:
	if node is LineEdit:
		return node
	for child: Node in node.get_children():
		var found := _first_edit(child)
		if found != null:
			return found
	return null


func _test_workspace(workspace: Node) -> void:
	_test_archive_codec()
	var note_before: String = workspace.notebook.export_json().json
	var lab_before: Dictionary = workspace.lab.get_player_state()
	var links_before: Dictionary = workspace.record_links.duplicate(true)
	var day_before: int = workspace.day
	check(workspace.save_workspace(WORKSPACE_PATH).ok, "Workspace saves notebook, replay and associations together")
	var saved := FileAccess.get_file_as_string(WORKSPACE_PATH)
	check(JSON.parse_string(saved).schema == Archive.SCHEMA, "New disk saves use compressed BAL2 schema 4")
	var payload: Dictionary = Archive.decode(saved).payload
	check(safe_keys(JSON.parse_string(payload.notebook_json)), "Workspace notebook payload contains no truth keys")
	workspace.notebook.add_claim(99, "保存後の変更")
	workspace.lab.execute_json(JSON.stringify({"Advance": {"seconds": 1.0}}))
	workspace.record_links = {}
	workspace.day = 50
	check(workspace.load_workspace(WORKSPACE_PATH).ok, "Workspace restores through both Rust sessions")
	check(workspace.notebook.export_json().json == note_before, "Workspace restores exact notebook JSON bytes")
	check(workspace.lab.get_player_state() == lab_before, "Workspace restores exact live LAB player state")
	check(workspace.record_links == links_before, "Workspace restores record associations")
	check(workspace.day == day_before and workspace.active_template == 1 and workspace.active_sample == 1, "Workspace restores day and active selections")
	var corrupt: Dictionary = payload.duplicate(true)
	corrupt.notebook_json = "{}"
	_reject_workspace(workspace, corrupt, "Invalid notebook inside workspace")
	corrupt = payload.duplicate(true)
	corrupt.lab_json = "{}"
	_reject_workspace(workspace, corrupt, "Invalid LAB replay after a valid notebook restore")
	corrupt = payload.duplicate(true)
	corrupt.record_links = {"999": {"sample_id": 1, "template_id": 1}}
	_reject_workspace(workspace, corrupt, "Broken workspace record association")
	corrupt = payload.duplicate(true)
	corrupt.record_links["5"].sample_id = 1.5
	_reject_workspace(workspace, corrupt, "Fractional workspace sample ID")
	corrupt = payload.duplicate(true)
	corrupt.active_template = 999
	_reject_workspace(workspace, corrupt, "Missing active template")
	corrupt = payload.duplicate(true)
	corrupt.active_template = 1.5
	_reject_workspace(workspace, corrupt, "Fractional active template ID")
	corrupt = payload.duplicate(true)
	corrupt.schema = 999
	_reject_workspace(workspace, corrupt, "Unsupported workspace format")
	var file := FileAccess.open(WORKSPACE_PATH, FileAccess.WRITE)
	if file != null:
		file.store_string(saved)
		file.close()
	# Historical full workspaces must never replay BAL1 money at BAL2 prices.
	for old_schema in [1, 2, 3]:
		var old_payload := payload.duplicate(true)
		old_payload.schema = old_schema
		old_payload.erase("economic_revision")
		var old_file := JSON.stringify(old_payload)
		if old_schema == 3:
			old_payload.schema = 2
			var envelope: Dictionary = JSON.parse_string(Archive.encode(JSON.stringify(old_payload)).json)
			envelope.schema = 3
			old_file = JSON.stringify(envelope)
		file = FileAccess.open(WORKSPACE_PATH, FileAccess.WRITE)
		file.store_string(old_file)
		file.close()
		var result: Dictionary = workspace.load_workspace(WORKSPACE_PATH)
		check(not result.ok and result.error.message == Archive.UNSUPPORTED, "BAL1 workspace schema %d uses exact unsupported-save message" % old_schema)
		check(workspace.notebook.export_json().json == note_before and workspace.lab.get_player_state() == lab_before, "BAL1 rejection preserves scientific sessions")


func _reject_workspace(workspace: Node, payload: Dictionary, message: String) -> void:
	var note: RefCounted = workspace.notebook
	var lab: RefCounted = workspace.lab
	var note_before: String = note.export_json().json
	var lab_before: Dictionary = lab.get_player_state()
	var links_before: Dictionary = workspace.record_links.duplicate(true)
	var day_before: int = workspace.day
	var file := FileAccess.open(WORKSPACE_PATH, FileAccess.WRITE)
	check(file != null, "Open corrupt-workspace test file")
	if file == null:
		return
	file.store_string(Archive.encode(JSON.stringify(payload)).json)
	file.close()
	var result: Dictionary = workspace.load_workspace(WORKSPACE_PATH)
	check(not result.get("ok", true), message + " rejected")
	check(workspace.notebook == note and workspace.lab == lab and note.export_json().json == note_before and lab.get_player_state() == lab_before and workspace.record_links == links_before and workspace.day == day_before and workspace.active_template == 1 and workspace.active_sample == 1, message + " preserves both live sessions and associations atomically")


func _test_archive_codec() -> void:
	var Bar = load("res://scripts/sandbox_bar.gd")
	for example: Array in [[0, "0" + str(TranslationServer.translate("sandbox_bar.money.text"))], [999, "999" + str(TranslationServer.translate("sandbox_bar.money.text"))], [1000, "1,000" + str(TranslationServer.translate("sandbox_bar.money.text"))], [1240000, "1,240,000" + str(TranslationServer.translate("sandbox_bar.money.text"))], [-1240000, "-1,240,000" + str(TranslationServer.translate("sandbox_bar.money.text"))], [-9223372036854775808, "-9,223,372,036,854,775,808" + str(TranslationServer.translate("sandbox_bar.money.text"))]]:
		check(Bar.money(example[0]) == example[1], "Monetary grouping retains integer boundaries and sign")
	check(Bar.money(1240000, true) == "+1,240,000" + str(TranslationServer.translate("sandbox_bar.money.text")) and Bar.money(0, true) == "+0" + str(TranslationServer.translate("sandbox_bar.money.text")), "Ledger grouping retains explicit positive sign")
	check(Bar.grouped("+1240000.005") == "+1,240,000.005", "Decimal cost grouping retains fractional precision")
	# These numerals must stay inside opaque Rust JSON strings, never be parsed
	# and reserialized as Godot doubles (u64, i64 and adjacent f64 values).
	var truth := '{"u64":18446744073709551615,"id":9007199254740993,"i64":-9223372036854775808,"f64":1.0000000000000002,"tiny":5e-324,"negative_zero":-0.0,"label":"研究ノート"}'
	var document := JSON.stringify({"schema": Archive.SCHEMA, "economic_revision": Archive.ECONOMIC_REVISION, "world_json": truth, "economy_json": truth})
	var encoded := Archive.encode(document)
	check(encoded.ok, "Archive encodes UTF-8 workspace")
	var decoded := Archive.decode(encoded.json)
	check(decoded.ok and decoded.payload.world_json == truth and decoded.payload.economy_json == truth, "Archive preserves opaque integers, f64 numerals and Unicode byte for byte")
	for marker: Variant in [null, true, [], {}, "BAL1", ""]:
		var wrong_revision: Dictionary = decoded.payload.duplicate(true)
		wrong_revision.economic_revision = marker
		var refused := Archive.decode(Archive.encode(JSON.stringify(wrong_revision)).json)
		check(not refused.ok and refused.error.message == Archive.UNSUPPORTED, "Foreign economic revision is rejected before restoring domains")
	var envelope: Dictionary = JSON.parse_string(encoded.json)
	var compressed := Marshalls.base64_to_raw(envelope.data)
	check(compressed.decompress(int(envelope.uncompressed_bytes), FileAccess.COMPRESSION_ZSTD) == document.to_utf8_buffer(), "Decompressed document is the original UTF-8 bytes")
	check(Archive.decode(JSON.stringify({"schema": 1})).ok, "Archive retains notebook-only migration without economic state")
	for schema in [1, 2, 3]:
		var old := Archive.decode(JSON.stringify({"schema": schema, "economy_json": "{}"}))
		check(not old.ok and old.error.message == Archive.UNSUPPORTED, "Archive refuses old economic schema %d before domain restore" % schema)
	for invalid in ["", "{bad", "[]", '{"schema":99}']:
		check(not Archive.decode(invalid).ok, "Archive rejects malformed/unknown root " + invalid)
	var changes := {"schema": 5, "codec": "gzip-base64", "data": "!bad", "sha256": "bad", "uncompressed_bytes": 0}
	for field: String in changes:
		var bad := envelope.duplicate(true)
		bad[field] = changes[field]
		check(not Archive.decode(JSON.stringify(bad)).ok, "Archive rejects invalid " + field)
	for field: String in envelope:
		for value: Variant in [null, true, false, "3", [], {}]:
			var bad := envelope.duplicate(true)
			bad[field] = value
			check(not Archive.decode(JSON.stringify(bad)).ok, "Archive rejects foreign metadata type for " + field)
	for size: Variant in [-1, 1.5, "100", true, Archive.MAX_BYTES + 1, 1, int(envelope.uncompressed_bytes) + 1]:
		var bad := envelope.duplicate(true)
		bad.uncompressed_bytes = size
		check(not Archive.decode(JSON.stringify(bad)).ok, "Archive rejects invalid or mismatched decompression length " + str(size))
	for data in ["", "a===", "AB==", "AAA\n", "AAAA\n", "!!!!", Marshalls.raw_to_base64(compressed.slice(0, compressed.size() - 1)), Marshalls.raw_to_base64("not zstd".to_utf8_buffer())]:
		var bad := envelope.duplicate(true)
		bad.data = data
		check(not Archive.decode(JSON.stringify(bad)).ok, "Archive rejects invalid Base64 or truncated/corrupt compressed frame")
	var bad := envelope.duplicate(true)
	bad.sha256 = "0".repeat(64)
	check(not Archive.decode(JSON.stringify(bad)).ok, "Archive rejects checksum mismatch")
	bad = envelope.duplicate(true)
	bad.unexpected = true
	check(not Archive.decode(JSON.stringify(bad)).ok, "Archive rejects unknown envelope fields")
	for invalid in ['{"schema":1}', '{"schema":true}', '{"schema":"2"}', '{"schema":[]}', '{"schema":{}}', encoded.json, '{bad', '[]']:
		check(not Archive.decode(Archive.encode(invalid).json).ok, "Archive rejects nested wrapper or invalid inner workspace")
	# The decoded payload itself may be much larger than the claimed output.
	# This exercises the actual decompressor's bound, not only header checks.
	var bomb: Dictionary = JSON.parse_string(Archive.encode(JSON.stringify({"schema": Archive.SCHEMA, "economic_revision": Archive.ECONOMIC_REVISION, "padding": "x".repeat(1024 * 1024)})).json)
	bomb.uncompressed_bytes = 16
	check(not Archive.decode(JSON.stringify(bomb)).ok, "Compression bomb cannot exceed its validated output allocation")


func _button_with_text(node: Node, text: String) -> Button:
	if node is Button and node.text == text:
		return node
	for child: Node in node.get_children():
		var found := _button_with_text(child, text)
		if found != null:
			return found
	return null


func _check_layout(node: Node) -> void:
	if node is Control and node.is_visible_in_tree():
		var clipped := false
		var parent := node.get_parent()
		while parent != null:
			if parent is ScrollContainer:
				clipped = true
			parent = parent.get_parent()
		if not clipped:
			var rect: Rect2 = node.get_global_rect()
			check(rect.position.x >= -1 and rect.position.y >= -1 and rect.end.x <= 1281 and rect.end.y <= 721, "1280x720 notebook bounds: " + str(node.get_path()))
	for child: Node in node.get_children():
		_check_layout(child)
