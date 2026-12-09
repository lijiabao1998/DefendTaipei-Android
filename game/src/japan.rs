//! v24.4 日本支援 — a JSDF liaison officer and his field radio (Web
//! `src/systems/japan.ts` and the liaison wiring in `src/core/main.ts`).
//!
//! Captain Takahashi hides just inside the door of a building 140–280 m from
//! the start. The ROC remnants' intelligence (or the Japanese survivor's own
//! knowledge) marks him on the map. Finding him gives the JSDF field radio and
//! two batteries; afterwards he hands out one battery a day when the player has
//! none. Each radio call takes one battery, is heard by nearby patrols and has a
//! cooldown:
//! - C-2 airdrop (6 min): a transport passes, a crate comes down on a parachute
//!   near the player and puts out red smoke — Japanese rifles, 5.56 NATO,
//!   field rations, medicine, water and a battery.
//! - F-2 strike (5 min): a pair of fighters bombs the densest group of 解放軍
//!   soldiers 18–150 m from the player (three bombs along the track).
//! - AH-64DJ cover (4 min): a gunship circles the player for 45 s, firing its
//!   30 mm gun at soldiers within 55 m.
//!
//! Aircraft are low-poly props with 日の丸 roundels. Callsigns, units and people
//! are fictional, as in the Web build.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::combat::{
    self, Body, CombatEnv, CombatRng, CombatWorldRes, Enemy, EnemyDied, GameState, HitCause,
    PlayerHit, standin::CombatFxAssets,
};
use crate::dialogue::{
    Dialogue, DialogueCard, DialogueChosen, DialogueKey, DialogueOption, NpcKey, NpcSpot, NpcSpots,
    TalkTo,
};
use crate::game_flow::{Campaign, GameFlow};
use crate::geom::{
    MeshBuf, capsule, cuboid, cylinder, hex, place, plane, shape, sphere, sphere_ex, trs,
};
use crate::human::anim::AnimState;
use crate::human::rig::RigOpts;
use crate::human::{Driver, Humanoid, RigAnim};
use crate::i18n::{Language, tr};
use crate::inventory::Inventory;
use crate::player::Player;
use crate::roles::SelectedRole;
use crate::survival::{Shelter, Stash};
use crate::ui::PauseOpen;
use crate::worldmap::{MapProgress, NoteKind};
use crate::worldplay::{ScavengeState, WorldNotice, WorldSet};

/// What the radio can call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JpKind {
    Drop,
    Strike,
    Heli,
}

impl JpKind {
    pub const ALL: [JpKind; 3] = [JpKind::Drop, JpKind::Strike, JpKind::Heli];

    fn index(self) -> usize {
        self as usize
    }

    /// `JP_COOLDOWN` in seconds.
    pub fn cooldown(self) -> f32 {
        match self {
            JpKind::Drop => 360.0,
            JpKind::Strike => 300.0,
            JpKind::Heli => 240.0,
        }
    }

    fn label(self, lang: Language) -> &'static str {
        match self {
            JpKind::Drop => tr(
                lang,
                "請求空投（C-2 運輸機）",
                "Request an airdrop (C-2 transport)",
            ),
            JpKind::Strike => tr(lang, "呼叫戰機轟炸（F-2）", "Call an F-2 air strike"),
            JpKind::Heli => tr(
                lang,
                "呼叫直升機掩護（AH-64DJ）",
                "Call AH-64DJ gunship cover",
            ),
        }
    }

    fn short(self, lang: Language) -> &'static str {
        match self {
            JpKind::Drop => tr(lang, "空投", "Airdrop"),
            JpKind::Strike => tr(lang, "轟炸", "Strike"),
            JpKind::Heli => tr(lang, "掩護", "Gunship"),
        }
    }

    fn key(self) -> DialogueKey {
        match self {
            JpKind::Drop => DialogueKey::CallAirdrop,
            JpKind::Strike => DialogueKey::CallStrike,
            JpKind::Heli => DialogueKey::CallApache,
        }
    }
}

/// Saved state of the JSDF support (`surv.jp*` and the cooldowns).
#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct JapanState {
    /// The liaison is marked on the map.
    pub known: bool,
    pub met: bool,
    pub talk: u32,
    /// Day a spare battery was last handed out.
    pub battery_day: Option<u32>,
    /// Seconds left before each kind of sortie can launch again.
    pub cd: [f32; 3],
    pub drops: u32,
}

impl Default for JapanState {
    fn default() -> Self {
        Self {
            known: false,
            met: false,
            talk: 0,
            battery_day: None,
            cd: [0.0; 3],
            drops: 0,
        }
    }
}

impl JapanState {
    pub fn is_valid(&self) -> bool {
        self.cd
            .iter()
            .zip(JpKind::ALL)
            .all(|(c, k)| c.is_finite() && (0.0..=k.cooldown()).contains(c))
            && self.drops < 100_000
            && self.talk < 1_000_000
    }

    pub fn ready(&self, k: JpKind) -> bool {
        self.cd[k.index()] <= 0.0
    }
}

/// Where the liaison stands (`liaisonSpot`), if the map has such a building.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct LiaisonSpot(pub Option<Vec2>);

/// `liaisonSpot`: 1.6 m inside the door of a core building 140–280 m from `c`,
/// the lowest building id first.
pub fn liaison_spot(w: &std::sync::Arc<crate::map::WorldData>, c: Vec2) -> Option<Vec2> {
    let obstacles = crate::map::Obstacles::new(w.clone());
    let mut cand: Vec<_> = w
        .blds
        .iter()
        .filter(|b| b.door.is_some() && !b.fill && !w.is_replaced(b.id))
        .filter(|b| (140.0..280.0).contains(&b.c.distance(c)))
        .collect();
    cand.sort_by_key(|b| b.id);
    cand.into_iter().find_map(|b| {
        let door = b.door?;
        let q = door.p - door.n * 1.6;
        // indoors, clear of walls and furniture (`walkable`)
        (crate::map::data::pip(q, &b.pts) && obstacles.collide(q, 0.35).distance(q) < 1e-3)
            .then_some(q)
    })
}

#[derive(Component)]
struct LiaisonMan;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CraftKind {
    Drop,
    Strike,
    Wingman,
    Heli,
}

/// An aircraft on its way (Web `Craft`).
#[derive(Component)]
struct Craft {
    kind: CraftKind,
    t: f32,
    a: Vec3,
    b: Vec3,
    v: f32,
    dropped: bool,
    heard: bool,
    rotor_t: f32,
    gun_t: f32,
    target: Option<Vec2>,
    land: Option<Vec2>,
}

#[derive(Component)]
struct Rotor;

/// A crate coming down on its parachute.
#[derive(Component)]
struct Chute {
    land: Vec2,
}

/// A bomb that goes off after its delay.
#[derive(Component)]
struct Bomb {
    at: Vec2,
    delay: f32,
}

/// Red smoke over a landed crate (90 s).
#[derive(Component)]
struct Smoke {
    t: f32,
    seed: f32,
}

#[derive(Resource)]
struct JapanArt {
    f2: Handle<Mesh>,
    c2: Handle<Mesh>,
    ah64: Handle<Mesh>,
    rotor: Handle<Mesh>,
    chute: Handle<Mesh>,
    crate_mesh: Handle<Mesh>,
    roundel: Handle<Mesh>,
    smoke: Handle<Mesh>,
    painted: Handle<StandardMaterial>,
    roundel_mat: Handle<StandardMaterial>,
    smoke_mat: Handle<StandardMaterial>,
    tracer: Handle<StandardMaterial>,
}

/// Counters for tests and QA (Web `stats`).
#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct JapanStats {
    pub drops: u32,
    pub landed: u32,
    pub strikes: u32,
    pub bombs: u32,
    pub heli_shots: u32,
    pub heli_hits: u32,
}

/// Ask the JSDF for a sortie (the radio card writes this).
#[derive(Message, Clone, Copy, Debug)]
pub struct CallSupport(pub JpKind);

pub struct JapanPlugin;

