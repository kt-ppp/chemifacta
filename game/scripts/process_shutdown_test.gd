extends SceneTree
## Each case runs in its own OS process: a PASS line alone cannot prove safe shutdown.
const Data = preload("res://scripts/facility_data.gd")
const Runner = preload("res://scripts/process_runner.gd")
var failures := 0
var checks := 0

func _initialize() -> void:
	call_deferred("run")

func check(ok: bool, text: String) -> void:
	checks += 1
	if not ok:
		failures += 1
		printerr("FAIL: M9.1 SHUTDOWN " + text)

func pending(session: RefCounted) -> bool:
	var result: Dictionary = session.poll_solve()
	return result.get("ok", false) and result.get("pending", false)

func run() -> void:
	var test_case := ""
	for argument: String in OS.get_cmdline_user_args():
		if argument.begins_with("--case="):
			test_case = argument.trim_prefix("--case=")
	check(ClassDB.class_exists("ProcessSession"), "ProcessSession registered")
	if failures > 0:
		quit(1)
		return
	var data := Data.new()
	data.create_standard()
	if test_case == "ref-release":
		var session: RefCounted = ClassDB.instantiate("ProcessSession")
		var started: Dictionary = session.start_solve(JSON.stringify(data.layout), JSON.stringify(data.settings()))
		check(started.get("ok", false) and pending(session), "raw session has an unfinished calculation")
		var reference: WeakRef = weakref(session)
		session = null
		check(reference.get_ref() == null, "last session reference released")
	elif test_case == "runner-close":
		var runner := Runner.new()
		var started: Dictionary = runner.start(JSON.stringify(data.layout), JSON.stringify(data.settings()))
		check(started.get("ok", false) and pending(runner.session), "runner has an unfinished calculation")
		runner.close()
		runner.close()
		check(not runner.active and runner.session == null and not runner.done(), "close is idempotent and cannot publish results")
	else:
		root.get_node("FacilityWorkspace").data = data
		var view: Control = load("res://scenes/facility.tscn").instantiate()
		root.add_child(view)
		current_scene = view
		# Start now, before the first process frame can poll or publish anything.
		view.calculate_process()
		check(view.runner != null and pending(view.runner.session), "facility has an unfinished calculation")
		match test_case:
			"node-free":
				view.queue_free()
				await process_frame
				await process_frame
				check(not is_instance_valid(view), "facility node freed")
			"scene-switch":
				check(change_scene_to_file("res://scenes/title.tscn") == OK, "scene switch requested during calculation")
				await scene_changed
				check(not is_instance_valid(view) and current_scene != null, "facility replaced by title scene")
			"app-quit":
				pass # Leave the active runner in the tree for engine shutdown to destroy.
			_:
				check(false, "unknown --case: " + test_case)
		check(data.results.is_empty() and data.process_report.is_empty(), "abandoned calculation did not publish into workspace")
	print("M9.1 SHUTDOWN PASS %s %d checks" % [test_case, checks] if failures == 0 else "FAIL: M9.1 SHUTDOWN %s" % test_case)
	quit(0 if failures == 0 else 1)
