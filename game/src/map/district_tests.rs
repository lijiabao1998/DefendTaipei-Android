use super::districts::*;
use crate::{
    map::{Obstacles, world},
    sectors::{CORE_MAX, SECTORS, sector_of},
    survival::TRADE_SPOTS,
    vehicles::{VehicleKind, VehicleState, drive_step},
};
use bevy::prelude::*;
use std::collections::{HashMap, VecDeque};

#[test]
fn adding_outer_collisions_preserves_every_existing_storefront() {
    let mut core = super::WorldData::load();
    let plans = |w: &super::WorldData| {
        w.blds
            .iter()
            .map(|b| super::commercial::plan(b, w))
            .collect::<Vec<_>>()
    };
    let original = plans(&core);
    core.districts = Some(atlas());
    for (id, (before, after)) in original.into_iter().zip(plans(&core)).enumerate() {
        assert_eq!(before, after, "storefront of original building {id} moved");
    }
}

#[test]
fn each_outer_post_and_supply_site_is_on_accessible_ground_in_its_own_sector() {
    let city = atlas();
    let obstacles = Obstacles::new(world().clone());
    for (i, sector) in SECTORS.iter().enumerate().skip(6) {
        let posts: Vec<_> = city.posts.iter().filter(|p| sector_of(p.at) == i).collect();
        assert_eq!(posts.len(), GUARDS, "{}", sector.zh);
        for p in posts {
            assert!(!obstacles.blocked(p.at, 0.45));
        }
        let at = city.caches.iter().find(|(s, _)| *s == i).unwrap().1;
        assert_eq!(sector_of(at), i);
        assert!(!obstacles.blocked(at, 0.45));
    }
    // The same exterior wall seen on the map stops walking, sight and vehicles.
    let (_, ring) = city
        .tiles
        .values()
        .flat_map(|t| &t.buildings)
        .find(|(_, r)| r[0].distance(r[1]) > 4.)
        .unwrap();
    let mid = (ring[0] + ring[1]) * 0.5;
    let d = (ring[1] - ring[0]).normalize().perp();
    assert!(obstacles.blocked(mid, 0.45));
    assert!(!obstacles.los(mid - d, mid + d));
    assert!(obstacles.footprint_blocked(
        [mid - d, mid + d, mid + d + d.perp(), mid - d + d.perp()],
        None
    ));
}

#[test]
fn walk_and_cycle_from_the_core_to_dongyuan_market_and_back() {
    let obstacles = Obstacles::new(world().clone());
    let market = Vec2::from_array(TRADE_SPOTS[1].pos);
    // Find a continuous bicycle-width approach on the live map. Each edge
    // is short enough to sample at its midpoint, including the former boundary.
    let position = |(x, z): (i32, i32)| market + Vec2::new(x as f32, z as f32) * 2.;
    let mut prev: HashMap<(i32, i32), (i32, i32)> = HashMap::from([((0, 0), (0, 0))]);
    let mut queue = VecDeque::from([(0, 0)]);
    let start = loop {
        let k = queue
            .pop_front()
            .expect("a street must join the market to the old core");
        let from = position(k);
        if from.y < CORE_MAX.y - 18. && world().road_dist(from) < 0. {
            break k;
        }
        for (dx, dz) in [(0, -1), (-1, 0), (1, 0), (0, 1)] {
            let n = (k.0 + dx, k.1 + dz);
            if n.0.abs() > 84 || n.1.abs() > 84 || prev.contains_key(&n) {
                continue;
            }
            let to = position(n);
            if !obstacles.blocked(to, 2.1) && !obstacles.blocked(from.midpoint(to), 2.1) {
                prev.insert(n, k);
                queue.push_back(n);
            }
        }
    };
    let mut k = start;
    let mut route = vec![position(k)];
    while k != (0, 0) {
        k = prev[&k];
        route.push(position(k));
    }
    let mut person = route[0];
    for &to in route.iter().skip(1).chain(route.iter().rev().skip(1)) {
        person = obstacles.move_circle(person, to, 0.4);
        assert!(person.distance(to) < 0.1);
        if to == market {
            assert_eq!(crate::survival::trade_at(person.to_array()), Some(1));
        }
    }
    let mut bike = VehicleState::new(7, VehicleKind::Ubike, route[0], 0., &mut || 0.5);
    let simplified: Vec<Vec2> = route
        .iter()
        .enumerate()
        .filter(|&(i, _)| {
            i == 0 || i + 1 == route.len() || route[i] - route[i - 1] != route[i + 1] - route[i]
        })
        .map(|(_, &p)| p)
        .collect();
    for targets in [simplified.clone(), simplified.into_iter().rev().collect()] {
        // Point the stationary bike along its first street before pedalling.
        let dir = targets[1] - targets[0];
        bike.heading = dir.x.atan2(dir.y);
        bike.speed = 0.;
        for &to in targets.iter().skip(1) {
            for _ in 0..1800 {
                let delta = to - bike.position();
                if delta.length() < 0.9 {
                    break;
                }
                let intent = delta.normalize() * 0.45;
                drive_step(&mut bike, intent, 1. / 30., 1., |h| {
                    obstacles.footprint_blocked(h, None)
                });
            }
            assert!(
                bike.position().distance(to) < 0.9,
                "bike blocked at {:?} going to {:?}",
                bike.position(),
                to
            );
        }
        if targets.last() == Some(&market) {
            assert_eq!(crate::survival::trade_at(bike.pos), Some(1));
        }
    }
}

