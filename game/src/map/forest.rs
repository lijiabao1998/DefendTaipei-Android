//! The Web's park trees (`trees.ts`, `parkKind`, `Forest.park`) for the parks
//! and the woods of the outer tiles: 榕樹 with its buttressed foot and aerial
//! roots, 樟樹, 大王椰子, 茄苳, 欒樹 (some in yellow flower), 小葉欖仁 in flat
//! tiers, 黑板樹 in whorls, and shrubs. Each kind is built once, as the Web
//! builds one geometry per kind, and copied into a tile's mesh at its place,
//! turn, size and tint. A crown is many small lumpy clumps of leaves over a dark
//! heart, lit on top and dark beneath; the clumps here are the Web's 20-sided
//! ones (`IcosahedronGeometry(r, 0)`), so a wood of eighty trees to a tile stays
//! within what a phone draws.
use super::{Mat, Parts};
use crate::geom::{self, MeshBuf};
use bevy::math::{Mat4, Vec2, Vec3};
use std::{collections::HashMap, f32::consts::TAU, sync::LazyLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Luan,
    LuanY,
    Camphor,
    Banyan,
    Bishop,
    Board,
    Termin,
    Palm,
    Shrub,
}
const KINDS: [Kind; 9] = [
    Kind::Luan,
    Kind::LuanY,
    Kind::Camphor,
    Kind::Banyan,
    Kind::Bishop,
    Kind::Board,
    Kind::Termin,
    Kind::Palm,
    Kind::Shrub,
];

/// trees.ts `parkKind`: the mix of 青年公園, 華江 and 艋舺公園.
pub fn park_kind(r: &mut impl FnMut() -> f32) -> Kind {
    match r() {
        v if v < 0.22 => Kind::Banyan,
        v if v < 0.42 => Kind::Camphor,
        v if v < 0.54 => Kind::Palm,
        v if v < 0.68 => Kind::Bishop,
        v if v < 0.82 => {
            if r() < 0.6 {
                Kind::LuanY
            } else {
                Kind::Luan
            }
        }
        v if v < 0.91 => Kind::Termin,
        _ => Kind::Board,
    }
}

/// `Forest.park`: a park tree at `p`, drawing its kind, turn, size and tint
/// from `r` in the Web's order. Returns the kind.
pub fn park(out: &mut Parts, p: Vec2, r: &mut impl FnMut() -> f32) -> Kind {
    let k = park_kind(r);
    // the Web's own 6.28, not 2π: it decides how each tree is turned
    #[allow(clippy::approx_constant)]
    let turn = r() * 6.28;
    let size = if k == Kind::Banyan {
        1. + r() * 0.5
    } else {
        0.85 + r() * 0.35
    };
    let tint = 0.85 + r() * 0.25;
    put(out, k, p, turn, size, tint);
    k
}

/// `forest.add('shrub', …)` as a wood plants it.
pub fn shrub(out: &mut Parts, p: Vec2, r: &mut impl FnMut() -> f32) {
    let turn = r() * 6.;
    let size = 0.9 + r() * 0.8;
    let tint = 0.8 + r() * 0.3;
    put(out, Kind::Shrub, p, turn, size, tint);
}

/// One tree of `kind`, standing at `p`, turned and scaled, its colours times `tint`.
pub fn put(out: &mut Parts, kind: Kind, p: Vec2, turn: f32, size: f32, tint: f32) {
    let shape = &SHAPES[kind as usize];
    let t =
        geom::at(p.x, 0., p.y) * Mat4::from_rotation_y(turn) * Mat4::from_scale(Vec3::splat(size));
    let c = [tint, tint, tint, 1.];
    if !shape.bark.pos.is_empty() {
        out.add(Mat::VCol, &shape.bark, t, c);
    }
    out.add(Mat::Foliage, &shape.leaves, t, c);
}

/// How many vertices one tree of `kind` adds (for the budget test).
pub fn vertices(kind: Kind) -> usize {
    let s = &SHAPES[kind as usize];
    s.bark.vcount() + s.leaves.vcount()
}

