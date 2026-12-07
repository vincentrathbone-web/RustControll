//! Tools pane in the connection window (the user's choices, 2 Dec 2026): a "Tools" button that
//! only shows while a support person is connected opens a pane on the right with the signed
//! Windows tools.
//!
//! The pane is a WebView2 page (an exception to "Slint only" for this pane). The page is built
//! into the app: it never loads anything from the internet (no URL, a strict content policy,
//! navigation and new windows blocked) and can only ask for a tool by its id. This side
//! downloads and checks the list and the scripts (`crate::rustcontroll::tools`), checks the
//! inputs again and runs the script (`crate::rustcontroll::tools_run`).
//!
//! TEMPORARY: `tools-test` builds also show a "Tools test" button on the Home window that opens
//! the same page in its own window, with no connection needed (`wire_test`).

use super::ClientConnection;
use crate::rustcontroll::{
    tools::{self, Bundle, Choice, FileRef, Tool, Value},
    tools_run::{self, Event, Handle, Job},
};
use hbb_common::{
    log,
    serde_json::{self, json},
};
use slint::{ComponentHandle, LogicalSize};
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, LazyLock, Mutex,
    },
    time::Duration,
};
use wry::{
    dpi::{PhysicalPosition, PhysicalSize},
    NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows,
};

/// Size of the connection window while the tools show (logical pixels).
const TOOLS_SIZE: (f32, f32) = (940.0, 660.0);
/// Size of the window while it asks for Accept (matches client-connection.slint).
const ASK_SIZE: (f32, f32) = (420.0, 600.0);
const PAGE: &str = include_str!("../../ui-slint/tools-pane.html");

struct View {
    webview: WebView,
    _context: WebContext,
    bounds: Option<(u32, u32, u32)>,
}

thread_local! {
    // The web view lives on the UI thread only.
    static VIEW: RefCell<Option<View>> = const { RefCell::new(None) };
    static PLACER: RefCell<Option<slint::Timer>> = const { RefCell::new(None) };
}

#[derive(Default)]
struct Shared {
    bundle: Option<Arc<Bundle>>,
    loading: bool,
    /// Checked scripts by path.
    scripts: HashMap<String, Arc<Vec<u8>>>,
    /// Pick lists filled by `list.ps1`: tool id -> input id -> choices.
    listed: HashMap<String, HashMap<String, Vec<Choice>>>,
    /// A run (or a pick-list run) is starting or going.
    busy: bool,
    run: Option<Handle>,
    run_no: u64,
    /// The run is a live tool: it stops when its screen or the pane closes.
    live: bool,
}

static SHARED: LazyLock<Mutex<Shared>> = LazyLock::new(Default::default);

/// TEMPORARY: set when the Home window's test window opens (tools-test builds only), so tools
/// may run without a connection.
static LOCAL_TEST: AtomicBool = AtomicBool::new(false);
/// False in the connection window: the tools are its main part and have no × button.
static CLOSABLE: AtomicBool = AtomicBool::new(true);

const NO_WEBVIEW: &str =
    "The tools pane needs Microsoft Edge WebView2, which is missing or broken on this PC.";

fn shared() -> std::sync::MutexGuard<'static, Shared> {
    SHARED.lock().unwrap_or_else(|e| e.into_inner())
}

/// Sends a message to the page (from any thread; it is delivered on the UI thread, in order).
fn send(msg: serde_json::Value) {
    let js = format!("window.rcRecv && window.rcRecv({msg})");
    let _ = slint::invoke_from_event_loop(move || {
        VIEW.with(|v| {
            if let Some(v) = v.borrow().as_ref() {
                if let Err(e) = v.webview.evaluate_script(&js) {
                    log::warn!("tools: could not reach the pane: {e}");
                }
            }
        });
    });
}

fn send_error(scope: &str, id: &str, msg: impl ToString) {
    send(json!({ "t": "error", "for": scope, "id": id, "msg": msg.to_string() }));
}

/// Only the client has the tools (not the admin app's own connection window).
pub fn wire(w: &ClientConnection) {
    w.set_tools_available(cfg!(not(feature = "admin")));
}

/// Shows the tools in the connection window once the customer accepts: they fill the window
/// under its top bar, next to the chat drawer when that is open.
pub fn open(w: &ClientConnection) {
    if !w.get_tools_available() || w.get_tools_open() || !super::cm::is_connected() {
        return;
    }
    CLOSABLE.store(false, Ordering::SeqCst);
    send(json!({ "t": "mode", "closable": false }));
    let win = w.window();
    w.set_tools_open(true);
    if !win.is_maximized() {
        let size = win.size().to_logical(win.scale_factor());
        win.set_size(LogicalSize::new(
            size.width.max(TOOLS_SIZE.0),
            size.height.max(TOOLS_SIZE.1),
        ));
    }
    let weak = w.as_weak();
    let area = move || {
        weak.upgrade()
            .map(|w| (w.get_tools_top(), w.get_tools_right()))
            .unwrap_or((0.0, 0.0))
    };
    if let Err(msg) = show(w, area, || {}) {
        w.set_tools_error(msg.into());
    }
}

