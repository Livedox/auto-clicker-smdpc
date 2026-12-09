use std::{collections::HashSet, sync::{atomic::{AtomicBool, AtomicU64, Ordering}, mpsc::Sender, Arc, Mutex}, time::Duration};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use monio::{Button, Key};
use ratatui::layout::{Position, Rect};
use rustc_hash::FxHashSet;
use tui_input::{backend::crossterm::EventHandler, Input};

use crate::{recorder::{GlobalHotkeys, MainClickerConfig, SafeInputGuard, Shared, spawn_live_runner, spawn_main_clicker, spawn_preview_runner}, types::{Action, ActiveScreen, ClickActionType, GlobalHotkeyCmd, HotkeySlot, RecordedStep, RunnerMsg, TargetAction}};

const MAX_INPUT_DIGITS: usize = 6;

pub struct VirtualKeyDef {
    pub label: &'static str,
    pub monio_key: Key,
    pub width: u16,
    pub gap_after: u16,
}

pub struct KeyboardRowDef {
    pub left_pad: u16,
    pub keys: &'static [VirtualKeyDef],
}

pub const KEYBOARD_ROWS: &[KeyboardRowDef] = &[
    KeyboardRowDef {
        left_pad: 1,
        keys: &[
            VirtualKeyDef { label: "Esc", monio_key: Key::Escape, width: 5, gap_after: 2 },
            VirtualKeyDef { label: "F1", monio_key: Key::F1, width: 4, gap_after: 0 },
            VirtualKeyDef { label: "F2", monio_key: Key::F2, width: 4, gap_after: 0 },
            VirtualKeyDef { label: "F3", monio_key: Key::F3, width: 4, gap_after: 0 },
            VirtualKeyDef { label: "F4", monio_key: Key::F4, width: 4, gap_after: 1 },
            VirtualKeyDef { label: "F5", monio_key: Key::F5, width: 4, gap_after: 0 },
            VirtualKeyDef { label: "F6", monio_key: Key::F6, width: 4, gap_after: 0 },
            VirtualKeyDef { label: "F7", monio_key: Key::F7, width: 4, gap_after: 0 },
            VirtualKeyDef { label: "F8", monio_key: Key::F8, width: 4, gap_after: 1 },
            VirtualKeyDef { label: "F9", monio_key: Key::F9, width: 4, gap_after: 0 },
            VirtualKeyDef { label: "F10", monio_key: Key::F10, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "F11", monio_key: Key::F11, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "F12", monio_key: Key::F12, width: 5, gap_after: 0 },
        ],
    },
    KeyboardRowDef {
        left_pad: 7,
        keys: &[
            VirtualKeyDef { label: "1", monio_key: Key::Num1, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "2", monio_key: Key::Num2, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "3", monio_key: Key::Num3, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "4", monio_key: Key::Num4, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "5", monio_key: Key::Num5, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "6", monio_key: Key::Num6, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "7", monio_key: Key::Num7, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "8", monio_key: Key::Num8, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "9", monio_key: Key::Num9, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "0", monio_key: Key::Num0, width: 5, gap_after: 2 },
            VirtualKeyDef { label: "Bksp", monio_key: Key::Backspace, width: 7, gap_after: 0 },
        ],
    },
    KeyboardRowDef {
        left_pad: 1,
        keys: &[
            VirtualKeyDef { label: "Tab", monio_key: Key::Tab, width: 7, gap_after: 1 },
            VirtualKeyDef { label: "Q", monio_key: Key::KeyQ, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "W", monio_key: Key::KeyW, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "E", monio_key: Key::KeyE, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "R", monio_key: Key::KeyR, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "T", monio_key: Key::KeyT, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "Y", monio_key: Key::KeyY, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "U", monio_key: Key::KeyU, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "I", monio_key: Key::KeyI, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "O", monio_key: Key::KeyO, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "P", monio_key: Key::KeyP, width: 5, gap_after: 0 },
        ],
    },
    KeyboardRowDef {
        left_pad: 10,
        keys: &[
            VirtualKeyDef { label: "A", monio_key: Key::KeyA, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "S", monio_key: Key::KeyS, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "D", monio_key: Key::KeyD, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "F", monio_key: Key::KeyF, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "G", monio_key: Key::KeyG, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "H", monio_key: Key::KeyH, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "J", monio_key: Key::KeyJ, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "K", monio_key: Key::KeyK, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "L", monio_key: Key::KeyL, width: 5, gap_after: 2 },
            VirtualKeyDef { label: "Enter", monio_key: Key::Enter, width: 9, gap_after: 0 },
        ],
    },
    KeyboardRowDef {
        left_pad: 1,
        keys: &[
            VirtualKeyDef { label: "Shift", monio_key: Key::ShiftLeft, width: 9, gap_after: 1 },
            VirtualKeyDef { label: "Z", monio_key: Key::KeyZ, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "X", monio_key: Key::KeyX, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "C", monio_key: Key::KeyC, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "V", monio_key: Key::KeyV, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "B", monio_key: Key::KeyB, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "N", monio_key: Key::KeyN, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "M", monio_key: Key::KeyM, width: 5, gap_after: 7 },
            VirtualKeyDef { label: "↑", monio_key: Key::ArrowUp, width: 5, gap_after: 1 },
            VirtualKeyDef { label: "Del", monio_key: Key::Delete, width: 7, gap_after: 0 },
        ],
    },
    KeyboardRowDef {
        left_pad: 1,
        keys: &[
            VirtualKeyDef { label: "Ctrl", monio_key: Key::ControlLeft, width: 7, gap_after: 1 },
            VirtualKeyDef { label: "Alt", monio_key: Key::AltLeft, width: 7, gap_after: 2 },
            VirtualKeyDef { label: "Space", monio_key: Key::Space, width: 27, gap_after: 3 },
            VirtualKeyDef { label: "←", monio_key: Key::ArrowLeft, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "↓", monio_key: Key::ArrowDown, width: 5, gap_after: 0 },
            VirtualKeyDef { label: "→", monio_key: Key::ArrowRight, width: 5, gap_after: 0 },
        ],
    },
];

