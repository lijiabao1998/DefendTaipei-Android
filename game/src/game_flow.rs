//! Game flow ported from the web build's opening, death, and 奪回萬華 ending.
//!
//! [`GameFlow`] is the only game-state enum. Title → prologue → playing, then
//! death, reclaiming all fifteen 萬華 districts, or an evacuation. Screens and
//! pointer input belong to [`crate::ui`]. This module only advances state and
//! writes story messages. The one visual it still owns is the prologue phone
//! banner, despawned on leaving [`GameFlow::Prologue`].

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::combat::{GameState, PlayerDied, ResetCombat};
use crate::story::{
    ACT_KEYS, ALL_CLEAR_ID, AM765_STATION, AlertKind, DistrictReclaimed, EvacComplete, EvacRoute,
    GAME_MINUTES_PER_REAL_SECOND, PRO_NEWS, PROLOGUE_START_MIN, RunStoryEvent, STORY_LATE,
    STORY_PROLOGUE, StoryAlert, StoryBroadcast, StoryEmit, TIMELINE, WANHUA_DISTRICTS, act_title,
    event_by_id, script_by_id,
};

/// A report this many game minutes late (a jump in time) is only recorded, as in the original.
const STALE_MIN: f32 = 120.0;
/// Act 1's card comes this far into the commute (v24.47 `PRO.t > 4.4`).
const ACT1_CARD_SEC: f32 = 4.4;
/// The raid follows the morning's last report once it has been on the phone this long.
const RAID_AFTER_LAST_SEC: f32 = 6.0;

/// Single source of truth for where the session is.
#[derive(States, Clone, PartialEq, Eq, Hash, Debug)]
pub enum GameFlow {
    Title,
    Prologue,
    Playing,
    GameOver(Ending),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Ending {
    /// `die()` — 你陣亡了.
    Death,
    /// Every 萬華 district taken back — 奪回萬華.
    Reclaimed,
    /// Helicopter extraction to the carrier.
    EvacHelicopter,
    /// Boat extraction down the Tamsui.
    EvacBoat,
}

/// Title button / Enter. Starts the prologue.
#[derive(Message, Clone, Copy, Debug)]
pub struct StartGame;

/// Death or ending screen back to the title. Also the original reload.
#[derive(Message, Clone, Copy, Debug)]
pub struct RestartGame;

/// 跳過開場. Prologue only.
#[derive(Message, Clone, Copy, Debug)]
pub struct SkipPrologue;

#[derive(Resource, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Campaign {
    pub reclaimed: Vec<String>,
    /// v24.14 where the player stood when each area fell (its crowd stands there).
    pub reclaim_at: Vec<(String, [f32; 2])>,
    pub(crate) prologue_t: f32,
    pub(crate) news_i: usize,
    pub(crate) raid: bool,
    /// Family-group message during the air raid (`updatePrologue` stage 2).
    pub(crate) family: bool,
    /// In-game minutes from 00:00 on day 1. The prologue pins this to 07:20.
    pub game_min: f32,
    /// Fraction lost when the public f32 clock is rounded. Persisting this carry
    /// lets a frame advance time even after one frame is smaller than a clock ULP.
    pub clock_remainder: f64,
    /// One in-game day lasts 1, 2, or 4 real hours.
    pub day_hours: u8,
    /// Original speed controls: 1, 3, or 20.
    pub speed: u8,
    pub sleeping: bool,
    /// Helicopter or boat already taken. Closes the window the way `UT.ev.ex` does.
    pub(crate) evac_taken: bool,
    /// Phone / radio line. The prologue card and the in-play card read it.
    pub(crate) notice: String,
    pub(crate) notice_t: f32,
    pub(crate) fired: Vec<String>,
    /// v24.47 act 1 (前兆) events already played in the prologue.
    pub(crate) act1_i: usize,
    /// v24.47 act-4 reports and the game minute they were received (the journal's time for the ones that come
    /// by progress, not by the clock).
    pub(crate) story_at: Vec<(String, u32)>,
    /// Set by Continue: the first story check records act-4 reports that are already due without playing them,
    /// so a save from before they existed does not get them all at once.
    #[serde(skip)]
    pub(crate) quiet: bool,
    /// Act title cards waiting to be shown, one at a time. Act 1's is the only one shown in the prologue.
    #[serde(skip)]
    pub(crate) act_q: Vec<u8>,
}

impl Default for Campaign {
    fn default() -> Self {
        Self {
            reclaimed: Vec::new(),
            reclaim_at: Vec::new(),
            prologue_t: 0.0,
            news_i: 0,
            raid: false,
            family: false,
            game_min: 0.0,
            clock_remainder: 0.0,
            day_hours: 1,
            speed: 1,
            sleeping: false,
            evac_taken: false,
            notice: String::new(),
            notice_t: 0.0,
            fired: Vec::new(),
            act1_i: 0,
            story_at: Vec::new(),
            quiet: false,
            act_q: Vec::new(),
        }
    }
}

impl Campaign {
    fn has(&self, id: &str) -> bool {
        self.fired.iter().any(|fired| fired == id)
    }

    /// `actCard`: queue act `n`'s title card once per run (`act_<n>` in the save).
    pub(crate) fn act_card(&mut self, act: u8) {
        if let Some(key) = ACT_KEYS.get(usize::from(act).wrapping_sub(1))
            && !self.has(key)
        {
            self.fired.push((*key).to_owned());
            self.act_q.push(act);
        }
    }

    /// A stale report's act: recorded as seen, no card.
    fn act_seen(&mut self, act: u8) {
        if let Some(key) = ACT_KEYS.get(usize::from(act).wrapping_sub(1))
            && !self.has(key)
        {
            self.fired.push((*key).to_owned());
        }
    }
}

/// Prologue phone card. [`DespawnOnExit`] removes it when play (or any other state) begins.
#[derive(Component)]
struct PrologueBanner;

