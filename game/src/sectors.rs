//! v21 萬華 areas and v24.14 奪回 (Web `src/core/main.ts`: `SECTORS`, `sectorOf`,
//! `checkSectors`, `reclaimParty`, `reclaimDawn`; `src/systems/reclaim.ts`: `reclaimTitle`).
//!
//! Every street patrol belongs to the area whose anchor is nearest its starting
//! point. A core area is taken back when every soldier assigned to it is dead —
//! night patrols included, exactly as `checkSectors` counts them. The moment an
//! area falls the neighbours come out: a title, firecrackers and the temple bell,
//! food pressed into the player's hands, karma and shelter morale. Each later
//! 06:00 the reclaimed areas send rice (one per two) and water (one per three).
//!
//! The nine outer districts each have five permanent roster entries. Their street
//! entities stream near the player; an unloaded post still counts as occupied.
//!
//! v24.33 中正 and 大同, v24.34 大安 and 中山, v24.35 松山 and 信義, v24.36 士林
//! and 內湖, v24.37 文山, 南港 and 北投: 118 more areas, held and taken back the
//! same way, but not part of the campaign. Its count, the
//! counteroffensive and the ending are about 萬華's fifteen ([`NSEC`]).

use bevy::prelude::*;

use crate::audio::SfxEvent;
use crate::game_flow::{Campaign, GameFlow};
use crate::i18n::{Language, tr};
use crate::inventory::{Inventory, item};
use crate::player::Player;
use crate::save::LoadCompleted;
use crate::story::DistrictReclaimed;
use crate::survival::Shelter;
use crate::ui::{PauseOpen, UiModal};
use crate::worldplay::{ScavengeState, WorldNotice, WorldSet};

/// One named area: Traditional Chinese, English, and its anchor (x, z).
#[derive(Clone, Copy, Debug)]
pub struct Sector {
    pub zh: &'static str,
    pub en: &'static str,
    pub at: Vec2,
}

impl Sector {
    pub fn name(&self, lang: Language) -> &'static str {
        tr(lang, self.zh, self.en)
    }
}

const fn s(zh: &'static str, en: &'static str, x: f32, z: f32) -> Sector {
    Sector {
        zh,
        en,
        at: Vec2::new(x, z),
    }
}

/// The campaign: 萬華's fifteen areas, the ones that have to be taken back to win.
pub const NSEC: usize = 15;

/// v24.37 the areas of 文山, 南港 and 北投 begin here (`NSEC36`).
pub const NSEC36: usize = 95;