const TOTAL_VIRTUAL_KEYS: usize = {
    let mut count = 0;
    let mut r = 0;
    while r < KEYBOARD_ROWS.len() {
        count += KEYBOARD_ROWS[r].keys.len();
        r += 1;
    }
    count
};

pub const FLAT_VIRTUAL_KEYS: [&'static VirtualKeyDef; TOTAL_VIRTUAL_KEYS] = {
    let mut arr = [&KEYBOARD_ROWS[0].keys[0]; TOTAL_VIRTUAL_KEYS];
    let mut idx = 0;
    let mut r = 0;
    while r < KEYBOARD_ROWS.len() {
        let mut c = 0;
        while c < KEYBOARD_ROWS[r].keys.len() {
            arr[idx] = &KEYBOARD_ROWS[r].keys[c];
            idx += 1;
            c += 1;
        }
        r += 1;
    }
    arr
};

fn num(input: &Input, default: u64) -> u64 {
    input.value().trim().parse().unwrap_or(default)
}

pub struct App {
    pub screen: ActiveScreen,
    pub focus: TargetAction,
    pub active_hotkey_slot: HotkeySlot,
    pub hit_boxes: Vec<(Rect, TargetAction)>,
    pub tx: Sender<RunnerMsg>,
    pub shared: Arc<Shared>,

    pub hours: Input,
    pub mins: Input,
    pub secs: Input,
    pub millis: Input,
    pub random_interval: bool,
    pub random_interval_ms: Input,

    pub is_keyboard_mode: bool,
    pub mouse_button_idx: usize,
    pub action_type: ClickActionType,
    pub selected_key_idx: usize,

    pub hk_main_idx: usize,
    pub hk_rec_idx: usize,
    pub hk_play_idx: usize,
    pub hk_prev_idx: usize,
    pub shared_hotkeys: Arc<Mutex<GlobalHotkeys>>,

    pub repeat_until_stopped: bool,
    pub repeat_count: Input,

    pub use_fixed_location: bool,
    pub cursor_x: Input,
    pub cursor_y: Input,
    pub random_pos: bool,
    pub random_pos_px: Input,