struct Shape {
    bark: MeshBuf,
    leaves: MeshBuf,
}

static SHAPES: LazyLock<Vec<Shape>> = LazyLock::new(|| KINDS.iter().map(|&k| build(k)).collect());

/// trees.ts `hash3`.
fn hash3(a: f32, b: f32, c: f32) -> f32 {
    let v = (a * 127.1 + b * 311.7 + c * 74.7).sin() * 43_758.547;
    v - v.floor()
}

/// An icosahedron of radius 1, cut `d` times (three's `IcosahedronGeometry`).
fn ico(d: u32) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let t = (1. + 5f32.sqrt()) / 2.;
    let mut v: Vec<Vec3> = [
        [-1., t, 0.],
        [1., t, 0.],
        [-1., -t, 0.],
        [1., -t, 0.],
        [0., -1., t],
        [0., 1., t],
        [0., -1., -t],
        [0., 1., -t],
        [t, 0., -1.],
        [t, 0., 1.],
        [-t, 0., -1.],
        [-t, 0., 1.],
    ]
    .iter()
    .map(|&p| Vec3::from_array(p).normalize())
    .collect();
    let mut f: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..d {
        let mut mid = HashMap::new();
        let mut split = |a: u32, b: u32, v: &mut Vec<Vec3>| {
            *mid.entry((a.min(b), a.max(b))).or_insert_with(|| {
                v.push(((v[a as usize] + v[b as usize]) * 0.5).normalize());
                v.len() as u32 - 1
            })
        };
        let mut next = Vec::with_capacity(f.len() * 4);
        for [a, b, c] in f {
            let (ab, bc, ca) = (
                split(a, b, &mut v),
                split(b, c, &mut v),
                split(c, a, &mut v),
            );
            next.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        f = next;
    }
    (v, f)
}

/// trees.ts `leaves`: a lumpy ball of leaves, lit on top and dark beneath, each
/// corner a little different.
fn leaves(out: &mut MeshBuf, r: f32, at: Vec3, sy: f32, col: u32, d: u32, lump: f32) {
    let (unit, faces) = ico(d);
    let base = geom::hex(col);
    let first = out.pos.len() as u32;
    let mut pos = Vec::with_capacity(unit.len());
    for (i, u) in unit.iter().enumerate() {
        let v = *u * r;
        let k = hash3(
            (v.x * 40. + at.x * 3.).round(),
            (v.y * 40. + at.y * 3.).round(),
            (v.z * 40. + at.z * 3.).round(),
        );
        let m = 1. + (k - 0.5) * 2. * lump;
        let p = Vec3::new(v.x * m, v.y * m * sy, v.z * m);
        let up = (p.y / (r * sy) + 1.) / 2.;
        let f = (0.66 + 0.42 * up.clamp(0., 1.))
            * (0.93 + 0.14 * hash3(i as f32, at.x * 7. + 1., at.y * 7. + 2.));
        pos.push(p);
        out.pos.push((p + at).into());
        out.uv.push([0., 0.]);
        out.col.push([base[0] * f, base[1] * f, base[2] * f, 1.]);
    }
    let mut nrm = vec![Vec3::ZERO; pos.len()];
    for [a, b, c] in &faces {
        let (pa, pb, pc) = (pos[*a as usize], pos[*b as usize], pos[*c as usize]);
        let n = (pb - pa).cross(pc - pa);
        for i in [a, b, c] {
            nrm[*i as usize] += n;
        }
    }
    out.nrm
        .extend(nrm.iter().map(|n| n.normalize_or_zero().to_array()));
    out.idx
        .extend(faces.iter().flat_map(|f| f.map(|i| first + i)));
}

