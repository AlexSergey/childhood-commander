use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::sync::Arc;

use commander_core::{Invocation, InvocationArg, Output, ProgramEnd, ProgramError, Programs, Timestamp};
use commander_testing::FakePrograms;

use super::GuardedPrograms;
use crate::test_sandbox::{TestSandbox, test_sandbox};
use crate::{DryRun, JsonlRunLog, Reach, ReachError, RunId};

fn guarded(reach: Reach) -> (GuardedPrograms, Arc<FakePrograms>) {
    let fake = Arc::new(FakePrograms::new());
    let port: Arc<dyn Programs> = Arc::<FakePrograms>::clone(&fake);
    (GuardedPrograms::new(reach, port), fake)
}

fn in_sandbox(sandbox: &TestSandbox) -> (GuardedPrograms, Arc<FakePrograms>) {
    guarded(Reach::Sandbox(sandbox.root.clone()))
}

/// A dry run whose log is `<tree>/logs/run-1-1.jsonl`, returned with the log's path.
fn dry_run(sandbox: &TestSandbox) -> (GuardedPrograms, Arc<FakePrograms>, PathBuf) {
    let folder = sandbox.root.path().with_file_name("logs");
    let log = JsonlRunLog::create(&folder, &RunId::new(Timestamp::from_secs(1), 1)).unwrap();
    let path = log.path().to_path_buf();
    let (programs, fake) = guarded(Reach::DryRun(DryRun::new(Some(log), |_| {})));
    (programs, fake, path)
}

fn invocation(program: PathBuf, args: Vec<InvocationArg>, folder: PathBuf) -> Invocation {
    Invocation { program, args, folder, env: Vec::new(), output: Output::Hidden }
}

/// `<tree>/outside/a.txt`, next to the sandbox.
fn outside(sandbox: &TestSandbox) -> PathBuf {
    let folder = sandbox.root.path().with_file_name("outside");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("a.txt"), "outside").unwrap();
    folder
}

fn refused(error: &ReachError) -> Result<ProgramEnd, ProgramError> {
    Err(ProgramError::Refused { reason: error.text() })
}

mod negative {
    use super::*;

    #[test]
    fn a_sandbox_refuses_a_program_outside_home() {
        let sandbox = test_sandbox();
        let (programs, fake) = in_sandbox(&sandbox);

        let result = programs.run(&invocation(PathBuf::from("/bin/echo"), Vec::new(), sandbox.path("home/docs")));

        assert_eq!(result, refused(&ReachError::OutsideSandbox { path: PathBuf::from("/bin/echo") }));
        let reason = ReachError::OutsideSandbox { path: PathBuf::from("/bin/echo") }.text();
        assert_eq!(reason.key().as_str(), "core.operation.refused.outside-sandbox");
        assert_eq!(fake.invocations(), Vec::new());
    }

    #[test]
    fn a_sandbox_refuses_a_path_argument_outside_home() {
        let sandbox = test_sandbox();
        let outside = outside(&sandbox);
        let (programs, fake) = in_sandbox(&sandbox);
        let args = vec![InvocationArg::Path(sandbox.path("home/a.txt")), InvocationArg::Path(outside.join("a.txt"))];

        let result = programs.run(&invocation(sandbox.path("home/a.txt"), args, sandbox.path("home/docs")));

        assert_eq!(result, refused(&ReachError::OutsideSandbox { path: outside.join("a.txt") }));
        assert_eq!(fake.invocations(), Vec::new());
    }

    #[test]
    fn a_sandbox_refuses_a_folder_outside_home() {
        let sandbox = test_sandbox();
        let outside = outside(&sandbox);
        let (programs, fake) = in_sandbox(&sandbox);

        let result = programs.run(&invocation(sandbox.path("home/a.txt"), Vec::new(), outside.clone()));

        assert_eq!(result, refused(&ReachError::OutsideSandbox { path: outside }));
        assert_eq!(fake.invocations(), Vec::new());
    }