/// Every area in the Web order: the campaign's fifteen (`SECTORS[0..NSEC]`),
/// then v24.33's 中正 and 大同, v24.34's 大安 and 中山, v24.35's 松山 and 信義,
/// v24.36's 士林 and 內湖 and v24.37's 文山, 南港 and 北投 (from [`NSEC36`]).
pub const SECTORS: [Sector; 133] = [
    s("西門町", "Ximending", 330.0, -230.0),
    s("中華路", "Zhonghua Road", 420.0, 260.0),
    s("康定路", "Kangding Road", -40.0, 60.0),
    s("龍山寺", "Longshan Temple", -260.0, 360.0),
    s("貴陽街", "Guiyang Street", -430.0, -220.0),
    s("華西街", "Huaxi Street", -480.0, 330.0),
    s("西園路", "Xiyuan Road", -600.0, 1100.0),
    s("華江", "Huajiang", -1300.0, 820.0),
    s("東園", "Dongyuan", -1000.0, 1550.0),
    s("萬大路", "Wanda Road", -200.0, 1430.0),
    s("南機場", "Nanjichang", 150.0, 1320.0),
    s("青年公園", "Youth Park", 300.0, 1990.0),
    s("加蚋仔", "Kalah", -1000.0, 2120.0),
    s("馬場町", "Machangding", 420.0, 2350.0),
    s("雙園", "Shuangyuan", -1300.0, 2560.0),
    // v24.33 中正區
    s("台北車站", "Taipei Station", 1450.0, -560.0),
    s("博愛特區", "Bo-ai Quarter", 950.0, 120.0),
    s("華山", "Huashan", 2660.0, -340.0),
    s("東門", "East Gate", 1500.0, 230.0),
    s("南門", "South Gate", 1470.0, 900.0),
    s("植物園", "Botanical Garden", 800.0, 950.0),
    s("古亭", "Guting", 1850.0, 1500.0),
    s("廈門街", "Xiamen Street", 1750.0, 2050.0),
    s("水源", "Shuiyuan", 3000.0, 2850.0),
    // v24.33 大同區
    s("北門", "North Gate", 700.0, -1050.0),
    s("後車站", "Rear Station", 1250.0, -950.0),
    s("大稻埕", "Dadaocheng", 700.0, -1820.0),
    s("雙連", "Shuanglian", 1780.0, -1840.0),
    s("民權西路", "Minquan West Road", 1650.0, -2420.0),
    s("大橋頭", "Daqiaotou", 980.0, -2450.0),
    s("大龍峒", "Dalongdong", 1340.0, -3500.0),
    // v24.34 大安區
    s("永康街", "Yongkang Street", 2700.0, 900.0),
    s("大安森林公園", "Forest Park", 3250.0, 1050.0),
    s("師大路", "Shida Road", 2500.0, 1750.0),
    s("溫州街", "Wenzhou Street", 3000.0, 2350.0),
    s("光華", "Guanghua", 3050.0, -150.0),
    s("東區", "East District", 4400.0, -50.0),
    s("敦南", "Dunnan", 4700.0, 700.0),
    s("復興南路", "Fuxing South Road", 4080.0, 1650.0),
    s("通化街", "Tonghua Street", 5100.0, 1000.0),
    s("六張犁", "Liuzhangli", 5050.0, 1900.0),
    // v24.34 中山區
    s("條通", "Tiaotong", 2100.0, -950.0),
    s("晴光", "Qingguang", 1950.0, -2500.0),
    s("松江路", "Songjiang Road", 3030.0, -1200.0),
    s("行天宮", "Xingtian Temple", 3040.0, -2050.0),
    s("遼寧街", "Liaoning Street", 4000.0, -950.0),
    s("民生東路", "Minsheng East Road", 4150.0, -2200.0),
    s("濱江", "Binjiang", 3400.0, -3000.0),
    s("大直", "Dazhi", 4480.0, -4300.0),
    s("劍南", "Jiannan", 5300.0, -4850.0),
    // v24.35 松山區
    s("敦化北路", "Dunhua North Road", 4650.0, -1700.0),
    s("小巨蛋", "Arena", 4900.0, -1150.0),
    s("八德路", "Bade Road", 5600.0, -700.0),
    s("三民路", "Sanmin Road", 6180.0, -1150.0),
    s("民生社區", "Minsheng Community", 5450.0, -2050.0),
    s("松山機場", "Songshan Airport", 5000.0, -2800.0),
    s("撫遠街", "Fuyuan Street", 6550.0, -1900.0),
    s("饒河街", "Raohe Street", 7450.0, -1050.0),
    // v24.35 信義區
    s("國父紀念館", "Sun Yat-sen Hall", 5750.0, 100.0),
    s("信義計畫區", "Xinyi Centre", 6300.0, 400.0),
    s("世貿", "World Trade Centre", 6000.0, 850.0),
    s("吳興街", "Wuxing Street", 6050.0, 1550.0),
    s("象山", "Elephant Mountain", 6900.0, 1300.0),
    s("虎山", "Tiger Mountain", 8000.0, 900.0),
    s("永春", "Yongchun", 7350.0, 100.0),
    s("虎林街", "Hulin Street", 7000.0, -350.0),
    s("五分埔", "Wufenpu", 7500.0, -650.0),
    s("福德街", "Fude Street", 8300.0, 250.0),
    s("崇德街", "Chongde Street", 6500.0, 2500.0),
    // v24.36 士林區
    s("士林夜市", "Shilin Night Market", 2100.0, -5200.0),
    s("後港", "Hougang", 1300.0, -4900.0),
    s("社子", "Shezi", 400.0, -5300.0),
    s("社子島", "Shezi Island", -2300.0, -7200.0),
    s("士林官邸", "Shilin Residence", 2850.0, -5650.0),
    s("芝山", "Zhishan", 2100.0, -6900.0),
    s("蘭雅", "Lanya", 2400.0, -7400.0),
    s("天母", "Tianmu", 2700.0, -8500.0),
    s("外雙溪", "Waishuangxi", 4500.0, -6600.0),
    s("內雙溪", "Neishuangxi", 8270.0, -9300.0),
    s("山仔后", "Shanzihou", 3700.0, -10500.0),
    s("平等里", "Pingdeng", 7400.0, -10200.0),
    s("菁山", "Jingshan", 6350.0, -11600.0),
    s("擎天崗", "Qingtiangang", 7260.0, -13900.0),
    // v24.36 內湖區
    s("西湖", "Xihu", 6500.0, -4600.0),
    s("港墘", "Gangqian", 7280.0, -4320.0),
    s("內湖科學園區", "Technology Park", 7500.0, -3500.0),
    s("舊宗路", "Jiuzong Road", 7560.0, -2320.0),
    s("潭美", "Tanmei", 8780.0, -1880.0),
    s("文德", "Wende", 8260.0, -4150.0),
    s("內湖路", "Neihu Road", 9200.0, -4700.0),
    s("大湖", "Dahu", 10020.0, -4730.0),
    s("葫洲", "Huzhou", 10530.0, -3500.0),
    s("東湖", "Donghu", 10950.0, -2920.0),
    s("內溝", "Neigou", 11100.0, -4860.0),
    s("碧山", "Bishan", 8570.0, -6300.0),
    // v24.37 文山區
    s("景美", "Jingmei", 3800.0, 5300.0),
    s("萬隆", "Wanlong", 3650.0, 4300.0),
    s("興隆路", "Xinglong Road", 4700.0, 4550.0),
    s("辛亥", "Xinhai", 5450.0, 3950.0),
    s("萬芳", "Wanfang", 5900.0, 4650.0),
    s("木柵", "Muzha", 7000.0, 4900.0),
    s("動物園", "Zoo", 7800.0, 4800.0),
    s("政大", "Chengchi University", 7400.0, 5950.0),
    s("木新路", "Muxin Road", 5850.0, 6600.0),
    s("指南", "Zhinan", 8450.0, 6750.0),
    s("老泉", "Laoquan", 6250.0, 7600.0),
    s("貓空", "Maokong", 8500.0, 8000.0),
    // v24.37 南港區
    s("後山埤", "Houshanpi", 8050.0, -420.0),
    s("昆陽", "Kunyang", 9100.0, -1050.0),
    s("南港車站", "Nangang Station", 10500.0, -1250.0),
    s("展覽館", "Exhibition Hall", 11500.0, -1500.0),
    s("軟體園區", "Software Park", 11400.0, -2100.0),
    s("中研院", "Academia Sinica", 11300.0, -200.0),
    s("舊莊", "Jiuzhuang", 12000.0, 350.0),
    s("茶山", "Tea Hills", 13400.0, 1550.0),
    s("大坑", "Dakeng", 14500.0, 1800.0),
    // v24.37 北投區
    s("洲美", "Zhoumei", 200.0, -6400.0),
    s("明德", "Mingde", 1600.0, -7600.0),
    s("石牌", "Shipai", 1250.0, -8150.0),
    s("榮總", "Veterans Hospital", 1750.0, -8750.0),
    s("唭哩岸", "Qilian", 300.0, -8850.0),
    s("奇岩", "Qiyan", -200.0, -9350.0),
    s("北投市場", "Beitou Market", -500.0, -10000.0),
    s("新北投", "Xinbeitou", 50.0, -10600.0),
    s("復興崗", "Fuxinggang", -1750.0, -10650.0),
    s("忠義", "Zhongyi", -3000.0, -9950.0),
    s("關渡", "Guandu", -3600.0, -9350.0),
    s("關渡平原", "Guandu Plain", -2000.0, -8300.0),
    s("行義路", "Xingyi Road", 2400.0, -10600.0),
    s("十八份", "Shibafen", 700.0, -11600.0),
    s("陽明公園", "Yangming Park", 4050.0, -12700.0),
    s("竹子湖", "Zhuzihu", 3750.0, -14900.0),
    s("大屯山", "Mount Datun", 2200.0, -14000.0),
];

