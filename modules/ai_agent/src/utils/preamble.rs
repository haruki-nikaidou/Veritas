//! The system prompt an agent runs with, built from slots in a fixed order.

/// A part of the system prompt. The variants are in the order the prompt
/// renders them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot {
    /// The operator's instructions (`@ai_agent/agent`'s `system_prompt`).
    Site,
    /// The AI application's own instructions.
    Application,
    /// The objects the `run_script` tool reaches.
    Scripting,
    /// What the application adds after the scripting reference.
    Context,
}

const SLOTS: usize = 4;

/// A system prompt being built.
#[derive(Debug, Clone, Default)]
pub struct Preamble {
    slots: [String; SLOTS],
}

impl Preamble {
    /// Put `text` in `slot`, replacing what it held.
    pub fn set(&mut self, slot: Slot, text: impl Into<String>) {
        if let Some(held) = self.slots.get_mut(slot as usize) {
            *held = text.into();
        }
    }

    /// The slots in [`Slot`] order, each trimmed, the blank ones left out,
    /// separated by a blank line.
    pub fn render(&self) -> String {
        self.slots
            .iter()
            .map(|text| text.trim())
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_render_in_a_fixed_order() {
        let mut preamble = Preamble::default();
        preamble.set(Slot::Context, "context");
        preamble.set(Slot::Site, " site\n");
        preamble.set(Slot::Application, "application");
        assert_eq!(preamble.render(), "site\n\napplication\n\ncontext");
    }

    #[test]
    fn blank_slots_leave_no_gap() {
        let mut preamble = Preamble::default();
        preamble.set(Slot::Site, "  \n ");
        preamble.set(Slot::Context, "context");
        assert_eq!(preamble.render(), "context");
        assert_eq!(Preamble::default().render(), "");
    }
}
