//! User-interface languages. English is the source text; Simplified Chinese is translated here.
//!
//! The language preference is saved in `ui.json` next to `update.json`, so the headless agent can read it
//! too for the tray menu. "System" follows the Windows display language: Simplified Chinese selects
//! Simplified Chinese, anything else (including Traditional Chinese, which isn't translated yet) selects English.
use gestures_engine::{AdjustInfo, ChordError, ConfigIssue, PresetInfo, Problem, TriggerInfo};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    ZhCn,
}

/// The General page's language choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LanguagePref {
    #[default]
    System,
    En,
    ZhCn,
}

/// Saved as `ui.json` next to `update.json`. Unknown fields are ignored; a missing or unreadable file
/// means the defaults.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPrefs {
    pub language: LanguagePref,
}

impl UiPrefs {
    fn path() -> PathBuf {
        gestures_engine::config_path().with_file_name("ui.json")
    }
    pub fn load() -> Self {
        Self::load_from(&Self::path())
    }
    fn load_from(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&Self::path())
    }
    fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, path)
    }
}

/// The Windows display language as an LCID. 0x0804 is Chinese (Simplified, PRC) and 0x1004 Chinese
/// (Simplified, Singapore). The Traditional Chinese LCIDs (0x0404 Taiwan, 0x0c04 Hong Kong, 0x1404 Macao)
/// and every other language select English.
pub fn from_langid(langid: u16) -> Lang {
    match langid {
        0x0804 | 0x1004 => Lang::ZhCn,
        _ => Lang::En,
    }
}
pub fn resolve(pref: LanguagePref, system_langid: u16) -> Lang {
    match pref {
        LanguagePref::System => from_langid(system_langid),
        LanguagePref::En => Lang::En,
        LanguagePref::ZhCn => Lang::ZhCn,
    }
}
pub fn system_langid() -> u16 {
    unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() }
}
/// The language to use right now, for processes that don't hold a settings model.
pub fn current_lang() -> Lang {
    resolve(UiPrefs::load().language, system_langid())
}

pub fn tr(lang: Lang, key: Key) -> &'static str {
    let (en, zh) = strings(key);
    match lang {
        Lang::En => en,
        Lang::ZhCn => zh,
    }
}

/// Picks the English or Chinese template and fills it in, so a phrase with numbers has both languages
/// side by side in the source.
macro_rules! phrase {
    ($lang:expr, $en:literal, $zh:literal $(,)?) => {
        match $lang {
            Lang::En => format!($en),
            Lang::ZhCn => format!($zh),
        }
    };
    ($lang:expr, $en:literal, $zh:literal, $($name:ident = $value:expr),+ $(,)?) => {
        match $lang {
            Lang::En => { $(let $name = $value;)+ format!($en) }
            Lang::ZhCn => { $(let $name = $value;)+ format!($zh) }
        }
    };
}

