//! Wreck's space (docs/HOSTS.md). Provisional until its design lands: the
//! plain wreck box every undressed host shares.

use super::Role;
use crate::sim::room::Net;

/// Wreck's net.
pub fn net() -> &'static Net {
    super::provisional::net(Role::Wreck)
}
