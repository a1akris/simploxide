//! Zero-cost[^1] type-safe event dispatchers handling events mostly at compile time(event matching logic should
//! reduce to a jump table used in a loop, the implementation doesn't use runtime maps or
//! virtual calls giving the compiler full information required to do optimizations). See
//! [`DispatchChain`] for a quick start
//!
//! [^1]: _Sequential dispatchers erase types with `Box<dyn Future>` making them non-zerocost, this
//! will be fixed after `async_fn_traits` stabilization, today's Rust lacks expressive power to
//! bind Future lifetimes correctly. For sequential scenarios reading events as a stream can
//! produce more efficient assembly_

use futures::{FutureExt as _, TryStreamExt as _};
use simploxide_api_types::{
    client_api::ClientApiError,
    events::{Event, EventData},
};
#[cfg(feature = "cancellation")]
use tokio_util::sync::CancellationToken;

use std::{future::Future, marker::PhantomData, ops::ControlFlow, pin::Pin, sync::Arc};

use crate::{EventParser, EventStream};

/// What a handler may return. All handlers of a dispatcher share the `Value` and `Error` types.
///
/// | Handler returns | Stops with a value | On error |
/// |-----------------|--------------------|----------|
/// | `Result<(), E>` | No | [`on_error`](Dispatcher::on_error) decides |
/// | `Result<ControlFlow<T>, E>` | `Ok(ControlFlow::Break(value))` | [`on_error`](Dispatcher::on_error) decides |
/// | `ControlFlow<Result<T, E>>` | `ControlFlow::Break(Ok(value))` | `ControlFlow::Break(Err(error))` stops at once |
///
/// Without [`on_error`](Dispatcher::on_error) every error stops the dispatcher.
///
/// `Result<(), E>` has `Value = ()`, so it mixes with handlers that stop with `()`.
///
/// Return `ControlFlow` for the errors that must stop the bot whatever the policy says. Use
/// [`OrBreak::or_break`] in place of `?` there:
///
/// ```
/// # use simploxide_client::prelude::*;
/// # async fn store() -> Result<(), std::io::Error> { Ok(()) }
/// async fn critical() -> ControlFlow<Result<(), std::io::Error>> {
///     store().await.or_break()?;
///     ControlFlow::Continue(())
/// }
/// ```
pub trait HandlerOutput: sealed::Sealed {
    type Value;
    type Error;

    fn into_step(self) -> Step<Self::Value, Self::Error>;
}

/// The normal form of a [`HandlerOutput`]. `Err` is judged by the error policy, `Ok` is the
/// decision of the handler
pub type Step<T, E> = Result<ControlFlow<Result<T, E>>, E>;

mod sealed {
    pub trait Sealed {}

    impl<E> Sealed for Result<(), E> {}
    impl<T, E> Sealed for Result<std::ops::ControlFlow<T>, E> {}
    impl<T, E> Sealed for std::ops::ControlFlow<Result<T, E>> {}
}

impl<E> HandlerOutput for Result<(), E> {
    type Value = ();
    type Error = E;

    fn into_step(self) -> Step<(), E> {
        self.map(ControlFlow::Continue)
    }
}

impl<T, E> HandlerOutput for Result<ControlFlow<T>, E> {
    type Value = T;
    type Error = E;

    fn into_step(self) -> Step<T, E> {
        self.map(|flow| match flow {
            ControlFlow::Continue(()) => ControlFlow::Continue(()),
            ControlFlow::Break(value) => ControlFlow::Break(Ok(value)),
        })
    }
}

impl<T, E> HandlerOutput for ControlFlow<Result<T, E>> {
    type Value = T;
    type Error = E;

    fn into_step(self) -> Step<T, E> {
        Ok(self)
    }
}

/// Decides what happens after a handler has returned `Err`. Implemented by [`StopOnError`] and
/// by all `FnMut(E) -> ControlFlow<Result<T, E>>`
pub trait ErrorPolicy<T, E> {
    fn on_error(&mut self, error: E) -> ControlFlow<Result<T, E>>;
}

/// The default [`ErrorPolicy`]: the first error stops the dispatcher
pub struct StopOnError<T, E>(PhantomData<fn(E) -> T>);

impl<T, E> ErrorPolicy<T, E> for StopOnError<T, E> {
    fn on_error(&mut self, error: E) -> ControlFlow<Result<T, E>> {
        ControlFlow::Break(Err(error))
    }
}

impl<T, E, F> ErrorPolicy<T, E> for F
where
    F: FnMut(E) -> ControlFlow<Result<T, E>>,
{
    fn on_error(&mut self, error: E) -> ControlFlow<Result<T, E>> {
        self(error)
    }
}

/// An error policy for [`Dispatcher::on_error`]. It logs a bad response of SimpleX and continues,
/// and stops on all other errors.
pub fn skip_bad_responses<T, E: ClientApiError>(error: E) -> ControlFlow<Result<T, E>> {
    match Err::<(), E>(error).skip_bad_response() {
        Ok(_) => ControlFlow::Continue(()),
        Err(error) => ControlFlow::Break(Err(error)),
    }
}

/// The `?` operator of handlers that return `ControlFlow<Result<T, E>>`
pub trait OrBreak<T, E> {
    /// Returns the value of `Ok`. `Err` becomes `ControlFlow::Break(Err(error.into()))`, so that
    /// `?` leaves the handler with it
    fn or_break<B, F: From<E>>(self) -> ControlFlow<Result<B, F>, T>;
}

impl<T, E> OrBreak<T, E> for Result<T, E> {
    fn or_break<B, F: From<E>>(self) -> ControlFlow<Result<B, F>, T> {
        match self {
            Ok(value) => ControlFlow::Continue(value),
            Err(error) => ControlFlow::Break(Err(error.into())),
        }
    }
}

/// Tolerate a bad response of SimpleX in a single call
pub trait SkipBadResponse<T, E> {
    /// Logs a bad response and turns it into `Ok(None)`. Other errors are returned
    fn skip_bad_response(self) -> Result<Option<T>, E>;
}

