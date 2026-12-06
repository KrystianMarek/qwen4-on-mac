//! Interactive game menu state machine (Main / Playing / Paused / Dead).
//!
//! Menus are drawn as NDC quads + bitmap-font text into the existing
//! `hud.wgsl` pipeline. Navigation supports both keyboard (Up/Down or W/S to
//! select, Enter/Space to activate, Esc to resume from Paused, R for New Game
//! from Dead) and mouse (hover highlights a button via NDC hit-test against
//! exact button rects; Left-click activates the hovered button).
//!
//! Whenever any menu is open the caller should release mouse capture and show
//! the cursor; combat is not ticked while Main or Paused is open.

use serde::{Deserialize, Serialize};

use crate::font;
use crate::renderer::HudVertex;

/// High-level menu / game state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MenuState {
    /// Main menu shown on app launch.
    #[default]
    Main,
    /// actively playing (no menu).
    Playing,
    /// Pause menu (opened with Esc while playing).
    Paused,
    /// Death menu (auto-opens when health <= 0).
    Dead,
}

impl MenuState {
    /// True when a menu overlay is open (and combat should be paused).
    pub const fn is_menu_open(self) -> bool {
        !matches!(self, MenuState::Playing)
    }
}

/// A clickable menu button (NDC rectangle + label + action).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuButton {
    /// Button label.
    pub label: &'static str,
    /// NDC rect: min corner (x, y), width, height.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Action triggered when activated.
    pub action: MenuAction,
}

/// What activating a menu button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    /// Start a new game (reset world, enter Playing, capture mouse).
    NewGame,
    /// Resume from pause (enter Playing, capture mouse).
    Resume,
    /// Exit the application.
    Exit,
}

/// The set of buttons for each menu screen.
#[must_use]
pub fn buttons_for(state: MenuState) -> Vec<MenuButton> {
    match state {
        MenuState::Main => vec![
            MenuButton {
                label: "NEW GAME",
                x: -0.15,
                y: -0.10,
                w: 0.30,
                h: 0.08,
                action: MenuAction::NewGame,
            },
            MenuButton {
                label: "EXIT",
                x: -0.15,
                y: -0.22,
                w: 0.30,
                h: 0.08,
                action: MenuAction::Exit,
            },
        ],
        MenuState::Paused => vec![
            MenuButton {
                label: "RESUME",
                x: -0.15,
                y: -0.06,
                w: 0.30,
                h: 0.08,
                action: MenuAction::Resume,
            },
            MenuButton {
                label: "NEW GAME",
                x: -0.15,
                y: -0.18,
                w: 0.30,
                h: 0.08,
                action: MenuAction::NewGame,
            },
            MenuButton {
                label: "EXIT",
                x: -0.15,
                y: -0.30,
                w: 0.30,
                h: 0.08,
                action: MenuAction::Exit,
            },
        ],
        MenuState::Dead => vec![
            MenuButton {
                label: "NEW GAME",
                x: -0.15,
                y: -0.10,
                w: 0.30,
                h: 0.08,
                action: MenuAction::NewGame,
            },
            MenuButton {
                label: "EXIT",
                x: -0.15,
                y: -0.22,
                w: 0.30,
                h: 0.08,
                action: MenuAction::Exit,
            },
        ],
        MenuState::Playing => Vec::new(),
    }
}

/// The menu UI controller: tracks the current state and selected button index.
#[derive(Debug, Clone)]
pub struct MenuUi {
    pub state: MenuState,
    /// Index of the keyboard-selected button (for Up/Down navigation).
    pub selected: usize,
    /// Index of the mouse-hovered button (usize::MAX = none).
    pub hovered: Option<usize>,
}

impl Default for MenuUi {
    fn default() -> Self {
        Self {
            state: MenuState::Main,
            selected: 0,
            hovered: None,
        }
    }
}

impl MenuUi {
    /// Create a menu UI starting at the main menu.
    pub fn new() -> Self {
        Self::default()
    }

    /// Move the keyboard selection up/down within the current menu's buttons.
    pub fn move_selection(&mut self, delta: isize) {
        let buttons = buttons_for(self.state);
        if buttons.is_empty() {
            return;
        }
        let n = buttons.len() as isize;
        let mut idx = self.selected as isize + delta;
        idx = idx.rem_euclid(n);
        self.selected = idx as usize;
    }

