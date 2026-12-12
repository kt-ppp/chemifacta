extends Node
## Shared player workspace. The save bundle contains replay inputs, never a Bench.

const SAVE_PATH := "user://research-workspace.json"
const MAX_BYTES := 128 * 1024 * 1024
const Archive = preload("res://scripts/workspace_archive.gd")
const SavedText = preload("res://scripts/saved_text.gd")
var lab: RefCounted
var notebook: RefCounted
var recovery: RefCounted
var sulfuric: RefCounted
var preheater: RefCounted
## MET1c: the metallurgy panel's bench (「冶金の実験」).
var metallurgy: RefCounted
## CER1c: the ceramics panel's benches (「窯業の実験」: glass, lime).
var ceramics: RefCounted
## ACID2c: the acids and fertilizer panel's bench (「酸と肥料の実験」).
var fertilizer: RefCounted
## FAT1c: the soap panel's bench (「油脂の実験」).
var soap: RefCounted
## ELEC1c: the electricity panel's bench (「電気の実験」).
var elec: RefCounted
## ORG1e: the organic panel's bench (「有機の実験」).
var organic: RefCounted
## ELEC2c: the salt electrolysis tab's bench.
var chlor_alkali: RefCounted
var dyeing: RefCounted
## HP1c: the high-pressure bench.
var high_pressure: RefCounted
## HP1f-1.2: the coal gas bench (a HighPressureSession of its own). Saved only
## once its bench is made, so a save without one stays as it was.
var coal_gas: RefCounted
## HP1f-2.2: the air separation bench and the coke-oven gas bench (each a
## HighPressureSession of its own), saved likewise only once made.
var air_separation: RefCounted
var coke_oven_gas: RefCounted
## POLY1b-2: the polymer screen's rubber bench.
var rubber: RefCounted
## POLY1c-3: the polymer screen's resin bench.
var resin: RefCounted
## POLY1d-3: the polymer screen's regenerated-cellulose bench.
var cellulose: RefCounted
## HP1e-3: the nitric acid bench (the acid and fertilizer screen's tab).
var nitric: RefCounted
## PET1c-2: the petroleum bench.
var petroleum: RefCounted
## FERM1-3: the fermentation bench. Saved only once used so older saves keep their bytes.
var fermentation: RefCounted
## FERM2-4: the pharmaceutical and the food bench. Saved only once used.
var pharma: RefCounted
var food: RefCounted
## ADV1S: the field-j benches by research panel key. Saved only once opened.
const ADV_BENCHES := ["lead-acid", "dry-cell", "nickel", "photo", "silicon", "cuprous", "provisions"]
var adv := {}
## ELEC4S: the aluminium bench. NUC1S: the radiation bench. Saved only once used.
var aluminium: RefCounted
var radiation: RefCounted
## ELEC4-5S: the bench of the cell's materials.
var pot_materials: RefCounted
## RES3a: the water analysis bench (saved only once it holds a lot).
var water: RefCounted
var challenge: RefCounted
var intro_page := 0
var hints_closed := false
var record_links: Dictionary = {}
var active_template := 0
var active_sample := 0
var day := 1
## RT1b-2: a record the notebook screen opens on (from the research window).
var focus_record := 0
## RT1b-3: the bench screen's sessions of the other benches ("lab:bench" ->
## LabSession): read-only copies of their specimens, or a fresh bench for an
## empty one. Not saved (rebuilt from research custody).
var bench_views: Dictionary = {}


func ensure_sessions() -> void:
	if notebook == null and ClassDB.class_exists("NotebookSession"):
		notebook = ClassDB.instantiate("NotebookSession")
	if lab == null and ClassDB.class_exists("LabSession"):
		lab = ClassDB.instantiate("LabSession")
		lab.load_scenario("free-bench-v1", 12345)


func ensure_recovery() -> RefCounted:
	ensure_sessions()
	if recovery == null:
		recovery = ClassDB.instantiate("RecoverySession")
	return recovery


func ensure_sulfuric() -> RefCounted:
	ensure_sessions()
	if sulfuric == null:
		sulfuric = ClassDB.instantiate("SulfuricSession")
	return sulfuric


func ensure_preheater() -> RefCounted:
	ensure_sessions()
	if preheater == null:
		preheater = ClassDB.instantiate("PreheaterSession")
	return preheater


func ensure_metallurgy() -> RefCounted:
	ensure_sessions()
	if metallurgy == null:
		metallurgy = ClassDB.instantiate("MetallurgySession")
	return metallurgy


func ensure_ceramics() -> RefCounted:
	ensure_sessions()
	if ceramics == null:
		ceramics = ClassDB.instantiate("CeramicsSession")
	return ceramics


func ensure_fertilizer() -> RefCounted:
	ensure_sessions()
	if fertilizer == null:
		fertilizer = ClassDB.instantiate("FertilizerSession")
	return fertilizer


func ensure_soap() -> RefCounted:
	ensure_sessions()
	if soap == null:
		soap = ClassDB.instantiate("SoapSession")
	return soap


func ensure_elec() -> RefCounted:
	ensure_sessions()
	if elec == null:
		elec = ClassDB.instantiate("ElecSession")
	return elec


func ensure_organic() -> RefCounted:
	ensure_sessions()
	if organic == null:
		organic = ClassDB.instantiate("OrganicSession")
	return organic


