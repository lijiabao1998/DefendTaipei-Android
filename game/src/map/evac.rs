//! Evacuation sites, placed as in the original:
//! - helipad: `buildEvacZone` at the westernmost road point within ±250 m (z) of the start
//!   with no building at it or 6 m either side (main.ts, after `setupInformant`);
//! - boat: the informant's three rendezvous spots `RV` (淡水河岸 / 碼頭 / 萬華河堤缺口), each the
//!   westernmost free road point in a z band relative to the start, nudged by `freeNear`.
//!
//! Other systems read [`EvacSites`] for positions, flip `heli_open` to light the pad, and set
//! `boat_spot` / `boat_visible` once the contact has named a spot and it has been scouted.

use std::f32::consts::FRAC_PI_2;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::canvas::{Canvas, css};
use super::data::WorldData;
use crate::geom::{MeshBuf, at, capsule, cuboid, cylinder, hex, place, plane, sphere, torus, trs};

/// One rendezvous spot for the boat (`RV[i]`).
#[derive(Clone, Debug)]
pub struct BoatSpot {
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub pos: Vec2,
}

/// World positions (x, z on the ground plane) of the evacuation sites.
#[derive(Resource, Clone, Debug)]
pub struct EvacSites {
    /// Centre of the green H. The original evacuates when the player is within 5 m while open.
    pub heli: Vec2,
    /// The three boat rendezvous spots; the original picks one at random per run.
    pub boat_spots: [BoatSpot; 3],
    /// Which spot the boat waits at (default 0).
    pub boat_spot: usize,
    /// The original only shows the boat after the spot is scouted; set true to show it.
    pub boat_visible: bool,
    /// Evacuation window open: pulse the ring and light the red flare.
    pub heli_open: bool,
}

impl EvacSites {
    pub const HELI_RADIUS: f32 = 5.0;
    pub fn boat(&self) -> Vec2 {
        self.boat_spots[self.boat_spot.min(2)].pos
    }
    /// Where the inflatable boat sits (`r.p[0] - 3`).
    pub fn boat_hull(&self) -> Vec2 {
        self.boat() - Vec2::new(3.0, 0.0)
    }
}

/// Which site a marker entity belongs to.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvacMarker {
    Heli,
    Boat,
}

#[derive(Component)]
pub(super) struct EvacRing;
#[derive(Component)]
pub(super) struct EvacFlare;
#[derive(Component)]
pub(super) struct EvacFlag;

impl WorldData {
    fn free_near(&self, p: Vec2, r: f32) -> Vec2 {
        for k in 0..300 {
            let a = k as f32 * 2.4;
            let d = (k as f32 * 0.15) % r + 0.5;
            let q = p + Vec2::from_angle(a) * d;
            if self.bld_at(q).is_none()
                && self.bld_at(q + Vec2::X * 0.8).is_none()
                && self.bld_at(q + Vec2::Y * 0.8).is_none()
            {
                return q;
            }
        }
        p
    }

    fn inside(&self, q: Vec2) -> bool {
        q.x > self.min.x + 8.0 && q.x < self.max.x && q.y > self.min.y && q.y < self.max.y
    }

