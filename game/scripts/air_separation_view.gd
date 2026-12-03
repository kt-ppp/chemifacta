extends "res://scripts/high_pressure_panel.gd"
## HP1f-2.2 (docs/design/hp1-high-pressure.md 「HP1f-2.1 の答えと HP1f-2.2 の
## 文言」): the 「空気の分離」 tab of the 「高圧の実験」 screen. Three columns as
## the coal gas tab's: materials and containers (left); the air bench's
## operations in one column — liquefy, boil off, run a plant, analyse — the
## draft queue and the results (centre); the research notebook (right). The
## bench is a HighPressureSession of its own, and its research work,
## estimates, locks and records are its own (research key "air-separation").
## The research column is the shared NOTE2d column; the blank run is an
## option of the analysis.

const AIR_KEY := "air-separation"
const AIR_NOTES := ["hp_panel.note.air_provisional"]
## The newest containers each operation takes by default.
const AIR_AUTOS := {
	"air_boil_off": ["airliquid", "airrest"],
	"analyse": ["airo2", "airn2", "airvapour", "airgas", "airwaste"],
}
const MACHINES := ["linde", "claude"]
const COLUMN_KINDS := ["single", "double"]
## The research column's targets: [value, container kind, derived value,
## default percent, label key].
const TARGETS := [
	["oxygen", "airo2", "hp-oxygen-fraction", 95.0, "hp_panel.predict_oxygen"],
	["nitrogen", "airn2", "hp-residue-fraction", 98.0, "hp_panel.predict_nitrogen"],
]

var liquefy_machine: OptionButton
var liquefy_air_mol: SpinBox
var liquefy_atm: SpinBox
var liquefy_flow: SpinBox
var liquefy_engine_fraction: SpinBox
var liquefy_engine_c: SpinBox
var liquefy_precool: CheckBox
var boil_fraction: SpinBox
var boil_atm: SpinBox
var plant_machine: OptionButton
var plant_columns: OptionButton
var plant_air_mol: SpinBox
var plant_atm: SpinBox
var plant_flow: SpinBox
var plant_stages_first: SpinBox
var plant_stages_second: SpinBox
var plant_engine_fraction: SpinBox
var plant_engine_c: SpinBox
var plant_precool: CheckBox
var target_choice: OptionButton


func _ready() -> void:
	_readings = load("res://scripts/elec_panel.gd")
	work_key = AIR_KEY
	# Its columns stand inside the high-pressure screen's own panel.
	add_theme_stylebox_override("panel", StyleBoxEmpty.new())
	session = NotebookWorkspace.ensure_air_separation()
	session.open_air_bench()
	var shell := View.column(self)
	_shell = shell
	var body := View.row(shell)
	body.name = "AirColumns"
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	_lock_root = body
	_build_samples(body)
	_build_operations(body)
	_build_notebook(body)
	status = View.label("", "DangerLabel", true)
	status.name = "HpStatus"
	shell.add_child(status)
	SandboxWorkspace.changed.connect(_world_changed)
	refresh()


func _build_warnings(frame: VBoxContainer) -> void:
	var cold := View.label(tr("hp_panel.note.air_cold"), "MutedLabel", true)
	cold.name = "AirColdNote"
	frame.add_child(cold)


func _result_notes() -> Array:
	return AIR_NOTES


## One column, in the order the air goes.
func _build_sections(col: VBoxContainer) -> void:
	var box := _section(col, "air")
	_build_liquefy(box)
	_build_boil_off(box)
	_build_plant(box)
	_build_air_analysis(box)


func _machine_choice(parent: Control, node_name: String) -> OptionButton:
	var choice := _named_choice(parent, tr("hp_panel.input.machine"), node_name)
	for machine: String in MACHINES:
		View.add_option(choice, tr("hp_panel.machine." + machine), machine)
	choice.select(0)
	return choice


## A check box (「予冷する」), on by default.
func _precool_check(parent: Control, node_name: String) -> CheckBox:
	var check := CheckBox.new()
	check.name = node_name
	check.text = tr("hp_panel.input.precool")
	check.button_pressed = true
	check.toggled.connect(func(_on: bool): if not draft.is_empty(): _refresh_estimates())
	parent.add_child(check)
	return check


