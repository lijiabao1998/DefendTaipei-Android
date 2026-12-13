//! 白面人 characters: the rig model ([`rig`]) and its procedural animation ([`anim`]), driven
//! for the player, the 解放軍 soldiers (from the combat AI's `Enemy` fields, replacing the
//! stand-in capsules) and the civilians wandering the streets of 萬華.

pub mod anim;
mod ground;
mod motion;
pub mod rig;

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

use anim::{Anim, AnimState};
use rig::{J, JOINT_LIST, JOINTS, RigOpts};

use crate::combat::standin::StandinSettings;
use crate::combat::tuning::GunFam;
use crate::combat::{Enemy, GameState, Gunshot, PlayerStance, soldier::SolState};
use crate::geom::MeshBuf;
use crate::player::Player;
use crate::roles::{Gender, SelectedRole};

/// Who wears the rig (decides what drives it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Driver {
    Player,
    Soldier,
    Civilian,
    /// Driven by its owner writing [`RigAnim`] (ROC remnants, the JSDF liaison, families).
    Ally,
}

/// Put this on an entity (with a Transform) to give it a 白面人 body.
#[derive(Component, Clone, Debug)]
pub struct Humanoid {
    pub opts: RigOpts,
    pub driver: Driver,
}

impl Humanoid {
    /// The player before a role is picked: the courier (roleById fallback) in its look.
    pub fn player() -> Self {
        Self {
            opts: player_opts(SelectedRole::default()),
            driver: Driver::Player,
        }
    }
}

fn player_opts(sel: SelectedRole) -> RigOpts {
    let role = sel.role();
    let female = sel.gender == Gender::Female;
    let look = if female { role.look_f } else { role.look_m };
    RigOpts {
        female,
        top: look.top,
        bottom: look.bottom,
        shoes: look.shoes,
        soldier: false,
        jacket: look.jacket,
        pack: None,
        outfit: role.id,
        gun: "",
        helmet: "",
        vest: "",
    }
}

/// The spawned rig: its root (under the character) and one entity per joint.
#[derive(Component)]
pub struct RigParts {
    pub root: Entity,
    pub joints: [Entity; JOINTS],
    pub flash: Option<Entity>,
    pub built: RigOpts,
}

/// Animation state of a rig, plus what the driver wants it to do this frame.
#[derive(Component)]
pub struct RigAnim {
    pub anim: Anim,
    pub state: AnimState,
    pub speed: f32,
    /// Facing (rad about +Y) of the model's +Z.
    pub yaw: f32,
    last_pos: Vec2,
    hurt_was: f32,
    offset: [Vec3; JOINTS],
    ride_blend: f32,
    ride_height: f32,
}

/// A wandering civilian.
#[derive(Component)]
pub struct Civilian {
    target: Vec2,
    speed: f32,
    wait: f32,
    seed: u32,
}

struct BuiltRig {
    parent: [Option<J>; JOINTS],
    offset: [Vec3; JOINTS],
    meshes: Vec<(J, Handle<Mesh>, u8)>,
    lt: f32,
    ls: f32,
    rest_rot: [Quat; JOINTS],
    muzzle: Vec3,
}

#[derive(Resource)]
struct RigAssets {
    skin: Handle<StandardMaterial>,
    cloth: Handle<StandardMaterial>,
    gun: Handle<StandardMaterial>,
    flash_mesh: Handle<Mesh>,
    flash_mat: Handle<StandardMaterial>,
    cache: HashMap<String, Arc<BuiltRig>>,
}

#[derive(SystemSet, Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub(crate) struct Contacts;

pub struct HumanPlugin;

impl Plugin for HumanPlugin {
    fn build(&self, app: &mut App) {
        // the real rig replaces the combat stand-in bodies (the vision cones stay)
        let stage = crate::boot::stage(app, crate::boot::BootStage::People);
        app.insert_resource(StandinSettings { soldiers: false })
            .add_systems(stage, (setup, spawn_civilians))
            .add_systems(
                Update,
                (
                    tag_soldiers,
                    player_look,
                    build_rigs,
                    (drive_player, drive_soldiers, drive_civilians),
                    sample_bystanders,
                    animate_rigs.in_set(Contacts),
                    update_weapon_fx,
                )
                    .chain()
                    .after(crate::combat::CombatSet),
            );
    }
}

/// firearms.ts muzzle flash: two crossed cards stretched along +Z and one facing forward,
/// additive orange-white radial glow.
fn flash_mesh() -> MeshBuf {
    let mut m = MeshBuf::default();
    for r in [0.0, FRAC_PI_2] {
        m.add_white(
            &crate::geom::plane2(0.16, 0.36),
            Mat4::from_translation(Vec3::new(0.0, 0.0, 0.17))
                * Mat4::from_rotation_z(r)
                * Mat4::from_rotation_x(FRAC_PI_2),
        );
    }
    m.add_white(
        &crate::geom::plane2(0.22, 0.22),
        Mat4::from_translation(Vec3::new(0.0, 0.0, 0.02)),
    );
    m
}

