//! Generalized command dispatch for SimpleX bots.

#[doc(hidden)]
pub use crate::types::ChatBotCommand;

pub enum CmdExec<T = (), E = Box<dyn std::error::Error + Send + Sync>, P = E> {
    Ran(Result<T, E>),
    Unmatched,
    AccessDenied,
    InvalidArg { cmd_name: &'static str, error: P },
}

impl<T, E, P> CmdExec<T, E, P> {
    pub fn result(self) -> Result<Option<T>, E> {
        match self {
            Self::Ran(Ok(t)) => Ok(Some(t)),
            Self::Ran(Err(e)) => Err(e),
            Self::Unmatched | Self::AccessDenied | Self::InvalidArg { .. } => Ok(None),
        }
    }

    pub fn was_handled(&self) -> bool {
        !matches!(self, Self::Unmatched)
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

pub struct WithArgs;
pub struct DropArgs;
pub struct Narrowed<Sub>(std::marker::PhantomData<Sub>);

pub trait Handler<'a, Ctx: 'a, Marker, E, T = ()>: 'a + Sized {
    type Output: 'a + Send + std::future::Future<Output = Result<T, E>>;

    fn call(self, args: &'a str, ctx: &'a Ctx) -> Self::Output;
}

// async fn exec_foo(args: &str, ctx: &Ctx) -> Result<T, E>
impl<'a, Ctx, E, T, F, Fut> Handler<'a, Ctx, WithArgs, E, T> for F
where
    Ctx: 'a,
    F: 'a + FnOnce(&'a str, &'a Ctx) -> Fut,
    Fut: 'a + Send + std::future::Future<Output = Result<T, E>> + Send,
{
    type Output = Fut;

    fn call(self, args: &'a str, ctx: &'a Ctx) -> Fut {
        self(args, ctx)
    }
}

// async fn exec_foo(ctx: &Ctx) -> Result<T, E>
impl<'a, Ctx, E, T, F, Fut> Handler<'a, Ctx, DropArgs, E, T> for F
where
    Ctx: 'a,
    F: 'a + FnOnce(&'a Ctx) -> Fut,
    Fut: 'a + std::future::Future<Output = Result<T, E>> + Send,
{
    type Output = Fut;
    fn call(self, _args: &'a str, ctx: &'a Ctx) -> Fut {
        self(ctx)
    }
}

// async fn exec_foo(sub: SubCtx) -> Result<T, E>  where SubCtx: FromCtx<Ctx>
impl<'a, Ctx, Sub, E, T, F, Fut> Handler<'a, Ctx, Narrowed<Sub>, E, T> for F
where
    Ctx: 'a,
    Sub: 'a + FromCtx<Ctx>,
    F: 'a + FnOnce(Sub) -> Fut,
    Fut: 'a + std::future::Future<Output = Result<T, E>> + Send,
{
    type Output = Fut;
    fn call(self, _args: &'a str, ctx: &'a Ctx) -> Fut {
        self(Sub::from_ctx(ctx))
    }
}

pub struct Full;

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
    (ctx: $exec_ctx:ty, filter: $filter:ty, error: $error:ty, return: $ret:ty, $($rest:tt)*) => {
        $crate::__commands_body! { @ret($ret) ctx: $exec_ctx, filter: $filter, error: $error, $($rest)* }
    };
    (ctx: $exec_ctx:ty, filter: $filter:ty, error: $error:ty, $($rest:tt)*) => {
        $crate::__commands_body! { @ret(()) ctx: $exec_ctx, filter: $filter, error: $error, $($rest)* }
    };
    (ctx: $exec_ctx:ty, error: $error:ty, return: $ret:ty, $($rest:tt)*) => {
        $crate::__commands_body! { @ret($ret) ctx: $exec_ctx, filter: (), error: $error, $($rest)* }
    };
    (ctx: $exec_ctx:ty, error: $error:ty, $($rest:tt)*) => {
        $crate::__commands_body! { @ret(()) ctx: $exec_ctx, filter: (), error: $error, $($rest)* }
    };
}

