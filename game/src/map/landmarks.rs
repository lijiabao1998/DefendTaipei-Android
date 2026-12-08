//! v24.17 two more landmarks to walk into (Web `src/map/landmarks.ts`, placed by
//! `src/map/district.ts`), built from photographs:
//!
//! - **西門紅樓**: an octagon of red brick banded with white stone, arched windows and a
//!   steep slate cap with dormers, joined to a long cross-shaped hall of craft stalls; a
//!   tea room under the octagon.
//! - **剝皮寮**: nine old shop-houses behind a brick arcade (亭仔腳), each a room of its
//!   own that opens to the lane behind. Shop names are invented or generic.
//!
//! Like the walk-in temple they are runtime overlays on the planned city: the core
//! buildings under them stay in [`WorldData`] unchanged and are listed in
//! [`WorldData::replaced`] (see [`replaced_ids`]); the street lamps, trees and wrecks
//! planned on their footprints are not drawn and do not collide ([`hides`]). Walls
//! become dynamic colliders (`Obstacles` group 6). Walking in, or standing behind one
//! from the camera's side, lowers its walls and lifts its roof.
//!
//! Local coordinates follow the Web: origin at the landmark, +X east, +Z south.

use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, FRAC_PI_8, PI, TAU};

use super::collide::DynamicCollider;
use super::data::WorldData;
use crate::geom::{self, MeshBuf, cuboid, cylinder, cylinder_ex, hex, place, sphere, torus, trs};

const WHITE: u32 = 0xe6decb;
const STONE: u32 = 0x8f8b82;
const GLASS: u32 = 0x232a30;
const WOOD: u32 = 0x5a3320;
const FLOOR: u32 = 0xa5825e;
const SLATE: u32 = 0x4a4f55;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    RedHouse,
    Bopiliao,
}

/// One landmark: where it stands, what it clears, and where its roof is cut.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub kind: Kind,
    pub origin: Vec2,
    /// Footprint `[x0, z0, x1, z1]` in local coordinates (`District.rects`).
    pub footprint: [f32; 4],
    /// Extra areas whose planned buildings are not placed (`District.squares`).
    pub squares: &'static [[f32; 4]],
    /// The cut box `[x0, x1, z0, z1]` (`walk.ub`): inside it the roof comes off.
    pub cut: [f32; 4],
}

/// Web `ix.landmarks` (district index) with `rects`, `squares` and `walk.ub`.
pub const SITES: [Site; 2] = [
    Site {
        kind: Kind::RedHouse,
        origin: Vec2::new(353.0, -121.0),
        footprint: [-26.0, -12.0, 42.0, 12.0],
        squares: &[],
        cut: [-20.0, 42.5, -13.0, 13.0],
    },
    Site {
        kind: Kind::Bopiliao,
        origin: Vec2::new(-160.0, 445.0),
        footprint: [-27.0, -5.0, 27.0, 5.0],
        // the street in front of the arcade and the lane behind the last units
        squares: &[[-20.0, 0.0, 12.0, 30.0], [20.0, -14.0, 34.0, -4.0]],
        cut: [-27.4, 27.4, -5.5, 5.6],
    },
];

fn in_rect(l: Vec2, r: [f32; 4], grow: f32) -> bool {
    l.x > r[0] - grow && l.x < r[2] + grow && l.y > r[1] - grow && l.y < r[3] + grow
}

/// A planned core building whose centre lies on a landmark or its squares is not placed.
pub fn clears_building(c: Vec2) -> bool {
    SITES.iter().any(|s| {
        let l = c - s.origin;
        in_rect(l, s.footprint, 0.0) || s.squares.iter().any(|r| in_rect(l, *r, 0.0))
    })
}

/// No street lamp, tree or wreck inside a landmark (`District.keepOut`).
pub fn keep_out(p: Vec2) -> bool {
    SITES
        .iter()
        .any(|s| in_rect(p - s.origin, s.footprint, 1.2))
}

/// A planned street object (prop, wreck, ownerless cover) that a walk-in landmark,
/// the temple square or the 華西街 arcade has taken the place of.
pub fn hides(p: Vec2) -> bool {
    solid(p) || super::huaxi::on_walkway(p)
}

/// Inside a walk-in landmark's walls or on the temple square: nobody walks a
/// planned route through here (the 華西街 arcade is open to walk down).
fn solid(p: Vec2) -> bool {
    keep_out(p) || super::temple::keep_out(p)
}

/// Every planned building a walk-in landmark (the temple included) stands on, sorted.
/// Computed after all planning, so nothing planned can depend on it.
pub fn replaced_ids(w: &WorldData) -> Vec<u32> {
    let mut ids: Vec<u32> = w
        .blds
        .iter()
        .filter(|b| super::temple::clears_building(b.c) || clears_building(b.c))
        .map(|b| b.id)
        .collect();
    ids.sort_unstable();
    ids
}

/// Red House octagon centre and radius (local).
const OX: f32 = 30.0;
const R: f32 = 11.4;

/// Under a landmark's roof (`walk.roofAt`): no rain, and cover from the sky.
pub fn under_roof(p: Vec2) -> bool {
    SITES.iter().any(|s| {
        let l = p - s.origin;
        match s.kind {
            Kind::RedHouse => {
                Vec2::new(l.x - OX, l.y).length() < R
                    || (l.x.abs() <= 19.0 && l.y.abs() <= 8.0)
                    || (l.x.abs() <= 4.0 && l.y.abs() <= 12.0)
            }
            Kind::Bopiliao => l.x.abs() <= 27.0 && (-5.0..=5.0).contains(&l.y),
        }
    })
}

/// Inside a landmark's cut box: its walls come down and its roof comes off.
pub fn inside(site: &Site, p: Vec2) -> bool {
    let l = p - site.origin;
    let c = site.cut;
    l.x >= c[0] && l.x <= c[1] && l.y >= c[2] && l.y <= c[3]
}

/// The landmark stands between the camera (which sits at +x +z) and the player, by
/// the core cutaway's rule taken from the nearest point of its footprint.
fn hides_player(site: &Site, p: Vec2) -> bool {
    let f = site.footprint;
    let lo = site.origin + Vec2::new(f[0], f[1]);
    let hi = site.origin + Vec2::new(f[2], f[3]);
    let d = p.clamp(lo, hi) - p;
    d.x + d.y > -4.0 && d.x + d.y < 30.0 && (d.x - d.y).abs() < 22.0 && d.length() < 40.0
}

/// A planned walking route (a patrol along a road) cut short before it would walk
/// into a landmark: it keeps its start, so the walker keeps its area.
pub fn clear_route(route: Vec<Vec2>) -> Vec<Vec2> {
    let Some(&first) = route.first() else {
        return route;
    };
    if solid(first) {
        return route;
    }
    let mut out = vec![first];
    for ab in route.windows(2) {
        let steps = (ab[0].distance(ab[1]) / 0.5).ceil().max(1.0) as usize;
        if (1..=steps).any(|k| solid(ab[0].lerp(ab[1], k as f32 / steps as f32))) {
            break;
        }
        out.push(ab[1]);
    }
    out
}

