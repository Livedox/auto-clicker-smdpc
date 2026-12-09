use std::{collections::HashSet, sync::{atomic::{AtomicBool, AtomicU64, Ordering}, mpsc::Sender, Arc, Mutex}, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use active_win_pos_rs::get_active_window;
use monio::{key_press, key_release, mouse_move, mouse_press, mouse_release, Button, Event as MonioEvent, EventType, Key};
use rustc_hash::FxHashSet;
use crate::types::{Action, ClickActionType, GlobalHotkeyCmd, RecordedStep, RunnerMsg};

#[derive(Default)]
pub struct RunHandle {
    active: AtomicBool,
    generation: AtomicU64,
    paused: AtomicBool,
}

impl RunHandle {
    pub fn start(&self) -> u64 {
        self.paused.store(false, Ordering::SeqCst);
        self.active.store(true, Ordering::SeqCst);
        self.generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn stop(&self) -> u64 {
        self.active.store(false, Ordering::SeqCst);
        self.paused.store(false, Ordering::SeqCst);
        self.generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn finish(&self, my_gen: u64) {
        if self.generation.load(Ordering::SeqCst) == my_gen {
            self.active.store(false, Ordering::SeqCst);
            self.paused.store(false, Ordering::SeqCst);
        }
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }

    pub fn is_current(&self, my_gen: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == my_gen
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    pub fn toggle_pause(&self) {
        if self.is_active() {
            let p = !self.paused.load(Ordering::SeqCst);
            self.paused.store(p, Ordering::SeqCst);
        }
    }
}


pub struct Shared {
    pub main: RunHandle,
    pub preview: RunHandle,
    pub live: RunHandle,
    pub recording: AtomicBool,
    pub record_mouse: AtomicBool,
    pub record_keys: AtomicBool,
    pub picking_location: AtomicBool,
    pub input_guard: SafeInputGuard,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            main: RunHandle::default(),
            preview: RunHandle::default(),
            live: RunHandle::default(),
            recording: AtomicBool::new(false),
            record_mouse: AtomicBool::new(true),
            record_keys: AtomicBool::new(true),
            picking_location: AtomicBool::new(false),
            input_guard: SafeInputGuard::default(),
        }
    }
}

/// Точный прерываемый сон по дедлайну (Instant::now() + total) без накопления дрейфа
fn interruptible_sleep(total: Duration, handle: &RunHandle, my_gen: u64) -> bool {
    let deadline = Instant::now() + total;
    while Instant::now() < deadline {
        if !handle.is_current(my_gen) {
            return false;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        thread::sleep(remaining.min(Duration::from_millis(25)));
    }
    handle.is_current(my_gen)
}

#[derive(Default)]
pub struct SafeInputGuard {
    held_keys: Mutex<FxHashSet<Key>>,
    held_buttons: Mutex<FxHashSet<Button>>,
}

impl SafeInputGuard {
    pub fn press_key(&self, key: Key) {
        self.held_keys
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key);
        let _ = key_press(key);
    }

    pub fn release_key(&self, key: Key) {
        self.held_keys
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&key);
        let _ = key_release(key);
    }

    pub fn press_mouse(&self, button: Button) {
        self.held_buttons
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(button);
        let _ = mouse_press(button);
    }

    pub fn release_mouse(&self, button: Button) {
        self.held_buttons
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&button);
        let _ = mouse_release(button);
    }

    pub fn release_all(&self) {
        let mut keys = self.held_keys.lock().unwrap_or_else(|e| e.into_inner());
        let mut btns = self.held_buttons.lock().unwrap_or_else(|e| e.into_inner());
        for key in keys.drain() {
            let _ = key_release(key);
        }
        for btn in btns.drain() {
            let _ = mouse_release(btn);
        }
    }

    pub fn active_held_count(&self) -> usize {
        let k = self.held_keys.lock().unwrap_or_else(|e| e.into_inner()).len();
        let b = self
            .held_buttons
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len();
        k + b
    }
}

struct FastRng(u64);

impl FastRng {
    fn new() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self(seed | 1)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn signed_range(&mut self, max_offset: i64) -> i64 {
        if max_offset <= 0 {
            return 0;
        }
        let span = (max_offset as u64) * 2 + 1;
        (self.next_u64() % span) as i64 - max_offset
    }
}

#[derive(Clone, Copy)]
pub struct GlobalHotkeys {
    pub main_start_stop: Key,
    pub record_toggle: Key,
    pub live_play: Key,
    pub preview_play: Key,
}

