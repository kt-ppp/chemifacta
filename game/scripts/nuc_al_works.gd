extends RefCounted
## NUC1S / ELEC4S: the parts of the works panel that belong to the radioactive-ore
## works, the aluminium works and the alumina works (docs/design/nuc1-nuclear.md
## 「核の画面の文言」, docs/design/elec1-electrochemistry.md 「ELEC4 の画面の
## 文言」), and of the anode and fluoride works (「ELEC4-5 の画面の文言」). The
## works panel calls these; nothing here knows a true composition,
## nuclide amount or count rate.

const View = preload("res://scripts/research_notebook.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")

const NUC_KINDS := ["uranium_works", "monazite_works", "radium_room"]
const AL_KINDS := ["aluminium_works", "alumina_works", "anode_works", "fluoride_works"]
## ELEC4-5S: the two works of the potline's materials, their makes (the first is
## the form's), the day's goods and outlets.
const POT_KINDS := ["anode_works", "fluoride_works"]
const POT_MAKES := {"anode_works": ["anode_petroleum_coke", "anode_oven_coke"], "fluoride_works": ["cryolite", "aluminium_fluoride"]}
const POT_MAKE_KEYS := {"anode_petroleum_coke": "works.pot.make.anode_petroleum_coke", "anode_oven_coke": "works.pot.make.anode_oven_coke", "cryolite": "works.pot.make.cryolite", "aluminium_fluoride": "works.pot.make.aluminium_fluoride"}
const POT_ITEM_KEYS := {"fluorspar": "works.pot.item.fluorspar", "sulfuric_acid": "works.pot.item.sulfuric_acid", "soda_ash": "works.pot.item.soda_ash", "alumina": "works.pot.item.alumina", "carbon_anode": "works.pot.item.carbon_anode", "cryolite": "works.pot.item.cryolite", "aluminium_fluoride": "works.pot.item.aluminium_fluoride", "pitch": "works.pot.item.pitch"}
const POT_RELEASED_KEYS := {"anode-flue": "works.pot.released.anode_flue", "fluoride-residue": "works.pot.released.fluoride_residue", "fluoride-liquor": "works.pot.released.fluoride_liquor", "fluoride-vent": "works.pot.released.fluoride_vent", "fluoride-vapour": "works.pot.released.fluoride_vapour"}
const POT_SHORT_KEYS := {"petroleum_coke": "works.pot.limit.petroleum_coke", "coke": "works.pot.limit.coke", "pitch": "works.pot.limit.pitch"}
## Form defaults of the nuclear works' daily feed, kg.
const NUC_DEFAULT_KG := {"uranium_works": 1000.0, "monazite_works": 1000.0, "radium_room": 100.0}
const MATERIALS := ["lead", "water", "concrete"]
const MATERIAL_KEYS := {"lead": "works.nuc.material.lead", "water": "works.nuc.material.water", "concrete": "works.nuc.material.concrete"}
const STATIONS := ["feed", "product"]
const STATION_KEYS := {"feed": "works.nuc.station.feed", "product": "works.nuc.station.product"}
const SAFEGUARDS := [["drip_tray", "works.nuc.safeguard.drip_tray"], ["dust_enclosure", "works.nuc.safeguard.dust_enclosure"]]
## Stoppages: code -> [text key, label style].
const NUC_REASONS := {
	"no_radioactive_residue": ["works.nuc.reason.no_residue", "MutedLabel"],
	"waste_full": ["works.nuc.reason.waste_full", "WarningLabel"],
	"dose_limit": ["works.nuc.reason.dose_limit", "WarningLabel"],
	"no_reagent_funds": ["works.alizarin.reason.no_reagent_funds", "WarningLabel"],
}
const AL_REASONS := {
	"no_power": ["works.ammonia.reason.no_power", "MutedLabel"],
	"no_reagent_road": ["works.al.reason.no_road", "MutedLabel"],
	"no_reagent_funds": ["works.alizarin.reason.no_reagent_funds", "WarningLabel"],
	"operating_funds": ["factory_operation.reason.operating_funds", "WarningLabel"],
	"no_fuel": ["works.reason.no_fuel", "MutedLabel"],
	"no_water": ["works.reason.water_short", "MutedLabel"],
	"no_bauxite": ["works.al.reason.no_bauxite", "MutedLabel"],
	"no_petroleum_coke": ["works.pot.reason.no_petroleum_coke", "MutedLabel"],
	"no_coke": ["works.reason.no_coke", "MutedLabel"],
	"no_pitch": ["works.pot.reason.no_pitch", "MutedLabel"],
	"merchant_cap": ["works.al.reason.merchant_cap", "WarningLabel"],
}
const AL_LIMITS := {
	"power": "works.al.reduced.power",
	"water": "works.reduced.water",
	"funds": "works.reduced.funds",
	"reagent_funds": "works.reduced.funds",
	"reagent_road": "works.resin.reduced_reagent_road",
	"fuel": "works.nitric.reduced",
	"bauxite": "works.nitric.reduced",
	"merchant_cap": "works.al.reduced.merchant_cap",
}
## Refusals of the commands.
const ERRORS := {
	"invalid_nuc_ventilation": "works.nuc.error.ventilation",
	"invalid_nuc_shield": "works.nuc.error.shield",
	"invalid_nuc_distance": "works.nuc.error.distance",
	"invalid_nuc_roster": "works.nuc.error.roster",
	"invalid_nuc_safeguard": "works.nuc.error.safeguard",
	"no_contamination": "works.nuc.error.no_contamination",
	"no_uranium_yellow": "works.nuc.error.no_uranium_yellow",
	"no_thorium_nitrate": "works.nuc.error.no_thorium_nitrate",
	"no_rare_earth_oxalate": "works.nuc.error.no_rare_earth_oxalate",
	"no_radium_chloride": "works.nuc.error.no_radium_chloride",
	"no_radioactive_store": "works.nuc.error.no_radioactive_store",
	"no_aluminium": "works.al.error.no_aluminium",
}


