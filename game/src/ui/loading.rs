//! The loading screen: a picture of the game, a tip, and a bar that follows the
//! work actually being done.
//!
//! It is up from the first frame of a cold start ([`crate::boot`]): through the
//! world thread's phases and the startup stages, until the title is drawn. It
//! comes back when a saved run is continued, from the press until the restored
//! survivor's streets are on screen, and on departure if the streets round the
//! starting point are still being built behind the title. Nothing on it is
//! timed for show: when the work is done it fades out.
//!
//! The run underneath stands still until it has faded ([`hold_world`]): nobody
//! is shot at, and no clock moves, before the street can be seen.

use bevy::prelude::*;
use bevy::ui::UiTargetCamera;
use bevy::window::{AppLifecycle, PrimaryWindow, WindowFocused};

use super::backdrop::{BACKDROPS, BackdropImages};
use super::style::{DIM, INK, SIGNAL, TEXT};
use super::{ConsumedPresses, PauseOpen};
use crate::boot::{Boot, STREETS_EN, STREETS_ZH};
use crate::game_flow::{GameFlow, StartGame};
use crate::i18n::{Language, UiFont, tr};
use crate::input::{ScreenRect, safe_insets};
use crate::map::MapReady;
use crate::save::{ContinueGame, LoadCompleted, SaveStatus};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadingJob {
    Boot,
    Continue,
    /// A new run departed before the streets round the start were built.
    Streets,
}

#[derive(Resource, Debug)]
pub struct LoadingScreen {
    pub job: Option<LoadingJob>,
    /// 1 while up, falling to 0 as it fades out.
    pub alpha: f32,
    /// The bar never moves back.
    pub progress: f32,
    tip: usize,
    tip_age: f32,
    backdrop: usize,
    loaded: bool,
    waited: u32,
    settled: u32,
}

impl Default for LoadingScreen {
    fn default() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos() as usize);
        Self {
            job: None,
            alpha: 0.0,
            progress: 0.0,
            tip: seed % TIPS.len(),
            tip_age: 0.0,
            backdrop: seed / 7,
            loaded: false,
            waited: 0,
            settled: 0,
        }
    }
}

impl LoadingScreen {
    /// Up, or still fading out.
    pub fn visible(&self) -> bool {
        self.job.is_some() || self.alpha > 0.0
    }

    fn start(&mut self, job: LoadingJob) {
        self.job = Some(job);
        self.alpha = 1.0;
        self.progress = 0.0;
        self.loaded = false;
        self.waited = 0;
        self.settled = 0;
        self.tip = (self.tip + 1) % TIPS.len();
        self.tip_age = 0.0;
        if !BACKDROPS.is_empty() {
            self.backdrop = (self.backdrop + 1) % BACKDROPS.len();
        }
    }
}

/// The run behind the loading screen, standing still until the screen is gone.
#[derive(Resource, Default, Debug)]
pub(crate) struct LoadingHold {
    pub on: bool,
    /// Esc, Back or leaving the app meanwhile: the run opens on the pause menu.
    pub menu: bool,
}

/// Nothing to look at yet: the screen is up or fading, or the run under it has
/// still to move. The picture-taking test runs wait for this.
#[cfg(not(target_os = "android"))]
pub(crate) fn covers(world: &World) -> bool {
    world
        .get_resource::<LoadingScreen>()
        .is_some_and(LoadingScreen::visible)
        || world
            .get_resource::<LoadingHold>()
            .is_some_and(|hold| hold.on)
}

