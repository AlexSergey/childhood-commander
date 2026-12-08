//! The Trash of each mode.

use std::sync::Arc;

use commander_core::{Trash, Volumes};
#[cfg(not(debug_assertions))]
use commander_macos::MacTrash;
use commander_operations::{RefusingTrash, SandboxTrash};

use super::Mode;

/// Which Trash a mode gets: the sandbox's (it stands in for a volume without a Trash through `Volumes`), none for a
/// dry run (it acts on nothing), the system's in a release build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrashChoice {
    /// `SandboxTrash`, the sandbox's `home/.Trash`.
    Sandbox,
    /// `RefusingTrash`: refuses every call.
    Refusing,
    /// `MacTrash`, the system's Trash with Put Back.
    #[cfg(not(debug_assertions))]
    System,
}

/// The Trash `mode` gets.
pub(crate) fn trash_choice(mode: &Mode) -> TrashChoice {
    match mode {
        Mode::DryRun { .. } => TrashChoice::Refusing,
        Mode::Sandbox { .. } => TrashChoice::Sandbox,
        #[cfg(not(debug_assertions))]
        Mode::Release => TrashChoice::System,
    }
}

/// The Trash `trash_choice` names for `mode`; the sandbox's asks `volumes` whether the item's volume has a Trash.
pub(crate) fn trash_for(mode: &Mode, volumes: &Arc<dyn Volumes>) -> Arc<dyn Trash> {
    match (trash_choice(mode), mode) {
        (TrashChoice::Sandbox, Mode::Sandbox { root }) => {
            Arc::new(SandboxTrash::new(root.clone(), Arc::clone(volumes)))
        }
        #[cfg(not(debug_assertions))]
        (TrashChoice::System, _) => Arc::new(MacTrash),
        _ => Arc::new(RefusingTrash),
    }
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::{Mode, TrashChoice, trash_choice};

        #[test]
        fn a_dry_run_gets_the_refusing_trash() {
            assert_eq!(trash_choice(&Mode::DryRun { log: None }), TrashChoice::Refusing);
        }
    }

    mod positive {
        use commander_core::SANDBOX_MARKER;
        use commander_core::{SandboxMarker, Timestamp};
        use commander_operations::SandboxRoot;
        use commander_testing::{FixtureTree, Node};

        use super::super::{Mode, TrashChoice, trash_choice};

        #[test]
        fn a_sandbox_gets_the_sandbox_trash() {
            let tree = FixtureTree::build(&[Node::Folder("sandbox/home")]).unwrap();
            let marker = SandboxMarker::new(Timestamp::from_secs(1_700_000_000), ["panels".to_owned()]).unwrap();
            std::fs::write(tree.root().join("sandbox").join(SANDBOX_MARKER), marker.render()).unwrap();
            let root = SandboxRoot::open(&tree.root().join("sandbox")).unwrap();

            assert_eq!(trash_choice(&Mode::Sandbox { root }), TrashChoice::Sandbox);
        }

        #[cfg(not(debug_assertions))]
        #[test]
        fn the_release_composition_uses_the_mac_trash() {
            assert_eq!(trash_choice(&Mode::Release), TrashChoice::System);
        }
    }
}
