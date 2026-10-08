//! Pump's space (docs/HOSTS.md). Provisional until its design lands: the
//! plain pump box every undressed host shares.

use super::Role;
use crate::sim::room::Net;

/// Pump's net.
pub fn net() -> &'static Net {
    super::provisional::net(Role::Pump)
}