impl Plugin for JapanPlugin {
    fn build(&self, app: &mut App) {
        let stage = crate::boot::stage(app, crate::boot::BootStage::People);
        app.init_resource::<JapanState>()
            .init_resource::<JapanStats>()
            .add_message::<CallSupport>()
            .add_systems(stage, (setup_art, spawn_liaison))
            .add_systems(OnEnter(GameFlow::Prologue), reset_run)
            .add_systems(
                Update,
                (
                    know_from_role,
                    publish_spot,
                    talk,
                    choose,
                    call_support,
                    fly,
                    bombs,
                    chutes,
                    smoke,
                )
                    .chain()
                    .in_set(WorldSet)
                    .run_if(in_state(GameFlow::Playing)),
            )
            .add_systems(OnExit(GameFlow::Playing), clear_sky);
    }
}

fn reset_run(mut state: ResMut<JapanState>) {
    *state = JapanState::default();
}

fn clear_sky(
    mut commands: Commands,
    q: Query<Entity, Or<(With<Craft>, With<Chute>, With<Bomb>, With<Smoke>)>>,
) {
    for e in &q {
        commands.entity(e).despawn();
    }
}

/// 日の丸: a red disc inside a thin white ring, on a transparent square.
fn roundel_image() -> Image {
    const N: usize = 64;
    let mut px = vec![0u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let d = Vec2::new(x as f32 + 0.5 - 32.0, y as f32 + 0.5 - 32.0).length();
            let c: [u8; 4] = if d < 25.0 {
                [0xc8, 0x10, 0x2e, 255]
            } else if d < 30.0 {
                [255, 255, 255, 255]
            } else {
                [0, 0, 0, 0]
            };
            px[(y * N + x) * 4..(y * N + x) * 4 + 4].copy_from_slice(&c);
        }
    }
    Image::new(
        bevy::render::render_resource::Extent3d {
            width: N as u32,
            height: N as u32,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        px,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    )
}

fn boxm(m: &mut MeshBuf, col: u32, w: f32, h: f32, d: f32, x: f32, y: f32, z: f32) {
    m.add(&cuboid(w, h, d), place(x, y, z, 0.0), hex(col));
}

fn add_strut(m: &mut MeshBuf, a: Vec3, b: Vec3, r: f32, col: u32) {
    let delta = b - a;
    let len = delta.length();
    if len < 1e-4 {
        return;
    }
    let rot = Quat::from_rotation_arc(Vec3::Y, delta / len);
    m.add(
        &cylinder(r, r, len, 5),
        Mat4::from_translation((a + b) * 0.5) * Mat4::from_quat(rot),
        hex(col),
    );
}

/// Roundel decal positions per aircraft (x, y, z, rx, ry, size).
type Decal = (f32, f32, f32, f32, f32, f32);

fn f2_decals() -> Vec<Decal> {
    let fl = -std::f32::consts::FRAC_PI_2;
    vec![
        (-2.9, 0.14, -2.15, fl, 0.0, 1.4),
        (2.9, 0.14, -2.15, fl, 0.0, 1.4),
    ]
}

fn c2_decals() -> Vec<Decal> {
    let fl = -std::f32::consts::FRAC_PI_2;
    vec![
        (-13.6, 2.58, -0.84, fl, 0.0, 2.6),
        (13.6, 2.58, -0.84, fl, 0.0, 2.6),
    ]
}

fn ah64_decals() -> Vec<Decal> {
    vec![
        (-0.33, 0.34, -5.8, 0.0, -std::f32::consts::FRAC_PI_2, 0.82),
        (0.33, 0.34, -5.8, 0.0, std::f32::consts::FRAC_PI_2, 0.82),
    ]
}

/// JASDF Mitsubishi F-2A (ocean-blue sea camo), nose along +Z, ~15.5 m.
fn f2_mesh() -> (MeshBuf, Vec<Decal>) {
    let (m, dk, belly, radome) = (0x2e537b, 0x1e3856, 0x4b6a8b, 0x4c5866);
    let mut g = MeshBuf::default();
    let half_pi = std::f32::consts::FRAC_PI_2;

    // Cylindrical sculpted fuselage along Z + conical radome nose + F110 exhaust nozzle
    g.add(
        &cylinder(0.64, 0.68, 10.6, 10),
        trs([0.0, 0.0, -0.3], [half_pi, 0.0, 0.0], [1.0; 3]),
        hex(m),
    );
    g.add(
        &cylinder(0.03, 0.63, 2.8, 10),
        trs([0.0, -0.04, 6.4], [half_pi, 0.0, 0.0], [1.0; 3]),
        hex(radome),
    );
    g.add(
        &cylinder(0.54, 0.46, 0.9, 10),
        trs([0.0, 0.0, -6.05], [half_pi, 0.0, 0.0], [1.0; 3]),
        hex(0x2a2d32),
    );
    g.add(
        &cylinder(0.32, 0.32, 0.25, 8),
        trs([0.0, 0.0, -6.45], [half_pi, 0.0, 0.0], [1.0; 3]),
        hex(0xff8a2b),
    );
    // Ventral chin air intake scoop and dorsal spine fairing
    boxm(&mut g, m, 1.05, 0.56, 3.8, 0.0, -0.58, 2.2);
    boxm(&mut g, 0x141a22, 0.88, 0.42, 0.16, 0.0, -0.58, 4.12);
    boxm(&mut g, dk, 0.62, 0.34, 5.2, 0.0, 0.62, -1.2);
    // Tinted bubble canopy + glare shield frame
    g.add(
        &capsule(0.42, 1.55, 4, 8),
        trs([0.0, 0.66, 2.65], [half_pi, 0.0, 0.0], [0.95, 1.0, 0.76]),
        hex(0x1b2936),
    );
    boxm(&mut g, 0x6e5f3c, 0.32, 0.08, 0.95, 0.0, 0.96, 2.55);

    // Swept cropped-delta wings (double-sided top & bottom faces + solid root strakes)
    let wing = shape(&[
        Vec2::new(0.0, -2.8),
        Vec2::new(5.2, 3.6),
        Vec2::new(-5.2, 3.6),
    ]);
    for (y_off, back) in [(0.08, 0.0), (-0.04, std::f32::consts::PI)] {
        g.add(
            &wing,
            Mat4::from_translation(Vec3::new(0.0, y_off, 0.0))
                * Mat4::from_rotation_x(-half_pi)
                * Mat4::from_rotation_y(back),
            hex(m),
        );
    }
    boxm(&mut g, dk, 3.4, 0.16, 3.6, 0.0, 0.02, -1.5);
    // Camouflage saddle markings across wings
    for sx in [-2.6_f32, 2.6] {
        boxm(&mut g, dk, 1.75, 0.11, 2.1, sx, 0.05, -2.35);
    }
    // Wingtip AAM-3 air-to-air missiles + rails
    for sx in [-5.28_f32, 5.28] {
        boxm(&mut g, dk, 0.10, 0.10, 2.35, sx, 0.03, -3.55);
        g.add(
            &cylinder(0.075, 0.075, 2.75, 6),
            trs([sx, -0.02, -3.35], [half_pi, 0.0, 0.0], [1.0; 3]),
            hex(0xd8dce0),
        );
        boxm(&mut g, 0x2a2d32, 0.12, 0.12, 0.25, sx, -0.02, -1.92);
    }
    // Twin underwing external drop tanks + pylons
    for sx in [-1.85_f32, 1.85] {
        boxm(&mut g, dk, 0.12, 0.34, 1.45, sx, -0.18, -1.55);
        g.add(
            &capsule(0.24, 2.45, 4, 8),
            trs([sx, -0.44, -1.45], [half_pi, 0.0, 0.0], [1.0; 3]),
            hex(belly),
        );
    }
    // Horizontal tailplanes & tall vertical fin with maritime trim stripe
    for sx in [-1.65_f32, 1.65] {
        boxm(&mut g, m, 2.15, 0.10, 1.55, sx, 0.0, -5.45);
    }
    boxm(&mut g, m, 0.14, 2.35, 2.15, 0.0, 1.42, -5.25);
    boxm(&mut g, dk, 0.16, 0.34, 1.65, 0.0, 2.38, -5.55);

    (g, f2_decals())
}