fn flash_image() -> Image {
    use crate::map::canvas::{Canvas, rgba};
    let mut c = Canvas::new(64, 64);
    c.radial(
        32.0,
        32.0,
        8.0,
        1.0,
        rgba(255.0, 255.0, 235.0, 1.0),
        rgba(255.0, 214.0, 120.0, 0.95),
    );
    c.radial(
        32.0,
        32.0,
        32.0,
        1.0,
        rgba(255.0, 130.0, 40.0, 0.5),
        rgba(255.0, 90.0, 20.0, 0.0),
    );
    c.radial(
        32.0,
        32.0,
        14.0,
        1.0,
        rgba(255.0, 240.0, 200.0, 0.9),
        rgba(255.0, 180.0, 90.0, 0.0),
    );
    c.to_image(true, false)
}

fn setup(
    mut commands: Commands,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
) {
    let tex = images.add(flash_image());
    commands.insert_resource(RigAssets {
        flash_mesh: meshes.add(flash_mesh().into_mesh()),
        flash_mat: mats.add(StandardMaterial {
            base_color_texture: Some(tex),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        // glossy satin mannequin (matS: roughness 0.32, clearcoat 0.7)
        skin: mats.add(StandardMaterial {
            perceptual_roughness: 0.32,
            clearcoat: 0.7,
            clearcoat_perceptual_roughness: 0.28,
            reflectance: 0.55,
            ..default()
        }),
        cloth: mats.add(StandardMaterial {
            perceptual_roughness: 0.88,
            ..default()
        }),
        gun: mats.add(StandardMaterial {
            perceptual_roughness: 0.40,
            metallic: 0.42,
            ..default()
        }),
        cache: HashMap::new(),
    });
    let mut fx_mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    fx_mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, Vec::<[f32; 3]>::new());
    fx_mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, Vec::<[f32; 3]>::new());
    fx_mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, Vec::<[f32; 2]>::new());
    fx_mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, Vec::<[f32; 4]>::new());
    fx_mesh.insert_indices(Indices::U32(Vec::new()));
    let fx_handle = meshes.add(fx_mesh);
    let fx_mat = mats.add(StandardMaterial {
        base_color: Color::WHITE,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let fx_entity = commands
        .spawn((
            Mesh3d(fx_handle.clone()),
            MeshMaterial3d(fx_mat),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
        ))
        .id();
    commands.insert_resource(WeaponFxPool {
        casings: [CasingSlot::default(); 48],
        cursor: 0,
        rng: 0x2468_ace1,
        mesh: fx_handle,
        entity: fx_entity,
    });
}

#[derive(Clone, Copy, Default)]
struct CasingSlot {
    active: bool,
    red: bool,
    age: f32,
    life: f32,
    pos: Vec3,
    vel: Vec3,
    yaw: f32,
    spin: f32,
}

#[derive(Resource)]
struct WeaponFxPool {
    casings: [CasingSlot; 48],
    cursor: usize,
    rng: u32,
    mesh: Handle<Mesh>,
    entity: Entity,
}

fn update_weapon_fx(
    time: Res<Time>,
    pool: Option<ResMut<WeaponFxPool>>,
    mut shots: MessageReader<Gunshot>,
    player_gun: Option<Res<crate::combat::PlayerGun>>,
    player: Query<&Transform, With<Player>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut vis: Query<&mut Visibility>,
) {
    let Some(mut pool) = pool else { return };
    for shot in shots.read() {
        if shot.fam == GunFam::Launcher {
            continue;
        }
        let seed_a = lcg(&mut pool.rng);
        let seed_b = lcg(&mut pool.rng);
        let seed_c = lcg(&mut pool.rng);
        let ang = seed_a * TAU;
        let idx = pool.cursor;
        pool.cursor = (idx + 1) % pool.casings.len();
        pool.casings[idx] = CasingSlot {
            active: true,
            red: shot.fam == GunFam::Shotgun,
            age: 0.0,
            life: 1.5,
            pos: shot.pos,
            vel: Vec3::new(
                ang.cos() * (1.2 + seed_b * 1.1),
                2.1 + seed_c * 1.0,
                ang.sin() * (1.2 + seed_b * 1.1),
            ),
            yaw: seed_b * TAU,
            spin: (seed_c - 0.5) * 14.0,
        };
    }

    let dt = time.delta_secs().min(0.05);
    let mut buf = MeshBuf::default();
    let box_mesh = crate::geom::cuboid(0.011, 0.011, 0.026);
    for slot in &mut pool.casings {
        if !slot.active {
            continue;
        }
        slot.age += dt;
        if slot.age >= slot.life {
            slot.active = false;
            continue;
        }
        slot.vel.y -= 9.8 * dt;
        slot.pos += slot.vel * dt;
        if slot.pos.y < 0.025 {
            slot.pos.y = 0.025;
            slot.vel.y = -slot.vel.y * 0.36;
            slot.vel.x *= 0.72;
            slot.vel.z *= 0.72;
        }
        slot.yaw += slot.spin * dt;
        let fade = ((slot.life - slot.age) / 0.35).clamp(0.0, 1.0);
        let mut col = if slot.red {
            crate::geom::hex(0xb82924)
        } else {
            crate::geom::hex(0xd4ad42)
        };
        col[3] = fade;
        buf.add(
            &box_mesh,
            Mat4::from_translation(slot.pos) * Mat4::from_rotation_y(slot.yaw),
            col,
        );
    }

    if let Some(p) = player_gun.and_then(|g| g.melee_progress())
        && (0.12..=0.84).contains(&p)
        && let Ok(ptf) = player.single()
    {
        let center = ptf.translation + Vec3::Y * 1.05;
        let f = ptf.forward();
        let fwd_ang = f.z.atan2(f.x);
        let base_ang = fwd_ang + (p - 0.45) * 1.9;
        let alpha = (1.0 - (p - 0.45).abs() * 2.1).clamp(0.0, 1.0) * 0.55;
        let col = [0.85, 0.90, 0.96, alpha];
        let segs = 6usize;
        let r_in = 0.50f32;
        let r_out = 0.88f32;
        let b = buf.pos.len() as u32;
        for i in 0..=segs {
            let t = i as f32 / segs as f32;
            let a = base_ang - 0.55 + t * 1.1;
            let (s, c) = a.sin_cos();
            let pin = [center.x + c * r_in, center.y, center.z + s * r_in];
            let pout = [center.x + c * r_out, center.y, center.z + s * r_out];
            let fade_edge = (t * PI).sin();
            let vcol = [col[0], col[1], col[2], col[3] * fade_edge];
            buf.pos.push(pin);
            buf.nrm.push([0.0, 1.0, 0.0]);
            buf.uv.push([t, 0.0]);
            buf.col.push(vcol);
            buf.pos.push(pout);
            buf.nrm.push([0.0, 1.0, 0.0]);
            buf.uv.push([t, 1.0]);
            buf.col.push(vcol);
        }
        for i in 0..segs as u32 {
            let i0 = b + i * 2;
            buf.idx
                .extend_from_slice(&[i0, i0 + 1, i0 + 2, i0 + 1, i0 + 3, i0 + 2]);
        }
    }

    if let Ok(mut v) = vis.get_mut(pool.entity) {
        if buf.is_empty() {
            v.set_if_neq(Visibility::Hidden);
            return;
        }
        v.set_if_neq(Visibility::Visible);
    }
    if let Some(mut m) = meshes.get_mut(&pool.mesh) {
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, buf.pos);
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, buf.nrm);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, buf.uv);
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, buf.col);
        m.insert_indices(Indices::U32(buf.idx));
    }
}

