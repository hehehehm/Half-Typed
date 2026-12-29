
use crate::app_id::is_ephemeral_app;
use layout_keeper_core::config::exe_name;
use crate::picker::{Kind as PickKind, Offer, Press};
use layout_keeper_core::candidates;
use layout_keeper_core::{Config, Engine, ExceptionMode, Hotkey, HotkeyCode, Key, Lang, PickMode, Replacement};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Key { key: Key, modifiers: bool },
    Hotkey,
    Undo,
    Summon,
    Pause,
    AddWord,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    SwitchLayout(Lang),
    Replace(Replacement),
    SummonGui,
    ConvertSelection,
    AddSelectedWord,
}

pub struct Controller {
    pub config: Config,
    path: Option<PathBuf>,
    engine: Engine,
    app: Option<String>,
    layout: Option<Lang>,
    expected: Option<(Lang, Instant)>,
    apply_since: Option<Instant>,
    self_switch: Option<Lang>,
    hands_off: bool,
    hands_off_seen_other: bool,
    own_focus: bool,
    layout_hold: Option<(Lang, u8)>,
    replacement_pending: bool,
    config_text: Option<String>,
    synced: serde_json::Value,
    bad_text: Option<String>,
    last_reload_check: Instant,
    launches_dirty: bool,
    last_launch_save: Instant,
    last_correction: Option<(String, String)>,
    reapply: Option<(Option<String>, Lang)>,
    request_stamp: Option<SystemTime>,
    window: isize,
    window_changed: bool,
    offer: Option<crate::picker::Offer>,
    offer_gen: u64,
    typed_here: usize,
}

