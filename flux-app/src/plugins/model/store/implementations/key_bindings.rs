use flux_plugin::log::{Level, PluginLog};
use gpui::{Action, App, KeyBinding, KeybindingKeystroke, Keystroke};

use crate::plugins::model::store::BoundKeys;

// --- Keys ---

/// Binds a plugin's keys to `action` in the window, unless the keystrokes are invalid or Flux
/// (or another plugin) already uses them; the plugin's log says why not.
pub(in crate::plugins::model::store) fn bind_plugin_keys<A: Action + std::fmt::Debug>(
    keys: &str,
    action: A,
    what: &str,
    log: &PluginLog,
    cx: &mut App,
) {
    let marker = format!("{action:?} {keys}");
    if !cx.default_global::<BoundKeys>().0.insert(marker) {
        return;
    }
    // A manifest's keys are macOS keys, as Flux's own; the check and the binding use the system's.
    let system_keys = crate::base::keymap::system_keys(keys);
    let Some(strokes) = parse_keystrokes(&system_keys) else {
        return log.write(
            Level::Warn,
            &format!("The keys \"{keys}\" of the {what} aren't valid"),
        );
    };
    let taken = cx
        .key_bindings()
        .borrow()
        .bindings()
        .find(|binding| same_keystrokes(binding.keystrokes(), &strokes))
        .map(|binding| binding.action().name().to_string());
    if let Some(name) = taken {
        return log.write(
            Level::Warn,
            &format!("The keys \"{keys}\" of the {what} are taken by {name}"),
        );
    }
    cx.bind_keys([KeyBinding::new(&system_keys, action, Some("Workspace"))]);
}

/// `cmd-shift-t`, `cmd-k cmd-t`: the keystrokes, none if any of them is invalid.
fn parse_keystrokes(keys: &str) -> Option<Vec<Keystroke>> {
    let strokes = keys
        .split_whitespace()
        .map(Keystroke::parse)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    (!strokes.is_empty()).then_some(strokes)
}

/// The same keystrokes, modifiers and keys.
fn same_keystrokes(bound: &[KeybindingKeystroke], wanted: &[Keystroke]) -> bool {
    bound.len() == wanted.len()
        && bound.iter().zip(wanted).all(|(bound, wanted)| {
            bound.inner().modifiers == wanted.modifiers && bound.inner().key == wanted.key
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::model::store::OpenManager;

    #[test]
    fn keystrokes_are_parsed_and_compared() {
        assert!(parse_keystrokes("cmd-shift-t").is_some());
        assert!(parse_keystrokes("cmd-k cmd-t").is_some_and(|strokes| strokes.len() == 2));
        assert!(parse_keystrokes("").is_none());
        let bound = KeyBinding::new("cmd-shift-t", OpenManager, None);
        let same = parse_keystrokes("cmd-shift-t").unwrap();
        let other = parse_keystrokes("cmd-t").unwrap();
        assert!(same_keystrokes(bound.keystrokes(), &same));
        assert!(!same_keystrokes(bound.keystrokes(), &other));
    }
}
