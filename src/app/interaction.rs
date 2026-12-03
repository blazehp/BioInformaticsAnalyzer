use std::process::Command;

use color_eyre::eyre::{WrapErr, bail};
use crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent, MouseEventKind,
};

use crate::app::{App, AppStates};

/// updates the application's state based on user input
pub fn handle_events(app: &mut App, app_states: &mut AppStates) -> color_eyre::Result<()> {
    // *This blocks until there is an event
    match event::read()? {
        // it's important to check that the event is a key press event as
        // crossterm also emits key release and repeat events on Windows.
        Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
            handle_key_event(key_event, app, app_states)
                .wrap_err_with(|| format!("handling key event failed:\n{key_event:#?}"))
        }
        Event::Mouse(mouse_event) => handle_mouse_event(mouse_event, app, app_states)
            .wrap_err_with(|| format!("handling mouse event failed:\n{mouse_event:#?}")),
        _ => Ok(()),
    }
}

fn handle_key_event(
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

        if key_event.code == KeyCode::Enter {
            let _ = execute_command(app_states);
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

fn handle_mouse_event(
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

#[derive(Debug, Default)]
/// The output of a command ran via the **Command Bar**
pub struct CommandOutput {
    pub plain_string: String,
}

fn execute_command(app_states: &mut AppStates) -> Result<(), String> {
    let input_args: Vec<String> = app_states
        .command_bar_stdout
        .split_whitespace()
        .map(|v| v.to_string())
        .collect();
    if cfg!(target_os = "windows") {
        let mut args = vec![String::from("/C")];
        args.extend(input_args);

        // Handle "relativity"
        // let mut processed_args: Vec<String> = Vec::new();
        // for arg in args {
        //     match arg.as_str() {
        //         "." => {
        //             processed_args.push(format!("C:\\{}", app_state.current_path.join("\\")));
        //         }
        //         _ => processed_args.push(arg),
        //     }
        // }

        // Change Directory if needed
        // if change_dir.is_some() {
        //     match std::env::set_current_dir(sanitize_path(change_dir.unwrap()))
        //         .map_err(|e| e.to_string())
        //     {
        //         Ok(_) => {}
        //         Err(e) => {
        //             eprintln!(
        //                 "[execute_terminal_command]: Couldnt change directory ---> {}",
        //                 e
        //             );
        //             return Err(e);
        //         }
        //     }
        // }

        let mut command = Command::new("cmd");
        // if tauri::is_dev() {
        //     println!(
        //         "[execute_terminal_command]: Executing Command `{}`",
        //         processed_args.join(" ")
        //     );
        // }
        command.args(args);

        // if need_output.is_none() || need_output.is_some_and(|o| !o) {
        //     match command.spawn().map_err(|e| e.to_string()) {
        //         Ok(_) => return Ok(()),
        //         Err(e) => {
        //             eprintln!("[execute_command]: {}", e);
        //             return Err(e);
        //         }
        //     }
        // }

        match command.output().map_err(|e| e.to_string()) {
            Ok(res) => {
                if let Ok(output) = String::from_utf8(res.stdout) {
                    app_states.command_outputs.push(CommandOutput {
                        plain_string: output,
                    });
                }
            }
            Err(e) => {
                eprintln!("[execute_command]: {}", e);
                return Err(e);
            }
        }

        app_states.command_bar_stdout.clear();

        return Ok(());
    }

    Err(String::from("No Command could be ran"))
}