/// Where an earlier build put the outer posts, supply boxes and street crates
/// ([`write_outer_layout`]).
#[derive(serde::Deserialize)]
struct OldLayout {
    posts: Vec<(u32, [f32; 2])>,
    caches: Vec<(usize, [f32; 2])>,
    supplies: Vec<(String, [f32; 2], String)>,
}

#[test]
fn the_first_bakes_posts_caches_and_supplies_stay_where_they_were() {
    // Written by the build before 中正 and 大同 joined (萬華's box only). The
    // bake keeps that box's tiles as they were, so a save's dead guards and
    // emptied crates still mean the same ones.
    let old: OldLayout = serde_json::from_str(include_str!(
        "../../tests/fixtures/outer-layout-wanhua.json"
    ))
    .unwrap();
    let city = atlas();
    assert_eq!(old.posts.len(), 9 * GUARDS);
    for (id, at) in &old.posts {
        let post = &city.posts[(id - FIRST_ID) as usize];
        assert_eq!((post.id, post.at.to_array()), (*id, *at));
    }
    for &(i, at) in &old.caches {
        assert!(
            city.caches.contains(&(i, Vec2::from_array(at))),
            "cache {i}"
        );
    }
    for (id, at, kind) in &old.supplies {
        let site = city
            .street_supplies
            .iter()
            .find(|s| &s.id == id)
            .unwrap_or_else(|| panic!("{id} is gone"));
        assert_eq!(
            (site.at.to_array(), site.kind),
            (*at, kind.as_str()),
            "{id}"
        );
    }
    // and the new districts have their own guards, after 萬華's
    assert_eq!(city.posts.len(), (SECTORS.len() - 6) * GUARDS);
    assert!(city.street_supplies.len() > old.supplies.len());
}

#[test]
fn every_street_has_something_for_the_loading_screen_to_wait_for() {
    // Continue and a departure keep the loading screen up until the streets
    // near the survivor are on screen. With nothing wanted it would stay up for
    // ever, and past the hand-built map (萬華's outer areas, most of 中正 and 大同)
    // there are no chunks: the outer tiles are what it waits for there.
    let (chunks, tiles) = (
        super::Streamer::default(),
        super::district_view::Resident::default(),
    );
    let wanted = |p: Vec2| {
        (
            super::near_counts(&chunks, p).1,
            super::district_view::near_counts(&tiles, p, super::NEAR_R).1,
        )
    };
    assert_eq!(
        wanted(Vec2::new(1457.5, -562.2)).0,
        0,
        "台北車站 has no chunks"
    );
    let mut checked = 0;
    let steps = ((MAX - MIN) / 50.0).as_uvec2();
    for x in (0..steps.x).map(|i| MIN.x + 25.0 + i as f32 * 50.0) {
        for z in (0..steps.y).map(|i| MIN.y + 25.0 + i as f32 * 50.0) {
            let p = Vec2::new(x, z);
            if crate::sectors::in_core(p) || rings().iter().any(|d| d.contains(p)) {
                let (near_chunks, near_tiles) = wanted(p);
                assert!(near_chunks + near_tiles > 0, "nothing to wait for at {p}");
                checked += 1;
            }
        }
    }
    // the twelve districts are about 270 km², a point every 50 m
    assert!(checked > 100_000, "{checked}");
}

#[test]
fn zhongzheng_and_datong_keep_their_guards_and_crates() {
    // Written by the build before 大安 and 中山 joined. Every post and supply
    // box stays where it was. So does every street crate, but in two tiles on
    // the new boundaries a building of 大安 or 中山 now stands on one: those
    // two tiles' crates are placed again.
    let old: OldLayout = serde_json::from_str(include_str!(
        "../../tests/fixtures/outer-layout-zhongzheng-datong.json"
    ))
    .unwrap();
    let city = atlas();
    assert_eq!(old.posts.len(), 25 * GUARDS);
    for (id, at) in &old.posts {
        let post = &city.posts[(id - FIRST_ID) as usize];
        assert_eq!((post.id, post.at.to_array()), (*id, *at));
    }
    for &(i, at) in &old.caches {
        assert!(
            city.caches.contains(&(i, Vec2::from_array(at))),
            "cache {i}"
        );
    }
    let built_over = ["district:14:-1:", "district:16:14:"];
    for (id, at, kind) in &old.supplies {
        if built_over.iter().any(|t| id.starts_with(t)) {
            continue;
        }
        let site = city
            .street_supplies
            .iter()
            .find(|s| &s.id == id)
            .unwrap_or_else(|| panic!("{id} is gone"));
        assert_eq!(
            (site.at.to_array(), site.kind),
            (*at, kind.as_str()),
            "{id}"
        );
    }
    for tile in built_over {
        assert!(
            old.supplies
                .iter()
                .any(|(id, at, _)| id.starts_with(tile)
                    && city.inside_building(Vec2::from_array(*at))),
            "{tile}"
        );
    }
    // the new areas have their own guards, after the others'
    assert_eq!(city.posts.len(), (SECTORS.len() - 6) * GUARDS);
    for (i, sector) in SECTORS.iter().enumerate().skip(crate::sectors::NSEC) {
        let home = rings().iter().find(|d| d.contains(sector.at)).unwrap();
        let first = (i - 6) * GUARDS;
        assert!(
            city.posts[first..first + GUARDS]
                .iter()
                .all(|p| home.contains(p.at)),
            "{}",
            sector.zh
        );
    }
}

