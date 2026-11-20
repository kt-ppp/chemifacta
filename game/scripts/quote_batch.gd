extends RefCounted
## UI3 (docs/design/ui3-background-compute.md): construction quotes
## calculated off the main thread together, polled every frame by their
## screen. `chain` is the location study's `quote_intake`: the quote at the
## site's default intake, then, when the chosen intake is another of the
## site's intakes, the quote at that one. `requests` are independent quotes
## (the design factors of the confirmation window). Each result is exactly
## the dictionary of the synchronous quote.

## intake (int) -> request ({"kind", "args"}, SandboxWorkspace.start_quote)
var _make := Callable()
var _preferred := -1
var _requests: Array = []
## A ticket (SandboxWorkspace.start_quote; a failed start's is negative), or
## null once its result is in.
var _chain_ticket: Variant = null
var _chain_second := false
var _tickets: Array = []
var chain_result: Dictionary = {}
var results: Array = []
var done := false


## `make` builds the chain's request for an intake (-1: the default); an
## invalid `make` starts no chain.
func start(make: Callable, preferred: int, requests: Array = []) -> void:
	_make = make
	_preferred = preferred
	_requests = requests
	_chain_ticket = null
	_chain_second = false
	chain_result = {}
	results = []
	results.resize(requests.size())
	_tickets = []
	for request: Dictionary in requests:
		_tickets.append(SandboxWorkspace.start_quote(request))
	if _make.is_valid():
		_chain_ticket = SandboxWorkspace.start_quote(_make.call(-1))
	done = _finished()


## Poll the quotes; true once every one has its result.
func poll() -> bool:
	if done:
		return true
	for index in range(_tickets.size()):
		if _tickets[index] == null:
			continue
		var polled: Dictionary = SandboxWorkspace.poll_quote(int(_tickets[index]))
		if not polled.get("pending", false):
			results[index] = polled
			_tickets[index] = null
	if _chain_ticket != null:
		var polled: Dictionary = SandboxWorkspace.poll_quote(int(_chain_ticket))
		if not polled.get("pending", false):
			_chain_ticket = null
			var intake := _preferred
			if not _chain_second and intake >= 0 and polled.get("ok", false) and intake != _default_node(polled) and _offers(polled, intake):
				_chain_second = true
				_chain_ticket = SandboxWorkspace.start_quote(_make.call(intake))
			else:
				chain_result = polled
	done = _finished()
	return done


## Drop the quotes not finished (their results are discarded).
func cancel() -> void:
	for ticket: Variant in _tickets:
		if ticket != null: SandboxWorkspace.discard_quote(int(ticket))
	if _chain_ticket != null: SandboxWorkspace.discard_quote(int(_chain_ticket))
	_tickets = []
	_chain_ticket = null
	done = true


func _finished() -> bool:
	if _chain_ticket != null:
		return false
	for ticket: Variant in _tickets:
		if ticket != null: return false
	return true


static func _default_node(quote: Dictionary) -> int:
	var intakes: Array = quote.get("intakes", [])
	var index: Variant = quote.get("intake_index")
	return int(intakes[int(index)].node) if index != null and int(index) < intakes.size() else -1


static func _offers(quote: Dictionary, node: int) -> bool:
	for intake: Dictionary in quote.get("intakes", []):
		if int(intake.node) == node: return true
	return false