fn soldier_gun(id: &str) -> &'static str {
    match id {
        "pistol" => "pistol",
        "qsz92" => "qsz92",
        "t75p" => "t75p",
        "glock19" => "glock19",
        "p220" => "p220",
        "rifle" => "rifle",
        "qbz191" => "qbz191",
        "qbz95" => "qbz95",
        "qbu191" => "qbu191",
        "qbu88" => "qbu88",
        "t91" => "t91",
        "t65k2" => "t65k2",
        "xt112" => "xt112",
        "t93" => "t93",
        "t108" => "t108",
        "t75saw" => "t75saw",
        "minimi" => "minimi",
        "qjy88" => "qjy88",
        "qcw05" => "qcw05",
        "t77" => "t77",
        "mp5" => "mp5",
        "qbs09" => "qbs09",
        "m870" => "m870",
        "huntsg" => "huntsg",
        "type20" => "type20",
        "type89" => "type89",
        "kestrel" => "kestrel",
        "at4" => "at4",
        "jav" => "jav",
        "lmat" => "lmat",
        _ => "rifle",
    }
}

fn gun_fam(id: &str) -> Option<GunFam> {
    crate::inventory::item(id)
        .filter(|d| d.kind == crate::inventory::ItemKind::Gun)
        .map(|_| crate::combat::gun_fam(id))
}

/// Every new soldier gets a soldier rig (SOLDIER_OPTS) with its gun.
fn tag_soldiers(mut commands: Commands, added: Query<(Entity, &Enemy), Added<Enemy>>) {
    for (e, en) in &added {
        commands.entity(e).insert(Humanoid {
            opts: RigOpts::soldier(soldier_gun(en.0.weapon)),
            driver: Driver::Soldier,
        });
    }
}

/// The player wears the picked role's look.
fn player_look(
    sel: Res<SelectedRole>,
    inventory: Option<Res<crate::inventory::Inventory>>,
    mut q: Query<&mut Humanoid, With<Player>>,
) {
    for mut h in &mut q {
        let mut o = player_opts(*sel);
        if let Some(bag) = inventory.as_deref() {
            o.gun = crate::inventory::item(&bag.equipped)
                .filter(|d| d.kind.is_weapon() && bag.count(d.id) > 0)
                .map_or("", |d| d.id);
            o.helmet = crate::inventory::item(&bag.helmet)
                .filter(|d| {
                    d.armor_slot == Some(crate::inventory::ArmorSlot::Helmet) && bag.count(d.id) > 0
                })
                .map_or("", |d| d.id);
            o.vest = crate::inventory::item(&bag.vest)
                .filter(|d| {
                    d.armor_slot == Some(crate::inventory::ArmorSlot::Vest) && bag.count(d.id) > 0
                })
                .map_or("", |d| d.id);
        }
        if h.opts != o {
            h.opts = o;
        }
    }
}

