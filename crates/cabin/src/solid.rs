//! **The meshes as the laws see them**: each converted prop's triangles,
//! read out of the art cache's `.glb` and stood in a tree of boxes, so a
//! law can cast a ray at what is drawn rather than at the box round it.
//!
//! The box laws (`void.rs` first among them) test a prop by its measured
//! extremes, which is lenient in exactly the place a hole hides: a drape
//! drawn back, an awning, a window cut in a panel, a column missing
//! behind a curtain all sit inside some prop's box, and a ray that meets
//! the box is counted stopped while the eye looks straight through the
//! mesh. This is the mesh the eye sees instead.
//!
//! The file read is the one the game draws (`art/cache/index.toml`'s
//! `glb` for the id), its default scene walked node by node with each
//! node's transform applied, as Bevy's loader spawns it. The nodes the
//! game hides as the scene lands are left out here too: a kit window's
//! glass (`prop::is_window_glass`; the sky pane stands in it) and the
//! airlock's leaf (`look::AIRLOCK_LEAF`; drawn open at a docked side).
//! An id the cache has no file for is `None`, and the law that asked
//! falls back to its box, which is what the game draws then too: a
//! machine with no art cache (CI, a fresh clone) runs the box laws
//! exactly as before.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use bevy::math::Affine3A;
use bevy::prelude::*;

/// How many triangles a leaf of the tree holds at most.
const LEAF: usize = 4;

/// One node of the tree: its box, and either its triangles (`count > 0`,
/// from `start`) or its two children (the node just after it, and
/// `start`).
#[derive(Clone, Copy)]
struct Node {
    lo: Vec3,
    hi: Vec3,
    start: u32,
    count: u32,
}

/// **One asset's triangles**, in the converted file's own frame, in a
/// tree of boxes.
pub struct Mesh {
    tris: Vec<[Vec3; 3]>,
    nodes: Vec<Node>,
}

impl Mesh {
    /// Stand `tris` in a tree.
    fn new(mut tris: Vec<[Vec3; 3]>) -> Self {
        let mut nodes = Vec::with_capacity(tris.len() / LEAF * 2 + 1);
        if !tris.is_empty() {
            let n = tris.len();
            build(&mut tris, 0, n, &mut nodes);
        }
        Self { tris, nodes }
    }

    /// The box round every triangle, in the file's frame.
    #[must_use]
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        self.nodes.first().map(|n| (n.lo, n.hi))
    }

    /// **Whether the ray from `o` along `d` meets any triangle** before
    /// `t = far` (in lengths of `d`). Both faces count: the kit's
    /// materials are drawn double-sided, so a panel seen from behind
    /// still hides what is behind it.
    #[must_use]
    pub fn hit(&self, o: Vec3, d: Vec3, far: f32) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let inv = d.recip();
        let mut stack = [0_u32; 64];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let at = stack[top];
            let node = self.nodes[at as usize];
            if !slab(o, inv, node.lo, node.hi, far) {
                continue;
            }
            if node.count > 0 {
                let from = node.start as usize;
                if self.tris[from..from + node.count as usize]
                    .iter()
                    .any(|tri| crosses(o, d, tri, far))
                {
                    return true;
                }
            } else {
                stack[top] = at + 1;
                stack[top + 1] = node.start;
                top += 2;
            }
        }
        false
    }
}

