use color_eyre::eyre::{WrapErr, bail};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, MouseEvent, MouseEventKind};

use crate::app::{
    App, AppStates,
    screen::{UITab, get_system_files},
};

/// updates the application's state based on user input
pub fn handle_events(app: &mut App, app_states: &mut AppStates) -> color_eyre::Result<()> {
    // *This blocks until there is an event
    match event::read()? {
        // it's important to check that the event is a key press event as
        // crossterm also emits key release and repeat events on Windows.
        Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
            handle_key_event(key_event, app)
                .wrap_err_with(|| format!("handling key event failed:\n{key_event:#?}"))
        }
        Event::Mouse(mouse_event) => handle_mouse_event(mouse_event, app, app_states)
            .wrap_err_with(|| format!("handling mouse event failed:\n{mouse_event:#?}")),
        _ => Ok(()),
    }
}

fn handle_key_event(key_event: KeyEvent, app: &mut App) -> color_eyre::Result {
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
        MouseEventKind::Down(btn) => {
            // println!("Mouse Clicked: {mouse_event:?}");

            // Tab bar
            if btn.is_left() && mouse_event.row == 1 {
                if let Some(tab) = app.get_selected_tab(mouse_event.column) {
                    match tab {
                        UITab::System => {
                            app_states.selected_tab = 0;
                            app.current_tab = super::screen::UITab::System;
                        }
                        UITab::DataViewer => {
                            app_states.selected_tab = 1;
                            app.current_tab = super::screen::UITab::DataViewer;
                        }
                    }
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
