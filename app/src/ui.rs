use crate::i18n::{
    self, Failure, Key, Lang, LanguagePref, UiPrefs, adjust_label, tr, trigger_description,
    trigger_group, trigger_label,
};
use crate::theme::{self, ThemeTokens};
use gestures_engine::Action;
use gestures_engine::*;
use gpui::{prelude::*, *};
use gpui_component::{
    Disableable, Selectable, Sizable,
    button::{Button, ButtonVariants},
    input::{Input, InputEvent, InputState},
    slider::{Slider, SliderEvent, SliderState},
    switch::Switch,
};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};
pub struct Model {
    pub config: Config,
    pub warning: Option<Failure>,
    pub lang: Lang,
    pub pref: LanguagePref,
    /// Whether the Windows app theme is light; the palette follows it.
    pub light: bool,
    pub autostart: bool,
    pub update: Update,
    pub check_updates: bool,
    pub conflicts: Vec<Conflict>,
    pub events: async_channel::Sender<crate::AppEvent>,
    pub flash: Option<(String, Instant)>,
    pub writer: ConfigWriter,
}
/// Writes the config file on a background thread, coalescing bursts (slider drags, typing) into one write
/// shortly after the last change, so the UI thread never waits on the disk. After each write the background
/// agent is told to reload it.
pub struct ConfigWriter {
    tx: Option<std::sync::mpsc::Sender<Config>>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl ConfigWriter {
    const DEBOUNCE: Duration = Duration::from_millis(250);
    pub fn new(events: async_channel::Sender<crate::AppEvent>) -> Self {
        let (tx, rx) = std::sync::mpsc::channel::<Config>();
        let thread = std::thread::Builder::new()
            .name("config-writer".into())
            .spawn(move || {
                while let Ok(mut latest) = rx.recv() {
                    // Keep taking newer configs until changes stop (or the app quits).
                    while let Ok(next) = rx.recv_timeout(Self::DEBOUNCE) {
                        latest = next;
                    }
                    match save_config(&latest) {
                        Ok(()) => crate::ipc::signal(crate::ipc::AGENT_RELOAD),
                        Err(e) => {
                            let error = Failure::SaveConfig(e.to_string());
                            let _ = events.send_blocking(crate::AppEvent::Error(error));
                        }
                    }
                }
            })
            .expect("config writer thread");
        Self {
            tx: Some(tx),
            thread: Some(thread),
        }
    }
    fn write(&self, config: Config) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(config);
        }
    }
    /// Writes any pending change now and stops the thread. Call before quitting.
    pub fn flush(&mut self) {
        self.tx.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
/// What the Updates card shows.
#[derive(Clone, PartialEq)]
pub enum Update {
    /// Nothing known beyond the last background check, which found nothing newer.
    Idle,
    Checking,
    Latest,
    Available {
        version: String,
        page: String,
    },
    /// Downloading and checking the setup program.
    Installing(String),
    Failed(crate::update::UpdateError),
}
impl Update {
    pub fn from_state(state: &crate::update::State) -> Self {
        match state.available() {
            Some(version) => Self::Available {
                version: version.to_owned(),
                page: state.page.clone(),
            },
            None => Self::Idle,
        }
    }
}
impl Model {
    /// Picks up a newer version the agent found while this window was open.
    pub fn refresh_update(&mut self) {
        let state = crate::update::State::load();
        self.check_updates = state.check;
        if matches!(self.update, Update::Idle | Update::Latest) {
            self.update = Update::from_state(&state);
        }
    }
    fn check_now(&mut self) {
        self.update = Update::Checking;
        let events = self.events.clone();
        std::thread::spawn(move || {
            let _ = events.send_blocking(crate::AppEvent::Checked(crate::update::check()));
        });
    }
    pub fn checked(
        &mut self,
        result: Result<Option<crate::update::Release>, crate::update::UpdateError>,
    ) {
        match result {
            Ok(release) => {
                let mut state = crate::update::State::load();
                state.found(release.as_ref());
                let _ = state.save();
                // The agent shows or hides its "Update" menu item.
                crate::ipc::signal(crate::ipc::AGENT_RELOAD);
                self.update = match Update::from_state(&state) {
                    Update::Idle => Update::Latest,
                    available => available,
                };
            }
            Err(e) => self.update = Update::Failed(e),
        }
    }
    fn install(&mut self, version: String) {
        self.update = Update::Installing(version);
        let events = self.events.clone();
        std::thread::spawn(move || {
            let result = crate::update::check().and_then(|release| {
                let release = release.ok_or(crate::update::UpdateError::UpToDate)?;
                crate::update::install(&release)
            });
            let _ = events.send_blocking(match result {
                Ok(()) => crate::AppEvent::Installing,
                Err(e) => crate::AppEvent::InstallFailed(e),
            });
        });
    }
    fn set_check_updates(&mut self, on: bool) {
        let mut state = crate::update::State::load();
        state.check = on;
        match state.save() {
            Ok(()) => self.check_updates = on,
            Err(e) => self.warning = Some(Failure::SaveUpdateSetting(e.to_string())),
        }
    }
    /// Saves the language choice and applies it at once: the window redraws in the new language and the
    /// agent is told to reload, which relabels the tray menu.
    fn set_language(&mut self, pref: LanguagePref) {
        if pref == self.pref {
            return;
        }
        self.pref = pref;
        self.lang = i18n::resolve(pref, i18n::system_langid());
        match (UiPrefs { language: pref }).save() {
            Ok(()) => {
                self.warning = None;
                crate::ipc::signal(crate::ipc::AGENT_RELOAD);
            }
            Err(e) => self.warning = Some(Failure::SaveLanguage(e.to_string())),
        }
    }
    pub fn refresh_platform(&mut self) {
        self.autostart = crate::platform::autostart();
        self.conflicts = windows_conflicts(&self.config);
        let _ = self.events.try_send(crate::AppEvent::Refresh);
    }
    pub fn save(&mut self) {
        self.conflicts = windows_conflicts(&self.config);
        let _ = self.events.try_send(crate::AppEvent::Refresh);
        let problems = problems(&self.config);
        if !problems.is_empty() {
            self.warning = Some(Failure::Problems(problems));
            return;
        }
        self.warning = None;
        self.writer.write(self.config.clone());
    }
}
/// A light/dark switch that is being blended over `theme::THEME_MS`.
struct ThemeTransition {
    from_light: bool,
    to_light: bool,
    started: Instant,
}
pub struct Settings {
    model: Rc<RefCell<Model>>,
    selected: String,
    general: bool,
    recording: bool,
    win: bool,
    focus: FocusHandle,
    fields: Vec<Entity<InputState>>,
    slider: Entity<SliderState>,
    editor_scroll: ScrollHandle,
    transition: Option<ThemeTransition>,
    content_fade: Option<Instant>,
    subscriptions: Vec<Subscription>,
}
impl Settings {
    pub fn new(model: Rc<RefCell<Model>>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let fields = (0..3)
            .map(|_| cx.new(|cx| InputState::new(w, cx)))
            .collect::<Vec<_>>();
        let slider = cx.new(|_| SliderState::new().min(0.1).max(30.).step(0.1));
        let update_available = matches!(model.borrow().update, Update::Available { .. });
        let mut this = Self {
            model,
            selected: "edge_right".into(),
            // Open on General when an update is waiting, where the Updates card is.
            general: update_available,
            recording: false,
            win: false,
            focus: cx.focus_handle(),
            fields,
            slider,
            editor_scroll: ScrollHandle::new(),
            transition: None,
            content_fade: None,
            subscriptions: vec![],
        };
        for i in 0..3 {
            this.subscriptions.push(cx.subscribe_in(
                &this.fields[i],
                w,
                move |this, _, event, w, cx| {
                    if matches!(event, InputEvent::Change) {
                        this.apply_fields(w, cx);
                    }
                },
            ));
        }
        this.subscriptions
            .push(cx.subscribe(&this.slider, |this, _, event, cx| {
                let SliderEvent::Change(value) = event;
                let mut m = this.model.borrow_mut();
                if let Some(Action::Adjust { step, .. }) = m.config.bindings.get_mut(&this.selected)
                {
                    *step = value.start() as f64;
                    m.save();
                }
                cx.notify();
            }));
        this.subscriptions
            .push(cx.observe_window_activation(w, |this, w, cx| {
                if w.is_window_active() {
                    this.model.borrow_mut().refresh_platform();
                    cx.notify();
                }
            }));
        this.subscriptions
            .push(cx.observe_window_appearance(w, |this, _, cx| {
                let light = crate::platform::appearance();
                this.set_light(light, cx);
            }));
        this.sync_fields(w, cx);
        this
    }
    /// Follows the Windows light/dark theme. A change mid-run starts a blended transition instead of
    /// snapping, so the palette eases from the old one to the new one over `theme::THEME_MS`.
    fn set_light(&mut self, light: bool, cx: &mut Context<Self>) {
        let previous = {
            let mut model = self.model.borrow_mut();
            let previous = model.light;
            model.light = light;
            previous
        };
        if previous == light {
            cx.notify();
            return;
        }
        // Reverse mid-flight from what is on screen now; otherwise start from the old static palette.
        let from_light = !light;
        self.transition = Some(ThemeTransition {
            from_light,
            to_light: light,
            started: Instant::now(),
        });
        let mode = if light {
            gpui_component::ThemeMode::Light
        } else {
            gpui_component::ThemeMode::Dark
        };
        if cx.global::<gpui_component::Theme>().mode != mode {
            gpui_component::Theme::change(mode, None, cx);
        }
        self.apply_transition_frame(cx);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let done = this.update(cx, |this, cx| this.apply_transition_frame(cx));
                if done.is_err() || matches!(done, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }
    /// Advances the running transition by one frame: writes the blended palette into the global
    /// gpui-component theme (so Button, Switch, Slider and Input blend with everything else) and asks
    /// for a redraw. Returns `true` once the transition has finished.
    fn apply_transition_frame(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(tr) = &self.transition else {
            return true;
        };
        let elapsed = tr.started.elapsed().as_secs_f32() * 1000.;
        let t = (elapsed / theme::THEME_MS).clamp(0., 1.);
        let from = theme::for_light(tr.from_light);
        let to = theme::for_light(tr.to_light);
        let tokens = if t >= 1. {
            to
        } else {
            theme::blended(from, to, t)
        };
        theme::apply_global(cx, &tokens);
        if t >= 1. {
            self.transition = None;
            true
        } else {
            cx.notify();
            false
        }
    }
    /// The palette to paint this frame: the static one when no transition is running, the blend of
    /// the two while it is.
    fn tokens(&self) -> ThemeTokens {
        match &self.transition {
            Some(tr) => {
                let elapsed = tr.started.elapsed().as_secs_f32() * 1000.;
                let t = (elapsed / theme::THEME_MS).clamp(0., 1.);
                theme::blended(
                    theme::for_light(tr.from_light),
                    theme::for_light(tr.to_light),
                    t,
                )
            }
            None => theme::for_light(self.model.borrow().light),
        }
    }
    /// Restarts the short content fade when the visible page or selected gesture changes; a small
    /// timer loop asks for redraws until it has finished.
    fn fade_content(&mut self, cx: &mut Context<Self>) {
        if self
            .content_fade
            .is_some_and(|started| started.elapsed().as_millis() < theme::TAB_FADE_MS as u128)
        {
            return;
        }
        self.content_fade = Some(Instant::now());
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let done = this.update(cx, |this, cx| {
                    let finished = this.content_fade.is_none_or(|started| {
                        started.elapsed().as_millis() >= theme::TAB_FADE_MS as u128
                    });
                    if finished {
                        this.content_fade = None;
                    }
                    cx.notify();
                    finished
                });
                if done.is_err() || matches!(done, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }
    /// How visible the editor content is during the 140 ms fade after a page change (1 when idle).
    fn content_opacity(&self) -> f32 {
        match self.content_fade {
            Some(started) if started.elapsed().as_millis() < theme::TAB_FADE_MS as u128 => {
                let t = started.elapsed().as_secs_f32() * 1000. / theme::TAB_FADE_MS;
                theme::ease_decelerate(t)
            }
            Some(_) => 1.0,
            None => 1.0,
        }
    }
    fn sync_fields(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let a = self.action();
        if let Action::Adjust { step, target, .. } = &a {
            let (min, max, tick) = step_range(target, &self.selected);
            self.slider.update(cx, |s, cx| {
                *s = SliderState::new()
                    .min(min.min(*step as f32))
                    .max(max.max(*step as f32))
                    .step(tick);
                s.set_value(*step as f32, w, cx);
            });
        }
        let vals = match a {
            Action::Keys { keys } => vec![keys],
            Action::Launch { path, args } => vec![path, args.unwrap_or_default()],
            Action::Url { url } => vec![url],
            Action::Adjust {
                target: AdjustTarget::Custom { increase, decrease },
                ..
            } => vec![increase, decrease],
            _ => vec![],
        };
        for (i, field) in self.fields.iter().enumerate() {
            field.update(cx, |s, cx| {
                s.set_value(vals.get(i).cloned().unwrap_or_default(), w, cx)
            });
        }
    }
    fn action(&self) -> Action {
        self.model
            .borrow()
            .config
            .bindings
            .get(&self.selected)
            .cloned()
            .unwrap_or(Action::None)
    }
    fn bind(&mut self, a: Action, w: &mut Window, cx: &mut Context<Self>) {
        self.model
            .borrow_mut()
            .config
            .bindings
            .insert(self.selected.clone(), a);
        self.model.borrow_mut().save();
        self.sync_fields(w, cx);
        cx.notify();
    }
    fn apply_fields(&mut self, _w: &mut Window, cx: &mut Context<Self>) {
        let v: Vec<_> = self
            .fields
            .iter()
            .map(|f| f.read(cx).value().to_string())
            .collect();
        let a = match self.action() {
            Action::Keys { .. } => Action::Keys { keys: v[0].clone() },
            Action::Launch { .. } => Action::Launch {
                path: v[0].clone(),
                args: Some(v[1].clone()),
            },
            Action::Url { .. } => Action::Url { url: v[0].clone() },
            Action::Adjust {
                target: AdjustTarget::Custom { .. },
                step,
                reverse,
            } => Action::Adjust {
                target: AdjustTarget::Custom {
                    increase: v[0].clone(),
                    decrease: v[1].clone(),
                },
                step,
                reverse,
            },
            _ => return,
        };
        self.model
            .borrow_mut()
            .config
            .bindings
            .insert(self.selected.clone(), a);
        self.model.borrow_mut().save();
        cx.notify();
    }
    fn toggle(&mut self, id: &str) {
        let mut m = self.model.borrow_mut();
        match id {
            "enabled" => m.config.enabled = !m.config.enabled,
            "drag" => m.config.drag3 = !m.config.drag3,
            "freeze" => m.config.freeze_cursor = !m.config.freeze_cursor,
            _ => {}
        }
        m.save();
    }
}
fn caption(lang: Lang, a: &Action) -> String {
    match a {
        Action::None => tr(lang, Key::NotAssigned).to_owned(),
        Action::Preset { name } => presets()
            .iter()
            .find(|p| p.name == name)
            .map(|p| i18n::preset_label(lang, p).to_owned())
            .unwrap_or(name.clone()),
        Action::Keys { keys } => keys.clone(),
        Action::Launch { .. } => tr(lang, Key::LaunchApp).to_owned(),
        Action::Url { .. } => tr(lang, Key::OpenUrl).to_owned(),
        Action::Adjust { target, .. } => adjust_label(lang, adjust_info(target)).to_owned(),
    }
}
impl Render for Settings {
    fn render(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // During a theme switch this is the blended palette for this frame; otherwise the static one.
        let t = self.tokens();
        let content_opacity = self.content_opacity();
        let bg = t.canvas.hsla();
        let card = t.surface.hsla();
        let fg = t.ink.hsla();
        let muted = t.ink_secondary.hsla();
        let faint = t.ink_tertiary.hsla();
        let line = t.border.hsla();
        let sunken = t.sunken.hsla();
        let accent = t.accent.hsla();
        let accent_tint = t.accent_tint.hsla();
        let accent_ring = t.accent_ring.hsla();
        let on_accent = t.on_accent.hsla();
        let hover_bg = t.hover.hsla();
        let selected_action = self.action();
        let model = self.model.borrow();
        let lang = model.lang;
        let config = &model.config;
        let mut nav = div()
            .id("gestures")
            .w(px(288.))
            .flex_shrink_0()
            .h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .bg(bg)
            .border_r_1()
            .border_color(line);
        nav = nav.child(
            Button::new("general")
                .outline()
                .selected(self.general)
                .when(self.general, |b| {
                    b.border_color(accent_ring)
                        .bg(accent_tint)
                        .text_color(on_accent)
                })
                .when(!self.general, |b| b.bg(sunken).text_color(fg))
                .label(if matches!(model.update, Update::Available { .. }) {
                    tr(lang, Key::GeneralSettingsUpdate)
                } else {
                    tr(lang, Key::GeneralSettings)
                })
                .on_click(cx.listener(|s, _, _, cx| {
                    s.general = true;
                    s.editor_scroll.set_offset(point(px(0.), px(0.)));
                    s.fade_content(cx);
                    cx.notify();
                })),
        );
        for group in unique_groups(triggers().iter().map(|t| t.group)) {
            let title = trigger_group(lang, group);
            nav = nav.child(
                div()
                    .mt_3()
                    .text_xs()
                    .text_color(faint)
                    .child(if lang == Lang::En {
                        title.to_uppercase()
                    } else {
                        title.to_owned()
                    }),
            );
            for t in triggers().iter().filter(|t| t.group == group) {
                let id = t.id;
                let selected = !self.general && self.selected == id;
                let flash = self.model.borrow().flash.as_ref().is_some_and(|(i, time)| {
                    i == id && time.elapsed() < Duration::from_millis(650)
                });
                let mut diagram = div()
                    .w(px(40.))
                    .flex_shrink_0()
                    .h(px(30.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(accent.opacity(0.55))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(2.));
                for _ in 0..t.fingers {
                    diagram = diagram.child(div().w(px(4.)).h(px(8.)).rounded_full().bg(accent));
                }
                if id.starts_with("edge_") {
                    diagram = diagram.child(
                        match id {
                            "edge_left" => div().absolute().left_0().top_0().h(px(28.)).w(px(3.)),
                            "edge_right" => div().absolute().right_0().top_0().h(px(28.)).w(px(3.)),
                            "edge_top" => div().absolute().top_0().left_0().w(px(38.)).h(px(3.)),
                            _ => div().absolute().bottom_0().left_0().w(px(38.)).h(px(3.)),
                        }
                        .bg(accent),
                    );
                }
                if id.starts_with("corner_") {
                    let zone = div().absolute().size(px(9.)).rounded(px(3.)).bg(accent);
                    let zone = if id.contains("top") {
                        zone.top_0()
                    } else {
                        zone.bottom_0()
                    };
                    let zone = if id.contains("left") {
                        zone.left_0()
                    } else {
                        zone.right_0()
                    };
                    diagram = diagram.child(zone);
                }
                nav = nav.child(
                    div()
                        .id(id)
                        .h(px(60.))
                        .flex_shrink_0()
                        .relative()
                        .rounded(px(10.))
                        .p_2()
                        .flex()
                        .items_center()
                        .gap_3()
                        .bg(if selected { accent_tint } else { bg })
                        .hover(move |s| s.bg(if selected { accent_tint } else { hover_bg }))
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px(16.))
                                .w(px(3.))
                                .h(px(28.))
                                .rounded_full()
                                .bg(accent_ring)
                                .opacity(if selected { 1. } else { 0. }),
                        )
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .rounded(px(10.))
                                .bg(accent)
                                .opacity(if flash {
                                    self.model
                                        .borrow()
                                        .flash
                                        .as_ref()
                                        .map(|(_, time)| {
                                            0.22 * (1. - time.elapsed().as_secs_f32() / 0.65)
                                                .max(0.)
                                        })
                                        .unwrap_or(0.)
                                } else {
                                    0.
                                }),
                        )
                        .cursor_pointer()
                        .on_click(cx.listener(move |s, _, w, cx| {
                            s.editor_scroll.set_offset(point(px(0.), px(0.)));
                            let changed = s.general || s.selected != id;
                            s.selected = id.into();
                            s.general = false;
                            s.recording = false;
                            s.sync_fields(w, cx);
                            if changed {
                                s.fade_content(cx);
                            }
                            cx.notify();
                        }))
                        .child(diagram.relative())
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if selected { on_accent } else { fg })
                                        .child(trigger_label(lang, t)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(if selected {
                                            on_accent.opacity(0.75)
                                        } else {
                                            muted
                                        })
                                        .child(caption(
                                            lang,
                                            config.bindings.get(id).unwrap_or(&Action::None),
                                        )),
                                ),
                        ),
                );
            }
        }
        let mut panel = div()
            .id("editor")
            .track_scroll(&self.editor_scroll)
            .flex_1()
            .h_full()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .flex_col()
            .gap(px(20.))
            .min_w_0()
            .bg(card)
            .opacity(content_opacity);
        if self.general {
            panel = panel
                .child(div().text_2xl().child(tr(lang, Key::General)))
                .child(div().text_color(muted).child(tr(lang, Key::GeneralTagline)));
            panel = panel.child(self.updates_card(&model, t, cx));
            for (id, label, description, on) in [
                (
                    "enabled",
                    Key::EnableGestures,
                    Key::EnableGesturesDesc,
                    config.enabled,
                ),
                ("drag", Key::Drag3, Key::Drag3Desc, config.drag3),
                (
                    "freeze",
                    Key::FreezeCursor,
                    Key::FreezeCursorDesc,
                    config.freeze_cursor,
                ),
            ] {
                panel = panel.child(
                    setting_card(t)
                        .child(setting_text(tr(lang, label), tr(lang, description), muted))
                        .child(Switch::new(id).checked(on).on_click(cx.listener(
                            move |s, _, _, cx| {
                                s.toggle(id);
                                cx.notify();
                            },
                        ))),
                );
            }
            for (id, label, description, value) in [
                (
                    "edge",
                    Key::EdgeWidth,
                    Key::EdgeWidthDesc,
                    config.edge_width_mm,
                ),
                (
                    "swipe",
                    Key::SwipeDistance,
                    Key::SwipeDistanceDesc,
                    config.swipe_distance_mm,
                ),
            ] {
                panel = panel.child(
                    setting_card(t)
                        .child(setting_text(tr(lang, label), tr(lang, description), muted))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(format!("{value:.1} mm")),
                                )
                                .children([-1., 1.].into_iter().enumerate().map(|(i, delta)| {
                                    Button::new((id, i))
                                        .outline()
                                        .bg(sunken)
                                        .text_color(fg)
                                        .border_color(t.border_strong.hsla())
                                        .label(if delta < 0. { "-" } else { "+" })
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            let mut m = s.model.borrow_mut();
                                            let v = if id == "edge" {
                                                &mut m.config.edge_width_mm
                                            } else {
                                                &mut m.config.swipe_distance_mm
                                            };
                                            *v = (*v + delta).clamp(1., 50.);
                                            m.save();
                                            cx.notify();
                                        }))
                                })),
                        ),
                );
            }
            panel = panel
                .child(
                    setting_card(t)
                        .child(setting_text(
                            tr(lang, Key::StartWithWindows),
                            tr(lang, Key::StartWithWindowsDesc),
                            muted,
                        ))
                        .child(Switch::new("autostart").checked(model.autostart).on_click(
                            cx.listener(|s, on, _, cx| {
                                let result = crate::platform::set_autostart(*on);
                                let mut m = s.model.borrow_mut();
                                m.autostart = crate::platform::autostart();
                                m.warning = match result {
                                    Ok(()) => {
                                        // The agent relabels its tray menu item from the registry.
                                        crate::ipc::signal(crate::ipc::AGENT_RELOAD);
                                        None
                                    }
                                    Err(e) => Some(Failure::Autostart(e.to_string())),
                                };
                                let _ = m.events.try_send(crate::AppEvent::Refresh);
                                cx.notify();
                            }),
                        )),
                )
                .child(
                    setting_card(t)
                        .child(setting_text(
                            tr(lang, Key::CheckUpdates),
                            tr(lang, Key::CheckUpdatesDesc),
                            muted,
                        ))
                        .child(
                            Switch::new("check-updates")
                                .checked(model.check_updates)
                                .on_click(cx.listener(|s, on, _, cx| {
                                    s.model.borrow_mut().set_check_updates(*on);
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    setting_card(t)
                        .child(setting_text(
                            tr(lang, Key::Language),
                            tr(lang, Key::LanguageDesc),
                            muted,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .flex_shrink_0()
                                .justify_end()
                                .items_center()
                                .gap_1()
                                .p(px(3.))
                                .rounded(px(10.))
                                .bg(sunken)
                                .border_1()
                                .border_color(line)
                                .children(
                                    [
                                        (LanguagePref::System, tr(lang, Key::FollowSystemLanguage)),
                                        (LanguagePref::En, "English"),
                                        (LanguagePref::ZhCn, "简体中文"),
                                    ]
                                    .into_iter()
                                    .enumerate()
                                    .map(
                                        |(i, (pref, label))| {
                                            let selected = model.pref == pref;
                                            Button::new(("language", i))
                                                .outline()
                                                .selected(selected)
                                                .when(selected, |b| {
                                                    b.border_color(accent_ring)
                                                        .bg(accent_tint)
                                                        .text_color(on_accent)
                                                })
                                                .when(!selected, |b| {
                                                    b.border_color(sunken)
                                                        .bg(sunken)
                                                        .text_color(muted)
                                                })
                                                .label(label)
                                                .on_click(cx.listener(move |s, _, _, cx| {
                                                    s.model.borrow_mut().set_language(pref);
                                                    cx.notify();
                                                }))
                                        },
                                    ),
                                ),
                        ),
                )
                .child(
                    setting_card(t)
                        .child(setting_text(
                            tr(lang, Key::RestoreDefaults),
                            tr(lang, Key::RestoreDefaultsDesc),
                            muted,
                        ))
                        .child(
                            Button::new("reset")
                                .outline()
                                .label(tr(lang, Key::ResetToDefaults))
                                .on_click(cx.listener(|s, _, w, cx| {
                                    s.model.borrow_mut().config = Config::default();
                                    s.model.borrow_mut().save();
                                    s.sync_fields(w, cx);
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    setting_card(t)
                        .child(setting_text(
                            tr(lang, Key::Configuration),
                            tr(lang, Key::ConfigurationDesc),
                            muted,
                        ))
                        .child(
                            Button::new("folder")
                                .outline()
                                .label(tr(lang, Key::OpenFolder))
                                .on_click(|_, _, cx| {
                                    cx.open_url(&config_path().parent().unwrap().to_string_lossy())
                                }),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(faint)
                        .child(concat!("Touch ", env!("CARGO_PKG_VERSION"))),
                );
        } else {
            let item = triggers()
                .iter()
                .find(|item| item.id == self.selected)
                .unwrap();
            let group = trigger_group(lang, item.group);
            panel = panel
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(faint)
                        .child(if lang == Lang::En {
                            group.to_uppercase()
                        } else {
                            group.to_owned()
                        }),
                )
                .child(div().text_2xl().child(trigger_label(lang, item)))
                .child(
                    div()
                        .text_color(muted)
                        .child(trigger_description(lang, item)),
                );
            if config.drag3 && (item.id.starts_with("swipe3") || item.id == "tap3") {
                panel = panel.child(tr(lang, Key::DisabledByDrag));
            }
            for conflict in model
                .conflicts
                .iter()
                .filter(|c| item.id.starts_with(c.trigger_prefix))
            {
                panel = panel.child(
                    div()
                        .p_4()
                        .rounded(px(14.))
                        .bg(t.warning_bg.hsla())
                        .flex()
                        .flex_col()
                        .gap_3()
                        .border_1()
                        .border_color(t.warning_border.hsla())
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.warning_ink.hsla())
                                .child(tr(lang, Key::ConflictTitle)),
                        )
                        .child(div().text_sm().text_color(t.warning_ink.hsla()).child(
                            i18n::conflict_body(lang, conflict.trigger_prefix, &conflict.message),
                        ))
                        .child(
                            Button::new("windows-settings")
                                .outline()
                                .bg(card)
                                .text_color(fg)
                                .border_color(t.warning_border.hsla())
                                .label(tr(lang, Key::OpenTouchpadSettings))
                                .on_click(|_, _, cx| cx.open_url("ms-settings:devices-touchpad")),
                        ),
                );
            }
            if !item.continuous {
                panel = panel.child(
                    setting_card(t)
                        .child(setting_text(
                            tr(lang, Key::Action),
                            &caption(lang, &selected_action),
                            muted,
                        ))
                        .child(
                            Button::new("test")
                                .outline()
                                .label(tr(lang, Key::TestAction))
                                .on_click(cx.listener(|s, _, _, _| {
                                    let action = s.action();
                                    let events = s.model.borrow().events.clone();
                                    std::thread::spawn(move || {
                                        if let Err(e) = perform(&action) {
                                            let _ = events.send_blocking(crate::AppEvent::Error(
                                                Failure::Action(e.to_string()),
                                            ));
                                        }
                                    });
                                })),
                        ),
                );
            }
            if item.continuous {
                let mut targets = div().flex().flex_wrap().gap_2().child(
                    Button::new("unbound")
                        .w(px(148.))
                        .h(px(38.))
                        .outline()
                        .bg(sunken)
                        .text_color(fg)
                        .border_color(t.border.hsla())
                        .selected(matches!(selected_action, Action::None))
                        .when(matches!(selected_action, Action::None), |b| {
                            b.border_color(accent_ring)
                                .bg(accent_tint)
                                .text_color(on_accent)
                        })
                        .label(tr(lang, Key::NotAssigned))
                        .on_click(cx.listener(|s, _, w, cx| s.bind(Action::None, w, cx))),
                );
                for info in adjust_targets() {
                    let target = info.target;
                    let selected = matches!(selected_action, Action::Adjust { target: ref current, .. } if adjust_info(current).target == target);
                    targets = targets.child(
                        Button::new(target)
                            .outline()
                            .bg(sunken)
                            .text_color(fg)
                            .border_color(t.border.hsla())
                            .selected(selected)
                            .when(selected, |b| {
                                b.border_color(accent_ring)
                                    .bg(accent_tint)
                                    .text_color(on_accent)
                            })
                            .w(px(148.))
                            .h(px(38.))
                            .label(adjust_label(lang, info))
                            .on_click(cx.listener(move |s, _, w, cx| {
                                let target = match target {
                                    "brightness" => AdjustTarget::Brightness,
                                    "seek" => AdjustTarget::Seek,
                                    "scroll_h" => AdjustTarget::ScrollH,
                                    "scroll_v" => AdjustTarget::ScrollV,
                                    "zoom" => AdjustTarget::Zoom,
                                    "tabs" => AdjustTarget::Tabs,
                                    "desktops" => AdjustTarget::Desktops,
                                    "custom" => AdjustTarget::Custom {
                                        increase: "Right".into(),
                                        decrease: "Left".into(),
                                    },
                                    _ => AdjustTarget::Volume,
                                };
                                s.bind(
                                    Action::Adjust {
                                        target,
                                        step: if s.selected == "twist4" {
                                            12.
                                        } else {
                                            info.default_step
                                        },
                                        reverse: false,
                                    },
                                    w,
                                    cx,
                                );
                            })),
                    );
                }
                panel = panel.child(
                    div()
                        .flex_shrink_0()
                        .p_4()
                        .rounded(px(14.))
                        .border_1()
                        .border_color(line)
                        .bg(card)
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(fg)
                                .child(tr(lang, Key::AdjustAction)),
                        )
                        .child(targets),
                );
                if let Action::Adjust {
                    step,
                    reverse,
                    target,
                } = self.action()
                {
                    let info = adjust_info(&target);
                    let unit = i18n::unit_label(
                        lang,
                        if item.id == "twist4" {
                            "degrees"
                        } else {
                            info.unit
                        },
                    );
                    let hint = if item.id == "twist4" {
                        i18n::quarter_turn_hint(lang, 90. / step)
                    } else if matches!(target, AdjustTarget::Brightness) {
                        i18n::percent_hint(lang, 10. / step)
                    } else {
                        i18n::steps_hint(lang, 10. / step)
                    };
                    let (min, max, _) = step_range(&target, item.id);
                    let min = min.min(step as f32);
                    let max = max.max(step as f32);
                    panel = panel
                        .child(
                            setting_card(t)
                                .child(setting_text(tr(lang, Key::StepDistance), &hint, muted))
                                .child(
                                    div()
                                        .w(px(190.))
                                        .flex_shrink_0()
                                        .flex()
                                        .flex_col()
                                        .gap_3()
                                        .child(div().text_right().child(i18n::step_readout(
                                            lang,
                                            step,
                                            unit,
                                            matches!(target, AdjustTarget::Brightness),
                                        )))
                                        .child(Slider::new(&self.slider))
                                        .child(
                                            div()
                                                .flex()
                                                .justify_between()
                                                .text_xs()
                                                .text_color(faint)
                                                .child(format!("{min} {unit}"))
                                                .child(format!("{max} {unit}")),
                                        ),
                                ),
                        )
                        .child(
                            setting_card(t)
                                .child(setting_text(
                                    tr(lang, Key::ReverseDirection),
                                    tr(lang, Key::ReverseDirectionDesc),
                                    muted,
                                ))
                                .child(Switch::new("reverse").checked(reverse).on_click(
                                    cx.listener(|s, _, w, cx| {
                                        if let Action::Adjust {
                                            target,
                                            step,
                                            reverse,
                                        } = s.action()
                                        {
                                            s.bind(
                                                Action::Adjust {
                                                    target,
                                                    step,
                                                    reverse: !reverse,
                                                },
                                                w,
                                                cx,
                                            );
                                        }
                                    }),
                                )),
                        );
                    if matches!(target, AdjustTarget::Custom { .. }) {
                        panel = panel
                            .child(tr(lang, Key::IncreaseChord))
                            .child(Input::new(&self.fields[0]))
                            .child(tr(lang, Key::DecreaseChord))
                            .child(Input::new(&self.fields[1]));
                    }
                }
            } else {
                panel = panel.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new("none")
                                .outline()
                                .bg(sunken)
                                .text_color(fg)
                                .border_color(t.border.hsla())
                                .selected(matches!(selected_action, Action::None))
                                .when(matches!(selected_action, Action::None), |b| {
                                    b.border_color(accent_ring)
                                        .bg(accent_tint)
                                        .text_color(on_accent)
                                })
                                .label(tr(lang, Key::NotAssigned))
                                .on_click(cx.listener(|s, _, w, cx| s.bind(Action::None, w, cx))),
                        )
                        .child(
                            Button::new("keys")
                                .outline()
                                .bg(sunken)
                                .text_color(fg)
                                .border_color(t.border.hsla())
                                .selected(matches!(selected_action, Action::Keys { .. }))
                                .when(matches!(selected_action, Action::Keys { .. }), |b| {
                                    b.border_color(accent_ring)
                                        .bg(accent_tint)
                                        .text_color(on_accent)
                                })
                                .label(tr(lang, Key::CustomKeys))
                                .on_click(cx.listener(|s, _, w, cx| {
                                    s.bind(
                                        Action::Keys {
                                            keys: "Ctrl+Shift+T".into(),
                                        },
                                        w,
                                        cx,
                                    )
                                })),
                        )
                        .child(
                            Button::new("launch")
                                .outline()
                                .bg(sunken)
                                .text_color(fg)
                                .border_color(t.border.hsla())
                                .selected(matches!(selected_action, Action::Launch { .. }))
                                .when(matches!(selected_action, Action::Launch { .. }), |b| {
                                    b.border_color(accent_ring)
                                        .bg(accent_tint)
                                        .text_color(on_accent)
                                })
                                .label(tr(lang, Key::LaunchApp))
                                .on_click(cx.listener(|s, _, w, cx| {
                                    s.bind(
                                        Action::Launch {
                                            path: "explorer.exe".into(),
                                            args: None,
                                        },
                                        w,
                                        cx,
                                    )
                                })),
                        )
                        .child(
                            Button::new("url")
                                .outline()
                                .bg(sunken)
                                .text_color(fg)
                                .border_color(t.border.hsla())
                                .selected(matches!(selected_action, Action::Url { .. }))
                                .when(matches!(selected_action, Action::Url { .. }), |b| {
                                    b.border_color(accent_ring)
                                        .bg(accent_tint)
                                        .text_color(on_accent)
                                })
                                .label(tr(lang, Key::OpenUrl))
                                .on_click(cx.listener(|s, _, w, cx| {
                                    s.bind(
                                        Action::Url {
                                            url: "https://example.com".into(),
                                        },
                                        w,
                                        cx,
                                    )
                                })),
                        ),
                );
                match &selected_action {
                    Action::Keys { .. } => {
                        panel = panel
                            .child(Input::new(&self.fields[0]))
                            .child(
                                Button::new("record")
                                    .outline()
                                    .label(if self.recording {
                                        tr(lang, Key::PressKeys)
                                    } else {
                                        tr(lang, Key::RecordShortcut)
                                    })
                                    .on_click(cx.listener(|s, _, w, cx| {
                                        s.recording = true;
                                        w.focus(&s.focus);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Switch::new("win")
                                    .label(tr(lang, Key::IncludeWin))
                                    .checked(self.win)
                                    .on_click(cx.listener(|s, v, _, cx| {
                                        s.win = *v;
                                        cx.notify();
                                    })),
                            );
                    }
                    Action::Launch { .. } => {
                        let prompt: SharedString = tr(lang, Key::Choose).into();
                        panel = panel
                            .child(Input::new(&self.fields[0]))
                            .child(Input::new(&self.fields[1]))
                            .child(
                                Button::new("browse")
                                    .outline()
                                    .label(tr(lang, Key::ChooseApp))
                                    .on_click(cx.listener(move |_s, _, w, cx| {
                                        let paths = cx.prompt_for_paths(PathPromptOptions {
                                            files: true,
                                            directories: false,
                                            multiple: false,
                                            prompt: Some(prompt.clone()),
                                        });
                                        cx.spawn_in(w, async move |this, cx| {
                                            if let Ok(Ok(Some(paths))) = paths.await {
                                                let _ = this.update_in(cx, |s, w, cx| {
                                                    s.bind(
                                                        Action::Launch {
                                                            path: paths[0].to_string_lossy().into(),
                                                            args: None,
                                                        },
                                                        w,
                                                        cx,
                                                    );
                                                });
                                            }
                                        })
                                        .detach();
                                    })),
                            );
                    }
                    Action::Url { .. } => panel = panel.child(Input::new(&self.fields[0])),
                    _ => {}
                }
                let mut groups = unique_groups(presets().iter().map(|p| p.group));
                // Put common corner actions first; keep group order stable while editing.
                groups.sort_by_key(|group| *group != "Media");
                for group in groups {
                    panel = panel.child(
                        div()
                            .mt_3()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(faint)
                            .child(i18n::preset_group(lang, group)),
                    );
                    let mut buttons = div()
                        .flex_shrink_0()
                        .p_4()
                        .bg(card)
                        .border_1()
                        .border_color(line)
                        .rounded(px(14.))
                        .flex()
                        .flex_wrap()
                        .gap_2();
                    for p in presets().iter().filter(|p| p.group == group) {
                        let name = p.name;
                        let selected = matches!(selected_action, Action::Preset { name: ref current } if current == name);
                        buttons = buttons.child(
                            Button::new(name)
                                .outline()
                                .bg(sunken)
                                .text_color(fg)
                                .border_color(t.border.hsla())
                                .selected(selected)
                                .when(selected, |b| {
                                    b.border_color(accent_ring)
                                        .bg(accent_tint)
                                        .text_color(on_accent)
                                })
                                .small()
                                .label(i18n::preset_label(lang, p))
                                .on_click(cx.listener(move |s, _, w, cx| {
                                    s.bind(Action::Preset { name: name.into() }, w, cx)
                                })),
                        );
                    }
                    panel = panel.child(buttons);
                }
            }
        }
        let warning = self.model.borrow().warning.clone();
        div()
            .size_full()
            .font_family("Segoe UI Variable")
            .text_size(px(14.))
            .text_color(fg)
            .bg(bg)
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                if !s.recording {
                    return;
                }
                cx.stop_propagation();
                let key = &e.keystroke.key;
                if key == "escape" {
                    s.recording = false;
                    cx.notify();
                    return;
                }
                if ["shift", "control", "alt", "win", "super"].contains(&key.as_str()) {
                    return;
                }
                let m = e.keystroke.modifiers;
                let mut keys = Vec::new();
                if m.control {
                    keys.push("Ctrl".into());
                }
                if m.alt {
                    keys.push("Alt".into());
                }
                if m.shift {
                    keys.push("Shift".into());
                }
                if m.platform || s.win {
                    keys.push("Win".into());
                }
                keys.push(match key.as_str() {
                    "escape" => "Esc".into(),
                    "pageup" => "PageUp".into(),
                    "pagedown" => "PageDown".into(),
                    " " => "Space".into(),
                    _ => {
                        let mut c = key.chars();
                        c.next()
                            .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                            .unwrap_or_default()
                    }
                });
                s.recording = false;
                s.bind(
                    Action::Keys {
                        keys: keys.join("+"),
                    },
                    w,
                    cx,
                );
            }))
            .child(
                div()
                    .h(px(64.))
                    .px_6()
                    .flex()
                    .items_center()
                    .justify_between()
                    .bg(card)
                    .border_b_1()
                    .border_color(line)
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(fg)
                            .child(crate::PRODUCT_NAME),
                    )
                    .child(
                        Switch::new("global-enabled")
                            .checked(config.enabled)
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.toggle("enabled");
                                cx.notify();
                            }))
                            .label(if config.enabled {
                                tr(lang, Key::GesturesEnabled)
                            } else {
                                tr(lang, Key::GesturesPaused)
                            }),
                    ),
            )
            .child(div().flex().flex_1().min_h_0().child(nav).child(panel))
            .child(
                div()
                    .h(px(34.))
                    .px_6()
                    .flex()
                    .items_center()
                    .bg(card)
                    .border_t_1()
                    .border_color(line)
                    .text_xs()
                    .text_color(match warning {
                        Some(_) => t.danger.hsla(),
                        None => muted,
                    })
                    .child(match warning {
                        Some(warning) => warning.text(lang),
                        None => tr(lang, Key::ChangesSaved).to_owned(),
                    }),
            )
    }
}