impl Controller {
    pub fn new(config: Config, path: Option<PathBuf>) -> Self {
        layout_keeper_core::lexicon::warm();
        let engine = Engine::new(config.engine_options());
        let request_stamp = request_path(path.as_deref()).and_then(|p| std::fs::metadata(p).ok()?.modified().ok());
        let config_text = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok());
        let synced = config.snapshot();
        Controller {
            config,
            synced,
            path,
            engine,
            app: None,
            layout: None,
            expected: None,
            apply_since: None,
            self_switch: None,
            hands_off: false,
            hands_off_seen_other: false,
            own_focus: false,
            layout_hold: None,
            replacement_pending: false,
            config_text,
            bad_text: None,
            last_reload_check: Instant::now(),
            launches_dirty: false,
            last_launch_save: Instant::now(),
            last_correction: None,
            reapply: None,
            request_stamp,
            window: 0,
            window_changed: false,
            offer: None,
            offer_gen: 0,
            typed_here: 0,
        }
    }

    pub fn set_window(&mut self, window: isize) {
        if window != 0 && window != self.window {
            if self.window != 0 {
                self.window_changed = true;
            }
            self.window = window;
        }
    }

    pub fn hotkey(&self) -> Hotkey {
        self.config.hotkey
    }

    pub fn summon_hotkey(&self) -> Hotkey {
        self.config.summon_hotkey
    }

    pub fn dict_hotkey(&self) -> Option<Hotkey> {
        self.config.dict_hotkey
    }

    pub fn pause_hotkey(&self) -> Option<Hotkey> {
        self.config.pause_hotkey
    }

    pub fn context_changed(&mut self) {
        self.engine.reset();
        self.typed_here = 0;
        self.set_offer(None);
    }

    fn count_key(&mut self, key: Key) {
        match key {
            Key::Char(_) | Key::Boundary(_) => self.typed_here += 1,
            Key::Backspace => self.typed_here = self.typed_here.saturating_sub(1),
            Key::Reset => self.typed_here = 0,
            Key::Poison => {}
        }
    }

    fn guard(&mut self, r: Replacement) -> Option<Replacement> {
        let fits = self.typed_here > 0 && r.delete <= self.typed_here && r.insert.chars().count() <= r.delete + 2;
        if !fits {
            log::warn!("replacement dropped: delete {} insert {} typed here {}", r.delete, r.insert.chars().count(), self.typed_here);
            self.engine.reset();
            return None;
        }
        self.typed_here = self.typed_here - r.delete + r.insert.chars().count();
        Some(r)
    }

    pub fn offer(&self) -> Option<&Offer> {
        self.offer.as_ref()
    }

    pub fn offer_gen(&self) -> u64 {
        self.offer_gen
    }

    fn set_offer(&mut self, o: Option<Offer>) {
        if self.offer.is_none() && o.is_none() {
            return;
        }
        self.offer = o;
        self.offer_gen += 1;
    }

    fn make_offer(&mut self, kind: PickKind, typed: &str, applied: Option<&str>) {
        let list = candidates::pick(&candidates::rank(typed, applied), 5);
        if list.len() < 2 {
            return;
        }
        let original = list.iter().position(|c| c.kind == candidates::Kind::Original).unwrap_or(list.len() - 1);
        let items: Vec<String> = list.into_iter().map(|c| c.text).collect();
        self.set_offer(Some(Offer::new(kind, items, original)));
    }

    fn consider_offer(&mut self, corrected: bool) {
        let mode = self.config.pick_mode;
        if mode == PickMode::Off {
            return;
        }
        let Some((typed, shown)) = self.engine.last_word() else { return };
        if self.engine.is_banned(&typed) {
            return;
        }
        if corrected && typed != shown {
            match mode {
                PickMode::Bar => self.make_offer(PickKind::Bar, &typed, Some(&shown)),
                PickMode::List if candidates::doubtful(&typed, Some(&shown)) => self.make_offer(PickKind::List, &typed, Some(&shown)),
                _ => {}
            }
        } else if !corrected && mode == PickMode::List && typed == shown && candidates::doubtful(&typed, None) {
            self.make_offer(PickKind::List, &typed, None);
        }
    }

    pub fn offer_press(&mut self, p: Press) -> Option<Vec<Command>> {
        let o = self.offer.as_mut()?;
        let n = o.items.len();
        let pick = match (o.kind, p) {
            (PickKind::List, Press::Next) => {
                o.active = (o.active + 1) % n;
                self.offer_gen += 1;
                return Some(vec![]);
            }
            (PickKind::List, Press::Prev) => {
                o.active = (o.active + n - 1) % n;
                self.offer_gen += 1;
                return Some(vec![]);
            }
            (PickKind::List, Press::Cancel) => {
                self.set_offer(None);
                return Some(vec![]);
            }
            (PickKind::List, Press::Choose) => o.active,
            (PickKind::List, Press::Pick(i)) | (PickKind::Bar, Press::AltPick(i)) | (_, Press::Click(i)) if i < n => i,
            _ => return None,
        };
        let text = o.items[pick].clone();
        self.set_offer(None);
        self.engine.remember_never_correct(&text);
        let typed = self.engine.last_word().map(|w| w.0);
        let rep = self.engine.replace_last(&text).and_then(|r| self.guard(r));
        self.save_learned();
        match rep {
            Some(r) => {
                self.replacement_pending = true;
                if let Some(t) = typed.filter(|t| *t != text) {
                    self.last_correction = Some((t, text));
                }
                Some(vec![Command::Replace(r)])
            }
            None => Some(vec![]),
        }
    }

    pub fn take_last_correction(&mut self) -> Option<(String, String)> {
        let pair = self.last_correction.take()?;
        if self.config.save_recent && !crate::platform::is_secret_field() {
            let app = self.app.as_deref().unwrap_or("");
            let name = crate::icons::basename(app);
            crate::recent::record(if name.is_empty() { "—" } else { name }, &pair.0, &pair.1);
        }
        Some(pair)
    }

    pub fn has_fresh_fix(&self) -> bool {
        self.engine.has_fresh_fix()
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
        if events.is_empty() {
            return;
        }
        self.reload_now();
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

    pub fn active_exception_mode(&self) -> Option<ExceptionMode> {
        let a = self.app.as_deref()?;
        if is_own_app(a) {
            return Some(ExceptionMode::All);
        }
        self.config.exception_mode(a)
    }

    pub fn active_is_exception(&self) -> bool {
        self.active_exception_mode().is_some()
    }

    fn correction_allowed(&self) -> bool {
        self.active_exception_mode().is_none_or(|m| m.corrects())
    }

    pub fn switching_allowed(&self) -> bool {
        self.active_exception_mode().is_none_or(|m| m.switches())
    }

    fn learn(&mut self, app: &str, lang: Lang) {
        if !self.config.learns_layouts() {
            return;
        }
        if self.config.exception_mode(app).is_some_and(|m| !m.switches()) {
            return;
        }
        if is_ephemeral_app(app) {
            return;
        }
        self.reload_now();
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
        let Some(p) = self.path.clone() else { return };
        let before = self.config.to_json();
        match self.config.save_merged(&p, &mut self.synced) {
            Ok(text) => {
                self.config_text = Some(text);
                if before != self.config.to_json() {
                    self.engine.options = self.config.engine_options();
                    self.refresh_preferred_lang();
                }
                self.launches_dirty = false;
                self.last_launch_save = Instant::now();
            }
            Err(e) => log::warn!("cannot save config {}: {e}", p.display()),
        }
    }

    fn flush_launches(&mut self) {
        if self.launches_dirty && self.last_launch_save.elapsed() >= Duration::from_secs(8) {
            self.reload_now();
            self.save();
        }
    }

    fn poll_request(&mut self) {
        let Some(p) = request_path(self.path.as_deref()) else { return };
        let stamp = std::fs::metadata(&p).ok().and_then(|m| m.modified().ok());
        if stamp.is_none() || stamp == self.request_stamp {
            return;
        }
        self.request_stamp = stamp;
        let Ok(text) = std::fs::read_to_string(&p) else { return };
        let Some((nonce, rest)) = text.trim_end().split_once('\t') else { return };
        let Some((code, app)) = rest.split_once('\t') else { return };
        let Some(lang) = Lang::parse(code) else { return };
        let fresh = nonce.parse::<u128>().ok().is_some_and(|n| {
            let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
            now.saturating_sub(n) < 10_000
        });
        if fresh && !app.is_empty() {
            self.reapply = Some((Some(app.to_string()), lang));
        }
    }

    fn maybe_reload(&mut self) {
        if self.last_reload_check.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.last_reload_check = Instant::now();
        self.reload_now();
    }

    fn reload_now(&mut self) {
        let Some(p) = self.path.clone() else { return };
        let Ok(text) = std::fs::read_to_string(&p) else { return };
        if self.config_text.as_deref() == Some(text.as_str()) {
            return;
        }
        if !self.launches_dirty && self.config.snapshot() != self.synced {
            self.save();
            return;
        }
        let before = self.app.as_deref().and_then(|a| self.config.layout_for(a));
        match Config::from_json(&text) {
            Ok(mut c) => {
                log::info!("config reloaded");
                self.synced = c.snapshot();
                if self.launches_dirty {
                    for (k, v) in &self.config.app_launches {
                        let entry = c.app_launches.entry(k.clone()).or_insert(0);
                        *entry = (*entry).max(*v);
                    }
                }
                self.engine.options = c.engine_options();
                crate::picker::set_look(crate::gui::v5::skins::picker_look(&c.skin, c.light_theme));
                self.config = c;
                self.config_text = Some(text);
                self.bad_text = None;
                self.refresh_preferred_lang();
                let after = self.app.as_deref().and_then(|a| self.config.layout_for(a));
                if after.is_some() && after != before {
                    self.reapply = after.map(|l| (self.app.clone(), l));
                }
            }
            Err(e) => {
                if self.bad_text.as_deref() != Some(text.as_str()) {
                    log::warn!("config changed but is invalid, keeping old one: {e}");
                    Config::quarantine(&p);
                    self.bad_text = Some(text);
                }
            }
        }
    }

    fn pinned_lang(&self) -> Option<Lang> {
        self.app.as_deref().and_then(|a| self.config.layout_for(a))
    }

    fn refresh_preferred_lang(&mut self) {
        if self.hands_off && self.pinned_lang().is_some() {
            self.engine.options.preferred_lang = self.layout;
            return;
        }
        self.engine.options.preferred_lang = self.pinned_lang();
    }

    fn hands_off_blocks(&self) -> bool {
        self.hands_off && self.pinned_lang().is_some()
    }

    fn observe_hands_off_layout(&mut self, layout: Option<Lang>) {
        if !self.hands_off {
            return;
        }
        let Some(want) = self.pinned_lang() else { return };
        let Some(l) = layout else { return };
        if l != want {
            self.hands_off_seen_other = true;
        } else if self.hands_off_seen_other {
            self.hands_off = false;
            self.hands_off_seen_other = false;
        }
    }

    pub fn user_switched_layout(&mut self) {
        if self.hands_off && self.hands_off_seen_other && self.pinned_lang().is_some() && self.layout == self.pinned_lang() {
            self.hands_off = false;
            self.hands_off_seen_other = false;
        } else {
            self.hands_off = true;
            if let (Some(want), Some(l)) = (self.pinned_lang(), self.layout) {
                if l != want {
                    self.hands_off_seen_other = true;
                }
            }
        }
        self.apply_since = None;
        self.self_switch = None;
        self.layout_hold = None;
        self.expected = None;
        self.engine.reset();
    }

    pub fn tick(&mut self, app: Option<&str>, layout: Option<Lang>) -> Vec<Command> {
        if self.offer.as_ref().is_some_and(|o| o.expired()) {
            self.set_offer(None);
        }
        self.maybe_reload();
        self.poll_request();
        let mut out = Vec::new();
        let own_now = app.is_some_and(|a| is_own_app(a));
        let window_changed = std::mem::take(&mut self.window_changed) && !own_now;
        let same_exe = match (app, self.app.as_deref()) {
            (Some(a), Some(b)) => exe_name(a) == exe_name(b),
            (None, None) => true,
            _ => false,
        };
        let back_from_own = self.own_focus && !own_now && app.is_some();
        let app_changed = !own_now && app.is_some() && (!same_exe || window_changed || back_from_own);
        let mut forced: Option<Lang> = None;
        if let Some((target, want)) = self.reapply.clone() {
            let effective = if own_now || app.is_none() { self.app.as_deref() } else { app };
            let same_app = match (target.as_deref(), effective) {
                (Some(t), Some(a)) => exe_name(t) == exe_name(a),
                _ => false,
            };
            if same_app {
                self.reapply = None;
                self.hands_off = false;
                self.hands_off_seen_other = false;
                self.layout_hold = None;
                self.expected = None;
                if own_now {
                    self.self_switch = Some(want);
                    self.apply_since = Some(Instant::now());
                    out.push(Command::SwitchLayout(want));
                    self.own_focus = true;
                    return out;
                }
                if app_changed {
                    forced = Some(want);
                } else {
                    self.layout = layout;
                    if layout != Some(want) {
                        self.apply_since = Some(Instant::now());
                        self.self_switch = Some(want);
                        out.push(Command::SwitchLayout(want));
                    }
                    return out;
                }
            }
        }
        if own_now {
            self.own_focus = true;
            self.refresh_preferred_lang();
            self.flush_launches();
            return out;
        }
        self.own_focus = false;
        if app_changed {
            if let (Some(prev), Some(l)) = (self.app.clone(), self.layout) {
                if self.config.layout_for(&prev).is_none() {
                    self.learn(&prev, l);
                }
            }
            self.engine.reset();
            self.typed_here = 0;
            self.replacement_pending = false;
            self.hands_off = false;
            self.hands_off_seen_other = false;
            self.apply_since = None;
            self.self_switch = None;
            self.layout_hold = None;
            self.expected = None;
            self.app = app.map(str::to_string);
            self.refresh_preferred_lang();
            self.layout = layout;
            if let Some(a) = app {
                if let Some(want) = forced.or_else(|| self.config.layout_for(a)).filter(|_| self.switching_allowed()) {
                    self.config.record_launch(a);
                    self.launches_dirty = true;
                    if layout != Some(want) {
                        self.apply_since = Some(Instant::now());
                        self.self_switch = Some(want);
                        out.push(Command::SwitchLayout(want));
                    }
                }
            }
            return out;
        }
        if self.hands_off {
            self.layout = layout;
            self.observe_hands_off_layout(layout);
            self.refresh_preferred_lang();
            self.flush_launches();
            return out;
        }
        if let Some(sw) = self.self_switch {
            if layout == Some(sw) || self.apply_since.is_some_and(|t| t.elapsed() > Duration::from_millis(600)) {
                self.self_switch = None;
                self.apply_since = None;
                self.layout = layout;
            }
        } else if layout != self.layout {
            if let Some(l) = layout {
                let n = match self.layout_hold {
                    Some((prev, n)) if prev == l => n.saturating_add(1),
                    _ => 0,
                };
                if n >= 8 {
                    self.user_switched_layout();
                    self.layout = Some(l);
                } else {
                    self.layout_hold = Some((l, n));
                }
            }
        } else {
            self.layout_hold = None;
        }
        self.refresh_preferred_lang();
        self.flush_launches();
        out
    }

    pub fn on_input(&mut self, input: Input) -> Vec<Command> {
        self.refresh_preferred_lang();
        if let Input::Key { key, .. } = input {
            self.set_offer(None);
            self.count_key(key);
        }
        if self.own_focus && !matches!(input, Input::Summon | Input::Pause) {
            return vec![];
        }
        if matches!(input, Input::Summon) {
            return vec![Command::SummonGui];
        }
        if matches!(input, Input::AddWord) {
            return vec![Command::AddSelectedWord];
        }
        if matches!(input, Input::Pause) {
            self.reload_now();
            self.config.paused = !self.config.paused;
            self.save();
            return vec![];
        }
        if self.active_exception_mode() == Some(ExceptionMode::All) {
            self.engine.reset();
            return vec![];
        }
        if self.config.paused && matches!(input, Input::Key { .. }) {
            self.engine.reset();
            return vec![];
        }
        if let (Some(l), None) = (self.layout, self.self_switch) {
            self.engine.note_layout(l);
        }
        self.set_offer(None);
        let boundary = matches!(input, Input::Key { key: Key::Boundary(_), .. }) || matches!(input, Input::Key { key: Key::Char(c), .. } if c.is_whitespace());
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
            Input::Summon | Input::Pause | Input::AddWord => return vec![],
        };
        let nudge = self.engine.take_layout_nudge().filter(|_| self.switching_allowed());
        self.save_learned();
        let auto = matches!(input, Input::Key { .. });
        let rep = rep.and_then(|r| self.guard(r));
        let rep = if auto && !self.correction_allowed() && rep.is_some() {
            self.engine.reset();
            self.typed_here = 0;
            None
        } else {
            rep
        };
        let rep = if self.hands_off_blocks() && auto {
            if rep.is_some() {
                self.engine.reset();
            }
            None
        } else {
            rep
        };
        match rep {
            Some(r) => {
                self.replacement_pending = true;
                if matches!(input, Input::Key { .. } | Input::Hotkey) {
                    if let Some((typed, fixed)) = self.engine.last_correction() {
                        self.last_correction = Some((typed.to_string(), fixed.to_string()));
                    }
                }
                if matches!(input, Input::Key { .. }) {
                    self.consider_offer(true);
                }
                vec![Command::Replace(r)]
            }
            None => {
                if boundary && self.correction_allowed() {
                    self.consider_offer(false);
                }
                if let Some(lang) = nudge {
                    if self.hands_off {
                        vec![]
                    } else {
                        self.layout = Some(lang);
                        self.self_switch = Some(lang);
                        self.expected = None;
                        vec![Command::SwitchLayout(lang)]
                    }
                } else {
                    vec![]
                }
            }
        }
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn seed(&mut self, left: &str, right: Option<char>) -> bool {
        if self.own_focus || self.hands_off || self.config.paused || !self.correction_allowed() || self.engine.current_len() > 0 {
            return false;
        }
        self.refresh_preferred_lang();
        self.engine.seed(left, right);
        self.typed_here = self.engine.current_len();
        self.engine.current_len() > 0
    }

    pub fn replace_succeeded(&mut self, lang: Lang) {
        self.replacement_pending = false;
        self.expected = None;
        if self.layout != Some(lang) && self.switching_allowed() {
            self.self_switch = Some(lang);
            self.apply_since = Some(Instant::now());
        }
    }

    pub fn replace_failed(&mut self) {
        self.replacement_pending = false;
        self.typed_here = 0;
        self.engine.reset();
        self.expected = None;
    }
}

