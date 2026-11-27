use std::path::PathBuf;

use serde_json::{Value, json};
use tau_config::{Paths, Settings};
use tau_ipc::{DaemonCall, DaemonEvent};
use tau_theme::Theme;

use crate::Games;

/// What taud holds. Calls change it, and each change that others should hear about comes
/// back as an event.
pub struct State {
    paths: Paths,
    pub settings: Settings,
    pub games: Games,
    /// Game mode switched on by hand. A game closing does not switch this off.
    manual_game_mode: bool,
}

impl State {
    pub fn load(paths: Paths) -> Result<State, String> {
        let settings = Settings::load(&paths.settings()).map_err(|err| err.to_string())?;
        Ok(State {
            paths,
            settings,
            games: Games::default(),
            manual_game_mode: false,
        })
    }

    pub fn game_mode(&self) -> bool {
        self.manual_game_mode || (self.settings.game_mode.auto && self.games.any())
    }

    fn settings_path(&self) -> PathBuf {
        self.paths.settings()
    }

    /// Answers a call: the reply, and the event to send to everyone if something changed.
    pub fn handle(&mut self, call: DaemonCall) -> (Result<Value, String>, Option<DaemonEvent>) {
        match call {
            DaemonCall::Theme => (Ok(json!(self.settings.theme)), None),
            DaemonCall::SetTheme(id) => {
                // only a theme that loads may become the setting
                if let Err(err) = Theme::find(&self.paths.theme_dirs(), &id) {
                    return (Err(err.to_string()), None);
                }
                if let Err(err) = Settings::set(&self.settings_path(), "theme", id.as_str()) {
                    return (Err(err.to_string()), None);
                }
                let changed = self.settings.theme != id;
                self.settings.theme = id.clone();
                (Ok(Value::Null), changed.then_some(DaemonEvent::ThemeChanged(id)))
            }
            DaemonCall::Layout => (Ok(json!(self.settings.layout)), None),
            DaemonCall::SetLayout(layout) => {
                if let Err(err) = Settings::set(&self.settings_path(), "layout", layout.name()) {
                    return (Err(err.to_string()), None);
                }
                let changed = self.settings.layout != layout;
                self.settings.layout = layout;
                (
                    Ok(Value::Null),
                    changed.then_some(DaemonEvent::LayoutChanged(layout)),
                )
            }
            DaemonCall::GameMode => (Ok(json!(self.game_mode())), None),
            DaemonCall::SetGameMode(on) => {
                let event = self.changing_game_mode(|state| state.manual_game_mode = on);
                (Ok(Value::Null), event)
            }
        }
    }

    /// A window opened. The event, if that switched game mode on.
    pub fn window_opened(&mut self, address: &str, class: &str, title: &str) -> Option<DaemonEvent> {
        let patterns = self.settings.game_mode.classes.clone();
        self.changing_game_mode(|state| {
            state.games.opened(address, class, title, &patterns);
        })
    }

    /// A window closed. The event, if that was the last game.
    pub fn window_closed(&mut self, address: &str) -> Option<DaemonEvent> {
        self.changing_game_mode(|state| state.games.closed(address))
    }

    fn changing_game_mode(&mut self, change: impl FnOnce(&mut State)) -> Option<DaemonEvent> {
        let before = self.game_mode();
        change(self);
        let after = self.game_mode();
        (before != after).then_some(DaemonEvent::GameModeChanged(after))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use tau_config::Layout;

    use super::*;

    fn state(name: &str) -> (State, PathBuf) {
        let root = std::env::temp_dir().join(format!("taud-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::under(&root);
        let themes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes");
        std::fs::create_dir_all(paths.data.join("themes")).unwrap();
        for id in ["nebula", "sakura"] {
            std::fs::copy(
                themes.join(format!("{id}.json")),
                paths.data.join(format!("themes/{id}.json")),
            )
            .unwrap();
        }
        (State::load(paths).unwrap(), root)
    }

    #[test]
    fn themes_and_layouts_are_kept_in_the_settings_file() {
        let (mut state, root) = state("settings");
        assert_eq!(state.handle(DaemonCall::Theme), (Ok(json!("nebula")), None));

        let (reply, event) = state.handle(DaemonCall::SetTheme("sakura".into()));
        assert_eq!(reply, Ok(Value::Null));
        assert_eq!(event, Some(DaemonEvent::ThemeChanged("sakura".into())));
        // the same again changes nothing, so nobody is told
        assert_eq!(state.handle(DaemonCall::SetTheme("sakura".into())).1, None);

        let (reply, event) = state.handle(DaemonCall::SetTheme("nope".into()));
        assert!(reply.unwrap_err().contains("no theme \"nope\""));
        assert_eq!(event, None);

        assert_eq!(
            state.handle(DaemonCall::SetLayout(Layout::Canvas)).1,
            Some(DaemonEvent::LayoutChanged(Layout::Canvas))
        );
        assert_eq!(state.handle(DaemonCall::Layout).0, Ok(json!("canvas")));

        let saved = Settings::load(&Paths::under(&root).settings()).unwrap();
        assert_eq!((saved.theme.as_str(), saved.layout), ("sakura", Layout::Canvas));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn game_mode_follows_games_and_the_switch() {
        let (mut state, root) = state("games");
        assert_eq!(state.window_opened("0x1", "zen", "Zen"), None);
        assert_eq!(
            state.window_opened("0x2", "steam_app_10", ""),
            Some(DaemonEvent::GameModeChanged(true))
        );
        assert_eq!(state.window_opened("0x3", "gamescope", ""), None);
        assert_eq!(state.window_closed("0x2"), None);
        assert_eq!(
            state.window_closed("0x3"),
            Some(DaemonEvent::GameModeChanged(false))
        );

        // switched on by hand, a game coming and going changes nothing
        assert_eq!(
            state.handle(DaemonCall::SetGameMode(true)).1,
            Some(DaemonEvent::GameModeChanged(true))
        );
        assert_eq!(state.window_opened("0x4", "steam_app_10", ""), None);
        assert_eq!(state.window_closed("0x4"), None);
        assert_eq!(state.handle(DaemonCall::GameMode).0, Ok(json!(true)));
        assert_eq!(
            state.handle(DaemonCall::SetGameMode(false)).1,
            Some(DaemonEvent::GameModeChanged(false))
        );

        // with the automatic part off only the switch counts
        state.settings.game_mode.auto = false;
        assert_eq!(state.window_opened("0x5", "steam_app_10", ""), None);
        assert!(!state.game_mode());
        std::fs::remove_dir_all(root).unwrap();
    }
}