/// JASDF Kawasaki C-2 tactical transport (grey-blue camo), nose along +Z, ~44 m.
fn c2_mesh() -> (MeshBuf, Vec<Decal>) {
    let (m, dk, belly) = (0x8d969f, 0x67707b, 0xa8b0b8);
    let mut g = MeshBuf::default();
    let half_pi = std::f32::consts::FRAC_PI_2;

    // Rounded pressurized cargo fuselage, tapered cockpit nose, and upswept cargo ramp tailcone
    g.add(
        &cylinder(2.22, 2.22, 23.5, 12),
        trs([0.0, 0.0, 0.2], [half_pi, 0.0, 0.0], [1.0; 3]),
        hex(m),
    );
    g.add(
        &cylinder(0.88, 2.22, 7.6, 12),
        trs([0.0, -0.15, 15.6], [half_pi, 0.0, 0.0], [1.0; 3]),
        hex(m),
    );
    g.add(&sphere(0.88, 10, 6), place(0.0, -0.15, 19.35, 0.0), hex(dk));
    // Cockpit wraparound glazing band
    boxm(&mut g, 0x1b2630, 2.15, 0.72, 1.45, 0.0, 0.92, 16.0);
    // Upswept rear cargo ramp & tailcone
    g.add(
        &cylinder(2.22, 0.72, 8.8, 12),
        trs([0.0, 0.65, -15.4], [half_pi - 0.14, 0.0, 0.0], [1.0; 3]),
        hex(m),
    );
    // Main landing gear cheek sponsons along lower fuselage belly
    for sx in [-2.35_f32, 2.35] {
        boxm(&mut g, belly, 0.95, 1.35, 7.6, sx, -1.15, -1.2);
    }

    // High-mounted swept left and right wings (44 m wingspan) with flap fairings and winglets
    boxm(&mut g, dk, 5.2, 0.72, 5.8, 0.0, 2.22, 0.8);
    for side in [-1.0_f32, 1.0] {
        let wing_rot = -side * 0.22;
        g.add(
            &cuboid(20.6, 0.52, 4.9),
            trs([side * 11.8, 2.26, -0.45], [0.0, wing_rot, 0.0], [1.0; 3]),
            hex(m),
        );
        // Dark anti-ice leading-edge boot
        g.add(
            &cuboid(20.4, 0.28, 0.42),
            trs([side * 11.8, 2.26, 2.02], [0.0, wing_rot, 0.0], [1.0; 3]),
            hex(dk),
        );
        // Winglet tip
        g.add(
            &cuboid(0.28, 1.65, 2.1),
            trs(
                [side * 21.85, 3.05, -2.85],
                [0.0, wing_rot, side * 0.25],
                [1.0; 3],
            ),
            hex(dk),
        );
        // Underslung CF6 high-bypass turbofan nacelle + forward intake + pylon strut
        let ex = side * 7.2;
        g.add(
            &cuboid(0.75, 1.25, 3.2),
            trs([ex, 1.45, 2.1], [0.0, 0.0, 0.0], [1.0; 3]),
            hex(dk),
        );
        g.add(
            &cylinder(0.92, 0.86, 4.4, 10),
            trs([ex, 0.65, 2.55], [half_pi, 0.0, 0.0], [1.0; 3]),
            hex(belly),
        );
        g.add(
            &cylinder(0.76, 0.76, 0.18, 10),
            trs([ex, 0.65, 4.74], [half_pi, 0.0, 0.0], [1.0; 3]),
            hex(0x1b1f25),
        );
        g.add(
            &cylinder(0.76, 0.46, 1.1, 10),
            trs([ex, 0.65, -0.15], [half_pi, 0.0, 0.0], [1.0; 3]),
            hex(0x4a5058),
        );
    }

    // Swept tall vertical stabilizer + dorsal fillet + high T-tail
    boxm(&mut g, m, 0.46, 6.8, 4.8, 0.0, 5.2, -16.8);
    boxm(&mut g, dk, 0.50, 1.35, 3.2, 0.0, 2.5, -13.6);
    boxm(&mut g, m, 14.8, 0.42, 3.4, 0.0, 8.6, -18.2);
    boxm(&mut g, dk, 14.4, 0.24, 0.42, 0.0, 8.6, -16.4);

    (g, c2_decals())
}

/// JGSDF AH-64DJ Apache Longbow (olive drab), nose along +Z, ~17 m; main rotor spins separately.
fn ah64_mesh() -> (MeshBuf, Vec<Decal>) {
    let (m, dk, glass) = (0x464f34, 0x262a20, 0x1d262c);
    let mut g = MeshBuf::default();
    let half_pi = std::f32::consts::FRAC_PI_2;

    // Main forward fuselage + EFAB cheek avionics sponsons + twin elevated T700 turbine pods
    boxm(&mut g, m, 1.38, 1.36, 6.2, 0.0, -0.05, 1.25);
    for sx in [-0.94_f32, 0.94] {
        boxm(&mut g, m, 0.56, 0.74, 3.8, sx, -0.34, 2.2);
        g.add(
            &cylinder(0.36, 0.34, 3.6, 8),
            trs([sx * 0.98, 0.68, 0.35], [half_pi, 0.0, 0.0], [1.0; 3]),
            hex(m),
        );
        g.add(
            &cylinder(0.28, 0.28, 0.16, 8),
            trs([sx * 0.98, 0.68, 2.18], [half_pi, 0.0, 0.0], [1.0; 3]),
            hex(0x161a1d),
        );
        boxm(&mut g, dk, 0.44, 0.42, 0.72, sx * 0.98, 0.74, -1.65);
    }
    // Stepped tandem canopy & nose TADS/PNVS sensor turret
    boxm(&mut g, glass, 0.96, 0.76, 1.65, 0.0, 0.88, 3.25);
    boxm(&mut g, glass, 1.04, 0.88, 1.95, 0.0, 1.08, 1.65);
    boxm(&mut g, m, 1.08, 0.14, 3.7, 0.0, 1.48, 2.35);
    g.add(
        &cylinder(0.34, 0.38, 0.62, 8),
        trs([0.0, -0.04, 4.92], [half_pi, 0.0, 0.0], [1.0; 3]),
        hex(dk),
    );
    boxm(&mut g, 0x151a1f, 0.34, 0.24, 0.14, 0.0, 0.04, 5.24);
    boxm(&mut g, dk, 0.28, 0.28, 0.45, 0.0, 0.42, 4.78);

    // M230 30 mm chin cannon turret + barrel
    boxm(&mut g, dk, 0.48, 0.36, 0.75, 0.0, -0.96, 3.35);
    g.add(
        &cylinder(0.055, 0.07, 1.55, 6),
        trs([0.0, -1.04, 4.28], [half_pi, 0.0, 0.0], [1.0; 3]),
        hex(0x202220),
    );

    // Stub wings with twin Hellfire 4-missile racks & outer 19-tube Hydra rocket pods
    boxm(&mut g, m, 4.65, 0.24, 1.08, 0.0, -0.14, 0.62);
    for sx in [-1.52_f32, 1.52] {
        boxm(&mut g, dk, 0.22, 0.32, 0.95, sx, -0.32, 0.62);
        for (ox, oy) in [
            (-0.08_f32, -0.07_f32),
            (0.08, -0.07),
            (-0.08, 0.07),
            (0.08, 0.07),
        ] {
            g.add(
                &cylinder(0.06, 0.06, 1.38, 6),
                trs([sx + ox, -0.52 + oy, 0.72], [half_pi, 0.0, 0.0], [1.0; 3]),
                hex(0x2e3226),
            );
        }
    }
    for sx in [-2.18_f32, 2.18] {
        g.add(
            &cylinder(0.21, 0.21, 1.62, 8),
            trs([sx, -0.38, 0.68], [half_pi, 0.0, 0.0], [1.0; 3]),
            hex(0x363d28),
        );
        g.add(
            &cylinder(0.18, 0.18, 0.08, 8),
            trs([sx, -0.38, 1.50], [half_pi, 0.0, 0.0], [1.0; 3]),
            hex(0x1b1d19),
        );
    }

    // Fixed landing gear + Longbow AN/APG-78 mast radar dome above the main rotor hub
    for sx in [-1.05_f32, 1.05] {
        boxm(&mut g, dk, 0.12, 0.95, 0.16, sx, -0.82, 2.25);
        g.add(
            &cylinder(0.32, 0.32, 0.18, 8),
            trs([sx, -1.24, 2.25], [0.0, 0.0, half_pi], [1.0; 3]),
            hex(0x1b1c1c),
        );
    }
    boxm(&mut g, dk, 0.22, 0.72, 0.22, 0.0, 1.65, 0.20);
    g.add(
        &cylinder(0.44, 0.44, 0.32, 10),
        place(0.0, 2.16, 0.20, 0.0),
        hex(0x3a402c),
    );
    g.add(
        &sphere_ex(0.44, 10, 4, 0.0, std::f32::consts::TAU, 0.0, half_pi),
        trs([0.0, 2.30, 0.20], [0.0, 0.0, 0.0], [1.0, 0.38, 1.0]),
        hex(dk),
    );

    // Tapered tailboom, swept fin, low horizontal stabilator, and 4-blade X-scissor tail rotor
    boxm(&mut g, m, 0.56, 0.64, 7.4, 0.0, 0.28, -5.5);
    boxm(&mut g, m, 0.18, 2.05, 1.45, 0.0, 1.05, -9.05);
    boxm(&mut g, m, 2.65, 0.14, 0.75, 0.0, 0.22, -9.15);
    g.add(
        &cylinder(0.14, 0.14, 0.10, 6),
        trs([0.0, -0.25, -8.8], [0.0, 0.0, half_pi], [1.0; 3]),
        hex(0x1b1c1c),
    );
    for ang in [0.42_f32, 2.0, -1.15, -2.72] {
        g.add(
            &cuboid(0.04, 2.25, 0.20),
            trs([-0.26, 1.68, -9.15], [ang, 0.0, 0.0], [1.0; 3]),
            hex(dk),
        );
    }

    (g, ah64_decals())
}