    pub fn plan_evac(&self) -> EvacSites {
        let z0 = self.spawn.y;
        let pts = || self.roads.iter().flat_map(|r| r.p.iter().copied());
        let heli = pts()
            .filter(|&q| {
                (q.y - z0).abs() < 250.0
                    && self.inside(q)
                    && self.bld_at(q).is_none()
                    && self.bld_at(q + Vec2::X * 6.0).is_none()
                    && self.bld_at(q - Vec2::X * 6.0).is_none()
            })
            .min_by(|a, b| a.x.total_cmp(&b.x))
            .unwrap_or(Vec2::new(self.min.x + 20.0, z0));
        let band = |zh, en, a: f32, b: f32| {
            let best = pts()
                .filter(|&q| {
                    q.y - z0 > a && q.y - z0 < b && self.inside(q) && self.bld_at(q).is_none()
                })
                .min_by(|p, q| p.x.total_cmp(&q.x));
            BoatSpot {
                name_zh: zh,
                name_en: en,
                pos: self.free_near(best.unwrap_or(Vec2::new(self.min.x + 20.0, z0)), 3.0),
            }
        };
        EvacSites {
            heli,
            boat_spots: [
                band("淡水河岸", "Tamsui River bank", -220.0, -70.0),
                band("碼頭（大稻埕式）", "Wharf (Dadaocheng style)", -70.0, 70.0),
                band("萬華河堤缺口", "Gap in the Wanhua levee", 70.0, 220.0),
            ],
            boat_spot: 0,
            boat_visible: true,
            heli_open: false,
        }
    }
}

/// The green H plate (label('H', '#1d6b34')): concrete apron border, white frame, yellow aiming ring, and white H.
fn h_texture() -> Image {
    let mut c = Canvas::new(128, 128);
    c.fill_rect(0.0, 0.0, 128.0, 128.0, css("#5d635d"));
    c.fill_rect(4.0, 4.0, 120.0, 120.0, css("#1d6b34"));
    c.stroke_rect(8.0, 8.0, 112.0, 112.0, 6.0, css("#ffffff"));
    let ring_pts: Vec<(f32, f32)> = (0..=32)
        .map(|k| {
            let a = k as f32 * std::f32::consts::TAU / 32.0;
            (64.0 + a.cos() * 43.0, 64.0 + a.sin() * 43.0)
        })
        .collect();
    c.polyline(&ring_pts, 4.5, css("#f0c430"));
    let w = css("#ffffff");
    c.fill_rect(38.0, 32.0, 12.0, 64.0, w);
    c.fill_rect(78.0, 32.0, 12.0, 64.0, w);
    c.fill_rect(38.0, 58.0, 52.0, 12.0, w);
    c.to_image(true, false)
}

/// EVAC sign: emergency red plate with white border, rivets, and crisp block lettering "E V A C".
fn sign_texture() -> Image {
    let mut c = Canvas::new(256, 64);
    c.fill_rect(0.0, 0.0, 256.0, 64.0, css("#b02020"));
    c.stroke_rect(3.0, 3.0, 250.0, 58.0, 4.0, css("#ffffff"));
    let w = css("#ffffff");
    let rivet = css("#3a1212");
    for (rx, ry) in [(10.0, 10.0), (242.0, 10.0), (10.0, 50.0), (242.0, 50.0)] {
        c.fill_rect(rx, ry, 4.0, 4.0, rivet);
    }
    // E
    c.fill_rect(26.0, 14.0, 8.5, 36.0, w);
    c.fill_rect(26.0, 14.0, 32.0, 7.5, w);
    c.fill_rect(26.0, 28.0, 26.0, 7.0, w);
    c.fill_rect(26.0, 42.5, 32.0, 7.5, w);
    // V
    c.line(80.0, 15.0, 99.0, 49.0, 8.5, w);
    c.line(118.0, 15.0, 99.0, 49.0, 8.5, w);
    // A
    c.line(136.0, 49.0, 155.0, 15.0, 8.5, w);
    c.line(174.0, 49.0, 155.0, 15.0, 8.5, w);
    c.fill_rect(143.0, 34.0, 24.0, 7.0, w);
    // C
    c.fill_rect(194.0, 14.0, 8.5, 36.0, w);
    c.fill_rect(194.0, 14.0, 32.0, 7.5, w);
    c.fill_rect(194.0, 42.5, 32.0, 7.5, w);
    c.to_image(true, false)
}

