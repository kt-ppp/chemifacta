extends Control
## M5 presentation/controller. Chemistry and observations belong to LabSession.

const SAVE_PATH := "user://lab-experiment.json"
const SCENARIO := "free-bench-v1"
const SEED := 12345
const NotebookBench = preload("res://scripts/notebook_bench.gd")
const COLORS := {
	"White": "#E4EAF1", "Colorless": "#93A1B0", "Unspecified": "#93A1B0",
	"Red": "#E3564C", "Orange": "#ED9247", "YellowOrange": "#F0B44A",
	"Yellow": "#E5D65D", "Green": "#6CC96B", "Blue": "#5FB4F0",
	"RedViolet": "#CE6DA6",
}
const COLOR_NAMES := {
	"White": "白色", "Colorless": "無色", "Unspecified": "色は未判定",
	"Red": "赤色", "Orange": "橙色", "YellowOrange": "黄橙色",
	"Yellow": "黄色", "Green": "緑色", "Blue": "青色", "RedViolet": "赤紫色", "Violet": "紫色", "OrangeRed": "橙赤色", "PaleGreen": "淡緑色",
}
const NOTICE_TEXT := {
	"ApproximateModel": "近似モデルを使用。物性・体積・装置条件には簡略化があります。",
	"NoKinetics": "平衡を即時に計算。反応速度・到達時間は再現しません。",
	"GasReactionsNotModeled": "気体の反応はモデルの対象外です。",
	"DryResidueUnidentified": "乾燥残留物の化学種は同定できません。",
	"IdealFilter": "理想ろ過：固体を完全分離し、ろ紙への液体の残留は省略します。",
	"EvaporationApproximation": "蒸発は指定した熱配分による近似。気液平衡は対象外です。",
	"IndicatorProbeApproximation": "指示薬は系を変化させない色のプローブとして扱います。",
	"EquilibriumUnavailable": "この条件では平衡計算の結果を利用できません。",
	"PhUnavailable": "この条件では pH を測定できません。",
	"UncalibratedInstrument": "未校正の計器です。測定の偏りに注意してください。",
	"ColorModelUnavailable": "この条件では指示薬の色を判定できません。",
	"ReactionHeatUnevaluated": "溶解・結晶化・反応熱は未評価（ゲーム上の簡略化）",
	"RetainedMotherLiquorApproximation": "湿式ろ過の付着母液量は装置設定による近似です。実ろ過の速度・粒径は未再現。",
	"WashDisplacementApproximation": "洗浄による母液の置換は近似です。結晶の内包物は未再現。",
	"FlameProbeApproximation": "炎色は非消費の定性プローブ。検出限界・強度・遮蔽比は暫定のゲーム設定です。",
	"ConcentratedSolutionExtrapolation": "濃厚溶液への外挿。定量値はモデルの有効範囲に注意してください。",
}

# Public integration/capture surface.
var session: RefCounted
var selected_id: String = "beaker-1"
var save_path: String = SAVE_PATH
var error_label: Label
var status_label: Label
var player_state: Dictionary = {}
var last_result: Dictionary = {}

var _vessels: Dictionary = {}
var _reagent_rows: VBoxContainer
var _apparatus_rows: VBoxContainer
var _indicator_rows: VBoxContainer
var _cards: GridContainer
var _selected_label: Label
var _detail_label: Label
var _measurements: VBoxContainer
var _time_label: Label
var _log_rows: VBoxContainer
var _log_scroll: ScrollContainer
var _log_count: Label
var _source: OptionButton
var _destination: OptionButton
var _filtrate: OptionButton
var _selection: OptionButton
var _instrument: OptionButton
var _indicator: OptionButton
var _amount: SpinBox
var _dispensing_tool: OptionButton
var _operation_pages: Array[Control] = []
var _tab_buttons: Array[Button] = []
var _active_tab := 0
var _history_toggle: Button
var _history_scroll: ScrollContainer
var _warning_band: Label
var _expanded_log: Dictionary = {}
var _bath: SpinBox
var _power: SpinBox
var _tare: SpinBox
var _paper: OptionButton
var _filter_mode: OptionButton
var _wash_source: OptionButton
var _wash_waste: OptionButton
var _wash_amount: SpinBox
var _evap_seconds: SpinBox
var _evap_power: SpinBox
var _evap_water: SpinBox
var _heat_mode: OptionButton
var _heat_note: Label
var _bath_actions: HBoxContainer
var _stop_heat: Button
var _hint_band: HBoxContainer
var _actions: Array[Button] = []
var _ready_for_operations := false
var _notebook_forms: Node


class VesselSketch extends Control:
	var data: Dictionary = {}
	var solid_color := Color("93A1B0")

	func _draw() -> void:
		var outline := Color("93A1B0")
		var rect := Rect2(Vector2(size.x * 0.20, 3), Vector2(size.x * 0.60, size.y - 8))
		var appearance := str(data.get("appearance_kind", "Unobserved"))
		if str(data.get("role", "")) == "paper":
			var points := PackedVector2Array([
				rect.position, Vector2(rect.end.x, rect.position.y),
				Vector2(rect.get_center().x, rect.end.y),
			])
			draw_colored_polygon(points, Color("222A35"))
			points.append(points[0])
			draw_polyline(points, outline, 2, true)
			if appearance == "SolidPresent":
				_grains(Rect2(Vector2(rect.get_center().x - 7, rect.end.y - 20), Vector2(14, 12)))
			return
		var capacity := maxf(float(data.get("capacity_ml", 0)), 0.001)
		var fill := clampf(float(data.get("volume_ml", 0)) / capacity, 0, 1)
		if fill > 0:
			# Height is proportional to capacity; neutral gray denotes a liquid
			# boundary, not an invented color for an unknown solution.
			var height := (rect.size.y - 4) * fill
			var liquid := Rect2(Vector2(rect.position.x + 3, rect.end.y - 2 - height), Vector2(rect.size.x - 6, height))
			draw_rect(liquid, Color(outline, 0.10))
			if appearance == "Turbid":
				draw_rect(liquid, Color(solid_color, 0.38))
			draw_line(liquid.position, liquid.position + Vector2(liquid.size.x, 0), outline, 1.5, true)
		if appearance == "SolidPresent":
			_grains(Rect2(Vector2(rect.position.x + 5, rect.end.y - 10), Vector2(rect.size.x - 10, 7)))
		draw_polyline(PackedVector2Array([
			rect.position, Vector2(rect.position.x, rect.end.y), rect.end,
			Vector2(rect.end.x, rect.position.y),
		]), outline, 2, true)
		for tick in range(1, 5):
			var y := rect.end.y - (rect.size.y - 4) * float(tick) / 5.0
			draw_line(Vector2(rect.end.x - 7, y), Vector2(rect.end.x, y), outline, 1, true)

	func _grains(area: Rect2) -> void:
		# Fixed qualitative marks; no particle size/count or settling prediction.
		for index in range(11):
			var x := area.position.x + area.size.x * (float(index % 6) + 0.5) / 6.0
			var y := area.end.y - 1.5 - float(index / 6) * 4
			draw_circle(Vector2(x, y), 1.5, solid_color, true, -1, true)


func _ready() -> void:
	_build_ui()
	if not ClassDB.class_exists("LabSession"):
		_show_error("実験シミュレーションに接続できません。LabSession の読み込みを確認してください。")
		_set_actions_enabled(false)
		return
	NotebookWorkspace.ensure_sessions()
	session = NotebookWorkspace.lab
	_notebook_forms = NotebookBench.new()
	_notebook_forms.bench = self
	add_child(_notebook_forms)
	_ready_for_operations = true
	_set_actions_enabled(true)
	_accept_state(session.get_player_state())
	_set_status("課題の試料を調べられます" if NotebookWorkspace.is_challenge() else "自由実験を開始できます")


