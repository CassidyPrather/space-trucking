//! The hosts' looks: one module per place (docs/HOSTS.md). Each host's
//! net is in `space_trucking::sim::hosts`; its look is here. A host nobody
//! has dressed wears [`Look::NEUTRAL`].

use space_trucking::sim::room::Host;

use crate::look::Look;

mod venus;
mod earth;
mod mars;
mod jupiter;
mod uranus;
mod neptune;
mod guild;
mod saturn;
mod umbra;
mod hermitage;
mod wanderer;
mod wreck;
mod parlor;
mod pump;

/// The look of `host`.
#[must_use]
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
        Host::Umbra => umbra::look(),
        Host::Hermitage => hermitage::look(),
        Host::Wanderer => wanderer::look(),
        Host::Wreck => wreck::look(),
        Host::Parlor => parlor::look(),
        Host::Pump => pump::look(),
        Host::Comet => &Look::NEUTRAL,
    }
}