fn build_ah64_rotor_mesh() -> MeshBuf {
    let mut rotor = MeshBuf::default();
    rotor.add(
        &cylinder(0.32, 0.36, 0.24, 8),
        place(0.0, 0.0, 0.0, 0.0),
        hex(0x2a2e22),
    );
    for ang in [0.0_f32, std::f32::consts::FRAC_PI_2] {
        rotor.add(
            &cuboid(14.6, 0.06, 0.44),
            Mat4::from_rotation_y(ang),
            hex(0x262a20),
        );
    }
    for (x, z) in [(7.0_f32, 0.0_f32), (-7.0, 0.0), (0.0, 7.0), (0.0, -7.0)] {
        let rot = if x == 0.0 {
            std::f32::consts::FRAC_PI_2
        } else {
            0.0
        };
        rotor.add(
            &cuboid(0.55, 0.075, 0.46),
            place(x, 0.0, z, rot),
            hex(0xdcc03a),
        );
    }
    rotor
}

fn build_airdrop_crate_mesh() -> MeshBuf {
    let mut crate_mesh = MeshBuf::default();
    crate_mesh.add(
        &cuboid(1.34, 0.14, 0.94),
        place(0.0, -0.58, 0.0, 0.0),
        hex(0x765a3c),
    );
    crate_mesh.add(
        &cuboid(1.22, 1.12, 0.82),
        place(0.0, 0.05, 0.0, 0.0),
        hex(0x505d3a),
    );
    crate_mesh.add(
        &cuboid(1.26, 0.12, 0.86),
        place(0.0, 0.56, 0.0, 0.0),
        hex(0x364028),
    );
    // Cargo ratchet straps & white/red humanitarian aid stencil stripe
    for x in [-0.36_f32, 0.36] {
        crate_mesh.add(
            &cuboid(0.065, 1.18, 0.85),
            place(x, 0.05, 0.0, 0.0),
            hex(0x9e8856),
        );
    }
    crate_mesh.add(
        &cuboid(1.24, 0.14, 0.18),
        place(0.0, 0.15, 0.0, 0.0),
        hex(0xf0ece0),
    );
    crate_mesh.add(
        &cuboid(0.18, 0.16, 0.84),
        place(0.0, 0.15, 0.0, 0.0),
        hex(0xc82824),
    );
    // Collapsed parachute bundle folded beside the pallet top
    crate_mesh.add(
        &capsule(0.18, 0.42, 3, 6),
        place(0.28, 0.72, 0.12, 0.4),
        hex(0xd4ccb4),
    );
    crate_mesh
}

fn build_chute_mesh() -> MeshBuf {
    let mut chute = MeshBuf::default();
    chute.add(
        &sphere_ex(
            2.6,
            12,
            6,
            0.0,
            std::f32::consts::TAU,
            0.0,
            std::f32::consts::FRAC_PI_2,
        ),
        place(0.0, 5.0, 0.0, 0.0),
        hex(0xd6cfb8),
    );
    chute.add(
        &sphere_ex(
            0.65,
            8,
            3,
            0.0,
            std::f32::consts::TAU,
            0.0,
            std::f32::consts::FRAC_PI_2 * 0.4,
        ),
        place(0.0, 5.12, 0.0, 0.0),
        hex(0xd8601c),
    );
    // 8 taut suspension shroud lines connecting canopy skirt to pallet crate corners
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::TAU / 8.0;
        let rim = Vec3::new(a.cos() * 2.52, 5.0, a.sin() * 2.52);
        let corner = Vec3::new(a.cos().signum() * 0.56, 1.14, a.sin().signum() * 0.42);
        add_strut(&mut chute, rim, corner, 0.014, 0x3b3d3a);
    }
    chute.add(
        &build_airdrop_crate_mesh(),
        place(0.0, 0.65, 0.0, 0.0),
        [1.0; 4],
    );
    chute
}

fn setup_art(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let painted = materials.add(StandardMaterial {
        perceptual_roughness: 0.6,
        metallic: 0.2,
        ..default()
    });
    let rotor = build_ah64_rotor_mesh();
    let chute = build_chute_mesh();
    let (f2, _) = f2_mesh();
    let (c2, _) = c2_mesh();
    let (ah, _) = ah64_mesh();
    let crate_mesh = build_airdrop_crate_mesh();
    commands.insert_resource(JapanArt {
        f2: meshes.add(f2.into_mesh()),
        c2: meshes.add(c2.into_mesh()),
        ah64: meshes.add(ah.into_mesh()),
        rotor: meshes.add(rotor.into_mesh()),
        chute: meshes.add(chute.into_mesh()),
        crate_mesh: meshes.add(crate_mesh.into_mesh()),
        roundel: meshes.add(plane(1.0, 1.0).into_mesh()),
        smoke: meshes.add(Sphere::new(0.6).mesh().ico(1).unwrap()),
        painted: painted.clone(),
        roundel_mat: materials.add(StandardMaterial {
            base_color_texture: Some(images.add(roundel_image())),
            alpha_mode: AlphaMode::Blend,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        smoke_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.23, 0.16, 0.5),
            emissive: LinearRgba::rgb(0.4, 0.05, 0.02),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        tracer: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.82, 0.44),
            unlit: true,
            ..default()
        }),
    });
}

fn spawn_liaison(mut commands: Commands) {
    let w = crate::map::world();
    let spot = liaison_spot(w, w.spawn);
    commands.insert_resource(LiaisonSpot(spot));
    let Some(p) = spot else { return };
    // JGSDF type III camouflage greens and browns
    commands.spawn((
        LiaisonMan,
        Humanoid {
            opts: RigOpts {
                female: false,
                top: 0x5f5d3e,
                bottom: 0x4f4a33,
                shoes: 0x1a1a14,
                soldier: true,
                jacket: None,
                pack: None,
                outfit: "jsdf",
                gun: "type20",
                helmet: "",
                vest: "",
            },
            driver: Driver::Ally,
        },
        Transform::from_xyz(p.x, 0.0, p.y),
        Visibility::default(),
    ));
}

/// The Japanese survivor knows where the liaison is from the start.
fn know_from_role(
    selected: Res<SelectedRole>,
    spot: Res<LiaisonSpot>,
    mut state: ResMut<JapanState>,
    mut map: ResMut<MapProgress>,
) {
    if selected.id == "jp" && !state.known {
        reveal(&mut state, &mut map, &spot);
    }
}