/// trees.ts `crown`: a dark heart and many small clumps spread over it, lighter
/// towards the top.
fn crown(out: &mut MeshBuf, c: Vec3, rr: f32, sy: f32, n: usize, col: u32) {
    let dark = geom::scale_col(geom::hex(col), 0.62);
    let mut heart = MeshBuf::default();
    leaves(
        &mut heart,
        rr * 0.74,
        c - Vec3::Y * rr * sy * 0.08,
        sy,
        0xffffff,
        0,
        0.18,
    );
    out.add(&heart, Mat4::IDENTITY, dark);
    let base = geom::hex(col);
    for k in 0..n {
        let t = (k as f32 + 0.5) / n as f32;
        let h = 1. - 1.55 * t;
        let ring = (1. - h * h).max(0.).sqrt();
        let a = k as f32 * 2.39996 + c.x;
        let r = rr * (0.34 + 0.15 * hash3(k as f32, c.x + 1., c.y + 2.));
        let shade = 0.9 + 0.22 * hash3(k as f32, c.z + 3., 5.) + 0.06 * h;
        let mut clump = MeshBuf::default();
        leaves(
            &mut clump,
            r,
            Vec3::new(
                c.x + a.cos() * ring * rr * 0.74,
                c.y + h * rr * sy * 0.74,
                c.z + a.sin() * ring * rr * 0.74,
            ),
            0.8,
            0xffffff,
            0,
            0.3,
        );
        out.add(&clump, Mat4::IDENTITY, geom::scale_col(base, shade));
    }
}

/// A limb, open at both ends: `r0` at its foot, `r1` at its top, centred.
fn limb(out: &mut MeshBuf, r0: f32, r1: f32, h: f32, seg: usize, t: Mat4, col: u32) {
    out.add(
        &geom::cylinder_ex(r1, r0, h, seg, true, 0., TAU),
        t,
        geom::hex(col),
    );
}

/// trees.ts `frond`: a long leaf as two quads bending at the middle, seen from
/// both sides.
fn frond(out: &mut MeshBuf, l: f32, w: f32, a: f32, y: f32, rise: f32, droop: f32, col: u32) {
    let m = Vec3::new(a.cos(), 0., a.sin()) * l * 0.5;
    let side = Vec3::new(-a.sin(), 0., a.cos()) * w * 0.5;
    let c = geom::hex(col);
    let quad = |out: &mut MeshBuf, p0: Vec3, p1: Vec3, s0: f32, s1: f32| {
        let v = [
            p0 - side * s0,
            p1 - side * s1,
            p0 + side * s0,
            p1 + side * s1,
        ];
        let n = (v[1] - v[0]).cross(v[2] - v[0]).normalize_or_zero();
        for (normal, order) in [(n, [0, 1, 2, 2, 1, 3]), (-n, [0, 2, 1, 2, 3, 1])] {
            let first = out.pos.len() as u32;
            for p in v {
                out.pos.push(p.into());
                out.nrm.push(normal.into());
                out.uv.push([0., 0.]);
                out.col.push(c);
            }
            out.idx.extend(order.map(|i| first + i));
        }
    };
    let mid = Vec3::new(m.x, y + rise, m.z);
    quad(out, Vec3::new(0., y, 0.), mid, 0.5, 1.);
    quad(
        out,
        mid,
        Vec3::new(m.x * 2., y + rise - droop, m.z * 2.),
        1.,
        0.12,
    );
}

fn up(y: f32) -> Mat4 {
    geom::at(0., y, 0.)
}
/// three's `.rotateZ(z).rotateY(yaw).translate(x, y, w)`.
fn bent(z: f32, yaw: f32, x: f32, y: f32, w: f32) -> Mat4 {
    geom::at(x, y, w) * Mat4::from_rotation_y(yaw) * Mat4::from_rotation_z(z)
}

const BARK: u32 = 0x5e5040;
const GREY: u32 = 0x77706a;