fn upload(meshes: &mut Assets<Mesh>, o: &RigOpts) -> BuiltRig {
    let mut m = rig::make_rig(o);
    if m.gun.is_none()
        && let Some(d) = crate::inventory::item(o.gun)
    {
        let mut mesh = MeshBuf::default();
        if d.kind == crate::inventory::ItemKind::Melee {
            let (width, length, color) = match d.id {
                "knife" => (0.08, 0.27, 0xb4bac0),
                "bat" => (0.05, 0.80, 0x916f46),
                _ => (0.035, 0.84, 0x727c83),
            };
            mesh.add(
                &crate::geom::cuboid(width, 0.035, length),
                crate::geom::at(0.0, 0.0, length * 0.35),
                crate::geom::hex(color),
            );
            m.gun = Some(mesh);
        } else if d.kind == crate::inventory::ItemKind::Gun && d.anti_armor == 0.0 {
            let pistol = d.id == "t75p" || d.id == "qsz92" || d.id == "pistol";
            let length = if pistol { 0.22 } else { 0.68 };
            mesh.add(
                &crate::geom::cuboid(0.045, 0.07, length),
                crate::geom::at(0.0, 0.04, length * 0.25),
                crate::geom::hex(0x343c39),
            );
            mesh.add(
                &crate::geom::cuboid(0.035, 0.12, 0.045),
                crate::geom::at(0.0, -0.04, 0.0),
                crate::geom::hex(0x252a2b),
            );
            m.gun = Some(mesh);
            m.muzzle = Vec3::new(0.0, 0.04, length * 0.75);
        }
    }
    let mut out = Vec::new();
    let mut put = |j: J, b: MeshBuf, mat: u8| out.push((j, meshes.add(b.into_mesh()), mat));
    for (j, b) in m.skin {
        put(j, b, 0);
    }
    for (j, b) in m.cloth {
        put(j, b, 1);
    }
    if let Some(g) = m.gun {
        put(J::GunInner, g, 2);
    }
    BuiltRig {
        parent: m.parent,
        offset: m.offset,
        meshes: out,
        lt: m.lt,
        ls: m.ls,
        rest_rot: m.rest_rot,
        muzzle: m.muzzle,
    }
}

/// (Re)build the rig entities of every new / changed [`Humanoid`].
fn build_rigs(
    mut commands: Commands,
    mut assets: ResMut<RigAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut q: Query<(Entity, &Humanoid, Option<&RigParts>, Option<&mut RigAnim>), Changed<Humanoid>>,
) {
    for (e, h, parts, previous) in &mut q {
        if parts.is_some_and(|p| p.built == h.opts) {
            continue;
        }
        if let Some(p) = parts {
            commands.entity(p.root).despawn();
        }
        let key = h.opts.key();
        let built = match assets.cache.get(&key) {
            Some(b) => b.clone(),
            None => {
                let b = Arc::new(upload(&mut meshes, &h.opts));
                assets.cache.insert(key, b.clone());
                b
            }
        };
        let root = commands
            .spawn((Transform::default(), Visibility::default()))
            .id();
        let mut joints = [Entity::PLACEHOLDER; JOINTS];
        for i in 0..JOINT_LIST.len() {
            let t = Transform::from_translation(built.offset[i]).with_rotation(built.rest_rot[i]);
            let je = commands.spawn((t, Visibility::default())).id();
            let parent = built.parent[i].map_or(root, |p| joints[p as usize]);
            commands.entity(parent).add_child(je);
            joints[i] = je;
        }
        for (j, mesh, mat) in &built.meshes {
            let m = match mat {
                0 => assets.skin.clone(),
                1 => assets.cloth.clone(),
                _ => assets.gun.clone(),
            };
            let me = commands
                .spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(m),
                    Transform::default(),
                ))
                .id();
            if h.driver == Driver::Civilian {
                commands.entity(me).insert(NotShadowCaster);
            }
            commands.entity(joints[*j as usize]).add_child(me);
        }
        let flash = built.meshes.iter().any(|m| m.0 == J::GunInner).then(|| {
            let f = commands
                .spawn((
                    Mesh3d(assets.flash_mesh.clone()),
                    MeshMaterial3d(assets.flash_mat.clone()),
                    Transform::from_translation(built.muzzle),
                    Visibility::Hidden,
                    NotShadowCaster,
                ))
                .id();
            commands.entity(joints[J::GunInner as usize]).add_child(f);
            f
        });
        commands.entity(e).add_child(root);
        let gun = gun_fam(h.opts.gun);
        // Equipment rebuilds only replace geometry. Keep the live stride,
        // low stance, springs, hit reaction and vehicle transition intact.
        if let Some(mut r) = previous {
            r.offset = built.offset;
            r.anim.lt = built.lt;
            r.anim.ls = built.ls;
            if r.anim.gun != gun {
                r.anim.shoot_t = 0.0;
                r.anim.heat = 0.0;
                r.anim.motion.change = 1.0;
            }
            r.anim.gun = gun;

            commands.entity(e).insert(RigParts {
                root,
                joints,
                flash,
                built: h.opts.clone(),
            });
            continue;
        }
        let seed = e.index_u32().wrapping_mul(7919);
        commands.entity(e).insert((
            RigParts {
                root,
                joints,
                flash,
                built: h.opts.clone(),
            },
            RigAnim {
                anim: Anim::new(built.lt, built.ls, gun, seed),
                state: AnimState::Idle,
                speed: 0.0,
                yaw: 0.0,
                last_pos: Vec2::NAN,
                hurt_was: 0.0,
                offset: built.offset,
                ride_blend: 0.0,
                ride_height: 0.0,
            },
        ));
    }
}

