extends PanelContainer
## HP1c-1 (docs/design/hp1c-screens.md): the 「高圧の実験」 screen. Three
## columns — materials and containers (left); the operations of the chosen
## tab (原料のガス / 圧縮と合成 / 分析), the draft queue and the results grouped
## by work (centre); the research notebook (right). The native
## HighPressureSession owns the bench and its chemistry and returns only
## gauges, readings and what is seen; this script renders its state and
## drafts. Its research work, estimates and locks use the key
## "high-pressure". HP1f-1.2: the 「石炭のガス」 tab is coal_gas_view.gd, a
## bench, work and notebook column of its own.

const KEY := "high-pressure"
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Metallurgy = preload("res://scripts/metallurgy_panel.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
## Loaded when its tab is first shown (it extends this script).
const COAL_VIEW := "res://scripts/coal_gas_view.gd"
## HP1f-2.2: the 「空気の分離」 and 「コークス炉ガス」 tabs, likewise.
const AIR_VIEW := "res://scripts/air_separation_view.gd"
const COKE_VIEW := "res://scripts/coke_oven_view.gd"
## Tab -> [its view's script, its node's name].
const SUB_VIEWS := {"coal": [COAL_VIEW, "CoalGasView"], "air": [AIR_VIEW, "AirSeparationView"], "coke": [COKE_VIEW, "CokeOvenView"]}

const KEEP := ["CloseHpPanel", "TabHpSource", "TabHpSynthesis", "TabHpAnalysis", "HpSamplesScroll", "HpOperationsScroll", "HpNotebookScroll"]
const TABS := ["source", "synthesis", "analysis", "coal", "air", "coke"]
const NAMES := {
	# HP1f-1.2: the coal gas bench's stocks, gases and lots.
	"coke": "hp_panel.name.coke",
	"copper_liquor": "hp_panel.name.copper_liquor",
	"watergas": "hp_panel.name.watergas",
	"producergas": "hp_panel.name.producergas",
	"shifted": "hp_panel.name.shifted",
	"scrubbed": "hp_panel.name.scrubbed",
	"coppered": "hp_panel.name.coppered",
	"recovered": "hp_panel.name.recovered",
	"gendrain": "hp_panel.name.gendrain",
	"ash": "hp_panel.name.ash",
	"shiftwater": "hp_panel.name.shiftwater",
	"scrubwater": "hp_panel.name.scrubwater",
	"spentliquor": "hp_panel.name.spentliquor",
	"leanliquor": "hp_panel.name.leanliquor",
	"electrolytic_hydrogen": "hp_panel.name.electrolytic_hydrogen",
	"air": "sulfuric_panel.parameter_air",
	"water": "location_study.material_name.water",
	"quicklime": "works.item.quicklime",
	"caustic_soda": "hp_panel.name.caustic_soda",
	"fused_catalyst": "hp_panel.name.fused_catalyst",
	"reduced_catalyst": "hp_panel.name.reduced_catalyst",
	"washed": "hp_panel.name.washed",
	"washwater": "hp_panel.name.washwater",
	"deoxidized": "hp_panel.name.deoxidized",
	"deoxwater": "hp_panel.name.deoxwater",
	"burnt": "hp_panel.name.burnt",
	"burnwater": "hp_panel.name.burnwater",
	"mixed": "hp_panel.name.mixed",
	"dried": "hp_panel.name.dried",
	"spent": "hp_panel.name.spent",
	"pressed": "hp_panel.name.pressed",
	"drain": "hp_panel.name.drain",
	"liquid": "hp_panel.name.liquid",
	"offgas": "hp_panel.name.offgas",
	# HP1f-2.2: the air separation bench's containers and the coke-oven gas
	# bench's stocks and containers.
	"airliquid": "hp_panel.name.airliquid",
	"airgas": "hp_panel.name.airgas",
	"airsoda": "hp_panel.name.airsoda",
	"airrest": "hp_panel.name.airrest",
	"airvapour": "hp_panel.name.airvapour",
	"airn2": "hp_panel.name.airn2",
	"airo2": "hp_panel.name.airo2",
	"airwaste": "hp_panel.name.airwaste",
	"coke_oven_gas": "hp_panel.name.coke_oven_gas",
	"ammonia_water": "hp_panel.name.ammonia_water",
	"liquid_nitrogen": "hp_panel.name.liquid_nitrogen",
	"cokewashed": "hp_panel.name.cokewashed",
	"cokesweet": "hp_panel.name.cokesweet",
	"cokeh2": "hp_panel.name.cokeh2",
	"cokec2h4": "hp_panel.name.cokec2h4",
	"cokech4": "hp_panel.name.cokech4",
	"coketail": "hp_panel.name.coketail",
	"cokewater": "hp_panel.name.cokewater",
	"cokespent": "hp_panel.name.cokespent",
}
## Names by ledger material, for a lot of no known kind.
const MATERIAL_NAMES := {
	"material.fused_iron_catalyst": "hp_panel.name.fused_catalyst",
	"material.reduced_iron_catalyst": "hp_panel.material.reduced_iron_catalyst",
	"material.dry_air": "hp_panel.material.dry_air",
	"substance.sodium_hydroxide": "hp_panel.material.sodium_hydroxide",
	"substance.dinitrogen_tetroxide": "hp_panel.material.dinitrogen_tetroxide",
}
## The coal gas bench's two stocks, by their lab IDs.
const COAL_STOCKS := {"coal-coke": "coke", "coal-copper-liquor": "copper_liquor"}
## HP1f-2.2: the coke-oven gas bench's three stocks.
const COKE_STOCKS := {"coke-oven-gas": "coke_oven_gas", "coke-ammonia-water": "ammonia_water", "coke-liquid-nitrogen": "liquid_nitrogen"}
## The containers a bench makes: `hp-<tag>-<step>-<number>` on the
## high-pressure bench, `cg-...` on the coal gas bench.
const MADE_PREFIXES := ["hp", "cg"]
const STOCK_ORDER := ["coke", "copper_liquor", "coke_oven_gas", "ammonia_water", "liquid_nitrogen", "electrolytic_hydrogen", "air", "water", "quicklime", "caustic_soda", "fused_catalyst", "reduced_catalyst"]
## Draft step kinds -> [work action key, name].
const STEPS := {
	"wash": ["hp_wash", "hp_panel.op.wash"],
	"deoxidize": ["hp_deoxidize", "hp_panel.op.deoxidize"],
	"burn": ["hp_burn", "hp_panel.op.burn"],
	"mix": ["hp_mix", "lab_bench.build_bench.button_2"],
	"dry": ["hp_dry", "hp_panel.op.dry"],
	"compress": ["hp_compress", "hp_panel.op.compress"],
	"synthesis": ["hp_synthesis", "hp_panel.op.synthesis"],
	"titrate": ["hp_titrate", "hp_panel.op.titrate"],
	"water": ["hp_water", "hp_panel.op.water"],
	"analyse": ["hp_analyse", "hp_panel.op.analyse"],
	"weigh": ["hp_weigh", "organic_panel.weigh"],
	"observe": ["hp_observe", "ceramics_panel.observe"],
	# HP1f-1.2.
	"generate": ["coal_generate", "hp_panel.op.generate"],
	"shift": ["coal_shift", "hp_panel.op.shift"],
	"scrub": ["coal_scrub", "hp_panel.op.scrub"],
	"copper": ["coal_copper", "hp_panel.op.copper"],
	"regenerate": ["coal_regenerate", "hp_panel.op.regenerate"],
	"coal_analyse": ["coal_analyse", "hp_panel.op.analyse"],
	"coal_trace": ["coal_trace", "hp_panel.op.coal_trace"],
	# HP1f-2.2.
	"air_liquefy": ["air_liquefy", "hp_panel.op.air_liquefy"],
	"air_boil_off": ["air_boil_off", "hp_panel.op.air_boil_off"],
	"air_plant": ["air_plant", "hp_panel.op.air_plant"],
	"coke_water_wash": ["coke_water_wash", "hp_panel.op.coke_water_wash"],
	"coke_ammonia_wash": ["coke_ammonia_wash", "hp_panel.op.coke_ammonia_wash"],
	"coke_separate": ["coke_separate", "hp_panel.op.coke_separate"],
}
const GENERATOR_KEYS := {"water_gas": "hp_panel.generator.water_gas", "producer_gas": "hp_panel.generator.producer_gas"}
## The first of these among the draft's steps names the work (the session
## does the same).
const MAIN_STEPS := ["air_plant", "air_liquefy", "air_boil_off", "coke_separate", "coke_ammonia_wash", "coke_water_wash", "synthesis", "titrate", "copper", "scrub", "shift", "generate", "compress", "burn", "regenerate", "coal_trace", "coal_analyse", "analyse"]
## NOTE2d: the titration with no gas drawn into the receiver.
const EMPTY_RECEIVER := "hp-empty-receiver"
## The newest containers a choice can take when the step runs (also ones the
## same work makes first).
const AUTOS := {
	"wash": ["deoxidized", "burnt", "mixed"],
	"deoxidize": ["washed", "burnt", "mixed"],
	"burn": ["washed", "deoxidized", "dried"],
	"mix": ["washed", "deoxidized", "burnt", "dried"],
	"dry": ["burnt", "washed", "deoxidized", "pressed", "mixed"],
	"compress": ["dried", "burnt", "washed", "deoxidized", "mixed"],
	"synthesis": ["dried", "pressed"],
	"titrate": ["offgas"],
	"water": ["burnt", "washed", "dried", "pressed"],
	"analyse": ["dried", "burnt", "deoxidized", "washed"],
}
const GAS_TAGS := ["electrolytic_hydrogen", "air", "washed", "deoxidized", "burnt", "mixed", "dried", "pressed", "offgas",
	"watergas", "producergas", "shifted", "scrubbed", "coppered", "recovered",
	"airgas", "airvapour", "airn2", "airo2", "airwaste", "coke_oven_gas", "cokewashed", "cokesweet", "cokeh2", "cokec2h4", "cokech4", "coketail"]
const REFUSALS := {
	"input": "hp_panel.refusal.input",
	"pressure_range": "hp_panel.refusal.pressure_range",
	"temperature_range": "hp_panel.refusal.temperature_range",
	"space_velocity_range": "hp_panel.refusal.space_velocity_range",
	"composition_range": "hp_panel.refusal.composition_range",
	"explosive_mixture": "hp_panel.refusal.explosive_mixture",
	"deoxidizer_overheats": "hp_panel.refusal.deoxidizer_overheats",
	"oxygen_left": "hp_panel.refusal.oxygen_left",
	"wash_water_short": "hp_panel.refusal.wash_water_short",
	"desiccant_short": "hp_panel.refusal.desiccant_short",
	"discharge_too_hot": "hp_panel.refusal.discharge_too_hot",
	"stages_range": "hp_panel.refusal.stages_range",
	"ammonia_condenses": "hp_panel.refusal.ammonia_condenses",
	"carbon_dioxide": "hp_panel.refusal.carbon_dioxide",
	"no_gas": "hp_panel.refusal.no_gas",
	"inerts_accumulate": "hp_panel.refusal.inerts_accumulate",
	"unsolved": "hp_panel.refusal.unsolved",
	"occupied": "hp_panel.refusal.occupied",
	"short": "hp_panel.refusal.short",
	"wrong_stock": "hp_panel.refusal.wrong_stock",
	"holder_full": "hp_panel.refusal.holder_full",
	"rig_pressure": "hp_panel.refusal.rig_pressure",
	"not_catalyst": "hp_panel.refusal.not_catalyst",
	"catalyst_amount": "hp_panel.refusal.catalyst_amount",
	"sample_measure": "hp_panel.refusal.sample_measure",
	"acid_measure": "hp_panel.refusal.acid_measure",
	"acid_short": "hp_panel.refusal.acid_short",
	"ammonia_in_sample": "hp_panel.refusal.ammonia_in_sample",
	# HP1f-1.2.
	"coke_charge": "hp_panel.refusal.coke_charge",
	"steam_range": "hp_panel.refusal.steam_range",
	"shift_overheats": "hp_panel.refusal.shift_overheats",
	"copper_liquor_short": "hp_panel.refusal.copper_liquor_short",
	"carbon_monoxide": "hp_panel.refusal.carbon_monoxide",
	# HP1f-2.2.
	"cold_short": "hp_panel.refusal.cold_short",
	"exchanger_pinch": "hp_panel.refusal.exchanger_pinch",
	"expander_wet": "hp_panel.refusal.expander_wet",
	"condenser_pinch": "hp_panel.refusal.condenser_pinch",
	"dewar_full": "hp_panel.refusal.dewar_full",
	"air_charge": "hp_panel.refusal.air_charge",
	"water_freezes": "hp_panel.refusal.water_freezes",
	"hydrogen_sulfide": "hp_panel.refusal.hydrogen_sulfide",
	"ammonia_left": "hp_panel.refusal.ammonia_left",
}
## Where a reading was taken (the head of its line).
const PLACES := {
	"hp-acid-charge": "hp_panel.place.acid_charge",
	"hp-alkali-burette": "hp_panel.place.alkali_burette",
	"hp-residue-gas": "hp_panel.name.offgas",
	"hp-off-gas": "hp_panel.place.off_gas",
	"hp-receiver": "hp_panel.place.receiver",
	"hp-synthesis-tube": "hp_panel.place.synthesis_tube",
	"hp-drying-tube-before": "hp_panel.place.drying_tube_before",
	"hp-drying-tube-after": "hp_panel.place.drying_tube_after",
	"hp-sample-gas": "hp_panel.place.sample_gas",
	"hp-hempel-sample": "hp_panel.place.hempel_sample",
	"hp-hempel-after-alkali": "hp_panel.place.hempel_alkali",
	"hp-hempel-after-pyrogallol": "hp_panel.place.hempel_pyrogallol",
	"hp-hempel-after-combustion": "hp_panel.place.hempel_combustion",
	"hp-cooler-drain": "hp_panel.place.cooler_drain",
	"hp-compressor": "hp_panel.place.compressor",
	# HP1f-1.2.
	"coal-coke-charge": "hp_panel.place.coal_coke_charge",
	"coal-steam-water": "hp_panel.place.coal_steam_water",
	"coal-generator-gas": "hp_panel.place.coal_generator_gas",
	"coal-shift-inlet": "hp_panel.place.coal_shift_inlet",
	"coal-shift-bed": "hp_panel.place.coal_shift_bed",
	"coal-shift-gas": "hp_panel.place.coal_shift_gas",
	"coal-scrub-water": "hp_panel.place.coal_scrub_water",
	"coal-scrub-gas": "hp_panel.place.coal_scrub_gas",
	"coal-scrub-drive": "hp_panel.place.coal_scrub_drive",
	"coal-copper-tower": "hp_panel.place.coal_copper_tower",
	"coal-copper-gas": "hp_panel.place.coal_copper_gas",
	"coal-regenerator": "hp_panel.place.coal_regenerator",
	"coal-recovered-gas": "hp_panel.place.coal_recovered_gas",
	"coal-hempel-after-cuprous": "hp_panel.place.coal_hempel_after_cuprous",
	"coal-baryta": "hp_panel.place.coal_baryta",
	"coal-back-acid": "hp_panel.place.coal_back_acid",
	# HP1f-2.2.
	"air-liquid-temperature": "hp_panel.place.air_liquid_temperature",
	"air-gas-out": "hp_panel.place.air_gas_out",
	"air-nitrogen-out": "hp_panel.place.air_nitrogen_out",
	"air-oxygen-out": "hp_panel.place.air_oxygen_out",
	"air-waste-out": "hp_panel.place.air_waste_out",
	"air-drive": "hp_panel.place.air_drive",
	"air-still-vapour": "hp_panel.place.air_still_vapour",
	"air-still-temperature": "hp_panel.place.air_still_temperature",
	"air-column-top": "hp_panel.place.air_column_top",
	"air-column-bottom": "hp_panel.place.air_column_bottom",
	"coke-wash-drive": "hp_panel.place.coke_wash_drive",
	"coke-ammonia-regenerator": "hp_panel.place.coke_ammonia_regenerator",
	"coke-ethylene-temperature": "hp_panel.place.coke_ethylene_temperature",
	"coke-methane-temperature": "hp_panel.place.coke_methane_temperature",
	"coke-wash-temperature": "hp_panel.place.coke_wash_temperature",
	"coke-hydrogen-out": "hp_panel.place.coke_hydrogen_out",
	"coke-ethylene-out": "hp_panel.place.coke_ethylene_out",
	"coke-methane-out": "hp_panel.place.coke_methane_out",
	"coke-tail-out": "hp_panel.place.coke_tail_out",
	"coke-cold-drive": "hp_panel.place.coke_cold_drive",
}
## The values worked out from readings.
const DERIVED := {
	"hp-ammonia-fraction": "hp_panel.value.ammonia",
	"hp-water-fraction": "hp_panel.value.water",
	"hp-carbon-dioxide-fraction": "hp_panel.value.carbon_dioxide",
	"hp-oxygen-fraction": "hp_panel.value.oxygen",
	"hp-hydrogen-fraction": "hp_panel.value.hydrogen",
	"hp-residue-fraction": "hp_panel.value.residue",
	"coal-carbon-monoxide-fraction": "hp_panel.value.carbon_monoxide",
	"coal-trace-carbon-monoxide-fraction": "hp_panel.value.carbon_monoxide",
}
## The decimals a derived value is shown with, where not 2.
const DERIVED_DECIMALS := {"coal-trace-carbon-monoxide-fraction": 3}
const SEEN := {
	"gas_ammonia_smell": "hp_panel.seen.gas_ammonia_smell",
	"gas_no_smell": "hp_panel.seen.gas_no_smell",
	"liquid_boils_off": "hp_panel.seen.liquid_boils_off",
	"solid": "regional_inventory.phase.solid",
	"drain_water": "hp_panel.seen.drain_water",
	"liquid": "hp_panel.seen.liquid",
}
## The notes under the results; the last only with an extrapolated run.
const NOTES := ["hp_panel.note.equilibrium", "hp_panel.note.rate", "hp_panel.note.residual"]
const EXTRAPOLATED_NOTE := "hp_panel.note.extrapolated"
const SHOWN_BATCHES := 3
## A choice's whole holder: the amount box then shows all of it.
const ALL_MARGIN := 0.0051

var session: RefCounted
var status: Label
## The research work key of this bench.
var work_key := KEY
## What this bench's research work locks (not a tab with a bench of its own).
var _lock_root: Control
var _shell: VBoxContainer
## HP1f-1.2: the 「石炭のガス」 tab, made when it is first shown.
var coal: Control
## Tab -> its view, once opened (the coal gas, air separation and coke-oven
## gas views).
var sub_views := {}
var active_tab := "source"
var tab_buttons := {}
var sections := {}
# Left: materials and containers
var source_choice: OptionButton
var source_items: Array = []
var holder_items: Array = []
var container_list: VBoxContainer
var weigh_button: Button
# Centre
var _operations_scroll: ScrollContainer
## Gas choices by step kind (mix has two), each with its amount box.
var gas_choices := {}
var amounts := {}
var wash_water_g: SpinBox
var wash_temperature: SpinBox
var bed_deoxidize: SpinBox
var burn_hydrogen_mol: SpinBox
var burn_air_mol: SpinBox
var burn_cooling: SpinBox
var mix_first_mol: SpinBox
var mix_second_mol: SpinBox
var dry_agent: OptionButton
var dry_agent_g: SpinBox
var outlet_atm: SpinBox
var stages: SpinBox
var compress_cooling: SpinBox
var drive_choice: OptionButton
var synthesis_pressure: Label
var catalyst_choice: OptionButton
var catalyst_g: SpinBox
var bed_temperature: SpinBox
var space_velocity: SpinBox
var run_minutes: SpinBox
var cold_temperature: SpinBox
var titrate_sample_ml: SpinBox
var acid_ml: SpinBox
var water_sample_ml: SpinBox
var draft: Array = []
var draft_rows: VBoxContainer
var draft_estimate: Label
var pending_line: Label
var results: VBoxContainer
var extrapolated_note: Label
# Right: research notebook
var claim: LineEdit
var predicted: SpinBox
var predicted_label: Label
var tolerance: SpinBox
var role: OptionButton
var study_line: Label
var study_limits: Label
var study_column: RefCounted
## NOTE2d: 「空試験も行う」 of the titration, the water and the gas analysis.
var titrate_blank: CheckBox
var water_blank: CheckBox
var analyse_blank: CheckBox
var records: VBoxContainer

var _working := false
var _preparing: Label
var _shown_results := ""
var _estimated := {}
var _estimating := {}
var _day := 0
var _pending_text := ""
## The holder each amount box was last set from (its id and moles).
var _amount_source := {}
## elec_panel.gd's reading formats.
var _readings: GDScript


static func open(parent: Node, _context: String = "lab") -> Control:
	var panel := new()
	panel.theme = preload("res://themes/instrument.tres")
	panel.name = "HighPressurePanel"
	preload("res://scripts/overlay_panel.gd").mount(parent, panel)
	return panel


## A container's name: its kind, numbered when it was made on the bench.
static func container_name(tag: String, number: Variant = null, material: Variant = null) -> String:
	var kind := tag
	if NAMES.has(tag): kind = str(TranslationServer.translate(NAMES[tag]))
	elif MATERIAL_NAMES.has(str(material)): kind = str(TranslationServer.translate(MATERIAL_NAMES[str(material)]))
	if number == null or STOCK_ORDER.has(tag): return kind
	return str(TranslationServer.translate("hp_panel.name.numbered")) % [kind, int(number)]


## The name of a container ID `hp-<kind>-<step>-<number>` or of a stock
## (the notebook has only the ID).
static func id_name(id: String) -> String:
	if COAL_STOCKS.has(id): return container_name(COAL_STOCKS[id])
	if COKE_STOCKS.has(id): return container_name(COKE_STOCKS[id])
	for tag: String in STOCK_ORDER:
		if id == "hp-" + tag.replace("_", "-"): return container_name(tag)
	if id == "hp-fused-iron-catalyst": return container_name("fused_catalyst")
	if id == "hp-reduced-iron-catalyst": return container_name("reduced_catalyst")
	var parts := id.split("-")
	if parts.size() == 4 and parts[0] in MADE_PREFIXES and NAMES.has(parts[1]) and parts[3].is_valid_int():
		return container_name(parts[1], int(parts[3]))
	return ""


static func place_name(at: String) -> String:
	return str(TranslationServer.translate(PLACES[at])) if PLACES.has(at) else ""


static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	if str(error.get("kind", "")) == "high_pressure" and REFUSALS.has(code):
		return str(TranslationServer.translate(REFUSALS[code]))
	return Work.ResearchJobs.refusal_text(response)


func _ready() -> void:
	_readings = load("res://scripts/elec_panel.gd")
	session = NotebookWorkspace.ensure_high_pressure()
	session.open_bench()
	var shell := View.column(self)
	_shell = shell
	shell.add_theme_constant_override("separation", 8)
	var header := View.row(shell)
	header.add_theme_constant_override("separation", 10)
	header.add_child(View.label(tr("hp_panel.title"), "PanelTitle"))
	for entry: Array in [["source", "hp_panel.tab.source", "TabHpSource"], ["synthesis", "hp_panel.tab.synthesis", "TabHpSynthesis"], ["analysis", "salt_panel.section.analysis", "TabHpAnalysis"], ["coal", "hp_panel.tab.coal", "TabHpCoal"], ["air", "hp_panel.tab.air", "TabHpAir"], ["coke", "hp_panel.tab.coke", "TabHpCoke"]]:
		var button := View.button(header, tr(entry[1]), select_tab.bind(entry[0]))
		button.name = entry[2]
		button.toggle_mode = true
		tab_buttons[entry[0]] = button
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, tr("recovery_panel.ready.button"), func():
		var owner_screen := get_parent().get_parent()
		if owner_screen.has_method("refresh"): owner_screen.refresh()
		get_parent().queue_free()).name = "CloseHpPanel"
	var body := View.row(shell)
	body.name = "HpColumns"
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
	_sync_tabs()
	refresh()


