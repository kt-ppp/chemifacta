extends RefCounted
## All gdext calls stay on the main thread; Rust owns the computation worker.
var session: RefCounted
var response: Dictionary = {}
var active := false

func start(layout_json: String, settings_json: String) -> Dictionary:
	if active:
		return {"ok": false, "error": "計算中です"}
	if not ClassDB.class_exists("ProcessSession"):
		return {"ok": false, "error": "ProcessSession が未登録です。拡張をビルドしてください"}
	session = ClassDB.instantiate("ProcessSession")
	if not session.has_method("start_solve"):
		return {"ok": false, "error": "工程APIが旧版です。拡張を再ビルドしてください"}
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
	# The Rust worker contains only owned strings/models. Releasing the session
	# discards its future output without calling the scene tree from a worker.
	active = false
	session = null