pub fn update_to_version(lang: Lang, version: &str) -> String {
    phrase!(lang, "Update to Touch {version}", "更新到 Touch {version}")
}
pub fn update_idle(lang: Lang, current: &str) -> String {
    phrase!(
        lang,
        "You have Touch {current}.",
        "当前版本为 Touch {current}。"
    )
}
pub fn update_latest(lang: Lang, current: &str) -> String {
    phrase!(
        lang,
        "Touch {current} is the latest version.",
        "Touch {current} 已是最新版本。"
    )
}
pub fn update_available(lang: Lang, version: &str, current: &str) -> String {
    phrase!(
        lang,
        "Touch {version} is available. You have {current}.",
        "Touch {version} 已发布，当前版本为 {current}。"
    )
}
pub fn update_installing(lang: Lang, version: &str) -> String {
    phrase!(
        lang,
        "Downloading Touch {version}…",
        "正在下载 Touch {version}…"
    )
}
pub fn quarter_turn_hint(lang: Lang, steps: f64) -> String {
    phrase!(
        lang,
        "About {steps:.0} steps per quarter turn",
        "每转动四分之一圈约 {steps:.0} 步",
    )
}
pub fn percent_hint(lang: Lang, percent: f64) -> String {
    phrase!(
        lang,
        "About {percent:.0} % per finger-width (10 mm)",
        "每指宽（10 mm）约 {percent:.0}%",
    )
}
pub fn steps_hint(lang: Lang, steps: f64) -> String {
    phrase!(
        lang,
        "About {steps:.1} steps per finger-width (10 mm)",
        "每指宽（10 mm）约 {steps:.1} 步",
    )
}
/// `mm` and `degrees` are the engine's unit names; `degrees` is the only one that is a word.
pub fn unit_label(lang: Lang, unit: &'static str) -> &'static str {
    match (lang, unit) {
        (Lang::ZhCn, "degrees") => "度",
        _ => unit,
    }
}
/// The readout beside the step slider: `0.67 mm / 1 %`, `12.00 degrees / step`.
pub fn step_readout(lang: Lang, step: f64, unit: &'static str, percent: bool) -> String {
    match (lang, percent) {
        (Lang::En, true) => format!("{step:.2} {unit} / 1 %"),
        (Lang::En, false) => format!("{step:.2} {unit} / step"),
        (Lang::ZhCn, true) => format!("{step:.2} {unit} / 1%"),
        (Lang::ZhCn, false) => format!("{step:.2} {unit} / 步"),
    }
}

/// Translations of the engine catalogue, keyed by the stable ids the config file uses.
struct TriggerZh {
    id: &'static str,
    label: &'static str,
    description: &'static str,
}
const TRIGGERS_ZH: &[TriggerZh] = &[
    TriggerZh {
        id: "edge_left",
        label: "左边缘",
        description: "上下滑动；向上增大",
    },
    TriggerZh {
        id: "edge_right",
        label: "右边缘",
        description: "上下滑动；向上增大",
    },
    TriggerZh {
        id: "edge_top",
        label: "上边缘",
        description: "左右滑动；向右增大",
    },
    TriggerZh {
        id: "edge_bottom",
        label: "下边缘",
        description: "左右滑动；向右增大",
    },
    TriggerZh {
        id: "corner_top_left",
        label: "左上角",
        description: "按住不动 450 ms",
    },
    TriggerZh {
        id: "corner_top_right",
        label: "右上角",
        description: "按住不动 450 ms",
    },
    TriggerZh {
        id: "corner_bottom_left",
        label: "左下角",
        description: "按住不动 450 ms",
    },
    TriggerZh {
        id: "corner_bottom_right",
        label: "右下角",
        description: "按住不动 450 ms",
    },
    TriggerZh {
        id: "swipe3_up",
        label: "向上滑动",
        description: "三指移动 12 mm",
    },
    TriggerZh {
        id: "swipe3_down",
        label: "向下滑动",
        description: "三指移动 12 mm",
    },
    TriggerZh {
        id: "swipe3_left",
        label: "向左滑动",
        description: "三指移动 12 mm",
    },
    TriggerZh {
        id: "swipe3_right",
        label: "向右滑动",
        description: "三指移动 12 mm",
    },
    TriggerZh {
        id: "tap3",
        label: "轻点",
        description: "250 ms 内抬起，且移动不超过 2 mm",
    },
    TriggerZh {
        id: "swipe4_up",
        label: "向上滑动",
        description: "四指移动 12 mm",
    },
    TriggerZh {
        id: "swipe4_down",
        label: "向下滑动",
        description: "四指移动 12 mm",
    },
    TriggerZh {
        id: "swipe4_left",
        label: "向左滑动",
        description: "四指移动 12 mm",
    },
    TriggerZh {
        id: "swipe4_right",
        label: "向右滑动",
        description: "四指移动 12 mm",
    },
    TriggerZh {
        id: "tap4",
        label: "轻点",
        description: "250 ms 内抬起，且移动不超过 2 mm",
    },
    TriggerZh {
        id: "twist4",
        label: "旋转（旋钮）",
        description: "旋转；顺时针增大",
    },
    TriggerZh {
        id: "pinch5_in",
        label: "捏合",
        description: "平均半径缩小 31.5% 且达 7.2 mm",
    },
    TriggerZh {
        id: "pinch5_out",
        label: "张开",
        description: "平均半径扩大 46% 且达 7.2 mm",
    },
    TriggerZh {
        id: "twist5_cw",
        label: "顺时针旋转",
        description: "旋转 25 度",
    },
    TriggerZh {
        id: "twist5_ccw",
        label: "逆时针旋转",
        description: "旋转 25 度",
    },
];
const TRIGGER_GROUPS_ZH: &[(&str, &str)] = &[
    ("Edges", "边缘"),
    ("Corners", "角落"),
    ("3 fingers", "三指"),
    ("4 fingers", "四指"),
    ("5 fingers", "五指"),
];
const PRESETS_ZH: &[(&str, &str)] = &[
    ("task_view", "任务视图"),
    ("show_desktop", "显示桌面"),
    ("desktop_left", "上一个桌面"),
    ("desktop_right", "下一个桌面"),
    ("new_desktop", "新建桌面"),
    ("alt_tab", "切换窗口"),
    ("close_window", "关闭窗口"),
    ("minimize", "最小化"),
    ("maximize", "最大化"),
    ("snap_left", "贴靠到左侧"),
    ("snap_right", "贴靠到右侧"),
    ("close_tab", "关闭标签页"),
    ("reopen_tab", "重新打开标签页"),
    ("next_tab", "下一个标签页"),
    ("prev_tab", "上一个标签页"),
    ("back", "后退"),
    ("forward", "前进"),
    ("refresh", "刷新"),
    ("copy", "复制"),
    ("paste", "粘贴"),
    ("undo", "撤销"),
    ("redo", "重做"),
    ("search", "搜索"),
    ("notifications", "通知"),
    ("quick_settings", "快速设置"),
    ("screenshot", "截图"),
    ("lock", "锁定"),
    ("file_explorer", "文件资源管理器"),
    ("play_pause", "播放 / 暂停"),
    ("next_track", "下一曲"),
    ("prev_track", "上一曲"),
    ("mute", "静音"),
    ("volume_up", "音量加"),
    ("volume_down", "音量减"),
];
const PRESET_GROUPS_ZH: &[(&str, &str)] = &[
    ("Windows", "Windows"),
    ("Tabs", "标签页"),
    ("Navigation", "导航"),
    ("Editing", "编辑"),
    ("Media", "媒体"),
];
const ADJUST_ZH: &[(&str, &str)] = &[
    ("volume", "音量"),
    ("brightness", "亮度"),
    ("seek", "快进 / 快退"),
    ("scroll_h", "横向滚动"),
    ("scroll_v", "纵向滚动"),
    ("zoom", "缩放"),
    ("tabs", "标签页"),
    ("desktops", "桌面"),
    ("custom", "自定义按键"),
];

fn zh_trigger(id: &str) -> Option<&'static TriggerZh> {
    TRIGGERS_ZH.iter().find(|t| t.id == id)
}
fn zh_lookup<'a>(table: &'a [(&'a str, &'a str)], id: &str) -> Option<&'a str> {
    table
        .iter()
        .find(|(key, _)| *key == id)
        .map(|(_, value)| *value)
}
fn zh_adjust(target: &str) -> Option<&'static str> {
    zh_lookup(ADJUST_ZH, target)
}