func _world_changed() -> void:
	if is_inside_tree() and not _working: refresh()


func select_tab(which: String) -> void:
	if which not in TABS: return
	if which != active_tab:
		active_tab = which
		status.text = ""
		_operations_scroll.scroll_vertical = 0
	if SUB_VIEWS.has(which) and not sub_views.has(which):
		var view: Control = load(str(SUB_VIEWS[which][0])).new()
		view.name = str(SUB_VIEWS[which][1])
		view.size_flags_vertical = Control.SIZE_EXPAND_FILL
		_shell.add_child(view)
		sub_views[which] = view
		if which == "coal": coal = view
	_sync_tabs()
	refresh()


func _sync_tabs() -> void:
	for tab: String in tab_buttons:
		tab_buttons[tab].set_pressed_no_signal(tab == active_tab)
		if sections.has(tab): sections[tab].visible = tab == active_tab
	var in_view := SUB_VIEWS.has(active_tab)
	if _lock_root != null and not sub_views.is_empty(): _lock_root.visible = not in_view
	if status != null and not sub_views.is_empty(): status.visible = not in_view
	for tab: String in sub_views: sub_views[tab].visible = tab == active_tab


func _dropdown(parent: Control, node_name: String) -> OptionButton:
	var control := OptionButton.new()
	control.name = node_name
	control.fit_to_longest_item = false
	control.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	control.clip_text = true
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	control.custom_minimum_size = Vector2(100, 24)
	control.item_selected.connect(func(_i: int):
		control.tooltip_text = control.get_item_text(control.selected) if control.selected >= 0 else ""
		_selection_changed())
	parent.add_child(control)
	return control


