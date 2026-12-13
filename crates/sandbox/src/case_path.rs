//! The rules for the paths, links and ages of a case file; one place for each rule.

use commander_core::Timestamp;

pub(crate) const HOME: &str = "home";
pub(crate) const TRASH: &str = "home/.Trash";

/// One name of a path: not empty, no `.`, no `..`, no `/` in it.
pub(crate) fn plain_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains('/')
}

/// A path under `home/` made of plain names: no `.`, `..`, empty segment or leading `/`.
pub(crate) fn plain_path(path: &str) -> bool {
    path.strip_prefix(HOME).and_then(|rest| rest.strip_prefix('/')).is_some_and(|rest| rest.split('/').all(plain_name))
}

/// The sandbox's Trash, or anything below it.
pub(crate) fn in_trash(path: &str) -> bool {
    path == TRASH || path.strip_prefix(TRASH).is_some_and(|rest| rest.starts_with('/'))
}

/// Whether a link at `path` pointing to `target` stays inside the sandbox's folder, by names alone.
///
/// A `..` counts only before the first name: after a name it would go up from wherever that name leads,
/// which may be another link, so `name/..` is refused rather than collapsed.
pub(crate) fn link_stays_inside(path: &str, target: &str) -> bool {
    if target.is_empty() || target.starts_with('/') {
        return false;
    }
    let mut depth = path.split('/').count().saturating_sub(1);
    let mut named = false;
    for segment in target.split('/') {
        match segment {
            "" | "." => {}
            ".." if named => return false,
            ".." => match depth.checked_sub(1) {
                Some(rest) => depth = rest,
                None => return false,
            },
            _ => named = true,
        }
    }
    true
}

/// The seconds of an age, `<digits><s|m|h|d>`; an overflow is `None`.
pub(crate) fn age_seconds(age: &str) -> Option<u64> {
    let unit = age.chars().next_back()?;
    let digits = age.strip_suffix(unit)?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let unit_secs: u64 = match unit {
        's' => 1,
        'm' => 60,
        'h' => 3600,
        'd' => 86_400,
        _ => return None,
    };
    digits.parse::<u64>().ok()?.checked_mul(unit_secs)
}

/// `now` minus the age, saturating at the epoch; with no age, `now`.
pub(crate) fn moment(now: Timestamp, age: Option<&str>) -> Timestamp {
    let back = age.and_then(age_seconds).unwrap_or(0);
    Timestamp::from_secs(now.secs().saturating_sub(back))
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;

        #[test]
        fn refuses_paths_that_are_not_plain() {
            for path in
                ["", "home", "home/", "/etc/hosts", "left/a", "home//a", "home/./a", "home/../a", "home/a/", "homes/a"]
            {
                assert!(!plain_path(path), "{path}");
            }
        }

        #[test]
        fn a_link_that_climbs_out_is_outside() {
            assert!(!link_stays_inside("home/l", "../../x"));
            assert!(!link_stays_inside("home/a/l", "../../../x"));
            assert!(!link_stays_inside("home/l", "/etc"));
            assert!(!link_stays_inside("home/l", ""));
        }

        #[test]
        fn a_link_that_climbs_through_another_link_is_outside() {
            assert!(link_stays_inside("home/up", ".."));
            assert!(!link_stays_inside("home/out", "up/../.."));
        }

        #[test]
        fn a_parent_after_a_name_is_outside() {
            for target in ["a/..", "./a/../b", "a/../../x", "../a/../x", "a/b/../.."] {
                assert!(!link_stays_inside("home/l", target), "{target}");
            }
        }

        #[test]
        fn refuses_ages_that_are_not_ages() {
            for age in ["", "3", "d", "3w", "-3d", "3 d", "3dd", "1.5h", "3é"] {
                assert_eq!(age_seconds(age), None, "{age}");
            }
            assert_eq!(age_seconds("18446744073709551615d"), None);
            assert_eq!(age_seconds("99999999999999999999s"), None);
        }
    }

    mod positive {
        use super::super::*;

        #[test]
        fn accepts_plain_paths() {
            assert!(plain_path("home/a"));
            assert!(plain_path("home/left/.hidden/a.txt"));
        }

        #[test]
        fn finds_the_trash_and_what_is_below_it() {
            assert!(in_trash("home/.Trash"));
            assert!(in_trash("home/.Trash/a"));
            assert!(!in_trash("home/.Trashed"));
            assert!(!in_trash("home/a/.Trash"));
        }

        #[test]
        fn a_link_that_stays_inside_is_inside() {
            assert!(link_stays_inside("home/l", "missing"));
            assert!(link_stays_inside("home/l", "../x"));
            assert!(link_stays_inside("home/a/l", "../../x"));
            assert!(link_stays_inside("home/l", "./../a/./b"));
            assert!(link_stays_inside("home/l", "a/b/"));
        }

        #[test]
        fn an_age_counts_back_from_now() {
            let now = Timestamp::from_secs(1_700_000_000);
            assert_eq!(moment(now, Some("90s")).secs(), 1_699_999_910);
            assert_eq!(moment(now, Some("3d")).secs(), 1_699_740_800);
            assert_eq!(moment(now, None), now);
            assert_eq!(moment(now, Some("99999999999d")).secs(), 0);
        }

        #[test]
        fn reads_each_unit() {
            assert_eq!(age_seconds("90s"), Some(90));
            assert_eq!(age_seconds("2m"), Some(120));
            assert_eq!(age_seconds("3h"), Some(10_800));
            assert_eq!(age_seconds("3d"), Some(259_200));
        }
    }
}
