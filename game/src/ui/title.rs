//! Native title and departure flow, following the Web game's separate menu,
//! survivor cards and final departure review. Only Depart creates a new run.
//!
//! The menus stand on a frame of the game itself (`backdrop::TITLE`) under a
//! dark wash, in the look of [`super::style`].

use bevy::{prelude::*, window::PrimaryWindow};

use crate::audio::SfxEvent;
use crate::game_flow::{GameFlow, StartGame};
use crate::i18n::{Language, UiFont, tr};
use crate::input::ScreenRect;
use crate::inventory::item;
use crate::roles::{Gender, ROLES, Role, SelectedRole};
use crate::save::{ContinueGame, SaveStatus};

use super::backdrop::{BACKDROPS, BackdropImages, TITLE};
use super::layout::{brief_layout, home_layout, title_layout};
use super::style::{
    CHOSEN, DIM, INK, OFF, QUIET, RADIUS, RAISED, RULE, SHEET, SIGNAL, SUNK, TEXT, button_font,
    cover_rect,
};
use super::{ConsumedPresses, StateScoped, portrait};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TitlePage {
    #[default]
    Home,
    Survivor,
    Briefing,
    Controls,
    About,
    /// v24.47 結局: the endings reached across games.
    Endings,
}

const ROLES_PER_PAGE: usize = 6;

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TitleMenu {
    pub page: TitlePage,
    pub help_page: usize,
    pub role_page: usize,
}

/// Semantic actions are shared by pointer input, keyboard input and native QA.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) enum TitleAction {
    NewGame,
    Settings,
    Role(usize),
    RolePage(bool),
    Gender(Gender),
    Language(Language),
    Next,
    Back,
    Continue,
    Depart,
    Help,
    About,
    HelpNext,
    HelpPrevious,
    Endings,
}

#[derive(Component)]
pub(super) struct TitleRoot;

#[derive(Resource, Default)]
pub(super) struct TitleAssets {
    portraits: Vec<(usize, Gender, Handle<Image>)>,
    /// The picture behind the menus and its size in pixels.
    backdrop: Option<(Handle<Image>, Vec2)>,
}

#[derive(Clone, Debug, PartialEq)]
struct RenderKey {
    viewport: Vec2,
    menu: TitleMenu,
    selected: SelectedRole,
    language: Language,
    available: bool,
    notice: String,
    error: Option<String>,
    day_hours: u8,
    endings: crate::endings::EndingsRecord,
}

#[derive(Resource, Default)]
pub(super) struct TitleCache(Option<RenderKey>);

pub(super) fn reset(mut menu: ResMut<TitleMenu>, mut cache: ResMut<TitleCache>) {
    *menu = TitleMenu::default();
    cache.0 = None;
}

pub(super) fn pointer_actions(
    flow: Res<State<GameFlow>>,
    menu: Res<TitleMenu>,
    windows: Query<&Window, With<PrimaryWindow>>,
    consumed: Res<ConsumedPresses>,
    keys: Res<ButtonInput<KeyCode>>,
    mut actions: MessageWriter<TitleAction>,
    settings: Option<Res<super::settings::SettingsUi>>,
) {
    if flow.get() != &GameFlow::Title || settings.as_ref().is_some_and(|s| s.open || s.captured) {
        return;
    }
    let viewport = viewport(&windows);
    for point in &consumed.points {
        if let Some(action) = hit_action(*menu, viewport, *point) {
            actions.write(action);
        }
    }
    if keys.just_pressed(KeyCode::Escape) {
        actions.write(TitleAction::Back);
    } else if keys.any_just_pressed([KeyCode::Enter, KeyCode::Space]) {
        actions.write(match menu.page {
            TitlePage::Home => TitleAction::NewGame,
            TitlePage::Survivor => TitleAction::Next,
            TitlePage::Briefing => TitleAction::Depart,
            TitlePage::Controls => TitleAction::HelpNext,
            TitlePage::About | TitlePage::Endings => TitleAction::Back,
        });
    }
}

fn hit_action(menu: TitleMenu, viewport: Vec2, point: Vec2) -> Option<TitleAction> {
    if menu.page == TitlePage::Home {
        let layout = home_layout(viewport);
        return [
            (layout.new_game, TitleAction::NewGame),
            (layout.continue_game, TitleAction::Continue),
            (layout.help, TitleAction::Help),
            (layout.settings, TitleAction::Settings),
            (layout.about, TitleAction::About),
            (layout.endings, TitleAction::Endings),
            (layout.lang_zh, TitleAction::Language(Language::ZhTw)),
            (layout.lang_en, TitleAction::Language(Language::En)),
        ]
        .into_iter()
        .find_map(|(rect, action)| rect.contains(point).then_some(action));
    }
    let layout = title_layout(viewport);
    if layout.lang_zh.contains(point) {
        return Some(TitleAction::Language(Language::ZhTw));
    }
    if layout.lang_en.contains(point) {
        return Some(TitleAction::Language(Language::En));
    }
    if layout.back.contains(point) {
        return Some(if menu.page == TitlePage::Controls && menu.help_page > 0 {
            TitleAction::HelpPrevious
        } else {
            TitleAction::Back
        });
    }
    if layout.start.contains(point) {
        return Some(match menu.page {
            TitlePage::Survivor => TitleAction::Next,
            TitlePage::Briefing => TitleAction::Depart,
            TitlePage::Controls => TitleAction::HelpNext,
            _ => TitleAction::Back,
        });
    }
    if menu.page == TitlePage::Survivor {
        if layout.male.contains(point) {
            return Some(TitleAction::Gender(Gender::Male));
        }
        if layout.female.contains(point) {
            return Some(TitleAction::Gender(Gender::Female));
        }
        if layout.page_prev.contains(point) {
            return Some(TitleAction::RolePage(false));
        }
        if layout.page_next.contains(point) {
            return Some(TitleAction::RolePage(true));
        }
        return layout
            .roles
            .iter()
            .position(|r| r.contains(point))
            .map(|slot| menu.role_page * ROLES_PER_PAGE + slot)
            .filter(|&index| index < ROLES.len())
            .map(TitleAction::Role);
    }
    None
}