func _build_liquefy(parent: VBoxContainer) -> void:
	var box := _operation(parent, "air_liquefy")
	liquefy_machine = _machine_choice(box, "AirLiquefyMachine")
	liquefy_air_mol = _value_row(box, "hp_panel.input.air", 1.0, 400.0, 1.0, 100.0, "AirLiquefyAir")
	liquefy_atm = _value_row(box, "hp_panel.input.outlet_pressure", 2.0, 600.0, 1.0, 200.0, "AirLiquefyPressure")
	liquefy_flow = _value_row(box, "hp_panel.input.flow", 0.0124, 62.0, 0.1, 1.2, "AirLiquefyFlow")
	liquefy_engine_fraction = _value_row(box, "hp_panel.input.engine_fraction", 5.0, 80.0, 5.0, 30.0, "AirLiquefyEngine")
	liquefy_engine_c = _value_row(box, "hp_panel.input.inlet", -150.0, -15.0, 1.0, -50.0, "AirLiquefyEngineInlet")
	liquefy_precool = _precool_check(box, "AirLiquefyPrecool")
	liquefy_machine.item_selected.connect(func(_i: int): _sync_engine())
	_action_button(box, "air_liquefy", "AirLiquefy", _queue_liquefy)


func _build_boil_off(parent: VBoxContainer) -> void:
	var box := _operation(parent, "air_boil_off")
	gas_choices["air_boil_off"] = _dropdown(View.row(box), "AirBoilLiquid")
	boil_fraction = _value_row(box, "hp_panel.input.boil_fraction", 5.0, 95.0, 5.0, 50.0, "AirBoilFraction")
	boil_atm = _value_row(box, "hp_panel.input.scrub_pressure", 0.5, 30.0, 0.5, 1.0, "AirBoilPressure")
	_action_button(box, "air_boil_off", "AirBoilOff", _queue_boil_off)


func _build_plant(parent: VBoxContainer) -> void:
	var box := _operation(parent, "air_plant")
	plant_machine = _machine_choice(box, "AirPlantMachine")
	plant_columns = _named_choice(box, tr("hp_panel.input.columns"), "AirPlantColumns")
	for kind: String in COLUMN_KINDS:
		View.add_option(plant_columns, tr("hp_panel.columns." + kind), kind)
	plant_columns.select(1)
	plant_air_mol = _value_row(box, "hp_panel.input.air", 1.0, 400.0, 1.0, 100.0, "AirPlantAir")
	plant_atm = _value_row(box, "hp_panel.input.outlet_pressure", 2.0, 600.0, 1.0, 80.0, "AirPlantPressure")
	plant_flow = _value_row(box, "hp_panel.input.flow", 0.0124, 62.0, 0.1, 1.2, "AirPlantFlow")
	plant_stages_first = _value_row(box, "hp_panel.input.column_stages", 3.0, 80.0, 1.0, 20.0, "AirPlantStagesFirst", Callable(), func(): return "hp_panel.input.first_column_stages" if str(View.value(plant_columns)) == "double" else "hp_panel.input.column_stages")
	plant_stages_second = _value_row(box, "hp_panel.input.second_column_stages", 3.0, 80.0, 1.0, 30.0, "AirPlantStagesSecond")
	plant_engine_fraction = _value_row(box, "hp_panel.input.engine_fraction", 5.0, 80.0, 5.0, 30.0, "AirPlantEngine")
	plant_engine_c = _value_row(box, "hp_panel.input.inlet", -150.0, -15.0, 1.0, -50.0, "AirPlantEngineInlet")
	plant_precool = _precool_check(box, "AirPlantPrecool")
	plant_machine.item_selected.connect(func(_i: int): _sync_engine())
	plant_columns.item_selected.connect(func(_i: int): _sync_engine())
	plant_columns.item_selected.connect(func(_i: int): plant_stages_first.value_changed.emit(plant_stages_first.value))
	_action_button(box, "air_plant", "AirPlant", _queue_plant)
	_sync_engine()


## The engine's rows only with the Claude machine, the upper column's stages
## only with the double column.
func _sync_engine() -> void:
	for pair: Array in [[liquefy_machine, [liquefy_engine_fraction, liquefy_engine_c]], [plant_machine, [plant_engine_fraction, plant_engine_c]]]:
		var machine: OptionButton = pair[0]
		for spin: SpinBox in pair[1]:
			if spin != null: spin.get_parent().visible = str(View.value(machine)) == "claude"
	if plant_stages_second != null: plant_stages_second.get_parent().visible = str(View.value(plant_columns)) == "double"


func _build_air_analysis(parent: VBoxContainer) -> void:
	var analyse := _operation(parent, "analyse")
	gas_choices["analyse"] = _dropdown(View.row(analyse), "AirAnalyseGas")
	_action_button(analyse, "analyse", "AirAnalyse", func(): _queue_analysis(analyse_blank, "analyse", "gas", gas_choices["analyse"]))
	analyse_blank = StudyColumn.blank_check(analyse, "AirAnalyseBlank", false)


