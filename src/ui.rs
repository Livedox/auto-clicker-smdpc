use ratatui::{layout::{Alignment, Constraint, Direction, Layout, Position, Rect}, style::{Color, Modifier, Style}, symbols::Marker, widgets::{canvas::{Canvas, Line, Points}, Block, Borders, Gauge, Paragraph}, Frame};
use std::sync::atomic::Ordering;
use monio::Button;
use tui_checkbox::Checkbox;
use tui_input::Input;

use crate::{app::{App, FLAT_VIRTUAL_KEYS, KEYBOARD_ROWS}, types::{ActiveScreen, HotkeySlot, TargetAction}};

fn focus_style(active: bool) -> Style {
    if active {
        Style::default().fg(Color::Yellow)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::White)
    }
}

fn render_input(
    frame: &mut Frame,
    hit_boxes: &mut Vec<(Rect, TargetAction)>,
    current_focus: TargetAction,
    area: Rect,
    input: &Input,
    target: TargetAction,
    enabled: bool,
) {
    if enabled {
        hit_boxes.push((area, target));
    }
    let focused = current_focus == target;

    let style = if !enabled {
        Style::default().fg(Color::DarkGray)
    } else if focused {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::Gray)
    };

    let width = area.width.saturating_sub(2) as usize;
    let scroll = input.visual_scroll(width);

    let widget = Paragraph::new(input.value())
        .style(style)
        .scroll((0, scroll as u16))
        .block(Block::default().borders(Borders::ALL)
            .border_style(style));

    frame.render_widget(widget, area);

    if focused && enabled {
        let cursor_x = area.x + 1 + (input.visual_cursor()
            .saturating_sub(scroll)) as u16;
        let cursor_y = area.y + 1;
        let pos = Position::new(cursor_x, cursor_y);
        frame.set_cursor_position(pos);
    }
}

fn render_radio(
    frame: &mut Frame,
    hit_boxes: &mut Vec<(Rect, TargetAction)>,
    current_focus: TargetAction,
    area: Rect,
    label: &str,
    selected: bool,
    target: TargetAction,
) {
    hit_boxes.push((area, target));
    let focused = current_focus == target;

    let radio = Checkbox::new(label, selected)
        .checked_symbol("(●) ")
        .unchecked_symbol("( ) ")
        .checkbox_style(if focused {
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
        } else if selected {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::DarkGray)
        })
        .label_style(focus_style(focused));
    frame.render_widget(radio, area);
}

fn render_checkbox(
    frame: &mut Frame,
    hit_boxes: &mut Vec<(Rect, TargetAction)>,
    current_focus: TargetAction,
    area: Rect,
    label: &str,
    checked: bool,
    target: TargetAction,
) {
    hit_boxes.push((area, target));
    let focused = current_focus == target;

    let cb = Checkbox::new(label, checked)
        .checked_symbol("[✓] ")
        .unchecked_symbol("[ ] ")
        .checkbox_style(if focused {
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
        } else if checked {
            Style::default().fg(Color::Green)
        } else {
            Style::default().fg(Color::DarkGray)
        })
        .label_style(focus_style(focused));
    frame.render_widget(cb, area);
}

#[allow(clippy::too_many_arguments)]
fn render_button(
    frame: &mut Frame,
    hit_boxes: &mut Vec<(Rect, TargetAction)>,
    current_focus: TargetAction,
    area: Rect,
    label: &str,
    target: TargetAction,
    enabled: bool,
    active_highlight: bool,
) {
    if enabled {
        hit_boxes.push((area, target));
    }
    let focused = current_focus == target;

    let style = if !enabled {
        Style::default().fg(Color::DarkGray)
    } else if active_highlight {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else if focused {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Yellow)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::White)
    };

    let btn = Paragraph::new(label)
        .alignment(Alignment::Center)
        .style(style)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(if active_highlight {
                    Style::default().fg(Color::Cyan)
                } else if focused && enabled {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default().fg(Color::DarkGray)
                }),
        );
    frame.render_widget(btn, area);
}