/// A trigger's label or description by its config id, for messages that name a binding.
pub fn trigger_label_by_id(lang: Lang, id: &str) -> &str {
    match lang {
        Lang::En => gestures_engine::triggers()
            .iter()
            .find(|t| t.id == id)
            .map_or(id, |t| t.label),
        Lang::ZhCn => zh_trigger(id).map_or(id, |t| t.label),
    }
}
pub fn trigger_label(lang: Lang, t: &TriggerInfo) -> &'static str {
    match lang {
        Lang::En => t.label,
        Lang::ZhCn => zh_trigger(t.id).map_or(t.label, |t| t.label),
    }
}
pub fn trigger_description(lang: Lang, t: &TriggerInfo) -> &'static str {
    match lang {
        Lang::En => t.description,
        Lang::ZhCn => zh_trigger(t.id).map_or(t.description, |t| t.description),
    }
}
pub fn trigger_group(lang: Lang, group: &'static str) -> &'static str {
    match lang {
        Lang::En => group,
        Lang::ZhCn => zh_lookup(TRIGGER_GROUPS_ZH, group).unwrap_or(group),
    }
}
pub fn preset_label(lang: Lang, p: &PresetInfo) -> &'static str {
    match lang {
        Lang::En => p.label,
        Lang::ZhCn => zh_lookup(PRESETS_ZH, p.name).unwrap_or(p.label),
    }
}
pub fn preset_group(lang: Lang, group: &'static str) -> &'static str {
    match lang {
        Lang::En => group,
        Lang::ZhCn => zh_lookup(PRESET_GROUPS_ZH, group).unwrap_or(group),
    }
}
pub fn adjust_label(lang: Lang, info: &AdjustInfo) -> &'static str {
    match lang {
        Lang::En => info.label,
        Lang::ZhCn => zh_adjust(info.target).unwrap_or(info.label),
    }
}

/// The body of the card that warns about a Windows gesture that would also run. The English text keeps
/// the engine's `Conflict::message`; Chinese is chosen by `trigger_prefix`.
pub fn conflict_body(lang: Lang, prefix: &str, english: &str) -> String {
    match lang {
        Lang::En => format!("{english}. Otherwise, both actions may run."),
        Lang::ZhCn => match prefix {
            "swipe3" => "Windows 的三指滑动已开启。请在触控板设置里将其设为「无」，否则两个操作可能同时执行。"
                .to_owned(),
            "tap3" => "Windows 的三指轻点已开启。请在触控板设置里将其设为「无」，否则两个操作可能同时执行。"
                .to_owned(),
            "swipe4" => "Windows 的四指滑动已开启。请在触控板设置里将其设为「无」，否则两个操作可能同时执行。"
                .to_owned(),
            "tap4" => "Windows 的四指轻点已开启。请在触控板设置里将其设为「无」，否则两个操作可能同时执行。"
                .to_owned(),
            _ => format!("{english}。否则两个操作可能同时执行。"),
        },
    }
}

