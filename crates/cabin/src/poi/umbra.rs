//! Umbra's look (docs/HOSTS.md). Neutral until its design lands.

use crate::look::Look;

/// Umbra's look.
pub const fn look() -> &'static Look {
    &Look::NEUTRAL
}
