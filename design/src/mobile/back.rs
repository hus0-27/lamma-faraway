//! The Android back gesture closes the top-most thing first. Keep one `BackStack` and push
//! a layer when something opens; on back, ask what to close.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Keyboard up while typing a message.
    Typing,
    ReactionTray,
    /// Any bottom sheet (join, identity, room settings, CC menu).
    Sheet,
    Chat,
    /// Controls showing over the film (back hides them first, sideways).
    Controls,
    /// Full screen / sideways forced.
    Fullscreen,
}

/// What back should do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackAction {
    Close(Layer),
    /// Nothing open in a room: ask "Leave Friday film night?" before leaving.
    ConfirmLeaveRoom,
    /// Outside a room with nothing open: let Android handle it (go home).
    System,
}

#[derive(Default, Debug)]
pub struct BackStack {
    layers: Vec<Layer>,
}

impl BackStack {
    pub fn new() -> Self {
        Self::default()
    }
    /// Something opened. Opening the same layer again moves it to the top.
    pub fn push(&mut self, l: Layer) {
        self.layers.retain(|x| *x != l);
        self.layers.push(l);
    }
    /// Something closed by itself (tapped away, timed out).
    pub fn remove(&mut self, l: Layer) {
        self.layers.retain(|x| *x != l);
    }
    pub fn is_open(&self, l: Layer) -> bool {
        self.layers.contains(&l)
    }
    /// The back gesture happened. Pops and returns what to close.
    pub fn back(&mut self, in_room: bool) -> BackAction {
        match self.layers.pop() {
            Some(l) => BackAction::Close(l),
            None if in_room => BackAction::ConfirmLeaveRoom,
            None => BackAction::System,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closes_top_first_then_asks_to_leave() {
        let mut b = BackStack::new();
        b.push(Layer::Chat);
        b.push(Layer::ReactionTray);
        assert_eq!(b.back(true), BackAction::Close(Layer::ReactionTray));
        assert_eq!(b.back(true), BackAction::Close(Layer::Chat));
        assert_eq!(b.back(true), BackAction::ConfirmLeaveRoom);
        assert_eq!(b.back(false), BackAction::System);
    }
}