/// Why a setting or an action failed. The text is built when it's shown, so a warning in one language
/// translates when the user switches to the other.
#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    Problems(Vec<Problem>),
    Config(ConfigIssue),
    SaveConfig(String),
    SaveUpdateSetting(String),
    SaveLanguage(String),
    Autostart(String),
    Action(String),
}

impl Failure {
    pub fn text(&self, lang: Lang) -> String {
        match self {
            Self::Problems(problems) => match lang {
                Lang::En => problems
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(" · "),
                Lang::ZhCn => problems
                    .iter()
                    .map(problem_zh)
                    .collect::<Vec<_>>()
                    .join(" · "),
            },
            Self::Config(issue) => config_issue_text(lang, issue),
            Self::SaveConfig(detail) => phrase!(
                lang,
                "Couldn't save settings: {detail}",
                "无法保存设置：{detail}",
            ),
            Self::SaveUpdateSetting(detail) => phrase!(
                lang,
                "Couldn't save the update setting: {detail}",
                "无法保存更新设置：{detail}",
            ),
            Self::SaveLanguage(detail) => phrase!(
                lang,
                "Couldn't save the language setting: {detail}",
                "无法保存语言设置：{detail}",
            ),
            Self::Autostart(detail) | Self::Action(detail) => detail.clone(),
        }
    }
}

fn chord_error_zh(error: &ChordError, chord: &str) -> String {
    match error {
        ChordError::Invalid => format!("无效的按键组合：{chord}"),
        ChordError::Modifier => format!("修饰键位置错误：{chord}"),
        ChordError::TrailingKey => format!("只允许一个非修饰键：{chord}"),
        ChordError::UnknownKey(key) => format!("未知按键：{key}"),
    }
}
fn problem_zh(p: &Problem) -> String {
    match p {
        Problem::UnsupportedVersion => "不支持的配置版本".into(),
        Problem::NotPositive("edge_width_mm") => "边缘宽度必须为正数".into(),
        Problem::NotPositive("swipe_distance_mm") => "滑动距离必须为正数".into(),
        Problem::NotPositive(name) => format!("{name} 必须为正数"),
        Problem::UnknownTrigger(id) => format!("未知的手势：{id}"),
        Problem::WrongActionKind(id) => format!(
            "{}：动作类型不适用于该手势",
            trigger_label_by_id(Lang::ZhCn, id)
        ),
        Problem::UnknownPreset { trigger, preset } => format!(
            "{}：未知的预设动作 {preset}",
            trigger_label_by_id(Lang::ZhCn, trigger)
        ),
        Problem::StepNotPositive(id) => {
            format!("{}：步长必须为正数", trigger_label_by_id(Lang::ZhCn, id))
        }
        Problem::EmptyLaunchPath(id) => {
            format!("{}：启动路径为空", trigger_label_by_id(Lang::ZhCn, id))
        }
        Problem::EmptyUrl(id) => format!("{}：网址为空", trigger_label_by_id(Lang::ZhCn, id)),
        Problem::Chord {
            trigger,
            chord,
            error,
        } => format!(
            "{}：{}",
            trigger_label_by_id(Lang::ZhCn, trigger),
            chord_error_zh(error, chord)
        ),
    }
}
fn config_issue_text(lang: Lang, issue: &ConfigIssue) -> String {
    match (lang, issue) {
        (Lang::En, issue) => issue.to_string(),
        (
            Lang::ZhCn,
            ConfigIssue::Invalid {
                problems,
                parse_error,
                backup_failed,
            },
        ) => {
            let reason = match parse_error {
                Some(e) => format!("无法解析 JSON：{e}"),
                None => problems
                    .iter()
                    .map(problem_zh)
                    .collect::<Vec<_>>()
                    .join("；"),
            };
            let rename = backup_failed
                .as_ref()
                .map(|e| format!("；备份失败：{e}"))
                .unwrap_or_default();
            format!("配置无效：{reason}{rename}")
        }
        (Lang::ZhCn, ConfigIssue::Unreadable(e)) => format!("无法读取配置：{e}"),
    }
}

