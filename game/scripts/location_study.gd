extends Control
## M12 industry study. Research parameters change physical flows, never bonuses.
const Bar = preload("res://scripts/sandbox_bar.gd")
const View = preload("res://scripts/research_notebook.gd")
const MapView = preload("res://scripts/location_map.gd")
const CostChart = preload("res://scripts/location_cost_chart.gd")
const PriceChart = preload("res://scripts/location_price_chart.gd")
const ContactorPicker = preload("res://scripts/contactor_picker.gd")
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
var capacity_factor := 1.0
var _source_selection := 0
const CAPACITY_FACTORS := [0.1, 0.25, 0.5, 1.0]

func _ready() -> void:
	session = ClassDB.instantiate("IndustrySession")
	_build_ui()
	SandboxWorkspace.changed.connect(schedule_refresh)
	# Explicit isolated demo: never writes RegionWorkspace or player surveys.
	var started: Dictionary = session.call("start_comparison_known", RegionWorkspace.session, NotebookWorkspace.notebook) if SandboxWorkspace.active else session.start_demo(DEMO_SEED)
	if not started.get("ok", false):
		_show_error(started)
		return
	price.set_value_no_signal(float(started.options.ammonia_price))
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
	header.add_child(View.label("CHEMIFACTA", "PanelTitle"))
	header.add_child(View.label(" / 立地比較", "ScreenTitle"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	var notice := View.label("△ 全数値は暫定・ゲーム上の簡略化  /  調査済み比較シナリオ（実地域・在庫とは独立）  /  製品 1 t-Na₂CO₃ 当たり", "WarningLabel")
	notice.name = "LocationApproximation"
	shell.add_child(notice)
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation",12)
	_build_controls(body)
	var center := View.column(body)
	center.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var tabs := View.row(center)
	for entry in [["before","研究前"],["after","研究後"]]:
		var button := View.button(tabs, entry[1], set_stage.bind(entry[0]))
		button.toggle_mode = true
		button.name = "LocationStage_" + entry[0]
		stage_buttons[entry[0]] = button
	map_title = View.label("", "MonoLabel")
	tabs.add_child(map_title)
	var route_filter := OptionButton.new()
	route_filter.name = "LocationFlowFilter"
	route_filter.custom_minimum_size.x = 128
	for entry in [["経路：すべて","all"],["経路：鹹水","brine"],["経路：石灰石","limestone"],["経路：硫黄","sulfur"],["経路：燃料","fuel_carbon"]]: View.add_option(route_filter,entry[0],entry[1])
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
	status = View.label("", "NoteLabel")
	status.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	shell.add_child(status)
	debounce = Timer.new()
	debounce.one_shot = true
	debounce.wait_time = 0.16
	debounce.timeout.connect(refresh)
	add_child(debounce)

func _build_controls(parent: Node) -> void:
	var panel := View.panel(parent, "比較条件", 224)
	panel.get_parent().custom_minimum_size.x = 224
	var scroll := View.scrollbox(panel)
	var rows := View.column(scroll)
	route = View.option(rows, "製法")
	route.name = "LocationRoute"
	for entry in [["両方比較（安い方）","both"],["硫酸塩法","leblanc"],["アンモニア法","solvay"]]: View.add_option(route,entry[0],entry[1])
	notebook_source = View.option(rows,"アンモニア回収の運転条件")
	notebook_source.name = "LocationNotebookSource"
	var recovery_session: RefCounted = NotebookWorkspace.ensure_recovery()
	var choices: Dictionary = recovery_session.operating_choices(NotebookWorkspace.notebook)
	for entry: Dictionary in choices.get("choices", []):
		View.add_option(notebook_source, str(entry.label), entry.conditions)
	recovery_value = View.label("", "MonoLabel", true)
	rows.add_child(recovery_value)
	rows.add_child(View.label("アンモニアの回収", "SectionTitle"))
	stripper_design = ContactorPicker.new()
	stripper_design.name = "ConstructionStripperDesign"
	rows.add_child(stripper_design)
	stripper_design.changed.connect(schedule_refresh)
	rows.add_child(View.label("アンモニアの吸収", "SectionTitle"))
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
		schedule_refresh())
	acid = View.option(rows,"硫酸塩法の硫酸")
	for entry in [["安い供給方法を選択","auto"],["硫酸を購入","purchased"],["硫黄から現地製酸","onsite"]]: View.add_option(acid,entry[0],entry[1])
	disposal = View.option(rows,"廃棄物の扱い")
	for entry in [["敷地内処分（容量未評価）","onsite"],["都市へ搬出","city"]]: View.add_option(disposal,entry[0],entry[1])
	rows.add_child(View.label("知識の感度（比較専用）", "SectionTitle"))
	knowledge = CheckBox.new()
	knowledge.name = "LocationKnownLimestone"
	knowledge.text = "石灰石の調査報告を使用"
	knowledge.button_pressed = true
	rows.add_child(knowledge)
	rows.add_child(View.label("未調査の原料は調達不可。\n資源の真の量は表示しません。", "NoteLabel", true))
	for control: OptionButton in [route,acid,disposal]: control.item_selected.connect(func(_index): schedule_refresh())
	knowledge.toggled.connect(func(_pressed): schedule_refresh())

func _build_details(parent: Node) -> void:
	var panel := View.panel(parent,"選択地点の費用内訳",320)
	panel.get_parent().custom_minimum_size.x = 320
	var scroll := View.scrollbox(panel)
	var rows := View.column(scroll)
	selected_title = View.label("", "", true)
	rows.add_child(selected_title)
	build_button = View.button(rows, "この場所に建てる", request_construction)
	build_button.name = "BuildRegionalFactory"
	build_button.visible = SandboxWorkspace.active
	build_button.theme_type_variation = "AccentButton"
	selected_total = View.label("", "PanelTitle")
	selected_total.name = "LocationTotal"
	rows.add_child(selected_total)
	chart = CostChart.new()
	chart.name = "LocationCostChart"
	rows.add_child(chart)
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
	rows.add_child(View.label("調達・出荷 / 地図の線", "SectionTitle"))
	flow_details = View.label("", "NoteLabel", true)
	rows.add_child(flow_details)

func _build_sensitivity(parent: Node) -> void:
	var panel := PanelContainer.new()
	parent.add_child(panel)
	var line := View.row(panel)
	line.add_theme_constant_override("separation",16)
	var controls := View.column(line)
	controls.custom_minimum_size.x = 252
	controls.add_child(View.label("NH₃ 単価の損益分岐", "SectionTitle"))
	price = View.number(controls,"単価 / 銀 kg⁻¹",0,200,0.5,0)
	price.name = "LocationAmmoniaPrice"
	price.custom_minimum_size.x = 92
	price.value_changed.connect(func(_value): schedule_refresh())
	controls.add_child(View.label("紫：前 / 青緑：後 / 黄：硫酸塩法 / 白：単価", "NoteLabel"))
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
	if stage_key == "before": return _with_design(NotebookWorkspace.ensure_recovery().get_state().default_conditions)
	return _with_design(View.value(notebook_source))

func _with_design(source: Dictionary) -> Dictionary:
	var adopted := source.duplicate(true)
	if stripper_design.design() == null: adopted.erase("contactor")
	else: adopted.contactor = stripper_design.design()
	if absorber_design.design() == null: adopted.absorber.erase("contactor")
	else: adopted.absorber.contactor = absorber_design.design()
	return adopted

func options() -> Dictionary:
	_sync_source()
	var defaults: Dictionary = NotebookWorkspace.ensure_recovery().get_state().default_conditions
	return {"before_conditions":JSON.stringify(_with_design(defaults)),"after_conditions":JSON.stringify(_with_design(View.value(notebook_source))),"route":View.value(route),"acid":View.value(acid),"disposal":View.value(disposal),"ammonia_price":price.value,"known_limestone":knowledge.button_pressed}

func schedule_refresh() -> void:
	if debounce != null: debounce.start()

func refresh() -> void:
	if debounce != null: debounce.stop()
	var started := Time.get_ticks_msec()
	if SandboxWorkspace.active:
		var synchronized: Dictionary = session.synchronize_world(RegionWorkspace.session)
		if not synchronized.get("ok", false):
			_show_error(synchronized)
			return
	var next: Dictionary = session.evaluate_known(options(), NotebookWorkspace.notebook)
	if not next.get("ok",false):
		_show_error(next)
		return
	result = next
	recovery_value.text = str(result.get(stage_key, {}).get("prediction", {}).get("text", result.get(stage_key, {}).get("prediction", {}).get("message", "この条件の回収率は、まだ測っていません。")))
	map.set_data(result.map)
	var stage: Dictionary = result.get(stage_key,{})
	if not _has_candidate(stage,selected_id): selected_id = _best_id(stage)
	_render_stage()
	_render_comparison()
	_render_branches()
	status.text = "比較シナリオ / %d 可行・%d 候補 / %.1f t/日を製品1 tへ換算 / 計算 %d ms  ·  費用は仮の銀、実市場価格ではありません" % [stage.get("candidates",[]).size(),result.map.get("candidates",[]).size(),0.1,Time.get_ticks_msec()-started]
	if not result.get("economics_available", true): status.text = recovery_value.text

func _best_id(stage: Dictionary) -> int:
	return int(stage.best_id) if stage.get("best_id") != null else (int(stage.candidates[0].id) if not stage.get("candidates", []).is_empty() else -1)

func _has_candidate(stage: Dictionary, id: int) -> bool:
	for item: Dictionary in stage.get("candidates",[]):
		if int(item.id) == id: return true
	return false

func set_stage(key: String) -> void:
	stage_key = key
	selected_id = _best_id(result.get(key,{}))
	recovery_value.text = str(result.get(stage_key, {}).get("prediction", {}).get("text", result.get(stage_key, {}).get("prediction", {}).get("message", "この条件の回収率は、まだ測っていません。")))
	_render_stage()

func select_candidate(id: int) -> void:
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
	map_title.text = "回収 %.1f%%" % (float(stage.recovery)*100) if stage.get("recovery") != null else ""
	var item := selected()
	build_button.disabled = item.is_empty()
	if item.is_empty():
		selected_title.text = "調査済み原料が不足しています。"
		selected_total.text = "評価不可"
		energy.text = "真の資源の有無から供給を補いません。"
		flow_details.text = "調達経路はありません。"
		chart.set_costs({})
		chart.visible = false
		legend.text = "灰＝供給不足 / 数値・最適地は算出不可。石灰石の調査報告を使用すると比較できます。"
		return
	if not item.has("total_cost_per_t"):
		selected_title.text = "候補 #%d  /  %s\n東 %.2f km · 南 %.2f km" % [int(item.id), _route_name(item), float(item.x_m)/1000, float(item.z_m)/1000]
		selected_total.text = ""
		energy.text = ""
		flow_details.text = ""
		legend.text = recovery_value.text
		chart.set_costs({})
		chart.visible = false
		return
	selected_title.text = "候補 #%d  /  %s%s\n東 %.2f km · 南 %.2f km" % [int(item.id),_route_name(item)," / 最安" if int(item.id)==_best_id(stage) else "",float(item.x_m)/1000,float(item.z_m)/1000]
	selected_total.text = "%s 銀/t" % Bar.grouped("%.3f" % float(item.total_cost_per_t))
	chart.visible = true
	chart.set_costs(item)
	energy.text = "エネルギー %.3f GJ/t\n工程 CO₂ %.2f kg/t（輸送排出は未算入）" % [float(item.energy_gj_per_t),float(item.co2_kg_per_t)]
	var lines := PackedStringArray()
	for flow: Dictionary in item.get("flows",[]):
		lines.append("%s  %.1f kg/t\n  %.2f km · %s 銀/t" % [_material_name(str(flow.get("material",""))),float(flow.get("kg_per_t",0)),float(flow.get("distance_km",0)),Bar.grouped("%.3f" % float(flow.get("cost_per_t",0)))])
	flow_details.text = "\n".join(lines)
	legend.text = "低費用 ◀ 青緑 — 桃 ▶ 高費用  /  %s–%s 銀/t\n黄枠＝最安 / 白枠＝選択 / ×＝経路・供給不足 · 数値をクリック" % [Bar.grouped("%.0f" % map.minimum_cost),Bar.grouped("%.0f" % map.maximum_cost)]

func _route_name(item: Dictionary) -> String:
	return "硫酸塩法" if item.get("route", View.value(route)) == "leblanc" else "アンモニア法"

func _render_comparison() -> void:
	var before: Dictionary = result.get("before",{}).get("best",{}) if result.get("before",{}).get("best") != null else {}
	var after: Dictionary = result.get("after",{}).get("best",{}) if result.get("after",{}).get("best") != null else {}
	if before.is_empty() or after.is_empty():
		comparison.text = "研究前後の最適地：評価不可"
	else:
		comparison.text = "研究前 #%d → 研究後 #%d\n%s → %s\n%s → %s 銀/t（差 %s）" % [before.id,after.id,_route_name(before),_route_name(after),Bar.grouped("%.3f" % float(before.total_cost_per_t)),Bar.grouped("%.3f" % float(after.total_cost_per_t)),Bar.grouped("%+.3f" % (float(after.total_cost_per_t)-float(before.total_cost_per_t)))]
	explanation.text = str(result.get("explanation","調査済み供給点が不足しています。"))

func _render_branches() -> void:
	var items: Array = result.get("break_even",[])
	price_chart.set_sensitivity(items,price.value)
	var lines := PackedStringArray()
	for item: Dictionary in items:
		var threshold: Variant = item.get("ammonia_price_per_kg")
		lines.append("回収 %.1f%%：%s 銀/kg" % [float(item.recovery)*100,Bar.grouped("%.3f" % float(threshold)) if threshold != null else "分岐なし"])
	if lines.is_empty(): lines.append("比較できる製法がありません。")
	lines.append("分岐より安い → アンモニア法が有利\n△ 量・経路固定。市場・設備費は未評価。")
	branches.text = "\n".join(lines)

func _show_error(value: Dictionary) -> void:
	status.text = str(value.get("error",{}).get("message","立地評価に失敗しました。"))
	status.theme_type_variation = "DangerLabel"

func _material_name(key: String) -> String:
	return str({"salt":"食塩","brine":"鹹水","limestone":"石灰石","fuel_carbon":"燃料炭素","reducing_carbon":"還元炭素","sulfur":"硫黄","ammonia":"NH₃補給","water":"水","product":"製品","sulfuric_acid":"硫酸","solid_waste":"固体残渣","liquid_waste":"廃液","recovered_acid":"回収塩酸","carbon_dioxide":"CO₂"}.get(key,key))

func request_construction() -> Dictionary:
	var item := selected()
	if item.is_empty(): return {"ok": false}
	var method := str(item.get("route", "leblanc" if View.value(route) == "leblanc" else "solvay"))
	var adopted := selected_conditions()
	construction_quote = SandboxWorkspace.quote_factory_conditions(selected_id, method, adopted, capacity_factor)
	if not construction_quote.get("ok", false):
		_show_error(construction_quote)
		return construction_quote
	var quote := construction_quote
	quote["prediction_text"] = recovery_value.text
	var dialog := ConfirmationDialog.new()
	dialog.name = "FactoryConstructionConfirmation"
	dialog.title = "この場所に建てる"
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	# Keep dialog_text for accessibility, while the custom column adds a scale
	# selector below the same approved confirmation text.
	dialog.get_label().hide()
	var content := View.column(dialog)
	content.custom_minimum_size = Vector2(600, 240)
	var message := View.label("", "", true)
	content.add_child(message)
	message.size_flags_vertical = Control.SIZE_EXPAND_FILL
	var picker := OptionButton.new()
	picker.name = "FactoryCapacity"
	picker.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	content.add_child(picker)
	for factor: float in CAPACITY_FACTORS:
		var variant: Dictionary = SandboxWorkspace.quote_factory_conditions(selected_id, method, adopted, factor)
		if not variant.get("ok", false):
			dialog.queue_free()
			_show_error(variant)
			return variant
		var index := picker.item_count
		picker.add_item("規模 / 基準の %s 倍（設計能力 %.1f kg/日）" % [str(factor), float(variant.product_kg_per_day)])
		picker.set_item_metadata(index, factor)
		if is_equal_approx(factor, capacity_factor): picker.select(index)
	var update_quote := func(index: int):
		capacity_factor = float(picker.get_item_metadata(index))
		construction_quote = SandboxWorkspace.quote_factory_conditions(selected_id, method, adopted, capacity_factor)
		dialog.get_ok_button().disabled = not construction_quote.get("ok", false)
		if not construction_quote.get("ok", false):
			_show_error(construction_quote)
			return
		dialog.dialog_text = _construction_text(item, construction_quote) + "\nアンモニアの回収\n塔の形式：" + ContactorPicker.design_text(adopted.get("contactor")) + "\nアンモニアの吸収\n塔の形式：" + ContactorPicker.design_text(adopted.absorber.get("contactor"))
		message.text = dialog.dialog_text + "\n" + recovery_value.text
	picker.item_selected.connect(update_quote)
	update_quote.call(picker.selected)
	dialog.get_ok_button().text = "この場所に建てる"
	dialog.get_cancel_button().text = "閉じる"
	View.style_dialog(dialog, theme)
	var candidate := selected_id
	dialog.confirmed.connect(func():
		var built := SandboxWorkspace.build_factory_conditions(candidate, method, adopted, float(picker.get_item_metadata(picker.selected)))
		if built.get("ok", false):
			status.text = "%s の工場を建てました。第 %d 日から運転を始めます。" % [_route_name(item), int(built.get("start_day", SandboxWorkspace.state().day + 1))]
		else: _show_error(built)
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 360))
	return quote

func _construction_text(item: Dictionary, quote: Dictionary) -> String:
	var sources: Dictionary = {}
	for source: Variant in quote.get("sources", []):
		if not source is Dictionary: continue
		var material := str(source.get("material", ""))
		var coordinates := "東 %.2f km・南 %.2f km" % [float(source.get("x_m", 0))/1000.0, float(source.get("z_m", 0))/1000.0]
		if not sources.has(material): sources[material] = []
		if coordinates not in sources[material]: sources[material].append(coordinates)
	var source_lines := PackedStringArray(["原料の調達先："]) if not sources.is_empty() else PackedStringArray()
	for material: String in sources:
		source_lines.append(material + "：" + "、".join(sources[material]))
	return "%sの工場を 東 %.2f km・南 %.2f km に建てます。建設費 %s。\n%s" % [_route_name(item), float(quote.get("x_m", item.x_m))/1000.0, float(quote.get("z_m", item.z_m))/1000.0, Bar.money(int(quote.get("construction_cost", 0))), "\n".join(source_lines)]