/// Pure builder for static helipad furnishings (mast, braced signboard, perimeter cones, staging crate).
/// Adds zero dynamic Bevy lights.
fn build_helipad_props_mesh() -> MeshBuf {
    let mut props = MeshBuf::default();
    let mast_steel = hex(0xc4c8cc);
    let dark_steel = hex(0x3a3e42);

    // Tapered tubular aviation windsock mast with footing pad, base braces, and anemometer crossarm.
    props.add(&cuboid(0.56, 0.08, 0.56), at(6.5, 0.04, 0.0), hex(0x7c807c));
    props.add(
        &cylinder(0.14, 0.16, 0.14, 8),
        at(6.5, 0.12, 0.0),
        dark_steel,
    );
    props.add(
        &cylinder(0.055, 0.092, 5.0, 8),
        at(6.5, 2.55, 0.0),
        mast_steel,
    );
    for (y, col) in [(3.4, 0xd84020), (3.85, 0xf2f0ea), (4.3, 0xd84020)] {
        props.add(&cylinder(0.072, 0.076, 0.38, 8), at(6.5, y, 0.0), hex(col));
    }
    for ang in [0.0_f32, 2.094, 4.188] {
        let bx = 6.5 + ang.cos() * 0.14;
        let bz = ang.sin() * 0.14;
        props.add(
            &cuboid(0.04, 0.72, 0.04),
            trs(
                [bx, 0.38, bz],
                [ang.sin() * 0.35, 0.0, -ang.cos() * 0.35],
                [1.0; 3],
            ),
            dark_steel,
        );
    }
    props.add(&cuboid(0.42, 0.04, 0.04), at(6.5, 4.92, 0.0), dark_steel);
    for sx in [-0.21_f32, 0.21] {
        props.add(&sphere(0.048, 6, 4), at(6.5 + sx, 4.96, 0.0), mast_steel);
    }

    // Twin-post EVAC signboard frame weighted by burlap sandbags.
    for px in [-7.85_f32, -5.15] {
        props.add(
            &cuboid(0.11, 2.55, 0.11),
            at(px, 1.275, -0.04),
            hex(0x52565a),
        );
        props.add(&cuboid(0.28, 0.06, 0.28), at(px, 0.03, -0.04), dark_steel);
        props.add(
            &cuboid(0.065, 1.55, 0.065),
            trs([px, 0.72, -0.36], [0.42, 0.0, 0.0], [1.0; 3]),
            dark_steel,
        );
    }
    props.add(
        &cuboid(3.48, 0.92, 0.05),
        at(-6.5, 2.2, -0.04),
        hex(0x3a3e42),
    );
    let sand_bag = sphere(0.22, 6, 4);
    for (sx, sz, c) in [
        (-7.85, 0.14, 0x8a7a58),
        (-7.85, -0.22, 0x7a6c4c),
        (-5.15, 0.14, 0x928260),
        (-5.15, -0.22, 0x7c6e4e),
    ] {
        props.add(
            &sand_bag,
            trs([sx, 0.09, sz], [0.0, sx * 0.2, 0.0], [1.0, 0.45, 0.65]),
            hex(c),
        );
    }

    // 4 perimeter approach cones & painted amber unlit beacon domes (NO dynamic Bevy PointLight).
    for (cx, cz) in [(-4.1, -4.1), (4.1, -4.1), (-4.1, 4.1), (4.1, 4.1)] {
        props.add(&cuboid(0.38, 0.05, 0.38), at(cx, 0.025, cz), hex(0x4b4f52));
        props.add(
            &cylinder(0.04, 0.16, 0.46, 6),
            at(cx, 0.28, cz),
            hex(0xe85a1c),
        );
        props.add(
            &cylinder(0.08, 0.11, 0.12, 6),
            at(cx, 0.32, cz),
            hex(0xf2efe8),
        );
        props.add(&sphere(0.055, 6, 4), at(cx, 0.52, cz), hex(0xff9c2a));
    }

    // Medevac staging crate and compact emergency case near the mast edge.
    props.add(
        &cuboid(0.84, 0.42, 0.56),
        at(5.45, 0.21, -2.25),
        hex(0x4b5838),
    );
    props.add(
        &cuboid(0.86, 0.06, 0.58),
        at(5.45, 0.39, -2.25),
        hex(0x364028),
    );
    props.add(
        &cuboid(0.46, 0.18, 0.34),
        at(5.42, 0.51, -2.24),
        hex(0xd4a22a),
    );
    props.add(
        &cuboid(0.18, 0.04, 0.06),
        at(5.42, 0.61, -2.24),
        hex(0xc82824),
    );

    props
}