impl<T, E: ClientApiError> SkipBadResponse<T, E> for Result<T, E> {
    fn skip_bad_response(self) -> Result<Option<T>, E> {
        match self {
            Ok(value) => Ok(Some(value)),
            Err(error) => match error.bad_response() {
                Some(bad_response) => {
                    log::error!("Bad response from SimpleX Chat: {bad_response}");
                    Ok(None)
                }
                None => Err(error),
            },
        }
    }
}

/// Everything a dispatcher or a `stream_events*` method gives back when it stops
#[must_use]
pub struct Stopped<P, Ctx, T, E> {
    /// The events that weren't taken off the stream are still in it
    pub events: EventStream<P>,
    pub ctx: Ctx,
    /// Events that were taken off the stream, but whose handlers never started. Only concurrent
    /// dispatching has them
    pub unprocessed: Vec<Event>,
    /// `Ok(Some(value))` if a handler stopped the run, `Ok(None)` if the stream ended or the run
    /// was cancelled
    pub result: Result<Option<T>, E>,
}

/// The dispatcher that the first handler with the output `O` creates
type Started<P, Ctx, D, O> =
    Dispatcher<P, Ctx, D, StopOnError<<O as HandlerOutput>::Value, <O as HandlerOutput>::Error>>;

/// [`Dispatcher`] builder. Obtained from [`EventStream::into_dispatcher`].
pub struct DispatchChain<P, Ctx> {
    events: EventStream<P>,
    ctx: Ctx,
}

impl<P, Ctx> DispatchChain<P, Ctx>
where
    P: EventParser,
{
    pub fn with_ctx(events: EventStream<P>, ctx: Ctx) -> Self {
        Self { ctx, events }
    }

    /// The sequential version of [Self::fallback]
    pub fn seq_fallback<O, F>(mut self, f: F) -> Started<P, Ctx, Fallback<F>, O>
    where
        O: HandlerOutput,
        F: AsyncFnMut(Event, &mut Ctx) -> O,
    {
        self.events.accept_all();
        Dispatcher::new(self.events, self.ctx, Fallback { f })
    }

    /// Accepts all events ([`crate::Event`]) unhandled by regular handlers.
    /// It is mostly useful for debug logging. Prefer to remove this call in production because it
    /// forces full parsing of all event types when by default only the events with set up handlers
    /// get parsed.
    pub fn fallback<F, Fut>(mut self, f: F) -> Started<P, Ctx, Fallback<F>, Fut::Output>
    where
        Ctx: 'static + Send,
        F: Fn(Event, Ctx) -> Fut,
        Fut: 'static + Send + Future,
        Fut::Output: HandlerOutput,
        <Fut::Output as HandlerOutput>::Error: 'static + Send + From<P::Error>,
    {
        self.events.accept_all();
        Dispatcher::new(self.events, self.ctx, Fallback { f })
    }

    /// Register the sequential handler. This call determines the [`Dispatcher`] type. You won't be
    /// able to mix `seq` with `on`,  after calling this all handlers must be `seq`. See
    /// [`Dispatcher::seq`] for full docs.
    pub fn seq<Ev, O, F>(mut self, f: F) -> Started<P, Ctx, Match<Ev, F>, O>
    where
        Ev: EventData,
        O: HandlerOutput,
        F: AsyncFnMut(Arc<Ev>, &mut Ctx) -> O,
    {
        self.events.reject_all();
        self.events.accept(Ev::KIND);
        Dispatcher::new(
            self.events,
            self.ctx,
            Match {
                f,
                _phantom: PhantomData,
            },
        )
    }

    /// Register the concurrent handler. This call determines the [`Dispatcher`] type. You won't be
    /// able to mix `seq` with `on`,  after calling this all handlers must be `on`. See
    /// [`Dispatcher::on`] for full docs. Concurrent handlers require `Ctx: 'static + Send +
    /// Clone`. `Ctx` is getting cloned into each handler, ensure that `impl Clone for Ctx` is
    /// cheap. If you need to mutate the `Ctx` you will have to use `Arc<Mutex>` or similar.
    pub fn on<Ev, F, Fut>(mut self, f: F) -> Started<P, Ctx, Match<Ev, F>, Fut::Output>
    where
        Ctx: 'static + Send,
        Ev: 'static + EventData,
        F: Fn(Arc<Ev>, Ctx) -> Fut,
        Fut: 'static + Send + Future,
        Fut::Output: HandlerOutput,
        <Fut::Output as HandlerOutput>::Error: 'static + Send,
    {
        self.events.reject_all();
        self.events.accept(Ev::KIND);
        Dispatcher::new(
            self.events,
            self.ctx,
            Match {
                f,
                _phantom: PhantomData,
            },
        )
    }
}

/// Builds a compile-time dispatch chain in its type parameter `D`.
/// The chain is unrolled in [`Self::sequential_dispatch`] or [`Self::dispatch`].
///
/// Use [`Self::seq`] to add sequential handlers (`&mut Ctx`, `!Send` future) or
/// [`Self::on`] to add concurrent handlers (`Ctx: Clone + Send`, spawned as tasks). See
/// [`HandlerOutput`] for what a handler may return.
pub struct Dispatcher<P, Ctx, D, H> {
    events: EventStream<P>,
    ctx: Ctx,
    chain: D,
    policy: H,
}

impl<P, Ctx, D, T, E> Dispatcher<P, Ctx, D, StopOnError<T, E>> {
    fn new(events: EventStream<P>, ctx: Ctx, chain: D) -> Self {
        Self {
            events,
            ctx,
            chain,
            policy: StopOnError(PhantomData),
        }
    }