impl Settings {
    /// The Updates card at the top of General: the installed version, what the last check found, and the
    /// buttons that go with it.
    fn updates_card(&self, model: &Model, t: ThemeTokens, cx: &mut Context<Self>) -> Div {
        let current = env!("CARGO_PKG_VERSION");
        let lang = model.lang;
        let muted = t.ink_secondary.hsla();
        let description = match &model.update {
            Update::Idle => i18n::update_idle(lang, current),
            Update::Checking => tr(lang, Key::CheckingForUpdates).to_owned(),
            Update::Latest => i18n::update_latest(lang, current),
            Update::Available { version, .. } => i18n::update_available(lang, version, current),
            Update::Installing(version) => i18n::update_installing(lang, version),
            Update::Failed(e) => i18n::update_error(lang, e),
        };
        let title = if matches!(model.update, Update::Available { .. }) {
            tr(lang, Key::UpdateAvailable)
        } else {
            tr(lang, Key::Updates)
        };
        let mut buttons = div().flex().gap_2().flex_shrink_0();
        match &model.update {
            Update::Available { version, page } => {
                let page = if page.is_empty() {
                    crate::update::RELEASES_PAGE.to_owned()
                } else {
                    page.clone()
                };
                buttons = buttons.child(
                    Button::new("whats-new")
                        .outline()
                        .label(tr(lang, Key::WhatsNew))
                        .on_click({
                            let page = page.clone();
                            move |_, _, cx| cx.open_url(&page)
                        }),
                );
                buttons = if crate::update::self_updating() {
                    let version = version.clone();
                    buttons.child(
                        Button::new("update")
                            .primary()
                            .label(tr(lang, Key::UpdateAndRestart))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.model.borrow_mut().install(version.clone());
                                cx.notify();
                            })),
                    )
                } else {
                    // The MSI and builds from source can't replace themselves; the release page has the files.
                    buttons.child(
                        Button::new("download")
                            .primary()
                            .label(tr(lang, Key::Download))
                            .on_click(move |_, _, cx| cx.open_url(&page)),
                    )
                };
            }
            state => {
                let busy = matches!(state, Update::Checking | Update::Installing(_));
                buttons = buttons.child(
                    Button::new("check-now")
                        .outline()
                        .label(tr(lang, Key::CheckNow))
                        .disabled(busy)
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.model.borrow_mut().check_now();
                            cx.notify();
                        })),
                );
            }
        }
        setting_card(t)
            .child(setting_text(title, &description, muted))
            .child(buttons)
    }
}

