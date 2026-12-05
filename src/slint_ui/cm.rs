//! Slint connection manager: the window the customer sees when someone connects (`--cm`).
//!
//! RustDesk's server process starts `rustdesk.exe --cm` for each incoming login. That process
//! listens on the `_cm` IPC channel (`ui_cm_interface::start_ipc`) and calls our
//! `InvokeUiCM` handler when a connection arrives, ends or sends a chat message. The customer's
//! clicks go back through `ui_cm_interface::{authorize, close, send_chat, switch_permission}`.
//!
//! RustControll shows one connection at a time (the latest). `approve-mode = click` (see
//! `crate::rustcontroll`) means every connection waits here for Accept. The Accept window
//! comes to the front and stays on top until the customer answers. There are no permission
//! switches: Accept allows mouse and keyboard, files, and copy and paste. Once connected, the
//! same window shows the Tools page with a chat drawer.

use super::{format_clock, format_id, initial, ChatMsg, ClientConnection, ConnState};
use crate::ui_cm_interface::{self as cm_if, Client, ConnectionManager, InvokeUiCM};
use hbb_common::log;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::sync::{
    atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering},
    Mutex,
};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// RustDesk's connection id of the connection on screen (0 = none, or the connection dropped
/// and we are waiting for it to come back).
static CURRENT: AtomicI32 = AtomicI32::new(0);
/// When the current connection was accepted (unix seconds, 0 = not yet).
static SINCE: AtomicU64 = AtomicU64::new(0);
/// The support person's ID on screen, so a resumed session keeps its chat and timer.
static PEER: Mutex<String> = Mutex::new(String::new());
/// Counts drops, so an old wait doesn't close the window during a newer one.
static WAIT_ROUND: AtomicU64 = AtomicU64::new(0);
/// The customer pressed Disconnect: close at once instead of waiting for a reconnect.
static ENDED_HERE: AtomicBool = AtomicBool::new(false);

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
    // A message from the support person opens the chat drawer, unless the customer hid it;
    // then it only counts up on the Messages button.
    if !mine && !w.get_chat_open() {
        if w.get_chat_dismissed() {
            w.set_unread(w.get_unread() + 1);
        } else {
            w.set_chat_open(true);
        }
    }
}

/// How long the window waits for a dropped session; a little longer than the server lets it
/// back in, so a late resume still finds the window.
const RECONNECT_WAIT: Duration =
    Duration::from_secs(crate::rustcontroll::resume::WINDOW.as_secs() + 2);

/// Everything RustControll allows after Accept (there are no switches to turn them off).
const PERMISSIONS: [&str; 3] = ["keyboard", "file", "clipboard"];

fn mark_connected(w: &ClientConnection) {
    if SINCE.load(Ordering::SeqCst) == 0 {
        SINCE.store(now_secs(), Ordering::SeqCst);
    }
    w.set_elapsed(format_clock(now_secs().saturating_sub(SINCE.load(Ordering::SeqCst))).into());
    w.set_reconnecting(false);
    w.set_state(ConnState::Connected);
    #[cfg(windows)]
    {
        // Answered: the window no longer needs to stay above everything.
        super::front::raise(w.window(), false);
        super::tools_pane::open(w);
    }
}

/// Brings the window to the front once its native window exists (it may appear a moment after
/// `show()`). `on_top` keeps it above other windows while it asks for Accept.
#[cfg(windows)]
fn raise_when_ready(weak: slint::Weak<ClientConnection>, on_top: bool, tries: u32) {
    let Some(w) = weak.upgrade() else { return };
    if super::front::raise(w.window(), on_top) {
        if on_top {
            hold_on_top(weak);
        }
    } else if tries < 20 {
        slint::Timer::single_shot(Duration::from_millis(150), move || {
            raise_when_ready(weak, on_top, tries + 1)
        });
    }
}

/// Keeps the Accept window above other windows, once a second, until the customer answers.
#[cfg(windows)]
fn hold_on_top(weak: slint::Weak<ClientConnection>) {
    let Some(w) = weak.upgrade() else { return };
    if w.get_state() != ConnState::Ask {
        return;
    }
    super::front::keep_on_top(w.window());
    slint::Timer::single_shot(Duration::from_secs(1), move || hold_on_top(weak));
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
        // The same support person came back after a drop and the server let them in
        // without asking (crate::rustcontroll::resume): carry on with the same chat and clock.
        // The old connection may not have noticed the drop yet, so `current()` can still be set.
        let resumed = client.authorized
            && SINCE.load(Ordering::SeqCst) > 0
            && *PEER.lock().unwrap() == client.peer_id;
        let new = !resumed && current() != client.id;
        CURRENT.store(client.id, Ordering::SeqCst);
        *PEER.lock().unwrap() = client.peer_id.clone();
        WAIT_ROUND.fetch_add(1, Ordering::SeqCst);
        if new {
            SINCE.store(0, Ordering::SeqCst);
            ENDED_HERE.store(false, Ordering::SeqCst);
        }
        let (name, peer_id, authorized) =
            (client.name.clone(), client.peer_id.clone(), client.authorized);
        let _ = self.window.upgrade_in_event_loop(move |w| {
            w.set_peer_name(name.clone().into());
            w.set_who_initial(initial(&name).into());
            w.set_peer_id(format_id(&peer_id).into());
            if new {
                w.set_messages(ModelRc::new(VecModel::<ChatMsg>::default()));
                w.set_chat_open(false);
                w.set_chat_dismissed(false);
                w.set_unread(0);
            }
            let _ = w.show();
            if authorized {
                mark_connected(&w);
            } else {
                // A new connection waits for Accept: no tools until then.
                #[cfg(windows)]
                super::tools_pane::close(&w);
                w.set_state(ConnState::Ask);
                #[cfg(windows)]
                raise_when_ready(w.as_weak(), true, 0);
            }
        });
    }

    fn remove_connection(&self, id: i32, close: bool) {
        log::info!("cm: connection {id} removed (close={close})");
        if cm_if::get_clients_length() != 0 {
            return;
        }
        let accepted = SINCE.load(Ordering::SeqCst) > 0;
        if !accepted || ENDED_HERE.load(Ordering::SeqCst) {
            // Last connection gone: close the window and end the --cm process.
            let _ = slint::quit_event_loop();
            return;
        }
        // An accepted session dropped without the customer ending it. Keep the window and
        // wait a little: the server lets the same session back in without a new Accept.
        CURRENT.store(0, Ordering::SeqCst);
        let round = WAIT_ROUND.fetch_add(1, Ordering::SeqCst) + 1;
        log::info!("cm: waiting {:?} for the session to come back", RECONNECT_WAIT);
        let _ = self.window.upgrade_in_event_loop(move |w| {
            w.set_reconnecting(true);
            slint::Timer::single_shot(RECONNECT_WAIT, move || {
                if WAIT_ROUND.load(Ordering::SeqCst) == round
                    && current() == 0
                    && cm_if::get_clients_length() == 0
                {
                    log::info!("cm: the session did not come back");
                    let _ = slint::quit_event_loop();
                }
            });
        });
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
            for name in PERMISSIONS {
                cm_if::switch_permission(id, name.to_owned(), true);
            }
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
        ENDED_HERE.store(true, Ordering::SeqCst);
        if id == 0 {
            // Waiting for a dropped session: nothing to close, just stop waiting.
            let _ = slint::quit_event_loop();
            return;
        }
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
