extends RefCounted
## RT2 (docs/design/rt2-bench-time.md): work that fits in the day is done on
## the spot. A script cannot name an autoload here, so the caller passes it.


## The newest research work was finished on the day it was requested.
static func today(sandbox: Node) -> bool:
	var newest := {}
	for job: Dictionary in sandbox.research_state().get("jobs", []):
		if newest.is_empty() or int(job.id) > int(newest.id): newest = job
	if newest.is_empty(): return false
	var day := int(sandbox.state().day)
	return str(newest.status) == "completed" and int(newest.started_day) == day and int(newest.completed_day) == day


## The waiting screens' tests: with no working day every request waits (RT1's
## queue, still the way of the work that takes days).
static func queue_everything(sandbox: Node) -> bool:
	return sandbox.session.research_set_working_day(0.0).get("ok", false)


static func usual_day(sandbox: Node) -> bool:
	return sandbox.session.research_set_working_day(28800.0).get("ok", false)