static func tr_key(key: String) -> String:
	return str(TranslationServer.translate(key))


## Three significant figures; whole numbers from 100.
static func number(value: float) -> String:
	if value == 0.0: return "0"
	if absf(value) >= 100.0: return Bar.grouped("%d" % roundi(value))
	var decimals := clampi(2 - int(floorf(log(absf(value)) / log(10.0))), 0, 9)
	return ("%%.%df" % decimals) % value


## The sentence of a refused command, or "" when it is not one of these.
static func error_text(refused: Dictionary, kind: String = "") -> String:
	var error: Dictionary = refused.get("error", {})
	if str(error.get("kind", "")) != "works": return ""
	var code := str(error.get("code", ""))
	if code == "no_power" and kind == "aluminium_works": return tr_key("works.al.error.no_power")
	return tr_key(ERRORS[code]) if ERRORS.has(code) else ""


## The stoppage and cut-short lines; null when the shared ones apply.
static func reason_lines(item: Dictionary) -> Variant:
	var kind := str(item.get("kind", ""))
	var reason := str(item.get("reason", ""))
	if kind in NUC_KINDS:
		return [[tr_key(NUC_REASONS[reason][0]), NUC_REASONS[reason][1]]] if NUC_REASONS.has(reason) else null
	if not kind in AL_KINDS: return null
	if AL_REASONS.has(reason): return [[tr_key(AL_REASONS[reason][0]), AL_REASONS[reason][1]]]
	var last: Variant = item.get("last")
	var day: Variant = (last as Dictionary).get("ferm") if last is Dictionary else null
	if str(item.get("status", "")) == "running" and day is Dictionary and POT_SHORT_KEYS.has(str(day.get("limit", ""))):
		return [[tr_key("works.adv.limit") % tr_key(POT_SHORT_KEYS[str(day.limit)]), "MutedLabel"]]
	if str(item.get("status", "")) == "running" and day is Dictionary and AL_LIMITS.has(str(day.get("limit", ""))):
		return [[tr_key(AL_LIMITS[str(day.limit)]), "MutedLabel"]]
	return null


static func _line(parent: Control, text: String, node_name: String, style: String = "MonoLabel") -> Label:
	var label := View.label(text, style, true)
	label.name = node_name
	parent.add_child(label)
	return label


## A value with its sentence as the label (updated as it changes), and 「変更」.
static func _setting(parent: Control, key: String, node_name: String, value: float, low: float, high: float, step: float, apply: Callable, whole: bool = false) -> SpinBox:
	var text := tr_key(key)
	var shown := func(v: float) -> String: return text % (roundi(v) if whole else number(v))
	var label := _line(parent, shown.call(value), node_name + "Label", "")
	var row := View.row(parent)
	var spin := SpinBox.new()
	spin.name = node_name
	spin.min_value = low
	spin.max_value = maxf(high, low)
	spin.step = step
	spin.set_value_no_signal(value)
	spin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	spin.custom_minimum_size = Vector2(120, 28)
	row.add_child(spin)
	spin.value_changed.connect(func(v: float): label.text = shown.call(v))
	if apply.is_valid():
		var button := View.button(row, tr_key("mine.rate.apply"), func(): apply.call(spin.value))
		button.name = node_name + "Apply"
	return spin