/// Pure builder for the striped orange-and-white aviation windsock pivoted at origin (`EvacFlag`).
fn build_windsock_mesh() -> MeshBuf {
    let mut sock = MeshBuf::default();
    let hoop = torus(0.19, 0.02, 4, 12, std::f32::consts::TAU);
    sock.add(
        &hoop,
        trs([0.24, -0.02, 0.0], [0.0, FRAC_PI_2, 0.0], [1.0; 3]),
        hex(0x3c4044),
    );
    for (dy, dz) in [(0.19, 0.0), (-0.19, 0.0), (0.0, 0.19), (0.0, -0.19)] {
        let len = (0.24_f32 * 0.24 + dy * dy + dz * dz).sqrt();
        let yaw = (-dz).atan2(0.24);
        let pitch = dy.atan2(0.24);
        sock.add(
            &cuboid(len, 0.014, 0.014),
            trs(
                [0.12, dy * 0.5 - 0.01, dz * 0.5],
                [0.0, yaw, pitch],
                [1.0; 3],
            ),
            hex(0x4e5256),
        );
    }
    let segs: [(f32, f32, f32, u32); 5] = [
        (0.39, 0.19, 0.165, 0xf56e12),
        (0.67, 0.165, 0.142, 0xf2efe8),
        (0.95, 0.142, 0.120, 0xf56e12),
        (1.23, 0.120, 0.100, 0xf2efe8),
        (1.51, 0.100, 0.082, 0xf56e12),
    ];
    for (i, (x, rb, rt, col)) in segs.into_iter().enumerate() {
        let droop_y = -0.025 - i as f32 * 0.032;
        let tilt = -0.09 - i as f32 * 0.03;
        sock.add(
            &cylinder(rt, rb, 0.29, 10),
            trs([x, droop_y, 0.0], [0.0, 0.0, -FRAC_PI_2 + tilt], [1.0; 3]),
            hex(col),
        );
    }
    sock
}

