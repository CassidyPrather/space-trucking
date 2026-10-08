//! The ship's look (docs/SHIP.md, "The ship"). Its net is
//! `space_trucking::sim::hosts::ship`; this is what stands on it.

use crate::look::Look;

/// The ship's look. Every lamp aboard is cargo, so it burns none of its
/// own.
pub const LOOK: Look = Look {
    hides_shell: false,
    hides_fixtures: false,
    lamps: &[],
    props: &[],
};
