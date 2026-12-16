//! The control of the running app by an agent: the player of the engine's commands, the protocol and the tools.
//!
//! The player plays the engine's commands as a person would and waits for each to end; the sandbox runner of the e2e
//! tests plays its cases through it, so what an agent does is what the tests prove. It knows nothing of Tauri and owns
//! no socket. Only the app and the e2e tests depend on this crate.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod place;
mod player;
mod protocol;
mod session;
mod tools;
mod words;

pub use player::{Call, Given, PlayError, Played, Player, Silent, Until, Witness, plays, settled, typed};
pub use protocol::{MESSAGE_LIMIT, VERSIONS, another_agent};
pub use session::{ControlError, SESSION_GUARD, Session, serve};
pub use tools::NOT_EXPOSED;