    /// Activate the currently keyboard-selected button.
    pub fn activate_selected(&self) -> Option<MenuAction> {
        buttons_for(self.state).get(self.selected).map(|b| b.action)
    }

    /// Hit-test an NDC point (mx, my) against the current menu's buttons.
    /// Returns the index of the hovered button, or `None`.
    #[must_use]
    pub fn hit_test(&self, mx: f32, my: f32) -> Option<usize> {
        buttons_for(self.state)
            .iter()
            .position(|b| mx >= b.x && mx <= b.x + b.w && my >= b.y && my <= b.y + b.h)
    }

    /// Render the menu overlay (title, stats, buttons, controls legend) into a
    /// HUD vertex buffer. `aspect` corrects font/button proportions.
    pub fn render(&self, v: &mut Vec<HudVertex>, aspect: f32, kills: u32, score: u32) {
        if self.state == MenuState::Playing {
            return;
        }
        // Dim the whole screen behind the menu.
        push_rect(v, -1.0, -1.0, 2.0, 2.0, [0.0, 0.0, 0.0, 0.6]);

        let px = 0.008; // font pixel size
        let title_px = 0.02; // larger title font

        let (title, stats) = match self.state {
            MenuState::Main => ("QUAKE METAL", None),
            MenuState::Paused => ("PAUSED", Some((kills, score))),
            MenuState::Dead => ("YOU DIED", Some((kills, score))),
            MenuState::Playing => return,
        };

        // Title (centered near the top).
        let title_w = font::text_width(title, title_px, aspect);
        font::draw_text(
            v,
            title,
            -title_w * 0.5,
            0.35,
            title_px,
            [1.0, 1.0, 1.0, 1.0],
            aspect,
        );

        // Stats line (kills / score) for Paused/Dead.
        if let Some((k, s)) = stats {
            let stats_text = format!("KILLS {k}  SCORE {s}");
            let sw = font::text_width(&stats_text, px, aspect);
            font::draw_text(
                v,
                &stats_text,
                -sw * 0.5,
                0.2,
                px,
                [1.0, 0.85, 0.2, 1.0],
                aspect,
            );
        }

        // Buttons (highlight the selected/hovered one).
        let buttons = buttons_for(self.state);
        for (i, b) in buttons.iter().enumerate() {
            let highlighted =
                self.hovered == Some(i) || (self.hovered.is_none() && self.selected == i);
            let bg = if highlighted {
                [0.3, 0.3, 0.4, 0.95]
            } else {
                [0.12, 0.12, 0.16, 0.9]
            };
            push_rect(v, b.x, b.y, b.w, b.h, bg);
            // Border.
            push_rect(v, b.x, b.y + b.h, b.w, 0.004, [0.6, 0.6, 0.7, 1.0]);
            push_rect(v, b.x, b.y, b.w, 0.004, [0.6, 0.6, 0.7, 1.0]);
            // Label (centered in the button).
            let lw = font::text_width(b.label, px, aspect);
            font::draw_text(
                v,
                b.label,
                b.x + (b.w - lw) * 0.5,
                b.y + b.h * 0.5 + px * 4.0,
                px,
                if highlighted {
                    [1.0, 1.0, 1.0, 1.0]
                } else {
                    [0.8, 0.8, 0.8, 1.0]
                },
                aspect,
            );
        }

        // Controls legend (bottom).
        let legend = match self.state {
            MenuState::Main => "WASD MOVE  MOUSE LOOK  CLICK FIRE  1/2 WEAPON  ESC MENU",
            MenuState::Paused => "UP/DOWN SELECT  ENTER ACTIVATE  ESC RESUME",
            MenuState::Dead => "R NEW GAME  ESC/CLICK EXIT",
            MenuState::Playing => "",
        };
        if !legend.is_empty() {
            let lw = font::text_width(legend, 0.005, aspect);
            font::draw_text(
                v,
                legend,
                -lw * 0.5,
                // Placed cleanly below the EXIT button (y=-0.30 bottom edge)
                // and well above the bottom HUD bars (which are suppressed
                // while a menu is open), so there is zero overlap.
                -0.46,
                0.005,
                [0.7, 0.7, 0.7, 1.0],
                aspect,
            );
        }
    }
}