# ------------------------------------------------------------- nuclear works

## `command` is (method, args) -> Dictionary on the shown region.
static func add_nuclear_details(details: VBoxContainer, works: Dictionary, read: Dictionary, command: Callable, selected: Vector2) -> void:
	var id := int(works.works_id)
	var last: Variant = works.get("last")
	var day: Variant = (last as Dictionary).get("nuc") if last is Dictionary else null
	if day is Dictionary:
		var rows := [
			["Feed", "works.nuc.row.feed", [number(float(day.feed_kg))]],
			["Reagent", "works.nuc.row.reagent", [number(float(day.reagent_kg)), Bar.grouped(str(int(day.reagent_silver)))]],
			["Residue", "works.nuc.row.residue", [number(float(day.residue_kg))]],
			["Liquor", "works.nuc.row.liquor", [number(float(day.liquor_kg))]],
			["Gas", "works.nuc.row.gas", [number(float(day.gas_kg))]],
			["Hours", "works.nuc.row.hours", [number(float(day.step_hours))]],
			["FeedDose", "works.nuc.row.feed_dose", [number(float(day.feed_msv_per_h))]],
			["Dose", "works.nuc.row.dose", [number(float(day.dose_msv))]],
			["DoseYear", "works.nuc.row.dose_year", [number(float(day.dose_year_msv))]],
			["Radon", "works.nuc.row.radon", [number(float(day.radon_bq_per_m3))]],
			["Air", "works.nuc.row.ventilation", [number(float(day.ventilation_per_hour))]],
			["Needed", "works.nuc.row.needed", [int(day.needed)]],
			["Roster", "works.nuc.row.roster", [int(day.roster)]],
			["Floor", "works.nuc.row.floor", [number(float(day.floor_msv_per_h))]],
		]
		for entry: Array in rows:
			_line(details, tr_key(entry[1]) % entry[2], "WorksNuc%s_%d" % [entry[0], id])
	var state: Variant = works.get("nuc_works")
	if not state is Dictionary: return
	_add_exposure(details, id, day)
	_add_safety(details, id, state, command)
	_add_floor(details, id, state, command)
	_add_stores(details, id, read.get("radioactive", {}), command, selected)


static func _add_exposure(details: VBoxContainer, id: int, day: Variant) -> void:
	_line(details, tr_key("nuc_panel.exposure.title"), "WorksNucExposureTitle_%d" % id, "HeadingLabel")
	if day is Dictionary:
		_line(details, tr_key("nuc_panel.exposure.year") % number(float(day.dose_year_msv)), "WorksNucExposureYear_%d" % id)
		if bool(day.over_limit):
			_line(details, tr_key("nuc_panel.exposure.over"), "WorksNucExposureOver_%d" % id, "WarningLabel")
	# Always shown: the limit is a setting of this game.
	_line(details, tr_key("nuc_panel.exposure.note"), "WorksNucExposureNote_%d" % id, "MutedLabel")


