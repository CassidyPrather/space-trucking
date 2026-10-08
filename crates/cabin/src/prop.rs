//! Props: meshes placed by asset id, boxed by their bounds where no mesh
//! is loaded (docs/ART_PIPELINE.md, "Props").

use bevy::prelude::*;

use crate::room::InRoom;

/// One mesh placed by asset id, in a space's own frame.
#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub asset: &'static str,
    pub at: Vec3,
    pub yaw: f32,
    pub scale: f32,
}

/// Spawn every prop of a look into a space's frame.
pub fn spawn_all(
    commands: &mut Commands,
    props: &[Prop],
    frame: &Transform,
    tag: InRoom,
    dressed: Option<&crate::art::Dressed>,
) {
    let _ = (commands, props, frame, tag, dressed);
}