## The name of the gas burnt: the chosen one (electrolytic hydrogen before
## the bench is listed).
func _burn_gas_name() -> String:
	if not gas_choices.has("burn") or gas_choices["burn"].item_count == 0 or gas_choices["burn"].selected < 0:
		return tr("hp_panel.name.electrolytic_hydrogen")
	return str(_chosen(gas_choices["burn"])[1])


func _render_burn_amount() -> void:
	if burn_hydrogen_mol == null: return
	var label: Label = burn_hydrogen_mol.get_parent().get_child(0)
	label.text = _burn_gas_name() + "　" + number_text("hp_panel.input.amount", burn_hydrogen_mol.value)


func _selection_changed() -> void:
	_sync_amounts()
	_render_burn_amount()
	_render_synthesis_pressure()
	weigh_button.disabled = _is_holder(str(View.value(source_choice)) if source_choice.item_count > 0 else "")
	if not draft.is_empty(): _refresh_estimates()


func _spin(parent: Control, node_name: String, minimum: float, maximum: float, step_val: float, initial: float) -> SpinBox:
	var control := SpinBox.new()
	control.name = node_name
	control.min_value = minimum
	control.max_value = maximum
	control.step = step_val
	control.value = initial
	control.custom_minimum_size = Vector2(96, 26)
	parent.add_child(control)
	return control


## The catalog text filled with `value` (whole number for %d).
static func number_text(key: String, value: float) -> String:
	var template := str(TranslationServer.translate(key))
	return template % (int(round(value)) if template.contains("%d") else Metallurgy._number_text(value))


## A line whose label is the catalog text filled with the spin box's value,
## after the name `prefix` returns when given.
func _value_row(parent: Control, key: String, minimum: float, maximum: float, step_val: float, initial: float, node_name: String, prefix: Callable = Callable(), key_of: Callable = Callable()) -> SpinBox:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var text := View.label("", "NoteLabel", true)
	text.name = node_name + "Label"
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(text)
	var control := _spin(line, node_name, minimum, maximum, step_val, initial)
	var render := func(v: float):
		var filled := number_text(str(key_of.call()) if key_of.is_valid() else key, v)
		text.text = filled if not prefix.is_valid() else str(prefix.call()) + "　" + filled
		if draft_estimate != null and not draft.is_empty(): _refresh_estimates()
	control.value_changed.connect(render)
	render.call(initial)
	return control


## A dropdown under a name heading.
func _named_choice(parent: Control, heading: String, node_name: String) -> OptionButton:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var text := View.label(heading, "NoteLabel")
	text.name = node_name + "Label"
	line.add_child(text)
	return _dropdown(line, node_name)


## A gas dropdown and its amount box, 「量 %s mol」: all of the chosen holder
## unless reduced; a gas not made yet is taken whole (「—」).
func _gas_choice(parent: Control, key: String, node_name: String) -> OptionButton:
	var choice := _dropdown(View.row(parent), node_name)
	gas_choices[key] = choice
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var text := View.label("", "NoteLabel", true)
	text.name = node_name + "AmountLabel"
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(text)
	var amount := _spin(line, node_name + "Amount", 0.0, 2000.0, 0.01, 0.0)
	amounts[key] = amount
	amount.value_changed.connect(func(_v: float):
		_render_amount(key)
		if draft_estimate != null and not draft.is_empty(): _refresh_estimates())
	return choice


func _render_amount(key: String) -> void:
	var amount: SpinBox = amounts[key]
	var label: Label = amount.get_parent().get_child(0)
	var shown := "—" if amount.value <= 0.0 else Metallurgy._number_text(amount.value)
	label.text = str(TranslationServer.translate("hp_panel.input.amount")) % shown


## Each amount box follows its choice's holder: whole unless reduced.
func _sync_amounts() -> void:
	for key: String in amounts:
		var choice: OptionButton = gas_choices[key]
		var amount: SpinBox = amounts[key]
		var id := str(View.value(choice)) if choice.item_count > 0 and choice.selected >= 0 else ""
		var held := _holder_mol(id)
		var previous: Array = _amount_source.get(key, ["", -1.0])
		if previous[0] != id or not is_equal_approx(float(previous[1]), held):
			var was_all: bool = str(previous[0]) != id or amount.value <= 0.0 or amount.value >= float(previous[1]) - ALL_MARGIN
			amount.max_value = snappedf(held, 0.01) if held > 0.0 else 2000.0
			if was_all: amount.set_value_no_signal(amount.max_value if held > 0.0 else 0.0)
			_amount_source[key] = [id, held]
		_render_amount(key)


