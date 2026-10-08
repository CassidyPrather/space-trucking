//! Jupiter's look (docs/HOSTS.md). Neutral until its design lands.

use crate::look::Look;

/// Jupiter's look.
pub fn look() -> &'static Look {
    &Look::NEUTRAL
}