impl Default for GlobalHotkeys {
    fn default() -> Self {
        Self {
            main_start_stop: Key::F6,
            record_toggle: Key::F9,
            live_play: Key::F10,
            preview_play: Key::F8,
        }
    }
}

#[derive(Clone)]
pub struct MainClickerConfig {
    pub interval: Duration,
    pub random_interval_ms: u64,
    pub is_keyboard: bool,
    pub mouse_button: Button,
    pub target_key: Key,
    pub action_type: ClickActionType,
    pub repeat_until_stopped: bool,
    pub repeat_count: u64,
    pub fixed_pos: Option<(f64, f64)>,
    pub random_pos_px: i64,
    pub window_guard_enabled: bool,
}

fn is_target_window_focused(target_id: &str, target_title: &str) -> bool {
    match get_active_window() {
        Ok(win) => {
            if !target_id.is_empty() && !win.window_id.is_empty() {
                win.window_id == target_id
            } else {
                win.title == target_title
            }
        }
        Err(_) => false,
    }
}

pub fn spawn_global_hook(
    hotkeys: Arc<Mutex<GlobalHotkeys>>,
    shared: Arc<Shared>,
    tx: Sender<RunnerMsg>,
) {
    thread::spawn(move || {
        let last_time = Mutex::new(Instant::now());
        let last_move_time = Mutex::new(Instant::now());

        let _ = monio::listen(move |event: &MonioEvent| {
            let mut last_time = last_time.lock().unwrap_or_else(|e| e.into_inner());
            let mut last_move_time = last_move_time.lock().unwrap_or_else(|e| e.into_inner());

            if shared.picking_location.load(Ordering::SeqCst) {
                if event.event_type == EventType::MousePressed {
                    if let Some(m) = &event.mouse {
                        shared.picking_location.store(false, Ordering::SeqCst);
                        let _ = tx.send(RunnerMsg::LocationPicked(m.x, m.y));
                    }
                }
                return;
            }

            if event.event_type == EventType::KeyPressed {
                if let Some(kb) = &event.keyboard {
                    if let Ok(hk) = hotkeys.lock() {
                        let live_active = shared.live.is_active();

                        if kb.key == hk.live_play {
                            let _ = tx.send(RunnerMsg::GlobalCmd(
                                GlobalHotkeyCmd::ToggleLivePlayback,
                            ));
                            return;
                        } else if kb.key == hk.main_start_stop {
                            let _ = tx.send(RunnerMsg::GlobalCmd(
                                GlobalHotkeyCmd::ToggleMainClicker,
                            ));
                            return;
                        } else if !live_active && kb.key == hk.record_toggle {
                            let _ = tx.send(RunnerMsg::GlobalCmd(GlobalHotkeyCmd::ToggleRecord));
                            return;
                        } else if !live_active && kb.key == hk.preview_play {
                            let _ = tx.send(RunnerMsg::GlobalCmd(GlobalHotkeyCmd::TogglePreview));
                            return;
                        }
                    }
                }
            }

            if !shared.recording.load(Ordering::SeqCst) {
                *last_time = Instant::now();
                return;
            }

            let rec_keys = shared.record_keys.load(Ordering::SeqCst);
            let rec_mouse = shared.record_mouse.load(Ordering::SeqCst);

            let action = match event.event_type {
                EventType::KeyPressed if rec_keys => {
                    event.keyboard.as_ref().map(|kb| Action::KeyDown(kb.key))
                }
                EventType::KeyReleased if rec_keys => {
                    event.keyboard.as_ref().map(|kb| Action::KeyUp(kb.key))
                }
                EventType::MouseMoved if rec_mouse => {
                    if last_move_time.elapsed().as_millis() < 15 {
                        return;
                    }
                    *last_move_time = Instant::now();
                    event.mouse.as_ref().map(|m| Action::MouseMove {
                        x: m.x,
                        y: m.y,
                        dragging: false,
                    })
                }
                EventType::MouseDragged if rec_mouse => {
                    if last_move_time.elapsed().as_millis() < 15 {
                        return;
                    }
                    *last_move_time = Instant::now();
                    event.mouse.as_ref().map(|m| Action::MouseMove {
                        x: m.x,
                        y: m.y,
                        dragging: true,
                    })
                }
                EventType::MousePressed if rec_mouse => event.mouse.as_ref().and_then(|m| {
                    m.button.map(|btn| Action::MouseDown {
                        button: btn,
                        x: m.x,
                        y: m.y,
                    })
                }),
                EventType::MouseReleased if rec_mouse => event.mouse.as_ref().and_then(|m| {
                    m.button.map(|btn| Action::MouseUp {
                        button: btn,
                        x: m.x,
                        y: m.y,
                    })
                }),
                _ => None,
            };

            if let Some(act) = action {
                let now = Instant::now();
                let delay = now.duration_since(*last_time);
                *last_time = now;
                let _ = tx.send(RunnerMsg::Recorded(RecordedStep { delay, action: act }));
            }
        });
    });
}

