use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

type BuildResult<T = ()> = ::std::result::Result<T, Box<dyn std::error::Error>>;

// What `make bundled-ghc` needs from the simplex-static directory
const AUTOBUILD_FILES: &[&str] = &[
    "Makefile",
    "bundle.sh",
    "closure.awk",
    "cabal.project",
    "common.project",
    "bundled-ghc.project",
];

fn main() -> BuildResult {
    // docs.rs cannot install the SimpleX runtime libraries; skip linking there.
    if env::var("DOCS_RS").is_ok() {
        return Ok(());
    }

    println!("cargo:rerun-if-changed=build.rs");
    for name in ["SXCRT", "SIMPLEX_STATIC_DIR", "GHC", "GHC_LIBS"] {
        println!("cargo:rerun-if-env-changed={name}");
    }

    match (env_var("SXCRT"), env_var("SIMPLEX_STATIC_DIR")) {
        (Some(_), Some(_)) => {
            Err("SXCRT and SIMPLEX_STATIC_DIR cannot be set at the same time".into())
        }
        // Pre-built shared library bundle from SimpleX-Chat team (or custom dir)
        (Some(dir), None) => link_with_sxcrt(&dir),
        // Static library built by the user with the simplex-static Makefile
        (None, Some(dir)) => link_with_static_dir(&dir),
        (None, None) => link_with_autobuild(),
    }
}

fn env_var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}

fn target_os() -> String {
    env::var("CARGO_CFG_TARGET_OS").unwrap_or_default()
}

// Returns the platform dylib extension without a dot: "so", "dylib", or "dll".
fn dylib_ext() -> &'static str {
    match target_os().as_str() {
        "macos" => "dylib",
        "windows" => "dll",
        _ => "so",
    }
}

// --start-group / --end-group may not be recognized on Apple and by the MSVC linker
fn uses_link_groups() -> bool {
    target_os() != "macos" && env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|v| v != "msvc")
}

fn start_link_group() {
    if uses_link_groups() {
        println!("cargo:rustc-link-arg=-Wl,--start-group");
    }
}

fn end_link_group() {
    if uses_link_groups() {
        println!("cargo:rustc-link-arg=-Wl,--end-group");
    }
}

// Only affects this crate's own tests. Windows has no rpath
fn add_rpath(dir: &Path) {
    if target_os() != "windows" {
        println!("cargo:rustc-link-arg=-Wl,-rpath,{}", dir.display());
    }
}

// SXCRT must point to a directory with libsimplex and all Haskell shared library
// dependencies. Use SimpleX-Chat team distributions or custom prebuilt ones.
fn link_with_sxcrt(runtime_dir: &str) -> BuildResult {
    let runtime_path =
        fs::canonicalize(runtime_dir).map_err(|_| format!("SXCRT not found: {runtime_dir}"))?;

    // The set of libraries may change between SimpleX releases
    println!("cargo:rerun-if-changed={}", runtime_path.display());

    let ext = dylib_ext();
    let libsimplex_name = format!("libsimplex.{ext}");

    if !runtime_path.join(&libsimplex_name).exists() {
        return Err(format!(
            "Cannot find {libsimplex_name} at {}",
            runtime_path.display()
        )
        .into());
    }

    println!("cargo:rustc-link-search=native={}", runtime_path.display());
    add_rpath(&runtime_path);

    // Link all shared libraries found in the runtime dir explicitly because -rpath-link doesn't
    // work for some reason. --start-group resolves circular symbol refs between GHC's libraries
    // on GNU ld; omitted on Apple platforms where ld64 handles this automatically.
    start_link_group();
    for entry in fs::read_dir(&runtime_path)? {
        let path = entry?.path();

        if path.extension().is_some_and(|file_ext| file_ext == ext)
            // Extract the link name: libfoo.{ext} -> foo
            && let Some(name) = path.file_stem().and_then(|stem| stem.to_str())
            && let Some(name) = name.strip_prefix("lib")
        {
            println!("cargo:rustc-link-lib=dylib={name}");
        }
    }
    end_link_group();

    Ok(())
}

fn link_with_static_dir(dir: &str) -> BuildResult {
    let dir = fs::canonicalize(dir).map_err(|_| format!("SIMPLEX_STATIC_DIR not found: {dir}"))?;

    // Cargo copies static libraries into the crate, so a rebuilt one must trigger a recompile
    println!(
        "cargo:rerun-if-changed={}",
        dir.join("libsimplex.a").display()
    );
    println!("cargo:rerun-if-changed={}", dir.join("linkage").display());

    link_static(&dir)
}