#[derive(Component)]
struct PrologueBannerText;

/// In-play phone / radio card. Despawns on leaving [`GameFlow::Playing`], so an ending is only the UI screen.
#[derive(Component)]
struct PlayingBanner;

#[derive(Component)]
struct PlayingBannerText;

#[derive(Component)]
struct PlayingBannerFooter;

/// The act title card on screen (`actUp`): which act, and how long it has been up. Counted per frame, at most
/// 0.25 s a frame, and not while the game is paused or a panel is open, so a slow first frame after a start cannot
/// fade the card out before it has faded in.
#[derive(Resource, Default, Clone, Debug)]
pub struct ActCardUp {
    pub act: Option<u8>,
    pub t: f32,
}

/// How long an act card stays up (v24.47).
const ACT_CARD_SECS: f32 = 7.2;

impl ActCardUp {
    /// Fades in over 1.4 s, holds until 5.6 s, fades out by 7.2 s.
    pub fn alpha(&self) -> f32 {
        if self.act.is_none() {
            return 0.0;
        }
        let t = self.t;
        if t < 1.4 {
            t / 1.4
        } else if t < 5.6 {
            1.0
        } else {
            ((ACT_CARD_SECS - t) / 1.6).clamp(0.0, 1.0)
        }
    }
}

#[derive(Component)]
struct ActCardRoot;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum ActCardPart {
    Number,
    Title,
    Line,
}

/// Ordered clock/story stage. Shelter dawn and world vitals follow it.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct FlowSet;

pub struct GameFlowPlugin;

impl Plugin for GameFlowPlugin {
    fn build(&self, app: &mut App) {
        app.insert_state(GameFlow::Title)
            .init_resource::<Campaign>()
            .init_resource::<ActCardUp>()
            .add_message::<StartGame>()
            .add_message::<RestartGame>()
            .add_message::<SkipPrologue>()
            .add_message::<RunStoryEvent>()
            .add_message::<StoryAlert>()
            .add_message::<StoryBroadcast>()
            .add_message::<DistrictReclaimed>()
            .add_message::<EvacComplete>()
            .configure_sets(
                Update,
                FlowSet
                    .after(crate::input::InputSet)
                    .before(crate::combat::CombatSet),
            )
            .add_systems(
                Update,
                (
                    apply_flow,
                    prologue,
                    advance_story,
                    story_events,
                    reclaim,
                    sync_over,
                    sync_prologue_banner,
                )
                    .chain()
                    .in_set(FlowSet),
            )
            .add_systems(Startup, spawn_act_card)
            .add_systems(Update, tick_act_card.after(FlowSet))
            .add_systems(
                PostUpdate,
                (sync_playing_banner, show_act_card)
                    .in_set(crate::ui::UiBuildSet)
                    .after(crate::hud::HudSet)
                    .run_if(crate::boot::done),
            );
    }
}

fn apply_flow(
    state: Res<State<GameFlow>>,
    mut next: ResMut<NextState<GameFlow>>,
    mut campaign: ResMut<Campaign>,
    mut resets: MessageWriter<ResetCombat>,
    mut alerts: MessageWriter<StoryAlert>,
    mut starts: MessageReader<StartGame>,
    mut restarts: MessageReader<RestartGame>,
    mut skips: MessageReader<SkipPrologue>,
    mut deaths: MessageReader<PlayerDied>,
    mut evacs: MessageReader<EvacComplete>,
    preferences: Option<Res<crate::settings::GamePreferences>>,
) {
    for _ in restarts.read() {
        *campaign = Campaign::default();
        resets.write(ResetCombat);
        next.set(GameFlow::Title);
    }
    if !matches!(state.get(), GameFlow::Title) {
        starts.clear();
    } else if !starts.is_empty() {
        starts.clear();
        *campaign = Campaign::default();
        campaign.day_hours = preferences.as_ref().map_or(1, |p| {
            if matches!(p.day_hours, 1 | 2 | 4) {
                p.day_hours
            } else {
                1
            }
        });
        campaign.game_min = PROLOGUE_START_MIN;
        resets.write(ResetCombat);
        next.set(GameFlow::Prologue);
    }
    if matches!(state.get(), GameFlow::Prologue) && !skips.is_empty() {
        skips.clear();
        campaign.notice.clear();
        campaign.notice_t = 0.0;
        next.set(GameFlow::Playing);
    } else {
        skips.clear();
    }
    if matches!(state.get(), GameFlow::Playing | GameFlow::Prologue) && !deaths.is_empty() {
        deaths.clear();
        // Damage and extraction can arrive in the same frame. A fatal hit must
        // never be overwritten by the later evacuation message.
        evacs.clear();
        campaign.notice_t = 0.0;
        next.set(GameFlow::GameOver(Ending::Death));
        return;
    } else {
        deaths.clear();
    }
    for evac in evacs.read() {
        if matches!(state.get(), GameFlow::Playing) {
            let ending = match evac.route {
                EvacRoute::Helicopter => Ending::EvacHelicopter,
                EvacRoute::Boat => Ending::EvacBoat,
            };
            alerts.write(StoryAlert {
                kind: AlertKind::Clear,
            });
            campaign.notice_t = 0.0;
            next.set(GameFlow::GameOver(ending));
        }
    }
}

