//! Mars's look (docs/HOSTS.md). Neutral until its design lands.

use crate::look::Look;

/// Mars's look.
pub fn look() -> &'static Look {
    &Look::NEUTRAL
}