func _fill_choices() -> void:
	_fill(gas_choices["air_boil_off"], ["airliquid", "airrest"], AIR_AUTOS.air_boil_off, "auto:airliquid")
	_fill(gas_choices["analyse"], GAS_TAGS, AIR_AUTOS.analyse, "auto:airo2")


func _queue_liquefy() -> void:
	var step := {"kind": "air_liquefy", "machine": str(View.value(liquefy_machine)), "air_mol": snappedf(liquefy_air_mol.value, 1.0),
		"pressure_atm": liquefy_atm.value, "flow_mol_s": snappedf(liquefy_flow.value, 0.1), "precool": liquefy_precool.button_pressed}
	if str(step.machine) == "claude":
		step["engine_fraction"] = snappedf(liquefy_engine_fraction.value, 5.0) / 100.0
		step["engine_c"] = liquefy_engine_c.value
	add_step(_with_engine(step))


func _queue_boil_off() -> void:
	_queue_choice("air_boil_off", "liquid", gas_choices["air_boil_off"], {"fraction": snappedf(boil_fraction.value, 5.0) / 100.0, "pressure_atm": boil_atm.value})


func _queue_plant() -> void:
	var step := {"kind": "air_plant", "machine": str(View.value(plant_machine)), "columns": str(View.value(plant_columns)),
		"air_mol": snappedf(plant_air_mol.value, 1.0), "pressure_atm": plant_atm.value, "flow_mol_s": snappedf(plant_flow.value, 0.1),
		"stages_first": int(plant_stages_first.value), "precool": plant_precool.button_pressed}
	if str(step.columns) == "double": step["stages_second"] = int(plant_stages_second.value)
	if str(step.machine) == "claude":
		step["engine_fraction"] = snappedf(plant_engine_fraction.value, 5.0) / 100.0
		step["engine_c"] = plant_engine_c.value
	add_step(_with_engine(step))


## The steps always carry the engine's two inputs (zero for a valve).
func _with_engine(step: Dictionary) -> Dictionary:
	if not step.has("engine_fraction"): step["engine_fraction"] = 0.0
	if not step.has("engine_c"): step["engine_c"] = 0.0
	if str(step.kind) == "air_plant" and not step.has("stages_second"): step["stages_second"] = 0
	return step


func _own_record(record: Dictionary) -> bool:
	return record_is_air(record)


# --- the research column -----------------------------------------------------

## The notebook column, its prediction's target (nitrogen or oxygen) above it.
func _build_notebook(parent: Control) -> void:
	var frame := View.panel(parent, tr("recovery_panel.ready.label_10"), 300)
	var scroll := View.scrollbox(frame)
	scroll.name = "HpNotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)
	target_choice = _dropdown(right, "AirTarget")
	for entry: Array in TARGETS:
		View.add_option(target_choice, tr(NAMES[entry[1]]), entry[0])
	target_choice.select(0)
	study_column = StudyColumn.new(_study_spec())
	study_column.build(right)
	_alias_study_column()
	target_choice.item_selected.connect(func(_i: int):
		predicted.value = float(_target()[3])
		study_column.render())
	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = "HpRecords"
	records.add_theme_constant_override("separation", 6)


func _target() -> Array:
	var chosen := str(View.value(target_choice)) if target_choice != null and target_choice.item_count > 0 else "oxygen"
	for entry: Array in TARGETS:
		if str(entry[0]) == chosen: return entry
	return TARGETS[0]


## Its reading: the oxygen, or the rest (nitrogen and the argon with it).
func _evidence_wanted() -> Array:
	return [["HpAnalyseGas", str(_target()[2]), SavedText.HP_ANALYSE]]


func _study_spec() -> Dictionary:
	var spec := super()
	spec["number"] = {"spin": {"min": 0.0, "max": 100.0, "step": 0.1, "suffix": " %", "value": float(TARGETS[0][3])},
		"tolerance": {"min": 0.1, "max": 50.0, "step": 0.1, "suffix": " %", "value": 1.0},
		"label": func(v: float): return tr(str(_target()[4])) % ("%.1f" % v),
		"statement": func(v: float): return SavedText.air_prediction_oxygen(v) if str(_target()[0]) == "oxygen" else SavedText.air_prediction_nitrogen(v),
		"unit": func(): return "Fraction", "scale": func(): return 0.01}
	return spec