// --------------------------------------------------------------------- searchables

/// A searchable stall or shop (world position) with its fixed stock.
#[derive(Clone, Debug)]
pub struct LandCont {
    pub id: String,
    pub p: Vec2,
    pub label_zh: &'static str,
    pub label_en: &'static str,
    pub items: &'static [(&'static str, u32)],
}

const CRAFT: [&[(&str, u32)]; 6] = [
    &[("cloth", 2), ("tissue", 1)],
    &[("snack", 2), ("tea", 1)],
    &[("pineapple", 2), ("coffee", 1)],
    &[("battery", 1), ("cloth", 1)],
    &[("tissue", 2), ("milktea", 1)],
    &[("snack", 1), ("sport", 1), ("cig", 1)],
];
const TEA: &[(&str, u32)] = &[("tea", 2), ("coffee", 2), ("pineapple", 2), ("milktea", 1)];

/// 剝皮寮's shops: sign, English label, board and letter colours (the atlas), stock.
const OLD_SHOPS: [(&str, &str, &[(&str, u32)]); 9] = [
    (
        "中藥行",
        "Herbal medicine shop",
        &[("pill", 2), ("bandage", 1), ("tea", 1)],
    ),
    (
        "老旅社",
        "Old inn",
        &[("cloth", 2), ("water", 1), ("tissue", 2)],
    ),
    (
        "鹹粥",
        "Savoury congee",
        &[("bento", 1), ("cookedrice", 1), ("egg", 1)],
    ),
    (
        "柑仔店",
        "Corner store",
        &[("can", 1), ("noodle", 2), ("cig", 2), ("battery", 1)],
    ),
    ("碾米行", "Rice mill", &[("rawrice", 3), ("rice", 1)]),
    (
        "理髮廳",
        "Barber shop",
        &[("tissue", 2), ("cloth", 1), ("water", 1)],
    ),
    ("舊書店", "Old bookshop", &[("battery", 1), ("snack", 1)]),
    ("布行", "Fabric shop", &[("cloth", 3), ("bandage", 1)]),
    (
        "雜貨",
        "Sundries",
        &[("mantou", 2), ("water", 2), ("cig", 1)],
    ),
];

/// Red House stall positions (local), in the Web's order.
fn red_stalls() -> impl Iterator<Item = (usize, f32, f32)> {
    [-1.0_f32, 1.0]
        .into_iter()
        .flat_map(|s| {
            [-15.5_f32, -10.5, 10.5, 15.5]
                .into_iter()
                .map(move |x| (s, x))
        })
        .enumerate()
        .map(|(ci, (s, x))| (ci, x, s))
}

/// Everything that can be searched in the two landmarks, in world coordinates.
pub fn containers() -> Vec<LandCont> {
    let mut out = Vec::new();
    for site in &SITES {
        match site.kind {
            Kind::RedHouse => {
                for (ci, x, s) in red_stalls() {
                    out.push(LandCont {
                        id: format!("lmk_r{ci}"),
                        p: site.origin + Vec2::new(x, s * 6.3 - s * 1.2),
                        label_zh: "文創小店",
                        label_en: "Craft stall",
                        items: CRAFT[ci % CRAFT.len()],
                    });
                }
                out.push(LandCont {
                    id: "lmk_rt".into(),
                    p: site.origin + Vec2::new(OX + 3.1, 0.2),
                    label_zh: "紅樓茶坊",
                    label_en: "Red House tea room",
                    items: TEA,
                });
            }
            Kind::Bopiliao => {
                for (i, (zh, en, items)) in OLD_SHOPS.iter().enumerate() {
                    out.push(LandCont {
                        id: format!("lmk_b{i}"),
                        p: site.origin + Vec2::new(i as f32 * 6.0 - 24.0, -0.5),
                        label_zh: zh,
                        label_en: en,
                        items,
                    });
                }
            }
        }
    }
    out
}

/// The stock of a landmark stall or shop (it does not reroll).
pub fn fixed_loot(id: &str) -> Option<&'static [(&'static str, u32)]> {
    if id == "lmk_rt" {
        return Some(TEA);
    }
    if let Some(n) = id.strip_prefix("lmk_r") {
        let n: usize = n.parse().ok()?;
        return (n < 8).then(|| CRAFT[n % CRAFT.len()]);
    }
    if let Some(n) = id.strip_prefix("lmk_b") {
        let n: usize = n.parse().ok()?;
        return OLD_SHOPS.get(n).map(|s| s.2);
    }
    None
}

// ------------------------------------------------------------------------ geometry

/// The merged parts of one landmark, in local coordinates.
#[derive(Default)]
pub struct Parts {
    /// Brick-textured walls (vertex colour multiplies the texture).
    pub brick: MeshBuf,
    /// Bands, trim, floors, glass (vertex coloured).
    pub plain: MeshBuf,
    /// Slate roofs (textured).
    pub slate: MeshBuf,
    /// Counters, stalls and stock (vertex coloured).
    pub props: MeshBuf,
    /// Shop signs (atlas).
    pub signs: MeshBuf,
    /// Collision segments (local).
    pub segs: Vec<(Vec2, Vec2)>,
}

/// three `scaleUV`: the cloth of a box scaled so bricks keep one size on every wall.
fn scale_uv(mut g: MeshBuf, w: f32, h: f32, d: f32, m: f32) -> MeshBuf {
    let faces = [(d, h), (d, h), (w, d), (w, d), (w, h), (w, h)];
    for (f, (fu, fv)) in faces.iter().enumerate() {
        for i in 0..4 {
            let uv = &mut g.uv[f * 4 + i];
            *uv = [uv[0] * fu / m, uv[1] * fv / m];
        }
    }
    g
}

/// Flat-shaded triangles (three non-indexed geometry with `computeVertexNormals`).
fn triangles(pos: &[[f32; 3]], uv: &[[f32; 2]]) -> MeshBuf {
    let mut m = MeshBuf::default();
    for (t, tuv) in pos.chunks(3).zip(uv.chunks(3)) {
        let (a, b, c) = (Vec3::from(t[0]), Vec3::from(t[1]), Vec3::from(t[2]));
        let n: [f32; 3] = (b - a).cross(c - a).normalize_or_zero().into();
        for k in 0..3 {
            let i = m.pos.len() as u32;
            m.pos.push(t[k]);
            m.nrm.push(n);
            m.uv.push(tuv[k]);
            m.col.push([1.0; 4]);
            m.idx.push(i);
        }
    }
    m
}

/// three `CircleGeometry(r, seg, 0, PI)`: a half disc in XY facing +Z.
fn half_disc(r: f32, seg: usize) -> MeshBuf {
    let mut m = MeshBuf::default();
    let n = [0.0, 0.0, 1.0];
    m.pos.push([0.0; 3]);
    m.nrm.push(n);
    m.uv.push([0.5, 0.5]);
    m.col.push([1.0; 4]);
    for i in 0..=seg {
        let a = PI * i as f32 / seg as f32;
        let (x, y) = (a.cos() * r, a.sin() * r);
        m.pos.push([x, y, 0.0]);
        m.nrm.push(n);
        m.uv.push([(x / r + 1.0) / 2.0, (y / r + 1.0) / 2.0]);
        m.col.push([1.0; 4]);
    }
    for i in 1..=seg as u32 {
        m.idx.extend_from_slice(&[i, i + 1, 0]);
    }
    m
}