func ensure_chlor_alkali() -> RefCounted:
	ensure_sessions()
	if chlor_alkali == null:
		chlor_alkali = ClassDB.instantiate("ChlorAlkaliSession")
	return chlor_alkali


func ensure_dyeing() -> RefCounted:
	ensure_sessions()
	if dyeing == null:
		dyeing = ClassDB.instantiate("DyeingSession")
	return dyeing


func ensure_high_pressure() -> RefCounted:
	ensure_sessions()
	if high_pressure == null:
		high_pressure = ClassDB.instantiate("HighPressureSession")
	return high_pressure


func ensure_coal_gas() -> RefCounted:
	ensure_sessions()
	if coal_gas == null:
		coal_gas = ClassDB.instantiate("HighPressureSession")
	return coal_gas


func ensure_air_separation() -> RefCounted:
	ensure_sessions()
	if air_separation == null:
		air_separation = ClassDB.instantiate("HighPressureSession")
	return air_separation


func ensure_coke_oven_gas() -> RefCounted:
	ensure_sessions()
	if coke_oven_gas == null:
		coke_oven_gas = ClassDB.instantiate("HighPressureSession")
	return coke_oven_gas


func ensure_nitric() -> RefCounted:
	ensure_sessions()
	if nitric == null:
		nitric = ClassDB.instantiate("NitricSession")
	return nitric


func ensure_rubber() -> RefCounted:
	ensure_sessions()
	if rubber == null:
		rubber = ClassDB.instantiate("RubberLabSession")
	return rubber


func ensure_resin() -> RefCounted:
	ensure_sessions()
	if resin == null:
		resin = ClassDB.instantiate("ResinLabSession")
	return resin


func ensure_cellulose() -> RefCounted:
	ensure_sessions()
	if cellulose == null:
		cellulose = ClassDB.instantiate("CelluloseLabSession")
	return cellulose


func ensure_petroleum() -> RefCounted:
	ensure_sessions()
	if petroleum == null:
		petroleum = ClassDB.instantiate("PetroleumLabSession")
	return petroleum


func ensure_aluminium() -> RefCounted:
	ensure_sessions()
	if aluminium == null:
		aluminium = ClassDB.instantiate("AluminiumSession")
	return aluminium


func ensure_pot_materials() -> RefCounted:
	ensure_sessions()
	if pot_materials == null:
		pot_materials = ClassDB.instantiate("PotMaterialsSession")
	return pot_materials


func ensure_water() -> RefCounted:
	ensure_sessions()
	if water == null:
		water = ClassDB.instantiate("WaterBenchSession")
	return water


func ensure_radiation() -> RefCounted:
	ensure_sessions()
	if radiation == null:
		radiation = ClassDB.instantiate("NuclearSession")
	return radiation


func ensure_pharma_food(mode: String) -> RefCounted:
	ensure_sessions()
	if mode == "pharma":
		if pharma == null:
			pharma = ClassDB.instantiate("PharmaFoodLabSession")
			pharma.set_mode("pharma")
		return pharma
	if food == null:
		food = ClassDB.instantiate("PharmaFoodLabSession")
		food.set_mode("food")
	return food


func ensure_fermentation() -> RefCounted:
	ensure_sessions()
	if fermentation == null:
		fermentation = ClassDB.instantiate("FermLabSession")
	return fermentation


func ensure_adv(key: String) -> RefCounted:
	ensure_sessions()
	if adv.get(key) == null:
		var made: RefCounted = ClassDB.instantiate("AdvBenchSession")
		made.configure(key)
		adv[key] = made
	return adv[key]


static func _adv_field(key: String) -> String:
	return key.replace("-", "_") + "_bench_json"


func start_challenge(seed: int = 12345) -> Dictionary:
	var candidate_lab: RefCounted = ClassDB.instantiate("LabSession")
	var candidate_challenge: RefCounted = ClassDB.instantiate("ChallengeSession")
	var loaded: Dictionary = candidate_lab.load_scenario("salt-lake-v1", seed)
	if not loaded.get("ok", false):
		return loaded
	var started: Dictionary = candidate_challenge.start(seed)
	if not started.get("ok", false):
		return started
	lab = candidate_lab
	challenge = candidate_challenge
	notebook = ClassDB.instantiate("NotebookSession")
	recovery = null
	sulfuric = null
	preheater = null
	metallurgy = null
	ceramics = null
	fertilizer = null
	soap = null
	elec = null
	organic = null
	chlor_alkali = null
	dyeing = null
	high_pressure = null
	coal_gas = null
	air_separation = null
	coke_oven_gas = null
	rubber = null
	resin = null
	cellulose = null
	nitric = null
	petroleum = null
	fermentation = null
	pharma = null
	food = null
	adv = {}
	aluminium = null
	radiation = null
	pot_materials = null
	water = null
	record_links = {}
	active_template = 0
	active_sample = 0
	day = 1
	intro_page = 0
	hints_closed = false
	return {"ok": true}


func start_free() -> void:
	SandboxWorkspace.active = false
	SandboxWorkspace.pending_guide = false
	SandboxWorkspace.set_speed(0)
	lab = null
	notebook = null
	recovery = null
	sulfuric = null
	preheater = null
	metallurgy = null
	ceramics = null
	fertilizer = null
	soap = null
	elec = null
	organic = null
	chlor_alkali = null
	dyeing = null
	high_pressure = null
	coal_gas = null
	air_separation = null
	coke_oven_gas = null
	rubber = null
	resin = null
	cellulose = null
	nitric = null
	petroleum = null
	fermentation = null
	pharma = null
	food = null
	adv = {}
	aluminium = null
	radiation = null
	pot_materials = null
	water = null
	challenge = null
	record_links = {}
	active_template = 0
	active_sample = 0
	day = 1
	ensure_sessions()


