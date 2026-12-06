use std::collections::BTreeMap;

use ratatui::{
    Frame,
    layout::{Constraint, Direction, Flex, Layout},
    style::{Style, Stylize},
    symbols,
    text::{Line, Span, Text},
    widgets::{Block, List, ListDirection, Tabs},
};

use crate::app::{App, AppStates, Coord, PosCoord};

#[derive(Debug, Clone)]
pub enum UITab {
    System,
    DataViewer,
    Outputs,
}

impl Default for UITab {
    fn default() -> Self {
        UITab::System
    }
}

impl<'a> UITab {
    fn new_ratatui_tabs(selected_tab: usize) -> Tabs<'a> {
        let tabs: Vec<String> = Self::tabs().into_values().collect();
        Tabs::new(tabs)
            .block(Block::bordered().title("Views"))
            .style(Style::default().white())
            .highlight_style(Style::default().yellow())
            .select(selected_tab)
            .divider(" ")
    }

    /// Returns a sorted map containing the tabs and their order in the Tabs list ( 0-indexed based ).
    ///
    /// *\*NOTE: Map's key is the Tab's order in 0-index ( e.g. 0, 1, 2 ) and value is the Tab name itself*
    pub fn tabs() -> BTreeMap<u16, String> {
        let list: Vec<String> = vec!["System".into(), "Data Viewer".into(), "Outputs".into()];
        // *Map's key is the Tab's order in 0-index ( e.g. 0, 1, 2 ) and value is the Tab name itself
        let mut map: BTreeMap<u16, String> = BTreeMap::new();
        for (idx, tab) in list.iter().enumerate() {
            map.insert(idx as u16, tab.clone());
        }
        map
    }

    pub fn get_tab_index(&self) -> u16 {
        match Self::tabs()
            .into_iter()
            .find(|(_, tab)| *tab == self.to_string())
        {
            Some((idx, _)) => idx,
            None => 0,
        }
    }

    pub fn to_string(&self) -> String {
        match self {
            &Self::System => "System".into(),
            &Self::DataViewer => "Data Viewer".into(),
            &Self::Outputs => "Outputs".into(),
        }
    }

    pub fn from_string(value: &str) -> Self {
        match value {
            "System" => Self::System,
            "Data Viewer" => Self::DataViewer,
            "Outputs" => Self::Outputs,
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

    let tab_bar_position = Coord(
        PosCoord(app_layout[0].x, app_layout[0].width),
        PosCoord(app_layout[0].y, app_layout[0].bottom() - 1),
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
    let jobs_block = List::new(
        app_states
            .jobs
            .values()
            .map(|det| &det.title)
            .cloned()
            .collect::<Vec<String>>(),
    )
    .block(Block::bordered().title("Jobs/Tasks"))
    .style(Style::new().white())
    .highlight_style(Style::new().italic())
    .highlight_symbol(">>")
    .repeat_highlight_symbol(true)
    .direction(ListDirection::TopToBottom);
    frame.render_widget(jobs_block, main_area_layout[1]);

    // Handle what each view shows
    match app.current_tab {
        UITab::System => {
            // `System` tab: Layout for viewing files and has command bar
            let content_layout = Layout::default()
                .direction(Direction::Vertical)
                .constraints(vec![Constraint::Percentage(100), Constraint::Length(4)])
                .split(main_area_layout[0]);

            let files = get_system_files();
            let file_names: Vec<String> = files.keys().map(|sf| &sf.name).cloned().collect();
            app_states.system_files = files;
            let system_files_list = List::new(file_names)
                .block(Block::bordered().title("Files"))
                .style(Style::new().white())
                .highlight_style(Style::new().italic())
                .highlight_symbol(">>")
                .repeat_highlight_symbol(true)
                .direction(ListDirection::TopToBottom);
            app.metadata.system_file_view_position = Coord(
                PosCoord(content_layout[0].x, content_layout[0].width),
                PosCoord(content_layout[0].y, content_layout[0].bottom() - 1),
            );

            frame.render_stateful_widget(
                system_files_list,
                content_layout[0],
                &mut app_states.system_files_state,
            );

            let command_bar = Block::bordered().title_top(
                Line::from(vec![
                    Span::raw("Quit"),
                    Span::raw(if app_states.is_command_bar_focused {
                        "CTRL+<q>"
                    } else {
                        "<q>"
                    })
                    .blue(),
                ])
                .right_aligned(),
            );
            let command_bar_content_area = command_bar.inner(content_layout[1]);
            let mut command_bar_content = Line::raw(app_states.command_bar_stdout.clone());
            if app_states.is_command_bar_focused {
                command_bar_content
                    .push_span(Span::raw(symbols::border::QUADRANT_RIGHT_HALF).rapid_blink());
            }
            app.metadata.command_bar_position = Coord(
                PosCoord(content_layout[1].x, content_layout[1].width),
                PosCoord(content_layout[1].y, content_layout[1].bottom() - 1),
            );
            frame.render_widget(command_bar, content_layout[1]);
            frame.render_widget(command_bar_content, command_bar_content_area);
        }
        UITab::DataViewer => {}
        UITab::Outputs => {
            let mut output_widgets: Vec<Text> = Vec::new();
            for output in &app_states.command_outputs {
                output_widgets.push(Text::raw(output.plain_string.clone()));
            }
            app.metadata.outputs_view_position = Coord(
                PosCoord(main_area_layout[0].x, main_area_layout[0].width),
                PosCoord(main_area_layout[0].y, main_area_layout[0].bottom() - 1),
            );
            let widget = List::new(output_widgets).direction(ListDirection::TopToBottom);
            frame.render_stateful_widget(
                widget,
                main_area_layout[0],
                &mut app_states.outputs_state,
            );
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SystemFile {
    name: String,
    path: String,
    is_dir: bool,
}

/// List the `cwd`'s files and return a `List` widget to render
pub fn get_system_files() -> BTreeMap<SystemFile, usize> {
    let cwd = std::env::current_dir().unwrap();
    let dir_entries: Vec<std::fs::DirEntry> =
        match std::fs::read_dir(cwd).map_err(|e| e.to_string()) {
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

    let mut files: BTreeMap<SystemFile, usize> = BTreeMap::new();
    for (idx, file) in dir_entries.iter().enumerate() {
        let path = match file.path().into_string() {
            Ok(s) => s,
            Err(_) => continue,
        };
        let file_name = match file.file_name().into_string() {
            Ok(s) => s,
            Err(_) => continue,
        };
        let metadata = match file.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };

        files.insert(
            SystemFile {
                name: file_name,
                path,
                is_dir: metadata.is_dir(),
            },
            idx,
        );
    }

    files
}