/// Is this one of the campaign's areas taken back (by its name)?
pub fn campaign_area(name: &str) -> bool {
    SECTORS[..NSEC].iter().any(|s| s.zh == name)
}

/// Is this any area's name (campaign or not)?
pub fn known_area(name: &str) -> bool {
    SECTORS.iter().any(|s| s.zh == name)
}

/// How many of the campaign's areas are in a reclaimed list (`libN`).
pub fn campaign_reclaimed(reclaimed: &[String]) -> usize {
    reclaimed.iter().filter(|n| campaign_area(n)).count()
}

/// v21 hand-built core: the original 1.1 × 1.0 km box (西門町–龍山寺).
pub const CORE_MIN: Vec2 = Vec2::new(-555.0, -497.0);
pub const CORE_MAX: Vec2 = Vec2::new(555.0, 497.0);

pub fn in_core(p: Vec2) -> bool {
    p.x > CORE_MIN.x && p.x < CORE_MAX.x && p.y > CORE_MIN.y && p.y < CORE_MAX.y
}

/// `inExtra`: outside the core, in one of the districts added to 萬華.
pub fn in_extra(p: Vec2) -> bool {
    !in_core(p)
        && crate::map::districts::rings()
            .iter()
            .skip(1)
            .any(|d| d.contains(p))
}