/// `revealLiaison`: mark him on the survivor map (once).
pub fn reveal(state: &mut JapanState, map: &mut MapProgress, spot: &LiaisonSpot) -> bool {
    let Some(p) = spot.0 else { return false };
    let first = !state.known;
    state.known = true;
    if first {
        map.reveal(p, 14.0);
        map.add_note(p, NoteKind::Supplies);
    }
    first
}

fn publish_spot(
    spot: Res<LiaisonSpot>,
    lang: Res<Language>,
    time: Res<Time>,
    mut spots: ResMut<NpcSpots>,
    mut man: Query<(&Transform, Option<&mut RigAnim>), With<LiaisonMan>>,
    player: Query<&Transform, (With<Player>, Without<LiaisonMan>)>,
) {
    let Some(p) = spot.0 else { return };
    // he keeps watch on the door, and looks at the player when they come in
    if let Ok((_, Some(mut r))) = man.single_mut() {
        r.state = AnimState::Idle;
        r.speed = 0.0;
        if let Ok(pt) = player.single() {
            let d = pt.translation.xz() - p;
            if d.length() < 8.0 {
                let want = d.x.atan2(d.y);
                r.yaw += (want - r.yaw).sin().atan2((want - r.yaw).cos())
                    * (time.delta_secs() * 4.0).min(1.0);
            }
        }
    }
    spots.publish(
        |k| k == NpcKey::Liaison,
        [NpcSpot {
            key: NpcKey::Liaison,
            pos: p,
            reach: 2.4,
            label: tr(*lang, "交談", "Talk").into(),
            detail: tr(
                *lang,
                "自衛隊連絡官 高橋一尉",
                "JSDF liaison, Captain Takahashi",
            )
            .into(),
            through: false,
        }],
    );
}

const LINES: [(&str, &str); 4] = [
    (
        "「大丈夫、必ず助けが来ます。」——別擔心，救援一定會來。",
        "“Daijōbu. Help will come — I promise you that.”",
    ),
    (
        "「你們守住的每一條巷子，我們都看得到。」",
        "“Every alley you hold, we can see it from up there.”",
    ),
    (
        "「空投箱落地會冒紅煙。拿了就走，別在那裡待太久。」",
        "“The drop crate puts out red smoke when it lands. Grab it and go — do not linger.”",
    ),
    (
        "「F-2 只打離你 18 公尺以外的目標。再近，連你也會一起炸到。」",
        "“The F-2s only hit targets 18 m or more from you. Any closer and you would be under the bombs too.”",
    ),
];

#[allow(clippy::too_many_arguments)]
fn talk(
    mut talks: MessageReader<TalkTo>,
    lang: Res<Language>,
    shelter: Res<Shelter>,
    spot: Res<LiaisonSpot>,
    mut state: ResMut<JapanState>,
    mut map: ResMut<MapProgress>,
    mut inventory: ResMut<Inventory>,
    mut dialogue: ResMut<Dialogue>,
    mut sfx: MessageWriter<crate::audio::SfxEvent>,
) {
    let lang = *lang;
    for TalkTo(key) in talks.read() {
        match key {
            NpcKey::Liaison => {
                let first = !state.met;
                state.met = true;
                reveal(&mut state, &mut map, &spot);
                if first {
                    inventory.add("jpradio", 1);
                    inventory.add("battery", 2);
                    sfx.write(crate::audio::SfxEvent::Pickup);
                    dialogue.0 = Some(DialogueCard {
                        title: tr(lang, "高橋一尉（陸上自衛隊 連絡幹部）", "Captain Takahashi (JGSDF liaison officer)").into(),
                        body: tr(
                            lang,
                            "「陸上自衛隊、連絡幹部の高橋一尉です。」——「我是自衛隊的連絡官高橋。日本不會袖手旁觀。這台無線電給你：需要的時候，天空會有人回應。電池省著用，無線電一響，附近的巡邏也會聽到。」（獲得：自衛隊野戰無線電、電池 ×2）",
                            "“I am Captain Takahashi, JGSDF liaison officer. Japan will not stand by and watch. Take this radio: when you need it, someone in the sky will answer. Go easy on the batteries — every call is heard by the patrols nearby.” (Received: JSDF field radio, 2 batteries)",
                        )
                        .into(),
                        options: Vec::new(),
                    });
                    continue;
                }
                state.talk += 1;
                let (zh, en) = LINES[((shelter.day + state.talk) as usize) % LINES.len()];
                let mut options = Vec::new();
                if inventory.count("battery") < 1 {
                    let given = state.battery_day == Some(shelter.day);
                    options.push(DialogueOption {
                        label: tr(lang, "電池", "Battery").into(),
                        detail: if given {
                            tr(
                                lang,
                                "「今天的已經給你了。」",
                                "“I already gave you today’s.”",
                            )
                        } else {
                            tr(lang, "「電池沒了……」", "“I am out of batteries…”")
                        }
                        .into(),
                        key: DialogueKey::LiaisonBattery,
                        enabled: !given,
                    });
                }
                dialogue.0 = Some(DialogueCard {
                    title: tr(lang, "高橋一尉", "Captain Takahashi").into(),
                    body: tr(lang, zh, en).into(),
                    options,
                });
            }
            NpcKey::Radio => {
                if inventory.count("jpradio") == 0 {
                    continue;
                }
                let batteries = inventory.count("battery");
                let options = JpKind::ALL
                    .into_iter()
                    .map(|k| {
                        let cd = state.cd[k.index()].ceil() as u32;
                        DialogueOption {
                            label: k.short(lang).into(),
                            detail: if cd > 0 {
                                match lang {
                                    Language::ZhTw => format!("{}（{cd} 秒）", k.label(lang)),
                                    Language::En => format!("{} ({cd} s)", k.label(lang)),
                                }
                            } else {
                                k.label(lang).into()
                            },
                            key: k.key(),
                            enabled: true,
                        }
                    })
                    .collect();
                dialogue.0 = Some(DialogueCard {
                    title: tr(lang, "自衛隊野戰無線電", "JSDF field radio").into(),
                    body: match lang {
                        Language::ZhTw => {
                            format!("電池：{batteries} 顆。每次呼叫用一顆，附近的巡邏會聽到。")
                        }
                        Language::En => format!(
                            "Batteries: {batteries}. Every call uses one and is heard by nearby patrols."
                        ),
                    },
                    options,
                });
            }
            _ => {}
        }
    }
}

fn choose(
    mut chosen: MessageReader<DialogueChosen>,
    lang: Res<Language>,
    shelter: Res<Shelter>,
    mut state: ResMut<JapanState>,
    mut inventory: ResMut<Inventory>,
    mut notice: ResMut<WorldNotice>,
    mut calls: MessageWriter<CallSupport>,
) {
    for DialogueChosen(key) in chosen.read() {
        match key {
            DialogueKey::LiaisonBattery => {
                if state.battery_day == Some(shelter.day) {
                    notice.text = tr(
                        *lang,
                        "「今天的已經給你了。」",
                        "“I already gave you today’s.”",
                    )
                    .into();
                    continue;
                }
                state.battery_day = Some(shelter.day);
                inventory.add("battery", 1);
                notice.text = tr(
                    *lang,
                    "高橋一尉從背包裡掏出一顆電池給你。",
                    "Captain Takahashi digs a battery out of his pack for you.",
                )
                .into();
            }
            DialogueKey::CallAirdrop => {
                calls.write(CallSupport(JpKind::Drop));
            }
            DialogueKey::CallStrike => {
                calls.write(CallSupport(JpKind::Strike));
            }
            DialogueKey::CallApache => {
                calls.write(CallSupport(JpKind::Heli));
            }
            _ => {}
        }
    }
}