/// Build the subtree over `tris[from..to]`, returning its node's index.
fn build(tris: &mut [[Vec3; 3]], from: usize, to: usize, nodes: &mut Vec<Node>) -> u32 {
    let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    let (mut clo, mut chi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for tri in &tris[from..to] {
        for p in tri {
            lo = lo.min(*p);
            hi = hi.max(*p);
        }
        let c = (tri[0] + tri[1] + tri[2]) / 3.0;
        clo = clo.min(c);
        chi = chi.max(c);
    }
    #[allow(clippy::cast_possible_truncation)]
    let at = nodes.len() as u32;
    nodes.push(Node {
        lo,
        hi,
        start: 0,
        count: 0,
    });
    if to - from <= LEAF {
        #[allow(clippy::cast_possible_truncation)]
        {
            nodes[at as usize].start = from as u32;
            nodes[at as usize].count = (to - from) as u32;
        }
        return at;
    }
    // Split at the median centroid along the widest spread of centroids:
    // never an empty side, and a tree no deeper than the log of the count.
    let spread = chi - clo;
    let axis = if spread.x >= spread.y && spread.x >= spread.z {
        0
    } else if spread.y >= spread.z {
        1
    } else {
        2
    };
    let mid = from + (to - from) / 2;
    tris[from..to].select_nth_unstable_by(mid - from, |a, b| {
        let ca = a[0][axis] + a[1][axis] + a[2][axis];
        let cb = b[0][axis] + b[1][axis] + b[2][axis];
        ca.total_cmp(&cb)
    });
    build(tris, from, mid, nodes);
    let right = build(tris, mid, to, nodes);
    nodes[at as usize].start = right;
    at
}

/// Whether the ray (origin `o`, reciprocal direction `inv`) meets the box
/// before `far`.
fn slab(o: Vec3, inv: Vec3, lo: Vec3, hi: Vec3, far: f32) -> bool {
    let t0 = (lo - o) * inv;
    let t1 = (hi - o) * inv;
    let near = t0.min(t1).max_element().max(0.0);
    let out = t0.max(t1).min_element().min(far);
    near <= out
}

/// Möller and Trumbore: whether the ray meets the triangle, either face,
/// between `0` and `far`. (Named as the paper names them.)
#[allow(clippy::many_single_char_names)]
fn crosses(o: Vec3, d: Vec3, tri: &[Vec3; 3], far: f32) -> bool {
    let e1 = tri[1] - tri[0];
    let e2 = tri[2] - tri[0];
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return false;
    }
    let f = 1.0 / det;
    let s = o - tri[0];
    let u = f * s.dot(p);
    if !(0.0..=1.0).contains(&u) {
        return false;
    }
    let q = s.cross(e1);
    let v = f * d.dot(q);
    if v < 0.0 || u + v > 1.0 {
        return false;
    }
    let t = f * e2.dot(q);
    t > 0.0 && t <= far
}

/// The art cache this checkout reads: `$ART_CACHE`, or `art/cache` at the
/// workspace root.
fn cache() -> PathBuf {
    std::env::var_os("ART_CACHE").map_or_else(
        || {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("..")
                .join("art")
                .join("cache")
        },
        PathBuf::from,
    )
}

/// The cache's index, id to `.glb`, read once. Empty where there is none.
fn index() -> &'static HashMap<String, String> {
    static INDEX: OnceLock<HashMap<String, String>> = OnceLock::new();
    INDEX.get_or_init(|| {
        std::fs::read_to_string(cache().join("index.toml"))
            .ok()
            .and_then(|text| crate::art::index_glbs(&text).ok())
            .map(|found| found.into_iter().collect())
            .unwrap_or_default()
    })
}

/// **The mesh the game draws for `asset`**, read once and shared; `None`
/// where the cache has no file for it, or the file does not read.
#[must_use]
pub fn of(asset: &str) -> Option<Arc<Mesh>> {
    type Shelf = Mutex<HashMap<String, Option<Arc<Mesh>>>>;
    static SHELF: OnceLock<Shelf> = OnceLock::new();
    let shelf = SHELF.get_or_init(Shelf::default);
    if let Some(known) = shelf.lock().ok()?.get(asset) {
        return known.clone();
    }
    let read = index()
        .get(asset)
        .and_then(|glb| read(&cache().join(glb)))
        .map(Arc::new);
    shelf
        .lock()
        .ok()?
        .entry(asset.to_owned())
        .or_insert(read)
        .clone()
}

