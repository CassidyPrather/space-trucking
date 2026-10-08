//! Hermitage's space (docs/HOSTS.md). Provisional until its design lands: the
//! plain trade box every undressed host shares.

use super::Role;
use crate::sim::room::Net;

/// Hermitage's net.
pub fn net() -> &'static Net {
    super::provisional::net(Role::Trade)
}