fn render_virtual_keyboard(frame: &mut Frame, app: &mut App, area: Rect, preview_mode: bool) {
    let title = if preview_mode {
        " Keyboard Preview (Cyan = KeyDown, Released = KeyUp) "
    } else {
        match app.active_hotkey_slot {
            HotkeySlot::StartStopMain => " CLICK OR PRESS ENTER ON KEY FOR [Start/Stop] HOTKEY ",
            HotkeySlot::RecordToggle => " CLICK OR PRESS ENTER ON KEY FOR [Record] HOTKEY ",
            HotkeySlot::PlayLive => " CLICK OR PRESS ENTER ON KEY FOR [Play Macro] HOTKEY ",
            HotkeySlot::PreviewToggle => " CLICK OR PRESS ENTER ON KEY FOR [Preview] HOTKEY ",
            HotkeySlot::None => {
                " Virtual Keyboard (Green = Target Key, Cyan/Red/Yellow/Magenta = Hotkeys) "
            }
        }
    };

    let border_color = if preview_mode || app.active_hotkey_slot != HotkeySlot::None {
        Color::Cyan
    } else {
        Color::Green
    };

    let kb_block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));
    let inner = kb_block.inner(area);
    frame.render_widget(kb_block, area);

    let kb_body_width: u16 = 67;
    let base_x = inner.x + inner.width.saturating_sub(kb_body_width) / 2;

    let mut global_idx = 0usize;
    for (row_i, row_def) in KEYBOARD_ROWS.iter().enumerate() {
        let y = inner.y + (row_i as u16);
        if y >= inner.y + inner.height {
            break;
        }

        let mut x = base_x + row_def.left_pad;

        for (col_i, key_def) in row_def.keys.iter().enumerate() {
            let key_rect = Rect::new(x, y, key_def.width, 1);
            let target = TargetAction::VirtualKey(global_idx);
            if !preview_mode {
                app.hit_boxes.push((key_rect, target));
            }

            let is_even_row = row_i % 2 == 0;
            let is_even_col = col_i % 2 == 0;
            let default_key_style = match (is_even_row, is_even_col) {
                (true, true) => Style::default()
                    .fg(Color::Rgb(230, 235, 245))
                    .bg(Color::Rgb(56, 60, 74)),
                (true, false) => Style::default()
                    .fg(Color::Rgb(215, 220, 230))
                    .bg(Color::Rgb(42, 45, 56)),
                (false, true) => Style::default()
                    .fg(Color::Rgb(210, 215, 225))
                    .bg(Color::Rgb(34, 37, 46)),
                (false, false) => Style::default()
                    .fg(Color::Rgb(220, 225, 235))
                    .bg(Color::Rgb(48, 51, 63)),
            };

            let is_focused = !preview_mode && app.focus == target;

            let mut style = if preview_mode {
                if app.pressed_keys.contains(&key_def.monio_key) {
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD)
                } else {
                    default_key_style
                }
            } else if global_idx == app.selected_key_idx && app.is_keyboard_mode {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Green)
                    .add_modifier(Modifier::BOLD)
            } else if global_idx == app.hk_main_idx {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else if global_idx == app.hk_rec_idx {
                Style::default()
                    .fg(Color::White)
                    .bg(Color::Red)
                    .add_modifier(Modifier::BOLD)
            } else if global_idx == app.hk_play_idx {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else if global_idx == app.hk_prev_idx {
                Style::default()
                    .fg(Color::White)
                    .bg(Color::Magenta)
                    .add_modifier(Modifier::BOLD)
            } else if is_focused {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::White)
                    .add_modifier(Modifier::BOLD)
            } else {
                default_key_style
            };

            if is_focused {
                style = style.add_modifier(Modifier::UNDERLINED);
            }

            let text_cols = key_def.label.chars().count() as u16;
            let total_pad = key_def.width.saturating_sub(text_cols) as usize;
            let pad_left = total_pad / 2;
            let pad_right = total_pad - pad_left;
            let centered_label = format!(
                "{}{}{}",
                " ".repeat(pad_left),
                key_def.label,
                " ".repeat(pad_right)
            );

            frame.render_widget(Paragraph::new(centered_label).style(style), key_rect);

            x += key_def.width + key_def.gap_after;
            global_idx += 1;
        }
    }
}