pub(super) fn apply_actions(
    flow: Res<State<GameFlow>>,
    mut events: MessageReader<TitleAction>,
    mut menu: ResMut<TitleMenu>,
    mut selected: ResMut<SelectedRole>,
    mut language: ResMut<Language>,
    save: Res<SaveStatus>,
    mut start: MessageWriter<StartGame>,
    mut load: MessageWriter<ContinueGame>,
    mut sfx: MessageWriter<SfxEvent>,
    mut settings: Option<ResMut<super::settings::SettingsUi>>,
) {
    let mut departing = false;
    for action in events.read() {
        if flow.get() != &GameFlow::Title
            || departing
            || settings.as_ref().is_some_and(|s| s.open || s.captured)
        {
            continue;
        }
        let applied = match *action {
            TitleAction::Settings if menu.page == TitlePage::Home => {
                if let Some(settings) = settings.as_deref_mut() {
                    settings.open = true;
                    settings.captured = true;
                    println!("DTUI action=SettingsOpen");
                }
                true
            }
            TitleAction::Language(value) => {
                *language = value;
                true
            }
            TitleAction::NewGame if menu.page == TitlePage::Home => {
                menu.page = TitlePage::Survivor;
                menu.role_page =
                    ROLES.iter().position(|r| r.id == selected.id).unwrap_or(0) / ROLES_PER_PAGE;
                println!("DTUI action=ChooseSurvivor");
                true
            }
            TitleAction::Role(index) if menu.page == TitlePage::Survivor && index < ROLES.len() => {
                selected.id = ROLES[index].id;
                menu.role_page = index / ROLES_PER_PAGE;
                println!("DTUI action=SelectRole role={}", selected.id);
                true
            }
            TitleAction::RolePage(next) if menu.page == TitlePage::Survivor => {
                let pages = ROLES.len().div_ceil(ROLES_PER_PAGE);
                menu.role_page = if next {
                    (menu.role_page + 1) % pages
                } else {
                    (menu.role_page + pages - 1) % pages
                };
                println!("DTUI action=RolePage page={}", menu.role_page);
                true
            }
            TitleAction::Gender(value) if menu.page == TitlePage::Survivor => {
                selected.gender = value;
                true
            }
            TitleAction::Next if menu.page == TitlePage::Survivor => {
                menu.page = TitlePage::Briefing;
                println!("DTUI action=ReviewDeparture");
                true
            }
            TitleAction::Depart if menu.page == TitlePage::Briefing => {
                println!("DTUI action=NewGame");
                start.write(StartGame);
                departing = true;
                true
            }
            TitleAction::Continue if menu.page == TitlePage::Home && save.available => {
                println!("DTUI action=Continue");
                load.write(ContinueGame);
                departing = true;
                true
            }
            TitleAction::Help if menu.page == TitlePage::Home => {
                menu.page = TitlePage::Controls;
                menu.help_page = 0;
                true
            }
            TitleAction::About if menu.page == TitlePage::Home => {
                menu.page = TitlePage::About;
                true
            }
            TitleAction::Endings if menu.page == TitlePage::Home => {
                menu.page = TitlePage::Endings;
                println!("DTUI action=Endings");
                true
            }
            TitleAction::HelpNext if menu.page == TitlePage::Controls => {
                if menu.help_page < 2 {
                    menu.help_page += 1;
                } else {
                    menu.page = TitlePage::Home;
                }
                true
            }
            TitleAction::HelpPrevious if menu.page == TitlePage::Controls => {
                menu.help_page = menu.help_page.saturating_sub(1);
                true
            }
            TitleAction::Back => {
                menu.page = if menu.page == TitlePage::Briefing {
                    TitlePage::Survivor
                } else {
                    TitlePage::Home
                };
                true
            }
            _ => false,
        };
        if applied {
            sfx.write(SfxEvent::Ui { confirm: false });
        }
    }
}

pub(super) fn render(
    mut commands: Commands,
    flow: Res<State<GameFlow>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    menu: Res<TitleMenu>,
    selected: Res<SelectedRole>,
    language: Res<Language>,
    save: Res<SaveStatus>,
    font: Res<UiFont>,
    mut images: Option<ResMut<Assets<Image>>>,
    mut assets: ResMut<TitleAssets>,
    mut pictures: ResMut<BackdropImages>,
    mut cache: ResMut<TitleCache>,
    preferences: Option<Res<crate::settings::GamePreferences>>,
    endings: Option<Res<crate::endings::EndingsRecord>>,
    roots: Query<Entity, With<TitleRoot>>,
) {
    if flow.get() != &GameFlow::Title {
        return;
    }
    let key = RenderKey {
        viewport: viewport(&windows),
        menu: *menu,
        selected: *selected,
        language: *language,
        available: save.available,
        notice: save.notice.clone(),
        error: save.error.clone(),
        day_hours: preferences.as_ref().map_or(1, |p| p.day_hours),
        endings: endings.as_deref().cloned().unwrap_or_default(),
    };
    if cache.0.as_ref() == Some(&key) && !roots.is_empty() {
        return;
    }
    for root in &roots {
        commands.entity(root).despawn();
    }
    if let Some(images) = images.as_deref_mut() {
        if assets.backdrop.is_none() {
            assets.backdrop = super::backdrop::image(images, &mut pictures, TITLE);
        }
        if matches!(menu.page, TitlePage::Survivor | TitlePage::Briefing) {
            let page_start = menu.role_page * ROLES_PER_PAGE;
            let page_end = (page_start + ROLES_PER_PAGE).min(ROLES.len());
            let selected_idx = ROLES.iter().position(|r| r.id == selected.id).unwrap_or(0);
            for index in (page_start..page_end).chain(std::iter::once(selected_idx)) {
                if !assets
                    .portraits
                    .iter()
                    .any(|(i, g, _)| *i == index && *g == selected.gender)
                {
                    assets.portraits.push((
                        index,
                        selected.gender,
                        images.add(portrait::render(&ROLES[index], selected.gender)),
                    ));
                }
            }
        }
    }
    commands
        .spawn((
            TitleRoot,
            StateScoped(GameFlow::Title),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100.0),
                height: percent(100.0),
                ..default()
            },
            BackgroundColor(INK),
            GlobalZIndex(40),
            Pickable {
                should_block_lower: true,
                is_hoverable: true,
            },
        ))
        .with_children(|root| {
            backdrop(root, &key, &assets);
            if menu.page == TitlePage::Home {
                render_home(root, &key, &font);
            } else {
                render_header(root, &key, &font);
                match menu.page {
                    TitlePage::Survivor => render_survivors(root, &key, &assets, &font),
                    TitlePage::Briefing => render_briefing(root, &key, &assets, &font),
                    TitlePage::Controls | TitlePage::About | TitlePage::Endings => {
                        render_information(root, &key, &font)
                    }
                    TitlePage::Home => {}
                }
            }
        });
    cache.0 = Some(key);
}

