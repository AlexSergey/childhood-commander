//! The user's programs: each started by its absolute path with `std::process`, never through a shell.

use std::fs;
use std::io::{self, ErrorKind, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;

use commander_core::{Invocation, InvocationArg, OUTPUT_LIMIT, Output, ProgramEnd, ProgramError, Programs};

/// Runs a program with `std::process`: no shell, the argument vector as given.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemPrograms;

impl Programs for SystemPrograms {
    /// A program that is not absolute or not there → `NotFound`; not a regular file, or without an execute bit
    /// (`mode & 0o111 == 0`) → `NotExecutable` (both from the metadata, before the start; another metadata error →
    /// `Io`). Then `Command::new(&invocation.program)`, each argument as its `OsStr` (a literal, a path or the app's
    /// file alike), `current_dir(&invocation.folder)`, the three variables added to the app's environment, stdin
    /// null. `Output::Hidden`: stdout and stderr null. `Output::Shown`: both piped and read on two scoped threads up to
    /// `OUTPUT_LIMIT` bytes each, the rest read and dropped; `output` is stdout then stderr, lossy UTF-8. It waits for
    /// the exit, with no time limit; `code` is the exit code, `None` for a signal. A spawn or wait error →
    /// `Io { kind }`.
    fn run(&self, invocation: &Invocation) -> Result<ProgramEnd, ProgramError> {
        runnable(&invocation.program)?;
        let mut command = Command::new(&invocation.program);
        command
            .args(invocation.args.iter().map(argument))
            .current_dir(&invocation.folder)
            .envs(invocation.env.iter().map(|(name, value)| (*name, value)))
            .stdin(Stdio::null());
        match invocation.output {
            Output::Hidden => {
                let status = command.stdout(Stdio::null()).stderr(Stdio::null()).status().map_err(io)?;
                Ok(ProgramEnd { code: status.code(), output: None, dry_run: false })
            }
            Output::Shown => {
                let mut child = command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(io)?;
                let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
                let (out, err) = thread::scope(|scope| {
                    let out = scope.spawn(|| kept(stdout));
                    let err = scope.spawn(|| kept(stderr));
                    (out.join().unwrap_or_default(), err.join().unwrap_or_default())
                });
                let status = child.wait().map_err(io)?;
                let output = format!("{}{}", String::from_utf8_lossy(&out), String::from_utf8_lossy(&err));
                Ok(ProgramEnd { code: status.code(), output: Some(output), dry_run: false })
            }
        }
    }
}

/// The program is absolute, there, a regular file and has an execute bit; checked from its metadata.
fn runnable(program: &Path) -> Result<(), ProgramError> {
    if !program.is_absolute() {
        return Err(ProgramError::NotFound);
    }
    let metadata = fs::metadata(program).map_err(|error| match error.kind() {
        ErrorKind::NotFound => ProgramError::NotFound,
        kind => ProgramError::Io { kind },
    })?;
    if metadata.is_file() && metadata.permissions().mode() & 0o111 != 0 {
        Ok(())
    } else {
        Err(ProgramError::NotExecutable)
    }
}

/// An argument as the program receives it: its exact bytes, whatever it is.
fn argument(arg: &InvocationArg) -> &std::ffi::OsStr {
    match arg {
        InvocationArg::Literal(text) => text,
        InvocationArg::Path(path) | InvocationArg::AppFile(path) => path.as_os_str(),
    }
}

/// The first `OUTPUT_LIMIT` bytes of a stream; the rest is read and dropped so the program never blocks on a full pipe.
/// A read that fails keeps what was read before it.
fn kept(stream: Option<impl Read>) -> Vec<u8> {
    let mut bytes = Vec::new();
    let Some(stream) = stream else { return bytes };
    let mut limited = stream.take(OUTPUT_LIMIT as u64);
    if limited.read_to_end(&mut bytes).is_ok() {
        let _ = io::copy(&mut limited.into_inner(), &mut io::sink());
    }
    bytes
}

#[expect(clippy::needless_pass_by_value, reason = "used as a map_err function, which hands the error over")]
fn io(error: io::Error) -> ProgramError {
    ProgramError::Io { kind: error.kind() }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::PathBuf;

    use commander_core::{ENV_ACTIVE_FOLDER, ENV_CURSOR, ENV_OTHER_FOLDER};
    use commander_testing::{FixtureTree, Node};

    use super::*;

    /// A fixture tree with `work/` and its canonical root.
    fn tree() -> (FixtureTree, PathBuf) {
        let tree = FixtureTree::build(&[Node::Folder("work")]).unwrap();
        let root = fs::canonicalize(tree.root()).unwrap();
        (tree, root)
    }

    /// Writes `#!/bin/sh` and `body` as `<root>/<name>` with `mode`.
    fn script(root: &Path, name: &str, body: &str, mode: u32) -> PathBuf {
        let path = root.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        path
    }

    fn invocation(program: PathBuf, args: Vec<InvocationArg>, folder: PathBuf, output: Output) -> Invocation {
        Invocation { program, args, folder, env: Vec::new(), output }
    }

    fn run_hidden(program: PathBuf, folder: PathBuf) -> Result<ProgramEnd, ProgramError> {
        SystemPrograms.run(&invocation(program, Vec::new(), folder, Output::Hidden))
    }

    mod negative {
        use super::*;

        #[test]
        fn a_relative_program_is_not_found() {
            let (_tree, root) = tree();

            assert_eq!(run_hidden(PathBuf::from("sh"), root.join("work")), Err(ProgramError::NotFound));
        }

        #[test]
        fn a_missing_program_is_not_found() {
            let (_tree, root) = tree();

            assert_eq!(run_hidden(root.join("missing.sh"), root.join("work")), Err(ProgramError::NotFound));
        }

        #[test]
        fn a_file_without_the_execute_bit_cannot_be_run() {
            let (_tree, root) = tree();
            let program = script(&root, "plain.sh", "exit 0", 0o644);

            assert_eq!(run_hidden(program, root.join("work")), Err(ProgramError::NotExecutable));
        }

        #[test]
        fn a_folder_cannot_be_run() {
            let (_tree, root) = tree();

            assert_eq!(run_hidden(root.join("work"), root.join("work")), Err(ProgramError::NotExecutable));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn each_argument_arrives_whole() {
            let (_tree, root) = tree();
            let out = root.join("args.txt");
            let body = format!("for arg in \"$@\"; do printf '%s\\n--\\n' \"$arg\" >> '{}'; done", out.display());
            let program = script(&root, "write-args.sh", &body, 0o755);
            let args = ["a b", "\"q\"", "x\ny"].map(|text| InvocationArg::Literal(OsString::from(text))).to_vec();

            let end = SystemPrograms.run(&invocation(program, args, root.join("work"), Output::Hidden)).unwrap();

            assert_eq!(end, ProgramEnd { code: Some(0), output: None, dry_run: false });
            assert_eq!(fs::read_to_string(out).unwrap(), "a b\n--\n\"q\"\n--\nx\ny\n--\n");
        }

        #[test]
        fn the_program_runs_in_the_folder_with_the_three_variables() {
            let (_tree, root) = tree();
            let out = root.join("env.txt");
            let body = format!(
                "printf '%s\\n%s\\n%s\\n%s\\n' \"$PWD\" \"${ENV_ACTIVE_FOLDER}\" \"${ENV_OTHER_FOLDER}\" \"${ENV_CURSOR}\" \
                 > '{}'",
                out.display()
            );
            let program = script(&root, "write-env.sh", &body, 0o755);
            let mut run = invocation(program, Vec::new(), root.join("work"), Output::Hidden);
            run.env = vec![
                (ENV_ACTIVE_FOLDER, OsString::from("/active")),
                (ENV_OTHER_FOLDER, OsString::from("/other")),
                (ENV_CURSOR, OsString::from("/active/a.txt")),
            ];

            SystemPrograms.run(&run).unwrap();

            let expected = format!("{}\n/active\n/other\n/active/a.txt\n", root.join("work").display());
            assert_eq!(fs::read_to_string(out).unwrap(), expected);
        }

        #[test]
        fn a_shown_output_is_stdout_then_stderr() {
            let (_tree, root) = tree();
            let program = script(&root, "both.sh", "echo to-err >&2\necho to-out", 0o755);

            let end = SystemPrograms.run(&invocation(program, Vec::new(), root.join("work"), Output::Shown)).unwrap();

            assert_eq!(end.output.as_deref(), Some("to-out\nto-err\n"));
        }

        #[test]
        fn a_shown_output_is_cut_at_the_limit() {
            let (_tree, root) = tree();
            let program = script(&root, "long.sh", "head -c 70000 /dev/zero | tr '\\0' a", 0o755);

            let end = SystemPrograms.run(&invocation(program, Vec::new(), root.join("work"), Output::Shown)).unwrap();

            assert_eq!(end.code, Some(0));
            assert_eq!(end.output, Some("a".repeat(OUTPUT_LIMIT)));
        }

        #[test]
        fn a_hidden_output_is_dropped() {
            let (_tree, root) = tree();
            let program = script(&root, "talk.sh", "echo to-out\necho to-err >&2", 0o755);

            let end = run_hidden(program, root.join("work")).unwrap();

            assert_eq!(end.output, None);
        }

        #[test]
        fn the_exit_code_is_returned() {
            let (_tree, root) = tree();
            let program = script(&root, "three.sh", "exit 3", 0o755);

            assert_eq!(run_hidden(program, root.join("work")).unwrap().code, Some(3));
        }

        #[test]
        fn a_signal_leaves_no_code() {
            let (_tree, root) = tree();
            let program = script(&root, "killed.sh", "kill -TERM $$", 0o755);

            assert_eq!(run_hidden(program, root.join("work")).unwrap().code, None);
        }
    }
}
