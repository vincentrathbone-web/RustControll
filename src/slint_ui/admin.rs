//! Admin app: the Devices window (customers, device tiles, Add device, online dots).
//! Double-clicking a tile starts a remote session in its own process (`--connect <id>`).

use super::{
    format_id, initial, open_link, updates, AdminDevices, CustomerGroup, CustomerItem, DeviceDetail, DeviceTile,
    SessionRow,
};
use crate::admin_store::{
    duration_minutes, export_csv, export_file_name, format_minutes, wallpaper_path, Device, Store,
};
use hbb_common::{
    chrono::{DateTime, Datelike, Local, NaiveDate, TimeZone},
    log, tokio,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{
    cell::RefCell,
    collections::HashSet,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};

const TINTS: [u32; 6] = [0x2c3e6b, 0xe08a6a, 0x7fb5d0, 0x8fa898, 0xe0a85a, 0x3a3f4b];

/// Stable tile colour for a device ID.
pub fn tint_index(id: &str) -> usize {
    id.bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % TINTS.len()
}

fn subtitle(d: &Device) -> String {
    let parts: Vec<&str> = [d.brand.as_deref(), d.model.as_deref()]
        .into_iter()
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .collect();
    if parts.is_empty() {
        "Connect once to fill in details".to_owned()
    } else {
        parts.join(" ")
    }
}

/// The device's saved wallpaper picture, if one has arrived.
fn wallpaper(id: &str) -> (slint::Image, bool) {
    let p = wallpaper_path(id);
    if p.exists() {
        match slint::Image::load_from_path(&p) {
            Ok(img) => return (img, true),
            Err(e) => log::warn!("Could not load wallpaper {}: {e:?}", p.display()),
        }
    }
    (slint::Image::default(), false)
}

fn tile(d: &Device, online: &HashSet<String>) -> DeviceTile {
    let name = d.display_name();
    let t = TINTS[tint_index(&d.id)];
    let (wallpaper, has_wallpaper) = wallpaper(&d.id);
    DeviceTile {
        wallpaper,
        has_wallpaper,
        id: d.id.clone().into(),
        id_text: format_id(&d.id).into(),
        initial: initial(&name).into(),
        name: name.into(),
        subtitle: subtitle(d).into(),
        online: online.contains(&d.id),
        tint: slint::Color::from_rgb_u8((t >> 16) as u8, (t >> 8) as u8, t as u8),
    }
}

struct State {
    store: Store,
    online: HashSet<String>,
    last_export: Option<PathBuf>,
}

fn fmt_time(t: i64, f: &str) -> String {
    Local
        .timestamp_opt(t, 0)
        .single()
        .map(|d| d.format(f).to_string())
        .unwrap_or_default()
}

fn midnight(d: NaiveDate) -> i64 {
    d.and_hms_opt(0, 0, 0)
        .and_then(|t| Local.from_local_datetime(&t).earliest())
        .map(|t| t.timestamp())
        .unwrap_or(0)
}

/// Export period (This month / Last month / This year / All time) as [from, to)
/// timestamps plus the first and last day for the file name.
fn period_range(idx: i32, now: DateTime<Local>) -> (i64, i64, String, String) {
    let today = now.date_naive();
    let month = |y: i32, m: u32| NaiveDate::from_ymd_opt(y, m, 1).unwrap_or(today);
    let this_month = month(today.year(), today.month());
    let (from, to) = match idx {
        0 if today.month() == 12 => (this_month, month(today.year() + 1, 1)),
        0 => (this_month, month(today.year(), today.month() + 1)),
        1 if today.month() == 1 => (month(today.year() - 1, 12), this_month),
        1 => (month(today.year(), today.month() - 1), this_month),
        2 => (month(today.year(), 1), month(today.year() + 1, 1)),
        _ => {
            let to = today.succ_opt().unwrap_or(today);
            return (0, midnight(to), "start".into(), today.format("%Y-%m-%d").to_string());
        }
    };
    let last_day = to.pred_opt().unwrap_or(from);
    (
        midnight(from),
        midnight(to),
        from.format("%Y-%m-%d").to_string(),
        last_day.format("%Y-%m-%d").to_string(),
    )
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

fn show_details(w: &AdminDevices, st: &State, id: &str) {
    let Some(d) = st.store.device(id) else {
        w.set_show_details(false);
        return;
    };
    let opt = |o: &Option<String>| SharedString::from(o.clone().unwrap_or_default());
    let (wallpaper, has_wallpaper) = wallpaper(&d.id);
    w.set_detail(DeviceDetail {
        id: d.id.clone().into(),
        id_text: format_id(&d.id).into(),
        name: d.display_name().into(),
        customer: st
            .store
            .customer(&d.customer_id)
            .map(|c| c.name.clone())
            .unwrap_or_default()
            .into(),
        online: st.online.contains(&d.id),
        wallpaper,
        has_wallpaper,
        has_info: d.info_updated_at.is_some(),
        os: opt(&d.os_version),
        brand: opt(&d.brand),
        model: opt(&d.model),
        hostname: opt(&d.hostname),
        username: opt(&d.username),
        client_version: opt(&d.client_version),
        updated: d
            .info_updated_at
            .map(|t| fmt_time(t, "%a %-d %b %Y, %H:%M"))
            .unwrap_or_default()
            .into(),
    });
    let sessions = st.store.sessions_of(id);
    let rows: Vec<SessionRow> = sessions
        .iter()
        .map(|s| SessionRow {
            id: s.id.clone().into(),
            date: fmt_time(s.start, "%a %-d %b %Y").into(),
            start: fmt_time(s.start, "%H:%M").into(),
            end: s
                .end
                .map(|e| fmt_time(e, "%H:%M"))
                .unwrap_or_else(|| "Running".to_owned())
                .into(),
            duration: s
                .end
                .map(|e| format_minutes(duration_minutes(s.start, e)))
                .unwrap_or_default()
                .into(),
            note: s.note.clone().into(),
        })
        .collect();
    w.set_history(ModelRc::new(VecModel::from(rows)));
    let now = Local::now();
    let (from, to, _, _) = period_range(0, now);
    let month: Vec<_> = sessions
        .iter()
        .filter(|s| s.end.is_some() && s.start >= from && s.start < to)
        .collect();
    let mins: i64 = month
        .iter()
        .map(|s| duration_minutes(s.start, s.end.unwrap_or(s.start)))
        .sum();
    w.set_month_summary(
        format!(
            "{}: {} · {}",
            now.format("%B %Y"),
            plural(month.len(), "session"),
            format_minutes(mins)
        )
        .into(),
    );
}

/// Export list index 0 is "All customers"; the rest follow `store.customers()`.
fn export_customer(st: &State, idx: i32) -> (String, String) {
    if idx <= 0 {
        return (String::new(), String::new());
    }
    st.store
        .customers()
        .get(idx as usize - 1)
        .map(|c| (c.id.clone(), c.name.clone()))
        .unwrap_or_default()
}

fn export_changed(w: &AdminDevices, st: &State) {
    let (cid, _) = export_customer(st, w.get_export_customer_index());
    let (from, to, _, _) = period_range(w.get_export_period_index(), Local::now());
    let (_, sum) = export_csv(&st.store, &cid, from, to);
    let text = if sum.sessions == 0 {
        "No finished sessions in this period.".to_owned()
    } else {
        format!(
            "{} on {} · {}",
            plural(sum.sessions, "session"),
            plural(sum.devices, "device"),
            format_minutes(sum.minutes)
        )
    };
    w.set_export_summary(text.into());
    w.set_export_ok(sum.sessions > 0);
    w.set_export_done("".into());
}

/// `manual`: the user pressed "Check for updates" (shows "Checking…"); the 15-minute check
/// runs quietly.
fn start_update_check(w: &AdminDevices, pending: &updates::Pending, manual: bool) {
    if manual {
        w.set_update_busy(true);
    }
    let (weak, p) = (w.as_weak(), pending.clone());
    updates::check(true, move |r| {
        let (version, text, changes, new) = match r {
            Ok(Some(a)) => {
                let t = format!(
                    "Version {} is ready. Close any open session windows before you update.",
                    a.version
                );
                let (v, c) = (a.version.clone(), updates::changes_text(&a));
                updates::notify_once(&crate::common::get_app_name(), &a);
                let mut p = p.lock().unwrap();
                let new = p.as_ref().map(|old| old.version != a.version).unwrap_or(true);
                *p = Some(a);
                (v, t, c, new)
            }
            Ok(None) => (String::new(), "You have the latest version.".to_owned(), String::new(), false),
            Err(e) => (String::new(), format!("Could not check for updates: {e}"), String::new(), false),
        };
        let _ = weak.upgrade_in_event_loop(move |w| {
            if manual {
                w.set_update_busy(false);
            }
            // A failed background check keeps an update that was already found.
            if version.is_empty() && !w.get_update_version().is_empty() && text.starts_with("Could not") {
                return;
            }
            w.set_update_version(version.into());
            w.set_update_status(text.into());
            w.set_update_changes(changes.into());
            // A newly found version opens the "update ready" window once.
            if new {
                w.set_show_update(true);
            }
        });
    });
}

fn downloads_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(|h| PathBuf::from(h).join("Downloads"))
        .filter(|p| p.is_dir())
        .unwrap_or_else(std::env::temp_dir)
}

fn refresh(w: &AdminDevices, st: &State) {
    let all = st.store.devices(None);
    let customers = st.store.customers();
    let selected = w.get_selected_customer().to_string();

    let mut items = vec![CustomerItem {
        id: "".into(),
        name: "All devices".into(),
        count: all.len() as i32,
    }];
    let mut groups = Vec::new();
    for c in &customers {
        let devs: Vec<&Device> = all.iter().filter(|d| d.customer_id == c.id).collect();
        items.push(CustomerItem {
            id: c.id.clone().into(),
            name: c.name.clone().into(),
            count: devs.len() as i32,
        });
        if devs.is_empty() || (!selected.is_empty() && selected != c.id) {
            continue;
        }
        let tiles: Vec<DeviceTile> = devs.iter().map(|d| tile(d, &st.online)).collect();
        groups.push(CustomerGroup {
            name: c.name.clone().into(),
            devices: ModelRc::new(VecModel::from(tiles)),
        });
    }
    w.set_customers(ModelRc::new(VecModel::from(items)));
    w.set_groups(ModelRc::new(VecModel::from(groups)));
    w.set_customer_names(ModelRc::new(VecModel::from(
        customers
            .iter()
            .map(|c| SharedString::from(c.name.as_str()))
            .collect::<Vec<_>>(),
    )));
    w.set_device_count(all.len() as i32);
    w.set_online_count(all.iter().filter(|d| st.online.contains(&d.id)).count() as i32);
}

/// Asks our server every 30 s which devices are online; results land in `latest`.
fn start_online_poll(ids: Arc<Mutex<Vec<String>>>, latest: Arc<Mutex<Option<HashSet<String>>>>) {
    std::thread::spawn(move || online_loop(ids, latest));
}

#[tokio::main(flavor = "current_thread")]
async fn online_loop(ids: Arc<Mutex<Vec<String>>>, latest: Arc<Mutex<Option<HashSet<String>>>>) {
    loop {
        let list = ids.lock().unwrap().clone();
        if !list.is_empty() {
            let latest = latest.clone();
            crate::client::peer_online::query_online_states(list, move |onlines, _| {
                *latest.lock().unwrap() = Some(onlines.into_iter().collect());
            })
            .await;
        }
        tokio::time::sleep(Duration::from_secs(30)).await;
    }
}

pub fn run() -> Result<(), slint::PlatformError> {
    crate::ui_interface::start_option_status_sync();

    let w = AdminDevices::new()?;
    w.set_app_name(crate::common::get_app_name().into());
    w.set_server(crate::rustcontroll::ID_SERVER.into());

    let st = Rc::new(RefCell::new(State {
        store: Store::load(Store::default_path()),
        online: HashSet::new(),
        last_export: None,
    }));
    let ids = Arc::new(Mutex::new(
        st.borrow().store.devices(None).into_iter().map(|d| d.id).collect::<Vec<_>>(),
    ));
    let latest: Arc<Mutex<Option<HashSet<String>>>> = Arc::new(Mutex::new(None));
    refresh(&w, &st.borrow());

    let (weak, s) = (w.as_weak(), st.clone());
    w.on_select_customer(move |_| {
        if let Some(w) = weak.upgrade() {
            refresh(&w, &s.borrow());
        }
    });

    let weak = w.as_weak();
    w.on_open_add(move || {
        let Some(w) = weak.upgrade() else { return };
        w.set_add_id("".into());
        w.set_add_error("".into());
        w.set_show_add(true);
    });

    let weak = w.as_weak();
    w.on_add_id_edited(move |_| {
        if let Some(w) = weak.upgrade() {
            w.set_add_error("".into());
        }
    });

    let (weak, s, ids2) = (w.as_weak(), st.clone(), ids.clone());
    w.on_add_device(move |raw, idx| {
        let Some(w) = weak.upgrade() else { return };
        let mut st = s.borrow_mut();
        st.store = Store::load(Store::default_path());
        let Some(customer) = st.store.customers().get(idx.max(0) as usize).cloned() else {
            w.set_add_error("Add a customer first.".into());
            return;
        };
        match st.store.add_device(&raw, &customer.id) {
            Ok(d) => {
                ids2.lock().unwrap().push(d.id);
                w.set_show_add(false);
                refresh(&w, &st);
            }
            Err(e) => w.set_add_error(e.into()),
        }
    });

    let (weak, s) = (w.as_weak(), st.clone());
    w.on_add_customer(move |name| {
        let Some(w) = weak.upgrade() else { return };
        let mut st = s.borrow_mut();
        st.store = Store::load(Store::default_path());
        match st.store.add_customer(&name) {
            Ok(c) => {
                w.set_new_customer_error("".into());
                w.set_show_new_customer(false);
                refresh(&w, &st);
                if let Some(i) = st.store.customers().iter().position(|x| x.id == c.id) {
                    w.set_add_customer_index(i as i32);
                }
            }
            Err(e) => w.set_new_customer_error(e.into()),
        }
    });

    w.on_connect(|id| {
        if let Err(e) = crate::run_me(vec!["--connect", id.as_str()]) {
            log::error!("Could not start the session window for {id}: {e}");
        }
    });

    let (weak, s) = (w.as_weak(), st.clone());
    w.on_open_details(move |id| {
        let Some(w) = weak.upgrade() else { return };
        let mut st = s.borrow_mut();
        st.store = Store::load(Store::default_path());
        show_details(&w, &st, &id);
        w.set_show_details(true);
    });

    w.on_connect_files(|id| {
        if let Err(e) = crate::run_me(vec!["--file-transfer", id.as_str()]) {
            log::error!("Could not start the file transfer window for {id}: {e}");
        }
    });

    let (weak, s) = (w.as_weak(), st.clone());
    w.on_edit_note(move |sid| {
        let Some(w) = weak.upgrade() else { return };
        let st = s.borrow();
        let id = w.get_detail().id;
        let Some(r) = st.store.sessions_of(&id).into_iter().find(|r| r.id == sid.as_str()) else {
            return;
        };
        let end = r.end.map(|e| fmt_time(e, "%H:%M")).unwrap_or_else(|| "Running".into());
        let when = format!(
            "{}, {} – {}",
            fmt_time(r.start, "%a %-d %b %Y"),
            fmt_time(r.start, "%H:%M"),
            end
        );
        w.set_note_session(sid);
        w.set_note_text(r.note.into());
        w.set_note_when(when.into());
        w.set_show_note(true);
    });

    let (weak, s) = (w.as_weak(), st.clone());
    w.on_save_note(move |sid, text| {
        let Some(w) = weak.upgrade() else { return };
        let mut st = s.borrow_mut();
        st.store = Store::load(Store::default_path());
        if let Err(e) = st.store.set_note(&sid, &text) {
            log::error!("Could not save the note: {e}");
        }
        w.set_show_note(false);
        show_details(&w, &st, &w.get_detail().id);
    });

    let (weak, s, ids2) = (w.as_weak(), st.clone(), ids.clone());
    w.on_remove_device(move |id| {
        let Some(w) = weak.upgrade() else { return };
        let mut st = s.borrow_mut();
        st.store = Store::load(Store::default_path());
        if let Err(e) = st.store.remove_device(&id) {
            log::error!("Could not remove {id}: {e}");
            return;
        }
        if let Err(e) = std::fs::remove_file(wallpaper_path(&id)) {
            if e.kind() != std::io::ErrorKind::NotFound {
                log::warn!("Could not delete the wallpaper of {id}: {e}");
            }
        }
        ids2.lock().unwrap().retain(|x| x != id.as_str());
        w.set_show_remove(false);
        w.set_show_details(false);
        refresh(&w, &st);
    });

    let (weak, s) = (w.as_weak(), st.clone());
    w.on_open_export(move || {
        let Some(w) = weak.upgrade() else { return };
        let mut st = s.borrow_mut();
        st.store = Store::load(Store::default_path());
        let customers = st.store.customers();
        let mut names = vec![SharedString::from("All customers")];
        names.extend(customers.iter().map(|c| SharedString::from(c.name.as_str())));
        w.set_export_customers(ModelRc::new(VecModel::from(names)));
        let wanted = if w.get_show_details() {
            st.store.device(&w.get_detail().id).map(|d| d.customer_id.clone())
        } else {
            Some(w.get_selected_customer().to_string())
        };
        let pre = customers
            .iter()
            .position(|c| Some(&c.id) == wanted.as_ref())
            .map_or(0, |i| i + 1);
        w.set_export_customer_index(pre as i32);
        w.set_export_period_index(0);
        export_changed(&w, &st);
        w.set_show_export(true);
    });

    let (weak, s) = (w.as_weak(), st.clone());
    w.on_export_changed(move || {
        if let Some(w) = weak.upgrade() {
            export_changed(&w, &s.borrow());
        }
    });

    let (weak, s) = (w.as_weak(), st.clone());
    w.on_export_now(move || {
        let Some(w) = weak.upgrade() else { return };
        let mut st = s.borrow_mut();
        let (cid, name) = export_customer(&st, w.get_export_customer_index());
        let (from, to, a, b) = period_range(w.get_export_period_index(), Local::now());
        let (csv, _) = export_csv(&st.store, &cid, from, to);
        let file = export_file_name(&name, &a, &b);
        let path = downloads_dir().join(&file);
        match std::fs::write(&path, csv) {
            Ok(()) => {
                w.set_export_done(format!("Saved {file} to your Downloads folder.").into());
                st.last_export = Some(path);
            }
            Err(e) => {
                log::error!("Could not write {}: {e}", path.display());
                w.set_export_done(format!("Could not save the file: {e}").into());
            }
        }
    });

    let s = st.clone();
    w.on_open_exports_folder(move || {
        let mut cmd = std::process::Command::new("explorer");
        match s.borrow().last_export.as_ref() {
            Some(p) => {
                use std::os::windows::process::CommandExt;
                cmd.raw_arg(format!("/select,\"{}\"", p.display()));
            }
            None => {
                cmd.arg(downloads_dir());
            }
        }
        if let Err(e) = cmd.spawn() {
            log::error!("Could not open Explorer: {e}");
        }
    });

    w.set_version(crate::rustcontroll::VERSION.into());
    w.on_open_link(|url| open_link(&url));
    let pending = updates::Pending::default();
    start_update_check(&w, &pending, false);
    // Look again every 15 minutes (the app may stay open all day).
    let update_timer = slint::Timer::default();
    update_timer.start(slint::TimerMode::Repeated, updates::CHECK_EVERY, {
        let (weak, p) = (w.as_weak(), pending.clone());
        move || {
            if let Some(w) = weak.upgrade() {
                if !w.get_update_busy() {
                    start_update_check(&w, &p, false);
                }
            }
        }
    });

    let (weak, p) = (w.as_weak(), pending.clone());
    w.on_check_updates(move || {
        if let Some(w) = weak.upgrade() {
            start_update_check(&w, &p, true);
        }
    });

    let weak = w.as_weak();
    w.on_update_now(move || {
        let Some(w) = weak.upgrade() else { return };
        let Some(a) = pending.lock().unwrap().clone() else { return };
        w.set_update_busy(true);
        let weak = w.as_weak();
        updates::install(a, move |e| {
            let _ = weak.upgrade_in_event_loop(move |w| {
                w.set_update_busy(false);
                w.set_update_status(e.into());
            });
        });
    });

    start_online_poll(ids, latest.clone());

    // Once a second: server status, and any new online results from the poll thread.
    let (weak, s) = (w.as_weak(), st.clone());
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, Duration::from_secs(1), move || {
        let Some(w) = weak.upgrade() else { return };
        w.set_server_status(crate::ui_interface::get_connect_status().status_num.clamp(-1, 1));
        if let Some(on) = latest.lock().unwrap().take() {
            let mut st = s.borrow_mut();
        st.store = Store::load(Store::default_path());
            st.online = on;
            refresh(&w, &st);
            if w.get_show_details() {
                show_details(&w, &st, &w.get_detail().id);
            }
        }
    });

    w.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_shows_name_and_fallback_subtitle() {
        let d = Device {
            id: "184302557".into(),
            hostname: Some("RECEPTION-PC".into()),
            ..Default::default()
        };
        let on: HashSet<String> = ["184302557".to_owned()].into_iter().collect();
        let t = tile(&d, &on);
        assert_eq!(t.id_text, "184 302 557");
        assert_eq!(t.subtitle, "Connect once to fill in details");
        assert!(t.online);
        assert_eq!(tint_index("184302557"), tint_index("184302557"));
    }

    #[test]
    fn export_periods_cover_whole_months() {
        let now = Local.with_ymd_and_hms(2026, 1, 15, 10, 0, 0).unwrap();
        let (_, _, a, b) = period_range(0, now);
        assert_eq!((a.as_str(), b.as_str()), ("2026-01-01", "2026-01-31"));
        let (from, to, a, b) = period_range(1, now);
        assert_eq!((a.as_str(), b.as_str()), ("2025-12-01", "2025-12-31"));
        assert_eq!(to - from, 31 * 24 * 3600);
        let (_, _, a, b) = period_range(2, now);
        assert_eq!((a.as_str(), b.as_str()), ("2026-01-01", "2026-12-31"));
    }
}
