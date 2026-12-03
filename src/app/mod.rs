mod interaction;
mod screen;

use std::{collections::BTreeMap, ops::RangeInclusive};

use color_eyre::eyre::{WrapErr, bail};
use interaction::*;
use ratatui::{DefaultTerminal, widgets::ListState};
use screen::*;

#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
/// Coordinates are from widget's start position ( `widget.x` / `widget.y` ) & end position ( `widget.width` / `widget.height` )
struct Coord(u16, u16);
impl Coord {
    pub fn into_vec(self) -> Vec<u16> {
        (self.0..=self.1).collect()
    }
}

#[derive(Debug, Default)]
struct AppStates {
    selected_tab: usize,
    system_files_state: ListState,
}

#[derive(Debug, Default)]
struct AppMetadata {
    /// The position of the `Tab Bar` in `(Width, Height)` coordinates
    tab_bar_position: (Coord, Coord),
}

#[derive(Debug, Default)]
pub struct App {
    current_tab: UITab,
    metadata: AppMetadata,
    jobs: Vec<String>,
    counter: u8,
    exit: bool,
}

impl App {
    /// runs the application's main loop until the user quits
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> color_eyre::Result<()> {
        // Widget States
        let mut app_states = AppStates::default();
        while !self.exit {
            // *The closure (anonymous method) passed to the Terminal::draw() method must render the entire UI.
            // You should only call the draw method once for each pass through your application’s main loop
            terminal.draw(|frame| render_ui(self, frame, &mut app_states))?;
            handle_events(self, &mut app_states).wrap_err("handle events failed")?;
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

        let first_col = self.metadata.tab_bar_position.0.0;
        // The Widget's inner padding ( Default is 2 )
        let widget_padding = 2;
        // The spacing between tabs ( Default is 4 )
        let tab_spacing = 4;
        let mut tabs_locations: BTreeMap<String, RangeInclusive<u16>> = BTreeMap::new();
        let tabs = UITab::tabs();
        for (tab, idx) in &tabs {
            let starting_coord = if *idx == 0 {
                first_col + widget_padding
            } else {
                let left_tab_end_pos =
                    match tabs.iter().find(|(_, tab_index)| **tab_index == idx - 1) {
                        Some((tb, _)) => tb.len() as u16 + 1,
                        None => first_col + widget_padding,
                    };

                left_tab_end_pos + tab_spacing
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
}