## The session the bench screen shows for `laboratory`'s bench `bench`.
func bench_session(laboratory: int, bench: int) -> RefCounted:
	ensure_sessions()
	var research: Dictionary = SandboxWorkspace.research_state()
	if not research.get("ok", false):
		return lab
	var specimen := 0
	for item: Dictionary in research.get("laboratories", []):
		if int(item.id) == laboratory:
			var listed: Array = item.benches.get(str(bench), {}).get("specimens", [])
			specimen = int(listed[0]) if not listed.is_empty() else 0
	var main := int(lab.research_specimen())
	if specimen > 0 and specimen == main:
		return lab
	if specimen == 0 and main == 0 and laboratory == 1 and bench == 1:
		return lab
	var key := "%d:%d" % [laboratory, bench]
	var cached: RefCounted = bench_views.get(key)
	if cached != null and int(cached.research_specimen()) == specimen and (specimen > 0 or cached.get_player_state().get("ok", true)):
		return cached
	var view: RefCounted = ClassDB.instantiate("LabSession")
	if specimen > 0:
		var shown: Dictionary = SandboxWorkspace.session.research_view_into(view, specimen)
		if not shown.get("ok", false):
			return lab
	else:
		view.load_scenario("sandbox-lab-v1", 12345)
	bench_views[key] = view
	return view


func is_challenge() -> bool:
	return challenge != null


func next_id(items: Array) -> int:
	var result := 1
	for item: Dictionary in items:
		var id := int(item.get("id", item.get("metadata", {}).get("id", 0)))
		result = maxi(result, id + 1)
	return result


func record_current(metadata: Dictionary, sample_id: int = 0) -> Dictionary:
	ensure_sessions()
	if notebook == null or lab == null:
		return failure(tr("notebook_workspace.record_current.error"), "notebook_workspace.record_current.error")
	metadata = metadata.duplicate(true)
	metadata["sample_id"] = sample_id if sample_id > 0 else null
	metadata["template_id"] = active_template if active_template > 0 else null
	var response: Dictionary = notebook.insert_record(lab, metadata)
	if response.get("ok", false):
		record_links[str(int(metadata.id))] = {"sample_id": sample_id, "template_id": active_template}
		active_sample = sample_id
		day = int(SandboxWorkspace.state().day) if SandboxWorkspace.active else int(metadata.date.day)
	return response