    /// Decide what an error of a handler means, instead of stopping on the first one.
    /// `ControlFlow::Continue` goes on with the next event, `ControlFlow::Break` stops the
    /// dispatcher with an error or a value.
    ///
    /// The policy sees the `Err` of handlers that return a `Result`. It doesn't see
    /// `ControlFlow::Break(Err(..))`, see [`HandlerOutput`], nor failures of the event stream,
    /// which always stop the dispatcher.
    ///
    /// ```
    /// # use simploxide_client::{dispatcher::skip_bad_responses, prelude::*, ws};
    /// async fn run(events: ws::EventStream, bot: ws::Bot) -> ws::ClientResult {
    ///     events
    ///         .into_dispatcher(bot)
    ///         .on(async |_: std::sync::Arc<ContactConnected>, _| ws::ClientResult::Ok(()))
    ///         .on_error(skip_bad_responses)
    ///         .dispatch()
    ///         .await
    ///         .result?;
    ///     Ok(())
    /// }
    /// ```
    pub fn on_error<F>(self, policy: F) -> Dispatcher<P, Ctx, D, F>
    where
        F: FnMut(E) -> ControlFlow<Result<T, E>>,
    {
        Dispatcher {
            events: self.events,
            ctx: self.ctx,
            chain: self.chain,
            policy,
        }
    }
}

impl<P, Ctx, D, H> Dispatcher<P, Ctx, D, H>
where
    D: DispatchEvent<Ctx>,
{
    /// Register a sequential event handler.
    ///
    /// - The handler signature is `AsyncFnMut(ev: Arc<{EventType}>, ctx: &mut Ctx) -> {Output}`, see
    ///   [`HandlerOutput`]
    /// - `Ctx` is whatever type you pass when creating the dispatcher with
    ///   `events.into_local_dispatcher(ctx)`. It will be passed by a mutable reference into all handlers
    /// - `{Eventype}` is one of the data structs defined in [`crate::events`]. Events are dispatched
    ///   statically so this type links the handler to event. When handlers with the same `{EvenType}` are set
    ///   multiple times the last one wins.
    /// - The error type can be arbitrary but all handlers must share it and it must implement `From<ClientError>`.
    /// - Events are processed one at a time; handlers have exclusive `&mut` access to `Ctx`.
    ///
    /// ## Usage
    ///
    /// - Set async fn
    ///
    /// ```ignore
    /// events.into_dispatcher(client)
    ///     .seq(contact_connected)
    ///     .sequential_dispatch()
    ///     .await
    ///     .result?;
    ///
    /// async fn contact_connected(
    ///     ev: Arc<ContactConnected>,
    ///     ctx: &mut ws::Client,
    /// ) -> ClientResult { ... }
    /// ```
    ///
    /// - Set async closure by specifying closure argument and return types
    ///
    /// ```ignore
    /// events.into_dispatcher(client)
    ///     .seq_fallback(async |ev, _| -> ClientResult { ... })
    ///     .seq(async |ev: Arc<ContactConnected>, client| -> ClientResult { ... })
    ///     .sequential_dispatch()
    ///     .await;
    /// ```
    pub fn seq<Ev, O, F>(mut self, f: F) -> Dispatcher<P, Ctx, Intercept<Match<Ev, F>, D>, H>
    where
        Ev: EventData,
        O: HandlerOutput<Value = D::Value, Error = D::Error>,
        F: AsyncFnMut(Arc<Ev>, &mut Ctx) -> O,
    {
        self.events.accept(Ev::KIND);
        Dispatcher {
            events: self.events,
            ctx: self.ctx,
            chain: Intercept {
                d1: Match {
                    f,
                    _phantom: PhantomData,
                },
                d2: self.chain,
            },
            policy: self.policy,
        }
    }

    /// Dispatch events sequentially. Handlers block the event loop, allowing exclusive `&mut Ctx`
    /// access. Runs until a handler stops it, an error isn't tolerated, or the stream ends or
    /// fails. See [`Stopped`] for what is returned.
    ///
    /// Produces a `!Send` future that can be used with [`tokio::task::LocalSet`], on the main
    /// tokio thread, or with a single-threaded runtime.
    pub async fn sequential_dispatch(self) -> Stopped<P, Ctx, D::Value, D::Error>
    where
        P: EventParser,
        D::Error: From<P::Error>,
        H: ErrorPolicy<D::Value, D::Error>,
    {
        self.run_with_ctx_mut(std::future::pending()).await
    }

    /// Like [`Self::sequential_dispatch`] but also stops when `token` is cancelled.
    #[cfg(feature = "cancellation")]
    pub async fn sequential_dispatch_with_cancellation(
        self,
        token: CancellationToken,
    ) -> Stopped<P, Ctx, D::Value, D::Error>
    where
        P: EventParser,
        D::Error: From<P::Error>,
        H: ErrorPolicy<D::Value, D::Error>,
    {
        self.run_with_ctx_mut(token.cancelled()).await
    }

    async fn run_with_ctx_mut<S>(self, stop: S) -> Stopped<P, Ctx, D::Value, D::Error>
    where
        P: EventParser,
        D::Error: From<P::Error>,
        H: ErrorPolicy<D::Value, D::Error>,
        S: Future<Output = ()>,
    {
        let Self {
            mut ctx,
            mut events,
            mut chain,
            mut policy,
        } = self;
        let mut stop = std::pin::pin!(stop);

        let result = loop {
            let event = match next_unless(&mut events, stop.as_mut()).await {
                Ok(Some(event)) => event,
                Ok(None) => break Ok(None),
                Err(e) => break Err(e.into()),
            };
            let Ok(handler) = chain.dispatch_event(event, &mut ctx) else {
                unreachable!(
                    "EventStream filters set by seq/fallback_seq drop events without handlers during parsing"
                );
            };
            let step = handler.await;

            if let ControlFlow::Break(result) = step.unwrap_or_else(|e| policy.on_error(e)) {
                break result.map(Some);
            }
        };

        Stopped {
            events,
            ctx,
            unprocessed: Vec::new(),
            result,
        }
    }
}

