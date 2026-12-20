//! Generalized command dispatch for SimpleX bots.
//!
//! # Overview
//!
//! The [`commands!`](macro@crate::commands) macro generates a `Commands` struct with three methods:
//!
//! - `Commands::dispatch(input, ctx)`: routes a raw message string to a handler.
//! - `Commands::usage(name, filter)`: returns a usage string for a named command.
//! - `Commands::menu(filter)`: builds a [`ChatBotCommand`] menu tree for the current context.
//!
//! # Macro configuration
//!
//! ```ignore
//! commands! {
//!     ctx: ExecCtx,              // handler context type (required); `&mut ExecCtx` for exclusive access
//!     filter: FilterCtx,         // predicate context type, derived from ExecCtx via FromCtx
//!     error: MyError,            // handler error type E in Ran(Err(E)) (required)
//!     parse_error: MyParseError, // parse error type P in InvalidArg { error: P }, default: String
//!     return: MyOutput,          // handler return type T in Ran(Ok(T)), default: ()
//!
//!     // ... command and prefix declarations
//! }
//! ```
//!
//! The keys can go in any order but before the commands. `filter`, `parse_error`, and `return` are
//! optional. When `filter` is omitted, `()` is used as the filter context and `Commands::menu()`
//! and `Commands::usage(name)` don't take the `filter` argument. When `parse_error` is omitted, it
//! defaults to `String`.
//!
//! # Shared and exclusive contexts
//!
//! The `ctx` key selects how `dispatch` and all handlers access the context:
//!
//! | Declaration                       | `dispatch` and handlers take | Use with                                              |
//! |-----------------------------------|------------------------------|-------------------------------------------------------|
//! | `ctx: ExecCtx` or `ctx: &ExecCtx` | `&ExecCtx`                   | concurrent dispatchers: `on` + `dispatch`             |
//! | `ctx: &mut ExecCtx`               | `&mut ExecCtx`               | sequential dispatchers: `seq` + `sequential_dispatch` |
//!
//! In the exclusive mode handlers can mutate the context directly without locks:
//!
//! ```ignore
//! commands! {
//!     ctx: &mut State,
//!     error: ClientError,
//!
//!     cmd "count" |> exec_count {}
//! }
//!
//! async fn exec_count(state: &mut State) -> ClientResult<()> {
//!     state.counter += 1;
//!     Ok(())
//! }
//! ```
//!
//! The `dispatch` future is `Send` when the context reference and all handler futures are `Send`.
//! Concurrent dispatchers require that, sequential dispatchers also accept `!Send` contexts.
//!
//! # Lifetimes
//!
//! Contexts with a lifetime parameter must use the name `'ctx`: `ctx: MyCtx<'ctx>`,
//! `ctx: &mut MyCtx<'ctx>`, `filter: MyFilter<'ctx>`.
//!
//! The same name is available in the `return` type: write `return: &'ctx str` or
//! `return: MyView<'ctx>` to return the data borrowed from the context. In the exclusive mode
//! `'ctx` covers only the data behind the context lifetime parameter, data borrowed from the
//! `&mut` reference itself has the lifetime `'call`: `return: &'call str`. The context stays
//! mutably borrowed while such a value is alive.
//!
//! `FilterCtx` must implement `FromCtx<ExecCtx>`. It is constructed once per `dispatch` call and
//! passed to all predicate evaluations. It should be cheap to build(typically a few copied
//! fields from `ExecCtx`)  without acquiring locks or doing I/O.
//!
//! # Command declarations
//!
//! ```ignore
//! cmd "name" $([$allow])? $(gate($gate))? $((menu $(: "Group")?))?
//!     |> handler_fn
//!     { $(desc: "...",)? $(usage: "...",)? $(arg_hint: "...",)? }
//! ```
//!
//! - `"name"`: literal command name (without the leading `/`). `dispatch` strips the `/`.
//! - `[$allow]`: optional allowance predicate. If it returns `false`, dispatch returns
//!   `Denied { cmd_name }`. Use for per-caller conditions: access levels, rate limits, etc.
//! - `gate($gate)`: optional gate predicate. If it returns `false`, the command is treated as
//!   `Unmatched` - it does not exist for the current context. Use to toggle features globally.
//! - `(menu)` or `(menu: "Group")`: opt the command into the menu. Without a group, it goes
//!   into the top-level list; with a group, it is placed under a named submenu.
//! - `desc: "..."`: menu item label; falls back to the `usage` string and then to the command name.
//! - `usage: "..."`: usage string returned by `Commands::usage`. Commands without a `usage`
//!   block return `None` from `usage()`.
//! - `arg_hint: "..."`: argument placeholder shown in the client when the user taps the button.
//!
//! The same name can be declared several times with different predicates. The first declaration
//! with passing predicates handles the command.
//!
//! # Prefix declarations
//!
//! Prefixes must be declared after all commands.
//!
//! ```ignore
//! prefix "prefix_" $([$pallow])? $(gate($pgate))?
//!     |> handler_fn
//!     { $(usage: "...")? }
//! ```
//!
//! Prefix commands match any input whose name starts with the given prefix literal. The characters
//! after the prefix are passed as the `args` string to the handler (or parsed via `FromArgs`).
//! The prefix literal is a plain string, `_` and other characters have no special meaning.
//! `[$pallow]` and `gate($pgate)` are both optional and behave identically to regular commands.
//!
//! # Handler signatures
//!
//! All handlers are `async fn` returning `Result<T, E>` where `T` and `E` match the macro's
//! `return` and `error` configuration. The signature is inferred, no annotations are needed:
//!
//! ```ignore
//! async fn handler([args], [ctx]) -> Result<T, E>
//! ```
//!
//! Both parameters are optional and independent, any `args` form works with any `ctx` form. When
//! both are present `args` goes first.
//!
//! | `args`        | Receives                                                                                 |
//! |---------------|------------------------------------------------------------------------------------------|
//! | omitted       | Arguments are ignored.                                                                   |
//! | `&str`        | Everything after the command name, trimmed.                                              |
//! | `A: FromArgs` | Parsed arguments. On failure the handler isn't called and dispatch returns `InvalidArg`. |
//!
//! | `ctx`                   | Receives                                          |
//! |-------------------------|---------------------------------------------------|
//! | omitted                 | The context is ignored.                           |
//! | `&ExecCtx`              | The whole context, available in both modes.       |
//! | `&mut ExecCtx`          | The whole context, only with `ctx: &mut ExecCtx`. |
//! | `Sub: FromCtx<ExecCtx>` | A value projected from the context.               |
//!
//! A type implementing both [`FromArgs`] and [`FromCtx<ExecCtx>`] is ambiguous as the only
//! parameter of a handler.
//!
//! ## `FromArgs`
//!
//! ```ignore
//! impl FromArgs for MyArgs {
//!     type Err = String; // must implement Into<P>, P is the `parse_error` type
//!     fn from_args(args: &str) -> Result<Self, Self::Err> {
//!         let (a, b) = args.split_once(' ').ok_or("expected: <a> <b>")?;
//!         Ok(Self { a: a.to_owned(), b: b.trim().to_owned() })
//!     }
//! }
//!
//! async fn handler(MyArgs { a, b }: MyArgs, ctx: &ExecCtx) -> Result<T, E>
//! ```
//!
//! The parsed type can't borrow from the input, take `args: &str` to avoid allocations.
//!
//! ## `FromCtx`
//!
//! ```ignore
//! impl FromCtx<ExecCtx> for SubCtx {
//!     fn from_ctx(ctx: &ExecCtx) -> Self {
//!         SubCtx { bot: ctx.bot.clone(), chat: ctx.chat }
//!     }
//! }
//!
//! async fn handler(sub: SubCtx) -> Result<T, E>
//! ```
//!
//! The projected value can't borrow from the `&ExecCtx` reference itself but it can copy out
//! references held by the context: `impl<'a> FromCtx<CmdCtx<'a>> for BotCtx<'a>`.
//!
//! The same trait builds `FilterCtx` from `ExecCtx` and predicate parameters from `FilterCtx`.
//!
//! # Predicates
//!
//! Predicates are `Fn` values (closures or function pointers) evaluated at dispatch time against
//! the filter context. Two calling conventions:
//!
//! ```ignore
//! fn pred(ctx: &FilterCtx) -> bool           // full filter context
//! fn pred(sub: Sub) -> bool                  // projected slice, Sub: FromCtx<FilterCtx>
//! ```
//!
//! The narrowed form is useful when allowance and gate predicates depend on disjoint subsets of
//! the filter context, keeping each predicate decoupled from the full type.
//!
//! # `CmdExec` variants
//!
//! [`CmdExec<T, E, P>`] is the return type of `dispatch`. `P` is set by the `parse_error` macro
//! key (default: `String`). `P` and `E` are independent - parse errors never contaminate the
//! handler error type.
//!
//! | Variant                             | Meaning                                                                                                  |
//! |-------------------------------------|----------------------------------------------------------------------------------------------------------|
//! | `Ran(Ok(T))`                        | Handler ran and succeeded.                                                                               |
//! | `Ran(Err(E))`                       | Handler ran and returned an error (e.g. a failed network send).                                          |
//! | `Unmatched`                         | No command or prefix matched the input.                                                                  |
//! | `Denied { cmd_name }`               | Command/prefix matched and gated, but the allowance predicate returned `false`.                          |
//! | `InvalidArg { cmd_name, error: P }` | Command matched and allowed, but `FromArgs::from_args` failed. The error is `A::Err` converted into `P`. |
//!
//! `result()` collapses this into `Result<Option<T>, E>`, returning `Ok(None)` for `Unmatched`,
//! `Denied`, and `InvalidArg`. `was_handled()` returns `false` only for `Unmatched`.

