//! UI3 (docs/design/ui3-background-compute.md): heavy calculations off the
//! Godot main thread, in the form of the process screen's worker
//! (`ProcessSession.start_solve`/`poll_solve`). A worker owns only Rust data
//! (clones and parsed inputs taken on the main thread) and runs the same
//! function the synchronous entry runs, so its result is bit for bit the
//! synchronous one. The screen polls every frame; conversion to Godot values
//! and every commit stay on the main thread.
//!
//! Without threads (wasm32) the work runs at once in `spawn` and the first
//! poll returns it (the screens' flow stays the same; the frame waits, as
//! the day's regions do there, `chemifacta-planet` `set_parallel`).
//!
//! A worker that is dropped before it finished (its screen closed) is not
//! joined on the main thread (that would freeze the screen switch): it is
//! kept in a process-wide list, reaped when finished, and every one left is
//! joined when the library deinitializes, before the cdylib is unloaded.
use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::{sync::Mutex, thread::JoinHandle};

/// A dropped, unfinished worker's thread (any result type).
#[cfg(not(target_arch = "wasm32"))]
trait Abandoned: Send {
    fn finished(&self) -> bool;
    fn join(self: Box<Self>);
}

#[cfg(not(target_arch = "wasm32"))]
impl<T: Send + 'static> Abandoned for JoinHandle<T> {
    fn finished(&self) -> bool {
        self.is_finished()
    }
    fn join(self: Box<Self>) {
        // The result and any panic are discarded.
        let _ = JoinHandle::join(*self);
    }
}

#[cfg(not(target_arch = "wasm32"))]
static ABANDONED: Mutex<Vec<Box<dyn Abandoned>>> = Mutex::new(Vec::new());

/// Join the finished abandoned workers (cheap; called when a worker starts).
fn reap() {
    #[cfg(not(target_arch = "wasm32"))]
    if let Ok(mut list) = ABANDONED.lock() {
        let mut kept = Vec::with_capacity(list.len());
        for handle in list.drain(..) {
            if handle.finished() {
                handle.join();
            } else {
                kept.push(handle);
            }
        }
        *list = kept;
    }
}

/// Join every abandoned worker (library deinitialization). Each owns only
/// Rust data and never waits for the main thread, so this ends.
pub(crate) fn join_abandoned() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let handles: Vec<_> = ABANDONED
            .lock()
            .map(|mut list| list.drain(..).collect())
            .unwrap_or_default();
        for handle in handles {
            handle.join();
        }
    }
}

/// The number of abandoned workers not yet joined (tests).
#[cfg(test)]
pub(crate) fn abandoned_count() -> usize {
    #[cfg(not(target_arch = "wasm32"))]
    return ABANDONED.lock().map(|list| list.len()).unwrap_or(0);
    #[cfg(target_arch = "wasm32")]
    0
}

enum Slot<T> {
    #[cfg(not(target_arch = "wasm32"))]
    Running(JoinHandle<T>),
    Ready(T),
    Taken,
}

/// One calculation off the main thread.
pub(crate) struct Background<T: Send + 'static> {
    slot: Slot<T>,
}

