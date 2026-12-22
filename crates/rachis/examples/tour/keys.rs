//! Key bindings, as data. One table drives key handling and the help page,
//! so a binding is changed in one place.

use ratatui::crossterm::event::KeyCode;

/// What a key asks the tour to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Select the next crate, or the next line of help.
    Next,
    /// Select the previous crate, or the previous line of help.
    Previous,
    /// Move between the crate list and the detail pane.
    SwitchPane,
    /// Next page of the detail pane, or of help.
    PageNext,
    /// Previous page of the detail pane, or of help.
    PagePrevious,
    /// The first crate.
    First,
    /// The last crate.
    Last,
    /// Open or close help.
    Help,
    /// Quit, or close help when it is open.
    Quit,
    /// Jump straight to crate 1 to 7 (digits, handled separately).
    Jump,
}

/// One row of the help page: the keys to press and what they do.
pub struct Binding {
    /// The keys as a person reads them.
    pub label: &'static str,
    /// The key codes that trigger the action.
    pub codes: &'static [KeyCode],
    /// The action.
    pub action: Action,
    /// What it does, in a few words.
    pub description: &'static str,
}

/// Every binding, in the order the help page lists them.
pub const BINDINGS: [Binding; 10] = [
    Binding {
        label: "↓ or j",
        codes: &[KeyCode::Down, KeyCode::Char('j')],
        action: Action::Next,
        description: "next crate, or next line of help",
    },
    Binding {
        label: "↑ or k",
        codes: &[KeyCode::Up, KeyCode::Char('k')],
        action: Action::Previous,
        description: "previous crate, or previous line of help",
    },
    Binding {
        label: "Tab",
        codes: &[KeyCode::Tab, KeyCode::BackTab],
        action: Action::SwitchPane,
        description: "switch between the list and the detail",
    },
    Binding {
        label: "PgDn or ]",
        codes: &[KeyCode::PageDown, KeyCode::Char(']')],
        action: Action::PageNext,
        description: "next page of the detail",
    },
    Binding {
        label: "PgUp or [",
        codes: &[KeyCode::PageUp, KeyCode::Char('[')],
        action: Action::PagePrevious,
        description: "previous page of the detail",
    },
    Binding { label: "g", codes: &[KeyCode::Char('g')], action: Action::First, description: "first crate" },
    Binding { label: "1 to 7", codes: &[], action: Action::Jump, description: "open that crate" },
    Binding { label: "?", codes: &[KeyCode::Char('?')], action: Action::Help, description: "show or hide this help" },
    Binding {
        label: "q or Esc",
        codes: &[KeyCode::Char('q'), KeyCode::Esc],
        action: Action::Quit,
        description: "ask before quitting, or close help",
    },
    Binding { label: "G", codes: &[KeyCode::Char('G')], action: Action::Last, description: "last crate" },
];

/// The action bound to `code`, if any. Digits 1 to 7 are `Jump`.
pub fn action_for(code: KeyCode) -> Option<Action> {
    if let KeyCode::Char(c) = code
        && ('1'..='7').contains(&c)
    {
        return Some(Action::Jump);
    }
    BINDINGS.iter().find(|binding| binding.codes.contains(&code)).map(|binding| binding.action)
}

/// The digit a key stands for, from `1` to `7`, counting from 0.
pub fn digit_index(code: KeyCode) -> Option<usize> {
    match code {
        KeyCode::Char(c @ '1'..='7') => Some(usize::from(c as u8 - b'1')),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_key_is_bound_twice() {
        let mut seen = Vec::new();
        for binding in &BINDINGS {
            for code in binding.codes {
                assert!(!seen.contains(code), "{code:?} is bound twice");
                seen.push(*code);
            }
        }
    }

    #[test]
    fn every_listed_code_resolves_to_its_action() {
        for binding in &BINDINGS {
            for code in binding.codes {
                assert_eq!(action_for(*code), Some(binding.action), "{code:?}");
            }
        }
    }

    #[test]
    fn digits_jump_and_count_from_zero() {
        assert_eq!(action_for(KeyCode::Char('3')), Some(Action::Jump));
        assert_eq!(digit_index(KeyCode::Char('1')), Some(0));
        assert_eq!(digit_index(KeyCode::Char('7')), Some(6));
        assert_eq!(digit_index(KeyCode::Char('8')), None);
        assert_eq!(digit_index(KeyCode::Char('0')), None);
    }

    #[test]
    fn unbound_keys_do_nothing() {
        assert_eq!(action_for(KeyCode::Char('x')), None);
    }
}