impl<P, Ctx, D, H> Dispatcher<P, Ctx, D, H>
where
    P: 'static + EventParser,
    Ctx: 'static + Send + Clone,
    D: ConcurrentDispatchEvent<Ctx>,
    D::Error: From<P::Error>,
{
    /// Register a concurrent event handler.
    ///
    /// - The handler signature is `AsyncFn(ev: Arc<{EventType}>, ctx: Ctx) -> {Output}`, see
    ///   [`HandlerOutput`]
    /// - `Ctx` is whatever is passed into the `into_dispatcher` call. It is cloned into every handler invocation
    /// - `{Eventype}` is one of the data structs defined in [`crate::events`]. Events are dispatched
    ///   statically so this type links the handler to event. When handlers with the same `{EvenType}` are set
    ///   multiple times the last one wins.
    /// - The error type can be arbitrary but all handlers must share it and it must implement `From<ClientError>`.
    /// - All handlers run as tokio tasks so events are processed concurrently(and in parallel on
    ///   multithreaded runtimes).
    ///
    ///
    /// ## Usage
    ///
    /// - Set async fn
    ///
    /// ```ignore
    /// events.into_dispatcher(client)
    ///     .on(contact_connected)
    ///     .dispatch()
    ///     .await
    ///     .result?;
    ///
    /// async fn contact_connected(
    ///     ev: Arc<ContactConnected>,
    ///     ctx: ws::Client,
    /// ) -> ClientResult { ... }
    /// ```
    ///
    /// - Set async closure by specifying closure argument and return types
    ///
    /// ```ignore
    /// events.into_dispatcher(client)
    ///     .fallback(async |ev, _| -> ClientResult { ... })
    ///     .on(async |ev: Arc<ContactConnected>, client| -> ClientResult { ... })
    ///     .dispatch()
    ///     .await;
    /// ```
    pub fn on<Ev, F, Fut>(mut self, f: F) -> Dispatcher<P, Ctx, Intercept<Match<Ev, F>, D>, H>
    where
        Ev: 'static + EventData,
        F: Fn(Arc<Ev>, Ctx) -> Fut,
        Fut: 'static + Send + Future,
        Fut::Output: HandlerOutput<Value = D::Value, Error = D::Error>,
    {
        self.events.accept(Ev::KIND);
        Dispatcher {
            events: self.events,
            ctx: self.ctx,
            chain: Intercept {
                d1: Match {
                    f,
                    _phantom: PhantomData,
                },
                d2: self.chain,
            },
            policy: self.policy,
        }
    }

    /// Spawns handlers as tokio tasks. Handlers execute and resolve in arbitrary order. Runs until
    /// a handler stops it, an error isn't tolerated, or the stream ends or fails. See [`Stopped`]
    /// for what is returned.
    ///
    /// No new handlers start after that, but the running ones are always awaited. The stream is
    /// read meanwhile, because handlers may wait for events, such as file downloads. Those events
    /// are returned in [`Stopped::unprocessed`].
    ///
    /// The returned [`EventStream`] keeps the filters of the dispatcher. Reset them via
    /// [`EventStream::accept_all`] if you want to query the stream manually and process all events
    /// afterwards.
    ///
    /// # Errors and panics
    ///
    /// The first error that stops the dispatcher is returned, also if a handler has stopped it
    /// with a value before. A panic of a handler is resumed after the running handlers have
    /// finished.
    pub async fn dispatch(self) -> Stopped<P, Ctx, D::Value, D::Error>
    where
        H: ErrorPolicy<D::Value, D::Error>,
    {
        self.run_concurrently(std::future::pending()).await
    }

    /// Like [`Self::dispatch`] but also stops when `token` is cancelled.
    #[cfg(feature = "cancellation")]
    pub async fn dispatch_with_cancellation(
        self,
        token: CancellationToken,
    ) -> Stopped<P, Ctx, D::Value, D::Error>
    where
        H: ErrorPolicy<D::Value, D::Error>,
    {
        self.run_concurrently(token.cancelled()).await
    }

    /// Runs concurrent handlers one at a time, producing a `'static + Send` future.
    ///
    /// Unlike [Dispatcher::sequential_dispatch] this clones `Ctx` per event (no `&mut`) and the
    /// resulting future is `Send`. Use when handler execution order matters but you need a
    /// sendable future, e.g. inside `tokio::spawn`.
    pub async fn dispatch_sequentially(self) -> Stopped<P, Ctx, D::Value, D::Error>
    where
        H: ErrorPolicy<D::Value, D::Error>,
    {
        self.run_one_by_one(std::future::pending()).await
    }

    /// Like [`Self::dispatch_sequentially`] but also stops when `token` is cancelled.
    #[cfg(feature = "cancellation")]
    pub async fn dispatch_sequentially_with_cancellation(
        self,
        token: CancellationToken,
    ) -> Stopped<P, Ctx, D::Value, D::Error>
    where
        H: ErrorPolicy<D::Value, D::Error>,
    {
        self.run_one_by_one(token.cancelled()).await
    }

    async fn run_one_by_one<S>(self, stop: S) -> Stopped<P, Ctx, D::Value, D::Error>
    where
        H: ErrorPolicy<D::Value, D::Error>,
        S: Future<Output = ()>,
    {
        let Self {
            ctx,
            mut events,
            chain,
            mut policy,
        } = self;
        let mut stop = std::pin::pin!(stop);

        let result = loop {
            let event = match next_unless(&mut events, stop.as_mut()).await {
                Ok(Some(event)) => event,
                Ok(None) => break Ok(None),
                Err(e) => break Err(e.into()),
            };
            let Ok(handler) = chain.concurrent_dispatch_event(event, ctx.clone()) else {
                unreachable!(
                    "EventStream filters set by on/fallback drop events without handlers during parsing"
                );
            };
            let step = handler.await;

            if let ControlFlow::Break(result) = step.unwrap_or_else(|e| policy.on_error(e)) {
                break result.map(Some);
            }
        };

        Stopped {
            events,
            ctx,
            unprocessed: Vec::new(),
            result,
        }
    }

    async fn run_concurrently<S>(self, stop: S) -> Stopped<P, Ctx, D::Value, D::Error>
    where
        H: ErrorPolicy<D::Value, D::Error>,
        S: Future<Output = ()>,
    {
        let Self {
            ctx,
            mut events,
            chain,
            mut policy,
        } = self;
        let mut stop = std::pin::pin!(stop);
        let mut handlers = tokio::task::JoinSet::new();
        let mut ending = Ending::Exhausted;
        let mut is_stream_over = false;

        loop {
            tokio::select! {
                _ = stop.as_mut() => break,
                next = events.try_next() => match next {
                    Ok(Some(event)) => {
                        let Ok(handler) = chain.concurrent_dispatch_event(event, ctx.clone()) else {
                            unreachable!("EventStream filters set by on/fallback drop events without handlers during parsing");
                        };
                        handlers.spawn(handler);
                    }
                    Ok(None) => {
                        is_stream_over = true;
                        break;
                    }
                    Err(e) => {
                        ending.merge(Ending::Failed(e.into()));
                        break;
                    }
                },
                Some(joined) = handlers.join_next() => {
                    if let Some(end) = Ending::of(joined, &mut policy) {
                        ending.merge(end);
                        break;
                    }
                }
            }
        }

        let mut unprocessed = Vec::new();

        while !handlers.is_empty() {
            tokio::select! {
                Some(joined) = handlers.join_next() => {
                    if let Some(end) = Ending::of(joined, &mut policy) {
                        ending.merge(end);
                    }
                }
                next = events.try_next(), if !is_stream_over => match next {
                    Ok(Some(event)) => unprocessed.push(event),
                    Ok(None) => is_stream_over = true,
                    Err(e) => ending.merge(Ending::Failed(e.into())),
                },
            }
        }

        let result = match ending {
            Ending::Exhausted => Ok(None),
            Ending::Value(value) => Ok(Some(value)),
            Ending::Failed(error) => Err(error),
            Ending::Panicked(error) => std::panic::resume_unwind(error.into_panic()),
        };

        Stopped {
            events,
            ctx,
            unprocessed,
            result,
        }
    }
}