impl Parts {
    fn plain_box(&mut self, size: [f32; 3], at: [f32; 3], c: u32, ry: f32) {
        self.plain.add(
            &cuboid(size[0], size[1], size[2]),
            place(at[0], at[1], at[2], ry),
            hex(c),
        );
    }

    fn prop_box(&mut self, size: [f32; 3], at: [f32; 3], c: u32) {
        self.props.add(
            &cuboid(size[0], size[1], size[2]),
            geom::at(at[0], at[1], at[2]),
            hex(c),
        );
    }

    /// A brick box `w × h × d` placed by `t`, its cloth scaled to the brick size.
    fn brick_box(&mut self, w: f32, h: f32, d: f32, t: Mat4) {
        self.brick
            .add(&scale_uv(cuboid(w, h, d), w, h, d, 1.6), t, [1.0; 4]);
    }

    fn seg(&mut self, ax: f32, az: f32, bx: f32, bz: f32) {
        self.segs.push((Vec2::new(ax, az), Vec2::new(bx, bz)));
    }

    /// `brickRun`: a brick wall from a to b with its white bands, coping and stone base.
    fn brick_run(&mut self, ax: f32, az: f32, bx: f32, bz: f32, h: f32, bands: &[f32]) {
        let l = (bx - ax).hypot(bz - az);
        if l < 0.05 {
            return;
        }
        let ry = (-(bz - az)).atan2(bx - ax);
        let (mx, mz) = ((ax + bx) / 2.0, (az + bz) / 2.0);
        self.brick_box(l, h, 0.42, place(mx, h / 2.0, mz, ry));
        for &y in bands {
            if y < h {
                self.plain_box([l + 0.02, 0.24, 0.5], [mx, y, mz], WHITE, ry);
            }
        }
        self.plain_box([l + 0.04, 0.3, 0.56], [mx, h, mz], WHITE, ry);
        self.plain_box([l + 0.02, 0.5, 0.5], [mx, 0.25, mz], STONE, ry);
    }

    /// `archWindow`: dark glass, a white arch and a sill, on both faces of a wall.
    fn arch_window(&mut self, x: f32, z: f32, ry: f32, y: f32, w: f32, h: f32) {
        let (nx, nz) = (ry.sin() * 0.23, ry.cos() * 0.23);
        for s in [1.0_f32, -1.0] {
            let (px, pz) = (x + nx * s, z + nz * s);
            self.plain_box([w, h, 0.05], [px, y, pz], GLASS, ry);
            self.plain.add(
                &torus(w / 2.0, 0.09, 4, 10, PI),
                place(px, y + h / 2.0, pz, ry),
                hex(WHITE),
            );
            let cap_ry = if s > 0.0 { ry } else { ry + PI };
            self.plain.add(
                &half_disc(w / 2.0, 10),
                place(px + nx * s * 0.1, y + h / 2.0, pz + nz * s * 0.1, cap_ry),
                hex(GLASS),
            );
            self.plain_box(
                [w + 0.24, 0.1, 0.12],
                [px, y - h / 2.0 - 0.04, pz],
                WHITE,
                ry,
            );
        }
    }

    /// `gable`: a pitched slate roof with its ridge along x (along z with `rot`),
    /// a white ridge and brick end walls.
    #[allow(clippy::too_many_arguments)]
    fn gable(&mut self, x: f32, z: f32, w: f32, d: f32, y: f32, h: f32, rot: bool) {
        let (hw, hd) = (w / 2.0, d / 2.0);
        let pos = [
            [-hw, y, hd],
            [hw, y, hd],
            [hw, y + h, 0.0],
            [-hw, y, hd],
            [hw, y + h, 0.0],
            [-hw, y + h, 0.0],
            [hw, y, -hd],
            [-hw, y, -hd],
            [-hw, y + h, 0.0],
            [hw, y, -hd],
            [-hw, y + h, 0.0],
            [hw, y + h, 0.0],
        ];
        let slope = hd.hypot(h);
        let k = 1.0 / 2.2;
        let uv = [
            [0.0, 0.0],
            [w, 0.0],
            [w, slope],
            [0.0, 0.0],
            [w, slope],
            [0.0, slope],
        ]
        .map(|[u, v]| [u * k, v * k]);
        let uv12: Vec<[f32; 2]> = uv.iter().chain(uv.iter()).copied().collect();
        let turn = if rot {
            Mat4::from_rotation_y(FRAC_PI_2)
        } else {
            Mat4::IDENTITY
        };
        let t = geom::at(x, 0.0, z) * turn;
        self.slate.add(&triangles(&pos, &uv12), t, [1.0; 4]);
        let (rw, rd) = if rot { (0.2, w) } else { (w, 0.2) };
        self.plain_box([rw, 0.14, rd], [x, y + h + 0.04, z], WHITE, 0.0);
        for s in [-1.0_f32, 1.0] {
            let e = s * hw;
            let tri = triangles(
                &[[e, y, -hd + 0.4], [e, y, hd - 0.4], [e, y + h - 0.1, 0.0]],
                &[[0.0, 0.0], [d / 1.6, 0.0], [d / 3.2, h / 1.6]],
            );
            self.brick.add(&tri, t, [1.0; 4]);
        }
    }

    /// `signAt`: a sign from atlas cell `cell` (4 × 4 cells; row 0 at the top).
    #[allow(clippy::too_many_arguments)]
    fn sign(&mut self, cell: usize, w: f32, h: f32, x: f32, y: f32, z: f32, ry: f32) {
        let (col, row) = ((cell % 4) as f32, (cell / 4) as f32);
        let g = geom::plane(w, h).map_uv(|[u, v], _| [(col + u) / 4.0, (row + 1.0 - v) / 4.0]);
        self.signs.add(&g, place(x, y, z, ry), [1.0; 4]);
    }
}

/// Sign atlas cells (`tools/generate_landmark_signs.py`).
const SIGN_RED_HOUSE: usize = 9;
const SIGN_CROSS_HALL: usize = 10;