    pub window_guard_enabled: bool,
    pub locked_window_title: Option<String>,
    pub paused_by_window: bool,

    pub macro_loop_until_stopped: bool,
    pub macro_loop_count: Input,

    pub macro_steps: Vec<RecordedStep>,
    pub preview_index: usize,
    pub preview_speed: f64,

    pub pressed_keys: FxHashSet<Key>,
    pub mouse_pos: (f64, f64),
    pub mouse_trail: Vec<(f64, f64, bool)>,
    pub click_markers: Vec<(f64, f64, Button)>,
    pub mouse_buttons_down: FxHashSet<Button>,
    pub screen_bounds: (f64, f64),
}

impl App {
    pub fn new(
        tx: Sender<RunnerMsg>,
        shared_hotkeys: Arc<Mutex<GlobalHotkeys>>,
        shared: Arc<Shared>,
    ) -> Self {
        let find_idx = |lbl: &str| {
            FLAT_VIRTUAL_KEYS
                .iter()
                .position(|k| k.label == lbl)
                .unwrap_or(0)
        };

        Self {
            screen: ActiveScreen::MainForm,
            focus: TargetAction::Millis,
            active_hotkey_slot: HotkeySlot::None,
            hit_boxes: Vec::new(),
            tx,
            shared,
            hours: Input::new("0".into()),
            mins: Input::new("0".into()),
            secs: Input::new("0".into()),
            millis: Input::new("100".into()),
            random_interval: false,
            random_interval_ms: Input::new("40".into()),
            is_keyboard_mode: false,
            mouse_button_idx: 0,
            action_type: ClickActionType::Single,
            selected_key_idx: find_idx("E"),
            hk_main_idx: find_idx("F6"),
            hk_rec_idx: find_idx("F9"),
            hk_play_idx: find_idx("F10"),
            hk_prev_idx: find_idx("F8"),
            shared_hotkeys,
            repeat_until_stopped: true,
            repeat_count: Input::new("1".into()),
            use_fixed_location: false,
            cursor_x: Input::new("0".into()),
            cursor_y: Input::new("0".into()),
            random_pos: false,
            random_pos_px: Input::new("5".into()),
            window_guard_enabled: true,
            locked_window_title: None,
            paused_by_window: false,
            macro_loop_until_stopped: false,
            macro_loop_count: Input::new("1".into()),
            macro_steps: Vec::new(),
            preview_index: 0,
            preview_speed: 1.0,
            pressed_keys: FxHashSet::default(),
            mouse_pos: (960.0, 540.0),
            mouse_trail: Vec::new(),
            click_markers: Vec::new(),
            mouse_buttons_down: FxHashSet::default(),
            screen_bounds: (1920.0, 1080.0),
        }
    }

    pub fn sanitize(&mut self) {
        for (input, def, min_one) in [
            (&mut self.hours, "0", false),
            (&mut self.mins, "0", false),
            (&mut self.secs, "0", false),
            (&mut self.millis, "100", false),
            (&mut self.random_interval_ms, "0", false),
            (&mut self.repeat_count, "1", true),
            (&mut self.cursor_x, "0", false),
            (&mut self.cursor_y, "0", false),
            (&mut self.random_pos_px, "0", false),
            (&mut self.macro_loop_count, "1", true),
        ] {
            let t = input.value().trim();
            if t.is_empty() {
                *input = Input::new(def.into());
            } else if min_one && t.parse::<u64>().unwrap_or(0) == 0 {
                *input = Input::new("1".into());
            }
        }
    }

    pub fn set_focus(&mut self, next_focus: TargetAction) {
        if self.focus != next_focus {
            self.sanitize();
            self.focus = next_focus;
        }
    }

