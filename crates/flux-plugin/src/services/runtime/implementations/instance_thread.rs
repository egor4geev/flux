//! The instance's thread: its queue of calls, run one after another.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;

use crate::api::events::Event;
use crate::api::{InstanceConfig, MessageKind, PluginMessage};
use crate::log::Level;
use crate::services::runtime::{Call, EventSender, Runner};

/// The body of the plugin's thread: start, then the calls one by one until `Stop`.
pub(in crate::services::runtime) fn run(
    config: InstanceConfig,
    inbox: Receiver<Call>,
    events: EventSender,
    cancel: Arc<AtomicBool>,
) {
    let id: Arc<str> = config.entry.id().into();
    let messages = config.messages.clone();
    let log = config.log.clone();
    let stopping = cancel.clone();
    // A plugin with a service (API 0.5): the instance takes messages from the moment it starts,
    // and leaves when the thread ends.
    let membership = config
        .entry
        .manifest
        .service
        .then(|| crate::model::services::join(&id, config.role, &events));
    // Once the window has let the instance go, it hears nothing more from it.
    let send = |kind| {
        if !stopping.load(Ordering::Relaxed) {
            let _ = messages.unbounded_send(PluginMessage {
                plugin: id.clone(),
                kind,
            });
        }
    };
    let mut runner = match Runner::start(config, events, cancel) {
        Ok(runner) => runner,
        Err(stop) => {
            log.write(Level::Error, &format!("Couldn't start: {}", stop.error));
            send(MessageKind::Stopped {
                error: stop.error,
                details: stop.details,
            });
            return;
        }
    };
    send(MessageKind::Started);
    if let Some(membership) = &membership {
        membership.started();
    }
    let mut queue = VecDeque::new();
    loop {
        if queue.is_empty() {
            match inbox.recv() {
                Ok(call) => enqueue(&mut queue, call),
                // The instance is gone without `Stop` (it can't be, `Drop` sends it).
                Err(_) => break,
            }
        }
        while let Ok(call) = inbox.try_recv() {
            enqueue(&mut queue, call);
        }
        let Some(call) = queue.pop_front() else {
            continue;
        };
        let result = match call {
            Call::Command(command, context) => {
                runner.call(|plugin, store| plugin.run_command(store, &command, &context))
            }
            Call::Event(event) => {
                runner.store.data_mut().host.track(&event);
                runner.call(|plugin, store| plugin.on_event(store, &event))
            }
            Call::Settings(settings) => {
                runner.store.data_mut().host.settings = settings;
                Ok(())
            }
            Call::Root(root) => runner.set_root(root).map(|restarted| {
                if restarted {
                    send(MessageKind::Started);
                    if let Some(membership) = &membership {
                        membership.restarted();
                    }
                }
            }),
            Call::Stop => break,
        };
        if let Err(stop) = result {
            log.write(Level::Error, &format!("Stopped: {}", stop.error));
            // The service leaves before anyone hears it stopped: a message sent after that
            // fails instead of going to a queue nobody reads.
            drop(membership);
            send(MessageKind::Stopped {
                error: stop.error,
                details: stop.details,
            });
            return;
        }
    }
    runner.deactivate();
}

/// Puts a call into the queue; a document's `editor-changed` or `selection-changed`, or a timer's
/// tick, already waiting there makes a new one unnecessary; a picker's query waiting there is
/// replaced by the newer one (the plugin searches for what the user typed last), and so is a
/// Claude message's text (API 0.6: each one is the whole text so far).
fn enqueue(queue: &mut VecDeque<Call>, call: Call) {
    let waiting = |event: &Event| {
        queue.iter().any(|queued| match queued {
            Call::Event(queued) => queued.as_ref() == event,
            _ => false,
        })
    };
    if let Call::Event(boxed) = &call {
        if matches!(
            boxed.as_ref(),
            Event::EditorChanged(_)
                | Event::SelectionChanged(_)
                | Event::Timer(_)
                | Event::AgentsChanged
                | Event::FlowsChanged
        ) && waiting(boxed)
        {
            return;
        }
        if matches!(boxed.as_ref(), Event::TriggersChanged(_)) {
            let older = queue.iter_mut().find(|queued| {
                matches!(queued, Call::Event(queued)
                    if matches!(queued.as_ref(), Event::TriggersChanged(_)))
            });
            if let Some(older) = older {
                *older = call;
                return;
            }
        }
        if let Event::AgentText(text) = boxed.as_ref() {
            let older = queue.iter_mut().find(|queued| {
                matches!(queued, Call::Event(queued)
                    if matches!(queued.as_ref(), Event::AgentText(queued)
                        if queued.session == text.session && queued.message == text.message))
            });
            if let Some(older) = older {
                *older = call;
                return;
            }
        }
        if let Event::PickerQuery((picker, _)) = boxed.as_ref() {
            let older = queue.iter_mut().find(|queued| {
                matches!(queued, Call::Event(queued)
                    if matches!(queued.as_ref(), Event::PickerQuery((queued, _)) if queued == picker))
            });
            if let Some(older) = older {
                *older = call;
                return;
            }
        }
    }
    queue.push_back(call);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coalesces_bursts_of_one_document() {
        let mut queue = VecDeque::new();
        enqueue(&mut queue, Call::Event(Box::new(Event::EditorChanged(1))));
        enqueue(
            &mut queue,
            Call::Event(Box::new(Event::SelectionChanged(1))),
        );
        enqueue(&mut queue, Call::Event(Box::new(Event::EditorChanged(1))));
        enqueue(&mut queue, Call::Event(Box::new(Event::EditorChanged(2))));
        enqueue(&mut queue, Call::Event(Box::new(Event::SettingsChanged)));
        enqueue(&mut queue, Call::Event(Box::new(Event::SettingsChanged)));
        enqueue(&mut queue, Call::Event(Box::new(Event::Timer(7))));
        enqueue(&mut queue, Call::Event(Box::new(Event::Timer(7))));
        assert_eq!(queue.len(), 6);
    }

    fn events(queue: &VecDeque<Call>) -> Vec<Event> {
        queue
            .iter()
            .filter_map(|call| match call {
                Call::Event(event) => Some((**event).clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_pickers_newer_query_replaces_the_waiting_one() {
        let mut queue = VecDeque::new();
        enqueue(
            &mut queue,
            Call::Event(Box::new(Event::PickerQuery((1, "t".into())))),
        );
        enqueue(&mut queue, Call::Event(Box::new(Event::Timer(9))));
        enqueue(
            &mut queue,
            Call::Event(Box::new(Event::PickerQuery((2, "x".into())))),
        );
        enqueue(
            &mut queue,
            Call::Event(Box::new(Event::PickerQuery((1, "tr".into())))),
        );
        enqueue(&mut queue, Call::Event(Box::new(Event::Timer(9))));
        enqueue(
            &mut queue,
            Call::Event(Box::new(Event::PickerQuery((1, "tra".into())))),
        );
        assert_eq!(
            events(&queue),
            vec![
                Event::PickerQuery((1, "tra".into())),
                Event::Timer(9),
                Event::PickerQuery((2, "x".into())),
            ]
        );
    }
}
