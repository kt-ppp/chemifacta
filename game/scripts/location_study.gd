extends Control
## M12 industry study. Research parameters change physical flows, never bonuses.
const Bar = preload("res://scripts/sandbox_bar.gd")
const View = preload("res://scripts/research_notebook.gd")
const MapView = preload("res://scripts/location_map.gd")
const CostChart = preload("res://scripts/location_cost_chart.gd")
const PriceChart = preload("res://scripts/location_price_chart.gd")
const ContactorPicker = preload("res://scripts/contactor_picker.gd")
const RecoveryPanel = preload("res://scripts/recovery_panel.gd")
const Uncertainty = preload("res://scripts/uncertainty_text.gd")
const Inventory = preload("res://scripts/regional_inventory.gd")
const QuoteBatch = preload("res://scripts/quote_batch.gd")
const WorksPanel = preload("res://scripts/works_panel.gd")
const DEMO_SEED := 0x4348454d
var session: RefCounted
var result: Dictionary = {}
var stage_key := "after"
var selected_id := -1
var route: OptionButton
var acid: OptionButton
var disposal: OptionButton
var notebook_source: OptionButton
var recovery_value: Label
var stripper_design: VBoxContainer
var absorber_design: VBoxContainer
var knowledge: CheckBox
var price: SpinBox
var map: Control
var chart: Control
var price_chart: Control
var selected_title: Label
var selected_total: Label
var investment: Label
var investment_warning: Label
## LOC1: the recovery row of the breakdown (the recorded estimate), or why
## the ammonia process has no cost.
var recovery_note: Label
var energy: Label
var flow_details: Label
var comparison: Label
var explanation: Label
var branches: Label
var status: Label
var map_title: Label
var legend: Label
var stage_buttons: Dictionary = {}
var debounce: Timer
var build_button: Button
var construction_quote: Dictionary = {}
var capacity_factor := 1.0:
	set(value):
		capacity_factor = value
		_factor_chosen = true
## PH1g: until a design factor is chosen, the saltworks starts at a quarter
## (×1 costs more than three times a new institute's money).
const SALTWORKS_FIRST_FACTOR := 0.25
var _factor_chosen := false
## OPS1: the chosen water intake (its logistics node; -1: the site's default).
var intake_node := -1
var intake_title: Label
var intake_picker: OptionButton
var intake_note: Label
var _intake_quote: Dictionary = {}
var _source_selection := 0
## CH1c-2 鉛室法（硫酸）: the sandbox's lead-chamber siting (economy session),
## shown on the same map, breakdown and construction as the soda routes.
var notice: Label
var stage_row: HBoxContainer
var route_filter: OptionButton
var soda_controls: VBoxContainer
var lead_controls: VBoxContainer
var saltworks_controls: VBoxContainer
var saltworks_panel: Dictionary = {}
## MET1d-3 「製鉄（木炭）」「製鉄（コークス）」: 「送風の温度 %d ℃」 (研究前 the
## outside air, 研究後 the hot blast) and 「石灰石（鉱石 1 t あたり）%s t」;
## the comparison runs off the main thread (UI3, the economy session's
## ticket).
var iron_controls: VBoxContainer
var iron_blast: SpinBox
var iron_limestone: SpinBox
var iron_hot_c := 200.0
var iron_ambient_c := 25.0
var iron_limits: Dictionary = {}
## MET1d-3.1: 「この場所に高炉を建てる」 (the map's 「施設を建てる」).
var iron_build_button: Button
## CER1d.1: 「この場所にガラス工房を建てる」「この場所に石灰窯を建てる」.
var kiln_build_button: Button
## FAT1d: 「この場所に石けん工場を建てる」.
var soap_build_button: Button
## ELEC2d 「苛性ソーダ（食塩の電気分解）」: 「動力」 and 「この場所に食塩電解工場を
## 建てる」.
var elec_controls: VBoxContainer
var elec_power: OptionButton
var caustic_build_button: Button
var ammonia_build_button: Button
## HP1e-2: 「この場所に硝酸工場を建てる」.
var nitric_build_button: Button
## PET1d: 「この場所に製油所を建てる」「この場所に乾留工場を建てる」.
var petroleum_build_button: Button
## ORG1f-2: 「この場所にアリザリン工場を建てる」.
var dyestuff_build_button: Button
## POLY1e 「この場所にゴム工場を建てる」.
var rubber_build_button: Button
var lead_build_button: Button
## MET2S-2 「この場所に湿式銅工場・電解精錬所・銅の製錬所を建てる」.
var copper_build_button: Button
## POLY1c-3 「この場所に木材乾留所・合成フェノール工場・カゼイン樹脂工場を建てる」.
var resin_build_button: Button
const RESIN_ROUTE_KEYS := {"resin_methanol": "location_study.build_controls.resin_methanol", "resin_phenol": "location_study.build_controls.resin_phenol", "resin_casein": "location_study.build_controls.resin_casein"}
const RESIN_BUTTON_KEYS := {"resin_methanol": "location_study.build_details.resin_button_methanol", "resin_phenol": "location_study.build_details.resin_button_phenol", "resin_casein": "location_study.build_details.resin_button_casein"}
const RESIN_NOTICE_KEYS := {"resin_methanol": "location_study.build_ui.notice_resin_methanol", "resin_phenol": "location_study.build_ui.notice_resin_phenol", "resin_casein": "location_study.build_ui.notice_resin_casein"}
const RESIN_PER_T_KEYS := {"methanol": "location_study.resin.per_t_methanol", "phenol": "location_study.resin.per_t_phenol", "casein": "location_study.resin.per_t_casein"}
## POLY1c-3 「この場所に木材乾留所を建てる」「…合成フェノール工場を建てる」「…カゼイン
## 樹脂工場を建てる」 open the map's build form at the chosen point with the
## compared works' kind (the form's default size).
func request_resin_build() -> Dictionary:
	var item := selected()
	if item.is_empty() or not resin_mode(): return {}
	var kinds := {"resin_methanol": "wood_distillery", "resin_phenol": "synthetic_phenol_works", "resin_casein": "casein_plastic_works"}
	var request := {"kind": kinds[str(View.value(route))]}
	RegionWorkspace.selected = Vector2(float(item.x_m), float(item.z_m))
	RegionWorkspace.pending_works = request
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")
	return request


## NUC1S 「ウランの工場」「モナズ石の工場」「ラジウムの分離室」 and ELEC4S
## 「アルミニウム」.
var aluminium_build_button: Button
const NUC_ROUTE_KEYS := {"nuc_uranium_works": "works.name.uranium_works", "nuc_monazite_works": "works.name.monazite_works", "nuc_radium_room": "works.name.radium_room"}
## The band's rows of a nuclear works' estimate: [cost code, name key].
const NUC_COST_ROWS := [["reagents", "location_study.nuc.cost.reagents"], ["transport:feed", "location_study.nuc.cost.transport_feed"], ["transport:reagents", "location_study.nuc.cost.transport_reagents"], ["transport:product", "location_study.nuc.cost.transport_product"], ["wages", "location_study.nuc.cost.wages"], ["upkeep", "location_study.nuc.cost.upkeep"], ["capital", "location_study.nuc.cost.capital"], ["disposal", "location_study.nuc.cost.disposal"]]

func nuc_mode() -> bool:
	return route != null and str(View.value(route)).begins_with("nuc_")

func aluminium_mode() -> bool:
	return route != null and str(View.value(route)) == "aluminium"

## 「この場所にアルミニウムの電解所を建てる」.
func request_aluminium_build() -> Dictionary:
	var item := selected()
	if item.is_empty() or not aluminium_mode(): return {}
	var request := {"kind": "aluminium_works"}
	RegionWorkspace.selected = Vector2(float(item.x_m), float(item.z_m))
	RegionWorkspace.pending_works = request
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")
	return request


## FERM1-3 「エタノール（蒸留所）」「酢酸（発酵）」.
var ferm_build_button: Button
const FERM_ROUTE_KEYS := {"ferm_ethanol": "location_study.build_controls.ferm_ethanol", "ferm_acetic": "location_study.build_controls.ferm_acetic", "ferm_salicylic": "location_study.build_controls.ferm_salicylic", "ferm_sugar": "location_study.build_controls.ferm_sugar"}
const FERM_BUTTON_KEYS := {"ferm_ethanol": "location_study.build_details.ferm_button_ethanol", "ferm_acetic": "location_study.build_details.ferm_button_acetic", "ferm_salicylic": "location_study.build_details.ferm_button_salicylic", "ferm_sugar": "location_study.build_details.ferm_button_sugar"}
const FERM_NOTICE_KEYS := {"ferm_ethanol": "location_study.build_ui.notice_ferm_ethanol", "ferm_acetic": "location_study.build_ui.notice_ferm_acetic", "ferm_salicylic": "location_study.build_ui.notice_ferm_salicylic", "ferm_sugar": "location_study.build_ui.notice_ferm_sugar"}
const FERM_PER_T_KEYS := {"ethanol": "location_study.ferm.per_t_ethanol", "acetic": "location_study.ferm.per_t_acetic", "salicylic": "location_study.ferm.per_t_salicylic", "sugar": "location_study.ferm.per_t_sugar"}
func request_ferm_build() -> Dictionary:
	var item := selected()
	if item.is_empty() or not ferm_mode(): return {}
	var kinds := {"ferm_ethanol": "alcohol_distillery", "ferm_acetic": "vinegar_works", "ferm_salicylic": "pharma_works", "ferm_sugar": "sugar_refinery"}
	var request := {"kind": kinds[str(View.value(route))]}
	RegionWorkspace.selected = Vector2(float(item.x_m), float(item.z_m))
	RegionWorkspace.pending_works = request
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")
	return request


## ADV1S: 「金属ケイ素」, its current from a steam power house or a water wheel.
var silicon_build_button: Button
func silicon_mode() -> bool:
	return route != null and str(View.value(route)) == "silicon_metal"

## 「この場所にケイ素の電気炉を建てる」.
func request_silicon_build() -> Dictionary:
	var item := selected()
	if item.is_empty() or not silicon_mode(): return {}
	var request := {"kind": "silicon_furnace_works"}
	RegionWorkspace.selected = Vector2(float(item.x_m), float(item.z_m))
	RegionWorkspace.pending_works = request
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")
	return request


## POLY1d-3 「この場所にビスコース工場を建てる」「この場所に銅アンモニア工場を建てる」.
var cellulose_build_button: Button
const CELLULOSE_ROUTE_KEYS := {"cellulose_viscose_sulfite": "location_study.build_controls.cellulose_viscose_sulfite", "cellulose_viscose_soda": "location_study.build_controls.cellulose_viscose_soda", "cellulose_cuprammonium_plain": "location_study.build_controls.cellulose_cuprammonium_plain", "cellulose_cuprammonium_vats": "location_study.build_controls.cellulose_cuprammonium_vats"}
const CELLULOSE_BUTTON_KEYS := {"cellulose_viscose_sulfite": "location_study.build_details.cellulose_button_viscose", "cellulose_viscose_soda": "location_study.build_details.cellulose_button_viscose", "cellulose_cuprammonium_plain": "location_study.build_details.cellulose_button_cuprammonium", "cellulose_cuprammonium_vats": "location_study.build_details.cellulose_button_cuprammonium"}
## 「△ 価格と費用は…／ レーヨン 1 t あたり」 (the band as it is now, with the unit).
const CELLULOSE_NOTICE_KEY := "location_study.build_ui.notice_cellulose"
## POLY1d-3 「この場所にビスコース工場を建てる」 / 「…銅アンモニア工場を建てる」 open
## the map's build form at the chosen point with the compared works' kind (the
## form's compared size, and the compared recovery equipment).
func request_cellulose_build() -> Dictionary:
	var item := selected()
	if item.is_empty() or not cellulose_mode(): return {}
	var code := str(View.value(route))
	var request := {"kind": "viscose_works" if code.begins_with("cellulose_viscose") else "cuprammonium_works"}
	if code == "cellulose_cuprammonium_vats": request["extra_recovery_vats"] = true
	if code == "cellulose_cuprammonium_vats": request["size"] = "cuprammonium_works_vats"
	RegionWorkspace.selected = Vector2(float(item.x_m), float(item.z_m))
	RegionWorkspace.pending_works = request
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")
	return request


## ACID2d-2: 「この場所に過リン酸石灰工場を建てる」「この場所に硫安工場を建てる」.
var fertilizer_build_button: Button
var _iron_ticket := -1
## CER1d: 「ガラス」「石灰」: the left column's 「窯：るつぼ窯」/「窯：蓄熱式」 (glass).
var kiln_controls: VBoxContainer
var kiln_label: Label
## Set while the blast input is set for a stage (its range moves the value).
var _syncing_blast := false

const SALTWORKS_TRADITIONAL := {
	"solar_fraction": 0.0,
	"crystallization_water_removal_fraction": 0.85,
	"bittern_purge_fraction": 1.0,
	"retained_liquor_fraction": 0.10,
	"wash_water_per_solid_mass": 0.0,
	"drying_fraction": 0.0,
}

const SALTWORKS_FIELDS := [
	{"key": "solar_fraction", "label": "location_study.saltworks.solar_fraction", "suffix": "Solar", "scale": 100.0, "min": 0.0, "max": 100.0, "step": 1.0, "decimals": 0},
	{"key": "crystallization_water_removal_fraction", "label": "location_study.saltworks.crystallization_fraction", "suffix": "Crystallization", "scale": 100.0, "min": 0.0, "max": 100.0, "step": 1.0, "decimals": 0},
	{"key": "bittern_purge_fraction", "label": "location_study.saltworks.bittern_purge_fraction", "suffix": "BitternPurge", "scale": 100.0, "min": 0.0, "max": 100.0, "step": 1.0, "decimals": 0},
	{"key": "retained_liquor_fraction", "label": "location_study.saltworks.retained_liquor_fraction", "suffix": "RetainedLiquor", "scale": 100.0, "min": 2.0, "max": 15.0, "step": 1.0, "decimals": 0},
	{"key": "wash_water_per_solid_mass", "label": "location_study.saltworks.wash_water_ratio", "suffix": "WashWater", "scale": 1.0, "min": 0.0, "max": 1.0, "step": 0.01, "decimals": 2},
	{"key": "drying_fraction", "label": "location_study.saltworks.fire_drying_fraction", "suffix": "Drying", "scale": 100.0, "min": 0.0, "max": 100.0, "step": 1.0, "decimals": 0},
]
var lead_source: OptionButton
var lead_choice: OptionButton
var lead_glover: OptionButton
var lead_absorber: VBoxContainer
var lead_stages: SpinBox
var lead_stages_label: Label
var lead_product: Label
var lead_prediction: Label
## R3b: the ammonia process's 「予熱部の段数」 and the limestone the player's
## pilot records give for it.
var preheater_stages: SpinBox
var preheater_label: Label
var preheater_prediction: Label
## LOC1 6 章 3: the recorded recovery is above the conditions' limit.
var limit_note: Label
## LOC2: note naming the brine analysis day when Solvay costs use it.
var brine_note: Label
## The map of the last soda comparison (the lead chamber reuses it).
var map_data: Dictionary = {}
var _choice_selection := -1
const CAPACITY_FACTORS := [0.1, 0.25, 0.5, 1.0]
## OPS1 water body codes of the intake choices -> catalog keys.
const INTAKE_KINDS := {"river": "factory_operation.intake.river", "lake": "factory_operation.intake.lake"}
## UI3: a comparison is being calculated off the main thread; the conditions
## changed meanwhile (its result is discarded and the newest conditions are
## calculated next); when it was asked for.
var computing := false
var _changed_while_computing := false
var _computing_started := 0
## The previous result's table, shown at 0.5 opacity while computing.
var _result_views: Array[Control] = []
var _details_rows: VBoxContainer
## UI3: the details panel's construction quote being calculated (a
## QuoteBatch) and what it is for: "intakes" (the site's intake choices and
## its investment line) or "investment" (another intake chosen).
var _intake_batch: RefCounted = null
var _intake_purpose := ""
## UI3: the confirmation window's poll of its quotes (every frame).
var _dialog_poll := Callable()
## Checks and captures only: the results calculated are not taken yet (the
## screen stays as while they are calculated). Never set by the game.
var hold_results := false
const COMPUTING_OPACITY := 0.5

func _ready() -> void:
	# PERF4b: the parts are added while the screen is hidden (docs/perf/PERF4.md 6).
	View.build_hidden(self, _build_screen)


func _build_screen() -> void:
	session = ClassDB.instantiate("IndustrySession")
	_build_ui()
	SandboxWorkspace.changed.connect(schedule_refresh)
	# Explicit isolated demo: never writes RegionWorkspace or player surveys.
	# UI3: in the background the screen opens at once and calculates its own
	# comparison off the main thread (`refresh`).
	var started: Dictionary
	if SandboxWorkspace.background_compute:
		started = session.call("open_comparison_known", RegionWorkspace.view_session()) if SandboxWorkspace.active else session.open_demo(DEMO_SEED)
	else:
		started = session.call("start_comparison_known", RegionWorkspace.view_session(), NotebookWorkspace.notebook) if SandboxWorkspace.active else session.start_demo(DEMO_SEED)
	if not started.get("ok", false):
		_show_error(started)
		return
	price.set_value_no_signal(float(started.options.ammonia_price))
	map_data = started.get("map", {})
	refresh()