    #[test]
    fn a_sandbox_refuses_a_program_reached_through_a_link() {
        let sandbox = test_sandbox();
        symlink(sandbox.path("home/docs"), sandbox.path("home/via")).unwrap();
        let (programs, fake) = in_sandbox(&sandbox);

        let result = programs.run(&invocation(sandbox.path("home/via/b.txt"), Vec::new(), sandbox.path("home/docs")));

        let link = sandbox.path("home/via");
        assert_eq!(result, refused(&ReachError::ThroughLink { path: sandbox.path("home/via/b.txt"), link }));
        assert_eq!(fake.invocations(), Vec::new());
    }

    #[test]
    fn a_sandbox_refuses_a_path_argument_escaping_home_by_dot_dot() {
        let sandbox = test_sandbox();
        let (programs, fake) = in_sandbox(&sandbox);
        let escaping = sandbox.path("home/../EXPECTED.md");

        let result = programs.run(&invocation(
            sandbox.path("home/a.txt"),
            vec![InvocationArg::Path(escaping.clone())],
            sandbox.path("home"),
        ));

        assert_eq!(result, refused(&ReachError::NotPlain { path: escaping }));
        assert_eq!(fake.invocations(), Vec::new());
    }

    #[test]
    fn a_sandbox_refuses_a_sibling_of_home() {
        let sandbox = test_sandbox();
        let (programs, fake) = in_sandbox(&sandbox);
        let sibling = sandbox.path(".commander-data");

        let as_folder = programs.run(&invocation(sandbox.path("home/a.txt"), Vec::new(), sibling.clone()));
        let as_argument = programs.run(&invocation(
            sandbox.path("home/a.txt"),
            vec![InvocationArg::Path(sibling.clone())],
            sandbox.path("home"),
        ));

        assert_eq!(as_folder, refused(&ReachError::SandboxOwn { path: sibling.clone() }));
        assert_eq!(as_argument, refused(&ReachError::SandboxOwn { path: sibling }));
        assert_eq!(fake.invocations(), Vec::new());
    }

    #[test]
    fn a_sandbox_refuses_home_itself_as_the_program() {
        let sandbox = test_sandbox();
        let (programs, fake) = in_sandbox(&sandbox);

        let result = programs.run(&invocation(sandbox.path("home"), Vec::new(), sandbox.path("home")));

        assert_eq!(result, refused(&ReachError::SandboxOwn { path: sandbox.path("home") }));
        assert_eq!(fake.invocations(), Vec::new());
    }

    #[test]
    fn a_sandbox_refuses_a_program_that_is_a_link_to_a_script_outside() {
        let sandbox = test_sandbox();
        let outside = outside(&sandbox);
        fs::write(outside.join("run.sh"), "#!/bin/sh\n").unwrap();
        symlink(outside.join("run.sh"), sandbox.path("home/run.sh")).unwrap();
        let (programs, fake) = in_sandbox(&sandbox);
        let program = sandbox.path("home/run.sh");

        let result = programs.run(&invocation(program.clone(), Vec::new(), sandbox.path("home")));

        assert_eq!(result, refused(&ReachError::ThroughLink { path: program.clone(), link: program }));
        assert_eq!(fake.invocations(), Vec::new());
    }

    #[test]
    fn a_sandbox_refuses_a_folder_that_is_a_link_outside_home() {
        let sandbox = test_sandbox();
        let outside = outside(&sandbox);
        symlink(&outside, sandbox.path("home/away")).unwrap();
        let (programs, fake) = in_sandbox(&sandbox);
        let folder = sandbox.path("home/away");

        let result = programs.run(&invocation(sandbox.path("home/a.txt"), Vec::new(), folder.clone()));

        assert_eq!(result, refused(&ReachError::ThroughLink { path: folder.clone(), link: folder }));
        assert_eq!(fake.invocations(), Vec::new());
    }

    #[test]
    fn a_sandbox_refuses_a_path_argument_that_is_a_link_outside_home() {
        let sandbox = test_sandbox();
        let outside = outside(&sandbox);
        symlink(outside.join("a.txt"), sandbox.path("home/away.txt")).unwrap();
        let (programs, fake) = in_sandbox(&sandbox);
        let argument = sandbox.path("home/away.txt");

        let result = programs.run(&invocation(
            sandbox.path("home/a.txt"),
            vec![InvocationArg::Path(argument.clone())],
            sandbox.path("home"),
        ));

        assert_eq!(result, refused(&ReachError::ThroughLink { path: argument.clone(), link: argument }));
        assert_eq!(fake.invocations(), Vec::new());
    }

