//! The hosts' looks: one module per place (docs/SHIP.md, "The host
//! contract"). Each host's net is in `space_trucking::sim::hosts`; its
//! look is here. A host nobody has dressed wears [`Look::NEUTRAL`].

use space_trucking::sim::room::Host;

use crate::look::Look;

/// The look of `host`.
#[must_use]
pub fn look(host: Host) -> &'static Look {
    match host {
        _ => &Look::NEUTRAL,
    }
}
