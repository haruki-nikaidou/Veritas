//! Host calls: how a script's calls reach the embedder.
//!
//! A method that reaches the host answers a Promise ([`start`]): the call
//! runs on the Tokio runtime while the script goes on, and the session's
//! thread settles the Promise when the call has ended, where the script
//! waits ([`settle_one`]). At most [`Limits::parallel_host_calls`] are in
//! flight; the next one waits for a place. A constructor cannot answer a
//! Promise, so its one call blocks the thread ([`block_on`]).
//!
//! Every call counts against [`Limits::host_calls_per_eval`], is bounded by
//! [`Limits::host_call_timeout`], and is refused once the input's time
//! ([`Limits::eval_timeout`]) is over.
//!
//! What a call is given and what it answers belong to other threads, so
//! neither is counted as the session's memory: see [`start`].
//!
//! [`Limits::parallel_host_calls`]: crate::Limits::parallel_host_calls
//! [`Limits::host_calls_per_eval`]: crate::Limits::host_calls_per_eval
//! [`Limits::host_call_timeout`]: crate::Limits::host_call_timeout
//! [`Limits::eval_timeout`]: crate::Limits::eval_timeout

use std::any::Any;
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use boa_engine::builtins::promise::ResolvingFunctions;
use boa_engine::error::{JsNativeErrorKind, PanicError};
use boa_engine::object::builtins::JsPromise;
use boa_engine::{Context, JsError, JsObject, JsResult, JsString, JsValue, js_string};
use tokio::task::AbortHandle;
use tracing::{Instrument, Span};

use crate::host::HostError;
use crate::memory;
use crate::session::{js_error, with_state};

/// What a call answered: a `Result<T, HostError>` of the call's own `T`.
type Answer = Box<dyn Any + Send>;

/// What makes the script's value of a call's [`Answer`].
type Finish = Box<dyn FnOnce(Answer, &mut Context) -> JsResult<JsValue>>;

/// A call that has not ended.
struct InFlight {
    resolvers: ResolvingFunctions,
    /// An `Error` made where the script called, so that it says where that
    /// is: what the Promise is rejected with, once it has the message.
    failure: JsObject,
    finish: Finish,
    abort: AbortHandle,
}

impl InFlight {
    /// Settle the call's Promise with its `answer`. What the script cannot
    /// catch is the caller's to stop the input with.
    fn settle(self, answer: Answer, context: &mut Context) -> JsResult<()> {
        let Self {
            resolvers,
            failure,
            finish,
            abort,
        } = self;
        // The task is the runtime's.
        memory::release(abort);
        match finish(answer, context) {
            Ok(value) => resolvers
                .resolve
                .call(&JsValue::undefined(), &[value], context)?,
            Err(error) if error.as_engine().is_some() => return Err(error),
            Err(error) => {
                let reason = match error.as_native().filter(|native| native.is_error()) {
                    Some(native) => {
                        let message = JsString::from(native.message());
                        failure.set(js_string!("message"), message, true, context)?;
                        failure.into()
                    }
                    None => error.into_opaque(context)?,
                };
                resolvers
                    .reject
                    .call(&JsValue::undefined(), &[reason], context)?
            }
        };
        Ok(())
    }
}

/// The host calls of a session, and the time of its running input.
pub(crate) struct Calls {
    in_flight: HashMap<u64, InFlight>,
    /// How many calls the session started: the number of the last one.
    started: u64,
    ends: mpsc::Sender<(u64, Answer)>,
    ended: mpsc::Receiver<(u64, Answer)>,
    /// How many host calls the running input made.
    made: u32,
    /// When the running input's time is over.
    deadline: Instant,
    /// The running input's time is over: it is being stopped.
    timed_out: bool,
    /// The rejected Promises nothing handles.
    unhandled: Vec<JsObject>,
}

impl Calls {
    pub(crate) fn new() -> Self {
        let (ends, ended) = mpsc::channel();
        Self {
            in_flight: HashMap::new(),
            started: 0,
            ends,
            ended,
            made: 0,
            deadline: Instant::now(),
            timed_out: false,
            unhandled: Vec::new(),
        }
    }