fn render_home(root: &mut ChildSpawnerCommands, key: &RenderKey, font: &UiFont) {
    let l = home_layout(key.viewport);
    let lang = key.language;
    button(
        root,
        l.endings,
        tr(lang, "結局", "Endings"),
        ButtonStyle::Quiet,
        font,
    );
    languages(root, l.lang_zh, l.lang_en, lang, font);
    text(
        root,
        l.heading,
        tr(lang, "保衛台北", "DEFEND TAIPEI"),
        if lang == Language::En {
            l.title_font * 0.64
        } else {
            l.title_font
        },
        TEXT,
        font,
    );
    stamp(
        root,
        l.subtitle.min,
        tr(lang, "萬華淪陷區", "Wanhua, occupied"),
        font,
    );
    // the Web title's own words
    text(
        root,
        l.intro,
        tr(
            lang,
            "解放軍登陸三天後，台北淪陷。萬華的燈還亮著、水還有——但電力公司與自來水處已被接管。\n趁還有水電時囤貨，撐過斷電、斷水的日子。",
            "Three days after the landings, Taipei fell. Wanhua still has light and water, but the utilities are in enemy hands.\nStock up before the blackout.",
        ),
        l.body_font,
        TEXT,
        font,
    );
    let compact = key.viewport.y < 700.0;
    text(
        root,
        l.facts,
        if compact {
            tr(lang, "死亡即永久結束。", "Death is permanent.")
        } else {
            tr(
                lang,
                "搜刮物資、避開巡邏，一區一區把佔領軍趕出去。死亡即永久結束。",
                "Scavenge, avoid patrols, drive the occupiers out district by district. Death is permanent.",
            )
        },
        if compact { 11.0 } else { 13.0 },
        DIM,
        font,
    );
    // the way back into a saved run comes first when there is one
    button(
        root,
        l.continue_game,
        tr(lang, "繼續遊戲", "Continue"),
        if key.available {
            ButtonStyle::Primary
        } else {
            ButtonStyle::Disabled
        },
        font,
    );
    button(
        root,
        l.new_game,
        tr(lang, "新遊戲", "New game"),
        if key.available {
            ButtonStyle::Strong
        } else {
            ButtonStyle::Primary
        },
        font,
    );
    button(
        root,
        l.help,
        tr(lang, "操作說明", "Controls"),
        ButtonStyle::Quiet,
        font,
    );
    button(
        root,
        l.about,
        tr(lang, "製作名單", "About"),
        ButtonStyle::Quiet,
        font,
    );
    button(
        root,
        l.settings,
        tr(lang, "設定", "Settings"),
        ButtonStyle::Quiet,
        font,
    );
    let notice = key.error.as_deref().unwrap_or_else(|| {
        if !key.notice.is_empty() {
            &key.notice
        } else if key.available {
            tr(
                lang,
                "已有存檔，可接續上一段旅程。",
                "A saved journey is ready to continue.",
            )
        } else {
            tr(
                lang,
                "尚無存檔。從一位倖存者開始。",
                "No saved journey. Choose a survivor to begin.",
            )
        }
    });
    text(root, l.notice, notice, 11.0, DIM, font);
    text(
        root,
        l.footer,
        tr(
            lang,
            "虛構作品，人物與部隊番號皆為虛構。",
            "A work of fiction. All people and units are invented.",
        ),
        10.0,
        OFF,
        font,
    );
}

fn render_header(root: &mut ChildSpawnerCommands, key: &RenderKey, font: &UiFont) {
    let l = title_layout(key.viewport);
    let lang = key.language;
    languages(root, l.lang_zh, l.lang_en, lang, font);
    let heading = match key.menu.page {
        TitlePage::Survivor => tr(lang, "選擇你的倖存者", "Choose your survivor"),
        TitlePage::Briefing => tr(lang, "出發前確認", "Before you depart"),
        TitlePage::Controls => tr(lang, "在萬華生存", "Surviving Wanhua"),
        TitlePage::Endings => tr(lang, "結局", "Endings"),
        _ => tr(lang, "關於保衛台北", "About Defend Taipei"),
    };
    text(root, l.heading, heading, l.heading_font, TEXT, font);
    let stages = match key.menu.page {
        TitlePage::Survivor => tr(lang, "第 1 步，共 2 步", "Step 1 of 2"),
        TitlePage::Briefing => tr(lang, "第 2 步，共 2 步", "Step 2 of 2"),
        TitlePage::Controls => match key.menu.help_page {
            0 => tr(lang, "移動與戰鬥　1／3", "Moving and fighting · 1 of 3"),
            1 => tr(
                lang,
                "搜刮與生存　2／3",
                "Scavenging and surviving · 2 of 3",
            ),
            _ => tr(lang, "儲存與續玩　3／3", "Saving and returning · 3 of 3"),
        },
        TitlePage::Endings => "",
        _ => tr(lang, "原生版", "Native edition"),
    };
    let reached;
    let stages = if key.menu.page == TitlePage::Endings {
        reached = match lang {
            Language::ZhTw => format!(
                "已達成 {} / {}",
                key.endings.count(),
                crate::story::ENDINGS.len()
            ),
            Language::En => format!(
                "Reached {} of {}",
                key.endings.count(),
                crate::story::ENDINGS.len()
            ),
        };
        reached.as_str()
    } else {
        stages
    };
    text(root, l.steps, stages, 12.0, DIM, font);
    line(
        root,
        ScreenRect::new(l.steps.min.x, l.steps.max.y + 5.0, l.steps.width(), 1.0),
        RULE,
    );
}