/// v24.37 `areaSet`: 0 the campaign's (萬華, the core, and land outside every
/// district), 1 those of the districts of v24.33 – v24.36, 2 those of 文山, 南港
/// and 北投. The areas added with a district take that district's land only:
/// searched among all the others, the anchors of v24.37 would take streets of
/// 士林, 大安, 信義 and 內湖 from the areas they belong to.
pub fn area_set(p: Vec2) -> usize {
    if in_core(p) {
        return 0;
    }
    let rings = crate::map::districts::rings();
    // (the rings are in the Web's order: 文山 is the first of v24.37)
    let first37 = rings.iter().position(|d| d.zh == "文山區");
    match rings.iter().skip(1).position(|d| d.contains(p)) {
        None => 0,
        Some(i) if first37.is_some_and(|f| i + 1 >= f) => 2,
        Some(_) => 1,
    }
}

/// `sectorOf`: the nearest area of the point's set ([`area_set`]): a point
/// of 中正 can be 永康街's, one of 萬華 (or outside every district) belongs to
/// the campaign's.
pub fn sector_of(p: Vec2) -> usize {
    let range = match area_set(p) {
        0 => 0..NSEC,
        1 => NSEC..NSEC36,
        _ => NSEC36..SECTORS.len(),
    };
    range
        .min_by(|&a, &b| {
            SECTORS[a]
                .at
                .distance_squared(p)
                .total_cmp(&SECTORS[b].at.distance_squared(p))
        })
        .unwrap_or(0)
}

/// `outerSector`: areas whose anchor lies outside the hand-built core.
pub fn outer_sector(i: usize) -> bool {
    !in_core(SECTORS[i].at)
}

/// Street patrols by stable id and starting point, published by the world planner.
#[derive(Resource, Default, Clone, Debug)]
pub struct PatrolRoster(pub Vec<(u32, Vec2)>);

/// Per-area soldier counts for the HUD and checks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SectorCount {
    pub total: u32,
    pub alive: u32,
}

/// What the HUD shows about the area the player stands in.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct SectorStatus {
    pub here: usize,
    pub reclaimed_here: bool,
    /// Campaign areas taken back.
    pub reclaimed: usize,
    /// Areas of the other districts taken back (the HUD's 外區).
    pub beyond: usize,
    pub counts: [SectorCount; SECTORS.len()],
}

// (derived `Default` stops at arrays of 32)
impl Default for SectorStatus {
    fn default() -> Self {
        Self {
            here: 0,
            reclaimed_here: false,
            reclaimed: 0,
            beyond: 0,
            counts: [SectorCount::default(); SECTORS.len()],
        }
    }
}

impl SectorStatus {
    /// Occupation soldiers still alive, in every area (`殘存佔領軍`).
    pub fn alive(&self) -> u32 {
        self.counts.iter().map(|c| c.alive).sum()
    }
}

pub fn count_sectors(roster: &PatrolRoster, dead: &[u32]) -> [SectorCount; SECTORS.len()] {
    let mut counts = [SectorCount::default(); SECTORS.len()];
    for (id, at) in &roster.0 {
        let i = sector_of(*at);
        // `checkSectors`: an outer area is held by its own garrison only. The
        // hand-built map reaches past the core box into 中正, and its patrols
        // that start there count for no area (as on the Web).
        if outer_sector(i) && *id < crate::map::districts::FIRST_ID {
            continue;
        }
        let c = &mut counts[i];
        c.total += 1;
        if !dead.contains(id) {
            c.alive += 1;
        }
    }
    counts
}

/// Areas whose soldiers are all down and are not yet in the reclaimed list.
pub fn newly_liberated(counts: &[SectorCount; SECTORS.len()], reclaimed: &[String]) -> Vec<usize> {
    (0..SECTORS.len())
        .filter(|&i| {
            counts[i].total > 0
                && counts[i].alive == 0
                && !reclaimed.iter().any(|n| n == SECTORS[i].zh)
        })
        .collect()
}

