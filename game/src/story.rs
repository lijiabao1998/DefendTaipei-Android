//! Data from the web build's `src/story` (Web v24.47.0): act titles, the act-1
//! and act-4 events, the endings, 北廣 AM765 scripts, and the prologue phone
//! pushes.
//!
//! Chinese copy is the original text; act titles, ending names and hints carry
//! the original English too. [`crate::game_flow`] plays the catalog: act 1 during
//! the morning-commute prologue (`sec`), act 4 after the evacuation window by
//! time (`at`) or once enough of 萬華 is taken back (`sectors`), and the endings
//! with the endings themselves. [`RunStoryEvent`] is still the manual hook
//! (`window.__game.storyEvent` in the original).

use bevy::prelude::*;

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoryEmit {
    Broadcast(&'static str),
    AlertTest,
    Alert,
    AlertClear,
    /// `time.slow`: fast-forward drops to normal speed and a sleeping survivor wakes.
    TimeSlow,
}

#[allow(dead_code)]
pub struct StoryEvent {
    pub id: &'static str,
    pub act: u8,
    /// Sender shown above the text on the phone; `None` is narration.
    pub who: Option<&'static str>,
    /// The sender is a radio station: the radio bed plays and the report is a broadcast.
    pub radio: bool,
    pub text: &'static str,
    pub ending: bool,
    pub emits: &'static [StoryEmit],
    /// Act 1: seconds into the prologue.
    pub sec: Option<f32>,
    /// Act 4: in-game minutes from 00:00 on day 1.
    pub at: Option<u32>,
    /// Act 4: 萬華 areas taken back.
    pub sectors: Option<usize>,
}

impl StoryEvent {
    const fn new(id: &'static str, act: u8, text: &'static str) -> Self {
        Self {
            id,
            act,
            who: None,
            radio: false,
            text,
            ending: false,
            emits: &[],
            sec: None,
            at: None,
            sectors: None,
        }
    }
}

pub struct RadioScript {
    pub id: &'static str,
    pub text: &'static str,
}

pub const AM765_STATION: &str = "廣播 北廣 AM765（北都廣播電台）";

pub const AM765: &[RadioScript] = &[
    RadioScript {
        id: "am765_drill_01",
        text: "這裡是北廣 AM765。國防單位表示，解放軍今日在台灣周邊海空域進行演習，請市民保持冷靜，留意後續消息。",
    },
    RadioScript {
        id: "am765_all_clear",
        text: "這裡是北廣 AM765。台北市已解除警報，請市民依照指示返家，注意路上安全。",
    },
];

/// Prologue phone pushes: seconds into the commute, sender, text. From `prologue.ts`.
pub const PRO_NEWS: &[(f32, &str, &str)] = &[
    (3.0, "早安推播", "今日台北：多雲 26°C，午後局部陣雨。"),
    (
        12.0,
        "新聞快訊",
        "國防部：共軍於台海周邊實施「聯合演習」，政府呼籲民眾照常上班上課。",
    ),
    (
        24.0,
        "交通",
        "北都地下鐵正常營運；西門町周邊道路車多請改道。",
    ),
    (
        38.0,
        "新聞快訊",
        "多處網站遭受大規模網路攻擊，部分銀行 App 暫停服務。",
    ),
];

/// 第一幕 前兆, played between the prologue's own pushes, in `sec` order (v24.47 `STORY_PROLOGUE`).
pub const STORY_PROLOGUE: &[StoryEvent] = &[
    StoryEvent {
        sec: Some(16.0),
        emits: &[StoryEmit::Broadcast("am765_drill_01")],
        ..StoryEvent::new(
            "act1_drill_news",
            1,
            "收音機傳來消息：解放軍今天又在台灣周邊展開演習。",
        )
    },
    StoryEvent {
        sec: Some(30.0),
        who: Some("巷口鄰居群組"),
        ..StoryEvent::new(
            "act1_panic_buying",
            1,
            "超市門口排到騎樓外面了，泡麵和瓶裝水的架子空了一半。要買的快去！",
        )
    },
    StoryEvent {
        sec: Some(46.0),
        emits: &[StoryEmit::AlertTest],
        ..StoryEvent::new(
            "act1_siren_test",
            1,
            "防空警報測試的短音響了一聲，路人只是抬頭看了一眼。",
        )
    },
];

pub const ALL_CLEAR_ID: &str = "ending_all_clear";
pub const EVAC_HELI_ID: &str = "ending_evac_heli";
pub const EVAC_BOAT_ID: &str = "ending_evac_boat";

const VOF: &str = "廣播 地下電台「自由之聲」";
const ROCR: &str = "廣播 國軍無線電";
const DAY: u32 = 1440;

/// 第四幕 反攻 (v24.47 `STORY_LATE`), checked every frame after the timeline, in this order. The original's
/// `act4_posts` (all four 信義 landmark posts taken) is left out: those posts are outside 萬華 and not in this port.
pub const STORY_LATE: &[StoryEvent] = &[
    StoryEvent {
        who: Some(VOF),
        radio: true,
        at: Some(8 * DAY + 6 * 60),
        emits: &[StoryEmit::TimeSlow],
        ..StoryEvent::new(
            "act4_stay",
            4,
            "第九天清晨。直升機都走了，留下來的人，現在就是萬華。國軍主力還在新店溪南岸，他們在等城裡的人先把佔領軍的據點一個一個拔掉。",
        )
    },
    StoryEvent {
        who: Some(VOF),
        radio: true,
        sectors: Some(5),
        ..StoryEvent::new(
            "act4_five",
            4,
            "萬華已經有五個街區回到街坊手裡。佔領軍開始把巡邏收回大路上——巷子是我們的了。",
        )
    },
    StoryEvent {
        who: Some(ROCR),
        radio: true,
        sectors: Some(10),
        ..StoryEvent::new(
            "act4_ten",
            4,
            "南岸收到：萬華已經拿回十個街區。裝甲部隊正在準備渡河，再拔掉幾個據點，我們就進城。",
        )
    },
    StoryEvent {
        who: Some(VOF),
        radio: true,
        at: Some(11 * DAY + 8 * 60),
        ..StoryEvent::new(
            "act4_day12",
            4,
            "第十二天。海上的補給線開始有船靠岸，外面的世界正在看萬華。每一面插回窗口的旗子，都有人拍下來傳出去。",
        )
    },
    StoryEvent {
        who: Some(VOF),
        radio: true,
        at: Some(15 * DAY + 8 * 60),
        ..StoryEvent::new(
            "act4_day16",
            4,
            "兩個禮拜了。佔領軍的補給也開始吃緊，他們的兵比你還累、還怕。撐下去，一區一區拿回來。",
        )
    },
    StoryEvent {
        who: Some(VOF),
        radio: true,
        at: Some(19 * DAY + 8 * 60),
        ..StoryEvent::new(
            "act4_day20",
            4,
            "第二十天。自由之聲還在，因為你們還在。南岸的人每天都在問：萬華還好嗎？",
        )
    },
];

/// The three endings' narration. The all-clear also sounds the siren and the 北廣 all-clear.
const ACT4_ENDINGS: &[StoryEvent] = &[
    StoryEvent {
        ending: true,
        emits: &[
            StoryEmit::AlertClear,
            StoryEmit::Broadcast("am765_all_clear"),
        ],
        ..StoryEvent::new(
            ALL_CLEAR_ID,
            4,
            "長長一聲警報響過，這次是解除警報。街上的人慢慢走出地下室。",
        )
    },
    StoryEvent {
        ending: true,
        ..StoryEvent::new(
            EVAC_HELI_ID,
            4,
            "直升機離地的時候，你從艙門往下看：河堤、屋頂、還在冒煙的巷子。萬華越來越小。",
        )
    },
    StoryEvent {
        ending: true,
        ..StoryEvent::new(
            EVAC_BOAT_ID,
            4,
            "小艇關掉引擎順著淡水河漂出去。聯絡人一句話也沒說，只是一直看著岸上的燈。",
        )
    },
];

/// One act's title card: number, title and subtitle, Chinese and English.
pub struct ActTitle {
    pub act: u8,
    pub number: (&'static str, &'static str),
    pub title: (&'static str, &'static str),
    pub line: (&'static str, &'static str),
}

/// Four-act outline (v24.47 `STORY_ACTS`). `line` is the subtitle of the act's title card.
pub const STORY_ACTS: &[ActTitle] = &[
    ActTitle {
        act: 1,
        number: ("第一幕", "Act One"),
        title: ("前兆", "Warning Signs"),
        line: ("一個普通的早晨。", "An ordinary morning."),
    },
    ActTitle {
        act: 2,
        number: ("第二幕", "Act Two"),
        title: ("警報", "Alarm"),
        line: ("戒嚴的第一天。", "The first day of martial law."),
    },
    ActTitle {
        act: 3,
        number: ("第三幕", "Act Three"),
        title: ("圍城", "Under Siege"),
        line: (
            "沒有電，沒有水，城被圍住了。",
            "No power, no water. The city is surrounded.",
        ),
    },
    ActTitle {
        act: 4,
        number: ("第四幕", "Act Four"),
        title: ("反攻", "Counteroffensive"),
        line: (
            "留下來的人，把萬華拿回來。",
            "The ones who stayed take Wanhua back.",
        ),
    },
];

/// Save keys of the act cards already queued, `act_<n>` as in the original's `UT.ev`.
pub const ACT_KEYS: [&str; 4] = ["act_1", "act_2", "act_3", "act_4"];

pub fn act_title(act: u8) -> Option<&'static ActTitle> {
    STORY_ACTS.iter().find(|a| a.act == act)
}