fn render_survivors(
    root: &mut ChildSpawnerCommands,
    key: &RenderKey,
    assets: &TitleAssets,
    font: &UiFont,
) {
    let l = title_layout(key.viewport);
    let lang = key.language;
    let male_label = if lang == Language::En && l.male.width() < 76.0 {
        format!("M ({})", ROLES.len())
    } else {
        format!("{} ({})", Gender::Male.label(lang), ROLES.len())
    };
    let female_label = if lang == Language::En && l.female.width() < 76.0 {
        format!("F ({})", ROLES.len())
    } else {
        format!("{} ({})", Gender::Female.label(lang), ROLES.len())
    };
    button(
        root,
        l.male,
        &male_label,
        if key.selected.gender == Gender::Male {
            ButtonStyle::Selected
        } else {
            ButtonStyle::Quiet
        },
        font,
    );
    button(
        root,
        l.female,
        &female_label,
        if key.selected.gender == Gender::Female {
            ButtonStyle::Selected
        } else {
            ButtonStyle::Quiet
        },
        font,
    );
    let total_pages = ROLES.len().div_ceil(ROLES_PER_PAGE);
    let page = key.menu.role_page.min(total_pages.saturating_sub(1));
    button(root, l.page_prev, "◀", ButtonStyle::Quiet, font);
    text_center(
        root,
        l.page_label,
        &format!("{}/{total_pages}", page + 1),
        13.0,
        TEXT,
        font,
    );
    button(root, l.page_next, "▶", ButtonStyle::Quiet, font);
    let base = page * ROLES_PER_PAGE;
    for (slot, rect) in l.roles.iter().copied().enumerate() {
        let index = base + slot;
        let Some(role) = ROLES.get(index) else {
            continue;
        };
        let selected = key.selected.id == role.id;
        panel(root, rect, if selected { CHOSEN } else { QUIET });
        let tall = rect.height() >= 96.0;
        let thumb_h = if tall {
            (rect.height() - 45.0).min(140.0)
        } else {
            (rect.height() - 10.0).min(50.0)
        };
        let thumb_w = thumb_h * 160.0 / 208.0;
        let thumb = ScreenRect::new(
            if tall {
                rect.center().x - thumb_w * 0.5
            } else {
                rect.min.x + 3.0
            },
            rect.min.y + 3.0,
            thumb_w,
            thumb_h,
        );
        portrait_node(root, assets, index, key.selected.gender, thumb);
        if tall {
            text_center(
                root,
                ScreenRect::new(
                    rect.min.x + 5.0,
                    rect.max.y - 41.0,
                    rect.width() - 10.0,
                    20.0,
                ),
                role.given(key.selected.gender, lang),
                14.0,
                TEXT,
                font,
            );
            text_center(
                root,
                ScreenRect::new(
                    rect.min.x + 4.0,
                    rect.max.y - 20.0,
                    rect.width() - 8.0,
                    17.0,
                ),
                role_short(role, lang),
                11.0,
                if selected { TEXT } else { DIM },
                font,
            );
        } else {
            let tx = thumb.max.x + 4.0;
            let tw = rect.max.x - tx - 4.0;
            text(
                root,
                ScreenRect::new(tx, rect.min.y + 6.0, tw, rect.height() - 11.0),
                &format!(
                    "{}\n{}",
                    role.given(key.selected.gender, lang),
                    role_short(role, lang)
                ),
                if tw < 65.0 { 10.0 } else { 11.0 },
                TEXT,
                font,
            );
        }
        if selected {
            line(
                root,
                ScreenRect::new(rect.min.x, rect.max.y - 3.0, rect.width(), 3.0),
                SIGNAL,
            );
        }
    }
    profile(root, l.detail, key, assets, font);
    button(
        root,
        l.back,
        tr(lang, "返回", "Back"),
        ButtonStyle::Quiet,
        font,
    );
    button(
        root,
        l.start,
        tr(lang, "下一步", "Next"),
        ButtonStyle::Primary,
        font,
    );
    text(
        root,
        l.save_status,
        tr(
            lang,
            "出發前可以返回，現有存檔會保留。",
            "Your current save is kept until you depart.",
        ),
        11.0,
        DIM,
        font,
    );
}

fn profile(
    root: &mut ChildSpawnerCommands,
    rect: ScreenRect,
    key: &RenderKey,
    assets: &TitleAssets,
    font: &UiFont,
) {
    let role = key.selected.role();
    let lang = key.language;
    panel(root, rect, SHEET);
    let x = rect.min.x + 12.0;
    let width = rect.width() - 24.0;
    let mut y = rect.min.y + 8.0;
    if rect.height() > 280.0 {
        text(
            root,
            ScreenRect::new(x, y, width, 16.0),
            tr(lang, "角色檔案", "Profile"),
            11.0,
            DIM,
            font,
        );
        y += 22.0;
        let index = ROLES.iter().position(|r| r.id == role.id).unwrap_or(0);
        portrait_node(
            root,
            assets,
            index,
            key.selected.gender,
            ScreenRect::new(rect.center().x - 55.0, y, 110.0, 143.0),
        );
        y += 148.0;
        text(
            root,
            ScreenRect::new(x, y, width, 56.0),
            native_description(role, lang),
            12.0,
            DIM,
            font,
        );
        y += 62.0;
    }
    text(
        root,
        ScreenRect::new(x, y, width, 24.0),
        &identity(role, key.selected.gender, lang),
        if width < 220.0 { 12.0 } else { 14.0 },
        TEXT,
        font,
    );
    y += 27.0;
    let trait_h = if width < 220.0 { 31.0 } else { 20.0 };
    text(
        root,
        ScreenRect::new(x, y, width, trait_h),
        &survivor_trait(role, lang),
        11.0,
        TEXT,
        font,
    );
    y += trait_h + 4.0;
    if (130.0..=280.0).contains(&rect.height()) && width >= 250.0 {
        text(
            root,
            ScreenRect::new(x, y, width, 32.0),
            native_description(role, lang),
            11.0,
            DIM,
            font,
        );
        y += 35.0;
    }
    text(
        root,
        ScreenRect::new(x, y, width, (rect.max.y - y - 6.0).max(16.0)),
        &format!(
            "{} {}",
            tr(lang, "物資：", "Kit:"),
            supplies(role, lang, " · ")
        ),
        11.0,
        DIM,
        font,
    );
}

