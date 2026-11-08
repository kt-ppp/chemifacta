extends RefCounted
## All gdext calls stay on the main thread; Rust owns the computation worker.
var session: RefCounted
var response: Dictionary = {}
var active := false

func start(layout_json: String, settings_json: String) -> Dictionary:
	if active:
		return {"ok": false, "error": tr("process_runner.start.error")}
	if not ClassDB.class_exists("ProcessSession"):
		return {"ok": false, "error": tr("process_runner.start.error_2")}
	session = ClassDB.instantiate("ProcessSession")
	if not session.has_method("start_solve"):
		return {"ok": false, "error": tr("process_runner.start.error_3")}
	var started: Dictionary = session.start_solve(layout_json, settings_json)
	active = started.get("ok",false)
	return started

func done() -> bool:
	if not active:
		return false
	response = session.poll_solve()
	return not response.get("pending",false)

func finish() -> Dictionary:
	active = false
	return response

func close() -> void:
	# Releasing the last session reference joins the owned Rust worker before
	# the extension can unload. Its unpublished output is discarded in Drop.
	active = false
	session = null
