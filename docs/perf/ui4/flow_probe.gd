extends SceneTree
## UI4 (docs/design/ui4-progress-bars.md 2.4, 4): the time from pressing 「はじめから」/「つづきから」
## to the region screen, and the first opening of the facility, in a fresh process with a window.
## Modes (after `--`): save | old-new | new-new | old-continue | new-continue.
##   old-*: the flow before UI4 (start_new / load_workspace, then change_scene_to_file).
##   new-*: the loading screen. Run `save` once first with the same XDG_DATA_HOME.
## `godot --path game --rendering-driver opengl3 --audio-driver Dummy -s <this> -- <mode>`.
func _initialize() -> void: run.call_deferred()
func ms(t: int) -> float: return (Time.get_ticks_usec() - t) / 1000.0
func run() -> void:
	var mode := OS.get_cmdline_user_args()[0]
	var sw := root.get_node("SandboxWorkspace")
	var loading: Script = load("res://scripts/loading_screen.gd")
	for i in 5: await process_frame
	if mode == "save":
		sw.start_new(123, "Probe", 8141, true)
		sw.advance_days(3)
		print("PROBE save ", root.get_node("NotebookWorkspace").save_workspace().get("ok"))
		quit()
		return
	change_scene_to_file("res://scenes/title.tscn")
	for i in 8: await process_frame
	var title := current_scene
	if mode.ends_with("-new"):
		title.show_name()
		await process_frame
	var t0 := Time.get_ticks_usec()
	if mode == "old-new":
		sw.start_new(123, "Probe", 8141, true)
		change_scene_to_file("res://scenes/region.tscn")
	elif mode == "old-continue":
		sw.load_workspace()
		change_scene_to_file("res://scenes/region.tscn")
	else:
		loading.show_in_scripts = true
		if mode == "new-new": title.start_new()
		else: title.continue_game()
	var shown := -1.0
	var frames_after := 0
	var t_change := -1.0
	while true:
		await process_frame
		if current_scene != null and current_scene.scene_file_path.ends_with("region.tscn"):
			if shown < 0.0: shown = ms(t0)
			frames_after += 1
			if frames_after == 4 and t_change < 0.0: t_change = ms(t0)
		if t_change >= 0.0 and not loading.busy: break
		if ms(t0) > 120000.0: break
	var t_end := ms(t0)
	print("PROBE %s region_current=%.0f region+3frames=%.0f screen_gone=%.0f timings=%s" % [mode, shown, t_change, t_end, loading.last_timings.map(func(r): return "%s=%.0f" % [r[0], r[1]])])
	for i in 20: await process_frame
	var t1 := Time.get_ticks_usec()
	change_scene_to_file("res://scenes/facility.tscn")
	var f := []
	for i in 4:
		var tf := Time.get_ticks_usec()
		await process_frame
		f.append("%.0f" % ms(tf))
	print("PROBE %s facility_first_open=%.0f frames=%s" % [mode, ms(t1), f])
	for i in 20: await process_frame
	change_scene_to_file("res://scenes/region.tscn")
	for i in 20: await process_frame
	t1 = Time.get_ticks_usec()
	change_scene_to_file("res://scenes/facility.tscn")
	f = []
	for i in 4:
		var tf := Time.get_ticks_usec()
		await process_frame
		f.append("%.0f" % ms(tf))
	print("PROBE %s facility_second_open=%.0f frames=%s" % [mode, ms(t1), f])
	quit()