    fn finalize_unclosed_macro_inputs(&mut self) {
        let mut open_keys: Vec<Key> = Vec::new();
        let mut open_buttons: Vec<Button> = Vec::new();

        for step in &self.macro_steps {
            match step.action {
                Action::KeyDown(k) => {
                    if !open_keys.contains(&k) {
                        open_keys.push(k);
                    }
                }
                Action::KeyUp(k) => open_keys.retain(|&x| x != k),
                Action::MouseDown { button, .. } => {
                    if !open_buttons.contains(&button) {
                        open_buttons.push(button);
                    }
                }
                Action::MouseUp { button, .. } => open_buttons.retain(|&b| b != button),
                Action::MouseMove { .. } => {}
            }
        }

        let (last_x, last_y) = self.mouse_pos;
        for k in open_keys.into_iter().rev() {
            self.macro_steps.push(RecordedStep {
                delay: Duration::from_millis(5),
                action: Action::KeyUp(k),
            });
        }
        for btn in open_buttons.into_iter().rev() {
            self.macro_steps.push(RecordedStep {
                delay: Duration::from_millis(5),
                action: Action::MouseUp {
                    button: btn,
                    x: last_x,
                    y: last_y,
                },
            });
        }
    }

    pub fn stop_main_clicker(&mut self) {
        self.shared.main.stop();
        self.shared.input_guard.release_all();
        self.locked_window_title = None;
        self.paused_by_window = false;
    }

    pub fn stop_live_playback(&mut self) {
        self.shared.live.stop();
        self.shared.input_guard.release_all();
        self.locked_window_title = None;
        self.paused_by_window = false;
    }

    pub fn stop_preview(&mut self) {
        self.shared.preview.stop();
    }

    pub fn stop_all(&mut self) {
        self.stop_main_clicker();
        self.stop_live_playback();
        self.stop_preview();
        self.shared.recording.store(false, Ordering::SeqCst);
        self.shared.picking_location.store(false, Ordering::SeqCst);
    }

    fn sync_global_hotkeys(&self) {
        if let Ok(mut hk) = self.shared_hotkeys.lock() {
            hk.main_start_stop = FLAT_VIRTUAL_KEYS[self.hk_main_idx].monio_key;
            hk.record_toggle = FLAT_VIRTUAL_KEYS[self.hk_rec_idx].monio_key;
            hk.live_play = FLAT_VIRTUAL_KEYS[self.hk_play_idx].monio_key;
            hk.preview_play = FLAT_VIRTUAL_KEYS[self.hk_prev_idx].monio_key;
        }
    }

    fn build_main_config(&self) -> MainClickerConfig {
        let total_ms = num(&self.hours, 0)
            .saturating_mul(3_600_000)
            .saturating_add(num(&self.mins, 0).saturating_mul(60_000))
            .saturating_add(num(&self.secs, 0).saturating_mul(1_000))
            .saturating_add(num(&self.millis, 100));

        let rand_ms = if self.random_interval {
            num(&self.random_interval_ms, 0)
        } else {
            0
        };

        let target_key = FLAT_VIRTUAL_KEYS[self.selected_key_idx].monio_key;

        let mouse_button = match self.mouse_button_idx {
            1 => Button::Right,
            2 => Button::Middle,
            _ => Button::Left,
        };

        let fixed_pos = if self.use_fixed_location {
            let x: f64 = self.cursor_x.value().trim().parse().unwrap_or(0.0);
            let y: f64 = self.cursor_y.value().trim().parse().unwrap_or(0.0);
            Some((x, y))
        } else {
            None
        };

        let rand_px = if self.random_pos {
            num(&self.random_pos_px, 0).min(i64::MAX as u64) as i64
        } else {
            0
        };

        MainClickerConfig {
            interval: Duration::from_millis(total_ms),
            random_interval_ms: rand_ms,
            is_keyboard: self.is_keyboard_mode,
            mouse_button,
            target_key,
            action_type: self.action_type,
            repeat_until_stopped: self.repeat_until_stopped,
            repeat_count: num(&self.repeat_count, 1).max(1),
            fixed_pos,
            random_pos_px: rand_px,
            window_guard_enabled: self.window_guard_enabled,
        }
    }

    pub fn toggle_main_clicker(&mut self) {
        self.sanitize();
        if self.shared.main.is_active() {
            self.stop_main_clicker();
        } else {
            let my_gen = self.shared.main.start();
            let cfg = self.build_main_config();
            spawn_main_clicker(cfg, Arc::clone(&self.shared), my_gen, self.tx.clone());
        }
    }