/// Pure builder for the Dadaocheng-style timber wharf jetty and moored rescue RHIB inflatable boat.
/// Adds zero dynamic Bevy lights and fits within x in [-4.5, +2.0], z in [-1.35, +1.35].
fn build_boat_and_wharf_mesh() -> MeshBuf {
    let mut boat = MeshBuf::default();

    // ---- Moored Rescue RHIB Inflatable Boat (centered near x = 0.0, z = 0.0)
    let tube_col = hex(0x282d33);
    let stripe_col = hex(0xe26218);
    let hull_col = hex(0x3a3f45);
    let deck_col = hex(0x5b4e40);

    // Port and starboard neoprene pontoons + bright orange Coast-Guard rub-strake stripe
    for sz in [-0.62_f32, 0.62] {
        boat.add(
            &capsule(0.28, 2.15, 4, 10),
            trs([-0.05, 0.34, sz], [0.0, 0.0, FRAC_PI_2], [1.0; 3]),
            tube_col,
        );
        boat.add(
            &cuboid(2.05, 0.085, 0.07),
            trs(
                [-0.05, 0.34, sz + sz.signum() * 0.255],
                [0.0, 0.0, 0.0],
                [1.0; 3],
            ),
            stripe_col,
        );
        // Grab-line cleat patches
        for gx in [-0.65_f32, 0.05, 0.75] {
            boat.add(&cuboid(0.16, 0.04, 0.09), at(gx, 0.62, sz), hex(0x1b1e22));
        }
    }
    // Curved bow collar connecting port and starboard tubes forward at +X
    boat.add(
        &capsule(0.27, 0.92, 4, 10),
        trs([1.22, 0.38, 0.0], [FRAC_PI_2, 0.0, 0.0], [1.0; 3]),
        tube_col,
    );
    boat.add(
        &cylinder(0.23, 0.28, 0.65, 10),
        trs([1.48, 0.44, 0.0], [0.0, 0.0, -FRAC_PI_2 - 0.16], [1.0; 3]),
        tube_col,
    );
    // Rigid deck floor and nonslip traction slats
    boat.add(&cuboid(2.45, 0.14, 1.10), at(0.0, 0.15, 0.0), hull_col);
    for sx in 0..5 {
        let px = -0.95 + sx as f32 * 0.48;
        boat.add(&cuboid(0.36, 0.04, 0.92), at(px, 0.24, 0.0), deck_col);
    }
    // Fore and aft marine bench thwarts
    boat.add(
        &cuboid(0.32, 0.07, 1.04),
        at(0.62, 0.44, 0.0),
        hex(0x4b535a),
    );
    boat.add(
        &cuboid(0.32, 0.07, 1.04),
        at(-0.55, 0.44, 0.0),
        hex(0x4b535a),
    );
    // Bright orange lifebuoy on forward thwart with white reflective bands
    boat.add(
        &torus(0.20, 0.05, 6, 12, std::f32::consts::TAU),
        trs([0.64, 0.53, -0.18], [FRAC_PI_2, 0.0, 0.0], [1.0; 3]),
        hex(0xe85a1c),
    );
    for (bx, bz) in [(0.64, -0.38), (0.64, 0.02)] {
        boat.add(&cuboid(0.09, 0.105, 0.07), at(bx, 0.53, bz), hex(0xf2efe8));
    }
    // Coiled hemp painter line at the bow
    boat.add(
        &torus(0.14, 0.032, 4, 10, std::f32::consts::TAU),
        trs([1.15, 0.27, 0.14], [FRAC_PI_2, 0.0, 0.0], [1.0; 3]),
        hex(0xb79b6b),
    );
    // Stowed emergency oar along port inner tube
    boat.add(
        &cuboid(1.55, 0.04, 0.04),
        at(-0.05, 0.50, -0.38),
        hex(0xc2c6ca),
    );
    boat.add(
        &cuboid(0.36, 0.02, 0.14),
        at(0.78, 0.50, -0.38),
        hex(0xe26218),
    );
    // Rigid stern transom & detailed outboard motor (facing rearward toward -X)
    boat.add(&cuboid(0.14, 0.58, 1.12), at(-1.26, 0.36, 0.0), hull_col);
    boat.add(
        &cuboid(0.42, 0.36, 0.28),
        at(-1.46, 0.72, 0.0),
        hex(0x262a30),
    );
    boat.add(
        &cuboid(0.43, 0.07, 0.29),
        at(-1.46, 0.74, 0.0),
        hex(0xc83226),
    );
    boat.add(
        &cuboid(0.12, 0.54, 0.10),
        at(-1.42, 0.30, 0.0),
        hex(0x464c52),
    );
    boat.add(
        &cuboid(0.24, 0.03, 0.18),
        at(-1.45, 0.14, 0.0),
        hex(0x464c52),
    );
    boat.add(
        &cylinder(0.05, 0.02, 0.18, 6),
        trs([-1.54, 0.06, 0.0], [0.0, 0.0, FRAC_PI_2], [1.0; 3]),
        hex(0x202226),
    );
    // Steering tiller arm extending forward into the stern bench
    boat.add(
        &cuboid(0.55, 0.045, 0.045),
        trs([-1.06, 0.64, 0.08], [0.0, 0.0, 0.18], [1.0; 3]),
        hex(0x1f2226),
    );

    // ---- Dadaocheng Timber Wharf Jetty (x in [-4.35, -1.95], z in [-1.25, +1.25])
    let stringer_col = hex(0x4a3420);
    let piling_col = hex(0x3d2c1c);
    // Creosote timber pilings + damp moss collars + metal cap plates
    for (x, z) in [
        (-2.08_f32, 1.12_f32),
        (-2.08, -1.12),
        (-3.16, 1.12),
        (-3.16, -1.12),
        (-4.24, 1.12),
        (-4.24, -1.12),
    ] {
        boat.add(&cylinder(0.095, 0.105, 1.25, 7), at(x, 0.18, z), piling_col);
        boat.add(
            &cylinder(0.102, 0.106, 0.24, 7),
            at(x, -0.02, z),
            hex(0x394b34),
        );
        boat.add(
            &cylinder(0.11, 0.11, 0.05, 7),
            at(x, 0.81, z),
            hex(0x52565a),
        );
    }
    // Longitudinal timber under-deck stringers & diagonal cross braces
    for z in [-0.88_f32, 0.0, 0.88] {
        boat.add(&cuboid(2.42, 0.12, 0.12), at(-3.16, 0.24, z), stringer_col);
    }
    boat.add(
        &cuboid(0.08, 0.10, 2.18),
        trs([-2.08, 0.14, 0.0], [0.12, 0.0, 0.0], [1.0; 3]),
        stringer_col,
    );
    // 7 varied cypress wharf deck planks + edge wheel-guard curbs
    for i in 0..7 {
        let tone = [0x735234, 0x66482d, 0x7d5b3b][i % 3];
        boat.add(
            &cuboid(0.32, 0.085, 2.38),
            place(-2.08 - i as f32 * 0.36, 0.34, 0.0, 0.0),
            hex(tone),
        );
    }
    for sz in [-1.14_f32, 1.14] {
        boat.add(
            &cuboid(2.42, 0.09, 0.11),
            at(-3.16, 0.42, sz),
            hex(0x5a4028),
        );
    }
    // Mooring bollards with coiled hemp line running toward the RHIB transom
    for bz in [-0.78_f32, 0.78] {
        boat.add(
            &cylinder(0.07, 0.08, 0.34, 6),
            at(-2.06, 0.55, bz),
            hex(0x2e3134),
        );
        boat.add(
            &torus(0.11, 0.025, 4, 10, std::f32::consts::TAU),
            trs([-2.06, 0.42, bz], [FRAC_PI_2, 0.0, 0.0], [1.0; 3]),
            hex(0xb79b6b),
        );
    }
    boat.add(
        &cuboid(0.72, 0.028, 0.028),
        trs([-1.68, 0.44, 0.68], [0.0, 0.16, 0.04], [1.0; 3]),
        hex(0xb79b6b),
    );
    // Emergency water supply drum & waterproof medical drybox on the dock deck
    boat.add(
        &cylinder(0.22, 0.22, 0.56, 8),
        at(-3.65, 0.66, 0.72),
        hex(0x2d5e8e),
    );
    boat.add(
        &cuboid(0.46, 0.24, 0.34),
        at(-3.18, 0.50, 0.74),
        hex(0xd86018),
    );
    // Unlit Dadaocheng-style dark-iron riverside dock post lamp (emissive-free glass, zero lights)
    boat.add(
        &cylinder(0.032, 0.045, 1.75, 6),
        at(-4.16, 1.24, -0.96),
        hex(0x2a2d30),
    );
    boat.add(
        &cuboid(0.22, 0.24, 0.22),
        at(-4.16, 2.15, -0.96),
        hex(0xe8b864),
    );
    boat.add(
        &cuboid(0.28, 0.06, 0.28),
        at(-4.16, 2.30, -0.96),
        hex(0x2a2d30),
    );

    boat
}