/// Shows the web view in `w` (making it the first time) and keeps it in the window minus the
/// `area()` insets (top, right; logical pixels).
fn show<T: ComponentHandle + 'static>(
    w: &T,
    area: impl Fn() -> (f32, f32) + 'static,
    on_close: impl Fn() + 'static,
) -> Result<(), &'static str> {
    if VIEW.with(|v| v.borrow().is_none()) {
        match make_view(w.window(), on_close) {
            Ok(view) => VIEW.with(|v| *v.borrow_mut() = Some(view)),
            Err(e) => {
                log::error!("tools: could not open the pane: {e}");
                return Err(NO_WEBVIEW);
            }
        }
    }
    VIEW.with(|v| {
        if let Some(v) = v.borrow().as_ref() {
            let _ = v.webview.set_visible(true);
        }
    });
    place(w.window(), area());
    let weak = w.as_weak();
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(150), move || {
        if let Some(w) = weak.upgrade() {
            place(w.window(), area());
        }
    });
    PLACER.with(|p| *p.borrow_mut() = Some(timer));
    Ok(())
}

/// TEMPORARY (tools-test builds only): the Home window's "Tools test" button opens the pane in
/// its own window, and tools may run without a connection.
#[cfg(feature = "tools-test")]
pub fn wire_test(home: &super::ClientHome) {
    thread_local! {
        static TEST_WIN: RefCell<Option<super::ToolsTest>> = const { RefCell::new(None) };
    }
    home.set_tools_test(true);
    home.on_open_tools_test(|| {
        if let Some(tw) = TEST_WIN.with(|t| t.borrow().as_ref().map(|t| t.clone_strong())) {
            let _ = tw.show();
            return;
        }
        let tw = match super::ToolsTest::new() {
            Ok(tw) => tw,
            Err(e) => return log::error!("tools: could not open the test window: {e}"),
        };
        LOCAL_TEST.store(true, Ordering::SeqCst);
        let _ = tw.show();
        TEST_WIN.with(|t| *t.borrow_mut() = Some(tw.clone_strong()));
        let weak = tw.as_weak();
        slint::Timer::single_shot(Duration::from_millis(150), move || attach_test(weak, 0));
    });
}

/// Puts the web view into the test window once its native window exists (it may appear a moment
/// after `show()`).
#[cfg(feature = "tools-test")]
fn attach_test(weak: slint::Weak<super::ToolsTest>, tries: u32) {
    use wry::raw_window_handle::HasWindowHandle;
    let Some(tw) = weak.upgrade() else { return };
    if tw.window().window_handle().window_handle().is_err() && tries < 20 {
        slint::Timer::single_shot(Duration::from_millis(150), move || attach_test(weak, tries + 1));
        return;
    }
    let on_close = move || {
        if let Some(tw) = weak.upgrade() {
            let _ = tw.hide();
        }
    };
    if let Err(msg) = show(&tw, || (0.0, 0.0), on_close) {
        tw.set_tools_error(msg.into());
    }
}

/// Hides the tools and makes the window small again (a new connection asks for Accept).
pub fn close(w: &ClientConnection) {
    if !w.get_tools_open() {
        return;
    }
    w.set_tools_open(false);
    stop_live();
    PLACER.with(|p| *p.borrow_mut() = None);
    VIEW.with(|v| {
        if let Some(v) = v.borrow_mut().as_mut() {
            let _ = v.webview.set_visible(false);
            v.bounds = None;
        }
    });
    let win = w.window();
    if !win.is_maximized() {
        win.set_size(LogicalSize::new(ASK_SIZE.0, ASK_SIZE.1));
    }
}

/// Keeps the web view in the window minus the `top` and `right` insets (logical pixels). It is
/// a child window, so it does not follow Slint's layout by itself.
fn place(win: &slint::Window, (top, right): (f32, f32)) {
    let size = win.size();
    let scale = win.scale_factor();
    let top = ((top * scale).round() as u32).min(size.height);
    let right = ((right * scale).round() as u32).min(size.width);
    let (width, height) = (size.width - right, size.height - top);
    VIEW.with(|v| {
        let mut v = v.borrow_mut();
        let Some(v) = v.as_mut() else { return };
        if v.bounds == Some((top, width, height)) {
            return;
        }
        let r = v.webview.set_bounds(Rect {
            position: PhysicalPosition::new(0, top as i32).into(),
            size: PhysicalSize::new(width, height).into(),
        });
        if r.is_ok() {
            v.bounds = Some((top, width, height));
        }
    });
}