#[doc(hidden)]
pub use crate::types::ChatBotCommand;

pub enum CmdExec<T = (), E = Box<dyn std::error::Error + Send + Sync>, P = E> {
    Ran(Result<T, E>),
    Unmatched,
    Denied { cmd_name: &'static str },
    InvalidArg { cmd_name: &'static str, error: P },
}

impl<T, E, P> CmdExec<T, E, P> {
    pub fn result(self) -> Result<Option<T>, E> {
        match self {
            Self::Ran(Ok(t)) => Ok(Some(t)),
            Self::Ran(Err(e)) => Err(e),
            Self::Unmatched | Self::Denied { .. } | Self::InvalidArg { .. } => Ok(None),
        }
    }

    pub fn was_handled(&self) -> bool {
        !matches!(self, Self::Unmatched)
    }
}

impl<T: std::fmt::Debug, E: std::fmt::Debug, P: std::fmt::Debug> std::fmt::Debug
    for CmdExec<T, E, P>
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ran(r) => f.debug_tuple("Ran").field(r).finish(),
            Self::Unmatched => write!(f, "Unmatched"),
            Self::Denied { cmd_name } => f
                .debug_struct("Denied")
                .field("cmd_name", cmd_name)
                .finish(),
            Self::InvalidArg { cmd_name, error } => f
                .debug_struct("InvalidArg")
                .field("cmd_name", cmd_name)
                .field("error", error)
                .finish(),
        }
    }
}