/// Measured ground speed of an entity this frame (m/s), smoothed.
fn measure(r: &mut RigAnim, p: Vec2, dt: f32) -> f32 {
    let delta = p - r.last_pos;
    r.last_pos = p;
    // Ignore spawn and teleport discontinuities for direction as well as speed.
    r.anim.motion.sample(delta, dt);
    let v = r.anim.motion.velocity.length();
    r.speed += (v - r.speed) * (dt * 10.0).min(1.0);
    r.speed
}

// Includes interpolated remote allies. Network speed and action flags
// are left intact even if an avatar is blocked or relocated.
fn sample_bystanders(
    time: Res<Time>,
    mut q: Query<(&Transform, &mut RigAnim), (Without<Player>, Without<Enemy>)>,
) {
    for (t, mut r) in &mut q {
        let p = t.translation.xz();
        let delta = p - r.last_pos;
        r.last_pos = p;
        r.anim.motion.sample(delta, time.delta_secs());
    }
}

fn drive_player(
    time: Res<Time>,
    state: Res<GameState>,
    stance: Res<PlayerStance>,
    mut actions: MessageReader<crate::worldplay::WorldAction>,
    hint: Option<Res<crate::worldplay::InteractionHint>>,
    door: Option<Res<crate::doors::DoorPrompt>>,
    inventory: Option<Res<crate::inventory::Inventory>>,
    mut shots: MessageReader<Gunshot>,
    mut q: Query<(&Transform, &mut RigAnim), With<Player>>,
    vehicles: Option<Res<crate::vehicles::VehicleFleet>>,
) {
    let dt = time.delta_secs();
    let mut fired = false;
    for shot in shots.read() {
        fired |= shot.by_player;
    }
    // Read the same action stream as keyboard and touch. A missing prompt
    // isn't an interaction, and shooting or mounting interrupts the reach.
    use crate::worldplay::WorldAction;
    let mut use_hand = false;
    let mut high = false;
    for action in actions.read() {
        match action {
            WorldAction::Interact if hint.as_ref().is_some_and(|h| !h.label.is_empty()) => {
                use_hand = true;
                high = door.as_ref().is_some_and(|p| p.0.is_some());
            }
            WorldAction::TakeLoot { .. } | WorldAction::FillWater | WorldAction::Barricade => {
                use_hand = true;
                high = matches!(action, WorldAction::Barricade);
            }
            _ => {}
        }
    }

    for (t, mut r) in &mut q {
        let mounted = vehicles
            .as_ref()
            .is_some_and(|fleet| fleet.current.is_some());
        let sp = measure(&mut r, t.translation.xz(), dt);
        let m = &mut r.anim.motion;
        m.load = inventory
            .as_deref()
            .map_or(0.0, |i| anim::sm((i.weight() - 5.0) / 10.0));
        m.limp = anim::sm((48.0 - state.hp) / 38.0);
        if m.floor
            .replace(t.translation.y)
            .is_some_and(|y| (y - t.translation.y).abs() > 0.55)
        {
            m.landing = 1.0;
            m.velocity = Vec2::ZERO;
        }
        if mounted || fired || state.hp <= 0.0 {
            m.use_time = 0.0;
        } else if use_hand {
            m.use_time = 0.62;
            m.high = high;
        }
        if mounted {
            m.velocity = Vec2::ZERO;
        }

        // the player's root looks down local −Z; the model faces +Z
        let f = t.forward();
        r.yaw = f.x.atan2(f.z);
        r.anim.motion.low = !mounted && (stance.sneak || stance.low_cover);
        if r.anim
            .motion
            .health
            .replace(state.hp)
            .is_some_and(|hp| hp > state.hp)
            && !mounted
        {
            r.anim.hurt();
        }
        if fired {
            r.anim.fire();
        }
        r.state = if state.hp <= 0.0 {
            AnimState::Death
        } else if mounted {
            AnimState::Idle
        } else if r.anim.shoot_t > 0.0 {
            AnimState::Shoot
        } else if stance.sneak || stance.low_cover {
            AnimState::Sneak
        } else if sp > 4.5 {
            AnimState::Run
        } else if sp > 0.2 {
            AnimState::Walk
        } else {
            AnimState::Idle
        };
    }
}