fn unique_groups(items: impl Iterator<Item = &'static str>) -> Vec<&'static str> {
    let mut groups = Vec::new();
    for g in items {
        if !groups.contains(&g) {
            groups.push(g);
        }
    }
    groups
}

fn setting_card(t: ThemeTokens) -> Div {
    div()
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .p_4()
        .rounded(px(14.))
        .bg(t.surface.hsla())
        .border_1()
        .border_color(t.border.hsla())
}
fn setting_text(title: &str, description: &str, muted: Hsla) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(3.))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.to_owned()),
        )
        .child(
            div()
                .text_xs()
                .text_color(muted)
                .child(description.to_owned()),
        )
}
fn adjust_info(target: &AdjustTarget) -> &'static AdjustInfo {
    let id = match target {
        AdjustTarget::Volume => "volume",
        AdjustTarget::Brightness => "brightness",
        AdjustTarget::Seek => "seek",
        AdjustTarget::ScrollH => "scroll_h",
        AdjustTarget::ScrollV => "scroll_v",
        AdjustTarget::Zoom => "zoom",
        AdjustTarget::Tabs => "tabs",
        AdjustTarget::Desktops => "desktops",
        AdjustTarget::Custom { .. } => "custom",
    };
    adjust_targets()
        .iter()
        .find(|info| info.target == id)
        .unwrap()
}
fn step_range(target: &AdjustTarget, trigger: &str) -> (f32, f32, f32) {
    if trigger == "twist4" {
        (5., 30., 0.5)
    } else if matches!(target, AdjustTarget::Brightness) {
        (0.3, 3., 0.01)
    } else {
        let default = adjust_info(target).default_step as f32;
        (1., (default * 2.5).max(10.), 0.1)
    }
}
