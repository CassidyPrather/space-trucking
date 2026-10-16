//! The hosts' looks: one module per place (docs/HOSTS.md). Each host's
//! net is in `space_trucking::sim::hosts`; its look is here. A host that
//! brings no space (the comet) still has a look: it stands outside the open
//! airlock as scenery (`crate::room::scenery`).

use space_trucking::sim::room::Host;

use crate::look::Look;

mod comet;
mod earth;
mod guild;
mod hermitage;
mod jupiter;
mod mars;
mod neptune;
mod parlor;
mod pump;
mod saturn;
mod uranus;
mod venus;
mod wanderer;
mod wreck;

pub use guild::tally as guild_tally;
#[cfg(test)]
pub use wreck::weightless as wreck_weightless;

/// The look of `host`. Not `const`, whatever the stubs are: a host may
/// build its look at run time behind a `OnceLock`, as `crate::ship` does.
#[must_use]
#[allow(clippy::missing_const_for_fn)] // see above: the stubs are, the hosts needn't be
pub fn look(host: Host) -> &'static Look {
    match host {
        Host::Venus => venus::look(),
        Host::Earth => earth::look(),
        Host::Mars => mars::look(),
        Host::Jupiter => jupiter::look(),
        Host::Uranus => uranus::look(),
        Host::Neptune => neptune::look(),
        Host::Guild => guild::look(),
        Host::Saturn => saturn::look(),
        Host::Hermitage => hermitage::look(),
        Host::Wanderer => wanderer::look(),
        Host::Wreck => wreck::look(),
        Host::Parlor => parlor::look(),
        Host::Pump => pump::look(),
        Host::Comet => comet::look(),
    }
}