/// The text of an update failure in `lang`. `update::UpdateError` displays it in English.
pub fn update_error(lang: Lang, error: &crate::update::UpdateError) -> String {
    use crate::update::{ConnectStep, UpdateError};
    match error {
        UpdateError::UpToDate => {
            phrase!(lang, "Touch is already up to date.", "Touch 已是最新版本。")
        }
        UpdateError::Check(detail) => phrase!(
            lang,
            "Couldn't check for updates: {detail}",
            "无法检查更新：{detail}",
        ),
        UpdateError::ParseRelease(detail) => phrase!(
            lang,
            "Couldn't read the release from GitHub: {detail}",
            "无法读取 GitHub 上的发布信息：{detail}",
        ),
        UpdateError::NoVersion => phrase!(
            lang,
            "The release from GitHub has no version.",
            "GitHub 上的发布信息缺少版本号。"
        ),
        UpdateError::MissingAsset { tag, name, page } => phrase!(
            lang,
            "Release {tag} has no file named {name}. Download it from {page}.",
            "发布 {tag} 中没有名为 {name} 的文件。请从 {page} 下载。",
        ),
        UpdateError::NotHttps => phrase!(
            lang,
            "Only https downloads are allowed.",
            "只允许通过 https 下载。"
        ),
        UpdateError::Connect { step, detail } => {
            let en = match step {
                ConnectStep::Open => "Opening a connection",
                ConnectStep::Connect => "Connecting",
                ConnectStep::Request => "Creating the request",
            };
            let zh = match step {
                ConnectStep::Open => "打开连接",
                ConnectStep::Connect => "建立连接",
                ConnectStep::Request => "创建请求",
            };
            phrase!(lang, "{en} failed: {detail}", "{zh}失败：{detail}")
        }
        UpdateError::Http(status) => phrase!(
            lang,
            "GitHub returned HTTP {status}.",
            "GitHub 返回了 HTTP {status}。",
        ),
        UpdateError::Download(detail) => {
            phrase!(lang, "The download failed: {detail}", "下载失败：{detail}",)
        }
        UpdateError::NoChecksum { asset } => phrase!(
            lang,
            "SHA256SUMS.txt has no checksum for {asset}. Nothing was changed.",
            "SHA256SUMS.txt 中没有 {asset} 的校验值。未做任何更改。",
        ),
        UpdateError::ChecksumMismatch { asset } => phrase!(
            lang,
            "{asset} doesn't match its checksum. Nothing was changed.",
            "{asset} 与校验值不匹配。未做任何更改。",
        ),
        UpdateError::Save(detail) => phrase!(
            lang,
            "Couldn't save the update: {detail}",
            "无法保存更新：{detail}",
        ),
        UpdateError::Start(detail) => phrase!(
            lang,
            "Couldn't start the update: {detail}",
            "无法启动更新：{detail}",
        ),
        UpdateError::Detail(detail) => detail.clone(),
    }
}

macro_rules! keys {
    ($($name:ident => ($en:literal, $zh:literal $(,)?)),* $(,)?) => {
        /// One entry per distinct piece of fixed interface text.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Key {
            $($name,)*
        }
        fn strings(key: Key) -> (&'static str, &'static str) {
            match key {
                $(Key::$name => ($en, $zh)),*
            }
        }
        #[cfg(test)]
        impl Key {
            pub const ALL: &'static [Key] = &[$(Key::$name),*];
        }
    };
}