impl<T: Send + 'static> Background<T> {
    /// Start `work` on its own thread (at once without threads).
    pub(crate) fn spawn(
        name: &str,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<Self, String> {
        reap();
        #[cfg(target_arch = "wasm32")]
        {
            let _ = name;
            Ok(Self {
                slot: Slot::Ready(work()),
            })
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            std::thread::Builder::new()
                .name(format!("chemifacta-{name}"))
                .spawn(work)
                .map(|handle| Self {
                    slot: Slot::Running(handle),
                })
                .map_err(|e| {
                    crate::translation::format_source(
                        "RUST_PROCESS_ERROR_THREAD_START",
                        &[("{e}", format!("{e}"))],
                    )
                })
        }
    }

    /// A result known at once (an input error found on the main thread):
    /// the screen still receives it from the poll, like any other.
    pub(crate) fn ready(value: T) -> Self {
        Self {
            slot: Slot::Ready(value),
        }
    }

    pub(crate) fn is_finished(&self) -> bool {
        match &self.slot {
            #[cfg(not(target_arch = "wasm32"))]
            Slot::Running(handle) => handle.is_finished(),
            Slot::Ready(_) | Slot::Taken => true,
        }
    }

    /// The result, once finished (`None` while it runs). A panic of the
    /// worker becomes the process screen's error; it never unwinds into
    /// Godot.
    pub(crate) fn poll(&mut self) -> Option<Result<T, String>> {
        if !self.is_finished() {
            return None;
        }
        match std::mem::replace(&mut self.slot, Slot::Taken) {
            #[cfg(not(target_arch = "wasm32"))]
            Slot::Running(handle) => Some(handle.join().map_err(|_| {
                crate::translation::source("RUST_PROCESS_ERROR_WORKER_PANIC").to_string()
            })),
            Slot::Ready(value) => Some(Ok(value)),
            Slot::Taken => Some(Err(crate::translation::source(
                "RUST_PROCESS_ERROR_HANDLE_MISSING",
            )
            .to_string())),
        }
    }

    /// Wait for the result (synchronous callers and tests only).
    #[cfg(test)]
    pub(crate) fn wait(mut self) -> Result<T, String> {
        loop {
            if let Some(result) = self.poll() {
                return result;
            }
            std::thread::yield_now();
        }
    }
}

impl<T: Send + 'static> Drop for Background<T> {
    fn drop(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Slot::Running(handle) = std::mem::replace(&mut self.slot, Slot::Taken) {
            if handle.is_finished() {
                let _ = handle.join();
            } else {
                // Its result is discarded; the thread is joined later (reap,
                // or at the latest when the library deinitializes). Never
                // detached.
                match ABANDONED.lock() {
                    Ok(mut list) => list.push(Box::new(handle)),
                    Err(_) => {
                        let _ = handle.join();
                    }
                }
            }
        }
    }
}

/// Several calculations of one kind at once, by ticket (the construction
/// quotes of the details panel and of the confirmation window). A ticket the
/// screen no longer wants is dropped (`discard`), its thread abandoned.
pub(crate) struct Tickets<T: Send + 'static> {
    next: i64,
    running: BTreeMap<i64, Background<T>>,
}

impl<T: Send + 'static> Default for Tickets<T> {
    fn default() -> Self {
        Self {
            next: 1,
            running: BTreeMap::new(),
        }
    }
}

/// Unfinished tickets one session keeps at most; the oldest is abandoned
/// beyond it (a screen that never polls cannot pile up threads' results).
const MAXIMUM_TICKETS: usize = 16;

impl<T: Send + 'static> Tickets<T> {
    pub(crate) fn insert(&mut self, work: Background<T>) -> i64 {
        let ticket = self.next;
        self.next += 1;
        self.running.insert(ticket, work);
        while self.running.len() > MAXIMUM_TICKETS {
            self.running.pop_first();
        }
        ticket
    }

    /// `None`: still running. An unknown ticket is an error result.
    pub(crate) fn poll(&mut self, ticket: i64) -> Option<Result<T, String>> {
        let Some(work) = self.running.get_mut(&ticket) else {
            return Some(Err(crate::translation::source(
                "RUST_PROCESS_ERROR_WORKER_MISSING",
            )
            .to_string()));
        };
        let result = work.poll()?;
        self.running.remove(&ticket);
        Some(result)
    }

    pub(crate) fn discard(&mut self, ticket: i64) {
        self.running.remove(&ticket);
    }
}

/// UI3: the arguments of a tool panel's experiment, read on the main
/// thread from the Godot array the panel passes (the same values the
/// synchronous call receives; a whole number given for a float is that
/// float, as Godot converts it for the call).
pub(crate) struct Arguments(Vec<serde_json::Value>);