fn drive_soldiers(
    time: Res<Time>,
    mut shots: MessageReader<Gunshot>,
    mut q: Query<(&Enemy, &Transform, &mut RigAnim)>,
) {
    let dt = time.delta_secs();
    let fire: Vec<Vec2> = shots
        .read()
        .filter(|s| !s.by_player)
        .map(|s| s.pos.xz())
        .collect();
    for (e, t, mut r) in &mut q {
        let s = &e.0;
        let _ = measure(&mut r, t.translation.xz(), dt);
        r.speed = s.moved;
        // original: mesh.rotation.y = π/2 − dir (model faces +Z)
        r.yaw = FRAC_PI_2 - s.dir;
        r.anim.motion.low = s.crouch;
        r.anim
            .motion
            .gesture(s.m_hit, crate::combat::tuning::MELEE_WINDUP, false, dt);
        if fire.iter().any(|p| p.distance(s.pos) < 0.6) {
            r.anim.fire();
        }
        if s.hurt_t > r.hurt_was + 0.01 {
            r.anim.hurt();
        }
        r.hurt_was = s.hurt_t;
        r.state = if s.state == SolState::Dead {
            AnimState::Death
        } else if s.aiming {
            AnimState::Aim
        } else if s.crouch && s.moved < 0.2 {
            AnimState::Sneak
        } else if s.moved > 4.5 {
            AnimState::Run
        } else if s.moved > 0.2 {
            AnimState::Walk
        } else {
            AnimState::Idle
        };
    }
}