func save_workspace(path: String = SAVE_PATH) -> Dictionary:
	# UI3: never while a day is being calculated (the save would be the day
	# before, and loading would replace the world under it).
	var refused: Dictionary = SandboxWorkspace.refuse_while_advancing()
	if not refused.is_empty(): return refused
	ensure_sessions()
	if notebook == null or lab == null:
		return failure(tr("notebook_workspace.save_workspace.error"), "notebook_workspace.save_workspace.error")
	var note: Dictionary = notebook.export_json()
	var experiment: Dictionary = lab.export_record_json()
	var quest: Dictionary = challenge.export_json() if challenge != null else {"ok": true, "json": ""}
	if not quest.get("ok", false):
		return quest
	if not note.get("ok", false):
		return note
	if not experiment.get("ok", false):
		return experiment
	# Godot JSON parses numbers as doubles. Store sidecar IDs as decimal strings;
	# research JSON itself is round-tripped by Rust and retains integer precision.
	var saved_links: Dictionary = {}
	for key: String in record_links:
		saved_links[key] = {"sample_id": str(record_links[key].sample_id), "template_id": str(record_links[key].template_id)}
	var facility_json: String = FacilityWorkspace.ensure_data().export_json()
	SandboxWorkspace.ensure_session()
	RegionWorkspace.ensure_data()
	# W2: the economy document carries the whole planet (all regions, freight
	# in transit, planet knowledge) once it holds more than region 1.
	var economy: Dictionary = SandboxWorkspace.session.export_workspace_json(RegionWorkspace.session)
	if not economy.get("ok", false): return economy
	var recovery_json: String = ensure_recovery().export_json()
	if recovery_json.is_empty() or recovery_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var sulfuric_json: String = ensure_sulfuric().export_json()
	if sulfuric_json.is_empty() or sulfuric_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var preheater_json: String = ensure_preheater().export_json()
	if preheater_json.is_empty() or preheater_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var metallurgy_json: String = ensure_metallurgy().export_json()
	if metallurgy_json.is_empty() or metallurgy_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var ceramics_json: String = ensure_ceramics().export_json()
	if ceramics_json.is_empty() or ceramics_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var fertilizer_json: String = ensure_fertilizer().export_json()
	if fertilizer_json.is_empty() or fertilizer_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var soap_json: String = ensure_soap().export_json()
	if soap_json.is_empty() or soap_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var elec_json: String = ensure_elec().export_json()
	if elec_json.is_empty() or elec_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var organic_json: String = ensure_organic().export_json()
	if organic_json.is_empty() or organic_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var dyeing_json: String = ensure_dyeing().export_json()
	if dyeing_json.is_empty() or dyeing_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var chlor_alkali_json: String = ensure_chlor_alkali().export_json()
	if chlor_alkali_json.is_empty() or chlor_alkali_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var high_pressure_json: String = ensure_high_pressure().export_json()
	if high_pressure_json.is_empty() or high_pressure_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var rubber_json: String = ensure_rubber().export_json()
	if rubber_json.is_empty() or rubber_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var resin_json: String = ensure_resin().export_json()
	if resin_json.is_empty() or resin_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var cellulose_json: String = ensure_cellulose().export_json()
	if cellulose_json.is_empty() or cellulose_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var nitric_json: String = ensure_nitric().export_json()
	if nitric_json.is_empty() or nitric_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var petroleum_json: String = ensure_petroleum().export_json()
	if petroleum_json.is_empty() or petroleum_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var fields := {"facility_json": facility_json, "schema": Archive.SCHEMA, "economic_revision": Archive.ECONOMIC_REVISION, "notebook_json": note.json, "lab_json": experiment.json, "lab_specimen": int(lab.research_specimen()) if lab.has_method("research_specimen") else 0, "recovery_json": recovery_json, "sulfuric_json": sulfuric_json, "preheater_json": preheater_json, "metallurgy_json": metallurgy_json, "ceramics_json": ceramics_json, "fertilizer_json": fertilizer_json, "soap_json": soap_json, "elec_json": elec_json, "organic_json": organic_json, "chlor_alkali_json": chlor_alkali_json, "dyeing_json": dyeing_json, "high_pressure_json": high_pressure_json, "rubber_json": rubber_json, "resin_json": resin_json, "cellulose_json": cellulose_json, "nitric_json": nitric_json, "petroleum_json": petroleum_json,
		"economy_json": economy.json, "world_json": RegionWorkspace.session.save_json(),
		"sandbox_active": SandboxWorkspace.active, "speed": SandboxWorkspace.speed, "elapsed_hours": SandboxWorkspace.elapsed_hours,
		"challenge_json": quest.json, "intro_page": intro_page, "hints_closed": hints_closed,
		"record_links": saved_links, "active_template": str(active_template),
		"active_sample": str(active_sample), "day": str(day)}
	if coal_gas != null and coal_gas.get_state().get("bench") != null:
		var coal_gas_json: String = coal_gas.export_json()
		if coal_gas_json.is_empty() or coal_gas_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
			return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
		fields["coal_gas_json"] = coal_gas_json
	for bench: Array in [[air_separation, "air_separation_json"], [coke_oven_gas, "coke_oven_gas_json"]]:
		var session: RefCounted = bench[0]
		if session != null and session.get_state().get("bench") != null:
			var bench_json: String = session.export_json()
			if bench_json.is_empty() or bench_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
				return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
			fields[bench[1]] = bench_json
	if fermentation != null and _ferm_has_data(fermentation):
		var ferm_json: String = fermentation.export_json()
		if ferm_json.is_empty() or ferm_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
			return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
		fields["fermentation_json"] = ferm_json
	for pf: Array in [[pharma, "pharma_json"], [food, "food_json"], [aluminium, "aluminium_json"], [radiation, "radiation_json"], [pot_materials, "pot_materials_json"]]:
		if pf[0] != null and pf[0].get_state().get("bench") != null:
			var pf_json: String = pf[0].export_json()
			if pf_json.is_empty() or pf_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
				return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
			fields[pf[1]] = pf_json
	if water != null and water.has_data():
		var water_json: String = water.export_json()
		if water_json.is_empty() or water_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
			return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
		fields["water_json"] = water_json
	for key: String in ADV_BENCHES:
		if adv.get(key) != null and adv[key].get_state().get("bench") != null:
			var adv_json: String = adv[key].export_json()
			if adv_json.is_empty() or adv_json.to_utf8_buffer().size() > 8 * 1024 * 1024:
				return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
			fields[_adv_field(key)] = adv_json
	var payload := JSON.stringify(fields)
	if payload.to_utf8_buffer().size() > MAX_BYTES:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var archive := Archive.encode(payload)
	if not archive.get("ok", false):
		return archive
	var temporary := path + ".tmp"
	var file := FileAccess.open(temporary, FileAccess.WRITE)
	if file == null:
		return failure(tr("notebook_workspace.save_workspace.error_3"), "notebook_workspace.save_workspace.error_3")
	file.store_string(archive.json)
	file.flush()
	var result := file.get_error()
	file.close()
	if result != OK:
		return failure(tr("notebook_workspace.save_workspace.error_4"), "notebook_workspace.save_workspace.error_4")
	if DirAccess.rename_absolute(ProjectSettings.globalize_path(temporary), ProjectSettings.globalize_path(path)) != OK:
		return failure(tr("notebook_workspace.save_workspace.error_5"), "notebook_workspace.save_workspace.error_5")
	return {"ok": true, "path": path}


