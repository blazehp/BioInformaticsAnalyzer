mod app;

use std::io;

use app::App;
use crossterm::terminal::{DisableLineWrap, EnableLineWrap};
use ratatui::crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};

fn main() -> color_eyre::Result<()> {
    // Setup Terminal
    color_eyre::install()?;
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(
        stdout,
        EnableMouseCapture,
        EnterAlternateScreen,
        EnableLineWrap
    )?;

    // Create App
    let mut terminal = ratatui::init();
    let app_result = App::default().run(&mut terminal);

    // Restore/Clean up
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        DisableMouseCapture,
        LeaveAlternateScreen,
        DisableLineWrap
    )?;
    terminal.show_cursor()?;

    app_result
}
