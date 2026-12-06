mod interaction;
mod screen;

use std::{
    collections::BTreeMap,
    ops::RangeInclusive,
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

use color_eyre::eyre::{WrapErr, bail};
use crossterm::event::KeyCode;
use interaction::*;
use ratatui::{DefaultTerminal, widgets::ListState};
use screen::*;

#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
/// Position Coordinates are from widget's start position ( `widget.x` / `widget.y` ) & end position ( `widget.width` / `widget.bottom() - 1` )
struct PosCoord(u16, u16);
impl PosCoord {
    pub fn into_vec(self) -> Vec<u16> {
        (self.0..=self.1).collect()
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
/// Coordinates of the Widget
struct Coord(PosCoord, PosCoord);
impl Coord {
    /// Whether given `row` and `col` are within the Widget's area
    fn is_in_area(&self, row: u16, col: u16) -> bool {
        let first_col = self.0.0;
        let last_col = self.0.1;
        let first_row = self.1.0;
        let last_row = self.1.1;

        if (first_row..=last_row.checked_sub(1).unwrap_or(last_row)).contains(&row)
            && (first_col..=last_col).contains(&col)
        {
            return true;
        }

        false
    }
}

#[derive(Debug, Clone, Copy)]
enum AppEvents {
    Keyboard(crossterm::event::KeyEvent),
    Mouse(crossterm::event::MouseEvent),
    /// This event is emitted when a Job has **finished**
    Job(u16),
}

#[derive(Debug, Default, Clone)]
struct JobDetails {
    title: String,
    command: String,
}

#[derive(Debug, Default, Clone)]
struct AppStates {
    selected_tab: usize,
    system_files_state: ListState,
    /// Actual files data
    system_files: BTreeMap<SystemFile, usize>,
    /// Command Bar's content
    command_bar_stdout: String,
    is_command_bar_focused: bool,
    command_outputs: Vec<CommandOutput>,
    /// The list state of the Command Outputs
    outputs_state: ListState,
    /// Running Background tasks spawned by this app
    jobs: BTreeMap<u16, JobDetails>,
}

impl AppStates {
    /// Add a job to the process and returns the Job's ID.
    ///
    /// *\*NOTE: This function clears the `command_bar_stdout` after adding the job!*
    fn add_job(&mut self, job_title: String) -> u16 {
        let mut job_title = job_title;

        let job_id = match self.jobs.keys().last() {
            Some(last_index) => last_index + 1,
            None => 0,
        };

        let duplicate_jobs_count = self
            .jobs
            .values()
            .filter(|details| details.title.starts_with(&job_title))
            .count();
        if duplicate_jobs_count > 0 {
            job_title.push_str(&format!(" ({})", duplicate_jobs_count));
        }

        self.jobs.insert(
            job_id,
            JobDetails {
                title: job_title,
                command: self.command_bar_stdout.clone(),
            },
        );
        self.command_bar_stdout.clear();
        job_id
    }

    fn remove_job(&mut self, job_id: u16) {
        self.jobs.remove(&job_id);
    }
}

#[derive(Debug, Default)]
struct AppMetadata {
    /// The position of the `Tab Bar` in `(Width, Height)` coordinates
    tab_bar_position: Coord,
    /// The position of the `Files` view in `(Width, Height)` coordinates
    system_file_view_position: Coord,
    command_bar_position: Coord,
    /// The position of the Output view of Commands in `(Width, Height)` coordinates
    outputs_view_position: Coord,
}

#[derive(Debug, Default)]
pub struct App {
    current_tab: UITab,
    metadata: AppMetadata,
    exit: bool,
}

// The Widget's inner padding ( Default is 2 )
const WIDGET_PADDING: u16 = 2;
// The spacing between tabs ( Default is 4 )
const TAB_SPACING: u16 = 4;

impl App {
    /// runs the application's main loop until the user quits
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> color_eyre::Result<()> {
        // Widget States
        let sharable_app_states = Arc::new(Mutex::new(AppStates::default()));
        let (sender, rec) = mpsc::channel::<AppEvents>();

        // *One thread that reads keyboard/mouse input for the whole app
        let input_sender = sender.clone();
        std::thread::spawn(move || {
            loop {
                if let Err(e) = handle_events(input_sender.clone()).map_err(|e| e.to_string()) {
                    break;
                }
            }
        });

        while !self.exit {
            if let Ok(ev) = rec.recv_timeout(Duration::from_millis(100)) {
                if let Ok(mut app_states) = sharable_app_states.lock() {
                    match ev {
                        AppEvents::Keyboard(key) => 'event_match: {
                            if key.code == KeyCode::Enter && app_states.is_command_bar_focused {
                                // Handle when changing directories from command bar
                                if app_states.command_bar_stdout.starts_with("cd") {
                                    let mut args: Vec<String> = app_states
                                        .command_bar_stdout
                                        .split_whitespace()
                                        .map(|v| v.to_string())
                                        .collect();
                                    args.drain(0..=0);
                                    if let Err(e) = std::env::set_current_dir(args.join(""))
                                        .map_err(|e| e.to_string())
                                    {
                                    }
                                    app_states.command_bar_stdout.clear();
                                    break 'event_match; // Break out of the match arm
                                }

                                // *Need to add code to generate job name
                                let job_id = app_states.add_job("Job".into());
                                let thread_app_state = sharable_app_states.clone();
                                let thread_sender = sender.clone();
                                std::thread::spawn(move || {
                                    let _ =
                                        execute_command(job_id, thread_app_state, thread_sender);
                                });
                            }

                            handle_key_event(key, self, &mut app_states).wrap_err_with(|| {
                                format!("handling key event failed:\n{key:#?}")
                            })?;
                        }
                        AppEvents::Mouse(mouse) => {
                            handle_mouse_event(mouse, self, &mut app_states).wrap_err_with(
                                || format!("handling mouse event failed:\n{mouse:#?}"),
                            )?;
                        }
                        // *Received when a Job has finished
                        AppEvents::Job(job_id) => {
                            if app_states.jobs.contains_key(&job_id) {
                                app_states.remove_job(job_id);
                            }
                        }
                    }
                }
            }

            if let Ok(mut app_states) = sharable_app_states.lock() {
                terminal.draw(|frame| render_ui(self, frame, &mut app_states))?;
            }
        }
        Ok(())
    }

    fn exit(&mut self) {
        self.exit = true;
    }

    /// Get the selected tab which the mouse clicked on
    fn get_selected_tab(&self, column: u16) -> Option<UITab> {
        // *Using logic below to dynamically calculate where the tabs are in the Tabs widget
        /*
         Tab Locations ( all are Row 1 ):

         System = Col 2 -> Col 7
         Data Viewer = Col 11 -> Col 21
        */

        if !self.metadata.tab_bar_position.is_in_area(1, column) {
            return None;
        }

        let first_col = self.metadata.tab_bar_position.0.0;
        let mut tabs_locations: BTreeMap<String, RangeInclusive<u16>> = BTreeMap::new();
        let tabs = UITab::tabs();
        for (idx, tab) in &tabs {
            let starting_coord = if *idx == 0 {
                first_col + WIDGET_PADDING
            } else {
                let mut left_tab_end_pos = 0;
                if let Some((_, left_tab)) = tabs.iter().find(|(index, _)| **index == idx - 1) {
                    left_tab_end_pos =
                        // match tabs.iter().find(|(tab_index, _)| **tab_index == idx - 1) {
                        //     Some((_, tb)) => tb.len() as u16 + 1,
                        //     None => first_col + WIDGET_PADDING,
                        // };
                        match tabs_locations.iter().find(|(tb, _)| *tb == left_tab) {
                            Some((_, range)) => range.clone().last().unwrap_or(first_col + WIDGET_PADDING),
                            None => first_col + WIDGET_PADDING
                        };
                }

                left_tab_end_pos + TAB_SPACING
            };
            tabs_locations
                .entry(tab.clone())
                .or_insert(starting_coord..=(starting_coord + tab.len() as u16 - 1));
        }

        if let Some((tab_name, _)) = tabs_locations
            .into_iter()
            .find(|(_, l)| l.contains(&column))
        {
            return Some(UITab::from_string(&tab_name));
        }
        None
    }

    /// Get the selected file ( list item ) which the mouse clicked on
    fn get_selected_list_item(
        &self,
        system_files: &BTreeMap<SystemFile, usize>,
        row: u16,
        column: u16,
    ) -> Option<SystemFile> {
        let first_col = self.metadata.system_file_view_position.0.0;
        let last_col = self.metadata.system_file_view_position.0.1;
        let first_row = self.metadata.system_file_view_position.1.0;
        let last_row = self.metadata.system_file_view_position.1.1;

        if !(first_row..=last_row - 1).contains(&row) || !(first_col..=last_col).contains(&column) {
            return None;
        }

        // let system_files = get_system_files();
        type Row = u16;
        type Col = u16;
        // *Using BTreeMap again to perserve order
        let mut file_locations: BTreeMap<SystemFile, (Row, Col)> = BTreeMap::new();
        for (sf, idx) in system_files {
            let file_row = first_row + *idx as u16 + 1;
            file_locations.insert(sf.clone(), (file_row, last_col - first_col));
        }
        match file_locations
            .into_iter()
            .find(|(_, loc)| loc.0 == row && (first_col..=loc.1).contains(&column))
        {
            Some((sf, _)) => Some(sf),
            None => None,
        }
    }
}
