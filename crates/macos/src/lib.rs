//! The macOS calls that `rustix` does not give: a volume's path limits, the ACL, the creation date, the flags, the
//! system's Trash with Put Back (`MacTrash`), the function-key preference (`MacKeyboard`), a local time as a moment, the
//! composed form of a name, the names of an owner, the mounts with what `DiskArbitration` says of the disks
//! (`MacDisks`), the pictures `ImageIO` decodes (`MacPreviews`), and the clipboard and the browser (`MacDesktop`). The
//! only crate with `unsafe` code, and only in its private module `ffi`; its API is safe.

#![deny(unsafe_code)]
#![warn(missing_docs)]

mod desktop;
mod disks;
#[expect(unsafe_code, reason = "the only module that calls the system's C functions")]
mod ffi;
mod host;
mod keyboard;
mod metadata;
mod owners;
mod previews;
mod space;
mod trash;
mod volume;

pub use desktop::MacDesktop;
pub use disks::MacDisks;
pub use host::{composed, local_time_to_utc};
pub use keyboard::MacKeyboard;
pub use metadata::{
    UF_IMMUTABLE, acl_text, acl_text_of, copy_acl, effective_uid, is_dataless, is_locked, set_created, set_flags,
};
pub use owners::owner_names;
pub use previews::MacPreviews;
pub use space::available;
pub use trash::MacTrash;
pub use volume::{PathLimits, keeps_extended_attributes, keeps_extended_attributes_at, path_limits};