fn native_description(role: &Role, lang: Language) -> &'static str {
    role.blurb(lang)
}

fn survivor_trait(role: &Role, lang: Language) -> String {
    role.skill_summary(lang)
}

fn render_briefing(
    root: &mut ChildSpawnerCommands,
    key: &RenderKey,
    assets: &TitleAssets,
    font: &UiFont,
) {
    let title = title_layout(key.viewport);
    let l = brief_layout(key.viewport);
    let lang = key.language;
    let role = key.selected.role();
    let index = ROLES.iter().position(|r| r.id == role.id).unwrap_or(0);
    panel(root, l.identity, SHEET);
    let portrait_h = (l.identity.height() - 18.0).min(190.0);
    let portrait_w = portrait_h * 160.0 / 208.0;
    portrait_node(
        root,
        assets,
        index,
        key.selected.gender,
        ScreenRect::new(
            l.identity.min.x + 5.0,
            l.identity.min.y + 10.0,
            portrait_w,
            portrait_h,
        ),
    );
    let x = l.identity.min.x + portrait_w + 14.0;
    let width = l.identity.max.x - x - 12.0;
    text(
        root,
        ScreenRect::new(x, l.identity.min.y + 14.0, width, 16.0),
        tr(lang, "你的倖存者", "Your survivor"),
        11.0,
        DIM,
        font,
    );
    text(
        root,
        ScreenRect::new(x, l.identity.min.y + 39.0, width, 58.0),
        &format!(
            "{}\n{}",
            role.given(key.selected.gender, lang),
            role_short(role, lang)
        ),
        if title.compact { 17.0 } else { 22.0 },
        TEXT,
        font,
    );
    if l.identity.height() >= 150.0 {
        text(
            root,
            ScreenRect::new(
                x,
                l.identity.min.y + 100.0,
                width,
                l.identity.height() - 112.0,
            ),
            &format!(
                "{}\n{}",
                identity(role, key.selected.gender, lang),
                tr(lang, "萬華 · 城市生存", "Wanhua · Survival")
            ),
            12.0,
            DIM,
            font,
        );
    }
    panel(root, l.supplies, SHEET);
    let r = l.supplies;
    let x = r.min.x + 14.0;
    let width = r.width() - 28.0;
    let short = r.height() < 205.0;
    text(
        root,
        ScreenRect::new(x, r.min.y + 12.0, width, 18.0),
        tr(lang, "出發資訊", "Departure"),
        11.0,
        DIM,
        font,
    );
    text(
        root,
        ScreenRect::new(x, r.min.y + 38.0, width, if short { 40.0 } else { 56.0 }),
        &match lang {
            Language::ZhTw => format!(
                "一天 = 現實 {} 小時（1×）\n開場後，帶著物資回到避難所。",
                key.day_hours
            ),
            Language::En => format!(
                "One day = {} real {} at 1×.\nBring supplies back to your shelter.",
                key.day_hours,
                if key.day_hours == 1 { "hour" } else { "hours" }
            ),
        },
        if short { 11.0 } else { 14.0 },
        TEXT,
        font,
    );
    let kit_y = r.min.y + if short { 82.0 } else { 105.0 };
    text(
        root,
        ScreenRect::new(x, kit_y, width, r.max.y - kit_y - 12.0),
        &format!(
            "{}\n{}",
            tr(lang, "初始背包", "Starting kit"),
            supplies(role, lang, if short { " · " } else { "\n" })
        ),
        if short { 11.0 } else { 13.0 },
        TEXT,
        font,
    );
    text(
        root,
        l.notice,
        if key.available {
            tr(
                lang,
                "出發將取代目前存檔；死亡會結束本局。",
                "Departing replaces your save. Death ends this run.",
            )
        } else {
            tr(
                lang,
                "離開遊戲可儲存；死亡會結束本局。",
                "You can save and leave. Death ends this run.",
            )
        },
        11.0,
        DIM,
        font,
    );
    button(
        root,
        title.back,
        tr(lang, "上一步", "Back"),
        ButtonStyle::Quiet,
        font,
    );
    button(
        root,
        title.start,
        tr(lang, "走進萬華", "Depart"),
        ButtonStyle::Primary,
        font,
    );
}