const RECLAIM_LINES: [(&str, &str); 4] = [
    (
        "鐵捲門一扇一扇拉起來。有人把藏了好幾天的國旗掛上陽台。",
        "One by one the shutters roll up. Someone hangs out a flag hidden for days.",
    ),
    (
        "巷口的阿伯點起一串鞭炮，這一次沒有人叫他小聲一點。",
        "An old man at the corner lights a string of firecrackers. Nobody tells him to keep it down.",
    ),
    (
        "街坊端著熱湯走出來，塞給你就走，不肯收錢。",
        "Neighbours come out with hot soup, press it on you and will not take money.",
    ),
    (
        "廟裡的鐘響了。這條街，是我們自己的了。",
        "The temple bell rings. This street is ours again.",
    ),
];

const RECLAIM_GIFTS: [&[(&str, u32)]; 4] = [
    &[("bento", 2), ("water", 2), ("bandage", 1)],
    &[("hotnoodle", 2), ("boiled", 2), ("can", 1)],
    &[("mantou", 3), ("driedtofu", 2), ("water", 1)],
    &[("roufong", 1), ("can", 2), ("bandage", 2)],
];

/// The gift an area's neighbours press on the player (`RECLAIM_GIFTS[i % 4]`).
pub fn reclaim_gift(i: usize) -> &'static [(&'static str, u32)] {
    RECLAIM_GIFTS[i % RECLAIM_GIFTS.len()]
}

/// `reclaimDawn` amounts for a number of reclaimed areas: (rice, water).
pub fn dawn_supplies(reclaimed: usize) -> (u32, u32) {
    ((reclaimed / 2) as u32, (reclaimed / 3) as u32)
}

/// `reclaimDawn`: adds the neighbours' food to the shelter stash before the
/// day's meals and returns the journal line, if anything arrived.
pub fn reclaim_dawn(shelter: &mut Shelter, reclaimed: usize, lang: Language) -> Option<String> {
    let (rice, water) = dawn_supplies(reclaimed);
    if rice == 0 && water == 0 {
        return None;
    }
    shelter.stash.add("rice", rice);
    shelter.stash.add("water", water);
    Some(match lang {
        Language::ZhTw => format!("奪回街區的街坊送來吃的到避難所：米×{rice}、水×{water}"),
        Language::En => format!(
            "Neighbours from the reclaimed districts left food at the shelter: rice ×{rice}, water ×{water}"
        ),
    })
}

/// An area was just taken back with the player at `at` (the neighbours gather
/// there; also replayed silently after Continue to put the crowd back).
#[derive(Message, Clone, Copy, Debug)]
pub struct ReclaimParty {
    pub sector: usize,
    pub at: Vec2,
}

/// The title card of the moment an area is taken back (`reclaimTitle`).
#[derive(Resource, Default, Clone, Debug)]
pub struct ReclaimTitle {
    pub title: String,
    pub line: String,
    /// Seconds since it appeared; `None` when no card is up.
    pub age: Option<f32>,
}

const TITLE_SECS: f32 = 8.4;

impl ReclaimTitle {
    /// The Web fades in over 1.6 s, holds until 6.5 s, fades out by 8.1 s.
    pub fn alpha(&self) -> f32 {
        let Some(t) = self.age else { return 0.0 };
        if t < 1.6 {
            t / 1.6
        } else if t < 6.5 {
            1.0
        } else {
            (1.0 - (t - 6.5) / 1.6).clamp(0.0, 1.0)
        }
    }
}

/// First check after a new run or Continue is silent: areas already taken in
/// the save are not celebrated again (`checkSectors(true)` at boot).
#[derive(Resource, Default)]
struct SectorSync {
    synced: bool,
}

#[derive(Component)]
struct TitleRoot;
#[derive(Component)]
struct TitleHeading;
#[derive(Component)]
struct TitleLine;

pub struct SectorPlugin;

impl Plugin for SectorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PatrolRoster>()
            .init_resource::<SectorStatus>()
            .init_resource::<ReclaimTitle>()
            .init_resource::<SectorSync>()
            .add_message::<ReclaimParty>()
            .add_systems(Startup, spawn_title)
            .add_systems(OnEnter(GameFlow::Prologue), reset_run)
            .add_systems(PreUpdate, resync_on_load.run_if(crate::boot::done))
            .add_systems(
                Update,
                check_sectors
                    .in_set(WorldSet)
                    .run_if(in_state(GameFlow::Playing)),
            )
            .add_systems(PostUpdate, show_title.run_if(crate::boot::done));
    }
}