pub fn spawn_main_clicker(
    cfg: MainClickerConfig,
    shared: Arc<Shared>,
    my_gen: u64,
    tx: Sender<RunnerMsg>,
) {
    thread::spawn(move || {
        let mut rng = FastRng::new();

        let (target_id, target_title) = if cfg.window_guard_enabled {
            match get_active_window() {
                Ok(win) => {
                    let _ = tx.send(RunnerMsg::TargetWindowCaptured(win.title.clone()));
                    (win.window_id, win.title)
                }
                Err(_) => (String::new(), String::new()),
            }
        } else {
            (String::new(), String::new())
        };

        let mut was_paused_by_window = false;

        if let Some((x, y)) = cfg.fixed_pos {
            let dx = rng.signed_range(cfg.random_pos_px) as f64;
            let dy = rng.signed_range(cfg.random_pos_px) as f64;
            let _ = mouse_move((x + dx).max(0.0), (y + dy).max(0.0));
        }

        if cfg.action_type == ClickActionType::Hold {
            let mut is_currently_held = false;
            let mut elapsed_ticks = 0u64;

            while shared.main.is_current(my_gen) {
                let allowed = !cfg.window_guard_enabled
                    || is_target_window_focused(&target_id, &target_title);

                if allowed && !is_currently_held {
                    if cfg.is_keyboard {
                        shared.input_guard.press_key(cfg.target_key);
                    } else {
                        shared.input_guard.press_mouse(cfg.mouse_button);
                    }
                    is_currently_held = true;
                    if was_paused_by_window {
                        was_paused_by_window = false;
                        let _ = tx.send(RunnerMsg::WindowPausedState(false));
                    }
                } else if !allowed && is_currently_held {
                    shared.input_guard.release_all();
                    is_currently_held = false;
                    was_paused_by_window = true;
                    let _ = tx.send(RunnerMsg::WindowPausedState(true));
                }

                if !interruptible_sleep(Duration::from_millis(25), &shared.main, my_gen) {
                    break;
                }

                if is_currently_held && !cfg.repeat_until_stopped {
                    elapsed_ticks = elapsed_ticks.saturating_add(25);
                    let target_ms = (cfg.interval.as_millis() as u64)
                        .max(50)
                        .saturating_mul(cfg.repeat_count);
                    if elapsed_ticks >= target_ms {
                        break;
                    }
                }
            }

            shared.input_guard.release_all();
            if shared.main.is_current(my_gen) {
                shared.main.finish(my_gen);
                let _ = tx.send(RunnerMsg::WindowPausedState(false));
                let _ = tx.send(RunnerMsg::MainClickerFinished);
            }
            return;
        }

        let mut count = 0u64;
        let base_ms = cfg.interval.as_millis().min(i64::MAX as u128) as i64;

        while shared.main.is_current(my_gen) {
            if !cfg.repeat_until_stopped && count >= cfg.repeat_count {
                break;
            }

            let allowed = !cfg.window_guard_enabled
                || is_target_window_focused(&target_id, &target_title);

            if !allowed {
                if !was_paused_by_window {
                    was_paused_by_window = true;
                    shared.input_guard.release_all();
                    let _ = tx.send(RunnerMsg::WindowPausedState(true));
                }
                if !interruptible_sleep(Duration::from_millis(60), &shared.main, my_gen) {
                    break;
                }
                continue;
            } else if was_paused_by_window {
                was_paused_by_window = false;
                let _ = tx.send(RunnerMsg::WindowPausedState(false));
            }

            if let Some((x, y)) = cfg.fixed_pos {
                let dx = rng.signed_range(cfg.random_pos_px) as f64;
                let dy = rng.signed_range(cfg.random_pos_px) as f64;
                let _ = mouse_move((x + dx).max(0.0), (y + dy).max(0.0));
            }

            let clicks = if cfg.action_type == ClickActionType::Double {
                2
            } else {
                1
            };

            for _ in 0..clicks {
                if !shared.main.is_current(my_gen) {
                    break;
                }
                if cfg.is_keyboard {
                    shared.input_guard.press_key(cfg.target_key);
                    thread::sleep(Duration::from_millis(10));
                    shared.input_guard.release_key(cfg.target_key);
                } else {
                    shared.input_guard.press_mouse(cfg.mouse_button);
                    thread::sleep(Duration::from_millis(10));
                    shared.input_guard.release_mouse(cfg.mouse_button);
                }
            }

            count = count.saturating_add(1);

            let jitter_ms = rng.signed_range(cfg.random_interval_ms.min(i64::MAX as u64) as i64);
            let final_ms = base_ms.saturating_add(jitter_ms).max(5) as u64;
            if !interruptible_sleep(Duration::from_millis(final_ms), &shared.main, my_gen) {
                break;
            }
        }

        shared.input_guard.release_all();
        if shared.main.is_current(my_gen) {
            shared.main.finish(my_gen);
            let _ = tx.send(RunnerMsg::WindowPausedState(false));
            let _ = tx.send(RunnerMsg::MainClickerFinished);
        }
    });
}