fn render_information(root: &mut ChildSpawnerCommands, key: &RenderKey, font: &UiFont) {
    let l = title_layout(key.viewport);
    let lang = key.language;
    let rect = ScreenRect::new(
        l.frame.min.x,
        l.steps.max.y + 16.0,
        l.frame.width(),
        l.save_status.min.y - l.steps.max.y - 28.0,
    );
    panel(root, rect, SHEET);
    let listed;
    let content = if key.menu.page == TitlePage::Endings {
        listed = endings_text(&key.endings, lang);
        listed.as_str()
    } else if key.menu.page == TitlePage::About {
        tr(
            lang,
            "保衛台北 / Defend Taipei\n\n一位普通人，在萬華活下去的故事。\n原作：DefendTaipei-Lab\n原生版本：Rust + Bevy\n\n地圖資料 © OpenStreetMap contributors（ODbL）\n字型：Noto Sans CJK TC（SIL OFL）\n錄音：Free Firearm Sound Library、rubberduck（CC0）\n\n本版可探索萬華核心街區，包含避難所、\n物資生存與存檔續玩。",
            "DEFEND TAIPEI\n\nAn ordinary person's survival in Wanhua.\nOriginal: DefendTaipei-Lab\nNative edition: Rust + Bevy\n\nMap © OpenStreetMap contributors (ODbL)\nFont: Noto Sans CJK TC (SIL OFL)\nRecordings: Free Firearm Sound Library / rubberduck (CC0)\n\nThis edition covers the Wanhua core, shelter,\nsupplies, survival and saved journeys.",
        )
    } else {
        match key.menu.help_page {
            0 => tr(
                lang,
                "移動\n拖曳左側搖桿；推到底可奔跑。\n\n戰鬥\n按住「打」攻擊；槍械需要對應彈藥。\n點「蹲」降低姿態，善用牆角與掩蔽物。\n\n視角\n雙指縮放；可隨時旋轉手機。\n預設：WASD 移動、C 蹲低、左鍵攻擊。\n設定 → 遊戲 → 操作可改按鍵與按鈕大小。",
                "MOVE\nDrag the left pad. Full deflection runs.\n\nFIGHT\nHold Attack. Guns need matching ammunition.\nTap Crouch and use corners and cover.\n\nCAMERA\nPinch to zoom; rotate your phone freely.\nDefaults: WASD move, C crouch, left mouse fire.\nSettings → Game → Controls: keys and button size.",
            ),
            1 => tr(
                lang,
                "搜刮\n接近物資箱、倒下的敵人或門，點「互動」。\n\n照顧自己\n從「背包」裝備、飲食、包紮或睡眠。\n加速時間時，附近的危險會讓你停下。\n\n避難所\n把食物、水與藥品存入共同存糧。\n清晨六點結算；記得留夠大家的份。",
                "SCAVENGE\nApproach a box, fallen enemy or door; tap Interact.\n\nLOOK AFTER YOURSELF\nOpen Bag to equip, eat, drink, treat wounds or sleep.\nNearby danger cancels accelerated time.\n\nSHELTER\nDeposit food, water and medicine in shared stock.\nDaily needs settle at 06:00. Leave enough for everyone.",
            ),
            _ => tr(
                lang,
                "儲存\n遊戲會定期自動儲存。\n面板裡也有「儲存」按鈕。\n\n離開與繼續\n暫停後選「儲存並返回主選單」。\n下次從「繼續遊戲」回到原來的位置。\n\n一段人生\n開始新局會取代舊存檔。\n死亡即結束本局，沒有讀檔復活。",
                "SAVE\nYour run is saved automatically at intervals.\nPanels also have a manual Save button.\n\nLEAVE AND RETURN\nPause, then choose Save and return to menu.\nContinue resumes your saved position and supplies.\n\nONE LIFE\nA new run replaces the previous save.\nDeath ends the run; it cannot be reloaded.",
            ),
        }
    };
    let font_size = if key.viewport.y < 500.0 {
        11.0
    } else if key.viewport.y < 700.0 {
        12.0
    } else {
        15.0
    };
    if key.viewport.y < 500.0 {
        let sections: Vec<_> = content.split("\n\n").collect();
        let columns: Vec<String> = if key.menu.page == TitlePage::About {
            vec![sections[..2].join("\n"), sections[2..].join("\n")]
        } else {
            sections.iter().map(|s| (*s).to_owned()).collect()
        };
        let gap = 20.0;
        let column_width =
            (rect.width() - 32.0 - gap * (columns.len() - 1) as f32) / columns.len() as f32;
        for (index, content) in columns.iter().enumerate() {
            text(
                root,
                ScreenRect::new(
                    rect.min.x + 16.0 + index as f32 * (column_width + gap),
                    rect.min.y + 12.0,
                    column_width,
                    rect.height() - 24.0,
                ),
                content,
                font_size,
                TEXT,
                font,
            );
        }
    } else {
        text(
            root,
            ScreenRect::new(
                rect.min.x + 16.0,
                rect.min.y + 14.0,
                rect.width() - 32.0,
                rect.height() - 28.0,
            ),
            content,
            font_size,
            TEXT,
            font,
        );
    }
    button(
        root,
        l.back,
        if key.menu.page == TitlePage::Controls && key.menu.help_page > 0 {
            tr(lang, "上一頁", "Previous")
        } else {
            tr(lang, "返回", "Back")
        },
        ButtonStyle::Quiet,
        font,
    );
    button(
        root,
        l.start,
        if key.menu.page == TitlePage::Controls && key.menu.help_page < 2 {
            tr(lang, "下一頁", "Next")
        } else {
            tr(lang, "返回主選單", "Back to menu")
        },
        ButtonStyle::Primary,
        font,
    );
}