    #[test]
    fn a_dry_run_refuses_a_missing_program_and_logs_it_refused() {
        let sandbox = test_sandbox();
        let (programs, fake, log) = dry_run(&sandbox);
        let program = sandbox.path("home/missing.sh");

        let result = programs.run(&invocation(program.clone(), Vec::new(), sandbox.path("home")));

        assert_eq!(result, refused(&ReachError::Missing { path: program.clone() }));
        assert_eq!(fake.invocations(), Vec::new());
        assert_eq!(
            fs::read_to_string(log).unwrap(),
            format!(
                "{{\"seq\":1,\"program\":\"{}\",\"args\":[],\"folder\":\"{}\",\"check\":\"refused\",\"reason\":\"missing\"}}\n",
                program.display(),
                sandbox.path("home").display()
            )
        );
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_sandbox_runs_a_program_inside_home() {
        let sandbox = test_sandbox();
        let (programs, fake) = in_sandbox(&sandbox);
        let run = invocation(
            sandbox.path("home/a.txt"),
            vec![InvocationArg::Path(sandbox.path("home/docs/b.txt"))],
            sandbox.path("home/docs"),
        );

        let end = programs.run(&run).unwrap();

        assert_eq!(end, ProgramEnd { code: Some(0), output: None, dry_run: false });
        assert_eq!(fake.invocations(), vec![run]);
    }

    #[test]
    fn a_sandbox_admits_home_itself_and_a_folder_in_it() {
        let sandbox = test_sandbox();
        let (programs, fake) = in_sandbox(&sandbox);
        let in_home = invocation(
            sandbox.path("home/a.txt"),
            vec![InvocationArg::Path(sandbox.path("home")), InvocationArg::Path(sandbox.path("home/docs"))],
            sandbox.path("home"),
        );
        let in_docs = invocation(
            sandbox.path("home/a.txt"),
            vec![InvocationArg::Path(sandbox.path("home"))],
            sandbox.path("home/docs"),
        );

        programs.run(&in_home).unwrap();
        programs.run(&in_docs).unwrap();

        assert_eq!(fake.invocations(), vec![in_home, in_docs]);
    }

    #[test]
    fn a_dry_run_admits_home_itself_as_the_sandbox_does() {
        let sandbox = test_sandbox();
        let (programs, _fake, _log) = dry_run(&sandbox);
        let run = invocation(
            sandbox.path("home/a.txt"),
            vec![InvocationArg::Path(sandbox.path("home"))],
            sandbox.path("home"),
        );

        assert_eq!(programs.run(&run), Ok(ProgramEnd { code: None, output: None, dry_run: true }));
    }

    #[test]
    fn a_literal_and_the_app_file_are_not_checked() {
        let sandbox = test_sandbox();
        let (programs, fake) = in_sandbox(&sandbox);
        let args = vec![
            InvocationArg::Literal(OsString::from("/etc/hosts")),
            InvocationArg::AppFile(sandbox.path(".commander-data/selection.txt")),
        ];
        let run = invocation(sandbox.path("home/a.txt"), args, sandbox.path("home/docs"));

        programs.run(&run).unwrap();

        assert_eq!(fake.invocations(), vec![run]);
    }

    #[test]
    fn a_dry_run_logs_one_program_line_and_starts_nothing() {
        let sandbox = test_sandbox();
        let (programs, fake, log) = dry_run(&sandbox);
        let program = sandbox.path("home/write-args.sh");
        fs::write(&program, "#!/bin/sh\n").unwrap();
        let args = vec![InvocationArg::Literal(OsString::from("a b"))];

        let end = programs.run(&invocation(program.clone(), args, sandbox.path("home"))).unwrap();

        assert_eq!(end, ProgramEnd { code: None, output: None, dry_run: true });
        assert_eq!(fake.invocations(), Vec::new());
        assert_eq!(
            fs::read_to_string(log).unwrap(),
            format!(
                "{{\"seq\":1,\"program\":\"{}\",\"args\":[\"a b\"],\"folder\":\"{}\",\"check\":\"ok\"}}\n",
                program.display(),
                sandbox.path("home").display()
            )
        );
    }
}
