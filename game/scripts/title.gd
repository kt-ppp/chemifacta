extends Control
## Entry and short request scene. No sample identity or procedure is revealed.
const View = preload("res://scripts/research_notebook.gd")
var status_label: Label
var intro := false
var _shell: VBoxContainer


func _ready() -> void:
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for side in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, 48)
	add_child(margin)
	_shell = View.column(margin)
	show_title()


func _clear() -> void:
	for child in _shell.get_children():
		_shell.remove_child(child)
		child.queue_free()


func show_title() -> void:
	intro = false
	_clear()
	_shell.add_child(View.label("CHEMIFACTA", "ScreenTitle"))
	_shell.add_child(View.label("物質を調べ、製法を発明する。", "MutedLabel"))
	var space := Control.new()
	space.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_shell.add_child(space)
	var body := View.row(_shell)
	body.add_theme_constant_override("separation", 32)
	var context := View.panel(body, "総合物質研究機関", 0)
	context.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	context.add_child(View.label("観察から、確かな知識へ", "PanelTitle"))
	context.add_child(View.label("仮説を立て、少量の試料で確かめる。\n得られた測定と失敗を記録し、\n社会で役立つ製法を育てていきます。", "", true))
	context.add_child(HSeparator.new())
	context.add_child(View.label("最初の研究課題  /  塩湖の鹹水", "SectionTitle"))
	context.add_child(View.label("交易都市の塩商組合から、品質の安定しない塩について依頼が届いています。", "MutedLabel", true))
	var actions := View.panel(body, "研究を始める", 336)
	var start := View.button(actions, "はじめから", start_new)
	start.name = "StartChallenge"
	start.theme_type_variation = "AccentButton"
	var resume := View.button(actions, "つづきから", continue_game)
	resume.name = "ContinueGame"
	var has_save := FileAccess.file_exists(NotebookWorkspace.SAVE_PATH)
	resume.disabled = not has_save
	if not has_save:
		var missing_save := View.label("保存がありません", "NoteLabel")
		missing_save.name = "NoSaveNotice"
		actions.add_child(missing_save)
	View.button(actions, "自由実験", func():
		NotebookWorkspace.start_free()
		get_tree().change_scene_to_file("res://scenes/lab_bench.tscn"))
	View.button(actions, "化学式ラボ", func(): get_tree().change_scene_to_file("res://scenes/formula_lab.tscn"))
	View.button(actions, "地域", func(): get_tree().change_scene_to_file("res://scenes/region.tscn"))
	View.button(actions, "地図", func(): get_tree().change_scene_to_file("res://scenes/region_map.tscn"))
	View.button(actions, "立地", func(): get_tree().change_scene_to_file("res://scenes/location_study.tscn"))
	status_label = View.label("保存枠は1つです。全体を保存すると置き換わります。", "NoteLabel", true)
	actions.add_child(status_label)
	var bottom := Control.new()
	bottom.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_shell.add_child(bottom)
	_shell.add_child(View.label("PHASE 0  /  実験・分析・再現性の縦切り", "MonoLabel"))
	_shell.add_child(View.label("△ 科学モデルには明示した近似があります。課題の条件・報酬は暫定のゲーム設定です。", "WarningLabel", true))


func start_new() -> void:
	var result: Dictionary = NotebookWorkspace.start_challenge()
	if not result.get("ok", false):
		status_label.text = str(result.error.message)
		status_label.theme_type_variation = "DangerLabel"
		return
	show_intro()


func continue_game() -> void:
	var result: Dictionary = NotebookWorkspace.load_workspace()
	if not result.get("ok", false):
		status_label.text = str(result.error.message)
		status_label.theme_type_variation = "DangerLabel"
		return
	if NotebookWorkspace.is_challenge() and NotebookWorkspace.intro_page < 3:
		show_intro()
	else:
		get_tree().change_scene_to_file("res://scenes/challenge.tscn" if NotebookWorkspace.is_challenge() else "res://scenes/lab_bench.tscn")


func show_intro() -> void:
	intro = true
	_clear()
	var page: int = NotebookWorkspace.intro_page
	_shell.add_child(View.label("CHEMIFACTA  /  新しい依頼", "ScreenTitle"))
	_shell.add_child(View.label("交易都市からの書簡  ·  %d / 3" % (page + 1), "MonoLabel"))
	var space := Control.new()
	space.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_shell.add_child(space)
	var panel := View.panel(_shell, ["塩湖の鹹水", "依頼主が求めるもの", "最初の実験へ"][page], 0)
	panel.add_child(View.label([
		"塩商組合の使者が、封をした試料瓶を研究機関へ届けました。\n\n「この鹹水を煮詰めて作る塩は、苦く、湿りやすいのです。\n土地や時季によって、品質も変わってしまいます。」",
		"「苦みの少ない良質な塩を、安定して作る方法を見つけてほしい。\n何が苦みの原因なのかも知りたい。」\n\n製法の指定はありません。提出した乾燥物を、組合の方法で検査します。\n測定には誤差があり、不合格の検査結果も次の研究に使えます。",
		"まず、試料を少量取り分けて調べてみましょう。\n水で薄め、試薬を加えたときの変化を観察するのも、一般的な調べ方です。\n\n本試料と試験用の分取を区別し、条件と観察をノートへ残してください。\n反応や製法は、研究済みの印によって解放されるものではありません。"
	][page], "", true))
	panel.add_child(View.label("△ 依頼・最低提出量・検査誤差・報酬は暫定のゲーム設定です。", "WarningLabel", true))
	var actions := View.row(panel)
	if page > 0:
		View.button(actions, "前へ", func():
			NotebookWorkspace.intro_page -= 1
			show_intro())
	var next := View.button(actions, "課題を開く" if page == 2 else "次へ", advance_intro)
	next.name = "NextIntro"
	next.theme_type_variation = "AccentButton"
	var bottom := Control.new()
	bottom.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_shell.add_child(bottom)


func advance_intro() -> void:
	NotebookWorkspace.intro_page += 1
	if NotebookWorkspace.intro_page >= 3:
		get_tree().change_scene_to_file("res://scenes/challenge.tscn")
	else:
		show_intro()