/// Write the rig's joint transforms from its animation.
fn animate_rigs(
    time: Res<Time>,
    player_gun: Option<Res<crate::combat::PlayerGun>>,
    mut q: Query<(&mut RigAnim, &RigParts, Option<&Player>)>,
    mut tf: Query<&mut Transform, (Without<RigAnim>, Without<Player>)>,
    mut vis: Query<&mut Visibility, Without<RigAnim>>,
    vehicles: Option<Res<crate::vehicles::VehicleFleet>>,
) {
    let dt = time.delta_secs().min(0.1);
    let e = |v: Vec3| Quat::from_euler(EulerRot::XYZ, v.x, v.y, v.z);
    for (mut r, p, player) in &mut q {
        let (state, yaw, speed) = (r.state, r.yaw, r.speed);
        r.anim.animate(state, yaw, speed, dt);
        let mut o = r.anim.out;
        let melee_progress = player
            .filter(|_| state != AnimState::Death && r.ride_blend <= f32::EPSILON)
            .and_then(|_| player_gun.as_deref().and_then(|gun| gun.melee_progress()));
        if state != AnimState::Death {
            if let Some(fam) = r.anim.gun {
                motion::carry(
                    &mut o,
                    &r.offset,
                    fam,
                    r.anim.w_aim,
                    r.anim.phase,
                    speed,
                    &r.anim.motion,
                );
            } else if !p.built.gun.is_empty() {
                // Maintain a loose elbow while the one-handed prop follows the wrist.
                o.la_r.x = o.la_r.x.min(-0.42);
                o.hand_r = Quat::from_rotation_x(-0.16 + 0.08 * r.anim.phase.sin());
            }
            if let Some(t) = melee_progress {
                motion::swing(&mut o, t, p.built.gun);
            }
            if melee_progress.is_none() {
                r.anim.motion.interact(&mut o, &r.offset);
            }
        }
        if state != AnimState::Death {
            let off = r.offset;
            r.anim.plant(&mut o, &off, dt);
            r.anim.out = o;
        }
        let mounted = player.and_then(|_| vehicles.as_deref().and_then(|fleet| fleet.current()));
        if player.is_some() {
            let target = if mounted.is_some() { 1.0 } else { 0.0 };
            r.ride_blend += (target - r.ride_blend).clamp(-dt * 4.0, dt * 4.0);
            if let Some(vehicle) = mounted {
                r.ride_height = vehicle.spec().seat_y - 0.45;
            }
            let blend = r.ride_blend;
            if blend > 0.0 {
                r.anim.motion.ride(&mut o, blend);
                r.anim.feet.landed = false;
            }
            if let Ok(mut visibility) = vis.get_mut(p.root) {
                visibility.set_if_neq(if mounted.is_some_and(|v| !v.spec().two) && blend > 0.5 {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                });
            }
            if let Ok(mut visibility) = vis.get_mut(p.joints[J::Weapon as usize]) {
                visibility.set_if_neq(if mounted.is_some() {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                });
            }
        }
        if let Some(f) = p.flash
            && let Ok(mut v) = vis.get_mut(f)
        {
            // flashT: 50 ms of flame at the start of each 140 ms kick
            v.set_if_neq(if r.anim.shoot_t > 0.09 {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
        // the root carries the facing: the player's own transform already turns, the rest don't
        let root_rot = if player.is_some() {
            Quat::from_rotation_y(PI)
        } else {
            Quat::from_rotation_y(yaw)
        } * Quat::from_rotation_y(o.spin);
        if let Ok(mut t) = tf.get_mut(p.root) {
            t.rotation = root_rot;
            if player.is_some() {
                t.translation.y = r.ride_height * r.ride_blend;
            }
        }
        let set = |tf: &mut Query<&mut Transform, (Without<RigAnim>, Without<Player>)>,
                   j: J,
                   pos: Option<Vec3>,
                   rot: Quat| {
            if let Ok(mut t) = tf.get_mut(p.joints[j as usize]) {
                if let Some(pos) = pos {
                    t.translation = pos;
                }
                t.rotation = rot;
            }
        };
        let off = r.offset;
        set(&mut tf, J::Body, Some(o.body_pos), e(o.body_rot));
        set(
            &mut tf,
            J::Hips,
            Some(Vec3::new(
                off[J::Hips as usize].x,
                o.hips_y,
                off[J::Hips as usize].z,
            )),
            Quat::from_rotation_y(o.hips_yaw),
        );
        set(&mut tf, J::Spine, None, e(o.spine));
        set(&mut tf, J::Chest, None, e(o.chest));
        let neck = Quat::IDENTITY.slerp(e(o.head), 0.36);
        set(&mut tf, J::Neck, None, neck);
        set(&mut tf, J::Head, None, neck.inverse() * e(o.head));
        set(&mut tf, J::ThL, None, e(o.th_l));
        set(&mut tf, J::ThR, None, e(o.th_r));
        set(&mut tf, J::ShL, None, Quat::from_rotation_x(o.sh_l));
        set(&mut tf, J::ShR, None, Quat::from_rotation_x(o.sh_r));
        set(&mut tf, J::FtL, None, o.sole_l);
        set(&mut tf, J::FtR, None, o.sole_r);
        set(&mut tf, J::UaL, None, e(o.ua_l));
        set(&mut tf, J::UaR, None, e(o.ua_r));
        set(&mut tf, J::LaL, None, e(o.la_l));
        set(&mut tf, J::LaR, None, e(o.la_r));
        set(&mut tf, J::HandL, None, o.hand_l);
        set(&mut tf, J::HandR, None, o.hand_r);
        set(&mut tf, J::Weapon, None, e(o.weapon));
        set(
            &mut tf,
            J::GunInner,
            Some(Vec3::new(0.0, 0.0, o.gun_back)),
            Quat::IDENTITY,
        );
    }
}

// ---- civilians ----

const CIV_TOPS: [u32; 10] = [
    0x9a6a8a, 0xd8d4c8, 0x3d5a78, 0xb84a52, 0x6a7a5a, 0xe0c89a, 0x2a2a30, 0x8a9ab0, 0xc87a3a,
    0xf0f0f0,
];
const CIV_BOTTOMS: [u32; 6] = [0x34363e, 0x2a3a5a, 0x3a3f4a, 0x5a4a3a, 0x1e2a50, 0x6a6a6a];
const CIV_SHOES: [u32; 4] = [0xe8e8e8, 0x222222, 0x3a2a1e, 0xf4f4f4];

fn lcg(s: &mut u32) -> f32 {
    *s = s.wrapping_mul(1664525).wrapping_add(1013904223);
    (*s >> 8) as f32 / (1u32 << 24) as f32
}

/// A few 萬華 residents out on the street around the start.
fn spawn_civilians(mut commands: Commands) {
    let w = crate::map::world();
    let obs = crate::map::Obstacles::new(w.clone());
    let mut seed = 0x51_7e_u32;
    let mut n = 0;
    for _ in 0..400 {
        if n >= 14 {
            break;
        }
        let a = lcg(&mut seed) * std::f32::consts::TAU;
        let r = 6.0 + lcg(&mut seed) * 40.0;
        let p = w.spawn + Vec2::from_angle(a) * r;
        if obs.blocked(p, 0.5) {
            continue;
        }
        n += 1;
        let pick = |s: &mut u32, v: &[u32]| v[(lcg(s) * v.len() as f32) as usize % v.len()];
        let opts = RigOpts {
            female: lcg(&mut seed) < 0.5,
            top: pick(&mut seed, &CIV_TOPS),
            bottom: pick(&mut seed, &CIV_BOTTOMS),
            shoes: pick(&mut seed, &CIV_SHOES),
            soldier: false,
            jacket: (lcg(&mut seed) < 0.25).then(|| pick(&mut seed, &CIV_BOTTOMS)),
            pack: (lcg(&mut seed) < 0.2).then_some(0x2f3a2a),
            outfit: "",
            gun: "",
            helmet: "",
            vest: "",
        };
        commands.spawn((
            Humanoid {
                opts,
                driver: Driver::Civilian,
            },
            Civilian {
                target: p,
                speed: 0.9 + lcg(&mut seed) * 0.6,
                wait: lcg(&mut seed) * 3.0,
                seed,
            },
            Transform::from_xyz(p.x, 0.0, p.y),
            Visibility::default(),
        ));
    }
}

fn drive_civilians(
    mut shots: MessageReader<Gunshot>,
    time: Res<Time>,
    obstacles: Res<crate::map::Obstacles>,
    mut q: Query<(&mut Civilian, &mut Transform, Option<&mut RigAnim>)>,
) {
    let dt = time.delta_secs().min(0.1);
    let reports: Vec<_> = shots.read().map(|s| s.pos.xz()).collect();
    for (mut c, mut t, mut r) in &mut q {
        let p = t.translation.xz();
        if let Some(rig) = r.as_deref_mut()
            && let Some(delta) = reports
                .iter()
                .map(|q| *q - p)
                .filter(|v| v.length_squared() < 18.0 * 18.0)
                .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
        {
            rig.anim
                .motion
                .startle(delta, rig.yaw, 0.62 + (c.seed % 11) as f32 * 0.04);
        }
        if c.wait > 0.0 {
            c.wait -= dt;
            if let Some(mut r) = r {
                r.speed = 0.0;
                r.state = AnimState::Idle;
            }
            continue;
        }
        let d = c.target - p;
        if d.length() < 0.5 {
            // next errand: a free spot a few metres to 15 m away, then a pause
            let mut s = c.seed;
            for _ in 0..12 {
                let q = p + Vec2::from_angle(lcg(&mut s) * std::f32::consts::TAU)
                    * (3.0 + lcg(&mut s) * 12.0);
                if !obstacles.blocked(q, 0.5) && obstacles.los(p, q) {
                    c.target = q;
                    break;
                }
            }
            c.wait = lcg(&mut s) * 4.0;
            c.seed = s;
            continue;
        }
        let dir = d.normalize();
        let np = obstacles.move_circle(p, p + dir * c.speed * dt, 0.35);
        if np.distance(p) < c.speed * dt * 0.3 {
            c.target = p; // stuck: pick another errand
        }
        t.translation.x = np.x;
        t.translation.z = np.y;
        if let Some(mut r) = r {
            r.speed = c.speed;
            r.yaw = dir.x.atan2(dir.y);
            r.state = AnimState::Walk;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_melee_and_firearm_models_build_valid_geometry() {
        for def in crate::inventory::ITEMS {
            match def.kind {
                crate::inventory::ItemKind::Melee => {
                    let buf = rig::melee_model(def.id)
                        .unwrap_or_else(|| panic!("missing melee_model for {}", def.id));
                    assert!(!buf.is_empty(), "{} mesh should not be empty", def.id);
                    assert_eq!(buf.idx.len() % 3, 0);
                    assert!(buf.idx.iter().all(|&i| (i as usize) < buf.pos.len()));
                }
                crate::inventory::ItemKind::Gun => {
                    let (buf, _) = rig::gun_model(def.id)
                        .unwrap_or_else(|| panic!("missing gun_model for {}", def.id));
                    assert!(!buf.is_empty(), "{} mesh should not be empty", def.id);
                    assert_eq!(buf.idx.len() % 3, 0);
                    assert!(buf.idx.iter().all(|&i| (i as usize) < buf.pos.len()));
                }
                _ => {}
            }
        }
        for (helmet, vest) in [
            ("mhelmet", "pvest"),
            ("helmet", "vest"),
            ("rochelm", "rocvest"),
        ] {
            let mut opts = player_opts(SelectedRole::default());
            opts.helmet = helmet;
            opts.vest = vest;
            opts.gun = "xt112";
            let model = rig::make_rig(&opts);
            assert!(model.gun.is_some());
            assert!(!model.cloth.is_empty());
        }
    }

    #[test]
    fn all_roles_and_faction_rigs_build_valid_bounded_geometry() {
        let check_rig = |label: &str, opts: RigOpts| {
            let model = rig::make_rig(&opts);
            assert!(!model.skin.is_empty(), "{label} skin should not be empty");
            assert!(!model.cloth.is_empty(), "{label} cloth should not be empty");
            let total_verts: usize = model
                .skin
                .iter()
                .chain(&model.cloth)
                .map(|(_, m)| {
                    assert!(
                        m.pos.iter().flatten().all(|v| v.is_finite()),
                        "{label} non-finite pos"
                    );
                    assert!(
                        m.nrm.iter().flatten().all(|v| v.is_finite()),
                        "{label} non-finite nrm"
                    );
                    assert!(
                        m.idx.iter().all(|&i| (i as usize) < m.pos.len()),
                        "{label} bad index"
                    );
                    m.vcount()
                })
                .sum();
            assert!(
                total_verts <= 12_000,
                "{label} rig vertices {total_verts} exceeded budget"
            );
        };
        for role in &crate::roles::ROLES {
            for gender in [Gender::Male, Gender::Female] {
                check_rig(
                    role.id,
                    player_opts(SelectedRole {
                        id: role.id,
                        gender,
                    }),
                );
            }
        }
        check_rig("pla", RigOpts::soldier("qbz191"));
        let mut roc = RigOpts::soldier("t91");
        roc.outfit = "roc";
        check_rig("roc", roc);
        let mut jsdf = RigOpts::soldier("type20");
        jsdf.outfit = "jsdf";
        check_rig("jsdf", jsdf);
    }
}