/// Push an NDC rectangle (two triangles) as 6 vertices.
fn push_rect(v: &mut Vec<HudVertex>, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
    let (x0, y0) = (x, y);
    let (x1, y1) = (x + w, y + h);
    v.push(HudVertex {
        pos: [x0, y0],
        color,
    });
    v.push(HudVertex {
        pos: [x1, y0],
        color,
    });
    v.push(HudVertex {
        pos: [x1, y1],
        color,
    });
    v.push(HudVertex {
        pos: [x0, y0],
        color,
    });
    v.push(HudVertex {
        pos: [x1, y1],
        color,
    });
    v.push(HudVertex {
        pos: [x0, y1],
        color,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_state_transitions() {
        let mut ui = MenuUi::new();
        assert_eq!(ui.state, MenuState::Main);
        assert!(ui.state.is_menu_open());

        // Main -> Playing (new game).
        ui.state = MenuState::Playing;
        assert!(!ui.state.is_menu_open());

        // Playing -> Paused.
        ui.state = MenuState::Paused;
        assert!(ui.state.is_menu_open());

        // Paused -> Playing (resume).
        ui.state = MenuState::Playing;
        assert!(!ui.state.is_menu_open());

        // health == 0 -> Dead.
        ui.state = MenuState::Dead;
        assert!(ui.state.is_menu_open());

        // Dead -> New Game -> Playing.
        ui.state = MenuState::Playing;
        assert!(!ui.state.is_menu_open());
    }

    #[test]
    fn main_menu_has_new_game_and_exit() {
        let buttons = buttons_for(MenuState::Main);
        assert_eq!(buttons.len(), 2);
        assert_eq!(buttons[0].label, "NEW GAME");
        assert_eq!(buttons[0].action, MenuAction::NewGame);
        assert_eq!(buttons[1].label, "EXIT");
        assert_eq!(buttons[1].action, MenuAction::Exit);
    }

    #[test]
    fn paused_menu_has_resume_newgame_exit() {
        let buttons = buttons_for(MenuState::Paused);
        assert_eq!(buttons.len(), 3);
        assert_eq!(buttons[0].action, MenuAction::Resume);
        assert_eq!(buttons[1].action, MenuAction::NewGame);
        assert_eq!(buttons[2].action, MenuAction::Exit);
    }

    #[test]
    fn selection_wraps() {
        let mut ui = MenuUi::new();
        // Main menu has 2 buttons.
        ui.move_selection(1);
        assert_eq!(ui.selected, 1);
        ui.move_selection(1); // wraps to 0
        assert_eq!(ui.selected, 0);
        ui.move_selection(-1); // wraps to 1
        assert_eq!(ui.selected, 1);
    }

    #[test]
    fn hit_test_finds_button() {
        let ui = MenuUi::new();
        let buttons = buttons_for(MenuState::Main);
        let b = &buttons[0];
        // Center of the first button.
        let cx = b.x + b.w * 0.5;
        let cy = b.y + b.h * 0.5;
        assert_eq!(ui.hit_test(cx, cy), Some(0));
        // Outside any button.
        assert_eq!(ui.hit_test(0.9, 0.9), None);
    }

    #[test]
    fn activate_selected_returns_action() {
        let ui = MenuUi::new();
        assert_eq!(ui.activate_selected(), Some(MenuAction::NewGame));
    }

    #[test]
    fn render_emits_menu_geometry() {
        let ui = MenuUi::new();
        let mut v = Vec::new();
        ui.render(&mut v, 16.0 / 9.0, 0, 0);
        // Main menu: dim background + title + 2 buttons + legend => many quads.
        assert!(v.len() > 100, "menu should render substantial geometry");
        assert_eq!(v.len() % 6, 0, "vertices should come in quads");
    }

    #[test]
    fn playing_renders_nothing() {
        let mut ui = MenuUi::new();
        ui.state = MenuState::Playing;
        let mut v = Vec::new();
        ui.render(&mut v, 16.0 / 9.0, 0, 0);
        assert!(v.is_empty(), "Playing state should not render a menu");
    }
}
