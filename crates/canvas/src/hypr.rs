use tau_hypr::{Instance, lua};

use crate::Rect;
use crate::engine::{Desk, Screen, Win};

/// Hyprland as the canvas sees it.
pub struct Hypr(pub Instance);

fn text<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

impl Desk for Hypr {
    fn screens(&mut self) -> Result<Vec<Screen>, String> {
        let monitors = self.0.monitors().map_err(text)?;
        Ok(monitors
            .into_iter()
            .map(|monitor| {
                let (x, y, w, h) = monitor.layout();
                Screen {
                    name: monitor.name,
                    workspace: monitor.active_workspace.id.to_string(),
                    view: Rect::new(x, y, w, h),
                    focused: monitor.focused,
                }
            })
            .collect())
    }

    fn windows(&mut self) -> Result<Vec<Win>, String> {
        let clients = self.0.clients().map_err(text)?;
        Ok(clients
            .into_iter()
            .filter(|client| client.mapped && !client.hidden && !client.pinned && client.floating)
            .map(|client| Win {
                address: client.address,
                workspace: client.workspace.id.to_string(),
                rect: Rect::new(
                    client.at.0 as f64,
                    client.at.1 as f64,
                    client.size.0 as f64,
                    client.size.1 as f64,
                ),
                class: client.class,
                title: client.title,
                pid: client.pid,
            })
            .collect())
    }

    fn active(&mut self) -> Result<Option<String>, String> {
        Ok(self.0.active_window().map_err(text)?.map(|client| client.address))
    }

    // One eval, and the loop runs inside Hyprland: a request per window would stall it.
    fn shift_all(&mut self, workspace: &str, dx: i64, dy: i64) -> Result<(), String> {
        let source = format!(
            "for _, w in ipairs(hl.get_windows() or {{}}) do \
             if w.mapped and not w.hidden and not w.pinned and w.floating and w.workspace \
             and tostring(w.workspace.id) == {workspace} then \
             hl.dispatch(hl.dsp.window.move({{ x = {dx}, y = {dy}, relative = true, window = \"address:\" .. w.address }})) \
             end end",
            workspace = lua::string(workspace),
        );
        self.0.eval(&source).map_err(text)
    }

    fn place(&mut self, address: &str, x: i64, y: i64) -> Result<(), String> {
        self.0.eval(&lua::move_window(address, x, y, false)).map_err(text)
    }

    fn focus(&mut self, address: &str) -> Result<(), String> {
        let source = format!(
            "hl.dispatch(hl.dsp.focus({{ window = {} }}))",
            lua::window(address)
        );
        self.0.eval(&source).map_err(text)
    }
}