/// 西門紅樓: octagon at +x, the hall along x behind it, cross arms in the middle.
pub fn build_red_house() -> Parts {
    let mut p = Parts::default();
    let oh = 8.2;
    let wall = |p: &mut Parts, a: (f32, f32), b: (f32, f32), h: f32, bands: &[f32]| {
        p.brick_run(a.0, a.1, b.0, b.1, h, bands);
        p.seg(a.0, a.1, b.0, b.1);
    };
    // floors
    p.plain.add(
        &cylinder(R, R, 0.1, 8),
        trs([OX, 0.04, 0.0], [0.0, FRAC_PI_8, 0.0], [1.0; 3]),
        hex(FLOOR),
    );
    p.plain_box([38.0, 0.1, 16.0], [0.0, 0.04, 0.0], FLOOR, 0.0);
    p.plain_box([8.0, 0.1, 24.0], [0.0, 0.04, 0.0], FLOOR, 0.0);
    // ---- the octagon: eight sides, doors on +x (the front) and -x (into the hall)
    let pt = |i: usize| {
        let a = FRAC_PI_8 + i as f32 * FRAC_PI_4;
        (OX + a.cos() * R, a.sin() * R)
    };
    let oct_bands = [1.1, 3.7, 6.4];
    for i in 0..8 {
        let (ax, az) = pt(i);
        let (bx, bz) = pt(i + 1);
        let (mx, mz) = ((ax + bx) / 2.0, (az + bz) / 2.0);
        let ry = (-(bz - az)).atan2(bx - ax);
        let front = mz.abs() < 1.0 && mx > OX;
        let back = mz.abs() < 1.0 && mx < OX;
        if front || back {
            // a door 3 m wide; the wall carries on over it
            let l = (bx - ax).hypot(bz - az);
            let (ux, uz) = ((bx - ax) / l, (bz - az) / l);
            let (d0, d1) = (l / 2.0 - 1.5, l / 2.0 + 1.5);
            wall(
                &mut p,
                (ax, az),
                (ax + ux * d0, az + uz * d0),
                oh,
                &oct_bands,
            );
            wall(
                &mut p,
                (ax + ux * d1, az + uz * d1),
                (bx, bz),
                oh,
                &oct_bands,
            );
            p.brick_box(
                3.0,
                oh - 3.0,
                0.42,
                place(mx, 3.0 + (oh - 3.0) / 2.0, mz, ry),
            );
            p.plain_box([3.04, 0.24, 0.5], [mx, 3.7, mz], WHITE, ry);
            p.plain_box([3.04, 0.24, 0.5], [mx, 6.4, mz], WHITE, ry);
            p.plain_box([3.04, 0.3, 0.56], [mx, oh, mz], WHITE, ry);
            p.arch_window(mx, mz, ry, 5.05, 1.2, 1.5);
            if front {
                // the porch over the front door, stone plinths, capitals, warm brass sconces & plaque
                p.plain_box([1.8, 0.18, 5.0], [mx + 0.8, 3.15, mz], 0x3a3f44, 0.0);
                p.plain_box([0.14, 0.16, 4.8], [mx + 1.72, 3.18, mz], WHITE, 0.0);
                for s in [-1.0_f32, 1.0] {
                    p.plain_box([0.2, 3.1, 0.2], [mx + 1.6, 1.55, mz + s * 2.2], WHITE, 0.0);
                    p.plain_box(
                        [0.34, 0.24, 0.34],
                        [mx + 1.6, 0.12, mz + s * 2.2],
                        STONE,
                        0.0,
                    );
                    p.plain_box(
                        [0.32, 0.16, 0.32],
                        [mx + 1.6, 2.98, mz + s * 2.2],
                        WHITE,
                        0.0,
                    );
                    p.prop_box(
                        [0.14, 0.16, 0.14],
                        [mx + 0.32, 2.35, mz + s * 1.9],
                        0xb89642,
                    );
                    p.prop_box(
                        [0.10, 0.16, 0.10],
                        [mx + 0.34, 2.52, mz + s * 1.9],
                        0xf6cf68,
                    );
                }
                p.sign(SIGN_RED_HOUSE, 3.4, 1.05, mx + 0.27, 4.5, mz, FRAC_PI_2);
            }
        } else {
            wall(&mut p, (ax, az), (bx, bz), oh, &oct_bands);
            for k in 0..2 {
                let t = (k as f32 + 0.5) / 2.0;
                let (wx, wz) = (ax + (bx - ax) * t, az + (bz - az) * t);
                p.arch_window(wx, wz, ry, 2.2, 1.1, 1.6);
                p.arch_window(wx, wz, ry, 5.05, 1.1, 1.6);
            }
        }
    }
    // the steep slate cap with dormers, a little drum and a finial on top
    {
        let cap = cylinder_ex(R * 0.54, R * 1.04, 4.2, 8, true, 0.0, TAU)
            .map_uv(|[u, v], _| [u * 14.0, v * 3.0]);
        p.slate.add(
            &cap,
            trs([OX, oh + 2.15, 0.0], [0.0, FRAC_PI_8, 0.0], [1.0; 3]),
            [1.0; 4],
        );
        p.plain.add(
            &cylinder(R * 0.54, R * 0.54, 0.16, 8),
            trs([OX, oh + 4.3, 0.0], [0.0, FRAC_PI_8, 0.0], [1.0; 3]),
            hex(0x6a6f75),
        );
        let drum =
            cylinder_ex(R * 0.26, R * 0.3, 1.5, 8, true, 0.0, TAU).map_uv(|[u, v], _| [u * 8.0, v]);
        p.brick.add(
            &drum,
            trs([OX, oh + 5.1, 0.0], [0.0, FRAC_PI_8, 0.0], [1.0; 3]),
            [1.0; 4],
        );
        let top = cylinder(0.0, R * 0.34, 1.5, 8).map_uv(|[u, v], _| [u * 6.0, v * 1.5]);
        p.slate.add(
            &top,
            trs([OX, oh + 6.6, 0.0], [0.0, FRAC_PI_8, 0.0], [1.0; 3]),
            [1.0; 4],
        );
        p.plain.add(
            &sphere(0.18, 6, 4),
            geom::at(OX, oh + 7.45, 0.0),
            hex(0xc8a84a),
        );
        for i in 0..8 {
            let a = i as f32 * FRAC_PI_4;
            let (dx, dz) = (OX + a.cos() * R * 0.8, a.sin() * R * 0.8);
            let ry = a.cos().atan2(-a.sin()) + FRAC_PI_2;
            p.plain_box([1.5, 1.5, 0.9], [dx, oh + 1.5, dz], WHITE, ry);
            p.plain_box([1.0, 0.95, 0.94], [dx, oh + 1.45, dz], GLASS, ry);
            p.plain.add(
                &cylinder(0.0, 1.1, 0.7, 4),
                place(dx, oh + 2.55, dz, FRAC_PI_4 + ry),
                hex(SLATE),
            );
        }
    }
    // ---- the hall: long walls with doors in the arms and at the far end
    let hh = 6.2;
    let hall_bands = [1.1, 3.7];
    for (a, b) in [
        ((-19.0, -8.0), (-4.0, -8.0)),
        ((4.0, -8.0), (18.8, -8.0)),
        ((-19.0, 8.0), (-4.0, 8.0)),
        ((4.0, 8.0), (18.8, 8.0)),
        // the hall's end towards the octagon, either side of the door between them
        ((19.0, -8.0), (19.0, -4.2)),
        ((19.0, 4.2), (19.0, 8.0)),
        ((-19.0, -8.0), (-19.0, -1.6)),
        ((-19.0, 1.6), (-19.0, 8.0)),
    ] {
        wall(&mut p, a, b, hh, &hall_bands);
    }
    // the arms of the cross, each with a door at its end
    for s in [-1.0_f32, 1.0] {
        wall(&mut p, (-4.0, s * 8.0), (-4.0, s * 12.0), hh, &hall_bands);
        wall(&mut p, (4.0, s * 8.0), (4.0, s * 12.0), hh, &hall_bands);
        wall(&mut p, (-4.0, s * 12.0), (-1.5, s * 12.0), hh, &hall_bands);
        wall(&mut p, (1.5, s * 12.0), (4.0, s * 12.0), hh, &hall_bands);
        p.brick_box(
            3.0,
            hh - 2.9,
            0.42,
            geom::at(0.0, 2.9 + (hh - 2.9) / 2.0, s * 12.0),
        );
        p.plain_box([3.04, 0.3, 0.56], [0.0, hh, s * 12.0], WHITE, 0.0);
        p.plain_box([3.04, 0.24, 0.5], [0.0, 3.7, s * 12.0], WHITE, 0.0);
        for x in [-9.0, -14.5, 9.0, 14.5] {
            p.arch_window(x, s * 8.0, 0.0, 3.0, 1.3, 2.0);
        }
        let sign_ry = if s > 0.0 { 0.0 } else { PI };
        p.sign(SIGN_CROSS_HALL, 2.8, 0.85, 0.0, 4.7, s * 12.24, sign_ry);
    }
    // the end door
    p.brick_box(
        0.42,
        hh - 2.9,
        3.2,
        geom::at(-19.0, 2.9 + (hh - 2.9) / 2.0, 0.0),
    );
    p.plain_box([0.56, 0.3, 3.24], [-19.0, hh, 0.0], WHITE, 0.0);
    p.gable(0.0, 0.0, 38.8, 17.2, hh + 0.12, 3.4, false);
    p.gable(0.0, 0.0, 25.0, 8.8, hh + 0.14, 2.6, true);
    // ---- inside: craft stalls down both long walls, the tea room in the octagon
    let stock = [0xc8501a, 0x2f6f8a, 0xd8a020, 0x7a3f8a, 0x4a8a4a];
    for (ci, x, s) in red_stalls() {
        let z = s * 6.3;
        p.prop_box([3.2, 0.9, 1.3], [x, 0.45, z], 0x8a6a48);
        p.prop_box([3.34, 0.07, 1.42], [x, 0.93, z], 0xc8b490);
        // Overhead craft-stall wooden display frame
        for dx in [-1.52_f32, 1.52] {
            p.prop_box([0.09, 1.15, 0.09], [x + dx, 1.54, z + s * -0.58], WOOD);
        }
        p.prop_box([3.12, 0.09, 0.09], [x, 2.08, z + s * -0.58], WOOD);
        for k in [-1_i32, 0, 1] {
            let c = stock[((ci as i32 + k + 5) % 5) as usize];
            p.prop_box([0.5, 0.26, 0.44], [x + k as f32 * 0.95, 1.1, z], c);
            if k == 0 {
                p.props.add(
                    &cylinder(0.11, 0.09, 0.26, 8),
                    geom::at(x + 0.36, 1.10, z - s * 0.2),
                    hex(0x2e6488),
                );
            }
        }
        p.prop_box([3.2, 1.8, 0.14], [x, 1.8, s * 7.72], WOOD);
        p.seg(x - 1.6, z - 0.65, x + 1.6, z - 0.65);
        p.seg(x - 1.6, z + 0.65, x + 1.6, z + 0.65);
    }
    for x in [-13.0, -7.0, 7.0, 13.0] {
        for s in [-1.0_f32, 1.0] {
            p.plain.add(
                &cylinder(0.13, 0.17, hh, 8),
                geom::at(x, hh / 2.0, s * 3.1),
                hex(0x34383c),
            );
            p.seg(x - 0.17, s * 3.1, x + 0.17, s * 3.1);
        }
    }
    let table = [0xc8501a, 0xd8a020, 0x2f6f8a, 0x7a3f8a, 0x4a8a4a];
    for x in [-10.0_f32, 10.0] {
        p.prop_box([3.2, 0.82, 1.3], [x, 0.41, 0.0], 0x6a4a30);
        p.prop_box([3.32, 0.06, 1.42], [x, 0.85, 0.0], 0xc8b490);
        for (k, c) in table.iter().enumerate() {
            let k = k as f32;
            p.prop_box(
                [0.42, 0.2, 0.36],
                [x - 1.1 + k * 0.55, 0.98, (k % 2.0) * 0.5 - 0.25],
                *c,
            );
        }
        p.seg(x - 1.6, -0.65, x + 1.6, -0.65);
        p.seg(x - 1.6, 0.65, x + 1.6, 0.65);
    }
    // the tea room: a round counter with brass rail, tea service & stools, facing the front door
    p.props.add(
        &cylinder(2.3, 2.3, 1.0, 8),
        geom::at(OX, 0.5, 0.0),
        hex(0x6a3f28),
    );
    p.props.add(
        &cylinder(2.45, 2.45, 0.08, 8),
        geom::at(OX, 1.04, 0.0),
        hex(0xc8b490),
    );
    p.props.add(
        &torus(2.42, 0.036, 4, 16, TAU),
        trs([OX, 0.22, 0.0], [FRAC_PI_2, 0.0, 0.0], [1.0; 3]),
        hex(0xc8a44a),
    );
    // Ceramic teapot, teacups & tiered pastry stand on counter top
    p.props.add(
        &sphere(0.16, 8, 5),
        trs([OX + 1.55, 1.20, -0.35], [0.0; 3], [1.05, 0.85, 1.05]),
        hex(0x8e3a28),
    );
    for tz in [0.05_f32, 0.35] {
        p.props.add(
            &cylinder(0.06, 0.045, 0.07, 6),
            geom::at(OX + 1.65, 1.12, tz),
            hex(0xe8e2d0),
        );
    }
    p.props.add(
        &cylinder(0.24, 0.24, 0.03, 8),
        geom::at(OX + 1.45, 1.24, 0.72),
        hex(0xc8a44a),
    );
    p.props.add(
        &cylinder(0.16, 0.16, 0.03, 8),
        geom::at(OX + 1.45, 1.42, 0.72),
        hex(0xd8c694),
    );
    p.props.add(
        &cylinder(0.025, 0.025, 0.36, 6),
        geom::at(OX + 1.45, 1.26, 0.72),
        hex(0xb89642),
    );
    for k in 0..8 {
        let a = k as f32 * FRAC_PI_4 + 0.4;
        let sx = OX + a.cos() * 3.0;
        let sz = a.sin() * 3.0;
        p.props.add(
            &cylinder(0.05, 0.09, 0.46, 6),
            geom::at(sx, 0.23, sz),
            hex(WOOD),
        );
        p.props.add(
            &cylinder(0.22, 0.21, 0.09, 8),
            geom::at(sx, 0.49, sz),
            hex(0x8a2f1a),
        );
    }
    for k in 0..8 {
        let a = k as f32 * FRAC_PI_4;
        let b = a + FRAC_PI_4;
        p.seg(
            OX + a.cos() * 2.3,
            a.sin() * 2.3,
            OX + b.cos() * 2.3,
            b.sin() * 2.3,
        );
    }
    p
}