func _holder(id: String) -> Dictionary:
	for item: Dictionary in holder_items:
		if str(item.id) == id: return item
	return {}


func _is_holder(id: String) -> bool:
	return not _holder(id).is_empty()


func _holder_mol(id: String) -> float:
	return float(_holder(id).get("mol", 0.0))


## The step's `mol` when only part of a holder is taken.
func _add_amount(step: Dictionary, key: String) -> void:
	var amount: SpinBox = amounts[key]
	var held := _holder_mol(str(step.get("gas", "")))
	if amount.value <= 0.0 or (held > 0.0 and amount.value >= held - ALL_MARGIN): return
	step["mol"] = snappedf(amount.value, 0.01)


func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ceramics_panel.column.samples"), 346)
	var scroll := View.scrollbox(frame)
	scroll.name = "HpSamplesScroll"
	var left := View.column(scroll)
	left.add_theme_constant_override("separation", 5)
	source_choice = _dropdown(left, "HpSources")
	var row := View.row(left)
	row.add_theme_constant_override("separation", 4)
	View.button(row, tr("ceramics_panel.observe"), _queue_observe).name = "HpObserve"
	weigh_button = View.button(row, tr("organic_panel.weigh"), _queue_weigh)
	weigh_button.name = "HpWeigh"
	left.add_child(HSeparator.new())
	container_list = View.column(left)
	container_list.name = "HpContainers"
	container_list.add_theme_constant_override("separation", 2)


func _section(parent: Control, tab: String) -> VBoxContainer:
	var box := View.column(parent)
	box.name = "HpSection_" + tab
	box.add_theme_constant_override("separation", 5)
	sections[tab] = box
	return box


func _operation(parent: Control, key: String) -> VBoxContainer:
	if parent.get_child_count() > 0: parent.add_child(HSeparator.new())
	var box := View.column(parent)
	box.add_theme_constant_override("separation", 4)
	box.add_child(View.label(tr(STEPS[key][1]), "SectionTitle"))
	return box


func _action_button(parent: Control, key: String, node_name: String, action: Callable) -> void:
	View.button(parent, tr(STEPS[key][1]), action).name = node_name


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("metallurgy_panel.column.operations"), 500)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	# The hydrogen warning stays in sight whatever the column scrolls to.
	var warning := View.label(tr("hp_panel.note.flammable"), "MutedLabel", true)
	warning.name = "HpFlammableNote"
	frame.add_child(warning)
	_build_warnings(frame)
	_operations_scroll = View.scrollbox(frame)
	_operations_scroll.name = "HpOperationsScroll"
	var col := View.column(_operations_scroll)
	col.add_theme_constant_override("separation", 5)
	_build_sections(col)
	_build_draft(col)


## More warnings kept in sight (none here).
func _build_warnings(_frame: VBoxContainer) -> void:
	pass


func _build_sections(col: VBoxContainer) -> void:
	_build_source(_section(col, "source"))
	_build_synthesis(_section(col, "synthesis"))
	_build_analysis(_section(col, "analysis"))


## The notes under the results.
func _result_notes() -> Array:
	return NOTES


## The draft queue, the pending work, the results and the notes.
func _build_draft(col: VBoxContainer) -> void:

	col.add_child(HSeparator.new())
	col.add_child(View.label(tr("research_work.draft.title"), "NoteLabel"))
	draft_rows = View.column(col)
	draft_rows.name = "HpDraftRows"
	draft_rows.add_theme_constant_override("separation", 2)
	draft_estimate = View.label("", "MutedLabel", true)
	draft_estimate.name = "HpDraftEstimate"
	col.add_child(draft_estimate)
	var actions := View.row(col)
	actions.name = "HpDraftActions"
	View.button(actions, tr("research_work.draft.request"), request_draft).name = "HpDraftRequest"
	View.button(actions, tr("research_work.draft.clear"), clear_draft).name = "HpDraftClear"

	col.add_child(HSeparator.new())
	pending_line = View.label("", "NoteLabel", true)
	pending_line.name = "HpPending"
	col.add_child(pending_line)
	results = View.column(col)
	results.name = "HpResults"
	results.add_theme_constant_override("separation", 2)
	var notes := _result_notes()
	for index in notes.size():
		var note := View.label(tr(notes[index]), "MutedLabel", true)
		note.name = "HpNote_%d" % (index + 1)
		col.add_child(note)
	extrapolated_note = View.label(tr(EXTRAPOLATED_NOTE), "MutedLabel", true)
	extrapolated_note.name = "HpNoteExtrapolated"
	extrapolated_note.visible = false
	col.add_child(extrapolated_note)


func _build_source(parent: VBoxContainer) -> void:
	var wash := _operation(parent, "wash")
	_gas_choice(wash, "wash", "HpWashGas")
	wash_water_g = _value_row(wash, "salt_panel.input.water", 10.0, 20000.0, 10.0, 5000.0, "HpWashWater")
	wash_temperature = _value_row(wash, "hp_panel.input.cold", -10.0, 100.0, 1.0, 15.0, "HpWashTemperature")
	_action_button(wash, "wash", "HpWash", _queue_wash)

	var deoxidize := _operation(parent, "deoxidize")
	_gas_choice(deoxidize, "deoxidize", "HpDeoxidizeGas")
	bed_deoxidize = _value_row(deoxidize, "salt_panel.input.temperature", 0.0, 1000.0, 1.0, 300.0, "HpDeoxidizeBed")
	_action_button(deoxidize, "deoxidize", "HpDeoxidize", _queue_deoxidize)

	var burn := _operation(parent, "burn")
	gas_choices["burn"] = _dropdown(View.row(burn), "HpBurnGas")
	burn_hydrogen_mol = _value_row(burn, "hp_panel.input.amount", 0.01, 2000.0, 0.01, 34.4, "HpBurnHydrogen", _burn_gas_name)
	burn_air_mol = _value_row(burn, "hp_panel.input.amount", 0.01, 2000.0, 0.01, 12.0, "HpBurnAir", func(): return tr("sulfuric_panel.parameter_air"))
	burn_cooling = _value_row(burn, "hp_panel.input.cold", -10.0, 100.0, 1.0, 15.0, "HpBurnCooling")
	_action_button(burn, "burn", "HpBurn", _queue_burn)

	_build_mix(parent)
	_build_dry(parent)


func _build_mix(parent: VBoxContainer) -> void:
	var mix := _operation(parent, "mix")
	gas_choices["mix_first"] = _dropdown(View.row(mix), "HpMixFirst")
	mix_first_mol = _value_row(mix, "hp_panel.input.amount", 0.01, 2000.0, 0.01, 5.0, "HpMixFirstMol")
	gas_choices["mix_second"] = _dropdown(View.row(mix), "HpMixSecond")
	mix_second_mol = _value_row(mix, "hp_panel.input.amount", 0.01, 2000.0, 0.01, 5.0, "HpMixSecondMol")
	_action_button(mix, "mix", "HpMix", _queue_mix)


func _build_dry(parent: VBoxContainer) -> void:
	var dry := _operation(parent, "dry")
	_gas_choice(dry, "dry", "HpDryGas")
	dry_agent = _named_choice(dry, tr("hp_panel.input.desiccant"), "HpDryAgent")
	View.add_option(dry_agent, tr("works.item.quicklime"), "quicklime")
	View.add_option(dry_agent, tr("hp_panel.name.caustic_soda"), "caustic_soda")
	dry_agent.select(1)
	dry_agent_g = _value_row(dry, "soap_panel.weigh_amount", 1.0, 2000.0, 1.0, 200.0, "HpDryAgentGrams")
	_action_button(dry, "dry", "HpDry", _queue_dry)


func _build_synthesis(parent: VBoxContainer) -> void:
	_build_compress(parent)
	_build_tube(parent)


func _build_compress(parent: VBoxContainer) -> void:
	var compress := _operation(parent, "compress")
	_gas_choice(compress, "compress", "HpCompressGas")
	outlet_atm = _value_row(compress, "hp_panel.input.outlet_pressure", 2.0, 700.0, 1.0, 100.0, "HpOutlet")
	stages = _value_row(compress, "hp_panel.input.stages", 1.0, 10.0, 1.0, 5.0, "HpStages")
	compress_cooling = _value_row(compress, "hp_panel.input.cooling_water", -10.0, 80.0, 1.0, 20.0, "HpCompressCooling")
	drive_choice = _dropdown(View.row(compress), "HpDrive")
	View.add_option(drive_choice, tr("hp_panel.drive.electric"), "electric")
	View.add_option(drive_choice, tr("hp_panel.drive.steam"), "steam")
	drive_choice.select(0)
	_action_button(compress, "compress", "HpCompress", _queue_compress)


func _build_tube(parent: VBoxContainer) -> void:
	var synthesis := _operation(parent, "synthesis")
	gas_choices["synthesis"] = _dropdown(View.row(synthesis), "HpSynthesisGas")
	synthesis_pressure = View.label("", "NoteLabel", true)
	synthesis_pressure.name = "HpSynthesisPressure"
	synthesis.add_child(synthesis_pressure)
	catalyst_choice = _named_choice(synthesis, tr("hp_panel.input.catalyst"), "HpCatalyst")
	View.add_option(catalyst_choice, tr("hp_panel.name.fused_catalyst"), "fused")
	View.add_option(catalyst_choice, tr("hp_panel.name.reduced_catalyst"), "reduced")
	catalyst_choice.select(0)
	catalyst_g = _value_row(synthesis, "soap_panel.weigh_amount", 0.1, 500.0, 0.1, 20.0, "HpCatalystGrams")
	bed_temperature = _value_row(synthesis, "salt_panel.input.temperature", 0.0, 1000.0, 1.0, 450.0, "HpBed")
	space_velocity = _value_row(synthesis, "hp_panel.input.space_velocity", 10.0, 1000000.0, 10.0, 5000.0, "HpSpaceVelocity")
	run_minutes = _value_row(synthesis, "elec_panel.input.minutes", 1.0, 10080.0, 1.0, 180.0, "HpMinutes")
	cold_temperature = _value_row(synthesis, "hp_panel.input.cold", -100.0, 100.0, 1.0, -20.0, "HpCold")
	_action_button(synthesis, "synthesis", "HpSynthesis", _queue_synthesis)