fn reset_run(mut sync: ResMut<SectorSync>, mut title: ResMut<ReclaimTitle>) {
    sync.synced = false;
    *title = ReclaimTitle::default();
}

fn resync_on_load(
    mut loaded: MessageReader<LoadCompleted>,
    mut sync: ResMut<SectorSync>,
    mut title: ResMut<ReclaimTitle>,
) {
    if loaded.read().count() > 0 {
        sync.synced = false;
        *title = ReclaimTitle::default();
    }
}

#[allow(clippy::too_many_arguments)]
fn check_sectors(
    time: Res<Time>,
    roster: Res<PatrolRoster>,
    progress: Res<ScavengeState>,
    lang: Res<Language>,
    pause: Res<PauseOpen>,
    mut sync: ResMut<SectorSync>,
    mut campaign: ResMut<Campaign>,
    mut status: ResMut<SectorStatus>,
    mut title: ResMut<ReclaimTitle>,
    mut inventory: ResMut<Inventory>,
    mut shelter: ResMut<Shelter>,
    mut notice: ResMut<WorldNotice>,
    mut reclaimed: MessageWriter<DistrictReclaimed>,
    mut out: (MessageWriter<SfxEvent>, MessageWriter<ReclaimParty>),
    player: Query<&Transform, With<Player>>,
) {
    let sfx = &mut out.0;
    if let Some(age) = title.age.as_mut()
        && !pause.0
    {
        *age += time.delta_secs();
        if *age > TITLE_SECS {
            title.age = None;
        }
    }
    let counts = count_sectors(&roster, &progress.dead);
    let fresh = newly_liberated(&counts, &campaign.reclaimed);
    let silent = !sync.synced;
    sync.synced = true;
    for &i in &fresh {
        let sector = SECTORS[i];
        campaign.reclaimed.push(sector.zh.to_owned());
        reclaimed.write(DistrictReclaimed {
            name: sector.zh.to_owned(),
        });
        if silent {
            continue;
        }
        crate::device::request_haptic(35);
        let (zh, en) = RECLAIM_LINES[i % RECLAIM_LINES.len()];
        *title = ReclaimTitle {
            title: match *lang {
                Language::ZhTw => format!("★ {} 奪回來了", sector.zh),
                Language::En => format!("★ {} is ours again", sector.en),
            },
            line: tr(*lang, zh, en).to_owned(),
            age: Some(0.0),
        };
        sfx.write(SfxEvent::Firecrackers);
        sfx.write(SfxEvent::Temple { dist: 30.0 });
        // the neighbours come out around the player, wherever they are
        let here = player.single().map_or(Vec2::ZERO, |p| p.translation.xz());
        campaign
            .reclaim_at
            .push((sector.zh.to_owned(), here.to_array()));
        out.1.write(ReclaimParty {
            sector: i,
            at: here,
        });
        let gift = reclaim_gift(i);
        let mut names = Vec::new();
        for (key, n) in gift {
            inventory.add(key, *n);
            let name = item(key).map_or(*key, |d| d.name(*lang));
            names.push(match *lang {
                Language::ZhTw => format!("{name}×{n}"),
                Language::En => format!("{name} ×{n}"),
            });
        }
        notice.text = match *lang {
            Language::ZhTw => format!("街坊把東西塞到你手上：{}", names.join("、")),
            Language::En => format!(
                "The neighbours press things into your hands: {}",
                names.join(", ")
            ),
        };
        shelter.karma += 1;
        for g in &mut shelter.group {
            g.mood = (g.mood + 8.0).min(100.0);
        }
    }
    let here = player.single().map_or(0, |p| sector_of(p.translation.xz()));
    let next = SectorStatus {
        here,
        reclaimed_here: campaign.reclaimed.iter().any(|n| n == SECTORS[here].zh),
        reclaimed: campaign_reclaimed(&campaign.reclaimed),
        beyond: campaign.reclaimed.len() - campaign_reclaimed(&campaign.reclaimed),
        counts,
    };
    status.set_if_neq(next);
}

