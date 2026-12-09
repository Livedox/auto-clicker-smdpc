use std::{io, panic, sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc, Mutex}, time::Duration,};
use crossterm::{event::{self, DisableMouseCapture, EnableMouseCapture, Event}, execute};
use tui_input::Input;
use crate::{app::App, recorder::{GlobalHotkeys, SafeInputGuard, Shared, spawn_global_hook}, types::RunnerMsg, ui::draw};

pub mod app;
pub mod ui;
pub mod recorder;
pub mod types;

fn main() -> std::io::Result<()> {
    let shared = Arc::new(Shared::default());

    let panic_shared = Arc::clone(&shared);
    let default_panic = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        panic_shared.input_guard.release_all();
        let _ = execute!(io::stdout(), DisableMouseCapture);
        ratatui::restore();
        default_panic(info);
    }));

    let mut terminal = ratatui::init();
    execute!(io::stdout(), EnableMouseCapture)?;

    let (tx, rx) = mpsc::channel::<RunnerMsg>();
    let shared_hotkeys = Arc::new(Mutex::new(GlobalHotkeys::default()));

    let mut app = App::new(tx.clone(), Arc::clone(&shared_hotkeys), Arc::clone(&shared));

    spawn_global_hook(shared_hotkeys, Arc::clone(&shared), tx);

    let res = loop {
        while let Ok(msg) = rx.try_recv() {
            match msg {
                RunnerMsg::GlobalCmd(cmd) => app.handle_global_cmd(cmd),
                RunnerMsg::LocationPicked(x, y) => {
                    app.use_fixed_location = true;
                    app.cursor_x = Input::new((x.round() as i64).to_string());
                    app.cursor_y = Input::new((y.round() as i64).to_string());
                }
                RunnerMsg::Recorded(step) => {
                    app.apply_visual_action(&step.action);
                    app.macro_steps.push(step);
                    app.preview_index = app.macro_steps.len();
                }
                RunnerMsg::PreviewStep { index, action } => {
                    app.preview_index = index;
                    app.apply_visual_action(&action);
                }
                RunnerMsg::TargetWindowCaptured(title) => {
                    app.locked_window_title = Some(title);
                }
                RunnerMsg::WindowPausedState(paused) => {
                    app.paused_by_window = paused;
                }
                RunnerMsg::PreviewFinished
                | RunnerMsg::LiveFinished
                | RunnerMsg::MainClickerFinished => {
                    shared.input_guard.release_all();
                    app.pressed_keys.clear();
                    app.mouse_buttons_down.clear();
                    app.locked_window_title = None;
                    app.paused_by_window = false;
                }
            }
        }

        terminal.draw(|frame| draw(frame, &mut app))?;

        let low_cpu_mode = shared.live.is_active() || shared.main.is_active();
        let poll_ms = if low_cpu_mode { 200 } else { 16 };

        if event::poll(Duration::from_millis(poll_ms))? {
            match event::read()? {
                Event::Key(key) => {
                    if app.handle_key(key) {
                        break Ok(());
                    }
                }
                Event::Mouse(mouse) => {
                    app.handle_mouse(mouse);
                }
                _ => {}
            }
        }
    };

    shared.input_guard.release_all();

    execute!(io::stdout(), DisableMouseCapture)?;
    ratatui::restore();
    res
}
