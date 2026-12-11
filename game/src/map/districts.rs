//! Offline, 200 m Web district tiles outside the historic hand-built core:
//! 萬華 and, as on the Web, 中正 and 大同 (v24.33), 大安 and 中山 (v24.34),
//! 松山 and 信義 (v24.35), 士林 and 內湖 (v24.36) and 文山, 南港 and 北投
//! (v24.37: the whole of Taipei's twelve) next to it
//! (`tools/bake_districts.py`). The same baked footprints drive rendering,
//! collision and the paper map. Since v24.35 a tile also has the woods of the
//! hillsides and the pieces of 松山機場 on it; in the deep hills (陽明山, and
//! those of 文山, 南港 and 北投) a tile can be woods alone.
use super::data::{Seg, pip, road_w};
use crate::sectors::{SECTORS, sector_of};
use bevy::prelude::*;
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

/// The world: every baked district, out to whole tiles (`BOUNDS` in the bake).
pub const MIN: Vec2 = Vec2::new(-4800.0, -18800.0);
pub const MAX: Vec2 = Vec2::new(16600.0, 9000.0);
pub const TILE: f32 = 200.0;
pub const GUARDS: usize = 5;
pub const FIRST_ID: u32 = 100_000;
pub type Key = (i32, i32);
const CELL: f32 = super::data::CELL;

#[derive(Default)]
pub struct Tile {
    pub buildings: Vec<(u8, Vec<Vec2>)>,
    pub roads: Vec<Road>,
    pub parks: Vec<Vec<Vec2>>,
    /// v24.35 the woods of the hillsides (四獸山, and those of 大安 and 中山;
    /// v24.36 陽明山 and the hills of 內湖; v24.37 those of 文山, 南港 and
    /// 北投: 貓空, 中研院's, 大屯山)
    pub woods: Vec<Vec<Vec2>>,
    /// v24.35 the pieces of an airfield (松山機場) on this tile
    pub air: Vec<(Air, Vec<Vec2>)>,
}
/// What a piece of an airfield is (the Web's `air.lawn`, `air.paved`, `air.marks`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Air {
    Lawn,
    /// runway, taxiways and aprons
    Paved,
    /// the runway's paint
    Marks,
}
pub struct Road {
    pub a: Vec2,
    pub b: Vec2,
    pub width: f32,
    pub name: String,
}

pub struct StreetSupply {
    pub id: String,
    pub at: Vec2,
    pub kind: &'static str,
    pub zh: &'static str,
    pub en: &'static str,
}
pub struct Post {
    pub id: u32,
    pub at: Vec2,
}
pub struct Atlas {
    pub tiles: BTreeMap<Key, Tile>,
    pub posts: Vec<Post>,
    pub caches: Vec<(usize, Vec2)>,
    pub street_supplies: Vec<StreetSupply>,
    walls: Vec<Seg>,
    edges: HashMap<Key, Vec<u32>>,
    footprints: HashMap<Key, Vec<(Key, usize)>>,
}
pub fn atlas() -> &'static Atlas {
    static DATA: OnceLock<Atlas> = OnceLock::new();
    DATA.get_or_init(Atlas::load)
}
/// One district's boundary, as the Web's district index has it (萬華區 first).
pub struct District {
    pub zh: &'static str,
    pub en: &'static str,
    pub ring: Vec<Vec2>,
    pub lo: Vec2,
    pub hi: Vec2,
}

impl District {
    pub fn contains(&self, p: Vec2) -> bool {
        p.cmpge(self.lo).all() && p.cmple(self.hi).all() && pip(p, &self.ring)
    }

    /// The middle of its outline, where the paper map writes its name.
    pub fn middle(&self) -> Vec2 {
        self.ring.iter().copied().sum::<Vec2>() / self.ring.len() as f32
    }
}

/// The baked districts' boundaries. Kept apart from the tiles so that
/// [`sector_of`], which the tile loader calls, can use them.
pub fn rings() -> &'static [District] {
    static DATA: OnceLock<Vec<District>> = OnceLock::new();
    DATA.get_or_init(|| {
        #[derive(serde::Deserialize)]
        struct Raw {
            zh: String,
            en: String,
            ring: Vec<[f32; 2]>,
        }
        let raw: Vec<Raw> =
            serde_json::from_slice(include_bytes!("../../../assets/data/district-rings.json"))
                .expect("baked district boundaries");
        raw.into_iter()
            .map(|d| {
                let ring: Vec<Vec2> = d.ring.into_iter().map(Vec2::from_array).collect();
                let lo = ring.iter().copied().fold(Vec2::splat(f32::MAX), Vec2::min);
                let hi = ring.iter().copied().fold(Vec2::splat(f32::MIN), Vec2::max);
                District {
                    zh: d.zh.leak(),
                    en: d.en.leak(),
                    ring,
                    lo,
                    hi,
                }
            })
            .collect()
    })
}

