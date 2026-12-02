//! Slint connection manager: the window the customer sees when someone connects (`--cm`).
//!
//! RustDesk's server process starts `rustdesk.exe --cm` for each incoming login. That process
//! listens on the `_cm` IPC channel (`ui_cm_interface::start_ipc`) and calls our
//! `InvokeUiCM` handler when a connection arrives, ends or sends a chat message. The customer's
//! clicks go back through `ui_cm_interface::{authorize, close, send_chat, switch_permission}`.
//!
//! RustControll shows one connection at a time (the latest). `approve-mode = click` (see
//! `crate::rustcontroll`) means every connection waits here for Accept.

use super::{format_clock, format_id, initial, ChatMsg, ClientConnection, ConnState};
use crate::ui_cm_interface::{self as cm_if, Client, ConnectionManager, InvokeUiCM};
use hbb_common::log;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// RustDesk's connection id of the connection on screen (0 = none yet).
static CURRENT: AtomicI32 = AtomicI32::new(0);
/// When the current connection was accepted (unix seconds, 0 = not yet).
static SINCE: AtomicU64 = AtomicU64::new(0);

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn current() -> i32 {
    CURRENT.load(Ordering::SeqCst)
}

/// True while the customer has accepted the connection on screen (the Tools pane only works
/// then).
pub(super) fn is_connected() -> bool {
    current() != 0 && SINCE.load(Ordering::SeqCst) > 0
}

fn push_message(w: &ClientConnection, mine: bool, text: String) {
    let model = w.get_messages();
    if let Some(vec) = model.as_any().downcast_ref::<VecModel<ChatMsg>>() {
        vec.push(ChatMsg {
            mine,
            text: text.into(),
        });
    }
}

fn mark_connected(w: &ClientConnection) {
    if SINCE.load(Ordering::SeqCst) == 0 {
        SINCE.store(now_secs(), Ordering::SeqCst);
    }
    w.set_elapsed(format_clock(0).into());
    w.set_state(ConnState::Connected);
}

/// Receives RustDesk's connection-manager events (on the IPC thread) and forwards them to
/// the Slint window (on the UI thread).
#[derive(Clone)]
struct SlintCmHandler {
    window: slint::Weak<ClientConnection>,
}

impl InvokeUiCM for SlintCmHandler {
    fn add_connection(&self, client: &Client) {
        log::info!(
            "cm: connection {} from {} ({}), authorized={}",
            client.id,
            client.name,
            client.peer_id,
            client.authorized
        );
        let new = current() != client.id;
        CURRENT.store(client.id, Ordering::SeqCst);
        if new {
            SINCE.store(0, Ordering::SeqCst);
        }
        let (name, peer_id, authorized) =
            (client.name.clone(), client.peer_id.clone(), client.authorized);
        let (keyboard, file, clipboard) = (client.keyboard, client.file, client.clipboard);
        let _ = self.window.upgrade_in_event_loop(move |w| {
            w.set_peer_name(name.clone().into());
            w.set_who_initial(initial(&name).into());
            w.set_peer_id(format_id(&peer_id).into());
            w.set_perm_keyboard(keyboard);
            w.set_perm_file(file);
            w.set_perm_clipboard(clipboard);
            if new {
                w.set_messages(ModelRc::new(VecModel::<ChatMsg>::default()));
            }
            if authorized {
                mark_connected(&w);
            } else {
                // A new connection waits for Accept: no tools until then.
                #[cfg(windows)]
                super::tools_pane::close(&w);
                w.set_state(ConnState::Ask);
            }
            let _ = w.show();
        });
    }

    fn remove_connection(&self, id: i32, close: bool) {
        log::info!("cm: connection {id} removed (close={close})");
        if cm_if::get_clients_length() == 0 {
            // Last connection gone: close the window and end the --cm process.
            let _ = slint::quit_event_loop();
        }
    }

    fn new_message(&self, id: i32, text: String) {
        if id != current() {
            return;
        }
        let _ = self
            .window
            .upgrade_in_event_loop(move |w| push_message(&w, false, text));
    }

    fn change_theme(&self, _dark: String) {}
    fn change_language(&self) {}
    fn show_elevation(&self, _show: bool) {}
    fn update_voice_call_state(&self, _client: &Client) {}
    fn file_transfer_log(&self, _action: &str, _log: &str) {}
}

pub fn run() -> Result<(), slint::PlatformError> {
    let window = ClientConnection::new()?;
    window.set_app_name(crate::common::get_app_name().into());
    window.set_messages(ModelRc::new(VecModel::<ChatMsg>::default()));

    window.on_accept({
        let weak = window.as_weak();
        move || {
            let id = current();
            log::info!("cm: customer accepted connection {id}");
            cm_if::authorize(id);
            if let Some(w) = weak.upgrade() {
                mark_connected(&w);
            }
        }
    });
    window.on_deny(|| {
        let id = current();
        log::info!("cm: customer denied connection {id}");
        cm_if::close(id);
    });
    window.on_disconnect(|| {
        let id = current();
        log::info!("cm: customer disconnected {id}");
        cm_if::close(id);
    });
    window.on_send_chat({
        let weak = window.as_weak();
        move |text| {
            let text = text.to_string();
            cm_if::send_chat(current(), text.clone());
            if let Some(w) = weak.upgrade() {
                push_message(&w, true, text);
            }
        }
    });
    window.on_permission_changed(|name, on| {
        log::info!("cm: permission {name} -> {on}");
        cm_if::switch_permission(current(), name.to_string(), on);
    });
    #[cfg(windows)]
    super::tools_pane::wire(&window);

    // Connected-for clock.
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(1), {
        let weak = window.as_weak();
        move || {
            let since = SINCE.load(Ordering::SeqCst);
            if let (Some(w), true) = (weak.upgrade(), since > 0) {
                w.set_elapsed(format_clock(now_secs().saturating_sub(since)).into());
            }
        }
    });

    // Start listening for RustDesk's connection events.
    let cm = ConnectionManager {
        ui_handler: SlintCmHandler {
            window: window.as_weak(),
        },
    };
    std::thread::spawn(move || cm_if::start_ipc(cm));

    // The window stays hidden until the first connection arrives (add_connection shows it).
    slint::run_event_loop_until_quit()?;
    drop(window);
    Ok(())
}