    /// An input starts, which may run until `deadline`.
    pub(crate) fn begin(&mut self, deadline: Instant) {
        self.made = 0;
        self.deadline = deadline;
        self.timed_out = false;
        self.unhandled.clear();
        // What calls of a stopped input answered since.
        while let Ok((_, answer)) = memory::paused(|| self.ended.try_recv()) {
            memory::release(answer);
        }
    }

    /// Whether the running input was stopped for its time.
    pub(crate) const fn timed_out(&self) -> bool {
        self.timed_out
    }

    /// The rejected Promises nothing handled, leaving none.
    pub(crate) fn take_unhandled(&mut self) -> Vec<JsObject> {
        std::mem::take(&mut self.unhandled)
    }
}

/// `promise` was rejected and nothing handles it.
pub(crate) fn rejected(promise: JsObject) {
    with_state(|state| state.calls.unhandled.push(promise));
}

/// Something handles the rejected `promise` after all.
pub(crate) fn handled(promise: &JsObject) {
    with_state(|state| {
        state
            .calls
            .unhandled
            .retain(|unhandled| !JsObject::equals(unhandled, promise));
    });
}

/// Whether the running input's time is over; it is stopped from then on.
pub(crate) fn out_of_time() -> bool {
    with_state(|state| {
        let calls = &mut state.calls;
        if !calls.timed_out && Instant::now() >= calls.deadline {
            calls.timed_out = true;
        }
        calls.timed_out
    })
    .unwrap_or(false)
}

/// What stops an input whose time is over: nothing in it can catch it.
fn stopped() -> JsError {
    PanicError::new("the script ran out of time").into()
}

/// How many calls are in flight.
pub(crate) fn in_flight() -> usize {
    with_state(|state| state.calls.in_flight.len()).unwrap_or(0)
}

/// Stop the calls in flight; their Promises stay as they are.
pub(crate) fn abort() {
    let calls = with_state(|state| std::mem::take(&mut state.calls.in_flight));
    for (_, call) in calls.into_iter().flatten() {
        call.abort.abort();
        memory::release(call.abort);
    }
}

/// What a host call runs with.
struct Admitted {
    runtime: tokio::runtime::Handle,
    timeout: Duration,
    span: Span,
}

/// Count one more host call of the running input, unless its time is over
/// (which nothing catches) or it made too many.
fn admit() -> JsResult<Admitted> {
    if out_of_time() {
        return Err(stopped());
    }
    with_state(|state| {
        if state.calls.made >= state.limits.host_calls_per_eval {
            return None;
        }
        state.calls.made = state.calls.made.saturating_add(1);
        Some(Admitted {
            runtime: state.runtime.clone(),
            timeout: state.limits.host_call_timeout,
            span: state.span.clone(),
        })
    })
    .ok_or_else(|| js_error("no session"))?
    .ok_or_else(|| js_error("too many host calls"))
}

/// Run the host call `call` makes while the script waits: what a
/// constructor does, which cannot answer a Promise. It runs
/// [`paused`](memory::paused): what it allocates is the host's, and it
/// must not touch the engine.
pub(crate) fn block_on<T, F>(call: impl FnOnce() -> F) -> JsResult<T>
where
    F: Future<Output = Result<T, HostError>>,
{
    let Admitted {
        runtime,
        timeout,
        span,
    } = admit()?;
    let outcome = memory::paused(|| {
        runtime
            .block_on(async move { tokio::time::timeout(timeout, call()).await }.instrument(span))
    });
    match outcome {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(error)) => Err(js_error(error.message)),
        Err(_) => Err(js_error("the call timed out")),
    }
}