fn build(kind: Kind) -> Shape {
    let (mut bark, mut fol) = (MeshBuf::default(), MeshBuf::default());
    let b = &mut bark;
    let f = &mut fol;
    match kind {
        Kind::Luan | Kind::LuanY => {
            limb(b, 0.21, 0.14, 3., 5, up(1.5), BARK);
            limb(b, 0.11, 0.06, 1.8, 5, bent(0.5, 0., 0.45, 3.4, 0.), BARK);
            limb(b, 0.1, 0.06, 1.7, 5, bent(-0.55, 0., -0.45, 3.5, 0.1), BARK);
            crown(f, Vec3::new(0., 4.75, 0.), 2.3, 0.8, 12, 0x4f8034);
            if kind == Kind::LuanY {
                // 台灣欒樹 in its autumn yellow
                for k in 0..8 {
                    let a = k as f32 * 2.4;
                    let y = 5.3 + (k % 3) as f32 * 0.3;
                    let at = Vec3::new(a.cos() * 1.35, y, a.sin() * 1.35);
                    leaves(f, 0.55, at, 0.55, 0xd9b52e, 0, 0.3);
                }
            }
        }
        Kind::Camphor => {
            limb(b, 0.32, 0.22, 2.6, 5, up(1.3), 0x4e4236);
            limb(
                b,
                0.18,
                0.1,
                2.2,
                5,
                bent(0.42, 0., 0.45, 3.2, 0.),
                0x4e4236,
            );
            limb(
                b,
                0.18,
                0.1,
                2.2,
                5,
                bent(-0.42, 0., -0.45, 3.2, 0.),
                0x4e4236,
            );
            crown(f, Vec3::new(0., 5., 0.), 3., 0.74, 16, 0x668c38);
        }
        Kind::Banyan => {
            limb(b, 0.75, 0.46, 3.4, 8, up(1.7), GREY);
            // the buttressed foot of an old one
            for a in [0.3, 1.9, 3.6, 5.2] {
                limb(b, 0.3, 0.1, 1.4, 4, bent(0.7, a, 0., 0.45, 0.), GREY);
            }
            for a in [0.6, 2.6, 4.4] {
                limb(b, 0.24, 0.13, 3.2, 5, bent(0.85, a, 0., 3.8, 0.), GREY);
            }
            crown(f, Vec3::new(0., 5.5, 0.), 5.8, 0.34, 30, 0x31602c);
            // aerial roots hanging from the limbs; a few reach the ground as pillar roots
            for k in 0..18 {
                let a = k as f32 * 2.39;
                let r = 1.2 + (k % 5) as f32 * 0.62;
                let l = if k % 5 == 0 {
                    4.5
                } else {
                    1.3 + (k % 3) as f32 * 0.7
                };
                limb(
                    b,
                    0.06,
                    0.04,
                    l,
                    3,
                    geom::at(a.cos() * r, 4.5 - l / 2., a.sin() * r),
                    0x5d544a,
                );
            }
        }
        Kind::Bishop => {
            limb(b, 0.34, 0.24, 2.7, 5, up(1.35), 0x7a4a34);
            crown(f, Vec3::new(0., 4.5, 0.), 2.5, 0.84, 12, 0x2f5f2c);
        }
        Kind::Board => {
            // 黑板樹: a straight grey trunk with whorls of flat branches
            limb(b, 0.25, 0.1, 9.5, 5, up(4.75), 0x8a857c);
            for (y, r) in [(3.6, 2.5), (5.5, 2.1), (7.2, 1.6), (8.8, 1.05)] {
                for k in 0..3 {
                    let a = k as f32 * 2.094 + y;
                    let at = Vec3::new(a.cos() * r * 0.42, y, a.sin() * r * 0.42);
                    leaves(f, r * 0.72, at, 0.28, 0x2f6230, 0, 0.3);
                }
            }
            leaves(f, 0.7, Vec3::new(0., 9.8, 0.), 0.8, 0x356a32, 0, 0.3);
        }
        Kind::Termin => {
            // 小葉欖仁: a thin trunk and flat tiers, airy
            limb(b, 0.16, 0.07, 7.2, 5, up(3.6), 0x6e6256);
            for (y, r) in [(2.7, 2.35), (4., 1.95), (5.2, 1.45), (6.3, 0.95)] {
                for k in 0..2 {
                    // the Web's own 3.14, not π
                    #[allow(clippy::approx_constant)]
                    let a = k as f32 * 3.14 + y * 1.7;
                    let at = Vec3::new(a.cos() * r * 0.3, y, a.sin() * r * 0.3);
                    leaves(f, r * 0.82, at, 0.17, 0x8bb24c, 0, 0.26);
                }
            }
            leaves(f, 0.42, Vec3::new(0., 7.2, 0.), 0.5, 0x94bb54, 0, 0.3);
        }
        Kind::Palm => {
            // 大王椰子: a tall grey column, a green crownshaft, drooping fronds
            limb(b, 0.31, 0.26, 10., 8, up(5.), 0xb4b0a6);
            leaves(b, 0.42, Vec3::new(0., 4., 0.), 1.4, 0xb4b0a6, 0, 0.);
            limb(b, 0.28, 0.2, 2., 8, up(11.), 0x5f8a3a);
            for k in 0..14 {
                let a = k as f32 / 14. * TAU + (k % 2) as f32 * 0.1;
                let col = if k % 2 == 1 { 0x3f7a30 } else { 0x4a8a38 };
                let rise = 0.5 - (k % 2) as f32 * 0.5;
                frond(f, 3.9 - (k % 3) as f32 * 0.3, 0.8, a, 12., rise, 2.1, col);
            }
        }
        Kind::Shrub => {
            leaves(f, 0.72, Vec3::new(0., 0.45, 0.), 0.72, 0x3b6d2f, 1, 0.26);
            leaves(f, 0.5, Vec3::new(0.6, 0.35, 0.2), 0.72, 0x4a7d36, 0, 0.3);
        }
    }
    Shape { bark, leaves: fol }
}