/// The densest 解放軍 group 18–150 m from `p` (most soldiers within 12 m of one).
pub fn strike_target(p: Vec2, foes: &[Vec2]) -> Option<Vec2> {
    let live: Vec<Vec2> = foes
        .iter()
        .copied()
        .filter(|f| (18.0..150.0).contains(&f.distance(p)) && f.distance(p) > 18.0)
        .collect();
    let mut best: Option<(Vec2, usize)> = None;
    for f in &live {
        let n = live.iter().filter(|o| o.distance(*f) < 12.0).count();
        if best.is_none_or(|(_, bn)| n > bn) {
            best = Some((*f, n));
        }
    }
    best.map(|(f, _)| f)
}

/// The track every sortie flies along.
fn track() -> Vec3 {
    Vec3::new(1.0, 0.0, 0.35).normalize()
}

#[allow(clippy::too_many_arguments)]
fn call_support(
    mut commands: Commands,
    mut calls: MessageReader<CallSupport>,
    lang: Res<Language>,
    art: Res<JapanArt>,
    env: Res<CombatEnv>,
    obstacles: Res<crate::map::Obstacles>,
    (mut state, mut stats): (ResMut<JapanState>, ResMut<JapanStats>),
    mut inventory: ResMut<Inventory>,
    (mut notice, mut campaign): (ResMut<WorldNotice>, ResMut<Campaign>),
    mut rng: ResMut<CombatRng>,
    player: Query<&Transform, With<Player>>,
    mut enemies: Query<&mut Enemy>,
    mut sfx: MessageWriter<crate::audio::SfxEvent>,
) {
    let lang = *lang;
    let Ok(pt) = player.single() else { return };
    let pp = pt.translation.xz();
    for CallSupport(k) in calls.read() {
        let k = *k;
        if inventory.count("battery") < 1 {
            notice.text = tr(
                lang,
                "無線電沒電了——找電池（住家、五金行），或回去找高橋一尉",
                "The radio is dead — find batteries (homes, hardware stores), or go back to Captain Takahashi",
            )
            .into();
            continue;
        }
        if !state.ready(k) {
            let cd = state.cd[k.index()].ceil() as u32;
            notice.text = match lang {
                Language::ZhTw => format!("「了解，下一架次 {cd} 秒後才能出動。」"),
                Language::En => {
                    format!("“Understood. The next sortie can launch in {cd} seconds.”")
                }
            };
            continue;
        }
        let dir = track();
        let msg = match k {
            JpKind::Strike => {
                let foes: Vec<Vec2> = enemies
                    .iter()
                    .filter(|e| e.0.alive() && e.0.active(env.night))
                    .map(|e| e.0.pos)
                    .collect();
                let Some(tg) = strike_target(pp, &foes) else {
                    notice.text = tr(
                        lang,
                        "「目標未確認——附近 18～150 公尺內沒有發現解放軍。」",
                        "“No target confirmed — no PLA soldiers 18–150 m from you.”",
                    )
                    .into();
                    continue;
                };
                let c = Vec3::new(tg.x, 42.0, tg.y);
                spawn_craft(
                    &mut commands,
                    &art,
                    CraftKind::Strike,
                    c - dir * 380.0,
                    c + dir * 380.0,
                    75.0,
                    Some(tg),
                    None,
                );
                let off = Vec3::new(-dir.z, 0.0, dir.x) * 14.0;
                spawn_craft(
                    &mut commands,
                    &art,
                    CraftKind::Wingman,
                    c - dir * 420.0 + off,
                    c + dir * 340.0 + off,
                    75.0,
                    None,
                    None,
                );
                stats.strikes += 1;
                tr(
                    lang,
                    "「こちらスピア・ワン、目標確認。投下まで六秒。」（槍隊一號：目標確認，六秒後投彈——離開那裡！）",
                    "“Spear One, target confirmed. Release in six seconds.” — get clear!",
                )
            }
            JpKind::Heli => {
                let c = Vec3::new(pp.x, 18.0, pp.y);
                spawn_craft(
                    &mut commands,
                    &art,
                    CraftKind::Heli,
                    c - dir * 220.0,
                    c,
                    32.0,
                    None,
                    None,
                );
                tr(
                    lang,
                    "「アパッチ、現着まで七秒。頭を下げて。」（阿帕契七秒後到場，壓低身子！）",
                    "“Apache on station in seven seconds. Keep your head down.”",
                )
            }
            JpKind::Drop => {
                let c = Vec3::new(pp.x, 70.0, pp.y);
                let land = free_near(&obstacles, pp + Vec2::new(dir.x, dir.z) * 22.0);
                spawn_craft(
                    &mut commands,
                    &art,
                    CraftKind::Drop,
                    c - dir * 500.0,
                    c + dir * 500.0,
                    48.0,
                    None,
                    Some(land),
                );
                stats.drops += 1;
                tr(
                    lang,
                    "「C-2、投下準備よし。」（C-2 運輸機十秒後通過，空投箱帶紅色煙霧落地。）",
                    "“C-2, ready to drop.” The transport passes over in about ten seconds; the crate comes down on a parachute.",
                )
            }
        };
        state.cd[k.index()] = k.cooldown();
        inventory.take("battery", 1);
        campaign.notice = msg.into();
        campaign.notice_t = 7.0;
        // slowDown: a call ends accelerated time
        campaign.speed = 1;
        campaign.sleeping = false;
        sfx.write(crate::audio::SfxEvent::Radio { dist: 0.0 });
        if k != JpKind::Drop {
            for mut e in &mut enemies {
                combat::soldier::noise(
                    std::iter::once(&mut e.0),
                    pp,
                    60.0,
                    env.rain,
                    env.night,
                    &mut rng.0,
                );
            }
        }
    }
}

/// `freeNear`: an open spot near `p` for the crate.
fn free_near(obstacles: &crate::map::Obstacles, p: Vec2) -> Vec2 {
    for r in 0..12 {
        for k in 0..8 {
            let q = p + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * r as f32 * 2.0;
            if !obstacles.blocked(q, 1.0) && crate::map::world().live_bld_at(q).is_none() {
                return q;
            }
        }
    }
    p
}

#[allow(clippy::too_many_arguments)]
fn spawn_craft(
    commands: &mut Commands,
    art: &JapanArt,
    kind: CraftKind,
    a: Vec3,
    b: Vec3,
    v: f32,
    target: Option<Vec2>,
    land: Option<Vec2>,
) {
    let (mesh, decals) = match kind {
        CraftKind::Strike | CraftKind::Wingman => (art.f2.clone(), f2_decals()),
        CraftKind::Drop => (art.c2.clone(), c2_decals()),
        CraftKind::Heli => (art.ah64.clone(), ah64_decals()),
    };
    let facing = Transform::from_translation(a).looking_at(Vec3::new(b.x, a.y, b.z), Vec3::Y);
    // the models' nose is +Z; looking_at points −Z at the target
    let tf = facing.with_rotation(facing.rotation * Quat::from_rotation_y(std::f32::consts::PI));
    commands
        .spawn((
            Craft {
                kind,
                t: 0.0,
                a,
                b,
                v,
                dropped: false,
                heard: false,
                rotor_t: 0.0,
                gun_t: 0.0,
                target,
                land,
            },
            Mesh3d(mesh),
            MeshMaterial3d(art.painted.clone()),
            tf,
            Visibility::default(),
        ))
        .with_children(|c| {
            for (x, y, z, rx, ry, s) in decals {
                c.spawn((
                    Mesh3d(art.roundel.clone()),
                    MeshMaterial3d(art.roundel_mat.clone()),
                    Transform::from_xyz(x, y, z)
                        .with_rotation(Quat::from_euler(EulerRot::XYZ, rx, ry, 0.0))
                        .with_scale(Vec3::splat(s)),
                    bevy::light::NotShadowCaster,
                ));
            }
            if kind == CraftKind::Heli {
                c.spawn((
                    Rotor,
                    Mesh3d(art.rotor.clone()),
                    MeshMaterial3d(art.painted.clone()),
                    Transform::from_xyz(0.0, 1.6, 0.0),
                ));
            }
        });
}

fn face(tf: &mut Transform, toward: Vec3) {
    let flat = Vec3::new(toward.x, tf.translation.y, toward.z);
    if flat.distance(tf.translation) > 0.01 {
        tf.look_at(flat, Vec3::Y);
        tf.rotate_y(std::f32::consts::PI);
    }
}