/// `endingsHtml`: a reached ending by name with its earliest day (and how many times), the others by their hint.
fn endings_text(record: &crate::endings::EndingsRecord, lang: Language) -> String {
    crate::story::ENDINGS
        .iter()
        .map(|ending| match record.get(ending.id) {
            Some(got) => {
                let name = tr(lang, ending.name.0, ending.name.1);
                let when = match lang {
                    Language::ZhTw if got.n > 1 => format!("第 {} 天達成（{} 次）", got.day, got.n),
                    Language::ZhTw => format!("第 {} 天達成", got.day),
                    Language::En if got.n > 1 => {
                        format!("Reached on day {} ({} times)", got.day, got.n)
                    }
                    Language::En => format!("Reached on day {}", got.day),
                };
                format!("● {name}\n{when}")
            }
            None => format!("○ ？？？\n{}", tr(lang, ending.hint.0, ending.hint.1)),
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn identity(role: &Role, gender: Gender, lang: Language) -> String {
    format!(
        "{} · {} · {}{}",
        role.given(gender, lang),
        gender.label(lang),
        role.age_of(gender),
        tr(lang, " 歲", " years")
    )
}

fn supplies(role: &Role, lang: Language, separator: &str) -> String {
    role.inv
        .iter()
        .map(|(id, count)| {
            format!(
                "{} ×{}",
                item(id).map_or(*id, |item| item.name(lang)),
                count
            )
        })
        .collect::<Vec<_>>()
        .join(separator)
}

fn role_short(role: &Role, lang: Language) -> &'static str {
    match role.id {
        "tech" => tr(lang, "水電師傅", "Technician"),
        "jp" => tr(lang, "日籍駐在員", "Expat engineer"),
        "courier" => tr(lang, "外送員", "Courier"),
        "reservist" => tr(lang, "退伍義務役", "Reservist"),
        "chef" => tr(lang, "夜市攤販", "Vendor"),
        "doctor" => tr(lang, "外科醫師", "Surgeon"),
        "mechanic" => tr(lang, "機車行老闆", "Mechanic"),
        "reporter" => tr(lang, "新聞記者", "Reporter"),
        "coach" => tr(lang, "健身教練", "Coach"),
        "pharmacist" => tr(lang, "社區藥師", "Pharmacist"),
        "droneop" => tr(lang, "無人機飛手", "Drone pilot"),
        "mountaineer" => tr(lang, "山岳嚮導", "Mountain guide"),
        _ => role.name(lang),
    }
}

fn portrait_node(
    root: &mut ChildSpawnerCommands,
    assets: &TitleAssets,
    role: usize,
    gender: Gender,
    rect: ScreenRect,
) {
    if let Some((_, _, image)) = assets
        .portraits
        .iter()
        .find(|(i, g, _)| *i == role && *g == gender)
    {
        root.spawn((node(rect), ImageNode::new(image.clone())));
    }
}

fn languages(
    root: &mut ChildSpawnerCommands,
    zh: ScreenRect,
    en: ScreenRect,
    lang: Language,
    font: &UiFont,
) {
    button(
        root,
        zh,
        "繁中",
        if lang == Language::ZhTw {
            ButtonStyle::Selected
        } else {
            ButtonStyle::Quiet
        },
        font,
    );
    button(
        root,
        en,
        "EN",
        if lang == Language::En {
            ButtonStyle::Selected
        } else {
            ButtonStyle::Quiet
        },
        font,
    );
}

#[derive(Clone, Copy)]
enum ButtonStyle {
    /// The one thing to press: signal red.
    Primary,
    /// The other way forward, beside a primary.
    Strong,
    Quiet,
    Selected,
    Disabled,
}

fn button(
    root: &mut ChildSpawnerCommands,
    rect: ScreenRect,
    label: &str,
    style: ButtonStyle,
    font: &UiFont,
) {
    let (bg, fg) = match style {
        ButtonStyle::Primary => (SIGNAL, TEXT),
        ButtonStyle::Strong => (CHOSEN, TEXT),
        ButtonStyle::Selected => (CHOSEN, TEXT),
        ButtonStyle::Quiet => (RAISED, TEXT),
        ButtonStyle::Disabled => (SUNK, OFF),
    };
    panel(root, rect, bg);
    text_center(
        root,
        ScreenRect::new(
            rect.min.x + 5.0,
            rect.min.y + 3.0,
            rect.width() - 10.0,
            rect.height() - 6.0,
        ),
        label,
        button_font(rect.height()),
        fg,
        font,
    );
}

/// A flat surface: no outline.
fn panel(root: &mut ChildSpawnerCommands, rect: ScreenRect, background: Color) {
    root.spawn((
        Node {
            border_radius: BorderRadius::all(px(RADIUS)),
            ..node(rect)
        },
        BackgroundColor(background),
    ));
}

/// The occupied-zone mark under the title: red letters in a red frame.
fn stamp(root: &mut ChildSpawnerCommands, at: Vec2, label: &str, font: &UiFont) {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(at.x),
            top: px(at.y),
            padding: UiRect::axes(px(8.0), px(2.0)),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(2.0)),
            ..default()
        },
        BorderColor::all(SIGNAL),
        // its own ground: the picture behind it may be a red roof
        BackgroundColor(INK),
    ))
    .with_children(|stamp| {
        stamp.spawn((
            Text::new(label),
            TextFont::from_font_size(FontSize::Px(13.0)).with_font(font.0.clone()),
            TextColor(SIGNAL),
        ));
    });
}

/// The game picture behind every page, cropped to cover the screen, under
/// washes that keep the type readable: light on the home page, heavy on the
/// pages of text and cards.
fn backdrop(root: &mut ChildSpawnerCommands, key: &RenderKey, assets: &TitleAssets) {
    let full = node(ScreenRect::new(0.0, 0.0, key.viewport.x, key.viewport.y));
    let Some((picture, size)) = &assets.backdrop else {
        return;
    };
    let focus = BACKDROPS.get(TITLE).map_or(Vec2::splat(0.5), |b| b.focus);
    root.spawn((
        full.clone(),
        ImageNode {
            image: picture.clone(),
            rect: Some(cover_rect(*size, key.viewport, focus)),
            ..default()
        },
    ));
    let ink = |stops: &[(f32, f32)]| {
        stops
            .iter()
            .map(|(dark, at)| ColorStop::percent(INK.with_alpha(*dark), *at))
            .collect::<Vec<_>>()
    };
    if key.menu.page != TitlePage::Home {
        root.spawn((full, BackgroundColor(INK.with_alpha(0.95))));
        return;
    }
    let portrait = key.viewport.y > key.viewport.x;
    if portrait {
        // the title at the top, the buttons at the bottom, the picture between
        root.spawn((
            full.clone(),
            BackgroundGradient::from(LinearGradient::to_bottom(ink(&[
                (0.82, 0.0),
                (0.55, 24.0),
                (0.0, 46.0),
            ]))),
        ));
        root.spawn((
            full,
            BackgroundGradient::from(LinearGradient::to_top(ink(&[
                (0.94, 0.0),
                (0.78, 30.0),
                (0.0, 52.0),
            ]))),
        ));
    } else {
        // the title on the left, the menu on the right
        root.spawn((full.clone(), BackgroundColor(INK.with_alpha(0.25))));
        root.spawn((
            full.clone(),
            BackgroundGradient::from(LinearGradient::to_right(ink(&[
                (0.86, 0.0),
                (0.5, 34.0),
                (0.0, 58.0),
            ]))),
        ));
        root.spawn((
            full,
            BackgroundGradient::from(LinearGradient::to_left(ink(&[(0.8, 0.0), (0.0, 40.0)]))),
        ));
    }
}

fn line(root: &mut ChildSpawnerCommands, rect: ScreenRect, color: Color) {
    root.spawn((node(rect), BackgroundColor(color)));
}

fn text(
    root: &mut ChildSpawnerCommands,
    rect: ScreenRect,
    value: &str,
    size: f32,
    color: Color,
    font: &UiFont,
) {
    root.spawn((
        node(rect),
        Text::new(value),
        TextFont::from_font_size(FontSize::Px(size)).with_font(font.0.clone()),
        TextColor(color),
        TextLayout::justify(Justify::Left),
    ));
}