static func _add_safety(details: VBoxContainer, id: int, state: Dictionary, command: Callable) -> void:
	_line(details, tr_key("works.nuc.safety.title"), "WorksNucSafetyTitle_%d" % id, "HeadingLabel")
	_setting(details, "works.nuc.row.ventilation", "WorksNucVentilation_%d" % id, float(state.ventilation_per_hour), float(state.ventilation_min), float(state.ventilation_max), 0.5,
		func(v: float): command.call("set_nuc_ventilation_in", [id, v]))
	for station: String in STATIONS:
		var at: Dictionary = state.get(station, {})
		_line(details, tr_key(STATION_KEYS[station]), "WorksNucStation_%s_%d" % [station, id], "")
		var material := OptionButton.new()
		material.name = "WorksNucMaterial_%s_%d" % [station, id]
		for code: String in MATERIALS: View.add_option(material, tr_key(MATERIAL_KEYS[code]), code)
		View.choose(material, str(at.material) if at.get("material") != null else "lead")
		details.add_child(material)
		var most := 0.0
		for code: String in state.shield_max_cm: most = maxf(most, float(state.shield_max_cm[code]))
		_setting(details, "works.nuc.safety.thickness", "WorksNucShield_%s_%d" % [station, id], float(at.get("thickness_cm", 0.0)), 0.0, most, 0.5,
			func(v: float): command.call("set_nuc_shield_in", [id, station, str(View.value(material)), v]))
		_setting(details, "works.nuc.safety.distance", "WorksNucDistance_%s_%d" % [station, id], float(at.distance_m), float(at.distance_min_m), float(state.distance_max_m), 0.5,
			func(v: float): command.call("set_nuc_distance_in", [id, station, v]))
	_setting(details, "works.nuc.safety.roster", "WorksNucRosterSetting_%d" % id, float(state.roster), float(state.needed), float(state.roster_max), 1.0,
		func(v: float): command.call("set_nuc_roster_in", [id, roundi(v)]), true)
	for safeguard: Array in SAFEGUARDS:
		var code: String = safeguard[0]
		var box := CheckBox.new()
		box.name = "WorksNuc_%s_%d" % [code, id]
		var fitted := bool(state.get(code, false))
		box.text = tr_key(safeguard[1]) if fitted else "%s · %s" % [tr_key(safeguard[1]), tr_key("mine.quote.construction") % Bar.grouped(str(int(state.get(code + "_silver", 0))))]
		box.set_pressed_no_signal(fitted)
		box.disabled = fitted
		box.toggled.connect(func(on: bool):
			if on: command.call("add_nuc_safeguard_in", [id, code]))
		details.add_child(box)
	_line(details, tr_key("works.nuc.safety.note"), "WorksNucSafetyNote_%d" % id, "MutedLabel")


static func _add_floor(details: VBoxContainer, id: int, state: Dictionary, command: Callable) -> void:
	var floor_state: Variant = state.get("contamination")
	if not floor_state is Dictionary: return
	_line(details, tr_key("works.nuc.floor.title"), "WorksNucFloorTitle_%d" % id, "HeadingLabel")
	var rows := [
		["Place", "%s %s" % [tr_key("nuc_panel.exposure.place"), tr_key("works.result.place") % ["%.2f" % (float(floor_state.x_m) / 1000.0), "%.2f" % (float(floor_state.z_m) / 1000.0)]]],
		["Mass", tr_key("works.nuc.record.mass") % number(float(floor_state.kg))],
		["Activity", tr_key("works.nuc.record.activity") % number(float(floor_state.bq))],
		["Rate", tr_key("nuc_panel.exposure.rate") % number(float(floor_state.dose_msv_per_h))],
		["First", "%s %d" % [tr_key("works.nuc.record.first_day"), int(floor_state.first_day)]],
		["Last", "%s %d" % [tr_key("works.nuc.record.last_day"), int(floor_state.last_day)]],
	]
	for entry: Array in rows:
		_line(details, entry[1], "WorksNucFloor%s_%d" % [entry[0], id])
	var button := View.button(details, tr_key("works.nuc.floor.clean"), func(): command.call("clean_nuc_floor_in", [id]))
	button.name = "WorksNucClean_%d" % id


static func _add_stores(details: VBoxContainer, id: int, radioactive: Dictionary, command: Callable, selected: Vector2) -> void:
	var kg := float(radioactive.get("kg", 0.0))
	if kg > 0.0:
		_line(details, tr_key("works.nuc.record.mass") % number(kg), "WorksNucStore_%d" % id)
		var button := View.button(details, tr_key("works.nuc.dispose"), func(): command.call("dispose_radioactive_in", [roundi(selected.x), roundi(selected.y)]))
		button.name = "WorksNucDispose_%d" % id
	var index := 0
	for site: Dictionary in radioactive.get("sites", []):
		var rows := [
			tr_key("works.result.place") % ["%.2f" % (float(site.x_m) / 1000.0), "%.2f" % (float(site.z_m) / 1000.0)],
			tr_key("works.nuc.record.mass") % number(float(site.kg)),
			tr_key("works.nuc.record.activity") % number(float(site.bq)),
			tr_key("nuc_panel.exposure.rate") % number(float(site.dose_msv_per_h)),
			tr_key("works.nuc.record.radon") % number(float(site.radon_bq_per_s)),
			tr_key("works.nuc.record.distance") % number(float(site.warehouse_distance_m)),
			"%s %d" % [tr_key("works.nuc.record.first_day"), int(site.first_day)],
			"%s %d" % [tr_key("works.nuc.record.last_day"), int(site.last_day)],
		]
		_line(details, "\n".join(rows), "WorksNucSite%d_%d" % [index, id])
		index += 1