/// Returns `None` once `stop` resolves, even if events are waiting
async fn next_unless<P, S>(
    events: &mut EventStream<P>,
    stop: Pin<&mut S>,
) -> Result<Option<Event>, P::Error>
where
    P: EventParser,
    S: Future<Output = ()>,
{
    tokio::select! {
        biased;
        _ = stop => Ok(None),
        next = events.try_next() => next,
    }
}

/// How a concurrent run ends. The first failure wins over the first value
enum Ending<T, E> {
    Exhausted,
    Value(T),
    Failed(E),
    Panicked(tokio::task::JoinError),
}

impl<T, E> Ending<T, E> {
    /// `None` if the dispatcher goes on
    fn of<H: ErrorPolicy<T, E>>(
        joined: Result<Step<T, E>, tokio::task::JoinError>,
        policy: &mut H,
    ) -> Option<Self> {
        let flow = match joined {
            Ok(step) => step.unwrap_or_else(|e| policy.on_error(e)),
            Err(e) => return Some(Self::Panicked(e)),
        };

        match flow {
            ControlFlow::Continue(()) => None,
            ControlFlow::Break(Ok(value)) => Some(Self::Value(value)),
            ControlFlow::Break(Err(error)) => Some(Self::Failed(error)),
        }
    }

    fn merge(&mut self, next: Self) {
        if matches!(
            (&*self, &next),
            (Self::Exhausted, _) | (Self::Value(_), Self::Failed(_) | Self::Panicked(_))
        ) {
            *self = next;
        }
    }
}

pub trait DispatchEvent<Ctx> {
    type Value;
    type Error;
    type Future<'s>: Future<Output = Step<Self::Value, Self::Error>>
    where
        Self: 's,
        Ctx: 's;

    fn dispatch_event<'s>(
        &'s mut self,
        ev: Event,
        ctx: &'s mut Ctx,
    ) -> Result<Self::Future<'s>, (Event, &'s mut Ctx)>;
}

pub trait ConcurrentDispatchEvent<Ctx>
where
    Ctx: 'static + Send,
{
    type Value: 'static + Send;
    type Error: 'static + Send;

    fn concurrent_dispatch_event(
        &self,
        ev: Event,
        ctx: Ctx,
    ) -> Result<
        impl 'static + Send + Future<Output = Step<Self::Value, Self::Error>> + use<Self, Ctx>,
        (Event, Ctx),
    >;
}

// ---- Dispatcher combinators -----

pub struct Fallback<F> {
    f: F,
}

impl<Ctx, O, F> DispatchEvent<Ctx> for Fallback<F>
where
    O: HandlerOutput,
    F: AsyncFnMut(Event, &mut Ctx) -> O,
{
    type Value = O::Value;
    type Error = O::Error;
    // TODO: Wait for `async_fn_traits` stabilization and use AsyncFnMut::CallRefFuture<'s> here
    type Future<'s>
        = Pin<Box<dyn 's + Future<Output = Step<O::Value, O::Error>>>>
    where
        Self: 's,
        Ctx: 's;

    fn dispatch_event<'s>(
        &'s mut self,
        ev: Event,
        ctx: &'s mut Ctx,
    ) -> Result<Self::Future<'s>, (Event, &'s mut Ctx)> {
        let handler = (self.f)(ev, ctx);
        Ok(Box::pin(async move { handler.await.into_step() }))
    }
}

impl<Ctx, F, Fut> ConcurrentDispatchEvent<Ctx> for Fallback<F>
where
    Ctx: 'static + Send,
    // TODO: Wait for `async_fn_traits` stabilization and use AsyncFn with for<'a>
    // CallRefFuture<'a>: 'static + Send instead
    F: Fn(Event, Ctx) -> Fut,
    Fut: 'static + Send + Future,
    Fut::Output: HandlerOutput,
    <Fut::Output as HandlerOutput>::Value: 'static + Send,
    <Fut::Output as HandlerOutput>::Error: 'static + Send,
{
    type Value = <Fut::Output as HandlerOutput>::Value;
    type Error = <Fut::Output as HandlerOutput>::Error;

    fn concurrent_dispatch_event(
        &self,
        ev: Event,
        ctx: Ctx,
    ) -> Result<
        impl 'static + Send + Future<Output = Step<Self::Value, Self::Error>> + use<Ctx, F, Fut>,
        (Event, Ctx),
    > {
        Ok((self.f)(ev, ctx).map(HandlerOutput::into_step))
    }
}