/// Whether a node is one the game hides as the scene lands.
fn hidden(name: Option<&str>) -> bool {
    name.is_some_and(|name| crate::prop::is_window_glass(name) || name == crate::look::AIRLOCK_LEAF)
}

/// Every drawn triangle of the `.glb` at `path`, in its own frame.
fn read(path: &std::path::Path) -> Option<Mesh> {
    let bytes = std::fs::read(path).ok()?;
    let gltf = gltf::Gltf::from_slice(&bytes).ok()?;
    let blob = gltf.blob.as_deref();
    let scene = gltf.default_scene().or_else(|| gltf.scenes().next())?;
    let mut tris = Vec::new();
    let mut walk = vec![];
    for node in scene.nodes() {
        walk.push((node, Mat4::IDENTITY));
    }
    while let Some((node, parent)) = walk.pop() {
        if hidden(node.name()) {
            continue;
        }
        let pose = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        if let Some(mesh) = node.mesh() {
            for primitive in mesh.primitives() {
                if primitive.mode() != gltf::mesh::Mode::Triangles {
                    continue;
                }
                let reader = primitive.reader(|buffer| match buffer.source() {
                    gltf::buffer::Source::Bin => blob,
                    gltf::buffer::Source::Uri(_) => None,
                });
                let Some(points) = reader.read_positions() else {
                    continue;
                };
                let points: Vec<Vec3> = points
                    .map(|p| pose.transform_point3(Vec3::from_array(p)))
                    .collect();
                let order: Vec<u32> = reader.read_indices().map_or_else(
                    || {
                        #[allow(clippy::cast_possible_truncation)]
                        (0..points.len() as u32).collect()
                    },
                    |i| i.into_u32().collect(),
                );
                for three in order.as_chunks::<3>().0 {
                    let at = |k: usize| points.get(three[k] as usize).copied();
                    if let (Some(a), Some(b), Some(c)) = (at(0), at(1), at(2)) {
                        tris.push([a, b, c]);
                    }
                }
            }
        }
        for child in node.children() {
            walk.push((child, pose));
        }
    }
    Some(Mesh::new(tris))
}

/// **A placed prop as a solid**: its mesh and the pose that stands it, or
/// its box where there is no mesh.
pub enum Solid {
    /// A box in the parent's frame, `(lo, hi)`.
    Box(Vec3, Vec3),
    /// A mesh, with the box round it in the parent's frame and the
    /// inverse of its pose (parent's frame to the file's).
    Mesh {
        lo: Vec3,
        hi: Vec3,
        to_mesh: Affine3A,
        mesh: Arc<Mesh>,
    },
}

impl Solid {
    /// `prop` as drawn: its mesh where the cache has one, else its box,
    /// else nothing.
    #[must_use]
    pub fn of(prop: &crate::prop::Prop) -> Option<Self> {
        if let Some(mesh) = of(prop.asset)
            && let Some((mlo, mhi)) = mesh.bounds()
        {
            let pose = prop.transform().compute_affine();
            let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
            for corner in 0..8 {
                let pick = |bit: usize, axis: usize| {
                    if corner & bit == 0 {
                        mlo[axis]
                    } else {
                        mhi[axis]
                    }
                };
                let p = pose.transform_point3(Vec3::new(pick(1, 0), pick(2, 1), pick(4, 2)));
                lo = lo.min(p);
                hi = hi.max(p);
            }
            return Some(Self::Mesh {
                lo,
                hi,
                to_mesh: pose.inverse(),
                mesh,
            });
        }
        prop.extent().map(|(lo, hi)| Self::Box(lo, hi))
    }

    /// The box round it, in the parent's frame.
    #[must_use]
    pub const fn bounds(&self) -> (Vec3, Vec3) {
        match self {
            Self::Box(lo, hi) | Self::Mesh { lo, hi, .. } => (*lo, *hi),
        }
    }

