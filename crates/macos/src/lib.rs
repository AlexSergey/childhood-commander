//! The macOS calls that `rustix` does not give: a volume's path limits, the ACL, the creation date, the flags, the
//! system's Trash with Put Back (`MacTrash`), the function-key preference (`MacKeyboard`), a local time as a moment and
//! the composed form of a name. The only crate with `unsafe` code, and only in its private module `ffi`; its API is
//! safe.

#![deny(unsafe_code)]
#![warn(missing_docs)]

#[expect(unsafe_code, reason = "the only module that calls the system's C functions")]
mod ffi;
mod host;
mod keyboard;
mod metadata;
mod trash;
mod volume;

pub use host::{composed, local_time_to_utc};
pub use keyboard::MacKeyboard;
pub use metadata::{UF_IMMUTABLE, acl_text, acl_text_of, copy_acl, effective_uid, is_locked, set_created, set_flags};
pub use trash::MacTrash;
pub use volume::{PathLimits, path_limits};