pub struct Match<Ev, F> {
    f: F,
    _phantom: PhantomData<Ev>,
}

impl<Ctx, Ev, O, F> DispatchEvent<Ctx> for Match<Ev, F>
where
    Ev: EventData,
    O: HandlerOutput,
    F: AsyncFnMut(Arc<Ev>, &mut Ctx) -> O,
{
    type Value = O::Value;
    type Error = O::Error;
    // TODO: Wait for `async_fn_traits` stabilization and use AsyncFnMut::CallRefFuture<'s> here
    type Future<'s>
        = Pin<Box<dyn 's + Future<Output = Step<O::Value, O::Error>>>>
    where
        Self: 's,
        Ctx: 's;

    fn dispatch_event<'s>(
        &'s mut self,
        ev: Event,
        ctx: &'s mut Ctx,
    ) -> Result<Self::Future<'s>, (Event, &'s mut Ctx)> {
        match Ev::from_event(ev) {
            Ok(ev) => {
                let handler = (self.f)(ev, ctx);
                Ok(Box::pin(async move { handler.await.into_step() }))
            }
            Err(ev) => Err((ev, ctx)),
        }
    }
}

impl<Ctx, Ev, F, Fut> ConcurrentDispatchEvent<Ctx> for Match<Ev, F>
where
    Ctx: 'static + Send,
    Ev: 'static + EventData,
    // TODO: Wait for `async_fn_traits` stabilization and use AsyncFn with for<'a>
    // CallRefFuture<'a>: 'static instead
    F: Fn(Arc<Ev>, Ctx) -> Fut,
    Fut: 'static + Send + Future,
    Fut::Output: HandlerOutput,
    <Fut::Output as HandlerOutput>::Value: 'static + Send,
    <Fut::Output as HandlerOutput>::Error: 'static + Send,
{
    type Value = <Fut::Output as HandlerOutput>::Value;
    type Error = <Fut::Output as HandlerOutput>::Error;

    fn concurrent_dispatch_event(
        &self,
        ev: Event,
        ctx: Ctx,
    ) -> Result<
        impl 'static + Send + Future<Output = Step<Self::Value, Self::Error>> + use<Ctx, Ev, F, Fut>,
        (Event, Ctx),
    > {
        match Ev::from_event(ev) {
            Ok(ev) => Ok((self.f)(ev, ctx).map(HandlerOutput::into_step)),
            Err(ev) => Err((ev, ctx)),
        }
    }
}

pub struct Intercept<D1, D2> {
    d1: D1,
    d2: D2,
}

impl<Ctx, D1, D2> DispatchEvent<Ctx> for Intercept<D1, D2>
where
    D1: DispatchEvent<Ctx>,
    D2: DispatchEvent<Ctx, Value = D1::Value, Error = D1::Error>,
{
    type Value = D1::Value;
    type Error = D1::Error;
    type Future<'s>
        = futures::future::Either<D1::Future<'s>, D2::Future<'s>>
    where
        Self: 's,
        Ctx: 's;

    fn dispatch_event<'s>(
        &'s mut self,
        ev: Event,
        ctx: &'s mut Ctx,
    ) -> Result<Self::Future<'s>, (Event, &'s mut Ctx)> {
        self.d1
            .dispatch_event(ev, ctx)
            .map(futures::future::Either::Left)
            .or_else(|(ev, ctx)| {
                self.d2
                    .dispatch_event(ev, ctx)
                    .map(futures::future::Either::Right)
            })
    }
}

impl<Ctx, D1, D2> ConcurrentDispatchEvent<Ctx> for Intercept<D1, D2>
where
    Ctx: 'static + Send,
    D1: ConcurrentDispatchEvent<Ctx>,
    D2: ConcurrentDispatchEvent<Ctx, Value = D1::Value, Error = D1::Error>,
{
    type Value = D1::Value;
    type Error = D1::Error;

    fn concurrent_dispatch_event(
        &self,
        ev: Event,
        ctx: Ctx,
    ) -> Result<
        impl 'static + Send + Future<Output = Step<Self::Value, Self::Error>> + use<Ctx, D1, D2>,
        (Event, Ctx),
    > {
        self.d1
            .concurrent_dispatch_event(ev, ctx)
            .map(futures::future::Either::Left)
            .or_else(|(ev, ctx)| {
                self.d2
                    .concurrent_dispatch_event(ev, ctx)
                    .map(futures::future::Either::Right)
            })
    }
}

#[cfg(test)]
mod tests {
    use simploxide_api_types::client_api::BadResponseError;
    use tokio::sync::mpsc;

    use std::{
        sync::atomic::{AtomicBool, AtomicUsize, Ordering},
        task::Context,
        time::Duration,
    };

    use super::*;
    use crate::{EventKind, id::UserId};

    const HANDLER_DURATION: Duration = Duration::from_millis(200);
    const FAILURE_DELAY: Duration = Duration::from_millis(20);
    const MAX_POLLS_OF_A_SLEEPING_DISPATCHER: usize = 20;

    #[derive(Debug)]
    struct Broken;

    /// A raw event that is either an undocumented event or a failure of the backend
    struct Raw(Option<&'static str>);

    impl Raw {
        fn check(&self) -> Result<&'static str, Broken> {
            self.0.ok_or(Broken)
        }
    }

    impl EventParser for Raw {
        type Error = Broken;

        fn parse_kind(&self) -> Result<EventKind, Self::Error> {
            self.check().map(|_| EventKind::Undocumented)
        }

        fn parse_user_id(&self) -> Result<Option<UserId>, Self::Error> {
            self.check().map(|_| None)
        }