    /// Whether the ray from `o` along `d` meets it, anywhere ahead.
    #[must_use]
    pub fn hit(&self, o: Vec3, d: Vec3, inv: Vec3) -> bool {
        let (lo, hi) = self.bounds();
        if !slab(o, inv, lo, hi, f32::INFINITY) {
            return false;
        }
        match self {
            Self::Box(..) => true,
            Self::Mesh { to_mesh, mesh, .. } => mesh.hit(
                to_mesh.transform_point3(o),
                to_mesh.transform_vector3(d),
                f32::INFINITY,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unit cube's twelve triangles.
    fn cube() -> Mesh {
        let c = |i: usize| {
            Vec3::new(
                if i & 1 == 0 { 0.0 } else { 1.0 },
                if i & 2 == 0 { 0.0 } else { 1.0 },
                if i & 4 == 0 { 0.0 } else { 1.0 },
            )
        };
        let quads = [
            [0, 1, 3, 2],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 3, 7, 5],
        ];
        let mut tris = Vec::new();
        for q in quads {
            tris.push([c(q[0]), c(q[1]), c(q[2])]);
            tris.push([c(q[0]), c(q[2]), c(q[3])]);
        }
        // And a ring of small triangles far off, so the tree has depth.
        for k in 0..100 {
            #[allow(clippy::cast_precision_loss)]
            let x = 5.0 + k as f32;
            tris.push([
                Vec3::new(x, 0.0, 0.0),
                Vec3::new(x + 0.1, 0.0, 0.0),
                Vec3::new(x, 0.1, 0.0),
            ]);
        }
        Mesh::new(tris)
    }

    /// The tree finds what is there from either side, and nothing where
    /// nothing is.
    #[test]
    fn a_ray_meets_the_cube_and_misses_beside_it() {
        let m = cube();
        assert!(m.hit(Vec3::new(0.5, 0.5, -2.0), Vec3::Z, f32::INFINITY));
        assert!(m.hit(Vec3::new(0.5, 0.5, 0.5), Vec3::X, f32::INFINITY));
        assert!(!m.hit(Vec3::new(1.5, 0.5, -2.0), Vec3::Z, f32::INFINITY));
        assert!(!m.hit(Vec3::new(0.5, 0.5, -2.0), Vec3::NEG_Z, f32::INFINITY));
        assert!(!m.hit(Vec3::new(0.5, 0.5, -2.0), Vec3::Z, 1.0));
        assert!(m.hit(Vec3::new(50.05, 0.02, -1.0), Vec3::Z, f32::INFINITY));
        assert!(!m.hit(Vec3::new(50.5, 0.02, -1.0), Vec3::Z, f32::INFINITY));
    }

    /// **Every converted mesh this checkout has is read in its own
    /// measured box**: the triangles walked out of a file, node
    /// transforms and all, stand inside the box `art/bounds.toml` says the
    /// mesh fills, and fill most of it on every axis. A node transform
    /// misread here would move every triangle the mesh laws cast at.
    /// (Inside rather than equal: the nodes the game hides are not read,
    /// and the airlock without its leaf is thinner than with it.)
    #[test]
    fn every_mesh_read_stands_in_its_measured_box() {
        let mut wrong = Vec::new();
        for id in index().keys() {
            let (Some(mesh), Some((mid, half))) = (of(id), crate::prop::bounds(id)) else {
                continue;
            };
            let Some((lo, hi)) = mesh.bounds() else {
                continue;
            };
            let give = Vec3::splat(0.01 * half.max_element().max(1.0));
            let outside = lo.cmplt(mid - half - give).any() || hi.cmpgt(mid + half + give).any();
            let thin = ((hi - lo) - (half * 2.0 * 0.6)).cmplt(-give).any();
            if outside || thin {
                wrong.push(format!(
                    "{id}: read {lo:.3}..{hi:.3}, measured {mid:.3}±{half:.3}"
                ));
            }
        }
        wrong.sort();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