keys! {
    GeneralSettings => ("General settings", "常规设置"),
    GeneralSettingsUpdate => ("General settings · Update available", "常规设置 · 有可用更新"),
    General => ("General", "常规"),
    GeneralTagline => ("Make your touchpad feel like yours.", "让你的触控板更合手。"),
    EnableGestures => ("Enable gestures", "启用触控手势"),
    EnableGesturesDesc => ("Pause or resume all Touch gestures.", "暂停或恢复 Touch 的全部手势。"),
    Drag3 => ("Three-finger drag", "三指拖动"),
    Drag3Desc => (
        "Replaces three-finger swipes and tap with dragging.",
        "用拖动代替三指滑动和轻点。",
    ),
    FreezeCursor => ("Keep pointer still", "保持指针不动"),
    FreezeCursorDesc => ("Freeze the pointer during edge slides.", "边缘滑动期间冻结指针。"),
    EdgeWidth => ("Edge width", "边缘宽度"),
    EdgeWidthDesc => ("Width of the active zone along each edge.", "沿每条边缘的响应区域宽度。"),
    SwipeDistance => ("Swipe distance", "滑动距离"),
    SwipeDistanceDesc => ("Distance before a swipe is recognised.", "滑动多远后识别为滑动。"),
    StartWithWindows => ("Start with Windows", "开机启动"),
    StartWithWindowsDesc => (
        "Keep Touch available in the notification area.",
        "让 Touch 常驻通知区域。",
    ),
    CheckUpdates => ("Check for updates automatically", "自动检查更新"),
    CheckUpdatesDesc => (
        "Once a day, and never on a metered connection.",
        "每天检查一次，绝不使用按流量计费的连接。",
    ),
    Language => ("Language", "语言"),
    LanguageDesc => (
        "Used by the settings window and the tray menu.",
        "用于设置窗口和托盘菜单。",
    ),
    FollowSystemLanguage => ("Follow system language", "跟随系统语言"),
    RestoreDefaults => ("Restore defaults", "恢复默认"),
    RestoreDefaultsDesc => ("Reset all gestures and preferences.", "重置全部手势和偏好设置。"),
    ResetToDefaults => ("Reset to defaults", "恢复默认设置"),
    Configuration => ("Configuration", "配置"),
    ConfigurationDesc => ("Your bindings are saved locally as JSON.", "绑定以 JSON 格式保存在本地。"),
    OpenFolder => ("Open folder", "打开文件夹"),
    DisabledByDrag => (
        "Disabled while three-finger drag is on.",
        "开启三指拖动时不可用。",
    ),
    ConflictTitle => ("Windows gestures overlap", "与 Windows 手势重叠"),
    OpenTouchpadSettings => ("Open touchpad settings", "打开触控板设置"),
    Action => ("Action", "动作"),
    TestAction => ("Test action", "测试动作"),
    NotAssigned => ("Not assigned", "未分配"),
    AdjustAction => ("Adjust action", "调节动作"),
    StepDistance => ("Step distance", "步长"),
    ReverseDirection => ("Reverse direction", "反转方向"),
    ReverseDirectionDesc => ("Swap increase and decrease.", "交换增大和减小的方向。"),
    IncreaseChord => ("Increase chord", "增大按键组合"),
    DecreaseChord => ("Decrease chord", "减小按键组合"),
    CustomKeys => ("Custom keys", "自定义按键"),
    LaunchApp => ("Launch app", "启动应用"),
    OpenUrl => ("Open URL", "打开网址"),
    PressKeys => (
        "Press a key combination… (Esc cancels)",
        "请按下按键组合…（按 Esc 取消）",
    ),
    RecordShortcut => ("Record shortcut", "录制快捷键"),
    IncludeWin => (
        "Include Win key (for shortcuts Windows intercepts)",
        "包含 Win 键（用于被 Windows 拦截的快捷键）",
    ),
    ChooseApp => ("Choose application or document…", "选择应用或文档…"),
    Choose => ("Choose", "选择"),
    GesturesEnabled => ("Gestures enabled", "手势已启用"),
    GesturesPaused => ("Gestures paused", "手势已暂停"),
    ChangesSaved => ("Changes save automatically", "更改会自动保存"),
    Updates => ("Updates", "更新"),
    UpdateAvailable => ("Update available", "有可用更新"),
    CheckingForUpdates => ("Checking for updates…", "正在检查更新…"),
    WhatsNew => ("What's new", "更新内容"),
    UpdateAndRestart => ("Update and restart", "更新并重启"),
    Download => ("Download", "下载"),
    CheckNow => ("Check now", "立即检查"),
    TraySettings => ("Settings", "设置"),
    TrayPauseGestures => ("Pause gestures", "暂停手势"),
    TrayQuit => ("Quit", "退出"),
}

#[cfg(test)]
mod tests {
    use super::*;
    use gestures_engine::{adjust_targets, presets, triggers};
    use std::collections::BTreeSet;

    fn names<'a>(table: &[(&'a str, &'a str)]) -> BTreeSet<&'a str> {
        table.iter().map(|(key, _)| *key).collect()
    }

    #[test]
    fn system_language_follows_simplified_chinese_only() {
        for langid in [0x0804, 0x1004] {
            assert_eq!(from_langid(langid), Lang::ZhCn, "{langid:#06x}");
            assert_eq!(resolve(LanguagePref::System, langid), Lang::ZhCn);
        }
        // Traditional Chinese (Taiwan, Hong Kong, Macao) and other languages fall back to English.
        for langid in [
            0x0404, 0x0c04, 0x1404, 0x0409, 0x0809, 0x0411, 0x0407, 0x0000,
        ] {
            assert_eq!(from_langid(langid), Lang::En, "{langid:#06x}");
            assert_eq!(resolve(LanguagePref::System, langid), Lang::En);
        }
        assert_eq!(resolve(LanguagePref::En, 0x0804), Lang::En);
        assert_eq!(resolve(LanguagePref::ZhCn, 0x0409), Lang::ZhCn);
    }

