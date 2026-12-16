//! Where the app's socket lies: the same names and the same rule of its folder for the app and the bridge.

/// The socket's folder, in the user's own temporary folder of macOS (`std::env::temp_dir()`).
pub const SOCKET_FOLDER: &str = "childhood-commander";
/// The socket of a release build.
pub const RELEASE_SOCKET: &str = "release.sock";
/// The socket of a development build.
pub const DEVELOPMENT_SOCKET: &str = "dev.sock";
/// The longest path of a socket, in bytes: `sun_path` holds 104 with its closing zero.
pub const SOCKET_PATH_LIMIT: usize = 103;

/// Whether a folder owned by `folder_uid` is the user's own, judged by its parent (looked at following it, of owner
/// `parent_uid` and mode `parent_mode`): it has the parent's owner, and neither the group nor others can write the
/// parent, so no one else could have made it or can swap it. Under the user's temporary folder (`0700`, the user's)
/// that holds; under a shared one (`/tmp`, owned by the administrator and open to all) nothing is vouched for. The app
/// refuses to listen in a folder this does not vouch for, and the bridge to connect to one.
pub fn vouched_by_parent(folder_uid: u32, parent_uid: u32, parent_mode: u32) -> bool {
    folder_uid == parent_uid && parent_mode & 0o022 == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    mod negative {
        use super::*;

        #[test]
        fn a_folder_of_another_owner_than_its_parent_is_not_vouched_for() {
            assert!(!vouched_by_parent(502, 0, 0o755));
        }

        #[test]
        fn a_parent_others_can_write_vouches_for_nothing() {
            assert!(!vouched_by_parent(501, 501, 0o777));
            assert!(!vouched_by_parent(501, 501, 0o1775));
            assert!(!vouched_by_parent(501, 501, 0o1777));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_folder_of_the_owner_of_a_closed_parent_is_vouched_for() {
            assert!(vouched_by_parent(501, 501, 0o755));
            assert!(vouched_by_parent(501, 501, 0o700));
        }
    }
}