    pub fn handle_global_cmd(&mut self, cmd: GlobalHotkeyCmd) {
        match cmd {
            GlobalHotkeyCmd::ToggleMainClicker => self.toggle_main_clicker(),
            GlobalHotkeyCmd::ToggleRecord => self.activate(TargetAction::ToggleRecordBtn),
            GlobalHotkeyCmd::ToggleLivePlayback => {
                if self.shared.live.is_active() {
                    self.stop_live_playback();
                } else {
                    self.activate(TargetAction::PlayLiveBtn);
                }
            }
            GlobalHotkeyCmd::TogglePreview => {
                if self.shared.preview.is_active() {
                    self.stop_preview();
                } else {
                    self.activate(TargetAction::StartPreviewBtn);
                }
            }
        }
    }

    pub fn reset_preview_visuals(&mut self) {
        self.pressed_keys.clear();
        self.mouse_trail.clear();
        self.click_markers.clear();
        self.mouse_buttons_down.clear();
    }

    fn expand_screen_bounds(&mut self, x: f64, y: f64) {
        if x > self.screen_bounds.0 {
            self.screen_bounds.0 = x.ceil();
        }
        if y > self.screen_bounds.1 {
            self.screen_bounds.1 = y.ceil();
        }
    }

    pub fn apply_visual_action(&mut self, action: &Action) {
        match action {
            Action::KeyDown(k) => {
                self.pressed_keys.insert(*k);
            }
            Action::KeyUp(k) => {
                self.pressed_keys.remove(k);
            }
            Action::MouseMove { x, y, dragging } => {
                self.expand_screen_bounds(*x, *y);
                self.mouse_pos = (*x, *y);
                self.mouse_trail.push((*x, *y, *dragging));
                if self.mouse_trail.len() > 250 {
                    self.mouse_trail.remove(0);
                }
            }
            Action::MouseDown { button, x, y } => {
                self.expand_screen_bounds(*x, *y);
                self.mouse_pos = (*x, *y);
                self.mouse_buttons_down.insert(*button);
                self.click_markers.push((*x, *y, *button));
            }
            Action::MouseUp { button, x, y } => {
                self.expand_screen_bounds(*x, *y);
                self.mouse_pos = (*x, *y);
                self.mouse_buttons_down.remove(button);
            }
        }
    }

    pub fn seek_preview(&mut self, target_idx: usize) {
        self.stop_preview();
        self.reset_preview_visuals();
        let clamped = target_idx.min(self.macro_steps.len());
        for i in 0..clamped {
            let act = self.macro_steps[i].action.clone();
            self.apply_visual_action(&act);
        }
        self.preview_index = clamped;
    }

    pub fn active_input_mut(&mut self) -> Option<&mut Input> {
        match self.focus {
            TargetAction::Hours => Some(&mut self.hours),
            TargetAction::Mins => Some(&mut self.mins),
            TargetAction::Secs => Some(&mut self.secs),
            TargetAction::Millis => Some(&mut self.millis),
            TargetAction::RandomIntervalMs if self.random_interval => {
                Some(&mut self.random_interval_ms)
            }
            TargetAction::RepeatCount if !self.repeat_until_stopped => Some(&mut self.repeat_count),
            TargetAction::CursorX if self.use_fixed_location => Some(&mut self.cursor_x),
            TargetAction::CursorY if self.use_fixed_location => Some(&mut self.cursor_y),
            TargetAction::RandomPosPx if self.random_pos => Some(&mut self.random_pos_px),
            TargetAction::MacroLoopCountInput if !self.macro_loop_until_stopped => {
                Some(&mut self.macro_loop_count)
            }
            _ => None,
        }
    }