pub trait FromArgs: Sized {
    type Err;

    fn from_args(args: &str) -> Result<Self, Self::Err>;
}

pub trait FromCtx<Ctx> {
    fn from_ctx(ctx: &Ctx) -> Self;
}

impl<T> FromCtx<T> for () {
    fn from_ctx(_: &T) -> Self {}
}

pub struct NoParams;
pub struct ArgsOnly<A, M>(std::marker::PhantomData<(A, M)>);
pub struct CtxOnly<X, M>(std::marker::PhantomData<(X, M)>);
pub struct ArgsAndCtx<A, MA, X, MX>(std::marker::PhantomData<(A, MA, X, MX)>);

#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a valid command handler for this `commands!` configuration",
    note = "expected `async fn([args], [ctx]) -> Result<T, E>` where both parameters are optional",
    note = "`args` is `&str` or a type implementing `FromArgs` with `Err: Into<parse_error>`",
    note = "`ctx` is a reference to the `ctx` type or a type implementing `FromCtx<ctx>`; `&mut` requires `ctx: &mut ..`",
    note = "`T` and `E` must be exactly the `return` and `error` types"
)]
pub trait Handler<'a, C: 'a, Marker, E, T = (), P = E>: 'a + Sized {
    type Output: 'a + std::future::Future<Output = CmdExec<T, E, P>>;

    fn call(self, cmd_name: &'static str, args: &'a str, ctx: C) -> Self::Output;
}

type RanFuture<Fut, T, E, P> = futures::future::Map<Fut, fn(Result<T, E>) -> CmdExec<T, E, P>>;
type ParsedFuture<Fut, T, E, P> =
    futures::future::Either<RanFuture<Fut, T, E, P>, std::future::Ready<CmdExec<T, E, P>>>;

fn ran<Fut, T, E, P>(fut: Fut) -> RanFuture<Fut, T, E, P>
where
    Fut: std::future::Future<Output = Result<T, E>>,
{
    futures::FutureExt::map(fut, CmdExec::Ran)
}

fn invalid_arg<Fut, T, E, P>(cmd_name: &'static str, error: P) -> ParsedFuture<Fut, T, E, P> {
    futures::future::Either::Right(std::future::ready(CmdExec::InvalidArg { cmd_name, error }))
}

// async fn exec_foo() -> Result<T, E>
impl<'a, C, E, T, P, F, Fut> Handler<'a, C, NoParams, E, T, P> for F
where
    C: 'a,
    T: 'a,
    E: 'a,
    P: 'a,
    F: 'a + FnOnce() -> Fut,
    Fut: 'a + std::future::Future<Output = Result<T, E>>,
{
    type Output = RanFuture<Fut, T, E, P>;

    fn call(self, _cmd_name: &'static str, _args: &'a str, _ctx: C) -> Self::Output {
        ran(self())
    }
}

// async fn exec_foo(args: A) -> Result<T, E>
impl<'a, C, A, M, E, T, P, F, Fut> Handler<'a, C, ArgsOnly<A, M>, E, T, P> for F
where
    C: 'a,
    T: 'a,
    E: 'a,
    P: 'a,
    A: ArgsParam<'a, P, M>,
    F: 'a + FnOnce(A) -> Fut,
    Fut: 'a + std::future::Future<Output = Result<T, E>>,
{
    type Output = ParsedFuture<Fut, T, E, P>;

    fn call(self, cmd_name: &'static str, args: &'a str, _ctx: C) -> Self::Output {
        match A::parse(args) {
            Ok(args) => futures::future::Either::Left(ran(self(args))),
            Err(error) => invalid_arg(cmd_name, error),
        }
    }
}

// async fn exec_foo(ctx: X) -> Result<T, E>
impl<'a, C, X, M, E, T, P, F, Fut> Handler<'a, C, CtxOnly<X, M>, E, T, P> for F
where
    C: 'a,
    T: 'a,
    E: 'a,
    P: 'a,
    X: CtxParam<C, M>,
    F: 'a + FnOnce(X) -> Fut,
    Fut: 'a + std::future::Future<Output = Result<T, E>>,
{
    type Output = RanFuture<Fut, T, E, P>;

    fn call(self, _cmd_name: &'static str, _args: &'a str, ctx: C) -> Self::Output {
        ran(self(X::project(ctx)))
    }
}