fn prologue(
    time: Res<Time>,
    state: Res<State<GameFlow>>,
    mut next: ResMut<NextState<GameFlow>>,
    mut campaign: ResMut<Campaign>,
    mut alerts: MessageWriter<StoryAlert>,
    mut broadcasts: MessageWriter<StoryBroadcast>,
    pause: Option<Res<crate::ui::PauseOpen>>,
) {
    // held still while the loading screen is over it
    if pause.is_some_and(|p| p.0) || !matches!(state.get(), GameFlow::Prologue) {
        return;
    }
    campaign.prologue_t += time.delta_secs();
    let t = campaign.prologue_t;
    if !campaign.raid {
        // v24.47 act 1 (前兆) opens with its title card and plays between the morning's own pushes
        if t > ACT1_CARD_SEC {
            campaign.act_card(1);
        }
        loop {
            let push = PRO_NEWS
                .get(campaign.news_i)
                .map(|p| p.0)
                .filter(|sec| t >= *sec);
            let story = STORY_PROLOGUE
                .get(campaign.act1_i)
                .and_then(|e| e.sec)
                .filter(|sec| t >= *sec);
            match (push, story) {
                (Some(push), story) if story.is_none_or(|sec| push <= sec) => {
                    let (_, who, text) = PRO_NEWS[campaign.news_i];
                    campaign.notice = format!("{who}\n{text}");
                    campaign.notice_t = 6.0;
                    campaign.news_i += 1;
                }
                (_, Some(_)) => {
                    let event = &STORY_PROLOGUE[campaign.act1_i];
                    campaign.act1_i += 1;
                    if deliver(&mut campaign, &mut alerts, &mut broadcasts, event) {
                        campaign.notice_t = 6.0;
                    }
                }
                _ => break,
            }
        }
    }
    let last = PRO_NEWS
        .iter()
        .map(|p| p.0)
        .chain(STORY_PROLOGUE.iter().filter_map(|e| e.sec))
        .fold(0.0, f32::max);
    let read = campaign.news_i >= PRO_NEWS.len()
        && campaign.act1_i >= STORY_PROLOGUE.len()
        && t >= last + RAID_AFTER_LAST_SEC;
    // No commute target on this slice: the raid starts once the morning's last report has been on the phone
    // for a moment, as stage 2 of the original.
    if !campaign.raid && (read || t > 75.0) {
        campaign.raid = true;
        campaign.prologue_t = 0.0;
        alerts.write(StoryAlert {
            kind: AlertKind::Alert,
        });
        campaign.notice = "國家級警報\n飛彈空襲警報！共軍部隊於淡水河沿岸登陸，請立即就近避難，遠離窗戶。\n\n防空廣播：「這不是演習！這不是演習！請民眾立即進入地下室或避難處所……」".into();
        campaign.notice_t = 8.0;
    } else if campaign.raid && !campaign.family && campaign.prologue_t > 5.0 {
        campaign.family = true;
        campaign.notice = "家族群組\n你在哪？？西園路那邊有軍車開進來了！不要出門！\n\n街口傳來履帶聲——穿著陌生迷彩的士兵封鎖了路口。".into();
        campaign.notice_t = 8.0;
    } else if campaign.raid && campaign.prologue_t > 16.0 {
        next.set(GameFlow::Playing);
        // The phone card belongs to the prologue. Playing must not inherit it.
        campaign.notice.clear();
        campaign.notice_t = 0.0;
    }
    campaign.notice_t = (campaign.notice_t - time.delta_secs()).max(0.0);
}

/// Plays a catalog event once: records it, then [`play`]s it. `false` if it had already played.
fn deliver(
    campaign: &mut Campaign,
    alerts: &mut MessageWriter<StoryAlert>,
    broadcasts: &mut MessageWriter<StoryBroadcast>,
    event: &crate::story::StoryEvent,
) -> bool {
    if campaign.has(event.id) {
        return false;
    }
    campaign.fired.push(event.id.to_string());
    play(campaign, alerts, broadcasts, event);
    true
}

/// Shows an event (sender above the text; narration alone) and runs its effects. A radio sender also starts the
/// radio bed, as the timeline's 📻 lines do.
fn play(
    campaign: &mut Campaign,
    alerts: &mut MessageWriter<StoryAlert>,
    broadcasts: &mut MessageWriter<StoryBroadcast>,
    event: &crate::story::StoryEvent,
) {
    campaign.notice = match event.who {
        Some(who) => format!("{who}\n{}", event.text),
        None => event.text.to_string(),
    };
    campaign.notice_t = if event.id == ALL_CLEAR_ID { 10.0 } else { 8.0 };
    if event.radio
        && let Some(who) = event.who
    {
        broadcasts.write(StoryBroadcast {
            id: event.id,
            station: who,
            text: event.text,
        });
    }
    for step in event.emits {
        match step {
            StoryEmit::Broadcast(id) => {
                if let Some(script) = script_by_id(id) {
                    broadcasts.write(StoryBroadcast {
                        id: script.id,
                        station: AM765_STATION,
                        text: script.text,
                    });
                }
            }
            StoryEmit::AlertTest => {
                alerts.write(StoryAlert {
                    kind: AlertKind::Test,
                });
            }
            StoryEmit::Alert => {
                alerts.write(StoryAlert {
                    kind: AlertKind::Alert,
                });
            }
            StoryEmit::AlertClear => {
                alerts.write(StoryAlert {
                    kind: AlertKind::Clear,
                });
            }
            StoryEmit::TimeSlow => {
                // `time.slow`: fast-forward drops to normal speed and a sleeping survivor wakes
                campaign.speed = 1;
                campaign.sleeping = false;
            }
        }
    }
}

