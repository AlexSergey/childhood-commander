//! The names of users and groups by their numbers (`getpwuid_r`, `getgrgid_r`).

use std::ffi::{CStr, c_char, c_int};
use std::ptr;

/// The buffer the first question is asked with, in bytes.
const FIRST_BUFFER: usize = 1024;
/// The largest buffer asked with: an answer that needs more has no name.
const LARGEST_BUFFER: usize = 64 * 1024;

/// The name of the user `uid`; `None` when the system has none, or cannot say.
pub(crate) fn user_name(uid: u32) -> Option<String> {
    with_buffer(|buffer| {
        let mut user = libc::passwd {
            pw_name: ptr::null_mut(),
            pw_passwd: ptr::null_mut(),
            pw_uid: 0,
            pw_gid: 0,
            pw_change: 0,
            pw_class: ptr::null_mut(),
            pw_gecos: ptr::null_mut(),
            pw_dir: ptr::null_mut(),
            pw_shell: ptr::null_mut(),
            pw_expire: 0,
        };
        let mut found = ptr::null_mut();
        // SAFETY: every pointer is to a local or to `buffer`, all of which outlive the call; the length given is
        // `buffer`'s, and the call writes no further.
        let error = unsafe { libc::getpwuid_r(uid, &raw mut user, buffer.as_mut_ptr(), buffer.len(), &raw mut found) };
        if error != 0 {
            return Err(error);
        }
        if found.is_null() || user.pw_name.is_null() {
            return Ok(None);
        }
        // SAFETY: the call found the user, so `pw_name` points to a NUL-terminated string in `buffer`, which is alive
        // and unchanged while it is copied here.
        let name = unsafe { CStr::from_ptr(user.pw_name) }.to_string_lossy().into_owned();
        Ok(Some(name))
    })
}

/// The name of the group `gid`; `None` when the system has none, or cannot say.
pub(crate) fn group_name(gid: u32) -> Option<String> {
    with_buffer(|buffer| {
        let mut group =
            libc::group { gr_name: ptr::null_mut(), gr_passwd: ptr::null_mut(), gr_gid: 0, gr_mem: ptr::null_mut() };
        let mut found = ptr::null_mut();
        // SAFETY: every pointer is to a local or to `buffer`, all of which outlive the call; the length given is
        // `buffer`'s, and the call writes no further.
        let error = unsafe { libc::getgrgid_r(gid, &raw mut group, buffer.as_mut_ptr(), buffer.len(), &raw mut found) };
        if error != 0 {
            return Err(error);
        }
        if found.is_null() || group.gr_name.is_null() {
            return Ok(None);
        }
        // SAFETY: the call found the group, so `gr_name` points to a NUL-terminated string in `buffer`, which is alive
        // and unchanged while it is copied here.
        let name = unsafe { CStr::from_ptr(group.gr_name) }.to_string_lossy().into_owned();
        Ok(Some(name))
    })
}

/// What `ask` answers with a buffer grown while it says `ERANGE`, up to `LARGEST_BUFFER`; any error is no name.
fn with_buffer(mut ask: impl FnMut(&mut [c_char]) -> Result<Option<String>, c_int>) -> Option<String> {
    let mut size = FIRST_BUFFER;
    loop {
        match ask(&mut vec![0; size]) {
            Ok(name) => return name,
            Err(libc::ERANGE) if size < LARGEST_BUFFER => size *= 2,
            Err(_) => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod negative {
        use super::*;

        #[test]
        fn an_answer_that_never_fits_is_given_up_at_64_kib() {
            let mut asked = Vec::new();

            let name = with_buffer(|buffer| {
                asked.push(buffer.len());
                Err(libc::ERANGE)
            });

            assert_eq!(name, None);
            assert_eq!(asked, [1, 2, 4, 8, 16, 32, 64].map(|kib| kib * 1024));
        }

        #[test]
        fn another_error_is_not_asked_again() {
            let mut asked = 0;

            let name = with_buffer(|_| {
                asked += 1;
                Err(libc::EIO)
            });

            assert_eq!((name, asked), (None, 1));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_buffer_too_small_is_grown() {
            let name =
                with_buffer(|buffer| if buffer.len() < 4096 { Err(libc::ERANGE) } else { Ok(Some("long".to_owned())) });

            assert_eq!(name.as_deref(), Some("long"));
        }
    }
}
