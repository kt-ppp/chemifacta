extends "res://scripts/high_pressure_panel.gd"
## HP1f-2.2 (docs/design/hp1-high-pressure.md 「HP1f-2.1 の答えと HP1f-2.2 の
## 文言」): the 「コークス炉ガス」 tab of the 「高圧の実験」 screen. Three columns
## as the coal gas tab's: materials and containers (left); the bench's
## operations in one column — the water wash, the ammonia water wash, the
## drying, the cold separation and the analyses — the draft queue and the
## results (centre); the research notebook (right). The bench is a
## HighPressureSession of its own, and its research work, estimates, locks and
## records are its own (research key "coke-oven-gas"). The research column is
## the shared NOTE2d column, predicting the hydrogen's purity; the blank run
## is an option of the analyses.

const COKE_KEY := "coke-oven-gas"
const COKE_NOTES := ["hp_panel.note.coke_equilibrium"]
## The newest containers each operation takes by default.
const COKE_AUTOS := {
	"coke_ammonia_wash": ["cokewashed"],
	"dry": ["cokesweet"],
	"coke_separate": ["dried", "cokesweet"],
	"coal_analyse": ["cokeh2", "cokec2h4", "cokech4", "coketail"],
	"coal_trace": ["cokeh2", "cokec2h4", "cokech4", "coketail"],
}

var wash_atm: SpinBox
var wash_water_kg: SpinBox
var wash_water_c: SpinBox
var ammonia_kg: SpinBox
var ammonia_c: SpinBox
var separate_flow: SpinBox
var ethylene_c: SpinBox
var methane_c: SpinBox
var nitrogen_mol: SpinBox
var nitrogen_wash_c: SpinBox
var nitrogen_stages: SpinBox
var expand_check: CheckBox
var precool_check: CheckBox
var trace_sample_ml: SpinBox
var coal_analyse_blank: CheckBox
var trace_blank: CheckBox


func _ready() -> void:
	_readings = load("res://scripts/elec_panel.gd")
	work_key = COKE_KEY
	# Its columns stand inside the high-pressure screen's own panel.
	add_theme_stylebox_override("panel", StyleBoxEmpty.new())
	session = NotebookWorkspace.ensure_coke_oven_gas()
	session.open_coke_bench()
	var shell := View.column(self)
	_shell = shell
	var body := View.row(shell)
	body.name = "CokeColumns"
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
	var toxic := View.label(tr("hp_panel.note.coke_toxic"), "MutedLabel", true)
	toxic.name = "CokeToxicNote"
	frame.add_child(toxic)


func _result_notes() -> Array:
	return COKE_NOTES


## One column, in the order the gas goes.
func _build_sections(col: VBoxContainer) -> void:
	var box := _section(col, "coke")
	_build_water_wash(box)
	_build_ammonia_wash(box)
	_build_dry(box)
	_build_separate(box)
	_build_coke_analyses(box)


func _build_water_wash(parent: VBoxContainer) -> void:
	var box := _operation(parent, "coke_water_wash")
	_gas_choice(box, "coke_water_wash", "CokeWaterWashGas")
	wash_atm = _value_row(box, "hp_panel.input.scrub_pressure", 10.0, 50.0, 1.0, 25.0, "CokeWashPressure")
	wash_water_kg = _value_row(box, "hp_panel.input.scrub_water", 0.1, 1000.0, 0.1, 300.0, "CokeWashWater")
	wash_water_c = _value_row(box, "hp_panel.input.water_temperature", 5.0, 25.0, 1.0, 15.0, "CokeWashWaterTemperature")
	_action_button(box, "coke_water_wash", "CokeWaterWash", _queue_water_wash)


func _build_ammonia_wash(parent: VBoxContainer) -> void:
	var box := _operation(parent, "coke_ammonia_wash")
	_gas_choice(box, "coke_ammonia_wash", "CokeAmmoniaWashGas")
	ammonia_kg = _value_row(box, "hp_panel.input.ammonia_water", 0.1, 20.0, 0.1, 10.0, "CokeAmmoniaWater")
	ammonia_c = _value_row(box, "hp_panel.input.liquor_temperature", 5.0, 35.0, 1.0, 20.0, "CokeAmmoniaTemperature")
	_action_button(box, "coke_ammonia_wash", "CokeAmmoniaWash", _queue_ammonia_wash)