/// `updateStory`: each `STORY` row once, when `gameMin` reaches it. 📻 lines also start the radio bed.
/// A row's first fresh report opens its act's title card. Then v24.47 act 4 (反攻): after the evacuation
/// window by time, and whenever enough of 萬華 has been taken back.
fn advance_story(
    time: Res<Time>,
    state: Res<State<GameFlow>>,
    mut game: ResMut<GameState>,
    mut campaign: ResMut<Campaign>,
    mut alerts: MessageWriter<StoryAlert>,
    mut broadcasts: MessageWriter<StoryBroadcast>,
    pause: Option<Res<crate::ui::PauseOpen>>,
) {
    if pause.is_some_and(|p| p.0) || !matches!(state.get(), GameFlow::Playing) {
        return;
    }
    let dt = time.delta_secs();
    let scale = if campaign.sleeping {
        20.0
    } else {
        f32::from(campaign.speed)
    };
    let exact = f64::from(campaign.game_min)
        + campaign.clock_remainder
        + f64::from(dt) * f64::from(scale) * f64::from(GAME_MINUTES_PER_REAL_SECOND)
            / f64::from(campaign.day_hours);
    campaign.game_min = exact as f32;
    campaign.clock_remainder = exact - f64::from(campaign.game_min);
    game.survived = campaign.game_min;
    campaign.notice_t = (campaign.notice_t - dt).max(0.0);
    for line in TIMELINE {
        if campaign.game_min < line.minute as f32 || campaign.fired.iter().any(|id| id == line.id) {
            continue;
        }
        campaign.fired.push(line.id.to_string());
        // a report this late (a jump in time) only runs its effects; the journal still lists it
        if campaign.game_min - (line.minute as f32) < STALE_MIN {
            campaign.notice = format!("{}\n{}", line.who, line.text);
            campaign.notice_t = 7.0;
            campaign.act_card(line.act);
        } else {
            campaign.act_seen(line.act);
        }
        if line.radio {
            broadcasts.write(StoryBroadcast {
                id: line.id,
                station: line.who,
                text: line.text,
            });
        }
    }
    let quiet = std::mem::take(&mut campaign.quiet);
    for event in STORY_LATE {
        if campaign.has(event.id) {
            continue;
        }
        let due = match (event.at, event.sectors) {
            (Some(at), _) => campaign.game_min >= at as f32,
            // `progressReached`: 萬華's areas only (`libN`)
            (None, Some(areas)) => crate::sectors::campaign_reclaimed(&campaign.reclaimed) >= areas,
            (None, None) => false,
        };
        if !due {
            continue;
        }
        // stale (a jump in time) or already due when the save was loaded: recorded, not played
        let fresh = !quiet
            && event
                .at
                .is_none_or(|at| campaign.game_min - (at as f32) < STALE_MIN);
        campaign.fired.push(event.id.to_owned());
        let minute = campaign.game_min as u32;
        campaign.story_at.push((event.id.to_owned(), minute));
        if fresh {
            play(&mut campaign, &mut alerts, &mut broadcasts, event);
            // the timed ones open act four (day 9); an older save gets the card with its next fresh one
            if event.at.is_some() {
                campaign.act_card(4);
            }
        }
    }
}

fn story_events(
    mut campaign: ResMut<Campaign>,
    mut runs: MessageReader<RunStoryEvent>,
    mut alerts: MessageWriter<StoryAlert>,
    mut broadcasts: MessageWriter<StoryBroadcast>,
) {
    for run in runs.read() {
        let Some(event) = event_by_id(&run.id) else {
            campaign.notice = format!("沒有這個故事事件：{}", run.id);
            campaign.notice_t = 4.0;
            continue;
        };
        deliver(&mut campaign, &mut alerts, &mut broadcasts, event);
    }
}

fn reclaim(
    state: Res<State<GameFlow>>,
    mut next: ResMut<NextState<GameFlow>>,
    mut campaign: ResMut<Campaign>,
    mut taken: MessageReader<DistrictReclaimed>,
    mut alerts: MessageWriter<StoryAlert>,
    mut broadcasts: MessageWriter<StoryBroadcast>,
) {
    for district in taken.read() {
        if WANHUA_DISTRICTS.contains(&district.name.as_str())
            && !campaign.reclaimed.iter().any(|name| name == &district.name)
        {
            campaign.reclaimed.push(district.name.clone());
            campaign.notice = format!("已奪回{}", district.name);
            campaign.notice_t = 5.0;
        }
    }
    if matches!(state.get(), GameFlow::Playing)
        && crate::sectors::campaign_reclaimed(&campaign.reclaimed) >= WANHUA_DISTRICTS.len()
    {
        if let Some(event) = event_by_id(ALL_CLEAR_ID) {
            deliver(&mut campaign, &mut alerts, &mut broadcasts, event);
        }
        campaign.notice_t = 0.0;
        next.set(GameFlow::GameOver(Ending::Reclaimed));
    }
}

fn sync_over(
    state: Res<State<GameFlow>>,
    pause: Option<Res<crate::ui::PauseOpen>>,
    mut game: ResMut<GameState>,
) {
    let live = matches!(state.get(), GameFlow::Prologue | GameFlow::Playing)
        && !pause.is_some_and(|p| p.0);
    if !live {
        game.over = true;
    } else if game.hp > 0.0 {
        game.over = false;
    }
}

/// Draws the current prologue phone line. The entity is marked [`DespawnOnExit`]
/// so leaving the prologue cannot leave the card on screen.
fn sync_prologue_banner(
    mut commands: Commands,
    state: Res<State<GameFlow>>,
    campaign: Res<Campaign>,
    card: Option<Single<&mut Visibility, With<PrologueBanner>>>,
    body: Option<Single<&mut Text, With<PrologueBannerText>>>,
) {
    if !matches!(state.get(), GameFlow::Prologue) {
        return;
    }
    let show = campaign.notice_t > 0.0 && !campaign.notice.is_empty();
    let Some(mut card) = card else {
        commands
            .spawn((
                PrologueBanner,
                DespawnOnExit(GameFlow::Prologue),
                Node {
                    position_type: PositionType::Absolute,
                    top: px(12),
                    left: px(16),
                    right: px(16),
                    padding: UiRect::all(px(10)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.05, 0.07, 0.11)),
                GlobalZIndex(70),
                Visibility::Hidden,
            ))
            .with_child((
                PrologueBannerText,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgb(0.86, 0.93, 1.0)),
                TextLayout::justify(Justify::Left),
            ));
        return;
    };
    **card = if show {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if show && let Some(mut body) = body {
        body.0 = campaign.notice.clone();
    }
}