    fn move_focus_by_arrow(&mut self, code: KeyCode) {
        let Some(&(cur_rect, _)) = self.hit_boxes.iter().find(|(_, act)| *act == self.focus)
        else {
            if let Some(&(_, first_act)) = self.hit_boxes.first() {
                self.set_focus(first_act);
            }
            return;
        };

        let cur_cx = cur_rect.x as i32 + (cur_rect.width as i32) / 2;
        let cur_cy = cur_rect.y as i32 + (cur_rect.height as i32) / 2;

        let mut best_target: Option<TargetAction> = None;
        let mut best_score = i32::MAX;

        for &(rect, action) in &self.hit_boxes {
            if action == self.focus {
                continue;
            }

            let cx = rect.x as i32 + (rect.width as i32) / 2;
            let cy = rect.y as i32 + (rect.height as i32) / 2;
            let dx = cx - cur_cx;
            let dy = cy - cur_cy;

            let is_candidate = match code {
                KeyCode::Left => dx < 0 && dy.abs() <= 2,
                KeyCode::Right => dx > 0 && dy.abs() <= 2,
                KeyCode::Up => dy < 0,
                KeyCode::Down => dy > 0,
                _ => false,
            };

            if !is_candidate {
                continue;
            }

            let score = match code {
                KeyCode::Left | KeyCode::Right => dx.abs() + dy.abs() * 12,
                KeyCode::Up | KeyCode::Down => dy.abs() * 8 + dx.abs(),
                _ => i32::MAX,
            };

            if score < best_score {
                best_score = score;
                best_target = Some(action);
            }
        }

        if let Some(next_action) = best_target {
            self.set_focus(next_action);
        }
    }