#[test]
fn daan_and_zhongshan_keep_their_guards_and_crates() {
    // Written by the build before 松山 and 信義 joined (`f244e26`): every
    // post, supply box and street crate stays where it was.
    let old: OldLayout = serde_json::from_str(include_str!(
        "../../tests/fixtures/outer-layout-daan-zhongshan.json"
    ))
    .unwrap();
    assert_eq!(old.posts.len(), 44 * GUARDS);
    every_one_stays(&old);
}

#[test]
fn songshan_and_xinyi_keep_their_guards_and_crates() {
    // Written by the build before 士林 and 內湖 joined (`e83b98b`): every
    // post, supply box and street crate of the seven districts stays where it
    // was, though the new areas are of the same set as theirs.
    let old: OldLayout = serde_json::from_str(include_str!(
        "../../tests/fixtures/outer-layout-songshan-xinyi.json"
    ))
    .unwrap();
    assert_eq!(old.posts.len(), 63 * GUARDS);
    every_one_stays(&old);
    let city = atlas();
    assert_eq!(city.posts.len(), (SECTORS.len() - 6) * GUARDS);
    assert!(city.street_supplies.len() > old.supplies.len());
}

#[test]
fn shilin_and_neihu_keep_their_guards_and_crates() {
    // Written by the build before 文山, 南港 and 北投 joined (`0b37964`):
    // every post, supply box and street crate of the nine districts stays
    // where it was, and of the area it was (v24.37's areas take only the land
    // of their own districts).
    let old: OldLayout = serde_json::from_str(include_str!(
        "../../tests/fixtures/outer-layout-shilin-neihu.json"
    ))
    .unwrap();
    assert_eq!(old.posts.len(), 89 * GUARDS);
    every_one_stays(&old);
    let city = atlas();
    assert_eq!(city.posts.len(), (SECTORS.len() - 6) * GUARDS);
    assert!(city.street_supplies.len() > old.supplies.len());
}

/// Every post, supply box and street crate of an earlier layout is where it
/// was, and every post and box is of the area it was.
fn every_one_stays(old: &OldLayout) {
    let city = atlas();
    for (id, at) in &old.posts {
        let post = &city.posts[(id - FIRST_ID) as usize];
        assert_eq!((post.id, post.at.to_array()), (*id, *at));
        let area = 6 + ((id - FIRST_ID) as usize) / GUARDS;
        assert_eq!(sector_of(post.at), area, "post {id}");
    }
    for &(i, at) in &old.caches {
        assert!(
            city.caches.contains(&(i, Vec2::from_array(at))),
            "cache {i}"
        );
        assert_eq!(sector_of(Vec2::from_array(at)), i, "cache {i}");
    }
    for (id, at, kind) in &old.supplies {
        let site = city
            .street_supplies
            .iter()
            .find(|s| &s.id == id)
            .unwrap_or_else(|| panic!("{id} is gone"));
        assert_eq!(
            (site.at.to_array(), site.kind),
            (*at, kind.as_str()),
            "{id}"
        );
    }
}

/// Run by hand before the next districts are baked in, to keep this build's
/// layout as the next fixture:
/// `LAYOUT_OUT=game/tests/fixtures/outer-layout-<…>.json cargo test -p defend_taipei --lib -- --ignored write_outer_layout`.
#[test]
#[ignore = "writes a layout fixture"]
fn write_outer_layout() {
    let city = atlas();
    let out = serde_json::json!({
        "source": std::env::var("LAYOUT_SOURCE").unwrap_or_default(),
        "caches": city.caches.iter().map(|(i, at)| (i, at.to_array())).collect::<Vec<_>>(),
        "posts": city.posts.iter().map(|p| (p.id, p.at.to_array())).collect::<Vec<_>>(),
        "supplies": city.street_supplies.iter().map(|s| (&s.id, s.at.to_array(), s.kind)).collect::<Vec<_>>(),
    });
    std::fs::write(std::env::var("LAYOUT_OUT").unwrap(), out.to_string() + "\n").unwrap();
}
