//! Wreck's look (docs/HOSTS.md). Neutral until its design lands.

use crate::look::Look;

/// Wreck's look.
pub const fn look() -> &'static Look {
    &Look::NEUTRAL
}