/// trees.ts `TRUNK_R`: how thick a trunk is at the foot.
pub fn trunk(kind: Kind) -> f32 {
    match kind {
        Kind::Luan | Kind::LuanY => 0.2,
        Kind::Camphor => 0.3,
        Kind::Banyan => 0.75,
        Kind::Bishop => 0.32,
        Kind::Board => 0.24,
        Kind::Termin => 0.15,
        Kind::Palm => 0.3,
        Kind::Shrub => 0.,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_leaves_and_a_trunk_on_the_ground() {
        for k in KINDS {
            let s = &SHAPES[k as usize];
            assert!(!s.leaves.pos.is_empty(), "{k:?}");
            assert_eq!(s.leaves.pos.len(), s.leaves.nrm.len());
            assert_eq!(s.leaves.pos.len(), s.leaves.col.len());
            assert!(
                s.leaves
                    .idx
                    .iter()
                    .all(|&i| (i as usize) < s.leaves.pos.len())
            );
            if k != Kind::Shrub {
                // a trunk reaches the ground (a 榕樹's buttresses a little into it)
                let low = s.bark.pos.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
                assert!((-0.3..0.01).contains(&low), "{k:?} {low}");
                assert!(trunk(k) > 0.);
            }
            // a phone-sized tree: the 榕樹 is the biggest
            assert!(
                vertices(k) <= vertices(Kind::Banyan) && vertices(k) < 1200,
                "{k:?} {}",
                vertices(k)
            );
        }
        // the 榕樹's crown is wide and flat, the 黑板樹 tall
        let extent = |k: Kind, axis: usize| {
            let p = &SHAPES[k as usize].leaves.pos;
            let (lo, hi) = p.iter().fold((f32::MAX, f32::MIN), |(lo, hi), v| {
                (lo.min(v[axis]), hi.max(v[axis]))
            });
            hi - lo
        };
        assert!(extent(Kind::Banyan, 0) > 1.4 * extent(Kind::Banyan, 1));
        assert!(extent(Kind::Board, 1) > 6.);
    }

    #[test]
    fn the_park_mix_follows_the_web() {
        // a stream that answers 0.5 everywhere: 0.5 < 0.54 is a 大王椰子
        let mut half = || 0.5;
        assert_eq!(park_kind(&mut half), Kind::Palm);
        let mut seq = [0.75, 0.3].into_iter();
        assert_eq!(park_kind(&mut || seq.next().unwrap()), Kind::LuanY);
        let mut draws = 0;
        let mut count = || {
            draws += 1;
            0.1
        };
        assert_eq!(
            park(&mut Parts::default(), Vec2::ZERO, &mut count),
            Kind::Banyan
        );
        // kind, turn, size, tint
        assert_eq!(draws, 4);
    }
}