impl Arguments {
    pub(crate) fn read(args: &godot::prelude::VarArray) -> Result<Self, String> {
        use godot::prelude::*;
        let mut values = Vec::with_capacity(args.len());
        for value in args.iter_shared() {
            values.push(match value.get_type() {
                VariantType::BOOL => {
                    serde_json::json!(value.try_to::<bool>().map_err(|e| e.to_string())?)
                }
                VariantType::INT => {
                    serde_json::json!(value.try_to::<i64>().map_err(|e| e.to_string())?)
                }
                VariantType::FLOAT => {
                    serde_json::json!(value.try_to::<f64>().map_err(|e| e.to_string())?)
                }
                VariantType::STRING => serde_json::Value::String(
                    value
                        .try_to::<GString>()
                        .map_err(|e| e.to_string())?
                        .to_string(),
                ),
                _ => return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into()),
            });
        }
        Ok(Self(values))
    }
    fn get(&self, i: usize) -> Result<&serde_json::Value, String> {
        self.0
            .get(i)
            .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_INPUT").into())
    }
    pub(crate) fn text(&self, i: usize) -> Result<String, String> {
        self.get(i)?
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_INPUT").into())
    }
    pub(crate) fn flag(&self, i: usize) -> Result<bool, String> {
        self.get(i)?
            .as_bool()
            .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_INPUT").into())
    }
    pub(crate) fn number(&self, i: usize) -> Result<f64, String> {
        let value = self.get(i)?;
        value
            .as_i64()
            .map(|n| n as f64)
            .or_else(|| value.as_f64())
            .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_INPUT").into())
    }
    pub(crate) fn whole(&self, i: usize) -> Result<i64, String> {
        self.get(i)?
            .as_i64()
            .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_INPUT").into())
    }
}

/// UI3: a tool panel's experiment carried out off the main thread: the
/// panel's export before it and after each run, or the failure.
pub(crate) type PanelWork<E> = Background<Result<(String, Vec<String>), E>>;

/// UI3: a tool panel's experiment run `days` times on a copy of the panel
/// (`run` carries one out on the copy and gives its export after it), as
/// research_panel_work.gd's request did on the panel itself: the exports
/// after each run, or the first failure (later runs are not carried out).
pub(crate) fn panel_runs<E>(
    days: i64,
    mut run: impl FnMut() -> Result<String, E>,
) -> Result<Vec<String>, E> {
    let mut stages = Vec::new();
    for _ in 0..days.max(1) {
        stages.push(run()?);
    }
    Ok(stages)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worker_returns_its_result_once() {
        let mut work = Background::spawn("test", || 6 * 7).unwrap();
        let value = loop {
            if let Some(v) = work.poll() {
                break v;
            }
            std::thread::yield_now();
        };
        assert_eq!(value.unwrap(), 42);
        assert!(work.poll().unwrap().is_err(), "a result is taken once");
    }

    #[test]
    fn a_panic_is_an_error_not_an_unwind() {
        let work = Background::<i32>::spawn("test", || panic!("worker panic in a test")).unwrap();
        assert!(work.wait().is_err());
    }

    #[test]
    fn a_dropped_unfinished_worker_is_joined_later_not_detached() {
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let work = Background::spawn("test", move || {
            let _ = wait.recv();
            1
        })
        .unwrap();
        drop(work);
        assert!(abandoned_count() >= 1);
        go.send(()).unwrap();
        join_abandoned();
        assert_eq!(abandoned_count(), 0);
    }

    #[test]
    fn tickets_keep_their_own_results() {
        let mut tickets = Tickets::default();
        let a = tickets.insert(Background::spawn("a", || "a").unwrap());
        let b = tickets.insert(Background::ready("b"));
        let wait = |tickets: &mut Tickets<&'static str>, t| loop {
            if let Some(v) = tickets.poll(t) {
                break v;
            }
            std::thread::yield_now();
        };
        assert_eq!(wait(&mut tickets, b).unwrap(), "b");
        assert_eq!(wait(&mut tickets, a).unwrap(), "a");
        assert!(tickets.poll(a).unwrap().is_err(), "a polled ticket is gone");
        let c = tickets.insert(Background::ready("c"));
        tickets.discard(c);
        assert!(tickets.poll(c).unwrap().is_err());
    }
}