/// Start the host call `call` makes and answer its Promise, which is
/// fulfilled with what `finish` makes of the call's answer and rejected
/// with the call's failure, or with what `finish` throws.
///
/// `call` runs [`paused`](memory::paused), and the future it makes is
/// another thread's to drop: it borrows what the session's thread holds
/// and gives the future copies, which are then not counted. The answer is
/// not counted either: `finish` reads it and makes the script's value,
/// which is.
pub(crate) fn start<T, F>(
    context: &mut Context,
    call: impl FnOnce() -> F,
    finish: impl FnOnce(&T, &mut Context) -> JsResult<JsValue> + 'static,
) -> JsResult<JsValue>
where
    F: Future<Output = Result<T, HostError>> + Send + 'static,
    T: Send + 'static,
{
    let Admitted {
        runtime,
        timeout,
        span,
    } = admit()?;
    let full = || {
        // One at least, or none could ever start.
        with_state(|state| state.calls.in_flight.len() >= state.limits.parallel_host_calls.max(1))
            .unwrap_or(false)
    };
    while full() {
        if !settle_one(context)? {
            return Err(stopped());
        }
    }
    let (promise, resolvers) = JsPromise::new_pending(context);
    let failure = here(&JsNativeErrorKind::Error, "", context)?;
    let (number, ends) = with_state(|state| {
        let calls = &mut state.calls;
        calls.started = calls.started.saturating_add(1);
        (calls.started, calls.ends.clone())
    })
    .ok_or_else(|| js_error("no session"))?;
    let abort = memory::paused(|| {
        let call = call();
        let task = async move {
            let answer = match tokio::time::timeout(timeout, call).await {
                Ok(answer) => answer,
                Err(_) => Err(HostError::new("the call timed out")),
            };
            let answer: Answer = Box::new(answer);
            // The session may be gone.
            let _ = ends.send((number, answer));
        };
        runtime.spawn(task.instrument(span)).abort_handle()
    });
    let finish: Finish = Box::new(move |answer, context| {
        let answer = memory::paused(|| {
            answer
                .downcast::<Result<T, HostError>>()
                .map(|answer| *answer)
        });
        match answer {
            Ok(Ok(value)) => {
                let made = finish(&value, context);
                memory::release(value);
                made
            }
            Ok(Err(error)) => Err(js_error(memory::adopt(error.message))),
            Err(other) => {
                memory::release(other);
                Err(js_error("the call answered another call's type"))
            }
        }
    });
    with_state(|state| {
        state.calls.in_flight.insert(
            number,
            InFlight {
                resolvers,
                failure,
                finish,
                abort,
            },
        )
    });
    Ok(promise.into())
}

/// Wait for a call in flight to end and settle its Promise; `false` when
/// the input's time is over first. One must be in flight.
pub(crate) fn settle_one(context: &mut Context) -> JsResult<bool> {
    loop {
        let ended = with_state(|state| {
            let calls = &mut state.calls;
            let left = calls.deadline.saturating_duration_since(Instant::now());
            match memory::paused(|| calls.ended.recv_timeout(left)) {
                Ok((number, answer)) => Some((calls.in_flight.remove(&number), answer)),
                Err(_) => {
                    calls.timed_out = true;
                    None
                }
            }
        })
        .flatten();
        let Some((call, answer)) = ended else {
            return Ok(false);
        };
        match call {
            Some(call) => {
                call.settle(answer, context)?;
                return Ok(true);
            }
            // Of an input that was stopped.
            None => memory::release(answer),
        }
    }
}

/// An error of `kind` with `message`, made by its constructor, so that it
/// says where the script is now.
fn here(kind: &JsNativeErrorKind, message: &str, context: &mut Context) -> JsResult<JsObject> {
    let constructors = context.intrinsics().constructors();
    let constructor = match kind {
        JsNativeErrorKind::Type => constructors.type_error(),
        JsNativeErrorKind::Range => constructors.range_error(),
        _ => constructors.error(),
    }
    .constructor();
    constructor.construct(&[JsString::from(message).into()], None, context)
}

/// What a native that answers a Promise answers: what `f` does, or a
/// Promise rejected with what `f` throws, so that a script handles every
/// failure of a call the same way. What the script cannot catch is thrown.
pub(crate) fn promised(
    context: &mut Context,
    f: impl FnOnce(&mut Context) -> JsResult<JsValue>,
) -> JsResult<JsValue> {
    let error = match f(context) {
        Err(error) if error.as_engine().is_none() => error,
        answered => return answered,
    };
    let reason = match error.as_native() {
        Some(native) => here(native.kind(), native.message(), context)?.into(),
        None => error.into_opaque(context)?,
    };
    let (promise, resolvers) = JsPromise::new_pending(context);
    resolvers
        .reject
        .call(&JsValue::undefined(), &[reason], context)?;
    Ok(promise.into())
}