/// Holds the run under the screen still, and lets it go once the screen has
/// faded away. [`PauseOpen`] is what everything in the run already stops for;
/// there is no pause menu ([`super::pause::drive_pause`]).
///
/// Runs right after the flow has changed, so not even the first frame of a
/// run passes unseen.
pub(super) fn hold_world(
    flow: Res<State<GameFlow>>,
    screen: Res<LoadingScreen>,
    mut hold: ResMut<LoadingHold>,
    mut pause: ResMut<PauseOpen>,
    mut consumed: ResMut<ConsumedPresses>,
    mut focus: MessageReader<WindowFocused>,
    mut lifecycle: MessageReader<AppLifecycle>,
) {
    let left = focus.read().filter(|event| !event.focused).count()
        + lifecycle
            .read()
            .filter(|event| matches!(event, AppLifecycle::WillSuspend | AppLifecycle::Suspended))
            .count();
    let playing = flow.get() == &GameFlow::Playing;
    let covered = screen.visible() && (playing || flow.get() == &GameFlow::Prologue);
    if !covered && !hold.on {
        return;
    }
    hold.menu |= left > 0;
    // the buttons under the screen cannot be seen, so they cannot be pressed
    consumed.points.clear();
    if covered {
        if !hold.on {
            println!("DTLOADING held flow={:?}", flow.get());
        }
        hold.on = true;
        pause.0 = true;
    } else {
        // the opening has no pause menu
        pause.0 = playing && hold.menu;
        *hold = LoadingHold::default();
        println!("DTLOADING lifted flow={:?} pause={}", flow.get(), pause.0);
    }
}

/// Things worth knowing, each one true of this build.
pub const TIPS: [(&str, &str); 14] = [
    (
        "被狙擊手鎖定時，躲進騎樓、車後或巷子。爬上他那棟樓的頂樓，就能制伏他。",
        "When a sniper locks on, get under an arcade, behind a car or into an alley. Climb to his roof to take him down.",
    ),
    (
        "偵察無人機發現你之後，砲擊和巡邏隊會跟著來。快躲進騎樓或室內。",
        "Once a drone spots you, shells and a patrol follow. Get under an arcade or indoors.",
    ),
    (
        "停電之後，冰箱和容器裡的新鮮食物會開始壞。先吃掉，或拿去換東西。",
        "After the power goes, fresh food in fridges and containers spoils. Eat it first, or trade it.",
    ),
    (
        "用木板釘住門窗，夜裡被搶的機會大減。但敲打聲可能引來巡邏。",
        "Boarding up doors and windows makes a night raid much less likely, but the hammering can draw a patrol.",
    ),
    (
        "附近有佔領軍的時候不能睡覺。先走遠一點。",
        "You cannot sleep with occupiers nearby. Move away first.",
    ),
    (
        "每天清晨六點結算避難所的共同存糧。出門前記得留夠大家的份。",
        "The shelter's shared stock settles at 06:00 every day. Leave enough for everyone before you go out.",
    ),
    (
        "自衛隊的無線電可以請求空投，每次呼叫用掉一顆電池，附近的巡邏也會聽到。",
        "The JSDF radio can call an airdrop. Each call uses a battery, and nearby patrols hear it.",
    ),
    (
        "空投箱落地會冒紅色煙霧。佔領軍也看得到，拿了就走。",
        "An airdrop crate lands in red smoke. The occupiers see it too: take it and go.",
    ),
    (
        "把一個街區的佔領軍趕走，就能奪回那個街區。奪回五個之後，巡邏會退回大路。",
        "Drive the occupiers out of a district to take it back. After five, their patrols pull back to the main roads.",
    ),
    (
        "晚上八點以後宵禁，街上的巡邏更多。",
        "Curfew starts at 20:00, and there are more patrols on the street.",
    ),
    (
        "槍需要對應的彈藥。撿到槍之前，先留意倒下的敵人身上有什麼。",
        "A gun needs its own ammunition. Check what fallen enemies carry.",
    ),
    (
        "按住「打」攻擊；點「蹲」放低身子，貼著牆角和掩蔽物走。",
        "Hold Attack to fight. Tap Crouch to stay low and keep to corners and cover.",
    ),
    (
        "加速時間時，附近一有危險就會停下來。",
        "Accelerated time stops as soon as danger is near.",
    ),
    (
        "死亡就是結束，沒有讀檔。遊戲會自動存檔，也可以在暫停時存檔回主選單。",
        "Death ends the run; there is no reload. The game saves itself, and you can save and quit from the pause menu.",
    ),
];

/// Seconds a tip stays before the next one, on a long wait.
const TIP_SECS: f32 = 7.0;
const FADE_SECS: f32 = 0.35;
/// Frames the survivor's streets must stay on screen before the screen lifts.
const SETTLE_FRAMES: u32 = 8;
/// Frames after the boot for the title to be laid out and drawn underneath.
const TITLE_FRAMES: u32 = 3;

