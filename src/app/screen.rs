use std::collections::BTreeMap;

use ratatui::{
    Frame,
    layout::{Constraint, Direction, Flex, Layout},
    style::Style,
    widgets::{Block, List, ListDirection, Tabs},
};

use crate::app::{App, AppStates, Coord};

#[derive(Debug)]
pub enum UITab {
    System,
    DataViewer,
}

impl Default for UITab {
    fn default() -> Self {
        UITab::System
    }
}

impl<'a> UITab {
    fn new_ratatui_tabs(selected_tab: usize) -> Tabs<'a> {
        let tabs: Vec<String> = Self::tabs().keys().rev().cloned().collect();
        Tabs::new(tabs)
            .block(Block::bordered().title("Views"))
            .style(Style::default().white())
            .highlight_style(Style::default().yellow())
            .select(selected_tab)
            .divider(" ")
    }

    /// Returns a sorted map containing the tabs and their order in the Tabs list ( 0-indexed based )
    pub fn tabs() -> BTreeMap<String, u16> {
        let list: Vec<String> = vec!["System".into(), "Data Viewer".into()];
        // list.sort_by(|a, b| a.len().cmp(&b.len()));
        let mut map: BTreeMap<String, u16> = BTreeMap::new();
        for (idx, tab) in list.iter().enumerate() {
            map.insert(tab.clone(), idx as u16);
        }
        map
    }

    pub fn to_string(&self) -> String {
        match self {
            &Self::System => "System".into(),
            &Self::DataViewer => "Data Viewer".into(),
        }
    }

    pub fn from_string(value: &str) -> Self {
        match value {
            "System" => Self::System,
            "Data Viewer" => Self::DataViewer,
            _ => Self::System,
        }
    }
}

/// Load components into the UI
pub fn render_ui(app: &mut App, frame: &mut Frame, app_states: &mut AppStates) {
    // Outer parent layout
    let app_layout = Layout::default()
        .direction(Direction::Vertical)
        .flex(Flex::Legacy)
        .constraints(vec![Constraint::Length(3), Constraint::Percentage(100)])
        .split(frame.area());

    let tab_bar_position = (
        Coord(app_layout[0].x, app_layout[0].width),
        Coord(app_layout[0].y, app_layout[0].height),
    );
    if tab_bar_position != app.metadata.tab_bar_position {
        app.metadata.tab_bar_position = tab_bar_position;
    }

    frame.render_widget(
        UITab::new_ratatui_tabs(app_states.selected_tab),
        app_layout[0],
    );

    // `System` tab: Layout below the tabs
    let main_area_layout = Layout::default()
        .direction(Direction::Horizontal)
        .flex(Flex::Legacy)
        .constraints(vec![Constraint::Percentage(75), Constraint::Percentage(25)])
        .split(app_layout[1]);

    // Processes/Tasks/Jobs list on the right
    let jobs_block = List::new(app.jobs.clone())
        .block(Block::bordered().title("Jobs/Tasks"))
        .style(Style::new().white())
        .highlight_style(Style::new().italic())
        .highlight_symbol(">>")
        .repeat_highlight_symbol(true)
        .direction(ListDirection::TopToBottom);
    frame.render_widget(jobs_block, main_area_layout[1]);

    match app.current_tab {
        UITab::System => {
            // `System` tab: Layout for viewing files and has command bar
            let content_layout = Layout::default()
                .direction(Direction::Vertical)
                .constraints(vec![Constraint::Percentage(100), Constraint::Length(10)])
                .split(main_area_layout[0]);

            frame.render_stateful_widget(
                get_system_files(),
                content_layout[0],
                &mut app_states.system_files_state,
            );

            let command_bar = Block::bordered();
            frame.render_widget(command_bar, content_layout[1]);
        }
        UITab::DataViewer => {}
    }
}

/// List the `cwd`'s files and return a `List` widget to render
fn get_system_files<'a>() -> List<'a> {
    let cwd = std::env::current_dir().unwrap();
    let files: Vec<std::fs::DirEntry> = match std::fs::read_dir(cwd).map_err(|e| e.to_string()) {
        Ok(entries) => entries
            .filter_map(|entry| match entry {
                Ok(res) => Some(res),
                Err(_) => None,
            })
            .collect(),
        Err(e) => {
            println!("[render_ui]: {e}");
            Vec::new()
        }
    };

    let file_names: Vec<String> = files
        .iter()
        .map(|f| f.file_name().into_string().unwrap_or_default())
        .collect();

    List::new(file_names)
        .block(Block::bordered().title("Files"))
        .style(Style::new().white())
        .highlight_style(Style::new().italic())
        .highlight_symbol(">>")
        .repeat_highlight_symbol(true)
        .direction(ListDirection::TopToBottom)
}
