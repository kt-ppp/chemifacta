extends "res://scripts/high_pressure_panel.gd"
## HP1f-1.2 (docs/design/hp1-high-pressure.md 「HP1f-1.2」): the 「石炭のガス」
## tab of the 「高圧の実験」 screen. Three columns as the high-pressure bench's:
## materials and containers (left); the coal gas bench's operations in one
## column from the generator to the analyses, the draft queue and the results
## (centre); the research notebook (right). The bench is a HighPressureSession
## of its own, and its research work, estimates, locks and records are its own
## (research key "coal-gas").

const COAL_KEY := "coal-gas"
const COAL_NOTES := ["hp_panel.note.equilibrium", "hp_panel.note.rate", "hp_panel.note.residual", "hp_panel.note.coal_generator", "hp_panel.note.coal_poison"]
## The newest containers each operation takes by default (also ones the same
## work makes first).
const COAL_AUTOS := {
	"mix": ["watergas", "producergas", "mixed"],
	"shift": ["mixed", "watergas"],
	"scrub": ["shifted"],
	"compress": ["scrubbed", "mixed", "dried"],
	"copper": ["pressed"],
	"dry": ["coppered", "scrubbed", "pressed"],
	"synthesis": ["dried", "pressed"],
	"coal_analyse": ["coppered", "shifted", "scrubbed", "dried"],
	"coal_trace": ["coppered", "dried"],
}

var generator: OptionButton
var coke_g: SpinBox
var steam_ratio: SpinBox
var shift_inlet_c: SpinBox
var scrub_atm: SpinBox
var scrub_water_kg: SpinBox
var scrub_water_c: SpinBox
var liquor_choice: OptionButton
var liquor_l: SpinBox
var liquor_c: SpinBox
var spent_choice: OptionButton
var regenerate_c: SpinBox
var trace_sample_ml: SpinBox
var coal_analyse_blank: CheckBox
var trace_blank: CheckBox


func _ready() -> void:
	_readings = load("res://scripts/elec_panel.gd")
	work_key = COAL_KEY
	# Its columns stand inside the high-pressure screen's own panel.
	add_theme_stylebox_override("panel", StyleBoxEmpty.new())
	session = NotebookWorkspace.ensure_coal_gas()
	session.open_coal_bench()
	var shell := View.column(self)
	_shell = shell
	var body := View.row(shell)
	body.name = "CoalColumns"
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
	var toxic := View.label(tr("hp_panel.note.coal_toxic"), "MutedLabel", true)
	toxic.name = "CoalToxicNote"
	frame.add_child(toxic)


func _result_notes() -> Array:
	return COAL_NOTES


## One column, in the order the gas goes.
func _build_sections(col: VBoxContainer) -> void:
	var box := _section(col, "coal")
	_build_generate(box)
	_build_mix(box)
	_build_shift(box)
	_build_scrub(box)
	_build_compress(box)
	_build_copper(box)
	_build_regenerate(box)
	_build_dry(box)
	_build_tube(box)
	_build_coal_analyses(box)
	mix_first_mol.value = 14.0
	mix_second_mol.value = 7.8


func _build_generate(parent: VBoxContainer) -> void:
	var box := _operation(parent, "generate")
	generator = _named_choice(box, tr("hp_panel.input.generator"), "CoalGenerator")
	View.add_option(generator, tr(GENERATOR_KEYS.water_gas), "water_gas")
	View.add_option(generator, tr(GENERATOR_KEYS.producer_gas), "producer_gas")
	generator.select(0)
	coke_g = _value_row(box, "hp_panel.input.coke", 10.0, 2000.0, 10.0, 200.0, "CoalCokeGrams")
	_action_button(box, "generate", "CoalGenerate", _queue_generate)


func _build_shift(parent: VBoxContainer) -> void:
	var box := _operation(parent, "shift")
	_gas_choice(box, "shift", "CoalShiftGas")
	steam_ratio = _value_row(box, "hp_panel.input.steam_ratio", 0.5, 10.0, 0.1, 3.0, "CoalSteamRatio")
	shift_inlet_c = _value_row(box, "hp_panel.input.inlet", 200.0, 700.0, 1.0, 450.0, "CoalShiftInlet")
	_action_button(box, "shift", "CoalShift", _queue_shift)


func _build_scrub(parent: VBoxContainer) -> void:
	var box := _operation(parent, "scrub")
	_gas_choice(box, "scrub", "CoalScrubGas")
	scrub_atm = _value_row(box, "hp_panel.input.scrub_pressure", 1.0, 100.0, 1.0, 25.0, "CoalScrubPressure")
	scrub_water_kg = _value_row(box, "hp_panel.input.scrub_water", 0.1, 1000.0, 0.1, 40.0, "CoalScrubWater")
	scrub_water_c = _value_row(box, "hp_panel.input.water_temperature", 0.0, 60.0, 1.0, 15.0, "CoalScrubTemperature")
	_action_button(box, "scrub", "CoalScrub", _queue_scrub)