// Runs `make bundled-ghc` on a copy of the simplex-static directory in OUT_DIR
fn link_with_autobuild() -> BuildResult {
    if target_os() == "windows" {
        return Err("simplex-chat cannot be built automatically on Windows, set SXCRT".into());
    }
    require_no_pie()?;

    let source = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?).join("simplex-static");
    let build = PathBuf::from(env::var("OUT_DIR")?).join("simplex-static");
    fs::create_dir_all(&build)?;

    for file in AUTOBUILD_FILES {
        println!("cargo:rerun-if-changed={}", source.join(file).display());
        fs::copy(source.join(file), build.join(file))?;
    }

    let status = Command::new("make")
        .current_dir(&build)
        .arg("bundled-ghc")
        .env_remove("MAKEFLAGS")
        .status()
        .map_err(|e| format!("cannot run make: {e}"))?;

    if !status.success() {
        return Err(format!("`make bundled-ghc` failed in {}", build.display()).into());
    }

    // Not watched: files written by a build script would rerun it on every build
    link_static(&build.join("out").join("bundled-ghc"))
}

// The GHC libraries bundled into libsimplex.a are not position independent on x86_64 Linux.
// Without this check the linker reports it only after the whole build.
fn require_no_pie() -> BuildResult {
    let affected = target_os() == "linux" && env::var("CARGO_CFG_TARGET_ARCH")? == "x86_64";
    let flags = env::var("CARGO_ENCODED_RUSTFLAGS").unwrap_or_default();

    if !affected || flags.contains("-no-pie") || flags.contains("relocation-model=static") {
        return Ok(());
    }

    // Printed separately because the returned error is shown on a single escaped line
    eprintln!(
        "The automatic SimpleX build requires a non position independent executable. Add\n\n\
         [build]\n\
         rustflags = [\"-C\", \"link-arg=-Wl,-no-pie\"]\n\n\
         to .cargo/config.toml, or set SXCRT or SIMPLEX_STATIC_DIR to link another way.\n"
    );
    Err("-Wl,-no-pie is not set".into())
}

// Links the libsimplex.a found in a simplex-static/out/<mode> directory. Its `linkage` file holds
// the mode, followed by the GHC libraries to link dynamically.
fn link_static(dir: &Path) -> BuildResult {
    let linkage = fs::read_to_string(dir.join("linkage")).map_err(|_| {
        format!(
            "no finished build at {}. Run `make bundled-ghc` or `make shared-ghc` in \
             simplex-static and point SIMPLEX_STATIC_DIR at the matching directory in out/",
            dir.display()
        )
    })?;

    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-lib=static=simplex");
    link_sys_deps();

    let mut lines = linkage.lines();
    match lines.next() {
        Some("bundled-ghc") => Ok(()),
        Some("shared-ghc") => link_ghc_libs(lines),
        _ => Err(format!("unknown build mode in {}", dir.join("linkage").display()).into()),
    }
}

fn link_ghc_libs<'a>(libs: impl Iterator<Item = &'a str>) -> BuildResult {
    let ghc_libs = ghc_libs_dir()?;
    println!("cargo:rustc-link-search=native={}", ghc_libs.display());
    add_rpath(&ghc_libs);

    start_link_group();
    for lib in libs {
        println!("cargo:rustc-link-lib=dylib={lib}");
    }
    end_link_group();

    Ok(())
}

fn link_sys_deps() {
    for lib in &["crypto", "ssl", "z", "ffi", "gmp", "pthread", "m"] {
        println!("cargo:rustc-link-lib={lib}");
    }
}

// Returns the directory containing GHC boot shared libraries.
// Uses GHC_LIBS env var if set, otherwise runs `ghc --print-libdir` and
// finds the platform-specific subdir (e.g. x86_64-linux-ghc-9.6.7/, aarch64-apple-darwin-ghc-9.6.7/).
fn ghc_libs_dir() -> BuildResult<PathBuf> {
    if let Some(dir) = env_var("GHC_LIBS") {
        let path = PathBuf::from(&dir);
        if !path.exists() {
            return Err(format!("GHC_LIBS dir not found: {dir}").into());
        }
        return Ok(path);
    }

    let output = Command::new(env_var("GHC").unwrap_or_else(|| "ghc".to_owned()))
        .arg("--print-libdir")
        .output()
        .map_err(|_| "ghc not found in PATH — required for static linking")?;

    if !output.status.success() {
        return Err("ghc --print-libdir failed".into());
    }

    let libdir = str::from_utf8(&output.stdout)?.trim();

    // Find the platform subdir: <arch>-<os>-ghc-<version>/
    fs::read_dir(libdir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.contains("-ghc-"))
        })
        .ok_or_else(|| {
            "GHC platform dir (<arch>-<os>-ghc-<version>) not found under ghc --print-libdir".into()
        })
}