fn data_dir() -> std::path::PathBuf {
    // Not next to the exe: an installed copy can't write in Program Files.
    let base = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join(crate::rustcontroll::APP_NAME).join("WebView2")
}

fn make_view(win: &slint::Window, on_close: impl Fn() + 'static) -> wry::Result<View> {
    let mut context = WebContext::new(Some(data_dir()));
    let handle = win.window_handle();
    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_html(PAGE)
        .with_background_color((245, 245, 247, 255))
        .with_devtools(false)
        .with_hotkeys_zoom(false)
        .with_default_context_menus(false)
        .with_browser_accelerator_keys(false)
        // The page is our own HTML; it may never go anywhere else.
        .with_navigation_handler(|url| url.starts_with("about:") || url.starts_with("data:"))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_ipc_handler(move |req| on_message(&on_close, req.body()))
        .build_as_child(&handle)?;
    Ok(View {
        webview,
        _context: context,
        bounds: None,
    })
}

fn on_message(on_close: &dyn Fn(), body: &str) {
    let Ok(msg) = serde_json::from_str::<serde_json::Value>(body) else {
        return;
    };
    let id = msg["id"].as_str().unwrap_or("").to_owned();
    match msg["t"].as_str().unwrap_or("") {
        "ready" => {
            send(json!({ "t": "mode", "closable": CLOSABLE.load(Ordering::SeqCst) }));
            load(false)
        }
        "refresh" => load(true),
        "script" => show_script(id),
        "list" => fill_list(id),
        "run" => run_tool(id, msg["inputs"].clone()),
        "stop" => stop(),
        "open" => {
            // Only web pages from a tool's LINK lines (https).
            if let Some(url) = msg["url"].as_str().filter(|u| u.starts_with("https://")) {
                super::open_link(url);
            }
        }
        "close" => {
            stop_live();
            on_close()
        }
        _ => {}
    }
}

fn list_message(b: &Bundle) -> serde_json::Value {
    let tools: Vec<_> = b
        .tools
        .iter()
        .map(|t| {
            json!({
                "id": t.id, "category": t.category, "name": t.name, "description": t.description,
                "duration": t.duration, "admin": t.admin, "show_command_line": t.show_command_line,
                "changes": t.changes, "reboot": t.reboot, "steps": t.steps, "inputs": t.inputs,
                "has_list": t.list.is_some(), "live": t.live, "icon": t.icon,
            })
        })
        .collect();
    let categories: Vec<_> = b
        .categories
        .iter()
        .map(|c| json!({ "id": c.id, "name": c.name }))
        .collect();
    json!({
        "t": "list", "publisher": b.publisher, "serial": b.serial, "generated": b.generated,
        "categories": categories, "tools": tools,
    })
}

/// Sends the list, downloading and checking it first when needed (or when asked to).
fn load(force: bool) {
    let mut s = shared();
    if let (Some(b), false) = (s.bundle.clone(), force) {
        drop(s);
        send(list_message(&b));
        return;
    }
    if s.loading {
        return;
    }
    s.loading = true;
    drop(s);
    send(json!({ "t": "loading" }));
    std::thread::spawn(|| {
        let r = tools::fetch();
        let mut s = shared();
        s.loading = false;
        match r {
            Ok(b) => {
                let b = Arc::new(b);
                s.bundle = Some(b.clone());
                drop(s);
                send(list_message(&b));
            }
            Err(e) => {
                drop(s);
                log::warn!("tools: could not get the list: {e}");
                send_error("list", "", e);
            }
        }
    });
}

fn find_tool(id: &str) -> Option<Tool> {
    shared().bundle.as_ref()?.tool(id).cloned()
}

/// A script's checked bytes (downloaded once per pane session).
fn script_bytes(f: &FileRef) -> hbb_common::ResultType<Arc<Vec<u8>>> {
    if let Some(b) = shared().scripts.get(&f.path) {
        return Ok(b.clone());
    }
    let data = Arc::new(tools::fetch_file(f)?);
    shared().scripts.insert(f.path.clone(), data.clone());
    Ok(data)
}

fn show_script(id: String) {
    let Some(tool) = find_tool(&id) else { return };
    std::thread::spawn(move || match script_bytes(&tool.script) {
        Ok(b) => {
            let text = String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_owned();
            send(json!({ "t": "script", "id": id, "text": text }));
        }
        Err(e) => send_error("script", &id, e),
    });
}