    pub fn activate(&mut self, action: TargetAction) {
        self.set_focus(action);
        match action {
            TargetAction::RandomIntervalCheck => self.random_interval = !self.random_interval,
            TargetAction::InputDevice => self.is_keyboard_mode = !self.is_keyboard_mode,
            TargetAction::MouseButton => {
                self.is_keyboard_mode = false;
                self.mouse_button_idx = (self.mouse_button_idx + 1) % 3;
            }
            TargetAction::ClickType => self.action_type = self.action_type.next(),
            TargetAction::RepeatModeCount => self.repeat_until_stopped = false,
            TargetAction::RepeatModeUntilStopped => self.repeat_until_stopped = true,
            TargetAction::CursorCurrent => self.use_fixed_location = false,
            TargetAction::CursorPick => self.use_fixed_location = true,
            TargetAction::PickLocationBtn => {
                self.use_fixed_location = true;
                let current = self.shared.picking_location.load(Ordering::SeqCst);
                self.shared.picking_location.store(!current, Ordering::SeqCst);
            }
            TargetAction::RandomPosCheck => self.random_pos = !self.random_pos,
            TargetAction::WindowGuardCheck => {
                self.window_guard_enabled = !self.window_guard_enabled;
            }
            TargetAction::StartBtn => {
                if !self.shared.main.is_active() {
                    self.toggle_main_clicker();
                }
            }
            TargetAction::StopBtn => self.stop_main_clicker(),
            TargetAction::SelectHotkeyMain => {
                self.active_hotkey_slot = if self.active_hotkey_slot == HotkeySlot::StartStopMain {
                    HotkeySlot::None
                } else {
                    HotkeySlot::StartStopMain
                };
            }
            TargetAction::SelectHotkeyRec => {
                self.active_hotkey_slot = if self.active_hotkey_slot == HotkeySlot::RecordToggle {
                    HotkeySlot::None
                } else {
                    HotkeySlot::RecordToggle
                };
            }
            TargetAction::SelectHotkeyPlay => {
                self.active_hotkey_slot = if self.active_hotkey_slot == HotkeySlot::PlayLive {
                    HotkeySlot::None
                } else {
                    HotkeySlot::PlayLive
                };
            }
            TargetAction::SelectHotkeyPrev => {
                self.active_hotkey_slot = if self.active_hotkey_slot == HotkeySlot::PreviewToggle {
                    HotkeySlot::None
                } else {
                    HotkeySlot::PreviewToggle
                };
            }
            TargetAction::VirtualKey(idx) => match self.active_hotkey_slot {
                HotkeySlot::StartStopMain => {
                    self.hk_main_idx = idx;
                    self.active_hotkey_slot = HotkeySlot::None;
                    self.sync_global_hotkeys();
                }
                HotkeySlot::RecordToggle => {
                    self.hk_rec_idx = idx;
                    self.active_hotkey_slot = HotkeySlot::None;
                    self.sync_global_hotkeys();
                }
                HotkeySlot::PlayLive => {
                    self.hk_play_idx = idx;
                    self.active_hotkey_slot = HotkeySlot::None;
                    self.sync_global_hotkeys();
                }
                HotkeySlot::PreviewToggle => {
                    self.hk_prev_idx = idx;
                    self.active_hotkey_slot = HotkeySlot::None;
                    self.sync_global_hotkeys();
                }
                HotkeySlot::None => {
                    self.is_keyboard_mode = true;
                    self.selected_key_idx = idx;
                }
            },
            TargetAction::OpenRecorderBtn => {
                self.screen = ActiveScreen::RecordPreview;
                self.set_focus(TargetAction::ToggleRecordBtn);
            }
            TargetAction::BackToMainBtn => {
                self.stop_preview();
                self.screen = ActiveScreen::MainForm;
                self.set_focus(TargetAction::OpenRecorderBtn);
            }
            TargetAction::ToggleRecordBtn => {
                self.stop_preview();
                self.stop_live_playback();

                let was_recording = self.shared.recording.load(Ordering::SeqCst);
                if was_recording {
                    self.shared.recording.store(false, Ordering::SeqCst);
                    self.finalize_unclosed_macro_inputs();
                    self.preview_index = self.macro_steps.len();
                    self.reset_preview_visuals();
                } else {
                    self.macro_steps.clear();
                    self.preview_index = 0;
                    self.reset_preview_visuals();
                    self.shared.recording.store(true, Ordering::SeqCst);
                }
            }
            TargetAction::StartPreviewBtn => {
                if !self.macro_steps.is_empty() && !self.shared.preview.is_active() {
                    if self.shared.recording.load(Ordering::SeqCst) {
                        self.shared.recording.store(false, Ordering::SeqCst);
                        self.finalize_unclosed_macro_inputs();
                    }
                    if self.preview_index >= self.macro_steps.len() {
                        self.preview_index = 0;
                        self.reset_preview_visuals();
                    }
                    let my_gen = self.shared.preview.start();
                    spawn_preview_runner(
                        self.macro_steps.clone(),
                        self.preview_index,
                        Arc::clone(&self.shared),
                        my_gen,
                        self.preview_speed,
                        self.tx.clone(),
                    );
                }
            }
            TargetAction::PausePreviewBtn => self.shared.preview.toggle_pause(),
            TargetAction::StepBackBtn => {
                let prev = self.preview_index.saturating_sub(1);
                self.seek_preview(prev);
            }
            TargetAction::StepForwardBtn => {
                let next = (self.preview_index + 1).min(self.macro_steps.len());
                self.seek_preview(next);
            }
            TargetAction::MacroLoopModeRadio => {
                self.macro_loop_until_stopped = !self.macro_loop_until_stopped;
            }
            TargetAction::PlayLiveBtn => {
                self.sanitize();
                if !self.macro_steps.is_empty() && !self.shared.live.is_active() {
                    if self.shared.recording.load(Ordering::SeqCst) {
                        self.shared.recording.store(false, Ordering::SeqCst);
                        self.finalize_unclosed_macro_inputs();
                    }
                    self.stop_preview();

                    let my_gen = self.shared.live.start();
                    let loops = num(&self.macro_loop_count, 1).max(1);
                    spawn_live_runner(
                        self.macro_steps.clone(),
                        self.macro_loop_until_stopped,
                        loops,
                        self.window_guard_enabled,
                        Arc::clone(&self.shared),
                        my_gen,
                        self.tx.clone(),
                    );
                }
            }
            TargetAction::FilterMouseCheck => {
                let val = !self.shared.record_mouse.load(Ordering::SeqCst);
                self.shared.record_mouse.store(val, Ordering::SeqCst);
            }
            TargetAction::FilterKeyCheck => {
                let val = !self.shared.record_keys.load(Ordering::SeqCst);
                self.shared.record_keys.store(val, Ordering::SeqCst);
            }
            TargetAction::ClearMacroBtn => {
                self.stop_preview();
                self.shared.recording.store(false, Ordering::SeqCst);
                self.macro_steps.clear();
                self.preview_index = 0;
                self.reset_preview_visuals();
            }
            _ => {}
        }
    }