func _build_ui() -> void:
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for edge in ["left","top","right","bottom"]: margin.add_theme_constant_override("margin_" + edge, 12)
	add_child(margin)
	View.add_sandbox_bar(self, "location_study", margin)
	var shell := View.column(margin)
	shell.add_theme_constant_override("separation", 8)
	var header := View.row(shell)
	# W3: 「CHEMIFACTA／立地比較（{地域名}）」 — the shown region's sites.
	View.screen_title(header, RegionWorkspace.screen_title(tr("location_study.build_ui.label")) if SandboxWorkspace.active else tr("location_study.build_ui.label"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	notice = View.label(tr("location_study.build_ui.notice"), "WarningLabel")
	notice.name = "LocationApproximation"
	shell.add_child(notice)
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation",12)
	_build_controls(body)
	var center := View.column(body)
	center.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var tabs := View.row(center)
	stage_row = tabs
	for entry in [["before",tr("location_study.build_ui.text")],["after",tr("location_study.build_ui.text_2")]]:
		var button := View.button(tabs, entry[1], set_stage.bind(entry[0]))
		button.toggle_mode = true
		button.name = "LocationStage_" + entry[0]
		stage_buttons[entry[0]] = button
	map_title = View.label("", "MonoLabel")
	tabs.add_child(map_title)
	route_filter = OptionButton.new()
	route_filter.name = "LocationFlowFilter"
	route_filter.custom_minimum_size.x = 128
	for entry in [[tr("location_study.build_ui.text_3"),"all"],[tr("location_study.build_ui.text_4"),"brine"],[tr("location_study.build_ui.text_5"),"limestone"],[tr("location_study.build_ui.text_6"),"sulfur"],[tr("location_study.build_ui.text_7"),"fuel_carbon"]]: View.add_option(route_filter,entry[0],entry[1])
	route_filter.item_selected.connect(func(_index): map.set_flow_filter(str(View.value(route_filter))))
	tabs.add_child(route_filter)
	map = MapView.new()
	map.name = "LocationMap"
	map.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	map.size_flags_vertical = Control.SIZE_EXPAND_FILL
	map.custom_minimum_size = Vector2(380,320)
	center.add_child(map)
	map.candidate_selected.connect(select_candidate)
	legend = View.label("", "NoteLabel", true)
	center.add_child(legend)
	_build_details(body)
	_build_sensitivity(shell)
	_result_views = [map, legend, map_title, _details_rows, price_chart, branches]
	_sync_route()
	status = View.label("", "NoteLabel")
	status.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	shell.add_child(status)
	debounce = Timer.new()
	debounce.one_shot = true
	debounce.wait_time = 0.16
	debounce.timeout.connect(refresh)
	add_child(debounce)

func _build_controls(parent: Node) -> void:
	var panel := View.panel(parent, tr("location_study.build_controls.panel"), 224)
	panel.get_parent().custom_minimum_size.x = 224
	var scroll := View.scrollbox(panel)
	_show_scrollbar(scroll)
	var rows := View.column(scroll)
	route = View.option(rows, tr("location_study.build_controls.option"))
	route.name = "LocationRoute"
	for entry in [[tr("location_study.build_controls.text"),"both"],[tr("location_study.build_controls.text_2"),"leblanc"],[tr("location_study.build_controls.text_3"),"solvay"]]: View.add_option(route,entry[0],entry[1])
	# CH1c-2: the lead-chamber and saltworks are sited on the sandbox's own region.
	if SandboxWorkspace.active:
		View.add_option(route, tr("location_study.build_controls.lead_chamber"), "lead_chamber")
		View.add_option(route, tr("location_study.build_controls.saltworks"), "saltworks")
		View.add_option(route, tr("location_study.build_controls.iron_charcoal"), "iron_charcoal")
		View.add_option(route, tr("location_study.build_controls.iron_coke"), "iron_coke")
		View.add_option(route, tr("location_study.build_controls.glass"), "glass")
		View.add_option(route, tr("location_study.build_controls.lime"), "lime")
		View.add_option(route, tr("location_study.build_controls.soap"), "soap")
		View.add_option(route, tr("location_study.build_controls.caustic_soda"), "caustic_soda")
		View.add_option(route, tr("location_study.build_controls.superphosphate"), "superphosphate")
		View.add_option(route, tr("location_study.build_controls.ammonium_sulfate"), "ammonium_sulfate")
		View.add_option(route, tr("location_study.build_controls.ammonia_synthesis"), "ammonia_synthesis")
		View.add_option(route, tr("location_study.build_controls.ammonia_coal"), "ammonia_coal")
		View.add_option(route, tr("location_study.build_controls.ammonia_coke_oven"), "ammonia_coke_oven")
		View.add_option(route, tr("location_study.build_controls.nitric_retort"), "nitric_retort")
		View.add_option(route, tr("location_study.build_controls.nitric_oxidation"), "nitric_oxidation")
		View.add_option(route, tr("location_study.build_controls.petroleum_lamp_oil"), "petroleum_lamp_oil")
		View.add_option(route, tr("location_study.build_controls.petroleum_lamp_oil_cracking"), "petroleum_lamp_oil_cracking")
		View.add_option(route, tr("location_study.build_controls.petroleum_shale_oil"), "petroleum_shale_oil")
		View.add_option(route, tr("location_study.build_controls.dyestuff"), "dyestuff")
		View.add_option(route, tr("location_study.build_controls.rubber_goods"), "rubber_goods")
		# MET3S: 「鉛（反射炉）」「鉛（溶鉱炉）」.
		for code: String in LEAD_WORKS_ROUTE_KEYS: View.add_option(route, tr(LEAD_WORKS_ROUTE_KEYS[code]), code)
		# MET2S-2: 「セメント銅（湿式）」「精製した銅（電解精錬）」「粗銅（乾式）」.
		for code: String in COPPER_WORKS_ROUTE_KEYS: View.add_option(route, tr(COPPER_WORKS_ROUTE_KEYS[code]), code)
		for code: String in RESIN_ROUTE_KEYS: View.add_option(route, tr(RESIN_ROUTE_KEYS[code]), code)
		for code: String in FERM_ROUTE_KEYS: View.add_option(route, tr(FERM_ROUTE_KEYS[code]), code)
		for code: String in CELLULOSE_ROUTE_KEYS: View.add_option(route, tr(CELLULOSE_ROUTE_KEYS[code]), code)
		View.add_option(route, tr("location_study.build_controls.silicon_metal"), "silicon_metal")
		for code: String in NUC_ROUTE_KEYS: View.add_option(route, tr(NUC_ROUTE_KEYS[code]), code)
		View.add_option(route, tr("works.item.aluminium"), "aluminium")
	_build_lead_controls(rows)
	_build_saltworks_controls(rows)
	_build_iron_controls(rows)
	kiln_controls = View.column(rows)
	kiln_controls.name = "LocationKilnControls"
	kiln_label = View.label("", "MonoLabel", true)
	kiln_label.name = "LocationKilnFurnace"
	kiln_controls.add_child(kiln_label)
	kiln_controls.visible = false
	elec_controls = View.column(rows)
	elec_controls.name = "LocationElecControls"
	elec_power = View.option(elec_controls, tr("location_study.build_controls.power"))
	elec_power.name = "LocationElecPower"
	View.add_option(elec_power, tr("location_study.build_controls.power_steam"), "steam")
	View.add_option(elec_power, tr("location_study.build_controls.power_water"), "water")
	elec_power.item_selected.connect(func(_index: int): schedule_refresh())
	elec_controls.visible = false
	soda_controls = View.column(rows)
	soda_controls.name = "LocationSodaControls"
	rows = soda_controls
	notebook_source = View.option(rows,tr("location_study.build_controls.option_2"))
	notebook_source.name = "LocationNotebookSource"
	var recovery_session: RefCounted = NotebookWorkspace.ensure_recovery()
	var choices: Dictionary = recovery_session.operating_choices(NotebookWorkspace.notebook)
	for entry: Dictionary in choices.get("choices", []):
		View.add_option(notebook_source, str(entry.label), entry.conditions)
	# R3c: the mother-liquor pilots run (「パイロットの記録（母液）：第 {} 日」),
	# with their pre-heater stages.
	for entry: Dictionary in NotebookWorkspace.ensure_preheater().operating_choices().get("choices", []):
		View.add_option(notebook_source, str(entry.label), entry.conditions)
	recovery_value = View.label("", "MonoLabel", true)
	rows.add_child(recovery_value)
	rows.add_child(View.label(tr("location_study.build_controls.label"), "SectionTitle"))
	stripper_design = ContactorPicker.new()
	stripper_design.name = "ConstructionStripperDesign"
	rows.add_child(stripper_design)
	stripper_design.changed.connect(schedule_refresh)
	_build_preheater_controls(rows)
	rows.add_child(View.label(tr("location_study.build_controls.label_2"), "SectionTitle"))
	absorber_design = ContactorPicker.new()
	absorber_design.name = "ConstructionAbsorberDesign"
	rows.add_child(absorber_design)
	absorber_design.changed.connect(schedule_refresh)
	stripper_design.load_design(choices.choices[0].conditions.get("contactor"))
	absorber_design.load_design(choices.choices[0].conditions.absorber.get("contactor"))
	notebook_source.item_selected.connect(func(_index):
		var adopted: Dictionary = View.value(notebook_source)
		stripper_design.load_design(adopted.get("contactor"))
		absorber_design.load_design(adopted.absorber.get("contactor"))
		# R3c: a chosen record also sets its pre-heater stages (none: 0).
		preheater_stages.set_value_no_signal(int(adopted.get("preheater_stages", 0)))
		_render_preheater_stages()
		schedule_refresh())
	acid = View.option(rows,tr("location_study.build_controls.option_3"))
	for entry in [[tr("location_study.build_controls.text_4"),"auto"],[tr("location_study.build_controls.text_5"),"purchased"],[tr("location_study.build_controls.text_6"),"onsite"]]: View.add_option(acid,entry[0],entry[1])
	disposal = View.option(rows,tr("location_study.build_controls.option_4"))
	for entry in [[tr("location_study.build_controls.text_7"),"onsite"],[tr("location_study.build_controls.text_8"),"city"]]: View.add_option(disposal,entry[0],entry[1])
	rows.add_child(View.label(tr("location_study.build_controls.label_3"), "SectionTitle"))
	knowledge = CheckBox.new()
	knowledge.name = "LocationKnownLimestone"
	knowledge.text = tr("location_study.build_controls.knowledge_text")
	knowledge.button_pressed = true
	rows.add_child(knowledge)
	rows.add_child(View.label(tr("location_study.build_controls.label_4"), "NoteLabel", true))
	for control: OptionButton in [acid,disposal]: control.item_selected.connect(func(_index): schedule_refresh())
	route.item_selected.connect(func(_index):
		_sync_route()
		schedule_refresh())
	knowledge.toggled.connect(func(_pressed): schedule_refresh())
	_sync_route()

## R3b: 「予熱部」, its description, 「予熱部の段数 {段数}」 (「予熱部なし」 at 0)
## and 「あなたの記録からの推定：製品 1 t あたりの石灰石 …」.
func _build_preheater_controls(parent: Node) -> void:
	parent.add_child(View.label(tr("recovery_panel.preheater.heading"), "SectionTitle"))
	parent.add_child(View.label(tr("recovery_panel.preheater.description"), "NoteLabel", true))
	var line := View.row(parent)
	preheater_label = View.label("", "MutedLabel")
	preheater_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(preheater_label)
	preheater_stages = SpinBox.new()
	preheater_stages.name = "LocationPreheaterStages"
	preheater_stages.min_value = 0
	preheater_stages.max_value = 16
	preheater_stages.step = 1
	preheater_stages.value = 0
	preheater_stages.custom_minimum_size = Vector2(96, 32)
	line.add_child(preheater_stages)
	preheater_prediction = View.label("", "MonoLabel", true)
	preheater_prediction.name = "LocationPreheaterPrediction"
	parent.add_child(preheater_prediction)
	preheater_stages.value_changed.connect(func(_value):
		_render_preheater_stages()
		schedule_refresh())
	_render_preheater_stages()

func _render_preheater_stages() -> void:
	preheater_label.text = preheater_line()

## 「予熱部の段数 {段数}」, or 「予熱部なし」 without one.
func preheater_line() -> String:
	return RecoveryPanel.stages_line(int(preheater_stages.value))

func _refresh_preheater_prediction() -> void:
	if preheater_prediction == null or NotebookWorkspace.notebook == null: return
	_sync_source()
	# R3c: the works' estimate (its own days, otherwise the pilots'): the
	# limestone the ammonia process's costs use.
	var view: Dictionary = NotebookWorkspace.ensure_preheater().works_prediction_view(NotebookWorkspace.notebook, JSON.stringify(_with_design(View.value(notebook_source))))
	preheater_prediction.text = RecoveryPanel.limestone_prediction_text(view)

## CH1c-2: 「製品：硫酸（{値}%）」, 「硫黄源」「鉛室の運転条件」「脱硝塔」
## 「窒素酸化物の回収塔」 and the estimate from the player's records.
func _build_lead_controls(parent: Node) -> void:
	lead_controls = View.column(parent)
	lead_controls.name = "LocationLeadChamberControls"
	lead_product = View.label("", "MonoLabel", true)
	lead_product.name = "LocationLeadProduct"
	lead_controls.add_child(lead_product)
	lead_source = View.option(lead_controls, tr("sulfuric_panel.source"))
	lead_source.name = "LocationLeadSource"
	for entry in [[tr("sulfuric_panel.source_sulfur"), "Sulfur"], [tr("sulfuric_panel.source_pyrite"), "Pyrite"]]: View.add_option(lead_source, entry[0], entry[1])
	lead_choice = View.option(lead_controls, tr("location_study.lead_chamber.conditions"))
	lead_choice.name = "LocationLeadConditions"
	lead_prediction = View.label("", "MonoLabel", true)
	lead_prediction.name = "LocationLeadPrediction"
	lead_controls.add_child(lead_prediction)
	lead_glover = View.option(lead_controls, tr("sulfuric_panel.glover"))
	lead_glover.name = "LocationLeadGlover"
	for entry in [[tr("sulfuric_panel.tower_unused"), false], [tr("location_study.lead_chamber.glover_used"), true]]: View.add_option(lead_glover, entry[0], entry[1])
	lead_controls.add_child(View.label(tr("sulfuric_panel.absorber"), "NoteLabel"))
	lead_absorber = ContactorPicker.new()
	lead_absorber.name = "LocationLeadAbsorber"
	lead_absorber.none_label = tr("sulfuric_panel.tower_unused")
	lead_absorber.use_format = tr("location_study.lead_chamber.tower_used")
	lead_controls.add_child(lead_absorber)
	var line := View.row(lead_controls)
	lead_stages_label = View.label("", "MutedLabel")
	lead_stages_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(lead_stages_label)
	lead_stages = SpinBox.new()
	lead_stages.name = "LocationLeadStages"
	lead_stages.min_value = 1
	lead_stages.max_value = 128
	lead_stages.step = 1
	lead_stages.value = 8
	lead_stages.custom_minimum_size = Vector2(96, 32)
	line.add_child(lead_stages)
	lead_stages.value_changed.connect(func(_value):
		_render_lead_stages()
		schedule_refresh())
	for control: OptionButton in [lead_source, lead_glover]: control.item_selected.connect(func(_index): schedule_refresh())
	lead_absorber.changed.connect(func():
		_render_lead_stages()
		schedule_refresh())
	lead_choice.item_selected.connect(func(_index):
		_load_lead_choice()
		schedule_refresh())
	reload_lead_choices()

## The operating conditions offered for the lead chamber (R1's rule: the
## default, each verified claim's pilot conditions, each recorded pilot day).
func reload_lead_choices() -> void:
	# Only the sandbox has the research notebook the choices come from.
	if not SandboxWorkspace.active or NotebookWorkspace.notebook == null: return
	var chosen: Variant = View.value(lead_choice) if lead_choice.selected >= 0 else null
	var chosen_label := lead_choice.get_item_text(lead_choice.selected) if lead_choice.selected >= 0 else ""
	lead_choice.clear()
	var choices: Dictionary = NotebookWorkspace.ensure_sulfuric().operating_choices(NotebookWorkspace.notebook)
	for entry: Dictionary in choices.get("choices", []):
		View.add_option(lead_choice, str(entry.label), entry.conditions)
	# Keep the chosen item (by its words and conditions: a pilot day may
	# have run the default conditions).
	for index in range(lead_choice.item_count):
		if lead_choice.get_item_text(index) == chosen_label and lead_choice.get_item_metadata(index) == chosen:
			lead_choice.select(index)
	if lead_choice.selected < 0 and chosen != null: View.choose(lead_choice, chosen)
	if lead_choice.selected < 0 and lead_choice.item_count > 0: lead_choice.select(0)
	if lead_choice.selected != _choice_selection: _load_lead_choice()

func _load_lead_choice() -> void:
	_choice_selection = lead_choice.selected
	var adopted: Dictionary = View.value(lead_choice) if lead_choice.selected >= 0 else {}
	View.choose(lead_source, str(adopted.get("source", "Sulfur")))
	View.choose(lead_glover, bool(adopted.get("glover", false)))
	var tower: Variant = adopted.get("absorber")
	lead_absorber.load_design(tower.contactor if tower is Dictionary else null)
	if tower is Dictionary: lead_stages.set_value_no_signal(maxf(1, float(tower.get("stages", 8))))
	_render_lead_stages()

func _render_lead_stages() -> void:
	var trays: bool = lead_absorber.design() is String
	lead_stages.get_parent().visible = trays
	lead_stages_label.text = tr("recovery_panel.ready.stages").replace("{段数}", str(int(lead_stages.value)))

## The lead chamber's pilot-basis conditions: the chosen record's, with the
## sulfur source and the towers chosen here.
func lead_conditions() -> Dictionary:
	var adopted: Dictionary = (View.value(lead_choice) if lead_choice.selected >= 0 else {}).duplicate(true)
	adopted["source"] = str(View.value(lead_source))
	adopted["glover"] = bool(View.value(lead_glover))
	var tower: Variant = lead_absorber.design()
	adopted["absorber"] = null if tower == null else {"contactor": tower, "stages": int(lead_stages.value) if tower is String else 0}
	return adopted

func lead_mode() -> bool:
	return route != null and View.value(route) == "lead_chamber"

func saltworks_mode() -> bool:
	return route != null and View.value(route) == "saltworks"

## MET1d-3: 「製鉄（木炭）」 or 「製鉄（コークス）」.
func iron_mode() -> bool:
	return route != null and str(View.value(route)).begins_with("iron_")

## CER1d: 「ガラス」 or 「石灰」.
func kiln_mode() -> bool:
	return route != null and str(View.value(route)) in ["glass", "lime"]

## FAT1d: 「石けん」.
func soap_mode() -> bool:
	return route != null and str(View.value(route)) == "soap"

## ACID2d-2: 「過リン酸石灰」 or 「硫安」.
func fertilizer_mode() -> bool:
	return route != null and str(View.value(route)) in ["superphosphate", "ammonium_sulfate"]

## ELEC2d: 「苛性ソーダ（食塩の電気分解）」.
func caustic_mode() -> bool:
	return route != null and str(View.value(route)) == "caustic_soda"

## HP1d: 「アンモニア（合成）」; HP1f-1.1: 「アンモニア（石炭）」.
func ammonia_mode() -> bool:
	return route != null and str(View.value(route)) in ["ammonia_synthesis", "ammonia_coal", "ammonia_coke_oven"]

## HP1e-2: 「硝酸（硝石のレトルト）」「硝酸（アンモニアの酸化）」.
func nitric_mode() -> bool:
	return route != null and str(View.value(route)) in ["nitric_retort", "nitric_oxidation"]

## PET1d: 「灯りの油（製油所）」「乾留の粗油（頁岩）」.
func petroleum_mode() -> bool:
	return route != null and str(View.value(route)).begins_with("petroleum_")

## ORG1f-2: 「染料（合成アリザリン）」, per kg of alizarin.
func dyestuff_mode() -> bool:
	return route != null and str(View.value(route)) == "dyestuff"

## MET3S: 「鉛（反射炉）」「鉛（溶鉱炉）」.
## MET3S-2: 「銀地金」 stands with the lead works' comparisons (route `silver_bullion`, built as
## a `silver_refinery`).
const SILVER_ROUTE := "silver_bullion"
## The silver assay the last silver comparison used (the bench's 「銀の割合」 record, or none).
var silver_assay := {}
const LEAD_BUTTON_KEYS := {"lead_reverberatory_works": "location_study.build_details.lead_button_reverberatory", "lead_blast_furnace_works": "location_study.build_details.lead_button_blast", "silver_bullion": "location_study.build_details.silver_button"}
const LEAD_WORKS_ROUTE_KEYS := {"lead_reverberatory_works": "location_study.build_controls.lead_reverberatory", "lead_blast_furnace_works": "location_study.build_controls.lead_blast_furnace", "silver_bullion": "location_study.build_controls.silver_bullion"}
## MET3S: the keys the planet's comparison hands over (the notes and the
## reasons), as the catalog holds them.
const LEAD_NOTE_KEYS := ["location_study.lead_reverberatory.note", "location_study.lead_blast_furnace.note", "location_study.lead_blast_furnace.cinder_price_note", "location_study.lead_blast_furnace.cinder_supply_short", "location_study.silver_bullion.note"]
## The silver comparison's stage carries the assay record it used (shown under the cost).
func _with_assay(stage: Dictionary, code: String) -> Dictionary:
	if code == SILVER_ROUTE and bool(silver_assay.get("found", false)): stage["silver_assay"] = silver_assay
	return stage


## MET3S-2.1: the player's latest 灰吹き of their own lead furnace's bullion (the bench's
## 「銀の割合」 reading), else the test's stand-in; `found` false when there is none.
func silver_assay_record() -> Dictionary:
	if RegionWorkspace.silver_assay_g_per_t >= 0.0:
		return {"found": true, "silver_g_per_t": RegionWorkspace.silver_assay_g_per_t, "percent": RegionWorkspace.silver_assay_g_per_t / 10000.0}
	var found: Dictionary = NotebookWorkspace.ensure_metallurgy().silver_assay()
	return found if found.get("found", false) else {"found": false}


func lead_works_mode() -> bool:
	return route != null and LEAD_WORKS_ROUTE_KEYS.has(str(View.value(route)))

## MET2S-2: 「セメント銅（湿式）」「精製した銅（電解精錬）」「粗銅（乾式）」.
const COPPER_WORKS_ROUTE_KEYS := {"wet_copper_works": "location_study.build_controls.copper_wet", "electrolytic_refinery": "location_study.build_controls.copper_electrolytic", "copper_smelter_works": "location_study.build_controls.copper_dry"}
const COPPER_BUTTON_KEYS := {"wet_copper_works": "location_study.build_details.copper_button_wet", "electrolytic_refinery": "location_study.build_details.copper_button_electrolytic", "copper_smelter_works": "location_study.build_details.copper_button_dry"}
const COPPER_NOTICE_KEYS := {"wet_copper_works": "location_study.build_ui.notice_copper_wet", "electrolytic_refinery": "location_study.build_ui.notice_copper_electrolytic", "copper_smelter_works": "location_study.build_ui.notice_copper_dry"}
const COPPER_PER_T_KEYS := {"wet_copper_works": "location_study.copper.per_t_wet", "electrolytic_refinery": "location_study.copper.per_t_electrolytic", "copper_smelter_works": "location_study.copper.per_t_dry"}
## The keys the planet's comparison hands over (the notes and the reasons), as the catalog holds them.
const COPPER_NOTE_KEYS := ["location_study.wet_copper.note", "location_study.copper_refinery.note", "location_study.dry_copper.note", "location_study.dry_copper.cinder_supply_short"]
const COPPER_REASON_KEYS := {"location_study.dry_copper.flux_out_of_reach": "location_study.copper.unestimated_slag", "location_study.dry_copper.out_of_range": "location_study.copper.unestimated_slag", "location_study.dry_copper.flux_not_analysed": "location_study.copper.unestimated_analysis", "location_study.dry_copper.no_ore": "location_study.copper.unestimated_analysis", "location_study.dry_copper.no_coal": "location_study.copper.unestimated_analysis", "location_study.dry_copper.no_flux": "location_study.copper.unestimated_analysis", "location_study.copper_refinery.wheel_too_weak": "location_study.copper.unestimated_wheel", "location_study.copper_refinery.no_wheel_site": "location_study.copper.unestimated_no_wheel_site", "location_study.copper_refinery.no_road": "location_study.copper.unestimated_no_road", "location_study.copper.no_road": "location_study.copper.unestimated_no_road"}
func copper_works_mode() -> bool:
	return route != null and COPPER_WORKS_ROUTE_KEYS.has(str(View.value(route)))

## POLY1e: 「ゴム製品（ゴム工場）」.
func rubber_mode() -> bool:
	return route != null and str(View.value(route)) == "rubber_goods"

## POLY1c-3: 「メタノール（木材乾留所）」「フェノール（合成）」「カゼイン樹脂の製品」.
func resin_mode() -> bool:
	return route != null and str(View.value(route)).begins_with("resin_")

## FERM1-3: 「エタノール（蒸留所）」「酢酸（発酵）」.
func ferm_mode() -> bool:
	return route != null and str(View.value(route)).begins_with("ferm_")

## POLY1d-3: 「レーヨン（ビスコース・亜硫酸法）」「レーヨン（ビスコース・ソーダ法）」
## 「レーヨン（銅アンモニア）」「レーヨン（銅アンモニア・回収の槽）」.
func cellulose_mode() -> bool:
	return route != null and str(View.value(route)).begins_with("cellulose_")

## The works comparisons computed off the main thread (iron, glass, lime, soap, fertilizer, caustic soda, ammonia, nitric acid, petroleum, dye, rubber).
func works_mode() -> bool:
	return iron_mode() or kiln_mode() or soap_mode() or fertilizer_mode() or caustic_mode() or ammonia_mode() or nitric_mode() or petroleum_mode() or dyestuff_mode() or rubber_mode() or lead_works_mode() or copper_works_mode() or resin_mode() or ferm_mode() or cellulose_mode() or silicon_mode() or nuc_mode() or aluminium_mode()

## CER1d: 「窯：るつぼ窯」 before research, 「窯：蓄熱式」 after (glass only).
func _sync_kiln_label() -> void:
	if kiln_label == null: return
	kiln_label.text = tr("location_study.glass.kiln_regenerative") if stage_key == "after" else tr("location_study.glass.kiln_crucible")

func _build_iron_controls(parent: Node) -> void:
	iron_controls = View.column(parent)
	iron_controls.name = "LocationIronControls"
	iron_blast = WorksPanel.value_row(iron_controls, "works.furnace.blast", "LocationIronBlast", "%d", 100.0, 800.0, 1.0)
	iron_blast.rounded = true
	iron_blast.value = iron_hot_c
	iron_limestone = WorksPanel.value_row(iron_controls, "works.furnace.limestone", "LocationIronLimestone", "%s", 0.0, 2.0, 0.05)
	iron_limestone.value = WorksPanel.LIMESTONE_DEFAULT
	iron_blast.value_changed.connect(func(value: float):
		if stage_key == "after" and not _syncing_blast:
			iron_hot_c = value
			schedule_refresh())
	iron_limestone.value_changed.connect(func(_value): schedule_refresh())
	iron_controls.visible = false

## 「送風の温度」: 研究前 the outside air (not editable), 研究後 the hot blast.
func _sync_iron_blast() -> void:
	if iron_blast == null: return
	var hot := stage_key != "before"
	iron_blast.editable = hot
	# Moving the range may move the value: the hot blast is kept as chosen.
	_syncing_blast = true
	if hot:
		iron_blast.min_value = float(iron_limits.get("min_blast_c", 100))
		iron_blast.max_value = float(iron_limits.get("max_blast_c", 800))
		iron_blast.set_value_no_signal(iron_hot_c)
	else:
		iron_blast.min_value = -50.0
		iron_blast.set_value_no_signal(roundf(iron_ambient_c))
	_syncing_blast = false

func iron_conditions() -> Dictionary:
	return {"fuel": "charcoal" if View.value(route) == "iron_charcoal" else "coke", "limestone_t_per_t": iron_limestone.value, "blast_c": roundi(iron_hot_c)}

static func _build_saltworks_condition_panel(parent: Node, prefix: String, initial: Dictionary, on_change: Callable) -> Dictionary:
	var box := View.column(parent)
	box.name = prefix + "Section"
	box.add_child(View.label(TranslationServer.translate("location_study.saltworks.heading"), "SectionTitle"))
	var desc := View.label(TranslationServer.translate("location_study.saltworks.description"), "MutedLabel", true)
	desc.name = prefix + "Description"
	box.add_child(desc)
	var labels := {}
	var spins := {}
	var traditional := View.button(box, TranslationServer.translate("location_study.saltworks.traditional_button"), func(): pass)
	traditional.name = prefix + "Traditional"
	for spec: Dictionary in SALTWORKS_FIELDS:
		var lbl := View.label("", "NoteLabel", true)
		lbl.name = "%s%sLabel" % [prefix, str(spec.suffix)]
		box.add_child(lbl)
		labels[str(spec.key)] = lbl
		var spin := SpinBox.new()
		spin.name = "%s%s" % [prefix, str(spec.suffix)]
		spin.min_value = float(spec.min)
		spin.max_value = float(spec.max)
		spin.step = float(spec.step)
		spin.rounded = int(spec.decimals) == 0
		spin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		box.add_child(spin)
		spins[str(spec.key)] = spin
	var sync_labels := func() -> void:
		for spec: Dictionary in SALTWORKS_FIELDS:
			var k := str(spec.key)
			var spin: SpinBox = spins[k]
			var formatted := ("%.2f" % spin.value) if int(spec.decimals) > 0 else str(roundi(spin.value))
			labels[k].text = str(TranslationServer.translate(str(spec.label))).replace("{値}", formatted)
	var apply_fn := func(cfg: Dictionary) -> void:
		for spec: Dictionary in SALTWORKS_FIELDS:
			var k := str(spec.key)
			var val := float(cfg.get(k, SALTWORKS_TRADITIONAL[k])) * float(spec.scale)
			(spins[k] as SpinBox).set_value_no_signal(clampf(val, float(spec.min), float(spec.max)))
		sync_labels.call()
	var read_fn := func() -> Dictionary:
		var out := {}
		for spec: Dictionary in SALTWORKS_FIELDS:
			var k := str(spec.key)
			out[k] = (spins[k] as SpinBox).value / float(spec.scale)
		return out
	apply_fn.call(initial)
	traditional.pressed.connect(func():
		apply_fn.call(SALTWORKS_TRADITIONAL)
		on_change.call())
	for spec: Dictionary in SALTWORKS_FIELDS:
		(spins[str(spec.key)] as SpinBox).value_changed.connect(func(_val):
			sync_labels.call()
			on_change.call())
	return {"box": box, "spins": spins, "labels": labels, "traditional": traditional, "apply": apply_fn, "read": read_fn}

func _build_saltworks_controls(parent: Node) -> void:
	saltworks_panel = _build_saltworks_condition_panel(parent, "LocationSaltworks", SALTWORKS_TRADITIONAL, schedule_refresh)
	saltworks_controls = saltworks_panel.box
	saltworks_controls.name = "LocationSaltworksControls"
	saltworks_controls.visible = false

func saltworks_conditions() -> Dictionary:
	if saltworks_panel.is_empty(): return SALTWORKS_TRADITIONAL.duplicate()
	return saltworks_panel.read.call()

## Show the saltworks', lead chamber's or the soda routes' controls (and views).
func _sync_route() -> void:
	var lead := lead_mode()
	var sw := saltworks_mode()
	var iron := iron_mode()
	var kiln := kiln_mode()
	var soap := soap_mode()
	var fert := fertilizer_mode()
	var caustic := caustic_mode()
	var ammonia := ammonia_mode()
	var nitric := nitric_mode()
	var oil := petroleum_mode()
	var dye := dyestuff_mode()
	var rubber := rubber_mode()
	var lead_works := lead_works_mode()
	var copper_works := copper_works_mode()
	var resin := resin_mode()
	var ferm := ferm_mode()
	var cellulose := cellulose_mode()
	var nuc := nuc_mode()
	var aluminium := aluminium_mode()
	var silicon := silicon_mode()
	var special := nuc or aluminium or lead or sw or iron or kiln or soap or fert or caustic or ammonia or nitric or oil or dye or rubber or lead_works or copper_works or resin or ferm or cellulose or silicon
	if lead_controls != null: lead_controls.visible = lead
	if saltworks_controls != null: saltworks_controls.visible = sw
	if iron_controls != null: iron_controls.visible = iron
	if kiln_controls != null: kiln_controls.visible = kiln and str(View.value(route)) == "glass"
	if soda_controls != null: soda_controls.visible = not special
	# HP1d: the ammonia comparison takes the same power choice.
	if elec_controls != null: elec_controls.visible = caustic or ammonia or silicon or aluminium or (copper_works and str(View.value(route)) == "electrolytic_refinery")
	if build_button != null: build_button.visible = not (nuc or aluminium or iron or kiln or soap or fert or caustic or ammonia or nitric or oil or dye or rubber or lead_works or copper_works or resin or ferm or cellulose or silicon)
	if silicon_build_button != null: silicon_build_button.visible = silicon
	if aluminium_build_button != null: aluminium_build_button.visible = aluminium
	if dyestuff_build_button != null: dyestuff_build_button.visible = dye
	if rubber_build_button != null: rubber_build_button.visible = rubber
	if lead_build_button != null:
		lead_build_button.visible = lead_works
		if lead_works: lead_build_button.text = tr(LEAD_BUTTON_KEYS[str(View.value(route))])
	if copper_build_button != null:
		copper_build_button.visible = copper_works
		if copper_works: copper_build_button.text = tr(COPPER_BUTTON_KEYS[str(View.value(route))])
	if resin_build_button != null:
		resin_build_button.visible = resin
		if resin: resin_build_button.text = tr(RESIN_BUTTON_KEYS[str(View.value(route))])
	if ferm_build_button != null:
		ferm_build_button.visible = ferm
		if ferm: ferm_build_button.text = tr(FERM_BUTTON_KEYS[str(View.value(route))])
	if cellulose_build_button != null:
		cellulose_build_button.visible = cellulose
		if cellulose: cellulose_build_button.text = tr(CELLULOSE_BUTTON_KEYS[str(View.value(route))])
	if nitric_build_button != null: nitric_build_button.visible = nitric
	if petroleum_build_button != null:
		petroleum_build_button.visible = oil
		if oil: petroleum_build_button.text = tr("location_study.build_details.refinery_button") if lamp_oil_route(View.value(route)) else tr("location_study.build_details.retort_button")
	if caustic_build_button != null: caustic_build_button.visible = caustic
	if ammonia_build_button != null: ammonia_build_button.visible = ammonia
	if iron_build_button != null: iron_build_button.visible = iron
	if kiln_build_button != null:
		kiln_build_button.visible = kiln
		kiln_build_button.text = tr("location_study.build_details.glass_button") if str(View.value(route)) == "glass" else tr("location_study.build_details.lime_button")
	if soap_build_button != null: soap_build_button.visible = soap
	if fertilizer_build_button != null:
		fertilizer_build_button.visible = fert
		fertilizer_build_button.text = tr("location_study.build_details.superphosphate_button") if str(View.value(route)) == "superphosphate" else tr("location_study.build_details.ammonium_sulfate_button")
	if stage_row != null:
		for key in stage_buttons: stage_buttons[key].visible = not (lead or sw)
	if route_filter != null: route_filter.visible = not special
	# P4c: the route filter is hidden for the lead chamber and saltworks; all their lines show.
	if special and map != null: map.set_flow_filter("all")
	elif not special and map != null and route_filter != null: map.set_flow_filter(str(View.value(route_filter)))
	if notice != null:
		notice.text = tr("location_study.build_ui.notice_iron") if iron else (tr("location_study.build_ui.notice_saltworks") if sw else (tr("location_study.build_ui.notice_acid") if lead else tr("location_study.build_ui.notice")))
		if kiln: notice.text = tr("location_study.build_ui.notice_glass") if str(View.value(route)) == "glass" else tr("location_study.build_ui.notice_lime")
		if soap: notice.text = tr("location_study.build_ui.notice_soap")
		if caustic: notice.text = tr("location_study.build_ui.notice_caustic")
		if ammonia: notice.text = tr("location_study.build_ui.notice_ammonia_synthesis")
		# TXT2: every comparison has the band; the nitric acid's and the dye's
		# end with the unit note their costs carry.
		if nitric: notice.text = tr("location_study.build_ui.notice_nitric")
		if dye: notice.text = tr("location_study.build_ui.notice_dyestuff")
		if oil: notice.text = tr("location_study.build_ui.notice_lamp_oil") if lamp_oil_route(View.value(route)) else tr("location_study.build_ui.notice_shale_oil")
		if rubber: notice.text = tr("location_study.build_ui.notice_rubber")
		if lead_works: notice.text = tr("location_study.build_ui.notice_silver") if str(View.value(route)) == SILVER_ROUTE else tr("location_study.build_ui.notice_lead_works")
		if copper_works: notice.text = tr(COPPER_NOTICE_KEYS[str(View.value(route))])
		if resin: notice.text = tr(RESIN_NOTICE_KEYS[str(View.value(route))])
		if ferm: notice.text = tr(FERM_NOTICE_KEYS[str(View.value(route))])
		if cellulose: notice.text = tr(CELLULOSE_NOTICE_KEY)
		if silicon: notice.text = tr("location_study.build_ui.notice_silicon")
		if nuc: notice.text = tr("location_study.build_ui.notice_nuc")
		if aluminium: notice.text = tr("location_study.build_ui.notice_aluminium")
		if fert: notice.text = tr("location_study.build_ui.notice_superphosphate") if str(View.value(route)) == "superphosphate" else tr("location_study.build_ui.notice_ammonium_sulfate")
	if comparison != null: comparison.visible = not (lead or sw)
	if lead: stage_key = "lead"
	elif sw: stage_key = "saltworks"
	elif stage_key in ["lead", "saltworks"]: stage_key = "after"
	_sync_iron_blast()
	_sync_kiln_label()

## 「あなたの記録からの推定：硫酸になる割合 …」 or why there is none.
static func lead_prediction_text(prediction: Dictionary) -> String:
	match str(prediction.get("status", "")):
		"estimate":
			return str(TranslationServer.translate("sulfuric_panel.prediction_estimate")) % ["%.1f" % (float(prediction.conversion) * 100.0), Uncertainty.number(float(prediction.standard_uncertainty) * 100.0), "%.2f" % float(prediction.nitre_per_100_sulfur)]
		"unsupported":
			return str(TranslationServer.translate("RUST_RECOVERY_PREDICTION_UNSUPPORTED"))
	return str(TranslationServer.translate("sulfuric_panel.prediction_unmeasured"))

## 「製品：硫酸（{値}%）」 at the recorded conversion; 「？」 without one.
static func lead_product_text(fraction: Variant) -> String:
	return str(TranslationServer.translate("location_study.lead_chamber.product")) % ("%.1f" % (float(fraction) * 100.0) if fraction != null else "？")

## The comparison of the economy session as a stage of this screen (the
## sites come cheapest first when costed).
static func _economics_stage(compared: Dictionary, route_code: String) -> Dictionary:
	var candidates := []
	var best: Variant = null
	for site: Dictionary in compared.get("sites", []):
		var item := {"id": int(site.candidate_id), "x_m": float(site.x_m), "z_m": float(site.z_m), "route": route_code}
		if site.get("unestimated", true):
			item["unestimated"] = true
		else:
			item["total_cost_per_t"] = float(site.total_cost_per_t)
			item["cost_groups"] = site.get("cost_groups", {})
			if site.has("pond_area_m2"): item["pond_area_m2"] = float(site.pond_area_m2)
			var flows := []
			for transport: Dictionary in site.get("transport", []):
				flows.append({"material": str(transport.material), "material_code": str(transport.get("material_code", "")), "kg_per_t": float(transport.get("kg_per_t", 0.0)), "distance_km": float(transport.distance_km), "cost_per_t": float(transport.cost_per_t), "direction": str(transport.get("direction", "incoming")), "points": transport.get("points", [])})
			item["flows"] = flows
			if best == null: best = item.id
		candidates.append(item)
	return {"candidates": candidates, "best_id": best, "best": null}

static func lead_stage(compared: Dictionary) -> Dictionary:
	var stage := _economics_stage(compared, "lead_chamber")
	stage["prediction"] = compared.get("prediction", {})
	stage["product_acid_mass_fraction"] = compared.get("product_acid_mass_fraction")
	stage["above_operating_limit"] = compared.get("above_operating_limit") == true
	stage["lead"] = true
	return stage

static func saltworks_stage(compared: Dictionary) -> Dictionary:
	var stage := _economics_stage(compared, "saltworks")
	var unestimated := bool(compared.get("unestimated", false))
	stage["saltworks"] = true
	stage["unestimated"] = unestimated
	stage["brine_analysis_day"] = compared.get("brine_analysis_day")
	if unestimated: stage["missing_estimates"] = ["brine"]
	return stage

func _build_details(parent: Node) -> void:
	var panel := View.panel(parent,tr("location_study.build_details.panel"),320)
	panel.get_parent().custom_minimum_size.x = 320
	var scroll := View.scrollbox(panel)
	_show_scrollbar(scroll)
	var rows := View.column(scroll)
	_details_rows = rows
	selected_title = View.label("", "", true)
	rows.add_child(selected_title)
	build_button = View.button(rows, tr("location_study.build_details.button"), request_construction)
	iron_build_button = View.button(rows, tr("location_study.build_details.iron_button"), request_iron_build)
	iron_build_button.name = "LocationIronBuild"
	iron_build_button.visible = false
	kiln_build_button = View.button(rows, tr("location_study.build_details.glass_button"), request_kiln_build)
	kiln_build_button.name = "LocationKilnBuild"
	kiln_build_button.visible = false
	soap_build_button = View.button(rows, tr("location_study.build_details.soap_button"), request_soap_build)
	soap_build_button.name = "LocationSoapBuild"
	soap_build_button.visible = false
	silicon_build_button = View.button(rows, tr("location_study.build_details.silicon_button"), request_silicon_build)
	silicon_build_button.name = "LocationSiliconBuild"
	silicon_build_button.visible = false
	caustic_build_button = View.button(rows, tr("location_study.build_details.caustic_button"), request_caustic_build)
	caustic_build_button.name = "LocationCausticBuild"
	caustic_build_button.visible = false
	ammonia_build_button = View.button(rows, tr("location_study.build_details.ammonia_synthesis_button"), request_ammonia_build)
	ammonia_build_button.name = "LocationAmmoniaBuild"
	ammonia_build_button.visible = false
	nitric_build_button = View.button(rows, tr("location_study.build_details.nitric_button"), request_nitric_build)
	nitric_build_button.name = "LocationNitricBuild"
	nitric_build_button.visible = false
	petroleum_build_button = View.button(rows, tr("location_study.build_details.refinery_button"), request_petroleum_build)
	petroleum_build_button.name = "LocationPetroleumBuild"
	petroleum_build_button.visible = false
	dyestuff_build_button = View.button(rows, tr("location_study.dyestuff.build"), request_dyestuff_build)
	dyestuff_build_button.name = "LocationDyestuffBuild"
	dyestuff_build_button.visible = false
	rubber_build_button = View.button(rows, tr("location_study.build_details.rubber_button"), request_rubber_build)
	rubber_build_button.name = "LocationRubberBuild"
	rubber_build_button.visible = false
	lead_build_button = View.button(rows, tr("location_study.build_details.lead_button_reverberatory"), request_lead_build)
	lead_build_button.name = "LocationLeadBuild"
	lead_build_button.visible = false
	copper_build_button = View.button(rows, tr("location_study.build_details.copper_button_wet"), request_copper_build)
	copper_build_button.name = "LocationCopperBuild"
	copper_build_button.visible = false
	resin_build_button = View.button(rows, tr("location_study.build_details.resin_button_methanol"), request_resin_build)
	resin_build_button.name = "LocationResinBuild"
	resin_build_button.visible = false
	ferm_build_button = View.button(rows, tr("location_study.build_details.ferm_button_ethanol"), request_ferm_build)
	ferm_build_button.name = "LocationFermBuild"
	ferm_build_button.visible = false
	aluminium_build_button = View.button(rows, tr("location_study.al.button"), request_aluminium_build)
	aluminium_build_button.name = "LocationAluminiumBuild"
	aluminium_build_button.visible = false
	cellulose_build_button = View.button(rows, tr("location_study.build_details.cellulose_button_viscose"), request_cellulose_build)
	cellulose_build_button.name = "LocationCelluloseBuild"
	cellulose_build_button.visible = false
	fertilizer_build_button = View.button(rows, tr("location_study.build_details.superphosphate_button"), request_fertilizer_build)
	fertilizer_build_button.name = "LocationFertilizerBuild"
	fertilizer_build_button.visible = false
	build_button.name = "BuildRegionalFactory"
	build_button.visible = SandboxWorkspace.active
	build_button.theme_type_variation = "AccentButton"
	# OPS1: where the factory takes its water (sandbox sites only).
	intake_title = View.label(tr("factory_operation.intake.heading"), "SectionTitle")
	intake_title.name = "LocationIntakeTitle"
	rows.add_child(intake_title)
	intake_picker = OptionButton.new()
	intake_picker.name = "LocationIntake"
	intake_picker.fit_to_longest_item = false
	intake_picker.clip_text = true
	intake_picker.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	intake_picker.item_selected.connect(select_intake)
	rows.add_child(intake_picker)
	intake_note = View.label("", "WarningLabel", true)
	intake_note.name = "LocationIntakeNote"
	rows.add_child(intake_note)
	for control: Control in [intake_title, intake_picker, intake_note]: control.visible = false
	selected_total = View.label("", "PanelTitle")
	selected_total.name = "LocationTotal"
	rows.add_child(selected_total)
	investment = View.label("", "MutedLabel", true)
	investment.name = "LocationInitialInvestment"
	rows.add_child(investment)
	investment_warning = View.label(tr("location_study.investment.insufficient"), "WarningLabel", true)
	investment_warning.name = "LocationInvestmentFunds"
	rows.add_child(investment_warning)
	investment.visible = false
	investment_warning.visible = false
	recovery_note = View.label("", "NoteLabel", true)
	recovery_note.name = "LocationRecoveryEstimate"
	recovery_note.visible = false
	rows.add_child(recovery_note)
	limit_note = View.label(tr("location_study.render_stage.above_operating_limit"), "WarningLabel", true)
	limit_note.name = "LocationRecoveryLimit"
	limit_note.visible = false
	rows.add_child(limit_note)
	brine_note = View.label("", "MutedLabel", true)
	brine_note.name = "LocationBrineAnalysisNote"
	brine_note.visible = false
	rows.add_child(brine_note)
	chart = CostChart.new()
	chart.name = "LocationCostChart"
	rows.add_child(chart)
	# T1b: the freight of the breakdown runs over the region's actual network.
	var transport_note := View.label(tr("location_study.transport_note"), "MutedLabel", true)
	transport_note.name = "LocationTransportNote"
	transport_note.visible = SandboxWorkspace.active
	rows.add_child(transport_note)
	energy = View.label("", "NoteLabel", true)
	rows.add_child(energy)
	rows.add_child(HSeparator.new())
	comparison = View.label("", "", true)
	comparison.name = "LocationComparison"
	rows.add_child(comparison)
	explanation = View.label("", "NoteLabel", true)
	explanation.name = "LocationExplanation"
	rows.add_child(explanation)
	rows.add_child(HSeparator.new())
	rows.add_child(View.label(tr("location_study.build_details.label"), "SectionTitle"))
	flow_details = View.label("", "NoteLabel", true)
	rows.add_child(flow_details)

## R3c.1: the column's scroll bar drawn 8 px wide (the theme's scroll bar
## styles have no width of their own, so a long column, such as the
## explanation under 「研究前後の最適地」, ran below the panel without a sign
## that it scrolls). As the lab bench's columns.
func _show_scrollbar(scroll: ScrollContainer) -> void:
	var bar := scroll.get_v_scroll_bar()
	bar.custom_minimum_size.x = 8
	if theme == null: return
	for state: String in ["scroll", "grabber", "grabber_highlight", "grabber_pressed"]:
		if not theme.has_stylebox(state, "VScrollBar"): continue
		var style: StyleBox = theme.get_stylebox(state, "VScrollBar").duplicate()
		style.content_margin_left = 4
		style.content_margin_right = 4
		bar.add_theme_stylebox_override(state, style)

func _build_sensitivity(parent: Node) -> void:
	var panel := PanelContainer.new()
	parent.add_child(panel)
	var line := View.row(panel)
	line.add_theme_constant_override("separation",16)
	var controls := View.column(line)
	controls.custom_minimum_size.x = 252
	controls.add_child(View.label(tr("location_study.build_sensitivity.label"), "SectionTitle"))
	price = View.number(controls,tr("location_study.build_sensitivity.price"),0,2000,0.01,0)
	price.name = "LocationAmmoniaPrice"
	price.custom_minimum_size.x = 92
	price.value_changed.connect(func(_value): schedule_refresh())
	controls.add_child(View.label(tr("location_study.build_sensitivity.label_2"), "NoteLabel"))
	panel.visible = false
	price_chart = PriceChart.new()
	price_chart.name = "LocationPriceChart"
	price_chart.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(price_chart)
	branches = View.label("", "WarningLabel", true)
	branches.name = "LocationBreakEven"
	branches.custom_minimum_size.x = 286
	branches.size_flags_horizontal = 0
	line.add_child(branches)

func _sync_source() -> void:
	if _source_selection == notebook_source.selected: return
	_source_selection = notebook_source.selected
	var adopted: Dictionary = View.value(notebook_source)
	stripper_design.load_design(adopted.get("contactor"))
	absorber_design.load_design(adopted.absorber.get("contactor"))

func selected_conditions() -> Dictionary:
	_sync_source()
	if stage_key == "before": return _with_design(NotebookWorkspace.ensure_recovery().get_state().default_conditions, false)
	return _with_design(View.value(notebook_source))

## `with_preheater`: the chosen number of pre-heater stages (the stage before
## the research has none).
func _with_design(source: Dictionary, with_preheater: bool = true) -> Dictionary:
	var adopted := source.duplicate(true)
	if with_preheater and int(preheater_stages.value) > 0: adopted.preheater_stages = int(preheater_stages.value)
	else: adopted.erase("preheater_stages")
	if stripper_design.design() == null: adopted.erase("contactor")
	else: adopted.contactor = stripper_design.design()
	if absorber_design.design() == null: adopted.absorber.erase("contactor")
	else: adopted.absorber.contactor = absorber_design.design()
	return adopted

func options() -> Dictionary:
	_sync_source()
	var defaults: Dictionary = NotebookWorkspace.ensure_recovery().get_state().default_conditions
	return {"before_conditions":JSON.stringify(_with_design(defaults, false)),"after_conditions":JSON.stringify(_with_design(View.value(notebook_source))),"route":View.value(route),"acid":View.value(acid),"disposal":View.value(disposal),"ammonia_price":price.value,"known_limestone":knowledge.button_pressed}

func schedule_refresh() -> void:
	if debounce != null: debounce.start()

func refresh() -> void:
	if debounce != null: debounce.stop()
	var started := Time.get_ticks_msec()
	_refresh_preheater_prediction()
	# UI3: one comparison at a time; the newest conditions follow it.
	if computing:
		_changed_while_computing = true
		return
	# UI3: in the background the comparison synchronizes off the main thread
	# (`start_evaluate_known_in`); the lead chamber and the saltworks do not
	# use this session.
	if SandboxWorkspace.active and not SandboxWorkspace.background_compute:
		var synchronized: Dictionary = session.synchronize_world(RegionWorkspace.view_session())
		if not synchronized.get("ok", false):
			_show_error(synchronized)
			return
		# CH1c-2.1: the freight costs are those of the region's own network
		# (built pipelines and wagonways included), as the note says.
		var routed: Dictionary = SandboxWorkspace.synchronize_comparison_transport(session)
		if not routed.get("ok", false):
			_show_error(routed)
			return
	_fit_first_factor()
	if (lead_mode() or saltworks_mode()) and not map_data.is_empty():
		if saltworks_mode(): _refresh_saltworks(started)
		else: _refresh_lead(started)
		return
	if works_mode() and not map_data.is_empty():
		_start_iron(started)
		return
	if SandboxWorkspace.background_compute:
		var begun: Dictionary
		if SandboxWorkspace.active:
			SandboxWorkspace.ensure_session()
			RegionWorkspace.ensure_data()
			begun = session.call("start_evaluate_known_in", options(), NotebookWorkspace.notebook, SandboxWorkspace.session, RegionWorkspace.view_session(), RegionWorkspace.session, RegionWorkspace.region)
		else:
			begun = session.start_evaluate_known(options(), NotebookWorkspace.notebook)
		if not begun.get("ok", false):
			_show_error(begun)
			return
		_computing_started = started
		_set_computing(true)
		return
	_accept_comparison(session.evaluate_known(options(), NotebookWorkspace.notebook), started)

## UI3: wait for the comparison every frame. A result calculated for
## conditions changed since is discarded: only the newest is shown.
func _process(_delta: float) -> void:
	if hold_results: return
	if _intake_batch != null: _poll_intake_quote()
	if _dialog_poll.is_valid(): _dialog_poll.call()
	if _iron_ticket >= 0:
		_poll_iron()
		return
	if not computing: return
	var polled: Dictionary = session.poll_evaluate_known()
	if polled.get("pending", false): return
	_set_computing(false)
	if _changed_while_computing:
		_changed_while_computing = false
		refresh()
		return
	_accept_comparison(polled, _computing_started)

## 「比較を計算しています…（その間も条件を変えられます）」, the previous table
## at half opacity and 「この場所に建てる」 off while computing.
func _set_computing(on: bool) -> void:
	computing = on
	for view: Control in _result_views:
		if view != null: view.modulate.a = COMPUTING_OPACITY if on else 1.0
	if on:
		status.theme_type_variation = "NoteLabel"
		status.text = tr("location_study.refresh.computing")
	build_button.disabled = on or selected().is_empty()
	if iron_build_button != null: iron_build_button.disabled = on or selected().is_empty()
	if kiln_build_button != null: kiln_build_button.disabled = on or selected().is_empty()
	if soap_build_button != null: soap_build_button.disabled = on or selected().is_empty()
	if caustic_build_button != null: caustic_build_button.disabled = on or selected().is_empty()
	if silicon_build_button != null: silicon_build_button.disabled = on or selected().is_empty()
	if ammonia_build_button != null: ammonia_build_button.disabled = on or selected().is_empty()
	if nitric_build_button != null: nitric_build_button.disabled = on or selected().is_empty()
	if petroleum_build_button != null: petroleum_build_button.disabled = on or selected().is_empty()
	if dyestuff_build_button != null: dyestuff_build_button.disabled = on or selected().is_empty()
	if rubber_build_button != null: rubber_build_button.disabled = on or selected().is_empty()
	if lead_build_button != null: lead_build_button.disabled = on or selected().is_empty()
	if copper_build_button != null: copper_build_button.disabled = on or selected().is_empty()
	if resin_build_button != null: resin_build_button.disabled = on or selected().is_empty()
	if ferm_build_button != null: ferm_build_button.disabled = on or selected().is_empty()
	if aluminium_build_button != null: aluminium_build_button.disabled = on or selected().is_empty()
	if cellulose_build_button != null: cellulose_build_button.disabled = on or selected().is_empty()
	if fertilizer_build_button != null: fertilizer_build_button.disabled = on or selected().is_empty()

func _accept_comparison(next: Dictionary, started: int) -> void:
	if not next.get("ok",false):
		_show_error(next)
		return
	map_data = next.get("map", {})
	if works_mode():
		_start_iron(started)
		return
	if saltworks_mode():
		_refresh_saltworks(started)
		return
	if lead_mode():
		_refresh_lead(started)
		return
	status.theme_type_variation = "NoteLabel"
	result = next
	recovery_value.text = str(result.get(stage_key, {}).get("prediction", {}).get("text", result.get(stage_key, {}).get("prediction", {}).get("message", tr("location_study.refresh.text"))))
	map.set_data(result.map)
	var stage: Dictionary = result.get(stage_key,{})
	if not _has_candidate(stage,selected_id): selected_id = _best_id(stage)
	_render_stage()
	_render_comparison()
	_render_branches()
	status.text = tr("location_study.refresh.status_text") % [stage.get("candidates",[]).size(),result.map.get("candidates",[]).size(),"0.1"]
	print("location_study: comparison computed in %d ms" % (Time.get_ticks_msec() - started))
	if not result.get("economics_available", true): status.text = recovery_value.text

## CH1c-2: the lead-chamber sites of the shown region, costed per tonne of
## H2SO4 at the recorded 「硫酸になる割合」 only (LOC1's rule).
func _refresh_lead(started: int) -> void:
	reload_lead_choices()
	var compared: Dictionary = SandboxWorkspace.compare_lead_chamber_sites(lead_conditions(), capacity_factor)
	map.set_data(map_data)
	if not compared.get("ok", false):
		result = {"ok": true, "map": map_data, "lead": {"candidates": [], "best_id": null, "lead": true}}
		lead_prediction.text = ""
		lead_product.text = lead_product_text(null)
		selected_id = -1
		_render_stage()
		explanation.text = ""
		_show_error(compared)
		return
	status.theme_type_variation = "NoteLabel"
	var stage := lead_stage(compared)
	result = {"ok": true, "map": map_data, "lead": stage, "economics_available": true}
	lead_prediction.text = lead_prediction_text(stage.prediction)
	lead_product.text = lead_product_text(stage.product_acid_mass_fraction)
	if not _has_candidate(stage, selected_id): selected_id = _best_id(stage)
	_render_stage()
	# The estimate is stated in the controls and the breakdown already.
	explanation.text = ""
	var costed := 0
	for item: Dictionary in stage.candidates:
		if item.has("total_cost_per_t"): costed += 1
	var acid_t := float(stage.prediction.get("acid_kg_per_day_estimate", 0.0)) / 1000.0
	# Without an estimate nothing is converted per tonne.
	status.text = tr("location_study.refresh.status_text") % [costed, stage.candidates.size(), "%.1f" % acid_t] if costed > 0 else ""
	print("location_study: lead chamber comparison computed in %d ms" % (Time.get_ticks_msec() - started))

func _refresh_saltworks(started: int) -> void:
	var compared: Dictionary = SandboxWorkspace.compare_saltworks_sites(saltworks_conditions())
	map.set_data(map_data)
	if not compared.get("ok", false):
		result = {"ok": true, "map": map_data, "saltworks": {"candidates": [], "best_id": null, "saltworks": true}}
		selected_id = -1
		_render_stage()
		explanation.text = ""
		_show_error(compared)
		return
	status.theme_type_variation = "NoteLabel"
	status.text = ""
	var stage := saltworks_stage(compared)
	result = {"ok": true, "map": map_data, "saltworks": stage, "economics_available": true}
	if not _has_candidate(stage, selected_id): selected_id = _best_id(stage)
	_render_stage()
	explanation.text = tr("RUST_INDUSTRY_SALTWORKS_BRINE_UNESTIMATED") if bool(stage.get("unestimated", false)) else ""
	print("location_study: saltworks comparison computed in %d ms" % (Time.get_ticks_msec() - started))

## MET1d-3.1 (design 「MET1d-3 の文言とデザイン」2): 「この場所に高炉を建てる」
## opens the map's 「施設を建てる」 on the chosen point with 「高炉」 and this
## comparison's fuel, limestone and blast (研究後: the hot blast and its stove;
## 研究前: the outside air).
func request_iron_build() -> Dictionary:
	var item := selected()
	if item.is_empty() or not iron_mode(): return {}
	var request := {"kind": "blast_furnace", "fuel": str(iron_conditions().fuel), "limestone_t_per_t": iron_limestone.value, "stove": stage_key == "after", "blast_c": roundi(iron_hot_c)}
	RegionWorkspace.selected = Vector2(float(item.x_m), float(item.z_m))
	RegionWorkspace.pending_works = request
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")
	return request

## CER1d.1 (design 「CER1d の文言」4): as the blast furnace's, the map's
## 「施設を建てる」 on the chosen point with 「ガラス工房」 or 「石灰窯」 and the
## fuel of this comparison's estimate there (its batch and size are the
## form's defaults, as the comparison's; a glassworks is built with the
## crucible furnace and retrofitted on its details).
func request_kiln_build() -> Dictionary:
	var item := selected()
	if item.is_empty() or not kiln_mode(): return {}
	var kind := "glassworks" if str(View.value(route)) == "glass" else "lime_kiln"
	var request := {"kind": kind}
	if str(item.get("fuel", "")) != "": request["fuel"] = str(item.fuel)
	RegionWorkspace.selected = Vector2(float(item.x_m), float(item.z_m))
	RegionWorkspace.pending_works = request
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")
	return request

## FAT1d: 「この場所に石けん工場を建てる」 opens the map's build form at the chosen
## site with the comparison's optimal tallow blend and fuel (when estimated).
func request_soap_build() -> Dictionary:
	var item := selected()
	if item.is_empty() or not soap_mode(): return {}
	var request := {"kind": "soap_works"}
	if item.has("tallow_percent"): request["tallow_percent"] = int(item.tallow_percent)
	if str(item.get("fuel", "")) != "": request["fuel"] = str(item.fuel)
	RegionWorkspace.selected = Vector2(float(item.x_m), float(item.z_m))
	RegionWorkspace.pending_works = request
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")
	return request

## ELEC2d: 「この場所に食塩電解工場を建てる」 opens the map's build form at the
## chosen point with this estimate's cells (the power house is built from the
## same form).
func request_caustic_build() -> Dictionary:
	var item := selected()
	if item.is_empty() or not caustic_mode(): return {}
	var request := {"kind": "chlor_alkali_works"}
	var cells: Variant = item.get("cells")
	if cells is Dictionary:
		for key: String in ["cells", "anode", "draw_mol_per_l", "finish"]:
			request[key] = cells[key]
	RegionWorkspace.selected = Vector2(float(item.x_m), float(item.z_m))
	RegionWorkspace.pending_works = request
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")
	return request

## HP1d: 「この場所にアンモニア合成工場を建てる」 opens the map's build form at
## the chosen point with this estimate's size, conditions and drive (the salt
## electrolysis works and its power house are built from the same form).
func request_ammonia_build() -> Dictionary:
	var item := selected()
	if item.is_empty() or not ammonia_mode(): return {}
	var request := {"kind": "ammonia_works"}
	var design: Variant = item.get("ammonia")
	if design is Dictionary:
		for key: String in ["kg_per_day", "pressure_atm", "bed_c", "drive"]:
			request[key] = design[key]
		request["source"] = str(design.get("source", "electrolysis"))
		request["nitrogen_source"] = str(design.get("nitrogen_source", "hydrogen_combustion"))
	RegionWorkspace.selected = Vector2(float(item.x_m), float(item.z_m))
	RegionWorkspace.pending_works = request
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")
	return request

## HP1e-2: 「この場所に硝酸工場を建てる」 opens the map's build form at the
## chosen point with this estimate's method, size and towers.
func request_nitric_build() -> Dictionary:
	var item := selected()
	if item.is_empty() or not nitric_mode(): return {}
	var request := {"kind": "nitric_works", "method": str(View.value(route)).trim_prefix("nitric_")}
	var design: Variant = item.get("nitric")
	if design is Dictionary:
		for key: String in ["method", "kg_per_day", "towers", "water_c", "soda_tower"]:
			request[key] = design[key]
	RegionWorkspace.selected = Vector2(float(item.x_m), float(item.z_m))
	RegionWorkspace.pending_works = request
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")
	return request

## PET1d 「この場所に製油所を建てる」「この場所に乾留工場を建てる」 opens the
## map's build form at the chosen point; a refinery takes the tank of the well
## whose crude the estimate used, when there is one.
func request_petroleum_build() -> Dictionary:
	var item := selected()
	if item.is_empty() or not petroleum_mode(): return {}
	var lamp := lamp_oil_route(View.value(route))
	var request := {"kind": "refinery" if lamp else "shale_retort_works"}
	if str(View.value(route)) == "petroleum_lamp_oil_cracking": request["cracking"] = true
	if lamp and item.get("tank") != null: request["tank"] = int(item.tank)
	elif lamp and item.get("stored") != null: request["stored"] = str(item.stored)
	RegionWorkspace.selected = Vector2(float(item.x_m), float(item.z_m))
	RegionWorkspace.pending_works = request
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")
	return request

## ORG1f-2 「この場所にアリザリン工場を建てる」 opens the map's build form at
## the chosen point (the form's default size).
func request_dyestuff_build() -> Dictionary:
	var item := selected()
	if item.is_empty() or not dyestuff_mode(): return {}
	var request := {"kind": "alizarin_works"}
	RegionWorkspace.selected = Vector2(float(item.x_m), float(item.z_m))
	RegionWorkspace.pending_works = request
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")
	return request

## POLY1e 「この場所にゴム工場を建てる」 opens the map's build form at the
## chosen point, with the compared size and cure (the form's defaults).
func request_rubber_build() -> Dictionary:
	var item := selected()
	if item.is_empty() or not rubber_mode(): return {}
	var request := {"kind": "rubber_works"}
	RegionWorkspace.selected = Vector2(float(item.x_m), float(item.z_m))
	RegionWorkspace.pending_works = request
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")
	return request

## ACID2d-2: 「この場所に過リン酸石灰工場を建てる」 / 「この場所に硫安工場を建てる」.
func request_lead_build() -> Dictionary:
	var item := selected()
	if item.is_empty() or not lead_works_mode(): return {}
	var request := {"kind": "silver_refinery" if str(View.value(route)) == SILVER_ROUTE else str(View.value(route))}
	RegionWorkspace.selected = Vector2(float(item.x_m), float(item.z_m))
	RegionWorkspace.pending_works = request
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")
	return request

## MET2S-2: 「この場所に湿式銅工場・電解精錬所・銅の製錬所を建てる」.
func request_copper_build() -> Dictionary:
	var item := selected()
	if item.is_empty() or not copper_works_mode(): return {}
	var request := {"kind": str(View.value(route))}
	RegionWorkspace.selected = Vector2(float(item.x_m), float(item.z_m))
	RegionWorkspace.pending_works = request
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")
	return request

## ACID2d-2 (fertilizer): the build request.
func request_fertilizer_build() -> Dictionary:
	var item := selected()
	if item.is_empty() or not fertilizer_mode(): return {}
	var kind := "superphosphate_works" if str(View.value(route)) == "superphosphate" else "ammonium_sulfate_works"
	var request := {"kind": kind}
	if str(item.get("feedstock", "")) != "": request["feed"] = str(item.feedstock)
	if str(item.get("fuel", "")) != "": request["fuel"] = str(item.fuel)
	RegionWorkspace.selected = Vector2(float(item.x_m), float(item.z_m))
	RegionWorkspace.pending_works = request
	get_tree().change_scene_to_file("res://scenes/region_map.tscn")
	return request

## MET1d-3: start the iron comparison off the main thread (UI3). The
## laboratory's carbonized woods count as analysed fuel.
func _start_iron(started: int) -> void:
	map.set_data(map_data)
	var lab := PackedStringArray()
	if NotebookWorkspace.metallurgy != null: lab = NotebookWorkspace.metallurgy.carbonized_samples()
	var begun: Dictionary
	# CER1d: the glassworks' or lime kiln's comparison; FAT1d: soap comparison; ACID2d-2: fertilizer comparison.
	if nuc_mode():
		begun = SandboxWorkspace.session.call("start_compare_nuc_in", RegionWorkspace.session, RegionWorkspace.region, str(View.value(route)).trim_prefix("nuc_"))
	elif aluminium_mode():
		begun = SandboxWorkspace.session.call("start_compare_aluminium_in", RegionWorkspace.session, RegionWorkspace.region, str(View.value(elec_power)))
	elif kiln_mode():
		begun = SandboxWorkspace.session.call("start_compare_kiln_in", RegionWorkspace.session, RegionWorkspace.region, str(View.value(route)), lab)
	elif soap_mode():
		begun = SandboxWorkspace.session.call("start_compare_soap_in", RegionWorkspace.session, RegionWorkspace.region, lab)
	elif silicon_mode():
		begun = SandboxWorkspace.session.call("start_compare_silicon_in", RegionWorkspace.session, RegionWorkspace.region, str(View.value(elec_power)))
	elif caustic_mode():
		begun = SandboxWorkspace.session.call("start_compare_elec_in", RegionWorkspace.session, RegionWorkspace.region, str(View.value(elec_power)))
	elif ammonia_mode() and str(View.value(route)) == "ammonia_coke_oven":
		begun = SandboxWorkspace.session.call("start_compare_coke_oven_ammonia_in", RegionWorkspace.session, RegionWorkspace.region, str(View.value(elec_power)))
	elif ammonia_mode() and str(View.value(route)) == "ammonia_coal":
		begun = SandboxWorkspace.session.call("start_compare_coal_ammonia_in", RegionWorkspace.session, RegionWorkspace.region, str(View.value(elec_power)), lab)
	elif ammonia_mode():
		begun = SandboxWorkspace.session.call("start_compare_ammonia_in", RegionWorkspace.session, RegionWorkspace.region, str(View.value(elec_power)))
	elif nitric_mode():
		begun = SandboxWorkspace.session.call("start_compare_nitric_in", RegionWorkspace.session, RegionWorkspace.region, str(View.value(route)).trim_prefix("nitric_"))
	elif petroleum_mode():
		begun = SandboxWorkspace.session.call("start_compare_petroleum_in", RegionWorkspace.session, RegionWorkspace.region, str(View.value(route)).trim_prefix("petroleum_"))
	elif dyestuff_mode():
		begun = SandboxWorkspace.session.call("start_compare_dyestuff_in", RegionWorkspace.session, RegionWorkspace.region)
	elif rubber_mode():
		begun = SandboxWorkspace.session.call("start_compare_rubber_in", RegionWorkspace.session, RegionWorkspace.region)
	elif lead_works_mode() and str(View.value(route)) == SILVER_ROUTE:
		silver_assay = silver_assay_record()
		begun = SandboxWorkspace.session.call("start_compare_silver_in", RegionWorkspace.session, RegionWorkspace.region, float(silver_assay.silver_g_per_t) if bool(silver_assay.get("found", false)) else -1.0)
	elif lead_works_mode():
		begun = SandboxWorkspace.session.call("start_compare_lead_in", RegionWorkspace.session, RegionWorkspace.region, str(View.value(route)))
	elif copper_works_mode():
		begun = SandboxWorkspace.session.call("start_compare_copper_in", RegionWorkspace.session, RegionWorkspace.region, str(View.value(route)), str(View.value(elec_power)))
	elif resin_mode():
		begun = SandboxWorkspace.session.call("start_compare_resin_in", RegionWorkspace.session, RegionWorkspace.region, str(View.value(route)).trim_prefix("resin_"))
	elif ferm_mode():
		begun = SandboxWorkspace.session.call("start_compare_ferm_in", RegionWorkspace.session, RegionWorkspace.region, str(View.value(route)).trim_prefix("ferm_"))
	elif cellulose_mode():
		begun = SandboxWorkspace.session.call("start_compare_cellulose_in", RegionWorkspace.session, RegionWorkspace.region, str(View.value(route)).trim_prefix("cellulose_"))
	elif fertilizer_mode():
		var fert: Variant = NotebookWorkspace.ensure_fertilizer()
		begun = SandboxWorkspace.session.call("start_compare_fertilizer_in", RegionWorkspace.session, RegionWorkspace.region, str(View.value(route)), lab, fert)
	else:
		begun = SandboxWorkspace.session.call("start_compare_iron_in", RegionWorkspace.session, RegionWorkspace.region, JSON.stringify(iron_conditions()), lab)
	if not begun.get("ok", false):
		_show_error(begun)
		return
	_iron_ticket = int(begun.ticket)
	_computing_started = started
	_set_computing(true)
	# Checks run without a background frame loop: wait here.
	if not SandboxWorkspace.background_compute:
		while _iron_ticket >= 0:
			_poll_iron()
			if _iron_ticket >= 0: OS.delay_msec(2)

## MET1d-3: a comparison still running when the screen closes is discarded
## (its ticket is freed).
func _exit_tree() -> void:
	if _iron_ticket >= 0:
		SandboxWorkspace.discard_quote(_iron_ticket)
		_iron_ticket = -1

func _poll_iron() -> void:
	var polled: Dictionary = SandboxWorkspace.session.poll_quote(_iron_ticket)
	if polled.get("pending", false): return
	_iron_ticket = -1
	_set_computing(false)
	if _changed_while_computing:
		_changed_while_computing = false
		refresh()
		return
	_accept_iron(polled, _computing_started)

func _accept_iron(compared: Dictionary, started: int) -> void:
	if not compared.get("ok", false):
		result = {"ok": true, "map": map_data, "before": {"candidates": []}, "after": {"candidates": []}}
		selected_id = -1
		_render_stage()
		_show_error(compared)
		return
	status.theme_type_variation = "NoteLabel"
	var code := str(compared.get("route", View.value(route)))
	var unestimated := bool(compared.get("unestimated", false))
	var limits: Variant = compared.get("limits")
	if limits is Dictionary: iron_limits = limits
	if not kiln_mode() and not soap_mode() and not fertilizer_mode() and not caustic_mode() and not ammonia_mode() and not nitric_mode() and not petroleum_mode() and not dyestuff_mode() and not rubber_mode() and not lead_works_mode() and not copper_works_mode() and not resin_mode() and not ferm_mode() and not cellulose_mode() and not silicon_mode() and not nuc_mode() and not aluminium_mode(): iron_ambient_c = float(compared.get("before", {}).get("blast_c", iron_ambient_c))
	result = {"ok": true, "map": map_data, "before": _with_assay(iron_stage(compared.get("before", {}), code, unestimated), code), "after": _with_assay(iron_stage(compared.get("after", {}), code, unestimated), code), "economics_available": true}
	if stage_key not in ["before", "after"]: stage_key = "after"
	_sync_iron_blast()
	_sync_kiln_label()
	var stage: Dictionary = result.get(stage_key, {})
	if not _has_candidate(stage, selected_id): selected_id = _best_id(stage)
	_render_stage()
	_render_comparison()
	explanation.text = ""
	var costed := 0
	for item: Dictionary in stage.candidates:
		if item.has("total_cost_per_t"): costed += 1
	status.text = ""
	print("location_study: iron comparison computed in %d ms (%d of %d sites)" % [Time.get_ticks_msec() - started, costed, stage.candidates.size()])

## CER1d.1, CER1d.2: 「ガラスの費用は、砂・石灰石・燃料を分析するまで見積もれません。」 or
## 「石灰の費用は、石灰石を分析するまで見積もれません。」.
static func kiln_unestimated_text(item: Dictionary) -> String:
	var key := "location_study.kiln.unestimated_glass" if str(item.get("route", "")) == "glass" else "location_study.kiln.unestimated_lime"
	return str(TranslationServer.translate(key))


static func fertilizer_unestimated_text(stage: Dictionary, item: Dictionary) -> String:
	if str(item.get("route", "")) == "superphosphate":
		return str(TranslationServer.translate("location_study.superphosphate.unestimated"))
	if str(stage.get("unestimated_reason", "")) == "no_coke_ovens":
		return str(TranslationServer.translate("location_study.ammonium_sulfate.no_coke_ovens"))
	return str(TranslationServer.translate("location_study.ammonium_sulfate.unestimated_liquor"))


## CER1d.2: the estimate's note, glass (sand, limestone, soda ash) or lime
## (limestone).
static func kiln_note(item: Dictionary) -> String:
	var key := "location_study.kiln.quartz_note" if str(item.get("route", "")) == "glass" else "location_study.kiln.quartz_note_lime"
	return str(TranslationServer.translate(key))


## TXT3: the key of the selected point's total, by the study's unit (銀/kg for the dye, 銀/t otherwise).
static func selected_total_key(unit_kg: bool) -> String:
	return "location_study.dyestuff.total" if unit_kg else "location_study.render_stage.selected_total_text_2"


## MET1d-3: a stage of the iron comparison as this screen's stage.
static func iron_stage(view: Dictionary, code: String, unestimated: bool) -> Dictionary:
	var candidates := []
	var best: Variant = null
	var best_item := {}
	# ORG1f-2: the dye comparison is per kg of alizarin: the screen's cost keys
	# hold the study's unit (`unit_kg`).
	var dye := code == "dyestuff"
	var per_kg := dye or code == SILVER_ROUTE
	for site: Dictionary in view.get("sites", []):
		var item := {"id": int(site.candidate_id), "x_m": float(site.x_m), "z_m": float(site.z_m), "route": code}
		if site.get("unestimated", true):
			item["unestimated"] = true
			# MET3S: the planet's reason key of a lead point without an estimate.
			if site.has("reason"): item["lead_reason"] = str(site.get("reason", ""))
			if site.get("reason") != null: item["copper_reason"] = str(site.get("reason"))
			# TXT3: the 「？」 total carries the study's unit too (銀/kg for the dye).
			if per_kg: item["unit_kg"] = true
			if site.has("unestimated_water"): item["unestimated_water"] = bool(site.unestimated_water)
			# The river is too low today for the wheel: not a want of survey.
			if bool(site.get("low_water", false)): item["low_water"] = true
			# HP1f-1.1: a coal point short of something of its own is a cross
			# on the map; 「？」 stays for an analysis not yet made.
			# HP1f-2.1: a coke-oven gas point too, once any coke oven stands.
			if (code == "ammonia_coal" and str(view.get("unestimated_reason", "")) != "coke") or (code == "ammonia_coke_oven" and str(view.get("unestimated_reason", "")) != "no_coke_ovens") or (dye and str(view.get("unestimated_reason", "")) != "no_tar_source") or (code.begins_with("cellulose_") and str(site.get("shortage", "")) != ""):
				item["site_shortage"] = str(site.get("shortage", ""))
				item["water_t_per_day"] = float(site.get("water_t_per_day", 0.0))
		else:
			item["total_cost_per_t"] = float(site.total_cost_per_kg if per_kg else site.total_cost_per_t)
			if per_kg:
				item["unit_kg"] = true
				item["kg_per_day"] = float(site.kg_per_day)
			item["iron_groups"] = site.get("iron_groups", {})
			item["slag_t_per_t"] = float(site.get("slag_t_per_t", 0.0))
			# CER1d.1: the kiln's cheapest fuel there (its build request); FAT1d: blend & hardness; ACID2d-2: feedstock/fuel.
			if site.has("fuel"): item["fuel"] = str(site.fuel)
			if site.has("feedstock"): item["feedstock"] = str(site.feedstock)
			if site.has("tallow_percent"): item["tallow_percent"] = int(site.tallow_percent)
			if site.has("water_hardness_mg_l"): item["water_hardness_mg_l"] = float(site.water_hardness_mg_l)
			# ELEC2d: the estimate's power house, cells and historical band.
			for key: String in ["power", "cells", "chamber_floor_m2", "dc_mwh_per_t", "dc_kwh_per_day", "head_m", "flow_m3_s", "historical_low_per_t", "historical_high_per_t"]:
				if code in ["caustic_soda", "ammonia_synthesis", "ammonia_coal", "ammonia_coke_oven"] and site.has(key): item[key] = site[key]
			# HP1d: the ammonia works' size, conditions and drive.
			if code in ["ammonia_synthesis", "ammonia_coal", "ammonia_coke_oven"] and site.has("ammonia"): item["ammonia"] = site.ammonia
			# HP1e-2: the nitric works' method, size and towers.
			if code.begins_with("nitric_") and site.has("nitric"): item["nitric"] = site.nitric
			# ECON4e: the aluminium works' kg a year beyond the city's merchants.
			if code == "aluminium" and site.has("aluminium"): item["aluminium"] = site.aluminium
			# PET1d: the compared works' size, and the well a refinery takes.
			if code.begins_with("petroleum_"):
				item["petroleum"] = site.get("petroleum")
				if site.get("tank") != null: item["tank"] = int(site.tank)
				# PET1d-2.1: or another region's crude, brought.
				if site.get("stored") != null: item["stored"] = str(site.stored)
				item["transit_days"] = int(site.get("transit_days", 0))
				item["other_regions"] = bool(view.get("other_regions", false))
			# POLY1e: the compared works' size and the port rubber's days.
			if code == "rubber_goods":
				item["rubber"] = site.get("rubber")
				item["transit_days"] = int(site.get("transit_days", 0))
			# MET3S: the lead works' charge, its air and its notes.
			if code in ["lead_reverberatory_works", "lead_blast_furnace_works"]:
				item["lead_works"] = site.get("lead")
			if code == SILVER_ROUTE:
				item["lead_works"] = site.get("silver")
			# MET2S-2: the copper works' charge and its notes.
			if code in ["wet_copper_works", "electrolytic_refinery", "copper_smelter_works"]:
				item["copper_works"] = site.get("copper")
			# NUC1S: the band's own rows.
			if code.begins_with("nuc_"):
				var rows := []
				for entry: Array in NUC_COST_ROWS:
					rows.append([entry[0], entry[1], float((site.get("costs", {}) as Dictionary).get(entry[0], 0.0))])
				item["named_groups"] = rows
			# POLY1c-3: the compared works' size.
			if code.begins_with("resin_") or code.begins_with("ferm_"):
				item["resin"] = site.get("resin")
			# POLY1d-3: the compared works' size, the carbon disulfide route, the wheel.
			if code.begins_with("cellulose_"):
				item["cellulose"] = site.get("cellulose")
			var flows := []
			for leg: Dictionary in site.get("transport", []):
				# CER1d: the product's haul to the city is an outgoing leg.
				flows.append({"material": str(leg.material), "kg_per_t": float(leg.kg_per_kg if per_kg else leg.kg_per_t), "distance_km": float(leg.distance_km), "cost_per_t": float(leg.cost_per_kg if per_kg else leg.cost_per_t), "direction": "outgoing" if bool(leg.get("outgoing", false)) else "incoming", "points": []})
			item["flows"] = flows
			if best == null:
				best = item.id
				best_item = item
		candidates.append(item)
	return {"candidates": candidates, "best_id": best, "best": best_item if best != null else null, "iron": true, "kiln": code in ["glass", "lime"], "soap": code == "soap", "fertilizer": code in ["superphosphate", "ammonium_sulfate"], "caustic": code == "caustic_soda", "ammonia": code in ["ammonia_synthesis", "ammonia_coal", "ammonia_coke_oven"], "ammonia_coal": code == "ammonia_coal", "ammonia_coke_oven": code == "ammonia_coke_oven", "nitric": code.begins_with("nitric_"), "petroleum": code.begins_with("petroleum_"), "dyestuff": dye, "rubber": code == "rubber_goods", "lead_works": code in ["lead_reverberatory_works", "lead_blast_furnace_works", SILVER_ROUTE], "silver": code == SILVER_ROUTE, "lead_works_note": str(view.get("note", "")), "copper_works": code in ["wet_copper_works", "electrolytic_refinery", "copper_smelter_works"], "copper_route": code, "copper_note": str(view.get("note", "")), "copper_reason": str(view.get("unestimated_reason", "")), "resin": code.begins_with("resin_"), "ferm": code.begins_with("ferm_"), "cellulose": code.begins_with("cellulose_"), "silicon": code == "silicon_metal", "nuc": code.begins_with("nuc_"), "aluminium": code == "aluminium", "unestimated_reason": str(view.get("unestimated_reason", "")), "unestimated": unestimated, "blast_c": float(view.get("blast_c", 0.0))}

func _best_id(stage: Dictionary) -> int:
	return int(stage.best_id) if stage.get("best_id") != null else (int(stage.candidates[0].id) if not stage.get("candidates", []).is_empty() else -1)

func _has_candidate(stage: Dictionary, id: int) -> bool:
	for item: Dictionary in stage.get("candidates",[]):
		if int(item.id) == id: return true
	return false

func set_stage(key: String) -> void:
	stage_key = key
	_sync_iron_blast()
	_sync_kiln_label()
	selected_id = _best_id(result.get(key,{}))
	recovery_value.text = str(result.get(stage_key, {}).get("prediction", {}).get("text", result.get(stage_key, {}).get("prediction", {}).get("message", tr("location_study.refresh.text"))))
	_render_stage()

func select_candidate(id: int) -> void:
	if id != selected_id: intake_node = -1
	selected_id = id
	_render_stage()

func selected() -> Dictionary:
	for item: Dictionary in result.get(stage_key,{}).get("candidates",[]):
		if int(item.id) == selected_id: return item
	return {}

func _render_stage() -> void:
	var stage: Dictionary = result.get(stage_key,{})
	for key in stage_buttons: stage_buttons[key].set_pressed_no_signal(key == stage_key)
	map.set_study(stage,selected_id)
	# P4b: the recorded estimate only (R2), never the model's recovery.
	var estimate: Variant = stage.get("prediction", {}).get("fraction")
	map_title.text = tr("location_study.render_stage.map_title_text") % (float(estimate)*100) if estimate != null else ""
	var item := selected()
	build_button.disabled = item.is_empty() or computing
	iron_build_button.disabled = item.is_empty() or computing
	kiln_build_button.disabled = item.is_empty() or computing
	soap_build_button.disabled = item.is_empty() or computing
	if caustic_build_button != null: caustic_build_button.disabled = item.is_empty() or computing
	if silicon_build_button != null: silicon_build_button.disabled = item.is_empty() or computing
	if ammonia_build_button != null: ammonia_build_button.disabled = item.is_empty() or computing
	if nitric_build_button != null: nitric_build_button.disabled = item.is_empty() or computing
	if petroleum_build_button != null: petroleum_build_button.disabled = item.is_empty() or computing
	if dyestuff_build_button != null: dyestuff_build_button.disabled = item.is_empty() or computing
	if rubber_build_button != null: rubber_build_button.disabled = item.is_empty() or computing
	if lead_build_button != null: lead_build_button.disabled = item.is_empty() or computing
	if copper_build_button != null: copper_build_button.disabled = item.is_empty() or computing
	if resin_build_button != null: resin_build_button.disabled = item.is_empty() or computing
	if ferm_build_button != null: ferm_build_button.disabled = item.is_empty() or computing
	if aluminium_build_button != null: aluminium_build_button.disabled = item.is_empty() or computing
	if cellulose_build_button != null: cellulose_build_button.disabled = item.is_empty() or computing
	if fertilizer_build_button != null: fertilizer_build_button.disabled = item.is_empty() or computing
	_render_intakes(item)
	_render_investment(_intake_quote)
	_render_recovery_note(stage, item)
	var lead: bool = stage.get("lead", false)
	var sw: bool = stage.get("saltworks", false)
	var iron: bool = stage.get("iron", false)
	if item.is_empty():
		selected_title.text = tr("location_study.render_stage.selected_title_text")
		selected_total.text = tr("location_study.render_stage.selected_total_text")
		energy.text = tr("location_study.render_stage.energy_text")
		flow_details.text = tr("location_study.render_stage.flow_details_text")
		chart.set_costs({})
		chart.visible = false
		# The report check box belongs to the soda comparison only.
		legend.text = tr("location_study.render_stage.legend_text_works") if iron else tr("location_study.render_stage.legend_text")
		return
	if not item.has("total_cost_per_t"):
		selected_title.text = tr("location_study.render_stage.selected_title_text_2") % [int(item.id), _route_name(item), float(item.x_m)/1000, float(item.z_m)/1000]
		selected_total.text = ""
		energy.text = ""
		flow_details.text = ""
		legend.text = recovery_value.text
		chart.set_costs({})
		chart.visible = false
		# LOC1: the ammonia process without a recorded recovery: 「？」.
		if item.get("unestimated", false):
			selected_total.text = "" if item.has("site_shortage") else tr(selected_total_key(bool(item.get("unit_kg", false)))) % "？"
			# CH1c-2: a lead chamber without a recorded conversion; SALT1c: saltworks without analysed brine.
			if lead: legend.text = lead_prediction_text(stage.get("prediction", {}))
			elif sw: legend.text = tr("RUST_INDUSTRY_SALTWORKS_BRINE_UNESTIMATED")
			# MET1d-3: the ore or the fuel not analysed; CER1d.1: the sand
			# (glass) or the limestone (lime); FAT1d: unanalyzed site water; ACID2d-2: feedstock/ovens.
			elif bool(item.get("low_water", false)): legend.text = tr("location_study.wheel.low_water")
			elif bool(stage.get("nuc", false)): legend.text = tr("location_study.nuc.unestimated")
			elif bool(stage.get("aluminium", false)): legend.text = tr("location_study.al.unestimated")
			elif bool(stage.get("caustic", false)): legend.text = tr("location_study.caustic.unestimated")
			elif bool(stage.get("silicon", false)): legend.text = tr("location_study.silicon.unestimated")
			elif bool(stage.get("ammonia", false)): legend.text = ammonia_unestimated_text(stage, item)
			elif bool(stage.get("nitric", false)): legend.text = tr("location_study.nitric.unestimated")
			elif bool(stage.get("petroleum", false)): legend.text = petroleum_unestimated_text(stage, item)
			elif bool(stage.get("dyestuff", false)): legend.text = dyestuff_unestimated_text(stage, item)
			elif bool(stage.get("rubber", false)): legend.text = rubber_unestimated_text(stage)
			elif bool(stage.get("lead_works", false)): legend.text = lead_works_unestimated_text(item)
			elif bool(stage.get("copper_works", false)): legend.text = copper_works_unestimated_text(stage, item)
			elif bool(stage.get("resin", false)): legend.text = resin_unestimated_text(stage, item)
			elif bool(stage.get("ferm", false)): legend.text = ferm_unestimated_text(stage, item)
			elif bool(stage.get("cellulose", false)): legend.text = cellulose_unestimated_text(stage, item)
			elif iron: legend.text = fertilizer_unestimated_text(stage, item) if bool(stage.get("fertilizer", false)) else (tr("location_study.soap.unestimated_water") if bool(stage.get("soap", false)) else (kiln_unestimated_text(item) if bool(stage.get("kiln", false)) else tr("location_study.iron.unestimated")))
			else: legend.text = _unestimated_legend(stage, tr("location_study.render_stage.legend_unestimated"))
		return
	selected_title.text = tr("location_study.render_stage.selected_title_text_3") % [int(item.id),_route_name(item),tr("location_study.render_stage.text") if int(item.id)==_best_id(stage) else "",float(item.x_m)/1000,float(item.z_m)/1000]
	var unit_kg := bool(item.get("unit_kg", false))
	selected_total.text = tr(selected_total_key(unit_kg)) % whole_silver(float(item.total_cost_per_t))
	chart.visible = true
	chart.set_costs(item)
	# The lead chamber's comparison has no energy ledger; saltworks shows its pond area.
	# MET1d-3: ironmaking shows its slag; FAT1d: soap shows its site water hardness.
	if bool(stage.get("nuc", false)): energy.text = tr("location_study.nuc.note")
	elif bool(stage.get("aluminium", false)): energy.text = tr("location_study.al.note")
	elif bool(stage.get("caustic", false)): energy.text = caustic_design_text(item)
	elif bool(stage.get("silicon", false)): energy.text = ""
	elif bool(stage.get("ammonia", false)): energy.text = ammonia_design_text(item)
	elif bool(stage.get("nitric", false)): energy.text = nitric_design_text(item)
	elif bool(stage.get("petroleum", false)): energy.text = petroleum_design_text(item)
	elif bool(stage.get("dyestuff", false)): energy.text = dyestuff_design_text(item)
	elif bool(stage.get("rubber", false)): energy.text = rubber_design_text(item)
	elif bool(stage.get("lead_works", false)): energy.text = lead_works_design_text(stage, item)
	elif bool(stage.get("copper_works", false)): energy.text = copper_works_design_text(stage, item)
	elif bool(stage.get("resin", false)): energy.text = resin_design_text(item)
	elif bool(stage.get("ferm", false)): energy.text = ferm_design_text(item)
	elif bool(stage.get("cellulose", false)): energy.text = cellulose_design_text(item)
	elif iron: energy.text = (tr("location_study.soap.hardness_line") % ("%.1f" % float(item.get("water_hardness_mg_l", 0.0)))) if bool(stage.get("soap", false)) else ("" if (bool(stage.get("kiln", false)) or bool(stage.get("fertilizer", false))) else tr("location_study.iron.slag") % ("%.2f" % float(item.get("slag_t_per_t", 0.0))))
	elif sw: energy.text = tr("location_study.saltworks.pond_area") % Bar.area_text(float(item.get("pond_area_m2", 0.0)))
	elif lead: energy.text = ""
	else: energy.text = tr("location_study.render_stage.energy_text_2") % [float(item.energy_gj_per_t),float(item.co2_kg_per_t)]
	var lines := PackedStringArray()
	for flow: Dictionary in item.get("flows",[]):
		# ORG1f-2: per kg of alizarin the hauls are small, so with decimals.
		if unit_kg: lines.append(tr("location_study.dyestuff.flow") % [_material_name(str(flow.get("material",""))),Bar.mass_number(float(flow.get("kg_per_t",0))),float(flow.get("distance_km",0)),Bar.mass_number(float(flow.get("cost_per_t",0)))])
		else: lines.append(tr("location_study.render_stage.text_2") % [_material_name(str(flow.get("material",""))),Bar.grouped("%.1f" % float(flow.get("kg_per_t",0))),float(flow.get("distance_km",0)),whole_silver(float(flow.get("cost_per_t",0)))])
	flow_details.text = "\n".join(lines)
	legend.text = _unestimated_legend(stage, tr("location_study.dyestuff.legend" if unit_kg else "location_study.render_stage.legend_text_2") % [Bar.grouped("%.0f" % map.minimum_cost),Bar.grouped("%.0f" % map.maximum_cost)])

## ELEC2d: the estimate's engine, cells, chamber and direct current (a water
## wheel's head and flow), in the build forms' words.
static func caustic_design_text(item: Dictionary) -> String:
	var power: Variant = item.get("power")
	var cells: Variant = item.get("cells")
	if not power is Dictionary or not cells is Dictionary: return ""
	var t := func(key: String) -> String: return str(TranslationServer.translate(key))
	var lines := PackedStringArray()
	lines.append("%s · %s" % [WorksPanel.engine_name(str(power.engine)), t.call("works.power.rating") % str(int(power.rated_kw))])
	lines.append("%s · %s %s" % [t.call("works.elec.cells") % int(cells.cells), t.call("works.elec.anode"), t.call(WorksPanel.ANODE_KEYS[str(cells.anode)])])
	lines.append(t.call("works.elec.draw") % ("%.2f" % float(cells.draw_mol_per_l)))
	lines.append("%s %s" % [t.call("works.elec.finish"), t.call(WorksPanel.FINISH_KEYS[str(cells.finish)])])
	lines.append(t.call("works.chamber.floor") % Bar.grouped(str(int(item.get("chamber_floor_m2", 0)))))
	lines.append(t.call("works.elec.dc_line") % [Bar.grouped("%d" % roundi(float(item.get("dc_kwh_per_day", 0.0)))), "%.2f" % float(item.get("dc_mwh_per_t", 0.0))])
	if item.get("head_m") != null:
		lines.append(t.call("works.power.head_line") % ["%.1f" % float(item.head_m), "%.3f" % float(item.get("flow_m3_s", 0.0))])
	return "\n".join(lines)

## Why an ammonia comparison has no cost at `item`'s point.
static func ammonia_unestimated_text(stage: Dictionary, item: Dictionary) -> String:
	if bool(stage.get("ammonia_coke_oven", false)):
		# HP1f-2.1: a point without coke ovens in its cell, or a cross of its own.
		if str(stage.get("unestimated_reason", "")) == "no_coke_ovens" or str(item.get("site_shortage", "")) == "no_coke_ovens":
			return str(TranslationServer.translate("location_study.ammonia_coke_oven.unestimated"))
		var shortage := site_shortage_text(item)
		return shortage if not shortage.is_empty() else str(TranslationServer.translate("location_study.ammonia_synthesis.unestimated"))
	if bool(stage.get("ammonia_coal", false)):
		if str(stage.get("unestimated_reason", "")) == "coke":
			return str(TranslationServer.translate("location_study.ammonia_coal.unestimated"))
		return site_shortage_text(item)
	return str(TranslationServer.translate("location_study.ammonia_synthesis.unestimated"))

## HP1f-1.1: why a point lacks its own water, road or ground.
static func site_shortage_text(item: Dictionary) -> String:
	match str(item.get("site_shortage", "")):
		"water":
			return str(TranslationServer.translate("location_study.ammonia_coal.no_water")) % Bar.grouped("%.0f" % float(item.get("water_t_per_day", 0.0)))
		"road":
			return str(TranslationServer.translate("location_study.ammonia_coal.no_road"))
		"no_place":
			return str(TranslationServer.translate("location_study.ammonia_coal.no_place"))
		"no_coke_ovens":
			return str(TranslationServer.translate("location_study.ammonia_coke_oven.unestimated"))
	return ""

## HP1f-1.1: the coal comparison's works at one tonne a day: the gas's
## source, its power house (an electric drive's), its coke and boiler coal,
## its size, conditions and drive.
static func coal_ammonia_design_text(item: Dictionary) -> String:
	var design: Dictionary = item.get("ammonia", {})
	var t := func(key: String) -> String: return str(TranslationServer.translate(key))
	var lines := PackedStringArray()
	lines.append("%s %s" % [t.call("works.ammonia.source"), t.call("works.ammonia.source.coal")])
	var power: Variant = item.get("power")
	if power is Dictionary:
		lines.append("%s · %s" % [WorksPanel.engine_name(str(power.engine)), t.call("works.power.rating") % str(int(power.rated_kw))])
		lines.append(t.call("location_study.ammonia_synthesis.dc_line") % ("%.2f" % float(item.get("dc_mwh_per_t", 0.0))))
		if item.get("head_m") != null:
			lines.append(t.call("works.power.head_line") % ["%.1f" % float(item.head_m), "%.3f" % float(item.get("flow_m3_s", 0.0))])
	lines.append(t.call("works.ammonia.rate") % Bar.mass_number(float(design.get("kg_per_day", 0.0))))
	lines.append(t.call("works.ammonia.coke_line") % WorksPanel.tonnes(float(design.get("coke_t_per_day", 0.0))))
	lines.append(t.call("works.ammonia.steam_coal_line") % WorksPanel.tonnes(float(design.get("steam_coal_t_per_day", 0.0))))
	lines.append("%s · %s" % [t.call("works.ammonia.pressure") % str(int(design.get("pressure_atm", 0))), t.call("works.ammonia.temperature") % int(design.get("bed_c", 0))])
	lines.append("%s %s" % [t.call("works.ammonia.drive"), t.call(WorksPanel.DRIVE_KEYS[str(design.get("drive", "steam"))])])
	return "\n".join(lines)

## HP1f-2.1: the coke-oven gas comparison's works at one tonne a day: the
## gas's source, its nitrogen's, its power house, the gas taken and what it
## gives, its size, conditions and drive.
static func coke_oven_ammonia_design_text(item: Dictionary) -> String:
	var design: Dictionary = item.get("ammonia", {})
	var t := func(key: String) -> String: return str(TranslationServer.translate(key))
	var lines := PackedStringArray()
	lines.append("%s %s" % [t.call("works.ammonia.source"), t.call("works.ammonia.source.coke_oven_gas")])
	lines.append("%s %s" % [t.call("works.ammonia.nitrogen"), t.call("works.ammonia.nitrogen.air_separation")])
	var power: Variant = item.get("power")
	if power is Dictionary:
		lines.append("%s · %s" % [WorksPanel.engine_name(str(power.engine)), t.call("works.power.rating") % str(int(power.rated_kw))])
		lines.append(t.call("location_study.ammonia_synthesis.dc_line") % ("%.2f" % float(item.get("dc_mwh_per_t", 0.0))))
		if item.get("head_m") != null:
			lines.append(t.call("works.power.head_line") % ["%.1f" % float(item.head_m), "%.3f" % float(item.get("flow_m3_s", 0.0))])
	lines.append(t.call("works.ammonia.rate") % Bar.mass_number(float(design.get("kg_per_day", 0.0))))
	lines.append(t.call("works.ammonia.coke_gas_line") % Bar.grouped("%d" % roundi(float(design.get("gas_m3_per_day", 0.0)))))
	lines.append(t.call("works.ammonia.returned_gas_line") % Bar.grouped("%d" % roundi(float(design.get("returned_gas_m3_per_day", 0.0)))))
	lines.append(t.call("works.ammonia.liquid_oxygen_line") % Bar.mass_number(float(design.get("liquid_oxygen_kg_per_day", 0.0))))
	lines.append(t.call("works.ammonia.ethylene_line") % Bar.mass_number(float(design.get("ethylene_kg_per_day", 0.0))))
	lines.append(t.call("works.ammonia.separation_power_line") % ("%.1f" % float(design.get("separation_kw", 0.0))))
	lines.append(t.call("works.ammonia.steam_coal_line") % WorksPanel.tonnes(float(design.get("steam_coal_t_per_day", 0.0))))
	lines.append("%s · %s" % [t.call("works.ammonia.pressure") % str(int(design.get("pressure_atm", 0))), t.call("works.ammonia.temperature") % int(design.get("bed_c", 0))])
	lines.append("%s %s" % [t.call("works.ammonia.drive"), t.call(WorksPanel.DRIVE_KEYS[str(design.get("drive", "steam"))])])
	return "\n".join(lines)

## HP1d: the estimate's engine, cells, chamber and direct current per tonne of
## ammonia (as the electrolysis works'), then the ammonia works' size,
## conditions and drive, in the build forms' words.
static func ammonia_design_text(item: Dictionary) -> String:
	var power: Variant = item.get("power")
	var cells: Variant = item.get("cells")
	var design: Variant = item.get("ammonia")
	if design is Dictionary and str((design as Dictionary).get("source", "")) == "coal": return coal_ammonia_design_text(item)
	if design is Dictionary and str((design as Dictionary).get("source", "")) == "coke_oven_gas": return coke_oven_ammonia_design_text(item)
	if not power is Dictionary or not cells is Dictionary or not design is Dictionary: return ""
	var t := func(key: String) -> String: return str(TranslationServer.translate(key))
	var lines := PackedStringArray()
	lines.append("%s · %s" % [WorksPanel.engine_name(str(power.engine)), t.call("works.power.rating") % str(int(power.rated_kw))])
	lines.append("%s · %s %s" % [t.call("works.elec.cells") % int(cells.cells), t.call("works.elec.anode"), t.call(WorksPanel.ANODE_KEYS[str(cells.anode)])])
	lines.append(t.call("works.elec.draw") % ("%.2f" % float(cells.draw_mol_per_l)))
	lines.append("%s %s" % [t.call("works.elec.finish"), t.call(WorksPanel.FINISH_KEYS[str(cells.finish)])])
	lines.append(t.call("works.chamber.floor") % Bar.grouped(str(int(item.get("chamber_floor_m2", 0)))))
	lines.append(t.call("location_study.ammonia_synthesis.dc_line") % ("%.2f" % float(item.get("dc_mwh_per_t", 0.0))))
	if item.get("head_m") != null:
		lines.append(t.call("works.power.head_line") % ["%.1f" % float(item.head_m), "%.3f" % float(item.get("flow_m3_s", 0.0))])
	lines.append(t.call("works.ammonia.rate") % Bar.mass_number(float(design.kg_per_day)))
	lines.append("%s · %s" % [t.call("works.ammonia.pressure") % str(int(design.pressure_atm)), t.call("works.ammonia.temperature") % int(design.bed_c)])
	lines.append("%s %s" % [t.call("works.ammonia.drive"), t.call(WorksPanel.DRIVE_KEYS[str(design.drive)])])
	return "\n".join(lines)

## HP1e-2: 「硝酸 1 t あたり（純分）」, then the compared works' method, size
## and towers, in the build form's words.
static func nitric_design_text(item: Dictionary) -> String:
	var design: Variant = item.get("nitric")
	if not design is Dictionary: return ""
	var t := func(key: String) -> String: return str(TranslationServer.translate(key))
	var lines := PackedStringArray([t.call("location_study.nitric.per_t")])
	lines.append("%s %s" % [t.call("works.nitric.method"), t.call(WorksPanel.NITRIC_METHOD_KEYS[str(design.method)])])
	lines.append(t.call("works.nitric.rate") % Bar.mass_number(float(design.kg_per_day)))
	lines.append("%s · %s" % [t.call("works.nitric.towers") % int(design.towers), t.call("works.nitric.water") % int(design.water_c)])
	return "\n".join(lines)

## PET1d 「灯りの油（製油所）」 and PET1e 「灯りの油（製油所・分解）」.
static func lamp_oil_route(code: Variant) -> bool:
	return str(code).begins_with("petroleum_lamp_oil")


## ORG1f-2: why the dye comparison has no cost at `item`'s point: no source of
## tar, or the point's own water, road or ground (HP1f-1.1's sentences).
static func dyestuff_unestimated_text(stage: Dictionary, item: Dictionary) -> String:
	if str(stage.get("unestimated_reason", "")) == "no_tar_source":
		return str(TranslationServer.translate("location_study.dyestuff.unestimated"))
	return site_shortage_text(item)


## ORG1f-2: 「アリザリン 1 kg あたり（色素）」, the compared works' size in the
## build form's words, and the crude's haul.
static func dyestuff_design_text(item: Dictionary) -> String:
	var t := func(key: String) -> String: return str(TranslationServer.translate(key))
	return "\n".join(PackedStringArray([t.call("location_study.dyestuff.per_kg"), t.call("works.alizarin.rate") % Bar.mass_number(float(item.get("kg_per_day", 0.0))), t.call("location_study.dyestuff.note_crude")]))


## PET1d: why a petroleum comparison has no cost.
static func petroleum_unestimated_text(stage: Dictionary, item: Dictionary) -> String:
	if str(stage.get("unestimated_reason", "")) == "no_coal":
		return str(TranslationServer.translate("location_study.petroleum.unestimated_coal"))
	if str(stage.get("unestimated_reason", "")) == "no_cracking_record":
		return str(TranslationServer.translate("location_study.petroleum.unestimated_cracking"))
	var key := "location_study.petroleum.unestimated_crude" if lamp_oil_route(item.get("route", "")) else "location_study.petroleum.unestimated_rock"
	return str(TranslationServer.translate(key))


## MET3S: why a lead comparison has no cost at a point (the slag, or the
## analysis not yet made).
static func lead_works_unestimated_text(item: Dictionary) -> String:
	if str(item.get("route", "")) == SILVER_ROUTE or str(item.get("lead_reason", "")).begins_with("location_study.silver_bullion."):
		return str(TranslationServer.translate("location_study.silver_bullion.no_coal" if str(item.get("lead_reason", "")).ends_with(".no_coal") else "location_study.silver_bullion.not_assayed"))
	if str(item.get("lead_reason", "")).ends_with(".flux_out_of_reach"): return str(TranslationServer.translate("location_study.lead.unestimated_slag"))
	return str(TranslationServer.translate("location_study.lead.unestimated_analysis"))


## MET3S: the compared works' charge, the notes its estimate carries (the
## works' own, the cinder's), per tonne of the bullion's lead.
static func lead_works_design_text(stage: Dictionary, item: Dictionary) -> String:
	var design: Variant = item.get("lead_works")
	if not design is Dictionary: return ""
	var t := func(key: String) -> String: return str(TranslationServer.translate(key))
	var text: String = t.call("location_study.silver_bullion.per_kg" if bool(stage.get("silver", false)) else "location_study.lead.per_t")
	var note := str(stage.get("lead_works_note", ""))
	if LEAD_NOTE_KEYS.has(note): text += "\n" + t.call(note)
	for key: Variant in design.get("notes", []):
		if LEAD_NOTE_KEYS.has(str(key)): text += "\n" + t.call(str(key))
	if bool(stage.get("silver", false)):
		if design.get("break_even_g_per_t") != null: text += "\n" + str(t.call("location_study.silver_bullion.break_even")) % ("%.0f" % float(design.break_even_g_per_t))
		var used: Variant = stage.get("silver_assay")
		if used is Dictionary: text += "\n" + str(t.call("location_study.silver_bullion.assay_used")) % ("%.2f" % float((used as Dictionary).get("percent", 0.0)))
	return text


## MET2S-2: why a copper comparison has no cost at a point (the planet's reason key, else the
## comparison's own: no surveyed ore, coal or flux).
static func copper_works_unestimated_text(stage: Dictionary, item: Dictionary) -> String:
	var reason := str(item.get("copper_reason", ""))
	if reason.is_empty(): reason = str(stage.get("copper_reason", ""))
	if COPPER_REASON_KEYS.has(reason): return str(TranslationServer.translate(COPPER_REASON_KEYS[reason]))
	return str(TranslationServer.translate("location_study.copper.unestimated_analysis"))


## MET2S-2: the compared works' unit and the notes its estimate carries (the comparison's own,
## the cinder's), per tonne of its product.
static func copper_works_design_text(stage: Dictionary, item: Dictionary) -> String:
	var design: Variant = item.get("copper_works")
	if not design is Dictionary: return ""
	var t := func(key: String) -> String: return str(TranslationServer.translate(key))
	var text: String = t.call(COPPER_PER_T_KEYS[str(stage.get("copper_route", "wet_copper_works"))])
	var note := str(stage.get("copper_note", ""))
	if COPPER_NOTE_KEYS.has(note): text += "\n" + t.call(note)
	for key: Variant in design.get("notes", []):
		if COPPER_NOTE_KEYS.has(str(key)): text += "\n" + t.call(str(key))
	return text


## POLY1e: why a rubber comparison has no cost: no surveyed coal, or no way
## from the port.
static func rubber_unestimated_text(stage: Dictionary) -> String:
	if str(stage.get("unestimated_reason", "")) == "no_coal": return str(TranslationServer.translate("location_study.rubber.unestimated_coal"))
	return str(TranslationServer.translate("location_study.rubber.unestimated_port"))


## POLY1e: 「ゴム製品 1 t あたり」, the compared works' size, what the haul is
## made of and the days the port's rubber travels from another region.
static func rubber_design_text(item: Dictionary) -> String:
	var design: Variant = item.get("rubber")
	if not design is Dictionary: return ""
	var t := func(key: String) -> String: return str(TranslationServer.translate(key))
	var text: String = t.call("location_study.rubber.per_t")
	text += "\n" + t.call("works.rubber.rate") % Bar.mass_number(float(design.kg_per_day))
	text += "\n" + t.call("location_study.rubber.note")
	if int(item.get("transit_days", 0)) > 0: text += "\n" + t.call("location_study.petroleum.transit_days") % int(item.transit_days)
	return text


## POLY1c-3: why a resin comparison has no cost (a missing road has no text of
## its own: the study's own legend stands).
static func resin_unestimated_text(stage: Dictionary, item: Dictionary) -> String:
	var key := ""
	match str(item.get("route", "")):
		"resin_methanol":
			key = {"no_coal": "location_study.resin.unestimated_coal", "no_wood": "location_study.resin.unestimated_wood"}.get(str(stage.get("unestimated_reason", "")), "")
		"resin_phenol":
			key = "location_study.resin.unestimated_tar" if str(stage.get("unestimated_reason", "")) == "no_tar_source" else ""
		"resin_casein":
			key = {"no_formalin_source": "location_study.resin.unestimated_formalin", "no_milk_supply": "location_study.resin.unestimated_milk"}.get(str(stage.get("unestimated_reason", "")), "")
	return str(TranslationServer.translate(key)) if not key.is_empty() else ""


## POLY1c-3: 「メタノール 1 t あたり」「フェノール 1 t あたり」「カゼイン樹脂 1 t あたり」 and
## the compared works' size.
static func resin_design_text(item: Dictionary) -> String:
	var design: Variant = item.get("resin")
	if not design is Dictionary: return ""
	var t := func(key: String) -> String: return str(TranslationServer.translate(key))
	var route := str(item.get("route", "")).trim_prefix("resin_")
	var text: String = t.call(RESIN_PER_T_KEYS[route])
	var kg := float(design.kg_per_day)
	if route == "methanol":
		text += "\n" + t.call("works.resin.rate.wood_distillery") % WorksPanel.tonnes(kg / 1000.0)
	else:
		text += "\n" + t.call("works.resin.rate." + ("synthetic_phenol_works" if route == "phenol" else "casein_plastic_works")) % Bar.mass_number(kg)
	return text


## FERM1-3: why a fermentation comparison has no cost.
static func ferm_unestimated_text(stage: Dictionary, item: Dictionary) -> String:
	var key := ""
	match str(item.get("route", "")):
		"ferm_ethanol":
			key = "location_study.ferm.unestimated_ethanol" if str(stage.get("unestimated_reason", "")) == "no_crop_supply" else ""
		"ferm_acetic":
			key = "location_study.ferm.unestimated_acetic" if str(stage.get("unestimated_reason", "")) == "no_spirit_source" else ""
		"ferm_salicylic":
			key = "location_study.ferm.unestimated_salicylic" if str(stage.get("unestimated_reason", "")) == "no_phenol_source" else ""
		"ferm_sugar":
			key = "location_study.ferm.unestimated_sugar" if str(stage.get("unestimated_reason", "")) == "no_syrup_source" else ""
	return str(TranslationServer.translate(key)) if not key.is_empty() else ""


## FERM1-3: 「エタノール 1 t あたり」「酢酸 1 t あたり」 and the compared works' size.
static func ferm_design_text(item: Dictionary) -> String:
	var design: Variant = item.get("resin")
	if not design is Dictionary: return ""
	var t := func(key: String) -> String: return str(TranslationServer.translate(key))
	var route := str(item.get("route", "")).trim_prefix("ferm_")
	var text: String = t.call(FERM_PER_T_KEYS[route])
	var kg := float(design.kg_per_day)
	text += "\n" + t.call("works.ferm.rate." + {"ethanol": "alcohol_distillery", "acetic": "vinegar_works"}[route]) % Bar.mass_number(kg) if route in ["ethanol", "acetic"] else t.call("works.ferm2.rate." + ("pharma_works" if route == "salicylic" else "sugar_refinery")) % Bar.mass_number(kg)
	return text


## POLY1d-3: why a cellulose comparison has no cost: the study's own wood or
## coal, else the point's own water, road or ground (HP1f-1.1's sentences).
static func cellulose_unestimated_text(stage: Dictionary, item: Dictionary) -> String:
	var shortage := site_shortage_text(item)
	if not shortage.is_empty(): return shortage
	var key: String = {"no_wood": "location_study.cellulose.unestimated_wood", "no_coal": "location_study.cellulose.unestimated_coal"}.get(str(stage.get("unestimated_reason", "")), "")
	return str(TranslationServer.translate(key)) if not key.is_empty() else ""


## POLY1d-3: 「レーヨン 1 t あたり」, the compared works' size, where the carbon
## disulfide is made, and the wheel.
static func cellulose_design_text(item: Dictionary) -> String:
	var design: Variant = item.get("cellulose")
	if not design is Dictionary: return ""
	var t := func(key: String) -> String: return str(TranslationServer.translate(key))
	var code := str(item.get("route", ""))
	var text: String = t.call("location_study.cellulose.per_t")
	var viscose := code.begins_with("cellulose_viscose")
	text += "\n" + t.call("works.cellulose.rate.viscose_works" if viscose else "works.cellulose.rate.cuprammonium_works") % Bar.mass_number(float(design.get("product_kg_per_day", 0.0)))
	if design.get("cs2_route") != null:
		text += "\n" + t.call("location_study.cellulose.cs2_route") % t.call("works.cellulose.route." + str(design.cs2_route))
	if bool(design.get("uses_water_wheel", false)):
		text += "\n" + t.call("location_study.cellulose.water_wheel")
	return text


## PET1d: 「灯油 1 t あたり」「粗油 1 t あたり」 and the compared works' size;
## PET1d-2.1: that other regions' crude is among the sources.
static func petroleum_design_text(item: Dictionary) -> String:
	var design: Variant = item.get("petroleum")
	if not design is Dictionary: return ""
	var t := func(key: String) -> String: return str(TranslationServer.translate(key))
	var lamp := lamp_oil_route(item.get("route", ""))
	var per: String = t.call("location_study.petroleum.per_t_lamp_oil" if lamp else "location_study.petroleum.per_t_shale_oil")
	var rate: String = t.call("works.refinery.rate" if lamp else "works.retort.rate")
	var text := per + "\n" + rate % WorksPanel.tonnes(float(design.t_per_day))
	if lamp and bool(item.get("other_regions", false)): text += "\n" + t.call("location_study.petroleum.note_other_regions")
	# PET1e: the days this site's crude travels from another region.
	if lamp and int(item.get("transit_days", 0)) > 0: text += "\n" + t.call("location_study.petroleum.transit_days") % int(item.transit_days)
	return text


## LOC1: `text`, and the 「？」 item when a site of `stage` has the ammonia
## process without a recorded recovery.
func _unestimated_legend(stage: Dictionary, text: String) -> String:
	var item := tr("location_study.render_stage.legend_unestimated")
	if text == item: return text
	for candidate: Dictionary in stage.get("candidates", []):
		if not candidate.get("unestimated_routes", []).is_empty(): return text + "\n" + item
	return text

## LOC1: under the total, the ammonia process's recovery: the recorded
## estimate its costs use (「アンモニアの回収率（あなたの記録からの推定）：…」),
## or, without one, why it has no cost. Nothing for the sulfate process alone.
## Why a point of a powered study has no cost: today's river too low for the
## wheel, or the study's own want of survey.
static func power_unestimated_key(item: Dictionary, survey_key: String) -> String:
	return "location_study.wheel.low_water" if bool(item.get("low_water", false)) else survey_key


func _render_recovery_note(stage: Dictionary, item: Dictionary) -> void:
	recovery_note.text = ""
	limit_note.visible = false
	brine_note.text = ""
	brine_note.visible = false
	var estimate: Variant = stage.get("recovery_estimate_text")
	var lead := bool(stage.get("lead", false))
	var sw := bool(stage.get("saltworks", false))
	if bool(stage.get("nuc", false)) or bool(stage.get("aluminium", false)):
		# NUC1S / ELEC4S: why there is no cost.
		if not item.is_empty() and item.get("unestimated", false):
			recovery_note.text = tr(power_unestimated_key(item, "location_study.nuc.unestimated" if bool(stage.get("nuc", false)) else "location_study.al.unestimated"))
		# ECON4e: what the player makes themselves past the merchants' yearly limit (none from an older save).
		elif not item.is_empty() and bool(stage.get("aluminium", false)) and item.get("aluminium") is Dictionary:
			var own: Dictionary = item.aluminium.get("own_kg_per_year", {})
			var own_lines := PackedStringArray()
			for ware: String in own:
				own_lines.append("%s %s" % [WorksPanel.item_name(ware), tr("location_study.aluminium.own_kg_per_year") % Bar.mass_number(float(own[ware]))])
			recovery_note.text = "\n".join(own_lines)
		recovery_note.visible = not recovery_note.text.is_empty()
		return
	if bool(stage.get("caustic", false)):
		# ELEC2d: why there is no cost, or the historical direct current.
		if not item.is_empty():
			if item.get("unestimated", false):
				recovery_note.text = tr(power_unestimated_key(item, "location_study.caustic.unestimated"))
			else:
				var lines := PackedStringArray([tr("location_study.caustic.note_history")])
				if item.get("historical_low_per_t") != null and item.get("historical_high_per_t") != null:
					lines.append(tr("location_study.caustic.history_line") % [whole_silver(float(item.historical_low_per_t)), whole_silver(float(item.historical_high_per_t))])
				recovery_note.text = "\n".join(lines)
		recovery_note.visible = not recovery_note.text.is_empty()
		return
	if bool(stage.get("silicon", false)):
		# ADV1S: why there is no cost, or what favours a site.
		if not item.is_empty():
			recovery_note.text = tr(power_unestimated_key(item, "location_study.silicon.unestimated") if item.get("unestimated", false) else "location_study.silicon.note")
		recovery_note.visible = not recovery_note.text.is_empty()
		return
	if bool(stage.get("resin", false)):
		# POLY1c-3: why there is no cost.
		if not item.is_empty() and item.get("unestimated", false):
			recovery_note.text = resin_unestimated_text(stage, item)
		recovery_note.visible = not recovery_note.text.is_empty()
		return
	if bool(stage.get("ferm", false)):
		# FERM1-3: why there is no cost.
		if not item.is_empty() and item.get("unestimated", false):
			recovery_note.text = ferm_unestimated_text(stage, item)
		recovery_note.visible = not recovery_note.text.is_empty()
		return
	if bool(stage.get("cellulose", false)):
		# POLY1d-3: why there is no cost.
		if not item.is_empty() and item.get("unestimated", false):
			recovery_note.text = cellulose_unestimated_text(stage, item)
		recovery_note.visible = not recovery_note.text.is_empty()
		return
	if bool(stage.get("copper_works", false)):
		# MET2S-2: why there is no cost.
		if not item.is_empty() and item.get("unestimated", false):
			recovery_note.text = copper_works_unestimated_text(stage, item)
		recovery_note.visible = not recovery_note.text.is_empty()
		return
	if bool(stage.get("lead_works", false)):
		# MET3S: why there is no cost.
		if not item.is_empty() and item.get("unestimated", false):
			recovery_note.text = lead_works_unestimated_text(item)
		recovery_note.visible = not recovery_note.text.is_empty()
		return
	if bool(stage.get("rubber", false)):
		# POLY1e: why there is no cost.
		if not item.is_empty() and item.get("unestimated", false):
			recovery_note.text = rubber_unestimated_text(stage)
		recovery_note.visible = not recovery_note.text.is_empty()
		return
	if bool(stage.get("petroleum", false)):
		# PET1d: why there is no cost.
		if not item.is_empty() and item.get("unestimated", false):
			recovery_note.text = petroleum_unestimated_text(stage, item)
		recovery_note.visible = not recovery_note.text.is_empty()
		return
	if bool(stage.get("dyestuff", false)):
		# ORG1f-2: why there is no cost.
		if not item.is_empty() and item.get("unestimated", false):
			recovery_note.text = dyestuff_unestimated_text(stage, item)
		recovery_note.visible = not recovery_note.text.is_empty()
		return
	if bool(stage.get("nitric", false)):
		# HP1e-2: why there is no cost.
		if not item.is_empty() and item.get("unestimated", false):
			recovery_note.text = tr("location_study.nitric.unestimated")
		recovery_note.visible = not recovery_note.text.is_empty()
		return
	if bool(stage.get("ammonia", false)):
		# HP1d: why there is no cost.
		if not item.is_empty() and item.get("unestimated", false):
			recovery_note.text = ammonia_unestimated_text(stage, item)
		# HP1f-2.1: the air separation's power is counted in the power house's fuel.
		elif not item.is_empty() and bool(stage.get("ammonia_coke_oven", false)):
			recovery_note.text = tr("location_study.ammonia_coke_oven.note_separation_power")
		recovery_note.visible = not recovery_note.text.is_empty()
		return
	if bool(stage.get("iron", false)):
		# MET1d-3: why there is no cost, or what the estimate assumes;
		# CER1d.1: the glass and lime comparisons' texts; FAT1d: soap water & feedstock note; ACID2d-2: fertilizer note.
		if not item.is_empty() and bool(stage.get("fertilizer", false)):
			if item.get("unestimated", false):
				recovery_note.text = fertilizer_unestimated_text(stage, item)
			else:
				var base_note := tr("location_study.superphosphate.note") if str(item.get("route", "")) == "superphosphate" else tr("location_study.ammonium_sulfate.note")
				var feed_t := float(stage.get("default_feed_t_per_day", 3.6 if str(item.get("route", "")) == "superphosphate" else 5.0))
				recovery_note.text = base_note + "\n" + (tr("location_study.fertilizer.pilot_scale_note") % ("%.1f" % feed_t))
		elif not item.is_empty() and bool(stage.get("soap", false)):
			recovery_note.text = tr("location_study.soap.unestimated_water") if item.get("unestimated", false) else tr("location_study.soap.feedstock_note")
		elif not item.is_empty() and bool(stage.get("kiln", false)):
			recovery_note.text = kiln_unestimated_text(item) if item.get("unestimated", false) else kiln_note(item)
		elif not item.is_empty():
			recovery_note.text = tr("location_study.iron.unestimated") if item.get("unestimated", false) else tr("location_study.iron.quartz_note")
		recovery_note.visible = not recovery_note.text.is_empty()
		return
	if lead:
		# CH1c-2: the estimate the lead chamber's costs use, or why none.
		if not item.is_empty():
			recovery_note.text = lead_prediction_text(stage.get("prediction", {}))
			# CH1c-2.1: costed at the limit of the chosen conditions (as the
			# ammonia process's note below).
			limit_note.text = tr("location_study.render_stage.above_operating_limit_lead")
			limit_note.visible = item.has("total_cost_per_t") and bool(stage.get("above_operating_limit", false))
	elif sw:
		if stage.get("unestimated", false) and not item.is_empty():
			recovery_note.text = tr("RUST_INDUSTRY_SALTWORKS_BRINE_UNESTIMATED")
	elif stage.get("unestimated", false) and (item.get("unestimated", false) or not item.get("unestimated_routes", []).is_empty()):
		recovery_note.text = unestimated_text(stage)
	elif str(item.get("route", "")) == "solvay" and item.has("total_cost_per_t") and estimate != null:
		recovery_note.text = tr("location_study.render_stage.recovery_estimate") % str(estimate)
		# LOC1 6 章 3: costed at the limit of the chosen conditions; R3c: a
		# recorded limestone outside the pre-heater's range, at its end.
		var limits := PackedStringArray()
		if bool(stage.get("above_operating_limit", false)): limits.append(tr("location_study.render_stage.above_operating_limit"))
		if bool(stage.get("limestone_outside_range", false)): limits.append(tr("location_study.render_stage.limestone_outside_range"))
		limit_note.text = "\n".join(limits)
		limit_note.visible = not limits.is_empty()
	recovery_note.visible = not recovery_note.text.is_empty()
	if not lead and (sw or str(item.get("route", "")) == "solvay") and item.has("total_cost_per_t") and stage.get("brine_analysis_day") != null:
		brine_note.text = tr("location_study.render_stage.brine_analysis_note") % int(stage.brine_analysis_day)
		brine_note.visible = true

## LOC1/R3c/LOC2: why the ammonia process has no cost: recovery, pre-heater
## limestone, and/or raw brine analysis not measured yet.
static func unestimated_text(stage: Dictionary) -> String:
	var missing: Array = stage.get("missing_estimates", [])
	var lines := PackedStringArray()
	if missing.has("recovery") or missing.is_empty(): lines.append(str(TranslationServer.translate("location_study.render_stage.unestimated")))
	if missing.has("limestone"): lines.append(str(TranslationServer.translate("location_study.render_stage.unestimated_limestone")))
	if missing.has("brine"): lines.append(str(TranslationServer.translate("location_study.render_stage.unestimated_brine")))
	return "\n".join(lines)

## P4a: amounts of silver on this screen are whole numbers with digit groups
## (「1,738 銀/t」); `signed` keeps the sign of a difference (「+12」).
static func whole_silver(value: float, signed: bool = false) -> String:
	return Bar.grouped(str(roundi(value)), signed)

func _route_name(item: Dictionary) -> String:
	var code: Variant = item.get("route", View.value(route))
	if code == "saltworks": return tr("RUST_INDUSTRY_ROUTE_SALTWORKS")
	if code == "iron_charcoal": return tr("location_study.build_controls.iron_charcoal")
	if code == "iron_coke": return tr("location_study.build_controls.iron_coke")
	if code == "glass": return tr("location_study.build_controls.glass")
	if code == "lime": return tr("location_study.build_controls.lime")
	if code == "soap": return tr("location_study.build_controls.soap")
	if code == "caustic_soda": return tr("location_study.build_controls.caustic_soda")
	if code == "silicon_metal": return tr("location_study.build_controls.silicon_metal")
	if code == "ammonia_synthesis": return tr("location_study.build_controls.ammonia_synthesis")
	if code == "ammonia_coal": return tr("location_study.build_controls.ammonia_coal")
	if code == "ammonia_coke_oven": return tr("location_study.build_controls.ammonia_coke_oven")
	if code == "nitric_retort": return tr("location_study.build_controls.nitric_retort")
	if code == "nitric_oxidation": return tr("location_study.build_controls.nitric_oxidation")
	if code == "petroleum_lamp_oil": return tr("location_study.build_controls.petroleum_lamp_oil")
	if code == "petroleum_lamp_oil_cracking": return tr("location_study.build_controls.petroleum_lamp_oil_cracking")
	if code == "petroleum_shale_oil": return tr("location_study.build_controls.petroleum_shale_oil")
	if code == "dyestuff": return tr("location_study.build_controls.dyestuff")
	if code == "rubber_goods": return tr("location_study.build_controls.rubber_goods")
	if LEAD_WORKS_ROUTE_KEYS.has(code): return tr(LEAD_WORKS_ROUTE_KEYS[code])
	if COPPER_WORKS_ROUTE_KEYS.has(code): return tr(COPPER_WORKS_ROUTE_KEYS[code])
	if RESIN_ROUTE_KEYS.has(code): return tr(RESIN_ROUTE_KEYS[code])
	if FERM_ROUTE_KEYS.has(code): return tr(FERM_ROUTE_KEYS[code])
	if NUC_ROUTE_KEYS.has(code): return tr(NUC_ROUTE_KEYS[code])
	if code == "aluminium": return tr("works.item.aluminium")
	if CELLULOSE_ROUTE_KEYS.has(code): return tr(CELLULOSE_ROUTE_KEYS[code])
	if code == "superphosphate": return tr("location_study.build_controls.superphosphate")
	if code == "ammonium_sulfate": return tr("location_study.build_controls.ammonium_sulfate")
	if code == "lead_chamber": return tr("RUST_INDUSTRY_ROUTE_LEAD_CHAMBER")
	return tr("location_study.build_controls.text_2") if code == "leblanc" else tr("location_study.build_controls.text_3")

## TXT5: a candidate's place as 「東 %.2f km・南 %.2f km」 (not its number).
func _place_text(item: Dictionary) -> String:
	return tr("location_study.construction_text.coordinates") % [float(item.get("x_m", 0.0)) / 1000.0, float(item.get("z_m", 0.0)) / 1000.0]


func _render_comparison() -> void:
	var before: Dictionary = result.get("before",{}).get("best",{}) if result.get("before",{}).get("best") != null else {}
	var after: Dictionary = result.get("after",{}).get("best",{}) if result.get("after",{}).get("best") != null else {}
	if before.is_empty() or after.is_empty():
		comparison.text = tr("location_study.render_comparison.comparison_text")
	else:
		comparison.text = tr("location_study.dyestuff.comparison" if bool(before.get("unit_kg", false)) else "location_study.render_comparison.comparison_text_2") % [_place_text(before),_place_text(after),_route_name(before),_route_name(after),whole_silver(float(before.total_cost_per_t)),whole_silver(float(after.total_cost_per_t)),whole_silver(float(after.total_cost_per_t)-float(before.total_cost_per_t), true)]
	explanation.text = str(result.get("explanation",tr("location_study.render_comparison.text")))

func _render_branches() -> void:
	var items: Array = result.get("break_even",[])
	price_chart.set_sensitivity(items,price.value)
	var lines := PackedStringArray()
	for item: Dictionary in items:
		var threshold: Variant = item.get("ammonia_price_per_kg")
		# P4b: the recorded estimate only (R2), never the model's or the M12c
		# recovery; without one the row does not state a recovery.
		var recovery: Variant = item.get("recovery_estimate_text")
		if recovery == null:
			lines.append(tr("location_study.render_branches.unmeasured"))
			continue
		var threshold_text := whole_silver(float(threshold)) if threshold != null else ("？" if item.get("unestimated", false) else tr("location_study.render_branches.text_2"))
		lines.append(tr("location_study.render_branches.text") % [str(recovery), threshold_text])
	if lines.is_empty(): lines.append(tr("location_study.render_branches.text_3"))
	lines.append(tr("location_study.render_branches.text_4"))
	branches.text = "\n".join(lines)

func _show_error(value: Dictionary) -> void:
	status.text = str(value.get("error",{}).get("message",tr("location_study.show_error.text")))
	status.theme_type_variation = "DangerLabel"

func _material_name(key: String) -> String:
	return str({"salt":tr("location_study.material_name.salt"),"brine":tr("location_study.material_name.brine"),"limestone":tr("location_study.material_name.limestone"),"fuel_carbon":tr("location_study.material_name.fuel_carbon"),"reducing_carbon":tr("location_study.material_name.reducing_carbon"),"sulfur":tr("location_study.material_name.sulfur"),"ammonia":tr("location_study.material_name.ammonia"),"water":tr("location_study.material_name.water"),"product":tr("location_study.material_name.product"),"sulfuric_acid":tr("location_study.material_name.sulfuric_acid"),"solid_waste":tr("location_study.material_name.solid_waste"),"liquid_waste":tr("location_study.material_name.liquid_waste"),"recovered_acid":tr("location_study.material_name.recovered_acid"),"carbon_dioxide":"CO₂",
		# MET1d-3: the furnace's inputs (the warehouse names).
		"ore":tr("metallurgy_panel.name.ore"),"charcoal":tr("works.item.charcoal"),"coke":tr("works.item.coke"),
		# CER1d: the glassworks' and lime kiln's inputs and products; FAT1d: feedstocks and soap; ACID2d-2: fertilizers.
		"sand":tr("works.item.sand"),"soda_ash":tr("RUST_REGIONAL_MATERIAL_SODA"),"coal":tr("works.kiln_fuel.coal"),"wood":tr("works.item.wood"),"glass":tr("works.item.glass"),"quicklime":tr("works.item.quicklime"),"tallow":tr("works.item.tallow"),"coconut_oil":tr("works.item.coconut_oil"),"soap":tr("works.item.soap"),"phosphate_rock":tr("works.item.phosphate_rock"),"bone_ash":tr("works.item.bone_ash"),"ammonia_liquor":tr("works.item.liquor"),"superphosphate":tr("works.item.superphosphate"),"ammonium_sulfate":tr("works.item.ammonium_sulfate"),
		# ELEC2d: the electrolysis works' products.
		"bleaching_powder":tr("works.item.bleaching_powder"),"caustic_soda":tr("works.item.caustic_soda"),"caustic_liquor":tr("works.item.caustic_liquor"),
		# HP1d: the ammonia works' product.
		"liquid_ammonia":tr("works.item.liquid_ammonia"),
		# HP1e-2: the nitric works' nitre and acid.
		"nitre":tr("works.item.nitre"),"nitric_acid":tr("works.item.nitric_acid"),
		# PET1d: the petroleum comparisons' goods.
		"crude_oil":tr("petroleum_lab.material.crude_oil"),"lamp_oil":tr("works.item.lamp_oil"),"oil_shale":tr("pet.bed.oil_shale"),"retort_oil":tr("works.item.retort_crude_oil"),
		# ORG1f-2: the dye comparison's goods.
		"crude_anthracene":tr("works.item.crude_anthracene"),"alizarin_paste":tr("works.item.alizarin_paste"),"potassium_dichromate":tr("works.item.potassium_dichromate"),"fuming_sulfuric_acid":tr("works.item.fuming_sulfuric_acid"),"potassium_chlorate":tr("works.item.potassium_chlorate"),
		# POLY1e: the rubber works' port rubber and goods.
		"crude_rubber":tr("works.item.crude_rubber"),"rubber_goods":tr("works.item.rubber_goods"),
		# POLY1c-3: the resin comparisons' feeds and chemicals.
		"methanol":tr("works.item.methanol"),"formalin":tr("works.item.formalin"),"skim_milk":tr("works.item.skim_milk"),"tar_light_oil":tr("works.resin.material.light_oil"),"slaked_lime":tr("works.resin.row.slaked_lime_name"),
		# FERM1-3: the fermentation comparisons' grain, ethanol, acetic acid and chalk.
		"ferm_grain":tr("works.item.ferm_grain"),"ethanol":tr("works.item.ethanol"),"acetic_acid":tr("works.item.acetic_acid"),"chalk":tr("works.item.chalk"),
		# POLY1d-3: the cellulose comparisons' inputs (the carbon disulfide's sulfur is sulfur).
		"alumina":tr("works.item.alumina"),"cryolite":tr("works.item.cryolite"),"aluminium_fluoride":tr("works.item.aluminium_fluoride"),"carbon_anode":tr("works.item.carbon_anode"),"aluminium":tr("works.item.aluminium"),
		"cs2_sulfur":tr("location_study.material_name.sulfur"),"rayon_fiber":tr("works.item.rayon_fiber"),
		# ADV1S: the electric furnace's metal.
		"silicon_metal":tr("works.item.silicon_metal")}.get(key,key))

## OPS1: the selected site's water intake choices, quoted for the shown
## method, conditions and design factor.
func _render_intakes(item: Dictionary) -> void:
	_intake_quote = {}
	for control: Control in [intake_title, intake_picker, intake_note]: control.visible = false
	_cancel_intake_quote()
	if item.is_empty() or not SandboxWorkspace.active or works_mode(): return
	# UI3: off the main thread; the investment line says it is calculating.
	if SandboxWorkspace.background_compute:
		_intake_purpose = "intakes"
		_intake_batch = quote_intake_batch(selected_id, capacity_factor)
		return
	_show_intakes(quote_intake(selected_id, capacity_factor))

func _cancel_intake_quote() -> void:
	if _intake_batch != null: _intake_batch.cancel()
	_intake_batch = null

func _poll_intake_quote() -> void:
	if not _intake_batch.poll(): return
	var quote: Dictionary = _intake_batch.chain_result
	_intake_batch = null
	if _intake_purpose == "intakes":
		_show_intakes(quote)
		_render_investment(_intake_quote)
	else:
		_render_investment(quote)

func _show_intakes(quote: Dictionary) -> void:
	if not quote.get("ok", false):
		intake_title.visible = true
		intake_note.text = str(quote.get("error", {}).get("message", ""))
		intake_note.visible = not intake_note.text.is_empty()
		return
	_intake_quote = quote
	if not bool(quote.get("brine_estimated", true)):
		return
	intake_title.visible = true
	fill_intakes(intake_picker, quote)
	intake_picker.visible = intake_picker.item_count > 0
	intake_note.text = intake_warning(quote, intake_picker.selected)
	intake_note.visible = not intake_note.text.is_empty()

## A construction quote with the chosen intake; when that intake is not one
## of this site's choices (another site or design factor), the default.
func quote_intake(candidate: int, factor: float, purification: Variant = null, saltworks_cfg: Variant = null) -> Dictionary:
	var quote := quote_at(candidate, factor, -1, purification, saltworks_cfg)
	if intake_node >= 0 and quote.get("ok", false) and intake_node != _default_node(quote):
		for intake: Dictionary in quote.get("intakes", []):
			if int(intake.node) == intake_node:
				return quote_at(candidate, factor, intake_node, purification, saltworks_cfg)
	return quote

## The construction quote of the shown method at `candidate` (CH1c-2: lead
## chamber; SALT1c: saltworks).
func quote_at(candidate: int, factor: float, intake: int, purification: Variant = null, saltworks_cfg: Variant = null) -> Dictionary:
	return SandboxWorkspace.quote(quote_request(candidate, factor, intake, purification, saltworks_cfg))

## That quote as a request (UI3: `SandboxWorkspace.start_quote`), with the
## conditions read now.
func quote_request(candidate: int, factor: float, intake: int, purification: Variant = null, saltworks_cfg: Variant = null) -> Dictionary:
	if saltworks_mode():
		var cfg: Dictionary = saltworks_cfg if saltworks_cfg is Dictionary else saltworks_conditions()
		return {"kind": "saltworks", "args": [candidate, cfg, factor, intake]}
	if lead_mode(): return {"kind": "lead_chamber", "args": [candidate, lead_conditions(), factor, intake]}
	var method := str(selected().get("route", "leblanc" if View.value(route) == "leblanc" else "solvay"))
	return {"kind": "factory_conditions", "args": [candidate, method, selected_conditions(), factor, intake, purification]}

## UI3: `quote_intake` started off the main thread (a QuoteBatch's chain:
## the conditions are read now).
func quote_intake_batch(candidate: int, factor: float, purification: Variant = null, saltworks_cfg: Variant = null, requests: Array = []) -> RefCounted:
	var defaults := quote_request(candidate, factor, -1, purification, saltworks_cfg)
	var make := func(intake: int) -> Dictionary:
		var request := defaults.duplicate(true)
		request.args[3 if request.kind != "factory_conditions" else 4] = intake
		return request
	var batch: RefCounted = QuoteBatch.new()
	batch.start(make, intake_node, requests)
	return batch

static func _default_purification() -> Dictionary:
	return {
		"method": "lime_soda",
		"lime_stoichiometric_ratio": 1.05,
		"soda_stoichiometric_ratio": 1.05,
		"settling_time_s": 21600.0,
		"dissolved_salt": false,
	}

func select_intake(index: int) -> void:
	intake_node = int(intake_picker.get_item_metadata(index))
	intake_note.text = intake_warning(_intake_quote, index)
	intake_note.visible = not intake_note.text.is_empty()
	if SandboxWorkspace.background_compute:
		_cancel_intake_quote()
		_intake_purpose = "investment"
		_intake_batch = quote_intake_batch(selected_id, capacity_factor)
		_render_investment({})
		return
	_render_investment(quote_intake(selected_id, capacity_factor))

func investment_text(quote: Dictionary) -> String:
	var cost: Variant = quote.get("construction_cost")
	var cost_text := "？" if cost == null else whole_silver(float(cost))
	return tr("location_study.investment.amounts") % [cost_text, whole_silver(float(Bar.read_state(self).get("funds", 0)))]

func _render_investment(quote: Dictionary) -> void:
	# UI3: 「見積もりを計算しています…」 until the quote is calculated.
	if _intake_batch != null:
		investment.visible = SandboxWorkspace.active
		investment.text = tr("location_study.investment.computing")
		investment_warning.visible = false
		return
	investment.visible = SandboxWorkspace.active and quote.get("ok", false) and not works_mode()
	var cost: Variant = quote.get("construction_cost")
	investment_warning.visible = investment.visible and cost != null and int(cost) > int(Bar.read_state(self).get("funds", 0))
	investment.text = investment_text(quote) if investment.visible else ""
	var confirmation_line := find_child("ConstructionInitialInvestment", true, false)
	if confirmation_line != null and construction_quote.get("ok", false):
		confirmation_line.text = investment_text(construction_quote)
		var warning := find_child("ConstructionInvestmentFunds", true, false)
		var c_cost: Variant = construction_quote.get("construction_cost")
		warning.visible = c_cost != null and int(c_cost) > int(Bar.read_state(self).get("funds", 0))

static func _default_node(quote: Dictionary) -> int:
	var intakes: Array = quote.get("intakes", [])
	var index: Variant = quote.get("intake_index")
	return int(intakes[int(index)].node) if index != null and int(index) < intakes.size() else -1

## Fill `picker` with the quote's intakes (nearest first) and select the
## quoted one.
static func fill_intakes(picker: OptionButton, quote: Dictionary) -> void:
	picker.clear()
	var chosen: Variant = quote.get("intake_index")
	for intake: Dictionary in quote.get("intakes", []):
		var index := picker.item_count
		picker.add_item(intake_text(intake))
		picker.set_item_metadata(index, int(intake.node))
		if chosen != null and int(chosen) == index: picker.select(index)

## 「川 東 %.2f km・南 %.2f km（流量 %s m³/日）」.
static func intake_text(intake: Dictionary) -> String:
	var kind := str(TranslationServer.translate(INTAKE_KINDS.get(str(intake.get("kind", "")), "factory_operation.intake.river")))
	var flow_text := Bar.grouped("%.1f" % float(intake.get("flow_m3_per_day", 0.0)))
	return str(TranslationServer.translate("factory_operation.intake.option")) % [kind, float(intake.get("x_m", 0)) / 1000.0, float(intake.get("z_m", 0)) / 1000.0, flow_text]

## The warning under an intake whose flow is under the default ratio of the
## withdrawal (others may draw from it too); "" otherwise.
static func intake_warning(quote: Dictionary, index: int) -> String:
	var intakes: Array = quote.get("intakes", [])
	if index < 0 or index >= intakes.size(): return ""
	var ratio: Variant = intakes[index].get("flow_ratio")
	if ratio == null or float(ratio) >= float(quote.get("intake_default_flow_ratio", 2)): return ""
	return str(TranslationServer.translate("factory_operation.intake.low_flow")) % ("%.1f" % float(ratio))

func _fit_first_factor() -> void:
	if _factor_chosen: return
	capacity_factor = SALTWORKS_FIRST_FACTOR if saltworks_mode() else 1.0
	_factor_chosen = false

func request_construction() -> Dictionary:
	var item := selected()
	if item.is_empty() or computing: return {"ok": false}
	_fit_first_factor()
	var lead := lead_mode()
	var sw := saltworks_mode()
	var method := str(item.get("route", "saltworks" if sw else ("leblanc" if View.value(route) == "leblanc" else "solvay")))
	var solvay_purification := not lead and not sw and method == "solvay"
	var adopted := saltworks_conditions() if sw else (lead_conditions() if lead else selected_conditions())
	var initial_purification: Variant = _default_purification() if solvay_purification else null
	# UI3: in the background the window opens at once and its quotes are
	# calculated off the main thread (「見積もりを計算しています…」).
	var background := SandboxWorkspace.background_compute
	if background:
		construction_quote = {}
	else:
		construction_quote = quote_intake(selected_id, capacity_factor, initial_purification, adopted if sw else null)
		if not construction_quote.get("ok", false):
			_show_error(construction_quote)
			return construction_quote
	var quote := construction_quote
	quote["prediction_text"] = recovery_value.text
	var dialog := ConfirmationDialog.new()
	dialog.name = "FactoryConstructionConfirmation"
	dialog.title = tr("location_study.build_details.button")
	dialog.dialog_autowrap = true
	# CH1c-2 / SALT1c: custom columns for lead-chamber, saltworks and solvay controls.
	dialog.max_size = Vector2i(820, 740) if (lead or sw) else Vector2i(760, 700)
	# Keep dialog_text for accessibility, while the custom column adds a scale
	# selector below the same approved confirmation text.
	dialog.get_label().hide()
	var content_scroll := ScrollContainer.new()
	content_scroll.name = "ConstructionContentScroll"
	content_scroll.custom_minimum_size = Vector2(640, 440) if (solvay_purification or sw) else Vector2(600, 320)
	content_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	dialog.add_child(content_scroll)
	var content := View.column(content_scroll)
	content.custom_minimum_size.x = 592 if (solvay_purification or sw) else 600
	var message := View.label("", "", true)
	content.add_child(message)
	var initial_investment := View.label("", "MutedLabel", true)
	initial_investment.name = "ConstructionInitialInvestment"
	content.add_child(initial_investment)
	var insufficient := View.label(tr("location_study.investment.insufficient"), "WarningLabel", true)
	insufficient.name = "ConstructionInvestmentFunds"
	content.add_child(insufficient)
	message.size_flags_vertical = Control.SIZE_EXPAND_FILL
	var picker := OptionButton.new()
	picker.name = "FactoryCapacity"
	picker.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	content.add_child(picker)
	# The quote request of a design factor (UI3: also started off the main
	# thread).
	var scale_request := func(factor: float, purification_cfg: Variant, sw_cfg: Variant) -> Dictionary:
		if sw: return {"kind": "saltworks", "args": [selected_id, sw_cfg if sw_cfg is Dictionary else adopted, factor, -1]}
		if lead: return {"kind": "lead_chamber", "args": [selected_id, adopted, factor, -1]}
		return {"kind": "factory_conditions", "args": [selected_id, method, adopted, factor, -1, purification_cfg]}
	# `variant_of(factor)`: the factor's quote, or null while it is calculated
	# (the factor alone is shown).
	var fill_scales := func(variant_of: Callable) -> Dictionary:
		var chosen := picker.selected
		picker.clear()
		for factor: float in CAPACITY_FACTORS:
			var found: Variant = variant_of.call(factor)
			if found == null:
				var pending := picker.item_count
				picker.add_item(tr("location_study.request_construction.scale_only") % [str(factor)])
				picker.set_item_metadata(pending, factor)
				if chosen < 0 and is_equal_approx(factor, capacity_factor): picker.select(pending)
				continue
			var variant: Dictionary = found
			if not variant.get("ok", false):
				return variant
			var index := picker.item_count
			if lead: picker.add_item(tr("location_study.request_construction.lead_chamber_scale") % [str(factor), Bar.mass_number(float(variant.sulfur_kg_per_day))])
			else:
				var rated_kg: Variant = variant.get("wet_product_kg_per_day") if sw else variant.get("product_kg_per_day")
				if rated_kg == null: picker.add_item(tr("location_study.request_construction.scale_only") % [str(factor)])
				else: picker.add_item(tr("location_study.request_construction.text") % [str(factor), Bar.mass_number(float(rated_kg))])
			picker.set_item_metadata(index, factor)
			if chosen < 0 and is_equal_approx(factor, capacity_factor): picker.select(index)
		if chosen >= 0 and chosen < picker.item_count: picker.select(chosen)
		return {"ok": true}
	var refresh_scales := func(purification_cfg: Variant, sw_cfg: Variant) -> Dictionary:
		return fill_scales.call(func(factor: float) -> Variant: return SandboxWorkspace.quote(scale_request.call(factor, purification_cfg, sw_cfg)))
	if background:
		fill_scales.call(func(_factor: float) -> Variant: return null)
	else:
		var initial_scales: Dictionary = refresh_scales.call(initial_purification, adopted)
		if not initial_scales.get("ok", false):
			dialog.queue_free()
			_show_error(initial_scales)
			return initial_scales
	# OPS1: the water intake, below the scale (the quote for the chosen scale).
	var intake_heading := View.label(tr("factory_operation.intake.heading"), "SectionTitle")
	content.add_child(intake_heading)
	var intakes := OptionButton.new()
	intakes.name = "FactoryIntake"
	intakes.clip_text = true
	intakes.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	content.add_child(intakes)
	var intake_warning_label := View.label("", "WarningLabel", true)
	intake_warning_label.name = "FactoryIntakeNote"
	content.add_child(intake_warning_label)
	# UI3: the intakes come with the first quote.
	intake_heading.visible = not background
	intakes.visible = not background
	var sw_panel := {}
	var sw_quote_label: Label = null
	var sw_unanalysed_label: Label = null
	var sw_error_label: Label = null
	var update_saltworks_ref := [func() -> void: pass]
	if sw:
		sw_panel = _build_saltworks_condition_panel(content, "FactorySaltworks", adopted, func(): update_saltworks_ref[0].call())
		sw_quote_label = View.label("", "MonoLabel", true)
		sw_quote_label.name = "FactorySaltworksQuote"
		sw_quote_label.visible = false
		content.add_child(sw_quote_label)
		sw_unanalysed_label = View.label(tr("location_study.saltworks.unanalysed_quote"), "WarningLabel", true)
		sw_unanalysed_label.name = "FactorySaltworksUnanalysed"
		sw_unanalysed_label.visible = false
		content.add_child(sw_unanalysed_label)
		sw_error_label = View.label("", "DangerLabel", true)
		sw_error_label.name = "FactorySaltworksError"
		sw_error_label.visible = false
		content.add_child(sw_error_label)
	var raw_salt_source: OptionButton = null
	var raw_salt_desc: Label = null
	var purification_method: OptionButton = null
	var purification_inputs: VBoxContainer = null
	var lime_ratio_spin: SpinBox = null
	var soda_ratio_spin: SpinBox = null
	var settling_spin: SpinBox = null
	var lime_ratio_label: Label = null
	var soda_ratio_label: Label = null
	var settling_label: Label = null
	var purification_unanalysed: Label = null
	if solvay_purification:
		var raw_salt_box := View.column(content)
		raw_salt_box.name = "FactoryRawSaltSection"
		raw_salt_box.add_child(View.label(tr("location_study.raw_salt.heading"), "SectionTitle"))
		raw_salt_source = OptionButton.new()
		raw_salt_source.name = "FactoryRawSaltSource"
		raw_salt_source.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		View.add_option(raw_salt_source, tr("location_study.raw_salt.brine"), "brine")
		View.add_option(raw_salt_source, tr("location_study.raw_salt.dissolve"), "dissolve")
		raw_salt_source.select(0)
		raw_salt_box.add_child(raw_salt_source)
		raw_salt_desc = View.label(tr("location_study.raw_salt.dissolve_note"), "MutedLabel", true)
		raw_salt_desc.name = "FactoryRawSaltDescription"
		raw_salt_desc.visible = false
		raw_salt_box.add_child(raw_salt_desc)
		var purification_box := View.column(content)
		purification_box.name = "FactoryPurificationSection"
		purification_box.add_child(View.label(tr("location_study.purification.heading"), "SectionTitle"))
		var method_row := View.row(purification_box)
		method_row.add_child(View.label(tr("location_study.purification.method_label"), "MutedLabel"))
		purification_method = OptionButton.new()
		purification_method.name = "FactoryPurificationMethod"
		purification_method.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		purification_method.add_item(tr("location_study.purification.method_lime_soda"))
		purification_method.set_item_metadata(0, "lime_soda")
		purification_method.add_item(tr("location_study.purification.method_bypass"))
		purification_method.set_item_metadata(1, "bypass")
		purification_method.select(0)
		method_row.add_child(purification_method)
		purification_inputs = View.column(purification_box)
		purification_inputs.name = "FactoryPurificationInputs"
		lime_ratio_label = View.label("", "NoteLabel", true)
		lime_ratio_label.name = "FactoryPurificationLimeLabel"
		purification_inputs.add_child(lime_ratio_label)
		lime_ratio_spin = SpinBox.new()
		lime_ratio_spin.name = "FactoryPurificationLime"
		lime_ratio_spin.min_value = 1.00
		lime_ratio_spin.max_value = 1.50
		lime_ratio_spin.step = 0.01
		lime_ratio_spin.value = 1.05
		lime_ratio_spin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		purification_inputs.add_child(lime_ratio_spin)
		soda_ratio_label = View.label("", "NoteLabel", true)
		soda_ratio_label.name = "FactoryPurificationSodaLabel"
		purification_inputs.add_child(soda_ratio_label)
		soda_ratio_spin = SpinBox.new()
		soda_ratio_spin.name = "FactoryPurificationSoda"
		soda_ratio_spin.min_value = 1.00
		soda_ratio_spin.max_value = 1.50
		soda_ratio_spin.step = 0.01
		soda_ratio_spin.value = 1.05
		soda_ratio_spin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		purification_inputs.add_child(soda_ratio_spin)
		settling_label = View.label("", "NoteLabel", true)
		settling_label.name = "FactoryPurificationSettlingLabel"
		purification_inputs.add_child(settling_label)
		settling_spin = SpinBox.new()
		settling_spin.name = "FactoryPurificationSettling"
		settling_spin.min_value = 1
		settling_spin.max_value = 24
		settling_spin.step = 1
		settling_spin.rounded = true
		settling_spin.value = 6
		settling_spin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		purification_inputs.add_child(settling_spin)
		var desc := View.label(tr("location_study.purification.description"), "MutedLabel", true)
		desc.name = "FactoryPurificationDescription"
		purification_box.add_child(desc)
		purification_unanalysed = View.label(tr("location_study.purification.unanalysed"), "WarningLabel", true)
		purification_unanalysed.name = "FactoryPurificationUnanalysed"
		purification_unanalysed.visible = false
		purification_box.add_child(purification_unanalysed)
	var current_purification := func() -> Variant:
		if not solvay_purification or purification_method == null: return null
		var dissolved := raw_salt_source != null and str(View.value(raw_salt_source)) == "dissolve"
		if str(View.value(purification_method)) == "bypass":
			return {"method": "bypass", "dissolved_salt": dissolved}
		return {
			"method": "lime_soda",
			"lime_stoichiometric_ratio": lime_ratio_spin.value,
			"soda_stoichiometric_ratio": soda_ratio_spin.value,
			"settling_time_s": float(roundi(settling_spin.value)) * 3600.0,
			"dissolved_salt": dissolved,
		}
	var current_saltworks := func() -> Variant:
		if not sw or sw_panel.is_empty(): return null
		return sw_panel.read.call()
	var sync_purification_labels := func() -> void:
		if not solvay_purification or purification_method == null: return
		var dissolved := raw_salt_source != null and str(View.value(raw_salt_source)) == "dissolve"
		if raw_salt_desc != null: raw_salt_desc.visible = dissolved
		purification_inputs.visible = str(View.value(purification_method)) == "lime_soda"
		lime_ratio_label.text = tr("location_study.purification.lime_ratio").replace("{倍率}", "%.2f" % lime_ratio_spin.value)
		soda_ratio_label.text = tr("location_study.purification.soda_ratio").replace("{倍率}", "%.2f" % soda_ratio_spin.value)
		settling_label.text = tr("location_study.purification.settling_time").replace("{時間}", str(roundi(settling_spin.value)))
	sync_purification_labels.call()
	var show_quote := func():
		dialog.get_ok_button().disabled = not construction_quote.get("ok", false)
		if not construction_quote.get("ok", false):
			if sw and sw_error_label != null:
				initial_investment.visible = false
				insufficient.visible = false
				intake_heading.visible = false
				intakes.visible = false
				intake_warning_label.visible = false
				sw_quote_label.visible = false
				sw_unanalysed_label.visible = false
				sw_error_label.text = str(construction_quote.get("error", {}).get("message", ""))
				sw_error_label.visible = true
			else:
				_show_error(construction_quote)
			return
		var brine_est := bool(construction_quote.get("brine_estimated", true))
		initial_investment.visible = not sw or brine_est
		initial_investment.text = investment_text(construction_quote) if initial_investment.visible else ""
		var c_cost: Variant = construction_quote.get("construction_cost")
		insufficient.visible = initial_investment.visible and c_cost != null and int(c_cost) > int(Bar.read_state(self).get("funds", 0))
		_render_investment(construction_quote)
		fill_intakes(intakes, construction_quote)
		intake_heading.visible = brine_est and (not sw or intakes.item_count > 0)
		intakes.visible = brine_est and intakes.item_count > 0
		intake_warning_label.text = intake_warning(construction_quote, intakes.selected) if brine_est else ""
		intake_warning_label.visible = not intake_warning_label.text.is_empty()
		if purification_unanalysed != null:
			purification_unanalysed.visible = not brine_est
		if sw:
			sw_error_label.visible = false
			sw_unanalysed_label.visible = not brine_est
			if brine_est:
				var dry_frac: Variant = construction_quote.get("dry_nacl_fraction")
				var dry_pct := ("%.1f" % (float(dry_frac) * 100.0)) if dry_frac != null else "？"
				sw_quote_label.text = "\n".join([
					tr("location_study.saltworks.design_output") % Bar.mass_text(float(construction_quote.get("wet_product_kg_per_day", 0.0))),
					tr("location_study.saltworks.pond_area") % Bar.area_text(float(construction_quote.get("pond_area_m2", 0.0))),
					tr("location_study.saltworks.dry_nacl_estimate") % dry_pct,
				])
				sw_quote_label.visible = true
			else:
				sw_quote_label.visible = false
			dialog.dialog_text = _construction_text(item, construction_quote)
			message.text = dialog.dialog_text
		elif lead:
			dialog.dialog_text = _construction_text(item, construction_quote) + "\n" + lead_design_text(construction_quote)
			message.text = dialog.dialog_text + "\n" + lead_prediction_text(construction_quote.get("prediction", {}))
		else:
			dialog.dialog_text = _construction_text(item, construction_quote) + tr("location_study.request_construction.dialog_text") + ContactorPicker.design_text(adopted.get("contactor")) + "\n" + preheater_line() + tr("location_study.request_construction.dialog_text_2") + ContactorPicker.design_text(adopted.absorber.get("contactor"))
			message.text = dialog.dialog_text + "\n" + recovery_value.text + "\n" + preheater_prediction.text
	# UI3: the window's quotes off the main thread, one set at a time. Inputs
	# changed while a set is calculated start the newest set when it is done
	# (the older results are discarded). The first set's failure closes the
	# window with the error, as the synchronous opening did.
	var jobs := {"batch": null, "again": false, "again_scales": false, "first": true, "scales": false}
	var computing_quote := func() -> void:
		dialog.get_ok_button().disabled = true
		initial_investment.visible = true
		initial_investment.text = tr("location_study.investment.computing")
		insufficient.visible = false
	var start_quotes := func(with_scales: bool, purification_cfg: Variant, sw_cfg: Variant) -> void:
		var running: RefCounted = jobs.batch
		if running != null and not running.done:
			jobs.again = true
			jobs.again_scales = jobs.again_scales or with_scales
			return
		var requests: Array = []
		if with_scales:
			for factor: float in CAPACITY_FACTORS: requests.append(scale_request.call(factor, purification_cfg, sw_cfg))
		jobs.scales = with_scales
		jobs.batch = quote_intake_batch(selected_id, capacity_factor, current_purification.call(), current_saltworks.call(), requests)
		computing_quote.call()
	var poll_quotes := func() -> void:
		var running: RefCounted = jobs.batch
		if running == null or not running.poll(): return
		jobs.batch = null
		if jobs.again:
			# The discarded set's design factors are asked for again with it.
			var with_scales: bool = jobs.again_scales or jobs.scales
			jobs.again = false
			jobs.again_scales = false
			start_quotes.call(with_scales, current_purification.call(), current_saltworks.call())
			return
		construction_quote = running.chain_result
		if jobs.first and not construction_quote.get("ok", false):
			_dialog_poll = Callable()
			dialog.queue_free()
			_show_error(construction_quote)
			return
		if jobs.scales:
			var results: Array = running.results
			var filled: Dictionary = fill_scales.call(func(factor: float) -> Variant: return results[CAPACITY_FACTORS.find(factor)])
			if not filled.get("ok", false) and jobs.first:
				_dialog_poll = Callable()
				dialog.queue_free()
				_show_error(filled)
				return
		jobs.first = false
		show_quote.call()
	var update_quote := func(index: int):
		capacity_factor = float(picker.get_item_metadata(index))
		if background:
			start_quotes.call(false, null, null)
			return
		construction_quote = quote_intake(selected_id, capacity_factor, current_purification.call(), current_saltworks.call())
		show_quote.call()
	var update_intake := func(index: int):
		intake_node = int(intakes.get_item_metadata(index))
		if background:
			start_quotes.call(false, null, null)
			return
		construction_quote = quote_intake(selected_id, capacity_factor, current_purification.call(), current_saltworks.call())
		show_quote.call()
	var update_purification := func() -> void:
		sync_purification_labels.call()
		var pur_cfg: Variant = current_purification.call()
		if background:
			start_quotes.call(true, pur_cfg, current_saltworks.call())
			return
		refresh_scales.call(pur_cfg, current_saltworks.call())
		construction_quote = quote_intake(selected_id, capacity_factor, pur_cfg, current_saltworks.call())
		show_quote.call()
	update_saltworks_ref[0] = func() -> void:
		var sw_cfg: Variant = current_saltworks.call()
		if background:
			start_quotes.call(true, current_purification.call(), sw_cfg)
			return
		refresh_scales.call(current_purification.call(), sw_cfg)
		construction_quote = quote_intake(selected_id, capacity_factor, current_purification.call(), sw_cfg)
		show_quote.call()
	picker.item_selected.connect(update_quote)
	intakes.item_selected.connect(update_intake)
	if solvay_purification:
		raw_salt_source.item_selected.connect(func(_index): update_purification.call())
		purification_method.item_selected.connect(func(_index): update_purification.call())
		for spin: SpinBox in [lime_ratio_spin, soda_ratio_spin, settling_spin]:
			spin.value_changed.connect(func(_val): update_purification.call())
	if background:
		# The opening's design factors are those of the synchronous opening
		# (the initial purification and conditions).
		capacity_factor = float(picker.get_item_metadata(picker.selected))
		start_quotes.call(true, initial_purification, adopted)
		_dialog_poll = poll_quotes
	else:
		update_quote.call(picker.selected)
	dialog.get_ok_button().text = tr("location_study.build_details.button")
	dialog.get_cancel_button().text = tr("location_study.request_construction.button")
	View.style_dialog(dialog, theme)
	var candidate := selected_id
	dialog.confirmed.connect(func():
		var chosen_intake := int(intakes.get_item_metadata(intakes.selected)) if intakes.selected >= 0 else -1
		var factor := float(picker.get_item_metadata(picker.selected))
		var chosen_purification: Variant = current_purification.call()
		var built: Dictionary = SandboxWorkspace.build_saltworks(candidate, current_saltworks.call(), factor, chosen_intake) if sw else (SandboxWorkspace.build_lead_chamber(candidate, adopted, factor, chosen_intake) if lead else SandboxWorkspace.build_factory_conditions(candidate, method, adopted, factor, chosen_intake, chosen_purification))
		if built.get("ok", false):
			status.text = tr("location_study.request_construction.status_text") % [_route_name(item), int(built.get("start_day", SandboxWorkspace.state().day + 1))]
		else: _show_error(built)
		_close_dialog_quotes(jobs)
		dialog.queue_free())
	dialog.canceled.connect(func():
		_close_dialog_quotes(jobs)
		dialog.queue_free())
	add_child(dialog)
	dialog.popup_centered(Vector2i(760, 680) if (lead or sw) else (Vector2i(680, 680) if solvay_purification else Vector2i(640, 600)))
	return quote

## UI3: the confirmation window closed: its quotes still calculated are
## discarded.
func _close_dialog_quotes(jobs: Dictionary) -> void:
	_dialog_poll = Callable()
	var running: RefCounted = jobs.get("batch")
	if running != null: running.cancel()
	jobs.batch = null

func _construction_text(item: Dictionary, quote: Dictionary) -> String:
	var sources: Dictionary = {}
	for source: Variant in quote.get("sources", []):
		if not source is Dictionary: continue
		var material := str(source.get("material", ""))
		var coordinates := tr("location_study.construction_text.coordinates") % [float(source.get("x_m", 0))/1000.0, float(source.get("z_m", 0))/1000.0]
		if not sources.has(material): sources[material] = []
		if coordinates not in sources[material]: sources[material].append(coordinates)
	var source_lines := PackedStringArray([tr("location_study.construction_text.source_lines")]) if not sources.is_empty() else PackedStringArray()
	for material: String in sources:
		source_lines.append(material + "：" + "、".join(sources[material]))
	# CH1c-2: where a sulfate works takes its acid.
	var acid_line := Inventory.acid_supply_text(quote.get("acid_supply"), RegionWorkspace.city_name())
	if not acid_line.is_empty(): source_lines.append(acid_line)
	var c_cost: Variant = quote.get("construction_cost")
	var cost_text := ("？" + str(TranslationServer.translate("sandbox_bar.money.text"))) if c_cost == null else Bar.money(int(c_cost))
	return tr("location_study.construction_text.text") % [_route_name(item), float(quote.get("x_m", item.x_m))/1000.0, float(quote.get("z_m", item.z_m))/1000.0, cost_text, "\n".join(source_lines)]

## CH1c-2: the lead chamber's product and design lines of the confirmation:
## 「製品：硫酸（{値}%）」, 硫黄源, 脱硝塔 and 窒素酸化物の回収塔.
func lead_design_text(quote: Dictionary) -> String:
	var lines := PackedStringArray([lead_product_text(result.get("lead", {}).get("product_acid_mass_fraction"))])
	lines.append(tr("sulfuric_panel.source") + "：" + lead_source.get_item_text(lead_source.selected))
	lines.append(tr("sulfuric_panel.glover") + "：" + lead_glover.get_item_text(lead_glover.selected))
	var picker: OptionButton = lead_absorber.picker
	var absorber: String = picker.get_item_text(picker.selected)
	if lead_absorber.design() is String: absorber += " " + lead_stages_label.text
	elif lead_absorber.design() is Dictionary: absorber = tr("location_study.lead_chamber.tower_used") % ContactorPicker.design_text(lead_absorber.design()).replace("\n", " ")
	lines.append(tr("sulfuric_panel.absorber") + "：" + absorber)
	lines.append(tr("sulfuric_panel.chamber").replace("{値}", Bar.grouped("%.1f" % float(quote.get("chamber_volume_m3", 0.0)))))
	return "\n".join(lines)