/// An ending a player can reach, in the order the title screen's endings page lists them.
pub struct EndingInfo {
    pub id: &'static str,
    pub name: (&'static str, &'static str),
    pub hint: (&'static str, &'static str),
}

/// v24.47 `ENDINGS`: name, and a hint for the ones not yet reached.
pub const ENDINGS: &[EndingInfo] = &[
    EndingInfo {
        id: ALL_CLEAR_ID,
        name: ("奪回萬華", "Wanhua Reclaimed"),
        hint: (
            "把萬華十五個街區全部拿回來，等國軍開進來。",
            "Take back all fifteen areas of Wanhua and wait for the ROC to roll in.",
        ),
    },
    EndingInfo {
        id: EVAC_HELI_ID,
        name: ("直升機撤離", "Out by Helicopter"),
        hint: (
            "第 7 天早上到第 8 天傍晚，河濱撤離區有直升機。",
            "From the morning of day 7 to the evening of day 8, helicopters wait at the riverside zone.",
        ),
    },
    EndingInfo {
        id: EVAC_BOAT_ID,
        name: ("小艇出海", "Out by Boat"),
        hint: (
            "有人說河堤下藏著一艘小艇。先弄清楚誰能相信。",
            "They say a boat is hidden below the levee. First find out who can be trusted.",
        ),
    },
];