/// The phone/radio banner shares the HUD geometry and opens the journal on tap.
/// The full original report is available in that journal even on a short phone.
fn sync_playing_banner(
    mut commands: Commands,
    state: Res<State<GameFlow>>,
    campaign: Res<Campaign>,
    modal: Option<Res<crate::ui::UiModal>>,
    pause: Option<Res<crate::ui::PauseOpen>>,
    lang: Option<Res<crate::i18n::Language>>,
    geometry: Option<Res<crate::hud::HudGeometry>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    card: Option<Single<(&mut Visibility, &mut Node), With<PlayingBanner>>>,
    body: Option<
        Single<
            (&mut Text, &mut Node),
            (
                With<PlayingBannerText>,
                Without<PlayingBannerFooter>,
                Without<PlayingBanner>,
            ),
        >,
    >,
    footer: Option<Single<&mut Text, (With<PlayingBannerFooter>, Without<PlayingBannerText>)>>,
) {
    if !matches!(state.get(), GameFlow::Playing) {
        return;
    }
    let viewport = windows.iter().next().map_or(Vec2::new(1280.0, 720.0), |w| {
        Vec2::new(w.width(), w.height())
    });
    let rect = geometry
        .as_ref()
        .and_then(|g| g.banner)
        .unwrap_or_else(|| crate::hud::survival_hud_layout(viewport, false).banner);
    let footer_copy = crate::i18n::tr(
        lang.as_ref().map_or(crate::i18n::Language::ZhTw, |l| **l),
        "點一下查看通報與日誌",
        "Tap to read reports and journal",
    );
    let Some(mut card) = card else {
        commands
            .spawn((
                PlayingBanner,
                DespawnOnExit(GameFlow::Playing),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(rect.min.x),
                    top: px(rect.min.y),
                    width: px(rect.width()),
                    height: px(rect.height()),
                    padding: UiRect::all(px(8)),
                    border: UiRect::left(px(3)),
                    border_radius: BorderRadius::all(px(5)),
                    overflow: Overflow::clip(),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(4),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.05, 0.07, 0.10, 0.94)),
                BorderColor::all(Color::srgb(0.52, 0.64, 0.77)),
                GlobalZIndex(25),
                Visibility::Hidden,
                Pickable::IGNORE,
            ))
            .with_children(|parent| {
                parent.spawn((
                    PlayingBannerText,
                    Node {
                        width: percent(100),
                        height: px(rect.height() - 35.0),
                        overflow: Overflow::clip(),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    Text::new(""),
                    TextFont::from_font_size(FontSize::Px(12.0)),
                    TextColor(Color::srgb(0.86, 0.93, 1.0)),
                    TextLayout::new(Justify::Left, LineBreak::WordOrCharacter),
                ));
                parent.spawn((
                    PlayingBannerFooter,
                    Text::new(footer_copy),
                    TextFont::from_font_size(FontSize::Px(10.0)),
                    TextColor(Color::srgb(0.75, 0.69, 0.50)),
                ));
            });
        return;
    };
    let show = campaign.notice_t > 0.0
        && !campaign.notice.is_empty()
        && !modal.is_some_and(|m| m.open)
        && !pause.is_some_and(|p| p.0);
    *card.0 = if show {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    card.1.left = px(rect.min.x);
    card.1.top = px(rect.min.y);
    card.1.width = px(rect.width());
    card.1.height = px(rect.height());
    if let Some(mut body) = body {
        body.1.height = px((rect.height() - 35.0).max(15.0));
        if show {
            body.0.0 = campaign.notice.clone();
        }
    }
    if let Some(mut footer) = footer {
        footer.0 = footer_copy.to_owned();
    }
}

/// `actCardsTick`: one card at a time. A card holds still while the game is paused or a panel is open, and goes
/// when the run ends. Only act 1's card is shown during the prologue; an area's reclaim title goes first.
fn tick_act_card(
    time: Res<Time<Real>>,
    state: Res<State<GameFlow>>,
    pause: Option<Res<crate::ui::PauseOpen>>,
    modal: Option<Res<crate::ui::UiModal>>,
    reclaim: Option<Res<crate::sectors::ReclaimTitle>>,
    mut campaign: ResMut<Campaign>,
    mut up: ResMut<ActCardUp>,
) {
    let started = matches!(state.get(), GameFlow::Prologue | GameFlow::Playing);
    let held = pause.is_some_and(|p| p.0) || modal.is_some_and(|m| m.open);
    if up.act.is_some() {
        if !held {
            up.t += time.delta_secs().min(0.25);
        }
        if up.t >= ACT_CARD_SECS || !started {
            *up = ActCardUp::default();
        }
        return;
    }
    if !started || held {
        return;
    }
    let Some(&next) = campaign.act_q.first() else {
        return;
    };
    if matches!(state.get(), GameFlow::Prologue) && next != 1 {
        return;
    }
    if reclaim.is_some_and(|r| r.age.is_some()) {
        return;
    }
    campaign.act_q.remove(0);
    if act_title(next).is_some() {
        *up = ActCardUp {
            act: Some(next),
            t: 0.0,
        };
    }
}

fn spawn_act_card(mut commands: Commands) {
    let part = |part: ActCardPart, size: f32, color: Color| {
        (
            part,
            Text::new(""),
            TextFont::from_font_size(FontSize::Px(size)),
            TextColor(color),
            TextLayout::new(Justify::Center, LineBreak::WordOrCharacter),
            TextShadow {
                offset: Vec2::new(0.0, 2.0),
                color: Color::NONE,
            },
            Pickable::IGNORE,
        )
    };
    commands
        .spawn((
            ActCardRoot,
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: percent(30),
                padding: UiRect::horizontal(px(16)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(7),
                ..default()
            },
            Visibility::Hidden,
            GlobalZIndex(31),
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            root.spawn(part(ActCardPart::Number, 15.0, ACT_NUMBER_COLOR));
            root.spawn(part(ActCardPart::Title, 48.0, Color::WHITE));
            root.spawn(part(ActCardPart::Line, 16.0, ACT_LINE_COLOR));
        });
}