        fn parse_event(&self) -> Result<Event, Self::Error> {
            self.check()
                .map(|name| Event::Undocumented(serde_json::json!({ "name": name })))
        }
    }

    #[tokio::test]
    async fn dispatcher_sleeps_while_handlers_finish_after_the_stream_ended() {
        let events: EventStream<Raw> = [Raw(Some("slow"))].into_iter().collect();

        let mut dispatch = std::pin::pin!(
            events
                .into_dispatcher(())
                .fallback(async |_, ()| {
                    tokio::time::sleep(HANDLER_DURATION).await;
                    Ok::<_, Broken>(())
                })
                .dispatch()
        );
        let polls = AtomicUsize::new(0);
        let result = std::future::poll_fn(|cx: &mut Context<'_>| {
            polls.fetch_add(1, Ordering::Relaxed);
            dispatch.as_mut().poll(cx)
        })
        .await;

        assert!(result.result.is_ok());
        assert!(polls.into_inner() <= MAX_POLLS_OF_A_SLEEPING_DISPATCHER);
    }

    #[tokio::test]
    async fn a_stream_failure_while_stopping_does_not_abort_running_handlers() {
        let (sender, receiver) = mpsc::unbounded_channel();
        let finished = Arc::new(AtomicBool::new(false));
        sender.send(Raw(Some("slow"))).ok().unwrap();
        sender.send(Raw(Some("stop"))).ok().unwrap();

        let dispatch = EventStream::from(receiver)
            .into_dispatcher(finished.clone())
            .fallback(async |ev, finished: Arc<AtomicBool>| {
                if let Event::Undocumented(json) = ev
                    && json["name"] == "stop"
                {
                    return Ok::<_, Broken>(ControlFlow::Break(()));
                }

                tokio::time::sleep(HANDLER_DURATION).await;
                finished.store(true, Ordering::Relaxed);
                Ok(ControlFlow::Continue(()))
            })
            .dispatch();
        let fail = async {
            tokio::time::sleep(FAILURE_DELAY).await;
            sender.send(Raw(None)).ok().unwrap();
        };
        let (stopped, ()) = tokio::join!(dispatch, fail);

        assert!(stopped.result.is_err());
        assert!(finished.load(Ordering::Relaxed));
    }

    #[derive(Debug, PartialEq)]
    enum Failure {
        Stream,
        Handler(&'static str),
    }

    impl From<Broken> for Failure {
        fn from(_: Broken) -> Self {
            Self::Stream
        }
    }

    /// Events named `bad` fail and events named `stop` stop with their name. All others continue
    fn by_name(ev: Event) -> Result<ControlFlow<String>, Failure> {
        let name = name_of(&ev);

        match name {
            "bad" => Err(Failure::Handler("bad")),
            "stop" => Ok(ControlFlow::Break(name.to_owned())),
            _ => Ok(ControlFlow::Continue(())),
        }
    }

    fn name_of(ev: &Event) -> &str {
        match ev {
            Event::Undocumented(json) => json["name"].as_str().unwrap(),
            _ => unreachable!("Tests only produce undocumented events"),
        }
    }

    fn events(names: &[&'static str]) -> EventStream<Raw> {
        names.iter().map(|name| Raw(Some(name))).collect()
    }

    fn assert_send<T: Send>(value: T) -> T {
        value
    }

    async fn next_name(events: &mut EventStream<Raw>) -> Option<String> {
        let event = events.try_next().await.unwrap();
        event.map(|ev| name_of(&ev).to_owned())
    }

    #[tokio::test]
    async fn without_a_policy_the_first_error_stops_the_dispatcher() {
        let stopped = events(&["bad", "next"])
            .into_dispatcher(())
            .seq_fallback(async |ev, _| by_name(ev))
            .sequential_dispatch()
            .await;

        assert_eq!(stopped.result, Err(Failure::Handler("bad")));
    }

    #[tokio::test]
    async fn a_failed_run_gives_back_the_events_that_were_not_handled() {
        let mut stopped = events(&["bad", "next"])
            .into_dispatcher(())
            .seq_fallback(async |ev, _| by_name(ev))
            .sequential_dispatch()
            .await;

        assert_eq!(next_name(&mut stopped.events).await.unwrap(), "next");
    }

    #[tokio::test]
    async fn an_error_that_the_policy_tolerates_does_not_stop_the_dispatcher() {
        let stopped = events(&["bad", "stop"])
            .into_dispatcher(())
            .seq_fallback(async |ev, _| by_name(ev))
            .on_error(|_| ControlFlow::Continue(()))
            .sequential_dispatch()
            .await;

        assert_eq!(stopped.result, Ok(Some("stop".to_owned())));
    }

    #[tokio::test]
    async fn the_policy_can_stop_with_a_value() {
        const RECOVERED: u8 = 7;

        let stopped = events(&["bad"])
            .into_dispatcher(())
            .fallback(async |_, ()| Err::<ControlFlow<u8>, _>(Failure::Handler("bad")))
            .on_error(|_| ControlFlow::Break(Ok(RECOVERED)))
            .dispatch()
            .await;

        assert_eq!(stopped.result, Ok(Some(RECOVERED)));
    }

    #[tokio::test]
    async fn a_break_with_an_error_is_not_judged_by_the_policy() {
        let stopped = events(&["bad"])
            .into_dispatcher(())
            .fallback(async |_, ()| {
                ControlFlow::<Result<(), _>>::Break(Err(Failure::Handler("critical")))
            })
            .on_error(|_| ControlFlow::Continue(()))
            .dispatch()
            .await;

        assert_eq!(stopped.result, Err(Failure::Handler("critical")));
    }

    #[tokio::test]
    async fn a_stream_failure_is_not_judged_by_the_policy() {
        let events: EventStream<Raw> = [Raw(None), Raw(Some("next"))].into_iter().collect();

        let stopped = events
            .into_dispatcher(())
            .seq_fallback(async |ev, _| by_name(ev))
            .on_error(|_| ControlFlow::Continue(()))
            .sequential_dispatch()
            .await;

        assert_eq!(stopped.result, Err(Failure::Stream));
    }

    #[tokio::test]
    async fn the_end_of_the_stream_stops_without_a_value() {
        let stopped = events(&["next"])
            .into_dispatcher(())
            .seq_fallback(async |ev, _| by_name(ev))
            .sequential_dispatch()
            .await;

        assert_eq!(stopped.result, Ok(None));
    }

    #[tokio::test]
    async fn events_that_arrive_while_stopping_are_unprocessed() {
        let (sender, receiver) = mpsc::unbounded_channel();
        sender.send(Raw(Some("slow"))).ok().unwrap();
        sender.send(Raw(Some("stop"))).ok().unwrap();

        let dispatch = EventStream::from(receiver)
            .into_dispatcher(())
            .fallback(async |ev, ()| {
                if name_of(&ev) == "slow" {
                    tokio::time::sleep(HANDLER_DURATION).await;
                }

                by_name(ev)
            })
            .dispatch();
        let send_late = async {
            tokio::time::sleep(FAILURE_DELAY).await;
            sender.send(Raw(Some("late"))).ok().unwrap();
        };
        let (stopped, ()) = tokio::join!(dispatch, send_late);

        let names: Vec<&str> = stopped.unprocessed.iter().map(name_of).collect();
        assert_eq!(names, ["late"]);
    }

    #[tokio::test]
    async fn an_error_replaces_the_value_of_an_earlier_stop() {
        let stopped = events(&["slow", "stop"])
            .into_dispatcher(())
            .fallback(async |ev, ()| {
                if name_of(&ev) == "slow" {
                    tokio::time::sleep(HANDLER_DURATION).await;
                    return Err(Failure::Handler("slow"));
                }

                by_name(ev)
            })
            .dispatch()
            .await;

        assert_eq!(stopped.result, Err(Failure::Handler("slow")));
    }

    #[tokio::test]
    async fn stream_events_stops_at_an_error_and_gives_the_stream_back() {
        let mut stopped = events(&["bad", "next"])
            .stream_events(async |ev| by_name(ev))
            .await;

        assert_eq!(stopped.result, Err(Failure::Handler("bad")));
        assert_eq!(next_name(&mut stopped.events).await.unwrap(), "next");
    }

    #[tokio::test]
    async fn concurrent_dispatch_futures_can_be_spawned() {
        let chain = |events: EventStream<Raw>| {
            events
                .into_dispatcher(())
                .fallback(async |ev, ()| by_name(ev))
                .on_error(|_| ControlFlow::Continue(()))
        };

        let concurrent = tokio::spawn(assert_send(chain(events(&["stop"])).dispatch()));
        let one_by_one = tokio::spawn(assert_send(
            chain(events(&["stop"])).dispatch_sequentially(),
        ));

        assert!(concurrent.await.unwrap().result.is_ok());
        assert!(one_by_one.await.unwrap().result.is_ok());
    }

    /// The handler shapes of one chain only have to agree on the value and error types
    #[tokio::test]
    async fn all_handler_shapes_mix_in_one_chain() {
        use crate::events::{ContactConnected, NewChatItems};

        let concurrent = events(&[])
            .into_dispatcher(())
            .on(async |_: Arc<NewChatItems>, ()| Ok::<(), Failure>(()))
            .on(async |_: Arc<ContactConnected>, ()| ControlFlow::Break(Ok::<(), Failure>(())))
            .dispatch()
            .await;
        let sequential = events(&[])
            .into_dispatcher(())
            .seq(async |_: Arc<NewChatItems>, _| ControlFlow::Break(Ok::<(), Failure>(())))
            .seq(async |_: Arc<ContactConnected>, _| {
                Ok::<ControlFlow<()>, Failure>(ControlFlow::Break(()))
            })
            .sequential_dispatch()
            .await;

        assert_eq!(concurrent.result, Ok(None));
        assert_eq!(sequential.result, Ok(None));
    }

    #[derive(Debug)]
    enum CallError {
        Bad(BadResponseError),
        Transport,
    }

    impl From<BadResponseError> for CallError {
        fn from(e: BadResponseError) -> Self {
            Self::Bad(e)
        }
    }

    impl std::fmt::Display for CallError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{self:?}")
        }
    }

    impl std::error::Error for CallError {}

    impl ClientApiError for CallError {
        fn bad_response(&self) -> Option<&BadResponseError> {
            match self {
                Self::Bad(e) => Some(e),
                Self::Transport => None,
            }
        }

        fn bad_response_mut(&mut self) -> Option<&mut BadResponseError> {
            match self {
                Self::Bad(e) => Some(e),
                Self::Transport => None,
            }
        }
    }

    fn bad_response() -> CallError {
        CallError::Bad(BadResponseError::Undocumented(serde_json::json!({})))
    }

    #[test]
    fn skip_bad_responses_continues_after_a_bad_response() {
        let flow = skip_bad_responses::<(), _>(bad_response());

        assert!(flow.is_continue());
    }

    #[test]
    fn skip_bad_responses_stops_on_other_errors() {
        let flow = skip_bad_responses::<(), _>(CallError::Transport);

        assert!(matches!(
            flow,
            ControlFlow::Break(Err(CallError::Transport))
        ));
    }

    #[test]
    fn skip_bad_response_turns_a_bad_response_into_none() {
        let result = Err::<(), _>(bad_response()).skip_bad_response();

        assert!(matches!(result, Ok(None)));
    }

    #[test]
    fn skip_bad_response_returns_other_errors() {
        let result = Err::<(), _>(CallError::Transport).skip_bad_response();

        assert!(matches!(result, Err(CallError::Transport)));
    }

    #[test]
    fn or_break_leaves_with_the_converted_error() {
        let flow: ControlFlow<Result<(), Failure>> = Err::<(), _>(Broken).or_break();

        assert_eq!(flow, ControlFlow::Break(Err(Failure::Stream)));
    }
}