    #[test]
    fn language_preference_serde() {
        let values = [
            (LanguagePref::System, "\"system\""),
            (LanguagePref::En, "\"en\""),
            (LanguagePref::ZhCn, "\"zh-cn\""),
        ];
        for (pref, json) in values {
            assert_eq!(serde_json::to_string(&pref).unwrap(), json);
            assert_eq!(serde_json::from_str::<LanguagePref>(json).unwrap(), pref);
        }
        assert_eq!(
            serde_json::from_str::<UiPrefs>("{}").unwrap(),
            UiPrefs::default()
        );
        // An unknown language is rejected as a whole, so a file written by a newer version falls back to
        // the defaults rather than to a guess.
        assert!(serde_json::from_str::<UiPrefs>(r#"{"language":"fr"}"#).is_err());
        let prefs: UiPrefs = serde_json::from_str(r#"{"language":"zh-cn","future":true}"#).unwrap();
        assert_eq!(prefs.language, LanguagePref::ZhCn);
        assert_eq!(
            serde_json::from_str::<UiPrefs>(&serde_json::to_string(&prefs).unwrap()).unwrap(),
            prefs
        );
    }

    #[test]
    fn ui_prefs_file() {
        let dir = std::env::temp_dir().join(format!("touch-ui-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("ui.json");
        assert_eq!(UiPrefs::load_from(&path), UiPrefs::default());
        let prefs = UiPrefs {
            language: LanguagePref::ZhCn,
        };
        prefs.save_to(&path).unwrap();
        assert_eq!(UiPrefs::load_from(&path), prefs);
        assert!(!dir.join("ui.json.tmp").exists());
        std::fs::write(&path, "{broken").unwrap();
        assert_eq!(UiPrefs::load_from(&path), UiPrefs::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_key_has_both_languages() {
        for &key in Key::ALL {
            let (en, zh) = strings(key);
            assert!(!en.trim().is_empty(), "{key:?}");
            assert!(!zh.trim().is_empty(), "{key:?}");
            assert_eq!(tr(Lang::En, key), en);
            assert_eq!(tr(Lang::ZhCn, key), zh);
        }
    }

    #[test]
    fn every_catalogue_entry_has_a_chinese_label() {
        for t in triggers() {
            assert!(!trigger_label(Lang::ZhCn, t).trim().is_empty(), "{}", t.id);
            assert!(
                !trigger_description(Lang::ZhCn, t).trim().is_empty(),
                "{}",
                t.id
            );
            assert_eq!(trigger_label(Lang::En, t), t.label);
            assert_eq!(trigger_description(Lang::En, t), t.description);
        }
        let trigger_ids: BTreeSet<&str> = triggers().iter().map(|t| t.id).collect();
        let zh_ids: BTreeSet<&str> = TRIGGERS_ZH.iter().map(|t| t.id).collect();
        assert_eq!(trigger_ids, zh_ids);
        for t in TRIGGERS_ZH {
            assert!(!t.label.trim().is_empty(), "{}", t.id);
            assert!(!t.description.trim().is_empty(), "{}", t.id);
        }
        for p in presets() {
            assert!(!preset_label(Lang::ZhCn, p).trim().is_empty(), "{}", p.name);
            assert_eq!(preset_label(Lang::En, p), p.label);
        }
        let preset_names: BTreeSet<&str> = presets().iter().map(|p| p.name).collect();
        assert_eq!(preset_names, names(PRESETS_ZH));
        for info in adjust_targets() {
            assert!(
                !adjust_label(Lang::ZhCn, info).trim().is_empty(),
                "{}",
                info.target
            );
            assert_eq!(adjust_label(Lang::En, info), info.label);
        }
        let targets: BTreeSet<&str> = adjust_targets().iter().map(|i| i.target).collect();
        assert_eq!(targets, names(ADJUST_ZH));
        let trigger_groups: BTreeSet<&str> = triggers().iter().map(|t| t.group).collect();
        assert_eq!(trigger_groups, names(TRIGGER_GROUPS_ZH));
        let preset_groups: BTreeSet<&str> = presets().iter().map(|p| p.group).collect();
        assert_eq!(preset_groups, names(PRESET_GROUPS_ZH));
        for group in trigger_groups {
            assert_eq!(trigger_group(Lang::En, group), group);
            assert!(!trigger_group(Lang::ZhCn, group).trim().is_empty());
        }
        for group in preset_groups {
            assert_eq!(preset_group(Lang::En, group), group);
            assert!(!preset_group(Lang::ZhCn, group).trim().is_empty());
        }
        assert_eq!(trigger_label_by_id(Lang::En, "edge_left"), "Left edge");
        assert_eq!(trigger_label_by_id(Lang::ZhCn, "edge_left"), "左边缘");
        assert_eq!(
            trigger_label_by_id(Lang::ZhCn, "future_trigger"),
            "future_trigger"
        );
    }

    #[test]
    fn conflict_body_keeps_english_and_translates_known_prefixes() {
        let english = "Windows' 3-finger swipes are on; set them to Nothing in Touchpad settings";
        assert_eq!(
            conflict_body(Lang::En, "swipe3", english),
            format!("{english}. Otherwise, both actions may run.")
        );
        for prefix in ["swipe3", "tap3", "swipe4", "tap4"] {
            let zh = conflict_body(Lang::ZhCn, prefix, english);
            assert!(zh.contains("Windows"), "{prefix}: {zh}");
            assert!(!zh.starts_with("Windows'"), "{prefix}: {zh}");
            assert!(zh.ends_with("否则两个操作可能同时执行。"), "{prefix}: {zh}");
        }
        assert_eq!(
            conflict_body(Lang::ZhCn, "future", english),
            format!("{english}。否则两个操作可能同时执行。")
        );
    }

    #[test]
    fn english_failures_match_the_old_text() {
        let mut config = gestures_engine::Config::default();
        config.version = 2;
        let problems = gestures_engine::problems(&config);
        let failure = Failure::Problems(problems.clone());
        assert_eq!(
            failure.text(Lang::En),
            gestures_engine::validate(&config).join(" · ")
        );
        assert!(failure.text(Lang::ZhCn).contains("不支持的配置版本"));
        let mut config = gestures_engine::Config::default();
        config.bindings.insert(
            "tap4".into(),
            gestures_engine::Action::Keys {
                keys: "Ctrl+wat".into(),
            },
        );
        let zh = Failure::Problems(gestures_engine::problems(&config)).text(Lang::ZhCn);
        assert_eq!(zh, "轻点：未知按键：wat");
        assert_eq!(
            Failure::SaveConfig("x".into()).text(Lang::En),
            "Couldn't save settings: x"
        );
        assert_eq!(
            Failure::SaveUpdateSetting("x".into()).text(Lang::En),
            "Couldn't save the update setting: x"
        );
        assert_eq!(Failure::Autostart("x".into()).text(Lang::En), "x");
        assert_eq!(Failure::Action("x".into()).text(Lang::En), "x");
        assert_ne!(Failure::SaveLanguage("x".into()).text(Lang::ZhCn), "");
        let issue = ConfigIssue::Invalid {
            problems: vec![Problem::UnsupportedVersion],
            parse_error: None,
            backup_failed: None,
        };
        assert_eq!(
            Failure::Config(issue).text(Lang::En),
            "Invalid config: Unsupported config version"
        );
        let issue = ConfigIssue::Unreadable("denied".into());
        assert_eq!(
            Failure::Config(issue).text(Lang::En),
            "Cannot read config: denied"
        );
        let issue = ConfigIssue::Invalid {
            problems: vec![Problem::UnsupportedVersion],
            parse_error: None,
            backup_failed: Some("locked".into()),
        };
        assert_eq!(
            Failure::Config(issue).text(Lang::En),
            "Invalid config: Unsupported config version; backup failed: locked"
        );
    }

    #[test]
    fn update_errors_in_english_and_chinese() {
        use crate::update::UpdateError;
        assert_eq!(
            update_error(Lang::En, &UpdateError::UpToDate),
            "Touch is already up to date."
        );
        assert_eq!(
            update_error(Lang::ZhCn, &UpdateError::UpToDate),
            "Touch 已是最新版本。"
        );
        assert_eq!(
            update_error(Lang::En, &UpdateError::Http(404)),
            "GitHub returned HTTP 404."
        );
        assert_eq!(
            update_error(Lang::ZhCn, &UpdateError::Http(404)),
            "GitHub 返回了 HTTP 404。"
        );
        assert_eq!(
            update_error(
                Lang::En,
                &UpdateError::MissingAsset {
                    tag: "v1.0.0".into(),
                    name: "a.exe".into(),
                    page: "page".into()
                }
            ),
            "Release v1.0.0 has no file named a.exe. Download it from page."
        );
        assert_eq!(
            UpdateError::Http(404).to_string(),
            "GitHub returned HTTP 404."
        );
        assert_eq!(UpdateError::Detail("raw".into()).to_string(), "raw");
    }
}
