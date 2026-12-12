//! Stream the eight surrounding tiles and the player's tile; at most one new
//! tile is uploaded per frame. Static collision and campaign ownership outlive meshes.
use super::{
    MapMaterials, MapStreaming, Mat, Parts,
    data::{pip, seg_dist},
    detail::Mulberry,
    districts::{self, Air, Atlas, Key, TILE, Tile},
    forest,
    occlusion::CutawayMaterials,
    spawn_parts_cutaway,
};
use crate::{
    geom::{self, MeshBuf},
    player::Player,
    sectors::{CORE_MAX, CORE_MIN, in_core},
    survival::TRADE_SPOTS,
};
use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use std::{collections::BTreeMap, f32::consts::FRAC_PI_2};

#[derive(Resource, Default)]
pub(super) struct Resident {
    live: BTreeMap<Key, Entity>,
    pending: Option<(Key, Task<Parts>)>,
}
fn origin(k: Key) -> Vec2 {
    Vec2::new(k.0 as f32, k.1 as f32) * TILE
}
fn wanted(p: Vec2) -> Vec<Key> {
    let (cx, cz) = districts::key(p, TILE);
    let mut wanted = Vec::with_capacity(9);
    for x in cx - 1..=cx + 1 {
        for z in cz - 1..=cz + 1 {
            let lo = origin((x, z));
            let hi = lo + TILE;
            if lo.cmpge(districts::MIN).all()
                && hi.cmple(districts::MAX).all()
                && !(lo.cmpge(CORE_MIN).all() && hi.cmple(CORE_MAX).all())
            {
                wanted.push((x, z));
            }
        }
    }
    wanted.sort_by(|&a, &b| {
        (origin(a) + TILE * 0.5)
            .distance_squared(p)
            .total_cmp(&(origin(b) + TILE * 0.5).distance_squared(p))
    });
    wanted
}
/// The outer tiles within `radius` of `p` that are on screen, and how many
/// there are. Past the hand-built map there are no chunks: these are the
/// streets a loading screen waits for there.
pub(super) fn near_counts(resident: &Resident, p: Vec2, radius: f32) -> (usize, usize) {
    let mut counts = (0, 0);
    for k in wanted(p) {
        let lo = origin(k);
        let gap = (lo - p).max(p - (lo + TILE)).max(Vec2::ZERO);
        if gap.length() < radius {
            counts.1 += 1;
            counts.0 += usize::from(resident.live.contains_key(&k));
        }
    }
    counts
}

