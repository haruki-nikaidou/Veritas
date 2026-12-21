//! The sandbox a tool runs in: `bwrap` with every namespace unshared (no
//! network), the system's read-only programs and libraries, the task's
//! inputs read-only under `/work/in` and its outputs under `/work/out`.
//!
//! It is the second line of defence, not the first: what a tool is told
//! comes from [`argv`](super::argv), built from a typed job.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// What the tool may read besides its inputs, where the system has it.
const SYSTEM: &[&str] = &[
    "/usr",
    "/bin",
    "/sbin",
    "/lib",
    "/lib64",
    "/etc/fonts",
    "/etc/ssl",
    "/nix/store",
    "/run/current-system/sw",
];

/// `bwrap`'s arguments to run `tool` with `tool_args` over the task
/// directory `dir` (holding `in/` and `out/`), with `ro_binds` readable as
/// well.
pub fn arguments(
    tool: &Path,
    tool_args: &[String],
    dir: &Path,
    ro_binds: &[PathBuf],
) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "--unshare-all",
        "--die-with-parent",
        "--new-session",
        "--clearenv",
        "--setenv",
        "HOME",
        "/work",
        "--setenv",
        "PATH",
        "/usr/bin:/bin",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    let mut bind = |flag: &str, from: &Path, to: &Path| {
        args.push(flag.into());
        args.push(from.into());
        args.push(to.into());
    };
    for path in SYSTEM.iter().map(Path::new) {
        bind("--ro-bind-try", path, path);
    }
    for path in ro_binds {
        bind("--ro-bind-try", path, path);
    }
    bind("--ro-bind", tool, tool);
    args.extend(
        ["--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp"]
            .into_iter()
            .map(OsString::from),
    );
    args.push("--ro-bind".into());
    args.push(dir.join("in").into());
    args.push("/work/in".into());
    args.push("--bind".into());
    args.push(dir.join("out").into());
    args.push("/work/out".into());
    args.push("--chdir".into());
    args.push("/work".into());
    args.push("--".into());
    args.push(tool.into());
    args.extend(tool_args.iter().map(OsString::from));
    args
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn run() -> Vec<String> {
        arguments(
            Path::new("/nix/store/x-ffmpeg/bin/ffmpeg"),
            &["--bind".into(), "/".into(), "/x".into()],
            Path::new("/tmp/runner/t1"),
            &[PathBuf::from("/opt/fonts")],
        )
        .into_iter()
        .map(|arg| arg.into_string().unwrap())
        .collect()
    }

    /// The index of the triple `flag from to` in `args`.
    fn triple(args: &[String], flag: &str, from: &str, to: &str) -> Option<usize> {
        args.windows(3)
            .position(|window| window == [flag, from, to])
    }

    #[test]
    fn the_tool_shares_nothing_and_has_no_network() {
        let args = run();
        let separator = args.iter().position(|arg| arg == "--").unwrap();
        let unshare = args.iter().position(|arg| arg == "--unshare-all").unwrap();
        assert!(unshare < separator);
        assert!(!args[..separator].iter().any(|arg| arg == "--share-net"));
    }

    #[test]
    fn inputs_are_read_only_and_outputs_writable() {
        let args = run();
        assert!(triple(&args, "--ro-bind", "/tmp/runner/t1/in", "/work/in").is_some());
        assert!(triple(&args, "--bind", "/tmp/runner/t1/out", "/work/out").is_some());
        assert!(triple(&args, "--ro-bind-try", "/opt/fonts", "/opt/fonts").is_some());
    }

    #[test]
    fn the_tool_arguments_follow_the_separator_unchanged() {
        let args = run();
        let separator = args.iter().position(|arg| arg == "--").unwrap();
        assert_eq!(
            &args[separator + 1..],
            ["/nix/store/x-ffmpeg/bin/ffmpeg", "--bind", "/", "/x"]
        );
        // The tool's `--bind` is not one of bwrap's.
        assert!(triple(&args[..separator], "--bind", "/", "/x").is_none());
    }
}
