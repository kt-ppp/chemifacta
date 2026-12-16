extends SceneTree
## UI4: the save of a game made by `start_new` (and one that was loaded, then advanced) is the same
## byte for byte before and after the stages. Run in the base tree and in this one:
## `godot --headless --path game --script <this> -- make <file>` or `-- advance <from> <to>`.
func _initialize() -> void: run.call_deferred()
func run() -> void:
	var args := OS.get_cmdline_user_args()
	var sw := root.get_node("SandboxWorkspace")
	var nb := root.get_node("NotebookWorkspace")
	sw.background_compute = false
	if args[0] == "make":
		print("PROBE start_new ", sw.start_new(123, "Probe", 8141, true).get("ok"))
		print("PROBE advance ", sw.advance_days(5).get("ok"))
		print("PROBE save ", nb.save_workspace(args[1]).get("ok"))
	else:
		print("PROBE load ", nb.load_workspace(args[1]).get("ok"))
		print("PROBE advance ", sw.advance_days(5).get("ok"))
		print("PROBE save ", nb.save_workspace(args[2]).get("ok"))
	quit()
