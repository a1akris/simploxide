# simploxide-sxcrt-sys

Low-level Rust FFI bindings for [SimpleX Chat](https://github.com/simplex-chat/simplex-chat).

**Consider the WebSocket interface first.** `simploxide` implements a WebSocket
API you can use with the SimpleX-Chat CLI application (`simplex-chat -p
<port>`) that is far easier to work with. FFI avoids the process boundary but
requires managing shared libraries, link args, and Haskell runtime. Only switch
to FFI before releasing to production if extra security and perfomance are
important for your project.

This crate links SimpleX in one of 3 ways, chosen by environment variables:

| Set | Result |
|---|---|
| `SXCRT` (recommended) | Links the shared libraries distributed by the SimpleX team |
| `SIMPLEX_STATIC_DIR` (**mandatory** when your project also links SQLite or SQLCipher) | Links a library you built with the `simplex-static` Makefile |
| neither | `build.rs` builds SimpleX from source and links it statically |

---

## SXCRT

Download the pre-built library bundle from the [simplex-chat-libs
releases](https://github.com/simplex-chat/simplex-chat-libs/releases) and
extract it into a `sxcrt/` directory at the root of your crate:

```md
your_crate/
  sxcrt/
    .gitignore   <- tracks the dir, ignores its contents
    libsimplex.so
    ... (all bundled .so files)
  src/
  Cargo.toml
```

Each developer extracts the bundle themselves; the dir is tracked in git but
its contents are not:

```gitignore
# sxcrt/.gitignore
*
!.gitignore
```

Create `.cargo/config.toml`:

```toml
[env]
SXCRT = { value = "sxcrt", relative = true }

[build]
# Linux
rustflags = ["-C", "link-arg=-Wl,-rpath,sxcrt"]
```

`-rpath,sxcrt` is required for the Linux loader to find the libraries. This
configuration works as long as you run your binary from the project root, which
is the normal case during development.

For workspaces, keep `sxcrt/` and `.cargo/config.toml` at the workspace root
and create relative symlinks inside crates that depend on `sxcrt`:

```bash
# In workspace crate directory
ln -sr ../sxcrt sxcrt
```

This way workspace binaries will find `sxcrt` whether you run them from the
workspace root or from the crate directories.

#### Distributing

For production binaries on Linux, an `$ORIGIN`-relative rpath is needed so the
loader finds the `.so` files next to the binary regardless of the workding
directory. Because `RUSTFLAGS` env variable overrides `rustflags` from
`config.toml`, a build script can swap the rpath cleanly:

```sh
#!/usr/bin/env bash
# dist-build.sh
RUSTFLAGS="-C link-arg=-Wl,-rpath,\$ORIGIN/sxcrt" cargo build --release
```

Ship the resulting binary alongside the `sxcrt/` directory containing the `.so`
bundle.

#### Windows

`SXCRT` must contain `libsimplex.dll` and its dependencies, and the DLLs must be
next to your executable or in `PATH` at run time. Only the GNU toolchain
(`x86_64-pc-windows-gnu`) can link against a DLL directly. Windows support is
untested.

---

## Automatic build

With neither `SXCRT` nor `SIMPLEX_STATIC_DIR` set, `build.rs` builds SimpleX
from source with the GHC libraries bundled in. The first build takes 20-30
minutes, and it happens again for every cargo profile and after `cargo clean`.
Use `SIMPLEX_STATIC_DIR` to build once and reuse the result.

Linux and macOS only.

#### Prerequisites

- **Git**, **Curl**, **make**, **pkg-config**, **gcc**
- **GHC 9.6.7** and **cabal 3.10** or newer via [GHCup](https://www.haskell.org/ghcup/)
- **libclang**, **libffi**, **libgmp**, **libssl**, **zlib**

```bash
ghcup install ghc 9.6.7
ghcup install cabal
ghcup set ghc 9.6.7
```

#### Linking

The bundled GHC libraries are not position independent on x86_64 Linux, while
Rust builds position independent executables by default. A build script cannot
change this for your binaries, so add to `.cargo/config.toml`:

```toml
[build]
rustflags = ["-C", "link-arg=-Wl,-no-pie"]
```

A `-no-pie` binary has weaker security (no ASLR).

#### Distributing

The binary needs no Haskell libraries, but it still loads the system `libssl`,
`libcrypto`, `libz`, `libffi` and `libgmp`.

---

## SIMPLEX_STATIC_DIR: **MUST USE** when your project also links **SQLite** or **SQLCipher**

The SimpleX-Chat shared library bundles SQLCipher statically. If two separate
copies of SQLCipher end up in the same process (one from the bundle and one from
your project) they manage the same global state independently, causing
segfaults and heisenbugs that are very hard to diagnose.

This path builds `libsimplex.a` together with `libsqlcipher.a`, which is the
SQLCipher embedded in `libsimplex.a`. By linking your project against it, both
codepaths share one SQLCipher instance at link time. Note that if any other code
in the process loads SQLCipher dynamically, the conflict can still occur.

#### Build

The prerequisites are the same as for the automatic build.

Copy the `simplex-static/` directory somewhere permanent, or symlink it from a
clone of `simploxide` to update it with `git pull`:

```sh
ln -s /path/to/simploxide/simploxide-sxcrt-sys/simplex-static /opt/simplex-static
cd /opt/simplex-static
make bundled-ghc   # GHC libraries inside libsimplex.a, requires -no-pie
# or
make shared-ghc    # GHC libraries linked at run time
```

Everything cabal downloads or compiles stays in this directory, so it can be
mounted into a container and reused between builds. `make clean` removes the
results, `make distclean` also removes the compiled packages.

Then export the env vars for your Rust project, with `bundled-ghc` or
`shared-ghc` in place of `<mode>`:

```sh
export SIMPLEX_STATIC_DIR=/opt/simplex-static/out/<mode>
export SQLCIPHER_LIB_DIR=/opt/simplex-static/out/<mode>
export SQLCIPHER_INCLUDE_DIR=/opt/simplex-static/out/<mode>
export SQLCIPHER_STATIC=1
```

`SIMPLEX_STATIC_DIR` is read by this crate's build script. `SQLCIPHER_LIB_DIR`,
`SQLCIPHER_INCLUDE_DIR`, and `SQLCIPHER_STATIC` are read by rusqlite (with
`features = ["sqlcipher", "buildtime_bindgen"]`) so it links the same
`libsqlcipher.a`.

#### bundled-ghc

Link your binaries with `-no-pie`, as described for the automatic build.

#### shared-ghc

`build.rs` links the GHC shared libraries from the local GHC installation, which
is enough for development (`GHC_LIBS` overrides their directory). For
distribution, collect them next to your binary and set an `-rpath` to them:

```bash
/opt/simplex-static/collect-ghc-libs.sh /path/to/your/project/sxcrt
RUSTFLAGS="-C link-arg=-Wl,-rpath,\$ORIGIN/sxcrt" cargo build --release
```

Ship the resulting binary alongside the `sxcrt/` directory.

---

### LICENSE

**Licensed under [AGPL-3.0](../LICENSE-AGPL3)**
