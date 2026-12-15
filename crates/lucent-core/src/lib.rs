pub mod calculator;
pub mod controls;
pub mod history;
pub mod plugins;
pub mod preferences;
pub mod quick;
pub mod search;
pub mod smart;
pub mod web;
pub mod workflows;

pub const APP_NAME: &str = "Lucent";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchCategory {
    #[default]
    All,
    Applications,
    Files,
    Actions,
    Clipboard,
}

#[derive(Debug, Default)]
pub struct AppState {
    pub visible: bool,
    pub query: String,
    pub category: SearchCategory,
    pub selected_index: usize,
}

impl AppState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn show(&mut self) {
        self.visible = true;
    }

    pub fn hide(&mut self) {
        self.visible = false;
        self.query.clear();
        self.selected_index = 0;
        self.category = SearchCategory::All;
    }

    pub fn toggle(&mut self) {
        if self.visible {
            self.hide();
        } else {
            self.show();
        }
    }

    pub fn set_query(&mut self, query: String) {
        self.query = query;
        self.selected_index = 0;
    }

    pub fn set_category(&mut self, category: SearchCategory) {
        self.category = category;
        self.selected_index = 0;
    }

    pub fn select_next(&mut self, count: usize) {
        if count > 0 {
            self.selected_index = (self.selected_index + 1) % count;
        }
    }

    pub fn select_previous(&mut self, count: usize) {
        if count > 0 {
            self.selected_index = (self.selected_index + count - 1) % count;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visibility_toggle() {
        let mut state = AppState::new();

        assert!(!state.visible);

        state.toggle();
        assert!(state.visible);

        state.toggle();
        assert!(!state.visible);
    }

    #[test]
    fn reset_on_hide() {
        let mut state = AppState::new();

        state.show();
        state.set_query("Firefox".into());
        state.set_category(SearchCategory::Applications);
        state.hide();

        assert!(!state.visible);
        assert!(state.query.is_empty());
        assert_eq!(state.selected_index, 0);
        assert_eq!(state.category, SearchCategory::All);
    }

    #[test]
    fn selection_wraps() {
        let mut state = AppState::new();

        state.select_previous(5);
        assert_eq!(state.selected_index, 4);

        state.select_next(5);
        assert_eq!(state.selected_index, 0);
    }
}
