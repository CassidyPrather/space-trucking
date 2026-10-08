//! The hosts' looks: one module per place (docs/HOSTS.md). Each host's
//! net is in `space_trucking::sim::hosts`; its look is here. A host nobody
//! has dressed wears [`Look::NEUTRAL`].

use space_trucking::sim::room::Host;

use crate::look::Look;

mod earth;
mod guild;
mod hermitage;
mod jupiter;
mod mars;
mod neptune;
mod parlor;
mod pump;
mod saturn;
mod umbra;
mod uranus;
mod venus;
mod wanderer;
mod wreck;

/// The look of `host`.
#[must_use]
pub const fn look(host: Host) -> &'static Look {
    match host {
        Host::Venus => venus::look(),
        Host::Earth => earth::look(),
        Host::Mars => mars::look(),
        Host::Jupiter => jupiter::look(),
        Host::Uranus => uranus::look(),
        Host::Neptune => neptune::look(),
        Host::Guild => guild::look(),
        Host::Saturn => saturn::look(),
        Host::Umbra => umbra::look(),
        Host::Hermitage => hermitage::look(),
        Host::Wanderer => wanderer::look(),
        Host::Wreck => wreck::look(),
        Host::Parlor => parlor::look(),
        Host::Pump => pump::look(),
        Host::Comet => &Look::NEUTRAL,
    }
}