pub(super) fn stream(
    mut commands: Commands,
    cfg: Res<MapStreaming>,
    mut resident: ResMut<Resident>,
    mut meshes: ResMut<Assets<Mesh>>,
    mats: Option<Res<MapMaterials>>,
    cutaway_mats: Option<Res<CutawayMaterials>>,
    player: Option<Single<&Transform, With<Player>>>,
) {
    let (Some(mats), Some(player)) = (mats, player) else {
        return;
    };
    if !cfg.enabled {
        return;
    }
    let wanted = wanted(player.translation.xz());
    resident.live.retain(|k, e| {
        if wanted.contains(k) {
            true
        } else {
            commands.entity(*e).despawn();
            false
        }
    });
    if resident
        .pending
        .as_ref()
        .is_some_and(|(k, _)| !wanted.contains(k))
    {
        resident.pending = None;
    }
    if let Some((k, task)) = resident.pending.as_mut()
        && let Some(parts) = check_ready(task)
    {
        let k = *k;
        let root = commands
            .spawn((Transform::default(), Visibility::default()))
            .with_children(|c| {
                spawn_parts_cutaway(c, &mut meshes, &mats, cutaway_mats.as_deref(), parts, ());
            })
            .id();
        resident.live.insert(k, root);
        resident.pending = None;
    }
    if resident.pending.is_none()
        && let Some(&k) = wanted.iter().find(|k| !resident.live.contains_key(k))
    {
        resident.pending = Some((
            k,
            AsyncComputeTaskPool::get().spawn(async move { build(k) }),
        ));
    }
}
fn cap(p: &[Vec2], y: f32) -> MeshBuf {
    let xy: Vec<_> = p.iter().map(|v| Vec2::new(v.x, -v.y)).collect();
    geom::shape(&xy).transformed(geom::at(0., y, 0.) * Mat4::from_rotation_x(-FRAC_PI_2))
}
fn box_at(out: &mut Parts, p: Vec2, y: f32, size: Vec3, color: u32) {
    out.add(
        Mat::VCol,
        &geom::cuboid(size.x, size.y, size.z),
        geom::at(p.x, y, p.y),
        geom::hex(color),
    );
}
fn stall(out: &mut Parts, p: Vec2, bright: bool) {
    for x in [-1.5, 1.5] {
        for z in [-0.9, 0.9] {
            box_at(
                out,
                p + Vec2::new(x, z),
                1.2,
                Vec3::new(0.07, 2.4, 0.07),
                0x4a5557,
            );
        }
    }
    for i in 0..7 {
        let color = if i % 2 == 0 {
            if bright { 0xae452f } else { 0x326960 }
        } else {
            0xe3cfa6
        };
        box_at(
            out,
            p + Vec2::new(i as f32 * 0.5 - 1.5, 0.),
            2.43,
            Vec3::new(0.51, 0.13, 2.25),
            color,
        );
    }
    box_at(
        out,
        p + Vec2::new(0., 0.65),
        0.78,
        Vec3::new(3.0, 0.14, 0.54),
        0x8a5d3e,
    );
}
/// The Web's `seeded(key)` (district.ts): FNV-1a over the key, then mulberry32.
fn seeded(key: &str) -> Mulberry {
    Mulberry(
        key.bytes()
            .fold(2166136261u32, |h, c| (h ^ c as u32).wrapping_mul(16777619)),
    )
}
/// How far `p` is from the edge of the nearest road of its tile or the tiles
/// round it (district.ts `roadDist`: centre distance less half the width).
fn road_gap(city: &Atlas, p: Vec2) -> f32 {
    let (kx, kz) = districts::key(p, TILE);
    let mut best = f32::MAX;
    for x in kx - 1..=kx + 1 {
        for z in kz - 1..=kz + 1 {
            for r in city.tiles.get(&(x, z)).iter().flat_map(|t| &t.roads) {
                best = best.min(seg_dist(p, r.a, r.b) - r.width * 0.5);
            }
        }
    }
    best
}
/// v24.35 the trees of a wood, as the Web plants them on a desktop: 260 tries
/// from the tile's own stream (`wood:<tile>`), off the paths, the parks and
/// the houses; four in five a park tree (`Forest.park`), the rest shrubs. (A
/// phone's browser stops at 110, the first 110 of these: seen from above,
/// that is a lawn with trees on it, not a wood.)
/// They are only drawn: like the parks' trees here, nothing walks into them.
/// Returns how many were planted.
fn plant_wood(out: &mut Parts, k: Key, t: &Tile, city: &Atlas) -> usize {
    let mut planted = 0;
    if t.woods.is_empty() {
        return planted;
    }
    let mut r = seeded(&format!("wood:{}_{}", k.0, k.1));
    let centre = origin(k) + TILE * 0.5;
    for _ in 0..260 {
        let p = centre + Vec2::new(r.f() - 0.5, r.f() - 0.5) * TILE;
        let v = r.f();
        if in_core(p) || !t.woods.iter().any(|w| pip(p, w)) {
            continue;
        }
        if road_gap(city, p) < 1.6 || t.parks.iter().any(|q| pip(p, q)) || city.inside_building(p) {
            continue;
        }
        planted += 1;
        if v < 0.8 {
            forest::park(out, p, &mut || r.f());
        } else {
            forest::shrub(out, p, &mut || r.f());
        }
    }
    planted
}
/// The linear colour `c` as a multiple of the grass texture's own green.
fn on_grass(c: u32) -> [f32; 4] {
    let (a, g) = (geom::hex(c), geom::hex(GRASS));
    [a[0] / g[0], a[1] / g[1], a[2] / g[2], 1.]
}
/// The colour the grass texture is painted in (district.ts `lawnMat`).
const GRASS: u32 = 0x6d8a4c;
/// Lights along an airfield's long painted lines (the runway's edges and
/// centre line, the taxiways' lines), every 30 m, set on the line.
fn line_lights(out: &mut Parts, p: &[Vec2]) {
    let Some(side) = p
        .iter()
        .zip(p.iter().cycle().skip(1))
        .map(|(a, b)| *b - *a)
        .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
    else {
        return;
    };
    let d = side.normalize_or_zero();
    let n = d.perp();
    let span = |axis: Vec2| {
        p.iter()
            .map(|v| v.dot(axis))
            .fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)))
    };
    let ((lo, hi), (across_lo, across_hi)) = (span(d), span(n));
    if hi - lo < 20. || across_hi - across_lo > 2.5 {
        return;
    }
    let across = (across_lo + across_hi) * 0.5;
    let stud = geom::cylinder(0.16, 0.19, 0.34, 6);
    // stations counted from the world's origin, so the pieces a tile edge
    // cuts a line into keep one spacing
    let mut s = (lo / 30.).ceil() * 30.;
    while s <= hi {
        let at = d * s + n * across;
        out.add(Mat::Lamp, &stud, geom::at(at.x, 0.17, at.y), [1.; 4]);
        s += 30.;
    }
}
fn build(k: Key) -> Parts {
    let city = districts::atlas();
    let mut out = Parts::default();
    let lo = origin(k);
    let ground = geom::plane(TILE, TILE)
        .transformed(
            geom::at(lo.x + TILE / 2., -0.04, lo.y + TILE / 2.) * Mat4::from_rotation_x(-FRAC_PI_2),
        )
        .map_uv(|_, p| [p[0] / 8., p[2] / 8.]);
    out.get(Mat::Ground).append(ground);
    if let Some(t) = city.tiles.get(&k) {
        // v24.35 woodland under the parks; an airfield's lawn, the paving over
        // it and the runway's paint on that (district.ts `woodMat`, `lawnMat`,
        // `pavedMat`, `paintMat`)
        let grass_uv = |_, p: [f32; 3]| [p[0] / 16., p[2] / 16.];
        for wood in &t.woods {
            out.get(Mat::Grass)
                .append(cap(wood, -0.03).map_uv(grass_uv).tinted(on_grass(0x486438)));
        }
        for (piece, p) in &t.air {
            match piece {
                Air::Lawn => out.get(Mat::Grass).append(cap(p, -0.024).map_uv(grass_uv)),
                Air::Paved => out
                    .get(Mat::Tarmac)
                    .append(cap(p, -0.018).map_uv(|_, p| [p[0] / 20., p[2] / 20.])),
                Air::Marks => {
                    out.get(Mat::Marking)
                        .append(cap(p, -0.012).tinted(geom::hex(0xd9d7cf)));
                    line_lights(&mut out, p);
                }
            }
        }
        let mut planting = seeded(&format!("park:{}_{}", k.0, k.1));
        for park in &t.parks {
            out.get(Mat::Grass)
                .append(cap(park, 0.008).map_uv(grass_uv).tinted(on_grass(0x718663)));
            // Small planted clusters follow the actual park footprint, including Youth Park.
            for x in 0..8 {
                for z in 0..8 {
                    let p = lo + Vec2::new(x as f32 * 25. + 13., z as f32 * 25. + 8.);
                    if pip(p, park)
                        && !city.inside_building(p)
                        // nothing is planted on an airfield
                        && !t.air.iter().any(|(_, a)| pip(p, a))
                        && t.roads
                            .iter()
                            .all(|r| super::data::seg_dist(p, r.a, r.b) > r.width * 0.5 + 2.)
                    {
                        // the Web's park mix, from a stream of the tile's own
                        forest::park(&mut out, p, &mut || planting.f());
                    }
                }
            }
        }
        plant_wood(&mut out, k, t, city);
        for r in &t.roads {
            let dir = (r.b - r.a).normalize_or_zero();
            let n = Vec2::new(-dir.y, dir.x);
            let strip =
                |w: f32, y: f32| cap(&[r.a - n * w, r.a + n * w, r.b + n * w, r.b - n * w], y);
            // Shared materials and a thin sidewalk lip distinguish alleys from broad streets.
            out.get(Mat::Walk).append(strip(r.width * 0.5 + 0.7, 0.018));
            out.get(Mat::Road)
                .append(strip(r.width * 0.5, 0.035).map_uv(|_, p| [p[0] / 6., p[2] / 6.]));
        }
        for (i, (floors, p)) in t.buildings.iter().enumerate() {
            let h = *floors as f32 * 3.1;
            let tint = [0xbab2a6, 0xcfbda9, 0xa5aaa4, 0xb39786][i % 4];
            let winding = geom::signed_area(p).signum();
            for (&a, &b) in p.iter().zip(p.iter().cycle().skip(1)) {
                let d = b - a;
                if d.length_squared() < 0.01 {
                    continue;
                }
                let n = Vec2::new(d.y, -d.x).normalize() * winding;
                let start = out.get(Mat::Wall((i % 3) as u8));
                let base = start.vcount() as u32;
                for (at, y, u) in [
                    (a, 0., 0.),
                    (b, 0., d.length()),
                    (b, h, d.length()),
                    (a, h, 0.),
                ] {
                    start.pos.push([at.x, y, at.y]);
                    start.nrm.push([n.x, 0., n.y]);
                    start.uv.push([u / 4., y / 3.1]);
                    start.col.push(geom::hex(tint));
                }
                let indices = if winding > 0. {
                    [0, 2, 1, 0, 3, 2]
                } else {
                    [0, 1, 2, 0, 2, 3]
                };
                start.idx.extend(indices.map(|j| base + j));
            }
            out.get(Mat::Roof((i % 3) as u8))
                .append(cap(p, h).map_uv(|_, p| [p[0] / 6., p[2] / 6.]));
        }
    }
    let market = Vec2::from_array(TRADE_SPOTS[1].pos);
    if districts::key(market, TILE) == k {
        for x in [-3.4, 0., 3.4] {
            stall(&mut out, market + Vec2::new(x, 2.2), true);
        }
    }
    for &(id, p) in &city.caches {
        if districts::key(p, TILE) == k {
            if [6, 8, 9, 10, 12].contains(&id) {
                stall(&mut out, p, false);
            } else {
                box_at(
                    &mut out,
                    p + Vec2::new(0., 0.8),
                    0.4,
                    Vec3::new(2.2, 0.8, 0.6),
                    0x70664c,
                );
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hillsides_are_woods_with_trees_and_the_airfield_is_paved() {
        let city = districts::atlas();
        // 象山 (district.ts check: the tile the player stands in has 25 trees or more)
        let k = districts::key(Vec2::new(7100.0, 1700.0), TILE);
        let t = &city.tiles[&k];
        assert!(!t.woods.is_empty());
        let planted = plant_wood(&mut Parts::default(), k, t, city);
        assert!(planted >= 25, "{planted}");
        // the same tile plants the same trees
        assert_eq!(plant_wood(&mut Parts::default(), k, t, city), planted);
        // the hillsides of 大安 and 中山 too, 陽明山 and 內湖's hills, and those of
        // 文山 (貓空), 南港 and 北投 (大屯山)
        for (zh, n) in [
            ("大安區", 1),
            ("中山區", 1),
            ("信義區", 50),
            ("士林區", 1000),
            ("內湖區", 400),
            ("文山區", 500),
            ("南港區", 250),
            ("北投區", 800),
        ] {
            let ring = districts::rings().iter().find(|d| d.zh == zh).unwrap();
            let woods = city
                .tiles
                .values()
                .flat_map(|t| &t.woods)
                .filter(|w| ring.contains(w.iter().copied().sum::<Vec2>() / w.len() as f32))
                .count();
            assert!(woods >= n, "{zh}: {woods}");
        }
        // the deep hills have tiles of woods alone, with trees on them
        let alone: Vec<_> = city
            .tiles
            .iter()
            .filter(|(_, t)| t.buildings.is_empty() && t.roads.is_empty() && !t.woods.is_empty())
            .collect();
        assert!(alone.len() > 300, "{}", alone.len());
        let trees: usize = alone
            .iter()
            .map(|(k, t)| plant_wood(&mut Parts::default(), **k, t, city))
            .sum();
        assert!(trees > alone.len() * 50, "{trees}");
        // 松山機場: paving (a 2.6 km runway alone is 156,000 m²), paint and lawns,
        // and no wood on it
        let area = |kind: Air| -> f32 {
            city.tiles
                .values()
                .flat_map(|t| &t.air)
                .filter(|(a, _)| *a == kind)
                .map(|(_, p)| geom::signed_area(p).abs())
                .sum()
        };
        assert!(area(Air::Paved) > 150_000.0, "{}", area(Air::Paved));
        assert!(area(Air::Marks) > 1_000.0 && area(Air::Lawn) > 100_000.0);
        for t in city.tiles.values().filter(|t| !t.air.is_empty()) {
            for w in &t.woods {
                let mid = w.iter().copied().sum::<Vec2>() / w.len() as f32;
                assert!(!t.air.iter().any(|(_, a)| pip(mid, a)));
            }
        }
        // the thickest wood stays within what a phone draws for one tile
        let (trees, densest) = city
            .tiles
            .iter()
            .filter(|(_, t)| !t.woods.is_empty())
            .map(|(k, t)| (plant_wood(&mut Parts::default(), *k, t, city), *k))
            .max()
            .unwrap();
        let verts: usize = build(densest).0.values().map(MeshBuf::vcount).sum();
        eprintln!("the thickest wood, {densest:?}: {trees} trees, {verts} vertices");
        assert!(trees > 150 && verts < 150_000, "{trees} {verts}");
        // the runway's and the taxiways' lines are lit
        let stud = geom::cylinder(0.16, 0.19, 0.34, 6).vcount();
        let lights: usize = city
            .tiles
            .iter()
            .filter(|(_, t)| t.air.iter().any(|(a, _)| *a == Air::Marks))
            .map(|(&k, _)| build(k).0.get(&Mat::Lamp).map_or(0, MeshBuf::vcount) / stud)
            .sum();
        assert!(lights > 150, "{lights}");
    }
}
