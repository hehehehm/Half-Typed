
use crate::app_id::is_hidden_app;
use layout_keeper_core::{Config, Engine, Hotkey, HotkeyCode, Key, Lang, Replacement};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Key { key: Key, modifiers: bool },
    Hotkey,
    Undo,
    Summon,
    Pause,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    SwitchLayout(Lang),
    Replace(Replacement),
    SummonGui,
    ConvertSelection,
}

pub struct Controller {
    pub config: Config,
    path: Option<PathBuf>,
    engine: Engine,
    app: Option<String>,
    layout: Option<Lang>,
    expected: Option<(Lang, Instant)>,
    replacement_pending: bool,
    config_mtime: Option<SystemTime>,
    last_reload_check: Instant,
    launches_dirty: bool,
    last_launch_save: Instant,
    last_correction: Option<(String, String)>,
}

const EXPECT_WINDOW: Duration = Duration::from_secs(5);

impl Controller {
    pub fn new(config: Config, path: Option<PathBuf>) -> Self {
        layout_keeper_core::lexicon::warm();
        let engine = Engine::new(config.engine_options());
        let config_mtime = path.as_ref().and_then(|p| std::fs::metadata(p).ok()?.modified().ok());
        Controller {
            config,
            path,
            engine,
            app: None,
            layout: None,
            expected: None,
            replacement_pending: false,
            config_mtime,
            last_reload_check: Instant::now(),
            launches_dirty: false,
            last_launch_save: Instant::now(),
            last_correction: None,
        }
    }

    pub fn hotkey(&self) -> Hotkey {
        self.config.hotkey
    }

    pub fn summon_hotkey(&self) -> Hotkey {
        self.config.summon_hotkey
    }

    pub fn pause_hotkey(&self) -> Option<Hotkey> {
        self.config.pause_hotkey
    }

    pub fn take_last_correction(&mut self) -> Option<(String, String)> {
        let pair = self.last_correction.take()?;
        let app = self.app.as_deref().unwrap_or("");
        let name = crate::icons::basename(app);
        crate::recent::record(if name.is_empty() { "—" } else { name }, &pair.0, &pair.1);
        Some(pair)
    }

    pub fn undo_hotkey(&self) -> Hotkey {
        self.config.undo_hotkey
    }

    pub fn undo_key(&self) -> Hotkey {
        self.config.undo_key
    }

    pub fn undo_enabled(&self) -> bool {
        self.config.undo_on_backspace
    }

    pub fn matches_undo_combo(&self, code: HotkeyCode, ctrl: bool, alt: bool, shift: bool, meta: bool) -> bool {
        if !self.undo_enabled() {
            return false;
        }
        let hit = |h: Hotkey| !h.is_plain_backspace() && h.matches(code, ctrl, alt, shift, meta);
        hit(self.undo_key()) || (self.undo_hotkey() != self.undo_key() && hit(self.undo_hotkey()))
    }

    fn save_learned(&mut self) {
        let events = self.engine.take_learned();
        let mut changed = false;
        for l in &events {
            changed |= self.config.apply_learn(l);
        }
        if changed {
            self.save();
        }
    }