func _build_analysis(parent: VBoxContainer) -> void:
	_build_titrate(parent)

	var water := _operation(parent, "water")
	gas_choices["water"] = _dropdown(View.row(water), "HpWaterGas")
	water_sample_ml = _value_row(water, "hp_panel.input.sample", 10.0, 200000.0, 10.0, 5000.0, "HpWaterSample")
	_action_button(water, "water", "HpWater", _queue_water)
	water_blank = StudyColumn.blank_check(water, "HpWaterBlank", false)

	var analyse := _operation(parent, "analyse")
	gas_choices["analyse"] = _dropdown(View.row(analyse), "HpAnalyseGas")
	_action_button(analyse, "analyse", "HpAnalyse", func(): _queue_analysis(analyse_blank, "analyse", "gas", gas_choices["analyse"]))
	analyse_blank = StudyColumn.blank_check(analyse, "HpAnalyseBlank", false)


func _build_titrate(parent: VBoxContainer) -> void:
	var titrate := _operation(parent, "titrate")
	gas_choices["titrate"] = _dropdown(View.row(titrate), "HpTitrateGas")
	titrate_sample_ml = _value_row(titrate, "hp_panel.input.sample", 10.0, 200000.0, 10.0, 3000.0, "HpTitrateSample")
	acid_ml = _value_row(titrate, "hp_panel.input.acid", 0.1, 2000.0, 0.1, 10.0, "HpAcid")
	_action_button(titrate, "titrate", "HpTitrate", _queue_titrate)
	titrate_blank = StudyColumn.blank_check(titrate, "HpTitrateBlank")


# --- materials and containers -------------------------------------------------

func _bench() -> Dictionary:
	var bench: Variant = session.get_state().get("bench")
	return bench if bench is Dictionary else {}


static func _made(id: String) -> int:
	for part: String in id.split("-"):
		if part.is_valid_int(): return int(part)
	return 0


## The stocks in their order, then what was made, in the order made.
static func _ordered(entries: Array) -> Array:
	var items: Array = entries.duplicate()
	items.sort_custom(func(a: Dictionary, b: Dictionary):
		var x := [STOCK_ORDER.find(str(a.tag)) if STOCK_ORDER.has(str(a.tag)) else STOCK_ORDER.size(), _made(str(a.id)), str(a.id)]
		var y := [STOCK_ORDER.find(str(b.tag)) if STOCK_ORDER.has(str(b.tag)) else STOCK_ORDER.size(), _made(str(b.id)), str(b.id)]
		return x < y)
	return items


static func _held_g(kg: float) -> String:
	return Bar.grouped("%.1f" % (kg * 1000.0))


static func holder_row(item: Dictionary, name: String) -> String:
	var pressure := float(item.get("pressure_atm", 0.0))
	return str(TranslationServer.translate("hp_panel.holder_row")) % [name, View.significant(pressure, 3), "%.1f" % float(item.get("temperature_c", 0.0)), Bar.grouped("%.1f" % float(item.get("litres_stp", 0.0)))]


## The containers with one of `tags`, after the `auto` kinds (the newest of
## a kind when the step runs, also one the same work makes first).
func _fill(control: OptionButton, tags: Array, auto: Array = [], first: String = "") -> void:
	var previous := str(View.value(control)) if control.item_count > 0 and control.selected >= 0 else ""
	control.clear()
	for tag: String in auto:
		View.add_option(control, container_name(tag), "auto:" + tag)
	for item: Dictionary in source_items:
		if str(item.tag) in tags:
			View.add_option(control, str(item.name), str(item.id))
	if not previous.is_empty(): View.choose(control, previous)
	elif not first.is_empty(): View.choose(control, first)
	if control.selected < 0 and control.item_count > 0: control.select(0)
	control.tooltip_text = control.get_item_text(control.selected) if control.selected >= 0 else ""


func _render_sources(bench: Dictionary) -> void:
	holder_items = _ordered(bench.get("holders", []))
	var items: Array = []
	for item: Dictionary in holder_items:
		item["name"] = container_name(str(item.tag), item.get("number"))
		items.append(item)
	for lot: Dictionary in _ordered(bench.get("lots", [])):
		lot["name"] = container_name(str(lot.tag), lot.get("number"), lot.get("material"))
		items.append(lot)
	if JSON.stringify(items) == JSON.stringify(source_items):
		_sync_amounts()
		_render_synthesis_pressure()
		return
	var chosen: Variant = View.value(source_choice) if source_choice.item_count > 0 else null
	source_items = items
	source_choice.clear()
	for item: Dictionary in items:
		View.add_option(source_choice, str(item.name), str(item.id))
	if chosen != null: View.choose(source_choice, chosen)
	if source_choice.selected < 0 and source_choice.item_count > 0: source_choice.select(0)
	View.clear(container_list)
	for item: Dictionary in items:
		var line := View.row(container_list)
		line.add_theme_constant_override("separation", 8)
		var text: String = holder_row(item, str(item.name)) if item.has("litres_stp") else str(item.name)
		var name := View.label(text, "MutedLabel", true)
		name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(name)
		if item.has("kg") and item.kg != null:
			var mass := View.label(_held_g(float(item.kg)) + " g", "MonoLabel")
			mass.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
			line.add_child(mass)
	_fill_choices()
	_sync_amounts()
	_render_burn_amount()
	_render_synthesis_pressure()
	weigh_button.disabled = _is_holder(str(View.value(source_choice)) if source_choice.item_count > 0 else "")


## Each operation's containers.
func _fill_choices() -> void:
	var hydrogen := "hp-electrolytic-hydrogen"
	_fill(gas_choices["wash"], GAS_TAGS, AUTOS.wash, hydrogen)
	_fill(gas_choices["deoxidize"], GAS_TAGS, AUTOS.deoxidize, hydrogen)
	_fill(gas_choices["burn"], GAS_TAGS, AUTOS.burn, hydrogen)
	_fill(gas_choices["mix_first"], GAS_TAGS, AUTOS.mix, hydrogen)
	_fill(gas_choices["mix_second"], GAS_TAGS, AUTOS.mix, "hp-air")
	_fill(gas_choices["dry"], GAS_TAGS, AUTOS.dry, "auto:burnt")
	_fill(gas_choices["compress"], GAS_TAGS, AUTOS.compress, "auto:dried")
	_fill(gas_choices["synthesis"], GAS_TAGS, AUTOS.synthesis, "auto:dried")
	_fill_titrate()
	_fill(gas_choices["water"], GAS_TAGS, AUTOS.water, "auto:burnt")
	_fill(gas_choices["analyse"], GAS_TAGS, AUTOS.analyse, "auto:dried")


## The titration's gases, and the empty receiver (a blank of its own).
func _fill_titrate() -> void:
	var choice: OptionButton = gas_choices["titrate"]
	var previous := str(View.value(choice)) if choice.item_count > 0 and choice.selected >= 0 else ""
	_fill(choice, GAS_TAGS, AUTOS.titrate, "auto:offgas")
	View.add_option(choice, tr("hp_panel.name.empty_receiver"), EMPTY_RECEIVER)
	if previous == EMPTY_RECEIVER: View.choose(choice, EMPTY_RECEIVER)


## The pressure the tube would run at: the chosen cylinder's. 「—」 when the
## draft makes a newer gas of the chosen kind first.
func _render_synthesis_pressure() -> void:
	if synthesis_pressure == null or not gas_choices.has("synthesis"): return
	var choice: OptionButton = gas_choices["synthesis"]
	var id := str(View.value(choice)) if choice.item_count > 0 and choice.selected >= 0 else ""
	var holder := _holder(id)
	if id.begins_with("auto:"):
		var tag := id.trim_prefix("auto:")
		var made_first := draft.any(func(step: Dictionary): return _makes(step, tag))
		if not made_first:
			for item: Dictionary in holder_items:
				if str(item.tag) == tag: holder = item
	var shown := "—" if holder.is_empty() else View.significant(float(holder.pressure_atm), 3)
	synthesis_pressure.text = tr("hp_panel.input.cylinder_pressure") % shown


static func _makes(step: Dictionary, tag: String) -> bool:
	return {"dry": "dried", "compress": "pressed"}.get(str(step.kind), "") == tag


# --- the draft ----------------------------------------------------------------

func _chosen(control: OptionButton) -> Array:
	if control.item_count == 0 or control.selected < 0: return ["", ""]
	var id := str(View.value(control))
	for item: Dictionary in source_items:
		if str(item.id) == id: return [id, str(item.name)]
	return [id, control.get_item_text(control.selected)]


func _queue_choice(kind: String, field: String, control: OptionButton, extra: Dictionary = {}) -> void:
	var chosen := _chosen(control)
	var step := {"kind": kind, "name": chosen[1]}
	step[field] = chosen[0]
	step.merge(extra)
	add_step(step)


func _queue_observe() -> void:
	_queue_choice("observe", "target", source_choice)


func _queue_weigh() -> void:
	_queue_choice("weigh", "lot", source_choice)


func _queue_gas(kind: String, extra: Dictionary) -> void:
	var chosen := _chosen(gas_choices[kind])
	var step := {"kind": kind, "name": chosen[1], "gas": chosen[0]}
	step.merge(extra)
	_add_amount(step, kind)
	add_step(step)


func _queue_wash() -> void:
	_queue_gas("wash", {"water_kg": snappedf(wash_water_g.value, 1.0) / 1000.0, "water_c": wash_temperature.value})


