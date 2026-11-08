extends RefCounted
## Test helpers that check on-screen text against the catalog without
## depending on where a phrase sits inside the wording (no substr positions).
## Rewriting a catalog entry keeps these checks meaningful: the screen must
## show every fixed part of the entry, whatever the parts say.

static var _placeholder: RegEx


## The catalog wording of `key` split at its placeholders (%s, %d, %.2f, %%,
## {}, {:.1}, {name}); the fixed parts, trimmed and non-empty.
static func parts(key: String) -> Array[String]:
	if _placeholder == null:
		_placeholder = RegEx.create_from_string("%%|%[-+ 0#]*[0-9]*(?:\\.[0-9]+)?[sdifxXc]|\\{[^{}]*\\}")
	var text := str(TranslationServer.translate(key))
	var result: Array[String] = []
	var start := 0
	for found in _placeholder.search_all(text):
		_append(result, text.substr(start, found.get_start() - start))
		start = found.get_end()
	_append(result, text.substr(start))
	return result


## True when `text` shows every fixed part of the catalog entry `key`.
static func has_all(text: String, key: String) -> bool:
	var fixed := parts(key)
	if fixed.is_empty():
		return false
	for part in fixed:
		if not text.contains(part):
			return false
	return true


## The longest fixed part of `key`: a phrase the screen must contain.
static func phrase(key: String) -> String:
	var best := ""
	for part in parts(key):
		if part.length() > best.length():
			best = part
	return best


static func _append(result: Array[String], piece: String) -> void:
	var trimmed := piece.strip_edges()
	if not trimmed.is_empty():
		result.append(trimmed)