#[derive(Component)]
pub(super) struct LoadingRoot;

#[derive(Component)]
pub(super) struct BootCamera;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Picture,
    Wash,
    TopWash,
    Title,
    Caption,
    TipLabel,
    Tip,
    Step,
    Percent,
    Track,
    Fill,
}

/// Spawned in the first frame, before the world exists, with a camera of its own
/// until the game's presentation camera is up.
pub(super) fn spawn(mut commands: Commands, mut screen: ResMut<LoadingScreen>, font: Res<UiFont>) {
    let camera = commands
        .spawn((
            BootCamera,
            Camera2d,
            Camera {
                order: 50,
                ..default()
            },
        ))
        .id();
    screen.start(LoadingJob::Boot);
    // `apply_font` runs in the held-back `Update`: give the text its face now
    spawn_root(&mut commands, Some(camera), &font.0);
}

fn spawn_root(commands: &mut Commands, camera: Option<Entity>, font: &Handle<Font>) {
    let mut root = commands.spawn((
        LoadingRoot,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100.0),
            height: percent(100.0),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::FlexEnd,
            ..default()
        },
        BackgroundColor(INK),
        GlobalZIndex(500),
        Pickable {
            should_block_lower: true,
            is_hoverable: true,
        },
    ));
    if let Some(camera) = camera {
        root.insert(UiTargetCamera(camera));
    }
    root.with_children(|root| {
        let full = Node {
            position_type: PositionType::Absolute,
            left: px(0.0),
            top: px(0.0),
            width: percent(100.0),
            height: percent(100.0),
            ..default()
        };
        root.spawn((Part::Picture, full.clone(), ImageNode::default()));
        root.spawn((Part::Wash, full.clone(), wash(Part::Wash, 1.0, false)));
        root.spawn((Part::TopWash, full, wash(Part::TopWash, 1.0, false)));
        root.spawn((
            Part::Title,
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
            Text::new("保衛台北"),
            TextFont::from_font_size(FontSize::Px(20.0)).with_font(font.clone()),
            TextColor(TEXT),
        ));
        root.spawn((
            Part::Caption,
            Node {
                position_type: PositionType::Absolute,
                max_width: percent(48.0),
                ..default()
            },
            Text::new(""),
            TextFont::from_font_size(FontSize::Px(11.0)).with_font(font.clone()),
            TextColor(DIM),
            TextLayout::justify(Justify::Right),
        ));
        root.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                width: percent(100.0),
                max_width: px(620.0),
                ..default()
            },
            ContentColumn,
        ))
        .with_children(|column| {
            column.spawn((
                Part::TipLabel,
                Node {
                    margin: UiRect::bottom(px(6.0)),
                    ..default()
                },
                Text::new(""),
                TextFont::from_font_size(FontSize::Px(12.0)).with_font(font.clone()),
                TextColor(DIM),
            ));
            column.spawn((
                Part::Tip,
                Node {
                    margin: UiRect::bottom(px(22.0)),
                    ..default()
                },
                Text::new(""),
                TextFont::from_font_size(FontSize::Px(15.0)).with_font(font.clone()),
                TextColor(TEXT),
            ));
            column
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::End,
                    margin: UiRect::bottom(px(8.0)),
                    column_gap: px(12.0),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Part::Step,
                        Text::new(""),
                        TextFont::from_font_size(FontSize::Px(13.0)).with_font(font.clone()),
                        TextColor(TEXT),
                    ));
                    row.spawn((
                        Part::Percent,
                        Text::new(""),
                        TextFont::from_font_size(FontSize::Px(13.0)).with_font(font.clone()),
                        TextColor(DIM),
                    ));
                });
            column
                .spawn((
                    Part::Track,
                    Node {
                        width: percent(100.0),
                        height: px(3.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.18)),
                ))
                .with_children(|track| {
                    track.spawn((
                        Part::Fill,
                        Node {
                            width: percent(0.0),
                            height: percent(100.0),
                            ..default()
                        },
                        BackgroundColor(SIGNAL),
                    ));
                });
        });
    });
}

