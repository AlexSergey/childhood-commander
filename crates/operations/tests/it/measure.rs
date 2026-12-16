//! The journal's cost: a measurement, run by hand in release and never by a hook. It prints and asserts nothing.

use std::time::{Duration, Instant};

use commander_core::{CopyOptions, Destination, Operation};
use commander_testing::{Node, ScriptedQuestions};

use crate::support::{confirm, fakes, run, sandbox};

#[test]
#[ignore = "a measurement, run by hand in release"]
fn measures_a_copy_of_1000_files_with_the_journal_off() {
    const COUNT: usize = 1_000;
    const SIZE: u64 = 4 << 10;
    let names: Vec<String> = (0..COUNT).map(|index| format!("src/f{index:04}.bin")).collect();
    let rounds: Vec<(Duration, bool)> = (0..3)
        .map(|_| {
            let mut nodes: Vec<Node<'_>> = names.iter().map(|name| Node::File(name, SIZE)).collect();
            nodes.push(Node::Folder("dst"));
            let sandbox = sandbox(&nodes);
            let (ports, _, _) = fakes(&sandbox);
            let executor = sandbox.executor(ports);
            let copy = Operation::Copy {
                items: names.iter().map(|name| sandbox.at(name)).collect(),
                to: Destination::Into(sandbox.at("dst")),
                options: CopyOptions::default(),
            };
            let questions = ScriptedQuestions::new(vec![confirm(&[])]);
            let started = Instant::now();
            let ran = run(&executor, &copy, &questions);
            (started.elapsed(), ran.result.is_ok())
        })
        .collect();

    // A round that did not end done is printed so, as its time says nothing.
    println!("a copy of {COUNT} files of 4 KiB, the journal off, three rounds (time, done): {rounds:?}");
}
