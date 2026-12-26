//! Keyboard shortcuts. Read them with [`read`] once per frame.
//!
//! Keys are matched by physical position, so 1–6 work on AZERTY and other layouts, and
//! Shift+1–6 reaches the second row of reactions. While you type in a text field only
//! Escape is read (to leave the field).

use egui::{Context, Event, Key, Modifiers};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    PlayPause,
    Back10,
    Forward10,
    Mute,
    ToggleChat,
    ToggleReactions,
    /// 0–11, tray order.
    React(usize),
    SyncNow,
    Fullscreen,
    FileInfo,
    /// Close the top-most thing: tray, chat, menu, shortcut sheet, then fullscreen.
    Close,
    ShowShortcuts,
    /// The room owner covers or uncovers the picture.
    Cover,
}

/// Shortcut sheet rows: (keys, what it does). Show it under Settings and on `?`.
pub const SHEET: &[(&str, &str)] = &[
    ("Space", "Play or pause"),
    ("← / →", "Back or ahead 10 s"),
    ("M", "Mute"),
    ("S", "Sync everyone now"),
    ("C", "Open or close chat"),
    ("R", "Open or close reactions"),
    ("1 – 6", "Send a reaction, top row"),
    ("Shift 1 – 6", "Send a reaction, bottom row"),
    ("F", "Full screen"),
    ("I", "File info"),
    ("B", "Cover the picture for everyone (room owner)"),
    ("Esc", "Close what's open"),
    ("?", "Show these shortcuts"),
];

fn digit(k: Key) -> Option<usize> {
    Some(match k {
        Key::Num1 => 0,
        Key::Num2 => 1,
        Key::Num3 => 2,
        Key::Num4 => 3,
        Key::Num5 => 4,
        Key::Num6 => 5,
        _ => return None,
    })
}

/// Turns this frame's key presses into actions.
pub fn read(ctx: &Context) -> Vec<Action> {
    let typing = ctx.wants_keyboard_input();
    let mut out = Vec::new();
    ctx.input(|i| {
        for e in &i.events {
            let Event::Key {
                key,
                physical_key,
                pressed: true,
                repeat,
                modifiers,
            } = e
            else {
                continue;
            };
            let k = physical_key.unwrap_or(*key);
            if k == Key::Escape {
                out.push(Action::Close);
                continue;
            }
            if typing || modifiers.command || modifiers.ctrl || modifiers.alt {
                continue;
            }
            // Holding a reaction key repeats it (the tray is made for spamming); nothing else repeats.
            if let Some(n) = digit(k) {
                out.push(Action::React(if modifiers.shift { n + 6 } else { n }));
                continue;
            }
            if *repeat {
                continue;
            }
            let shift_only = *modifiers == Modifiers::SHIFT;
            let a = match k {
                Key::Space => Action::PlayPause,
                Key::ArrowLeft => Action::Back10,
                Key::ArrowRight => Action::Forward10,
                Key::M => Action::Mute,
                Key::C => Action::ToggleChat,
                Key::R => Action::ToggleReactions,
                Key::S => Action::SyncNow,
                Key::F => Action::Fullscreen,
                Key::I => Action::FileInfo,
                Key::B => Action::Cover,
                Key::Slash if shift_only => Action::ShowShortcuts,
                Key::Questionmark => Action::ShowShortcuts,
                _ => continue,
            };
            out.push(a);
        }
    });
    if !typing {
        // `?` arrives as text on some layouts.
        let q = ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, Event::Text(t) if t == "?"))
        });
        if q && !out.contains(&Action::ShowShortcuts) {
            out.push(Action::ShowShortcuts);
        }
    }
    out
}

/// The shortcut sheet as a small window.
pub fn sheet_window(ctx: &Context, open: &mut bool) {
    // A quick click that opens it is a press as well: that one must not close it again.
    let was_open = ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>("lamma-keys-open".into()), *open));
    let shown = egui::Window::new("Keyboard shortcuts")
        .open(open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            egui::Grid::new("lamma-keys")
                .num_columns(2)
                .spacing([24.0, 10.0])
                .show(ui, |ui| {
                    for (keys, what) in SHEET {
                        ui.label(
                            egui::RichText::new(*keys)
                                .font(crate::theme::mono_medium(crate::tokens::text::SMALL))
                                .color(crate::tokens::color::WOOL),
                        );
                        ui.label(egui::RichText::new(*what).color(crate::tokens::color::TEXT_2));
                        ui.end_row();
                    }
                });
        });
    // A press anywhere else closes it too.
    let pressed = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten());
    if was_open && shown.zip(pressed).is_some_and(|(window, at)| !window.response.rect.contains(at)) {
        *open = false;
    }
}