/// 剝皮寮: nine shop-houses in a row; +z is the arcade on the street, -z the lane
/// behind; every unit is a room of its own.
pub fn build_bopiliao() -> Parts {
    let mut p = Parts::default();
    let (w, tall, front, back, arc) = (5.8_f32, 7.4_f32, 2.4_f32, -5.0_f32, 5.0_f32);
    // above the road the OSM data runs through this plot
    p.plain_box([54.4, 0.2, 10.4], [0.0, 0.02, 0.0], 0x8a8478, 0.0);
    for i in 0..9 {
        let x = i as f32 * 6.0 - 24.0;
        let (x0, x1) = (x - w / 2.0, x + w / 2.0);
        let taller = i % 3 == 1;
        let h = if taller { tall + 0.9 } else { tall };
        // party walls (the row is closed at both ends by the same walls)
        let upper = |p: &mut Parts, px: f32| {
            p.brick_box(
                0.42,
                h - 3.1,
                arc - front,
                geom::at(px, 3.1 + (h - 3.1) / 2.0, (arc + front) / 2.0),
            );
        };
        p.brick_run(x0, back, x0, front, h, &[3.9]);
        upper(&mut p, x0);
        p.seg(x0, back, x0, front);
        if i == 8 {
            p.brick_run(x1, back, x1, front, h, &[3.9]);
            upper(&mut p, x1);
            p.seg(x1, back, x1, front);
        }
        // the shop front, set back behind the arcade, with its door
        p.brick_run(x0, front, x - 0.9, front, 3.9, &[]);
        p.brick_run(x + 0.9, front, x1, front, 3.9, &[]);
        p.seg(x0, front, x - 0.9, front);
        p.seg(x + 0.9, front, x1, front);
        p.plain_box([1.8, 0.8, 0.44], [x, 3.5, front], WOOD, 0.0);
        for sx in [-1.9_f32, 1.9] {
            p.plain_box([1.2, 1.3, 0.1], [x + sx, 1.8, front + 0.24], GLASS, 0.0);
            for mx in [-0.3_f32, 0.3] {
                p.plain_box(
                    [0.05, 1.3, 0.14],
                    [x + sx + mx, 1.8, front + 0.24],
                    WOOD,
                    0.0,
                );
            }
            p.plain_box([1.24, 0.06, 0.15], [x + sx, 1.8, front + 0.24], WOOD, 0.0);
        }
        // the arcade (亭仔腳): two brick piers and a round arch across the bay
        for s in [-1.0_f32, 1.0] {
            let px = x + s * (w / 2.0 - 0.34);
            p.brick_box(0.68, 3.1, 0.68, geom::at(px, 1.55, arc));
            p.plain_box([0.78, 0.28, 0.78], [px, 0.16, arc], STONE, 0.0);
            p.plain_box([0.8, 0.14, 0.8], [px, 3.12, arc], WHITE, 0.0);
            p.seg(px - 0.34, arc, px + 0.34, arc);
        }
        // Hanging decorative red arcade lantern under the soffit (zero Bevy lights)
        p.props.add(
            &sphere(0.18, 7, 5),
            geom::at(x, 2.74, (arc + front) * 0.5),
            hex(0xd62a1e),
        );
        p.prop_box([0.04, 0.24, 0.04], [x, 2.96, (arc + front) * 0.5], 0x26221e);
        p.plain.add(
            &torus(w / 2.0 - 0.68, 0.14, 4, 12, PI),
            geom::at(x, 3.15, arc + 0.2),
            hex(WHITE),
        );
        p.brick_box(w, h - 3.1, 0.42, geom::at(x, 3.1 + (h - 3.1) / 2.0, arc));
        p.plain_box([w + 0.02, 0.24, 0.5], [x, 3.95, arc], WHITE, 0.0);
        p.plain_box([w + 0.04, 0.34, 0.6], [x, h, arc], WHITE, 0.0);
        // upper-floor windows and the little pediment on the taller units
        p.arch_window(x - 1.35, arc, 0.0, 5.5, 1.0, 1.6);
        p.arch_window(x + 1.35, arc, 0.0, 5.5, 1.0, 1.6);
        if taller {
            p.plain.add(
                &cylinder(0.0, 1.5, 0.8, 3),
                trs([x, h + 0.52, arc], [0.0, 0.0, 0.0], [1.0, 1.0, 0.14]),
                hex(WHITE),
            );
        }
        p.sign(i, 2.7, 0.78, x, 3.5, front + 0.26, 0.0);
        // the back wall with a door to the lane
        p.brick_run(x0, back, x - 0.7, back, h, &[3.9]);
        p.brick_run(x + 0.7, back, x1, back, h, &[3.9]);
        p.seg(x0, back, x - 0.7, back);
        p.seg(x + 0.7, back, x1, back);
        p.brick_box(1.4, h - 2.5, 0.42, geom::at(x, 2.5 + (h - 2.5) / 2.0, back));
        // the first-floor ceiling and the roof
        p.plain_box(
            [w, 0.2, 7.4],
            [x, 3.95, (back + front) / 2.0],
            0x4a3a2c,
            0.0,
        );
        p.plain_box(
            [w, 0.16, arc - front],
            [x, 3.1, (arc + front) / 2.0],
            0xcfc4ac,
            0.0,
        );
        p.gable(x, 0.0, 10.8, w + 0.3, h - 0.5, 1.9, true);
        // ---- inside: a counter and shelves; each unit can be searched
        p.prop_box([3.0, 0.9, 0.7], [x, 0.45, -1.6], 0x6a4a30);
        p.prop_box([2.8, 0.64, 0.04], [x, 0.48, -1.24], 0x4c3220);
        p.prop_box([3.1, 0.06, 0.8], [x, 0.93, -1.6], 0xb89a70);
        p.prop_box([0.46, 0.05, 0.24], [x + 0.75, 0.985, -1.6], 0x3b2416);
        p.props.add(
            &cylinder(0.11, 0.12, 0.24, 8),
            geom::at(x - 0.85, 1.08, -1.6),
            hex(0xc8c4b4),
        );
        p.props.add(
            &cylinder(0.08, 0.09, 0.05, 8),
            geom::at(x - 0.85, 1.22, -1.6),
            hex(0x8e3226),
        );
        for s in [-1.0_f32, 1.0] {
            p.prop_box([1.7, 2.3, 0.4], [x + s * 1.75, 1.15, -4.5], WOOD);
            for sy in [0.85_f32, 1.55] {
                p.prop_box([1.6, 0.05, 0.46], [x + s * 1.75, sy, -4.46], 0x7c5032);
            }
        }
        let shelf = [0xc8501a, 0xd8a020, 0x2f6f8a, 0xe8dcc0, 0x7a3f2a];
        for k in [0_usize, 1, 3, 4] {
            p.prop_box(
                [0.42, 0.34, 0.26],
                [
                    x - 1.9 + k as f32 * 0.95,
                    1.0 + (k % 2) as f32 * 0.72,
                    -4.25,
                ],
                shelf[k],
            );
        }
        p.seg(x - 1.5, -1.95, x + 1.5, -1.95);
        p.seg(x - 1.5, -1.25, x + 1.5, -1.25);
        p.seg(x - w / 2.0 + 0.05, -4.3, x - 0.9, -4.3);
        p.seg(x + 0.9, -4.3, x + w / 2.0 - 0.05, -4.3);
    }
    p
}