pub fn spawn_preview_runner(
    steps: Vec<RecordedStep>,
    start_index: usize,
    shared: Arc<Shared>,
    my_gen: u64,
    speed: f64,
    tx: Sender<RunnerMsg>,
) {
    thread::spawn(move || {
        for (idx, step) in steps.into_iter().enumerate().skip(start_index) {
            while shared.preview.is_paused() {
                if !shared.preview.is_current(my_gen) {
                    return;
                }
                thread::sleep(Duration::from_millis(20));
            }

            if !shared.preview.is_current(my_gen) {
                return;
            }

            let delay = step.delay.div_f64(speed);
            if !interruptible_sleep(delay, &shared.preview, my_gen) {
                return;
            }

            let _ = tx.send(RunnerMsg::PreviewStep {
                index: idx + 1,
                action: step.action,
            });
        }

        if shared.preview.is_current(my_gen) {
            shared.preview.finish(my_gen);
            let _ = tx.send(RunnerMsg::PreviewFinished);
        }
    });
}

pub fn spawn_live_runner(
    steps: Vec<RecordedStep>,
    loop_until_stopped: bool,
    loop_count: u64,
    window_guard_enabled: bool,
    shared: Arc<Shared>,
    my_gen: u64,
    tx: Sender<RunnerMsg>,
) {
    thread::spawn(move || {
        let (target_id, target_title) = if window_guard_enabled {
            match get_active_window() {
                Ok(win) => {
                    let _ = tx.send(RunnerMsg::TargetWindowCaptured(win.title.clone()));
                    (win.window_id, win.title)
                }
                Err(_) => (String::new(), String::new()),
            }
        } else {
            (String::new(), String::new())
        };

        let mut was_paused_by_window = false;
        let mut completed_loops = 0u64;

        'outer: while shared.live.is_current(my_gen) {
            if !loop_until_stopped && completed_loops >= loop_count {
                break;
            }

            for step in &steps {
                if !shared.live.is_current(my_gen) {
                    break 'outer;
                }

                while window_guard_enabled
                    && !is_target_window_focused(&target_id, &target_title)
                {
                    if !was_paused_by_window {
                        was_paused_by_window = true;
                        shared.input_guard.release_all();
                        let _ = tx.send(RunnerMsg::WindowPausedState(true));
                    }
                    if !interruptible_sleep(Duration::from_millis(60), &shared.live, my_gen) {
                        break 'outer;
                    }
                }

                if was_paused_by_window {
                    was_paused_by_window = false;
                    let _ = tx.send(RunnerMsg::WindowPausedState(false));
                }

                if !interruptible_sleep(step.delay, &shared.live, my_gen) {
                    break 'outer;
                }

                match step.action {
                    Action::KeyDown(k) => shared.input_guard.press_key(k),
                    Action::KeyUp(k) => shared.input_guard.release_key(k),
                    Action::MouseMove { x, y, .. } => {
                        let _ = mouse_move(x, y);
                    }
                    Action::MouseDown { button, x, y } => {
                        let _ = mouse_move(x, y);
                        shared.input_guard.press_mouse(button);
                    }
                    Action::MouseUp { button, x, y } => {
                        let _ = mouse_move(x, y);
                        shared.input_guard.release_mouse(button);
                    }
                }
            }

            shared.input_guard.release_all();
            completed_loops = completed_loops.saturating_add(1);
        }

        shared.input_guard.release_all();
        if shared.live.is_current(my_gen) {
            shared.live.finish(my_gen);
            let _ = tx.send(RunnerMsg::WindowPausedState(false));
            let _ = tx.send(RunnerMsg::LiveFinished);
        }
    });
}