func _queue_deoxidize() -> void:
	_queue_gas("deoxidize", {"bed_c": bed_deoxidize.value})


func _queue_burn() -> void:
	var hydrogen := _chosen(gas_choices["burn"])
	add_step({"kind": "burn", "name": hydrogen[1], "gas": hydrogen[0], "hydrogen_mol": snappedf(burn_hydrogen_mol.value, 0.01),
		"air_mol": snappedf(burn_air_mol.value, 0.01), "cooling_c": burn_cooling.value})


func _queue_mix() -> void:
	var first := _chosen(gas_choices["mix_first"])
	var second := _chosen(gas_choices["mix_second"])
	add_step({"kind": "mix", "first": first[0], "first_mol": snappedf(mix_first_mol.value, 0.01),
		"second": second[0], "second_mol": snappedf(mix_second_mol.value, 0.01), "names": [first[1], second[1]]})


func _queue_dry() -> void:
	_queue_gas("dry", {"agent": str(View.value(dry_agent)), "agent_g": snappedf(dry_agent_g.value, 1.0)})


func _queue_compress() -> void:
	_queue_gas("compress", {"outlet_atm": outlet_atm.value, "stages": int(stages.value), "cooling_c": compress_cooling.value, "drive": str(View.value(drive_choice))})


func _queue_synthesis() -> void:
	var cylinder := _chosen(gas_choices["synthesis"])
	add_step({"kind": "synthesis", "name": cylinder[1], "gas": cylinder[0], "catalyst": str(View.value(catalyst_choice)),
		"catalyst_g": snappedf(catalyst_g.value, 0.1), "bed_c": bed_temperature.value, "space_velocity": space_velocity.value,
		"hours": run_minutes.value / 60.0, "condenser_c": cold_temperature.value})


func _queue_titrate() -> void:
	var extra := {"sample_l": titrate_sample_ml.value / 1000.0, "acid_ml": snappedf(acid_ml.value, 0.1)}
	# NOTE2d: the empty receiver is a titration with no gas: only a blank.
	if str(View.value(gas_choices["titrate"])) == EMPTY_RECEIVER:
		var step := {"kind": "titrate", "gas": EMPTY_RECEIVER}
		step.merge(extra)
		add_step(StudyColumn.blank_step(step))
		return
	_queue_analysis(titrate_blank, "titrate", "gas", gas_choices["titrate"], extra)


func _queue_water() -> void:
	_queue_analysis(water_blank, "water", "gas", gas_choices["water"], {"sample_l": water_sample_ml.value / 1000.0})


## NOTE2d: an analysis, with its blank after it when asked for.
func _queue_analysis(check: CheckBox, kind: String, field: String, control: OptionButton, extra: Dictionary = {}) -> void:
	var queued := draft.size()
	_queue_choice(kind, field, control, extra)
	if check.button_pressed and draft.size() > queued: add_step(StudyColumn.blank_step(draft.back()))


func add_step(step: Dictionary) -> void:
	draft.append(step)
	_estimated.erase("draft")
	_render_draft()
	_render_synthesis_pressure()
	_refresh_estimates()


func remove_step(index: int) -> void:
	if index < 0 or index >= draft.size(): return
	draft.remove_at(index)
	_estimated.erase("draft")
	_render_draft()
	_render_synthesis_pressure()
	_refresh_estimates()


func clear_draft() -> void:
	draft.clear()
	_estimated.erase("draft")
	_render_draft()
	_render_synthesis_pressure()
	_refresh_estimates()


func _draft_steps() -> Array:
	var steps: Array = []
	for step: Dictionary in draft:
		var copy := step.duplicate(true)
		copy.erase("name")
		copy.erase("names")
		steps.append(copy)
	return steps


static func draft_action(steps: Array) -> String:
	for main: String in MAIN_STEPS:
		for step: Dictionary in steps:
			if StudyColumn.kind_of(step) == main: return str(STEPS[main][0])
	return str(STEPS[StudyColumn.kind_of(steps[0])][0]) if not steps.is_empty() else "hp_observe"


func request_draft() -> Dictionary:
	if draft.is_empty(): return {"ok": false}
	var steps := _draft_steps()
	var response := _request(steps, draft_action(steps), find_child("HpDraftActions", true, false))
	if response.get("ok", false):
		draft.clear()
		_render_draft()
		_render_synthesis_pressure()
	return response


static func _amount_text(step: Dictionary) -> String:
	return number_text("hp_panel.input.amount", float(step.mol)) if step.has("mol") else ""


func _step_text(step: Dictionary) -> String:
	var kind := str(step.kind)
	if kind == "blank": return View.blank_text(_step_text(step.of))
	var parts: Array[String] = [tr(str(STEPS[kind][1])), str(step.get("name", ""))]
	parts.append(_amount_text(step))
	match kind:
		"wash":
			parts.append(number_text("salt_panel.input.water", float(step.water_kg) * 1000.0))
			parts.append(number_text("hp_panel.input.cold", float(step.water_c)))
		"deoxidize":
			parts.append(number_text("salt_panel.input.temperature", float(step.bed_c)))
		"burn":
			parts.append(number_text("hp_panel.input.amount", float(step.hydrogen_mol)))
			parts.append(tr("sulfuric_panel.parameter_air") + " " + number_text("hp_panel.input.amount", float(step.air_mol)))
			parts.append(number_text("hp_panel.input.cold", float(step.cooling_c)))
		"mix":
			var names: Array = step.get("names", ["", ""])
			parts.append(str(names[0]) + " " + number_text("hp_panel.input.amount", float(step.first_mol)))
			parts.append(str(names[1]) + " " + number_text("hp_panel.input.amount", float(step.second_mol)))
		"dry":
			parts.append(tr("works.item.quicklime" if str(step.agent) == "quicklime" else "hp_panel.name.caustic_soda"))
			parts.append(number_text("soap_panel.weigh_amount", float(step.agent_g)))
		"compress":
			parts.append(number_text("hp_panel.input.outlet_pressure", float(step.outlet_atm)))
			parts.append(number_text("hp_panel.input.stages", float(step.stages)))
			parts.append(number_text("hp_panel.input.cooling_water", float(step.cooling_c)))
			parts.append(tr("hp_panel.drive." + str(step.drive)))
		"synthesis":
			parts.append(tr("hp_panel.name.fused_catalyst" if str(step.catalyst) == "fused" else "hp_panel.name.reduced_catalyst"))
			parts.append(number_text("soap_panel.weigh_amount", float(step.catalyst_g)))
			parts.append(number_text("salt_panel.input.temperature", float(step.bed_c)))
			parts.append(number_text("hp_panel.input.space_velocity", float(step.space_velocity)))
			parts.append(number_text("elec_panel.input.minutes", float(step.hours) * 60.0))
			parts.append(number_text("hp_panel.input.cold", float(step.condenser_c)))
		"titrate":
			parts.append(number_text("hp_panel.input.sample", float(step.sample_l) * 1000.0))
			parts.append(number_text("hp_panel.input.acid", float(step.acid_ml)))
		"water", "coal_trace":
			parts.append(number_text("hp_panel.input.sample", float(step.sample_l) * 1000.0))
		"generate":
			parts.append(tr(GENERATOR_KEYS[str(step.generator)]))
			parts.append(number_text("hp_panel.input.coke", float(step.coke_g)))
		"shift":
			parts.append(number_text("hp_panel.input.steam_ratio", float(step.steam_ratio)))
			parts.append(number_text("hp_panel.input.inlet", float(step.inlet_c)))
		"scrub":
			parts.append(number_text("hp_panel.input.scrub_pressure", float(step.pressure_atm)))
			parts.append(number_text("hp_panel.input.scrub_water", float(step.water_kg)))
			parts.append(number_text("hp_panel.input.water_temperature", float(step.water_c)))
		"copper":
			parts.append(number_text("hp_panel.input.liquor", float(step.liquor_l)))
			parts.append(number_text("hp_panel.input.liquor_temperature", float(step.temperature_c)))
		"regenerate":
			parts.append(number_text("salt_panel.input.temperature", float(step.temperature_c)))
		"air_liquefy", "air_plant":
			parts.append(tr("hp_panel.machine." + str(step.machine)))
			if kind == "air_plant": parts.append(tr("hp_panel.columns." + str(step.columns)))
			parts.append(number_text("hp_panel.input.air", float(step.air_mol)))
			parts.append(number_text("hp_panel.input.outlet_pressure", float(step.pressure_atm)))
			parts.append(number_text("hp_panel.input.flow", float(step.flow_mol_s)))
			if kind == "air_plant":
				var double := str(step.columns) == "double"
				parts.append(number_text("hp_panel.input.first_column_stages" if double else "hp_panel.input.column_stages", float(step.stages_first)))
				if double: parts.append(number_text("hp_panel.input.second_column_stages", float(step.stages_second)))
			if str(step.machine) == "claude":
				parts.append(number_text("hp_panel.input.engine_fraction", float(step.engine_fraction) * 100.0))
				parts.append(number_text("hp_panel.input.inlet", float(step.engine_c)))
			if bool(step.precool): parts.append(tr("hp_panel.input.precool"))
		"air_boil_off":
			parts.append(number_text("hp_panel.input.boil_fraction", float(step.fraction) * 100.0))
			parts.append(number_text("hp_panel.input.scrub_pressure", float(step.pressure_atm)))
		"coke_water_wash":
			parts.append(number_text("hp_panel.input.scrub_pressure", float(step.pressure_atm)))
			parts.append(number_text("hp_panel.input.scrub_water", float(step.water_kg)))
			parts.append(number_text("hp_panel.input.water_temperature", float(step.water_c)))
		"coke_ammonia_wash":
			parts.append(number_text("hp_panel.input.ammonia_water", float(step.liquor_kg)))
			parts.append(number_text("hp_panel.input.liquor_temperature", float(step.temperature_c)))
		"coke_separate":
			parts.append(number_text("hp_panel.input.flow", float(step.flow_mol_s)))
			parts.append(number_text("hp_panel.input.ethylene_temperature", float(step.ethylene_c)))
			parts.append(number_text("hp_panel.input.methane_temperature", float(step.methane_c)))
			parts.append(number_text("hp_panel.input.liquid_nitrogen", float(step.liquid_nitrogen_mol)))
			parts.append(number_text("hp_panel.input.wash_temperature", float(step.wash_c)))
			parts.append(number_text("hp_panel.input.wash_stages", float(step.wash_stages)))
			if bool(step.expand_hydrogen): parts.append(tr("hp_panel.input.expand_hydrogen"))
			if bool(step.precool): parts.append(tr("hp_panel.input.precool"))
	return "　".join(PackedStringArray(parts.filter(func(p: String): return not p.is_empty())))