# --------------------------------------------- aluminium and alumina works

## The alumina circuit's two inputs; `apply` is (temperature, stages), or none
## in the build form.
static func alumina_inputs(parent: Control, prefix: String, limits: Dictionary, setting: Dictionary, apply: Callable = Callable()) -> Dictionary:
	var inputs := {}
	var send := func(_value: float): apply.call(roundi((inputs.digestion as SpinBox).value), roundi((inputs.stages as SpinBox).value))
	inputs.digestion = _setting(parent, "works.al.alumina.digestion", prefix + "Digestion",
		float(setting.get("digestion_c", limits.get("digestion_default_c", 0))), float(limits.get("digestion_min_c", 0)), float(limits.get("digestion_max_c", 400)), 1.0,
		send if apply.is_valid() else Callable(), true)
	inputs.stages = _setting(parent, "works.al.alumina.stages", prefix + "Stages",
		float(setting.get("wash_stages", limits.get("wash_stages_default", 1))), 1.0, float(limits.get("wash_stages_max", 1)), 1.0,
		send if apply.is_valid() else Callable(), true)
	return inputs


## ELEC4-5S: the make and the setting of an anode or fluoride works; `apply` is
## (make, pitch percent, temperature), or none in the build form. A cryolite
## works has no setting.
static func pot_inputs(parent: Control, prefix: String, kind: String, limits: Dictionary, setting: Dictionary, apply: Callable = Callable()) -> Dictionary:
	var inputs := {}
	var send := func(_value: Variant):
		var values := pot_values(kind, inputs)
		apply.call(values[0], values[1], values[2])
	var make := View.option(parent, tr_key("works.resin.method"))
	make.name = prefix + "Make"
	for code: String in POT_MAKES[kind]: View.add_option(make, tr_key(POT_MAKE_KEYS[code]), code)
	View.choose(make, str(setting.get("make", POT_MAKES[kind][0])))
	inputs.make = make
	var box := View.column(parent)
	box.name = prefix + "Setting"
	if kind == "anode_works":
		inputs.binder = _setting(box, "works.pot.setting.binder", prefix + "Binder",
			float(setting.get("binder_percent", limits.get("binder_default_percent", 0))), float(limits.get("binder_min_percent", 0)), float(limits.get("binder_max_percent", 100)), 1.0,
			send if apply.is_valid() else Callable())
		inputs.celsius = _setting(box, "works.pot.setting.baking", prefix + "Baking",
			float(setting.get("baking_c", limits.get("baking_default_c", 0))), float(limits.get("baking_min_c", 0)), float(limits.get("baking_max_c", 2000)), 1.0,
			send if apply.is_valid() else Callable(), true)
	else:
		inputs.celsius = _setting(box, "works.pot.setting.tube", prefix + "Tube",
			float(setting.get("tube_c", limits.get("tube_default_c", 0))), float(limits.get("tube_min_c", 0)), float(limits.get("tube_max_c", 2000)), 1.0,
			send if apply.is_valid() else Callable(), true)
		var shown := func(): box.visible = str(View.value(make)) == "aluminium_fluoride"
		shown.call()
		make.item_selected.connect(func(_index: int): shown.call())
	if apply.is_valid():
		make.item_selected.connect(send)
	return inputs


## [make, pitch percent, temperature] of the form.
static func pot_values(kind: String, inputs: Dictionary) -> Array:
	var binder := roundi((inputs.binder as SpinBox).value) if kind == "anode_works" else 0
	return [str(View.value(inputs.make)), binder, roundi((inputs.celsius as SpinBox).value)]


