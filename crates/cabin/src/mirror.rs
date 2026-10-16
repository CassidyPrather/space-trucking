//! **Nothing is placed in a mirror.** A prop whose scale is negative
//! along one axis (or three) is its own reflection, and a reflection
//! winds every triangle the other way round. Bevy picks the face the
//! eye sees by its winding and does not turn that choice over for a
//! mirrored transform (`bevy_pbr` uses the determinant's sign for the
//! tangent and nothing else), and every converted Synty material is
//! double-sided — so the face the eye sees is taken for the back, its
//! normal is turned round to face away, and the mesh is lit from behind:
//! dark under its own lamp and bright from the void.
//!
//! So a turn is a rotation (`Prop::yaw`, `Prop::tilt`) and a size is a
//! positive stretch, and this checks every prop of every look — the
//! standing ones, each switch's, each press's.

use space_trucking::sim::hosts::HOSTS;

use crate::look::Look;
use crate::prop::Prop;

/// Every prop a look can stand.
fn every_prop(look: &Look) -> Vec<Prop> {
    let mut out = look.props.to_vec();
    for switch in look.switches {
        out.extend_from_slice(switch.on);
        out.extend_from_slice(switch.off);
    }
    for flash in look.flashes {
        out.extend_from_slice(flash.kick);
    }
    out
}

#[test]
fn no_prop_is_placed_in_a_mirror() {
    let looks = std::iter::once(("ship".to_owned(), crate::ship::look())).chain(
        HOSTS
            .iter()
            .map(|&host| (format!("{host:?}"), crate::poi::look(host))),
    );
    let mut found = Vec::new();
    for (name, look) in looks {
        for prop in every_prop(look) {
            let scale = prop.transform().scale;
            if scale.x * scale.y * scale.z <= 0.0 {
                found.push(format!(
                    "{name}: {} @ {:.2} is scaled {:.2}",
                    prop.asset, prop.at, scale
                ));
            }
        }
    }
    assert!(found.is_empty(), "mirrored props:\n{}", found.join("\n"));
}