/// The parts of a landmark, local to its origin.
pub fn build(site: &Site) -> Parts {
    match site.kind {
        Kind::RedHouse => build_red_house(),
        Kind::Bopiliao => build_bopiliao(),
    }
}

// ----------------------------------------------------------------------- colliders

/// First collider id of the landmarks (fortify 0x2_…, wreckage 0x3_…, temple 0x4_…).
const COLLIDER_ID: u64 = 0x5_0000_0000;
/// Walls stop everything: taller than any shot or eye line.
const WALL_HEIGHT: f32 = 12.0;

/// Every landmark's walls, counters and pillars as thin solid colliders in world
/// space, for `Obstacles` group 6 (the planned segments stay untouched).
pub fn colliders() -> Vec<DynamicCollider> {
    let mut out = Vec::new();
    for site in &SITES {
        for (a, b) in build(site).segs {
            let (a, b) = (site.origin + a, site.origin + b);
            if a.distance(b) < 1e-3 {
                continue;
            }
            let d = (b - a).normalize();
            let n = Vec2::new(-d.y, d.x) * 0.03;
            out.push(DynamicCollider {
                id: COLLIDER_ID + out.len() as u64,
                corners: [a - n, b - n, b + n, a + n],
                height: WALL_HEIGHT,
            });
        }
    }
    out
}