func load_workspace(path: String = SAVE_PATH) -> Dictionary:
	var refused: Dictionary = SandboxWorkspace.refuse_while_advancing()
	if not refused.is_empty(): return refused
	if not FileAccess.file_exists(path):
		return failure(tr("notebook_workspace.load_workspace.error"), "notebook_workspace.load_workspace.error")
	var file := FileAccess.open(path, FileAccess.READ)
	if file == null:
		return failure(tr("notebook_workspace.load_workspace.error_2"), "notebook_workspace.load_workspace.error_2")
	if file.get_length() > MAX_BYTES:
		return failure(tr("notebook_workspace.save_workspace.error_2"), "notebook_workspace.save_workspace.error_2")
	var text := file.get_as_text()
	var read_error := file.get_error()
	file.close()
	if read_error != OK and read_error != ERR_FILE_EOF:
		return failure(tr("notebook_workspace.load_workspace.error_3"), "notebook_workspace.load_workspace.error_3")
	var archive := Archive.decode(text)
	if not archive.get("ok", false):
		return archive
	var payload: Dictionary = archive.payload
	if not payload.get("notebook_json") is String or not payload.get("lab_json") is String:
		return failure(tr("notebook_workspace.load_workspace.error_4"), "notebook_workspace.load_workspace.error_4")
	var candidate_note: RefCounted = ClassDB.instantiate("NotebookSession")
	var candidate_lab: RefCounted = ClassDB.instantiate("LabSession")
	var restored: Dictionary = candidate_note.restore_json(payload.notebook_json)
	if not restored.get("ok", false):
		return restored
	var replayed: Dictionary = candidate_lab.replay_record_json(payload.lab_json)
	if not replayed.get("ok", false):
		return replayed
	var candidate_challenge: RefCounted
	var quest_json: Variant = payload.get("challenge_json", "")
	if not quest_json is String:
		return failure(tr("notebook_workspace.load_workspace.error_5"), "notebook_workspace.load_workspace.error_5")
	if not quest_json.is_empty():
		candidate_challenge = ClassDB.instantiate("ChallengeSession")
		var quest_restored: Dictionary = candidate_challenge.restore_json(quest_json)
		if not quest_restored.get("ok", false):
			return quest_restored
	var saved_intro := _read_id(payload.get("intro_page", 3))
	if saved_intro < 0 or saved_intro > 3 or not payload.get("hints_closed", false) is bool:
		return failure(tr("notebook_workspace.load_workspace.error_6"), "notebook_workspace.load_workspace.error_6")
	var links: Variant = payload.get("record_links", {})
	if not links is Dictionary or not _valid_links(links, candidate_note.get_state()):
		return failure(tr("notebook_workspace.load_workspace.error_7"), "notebook_workspace.load_workspace.error_7")
	var normalized_links: Dictionary = {}
	for key: String in links:
		normalized_links[key] = {"sample_id": _read_id(links[key].get("sample_id", 0)), "template_id": _read_id(links[key].get("template_id", 0))}
	var template_id := _read_id(payload.get("active_template", 0))
	var sample_id := _read_id(payload.get("active_sample", 0))
	var saved_day := _read_id(payload.get("day", 1))
	var state: Dictionary = candidate_note.get_state()
	if not _has_id(state.templates, template_id) or not _has_id(state.samples, sample_id) or saved_day < 1:
		return failure(tr("notebook_workspace.load_workspace.error_8"), "notebook_workspace.load_workspace.error_8")
	# Validate facility data before committing any of the independent sessions.
	var candidate_facility: RefCounted = null
	if payload.has("facility_json"):
		if not payload.facility_json is String:
			return failure(tr("notebook_workspace.load_workspace.error_9"), "notebook_workspace.load_workspace.error_9")
		candidate_facility = load("res://scripts/facility_data.gd").new()
		var facility_restored: Dictionary = candidate_facility.restore_json(payload.facility_json)
		if not facility_restored.get("ok", false):
			return failure(tr("notebook_workspace.load_workspace.error_10") + str(facility_restored.get("error", tr("notebook_workspace.load_workspace.error_11"))))
	# Old bundles omit facility_json and retain the currently open facility.
	# Validate economics and world as candidates before any live state changes.
	var candidate_economy: RefCounted = ClassDB.instantiate("EconomySession")
	var candidate_world := WorldSession.new()
	var sandbox_active := true
	var saved_speed := 0
	var saved_hours := 0.0
	var research_finished := 0
	if payload.schema == Archive.SCHEMA:
		if not payload.get("economy_json") is String or not payload.get("world_json") is String or not payload.get("sandbox_active") is bool:
			return failure(tr("notebook_workspace.load_workspace.error_12"), "notebook_workspace.load_workspace.error_12")
		sandbox_active = payload.sandbox_active
		var economy_restored: Dictionary = candidate_economy.restore_json(payload.economy_json)
		if not economy_restored.get("ok", false): return economy_restored
		research_finished = int(economy_restored.get("research_finished", 0))
		var world_restored: Dictionary = candidate_world.load_json(payload.world_json)
		if not world_restored.get("ok", false): return world_restored
		var bound: Dictionary = candidate_economy.call("bind_regional_world", candidate_world)
		if not bound.get("ok", false): return bound
		var economy_state: Dictionary = candidate_economy.get_state()
		if sandbox_active and (int(economy_state.day) != int(world_restored.day) + 1):
			return failure(tr("notebook_workspace.load_workspace.error_13"), "notebook_workspace.load_workspace.error_13")
		if not payload.get("speed") is float and not payload.get("speed") is int:
			return failure(tr("notebook_workspace.load_workspace.error_14"), "notebook_workspace.load_workspace.error_14")
		if not payload.get("elapsed_hours") is float and not payload.get("elapsed_hours") is int:
			return failure(tr("notebook_workspace.load_workspace.error_15"), "notebook_workspace.load_workspace.error_15")
		saved_speed = int(payload.speed)
		saved_hours = float(payload.get("elapsed_hours", -1))
		if float(saved_speed) != float(payload.speed) or saved_speed not in [0, 1, 2, 4] or not is_finite(saved_hours) or saved_hours < 0:
			return failure(tr("notebook_workspace.load_workspace.error_15"), "notebook_workspace.load_workspace.error_15")
	else:
		# Schema 1 is migrated: experiments/notes/layout remain, the new economy
		# starts at day 1 with the current economy's configured funds/offers.
		candidate_economy.start(123)
		candidate_world.generate_region(8141)
		var transport: Dictionary = candidate_economy.configure_transport(candidate_world)
		if not transport.get("ok", false): return transport
		saved_day = 1
	var candidate_recovery: RefCounted = ClassDB.instantiate("RecoverySession")
	if payload.has("recovery_json"):
		if not payload.recovery_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var recovery_restored: Dictionary = candidate_recovery.restore_json(payload.recovery_json, candidate_note)
		if not recovery_restored.get("ok", false): return recovery_restored
	var candidate_sulfuric: RefCounted = ClassDB.instantiate("SulfuricSession")
	if payload.has("sulfuric_json"):
		if not payload.sulfuric_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var sulfuric_restored: Dictionary = candidate_sulfuric.restore_json(payload.sulfuric_json, candidate_note)
		if not sulfuric_restored.get("ok", false): return sulfuric_restored
	var candidate_preheater: RefCounted = ClassDB.instantiate("PreheaterSession")
	if payload.has("preheater_json"):
		if not payload.preheater_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var preheater_restored: Dictionary = candidate_preheater.restore_json(payload.preheater_json, candidate_note)
		if not preheater_restored.get("ok", false): return preheater_restored
	var candidate_metallurgy: RefCounted = ClassDB.instantiate("MetallurgySession")
	if payload.has("metallurgy_json"):
		if not payload.metallurgy_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var metallurgy_restored: Dictionary = candidate_metallurgy.restore_json(payload.metallurgy_json, candidate_note)
		if not metallurgy_restored.get("ok", false): return metallurgy_restored
	var candidate_ceramics: RefCounted = ClassDB.instantiate("CeramicsSession")
	if payload.has("ceramics_json"):
		if not payload.ceramics_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var ceramics_restored: Dictionary = candidate_ceramics.restore_json(payload.ceramics_json, candidate_note)
		if not ceramics_restored.get("ok", false): return ceramics_restored
	var candidate_fertilizer: RefCounted = ClassDB.instantiate("FertilizerSession")
	if payload.has("fertilizer_json"):
		if not payload.fertilizer_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var fertilizer_restored: Dictionary = candidate_fertilizer.restore_json(payload.fertilizer_json, candidate_note)
		if not fertilizer_restored.get("ok", false): return fertilizer_restored
	var candidate_soap: RefCounted = ClassDB.instantiate("SoapSession")
	if payload.has("soap_json"):
		if not payload.soap_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var soap_restored: Dictionary = candidate_soap.restore_json(payload.soap_json, candidate_note)
		if not soap_restored.get("ok", false): return soap_restored
	var candidate_elec: RefCounted = ClassDB.instantiate("ElecSession")
	if payload.has("elec_json"):
		if not payload.elec_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var elec_restored: Dictionary = candidate_elec.restore_json(payload.elec_json, candidate_note)
		if not elec_restored.get("ok", false): return elec_restored
	var candidate_organic: RefCounted = ClassDB.instantiate("OrganicSession")
	if payload.has("organic_json"):
		if not payload.organic_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var organic_restored: Dictionary = candidate_organic.restore_json(payload.organic_json, candidate_note)
		if not organic_restored.get("ok", false): return organic_restored
	var candidate_chlor_alkali: RefCounted = ClassDB.instantiate("ChlorAlkaliSession")
	if payload.has("chlor_alkali_json"):
		if not payload.chlor_alkali_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var chlor_alkali_restored: Dictionary = candidate_chlor_alkali.restore_json(payload.chlor_alkali_json, candidate_note)
		if not chlor_alkali_restored.get("ok", false): return chlor_alkali_restored
	var candidate_dyeing: RefCounted = ClassDB.instantiate("DyeingSession")
	if payload.has("dyeing_json"):
		if not payload.dyeing_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var dyeing_restored: Dictionary = candidate_dyeing.restore_json(payload.dyeing_json, candidate_note)
		if not dyeing_restored.get("ok", false): return dyeing_restored
	var candidate_high_pressure: RefCounted = ClassDB.instantiate("HighPressureSession")
	if payload.has("high_pressure_json"):
		if not payload.high_pressure_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var high_pressure_restored: Dictionary = candidate_high_pressure.restore_json(payload.high_pressure_json, candidate_note)
		if not high_pressure_restored.get("ok", false): return high_pressure_restored
	# HP1f-1.2: a save without a coal gas bench has none.
	var candidate_coal_gas: RefCounted = null
	if payload.has("coal_gas_json"):
		if not payload.coal_gas_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		candidate_coal_gas = ClassDB.instantiate("HighPressureSession")
		var coal_gas_restored: Dictionary = candidate_coal_gas.restore_json(payload.coal_gas_json, candidate_note)
		if not coal_gas_restored.get("ok", false): return coal_gas_restored
	# HP1f-2.2: a save without an air separation or coke-oven gas bench has none.
	var candidate_benches := {}
	for field: String in ["air_separation_json", "coke_oven_gas_json"]:
		if not payload.has(field): continue
		if not payload[field] is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var restored_bench: RefCounted = ClassDB.instantiate("HighPressureSession")
		var bench_restored: Dictionary = restored_bench.restore_json(payload[field], candidate_note)
		if not bench_restored.get("ok", false): return bench_restored
		candidate_benches[field] = restored_bench
	var candidate_rubber: RefCounted = ClassDB.instantiate("RubberLabSession")
	if payload.has("rubber_json"):
		if not payload.rubber_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var rubber_restored: Dictionary = candidate_rubber.restore_json(payload.rubber_json, candidate_note)
		if not rubber_restored.get("ok", false): return rubber_restored
	# POLY1c-3: saves from before have no resin bench.
	var candidate_resin: RefCounted = ClassDB.instantiate("ResinLabSession")
	if payload.has("resin_json"):
		if not payload.resin_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var resin_restored: Dictionary = candidate_resin.restore_json(payload.resin_json, candidate_note)
		if not resin_restored.get("ok", false): return resin_restored
	# POLY1d-3: saves from before have no regenerated-cellulose bench.
	var candidate_cellulose: RefCounted = ClassDB.instantiate("CelluloseLabSession")
	if payload.has("cellulose_json"):
		if not payload.cellulose_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var cellulose_restored: Dictionary = candidate_cellulose.restore_json(payload.cellulose_json, candidate_note)
		if not cellulose_restored.get("ok", false): return cellulose_restored
	var candidate_nitric: RefCounted = ClassDB.instantiate("NitricSession")
	if payload.has("nitric_json"):
		if not payload.nitric_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var nitric_restored: Dictionary = candidate_nitric.restore_json(payload.nitric_json, candidate_note)
		if not nitric_restored.get("ok", false): return nitric_restored
	# PET1c-2: saves from before have no petroleum bench.
	var candidate_petroleum: RefCounted = ClassDB.instantiate("PetroleumLabSession")
	if payload.has("petroleum_json"):
		if not payload.petroleum_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var petroleum_restored: Dictionary = candidate_petroleum.restore_json(payload.petroleum_json, candidate_note)
		if not petroleum_restored.get("ok", false): return petroleum_restored
	# FERM1-3: saves from before have no fermentation bench.
	var candidate_fermentation: RefCounted = null
	if payload.has("fermentation_json"):
		if not payload.fermentation_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		candidate_fermentation = ClassDB.instantiate("FermLabSession")
		var ferm_restored: Dictionary = candidate_fermentation.restore_json(payload.fermentation_json, candidate_note)
		if not ferm_restored.get("ok", false): return ferm_restored
	# FERM2-4: saves from before have no pharmaceutical or food bench.
	var candidate_pf := {}
	# ELEC4S・NUC1S: nor an aluminium or a radiation bench.
	var bench_classes := {"pharma": "PharmaFoodLabSession", "food": "PharmaFoodLabSession", "aluminium": "AluminiumSession", "radiation": "NuclearSession", "pot_materials": "PotMaterialsSession"}
	for key: String in bench_classes:
		if payload.has(key + "_json"):
			if not payload[key + "_json"] is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
			var pf_session: RefCounted = ClassDB.instantiate(bench_classes[key])
			var pf_restored: Dictionary = pf_session.restore_json(payload[key + "_json"], candidate_note)
			if not pf_restored.get("ok", false): return pf_restored
			candidate_pf[key] = pf_session
	# ADV1S: saves from before have no field-j bench.
	var candidate_adv := {}
	for key: String in ADV_BENCHES:
		var field := _adv_field(key)
		if payload.has(field):
			if not payload[field] is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
			var adv_session: RefCounted = ClassDB.instantiate("AdvBenchSession")
			adv_session.configure(key)
			var adv_restored: Dictionary = adv_session.restore_json(payload[field], candidate_note)
			if not adv_restored.get("ok", false): return adv_restored
			candidate_adv[key] = adv_session
	# RT1b-2: the bench shows a specimen in research custody: mark the
	# restored session as its mirror again (never live material).
	var lab_specimen := _read_id(payload.get("lab_specimen", 0))
	if lab_specimen < 0: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
	if lab_specimen > 0:
		if candidate_economy == null or not candidate_economy.has_method("research_mirror"): return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var mirrored: Dictionary = candidate_economy.research_mirror(candidate_lab, lab_specimen)
		if not mirrored.get("ok", false): return mirrored
	# Commit only after every independent restore and reference check passes.
	# UI3: requests still prepared belong to the world being replaced.
	SandboxWorkspace.cancel_requests()
	if candidate_facility != null:
		FacilityWorkspace.data = candidate_facility
	notebook = candidate_note
	var candidate_water: RefCounted = ClassDB.instantiate("WaterBenchSession")
	if payload.has("water_json"):
		if not payload.water_json is String: return failure(tr("notebook_workspace.load_workspace.error_16"), "notebook_workspace.load_workspace.error_16")
		var water_restored: Dictionary = candidate_water.restore_json(payload.water_json)
		if not water_restored.get("ok", false): return water_restored
	recovery = candidate_recovery
	sulfuric = candidate_sulfuric
	preheater = candidate_preheater
	metallurgy = candidate_metallurgy
	ceramics = candidate_ceramics
	fertilizer = candidate_fertilizer
	soap = candidate_soap
	elec = candidate_elec
	organic = candidate_organic
	chlor_alkali = candidate_chlor_alkali
	dyeing = candidate_dyeing
	high_pressure = candidate_high_pressure
	coal_gas = candidate_coal_gas
	air_separation = candidate_benches.get("air_separation_json")
	coke_oven_gas = candidate_benches.get("coke_oven_gas_json")
	rubber = candidate_rubber
	resin = candidate_resin
	cellulose = candidate_cellulose
	nitric = candidate_nitric
	petroleum = candidate_petroleum
	fermentation = candidate_fermentation
	pharma = candidate_pf.get("pharma")
	food = candidate_pf.get("food")
	adv = candidate_adv
	aluminium = candidate_pf.get("aluminium")
	radiation = candidate_pf.get("radiation")
	pot_materials = candidate_pf.get("pot_materials")
	water = candidate_water
	lab = candidate_lab
	challenge = candidate_challenge
	intro_page = saved_intro
	hints_closed = payload.get("hints_closed", false)
	record_links = normalized_links
	active_template = template_id
	active_sample = sample_id
	day = saved_day
	SandboxWorkspace.session = candidate_economy
	SandboxWorkspace.active = sandbox_active
	SandboxWorkspace.speed = saved_speed
	SandboxWorkspace.elapsed_hours = saved_hours
	SandboxWorkspace.pending_guide = false
	RegionWorkspace.session = candidate_world
	RegionWorkspace.reset_region()
	RegionWorkspace.accept(candidate_world.get_view())
	# W3: show the region that was shown when the game was saved.
	if sandbox_active and candidate_economy.has_method("region_list"):
		var listed: Dictionary = candidate_economy.call("region_list")
		if listed.get("ok", false) and int(listed.get("displayed", 1)) != 1:
			RegionWorkspace.set_region(int(listed.displayed))
	# RT2: hand work an older save left running has ended on loading: its
	# records and panel results are handed over now.
	if research_finished > 0:
		var handed: Dictionary = SandboxWorkspace.research_after()
		if not handed.get("ok", false): return handed
	SandboxWorkspace.changed.emit()
	return {"ok": true, "state": state}