    fn handle_esc(&mut self) -> bool {
        self.shared.input_guard.release_all();

        if self.shared.picking_location.load(Ordering::SeqCst) {
            self.shared.picking_location.store(false, Ordering::SeqCst);
            return false;
        }
        if self.active_hotkey_slot != HotkeySlot::None {
            self.active_hotkey_slot = HotkeySlot::None;
            return false;
        }
        if self.screen == ActiveScreen::RecordPreview {
            self.activate(TargetAction::BackToMainBtn);
            return false;
        }
        self.stop_all();
        true
    }

    fn handle_tab(&mut self, key: KeyEvent) {
        let reverse = key.code == KeyCode::BackTab || key.modifiers.contains(KeyModifiers::SHIFT);
        if let Some(pos) = self.hit_boxes.iter().position(|(_, act)| *act == self.focus) {
            let len = self.hit_boxes.len();
            let next_pos = if reverse {
                (pos + len - 1) % len
            } else {
                (pos + 1) % len
            };
            let next_act = self.hit_boxes[next_pos].1;
            self.set_focus(next_act);
        } else if let Some(&(_, first)) = self.hit_boxes.first() {
            self.set_focus(first);
        }
    }

    fn handle_input_key(&mut self, key: KeyEvent) -> bool {
        let Some(input) = self.active_input_mut() else {
            return false;
        };

        match key.code {
            KeyCode::Char(c) if c.is_ascii_digit() => {
                if input.value().chars().count() < MAX_INPUT_DIGITS {
                    input.handle_event(&Event::Key(key));
                }
                true
            }
            KeyCode::Backspace | KeyCode::Delete => {
                input.handle_event(&Event::Key(key));
                true
            }
            KeyCode::Left => {
                if input.visual_cursor() > 0 {
                    input.handle_event(&Event::Key(key));
                } else {
                    self.move_focus_by_arrow(KeyCode::Left);
                }
                true
            }
            KeyCode::Right => {
                if input.visual_cursor() < input.value().chars().count() {
                    input.handle_event(&Event::Key(key));
                } else {
                    self.move_focus_by_arrow(KeyCode::Right);
                }
                true
            }
            KeyCode::Up | KeyCode::Down => {
                self.move_focus_by_arrow(key.code);
                true
            }
            KeyCode::Enter => {
                // Подтверждение ввода в числовом поле: валидируем и переводим фокус дальше
                self.handle_tab(key);
                true
            }
            _ => false,
        }
    }

    fn handle_preview_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('+') | KeyCode::Char('=') => {
                self.preview_speed = (self.preview_speed + 0.5).min(5.0);
            }
            KeyCode::Char('-') => {
                self.preview_speed = (self.preview_speed - 0.5).max(0.5);
            }
            KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right => {
                self.move_focus_by_arrow(key.code);
            }
            KeyCode::Char(' ') | KeyCode::Enter => {
                self.activate(self.focus);
            }
            _ => {}
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> bool {
        if key.kind != KeyEventKind::Press {
            return false;
        }
        if key.code == KeyCode::Esc {
            return self.handle_esc();
        }
        if matches!(key.code, KeyCode::Tab | KeyCode::BackTab) {
            self.handle_tab(key);
            return false;
        }
        if self.handle_input_key(key) {
            return false;
        }
        if self.screen == ActiveScreen::RecordPreview {
            self.handle_preview_key(key);
            return false;
        }

        if matches!(
            key.code,
            KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right
        ) {
            self.move_focus_by_arrow(key.code);
        } else if matches!(key.code, KeyCode::Char(' ') | KeyCode::Enter) {
            self.activate(self.focus);
        }
        false
    }

    pub fn handle_mouse(&mut self, mouse: MouseEvent) {
        if mouse.kind != MouseEventKind::Down(MouseButton::Left) {
            return;
        }
        let pos = Position::new(mouse.column, mouse.row);
        if let Some(&(_, action)) = self
            .hit_boxes
            .iter()
            .rev()
            .find(|(rect, _)| rect.contains(pos))
        {
            self.activate(action);
        }
    }
}