pub(super) fn spawn_evac(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let sites = super::world().plan_evac();
    info!(
        "evac sites: heli {:?}, boat {:?}",
        sites.heli,
        sites.boat_spots.iter().map(|s| s.pos).collect::<Vec<_>>()
    );
    let lit = mats.add(StandardMaterial {
        perceptual_roughness: 0.8,
        ..default()
    });
    let tex = |img: Image, images: &mut Assets<Image>, mats: &mut Assets<StandardMaterial>| {
        mats.add(StandardMaterial {
            base_color_texture: Some(images.add(img)),
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        })
    };
    let h_mat = tex(h_texture(), &mut images, &mut mats);
    let sign_mat = tex(sign_texture(), &mut images, &mut mats);

    // Helipad: H plate, pulsing ring, windsock mast, braced EVAC sign, perimeter cones, red flare.
    let props = build_helipad_props_mesh();
    let flag = build_windsock_mesh();
    let ring = torus(5.6, 0.4, 2, 40, std::f32::consts::TAU);
    let mut ring_flat = MeshBuf::default();
    ring_flat.add_white(
        &ring,
        trs([0.0, 0.06, 0.0], [FRAC_PI_2, 0.0, 0.0], [1.0, 1.0, 0.05]),
    );
    let h = sites.heli;
    commands
        .spawn((
            EvacMarker::Heli,
            Transform::from_xyz(h.x, 0.0, h.y),
            Visibility::Visible,
        ))
        .with_children(|c| {
            c.spawn((
                Mesh3d(meshes.add(plane(4.0, 4.0).into_mesh())),
                MeshMaterial3d(h_mat),
                Transform::from_xyz(0.0, 0.05, 0.0)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                NotShadowCaster,
            ));
            c.spawn((
                Mesh3d(meshes.add(props.into_mesh())),
                MeshMaterial3d(lit.clone()),
                Transform::default(),
            ));
            c.spawn((
                EvacFlag,
                Mesh3d(meshes.add(flag.into_mesh())),
                MeshMaterial3d(mats.add(StandardMaterial {
                    emissive: LinearRgba::rgb(0.24, 0.11, 0.0),
                    ..default()
                })),
                Transform::from_xyz(6.5, 4.65, 0.0),
            ));
            c.spawn((
                Mesh3d(meshes.add(plane(3.4, 0.85).into_mesh())),
                MeshMaterial3d(sign_mat),
                Transform::from_xyz(-6.5, 2.2, 0.0),
            ));
            c.spawn((
                EvacRing,
                Mesh3d(meshes.add(ring_flat.into_mesh())),
                MeshMaterial3d(mats.add(StandardMaterial {
                    base_color: Color::srgba(0.25, 1.0, 0.44, 0.7),
                    unlit: true,
                    alpha_mode: AlphaMode::Blend,
                    ..default()
                })),
                Transform::default(),
                Visibility::Hidden,
                NotShadowCaster,
            ));
            c.spawn((
                EvacFlare,
                PointLight {
                    color: Color::srgb(1.0, 0.19, 0.13),
                    intensity: 0.0,
                    range: 30.0,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Mesh3d(meshes.add(sphere(0.25, 8, 6).into_mesh())),
                MeshMaterial3d(mats.add(StandardMaterial {
                    base_color: Color::srgb(1.0, 0.25, 0.13),
                    unlit: true,
                    ..default()
                })),
                Transform::from_xyz(0.0, 1.2, 3.0),
                Visibility::Hidden,
            ));
        });

    // Boat: moored rescue RHIB beside the Dadaocheng-style timber wharf jetty.
    let boat = build_boat_and_wharf_mesh();
    let b = sites.boat_hull();
    commands.spawn((
        EvacMarker::Boat,
        Mesh3d(meshes.add(boat.into_mesh())),
        MeshMaterial3d(lit),
        Transform::from_xyz(b.x, 0.0, b.y),
        if sites.boat_visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        },
    ));
    commands.insert_resource(sites);
}

