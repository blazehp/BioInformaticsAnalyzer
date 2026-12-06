use std::{
    process::Command,
    sync::{Arc, Mutex, mpsc::Sender},
};

use color_eyre::eyre::{WrapErr, bail};
use crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent, MouseEventKind,
};

use crate::app::{App, AppEvents, AppStates};

/// updates the application's state based on user input
pub fn handle_events(sender: Sender<AppEvents>) -> color_eyre::Result<()> {
    // *This blocks until there is an event
    match event::read()? {
        // it's important to check that the event is a key press event as
        // crossterm also emits key release and repeat events on Windows.
        Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
            if let Err(e) = sender.send(AppEvents::Keyboard(key_event)) {}
        }
        Event::Mouse(mouse_event) => if let Err(e) = sender.send(AppEvents::Mouse(mouse_event)) {},
        _ => {}
    }
    Ok(())
}

/// Handles a `crossterm::event::KeyEvent` event.
///
/// It is important that this function does not freeze the thread
pub fn handle_key_event(
    key_event: KeyEvent,
    app: &mut App,
    app_states: &mut AppStates,
) -> color_eyre::Result<()> {
    // Handling when writing in Command Bar
    if app_states.is_command_bar_focused {
        if key_event.modifiers == KeyModifiers::CONTROL && key_event.code == KeyCode::Char('q') {
            app.exit();
            return Ok(());
        }

        if key_event.code == KeyCode::Backspace {
            app_states.command_bar_stdout.pop();
        }

        if let Some(chr) = key_event.code.as_char() {
            app_states.command_bar_stdout.push(chr);
        }
        return Ok(());
    }

    match key_event.code {
        KeyCode::Char('q') => app.exit(),
        _ => {}
    }
    Ok(())
}

/// Handles a `crossterm::event::MouseEvent` event.
///
/// It is important that this function does not freeze the thread
pub fn handle_mouse_event(
    mouse_event: MouseEvent,
    app: &mut App,
    app_states: &mut AppStates,
) -> color_eyre::Result<()> {
    match mouse_event.kind {
        MouseEventKind::ScrollDown => {
            // System Files
            if app
                .metadata
                .system_file_view_position
                .is_in_area(mouse_event.row, mouse_event.column)
            {
                app_states.system_files_state.scroll_down_by(2);
            }

            // Outputs view
            if app
                .metadata
                .outputs_view_position
                .is_in_area(mouse_event.row, mouse_event.column)
            {
                app_states.outputs_state.scroll_down_by(2);
            }
        }
        MouseEventKind::ScrollUp => {
            // System Files
            if app
                .metadata
                .system_file_view_position
                .is_in_area(mouse_event.row, mouse_event.column)
            {
                app_states.system_files_state.scroll_up_by(2);
            }

            // Outputs view
            if app
                .metadata
                .outputs_view_position
                .is_in_area(mouse_event.row, mouse_event.column)
            {
                app_states.outputs_state.scroll_up_by(2);
            }
        }
        MouseEventKind::Down(btn) => {
            // Tab bar
            if btn.is_left() && mouse_event.row == 1 {
                if let Some(tab) = app.get_selected_tab(mouse_event.column) {
                    let tab_index = tab.get_tab_index();
                    app_states.selected_tab = tab_index as usize;
                    app.current_tab = tab;
                    // *Disable command bar input when changing to prevent unwanted input in command bar while in different tab
                    app_states.is_command_bar_focused = false;
                }
            }

            // File view
            if btn.is_left() {
                if let Some(list_item) = app.get_selected_list_item(
                    &app_states.system_files,
                    mouse_event.row,
                    mouse_event.column,
                ) {
                    let item_index = app_states.system_files.get(&list_item).copied();
                    if app_states.system_files_state.selected() == item_index {
                        app_states.system_files_state.select(None);
                        return Ok(());
                    }
                    app_states.system_files_state.select(item_index);
                }
            }

            // Command bar
            if btn.is_left()
                && app
                    .metadata
                    .command_bar_position
                    .is_in_area(mouse_event.row, mouse_event.column)
            {
                app_states.is_command_bar_focused = true;
            } else if !app
                .metadata
                .command_bar_position
                .is_in_area(mouse_event.row, mouse_event.column)
            {
                app_states.is_command_bar_focused = false;
            }
        }
        _ => {}
    }
    Ok(())
}

#[derive(Debug, Default, Clone)]
/// The output of a command ran via the **Command Bar**
pub struct CommandOutput {
    pub plain_string: String,
}

/// Executes a command stored in the given Job. Upon completion, the functions sends a message to the MPSC channel to delete the Job
pub fn execute_command(
    job_id: u16,
    app_states: Arc<Mutex<AppStates>>,
    sender: Sender<AppEvents>,
) -> Result<(), String> {
    let mut job_command = String::new();
    if let Ok(states) = app_states.lock() {
        if let Some(details) = states.jobs.get(&job_id) {
            job_command = details.command.clone();
        }
    }

    let mut input_args: Vec<String> = job_command
        .split_whitespace()
        .map(|v| v.to_string())
        .collect();

    let mut command = Command::new(input_args.drain(0..=0).collect::<String>());

    if cfg!(target_os = "windows") {
        let mut args = vec![String::from("/C")];
        args.extend(input_args);

        let mut windows_command = Command::new("cmd");
        windows_command.args(args);
        command = windows_command;
    } else {
        command.args(input_args);
    }

    // *Wait for the command to finish without holding the lock
    let output_text = match command.output() {
        Ok(res) => String::from_utf8_lossy(&res.stdout).to_string(),
        Err(e) => String::new(),
    };

    // Lock to save the output
    if let Ok(mut states) = app_states.lock() {
        states.command_outputs.push(CommandOutput {
            plain_string: output_text,
        });
    }

    if let Err(e) = sender.send(AppEvents::Job(job_id)) {}
    Err(String::from("No Command could be ran"))
}