#[derive(Component)]
pub(super) struct ContentColumn;

/// The dark washes that keep the text readable over any picture. The blend is
/// in linear light, where a wash darkens far less than its alpha suggests (0.8
/// leaves about half the brightness), so the stops behind text are near 1.
fn wash(part: Part, alpha: f32, portrait: bool) -> BackgroundGradient {
    let stops = |stops: &[(f32, f32)]| {
        stops
            .iter()
            .map(|(dark, at)| ColorStop::percent(INK.with_alpha(dark * alpha), *at))
            .collect::<Vec<_>>()
    };
    if part == Part::TopWash {
        LinearGradient::to_bottom(stops(&[(0.88, 0.0), (0.55, 12.0), (0.0, 26.0)])).into()
    } else if portrait {
        LinearGradient::to_top(stops(&[
            (0.98, 0.0),
            (0.94, 34.0),
            (0.6, 52.0),
            (0.0, 76.0),
        ]))
        .into()
    } else {
        LinearGradient::to_top(stops(&[
            (0.98, 0.0),
            (0.93, 24.0),
            (0.6, 42.0),
            (0.0, 70.0),
        ]))
        .into()
    }
}

/// What the bar says and how far it is.
fn measure(
    screen: &LoadingScreen,
    boot: Option<&Boot>,
    ready: Option<&MapReady>,
    lang: Language,
) -> (String, f32) {
    let streets = |share_before: f32| {
        let (shown, wanted) = ready.map_or((0, 1), |r| r.near);
        let fraction = if wanted == 0 {
            0.0
        } else {
            shown as f32 / wanted as f32
        };
        (
            format!(
                "{}  {} / {}",
                tr(lang, STREETS_ZH, STREETS_EN),
                shown,
                wanted.max(1)
            ),
            share_before + (1.0 - share_before) * fraction,
        )
    };
    match screen.job {
        Some(LoadingJob::Boot) => match boot.map(crate::boot::boot_progress) {
            Some((Some(index), progress)) => {
                let part = &crate::boot::PARTS[index];
                (tr(lang, part.zh, part.en).to_owned(), progress)
            }
            _ => (tr(lang, "打開主選單", "Opening the menu").to_owned(), 1.0),
        },
        Some(LoadingJob::Continue) if !screen.loaded => {
            (tr(lang, "讀取存檔", "Reading your save").to_owned(), 0.08)
        }
        Some(LoadingJob::Continue) => streets(0.15),
        Some(LoadingJob::Streets) => streets(0.0),
        None => (String::new(), 1.0),
    }
}