func _valid_links(links: Dictionary, state: Dictionary) -> bool:
	for key: Variant in links:
		var link: Variant = links[key]
		if _read_id(key) < 1 or not link is Dictionary:
			return false
		if not _has_id(state.records, _read_id(key), true) or not _has_id(state.samples, _read_id(link.get("sample_id", 0))) or not _has_id(state.templates, _read_id(link.get("template_id", 0))):
			return false
	return true


func _read_id(value: Variant) -> int:
	if value is String:
		return int(value) if value.is_valid_int() and str(int(value)) == value and int(value) >= 0 else -1
	if value is int:
		return value if value >= 0 else -1
	if value is float and is_finite(value) and value >= 0 and value <= 9007199254740991.0 and floor(value) == value:
		return int(value)
	return -1


func _has_id(items: Array, id: int, record: bool = false) -> bool:
	if id == 0:
		return true
	for item: Dictionary in items:
		if int(item.metadata.id if record else item.id) == id:
			return true
	return false


func _ferm_has_data(ferm_session: RefCounted) -> bool:
	var st: Dictionary = ferm_session.get_state()
	if st.get("bench") != null:
		return true
	var hyps: Variant = st.get("hypotheses", {})
	if hyps is Dictionary:
		for k: Variant in hyps:
			var h: Dictionary = hyps[k]
			if not str(h.get("sugars", "")).is_empty() or not str(h.get("temperature", "")).is_empty() or not str(h.get("makes_methanol", "")).is_empty() or not str(h.get("tar_tolerant", "")).is_empty():
				return true
	return false