func _build_copper(parent: VBoxContainer) -> void:
	var box := _operation(parent, "copper")
	_gas_choice(box, "copper", "CoalCopperGas")
	liquor_choice = _dropdown(View.row(box), "CoalLiquor")
	liquor_l = _value_row(box, "hp_panel.input.liquor", 0.1, 20.0, 0.1, 2.0, "CoalLiquorLitres")
	liquor_c = _value_row(box, "hp_panel.input.liquor_temperature", -10.0, 60.0, 1.0, 10.0, "CoalLiquorTemperature")
	_action_button(box, "copper", "CoalCopper", _queue_copper)


func _build_regenerate(parent: VBoxContainer) -> void:
	var box := _operation(parent, "regenerate")
	spent_choice = _dropdown(View.row(box), "CoalSpentLiquor")
	regenerate_c = _value_row(box, "salt_panel.input.temperature", 20.0, 100.0, 1.0, 70.0, "CoalRegenerateTemperature")
	_action_button(box, "regenerate", "CoalRegenerate", _queue_regenerate)


func _build_coal_analyses(parent: VBoxContainer) -> void:
	var hempel := _operation(parent, "coal_analyse")
	gas_choices["coal_analyse"] = _dropdown(View.row(hempel), "CoalAnalyseGas")
	_action_button(hempel, "coal_analyse", "CoalAnalyse", _queue_coal_analyse)
	coal_analyse_blank = StudyColumn.blank_check(hempel, "CoalAnalyseBlank", false)

	var trace := _operation(parent, "coal_trace")
	gas_choices["coal_trace"] = _dropdown(View.row(trace), "CoalTraceGas")
	trace_sample_ml = _value_row(trace, "hp_panel.input.sample", 10.0, 100000.0, 10.0, 1000.0, "CoalTraceSample")
	_action_button(trace, "coal_trace", "CoalTrace", _queue_trace)
	trace_blank = StudyColumn.blank_check(trace, "CoalTraceBlank")

	_build_titrate(parent)


func _fill_choices() -> void:
	_fill(gas_choices["mix_first"], GAS_TAGS, COAL_AUTOS.mix, "auto:watergas")
	_fill(gas_choices["mix_second"], GAS_TAGS, COAL_AUTOS.mix, "auto:producergas")
	for key: String in ["shift", "scrub", "compress", "copper", "dry", "synthesis", "coal_analyse", "coal_trace"]:
		_fill(gas_choices[key], GAS_TAGS, COAL_AUTOS[key], "auto:" + str(COAL_AUTOS[key][0]))
	_fill_titrate()
	_fill(liquor_choice, ["copper_liquor", "leanliquor"], ["leanliquor"], "coal-copper-liquor")
	_fill(spent_choice, ["spentliquor"], ["spentliquor"], "auto:spentliquor")


func _queue_generate() -> void:
	add_step({"kind": "generate", "generator": str(View.value(generator)), "coke_g": snappedf(coke_g.value, 1.0)})


func _queue_shift() -> void:
	_queue_gas("shift", {"steam_ratio": snappedf(steam_ratio.value, 0.1), "inlet_c": shift_inlet_c.value})


func _queue_scrub() -> void:
	_queue_gas("scrub", {"pressure_atm": scrub_atm.value, "water_kg": snappedf(scrub_water_kg.value, 0.1), "water_c": scrub_water_c.value})


func _queue_copper() -> void:
	_queue_gas("copper", {"liquor": str(View.value(liquor_choice)), "liquor_l": snappedf(liquor_l.value, 0.1), "temperature_c": liquor_c.value})


func _queue_regenerate() -> void:
	_queue_choice("regenerate", "liquor", spent_choice, {"temperature_c": regenerate_c.value})


func _queue_coal_analyse() -> void:
	_queue_analysis(coal_analyse_blank, "coal_analyse", "gas", gas_choices["coal_analyse"])


func _queue_trace() -> void:
	_queue_analysis(trace_blank, "coal_trace", "gas", gas_choices["coal_trace"], {"sample_l": trace_sample_ml.value / 1000.0})


func _own_record(record: Dictionary) -> bool:
	return record_is_coal(record)


## A little carbon monoxide by iodine pentoxide, else the Hempel burette's.
func _evidence_wanted() -> Array:
	return [
		["CoalMeasureCarbonMonoxide", "coal-trace-carbon-monoxide-fraction", SavedText.COAL_MONOXIDE],
		["CoalAnalyseGas", "coal-carbon-monoxide-fraction", SavedText.HP_ANALYSE],
	]


## The research column's prediction is of carbon monoxide.
func _study_spec() -> Dictionary:
	var spec := super()
	spec["number"] = {"spin": {"min": 0.0, "max": 100.0, "step": 0.001, "suffix": " %", "value": 0.015},
		"tolerance": {"min": 0.001, "max": 50.0, "step": 0.001, "suffix": " %", "value": 0.05},
		"label": func(v: float): return tr("hp_panel.predict_monoxide") % ("%.3f" % v),
		"statement": func(v: float): return SavedText.coal_prediction_monoxide(v),
		"unit": func(): return "Fraction", "scale": func(): return 0.01}
	return spec