## The last day of an anode or fluoride works: the feed, what it used (the
## region's and the merchants'), what it made and let out, coal, water and silver.
static func _add_pot_day(details: VBoxContainer, works: Dictionary) -> void:
	var id := int(works.works_id)
	var last: Variant = works.get("last")
	var day: Variant = (last as Dictionary).get("ferm") if last is Dictionary else null
	if not day is Dictionary: return
	_line(details, tr_key("works.ferm.row.used") % Bar.mass_number(float(day.get("feed_kg", 0.0))), "WorksPotFeed_%d" % id)
	# The fluoride works' own reagents are not among what it bought.
	var used := {}
	for source: String in ["used_kg", "own_kg"]:
		var goods: Dictionary = day.get(source, {})
		for code: String in goods:
			used[code] = float(used.get(code, 0.0)) + float(goods[code])
	for code: String in POT_ITEM_KEYS:
		if float(used.get(code, 0.0)) > 0.0:
			_line(details, tr_key("works.ferm.row.item_used") % [tr_key(POT_ITEM_KEYS[code]), Bar.mass_number(float(used[code]))], "WorksPotUsed_%s_%d" % [code, id])
	var outputs: Dictionary = (last as Dictionary).get("outputs_t", {})
	for code: String in POT_ITEM_KEYS:
		if float(outputs.get(code, 0.0)) > 0.0:
			_line(details, tr_key("works.ferm.row.item_out") % [tr_key(POT_ITEM_KEYS[code]), Bar.mass_number(float(outputs[code]) * 1000.0)], "WorksPotOut_%s_%d" % [code, id])
	_line(details, tr_key("works.resin.row.coal") % ("%.3f" % float(day.get("coal_t", 0.0))), "WorksPotCoal_%d" % id)
	_line(details, tr_key("works.resin.row.water") % ("%.3f" % float(day.get("water_t", 0.0))), "WorksPotWater_%d" % id)
	var released: Dictionary = day.get("released_kg", {})
	for port: String in POT_RELEASED_KEYS:
		if float(released.get(port, 0.0)) > 0.0:
			_line(details, tr_key("works.ferm.row.released") % [Bar.mass_number(float(released[port])), tr_key(POT_RELEASED_KEYS[port])], "WorksPotReleased_%s_%d" % [port.replace("-", "_"), id])
	if int(day.get("reagent_silver", 0)) > 0:
		_line(details, tr_key("works.resin.row.merchant_silver") % Bar.grouped(str(int(day.reagent_silver))), "WorksPotSilver_%d" % id)


static func add_aluminium_details(details: VBoxContainer, works: Dictionary, read: Dictionary, command: Callable) -> void:
	var id := int(works.works_id)
	var kind := str(works.kind)
	var last: Variant = works.get("last")
	if kind in POT_KINDS:
		pot_inputs(details, "WorksPot_%d" % id, kind, read.get("aluminium_limits", {}), works.get("pot_setting", {}),
			func(make: String, binder: int, celsius: int): command.call("set_pot_works_in", [id, make, binder, celsius]))
		_add_pot_day(details, works)
		return
	if kind == "alumina_works":
		alumina_inputs(details, "WorksAlumina_%d" % id, read.get("aluminium_limits", {}), works.get("alumina_setting", {}),
			func(celsius: int, stages: int): command.call("set_alumina_works_in", [id, celsius, stages]))
		var made: Variant = (last as Dictionary).get("alumina_day") if last is Dictionary else null
		if made is Dictionary:
			_line(details, tr_key("works.al.row.alumina") % number(float(made.alumina_t)), "WorksAluminaOut_%d" % id)
			_line(details, tr_key("works.al.row.soda") % number(float(made.soda_t)), "WorksAluminaSoda_%d" % id)
			_line(details, tr_key("works.al.row.red_mud") % number(float(made.red_mud_t)), "WorksAluminaMud_%d" % id)
		return
	var day: Variant = (last as Dictionary).get("aluminium") if last is Dictionary else null
	if day is Dictionary:
		var rows := [
			["Metal", "works.al.rate", float(day.metal_t)],
			["Power", "works.al.row.dc", float(day.dc_kwh)],
			["Alumina", "works.al.row.alumina", float(day.alumina_t)],
			["Anode", "works.al.row.anode", float(day.anode_t)],
			["Fume", "works.al.row.fume", float(day.fume_kg)],
		]
		for entry: Array in rows:
			_line(details, tr_key(entry[1]) % number(entry[2]), "WorksAl%s_%d" % [entry[0], id])
		var sludge := float(day.get("sludge_kg", 0.0))
		if sludge > 0.0:
			_line(details, tr_key("works.ferm.row.released") % [Bar.mass_number(sludge), tr_key("works.pot.released.pot_sludge")], "WorksAlSludge_%d" % id)
	for note: Array in [["OwnGoods", "works.al.note.own_goods"], ["AnodeAsh", "works.al.note.anode_ash"]]:
		_line(details, tr_key(note[1]), "WorksAlNote%s_%d" % [note[0], id], "MutedLabel")