#[macro_export]
#[doc(hidden)]
macro_rules! __commands_body {
    (
        @ret($ret:ty)
        ctx: $exec_ctx:ty,
        filter: $filter:ty,
        error: $error:ty,
        $(
            cmd $name:literal $([$access:expr])?
            $(gate($gate:expr))?
            $(($menu_kw:ident $(: $group:literal)?))?
            |> $handler:path
            { $(desc: $desc:literal,)? $(usage: $usage:literal $(, arg_hint: $arg_hint:literal)? )? $(,)? }
        )*
        $(
            prefix $prefix:literal [$paccess:expr]
            $(gate($pgate:expr))?
            |> $phandler:path
            { usage: $pusage:literal $(,)? }
        )*
    ) => {
        pub struct Commands;

        impl Commands {
            pub async fn dispatch<'__sxcmd>(
                input: &'__sxcmd str,
                ctx: &'__sxcmd $exec_ctx,
            ) -> $crate::command_dispatch::CmdExec<$ret, $error> {
                let filter =
                    <$filter as $crate::command_dispatch::FromCtx<$exec_ctx>>::from_ctx(ctx);

                let stripped = input.strip_prefix('/').unwrap_or(input);
                let (name, args) = stripped
                    .split_once(char::is_whitespace)
                    .map(|(c, a)| (c, a.trim()))
                    .unwrap_or((stripped, ""));

                match name {
                    $(
                        $name if true
                            $(&& $crate::command_dispatch::Predicate::eval(&$gate, &filter))?
                            $(&& $crate::command_dispatch::Predicate::eval(&$access, &filter))?
                        => {
                            return $crate::command_dispatch::CmdExec::Ran(
                                $crate::command_dispatch::Handler::call($handler, args, ctx).await
                            );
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
                            return $crate::command_dispatch::CmdExec::AccessDenied;
                        }
                    )*
                    _ => {}
                }

                $(
                    if true
                        $(&& $crate::command_dispatch::Predicate::eval(&$pgate, &filter))?
                        && $crate::command_dispatch::Predicate::eval(&$paccess, &filter)
                    {
                        if let ::std::option::Option::Some(rest) = name.strip_prefix($prefix) {
                            return $crate::command_dispatch::CmdExec::Ran(
                                $crate::command_dispatch::Handler::call($phandler, rest, ctx).await
                            );
                        }
                    }
                )*

                $(
                    if (true $(&& $crate::command_dispatch::Predicate::eval(&$pgate, &filter))?)
                        && name.strip_prefix($prefix).is_some()
                    {
                        return $crate::command_dispatch::CmdExec::AccessDenied;
                    }
                )*

                $crate::command_dispatch::CmdExec::Unmatched
            }

            pub fn usage(name: &str, filter: &$filter) -> ::std::option::Option<&'static str> {
                match name {
                    $(
                        $name if true
                            $(&& $crate::command_dispatch::Predicate::eval(&$gate, filter))?
                            $(&& $crate::command_dispatch::Predicate::eval(&$access, filter))?
                        => {
                            $( return ::std::option::Option::Some($usage); )?
                        }
                    )*
                    _ => {}
                }

                $(
                    if true
                        $(&& $crate::command_dispatch::Predicate::eval(&$pgate, filter))?
                        && $crate::command_dispatch::Predicate::eval(&$paccess, filter)
                    {
                        if name.strip_prefix($prefix).is_some() {
                            return ::std::option::Option::Some($pusage);
                        }
                    }
                )*

                ::std::option::Option::None
            }

            pub fn menu(
                filter: &$filter,
            ) -> ::std::option::Option<::std::vec::Vec<$crate::command_dispatch::ChatBotCommand>> {
                let mut groups: ::std::vec::Vec<(
                    &'static str,
                    ::std::vec::Vec<$crate::command_dispatch::ChatBotCommand>,
                )> = ::std::vec::Vec::with_capacity(4);
                let mut uncategorized: ::std::vec::Vec<$crate::command_dispatch::ChatBotCommand> =
                    ::std::vec::Vec::with_capacity(4);

                $(
                    {
                        // $usage and $menu_kw sit at different repetition depths (usage? vs
                        // menu_kw? are siblings, not nested). Local variables bridge them so
                        // neither drives the other's $()?  repetition.
                        let mut has_usage = false;
                        let mut usage_str: &'static str = "";
                        let mut desc_override: ::std::option::Option<&'static str> =
                            ::std::option::Option::None;
                        let mut arg_hint: ::std::option::Option<&'static str> =
                            ::std::option::Option::None;

                        $( desc_override = ::std::option::Option::Some($desc); )?
                        $( // usage?
                            has_usage = true;
                            usage_str = $usage;
                            $( arg_hint = ::std::option::Option::Some($arg_hint); )?
                        )?

                        if has_usage
                            && (true
                                $(&& $crate::command_dispatch::Predicate::eval(&$gate, filter))?
                                $(&& $crate::command_dispatch::Predicate::eval(&$access, filter))?)
                        {
                            $(
                                let _ = ::std::stringify!($menu_kw);

                                let desc: &'static str =
                                    desc_override.unwrap_or(usage_str);

                                #[allow(unused_assignments)]
                                let group: ::std::option::Option<&'static str> = {
                                    let mut g: ::std::option::Option<&'static str> =
                                        ::std::option::Option::None;
                                    $(g = ::std::option::Option::Some($group);)?
                                    g
                                };

                                let command = $crate::command_dispatch::ChatBotCommand::make_command(
                                    $name.to_owned(),
                                    desc.to_owned(),
                                    arg_hint.map(|s| s.to_owned()),
                                );

                                match group {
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
        }
    };
}
