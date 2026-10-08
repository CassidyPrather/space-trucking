//! Pump's look (docs/HOSTS.md). Neutral until its design lands.

use crate::look::Look;

/// Pump's look.
pub const fn look() -> &'static Look {
    &Look::NEUTRAL
}