// async fn exec_foo(args: A, ctx: X) -> Result<T, E>
impl<'a, C, A, MA, X, MX, E, T, P, F, Fut> Handler<'a, C, ArgsAndCtx<A, MA, X, MX>, E, T, P> for F
where
    C: 'a,
    T: 'a,
    E: 'a,
    P: 'a,
    A: ArgsParam<'a, P, MA>,
    X: CtxParam<C, MX>,
    F: 'a + FnOnce(A, X) -> Fut,
    Fut: 'a + std::future::Future<Output = Result<T, E>>,
{
    type Output = ParsedFuture<Fut, T, E, P>;

    fn call(self, cmd_name: &'static str, args: &'a str, ctx: C) -> Self::Output {
        match A::parse(args) {
            Ok(args) => futures::future::Either::Left(ran(self(args, X::project(ctx)))),
            Err(error) => invalid_arg(cmd_name, error),
        }
    }
}

pub struct Raw;
pub struct Parsed;

/// The `args` parameter of a [`Handler`]: `&str` or any [`FromArgs`] type.
pub trait ArgsParam<'a, P, Marker>: Sized {
    fn parse(args: &'a str) -> Result<Self, P>;
}

impl<'a, P> ArgsParam<'a, P, Raw> for &'a str {
    fn parse(args: &'a str) -> Result<Self, P> {
        Ok(args)
    }
}

impl<'a, P, A> ArgsParam<'a, P, Parsed> for A
where
    A: FromArgs,
    A::Err: Into<P>,
{
    fn parse(args: &'a str) -> Result<Self, P> {
        A::from_args(args).map_err(Into::into)
    }
}

pub struct Reborrowed;
pub struct Projected;

/// The `ctx` parameter of a [`Handler`]: the context reference or any [`FromCtx`] type.
pub trait CtxParam<C, Marker>: Sized {
    fn project(ctx: C) -> Self;
}

impl<C> CtxParam<C, Full> for C {
    fn project(ctx: C) -> Self {
        ctx
    }
}

impl<'a, Ctx> CtxParam<&'a mut Ctx, Reborrowed> for &'a Ctx {
    fn project(ctx: &'a mut Ctx) -> Self {
        ctx
    }
}

impl<C, Sub> CtxParam<C, Projected> for Sub
where
    C: std::ops::Deref,
    C::Target: Sized,
    Sub: FromCtx<C::Target>,
{
    fn project(ctx: C) -> Self {
        Sub::from_ctx(&*ctx)
    }
}

pub struct Full;
pub struct Narrowed<Sub>(std::marker::PhantomData<Sub>);

#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a valid command predicate for this `commands!` configuration",
    note = "expected `fn(&Filter) -> bool` or `fn(Sub) -> bool` where `Sub: FromCtx<Filter>`"
)]
pub trait Predicate<Ctx, Marker> {
    fn eval(&self, ctx: &Ctx) -> bool;
}

// fn pred(ctx: &Ctx) -> bool
impl<Ctx, F: Fn(&Ctx) -> bool> Predicate<Ctx, Full> for F {
    fn eval(&self, ctx: &Ctx) -> bool {
        self(ctx)
    }
}

// fn pred(sub: Sub) -> bool  where Sub: FromCtx<Ctx>
// Useful when access and gate predicates depend on disjoint slices of PredCtx.
impl<Ctx, Sub: FromCtx<Ctx>, F: Fn(Sub) -> bool> Predicate<Ctx, Narrowed<Sub>> for F {
    fn eval(&self, ctx: &Ctx) -> bool {
        self(Sub::from_ctx(ctx))
    }
}

#[macro_export]
macro_rules! commands {
    ($($input:tt)*) => {
        $crate::__commands_config! {
            @ctx () @filter (none ()) @error () @pe (::std::string::String) @ret (()) $($input)*
        }
    };
}