fn spawn_title(mut commands: Commands) {
    commands
        .spawn((
            TitleRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Percent(22.0),
                padding: UiRect::horizontal(Val::Px(16.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(10.0),
                ..default()
            },
            Visibility::Hidden,
            GlobalZIndex(30),
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            root.spawn((
                TitleHeading,
                Text::new(""),
                TextFont::from_font_size(FontSize::Px(44.0)),
                TextColor(Color::srgb(1.0, 0.914, 0.659)),
                TextLayout::new(Justify::Center, LineBreak::WordOrCharacter),
                TextShadow::default(),
                Pickable::IGNORE,
            ));
            root.spawn((
                TitleLine,
                Text::new(""),
                TextFont::from_font_size(FontSize::Px(19.0)),
                TextColor(Color::WHITE),
                TextLayout::new(Justify::Center, LineBreak::WordOrCharacter),
                TextShadow::default(),
                Pickable::IGNORE,
            ));
        });
}

#[allow(clippy::type_complexity)]
fn show_title(
    title: Res<ReclaimTitle>,
    flow: Res<State<GameFlow>>,
    modal: Res<UiModal>,
    windows: Query<&Window>,
    mut root: Query<&mut Visibility, With<TitleRoot>>,
    mut heading: Query<
        (&mut Text, &mut TextColor, &mut TextFont),
        (With<TitleHeading>, Without<TitleLine>),
    >,
    mut line: Query<
        (&mut Text, &mut TextColor, &mut TextFont),
        (With<TitleLine>, Without<TitleHeading>),
    >,
) {
    let alpha = title.alpha();
    let shown = alpha > 0.0 && flow.get() == &GameFlow::Playing && !modal.open;
    for mut v in &mut root {
        v.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    if !shown {
        return;
    }
    // clamp(30px, 6vw, 58px) and clamp(15px, 2.4vw, 21px)
    let vw = windows.iter().next().map_or(1280.0, |w| w.width()) / 100.0;
    let big = (6.0 * vw).clamp(30.0, 58.0);
    let small = (2.4 * vw).clamp(15.0, 21.0);
    for (mut text, mut color, mut font) in &mut heading {
        if text.0 != title.title {
            text.0.clone_from(&title.title);
        }
        color.0 = Color::srgba(1.0, 0.914, 0.659, alpha);
        font.font_size = FontSize::Px(big);
    }
    for (mut text, mut color, mut font) in &mut line {
        if text.0 != title.line {
            text.0.clone_from(&title.line);
        }
        color.0 = Color::srgba(1.0, 1.0, 1.0, alpha);
        font.font_size = FontSize::Px(small);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story::WANHUA_DISTRICTS;

    #[test]
    fn sector_names_are_the_campaign_list_in_order() {
        let names: Vec<_> = SECTORS[..NSEC].iter().map(|s| s.zh).collect();
        assert_eq!(names, WANHUA_DISTRICTS);
    }

    #[test]
    fn six_anchors_lie_in_the_core_and_nine_outside() {
        let core: Vec<_> = (0..15).filter(|&i| !outer_sector(i)).collect();
        assert_eq!(core, vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn nearest_anchor_decides_the_area() {
        // 峨眉街 (Ximending) and 華西街 from the bundled OSM data.
        assert_eq!(SECTORS[sector_of(Vec2::new(228.0, -322.0))].zh, "西門町");
        assert_eq!(SECTORS[sector_of(Vec2::new(-460.0, 266.0))].zh, "華西街");
        assert_eq!(SECTORS[sector_of(Vec2::new(-85.0, 41.0))].zh, "康定路");
    }

    #[test]
    fn the_added_districts_areas_are_kept_apart_from_the_campaign() {
        let rings = crate::map::districts::rings();
        let names: Vec<_> = rings.iter().map(|d| d.zh).collect();
        assert_eq!(
            names,
            [
                "萬華區",
                "中正區",
                "大同區",
                "大安區",
                "中山區",
                "松山區",
                "信義區",
                "士林區",
                "內湖區",
                "文山區",
                "南港區",
                "北投區"
            ]
        );
        // 中正 9, 大同 7, 大安 10, 中山 9, 松山 8, 信義 11, 士林 14, 內湖 12,
        // 文山 12, 南港 9, 北投 17, in the Web's order
        let homes = [
            (1, 9),
            (2, 7),
            (3, 10),
            (4, 9),
            (5, 8),
            (6, 11),
            (7, 14),
            (8, 12),
            (9, 12),
            (10, 9),
            (11, 17),
        ];
        let home_of = homes
            .iter()
            .flat_map(|&(ring, n)| std::iter::repeat_n(ring, n))
            .collect::<Vec<_>>();
        assert_eq!(home_of.len(), SECTORS.len() - NSEC);
        for (i, sector) in SECTORS.iter().enumerate().skip(NSEC) {
            let home = home_of[i - NSEC];
            assert!(rings[home].contains(sector.at), "{}", sector.zh);
            assert!(in_extra(sector.at) && outer_sector(i), "{}", sector.zh);
            assert_eq!(sector_of(sector.at), i, "{}", sector.zh);
            assert_eq!(area_set(sector.at), 1 + usize::from(i >= NSEC36));
        }
        // 中正's and 大安's streets by the line with 文山 stay their areas' (v24.37);
        // where two rings overlap a little along a line, the point is the
        // earlier district's, as on the Web (`extraRing`: the first ring that
        // has it)
        let mut checked = [0; 2];
        for x in (2900..6300).step_by(20) {
            for z in (2800..3800).step_by(20) {
                let p = Vec2::new(x as f32, z as f32);
                let first = rings.iter().skip(1).position(|d| d.contains(p));
                match first.map(|i| i + 1) {
                    Some(1 | 3) => {
                        assert!((NSEC..NSEC36).contains(&sector_of(p)), "{p}");
                        checked[0] += 1;
                    }
                    Some(9) => {
                        assert!(sector_of(p) >= NSEC36, "{p}");
                        checked[1] += 1;
                    }
                    _ => {}
                }
            }
        }
        assert!(checked[0] > 1000 && checked[1] > 1000, "{checked:?}");
        // 萬華 keeps its own areas right up to the line (西門町 by 北門)
        for (i, sector) in SECTORS.iter().enumerate().take(NSEC) {
            assert!(!in_extra(sector.at) && sector_of(sector.at) == i);
        }
        assert!(sector_of(Vec2::new(300.0, -700.0)) < NSEC);
        let beyond: Vec<String> = SECTORS[NSEC..].iter().map(|s| s.zh.to_owned()).collect();
        assert!(beyond.iter().all(|n| known_area(n) && !campaign_area(n)));
        assert_eq!(campaign_reclaimed(&beyond), 0);
        let mut all = beyond.clone();
        all.push("西門町".into());
        assert_eq!(campaign_reclaimed(&all), 1);
    }

    #[test]
    fn an_area_falls_only_when_every_soldier_in_it_is_dead() {
        let roster = PatrolRoster(vec![
            (1, Vec2::new(330.0, -230.0)),
            (2, Vec2::new(320.0, -240.0)),
            (3, Vec2::new(-40.0, 60.0)),
        ]);
        let counts = count_sectors(&roster, &[1]);
        assert_eq!(counts[0], SectorCount { total: 2, alive: 1 });
        assert!(newly_liberated(&counts, &[]).is_empty());
        let counts = count_sectors(&roster, &[1, 2]);
        assert_eq!(newly_liberated(&counts, &[]), vec![0]);
        assert!(newly_liberated(&counts, &["西門町".into()]).is_empty());
        // An area with no soldiers is never "taken" (`total > 0`).
        assert!(!newly_liberated(&counts, &[]).contains(&4));
    }

    #[test]
    fn dawn_supplies_follow_the_web_ratios() {
        assert_eq!(dawn_supplies(0), (0, 0));
        assert_eq!(dawn_supplies(1), (0, 0));
        assert_eq!(dawn_supplies(2), (1, 0));
        assert_eq!(dawn_supplies(3), (1, 1));
        assert_eq!(dawn_supplies(6), (3, 2));
        let mut shelter = Shelter::default();
        let rice = shelter.stash.count("rice");
        assert!(reclaim_dawn(&mut shelter, 1, Language::ZhTw).is_none());
        let line = reclaim_dawn(&mut shelter, 6, Language::ZhTw).unwrap();
        assert_eq!(shelter.stash.count("rice"), rice + 3);
        assert!(line.contains("米×3") && line.contains("水×2"));
    }

    #[test]
    fn gifts_are_real_items() {
        for i in 0..4 {
            for (key, n) in reclaim_gift(i) {
                assert!(item(key).is_some(), "{key}");
                assert!(*n > 0);
            }
        }
    }

    #[test]
    fn title_fades_like_the_web_card() {
        let mut t = ReclaimTitle::default();
        assert_eq!(t.alpha(), 0.0);
        t.age = Some(0.8);
        assert!((t.alpha() - 0.5).abs() < 1e-5);
        t.age = Some(3.0);
        assert_eq!(t.alpha(), 1.0);
        t.age = Some(8.2);
        assert_eq!(t.alpha(), 0.0);
    }
}