func _render_draft() -> void:
	View.clear(draft_rows)
	for index in draft.size():
		var line := View.row(draft_rows)
		line.name = "HpDraftStep_%d" % (index + 1)
		var text := View.label(tr("research_work.draft.number") % (index + 1) + " " + _step_text(draft[index]), "MonoLabel", true)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(text)
		View.button(line, tr("research_work.draft.remove"), remove_step.bind(index)).name = "HpDraftRemove_%d" % (index + 1)


# --- research work & estimates ------------------------------------------------

func _request(steps: Array, action: String, anchor: Control = null) -> Dictionary:
	var text := JSON.stringify(steps)
	if not Work.active():
		var worked: Dictionary = session.work_now(text)
		if worked.get("ok", false):
			worked = session.restore_json(str(worked.stages.back()), NotebookWorkspace.notebook)
		_worked(worked)
		return worked
	if SandboxWorkspace.background_compute:
		var begun := Work.start_request(session, work_key, "steps", [text], action, 1, func(response: Dictionary) -> void:
			_working = false
			if is_instance_valid(_preparing): _preparing.queue_free()
			_preparing = null
			if not is_inside_tree(): return
			Work.lock(_lock_root, false, KEEP)
			_worked(response))
		if begun.get("ok", false):
			_working = true
			Work.lock(_lock_root, true, KEEP)
			_preparing = Work.ResearchJobs.preparing_label(anchor if anchor != null else pending_line)
		else:
			status.text = refusal_text(begun)
		return begun
	var worked: Dictionary = session.work_now(text)
	if not worked.get("ok", false):
		_worked(worked)
		return worked
	var requested := SandboxWorkspace.research_request_panel(work_key, str(worked.before), worked.stages, action)
	if not requested.get("ok", false):
		requested["error"] = requested.get("error", {})
		requested.error["message"] = Work.ResearchJobs.refusal_text(requested)
	_worked(requested)
	return requested


func _worked(response: Dictionary) -> void:
	_estimated.clear()
	if response.get("ok", false):
		status.text = ""
		refresh()
	else:
		refresh()
		status.text = refusal_text(response)


func _estimate(name: String, steps: Array) -> String:
	if steps.is_empty():
		_discard_estimate(name)
		return ""
	var key := JSON.stringify(steps) + str(session.export_json().length()) + "@" + str(_day)
	if _estimated.has(name) and _estimated[name][0] == key: return _estimated[name][1]
	if SandboxWorkspace.background_compute and SandboxWorkspace.session != null:
		if str(_estimating.get(name, {}).get("key", "")) == key: return ""
		_discard_estimate(name)
		var begun: Dictionary = session.start_estimate(JSON.stringify(steps))
		if begun.get("ok", false):
			_estimating[name] = {"key": key, "stage": "steps", "ticket": int(begun.ticket)}
			set_process(true)
		return ""
	var text := ""
	var worked: Dictionary = session.work_now(JSON.stringify(steps))
	if worked.get("ok", false):
		text = Work.estimate_text(SandboxWorkspace.research_estimate_panel(work_key, str(worked.before), worked.stages))
	_estimated[name] = [key, text]
	return text


func _process(_delta: float) -> void:
	if _estimating.is_empty():
		set_process(false)
		return
	for name: String in _estimating.keys():
		var running: Dictionary = _estimating[name]
		if str(running.stage) == "steps":
			var worked: Dictionary = session.poll_estimate(int(running.ticket))
			if worked.get("pending", false): continue
			var begun: Dictionary = SandboxWorkspace.session.start_research_estimate_panel(work_key, 1, str(worked.get("before", "")), JSON.stringify(worked.get("stages", []))) if worked.get("ok", false) else {}
			if not begun.get("ok", false):
				_estimated_done(name, str(running.key), "")
				continue
			running["stage"] = "research"
			running["ticket"] = int(begun.ticket)
		else:
			var estimate: Dictionary = SandboxWorkspace.session.poll_research_estimate_panel(int(running.ticket))
			if estimate.get("pending", false): continue
			_estimated_done(name, str(running.key), Work.estimate_text(estimate))


func _estimated_done(name: String, key: String, text: String) -> void:
	_estimating.erase(name)
	_estimated[name] = [key, text]
	if name == "draft" and Work.pending(work_key).is_empty() and not _working:
		draft_estimate.text = text
		draft_estimate.visible = not text.is_empty()


func _discard_estimate(name: String) -> void:
	var running: Dictionary = _estimating.get(name, {})
	if running.is_empty(): return
	_estimating.erase(name)
	if str(running.stage) == "steps":
		session.discard_estimate(int(running.ticket))
	elif SandboxWorkspace.session != null:
		SandboxWorkspace.session.discard_research_estimate_panel(int(running.ticket))


func _exit_tree() -> void:
	for name: String in _estimating.keys().duplicate(): _discard_estimate(name)


func _refresh_estimates() -> void:
	if draft_estimate == null: return
	var shown := Work.active() and Work.pending(work_key).is_empty() and not _working
	draft_estimate.text = _estimate("draft", _draft_steps()) if shown else ""
	draft_estimate.visible = shown and not draft_estimate.text.is_empty()


# --- the notebook -------------------------------------------------------------

func _build_notebook(parent: Control) -> void:
	var frame := View.panel(parent, tr("recovery_panel.ready.label_10"), 300)
	var scroll := View.scrollbox(frame)
	scroll.name = "HpNotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)
	study_column = StudyColumn.new(_study_spec())
	study_column.build(right)
	_alias_study_column()
	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = "HpRecords"
	records.add_theme_constant_override("separation", 6)


## What the shared research column needs of this screen (NOTE2d).
func _study_spec() -> Dictionary:
	return {
		"names": {"claim": "HpClaim", "add": "HpAddClaim", "predicted": "HpPredicted", "tolerance": "HpTolerance", "predict": "HpPredict", "role": "HpEvidenceRole", "link": "HpEvidence", "stage": "HpStage", "limits": "HpLimits"},
		"claim_id": _claim_id,
		"set_claim": func(id: int): session.set_claim(id),
		"result": _notebook_result,
		"own": _own_record,
		"source": evidence_source,
		"line": func(measured: Dictionary): return reading_line(measured, str(measured.get("vessel", "")), null),
		"number": {"spin": {"min": 0.0, "max": 100.0, "step": 0.1, "suffix": " %", "value": 3.0},
			"tolerance": {"min": 0.1, "max": 50.0, "step": 0.1, "suffix": " %", "value": 0.3},
			"label": func(v: float): return tr("hp_panel.predict_ammonia") % ("%.1f" % v),
			"statement": func(v: float): return SavedText.hp_prediction_ammonia(v),
			"unit": func(): return "Fraction", "scale": func(): return 0.01},
	}


func _alias_study_column() -> void:
	claim = study_column.claim
	role = study_column.role
	study_line = study_column.study_line
	study_limits = study_column.study_limits
	predicted_label = study_column.predicted_label
	predicted = study_column.predicted
	tolerance = study_column.tolerance


func create_claim() -> Dictionary:
	return study_column.create_claim()


func predict() -> Dictionary:
	return study_column.predict()


func link_evidence() -> Dictionary:
	return study_column.link_evidence()


func _claim_id() -> int:
	var id: Variant = session.get_state().get("claim")
	return int(id) if id != null else 0


func _claim() -> Dictionary:
	return study_column.claim_item()


func _notebook_result(response: Dictionary) -> Dictionary:
	status.text = "" if response.get("ok", false) else str(response.get("error", {}).get("message", ""))
	refresh()
	return response


## A record of the high-pressure bench: one of its operations (their keys
## start "Hp"), and nothing of the coal gas bench.
static func record_is_high_pressure(record: Dictionary) -> bool:
	if record_is_coal(record) or record_is_air(record) or record_is_coke(record): return false
	for step: Dictionary in record.get("steps", []):
		var operation: Variant = step.get("operation")
		if operation is Dictionary and not operation.is_empty() and str(operation.keys()[0]).begins_with("Hp"):
			return true
	return false


## Whether a record's operations (a blank's own) have a kind starting with
## `kind_prefix`, or name a container starting with `id_prefix` or one of the
## `stocks`.
static func _record_names(record: Dictionary, kind_prefix: String, id_prefix: String, stocks: Dictionary) -> bool:
	for step: Dictionary in record.get("steps", []):
		var operation: Variant = step.get("operation")
		if not operation is Dictionary or operation.is_empty(): continue
		var kind := str(operation.keys()[0])
		var data: Variant = operation[kind]
		if kind == "Blank" and data is Dictionary and data.get("of") is Dictionary and not data.of.is_empty():
			kind = str(data.of.keys()[0])
			data = data.of[kind]
		if not kind_prefix.is_empty() and kind.begins_with(kind_prefix): return true
		if data is Dictionary:
			for value: Variant in data.values():
				if value is String and (value.begins_with(id_prefix) or stocks.has(value)): return true
	return false


## HP1f-2.2: a record of the air separation bench: one of its operations
## (their keys start "Air") or one of its containers ("cg-air...").
static func record_is_air(record: Dictionary) -> bool:
	return _record_names(record, "Air", "cg-air", {})


## HP1f-2.2: a record of the coke-oven gas bench: one of its operations
## (their keys start "Coke"), one of its containers ("cg-coke...") or stocks.
static func record_is_coke(record: Dictionary) -> bool:
	return _record_names(record, "Coke", "cg-coke", COKE_STOCKS)