#[allow(clippy::too_many_arguments)]
fn fly(
    mut commands: Commands,
    time: Res<Time>,
    pause: Res<PauseOpen>,
    art: Res<JapanArt>,
    world: Res<CombatWorldRes>,
    lang: Res<Language>,
    (mut state, mut stats): (ResMut<JapanState>, ResMut<JapanStats>),
    mut rng: ResMut<CombatRng>,
    mut notice: ResMut<WorldNotice>,
    player: Query<&Transform, (With<Player>, Without<Craft>)>,
    mut crafts: Query<(Entity, &mut Craft, &mut Transform), Without<Rotor>>,
    mut rotors: Query<&mut Transform, (With<Rotor>, Without<Craft>, Without<Player>)>,
    mut enemies: Query<
        (Entity, &mut Enemy, &Transform),
        (Without<Craft>, Without<Player>, Without<Rotor>),
    >,
    mut armor: Option<ResMut<crate::combat::armor::ArmorFleet>>,
    mut out: (
        MessageWriter<crate::audio::SfxEvent>,
        MessageWriter<EnemyDied>,
    ),
) {
    if pause.0 {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    for c in &mut state.cd {
        *c = (*c - dt).max(0.0);
    }
    let Ok(pt) = player.single() else { return };
    let pp = pt.translation.xz();
    let indoor = world.0.building_at(pp).is_some();
    for mut r in &mut rotors {
        r.rotate_y(dt * 28.0);
    }
    for (ent, mut c, mut tf) in &mut crafts {
        c.t += dt;
        if c.kind == CraftKind::Heli {
            // fly in, orbit the player for 45 s firing on soldiers within 55 m, then leave
            c.rotor_t -= dt;
            if c.rotor_t <= 0.0 {
                c.rotor_t = 1.1;
                out.0.write(crate::audio::SfxEvent::Rotor {
                    dist: tf.translation.xz().distance(pp),
                });
            }
            let len = c.a.distance(c.b);
            if c.t * c.v < len {
                tf.translation = c.a.lerp(c.b, c.t * c.v / len);
                continue;
            }
            if c.t > 52.0 {
                tf.translation.y += dt * 6.0;
                tf.translation.x += dt * 40.0;
                if c.t > 60.0 {
                    commands.entity(ent).despawn();
                }
                continue;
            }
            let ang = (c.t - 7.0) * 0.35;
            let at = pp + Vec2::from_angle(ang) * 22.0;
            tf.translation = Vec3::new(at.x, 18.0, at.y);
            let ahead = pp + Vec2::from_angle(ang + 0.3) * 22.0;
            face(&mut tf, Vec3::new(ahead.x, 18.0, ahead.y));
            c.gun_t -= dt;
            if c.gun_t > 0.0 {
                continue;
            }
            c.gun_t = 0.9;
            let Some((foe, fpos)) = enemies
                .iter()
                .filter(|(_, e, _)| e.0.alive() && e.0.pos.distance(at) < 55.0)
                .min_by(|a, b| {
                    a.1.0
                        .pos
                        .distance_squared(at)
                        .total_cmp(&b.1.0.pos.distance_squared(at))
                })
                .map(|(e, s, _)| (e, s.0.pos))
            else {
                continue;
            };
            stats.heli_shots += 1;
            crate::combat::sfx::play_gunshot_sfx(
                &mut out.0,
                crate::combat::tuning::GunFam::Lmg,
                at.distance(pp),
                indoor,
            );
            spawn_tracer(
                &mut commands,
                &art,
                tf.translation,
                Vec3::new(fpos.x, 0.8, fpos.y),
            );
            if rng.0.next_f32() < 0.6
                && let Ok((fe, mut e, etf)) = enemies.get_mut(foe)
            {
                stats.heli_hits += 1;
                if combat::soldier::damage(&mut e.0, 45.0, fpos) {
                    commands.entity(fe).insert(Body::new(e.0.kind));
                    out.1.write(EnemyDied {
                        id: e.0.id,
                        kind: e.0.kind,
                        pos: etf.translation,
                    });
                }
            } else if let Some(armor) = armor.as_deref_mut() {
                let _ = armor.hit_at(fpos, 18.0, true);
            }
            continue;
        }
        let len = c.a.distance(c.b);
        let s = (c.t * c.v / len).min(1.0);
        tf.translation = c.a.lerp(c.b, s);
        // the roar reaches you a moment before the plane is overhead
        if !c.heard && s >= 0.42 {
            c.heard = true;
            out.0.write(crate::audio::SfxEvent::JetPass {
                dist: tf.translation.xz().distance(pp),
            });
        }
        if c.kind == CraftKind::Strike && !c.dropped && s >= 0.5 {
            c.dropped = true;
            if let Some(tg) = c.target {
                let d = (c.b - c.a).with_y(0.0).normalize();
                for (i, o) in [-6.0_f32, 0.0, 6.0].into_iter().enumerate() {
                    commands.spawn(Bomb {
                        at: tg + Vec2::new(d.x, d.z) * o,
                        delay: 0.25 + i as f32 * 0.22,
                    });
                }
                notice.text = tr(*lang, "F-2 投彈命中！", "F-2 bombs on target!").into();
            }
        }
        if c.kind == CraftKind::Drop
            && !c.dropped
            && s >= 0.5
            && let Some(land) = c.land
        {
            c.dropped = true;
            commands.spawn((
                Chute { land },
                Mesh3d(art.chute.clone()),
                MeshMaterial3d(art.painted.clone()),
                Transform::from_xyz(land.x, 60.0, land.y),
                Visibility::default(),
            ));
        }
        if s >= 1.0 {
            commands.entity(ent).despawn();
        }
    }
}

#[derive(Component)]
struct JpTracer(f32);

fn spawn_tracer(commands: &mut Commands, art: &JapanArt, a: Vec3, b: Vec3) {
    let len = a.distance(b);
    if len < 0.1 {
        return;
    }
    let mid = (a + b) * 0.5;
    let tf = Transform::from_translation(mid)
        .looking_at(b, Vec3::Y)
        .with_scale(Vec3::new(0.06, 0.06, len));
    commands.spawn((
        JpTracer(0.12),
        Mesh3d(art.crate_mesh.clone()),
        MeshMaterial3d(art.tracer.clone()),
        tf,
        bevy::light::NotShadowCaster,
    ));
}

#[allow(clippy::too_many_arguments)]
fn bombs(
    mut commands: Commands,
    time: Res<Time>,
    pause: Res<PauseOpen>,
    env: Res<CombatEnv>,
    world: Res<CombatWorldRes>,
    fx: Option<Res<CombatFxAssets>>,
    (mut stats, mut game, mut rng): (ResMut<JapanStats>, ResMut<GameState>, ResMut<CombatRng>),
    player: Query<&Transform, With<Player>>,
    mut q: Query<(Entity, &mut Bomb)>,
    mut tracers: Query<(Entity, &mut JpTracer)>,
    mut enemies: Query<(Entity, &mut Enemy, &Transform), Without<Player>>,
    mut armor: Option<ResMut<crate::combat::armor::ArmorFleet>>,
    mut out: (
        MessageWriter<crate::audio::SfxEvent>,
        MessageWriter<EnemyDied>,
        MessageWriter<PlayerHit>,
    ),
) {
    if pause.0 {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    for (e, mut t) in &mut tracers {
        t.0 -= dt;
        if t.0 <= 0.0 {
            commands.entity(e).despawn();
        }
    }
    let pp = player.single().map_or(Vec2::ZERO, |t| t.translation.xz());
    for (be, mut b) in &mut q {
        b.delay -= dt;
        if b.delay > 0.0 {
            continue;
        }
        commands.entity(be).despawn();
        let p = b.at;
        stats.bombs += 1;
        if let Some(fx) = fx.as_deref() {
            combat::standin::spawn_blast(&mut commands, fx, p);
        }
        out.0.write(crate::audio::SfxEvent::ShellBoom {
            dist: pp.distance(p),
            indoor: world.0.building_at(pp).is_some(),
        });
        // blast(): 220 to soldiers within 6 m; the wounded look where it fell
        if let Some(armor) = armor.as_deref_mut() {
            let _ = armor.hit_at(p, 85.0, true);
        }
        for (ent, mut e, tf) in &mut enemies {
            if e.0.alive()
                && e.0.pos.distance(p) < 6.0
                && combat::soldier::damage(&mut e.0, 220.0, p)
            {
                commands.entity(ent).insert(Body::new(e.0.kind));
                out.1.write(EnemyDied {
                    id: e.0.id,
                    kind: e.0.kind,
                    pos: tf.translation,
                });
            }
            combat::soldier::noise(
                std::iter::once(&mut e.0),
                p,
                45.0,
                env.rain,
                env.night,
                &mut rng.0,
            );
        }
        let dp = pp.distance(p);
        if dp < 6.0 && !game.over {
            let dmg = 45.0 * (1.0 - dp / 6.0);
            game.hp -= dmg;
            out.2.write(PlayerHit {
                dmg,
                cause: HitCause::Grenade,
                bleed: false,
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn chutes(
    mut commands: Commands,
    time: Res<Time>,
    pause: Res<PauseOpen>,
    art: Res<JapanArt>,
    env: Res<CombatEnv>,
    lang: Res<Language>,
    (mut state, mut stats): (ResMut<JapanState>, ResMut<JapanStats>),
    mut progress: ResMut<ScavengeState>,
    mut notice: ResMut<WorldNotice>,
    mut map: ResMut<MapProgress>,
    mut rng: ResMut<CombatRng>,
    mut q: Query<(Entity, &Chute, &mut Transform)>,
    mut enemies: Query<&mut Enemy>,
) {
    if pause.0 {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    for (e, chute, mut tf) in &mut q {
        tf.translation.y = (tf.translation.y - dt * 7.0).max(0.0);
        tf.rotate_y(dt * 0.4);
        if tf.translation.y > 0.0 {
            continue;
        }
        commands.entity(e).despawn();
        stats.landed += 1;
        let id = format!("jpdrop{}", state.drops);
        state.drops += 1;
        progress
            .loot
            .push((id.clone(), airdrop_items(&mut || rng.0.next_f32())));
        progress.drops.push((id.clone(), chute.land.to_array()));
        progress.night_seen.push(id);
        map.add_note(chute.land, NoteKind::Supplies);
        notice.text = tr(
            *lang,
            "日本空投箱落地了（紅色煙霧處）：自衛隊的武器、彈藥和戰鬥糧食。",
            "The Japanese supply crate is down (red smoke): JSDF weapons, ammunition and field rations.",
        )
        .into();
        for i in 0..10 {
            commands.spawn((
                Smoke {
                    t: 0.0,
                    seed: i as f32 * 0.37,
                },
                Mesh3d(art.smoke.clone()),
                MeshMaterial3d(art.smoke_mat.clone()),
                Transform::from_xyz(chute.land.x, 0.5 + i as f32 * 1.1, chute.land.y),
                bevy::light::NotShadowCaster,
            ));
        }
        // the patrols saw the parachute too
        for mut s in &mut enemies {
            combat::soldier::noise(
                std::iter::once(&mut s.0),
                chute.land,
                50.0,
                env.rain,
                env.night,
                &mut rng.0,
            );
        }
    }
}

/// `jpLanded`: what the crate holds.
pub fn airdrop_items(r: &mut impl FnMut() -> f32) -> Stash {
    let mut s = Stash::default();
    s.add(if r() < 0.5 { "type20" } else { "type89" }, 1);
    s.add("a556n", 60);
    s.add("jsdfration", 3);
    s.add("medkit", 1);
    s.add("water", 2);
    s.add("battery", 1);
    if r() < 0.35 {
        s.add("p220", 1);
        s.add("a9", 18);
    }
    if r() < 0.12 {
        s.add("minimi", 1);
    }
    if r() < 0.12 {
        s.add("lmat", 1);
        s.add("lmatm", 1);
    }
    s
}

fn smoke(
    mut commands: Commands,
    time: Res<Time>,
    pause: Res<PauseOpen>,
    mut q: Query<(Entity, &mut Smoke, &mut Transform)>,
) {
    if pause.0 {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    for (e, mut s, mut tf) in &mut q {
        s.t += dt;
        if s.t > 90.0 {
            commands.entity(e).despawn();
            continue;
        }
        // a slow drifting column, renewed from the ground
        tf.translation.y += dt * 1.2;
        tf.translation.x += (s.t * 0.7 + s.seed * 9.0).sin() * dt * 0.3;
        if tf.translation.y > 12.0 {
            tf.translation.y = 0.4;
        }
        let k = 0.6 + tf.translation.y / 12.0 * 1.4;
        tf.scale = Vec3::splat(k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liaison_stands_inside_a_core_building_140_to_280_m_out() {
        let w = crate::map::world();
        let p = liaison_spot(w, w.spawn).expect("a liaison building");
        let b = w.bld_at(p).expect("inside");
        assert!((140.0..280.0).contains(&b.c.distance(w.spawn)));
        assert!(b.door.is_some() && !b.fill);
    }

    #[test]
    fn strike_picks_the_densest_group_out_of_danger_close() {
        let p = Vec2::ZERO;
        let foes = [
            Vec2::new(10.0, 0.0), // too close
            Vec2::new(60.0, 0.0),
            Vec2::new(64.0, 3.0),
            Vec2::new(66.0, -2.0),
            Vec2::new(-90.0, 0.0),
            Vec2::new(200.0, 0.0), // too far
        ];
        let t = strike_target(p, &foes).unwrap();
        assert!(t.x > 55.0 && t.x < 70.0);
        assert!(strike_target(p, &foes[..1]).is_none());
    }

    #[test]
    fn airdrop_always_has_the_core_supplies() {
        let mut seq = [0.9_f32, 0.9, 0.9, 0.9].into_iter().cycle();
        let s = airdrop_items(&mut || seq.next().unwrap());
        assert_eq!(s.count("type89"), 1);
        assert_eq!(s.count("a556n"), 60);
        assert_eq!(s.count("jsdfration"), 3);
        assert_eq!(s.count("battery"), 1);
        let mut low = [0.0_f32].into_iter().cycle();
        let rare = airdrop_items(&mut || low.next().unwrap());
        assert_eq!(rare.count("type20"), 1);
        assert_eq!(rare.count("minimi"), 1);
        assert_eq!(rare.count("lmatm"), 1);
        for (key, _) in rare.stacks() {
            assert!(crate::inventory::item(key).is_some(), "{key}");
        }
    }

    #[test]
    fn saved_state_validates_cooldowns() {
        let mut s = JapanState::default();
        assert!(s.is_valid() && s.ready(JpKind::Drop));
        s.cd[1] = 301.0;
        assert!(!s.is_valid());
        s.cd[1] = 299.0;
        assert!(s.is_valid() && !s.ready(JpKind::Strike));
    }

    #[test]
    fn jsdf_aircraft_and_airdrop_meshes_are_valid_and_bounded() {
        let check = |m: &MeshBuf, label: &str| {
            assert!(!m.is_empty(), "{label} should not be empty");
            assert!(
                m.pos.iter().all(|p| p.iter().all(|v| v.is_finite())),
                "{label} has non-finite coords"
            );
            assert!(
                m.idx.iter().all(|&i| (i as usize) < m.pos.len()),
                "{label} has out-of-range vertex index"
            );
        };
        let (f2, f2d) = f2_mesh();
        check(&f2, "f2");
        assert_eq!(f2d.len(), 2);
        let (c2, c2d) = c2_mesh();
        check(&c2, "c2");
        assert_eq!(c2d.len(), 2);
        let (ah, ahd) = ah64_mesh();
        check(&ah, "ah64");
        assert_eq!(ahd.len(), 2);
        let rotor = build_ah64_rotor_mesh();
        check(&rotor, "ah64_rotor");
        let crate_m = build_airdrop_crate_mesh();
        check(&crate_m, "airdrop_crate");
        let chute = build_chute_mesh();
        check(&chute, "airdrop_chute");
        let (lo, hi) = chute.aabb();
        assert!(
            lo.y >= -0.05 && hi.y > 7.4 && hi.y < 8.0,
            "chute y {lo:?}..{hi:?}"
        );
    }
}