/// Starts the screen for a continued run, tracks the job, and lays out and fades the screen.
#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut screen: ResMut<LoadingScreen>,
    (boot, ready, flow, status): (
        Option<Res<Boot>>,
        Option<Res<MapReady>>,
        Res<State<GameFlow>>,
        Option<Res<SaveStatus>>,
    ),
    (language, font): (Res<Language>, Res<UiFont>),
    windows: Query<&Window, With<PrimaryWindow>>,
    (mut continues, mut loads, mut starts): (
        MessageReader<ContinueGame>,
        MessageReader<LoadCompleted>,
        MessageReader<StartGame>,
    ),
    (presentation, boot_cameras): (
        Query<(), With<crate::performance::render::PresentationCamera>>,
        Query<Entity, With<BootCamera>>,
    ),
    (mut images, mut pictures): (Option<ResMut<Assets<Image>>>, ResMut<BackdropImages>),
    mut roots: Query<(Entity, &mut Node, &mut Visibility, &mut BackgroundColor), With<LoadingRoot>>,
    mut parts: Query<
        (
            &Part,
            &mut Node,
            Option<&mut Text>,
            Option<&mut TextColor>,
            Option<&mut TextFont>,
            Option<&mut BackgroundColor>,
            Option<&mut ImageNode>,
            Option<&mut BackgroundGradient>,
        ),
        Without<LoadingRoot>,
    >,
    mut columns: Query<&mut Node, (With<ContentColumn>, Without<LoadingRoot>, Without<Part>)>,
) {
    let continued = continues.read().count() > 0;
    let loaded = loads.read().count() > 0;
    let departed = starts.read().count() > 0;
    // The title only takes input once the boot is done, so a press while the boot
    // screen is still fading away hands the screen straight to the next job.
    let free = matches!(screen.job, None | Some(LoadingJob::Boot));
    if (continued || departed) && screen.job == Some(LoadingJob::Boot) {
        println!(
            "DTLOADING done job=Boot ms={}",
            crate::boot::since_launch_ms()
        );
        screen.job = None;
    }
    if continued && free {
        screen.start(LoadingJob::Continue);
        println!("DTLOADING job=Continue");
    }
    let near_full = |ready: &Option<Res<MapReady>>| {
        ready
            .as_ref()
            .is_some_and(|r| r.near.1 > 0 && r.near.0 == r.near.1)
    };
    // only a departure waits for streets: walking or driving never brings the screen up
    if departed && free && !continued && !near_full(&ready) {
        screen.start(LoadingJob::Streets);
        println!("DTLOADING job=Streets");
    }
    if loaded && screen.job == Some(LoadingJob::Continue) {
        screen.loaded = true;
    }
    // the game's presentation camera now draws the UI
    if !presentation.is_empty() {
        for camera in &boot_cameras {
            commands.entity(camera).despawn();
            for (root, _, _, _) in &roots {
                commands.entity(root).remove::<UiTargetCamera>();
            }
        }
    }
    let lang = *language;
    let (step, progress) = measure(&screen, boot.as_deref(), ready.as_deref(), lang);
    screen.progress = screen.progress.max(progress.clamp(0.0, 1.0));
    // finished?
    match screen.job {
        Some(LoadingJob::Boot) => {
            // a few frames for the title to be drawn underneath; the streets round
            // the start keep building behind it
            if boot.as_ref().is_none_or(|b| b.done) {
                screen.settled += 1;
            }
            if screen.settled > TITLE_FRAMES {
                screen.job = None;
                screen.progress = 1.0;
                println!(
                    "DTLOADING done job=Boot ms={}",
                    crate::boot::since_launch_ms()
                );
            }
        }
        Some(LoadingJob::Streets) => {
            if near_full(&ready) {
                screen.settled += 1;
            } else {
                screen.settled = 0;
            }
            if screen.settled > SETTLE_FRAMES {
                screen.job = None;
                screen.progress = 1.0;
                println!(
                    "DTLOADING done job=Streets ms={}",
                    crate::boot::since_launch_ms()
                );
            }
        }
        Some(LoadingJob::Continue) => {
            screen.waited += 1;
            let (shown, wanted) = ready.as_ref().map_or((0, 1), |r| r.near);
            if screen.loaded && flow.get() == &GameFlow::Playing && wanted > 0 && shown == wanted {
                screen.settled += 1;
            } else {
                screen.settled = 0;
            }
            let failed = !screen.loaded
                && screen.waited > 30
                && (flow.get() == &GameFlow::Title
                    || status.as_ref().is_some_and(|s| s.error.is_some()));
            if screen.settled > SETTLE_FRAMES || failed {
                screen.job = None;
                screen.progress = 1.0;
                println!("DTLOADING done job=Continue failed={failed}");
            }
        }
        None => {}
    }
    let dt = time.delta_secs().min(0.1);
    if screen.job.is_none() && screen.alpha > 0.0 {
        screen.alpha = (screen.alpha - dt / FADE_SECS).max(0.0);
    }
    let alpha = screen.alpha;
    for (_, _, mut visibility, mut background) in &mut roots {
        visibility.set_if_neq(if alpha > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        background.0 = INK.with_alpha(alpha);
    }
    if alpha <= 0.0 {
        return;
    }
    screen.tip_age += dt;
    if screen.tip_age > TIP_SECS {
        screen.tip_age = 0.0;
        screen.tip = (screen.tip + 1) % TIPS.len();
    }
    let viewport = windows.iter().next().map_or(Vec2::new(1280.0, 720.0), |w| {
        Vec2::new(w.width(), w.height())
    });
    let portrait = viewport.y > viewport.x;
    let safe = safe_insets(viewport);
    let side = (viewport.x * 0.06).clamp(20.0, 72.0);
    let frame = ScreenRect::new(
        safe.left.max(side),
        safe.top.max(18.0),
        viewport.x - safe.left.max(side) - safe.right.max(side),
        viewport.y - safe.top.max(18.0) - safe.bottom.max(24.0) - 4.0,
    );
    for (_, mut node, _, _) in &mut roots {
        let padding = UiRect {
            left: px(frame.min.x),
            right: px(viewport.x - frame.max.x),
            top: px(frame.min.y),
            bottom: px(viewport.y - frame.max.y),
        };
        if node.padding != padding {
            node.padding = padding;
        }
    }
    for mut column in &mut columns {
        let width = if portrait { percent(100.0) } else { px(620.0) };
        if column.max_width != width {
            column.max_width = width;
        }
    }
    let picture = BACKDROPS
        .len()
        .checked_sub(1)
        .map(|_| screen.backdrop % BACKDROPS.len())
        .and_then(|index| {
            images
                .as_deref_mut()
                .and_then(|images| super::backdrop::image(images, &mut pictures, index))
                .map(|found| (index, found))
        });
    let face = FontSource::Handle(font.0.clone());
    let fade = |color: Color, base: f32| color.with_alpha(base * alpha);
    for (part, mut node, text, color, text_font, background, image, gradient) in &mut parts {
        if let Some(mut text_font) = text_font
            && font.0 != Handle::default()
            && text_font.font != face
        {
            text_font.font = face.clone();
        }
        let set = |text: Option<Mut<Text>>, value: &str| {
            if let Some(mut text) = text
                && text.0 != value
            {
                text.0 = value.to_owned();
            }
        };
        match part {
            Part::Picture => {
                if let (Some(mut image), Some((index, (handle, size)))) = (image, picture.clone()) {
                    let rect = super::style::cover_rect(size, viewport, BACKDROPS[index].focus);
                    if image.image != handle || image.rect != Some(rect) {
                        image.image = handle;
                        image.rect = Some(rect);
                    }
                    image.color = Color::WHITE.with_alpha(alpha);
                    node.display = Display::Flex;
                } else {
                    node.display = Display::None;
                }
            }
            Part::Wash | Part::TopWash => {
                if let Some(mut gradient) = gradient {
                    let next = wash(*part, alpha, portrait);
                    if *gradient != next {
                        *gradient = next;
                    }
                }
            }
            Part::Title => {
                node.left = px(frame.min.x);
                node.top = px(frame.min.y);
                if let Some(mut color) = color {
                    color.0 = fade(TEXT, 1.0);
                }
            }
            Part::Caption => {
                node.right = px(viewport.x - frame.max.x);
                node.top = px(frame.min.y + 4.0);
                let caption = picture.as_ref().map_or(String::new(), |(index, _)| {
                    format!(
                        "{}  {}",
                        tr(lang, "遊戲畫面", "In game"),
                        BACKDROPS[*index].caption(lang)
                    )
                });
                set(text, &caption);
                if let Some(mut color) = color {
                    color.0 = fade(DIM, 1.0);
                }
            }
            Part::TipLabel => {
                set(text, tr(lang, "提示", "Tip"));
                if let Some(mut color) = color {
                    color.0 = fade(DIM, 1.0);
                }
            }
            Part::Tip => {
                let (zh, en) = TIPS[screen.tip % TIPS.len()];
                set(text, tr(lang, zh, en));
                if let Some(mut color) = color {
                    color.0 = fade(TEXT, 1.0);
                }
            }
            Part::Step => {
                set(text, &step);
                if let Some(mut color) = color {
                    color.0 = fade(TEXT, 1.0);
                }
            }
            Part::Percent => {
                set(text, &format!("{:.0}%", screen.progress * 100.0));
                if let Some(mut color) = color {
                    color.0 = fade(DIM, 1.0);
                }
            }
            Part::Track => {
                if let Some(mut background) = background {
                    background.0 = Color::srgba(1.0, 1.0, 1.0, 0.18 * alpha);
                }
            }
            Part::Fill => {
                let width = percent(screen.progress * 100.0);
                if node.width != width {
                    node.width = width;
                }
                if let Some(mut background) = background {
                    background.0 = fade(SIGNAL, 1.0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_flow::{Campaign, FlowSet, GameFlowPlugin};
    use crate::input::{InputPlugin, InputSet, PlayerInput};
    use crate::ui::{FlowUiPlugin, TogglePause, UiModal, pause::PauseRoot, shelter};
    use crate::worldplay::WorldInputSet;
    use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};
    use std::time::Duration;

    const VIEW: Vec2 = Vec2::new(390.0, 844.0);

    /// The flow, the touch controls and the game's own UI, ten frames a second.
    fn app(flow: GameFlow) -> App {
        let mut app = App::new();
        app.insert_resource(crate::boot::BootEnabled)
            .add_plugins((MinimalPlugins, StatesPlugin))
            .init_resource::<Language>()
            .init_resource::<UiFont>()
            .init_resource::<crate::combat::GameState>()
            .init_resource::<crate::inventory::Inventory>()
            .init_resource::<crate::survival::Shelter>()
            .init_resource::<crate::worldplay::PlayerNeeds>()
            .init_resource::<crate::worldplay::MoralPrompt>()
            .init_resource::<crate::worldplay::WorldNotice>()
            .init_resource::<SaveStatus>()
            .init_resource::<MapReady>()
            .init_resource::<crate::player::MoveInput>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Touches>()
            .add_message::<WindowFocused>()
            .add_message::<AppLifecycle>()
            .add_message::<crate::combat::ResetCombat>()
            .add_message::<crate::combat::PlayerDied>()
            .add_message::<crate::audio::SfxEvent>()
            .add_message::<crate::worldplay::WorldAction>()
            .add_message::<crate::save::SaveGame>()
            .add_message::<ContinueGame>()
            .add_message::<LoadCompleted>()
            .add_message::<crate::save::SaveAndMenu>()
            .add_plugins((GameFlowPlugin, InputPlugin, FlowUiPlugin))
            .insert_state(flow)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )))
            .configure_sets(Update, WorldInputSet.after(InputSet).before(FlowSet));
        app.world_mut().spawn((
            Window {
                resolution: (VIEW.x as u32, VIEW.y as u32).into(),
                ..default()
            },
            PrimaryWindow,
        ));
        app.world_mut()
            .spawn((crate::player::Player, Transform::default()));
        app
    }

    /// The loading screen over a run whose streets are not on screen yet.
    fn cover(app: &mut App, job: LoadingJob) {
        app.world_mut().resource_mut::<MapReady>().near = (3, 9);
        let mut screen = app.world_mut().resource_mut::<LoadingScreen>();
        screen.start(job);
        // the save has been read; what is left is the streets
        screen.loaded = true;
    }

    /// The streets arrive: plays until the screen is gone, and the frame after it.
    fn uncover(app: &mut App, mut each: impl FnMut(&App)) {
        app.world_mut().resource_mut::<MapReady>().near = (9, 9);
        for _ in 0..60 {
            if !app.world().resource::<LoadingScreen>().visible() {
                app.update();
                return;
            }
            each(app);
            app.update();
        }
        panic!("the loading screen never faded");
    }

    fn clock(app: &App) -> f32 {
        app.world().resource::<Campaign>().game_min
    }

    fn paused(app: &App) -> bool {
        app.world().resource::<PauseOpen>().0
    }

    fn menus(app: &mut App) -> usize {
        let world = app.world_mut();
        world
            .query_filtered::<(), With<PauseRoot>>()
            .iter(world)
            .count()
    }

    #[test]
    fn a_continued_run_stands_still_until_its_loading_screen_is_gone() {
        let mut app = app(GameFlow::Title);
        app.update();
        app.world_mut().resource_mut::<Campaign>().game_min = 440.0;
        // what a load does: the run begins behind the screen
        cover(&mut app, LoadingJob::Continue);
        app.world_mut()
            .resource_mut::<NextState<GameFlow>>()
            .set(GameFlow::Playing);
        for _ in 0..50 {
            app.update();
            assert_eq!(
                app.world().resource::<State<GameFlow>>().get(),
                &GameFlow::Playing
            );
            // from its first frame on
            assert_eq!(clock(&app), 440.0);
            assert!(paused(&app));
        }
        assert_eq!(menus(&mut app), 0, "a pause menu behind the loading screen");
        uncover(&mut app, |app| {
            assert!(paused(app), "the run moved while the screen was fading");
            assert_eq!(clock(app), 440.0);
        });
        assert!(!paused(&app));
        assert!(clock(&app) > 440.0);
        assert_eq!(menus(&mut app), 0);
    }

    #[test]
    fn a_press_on_the_loading_screen_reaches_nothing_under_it() {
        let mut app = app(GameFlow::Playing);
        app.update();
        cover(&mut app, LoadingJob::Continue);
        app.update();
        // where the pause button, the shelter button and the ground will be
        for point in [
            shelter::toolbar_rects(VIEW)[4].center(),
            shelter::toolbar_rects(VIEW)[1].center(),
            VIEW * 0.5,
        ] {
            app.world_mut()
                .query_filtered::<&mut Window, With<PrimaryWindow>>()
                .single_mut(app.world_mut())
                .unwrap()
                .set_cursor_position(Some(point));
            let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            mouse.clear();
            mouse.press(MouseButton::Left);
            app.update();
            assert!(!app.world().resource::<PlayerInput>().fire);
            assert!(!app.world().resource::<UiModal>().open);
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .release(MouseButton::Left);
            app.update();
        }
        uncover(&mut app, |_| {});
        assert!(!paused(&app), "a press meanwhile opened the pause menu");
        assert!(!app.world().resource::<UiModal>().open);
    }

    #[test]
    fn leaving_while_it_loads_opens_the_run_on_the_pause_menu() {
        let away = |app: &mut App| {
            app.world_mut().write_message(WindowFocused {
                window: Entity::PLACEHOLDER,
                focused: false,
            });
        };
        let suspend = |app: &mut App| {
            app.world_mut().write_message(AppLifecycle::WillSuspend);
        };
        let escape = |app: &mut App| {
            app.world_mut().write_message(TogglePause);
        };
        let twice = |app: &mut App| {
            app.world_mut().write_message(TogglePause);
            app.update();
            app.world_mut().write_message(TogglePause);
        };
        let cases: [(&str, &dyn Fn(&mut App), bool); 4] = [
            ("another window", &away, true),
            ("the app put away", &suspend, true),
            ("Esc or Back", &escape, true),
            ("Esc and Esc again", &twice, false),
        ];
        for (name, act, menu) in cases {
            let mut app = app(GameFlow::Playing);
            app.update();
            cover(&mut app, LoadingJob::Continue);
            app.update();
            act(&mut app);
            app.update();
            app.update();
            assert_eq!(menus(&mut app), 0, "{name}: no menu under the screen");
            let before = clock(&app);
            uncover(&mut app, |_| {});
            assert_eq!(paused(&app), menu, "{name}");
            assert_eq!(menus(&mut app), usize::from(menu), "{name}");
            assert_eq!(clock(&app) == before, menu, "{name}");
        }
    }

    #[test]
    fn the_opening_waits_for_the_loading_screen_too() {
        let mut app = app(GameFlow::Prologue);
        cover(&mut app, LoadingJob::Streets);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        for _ in 0..20 {
            app.update();
            assert_eq!(app.world().resource::<Campaign>().prologue_t, 0.0);
        }
        // a key down behind the screen has not skipped what nobody has seen
        assert_eq!(
            app.world().resource::<State<GameFlow>>().get(),
            &GameFlow::Prologue
        );
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        uncover(&mut app, |app| {
            assert_eq!(app.world().resource::<Campaign>().prologue_t, 0.0);
        });
        assert!(app.world().resource::<Campaign>().prologue_t > 0.0);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(
            app.world().resource::<State<GameFlow>>().get(),
            &GameFlow::Playing
        );
    }

    #[test]
    fn a_run_with_no_loading_screen_is_never_held() {
        let mut app = app(GameFlow::Playing);
        app.update();
        let before = clock(&app);
        app.update();
        assert!(!paused(&app) && clock(&app) > before);
        // and the pause menu is still the player's own
        app.world_mut().write_message(TogglePause);
        app.update();
        app.update();
        assert!(paused(&app));
        assert_eq!(menus(&mut app), 1);
    }
}