pub fn story_events() -> impl Iterator<Item = &'static StoryEvent> {
    STORY_PROLOGUE
        .iter()
        .chain(STORY_LATE.iter())
        .chain(ACT4_ENDINGS.iter())
}

pub fn event_by_id(id: &str) -> Option<&'static StoryEvent> {
    story_events().find(|event| event.id == id)
}

pub fn script_by_id(id: &str) -> Option<&'static RadioScript> {
    AM765.iter().find(|script| script.id == id)
}

/// The fifteen 萬華 areas that have to be taken back. Neighbouring districts are not part of this count.
pub const WANHUA_DISTRICTS: &[&str] = &[
    "西門町",
    "中華路",
    "康定路",
    "龍山寺",
    "貴陽街",
    "華西街",
    "西園路",
    "華江",
    "東園",
    "萬大路",
    "南機場",
    "青年公園",
    "加蚋仔",
    "馬場町",
    "雙園",
];

/// UI or debug asks the runner to fire one catalog id. A repeat does nothing.
#[derive(Message, Clone, Debug)]
pub struct RunStoryEvent {
    pub id: String,
}

/// `alert` bus: test chime, 萬安 siren, or 解除警報.
#[allow(dead_code)]
#[derive(Message, Clone, Copy, Debug)]
pub struct StoryAlert {
    pub kind: AlertKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertKind {
    Test,
    Alert,
    Clear,
}

/// A 北廣 line started. Audio can play the bed; UI can show `text`.
#[allow(dead_code)]
#[derive(Message, Clone, Copy, Debug)]
pub struct StoryBroadcast {
    pub id: &'static str,
    pub station: &'static str,
    pub text: &'static str,
}

/// Map reports one of [`WANHUA_DISTRICTS`] taken back.
#[derive(Message, Clone, Debug)]
pub struct DistrictReclaimed {
    pub name: String,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvacRoute {
    Helicopter,
    Boat,
}

/// Extraction cinematic finished. The original offers helicopter or boat to the carrier.
#[derive(Message, Clone, Copy, Debug)]
pub struct EvacComplete {
    pub route: EvacRoute,
}

/// One line from `main.ts` `STORY`, in in-game minutes from 00:00 on day 1.
pub struct TimelineLine {
    pub minute: u32,
    pub id: &'static str,
    /// 2 (警報) or 3 (圍城), as the web build's `act2.ts` / `act3.ts` split them.
    pub act: u8,
    pub who: &'static str,
    pub text: &'static str,
    /// `who` starts with 📻 in the original, so it also plays the radio bed.
    pub radio: bool,
}

/// `startPrologue` sets the clock to 07:20.
pub const PROLOGUE_START_MIN: f32 = 7.0 * 60.0 + 20.0;

/// Original default: one real hour per in-game day; the chosen day length divides this rate.
pub const GAME_MINUTES_PER_REAL_SECOND: f32 = 1440.0 / 3600.0;

/// 第3天 19:00 斷電・第5天 07:00 斷水. Day 7 06:00 through day 8 18:00 is the evac window.
pub const POWER_OFF: u32 = 2 * 1440 + 19 * 60;
pub const WATER_OFF: u32 = 4 * 1440 + 7 * 60;
pub const EVAC_OPEN: u32 = 6 * 1440 + 6 * 60;
pub const EVAC_CLOSE: u32 = 7 * 1440 + 18 * 60;

pub const TIMELINE: &[TimelineLine] = &[
    TimelineLine {
        minute: 8 * 60 + 5,
        id: "a",
        act: 2,
        who: "國家級警報",
        text: "萬華、中正一帶實施戒嚴，民眾非必要請勿外出。夜間 20:00 後宵禁。",
        radio: false,
    },
    TimelineLine {
        minute: 12 * 60,
        id: "b",
        act: 2,
        who: "廣播 北廣 AM765（北都廣播電台）",
        text: "…佔領當局宣稱「水電維持正常供應」，但多處變電所已遭接管…",
        radio: true,
    },
    TimelineLine {
        minute: 1440 + 7 * 60,
        id: "r1",
        act: 2,
        who: "廣播 地下電台「自由之聲」",
        text: "…這裡是自由之聲。國軍與志願者仍在新店溪南岸堅守，請萬華的鄉親保持冷靜、儲水、避開大馬路…",
        radio: true,
    },
    TimelineLine {
        minute: 1440 + 9 * 60,
        id: "c",
        act: 2,
        who: "里長通訊群組",
        text: "各位鄰居：聽說電力公司員工被帶走了，大家趕快把水桶裝滿、手機充飽電！",
        radio: false,
    },
    TimelineLine {
        minute: 2 * 1440 + 14 * 60,
        id: "d",
        act: 2,
        who: "電力公司簡訊",
        text: "【停電通知】因「軍事管制」，萬華區即日起停止供電，復電時間未定。",
        radio: false,
    },
    TimelineLine {
        minute: POWER_OFF,
        id: "P",
        act: 2,
        who: "斷電",
        text: "整條街一瞬間暗了下來。冰箱停了，裡面的食物撐不了多久。",
        radio: false,
    },
    TimelineLine {
        minute: 2 * 1440 + 21 * 60,
        id: "r2",
        act: 2,
        who: "廣播 地下電台「自由之聲」",
        text: "…停電了？別慌。收音機用電池還能撐。宵禁時佔領軍會帶手電筒巡邏，看到光束就躲進騎樓…",
        radio: true,
    },
    TimelineLine {
        minute: 3 * 1440 + 10 * 60,
        id: "e",
        act: 2,
        who: "廣播 收音機（電池）",
        text: "…自來水事業處人員已撤離，加壓站停擺，高樓層將最先停水…",
        radio: true,
    },
    TimelineLine {
        minute: 3 * 1440 + 13 * 60,
        id: "r3",
        act: 3,
        who: "廣播 地下電台「自由之聲」",
        text: "…注意！今天 15:00 前後會有一批物資空投到萬華，紅色煙霧就是信號。佔領軍也會去搶，動作要快！",
        radio: true,
    },
    TimelineLine {
        minute: 3 * 1440 + 15 * 60,
        id: "AD",
        act: 3,
        who: "空投",
        text: "遠處升起一道紅色煙霧——物資箱落地了！佔領軍的巡邏隊正往那邊移動。",
        radio: false,
    },
    TimelineLine {
        minute: WATER_OFF,
        id: "W",
        act: 2,
        who: "停水",
        text: "水龍頭只流出幾滴黃水就停了。從現在起，每一瓶水都很珍貴。",
        radio: false,
    },
    TimelineLine {
        minute: 4 * 1440 + 20 * 60,
        id: "r4",
        act: 3,
        who: "廣播 地下電台「自由之聲」",
        text: "…停水第一天。把水桶、臉盆放到頂樓或戶外，下雨就能接水。雨水記得煮過再喝…",
        radio: true,
    },
    TimelineLine {
        minute: 5 * 1440 + 20 * 60,
        id: "e0",
        act: 3,
        who: "廣播 地下電台「自由之聲」",
        text: "…有消息說，盟軍正在河濱準備一條撤離通道。明早請守在收音機旁…",
        radio: true,
    },
    TimelineLine {
        minute: 6 * 1440 + 12 * 60,
        id: "r5",
        act: 3,
        who: "廣播 地下電台「自由之聲」",
        text: "…西門町一帶已有三個街區被奪回！每一區的勝利，都讓他們更害怕…",
        radio: true,
    },
    TimelineLine {
        minute: EVAC_OPEN,
        id: "e1",
        act: 3,
        who: "廣播 地下電台「自由之聲」",
        text: "撤離窗口開啟！西側河濱撤離區（綠色 H、紅色信號彈）將有直升機接應，時限至第 8 天 18:00。想留下來奪回家園的人，我們也與你同在。",
        radio: true,
    },
    TimelineLine {
        minute: EVAC_CLOSE,
        id: "e2",
        act: 3,
        who: "廣播 地下電台「自由之聲」",
        text: "撤離窗口已關閉。留下來的人——台北靠你們奪回。",
        radio: true,
    },
];

pub fn evac_open(game_min: f32, already: bool) -> bool {
    !already && game_min >= EVAC_OPEN as f32 && game_min < EVAC_CLOSE as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeline_matches_the_original_clock() {
        assert_eq!(PROLOGUE_START_MIN, 440.0);
        assert_eq!(POWER_OFF, 2 * 1440 + 19 * 60);
        assert_eq!(WATER_OFF, 4 * 1440 + 7 * 60);
        assert_eq!(EVAC_OPEN, 6 * 1440 + 6 * 60);
        assert_eq!(EVAC_CLOSE, 7 * 1440 + 18 * 60);
        let open = TIMELINE.iter().find(|line| line.id == "e1").unwrap();
        let shut = TIMELINE.iter().find(|line| line.id == "e2").unwrap();
        assert_eq!(open.minute, EVAC_OPEN);
        assert_eq!(shut.minute, EVAC_CLOSE);
        assert!(open.radio && shut.radio);
        assert!(TIMELINE.iter().any(|line| line.id == "b" && line.radio));
        assert!(TIMELINE.iter().any(|line| line.id == "P" && !line.radio));
        assert!(evac_open(EVAC_OPEN as f32, false));
        assert!(!evac_open(EVAC_CLOSE as f32, false));
        assert!(!evac_open(EVAC_OPEN as f32 + 10.0, true));
    }

    #[test]
    fn the_four_acts_follow_the_web_catalog() {
        // act 1 plays between the morning's pushes, in order, before the last of them is followed by the raid
        let secs: Vec<f32> = STORY_PROLOGUE.iter().map(|e| e.sec.unwrap()).collect();
        assert_eq!(secs, [16.0, 30.0, 46.0]);
        assert!(STORY_PROLOGUE.iter().all(|e| e.act == 1 && !e.ending));
        assert!(
            STORY_PROLOGUE
                .iter()
                .all(|e| !PRO_NEWS.iter().any(|p| p.0 == e.sec.unwrap()))
        );
        // acts 2 and 3: the timeline's split (web act2.ts / act3.ts)
        let act = |id: &str| TIMELINE.iter().find(|l| l.id == id).unwrap().act;
        for id in ["a", "b", "c", "d", "P", "e", "r1", "r2", "W"] {
            assert_eq!(act(id), 2, "{id}");
        }
        for id in ["r3", "AD", "r4", "r5", "e0", "e1", "e2"] {
            assert_eq!(act(id), 3, "{id}");
        }
        // act 4: after the evacuation window closes, or by progress; each one either timed or by areas
        for e in STORY_LATE {
            assert_eq!(e.act, 4);
            assert!(e.who.is_some() && e.radio && !e.ending, "{}", e.id);
            assert!(e.at.is_some() != e.sectors.is_some(), "{}", e.id);
            if let Some(at) = e.at {
                assert!(at > EVAC_CLOSE, "{}", e.id);
            }
            if let Some(n) = e.sectors {
                assert!(n < WANHUA_DISTRICTS.len(), "{}", e.id);
            }
        }
        let stay = STORY_LATE.iter().find(|e| e.id == "act4_stay").unwrap();
        assert_eq!(stay.at, Some(8 * 1440 + 6 * 60));
        assert_eq!(stay.emits, &[StoryEmit::TimeSlow]);
        // the endings list names exactly the three ending events, which are all in the catalog
        assert_eq!(ENDINGS.len(), 3);
        for ending in ENDINGS {
            assert!(
                event_by_id(ending.id).is_some_and(|e| e.ending),
                "{}",
                ending.id
            );
        }
        let ids: Vec<&str> = story_events().map(|e| e.id).collect();
        let mut unique = ids.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), ids.len());
        assert!(!ids.iter().any(|id| TIMELINE.iter().any(|l| l.id == *id)));
        assert!(!ids.iter().any(|id| ACT_KEYS.contains(id)));
        for (i, key) in ACT_KEYS.iter().enumerate() {
            let a = act_title(i as u8 + 1).unwrap();
            assert_eq!(*key, format!("act_{}", a.act));
        }
        assert_eq!(act_title(4).unwrap().title.0, "反攻");
    }
}