fn draw_main_form(frame: &mut Frame, app: &mut App) {
    let root = frame.area();
    let form_width = 86.min(root.width);
    let form_height = 39.min(root.height);
    let form_area = Rect {
        x: root.x + (root.width.saturating_sub(form_width)) / 2,
        y: root.y + (root.height.saturating_sub(form_height)) / 2,
        width: form_width,
        height: form_height,
    };

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(8),  
            Constraint::Length(7), 
            Constraint::Length(3), 
            Constraint::Length(8),
            Constraint::Length(10),
            Constraint::Length(3),
        ])
        .split(form_area);

    let cur_focus = app.focus;

    let interval_block = Block::default().title(" Click / Hold interval ").borders(Borders::ALL);
    let interval_inner = interval_block.inner(sections[0]);
    frame.render_widget(interval_block, sections[0]);

    let interval_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Length(3)])
        .split(interval_inner);

    let time_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(8),
            Constraint::Length(8),
            Constraint::Length(8),
            Constraint::Length(7),
            Constraint::Length(8),
            Constraint::Length(7),
            Constraint::Length(9),
            Constraint::Min(10),
        ])
        .split(interval_rows[0]);

    render_input(frame, &mut app.hit_boxes, cur_focus, time_cols[0], &app.hours, TargetAction::Hours, true);
    frame.render_widget(Paragraph::new("\n hours"), time_cols[1]);
    render_input(frame, &mut app.hit_boxes, cur_focus, time_cols[2], &app.mins, TargetAction::Mins, true);
    frame.render_widget(Paragraph::new("\n mins"), time_cols[3]);
    render_input(frame, &mut app.hit_boxes, cur_focus, time_cols[4], &app.secs, TargetAction::Secs, true);
    frame.render_widget(Paragraph::new("\n secs"), time_cols[5]);
    render_input(frame, &mut app.hit_boxes, cur_focus, time_cols[6], &app.millis, TargetAction::Millis, true);
    frame.render_widget(Paragraph::new("\n milliseconds"), time_cols[7]);

    let rand_int_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(24), Constraint::Length(9), Constraint::Min(12)])
        .split(interval_rows[1]);

    render_checkbox(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        Rect::new(rand_int_cols[0].x, rand_int_cols[0].y + 1, rand_int_cols[0].width, 1),
        "Random offset +-",
        app.random_interval,
        TargetAction::RandomIntervalCheck,
    );
    render_input(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        rand_int_cols[1],
        &app.random_interval_ms,
        TargetAction::RandomIntervalMs,
        app.random_interval,
    );
    frame.render_widget(Paragraph::new("\n milliseconds"), rand_int_cols[2]);


    let mid_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(52), Constraint::Percentage(48)])
        .split(sections[1]);

    let opts_block = Block::default().title(" Action options ").borders(Borders::ALL);
    let opts_inner = opts_block.inner(mid_cols[0]);
    frame.render_widget(opts_block, mid_cols[0]);

    let opts_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(2), Constraint::Length(2)])
        .split(opts_inner);

    let keys = FLAT_VIRTUAL_KEYS;
    let target_key_name = keys[app.selected_key_idx].label;
    let mode_text = if app.is_keyboard_mode {
        format!("Device:        [ Keyboard ({target_key_name}) ⇄ ]")
    } else {
        "Device:        [ Mouse ⇄ ]".to_string()
    };
    app.hit_boxes.push((opts_rows[0], TargetAction::InputDevice));
    frame.render_widget(
        Paragraph::new(mode_text).style(focus_style(cur_focus == TargetAction::InputDevice)),
        opts_rows[0],
    );

    let buttons = ["Left ▼", "Right ▼", "Middle ▼"];
    if !app.is_keyboard_mode {
        app.hit_boxes.push((opts_rows[1], TargetAction::MouseButton));
    }
    frame.render_widget(
        Paragraph::new(format!("Mouse button:  [ {} ]", buttons[app.mouse_button_idx]))
            .style(if app.is_keyboard_mode {
                Style::default().fg(Color::DarkGray)
            } else {
                focus_style(cur_focus == TargetAction::MouseButton)
            }),
        opts_rows[1],
    );

    app.hit_boxes.push((opts_rows[2], TargetAction::ClickType));
    frame.render_widget(
        Paragraph::new(format!("Action mode:   [ {} ]", app.action_type.label()))
            .style(focus_style(cur_focus == TargetAction::ClickType)),
        opts_rows[2],
    );

    let rep_block = Block::default().title(" Repeat / Hold duration ").borders(Borders::ALL);
    let rep_inner = rep_block.inner(mid_cols[1]);
    frame.render_widget(rep_block, mid_cols[1]);

    let rep_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Length(2)])
        .split(rep_inner);

    let rep_top_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(13), Constraint::Length(8), Constraint::Min(6)])
        .split(rep_rows[0]);

    render_radio(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        Rect::new(rep_top_cols[0].x, rep_top_cols[0].y + 1, rep_top_cols[0].width, 1),
        "Repeat",
        !app.repeat_until_stopped,
        TargetAction::RepeatModeCount,
    );
    render_input(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        rep_top_cols[1],
        &app.repeat_count,
        TargetAction::RepeatCount,
        !app.repeat_until_stopped,
    );
    frame.render_widget(Paragraph::new("\n times"), rep_top_cols[2]);

    render_radio(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        Rect::new(rep_rows[1].x, rep_rows[1].y + 1, rep_rows[1].width, 1),
        "Until stopped (global hotkey)",
        app.repeat_until_stopped,
        TargetAction::RepeatModeUntilStopped,
    );

    let hk_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
        ])
        .split(sections[2]);

    let hk_main_lbl = keys[app.hk_main_idx].label;
    let hk_rec_lbl = keys[app.hk_rec_idx].label;
    let hk_play_lbl = keys[app.hk_play_idx].label;
    let hk_prev_lbl = keys[app.hk_prev_idx].label;

    render_button(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        hk_cols[0],
        &format!("HK Start: [{hk_main_lbl}]"),
        TargetAction::SelectHotkeyMain,
        true,
        app.active_hotkey_slot == HotkeySlot::StartStopMain,
    );
    render_button(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        hk_cols[1],
        &format!("HK Rec: [{hk_rec_lbl}]"),
        TargetAction::SelectHotkeyRec,
        true,
        app.active_hotkey_slot == HotkeySlot::RecordToggle,
    );
    render_button(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        hk_cols[2],
        &format!("HK Play: [{hk_play_lbl}]"),
        TargetAction::SelectHotkeyPlay,
        true,
        app.active_hotkey_slot == HotkeySlot::PlayLive,
    );
    render_button(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        hk_cols[3],
        &format!("HK Prev: [{hk_prev_lbl}]"),
        TargetAction::SelectHotkeyPrev,
        true,
        app.active_hotkey_slot == HotkeySlot::PreviewToggle,
    );

    render_virtual_keyboard(frame, app, sections[3], false);

    let cur_block = Block::default()
        .title(" Cursor position & Window Focus Guard ")
        .borders(Borders::ALL);
    let cur_inner = cur_block.inner(sections[4]);
    frame.render_widget(cur_block, sections[4]);

    let cur_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(2),
        ])
        .split(cur_inner);

    let cur_top_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(21),
            Constraint::Length(12),
            Constraint::Length(18),
            Constraint::Length(3),
            Constraint::Length(7),
            Constraint::Length(3),
            Constraint::Length(7),
            Constraint::Min(2),
        ])
        .split(cur_rows[0]);

    render_radio(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        Rect::new(cur_top_cols[0].x, cur_top_cols[0].y + 1, cur_top_cols[0].width, 1),
        "Current location",
        !app.use_fixed_location,
        TargetAction::CursorCurrent,
    );
    render_radio(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        Rect::new(cur_top_cols[1].x, cur_top_cols[1].y + 1, cur_top_cols[1].width, 1),
        "Fixed:",
        app.use_fixed_location,
        TargetAction::CursorPick,
    );
    let is_picking = app.shared.picking_location.load(Ordering::SeqCst);
    let pick_label = if is_picking {
        "Click anywhere..."
    } else {
        "Pick location"
    };
    render_button(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        cur_top_cols[2],
        pick_label,
        TargetAction::PickLocationBtn,
        true,
        is_picking,
    );
    frame.render_widget(Paragraph::new("\n X"), cur_top_cols[3]);
    render_input(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        cur_top_cols[4],
        &app.cursor_x,
        TargetAction::CursorX,
        app.use_fixed_location,
    );
    frame.render_widget(Paragraph::new("\n Y"), cur_top_cols[5]);
    render_input(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        cur_top_cols[6],
        &app.cursor_y,
        TargetAction::CursorY,
        app.use_fixed_location,
    );

    let rand_pos_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(24), Constraint::Length(9), Constraint::Min(12)])
        .split(cur_rows[1]);

    render_checkbox(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        Rect::new(rand_pos_cols[0].x, rand_pos_cols[0].y + 1, rand_pos_cols[0].width, 1),
        "Random offset +-",
        app.random_pos,
        TargetAction::RandomPosCheck,
    );
    render_input(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        rand_pos_cols[1],
        &app.random_pos_px,
        TargetAction::RandomPosPx,
        app.random_pos,
    );
    frame.render_widget(Paragraph::new("\n pixels"), rand_pos_cols[2]);

    let guard_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(38), Constraint::Min(20)])
        .split(cur_rows[2]);

    render_checkbox(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        Rect::new(guard_cols[0].x, guard_cols[0].y + 1, guard_cols[0].width, 1),
        "Only when target window is active",
        app.window_guard_enabled,
        TargetAction::WindowGuardCheck,
    );

    let held_cnt = app.shared.input_guard.active_held_count();
    let guard_status = if app.paused_by_window {
        Paragraph::new("\n⏸ PAUSED (Target window unfocused, Safe Release OK)")
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
    } else if let Some(title) = &app.locked_window_title {
        Paragraph::new(format!("\n🔒 Locked: {} (Held: {})", title, held_cnt))
            .style(Style::default().fg(Color::Cyan))
    } else {
        Paragraph::new("\n(Captures active window on Start)")
            .style(Style::default().fg(Color::DarkGray))
    };
    frame.render_widget(guard_status, guard_cols[1]);

    let btn_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(33),
            Constraint::Percentage(33),
            Constraint::Percentage(34),
        ])
        .split(sections[5]);

    let is_running = app.shared.main.is_active();
    render_button(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        btn_cols[0],
        &format!("Start ({hk_main_lbl})"),
        TargetAction::StartBtn,
        !is_running,
        is_running,
    );
    render_button(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        btn_cols[1],
        &format!("Stop ({hk_main_lbl})"),
        TargetAction::StopBtn,
        is_running,
        false,
    );
    render_button(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        btn_cols[2],
        &format!("Record & Preview ({hk_rec_lbl})"),
        TargetAction::OpenRecorderBtn,
        true,
        app.shared.recording.load(Ordering::SeqCst),
    );
}