/// Claims the single run slot; false when something is running or nobody is connected (the
/// temporary test window needs no connection).
fn claim(scope: &str, id: &str) -> bool {
    if !super::cm::is_connected() && !LOCAL_TEST.load(Ordering::SeqCst) {
        send_error(scope, id, "Tools can only run while your support person is connected.");
        return false;
    }
    let mut s = shared();
    if s.busy {
        drop(s);
        send_error(scope, id, "Another tool is still running.");
        return false;
    }
    s.busy = true;
    true
}

fn release() {
    let mut s = shared();
    s.busy = false;
    s.run = None;
    s.live = false;
}

/// Stops a live tool (one that runs while its screen is open), for example when the session
/// ends or the pane closes. Other tools keep running.
pub fn stop_live() {
    let run = {
        let s = shared();
        if !s.live {
            return;
        }
        s.run.clone()
    };
    if let Some(h) = run {
        let _ = h.stop();
    }
}

/// Runs the tool's `list.ps1` and sends the pick list it prints (`CHOICE value=Label`).
fn fill_list(id: String) {
    let Some(tool) = find_tool(&id) else { return };
    let Some(list) = tool.list.clone() else { return };
    if !claim("choices", &id) {
        return;
    }
    send(json!({ "t": "listing", "id": id }));
    std::thread::spawn(move || {
        let script = match script_bytes(&list) {
            Ok(b) => b,
            Err(e) => {
                release();
                send_error("choices", &id, e);
                return;
            }
        };
        let found: Arc<Mutex<(Vec<Choice>, Option<String>)>> = Default::default();
        let f = found.clone();
        let tool2 = tool.clone();
        let handle = tools_run::start(
            Job {
                title: format!("{}: list", tool.name),
                script: script.to_vec(),
                sha256: list.sha256.clone(),
                inputs: vec![],
                admin: tool.admin,
            },
            move |e| match e {
                Event::Line { kind, text } => {
                    let mut f = f.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(c) = tools::parse_choice(&text) {
                        f.0.push(c);
                    } else if kind == "err" && !text.starts_with("===") {
                        f.1 = Some(text);
                    }
                }
                Event::Done { code } => {
                    let (items, err) = std::mem::take(&mut *f.lock().unwrap_or_else(|e| e.into_inner()));
                    let mut s = shared();
                    let slot = s.listed.entry(tool2.id.clone()).or_default();
                    for inp in tool2.inputs.iter().filter(|i| i.choices.is_empty() && i.kind != "text") {
                        slot.insert(inp.id.clone(), items.clone());
                    }
                    drop(s);
                    release();
                    let error = (code != 0 && items.is_empty())
                        .then(|| err.unwrap_or_else(|| format!("The list could not be made (exit code {code}).")));
                    send(json!({ "t": "choices", "id": tool2.id, "items": items, "error": error }));
                }
            },
        );
        shared().run = Some(handle);
    });
}

fn run_tool(id: String, inputs: serde_json::Value) {
    let Some(tool) = find_tool(&id) else { return };
    let values: HashMap<String, Value> = serde_json::from_value(inputs).unwrap_or_default();
    let listed = shared().listed.get(&id).cloned().unwrap_or_default();
    let inputs = match tools::check_inputs(&tool, &values, &listed) {
        Ok(v) => v,
        Err(e) => {
            send_error("run", &id, e);
            return;
        }
    };
    if !claim("run", &id) {
        return;
    }
    let no = {
        let mut s = shared();
        s.run_no += 1;
        s.live = tool.live;
        s.run_no
    };
    log::info!("tools: running {} (version {})", tool.id, tool.version);
    send(json!({ "t": "started", "id": id, "run": no, "admin": tool.admin }));
    std::thread::spawn(move || {
        let script = match script_bytes(&tool.script) {
            Ok(b) => b,
            Err(e) => {
                release();
                send(json!({ "t": "line", "run": no, "k": "err", "s": e.to_string() }));
                send(json!({ "t": "done", "run": no, "code": -1 }));
                return;
            }
        };
        let tid = tool.id.clone();
        let handle = tools_run::start(
            Job {
                title: tool.name.clone(),
                script: script.to_vec(),
                sha256: tool.script.sha256.clone(),
                inputs,
                admin: tool.admin,
            },
            move |e| match e {
                Event::Line { kind, text } => {
                    send(json!({ "t": "line", "run": no, "k": kind, "s": text }));
                }
                Event::Done { code } => {
                    log::info!("tools: {tid} finished with exit code {code}");
                    release();
                    send(json!({ "t": "done", "run": no, "code": code }));
                }
            },
        );
        let mut s = shared();
        if s.busy && s.run_no == no {
            s.run = Some(handle);
        }
    });
}

fn stop() {
    let run = shared().run.clone();
    if let Some(h) = run {
        if let Err(e) = h.stop() {
            send(json!({ "t": "note", "msg": e }));
        }
    }
}