fn text_center(
    root: &mut ChildSpawnerCommands,
    rect: ScreenRect,
    value: &str,
    size: f32,
    color: Color,
    font: &UiFont,
) {
    root.spawn(Node {
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..node(rect)
    })
    .with_children(|parent| {
        parent.spawn((
            Node {
                max_width: percent(100.0),
                ..default()
            },
            Text::new(value),
            TextFont::from_font_size(FontSize::Px(size)).with_font(font.0.clone()),
            TextColor(color),
            TextLayout::justify(Justify::Center),
        ));
    });
}

fn node(rect: ScreenRect) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(rect.min.x),
        top: px(rect.min.y),
        width: px(rect.width()),
        height: px(rect.height()),
        ..default()
    }
}

fn viewport(windows: &Query<&Window, With<PrimaryWindow>>) -> Vec2 {
    windows
        .iter()
        .next()
        .map(|w| Vec2::new(w.width(), w.height()))
        .unwrap_or(Vec2::new(1280.0, 720.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::state::app::StatesPlugin;

    fn app(available: bool) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_state(GameFlow::Title)
            .init_resource::<TitleMenu>()
            .init_resource::<SelectedRole>()
            .init_resource::<Language>()
            .insert_resource(SaveStatus {
                available,
                ..default()
            })
            .add_message::<TitleAction>()
            .add_message::<StartGame>()
            .add_message::<ContinueGame>()
            .add_message::<SfxEvent>()
            .add_systems(Update, apply_actions);
        app
    }

    fn act(app: &mut App, action: TitleAction) {
        app.world_mut().write_message(action);
        app.update();
    }

    #[test]
    fn selection_and_back_never_start_or_overwrite_a_saved_run() {
        let mut app = app(true);
        act(&mut app, TitleAction::Depart);
        assert!(app.world().resource::<Messages<StartGame>>().is_empty());
        act(&mut app, TitleAction::NewGame);
        act(&mut app, TitleAction::Role(3));
        act(&mut app, TitleAction::Gender(Gender::Female));
        act(&mut app, TitleAction::Next);
        assert_eq!(
            app.world().resource::<TitleMenu>().page,
            TitlePage::Briefing
        );
        assert!(app.world().resource::<Messages<StartGame>>().is_empty());
        assert!(app.world().resource::<SaveStatus>().available);
        act(&mut app, TitleAction::Back);
        assert_eq!(
            app.world().resource::<TitleMenu>().page,
            TitlePage::Survivor
        );
        act(&mut app, TitleAction::Next);
        act(&mut app, TitleAction::Depart);
        assert_eq!(app.world().resource::<Messages<StartGame>>().len(), 1);
        assert_eq!(app.world().resource::<SelectedRole>().id, "nurse");
        assert_eq!(
            app.world().resource::<SelectedRole>().gender,
            Gender::Female
        );
    }

    #[test]
    fn continue_only_loads_an_available_save_from_home() {
        for available in [false, true] {
            let mut app = app(available);
            act(&mut app, TitleAction::Continue);
            assert_eq!(
                app.world().resource::<Messages<ContinueGame>>().is_empty(),
                !available
            );
            assert!(app.world().resource::<Messages<StartGame>>().is_empty());
            app.world_mut()
                .resource_mut::<Messages<ContinueGame>>()
                .clear();
            act(&mut app, TitleAction::NewGame);
            act(&mut app, TitleAction::Continue);
            assert!(app.world().resource::<Messages<ContinueGame>>().is_empty());
        }
    }

    #[test]
    fn pointer_uses_the_same_guarded_navigation_as_qa() {
        let viewport = Vec2::new(390.0, 844.0);
        let mut app = app(false);
        let action = hit_action(
            *app.world().resource::<TitleMenu>(),
            viewport,
            home_layout(viewport).new_game.center(),
        )
        .unwrap();
        act(&mut app, action);
        let action = hit_action(
            *app.world().resource::<TitleMenu>(),
            viewport,
            title_layout(viewport).start.center(),
        )
        .unwrap();
        act(&mut app, action);
        assert_eq!(
            app.world().resource::<TitleMenu>().page,
            TitlePage::Briefing
        );
        assert!(app.world().resource::<Messages<StartGame>>().is_empty());
    }

    #[test]
    fn survivor_pagination_cycles_eighteen_roles_across_three_pages() {
        let viewport = Vec2::new(390.0, 844.0);
        let layout = title_layout(viewport);
        let mut app = app(false);
        act(&mut app, TitleAction::NewGame);
        assert_eq!(app.world().resource::<TitleMenu>().role_page, 0);

        let next_action = hit_action(
            *app.world().resource::<TitleMenu>(),
            viewport,
            layout.page_next.center(),
        );
        assert!(matches!(next_action, Some(TitleAction::RolePage(true))));
        act(&mut app, next_action.unwrap());
        assert_eq!(app.world().resource::<TitleMenu>().role_page, 1);

        let pick_page2 = hit_action(
            *app.world().resource::<TitleMenu>(),
            viewport,
            layout.roles[1].center(),
        );
        assert!(matches!(pick_page2, Some(TitleAction::Role(7))));
        act(&mut app, pick_page2.unwrap());
        assert_eq!(app.world().resource::<SelectedRole>().id, "police");

        act(&mut app, TitleAction::RolePage(true));
        assert_eq!(app.world().resource::<TitleMenu>().role_page, 2);
        let pick_page3 = hit_action(
            *app.world().resource::<TitleMenu>(),
            viewport,
            layout.roles[5].center(),
        );
        assert!(matches!(pick_page3, Some(TitleAction::Role(17))));
        act(&mut app, pick_page3.unwrap());
        assert_eq!(app.world().resource::<SelectedRole>().id, "mountaineer");

        act(&mut app, TitleAction::Gender(Gender::Female));
        assert_eq!(app.world().resource::<SelectedRole>().id, "mountaineer");
        assert_eq!(
            app.world().resource::<SelectedRole>().gender,
            Gender::Female
        );

        act(&mut app, TitleAction::RolePage(true));
        assert_eq!(app.world().resource::<TitleMenu>().role_page, 0);
        act(&mut app, TitleAction::RolePage(false));
        assert_eq!(app.world().resource::<TitleMenu>().role_page, 2);
    }
}