## `detail` names the failed check for the developer log: several checks
## share the same on-screen text.
func failure(message: String, detail: String = "") -> Dictionary:
	if message == tr("notebook_workspace.failure.message") and not detail.is_empty():
		push_warning("Workspace diagnostic: " + detail)
	elif message in [tr("notebook_workspace.failure.text"), tr("notebook_workspace.failure.text_2"), tr("notebook_workspace.load_workspace.error_15"), tr("notebook_workspace.load_workspace.error_14"), tr("notebook_workspace.save_workspace.error_2"), tr("notebook_workspace.failure.text_3"), tr("notebook_workspace.failure.text_4"), tr("notebook_workspace.load_workspace.error_12"), tr("notebook_workspace.load_workspace.error_13"), tr("notebook_workspace.failure.text_5"), tr("notebook_workspace.load_workspace.error_16")]:
		push_warning("Sandbox data diagnostic: " + message + ("" if detail.is_empty() else " (" + detail + ")"))
		message = tr("notebook_workspace.failure.message")
	return {"ok": false, "error": {"kind": "WorkspaceError", "message": message}}


func record_process(data: RefCounted) -> Dictionary:
	ensure_sessions()
	if data.process_session == null or data.process_report.is_empty():
		return failure(tr("notebook_workspace.record_process.error"), "notebook_workspace.record_process.error")
	var state: Dictionary = notebook.get_state()
	var id := next_id(state.records)
	var metadata := {"id": id, "date": {"day": day, "second_of_day": 0},
		"purpose": SavedText.process_purpose(str(data.settings().scale)),
		"method": SavedText.PROCESS_METHOD, "aliquot": "process-%d" % id,
		"conditions": {}, "notes": SavedText.PROCESS_NOTES,
		"sample_id": null, "template_id": null}
	return notebook.insert_process_record(data.process_session, metadata)