func _build_ui() -> void:
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for side in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, 12)
	add_child(margin)
	var shell := VBoxContainer.new()
	margin.add_child(shell)
	_build_header(shell)
	if NotebookWorkspace.is_challenge() and not NotebookWorkspace.hints_closed:
		_hint_band = HBoxContainer.new()
		shell.add_child(_hint_band)
		var hint := _wrapped("操作のヒント：少量を別容器へ取り分け、必要なら水で薄めて試薬を加え、観察・測定を記録します。", "NoteLabel")
		_hint_band.add_child(hint)
		_compact(_button(_hint_band, "閉じる", func():
			NotebookWorkspace.hints_closed = true
			_hint_band.hide()))
	var status_row := HBoxContainer.new()
	status_row.custom_minimum_size.y = 28
	shell.add_child(status_row)
	status_label = _label("実験台を準備しています…", "MutedLabel")
	status_label.custom_minimum_size.x = 184
	status_row.add_child(status_label)
	error_label = _label("", "DangerLabel")
	error_label.name = "ErrorLabel"
	error_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	error_label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	status_row.add_child(error_label)
	var body := HBoxContainer.new()
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 16)
	shell.add_child(body)
	_build_library(body)
	_build_bench(body)
	_build_operations(body)
	_build_notebook(shell)