func _build_separate(parent: VBoxContainer) -> void:
	var box := _operation(parent, "coke_separate")
	_gas_choice(box, "coke_separate", "CokeSeparateGas")
	separate_flow = _value_row(box, "hp_panel.input.flow", 0.001, 120.0, 0.5, 10.0, "CokeSeparateFlow")
	ethylene_c = _value_row(box, "hp_panel.input.ethylene_temperature", -140.0, -70.0, 1.0, -110.0, "CokeEthyleneTemperature")
	methane_c = _value_row(box, "hp_panel.input.methane_temperature", -195.0, -145.0, 1.0, -180.0, "CokeMethaneTemperature")
	nitrogen_mol = _value_row(box, "hp_panel.input.liquid_nitrogen", 0.1, 40.0, 0.1, 4.0, "CokeLiquidNitrogen")
	nitrogen_wash_c = _value_row(box, "hp_panel.input.wash_temperature", -209.0, -188.0, 1.0, -205.0, "CokeWashTemperature")
	nitrogen_stages = _value_row(box, "hp_panel.input.wash_stages", 3.0, 30.0, 1.0, 8.0, "CokeWashStages")
	expand_check = CheckBox.new()
	expand_check.name = "CokeExpandHydrogen"
	expand_check.text = tr("hp_panel.input.expand_hydrogen")
	expand_check.button_pressed = true
	box.add_child(expand_check)
	precool_check = CheckBox.new()
	precool_check.name = "CokePrecool"
	precool_check.text = tr("hp_panel.input.precool")
	box.add_child(precool_check)
	_action_button(box, "coke_separate", "CokeSeparate", _queue_separate)


func _build_coke_analyses(parent: VBoxContainer) -> void:
	var hempel := _operation(parent, "coal_analyse")
	gas_choices["coal_analyse"] = _dropdown(View.row(hempel), "CokeAnalyseGas")
	_action_button(hempel, "coal_analyse", "CokeAnalyse", func(): _queue_analysis(coal_analyse_blank, "coal_analyse", "gas", gas_choices["coal_analyse"]))
	coal_analyse_blank = StudyColumn.blank_check(hempel, "CokeAnalyseBlank", false)

	var trace := _operation(parent, "coal_trace")
	gas_choices["coal_trace"] = _dropdown(View.row(trace), "CokeTraceGas")
	trace_sample_ml = _value_row(trace, "hp_panel.input.sample", 10.0, 100000.0, 10.0, 1000.0, "CokeTraceSample")
	_action_button(trace, "coal_trace", "CokeTrace", func(): _queue_analysis(trace_blank, "coal_trace", "gas", gas_choices["coal_trace"], {"sample_l": trace_sample_ml.value / 1000.0}))
	trace_blank = StudyColumn.blank_check(trace, "CokeTraceBlank")


func _fill_choices() -> void:
	_fill(gas_choices["coke_water_wash"], GAS_TAGS, [], "coke-oven-gas")
	_fill(gas_choices["coke_ammonia_wash"], GAS_TAGS, COKE_AUTOS.coke_ammonia_wash, "auto:cokewashed")
	_fill(gas_choices["dry"], GAS_TAGS, COKE_AUTOS.dry, "auto:cokesweet")
	_fill(gas_choices["coke_separate"], GAS_TAGS, COKE_AUTOS.coke_separate, "auto:dried")
	_fill(gas_choices["coal_analyse"], GAS_TAGS, COKE_AUTOS.coal_analyse, "auto:cokeh2")
	_fill(gas_choices["coal_trace"], GAS_TAGS, COKE_AUTOS.coal_trace, "auto:cokeh2")


func _queue_water_wash() -> void:
	_queue_gas("coke_water_wash", {"pressure_atm": wash_atm.value, "water_kg": snappedf(wash_water_kg.value, 0.1), "water_c": wash_water_c.value})


func _queue_ammonia_wash() -> void:
	_queue_gas("coke_ammonia_wash", {"liquor_kg": snappedf(ammonia_kg.value, 0.1), "temperature_c": ammonia_c.value})


func _queue_separate() -> void:
	_queue_gas("coke_separate", {"flow_mol_s": snappedf(separate_flow.value, 0.5), "ethylene_c": ethylene_c.value, "methane_c": methane_c.value,
		"liquid_nitrogen_mol": snappedf(nitrogen_mol.value, 0.1), "wash_c": nitrogen_wash_c.value, "wash_stages": int(nitrogen_stages.value),
		"expand_hydrogen": expand_check.button_pressed, "precool": precool_check.button_pressed})


func _own_record(record: Dictionary) -> bool:
	return record_is_coke(record)


## The hydrogen's purity by the Hempel burette.
func _evidence_wanted() -> Array:
	return [["CoalAnalyseGas", "hp-hydrogen-fraction", SavedText.HP_ANALYSE]]


## The research column's prediction is of the hydrogen's purity.
func _study_spec() -> Dictionary:
	var spec := super()
	spec["number"] = {"spin": {"min": 0.0, "max": 100.0, "step": 0.1, "suffix": " %", "value": 95.0},
		"tolerance": {"min": 0.1, "max": 50.0, "step": 0.1, "suffix": " %", "value": 2.0},
		"label": func(v: float): return tr("hp_panel.predict_hydrogen") % ("%.1f" % v),
		"statement": func(v: float): return SavedText.coke_prediction_hydrogen(v),
		"unit": func(): return "Fraction", "scale": func(): return 0.01}
	return spec
