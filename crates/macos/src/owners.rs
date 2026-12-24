//! The names of the user and the group an item belongs to.

use crate::ffi::owners;

/// The user's and the group's names; the number as text where the system has no name.
pub fn owner_names(uid: u32, gid: u32) -> (String, String) {
    let user = owners::user_name(uid).unwrap_or_else(|| uid.to_string());
    let group = owners::group_name(gid).unwrap_or_else(|| gid.to_string());
    (user, group)
}

#[cfg(test)]
mod tests {
    mod negative {
        use crate::owner_names;

        #[test]
        fn an_unknown_number_is_given_as_a_number() {
            assert_eq!(owner_names(3_999_999_999, 3_999_999_998), ("3999999999".to_owned(), "3999999998".to_owned()));
        }
    }

    mod positive {
        use std::process::Command;

        use crate::{effective_uid, owner_names};

        /// What `/usr/bin/id` answers to `asked`.
        fn id(asked: &str) -> String {
            let answer = Command::new("/usr/bin/id").arg(asked).output().unwrap();
            assert!(answer.status.success());
            String::from_utf8(answer.stdout).unwrap().trim_end().to_owned()
        }

        #[test]
        fn the_user_who_runs_the_tests_has_a_name() {
            let gid = id("-g").parse().unwrap();

            assert_eq!(owner_names(effective_uid(), gid), (id("-un"), id("-gn")));
        }

        #[test]
        fn the_system_has_its_own_names() {
            assert_eq!(owner_names(0, 0), ("root".to_owned(), "wheel".to_owned()));
        }
    }
}