func _build_header(parent: Control) -> void:
	var row := HBoxContainer.new()
	parent.add_child(row)
	row.add_child(_label("CHEMIFACTA", "PanelTitle"))
	row.add_child(_label(" / 実験台", "ScreenTitle"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(spacer)
	for destination in [["地域", "region"], ["地図", "region_map"], ["立地", "location_study"]]:
		var region_nav := _button(row, destination[0], func(): get_tree().change_scene_to_file("res://scenes/"+destination[1]+".tscn"))
		_actions.erase(region_nav)
	var quest_nav := _button(row, "課題", func(): get_tree().change_scene_to_file("res://scenes/challenge.tscn"))
	_actions.erase(quest_nav)
	var current := _button(row, "実験台", func(): pass)
	_actions.erase(current)
	current.disabled = true
	var notebook_nav := _button(row, "研究ノート", func(): get_tree().change_scene_to_file("res://scenes/research_notebook.tscn"))
	_actions.erase(notebook_nav)
	var facility_nav := _button(row, "施設", func(): get_tree().change_scene_to_file("res://scenes/facility.tscn"))
	_actions.erase(facility_nav)
	var navigation := _button(row, "化学式ラボ", func(): get_tree().change_scene_to_file("res://scenes/formula_lab.tscn"))
	_actions.erase(navigation)
	_button(row, "保存", func():
		if NotebookWorkspace.is_challenge():
			var result: Dictionary = NotebookWorkspace.save_workspace()
			if result.get("ok", false):
				_set_status("✓ 課題・実験・ノートを保存しました")
			else:
				_show_result_error(result)
		else:
			save_experiment(), false, "SaveExperiment")
	_button(row, "読込", func():
		if NotebookWorkspace.is_challenge():
			var result: Dictionary = NotebookWorkspace.load_workspace()
			if result.get("ok", false):
				session = NotebookWorkspace.lab
				_expanded_log.clear()
				refresh_state()
				_set_status("✓ 課題・実験・ノートを読み込みました")
			else:
				_show_result_error(result)
		else:
			load_experiment(), false, "LoadExperiment")
	_button(row, "初期化", _reset_experiment, false, "ResetExperiment")
	var title_nav := _button(row, "タイトル", func(): get_tree().change_scene_to_file("res://scenes/title.tscn"))
	_actions.erase(title_nav)


func _build_library(parent: Control) -> void:
	var content := _panel(parent, "試薬・器具", 232)
	content.add_child(_label("試薬を選択して状態を確認", "NoteLabel"))
	var scroll := _scroll(content)
	scroll.name = "ReagentShelfScroll"
	scroll.follow_focus = true
	var rows := _column(scroll)
	rows.add_child(_label("試薬棚", "SectionTitle"))
	_reagent_rows = _column(rows)
	rows.add_child(HSeparator.new())
	rows.add_child(_label("測定・操作器具", "SectionTitle"))
	_apparatus_rows = _column(rows)
	rows.add_child(HSeparator.new())
	rows.add_child(_label("指示薬", "SectionTitle"))
	_indicator_rows = _column(rows)
	content.add_child(_wrapped("↕ スクロールで試薬・器具を表示\n未知試料は観察と測定で調べます。", "NoteLabel"))


func _build_bench(parent: Control) -> void:
	var content := _panel(parent, "実験台")
	content.add_theme_constant_override("separation", 4)
	content.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var heading: Label = content.get_child(0)
	content.remove_child(heading)
	var controls := HBoxContainer.new()
	content.add_child(controls)
	controls.add_child(heading)
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	controls.add_child(spacer)
	_compact(_button(controls, "ノートに記録", func(): _notebook_forms.record_dialog(), true, "RecordNotebook"))
	_compact(_button(controls, "混ぜる", func(): perform({"Mix": {"vessel": selected_id}}), false, "MixButton"))
	_compact(_button(controls, "観察", func(): perform({"Observe": {"vessel": selected_id}}), false, "ObserveButton"))
	var scroll := _scroll(content)
	_cards = GridContainer.new()
	_cards.name = "VesselCards"
	_cards.columns = 2
	_cards.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(_cards)
	content.add_child(_wrapped("≈ は液面・温度の概算表示。測定値は計器で確認します。\n外観は物質名・純度・組成を示すものではありません。", "NoteLabel"))
	var notebook_tools := HBoxContainer.new()
	content.add_child(notebook_tools)
	_compact(_button(notebook_tools, "手順をテンプレート保存", func(): _notebook_forms.record_dialog(true), false, "SaveTemplate"))
	_compact(_button(notebook_tools, "条件を1つ変えて再実験", func(): _notebook_forms.derive_dialog(), false, "DeriveTemplate"))


func _build_operations(parent: Control) -> void:
	var content := _panel(parent, "対象と操作", 344)
	content.add_theme_constant_override("separation", 4)
	var heading: Label = content.get_child(0)
	_selected_label = heading
	_selected_label.name = "SelectedVessel"
	_detail_label = _wrapped("—", "MonoLabel")
	_detail_label.add_theme_font_size_override("font_size", 12)
	content.add_child(_detail_label)
	var tabs := HBoxContainer.new()
	tabs.name = "OperationTabs"
	tabs.add_theme_constant_override("separation", 4)
	content.add_child(tabs)
	for index in range(3):
		var button := _button(tabs, ["移す・量る", "加熱・恒温", "測定"][index], _show_operation_tab.bind(index))
		_compact(button)
		button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		button.toggle_mode = true
		_tab_buttons.append(button)
	var pages := VBoxContainer.new()
	pages.size_flags_vertical = Control.SIZE_EXPAND_FILL
	content.add_child(pages)
	var transfer := _operation_page(pages, "TransferPage")
	_source = _option(transfer, "移す元", "SourceVessel")
	_destination = _option(transfer, "移す先", "DestinationVessel")
	_selection = _option(transfer, "取り出す相", "TransferSelection")
	for entry in [["液相", "Liquid"], ["固相", "Solid"], ["懸濁液", "Suspension"]]:
		_add_option(_selection, entry[0], entry[1])
	_dispensing_tool = _option(transfer, "分注器具", "DispensingTool")
	for entry in [["メスシリンダー（100 mL）", "cylinder"], ["メスピペット（10 mL）", "pipette"], ["駒込ピペット（5 mL）", "dropper"], ["秤量皿（質量指定）", "mass"]]:
		_add_option(_dispensing_tool, entry[0], entry[1])
	_dispensing_tool.tooltip_text = "器具の許容誤差・残液は未対応。正確な分注として扱います。体積は溶媒液量基準の近似です。"
	_amount = _spin(transfer, "取り出す量", "mL", 0.01, 100, 0.01, 10, "TransferAmount")
	_dispensing_tool.item_selected.connect(func(_index: int): _sync_dispensing_tool())
	var filter_fields := _column(transfer)
	filter_fields.name = "FilterFields"
	filter_fields.visible = false
	filter_fields.add_theme_constant_override("separation", 4)
	_filtrate = _option(filter_fields, "ろ液の受け先", "FiltrateVessel")
	_paper = _option(filter_fields, "使用するろ紙", "FilterPaper")
	_filter_mode = _option(filter_fields, "ろ過方式", "FilterMode")
	_add_option(_filter_mode, "湿式ろ過（付着母液あり）", "wet")
	_add_option(_filter_mode, "理想ろ過（付着液なし）", "ideal")
	if not NotebookWorkspace.is_challenge():
		_filter_mode.select(1)
	_compact(_button(filter_fields, "選択中の容器をろ過", _filter, false, "FilterButton"))
	filter_fields.add_child(_wrapped("△ 付着母液5%・洗浄の置換98%は暫定の装置近似。固体・母液・排液は保持します。", "WarningLabel"))
	filter_fields.add_child(_wrapped("洗浄液に固体があるときは、液相を別容器へ分取して使用します。", "NoteLabel"))
	_wash_source = _option(filter_fields, "洗浄液", "WashSource")
	_wash_waste = _option(filter_fields, "洗浄の排液先", "WashWaste")
	_wash_amount = _spin(filter_fields, "洗浄液量（溶媒基準）", "mL", 0.01, 100, 0.01, 4, "WashAmount")
	_compact(_button(filter_fields, "ろ紙の結晶を洗う", _wash, false, "WashCrystalsButton"))
	var transfer_actions := HBoxContainer.new()
	_operation_pages[0].add_child(transfer_actions)
	var transfer_button := _button(transfer_actions, "指定量を移す", _transfer, true, "TransferButton")
	transfer_button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_compact(transfer_button)
	_compact(_button(transfer_actions, "▸ ろ過", _toggle_filter, false, "FilterToggle"))
	var heat := _operation_page(pages, "HeatingPage")
	_heat_mode = _option(heat, "操作", "HeatingMode")
	for entry in [["ヒーターの設定", "heater"], ["時間指定の蒸発", "evaporate"], ["溶媒量指定の蒸発", "evaporate_amount"], ["選択容器を乾燥", "dry"]]:
		_add_option(_heat_mode, entry[0], entry[1])
	_heat_mode.item_selected.connect(func(_index: int): _sync_heat_mode())
	_evap_water = _spin(heat, "取り除く溶媒量（水基準）", "mL", 0.01, 5000, 0.01, 10, "EvaporationWater")
	_evap_seconds = _spin(heat, "蒸発の時間", "s", 0.01, 86400, 1, 60, "EvaporationSeconds")
	_evap_power = _spin(heat, "蒸発の出力", "W", 0.01, 100000, 1, 1000, "EvaporationPower")
	_bath = _spin(heat, "恒温槽", "°C", 15, 35, 0.1, 25, "BathTemperature")
	var bath_row := HBoxContainer.new()
	_bath_actions = bath_row
	heat.add_child(bath_row)
	_compact(_button(bath_row, "温度を設定", func(): perform({"SetBath": {"vessel": selected_id, "temperature_k": _bath.value + 273.15}})))
	_compact(_button(bath_row, "槽を外す", func(): perform({"SetBath": {"vessel": selected_id, "temperature_k": null}})))
	_power = _spin(heat, "ヒーター", "W", 0, 100, 1, 10, "HeaterPower")
	_heat_note = _wrapped("", "NoteLabel")
	heat.add_child(_heat_note)
	var heat_row := HBoxContainer.new()
	_operation_pages[1].add_child(heat_row)
	_compact(_button(heat_row, "加熱を設定", _heat_action, true, "SetHeaterButton"))
	_stop_heat = _button(heat_row, "停止", func(): _set_heater(0), false, "StopHeaterButton")
	_compact(_stop_heat)
	_sync_heat_mode()
	var measure := _operation_page(pages, "MeasurementPage")
	_instrument = _option(measure, "計器", "Instrument")
	_tare = _spin(measure, "天秤の風袋", "g", 0, 10000, 0.01, 0, "MeasurementTare")
	_instrument.item_selected.connect(func(_index: int): _sync_tare())
	_indicator = _option(measure, "指示薬", "Indicator")
	_compact(_button(measure, "指示薬の色を調べる", _indicate, false, "IndicateButton"))
	_compact(_button(measure, "炎色反応を観察", func(): perform({"FlameTest": {"vessel": selected_id}}), false, "FlameTestButton"))
	# Keep the explanation outside the scrolling fields so it stays fully readable.
	var indicator_note := _wrapped("指示薬は非摂動の定性プローブです。", "WarningLabel")
	indicator_note.name = "IndicatorProbeNote"
	_operation_pages[2].add_child(indicator_note)
	_compact(_button(_operation_pages[2], "選択中の容器を測定", _measure, true, "MeasureButton"))
	_history_toggle = _button(content, "▸ 測定履歴（未測定）", _toggle_history, false, "MeasurementHistoryToggle")
	_compact(_history_toggle)
	_history_toggle.tooltip_text = "過去の読取値です。現在の状態は再測定してください。最新3件を表示。"
	_history_scroll = _scroll(content)
	_history_scroll.custom_minimum_size.y = 76
	_history_scroll.size_flags_vertical = Control.SIZE_FILL
	_history_scroll.visible = false
	_measurements = _column(_history_scroll)
	_measurements.add_theme_constant_override("separation", 4)
	_show_operation_tab(0)


func _operation_page(parent: Control, node_name: String) -> VBoxContainer:
	var page := _column(parent)
	page.name = node_name
	page.size_flags_vertical = Control.SIZE_EXPAND_FILL
	page.add_theme_constant_override("separation", 4)
	_operation_pages.append(page)
	var scroll := _scroll(page)
	scroll.follow_focus = true
	var fields := _column(scroll)
	fields.add_theme_constant_override("separation", 4)
	return fields


func _show_operation_tab(index: int) -> void:
	_active_tab = index
	for page in range(_operation_pages.size()):
		_operation_pages[page].visible = page == index
	for button in range(_tab_buttons.size()):
		_tab_buttons[button].set_pressed_no_signal(button == index)


func _toggle_history() -> void:
	_history_scroll.visible = not _history_scroll.visible
	_update_history_heading()


func _update_history_heading() -> void:
	var count := int(_measurements.get_meta("reading_count", 0))
	_history_toggle.text = ("▾" if _history_scroll.visible else "▸") + " 測定履歴（最新 %d 件）" % count


func _toggle_filter() -> void:
	var fields: Control = _filtrate.get_parent().get_parent()
	fields.visible = not fields.visible
	var toggle: Button = find_child("FilterToggle", true, false)
	toggle.text = "▾ ろ過" if fields.visible else "▸ ろ過"
	if fields.visible:
		_reveal_filter.call_deferred(fields)


func _reveal_filter(fields: Control) -> void:
	if not is_inside_tree():
		return
	var tree := get_tree()
	await tree.process_frame
	await tree.process_frame
	if not is_inside_tree() or not is_instance_valid(fields):
		return
	var scroll: ScrollContainer = fields.get_parent().get_parent()
	scroll.ensure_control_visible(find_child("FilterButton", true, false))


func _build_notebook(parent: Control) -> void:
	var panel := PanelContainer.new()
	panel.custom_minimum_size.y = 236
	parent.add_child(panel)
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 4)
	panel.add_child(rows)
	var header := HBoxContainer.new()
	rows.add_child(header)
	header.add_child(_label("研究ノート", "SectionTitle"))
	_log_count = _label("0 操作", "NoteLabel")
	header.add_child(_log_count)
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	_time_label = _label("t = 0 s", "MonoLabel")
	_time_label.name = "ElapsedTime"
	header.add_child(_time_label)
	header.add_child(_label("時間を進める", "NoteLabel"))
	for seconds: int in [1, 10, 60, 600]:
		_compact(_button(header, "+%d s" % seconds, _advance.bind(seconds), false, "Advance%d" % seconds))
	_log_scroll = _scroll(rows)
	_log_scroll.name = "ChronologicalLog"
	_log_scroll.follow_focus = true
	_log_rows = _column(_log_scroll)
	_log_rows.add_theme_constant_override("separation", 0)
	_warning_band = _label("", "WarningLabel")
	_warning_band.name = "ModelWarningBand"
	_warning_band.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	rows.add_child(_warning_band)


func perform(operation: Dictionary) -> Dictionary:
	if session == null or not _ready_for_operations:
		return _failure("実験シミュレーションに接続していません。")
	last_result = session.execute_json(JSON.stringify(operation))
	if not last_result.get("ok", false):
		_show_result_error(last_result)
		return last_result
	_accept_state(last_result)
	_set_status("✓ 操作を記録しました")
	_scroll_log_to_end.call_deferred()
	return last_result


func _scroll_log_to_end() -> void:
	# The player can navigate away before the deferred layout pass runs.
	if not is_inside_tree():
		return
	var tree := get_tree()
	await tree.process_frame
	await tree.process_frame
	if is_inside_tree() and is_instance_valid(_log_scroll):
		_log_scroll.scroll_vertical = int(_log_scroll.get_v_scroll_bar().max_value)


func refresh_state() -> void:
	if session == null:
		return
	var response: Dictionary = session.get_player_state()
	if not response.get("ok", false):
		_show_result_error(response)
		return
	_accept_state(response)


func select_vessel(id: String) -> void:
	if not _vessels.has(id):
		return
	selected_id = id
	_render_selection()
	for button: Button in _cards.get_children():
		button.set_pressed_no_signal(str(button.get_meta("vessel_id", "")) == id)
	for button: Button in _reagent_rows.get_children():
		button.set_pressed_no_signal(str(button.get_meta("vessel_id", "")) == id)
	_select_option(_destination, id)
	if str(_vessels[id].get("role", "")) == "reagent":
		_select_option(_source, id)
		_select_option(_destination, "beaker" if NotebookWorkspace.is_challenge() else "beaker-1")


func save_experiment() -> Dictionary:
	if session == null or not _ready_for_operations:
		return _failure("保存できる実験がありません。")
	var response: Dictionary = session.export_record_json()
	if not response.get("ok", false):
		_show_result_error(response)
		return response
	var record: String = str(response.get("json", ""))
	if record.is_empty():
		return _failure("実験記録を取得できませんでした。")
	var file := FileAccess.open(save_path, FileAccess.WRITE)
	if file == null:
		return _failure("実験記録を保存できませんでした。保存先を確認してください。")
	file.store_string(record)
	file.flush()
	var write_error := file.get_error()
	file.close()
	if write_error != OK:
		return _failure("実験記録の書き込みに失敗しました。")
	_set_status("✓ 実験記録を保存しました")
	return {"ok": true, "path": save_path}


func load_experiment() -> Dictionary:
	if session == null:
		return _failure("実験シミュレーションに接続していません。")
	if not FileAccess.file_exists(save_path):
		return _failure("保存された実験記録がありません。先に「保存」を実行してください。")
	var file := FileAccess.open(save_path, FileAccess.READ)
	if file == null:
		return _failure("保存された実験記録を開けませんでした。")
	var record := file.get_as_text()
	var read_error := file.get_error()
	file.close()
	if read_error != OK and read_error != ERR_FILE_EOF:
		return _failure("実験記録の読み込みに失敗しました。")
	_expanded_log.clear()
	last_result = session.replay_record_json(record)
	if not last_result.get("ok", false):
		_show_result_error(last_result)
		return last_result
	_ready_for_operations = true
	_set_actions_enabled(true)
	_accept_state(last_result)
	NotebookWorkspace.active_template = 0
	_set_status("✓ 保存記録を再生しました")
	return last_result


func _reset_experiment() -> void:
	if session == null:
		return
	last_result = session.load_scenario("salt-lake-v1" if NotebookWorkspace.is_challenge() else SCENARIO, SEED)
	if not last_result.get("ok", false):
		_show_result_error(last_result)
		_set_actions_enabled(false)
		return
	selected_id = "unknown-a" if NotebookWorkspace.is_challenge() else "beaker-1"
	NotebookWorkspace.active_template = 0
	_expanded_log.clear()
	_ready_for_operations = true
	_set_actions_enabled(true)
	_accept_state(last_result)
	_set_status("課題の試料を調べられます" if NotebookWorkspace.is_challenge() else "自由実験を開始できます")


func _accept_state(response: Dictionary) -> void:
	var state: Dictionary = response.get("state", response)
	if not state.has("vessels"):
		_show_error("容器の状態を取得できませんでした。実験台を初期化してください。")
		return
	player_state = state
	var heaters: Array = state.get("heaters", [])
	if not heaters.is_empty():
		_power.max_value = float(heaters[0].maximum_power_w)
	_vessels.clear()
	for vessel: Dictionary in state.get("vessels", []):
		_vessels[str(vessel.id)] = vessel
	if not _vessels.has(selected_id):
		selected_id = "unknown-a" if _vessels.has("unknown-a") else "beaker-1"
	_render_library()
	_render_cards()
	_render_options()
	_render_selection()
	_render_log()
	_time_label.text = "t = %.0f s" % float(state.get("elapsed_s", 0))


func _render_library() -> void:
	_clear(_reagent_rows)
	_clear(_apparatus_rows)
	_clear(_indicator_rows)
	for vessel: Dictionary in player_state.get("vessels", []):
		if str(vessel.get("role", "")) != "reagent":
			continue
		var id := str(vessel.id)
		var button := Button.new()
		button.text = "%s\n%.1f mL" % [str(vessel.label), float(vessel.get("volume_ml", 0))]
		button.name = "Reagent_" + id
		button.alignment = HORIZONTAL_ALIGNMENT_LEFT
		button.custom_minimum_size.y = 68
		button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		button.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		button.toggle_mode = true
		button.set_pressed_no_signal(id == selected_id)
		button.set_meta("vessel_id", id)
		button.tooltip_text = str(vessel.label) + "\n" + str(vessel.get("appearance", ""))
		button.pressed.connect(select_vessel.bind(id))
		_reagent_rows.add_child(button)
	for instrument: Dictionary in player_state.get("instruments", []):
		_apparatus_rows.add_child(_label("・" + str(instrument.label), "MutedLabel"))
	_apparatus_rows.add_child(_label("・恒温槽 / ヒーター", "MutedLabel"))
	_apparatus_rows.add_child(_label("・ろ紙", "MutedLabel"))
	for indicator: Dictionary in player_state.get("indicators", []):
		var button := Button.new()
		button.text = str(indicator.label)
		button.alignment = HORIZONTAL_ALIGNMENT_LEFT
		button.pressed.connect(_choose_indicator.bind(str(indicator.id)))
		_indicator_rows.add_child(button)


func _render_cards() -> void:
	_clear(_cards)
	for vessel: Dictionary in player_state.get("vessels", []):
		if str(vessel.get("role", "")) == "reagent":
			continue
		var id := str(vessel.id)
		var button := Button.new()
		button.name = "Vessel_" + id
		button.custom_minimum_size = Vector2(0, 128)
		button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		button.toggle_mode = true
		button.set_pressed_no_signal(id == selected_id)
		button.set_meta("vessel_id", id)
		button.tooltip_text = "%s：%s" % [str(vessel.label), str(vessel.get("appearance", ""))]
		button.pressed.connect(select_vessel.bind(id))
		_cards.add_child(button)
		var margin := MarginContainer.new()
		margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
		for side in ["left", "right", "top", "bottom"]:
			margin.add_theme_constant_override("margin_" + side, 8)
		button.add_child(margin)
		var rows := VBoxContainer.new()
		rows.add_theme_constant_override("separation", 4)
		margin.add_child(rows)
		var header := HBoxContainer.new()
		rows.add_child(header)
		var title := _label(str(vessel.label), "SectionTitle")
		title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		title.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		header.add_child(title)
		var sketch := VesselSketch.new()
		sketch.data = vessel
		sketch.custom_minimum_size = Vector2(80, 60)
		sketch.solid_color = _color(str(vessel.get("appearance_color", "Unspecified")))
		var middle := HBoxContainer.new()
		rows.add_child(middle)
		middle.add_child(sketch)
		var values := _column(middle)
		values.add_theme_constant_override("separation", 0)
		var volume := _label("≈ %.1f mL" % _clean_zero(float(vessel.get("volume_ml", 0))), "MonoLabel")
		volume.add_theme_font_size_override("font_size", 16)
		values.add_child(volume)
		volume.tooltip_text = "容量 %.0f mL。液面は容量比、数値は溶媒液量基準の概算です。" % float(vessel.get("capacity_ml", 0))
		values.add_child(_label("≈ %.1f °C" % (float(vessel.get("temperature_k", 273.15)) - 273.15), "MonoLabel"))
		var bath := "槽なし"
		if vessel.get("bath_k") != null:
			bath = "槽 %.1f °C" % (float(vessel.bath_k) - 273.15)
		var heating := _label("%s / %.0f W" % [bath, _clean_zero(float(vessel.get("heater_w", 0)))], "MonoLabel")
		heating.add_theme_font_size_override("font_size", 12)
		values.add_child(heating)
		var appearance_text := str(vessel.get("appearance", "未観察"))
		var appearance_color := str(vessel.get("appearance_color", "Unspecified"))
		if appearance_color != "Unspecified":
			appearance_text += " / " + _color_name(appearance_color)
		if vessel.get("indicator_color") != null:
			appearance_text += " / 指示薬 " + _color_name(str(vessel.indicator_color))
		var appearance := _label(appearance_text, "NoteLabel")
		appearance.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		rows.add_child(appearance)
		button.tooltip_text += "\n" + appearance_text + "\n" + heating.text
		_mouse_passthrough(margin)


func _render_options() -> void:
	var previous_source := _option_value(_source)
	var previous_destination := _option_value(_destination)
	var previous_filtrate := _option_value(_filtrate)
	_source.clear()
	_destination.clear()
	_filtrate.clear()
	for vessel: Dictionary in player_state.get("vessels", []):
		var id := str(vessel.id)
		if str(vessel.get("role", "")) == "paper":
			continue
		_add_option(_source, str(vessel.label), id)
		_add_option(_destination, str(vessel.label), id)
		if str(vessel.get("role", "")) == "bench":
			_add_option(_filtrate, str(vessel.label), id)
	_select_option(_source, previous_source if not previous_source.is_empty() else "silver")
	_select_option(_destination, previous_destination if not previous_destination.is_empty() else "beaker-1")
	_select_option(_filtrate, previous_filtrate if not previous_filtrate.is_empty() else "beaker-2")
	for pair in [[_paper, "paper", "paper"], [_wash_source, "reagent", "saturated-brine"], [_wash_waste, "bench", "waste"]]:
		var option: OptionButton = pair[0]
		var previous := _option_value(option)
		option.clear()
		for vessel: Dictionary in player_state.get("vessels", []):
			if str(vessel.get("role", "")) == pair[1] or (option == _wash_source and str(vessel.get("role", "")) == "bench"):
				_add_option(option, str(vessel.label), str(vessel.id))
		_select_option(option, previous if not previous.is_empty() else pair[2])
	var previous_instrument := _option_value(_instrument)
	_instrument.clear()
	for instrument: Dictionary in player_state.get("instruments", []):
		_add_option(_instrument, str(instrument.label), str(instrument.id))
	_select_option(_instrument, previous_instrument)
	_sync_tare()
	var previous_indicator := _option_value(_indicator)
	_indicator.clear()
	for indicator: Dictionary in player_state.get("indicators", []):
		_add_option(_indicator, str(indicator.label), str(indicator.id))
	_select_option(_indicator, previous_indicator)


func _render_selection() -> void:
	if not _vessels.has(selected_id):
		return
	var vessel: Dictionary = _vessels[selected_id]
	_selected_label.text = str(vessel.label)
	_selected_label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	var bath := "槽なし"
	if vessel.get("bath_k") != null:
		bath = "槽 %.1f °C" % (float(vessel.bath_k) - 273.15)
	_detail_label.text = "≈ %.1f / %.0f mL · ≈ %.1f °C\n%s · %.0f W · %s" % [
		_clean_zero(float(vessel.get("volume_ml", 0))), float(vessel.get("capacity_ml", 0)),
		float(vessel.get("temperature_k", 273.15)) - 273.15, bath,
		_clean_zero(float(vessel.get("heater_w", 0))), str(vessel.get("appearance", "未観察")),
	]
	_detail_label.tooltip_text = _detail_label.text + "\n液量・温度は概算です。指示薬は瞬時の観測値です。"
	_clear(_measurements)
	var count := 0
	var log_entries: Array = player_state.get("log", [])
	for index in range(log_entries.size() - 1, -1, -1):
		var report: Dictionary = log_entries[index].get("report", {})
		for reading: Dictionary in report.get("measurements", []):
			if str(reading.get("vessel", "")) == selected_id and count < 3:
				var label := _wrapped(_measurement_text(reading), "MonoLabel")
				label.add_theme_font_size_override("font_size", 12)
				label.tooltip_text = _measurement_tooltip(reading)
				_measurements.add_child(label)
				count += 1
	if count == 0:
		_measurements.add_child(_label("未測定 — 計器で調べてください", "NoteLabel"))
	_measurements.set_meta("reading_count", count)
	_update_history_heading()


func _entry_notices(entry: Dictionary) -> Array:
	var notices: Array = entry.get("report", {}).get("notices", []).duplicate(true)
	var operation: Dictionary = entry.get("operation", {})
	if operation.has("Transfer") or operation.has("WeighAdd"):
		notices.append("IdealDispensingUI")
	return notices


func _notice_key(notice: Variant) -> String:
	return JSON.stringify(notice)


func _render_log() -> void:
	_clear(_log_rows)
	var entries: Array = player_state.get("log", [])
	_log_count.text = "%d 操作 / 行をクリックで詳細" % entries.size()
	var seen: Dictionary = {}
	var warnings: Array[String] = []
	for index in range(entries.size()):
		var entry: Dictionary = entries[index]
		var report: Dictionary = entry.get("report", {})
		var notices := _entry_notices(entry)
		var first_notices: Array[String] = []
		var distinct: Dictionary = {}
		for notice: Variant in notices:
			var key := _notice_key(notice)
			if distinct.has(key):
				continue
			distinct[key] = true
			if not seen.has(key):
				seen[key] = true
				var text := _notice_text(notice)
				first_notices.append("△ 初出：" + text)
				warnings.append(text)
		var row := _column(_log_rows)
		row.add_theme_constant_override("separation", 0)
		var button := Button.new()
		button.name = "LogEntry%d" % index
		button.set_meta("entry_index", index)
		button.text = "%s [%03d]  t = %.0f s   %s%s" % [
			"▾" if _expanded_log.has(index) else "▸", index + 1, float(report.get("time_s", 0)),
			_entry_summary(entry), "  △ %d" % distinct.size() if not distinct.is_empty() else "",
		]
		button.alignment = HORIZONTAL_ALIGNMENT_LEFT
		button.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		button.add_theme_font_override("font", theme.get_font("font", "MonoLabel"))
		_compact(button)
		button.custom_minimum_size.y = 26
		for state: String in ["normal", "disabled"]:
			var style := theme.get_stylebox("panel", "DataRow" if index % 2 == 0 else "DataRowAlt")
			button.add_theme_stylebox_override(state, style)
		button.pressed.connect(_toggle_log_entry.bind(index))
		row.add_child(button)
		var details := _column(row)
		details.name = "Details"
		details.visible = _expanded_log.has(index)
		var lines: Array[String] = [_operation_text(entry.get("operation", {}), entry.get("transfer_volume_ml"))]
		for observation: Dictionary in report.get("observations", []):
			lines.append("観察：" + _observation_text(observation))
		for reading: Dictionary in report.get("measurements", []):
			lines.append(_measurement_text(reading))
			lines.append(_measurement_tooltip(reading))
		if report.get("indicator") is Dictionary:
			var reading: Dictionary = report.indicator
			lines.append("指示薬：%s → %s" % [_indicator_name(str(reading.get("indicator", ""))), _color_name(str(reading.get("color", "Unspecified")))])
		for line: String in lines:
			details.add_child(_wrapped(line, "NoteLabel"))
		for text: String in first_notices:
			details.add_child(_wrapped(text, "WarningLabel"))
		button.tooltip_text = "\n".join(lines + first_notices)
	if entries.is_empty():
		_log_rows.add_child(_label("記録はまだありません。試薬を移し、混合・観察・測定を試してください。", "MutedLabel"))
	_warning_band.text = "△ 平衡：25 °C ／ 熱：15–35 °C ／ 分注誤差は未対応（正確な分注） · 注意 %d 種［詳細はホバー］" % warnings.size()
	_warning_band.tooltip_text = "体積は溶媒液量基準の近似。器具の許容誤差・残液は未対応です。\n" + "\n".join(warnings)


func _toggle_log_entry(index: int) -> void:
	if _expanded_log.has(index):
		_expanded_log.erase(index)
	else:
		_expanded_log[index] = true
	var scroll_position := _log_scroll.scroll_vertical
	_render_log()
	_log_scroll.set_deferred("scroll_vertical", scroll_position)
	if _expanded_log.has(index):
		_reveal_log_heading.call_deferred(index)


func _reveal_log_heading(index: int) -> void:
	if not is_inside_tree():
		return
	var tree := get_tree()
	await tree.process_frame
	await tree.process_frame
	if not is_inside_tree():
		return
	var heading := find_child("LogEntry%d" % index, true, false) as Button
	if is_instance_valid(heading) and _expanded_log.has(index):
		_log_scroll.ensure_control_visible(heading)


func _entry_summary(entry: Dictionary) -> String:
	var report: Dictionary = entry.get("report", {})
	var text := _operation_text(entry.get("operation", {}), entry.get("transfer_volume_ml"))
	var readings: Array = report.get("measurements", [])
	if not readings.is_empty():
		text += " → " + _measurement_value(readings[0])
	elif report.get("indicator") is Dictionary:
		text += " → " + _color_name(str(report.indicator.get("color", "Unspecified")))
	elif not report.get("observations", []).is_empty():
		text += " → " + _observation_text(report.observations[0]).get_slice(" / ", 1)
	return text


func _sync_dispensing_tool() -> void:
	var tool := _option_value(_dispensing_tool)
	var mass := tool == "mass"
	_amount.suffix = "g" if mass else "mL"
	_amount.max_value = 10000 if mass else (5 if tool == "dropper" else 100)
	_amount.editable = tool != "pipette"
	if tool == "pipette":
		_amount.value = 10


func _transfer() -> void:
	if _option_value(_dispensing_tool) == "mass":
		_weigh_add()
		return
	if _option_value(_selection) == "Solid":
		_failure("固相は体積で分取できません。秤量皿を選び、g で指定してください。")
		return
	var source: Dictionary = _vessels.get(_option_value(_source), {})
	var available := float(source.get("volume_ml", 0))
	if available <= 0 or _amount.value > available + 1e-9:
		_failure("移す元の液量が足りません。指定量と移す元を確認してください。")
		return
	perform({"Transfer": {"from": _option_value(_source), "to": _option_value(_destination), "fraction": minf(_amount.value / available, 1.0), "selection": _option_value(_selection)}})


func _weigh_add() -> void:
	perform({"WeighAdd": {"from": _option_value(_source), "to": _option_value(_destination), "mass_kg": _amount.value / 1000.0, "selection": _option_value(_selection)}})


func _set_heater(power: float) -> void:
	var heaters: Array = player_state.get("heaters", [])
	var heater_id: String = str(heaters[0].id) if not heaters.is_empty() else "heater-1"
	perform({"SetHeater": {"heater": heater_id, "vessel": selected_id, "power_w": power, "evaporation_fraction": 0.0}})


func _advance(seconds: int) -> void:
	perform({"Advance": {"seconds": seconds}})


func _filter() -> void:
	var fields := {"from": selected_id, "filtrate": _option_value(_filtrate), "paper": _option_value(_paper)}
	if _option_value(_filter_mode) == "wet":
		fields["retained_liquid_fraction"] = 0.05
		perform({"FilterWet": fields})
	else:
		perform({"Filter": fields})


func _wash() -> void:
	perform({"WashCrystals": {"paper": _option_value(_paper), "wash": _option_value(_wash_source), "waste": _option_value(_wash_waste), "wash_water_kg": _wash_amount.value / 1000.0, "displacement_fraction": 0.98}})


func _heat_action() -> void:
	match _option_value(_heat_mode):
		"evaporate": perform({"EvaporateFor": {"vessel": selected_id, "seconds": _evap_seconds.value, "power_w": _evap_power.value}})
		"evaporate_amount": perform({"Evaporate": {"vessel": selected_id, "water_kg": _evap_water.value / 1000.0}})
		"dry": perform({"Dry": {"vessel": selected_id}})
		_: _set_heater(_power.value)


func _sync_heat_mode() -> void:
	var mode := _option_value(_heat_mode)
	_evap_water.get_parent().visible = mode == "evaporate_amount"
	_evap_seconds.get_parent().visible = mode == "evaporate"
	_evap_power.get_parent().visible = mode == "evaporate"
	_bath.get_parent().visible = mode == "heater"
	_power.get_parent().visible = mode == "heater"
	_bath_actions.visible = mode == "heater"
	_stop_heat.visible = mode == "heater"
	_heat_note.theme_type_variation = "NoteLabel" if mode == "heater" else "WarningLabel"
	_heat_note.text = {
		"heater": "下の時間操作で加熱が進みます。\n熱モデル：15–35 °C ／ 蒸発への熱配分 0 %。",
		"evaporate": "△ 指定時間、全容器・他の加熱器も進みます。蒸発は潜熱に出力を配分する近似。反応熱は未評価です。",
		"evaporate_amount": "△ 水基準の溶媒量を除きます。気液平衡・反応熱は未評価の近似です。",
		"dry": "△ 自由水を除いた残渣。結晶水の脱離・物相同定は未対応です。",
	}.get(mode, "")
	var execute: Button = find_child("SetHeaterButton", true, false)
	if execute != null:
		execute.text = {"heater": "加熱を設定", "evaporate": "指定時間の蒸発", "evaporate_amount": "指定量の蒸発", "dry": "乾燥する"}.get(mode, "実行")


func _measure() -> void:
	var instrument := _option_value(_instrument)
	var tare_kg := _tare.value / 1000.0 if instrument == "balance" else 0.0
	perform({"Measure": {"vessel": selected_id, "instrument": instrument, "tare_kg": tare_kg}})


func _sync_tare() -> void:
	_tare.editable = _option_value(_instrument) == "balance"
	_tare.get_parent().visible = _tare.editable


func _choose_indicator(id: String) -> void:
	_select_option(_indicator, id)
	_show_operation_tab(2)
	_set_status("指示薬を選択しました")


func _indicate() -> void:
	perform({"Indicate": {"vessel": selected_id, "indicator": _option_value(_indicator)}})


func _operation_text(operation: Dictionary, transfer_volume: Variant = null) -> String:
	if operation.is_empty():
		return "操作"
	var kind := str(operation.keys()[0])
	var data: Dictionary = operation[kind]
	var vessel := _vessel_name(str(data.get("vessel", "")))
	match kind:
		"Transfer":
			var quantity := "≈ %.2f mL" % float(transfer_volume) if transfer_volume != null else "固相の分取"
			return "%s → %s / %s を移す" % [_vessel_name(str(data.get("from", ""))), _vessel_name(str(data.get("to", ""))), quantity]
		"WeighAdd":
			return "%s → %s / %.3f g を分取" % [_vessel_name(str(data.get("from", ""))), _vessel_name(str(data.get("to", ""))), float(data.get("mass_kg", 0)) * 1000]
		"Mix":
			return vessel + " / 混合"
		"Observe":
			return vessel + " / 観察"
		"SetBath":
			return vessel + (" / 恒温槽を外す" if data.get("temperature_k") == null else " / 恒温槽 %.1f °C" % (float(data.temperature_k) - 273.15))
		"SetHeater":
			return "%s / 加熱 %.0f W" % [vessel, float(data.get("power_w", 0))]
		"Advance":
			return "時間を %.0f s 進行" % float(data.get("seconds", 0))
		"Filter":
			return "%s → %s + ろ紙 / ろ過" % [_vessel_name(str(data.get("from", ""))), _vessel_name(str(data.get("filtrate", "")))]
		"Measure":
			return vessel + " / " + _instrument_name(str(data.get("instrument", "")))
		"FlameTest":
			return vessel + " / 炎色反応"
		"FilterWet":
			return _vessel_name(str(data.get("from", ""))) + " / 湿式ろ過（付着母液あり）"
		"WashCrystals":
			return "%s / %s %.1f mLで洗浄" % [_vessel_name(str(data.get("paper", ""))), _vessel_name(str(data.get("wash", ""))), float(data.get("wash_water_kg", 0)) * 1000]
		"EvaporateFor":
			return "%s / 蒸発 %.0f s · %.0f W" % [vessel, float(data.get("seconds", 0)), float(data.get("power_w", 0))]
		"Evaporate":
			return "%s / 水基準 %.1f mL を蒸発" % [vessel, float(data.get("water_kg", 0)) * 1000]
		"Dry":
			return vessel + " / 乾燥"
		"Indicate":
			return vessel + " / " + _indicator_name(str(data.get("indicator", "")))
	return "記録された操作"


func _measurement_parts(reading: Dictionary) -> Dictionary:
	var factor := 1.0
	var offset := 0.0
	var unit := "pH"
	match str(reading.get("unit", "")):
		"Kilogram":
			factor = 1000.0
			unit = "g"
		"Kelvin":
			offset = -273.15
			unit = "°C"
		"CubicMetre":
			factor = 1000000.0
			unit = "mL"
	return {
		"unit": unit, "factor": factor,
		"value": float(reading.get("value", 0)) * factor + offset,
		"resolution": float(reading.get("resolution", 0)) * factor,
		"uncertainty": float(reading.get("standard_uncertainty", 0)) * factor,
		"bound": float(reading.get("maximum_error", 0)) * factor,
		"calibration": "校正済み" if str(reading.get("calibration", "")) == "Calibrated" else "未校正",
	}


func _measurement_value(reading: Dictionary) -> String:
	var parts := _measurement_parts(reading)
	return "%s%s ±%s%s" % [
		"pH " if parts.unit == "pH" else "", _number(parts.value, parts.resolution),
		_number(parts.uncertainty, parts.resolution * 0.1), "" if parts.unit == "pH" else " " + parts.unit,
	]


func _measurement_text(reading: Dictionary) -> String:
	var parts := _measurement_parts(reading)
	return "%s：%s\n分解能 %s / %s / t = %.0f s" % [
		_instrument_name(str(reading.get("instrument", ""))), _measurement_value(reading),
		_number(parts.resolution, parts.resolution), parts.calibration, float(reading.get("time_s", 0)),
	]


func _measurement_tooltip(reading: Dictionary) -> String:
	var parts := _measurement_parts(reading)
	return "± は標準不確かさ（u）。誤差上限 %s %s ／ 分解能 %s %s ／ %s\n測定時刻 t = %.0f s。過去の読取値であり、現在値ではありません。" % [
		_number(parts.bound, parts.resolution * 0.1), parts.unit,
		_number(parts.resolution, parts.resolution), parts.unit, parts.calibration, float(reading.get("time_s", 0)),
	]


func _observation_text(observation: Dictionary) -> String:
	var kind: Variant = observation.get("kind", "NoVisibleChange")
	var name := str(kind)
	var details: Dictionary = {}
	if kind is Dictionary and not kind.is_empty():
		name = str(kind.keys()[0])
		if kind[name] is Dictionary:
			details = kind[name]
	var text := "観察（詳細表示は未対応）"
	match name:
		"NoVisibleChange": text = "目立った変化なし"
		"PrecipitateAppeared": text = "沈殿が現れた（%s）" % _color_name(str(details.get("color", "Unspecified")))
		"SolidDisappeared": text = "固体が見えなくなった"
		"Turbid": text = "濁りが見られる（%s）" % _color_name(str(details.get("color", "Unspecified")))
		"SolidPresent": text = "固体が見られる（%s）" % _color_name(str(details.get("color", "Unspecified")))
		"SolventLevelFell": text = "液面が下がった"
		"FlameColor": text = "炎色：" + _color_name(str(details.get("color", "Unspecified")))
		"FlameMasked": text = "強い黄色のため、他の弱い色の有無は判定できません"
	return _vessel_name(str(observation.get("vessel", ""))) + " / " + text


func _notice_text(notice: Variant) -> String:
	if notice is String and notice == "IdealDispensingUI":
		return "分注器具の許容誤差・残液は未対応。正確な分注として扱います。体積は溶媒液量基準の近似です。"
	if notice is Dictionary and not notice.is_empty():
		var key := str(notice.keys()[0])
		var details: Dictionary = notice[key] if notice[key] is Dictionary else {}
		return _vessel_name(str(details.get("vessel", ""))) + " / " + str(NOTICE_TEXT.get(key, "モデルの適用範囲に注意してください。"))
	return str(NOTICE_TEXT.get(str(notice), "モデルの適用範囲に注意してください。"))


func _instrument_name(id: String) -> String:
	for item: Dictionary in player_state.get("instruments", []):
		if str(item.id) == id:
			return str(item.label)
	return "計器"


func _indicator_name(id: String) -> String:
	for item: Dictionary in player_state.get("indicators", []):
		if str(item.id) == id:
			return str(item.label)
	return "指示薬"


func _vessel_name(id: String) -> String:
	return str(_vessels[id].get("label", "容器")) if _vessels.has(id) else "容器"


func _color(value: String) -> Color:
	return Color.from_string(str(COLORS.get(value, value)), Color("93A1B0"))


func _color_name(value: String) -> String:
	return str(COLOR_NAMES.get(value, value))


func _number(value: float, resolution: float) -> String:
	var digits := 3
	if resolution > 0:
		digits = clampi(int(ceil(-log(resolution) / log(10.0))), 0, 6)
	return ("%.*f" % [digits, _clean_zero(value)])


func _clean_zero(value: float) -> float:
	return 0.0 if value == 0.0 else value


func _set_status(message: String) -> void:
	status_label.text = message
	status_label.theme_type_variation = "SuccessLabel"
	error_label.text = ""
	error_label.tooltip_text = ""


func _show_error(message: String) -> void:
	status_label.text = "! 操作を確認してください"
	status_label.theme_type_variation = "DangerLabel"
	error_label.text = message
	error_label.tooltip_text = message


func _show_result_error(response: Dictionary) -> void:
	var error: Dictionary = response.get("error", {})
	_show_error(str(error.get("message", "操作を完了できませんでした。条件を確認してください。")))


func _failure(message: String) -> Dictionary:
	_show_error(message)
	return {"ok": false, "error": {"kind": "UiError", "message": message}}


func _set_actions_enabled(enabled: bool) -> void:
	for button: Button in _actions:
		button.disabled = not enabled


func _panel(parent: Control, title: String, width: int = 0) -> VBoxContainer:
	var panel := PanelContainer.new()
	panel.custom_minimum_size.x = width
	parent.add_child(panel)
	var content := _column(panel)
	content.add_child(_label(title, "PanelTitle"))
	return content


func _compact(control: Control) -> void:
	for state: String in ["normal", "hover", "pressed", "disabled", "focus"]:
		var base := "LineEdit" if control is LineEdit else "Button"
		if not theme.has_stylebox(state, base):
			continue
		var source_state := "pressed" if state == "normal" and control.theme_type_variation == "AccentButton" else state
		var style: StyleBox = theme.get_stylebox(source_state, base).duplicate()
		style.content_margin_top = 3
		style.content_margin_bottom = 3
		control.add_theme_stylebox_override(state, style)
	control.custom_minimum_size.y = 28


func _column(parent: Node) -> VBoxContainer:
	var column := VBoxContainer.new()
	column.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(column)
	return column


func _scroll(parent: Control) -> ScrollContainer:
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_SHOW_ALWAYS
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	var bar := scroll.get_v_scroll_bar()
	bar.custom_minimum_size.x = 8
	for state: String in ["scroll", "grabber", "grabber_highlight", "grabber_pressed"]:
		var style: StyleBoxFlat = theme.get_stylebox(state, "VScrollBar").duplicate()
		style.content_margin_left = 4
		style.content_margin_right = 4
		bar.add_theme_stylebox_override(state, style)
	parent.add_child(scroll)
	return scroll


func _label(value: String, variant: String = "") -> Label:
	var label := Label.new()
	label.text = value
	label.theme_type_variation = variant
	return label


func _wrapped(value: String, variant: String = "") -> Label:
	var label := _label(value, variant)
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	return label


func _section(parent: Control, title: String) -> void:
	parent.add_child(HSeparator.new())
	parent.add_child(_label(title, "SectionTitle"))


func _button(parent: Control, text: String, action: Callable, accent: bool = false, node_name: String = "") -> Button:
	var button := Button.new()
	button.text = text
	if not node_name.is_empty():
		button.name = node_name
	if accent:
		button.theme_type_variation = "AccentButton"
	button.pressed.connect(action)
	parent.add_child(button)
	_actions.append(button)
	return button


func _option(parent: Control, title: String, node_name: String) -> OptionButton:
	var row := HBoxContainer.new()
	parent.add_child(row)
	var label := _label(title, "MutedLabel")
	label.custom_minimum_size.x = 88
	row.add_child(label)
	var option := OptionButton.new()
	option.name = node_name
	option.fit_to_longest_item = false
	option.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	option.add_theme_stylebox_override("normal", theme.get_stylebox("normal", "Button"))
	option.add_theme_stylebox_override("hover", theme.get_stylebox("hover", "Button"))
	option.add_theme_stylebox_override("pressed", theme.get_stylebox("pressed", "Button"))
	option.add_theme_stylebox_override("focus", theme.get_stylebox("focus", "Button"))
	row.add_child(option)
	_compact(option)
	return option


func _spin(parent: Control, title: String, unit: String, minimum: float, maximum: float, step: float, initial: float, node_name: String) -> SpinBox:
	var row := HBoxContainer.new()
	parent.add_child(row)
	var label := _label(title, "MutedLabel")
	label.custom_minimum_size.x = 100
	row.add_child(label)
	var spin := SpinBox.new()
	spin.name = node_name
	spin.min_value = minimum
	spin.max_value = maximum
	spin.step = step
	spin.value = initial
	spin.suffix = unit
	spin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	spin.get_line_edit().add_theme_font_override("font", theme.get_font("font", "MonoLabel"))
	row.add_child(spin)
	_compact(spin.get_line_edit())
	return spin


func _add_option(option: OptionButton, label: String, value: String) -> void:
	option.add_item(label)
	option.set_item_metadata(option.item_count - 1, value)


func _select_option(option: OptionButton, value: String) -> void:
	for index in range(option.item_count):
		if str(option.get_item_metadata(index)) == value:
			option.select(index)
			return


func _option_value(option: OptionButton) -> String:
	return str(option.get_item_metadata(option.selected)) if option.selected >= 0 else ""


func _mouse_passthrough(node: Control) -> void:
	node.mouse_filter = Control.MOUSE_FILTER_IGNORE
	for child: Control in node.get_children():
		_mouse_passthrough(child)


func _clear(parent: Node) -> void:
	for child in parent.get_children():
		parent.remove_child(child)
		child.queue_free()