fn request_path(config: Option<&std::path::Path>) -> Option<PathBuf> {
    Some(config?.with_file_name("layout-request"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingStep {
    Confirmed,
    Drop,
    Retry,
}

pub fn pending_switch_step(same_window: bool, current: Option<Lang>, want: Lang, elapsed_ms: u64, tries: u8, user_switched: bool) -> PendingStep {
    if user_switched || !same_window || elapsed_ms > 600 || tries >= 5 {
        return PendingStep::Drop;
    }
    if current == Some(want) {
        return PendingStep::Confirmed;
    }
    PendingStep::Retry
}

pub fn request_layout(config: &std::path::Path, app: &str, lang: Lang) {
    let nonce = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let body = format!("{nonce}\t{}\t{app}\n", lang.code());
    let p = config.with_file_name("layout-request");
    let tmp = config.with_file_name("layout-request.tmp");
    if std::fs::write(&tmp, body).is_ok() {
        let _ = std::fs::rename(&tmp, &p);
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn seed_belongs(left: &str, field: &str) -> bool {
    let line = left.trim_end_matches(['\r', '\n']).rsplit(['\r', '\n']).next().unwrap_or("");
    !line.is_empty() && field.contains(line)
}

pub(crate) fn is_own_app(app: &str) -> bool {
    let a = app.to_ascii_lowercase();
    a == "typed.exe" || a.ends_with("\\typed.exe") || a.ends_with("/typed") || a.ends_with("\\typed")
        || a.contains("layout-keeper.exe") || a.contains("layout-keeper-bin") || a.contains("app.layoutkeeper")
        || a.ends_with("/layout-keeper") || a.ends_with("\\layout-keeper")
}

#[cfg(test)]
mod reapply_tests {
    use super::*;

    #[test]
    fn saved_layout_change_is_applied_to_current_app() {
        let dir = std::env::temp_dir().join(format!("typed-reapply-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("config.json");
        let mut cfg = Config::default();
        cfg.set_layout("telegram.exe", Lang::Ru);
        cfg.save(&path).unwrap();
        let mut c = Controller::new(cfg.clone(), Some(path.clone()));
        let first = c.tick(Some("telegram.exe"), Some(Lang::Ru));
        assert!(first.iter().all(|x| !matches!(x, Command::SwitchLayout(_))));
        std::thread::sleep(Duration::from_millis(30));
        cfg.set_layout("telegram.exe", Lang::En);
        cfg.save(&path).unwrap();
        c.last_reload_check = Instant::now() - Duration::from_secs(5);
        let own = c.tick(Some("typed.exe"), Some(Lang::Ru));
        assert!(own.iter().any(|x| matches!(x, Command::SwitchLayout(Lang::En))));
        assert_eq!(c.config.layout_for("telegram.exe"), Some(Lang::En));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn layout_request_while_typed_is_foreground_switches_tracked_app() {
        let dir = std::env::temp_dir().join(format!("typed-request-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("config.json");
        let mut cfg = Config::default();
        cfg.set_layout("grok bot.exe", Lang::Ru);
        cfg.save(&path).unwrap();
        let mut c = Controller::new(cfg.clone(), Some(path.clone()));
        c.tick(Some("grok bot.exe"), Some(Lang::Ru));
        c.tick(Some("typed.exe"), Some(Lang::Ru));
        std::thread::sleep(Duration::from_millis(30));
        cfg.set_layout("grok bot.exe", Lang::En);
        cfg.save(&path).unwrap();
        request_layout(&path, "grok bot.exe", Lang::En);
        let own = c.tick(Some("typed.exe"), Some(Lang::Ru));
        assert!(own.iter().any(|x| matches!(x, Command::SwitchLayout(Lang::En))));
        let again = c.tick(Some("typed.exe"), Some(Lang::Ru));
        assert!(again.iter().all(|x| !matches!(x, Command::SwitchLayout(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn layout_request_for_other_saved_app_applies_when_it_becomes_active() {
        let dir = std::env::temp_dir().join(format!("typed-request-other-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("config.json");
        let mut cfg = Config::default();
        cfg.set_layout("grok bot.exe", Lang::Ru);
        cfg.set_layout("telegram.exe", Lang::Ru);
        cfg.save(&path).unwrap();
        let mut c = Controller::new(cfg.clone(), Some(path.clone()));
        c.tick(Some("grok bot.exe"), Some(Lang::Ru));
        std::thread::sleep(Duration::from_millis(30));
        cfg.set_layout("telegram.exe", Lang::En);
        cfg.save(&path).unwrap();
        request_layout(&path, "telegram.exe", Lang::En);
        let own = c.tick(Some("typed.exe"), Some(Lang::Ru));
        assert!(own.iter().all(|x| !matches!(x, Command::SwitchLayout(_))));
        let tg = c.tick(Some("telegram.exe"), Some(Lang::Ru));
        assert!(tg.iter().any(|x| matches!(x, Command::SwitchLayout(Lang::En))));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod activation_tests {
    use super::*;

    fn switches(cmds: &[Command]) -> Vec<Lang> {
        cmds.iter().filter_map(|c| match c {
            Command::SwitchLayout(l) => Some(*l),
            _ => None,
        }).collect()
    }

    #[test]
    fn saved_layout_is_restored_on_every_activation() {
        let mut cfg = Config::default();
        cfg.set_layout("appb.exe", Lang::Ru);
        let mut c = Controller::new(cfg, None);
        c.set_window(1);
        assert!(switches(&c.tick(Some("appa.exe"), Some(Lang::En))).is_empty());
        c.set_window(2);
        assert_eq!(switches(&c.tick(Some("appb.exe"), Some(Lang::En))), vec![Lang::Ru]);
        assert_eq!(switches(&c.tick(Some("appb.exe"), Some(Lang::Ru))), vec![]);
        c.set_window(3);
        c.tick(Some("telegram.exe"), Some(Lang::Ru));
        c.set_window(4);
        c.tick(Some("firefox.exe"), Some(Lang::En));
        c.set_window(2);
        assert_eq!(switches(&c.tick(Some("appb.exe"), Some(Lang::En))), vec![Lang::Ru]);
    }

    #[test]
    fn saved_layout_is_sent_once_without_retries() {
        let mut cfg = Config::default();
        cfg.set_layout("appb.exe", Lang::Ru);
        let mut c = Controller::new(cfg, None);
        c.set_window(1);
        c.tick(Some("appa.exe"), Some(Lang::En));
        c.set_window(2);
        assert_eq!(switches(&c.tick(Some("appb.exe"), Some(Lang::En))), vec![Lang::Ru]);
        for _ in 0..5 {
            assert!(switches(&c.tick(Some("appb.exe"), Some(Lang::En))).is_empty());
        }
        c.hands_off = true;
        assert!(switches(&c.tick(Some("appb.exe"), Some(Lang::En))).is_empty());
    }

    #[test]
    fn hands_off_holds_while_typing() {
        let mut c = Controller::new(Config::default(), None);
        c.tick(Some("appa.exe"), Some(Lang::En));
        c.user_switched_layout();
        assert!(c.hands_off);
        c.on_input(Input::Key { key: Key::Char('a'), modifiers: false });
        c.on_input(Input::Key { key: Key::Char(' '), modifiers: false });
        assert!(c.hands_off);
    }

    #[test]
    fn hands_off_keeps_user_layout_and_does_not_autocorrect() {
        let mut cfg = Config::default();
        cfg.set_layout("d:\\grok bot\\grok bot.exe", Lang::Ru);
        cfg.boldness = layout_keeper_core::Boldness::Cautious;
        let mut c = Controller::new(cfg, None);
        c.set_window(1);
        c.tick(Some("d:\\grok bot\\grok bot.exe"), Some(Lang::En));
        c.layout = Some(Lang::En);
        c.user_switched_layout();
        assert!(c.hands_off);
        c.tick(Some("d:\\grok bot\\grok bot.exe"), Some(Lang::En));
        assert!(c.hands_off);
        let cmds = c.tick(Some("d:\\grok bot\\grok bot.exe"), Some(Lang::En));
        assert!(c.hands_off);
        assert!(!cmds.iter().any(|x| matches!(x, Command::SwitchLayout(_))), "{cmds:?}");
        assert_eq!(c.engine.options.preferred_lang, Some(Lang::En));
        for w in ["hf,jnftn ", ",kznm! ", "xbybnm "] {
            let cmds = type_word(&mut c, w);
            assert!(!cmds.iter().any(|x| matches!(x, Command::Replace(_) | Command::SwitchLayout(_))), "{w} {cmds:?}");
            assert!(c.hands_off);
        }
    }

    #[test]
    fn hands_off_survives_long_pause_and_typing() {
        let mut cfg = Config::default();
        cfg.set_layout("appb.exe", Lang::Ru);
        let mut c = Controller::new(cfg, None);
        c.set_window(1);
        c.tick(Some("appb.exe"), Some(Lang::Ru));
        c.user_switched_layout();
        c.tick(Some("appb.exe"), Some(Lang::Ru));
        c.tick(Some("appb.exe"), Some(Lang::En));
        assert!(c.hands_off && c.hands_off_seen_other);
        std::thread::sleep(Duration::from_millis(5100));
        for _ in 0..3 {
            let cmds = c.tick(Some("appb.exe"), Some(Lang::En));
            assert!(cmds.is_empty(), "{cmds:?}");
        }
        let cmds = type_word(&mut c, "ghbdtn ");
        assert!(!cmds.iter().any(|x| matches!(x, Command::Replace(_) | Command::SwitchLayout(_))), "{cmds:?}");
        assert!(c.hands_off);
        assert_eq!(c.engine.options.preferred_lang, Some(Lang::En));
    }

    #[test]
    fn hands_off_ends_when_user_switches_back_to_pinned_layout() {
        let mut cfg = Config::default();
        cfg.set_layout("appb.exe", Lang::Ru);
        let mut c = Controller::new(cfg, None);
        c.set_window(1);
        c.tick(Some("appb.exe"), Some(Lang::Ru));
        c.user_switched_layout();
        c.tick(Some("appb.exe"), Some(Lang::Ru));
        assert!(c.hands_off && !c.hands_off_seen_other);
        c.tick(Some("appb.exe"), Some(Lang::En));
        assert!(c.hands_off && c.hands_off_seen_other);
        c.user_switched_layout();
        c.tick(Some("appb.exe"), Some(Lang::En));
        assert!(c.hands_off);
        let cmds = c.tick(Some("appb.exe"), Some(Lang::Ru));
        assert!(!c.hands_off);
        assert!(cmds.is_empty(), "{cmds:?}");
        assert_eq!(c.engine.options.preferred_lang, Some(Lang::Ru));
        let cmds = type_word(&mut c, "ghbdtn ");
        assert!(cmds.iter().any(|x| matches!(x, Command::Replace(r) if r.insert == "привет ")), "{cmds:?}");
    }

    #[test]
    fn hands_off_in_app_without_pinned_layout_keeps_correction() {
        let mut c = Controller::new(Config::default(), None);
        c.set_window(1);
        c.tick(Some("appa.exe"), Some(Lang::En));
        c.layout = Some(Lang::En);
        c.user_switched_layout();
        assert!(c.hands_off);
        let cmds = type_word(&mut c, "ghbdtn ");
        assert!(cmds.iter().any(|x| matches!(x, Command::Replace(r) if r.insert == "привет ")), "{cmds:?}");
    }

    #[test]
    fn hands_off_resets_when_app_changes() {
        let mut cfg = Config::default();
        cfg.set_layout("appb.exe", Lang::Ru);
        cfg.set_layout("appc.exe", Lang::Ru);
        let mut c = Controller::new(cfg, None);
        c.set_window(1);
        c.tick(Some("appb.exe"), Some(Lang::Ru));
        c.user_switched_layout();
        c.tick(Some("appb.exe"), Some(Lang::En));
        assert!(c.hands_off);
        c.set_window(2);
        let cmds = c.tick(Some("appc.exe"), Some(Lang::En));
        assert!(!c.hands_off);
        assert!(cmds.iter().any(|x| matches!(x, Command::SwitchLayout(Lang::Ru))), "{cmds:?}");
    }

    #[test]
    fn entering_grok_bot_applies_pinned_layout_without_hands_off() {
        let mut cfg = Config::default();
        cfg.set_layout("d:\\grok bot\\grok bot.exe", Lang::Ru);
        let mut c = Controller::new(cfg, None);
        c.set_window(1);
        c.tick(Some("appa.exe"), Some(Lang::En));
        c.set_window(2);
        let cmds = c.tick(Some("d:\\grok bot\\grok bot.exe"), Some(Lang::En));
        assert!(!c.hands_off);
        assert!(cmds.iter().any(|x| matches!(x, Command::SwitchLayout(Lang::Ru))), "{cmds:?}");
        c.tick(Some("d:\\grok bot\\grok bot.exe"), Some(Lang::Ru));
        assert!(!c.hands_off);
        let cmds = type_word(&mut c, "ghbdtn ");
        assert!(cmds.iter().any(|x| matches!(x, Command::Replace(r) if r.insert == "привет ")), "{cmds:?}");
    }

    fn type_word(c: &mut Controller, w: &str) -> Vec<Command> {
        let mut out = Vec::new();
        for ch in w.chars() {
            let key = if ch == ' ' { Key::Boundary(' ') } else { Key::Char(ch) };
            out.extend(c.on_input(Input::Key { key, modifiers: false }));
        }
        out
    }

    fn ru_ctl(mode: PickMode) -> Controller {
        let mut cfg = Config::default();
        cfg.set_layout("appb.exe", Lang::Ru);
        cfg.pick_mode = mode;
        let mut c = Controller::new(cfg, None);
        c.set_window(1);
        c.tick(Some("appb.exe"), Some(Lang::En));
        c.layout = Some(Lang::En);
        c
    }

    #[test]
    fn bar_offer_after_correction_and_alt_pick() {
        let mut c = ru_ctl(PickMode::Bar);
        let cmds = type_word(&mut c, "ghbdtn ");
        assert!(cmds.iter().any(|x| matches!(x, Command::Replace(_))), "{cmds:?}");
        c.replace_succeeded(Lang::Ru);
        let o = c.offer().cloned().expect("offer");
        assert_eq!(o.kind, PickKind::Bar);
        assert_eq!(o.items[0], "привет");
        assert_eq!(o.items[o.original], "ghbdtn");
        assert!(c.offer_press(Press::Next).is_none());
        let cmds = c.offer_press(Press::AltPick(o.original)).expect("consumed");
        match &cmds[0] {
            Command::Replace(r) => {
                assert_eq!(r.insert, "ghbdtn ");
                assert_eq!(r.delete, 7);
            }
            other => panic!("{other:?}"),
        }
        assert!(c.offer().is_none());
    }

    #[test]
    fn offer_off_and_cleared_by_typing() {
        let mut c = ru_ctl(PickMode::Off);
        type_word(&mut c, "ghbdtn ");
        assert!(c.offer().is_none());
        let mut c = ru_ctl(PickMode::Bar);
        type_word(&mut c, "ghbdtn ");
        assert!(c.offer().is_some());
        c.on_input(Input::Key { key: Key::Char('f'), modifiers: false });
        assert!(c.offer().is_none());
    }

    #[test]
    fn list_keys_cycle_and_cancel() {
        let mut c = ru_ctl(PickMode::List);
        c.make_offer(PickKind::List, "ghbdtn", Some("привет"));
        let g = c.offer_gen();
        assert_eq!(c.offer_press(Press::Next), Some(vec![]));
        assert_eq!(c.offer().unwrap().active, 1);
        assert!(c.offer_gen() > g);
        assert_eq!(c.offer_press(Press::Prev), Some(vec![]));
        assert_eq!(c.offer().unwrap().active, 0);
        assert!(c.offer_press(Press::AltPick(0)).is_none());
        assert_eq!(c.offer_press(Press::Cancel), Some(vec![]));
        assert!(c.offer().is_none());
    }

    #[test]
    fn returning_from_own_window_reapplies_saved_layout() {
        let mut cfg = Config::default();
        cfg.set_layout("appb.exe", Lang::Ru);
        let mut c = Controller::new(cfg, None);
        c.set_window(2);
        assert_eq!(switches(&c.tick(Some("appb.exe"), Some(Lang::En))), vec![Lang::Ru]);
        c.tick(Some("appb.exe"), Some(Lang::Ru));
        c.tick(Some("typed.exe"), Some(Lang::Ru));
        assert!(c.own_focus);
        assert_eq!(switches(&c.tick(Some("appb.exe"), Some(Lang::En))), vec![Lang::Ru]);
    }

    #[test]
    fn no_injection_into_fresh_context() {
        let mut c = ru_ctl(PickMode::Off);
        type_word(&mut c, "ghbd");
        c.context_changed();
        let cmds = type_word(&mut c, "f");
        assert!(cmds.iter().all(|x| !matches!(x, Command::Replace(_))), "{cmds:?}");
        assert!(c.guard(Replacement { delete: 4, insert: "PMf".into(), target: Lang::En }).is_none());
    }

    #[test]
    fn guard_allows_normal_correction() {
        let mut c = ru_ctl(PickMode::Off);
        c.context_changed();
        let cmds = type_word(&mut c, "ghbdtn ");
        assert!(cmds.iter().any(|x| matches!(x, Command::Replace(r) if r.insert == "привет ")), "{cmds:?}");
    }

    #[test]
    fn seed_must_come_from_the_field() {
        assert!(seed_belongs("hello wor", "hello world"));
        assert!(!seed_belongs("10:53 PM", ""));
        assert!(!seed_belongs("10:53 PM", "привет"));
        assert!(seed_belongs("a\nbc", "a\nbcd"));
    }

    #[test]
    fn hands_off_does_not_expire_by_time() {
        let mut c = Controller::new(Config::default(), None);
        c.tick(Some("appa.exe"), Some(Lang::En));
        c.user_switched_layout();
        std::thread::sleep(Duration::from_millis(4100));
        c.on_input(Input::Key { key: Key::Char('a'), modifiers: false });
        assert!(c.hands_off);
    }

    fn offer_with_config(name: &str) -> (Controller, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("typed-offer-{name}-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("config.json");
        let mut cfg = Config::default();
        cfg.set_layout("appb.exe", Lang::Ru);
        cfg.pick_mode = PickMode::Bar;
        cfg.save(&path).unwrap();
        let mut c = Controller::new(cfg, Some(path.clone()));
        c.set_window(1);
        c.tick(Some("appb.exe"), Some(Lang::En));
        c.layout = Some(Lang::En);
        (c, path)
    }

    #[test]
    fn picked_offer_variant_goes_to_never_correct() {
        let (mut c, path) = offer_with_config("variant");
        let cmds = type_word(&mut c, "ghbdtn ");
        assert!(cmds.iter().any(|x| matches!(x, Command::Replace(_))), "{cmds:?}");
        c.replace_succeeded(Lang::Ru);
        let o = c.offer().cloned().expect("offer");
        let pick = (0..o.items.len()).find(|i| *i != o.original).unwrap();
        let chosen = o.items[pick].clone();
        c.offer_press(Press::Click(pick)).expect("consumed");
        let key = layout_keeper_core::engine::never_key(&chosen);
        assert!(c.config.never_correct.iter().any(|w| layout_keeper_core::engine::never_key(w) == key), "{:?} {chosen}", c.config.never_correct);
        assert!(c.engine.is_banned(&chosen));
        let saved = Config::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(saved.never_correct.iter().any(|w| layout_keeper_core::engine::never_key(w) == key), "{:?}", saved.never_correct);
        c.config.never_correct.retain(|w| w != &key);
        assert!(!c.config.never_correct.contains(&key));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn picked_original_still_goes_to_never_correct() {
        let (mut c, path) = offer_with_config("original");
        type_word(&mut c, "ghbdtn ");
        c.replace_succeeded(Lang::Ru);
        let o = c.offer().cloned().expect("offer");
        c.offer_press(Press::AltPick(o.original)).expect("consumed");
        assert!(c.config.never_correct.iter().any(|w| w == "ghbdtn"), "{:?}", c.config.never_correct);
        assert!(c.engine.is_banned("ghbdtn"));
        let saved = Config::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(saved.never_correct.iter().any(|w| w == "ghbdtn"), "{:?}", saved.never_correct);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn unknown_foreground_keeps_preferred_lang() {
        let mut cfg = Config::default();
        cfg.set_layout("appb.exe", Lang::Ru);
        let mut c = Controller::new(cfg, None);
        c.set_window(1);
        c.tick(Some("appb.exe"), Some(Lang::Ru));
        assert_eq!(c.engine.options.preferred_lang, Some(Lang::Ru));
        c.tick(None, None);
        assert_eq!(c.engine.options.preferred_lang, Some(Lang::Ru));
        c.on_input(Input::Key { key: Key::Char('a'), modifiers: false });
        assert_eq!(c.engine.options.preferred_lang, Some(Lang::Ru));
    }

    #[test]
    fn seed_feeds_engine_only_when_idle() {
        let mut cfg = Config::default();
        cfg.set_layout("appb.exe", Lang::Ru);
        let mut c = Controller::new(cfg, None);
        c.set_window(1);
        c.tick(Some("appb.exe"), Some(Lang::Ru));
        assert!(c.seed("напиши прив", None));
        assert_eq!(c.current_word_len(), 4);
        assert!(!c.seed("другое", None));
        c.user_switched_layout();
        assert!(!c.seed("прив", None));
    }

    fn mode_ctl(mode: ExceptionMode) -> Controller {
        let mut cfg = Config::default();
        cfg.add_exception_mode("appx.exe", mode);
        cfg.set_layout("appy.exe", Lang::Ru);
        let mut c = Controller::new(cfg, None);
        c.set_window(1);
        c.tick(Some("appx.exe"), Some(Lang::En));
        c
    }

    fn typed_cmds(c: &mut Controller, w: &str) -> Vec<Command> {
        let mut out = Vec::new();
        for ch in w.chars() {
            out.extend(c.on_input(Input::Key { key: Key::Char(ch), modifiers: false }));
        }
        out.extend(c.on_input(Input::Key { key: Key::Char(' '), modifiers: false }));
        out
    }

    #[test]
    fn mode_all_ignores_everything() {
        let mut c = mode_ctl(ExceptionMode::All);
        assert!(typed_cmds(&mut c, "ghbdtn").is_empty());
        assert!(!c.correction_allowed());
        assert!(!c.switching_allowed());
    }

    #[test]
    fn mode_no_correction_keeps_switching() {
        let mut c = mode_ctl(ExceptionMode::NoCorrection);
        assert!(!c.correction_allowed());
        assert!(c.switching_allowed());
        let cmds = typed_cmds(&mut c, "ghbdtn");
        assert!(!cmds.iter().any(|x| matches!(x, Command::Replace(_))));
    }

    #[test]
    fn mode_no_switch_keeps_correction() {
        let mut c = mode_ctl(ExceptionMode::NoSwitch);
        assert!(c.correction_allowed());
        assert!(!c.switching_allowed());
        let cmds = typed_cmds(&mut c, "ghbdtn");
        assert!(cmds.iter().any(|x| matches!(x, Command::Replace(_))));
        assert!(!cmds.iter().any(|x| matches!(x, Command::SwitchLayout(_))));
    }

    #[test]
    fn no_switch_mode_does_not_apply_saved_layout() {
        let mut cfg = Config::default();
        cfg.add_exception_mode("appx.exe", ExceptionMode::NoSwitch);
        cfg.set_layout("appx.exe", Lang::Ru);
        let mut c = Controller::new(cfg, None);
        c.set_window(1);
        let cmds = c.tick(Some("appx.exe"), Some(Lang::En));
        assert!(!cmds.iter().any(|x| matches!(x, Command::SwitchLayout(_))));
    }

    #[test]
    fn no_correction_mode_applies_saved_layout() {
        let mut cfg = Config::default();
        cfg.add_exception_mode("appx.exe", ExceptionMode::NoCorrection);
        cfg.set_layout("appx.exe", Lang::Ru);
        let mut c = Controller::new(cfg, None);
        c.set_window(1);
        let cmds = c.tick(Some("appx.exe"), Some(Lang::En));
        assert!(cmds.iter().any(|x| matches!(x, Command::SwitchLayout(Lang::Ru))));
    }

    #[test]
    fn pending_switch_retries_until_confirmed_and_stops_for_user_or_timeout() {
        use super::{pending_switch_step, PendingStep};
        assert_eq!(pending_switch_step(true, Some(Lang::En), Lang::Ru, 40, 1, false), PendingStep::Retry);
        assert_eq!(pending_switch_step(true, None, Lang::Ru, 40, 1, false), PendingStep::Retry);
        assert_eq!(pending_switch_step(true, Some(Lang::Ru), Lang::Ru, 40, 2, false), PendingStep::Confirmed);
        assert_eq!(pending_switch_step(false, Some(Lang::En), Lang::Ru, 40, 1, false), PendingStep::Drop);
        assert_eq!(pending_switch_step(true, Some(Lang::En), Lang::Ru, 700, 1, false), PendingStep::Drop);
        assert_eq!(pending_switch_step(true, Some(Lang::En), Lang::Ru, 40, 5, false), PendingStep::Drop);
        assert_eq!(pending_switch_step(true, Some(Lang::En), Lang::Ru, 40, 1, true), PendingStep::Drop);
    }
}