// ------------------------------------------------------------------------ textures

/// A small deterministic stream for the procedural textures.
struct Lcg(u32);
impl Lcg {
    fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
}

fn texture(px: Vec<u8>, size: u32) -> Image {
    let mut img = Image::new(
        bevy::render::render_resource::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        px,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
        address_mode_u: bevy::image::ImageAddressMode::Repeat,
        address_mode_v: bevy::image::ImageAddressMode::Repeat,
        ..bevy::image::ImageSamplerDescriptor::linear()
    });
    img
}

fn fill(px: &mut [u8], size: usize, x0: i32, y0: i32, w: i32, h: i32, rgba: [f32; 4]) {
    for y in y0.max(0)..(y0 + h).min(size as i32) {
        for x in x0.max(0)..(x0 + w).min(size as i32) {
            let i = (y as usize * size + x as usize) * 4;
            for k in 0..3 {
                let v = px[i + k] as f32;
                px[i + k] = (v + (rgba[k] - v) * rgba[3]).round() as u8;
            }
        }
    }
}

/// `brickTex`: running-bond red brick on pale mortar, with soot.
pub fn brick_image() -> Image {
    const S: usize = 128;
    let mut px = [[0xb9_u8, 0xb0, 0xa0, 0xff]; S * S].concat();
    let mut r = Lcg(0x5eed_b41c);
    for row in 0..8 {
        for k in -1..4 {
            let x = k * 40 + if row % 2 == 1 { 20 } else { 0 };
            let v = 150.0 + r.f() * 40.0;
            fill(
                &mut px,
                S,
                x + 1,
                row * 16 + 1,
                38,
                14,
                [v, v * 0.42, v * 0.3, 1.0],
            );
        }
    }
    for _ in 0..200 {
        let (x, y) = ((r.f() * 128.0) as i32, (r.f() * 128.0) as i32);
        let (w, h) = (1 + (r.f() * 10.0) as i32, 1 + (r.f() * 4.0) as i32);
        fill(&mut px, S, x, y, w, h, [20.0, 14.0, 10.0, r.f() * 0.12]);
    }
    texture(px, S as u32)
}

/// `slateTex`: grey slate courses with dark joints.
pub fn slate_image() -> Image {
    const S: usize = 128;
    let mut px = [[0x5a_u8, 0x60, 0x66, 0xff]; S * S].concat();
    let mut r = Lcg(0x51a7_e000);
    for row in 0..8 {
        for k in -1..8 {
            let x = k * 18 + if row % 2 == 1 { 9 } else { 0 };
            let y = row * 16;
            let tone = if r.f() < 0.5 {
                [20.0, 24.0, 28.0]
            } else {
                [180.0, 190.0, 200.0]
            };
            fill(
                &mut px,
                S,
                x + 1,
                y + 1,
                16,
                14,
                [tone[0], tone[1], tone[2], r.f() * 0.2],
            );
            fill(&mut px, S, x, y + 14, 18, 2, [15.0, 18.0, 22.0, 0.55]);
        }
    }
    texture(px, S as u32)
}

// ------------------------------------------------------------------------- runtime

/// What a landmark entity is, for the cutaway.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Walls and trim: lowered to a low ring by the cutaway.
    Walls,
    /// Roofs and signs: hidden by the cutaway.
    Roof,
    /// Counters and stalls: always shown.
    Props,
}

/// One landmark entity: which site and which layer.
#[derive(Component, Clone, Copy, Debug)]
pub struct LandmarkPart {
    pub site: usize,
    pub layer: Layer,
}

/// Height the walls keep while cut away (as the core buildings' low ring).
const CUT_SCALE: f32 = 0.3;

pub struct LandmarkPlugin;

impl Plugin for LandmarkPlugin {
    fn build(&self, app: &mut App) {
        let stage = crate::boot::stage(app, crate::boot::BootStage::Landmarks);
        app.add_systems(stage, spawn_landmarks)
            .add_systems(PostUpdate, cut_landmarks.run_if(crate::boot::done));
    }
}