#[macro_export]
#[doc(hidden)]
macro_rules! __commands_config {
    (@ctx $_ctx:tt @filter $filter:tt @error $error:tt @pe $pe:tt @ret $ret:tt ctx: &mut $t:ty, $($rest:tt)*) => {
        $crate::__commands_config! { @ctx (['call, 'ctx] $t, &'call mut $t) @filter $filter @error $error @pe $pe @ret $ret $($rest)* }
    };
    (@ctx $_ctx:tt @filter $filter:tt @error $error:tt @pe $pe:tt @ret $ret:tt ctx: &$lt:lifetime $t:ty, $($rest:tt)*) => {
        $crate::__commands_config! { @ctx (['ctx] &$lt $t, &'ctx &$lt $t) @filter $filter @error $error @pe $pe @ret $ret $($rest)* }
    };
    (@ctx $_ctx:tt @filter $filter:tt @error $error:tt @pe $pe:tt @ret $ret:tt ctx: &$t:ty, $($rest:tt)*) => {
        $crate::__commands_config! { @ctx (['ctx] $t, &'ctx $t) @filter $filter @error $error @pe $pe @ret $ret $($rest)* }
    };
    (@ctx $_ctx:tt @filter $filter:tt @error $error:tt @pe $pe:tt @ret $ret:tt ctx: $t:ty, $($rest:tt)*) => {
        $crate::__commands_config! { @ctx (['ctx] $t, &'ctx $t) @filter $filter @error $error @pe $pe @ret $ret $($rest)* }
    };
    (@ctx $ctx:tt @filter $_filter:tt @error $error:tt @pe $pe:tt @ret $ret:tt filter: $t:ty, $($rest:tt)*) => {
        $crate::__commands_config! { @ctx $ctx @filter (with $t) @error $error @pe $pe @ret $ret $($rest)* }
    };
    (@ctx $ctx:tt @filter $filter:tt @error $_error:tt @pe $pe:tt @ret $ret:tt error: $t:ty, $($rest:tt)*) => {
        $crate::__commands_config! { @ctx $ctx @filter $filter @error ($t) @pe $pe @ret $ret $($rest)* }
    };
    (@ctx $ctx:tt @filter $filter:tt @error $error:tt @pe $_pe:tt @ret $ret:tt parse_error: $t:ty, $($rest:tt)*) => {
        $crate::__commands_config! { @ctx $ctx @filter $filter @error $error @pe ($t) @ret $ret $($rest)* }
    };
    (@ctx $ctx:tt @filter $filter:tt @error $error:tt @pe $pe:tt @ret $_ret:tt return: $t:ty, $($rest:tt)*) => {
        $crate::__commands_config! { @ctx $ctx @filter $filter @error $error @pe $pe @ret ($t) $($rest)* }
    };
    (@ctx () @filter $filter:tt @error $error:tt @pe $pe:tt @ret $ret:tt $($rest:tt)*) => {
        ::std::compile_error!("commands!: the `ctx: Type,` key is required");
    };
    (@ctx $ctx:tt @filter $filter:tt @error () @pe $pe:tt @ret $ret:tt $($rest:tt)*) => {
        ::std::compile_error!("commands!: the `error: Type,` key is required");
    };
    (@ctx $ctx:tt @filter $filter:tt @error $error:tt @pe $pe:tt @ret $ret:tt $($rest:tt)*) => {
        $crate::__commands_body! { @ctx $ctx @filter $filter @error $error @pe $pe @ret $ret $($rest)* }
    };
}

#[macro_export]
#[doc(hidden)]
macro_rules! __commands_filter_api {
    (none $filter:ty) => {
        #[allow(dead_code)]
        pub fn menu()
        -> ::std::option::Option<::std::vec::Vec<$crate::command_dispatch::ChatBotCommand>> {
            Self::__menu_impl(&())
        }

        #[allow(dead_code)]
        pub fn usage(name: &str) -> ::std::option::Option<&'static str> {
            Self::__usage_impl(name, &())
        }
    };
    (with $filter:ty) => {
        #[allow(dead_code)]
        pub fn menu<'ctx>(
            filter: &'ctx $filter,
        ) -> ::std::option::Option<::std::vec::Vec<$crate::command_dispatch::ChatBotCommand>>
        where
            $filter: 'ctx,
        {
            Self::__menu_impl(filter)
        }

        #[allow(dead_code)]
        pub fn usage<'ctx>(name: &str, filter: &'ctx $filter) -> ::std::option::Option<&'static str>
        where
            $filter: 'ctx,
        {
            Self::__usage_impl(name, filter)
        }
    };
}

#[macro_export]
#[doc(hidden)]
macro_rules! __commands_body {
    (
        @ctx([$($lt:lifetime),*] $exec_ctx:ty, $ctx_ref:ty)
        @filter($filter_kind:ident $filter:ty)
        @error($error:ty)
        @pe($pe:ty)
        @ret($ret:ty)
        $(
            cmd $name:literal $([$allow:expr])?
            $(gate($gate:expr))?
            $(($menu_kw:ident $(: $group:literal)?))?
            |> $handler:path
            {
                $(desc: $desc:literal $(,)?)?
                $(usage: $usage:literal $(,)?)?
                $(arg_hint: $arg_hint:literal $(,)?)?
            }
        )*
        $(
            prefix $prefix:literal $([$pallow:expr])?
            $(gate($pgate:expr))?
            |> $phandler:path
            { $(usage: $pusage:literal $(,)?)? }
        )*
    ) => {
        pub struct Commands;

        impl Commands {
            #[allow(dropping_copy_types, clippy::drop_non_drop)]
            pub async fn dispatch<'s, $($lt),*>(
                input: &'s str,
                ctx: $ctx_ref,
            ) -> $crate::command_dispatch::CmdExec<$ret, $error, $pe>
            where
                $exec_ctx: 'ctx,
            {
                let filter =
                    <$filter as $crate::command_dispatch::FromCtx<$exec_ctx>>::from_ctx(&*ctx);

                let stripped = input.strip_prefix('/').unwrap_or(input);
                let (name, args) = stripped
                    .split_once(char::is_whitespace)
                    .map(|(c, a)| (c, a.trim()))
                    .unwrap_or((stripped, ""));

                // The filter is dropped before every handler call to not be held across `.await`,
                // otherwise the dispatch future would require `FilterCtx: Send`.
                match name {
                    $(
                        $name if true
                            $(&& $crate::command_dispatch::Predicate::eval(&$gate, &filter))?
                            $(&& $crate::command_dispatch::Predicate::eval(&$allow, &filter))?
                        => {
                            ::std::mem::drop(filter);
                            return $crate::command_dispatch::Handler::call(
                                $handler, $name, args, ctx,
                            ).await;
                        }
                    )*
                    _ => {}
                }

                #[allow(unreachable_patterns)]
                match name {
                    $(
                        $name if true
                            $(&& $crate::command_dispatch::Predicate::eval(&$gate, &filter))?
                        => {
                            return $crate::command_dispatch::CmdExec::Denied { cmd_name: $name };
                        }
                    )*
                    _ => {}
                }

                $(
                    if let ::std::option::Option::Some(rest) = name.strip_prefix($prefix) {
                        if true
                            $(&& $crate::command_dispatch::Predicate::eval(&$pgate, &filter))?
                            $(&& $crate::command_dispatch::Predicate::eval(&$pallow, &filter))?
                        {
                            ::std::mem::drop(filter);
                            return $crate::command_dispatch::Handler::call(
                                $phandler, $prefix, rest, ctx,
                            ).await;
                        }
                    }
                )*

                $(
                    if name.starts_with($prefix)
                        $(&& $crate::command_dispatch::Predicate::eval(&$pgate, &filter))?
                    {
                        return $crate::command_dispatch::CmdExec::Denied { cmd_name: $prefix };
                    }
                )*

                $crate::command_dispatch::CmdExec::Unmatched
            }

            #[allow(unused_variables)]
            fn __usage_impl<'ctx>(name: &str, filter: &'ctx $filter) -> ::std::option::Option<&'static str>
            where
                $filter: 'ctx,
            {
                match name {
                    $(
                        $name if true
                            $(&& $crate::command_dispatch::Predicate::eval(&$gate, filter))?
                            $(&& $crate::command_dispatch::Predicate::eval(&$allow, filter))?
                        => {
                            let usage: &[&'static str] = &[$($usage)?];
                            return usage.first().copied();
                        }
                    )*
                    _ => {}
                }

                $(
                    if true
                        $(&& $crate::command_dispatch::Predicate::eval(&$pgate, filter))?
                        $(&& $crate::command_dispatch::Predicate::eval(&$pallow, filter))?
                        && name.starts_with($prefix)
                    {
                        let usage: &[&'static str] = &[$($pusage)?];
                        return usage.first().copied();
                    }
                )*

                ::std::option::Option::None
            }

            #[allow(unused_mut, unused_variables)]
            fn __menu_impl<'ctx>(
                filter: &'ctx $filter,
            ) -> ::std::option::Option<::std::vec::Vec<$crate::command_dispatch::ChatBotCommand>>
            where
                $filter: 'ctx
            {
                let mut groups: ::std::vec::Vec<(
                    &'static str,
                    ::std::vec::Vec<$crate::command_dispatch::ChatBotCommand>,
                )> = ::std::vec::Vec::with_capacity(4);
                let mut uncategorized: ::std::vec::Vec<$crate::command_dispatch::ChatBotCommand> =
                    ::std::vec::Vec::with_capacity(4);

                $(
                    {
                        // Optional fragments are siblings of `$menu_kw` so they can't be expanded inside
                        // its repetition directly.
                        let desc: &[&'static str] = &[$($desc,)? $($usage,)? $name];
                        let arg_hint: &[&'static str] = &[$($arg_hint)?];

                        if true
                            $(&& $crate::command_dispatch::Predicate::eval(&$gate, filter))?
                            $(&& $crate::command_dispatch::Predicate::eval(&$allow, filter))?
                        {
                            $(
                                let _ = ::std::stringify!($menu_kw);

                                let group: &[&'static str] = &[$($group)?];

                                let command = $crate::command_dispatch::ChatBotCommand::make_command(
                                    $name.to_owned(),
                                    desc[0].to_owned(),
                                    arg_hint.first().map(|&s| s.to_owned()),
                                );

                                match group.first().copied() {
                                    ::std::option::Option::Some(group_name) => {
                                        match groups.iter_mut().find(|(g, _)| *g == group_name) {
                                            ::std::option::Option::Some((_, bucket)) => {
                                                bucket.push(command)
                                            }
                                            ::std::option::Option::None => {
                                                let mut bucket =
                                                    ::std::vec::Vec::with_capacity(8);
                                                bucket.push(command);
                                                groups.push((group_name, bucket));
                                            }
                                        }
                                    }
                                    ::std::option::Option::None => uncategorized.push(command),
                                }
                            )?
                        }
                    }
                )*

                if groups.is_empty() && uncategorized.is_empty() {
                    return ::std::option::Option::None;
                }

                let mut result: ::std::vec::Vec<$crate::command_dispatch::ChatBotCommand> =
                    ::std::vec::Vec::with_capacity(8);

                for (name, bucket) in groups {
                    result.push($crate::command_dispatch::ChatBotCommand::make_menu(
                        name.to_owned(),
                        bucket,
                    ));
                }

                result.extend(uncategorized);
                ::std::option::Option::Some(result)
            }

            $crate::__commands_filter_api! { $filter_kind $filter }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct State {
        admin: bool,
        feature: bool,
        log: String,
    }

    struct Ctx<'a> {
        state: &'a mut State,
        name: &'a str,
    }

    struct Filter {
        admin: bool,
        feature: bool,
    }

    impl<'a> FromCtx<Ctx<'a>> for Filter {
        fn from_ctx(ctx: &Ctx<'a>) -> Self {
            Self {
                admin: ctx.state.admin,
                feature: ctx.state.feature,
            }
        }
    }

    struct Name<'a>(&'a str);

    impl<'a> FromCtx<Ctx<'a>> for Name<'a> {
        fn from_ctx(ctx: &Ctx<'a>) -> Self {
            Self(ctx.name)
        }
    }

    struct Num(i64);

    impl FromArgs for Num {
        type Err = std::num::ParseIntError;

        fn from_args(args: &str) -> Result<Self, Self::Err> {
            args.parse().map(Self)
        }
    }

    type Res = Result<String, ()>;

    fn admin(filter: &Filter) -> bool {
        filter.admin
    }

    fn feature(filter: &Filter) -> bool {
        filter.feature
    }

    async fn none() -> Res {
        Ok("none".to_owned())
    }

    async fn raw(args: &str) -> Res {
        Ok(args.to_owned())
    }

    async fn parsed(Num(n): Num) -> Res {
        Ok(n.to_string())
    }

    async fn shared(ctx: &Ctx<'_>) -> Res {
        Ok(ctx.name.to_owned())
    }

    async fn raw_shared(args: &str, ctx: &Ctx<'_>) -> Res {
        Ok(format!("{args} {}", ctx.name))
    }

    async fn parsed_shared(Num(n): Num, ctx: &Ctx<'_>) -> Res {
        Ok(format!("{n} {}", ctx.name))
    }

    async fn sub(Name(name): Name<'_>) -> Res {
        Ok(name.to_owned())
    }

    async fn raw_sub(args: &str, Name(name): Name<'_>) -> Res {
        Ok(format!("{args} {name}"))
    }

    async fn parsed_sub(Num(n): Num, Name(name): Name<'_>) -> Res {
        Ok(format!("{n} {name}"))
    }

    mod concurrent {
        use super::*;

        commands! {
            ctx: &Ctx<'ctx>,
            error: (),
            return: String,
            parse_error: std::num::ParseIntError,

            cmd "none" |> none {}
            cmd "raw" (menu) |> raw { arg_hint: "<text>" }
            cmd "parsed" (menu: "Group") |> parsed { desc: "Parsed" }
            cmd "shared" |> shared {}
            cmd "raw_shared" |> raw_shared {}
            cmd "parsed_shared" |> parsed_shared {}
            cmd "sub" |> sub {}
            cmd "raw_sub" |> raw_sub {}
            cmd "parsed_sub" |> parsed_sub {}
        }
    }

    mod sequential {
        use super::*;

        commands! {
            return: String,
            parse_error: std::num::ParseIntError,
            error: (),
            filter: Filter,
            ctx: &mut Ctx<'ctx>,

            cmd "none" |> none {}
            cmd "raw" |> raw {}
            cmd "parsed" |> parsed {}
            cmd "shared" |> shared {}
            cmd "raw_shared" |> raw_shared {}
            cmd "parsed_shared" |> parsed_shared {}
            cmd "sub" |> sub {}
            cmd "raw_sub" |> raw_sub {}
            cmd "parsed_sub" |> parsed_sub {}

            cmd "excl" |> excl {}
            cmd "raw_excl" |> raw_excl {}
            cmd "parsed_excl" |> parsed_excl {}

            cmd "panel" [admin] |> admin_panel { usage: "admin" }
            cmd "panel" [feature] |> feature_panel { usage: "feature" }
            cmd "beta" gate(feature) |> none {}
            cmd "del_all" |> none {}

            prefix "del_" [admin] |> raw_excl { usage: "del" }
            prefix "del_" [feature] |> raw_sub {}
        }

        async fn excl(ctx: &mut Ctx<'_>) -> Res {
            ctx.state.log.push('x');
            Ok(ctx.state.log.clone())
        }

        async fn raw_excl(args: &str, ctx: &mut Ctx<'_>) -> Res {
            ctx.state.log.push_str(args);
            Ok(ctx.state.log.clone())
        }

        async fn parsed_excl(Num(n): Num, ctx: &mut Ctx<'_>) -> Res {
            ctx.state.log.push_str(&n.to_string());
            Ok(ctx.state.log.clone())
        }

        async fn admin_panel() -> Res {
            Ok("admin".to_owned())
        }

        async fn feature_panel() -> Res {
            Ok("feature".to_owned())
        }
    }

    mod borrowed_filter {
        use super::*;

        commands! {
            ctx: Ctx<'ctx>,
            filter: Name<'ctx>,
            error: (),
            return: &'ctx str,

            cmd "name" [|name: &Name<'_>| name.0 == "bob"] |> name {}
        }

        async fn name<'a>(ctx: &Ctx<'a>) -> Result<&'a str, ()> {
            Ok(ctx.name)
        }
    }

    mod borrowed_return {
        use super::*;

        commands! {
            ctx: &mut State,
            error: (),
            return: &'call mut String,

            cmd "log" |> log {}
        }

        async fn log(state: &mut State) -> Result<&mut String, ()> {
            Ok(&mut state.log)
        }
    }

    const COMMON: [(&str, &str); 9] = [
        ("/none ignored", "none"),
        ("/raw  a b ", "a b"),
        ("/parsed 1", "1"),
        ("/shared", "bob"),
        ("/raw_shared a", "a bob"),
        ("/parsed_shared 1", "1 bob"),
        ("/sub", "bob"),
        ("/raw_sub a", "a bob"),
        ("/parsed_sub 1", "1 bob"),
    ];

    fn assert_send<T: Send>(t: T) -> T {
        t
    }

    #[tokio::test]
    async fn concurrent_signatures() {
        let ctx = Ctx {
            state: &mut State::default(),
            name: "bob",
        };

        for (input, expected) in COMMON {
            let (a, b) = assert_send(futures::future::join(
                concurrent::Commands::dispatch(input, &ctx),
                concurrent::Commands::dispatch(input, &ctx),
            ))
            .await;
            assert_eq!(a.result(), Ok(Some(expected.to_owned())), "{input}");
            assert_eq!(b.result(), Ok(Some(expected.to_owned())), "{input}");
        }

        for cmd in ["parsed", "parsed_shared", "parsed_sub"] {
            let res = concurrent::Commands::dispatch(&format!("/{cmd} x"), &ctx).await;
            assert!(matches!(res, CmdExec::InvalidArg { cmd_name, .. } if cmd_name == cmd));
        }
    }

    #[tokio::test]
    async fn sequential_signatures() {
        let mut state = State::default();
        let mut ctx = Ctx {
            state: &mut state,
            name: "bob",
        };

        for (input, expected) in COMMON.into_iter().chain([
            ("/excl", "x"),
            ("/raw_excl y", "xy"),
            ("/parsed_excl 1", "xy1"),
        ]) {
            let res = assert_send(sequential::Commands::dispatch(input, &mut ctx)).await;
            assert_eq!(res.result(), Ok(Some(expected.to_owned())), "{input}");
        }

        ctx.state.log.clear();
        assert!(state.log.is_empty());
    }

    #[tokio::test]
    async fn borrowed_outputs() {
        let mut state = State::default();

        let log = borrowed_return::Commands::dispatch("/log", &mut state).await;
        log.result().unwrap().unwrap().push('x');
        assert_eq!(state.log, "x");

        let ctx = Ctx {
            state: &mut state,
            name: "bob",
        };
        let name = borrowed_filter::Commands::dispatch("/name", &ctx).await;
        assert_eq!(name.result(), Ok(Some("bob")));
    }

    #[tokio::test]
    async fn routing() {
        async fn run(
            admin: bool,
            feature: bool,
            input: &str,
        ) -> CmdExec<String, (), std::num::ParseIntError> {
            let mut state = State {
                admin,
                feature,
                log: String::new(),
            };
            sequential::Commands::dispatch(
                input,
                &mut Ctx {
                    state: &mut state,
                    name: "bob",
                },
            )
            .await
        }

        assert_eq!(
            run(true, true, "/panel").await.result(),
            Ok(Some("admin".to_owned()))
        );
        assert_eq!(
            run(false, true, "/panel").await.result(),
            Ok(Some("feature".to_owned()))
        );
        assert!(matches!(
            run(false, false, "/panel").await,
            CmdExec::Denied { cmd_name: "panel" }
        ));

        assert_eq!(
            run(true, true, "/del_1").await.result(),
            Ok(Some("1".to_owned()))
        );
        assert_eq!(
            run(false, true, "/del_1").await.result(),
            Ok(Some("1 bob".to_owned()))
        );
        assert!(matches!(
            run(false, false, "/del_1").await,
            CmdExec::Denied { cmd_name: "del_" }
        ));
        assert_eq!(
            run(true, true, "/del_all").await.result(),
            Ok(Some("none".to_owned()))
        );

        assert!(matches!(
            run(true, false, "/beta").await,
            CmdExec::Unmatched
        ));
        assert!(matches!(
            run(true, true, "/unknown").await,
            CmdExec::Unmatched
        ));
    }

    #[test]
    fn usage() {
        let usage =
            |name, admin, feature| sequential::Commands::usage(name, &Filter { admin, feature });

        assert_eq!(usage("panel", true, true), Some("admin"));
        assert_eq!(usage("panel", false, true), Some("feature"));
        assert_eq!(usage("panel", false, false), None);
        assert_eq!(usage("del_", true, false), Some("del"));
        assert_eq!(usage("del_all", true, false), None);
        assert_eq!(concurrent::Commands::usage("raw"), None);
    }

    #[test]
    fn menu() {
        let menu = concurrent::Commands::menu().unwrap();

        let [
            ChatBotCommand::Menu {
                label, commands, ..
            },
            ChatBotCommand::Command {
                keyword,
                label: raw_label,
                params,
                ..
            },
        ] = &menu[..]
        else {
            panic!("unexpected menu: {menu:?}");
        };

        assert_eq!(label, "Group");
        assert!(matches!(
            &commands[..],
            [ChatBotCommand::Command { keyword, label, params: None, .. }]
                if keyword == "parsed" && label == "Parsed"
        ));
        assert_eq!((keyword.as_str(), raw_label.as_str()), ("raw", "raw"));
        assert_eq!(params.as_deref(), Some("<text>"));

        assert!(
            sequential::Commands::menu(&Filter {
                admin: true,
                feature: true
            })
            .is_none()
        );
    }
}