/// buildEvacZone.update: ring and flare only while open; ring pulses, flare flickers, flag sways.
#[allow(clippy::type_complexity)]
pub(super) fn update_evac(
    time: Res<Time>,
    sites: Option<Res<EvacSites>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut ring: Query<
        (&mut Visibility, &MeshMaterial3d<StandardMaterial>),
        (With<EvacRing>, Without<EvacFlare>),
    >,
    mut flare: Query<(&mut Visibility, &mut PointLight), (With<EvacFlare>, Without<EvacRing>)>,
    mut flag: Query<&mut Transform, With<EvacFlag>>,
    mut boat: Query<
        (&EvacMarker, &mut Transform, &mut Visibility),
        (Without<EvacFlag>, Without<EvacRing>, Without<EvacFlare>),
    >,
) {
    let Some(sites) = sites else { return };
    let t = time.elapsed_secs();
    let open = sites.heli_open;
    let vis = if open {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for (mut v, m) in &mut ring {
        v.set_if_neq(vis);
        if open && let Some(mut m) = mats.get_mut(&m.0) {
            m.base_color.set_alpha(0.45 + 0.3 * (t * 3.0).sin());
        }
    }
    for (mut v, mut l) in &mut flare {
        v.set_if_neq(vis);
        // three: 40 + sin(t·23)·15 + rand·10 candela-ish; Bevy wants lumens.
        let k = (t * 23.0).sin() * 15.0 + (t * 71.3).sin().abs() * 10.0;
        l.intensity = if open { (40.0 + k) * 4_000.0 } else { 0.0 };
    }
    for mut f in &mut flag {
        f.rotation = Quat::from_rotation_y((t * 2.0).sin() * 0.2);
    }
    if sites.is_changed() {
        let b = sites.boat_hull();
        for (m, mut tf, mut v) in &mut boat {
            if *m == EvacMarker::Boat {
                tf.translation = Vec3::new(b.x, 0.0, b.y);
                v.set_if_neq(if sites.boat_visible {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn evac_sites_are_west_and_clear() {
        let w = super::super::world();
        let s = w.plan_evac();
        println!("heli {:?}", s.heli);
        for b in &s.boat_spots {
            println!("boat {} {:?}", b.name_en, b.pos);
        }
        assert!(w.bld_at(s.heli).is_none());
        assert!(s.heli.x < w.spawn.x);
        for b in &s.boat_spots {
            assert!(w.bld_at(b.pos).is_none());
        }
    }

    #[test]
    fn evac_wharf_rhib_and_helipad_meshes_are_valid_and_bounded() {
        for (name, m, y_min, y_max) in [
            (
                "helipad_props",
                super::build_helipad_props_mesh(),
                -0.05,
                5.2,
            ),
            ("windsock", super::build_windsock_mesh(), -0.45, 0.35),
            ("boat_wharf", super::build_boat_and_wharf_mesh(), -0.55, 2.5),
        ] {
            assert!(!m.is_empty(), "{name} should not be empty");
            assert!(
                m.pos.iter().all(|p| p.iter().all(|v| v.is_finite())),
                "{name} contains non-finite vertices"
            );
            assert!(
                m.idx.iter().all(|&i| (i as usize) < m.pos.len()),
                "{name} contains out-of-range index"
            );
            let (lo, hi) = m.aabb();
            assert!(
                lo.y >= y_min && hi.y <= y_max,
                "{name} y bounds {lo:?}..{hi:?}"
            );
        }
        let h_img = super::h_texture();
        assert_eq!(h_img.width(), 128);
        assert_eq!(h_img.height(), 128);
        let sign_img = super::sign_texture();
        assert_eq!(sign_img.width(), 256);
        assert_eq!(sign_img.height(), 64);
    }
}