## HP1f-1.2: a record of the coal gas bench: one of its operations (their
## keys start "Coal") or one of its containers ("cg-..." or its stocks), and
## none of the air separation's or the coke-oven gas bench's (which run the
## coal bench's analyses too).
static func record_is_coal(record: Dictionary) -> bool:
	if record_is_air(record) or record_is_coke(record): return false
	return _record_names(record, "Coal", "cg-", COAL_STOCKS)


## Whether this screen's records hold `record`.
func _own_record(record: Dictionary) -> bool:
	return record_is_high_pressure(record)


static func _measurement_index(step: Dictionary, instrument: String) -> int:
	var measured: Array = step.report.get("measurements", [])
	for index in measured.size():
		if str(measured[index].get("instrument", "")) == instrument: return index
	return -1


## [operation, derived value, rationale] of the readings linked first.
func _evidence_wanted() -> Array:
	return [
		["HpTitrateAmmonia", "hp-ammonia-fraction", SavedText.HP_TITRATE],
		["HpAnalyseGas", "hp-hydrogen-fraction", SavedText.HP_ANALYSE],
	]


## The newest record's reading of the first of [method _evidence_wanted] it
## holds.
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var wanted := _evidence_wanted()
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not _own_record(record): continue
		for entry: Array in wanted:
			for step_index in range(record.steps.size() - 1, -1, -1):
				var step: Dictionary = record.steps[step_index]
				var operation: Variant = step.operation
				if not operation is Dictionary or not operation.has(entry[0]): continue
				var datum := _measurement_index(step, entry[1])
				if datum >= 0:
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}, "rationale": entry[2]}
	return {}


func _record_dates() -> Dictionary:
	return SandboxWorkspace.session.research_record_dates() if SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_record_dates") else {}


func _own_records() -> Array:
	if NotebookWorkspace.notebook == null: return []
	return NotebookWorkspace.notebook.get_state().get("records", []).filter(_own_record)


func _render_records() -> void:
	View.clear(records)
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null: return
	var dates := _record_dates()
	var shown := 0
	var listed: Array = notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not _own_record(record): continue
		var box := View.column(records)
		box.add_theme_constant_override("separation", 2)
		var id := int(record.metadata.id)
		box.add_child(View.label("#%d  %s" % [id, SavedText.display(record.metadata.get("method", ""))], "NoteLabel", true))
		var span: Variant = dates.get("records", {}).get(str(id))
		if span is Dictionary:
			box.add_child(View.label(tr("research_work.notebook.dates") % [int(span.started_day), int(span.completed_day)], "MutedLabel"))
		for step: Dictionary in record.steps:
			var op_line := View.operation_text(step.operation)
			if not op_line.is_empty(): box.add_child(View.label(op_line, "MutedLabel", true))
			for reading: Dictionary in step.report.get("measurements", []):
				var vessel := str(reading.get("vessel", ""))
				var line := reading_line(reading, "" if vessel == "blank" else vessel, null)
				if View.is_blank(step.operation): line = View.blank_text(line)
				box.add_child(View.label(line, "MonoLabel", true))
			for seen: Dictionary in step.report.get("observations", []):
				var line := View.observation_text(seen.kind, str(seen.vessel))
				if not line.is_empty(): box.add_child(View.label(line, "NoteLabel", true))
		shown += 1
		if shown >= 6: break
	study_column.render()


# --- the bench and results ----------------------------------------------------

func refresh() -> void:
	if session == null or status == null: return
	if SandboxWorkspace.active: _day = int(SandboxWorkspace.state().get("day", 0))
	for tab: String in sub_views:
		if sub_views[tab].visible: sub_views[tab].refresh()
	var job := Work.pending(work_key)
	Work.lock(_lock_root, not job.is_empty() or _working, KEEP)
	pending_line.text = Work.pending_text(job) if not job.is_empty() else ""
	pending_line.visible = not pending_line.text.is_empty()
	if not job.is_empty(): status.text = pending_line.text
	elif status.text == _pending_text: status.text = ""
	_pending_text = pending_line.text
	var bench := _bench()
	_render_sources(bench)
	_render_results(bench)
	var snapshot := JSON.stringify(bench.get("batches"))
	if snapshot != _shown_results and not _shown_results.is_empty():
		_scroll_to_results.call_deferred()
	_shown_results = snapshot
	_render_records()
	_refresh_estimates()


func _scroll_to_results() -> void:
	for _i in range(2):
		if not is_inside_tree(): return
		await get_tree().process_frame
	if is_instance_valid(_operations_scroll) and is_instance_valid(results):
		_operations_scroll.scroll_vertical = maxi(0, int(results.position.y) - 8)


func _line(parent: Control, text: String, variation: String, node_name: String) -> void:
	if text.is_empty(): return
	var label := View.label(text, variation, true)
	label.name = node_name
	parent.add_child(label)


## One reading as shown: 「<place or container>　<instrument> value unit」, a
## meter's own sentence, or a value worked out from readings.
static func reading_line(reading: Dictionary, at: String, container: Variant) -> String:
	var elec: GDScript = load("res://scripts/elec_panel.gd")
	var instrument := str(reading.get("instrument", ""))
	var head := place_name(at)
	if head.is_empty() and container is Dictionary:
		head = container_name(str(container.get("tag", "")), container.get("number"))
	if head.is_empty(): head = id_name(at)
	var text := ""
	if DERIVED.has(instrument):
		text = elec._assay_text(str(TranslationServer.translate(DERIVED[instrument])), reading, 100.0, int(DERIVED_DECIMALS.get(instrument, 2)), "%")
	elif (at.begins_with("coal-") or at.begins_with("air-") or at.begins_with("coke-")) and instrument in ["hp-electricity-meter", "hp-steam-meter"]:
		# HP1f-1.2: the wash pump's and the regenerator's own meters; HP1f-2.2:
		# the air plant's and the cold box's.
		text = View.quantity_text(reading)
	else:
		match instrument:
			"hp-electricity-meter":
				return str(TranslationServer.translate("hp_panel.reading.electricity")) % elec._measure_text(reading, 1.0, 3)
			"hp-steam-meter":
				return str(TranslationServer.translate("hp_panel.reading.steam")) % elec._measure_text(reading, 1.0, 2)
			"hp-balance":
				text = str(TranslationServer.translate("elec_panel.reading.balance")) % elec._measure_text(reading, 1000.0, 2)
			"hp-analytical-balance":
				text = str(TranslationServer.translate("elec_panel.reading.balance")) % elec._measure_text(reading, 1000.0, 4)
			"hp-thermometer":
				text = str(TranslationServer.translate("salt_panel.obs.temperature")) % elec._temp_text(reading)
			"hp-burette":
				text = str(TranslationServer.translate("soap_panel.reading.burette")) % elec._measure_text(reading, 1.0e6, 2)
			"hp-gas-meter":
				text = str(TranslationServer.translate("hp_panel.instrument.gas_meter")) + " " + elec._measure_text(reading, 1000.0, 3) + " L"
			_:
				text = View.quantity_text(reading)
	return text if head.is_empty() else head + "　" + text


func _render_entry(group: Control, entry: Dictionary, prefix: String) -> void:
	var kind := str(entry.get("kind", ""))
	var blank := bool(entry.get("blank", false))
	if STEPS.has(kind):
		var op := tr(STEPS[kind][1])
		_line(group, View.blank_text(op) if blank else op, "MutedLabel", prefix + "Op")
	if entry.get("pressure_atm") != null:
		_line(group, tr("hp_panel.input.cylinder_pressure") % View.significant(float(entry.pressure_atm), 3), "NoteLabel", prefix + "Pressure")
	var number := 0
	for reading: Dictionary in entry.get("readings", []):
		number += 1
		var instrument := str(reading.get("instrument", ""))
		# A blank's place is the apparatus, not a container.
		var at := "" if blank and str(reading.get("at", "")) == "blank" else str(reading.get("at", ""))
		var text := reading_line(reading, at, reading.get("container"))
		_line(group, View.blank_text(text) if blank else text, "MonoLabel", "%sReading_%d_%s" % [prefix, number, instrument.replace("-", "_")])
	var seen := str(entry.get("seen", "")) if entry.get("seen") != null else ""
	if SEEN.has(seen):
		var target: Variant = entry.get("target")
		var name := container_name(str(target.tag), target.get("number")) if target is Dictionary else ""
		_line(group, name + "　" + tr(SEEN[seen]), "NoteLabel", prefix + "Seen")


## 「%s（第 %d 日）」 with the day the work's record was completed.
func _batch_heading(batch: Dictionary, own: Array, dates: Dictionary) -> String:
	var action := str(batch.get("action", ""))
	var work_name := tr("research_work.job.panel_name") % [tr("hp_panel.title"), SavedText.action_name(action)]
	var day := _day
	var index := int(batch.get("batch_index", -1))
	var count := int(batch.get("batch_count", 0))
	if index >= 0 and count > 0 and own.size() >= count:
		var record: Dictionary = own[own.size() - count + index]
		var span: Variant = dates.get("records", {}).get(str(int(record.metadata.id)))
		if span is Dictionary: day = int(span.completed_day)
	return tr("elec_panel.result_group") % [work_name, day]


func _render_results(bench: Dictionary) -> void:
	View.clear(results)
	var extrapolated := false
	var batches: Array = bench.get("batches", [])
	if not batches.is_empty():
		var own := _own_records()
		var dates := _record_dates()
		for index in mini(SHOWN_BATCHES, batches.size()):
			if index > 0: results.add_child(HSeparator.new())
			var group := View.column(results)
			group.name = "HpBatch_%d" % index
			group.add_theme_constant_override("separation", 2)
			_line(group, _batch_heading(batches[index], own, dates), "NoteLabel", "HpBatchHeading_%d" % index)
			var number := 0
			for entry: Dictionary in batches[index].get("entries", []):
				number += 1
				if bool(entry.get("extrapolated", false)): extrapolated = true
				_render_entry(group, entry, "Hp%d_%d_" % [index, number])
	extrapolated_note.visible = extrapolated