const ACT_NUMBER_COLOR: Color = Color::srgb(0.812, 0.847, 0.890);
const ACT_LINE_COLOR: Color = Color::srgb(0.910, 0.886, 0.816);

/// Spreads a Chinese heading out the way the card's letter-spacing does. Other languages are left alone.
fn spaced(text: &str, lang: crate::i18n::Language) -> String {
    if lang == crate::i18n::Language::ZhTw {
        let chars: Vec<String> = text.chars().map(String::from).collect();
        chars.join(" ")
    } else {
        text.to_owned()
    }
}

#[allow(clippy::type_complexity)]
fn show_act_card(
    up: Res<ActCardUp>,
    state: Res<State<GameFlow>>,
    pause: Option<Res<crate::ui::PauseOpen>>,
    modal: Option<Res<crate::ui::UiModal>>,
    lang: Option<Res<crate::i18n::Language>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut root: Query<(&mut Visibility, &mut Node, &mut GlobalZIndex), With<ActCardRoot>>,
    mut parts: Query<(
        &ActCardPart,
        &mut Text,
        &mut TextColor,
        &mut TextFont,
        &mut TextShadow,
    )>,
) {
    let alpha = up.alpha();
    let act = up.act.and_then(act_title);
    let shown = alpha > 0.0
        && act.is_some()
        && matches!(state.get(), GameFlow::Prologue | GameFlow::Playing)
        && !pause.is_some_and(|p| p.0)
        && !modal.is_some_and(|m| m.open);
    let viewport = windows.iter().next().map_or(Vec2::new(1280.0, 720.0), |w| {
        Vec2::new(w.width(), w.height())
    });
    // The prologue is an opaque text screen: act 1's card goes above it, where its lines fade out to make room.
    let (top, layer) = if matches!(state.get(), GameFlow::Prologue) {
        (px(crate::ui::prologue_layout(viewport).heading.min.y), 45)
    } else {
        (percent(30), 31)
    };
    for (mut v, mut node, mut z) in &mut root {
        v.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if node.top != top {
            node.top = top;
        }
        if z.0 != layer {
            z.0 = layer;
        }
    }
    let Some(act) = act.filter(|_| shown) else {
        return;
    };
    let lang = lang.map_or(crate::i18n::Language::ZhTw, |l| *l);
    let pick = |pair: (&'static str, &'static str)| crate::i18n::tr(lang, pair.0, pair.1);
    // clamp(13px,1.8vw,17px), clamp(34px,7vw,64px), clamp(14px,2.2vw,19px)
    let vw = viewport.x / 100.0;
    for (part, mut text, mut color, mut font, mut shadow) in &mut parts {
        let (copy, size, base) = match part {
            ActCardPart::Number => (
                spaced(pick(act.number), lang),
                (1.8 * vw).clamp(13.0, 17.0),
                ACT_NUMBER_COLOR,
            ),
            ActCardPart::Title => (
                spaced(pick(act.title), lang),
                (7.0 * vw).clamp(34.0, 64.0),
                Color::WHITE,
            ),
            ActCardPart::Line => (
                pick(act.line).to_owned(),
                (2.2 * vw).clamp(14.0, 19.0),
                ACT_LINE_COLOR,
            ),
        };
        if text.0 != copy {
            text.0 = copy;
        }
        color.0 = base.with_alpha(alpha);
        font.font_size = FontSize::Px(size);
        shadow.color = Color::srgba(0.0, 0.0, 0.0, 0.85 * alpha);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_run_clock_carries_sub_ulp_frames_and_survives_serialization() {
        // These are the exact f32 magnitudes at which the former clock stopped
        // advancing at 60 FPS with a four-hour or one-hour day respectively.
        for (minute, day_hours) in [(32_768.0, 4), (131_072.0, 1)] {
            let mut app = App::new();
            app.init_resource::<Time>()
                .insert_resource(State::new(GameFlow::Playing))
                .insert_resource(Campaign {
                    game_min: minute,
                    day_hours,
                    ..default()
                })
                .init_resource::<GameState>()
                .add_message::<StoryAlert>()
                .add_message::<StoryBroadcast>()
                .add_systems(Update, advance_story);
            let step = std::time::Duration::from_nanos(16_666_667);
            let mut expected = f64::from(minute);
            for frame in 0..120 {
                app.world_mut().resource_mut::<Time>().advance_by(step);
                let dt = app.world().resource::<Time>().delta_secs();
                expected +=
                    f64::from(dt) * f64::from(GAME_MINUTES_PER_REAL_SECOND) / f64::from(day_hours);
                app.update();
                if frame == 60 {
                    let encoded = serde_json::to_vec(app.world().resource::<Campaign>()).unwrap();
                    app.insert_resource(serde_json::from_slice::<Campaign>(&encoded).unwrap());
                }
            }
            let clock = app.world().resource::<Campaign>();
            assert!(clock.game_min > minute, "day_hours={day_hours}");
            assert!(
                (f64::from(clock.game_min) + clock.clock_remainder - expected).abs() < 1e-8,
                "day_hours={day_hours}: {} + {} vs {expected}",
                clock.game_min,
                clock.clock_remainder
            );
        }
    }

    #[test]
    fn day_length_preference_is_copied_only_when_departing() {
        let mut app = App::new();
        app.insert_resource(State::new(GameFlow::Title))
            .init_resource::<NextState<GameFlow>>()
            .init_resource::<Campaign>()
            .insert_resource(crate::settings::GamePreferences {
                day_hours: 4,
                ..default()
            })
            .add_message::<ResetCombat>()
            .add_message::<StoryAlert>()
            .add_message::<StartGame>()
            .add_message::<RestartGame>()
            .add_message::<SkipPrologue>()
            .add_message::<PlayerDied>()
            .add_message::<EvacComplete>()
            .add_systems(Update, apply_flow);
        app.world_mut().write_message(StartGame);
        app.update();
        assert_eq!(app.world().resource::<Campaign>().day_hours, 4);
        app.insert_resource(State::new(GameFlow::Playing));
        app.world_mut()
            .resource_mut::<crate::settings::GamePreferences>()
            .day_hours = 1;
        app.update();
        assert_eq!(app.world().resource::<Campaign>().day_hours, 4);
    }
    #[test]
    fn fatal_hit_wins_over_an_evacuation_in_the_same_frame() {
        let mut app = App::new();
        app.insert_resource(State::new(GameFlow::Playing))
            .init_resource::<NextState<GameFlow>>()
            .init_resource::<Campaign>()
            .add_message::<ResetCombat>()
            .add_message::<StoryAlert>()
            .add_message::<StartGame>()
            .add_message::<RestartGame>()
            .add_message::<SkipPrologue>()
            .add_message::<PlayerDied>()
            .add_message::<EvacComplete>()
            .add_systems(Update, apply_flow);
        app.world_mut().write_message(PlayerDied);
        app.world_mut().write_message(EvacComplete {
            route: EvacRoute::Helicopter,
        });
        app.update();
        assert!(matches!(
            app.world().resource::<NextState<GameFlow>>(),
            NextState::Pending(GameFlow::GameOver(Ending::Death))
        ));
        // The queued extraction was consumed rather than delayed to the next
        // update, where it could replace the pending death transition.
        app.update();
        assert!(matches!(
            app.world().resource::<NextState<GameFlow>>(),
            NextState::Pending(GameFlow::GameOver(Ending::Death))
        ));
    }

    /// What the story systems said this run.
    #[derive(Resource, Default)]
    struct Heard {
        alerts: Vec<AlertKind>,
        radio: Vec<&'static str>,
    }

    fn hear(
        mut heard: ResMut<Heard>,
        mut alerts: MessageReader<StoryAlert>,
        mut radio: MessageReader<StoryBroadcast>,
    ) {
        heard.alerts.extend(alerts.read().map(|a| a.kind));
        heard.radio.extend(radio.read().map(|b| b.id));
    }

    fn story_app(state: GameFlow, campaign: Campaign) -> App {
        let mut app = App::new();
        app.init_resource::<Time>()
            .insert_resource(State::new(state))
            .init_resource::<NextState<GameFlow>>()
            .insert_resource(campaign)
            .init_resource::<GameState>()
            .init_resource::<Heard>()
            .add_message::<StoryAlert>()
            .add_message::<StoryBroadcast>()
            .add_systems(Update, (prologue, advance_story, hear).chain());
        app
    }

    fn step(app: &mut App, secs: f32) {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(secs));
        app.update();
    }

    fn timeline_heard() -> Vec<String> {
        TIMELINE.iter().map(|line| line.id.to_owned()).collect()
    }

    #[test]
    fn act_one_plays_between_the_morning_pushes_and_holds_the_raid() {
        let mut app = story_app(
            GameFlow::Prologue,
            Campaign {
                game_min: PROLOGUE_START_MIN,
                ..default()
            },
        );
        let fired = |app: &App, id: &str| app.world().resource::<Campaign>().has(id);
        for _ in 0..5 {
            step(&mut app, 1.0);
        }
        // act 1's card is queued once the commute is under way
        assert_eq!(app.world().resource::<Campaign>().act_q, vec![1]);
        assert!(fired(&app, "act_1"));
        for _ in 5..15 {
            step(&mut app, 1.0);
        }
        assert!(!fired(&app, "act1_drill_news"));
        step(&mut app, 1.0);
        assert!(fired(&app, "act1_drill_news"));
        assert!(
            app.world()
                .resource::<Heard>()
                .radio
                .contains(&"am765_drill_01")
        );
        for _ in 16..30 {
            step(&mut app, 1.0);
        }
        assert!(
            app.world()
                .resource::<Campaign>()
                .notice
                .starts_with("巷口鄰居群組\n")
        );
        for _ in 30..46 {
            step(&mut app, 1.0);
        }
        assert!(fired(&app, "act1_siren_test"));
        assert_eq!(
            app.world().resource::<Heard>().alerts,
            vec![AlertKind::Test]
        );
        // the 38 s push no longer cuts the raid short: it waits for the last report (46 s) plus six seconds
        for _ in 46..51 {
            step(&mut app, 1.0);
        }
        assert!(!app.world().resource::<Campaign>().raid);
        step(&mut app, 1.0);
        let campaign = app.world().resource::<Campaign>();
        assert!(campaign.raid);
        assert_eq!(campaign.act1_i, STORY_PROLOGUE.len());
        assert_eq!(campaign.news_i, PRO_NEWS.len());
        assert_eq!(campaign.act_q, vec![1], "act 1's card is queued only once");
        assert_eq!(
            app.world().resource::<Heard>().alerts,
            vec![AlertKind::Test, AlertKind::Alert]
        );

        // one long frame still delivers everything, in time order: the 46 s siren is the last thing shown
        let mut app = story_app(
            GameFlow::Prologue,
            Campaign {
                game_min: PROLOGUE_START_MIN,
                ..default()
            },
        );
        step(&mut app, 47.0);
        let campaign = app.world().resource::<Campaign>();
        assert_eq!(campaign.act1_i, STORY_PROLOGUE.len());
        assert_eq!(campaign.news_i, PRO_NEWS.len());
        assert!(campaign.notice.contains("防空警報測試"));
        assert!(!campaign.raid);
    }

    #[test]
    fn act_four_comes_by_the_clock_and_by_the_areas_taken_back() {
        let stay = 8 * 1440 + 360;
        let mut app = story_app(
            GameFlow::Playing,
            Campaign {
                game_min: stay as f32 - 1.0,
                speed: 20,
                sleeping: true,
                fired: timeline_heard(),
                ..default()
            },
        );
        step(&mut app, 1.0);
        let campaign = app.world().resource::<Campaign>();
        assert!(campaign.has("act4_stay"));
        // `time.slow`: the survivor wakes and the clock drops to normal speed
        assert_eq!(campaign.speed, 1);
        assert!(!campaign.sleeping);
        assert_eq!(campaign.act_q, vec![4]);
        assert!(campaign.has("act_4"));
        assert!(campaign.notice.starts_with("廣播 地下電台「自由之聲」\n"));
        let (id, minute) = &campaign.story_at[0];
        assert_eq!(id, "act4_stay");
        assert!(*minute >= stay && *minute < stay + 20);
        assert!(app.world().resource::<Heard>().radio.contains(&"act4_stay"));
        assert!(!campaign.has("act4_five"));

        app.world_mut().resource_mut::<Campaign>().reclaimed = WANHUA_DISTRICTS[..5]
            .iter()
            .map(|name| (*name).to_owned())
            .collect();
        step(&mut app, 1.0);
        let campaign = app.world().resource::<Campaign>();
        assert!(campaign.has("act4_five"));
        assert!(!campaign.has("act4_ten"));
        assert_eq!(
            campaign.act_q,
            vec![4],
            "the progress reports do not open a card"
        );
        assert_eq!(campaign.story_at.len(), 2);

        // a jump in time: day 16's report is 200 minutes late, recorded with the older one but not shown
        let mut app = story_app(
            GameFlow::Playing,
            Campaign {
                game_min: (15 * 1440 + 480 + 200) as f32,
                fired: timeline_heard(),
                ..default()
            },
        );
        step(&mut app, 0.01);
        let campaign = app.world().resource::<Campaign>();
        for id in ["act4_stay", "act4_day12", "act4_day16"] {
            assert!(campaign.has(id), "{id}");
        }
        assert!(!campaign.has("act4_day20"));
        assert!(campaign.notice.is_empty());
        assert!(campaign.act_q.is_empty());
        assert!(app.world().resource::<Heard>().radio.is_empty());
    }

    #[test]
    fn a_loaded_run_records_the_reports_already_due_without_playing_them() {
        let mut app = story_app(
            GameFlow::Playing,
            Campaign {
                game_min: (11 * 1440 + 500) as f32,
                fired: timeline_heard(),
                quiet: true,
                ..default()
            },
        );
        step(&mut app, 0.01);
        let campaign = app.world().resource::<Campaign>();
        assert!(campaign.has("act4_stay") && campaign.has("act4_day12"));
        assert!(campaign.notice.is_empty());
        assert!(campaign.act_q.is_empty());
        assert!(
            !campaign.quiet,
            "only the first check after loading is quiet"
        );
        app.world_mut().resource_mut::<Campaign>().reclaimed = WANHUA_DISTRICTS[..5]
            .iter()
            .map(|name| (*name).to_owned())
            .collect();
        step(&mut app, 0.01);
        let campaign = app.world().resource::<Campaign>();
        assert!(campaign.has("act4_five"));
        assert!(!campaign.notice.is_empty());
    }

    #[test]
    fn an_act_card_waits_its_turn_and_holds_still_while_paused() {
        let mut app = App::new();
        app.init_resource::<Time<Real>>()
            .insert_resource(State::new(GameFlow::Prologue))
            .insert_resource(Campaign {
                act_q: vec![2],
                ..default()
            })
            .init_resource::<ActCardUp>()
            .insert_resource(crate::ui::PauseOpen(false))
            .add_systems(Update, tick_act_card);
        let tick = |app: &mut App, secs: f32| {
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .advance_by(std::time::Duration::from_secs_f32(secs));
            app.update();
        };
        // only act 1's card is shown during the prologue
        tick(&mut app, 0.1);
        assert_eq!(app.world().resource::<ActCardUp>().act, None);
        app.insert_resource(State::new(GameFlow::Playing));
        tick(&mut app, 0.1);
        assert_eq!(app.world().resource::<ActCardUp>().act, Some(2));
        assert!(app.world().resource::<Campaign>().act_q.is_empty());
        // a slow frame counts at most a quarter second, and a paused game holds the card still
        tick(&mut app, 5.0);
        assert_eq!(app.world().resource::<ActCardUp>().t, 0.25);
        app.world_mut().resource_mut::<crate::ui::PauseOpen>().0 = true;
        tick(&mut app, 0.2);
        assert_eq!(app.world().resource::<ActCardUp>().t, 0.25);
        app.world_mut().resource_mut::<crate::ui::PauseOpen>().0 = false;
        for _ in 0..40 {
            tick(&mut app, 0.2);
        }
        assert_eq!(app.world().resource::<ActCardUp>().act, None);
        // a card does not cover an area's reclaim title, and goes when the run ends
        app.insert_resource(crate::sectors::ReclaimTitle {
            age: Some(1.0),
            ..default()
        });
        app.world_mut().resource_mut::<Campaign>().act_q = vec![3];
        tick(&mut app, 0.1);
        assert_eq!(app.world().resource::<ActCardUp>().act, None);
        app.insert_resource(crate::sectors::ReclaimTitle::default());
        tick(&mut app, 0.1);
        assert_eq!(app.world().resource::<ActCardUp>().act, Some(3));
        app.insert_resource(State::new(GameFlow::GameOver(Ending::Death)));
        tick(&mut app, 0.1);
        assert_eq!(app.world().resource::<ActCardUp>().act, None);

        let at = |t: f32| ActCardUp { act: Some(1), t }.alpha();
        assert_eq!(at(0.7), 0.5);
        assert_eq!(at(3.0), 1.0);
        assert!((at(6.4) - 0.5).abs() < 1e-6);
        assert_eq!(at(7.2), 0.0);
        assert_eq!(ActCardUp::default().alpha(), 0.0);
    }
}