    pub fn current_layout(&self) -> Option<Lang> {
        self.layout
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn current_word_len(&self) -> usize {
        self.engine.current_len()
    }

    pub fn active_is_exception(&self) -> bool {
        self.app.as_deref().is_some_and(|a| is_own_app(a) || self.config.is_exception(a))
    }

    fn learn(&mut self, app: &str, lang: Lang) {
        if !self.config.learns_layouts() {
            return;
        }
        if is_hidden_app(app) {
            return;
        }
        if self.config.layout_for(app).is_some() {
            if self.config.prefer_app_path(app) {
                self.save();
            }
            return;
        }
        if self.config.set_layout(app, lang) {
            log::info!("learned layout {lang} for app {app}");
            self.save();
        }
    }

    fn save(&mut self) {
        if let Some(p) = &self.path {
            match self.config.save(p) {
                Ok(()) => {
                    self.config_mtime = std::fs::metadata(p).ok().and_then(|m| m.modified().ok());
                    self.launches_dirty = false;
                    self.last_launch_save = Instant::now();
                }
                Err(e) => log::warn!("cannot save config {}: {e}", p.display()),
            }
        }
    }

    fn flush_launches(&mut self) {
        if self.launches_dirty && self.last_launch_save.elapsed() >= Duration::from_secs(8) {
            self.save();
        }
    }

    fn maybe_reload(&mut self) {
        if self.last_reload_check.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.last_reload_check = Instant::now();
        let Some(p) = &self.path else { return };
        let mtime = std::fs::metadata(p).ok().and_then(|m| m.modified().ok());
        if mtime.is_some() && mtime != self.config_mtime {
            match std::fs::read_to_string(p).and_then(|s| Config::from_json(&s)) {
                Ok(mut c) => {
                    log::info!("config reloaded");
                    if self.launches_dirty {
                        for (k, v) in &self.config.app_launches {
                            let entry = c.app_launches.entry(k.clone()).or_insert(0);
                            *entry = (*entry).max(*v);
                        }
                    }
                    self.engine.options = c.engine_options();
                    self.config = c;
                    self.refresh_preferred_lang();
                }
                Err(e) => log::warn!("config changed but is invalid, keeping old one: {e}"),
            }
            self.config_mtime = mtime;
        }
    }

    fn refresh_preferred_lang(&mut self) {
        self.engine.options.preferred_lang = self.app.as_deref().and_then(|a| self.config.layout_for(a));
    }

    pub fn tick(&mut self, app: Option<&str>, layout: Option<Lang>) -> Vec<Command> {
        self.maybe_reload();
        if let Some((_, t)) = self.expected {
            if t.elapsed() > EXPECT_WINDOW {
                self.expected = None;
            }
        }
        let mut out = Vec::new();
        let app_changed = app != self.app.as_deref();
        if app_changed {
            if let (Some(prev), Some(l)) = (self.app.clone(), self.layout) {
                if self.config.layout_for(&prev).is_none() {
                    self.learn(&prev, l);
                }
            }
            self.engine.reset();
            self.replacement_pending = false;
            self.app = app.map(str::to_string);
            self.refresh_preferred_lang();
            self.layout = layout;
            self.expected = None;
            if let Some(a) = app {
                if self.config.layout_for(a).is_some() {
                    self.config.record_launch(a);
                    self.launches_dirty = true;
                }
                if let Some(want) = self.config.layout_for(a) {
                    log::debug!("focus: applying remembered layout {want}");
                    self.expected = Some((want, Instant::now()));
                    out.push(Command::SwitchLayout(want));
                }
            }
            return out;
        }
        if layout != self.layout {
            self.layout = layout;
            if self.expected.is_none() && !self.replacement_pending {
                if let (Some(l), Some(a)) = (layout, self.app.clone()) {
                    self.learn(&a, l);
                }
            }
        }
        if !self.replacement_pending {
            if let Some((want, _)) = self.expected {
                out.push(Command::SwitchLayout(want));
            }
        }
        self.refresh_preferred_lang();
        self.flush_launches();
        out
    }

    pub fn on_input(&mut self, input: Input) -> Vec<Command> {
        self.refresh_preferred_lang();
        if matches!(input, Input::Summon) {
            return vec![Command::SummonGui];
        }
        if matches!(input, Input::Pause) {
            self.config.paused = !self.config.paused;
            self.save();
            return vec![];
        }
        if self.active_is_exception() {
            self.engine.reset();
            return vec![];
        }
        if self.config.paused && matches!(input, Input::Key { .. }) {
            self.engine.reset();
            return vec![];
        }
        let rep = match input {
            Input::Key { key, modifiers } => self.engine.feed(key, modifiers),
            Input::Hotkey => match self.engine.manual_convert(self.layout.unwrap_or(Lang::En)) {
                Some(r) => Some(r),
                None => {
                    self.engine.reset();
                    return vec![Command::ConvertSelection];
                }
            },
            Input::Undo => self.engine.undo_last(self.layout.unwrap_or(Lang::En)),
            Input::Summon | Input::Pause => return vec![],
        };
        let nudge = self.engine.take_layout_nudge();
        self.save_learned();
        match rep {
            Some(r) => {
                self.replacement_pending = true;
                if matches!(input, Input::Key { .. } | Input::Hotkey) {
                    if let Some((typed, fixed)) = self.engine.last_correction() {
                        self.last_correction = Some((typed.to_string(), fixed.to_string()));
                    }
                }
                vec![Command::Replace(r)]
            }
            None => {
                if let Some(lang) = nudge {
                    self.layout = Some(lang);
                    self.expected = Some((lang, Instant::now()));
                    vec![Command::SwitchLayout(lang)]
                } else {
                    vec![]
                }
            }
        }
    }

    pub fn replace_succeeded(&mut self, lang: Lang) {
        self.replacement_pending = false;
        self.layout = Some(lang);
        self.expected = Some((lang, Instant::now()));
    }

    pub fn replace_failed(&mut self) {
        self.replacement_pending = false;
        self.engine.reset();
        self.expected = None;
    }
}

fn is_own_app(app: &str) -> bool {
    let a = app.to_ascii_lowercase();
    a == "typed.exe" || a.ends_with("\\typed.exe") || a.ends_with("/typed") || a.ends_with("\\typed")
        || a.contains("layout-keeper.exe") || a.contains("layout-keeper-bin") || a.contains("app.layoutkeeper")
        || a.ends_with("/layout-keeper") || a.ends_with("\\layout-keeper")
}