fn draw_record_preview(frame: &mut Frame, app: &mut App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(8),
            Constraint::Min(10),
        ])
        .split(frame.area());

    let top_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(17),
            Constraint::Length(17),
            Constraint::Length(13),
            Constraint::Length(8),
            Constraint::Length(8),
            Constraint::Length(18),
            Constraint::Min(11),
        ])
        .split(chunks[0]);

    let cur_focus = app.focus;
    let keys = FLAT_VIRTUAL_KEYS;
    let hk_rec_lbl = keys[app.hk_rec_idx].label;
    let hk_play_lbl = keys[app.hk_play_idx].label;
    let hk_prev_lbl = keys[app.hk_prev_idx].label;

    let is_rec = app.shared.recording.load(Ordering::SeqCst);
    let is_prev = app.shared.preview.is_active();
    let is_live = app.shared.live.is_active();
    let has_steps = !app.macro_steps.is_empty();
    let rec = if is_rec {
        "■ Stop Rec"
    } else {
        &format!("● Rec [{hk_rec_lbl}]")
    };
    render_button(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        top_cols[0],
        rec,
        TargetAction::ToggleRecordBtn,
        !is_live,
        is_rec,
    );
    render_button(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        top_cols[1],
        &format!("👁 Prev [{hk_prev_lbl}]"),
        TargetAction::StartPreviewBtn,
        has_steps && !is_prev && !is_live,
        is_prev,
    );
    render_button(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        top_cols[2],
        if app.shared.preview.is_paused() {
            "▶ Resume"
        } else {
            "❚❚ Pause"
        },
        TargetAction::PausePreviewBtn,
        is_prev,
        false,
    );
    render_button(frame, &mut app.hit_boxes, cur_focus, top_cols[3], "◀ [←]", TargetAction::StepBackBtn, has_steps, false);
    render_button(frame, &mut app.hit_boxes, cur_focus, top_cols[4], "[→] ▶", TargetAction::StepForwardBtn, has_steps, false);
    let live = if is_live {
        "Playing Live..."
    } else {
        &format!("⚡ Live [{hk_play_lbl}]")
    };
    render_button(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        top_cols[5],
        live,
        TargetAction::PlayLiveBtn,
        has_steps && !is_live,
        is_live,
    );
    render_button(frame, &mut app.hit_boxes, cur_focus, top_cols[6], "Back [Esc]", TargetAction::BackToMainBtn, true, false);

    let loop_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Min(28),
            Constraint::Length(22),
            Constraint::Length(8),
            Constraint::Length(7),
        ])
        .split(chunks[1]);

    let ratio = if app.macro_steps.is_empty() {
        0.0
    } else {
        (app.preview_index as f64 / app.macro_steps.len() as f64).clamp(0.0, 1.0)
    };
    let gauge_title = format!(
        " Dry-Run Preview: {}/{} (Speed {:.1}x [+/-]) ",
        app.preview_index,
        app.macro_steps.len(),
        app.preview_speed
    );
    frame.render_widget(
        Gauge::default()
            .block(Block::default().title(gauge_title).borders(Borders::ALL))
            .gauge_style(Style::default().fg(Color::Cyan))
            .ratio(ratio),
        loop_cols[0],
    );

    let loop_label = if app.macro_loop_until_stopped {
        "Loop: Infinite"
    } else {
        "Loop count:"
    };
    render_radio(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        Rect::new(loop_cols[1].x + 1, loop_cols[1].y + 1, loop_cols[1].width, 1),
        loop_label,
        app.macro_loop_until_stopped,
        TargetAction::MacroLoopModeRadio,
    );
    render_input(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        loop_cols[2],
        &app.macro_loop_count,
        TargetAction::MacroLoopCountInput,
        !app.macro_loop_until_stopped,
    );
    frame.render_widget(Paragraph::new("\n loops"), loop_cols[3]);

    let filter_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(16),
            Constraint::Length(15),
            Constraint::Min(38),
            Constraint::Length(11),
        ])
        .split(chunks[2]);

    render_checkbox(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        Rect::new(filter_cols[0].x + 1, filter_cols[0].y + 1, filter_cols[0].width.saturating_sub(1), 1),
        "Rec Mouse",
        app.shared.record_mouse.load(Ordering::SeqCst),
        TargetAction::FilterMouseCheck,
    );
    render_checkbox(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        Rect::new(filter_cols[1].x + 1, filter_cols[1].y + 1, filter_cols[1].width.saturating_sub(1), 1),
        "Rec Keys",
        app.shared.record_keys.load(Ordering::SeqCst),
        TargetAction::FilterKeyCheck,
    );
    render_checkbox(
        frame,
        &mut app.hit_boxes,
        cur_focus,
        Rect::new(filter_cols[2].x + 1, filter_cols[2].y + 1, filter_cols[2].width.saturating_sub(2), 1),
        "Window Focus Guard (Auto-Pause)",
        app.window_guard_enabled,
        TargetAction::WindowGuardCheck,
    );
    render_button(frame, &mut app.hit_boxes, cur_focus, filter_cols[3], "Clear", TargetAction::ClearMacroBtn, has_steps, false);

    render_virtual_keyboard(frame, app, chunks[3], true);

    let (max_w, max_h) = app.screen_bounds;
    let canvas_title = if app.paused_by_window {
        " Mouse Canvas — ⏸ PAUSED (Safe Release active, switch back to resume) ".to_string()
    } else if is_live {
        " Mouse Canvas — LIVE LOOP IN PROGRESS (Exact coordinates, UI suspended) ".to_string()
    } else {
        format!(
            " Mouse Preview Canvas ({:.0}, {:.0}) | Clicks: {} ",
            app.mouse_pos.0,
            app.mouse_pos.1,
            app.click_markers.len()
        )
    };

    let canvas = Canvas::default()
        .block(Block::default().title(canvas_title).borders(Borders::ALL))
        .marker(Marker::Braille)
        .x_bounds([0.0, max_w])
        .y_bounds([0.0, max_h])
        .paint(|ctx| {
            for win in app.mouse_trail.windows(2) {
                let (x1, y1, _) = win[0];
                let (x2, y2, dragging) = win[1];
                ctx.draw(&Line {
                    x1,
                    y1: max_h - y1,
                    x2,
                    y2: max_h - y2,
                    color: if dragging { Color::Red } else { Color::Cyan },
                });
            }

            for &(cx, cy, btn) in &app.click_markers {
                let tag = match btn {
                    Button::Left => "L",
                    Button::Right => "R",
                    _ => "M",
                };
                ctx.print(cx, max_h - cy, tag);
            }

            ctx.draw(&Points {
                coords: &[(app.mouse_pos.0, max_h - app.mouse_pos.1)],
                color: if app.mouse_buttons_down.is_empty() {
                    Color::Yellow
                } else {
                    Color::Green
                },
            });
        });

    frame.render_widget(canvas, chunks[4]);
}

pub fn draw(frame: &mut Frame, app: &mut App) {
    app.hit_boxes.clear();
    match app.screen {
        ActiveScreen::MainForm => draw_main_form(frame, app),
        ActiveScreen::RecordPreview => draw_record_preview(frame, app),
    }
}