pub fn key(p: Vec2, size: f32) -> Key {
    ((p.x / size).floor() as i32, (p.y / size).floor() as i32)
}
fn cells(lo: Vec2, hi: Vec2) -> impl Iterator<Item = Key> {
    let (a, b) = (key(lo, CELL), key(hi, CELL));
    (a.0..=b.0).flat_map(move |x| (a.1..=b.1).map(move |z| (x, z)))
}
type RawTile = (
    i32,
    i32,
    Vec<(u8, Vec<[f32; 2]>)>,
    Vec<([f32; 2], [f32; 2], String, String)>,
    Vec<Vec<[f32; 2]>>,
    Vec<Vec<[f32; 2]>>,
    Vec<(u8, Vec<[f32; 2]>)>,
);
fn ring(raw: Vec<[f32; 2]>) -> Vec<Vec2> {
    raw.into_iter().map(Vec2::from_array).collect()
}

impl Atlas {
    fn load() -> Self {
        let raw: Vec<RawTile> =
            serde_json::from_slice(include_bytes!("../../../assets/data/taipei-districts.json"))
                .expect("baked district tiles");
        let mut city = Self {
            tiles: BTreeMap::new(),
            posts: vec![],
            caches: vec![],
            street_supplies: vec![],
            walls: vec![],
            edges: HashMap::new(),
            footprints: HashMap::new(),
        };
        // the loading bar: tiles first, then the posts (about a tenth)
        let total = raw.len() + raw.len() / 10;
        for (n, (x, z, buildings, roads, parks, woods, air)) in raw.into_iter().enumerate() {
            crate::boot::world_part(n, total);
            let mut t = Tile::default();
            for (i, (floors, p)) in buildings.into_iter().enumerate() {
                let p = ring(p);
                let mut lo = p[0];
                let mut hi = p[0];
                for (&a, &b) in p.iter().zip(p.iter().cycle().skip(1)) {
                    lo = lo.min(a);
                    hi = hi.max(a);
                    let id = city.walls.len() as u32;
                    city.walls.push(Seg {
                        a,
                        b,
                        h: None,
                        bld: None,
                    });
                    for k in cells(a.min(b), a.max(b)) {
                        city.edges.entry(k).or_default().push(id);
                    }
                }
                for k in cells(lo, hi) {
                    city.footprints.entry(k).or_default().push(((x, z), i));
                }
                t.buildings.push((floors, p));
            }
            for (a, b, kind, name) in roads {
                if let Some(width) = road_w(&kind) {
                    t.roads.push(Road {
                        a: Vec2::from_array(a),
                        b: Vec2::from_array(b),
                        width,
                        name,
                    });
                }
            }
            t.parks = parks.into_iter().map(ring).collect();
            t.woods = woods.into_iter().map(ring).collect();
            t.air = air
                .into_iter()
                .map(|(kind, p)| ([Air::Lawn, Air::Paved, Air::Marks][kind as usize], ring(p)))
                .collect();
            city.tiles.insert((x, z), t);
        }
        for (&(x, z), tile) in &city.tiles {
            let mut placed = Vec::new();
            for r in &tile.roads {
                if r.width < 4.0 || r.a.distance(r.b) < 10.0 {
                    continue;
                }
                let at = r.a.midpoint(r.b) + (r.b - r.a).normalize().perp() * (r.width * 0.5 + 0.7);
                if super::districts::key(at, TILE) != (x, z)
                    || crate::sectors::in_core(at)
                    || !city.clear(at, 1.)
                    || placed.iter().any(|p: &Vec2| p.distance(at) < 40.)
                    || at.distance(Vec2::from_array(crate::survival::TRADE_SPOTS[1].pos)) < 8.
                {
                    continue;
                }
                let slot = placed.len();
                let (kind, zh, en) = match (x + z + slot as i32).rem_euclid(4) {
                    0 => ("pharmacy", "藥局貨箱", "Pharmacy crate"),
                    1 => ("home", "街坊置物箱", "Neighbour's supply box"),
                    _ => ("store", "商店貨箱", "Shop crate"),
                };
                city.street_supplies.push(StreetSupply {
                    id: format!("district:{x}:{z}:{slot}"),
                    at,
                    kind,
                    zh,
                    en,
                });
                placed.push(at);
                if placed.len() == 3 {
                    break;
                }
            }
        }
        for (i, sector) in SECTORS.iter().enumerate().skip(6) {
            // An added district's area keeps its garrison in its own district (雙連's
            // guards stand in 大同, though the 中山 streets across 中山北路 are its land),
            // on its own district's streets, on a tile with enough of them: the Web's
            // rule for the areas of v24.37, and what keeps 中正's and 大同's posts where
            // they were when 大安 and 中山 came.
            let home = (i >= crate::sectors::NSEC)
                .then(|| rings().iter().find(|d| d.contains(sector.at)))
                .flatten();
            let built_up = |t: &Tile| match home {
                None => t.buildings.len() >= 4 && t.roads.len() >= 3,
                Some(d) => {
                    let centre = |p: &[Vec2]| p.iter().copied().sum::<Vec2>() / p.len() as f32;
                    t.buildings
                        .iter()
                        .filter(|(_, p)| d.contains(centre(p)))
                        .nth(3)
                        .is_some()
                        && t.roads
                            .iter()
                            .filter(|r| d.contains(r.a.midpoint(r.b)))
                            .nth(2)
                            .is_some()
                }
            };
            let mut tiles: Vec<_> = city.tiles.iter().collect();
            tiles.sort_by(|(a, _), (b, _)| {
                let dist = |k: &Key| {
                    (Vec2::new(k.0 as f32 + 0.5, k.1 as f32 + 0.5) * TILE)
                        .distance_squared(sector.at)
                };
                dist(a).total_cmp(&dist(b))
            });
            let mut points = Vec::new();
            'tiles: for (_, t) in tiles {
                if !built_up(t) {
                    continue;
                }
                // (a road is in the district its middle is in, as the bake has it)
                let mut roads: Vec<_> = t
                    .roads
                    .iter()
                    .filter(|r| {
                        r.width >= 4.0 && home.is_none_or(|d| d.contains(r.a.midpoint(r.b)))
                    })
                    .collect();
                roads.sort_by(|a, b| {
                    ((a.a + a.b) * 0.5)
                        .distance_squared(sector.at)
                        .total_cmp(&((b.a + b.b) * 0.5).distance_squared(sector.at))
                });
                for road in roads {
                    for f in [0.5, 0.2, 0.8] {
                        let at = road.a.lerp(road.b, f);
                        if sector_of(at) == i
                            && home.is_none_or(|d| d.contains(at))
                            && city.clear(at, 1.5)
                            && points.iter().all(|p: &Vec2| p.distance(at) > 8.0)
                        {
                            points.push(at);
                            if points.len() == GUARDS + 1 {
                                break 'tiles;
                            }
                        }
                    }
                }
            }
            assert_eq!(
                points.len(),
                GUARDS + 1,
                "district {i} requires a reachable cache and five posts"
            );
            city.caches.push((i, points[GUARDS]));
            city.posts
                .extend(points[..GUARDS].iter().enumerate().map(|(slot, &at)| Post {
                    id: FIRST_ID + (i as u32 - 6) * GUARDS as u32 + slot as u32,
                    at,
                }));
        }
        city
    }
    pub fn inside_building(&self, p: Vec2) -> bool {
        self.footprints.get(&key(p, CELL)).is_some_and(|v| {
            v.iter()
                .any(|(k, i)| pip(p, &self.tiles[k].buildings[*i].1))
        })
    }
    fn clear(&self, p: Vec2, r: f32) -> bool {
        !self.inside_building(p)
            && self
                .near(p, r)
                .all(|s| super::data::seg_dist(p, s.a, s.b) >= r)
    }
    pub fn near(&self, p: Vec2, r: f32) -> impl Iterator<Item = &Seg> {
        cells(p - r, p + r)
            .filter_map(|k| self.edges.get(&k))
            .flatten()
            .map(|i| &self.walls[*i as usize])
    }
    pub fn walls_at(&self, k: Key) -> impl Iterator<Item = (u32, &Seg)> {
        self.edges
            .get(&k)
            .into_iter()
            .flatten()
            .map(|&i| (i, &self.walls[i as usize]))
    }
    pub fn visible_tiles(&self, lo: Vec2, hi: Vec2) -> impl Iterator<Item = &Tile> {
        self.visible(lo, hi).map(|(_, t)| t)
    }
    pub fn visible(&self, lo: Vec2, hi: Vec2) -> impl Iterator<Item = (Key, &Tile)> {
        let (a, b) = (key(lo, TILE), key(hi, TILE));
        (a.0 - 1..=b.0 + 1).flat_map(move |x| {
            (a.1 - 1..=b.1 + 1).filter_map(move |z| self.tiles.get(&(x, z)).map(|t| ((x, z), t)))
        })
    }
}
