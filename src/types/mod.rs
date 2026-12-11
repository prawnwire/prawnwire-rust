//! The requests the client takes and the results it returns.
//!
//! Every type is re-exported at the crate root. Results serialize as camelCase JSON.

mod account;
mod agent_webhooks;
mod common;
mod contacts;
mod email;
mod enums;
mod mailboxes;
mod suppressions;

pub use account::*;
pub use agent_webhooks::*;
pub use common::{Addresses, Timestamp};
pub use contacts::*;
pub use email::*;
pub use enums::*;
pub use mailboxes::*;
pub use suppressions::*;
