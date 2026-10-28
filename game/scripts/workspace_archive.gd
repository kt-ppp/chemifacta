extends RefCounted
## Disk envelope only. Rust JSON strings remain opaque, preserving every numeral.
## Schema 3 wraps the complete schema 2 UTF-8 document; schemas 1/2 still load.
const MAX_BYTES := 128 * 1024 * 1024
const CODEC := "zstd-base64"


static func encode(document: String) -> Dictionary:
	var raw := document.to_utf8_buffer()
	if raw.is_empty() or raw.size() > MAX_BYTES:
		return _failure()
	var compressed := raw.compress(FileAccess.COMPRESSION_ZSTD)
	if compressed.is_empty():
		return _failure()
	var archive := JSON.stringify({"schema": 3, "codec": CODEC,
		"uncompressed_bytes": raw.size(), "sha256": _sha256(raw),
		"data": Marshalls.raw_to_base64(compressed)})
	if archive.to_utf8_buffer().size() > MAX_BYTES:
		return _failure()
	return {"ok": true, "json": archive}


static func decode(archive: String) -> Dictionary:
	if archive.to_utf8_buffer().size() > MAX_BYTES:
		return _failure()
	var parser := JSON.new()
	if parser.parse(archive) != OK:
		return _failure()
	var payload: Variant = parser.data
	if not payload is Dictionary:
		return _failure()
	var schema := _schema(payload)
	if schema == 3:
		if payload.size() != 5 or not payload.get("codec") is String or payload.codec != CODEC or not payload.get("data") is String or not payload.get("sha256") is String:
			return _failure()
		var size: Variant = payload.get("uncompressed_bytes")
		if not (size is int or size is float):
			return _failure()
		if not is_finite(float(size)) or size < 1 or size > MAX_BYTES or floor(float(size)) != float(size):
			return _failure()
		var encoded: String = payload.data
		# Validate before calling Marshalls: malformed Base64 must be an ordinary
		# rejected save, without triggering a native engine error.
		if encoded.is_empty() or encoded.length() % 4 != 0 or payload.sha256.length() != 64:
			return _failure()
		var base64 := RegEx.create_from_string("\\A[A-Za-z0-9+/]*={0,2}\\z")
		if base64.search(encoded) == null:
			return _failure()
		var compressed := Marshalls.base64_to_raw(encoded)
		if compressed.is_empty() or Marshalls.raw_to_base64(compressed) != encoded:
			return _failure()
		# Fixed-size decompression bounds allocation even for a forged length or
		# a compression bomb. Never allocate from the frame's embedded size.
		var raw := compressed.decompress(int(size), FileAccess.COMPRESSION_ZSTD)
		if raw.size() != int(size) or _sha256(raw) != payload.sha256:
			return _failure()
		var document := raw.get_string_from_utf8()
		if document.to_utf8_buffer() != raw:
			return _failure()
		if parser.parse(document) != OK:
			return _failure()
		payload = parser.data
		# A wrapper contains exactly one full workspace, never another wrapper
		# or a notebook-only archive that would silently initialize a world.
		if not payload is Dictionary or _schema(payload) != 2:
			return _failure()
		schema = 2
	if schema not in [1, 2]:
		return _failure()
	return {"ok": true, "payload": payload}


static func _schema(payload: Dictionary) -> int:
	var value: Variant = payload.get("schema")
	# Godot reports a script error for comparisons such as bool == int or
	# Array == int. Reject foreign types before comparing version numbers.
	if not (value is int or value is float):
		return 0
	if not is_finite(float(value)) or value < 1 or value > 3 or floor(float(value)) != float(value):
		return 0
	return int(value)


static func _sha256(bytes: PackedByteArray) -> String:
	var hash := HashingContext.new()
	hash.start(HashingContext.HASH_SHA256)
	hash.update(bytes)
	return hash.finish().hex_encode()


static func _failure() -> Dictionary:
	return {"ok": false, "error": {"kind": "WorkspaceError", "message": "保存形式が対応していないか、保存データが破損しています。"}}