fn spawn_landmarks(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let brick = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(brick_image())),
        perceptual_roughness: 0.9,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let plain = materials.add(StandardMaterial {
        perceptual_roughness: 0.78,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let slate = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(slate_image())),
        perceptual_roughness: 0.72,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let props = materials.add(StandardMaterial {
        perceptual_roughness: 0.7,
        ..default()
    });
    let atlas = images.add(super::textures::embedded(include_bytes!(
        "../../../assets/textures/landmark_signs.png"
    )));
    let signs = materials.add(StandardMaterial {
        base_color_texture: Some(atlas.clone()),
        emissive: LinearRgba::rgb(0.14, 0.14, 0.14),
        emissive_texture: Some(atlas),
        perceptual_roughness: 0.6,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    for (index, site) in SITES.iter().enumerate() {
        let parts = build(site);
        let origin = Transform::from_xyz(site.origin.x, 0.0, site.origin.y);
        for (mesh, material, layer) in [
            (parts.brick, &brick, Layer::Walls),
            (parts.plain, &plain, Layer::Walls),
            (parts.slate, &slate, Layer::Roof),
            (parts.signs, &signs, Layer::Roof),
            (parts.props, &props, Layer::Props),
        ] {
            if mesh.is_empty() {
                continue;
            }
            commands.spawn((
                LandmarkPart { site: index, layer },
                Mesh3d(meshes.add(mesh.into_mesh())),
                MeshMaterial3d(material.clone()),
                origin,
                Visibility::default(),
            ));
        }
    }
}

/// Walking in, or being hidden behind one from the camera, lowers a landmark's
/// walls to a low ring and lifts its roof (`landmarkCut`).
fn cut_landmarks(
    player: Query<&Transform, (With<crate::player::Player>, Without<LandmarkPart>)>,
    mut parts: Query<(&LandmarkPart, &mut Transform, &mut Visibility)>,
) {
    let Ok(player) = player.single() else {
        return;
    };
    let p = player.translation.xz();
    let cut: Vec<bool> = SITES
        .iter()
        .map(|s| inside(s, p) || hides_player(s, p))
        .collect();
    for (part, mut tf, mut vis) in &mut parts {
        let lowered = cut[part.site];
        match part.layer {
            Layer::Walls => {
                let sy = if lowered { CUT_SCALE } else { 1.0 };
                if tf.scale.y != sy {
                    tf.scale.y = sy;
                }
            }
            Layer::Roof => {
                vis.set_if_neq(if lowered {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                });
            }
            Layer::Props => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn landmarks_replace_their_buildings_only_at_runtime() {
        let w = super::super::world();
        for site in &SITES {
            let here: Vec<_> = w
                .blds
                .iter()
                .filter(|b| {
                    // 剝皮寮's own plot is a road: its buildings stand on its squares
                    let l = b.c - site.origin;
                    in_rect(l, site.footprint, 0.0)
                        || site.squares.iter().any(|r| in_rect(l, *r, 0.0))
                })
                .collect();
            assert!(
                !here.is_empty(),
                "{:?} stands on planned buildings",
                site.kind
            );
            for b in here {
                assert!(w.is_replaced(b.id), "{:?} building {}", site.kind, b.id);
                assert!(!w.live_blds_in(b.min, b.max).contains(&b.id));
            }
        }
        // the temple's buildings are in the same list
        for id in super::super::temple::replaced_ids(w) {
            assert!(w.is_replaced(id));
        }
        assert_eq!(w.replaced, replaced_ids(w));
    }

    #[test]
    fn walls_stand_doors_open_and_every_shop_can_be_searched() {
        let w = super::super::world();
        let obstacles = super::super::Obstacles::new(w.clone());
        for site in &SITES {
            let parts = build(site);
            assert!(parts.segs.len() > 40, "{:?}", site.kind);
            assert!(!parts.brick.is_empty() && !parts.slate.is_empty() && !parts.signs.is_empty());
            for (name, m) in [
                ("brick", &parts.brick),
                ("plain", &parts.plain),
                ("slate", &parts.slate),
                ("props", &parts.props),
                ("signs", &parts.signs),
            ] {
                assert!(
                    m.pos.iter().flatten().all(|v| v.is_finite()),
                    "{name} non-finite"
                );
                assert!(
                    m.idx.iter().all(|&idx| (idx as usize) < m.pos.len()),
                    "{name} bad index"
                );
            }
            let (a, b) = parts
                .segs
                .iter()
                .find(|(a, b)| a.distance(*b) > 3.0)
                .copied()
                .unwrap();
            let mid = site.origin + (a + b) / 2.0;
            assert!(obstacles.blocked(mid, 0.3), "{:?} wall", site.kind);
        }
        // in through the Red House front door and the hall's end door
        let red = SITES[0].origin;
        let porch = red + Vec2::new(OX + R + 3.0, 0.0);
        assert!(!obstacles.blocked(porch, 0.35));
        assert!(
            obstacles.los(porch, red + Vec2::new(OX + 4.0, 0.0)),
            "front door"
        );
        assert!(
            obstacles.los(red + Vec2::new(-23.0, 0.0), red + Vec2::new(-16.0, 0.0)),
            "end door"
        );
        // into every 剝皮寮 unit from the arcade
        let bop = SITES[1].origin;
        for i in 0..9 {
            let x = i as f32 * 6.0 - 24.0;
            assert!(
                obstacles.los(bop + Vec2::new(x, 4.0), bop + Vec2::new(x, 0.0)),
                "unit {i}"
            );
        }
        let conts = containers();
        assert_eq!(conts.len(), 18);
        for c in &conts {
            assert!(!obstacles.blocked(c.p, 0.3), "{} is clear", c.id);
            assert!(
                w.live_bld_at(c.p).is_none(),
                "{} is not inside a planned building",
                c.id
            );
            assert_eq!(fixed_loot(&c.id), Some(c.items));
            for (key, n) in c.items {
                assert!(crate::inventory::item(key).is_some(), "{key}");
                assert!(*n > 0);
            }
        }
        assert!(fixed_loot("lmk_r8").is_none() && fixed_loot("lmk_b9").is_none());
        assert!(
            fixed_loot("lmk_t0").is_none(),
            "temple ids belong to the temple"
        );
    }

    #[test]
    fn street_objects_on_the_footprints_are_hidden() {
        let w = super::super::world();
        let hidden: Vec<_> = w.props.iter().filter(|p| keep_out(p.p)).collect();
        assert!(!hidden.is_empty(), "lamps stood where the landmarks are");
        assert!(w.props.iter().filter(|p| hides(p.p)).count() >= hidden.len());
        // the squares in front stay open to the street; the roofs cover the rooms
        let bop = SITES[1].origin;
        assert!(under_roof(bop + Vec2::new(0.0, 0.0)));
        assert!(!under_roof(bop + Vec2::new(0.0, 12.0)));
        assert!(under_roof(SITES[0].origin + Vec2::new(OX, 0.0)));
    }

    #[test]
    fn routes_stop_before_a_landmark_and_keep_their_start() {
        let bop = SITES[1].origin;
        let route = vec![
            bop + Vec2::new(-40.0, 0.0),
            bop + Vec2::new(-32.0, 0.0),
            bop + Vec2::new(0.0, 0.0),
            bop + Vec2::new(40.0, 0.0),
        ];
        let cut = clear_route(route.clone());
        assert_eq!(cut, route[..2].to_vec());
        assert!(cut.iter().all(|p| !solid(*p)));
        let free = vec![bop + Vec2::new(0.0, 40.0), bop + Vec2::new(10.0, 40.0)];
        assert_eq!(clear_route(free.clone()), free);
    }

    #[test]
    fn colliders_have_their_own_id_range() {
        let cols = colliders();
        assert!(cols.len() > 100);
        assert!(
            cols.iter()
                .all(|c| c.id >= COLLIDER_ID && c.id < COLLIDER_ID + 0x1_0000_0000)
        );
        let temple = super::super::temple::colliders();
        assert!(temple.iter().all(|t| t.id < COLLIDER_ID));
    }
}
