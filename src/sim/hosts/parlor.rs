//! Parlor's space (docs/HOSTS.md). Provisional until its design lands: the
//! plain parlor box every undressed host shares.

use super::Role;
use crate::sim::room::Net;

/// Parlor's net.
pub fn net() -> &'static Net {
    super::provisional::net(Role::Parlor)
}
