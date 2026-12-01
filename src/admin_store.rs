//! Admin app data, stored on this PC only: customers, devices and the session log.
//!
//! Rust port of the prototype's `prototype/src/data/store.ts` (same rules, same plain-English
//! messages). Saved as JSON in the admin app's config folder
//! (`%APPDATA%\RustControll Admin\config\devices.json`). Times are unix seconds.

use serde_derive::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Customer {
    pub id: String,
    pub name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Device {
    /// 9-digit RustDesk ID.
    pub id: String,
    pub customer_id: String,
    pub hostname: Option<String>,
    pub username: Option<String>,
    pub brand: Option<String>,
    pub model: Option<String>,
    pub os_version: Option<String>,
    pub client_version: Option<String>,
    pub info_updated_at: Option<i64>,
    pub added_at: i64,
}

impl Device {
    /// Name to show on the tile: the computer name once known, otherwise the formatted ID.
    pub fn display_name(&self) -> String {
        self.hostname
            .clone()
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| format_id(&self.id))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct SessionRecord {
    pub id: String,
    pub device_id: String,
    pub start: i64,
    /// None while the session is running.
    pub end: Option<i64>,
    pub note: String,
}

/// Device info reported by the remote computer on connect (from RustDesk's PeerInfo).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeviceInfo {
    pub hostname: String,
    pub username: String,
    pub os_version: String,
    pub client_version: String,
    pub brand: String,
    pub model: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Data {
    pub version: u32,
    pub customers: Vec<Customer>,
    pub devices: Vec<Device>,
    pub sessions: Vec<SessionRecord>,
}

impl Default for Data {
    fn default() -> Self {
        Data {
            version: 1,
            customers: vec![],
            devices: vec![],
            sessions: vec![],
        }
    }
}

/// "184 302-557" -> "184302557".
pub fn clean_id(raw: &str) -> String {
    raw.chars().filter(|c| c.is_ascii_digit()).collect()
}

pub fn is_valid_id(raw: &str) -> bool {
    let id = clean_id(raw);
    id.len() == 9 && raw.chars().all(|c| c.is_ascii_digit() || c == ' ' || c == '-')
}

/// "184302557" -> "184 302 557".
pub fn format_id(id: &str) -> String {
    let id = clean_id(id);
    if id.len() != 9 {
        return id;
    }
    format!("{} {} {}", &id[0..3], &id[3..6], &id[6..9])
}

/// Whole minutes, rounded up (for invoicing). A running session counts up to `now`.
pub fn duration_minutes(start: i64, end: i64) -> i64 {
    let secs = (end - start).max(0);
    (secs + 59) / 60
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub struct Store {
    path: Option<PathBuf>,
    pub data: Data,
    next: u64,
}

impl Store {
    /// A store that is never written to disk (tests).
    pub fn in_memory() -> Self {
        Store {
            path: None,
            data: Data::default(),
            next: 0,
        }
    }

    /// Load from `path`; a missing or unreadable file gives an empty store.
    pub fn load(path: PathBuf) -> Self {
        let data = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Data>(&s).ok())
            .unwrap_or_default();
        Store {
            path: Some(path),
            data,
            next: 0,
        }
    }

    /// The admin app's real data file.
    pub fn default_path() -> PathBuf {
        hbb_common::config::Config::path("devices.json")
    }

    fn save(&self) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("Could not save: {e}"))?;
        }
        let json = serde_json::to_string_pretty(&self.data).map_err(|e| e.to_string())?;
        // Write to a temp file first, then swap, so a crash never leaves half a file.
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|e| format!("Could not save: {e}"))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("Could not save: {e}"))
    }

    fn new_id(&mut self, prefix: &str) -> String {
        self.next += 1;
        format!("{prefix}{}-{}", now(), self.next)
    }

    // ---------- Customers ----------

    /// Customers, sorted by name.
    pub fn customers(&self) -> Vec<Customer> {
        let mut c = self.data.customers.clone();
        c.sort_by_key(|c| c.name.to_lowercase());
        c
    }

    pub fn customer(&self, id: &str) -> Option<&Customer> {
        self.data.customers.iter().find(|c| c.id == id)
    }

    pub fn add_customer(&mut self, name: &str) -> Result<Customer, String> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err("Type a customer name.".into());
        }
        if self
            .data
            .customers
            .iter()
            .any(|c| c.name.to_lowercase() == clean.to_lowercase())
        {
            return Err(format!("\"{clean}\" is already in your list."));
        }
        let c = Customer {
            id: self.new_id("c"),
            name: clean.to_owned(),
        };
        self.data.customers.push(c.clone());
        self.save()?;
        Ok(c)
    }

    // ---------- Devices ----------

    /// Devices of one customer (or all), sorted by name.
    pub fn devices(&self, customer_id: Option<&str>) -> Vec<Device> {
        let mut d: Vec<Device> = self
            .data
            .devices
            .iter()
            .filter(|d| customer_id.map_or(true, |c| d.customer_id == c))
            .cloned()
            .collect();
        d.sort_by_key(|d| d.display_name().to_lowercase());
        d
    }

    pub fn device(&self, id: &str) -> Option<&Device> {
        let id = clean_id(id);
        self.data.devices.iter().find(|d| d.id == id)
    }

    pub fn add_device(&mut self, raw_id: &str, customer_id: &str) -> Result<Device, String> {
        let id = clean_id(raw_id);
        if !is_valid_id(raw_id) {
            return Err("A device ID has 9 digits.".into());
        }
        if self.customer(customer_id).is_none() {
            return Err("Pick a customer.".into());
        }
        if let Some(existing) = self.device(&id) {
            return Err(match &existing.hostname {
                Some(h) => format!("This device is already in your list as {h}."),
                None => "This device is already in your list.".into(),
            });
        }
        let d = Device {
            id,
            customer_id: customer_id.to_owned(),
            added_at: now(),
            ..Default::default()
        };
        self.data.devices.push(d.clone());
        self.save()?;
        Ok(d)
    }

    pub fn remove_device(&mut self, id: &str) -> Result<(), String> {
        let id = clean_id(id);
        self.data.devices.retain(|d| d.id != id);
        self.save()
    }

    /// Refresh the device's info; called on every connect.
    pub fn update_device_info(&mut self, id: &str, info: &DeviceInfo) -> Result<(), String> {
        let id = clean_id(id);
        let Some(d) = self.data.devices.iter_mut().find(|d| d.id == id) else {
            return Ok(()); // not in the list (e.g. a quick one-off connect)
        };
        let some = |s: &str| (!s.is_empty()).then(|| s.to_owned());
        d.hostname = some(&info.hostname).or(d.hostname.take());
        d.username = some(&info.username).or(d.username.take());
        d.os_version = some(&info.os_version).or(d.os_version.take());
        d.client_version = some(&info.client_version).or(d.client_version.take());
        d.brand = some(&info.brand).or(d.brand.take());
        d.model = some(&info.model).or(d.model.take());
        d.info_updated_at = Some(now());
        self.save()
    }

    // ---------- Session log ----------

    pub fn start_session(&mut self, device_id: &str, at: i64) -> Result<SessionRecord, String> {
        let s = SessionRecord {
            id: self.new_id("s"),
            device_id: clean_id(device_id),
            start: at,
            end: None,
            note: String::new(),
        };
        self.data.sessions.push(s.clone());
        self.save()?;
        Ok(s)
    }

    pub fn end_session(&mut self, session_id: &str, at: i64) -> Result<(), String> {
        if let Some(s) = self.data.sessions.iter_mut().find(|s| s.id == session_id) {
            if s.end.is_none() {
                s.end = Some(at.max(s.start));
            }
        }
        self.save()
    }

    pub fn set_note(&mut self, session_id: &str, note: &str) -> Result<(), String> {
        if let Some(s) = self.data.sessions.iter_mut().find(|s| s.id == session_id) {
            s.note = note.trim().to_owned();
        }
        self.save()
    }

    /// Sessions of one device, newest first.
    pub fn sessions_of(&self, device_id: &str) -> Vec<SessionRecord> {
        let id = clean_id(device_id);
        let mut v: Vec<SessionRecord> = self
            .data
            .sessions
            .iter()
            .filter(|s| s.device_id == id)
            .cloned()
            .collect();
        v.sort_by(|a, b| b.start.cmp(&a.start));
        v
    }

    /// Finished sessions that started in [from, to) for one customer ("" = all), oldest first.
    pub fn sessions_between(&self, customer_id: &str, from: i64, to: i64) -> Vec<SessionRecord> {
        let mut v: Vec<SessionRecord> = self
            .data
            .sessions
            .iter()
            .filter(|s| s.end.is_some() && s.start >= from && s.start < to)
            .filter(|s| {
                customer_id.is_empty()
                    || self.device(&s.device_id).map(|d| d.customer_id.as_str()) == Some(customer_id)
            })
            .cloned()
            .collect();
        v.sort_by_key(|s| s.start);
        v
    }
}

// ---------- CSV export for invoicing (port of the prototype's csv.ts) ----------

pub const CSV_COLUMNS: [&str; 8] =
    ["Date", "Customer", "Device", "ID", "Start", "End", "Duration (minutes)", "Notes"];

/// Quotes a field when Excel needs it.
pub fn csv_field(s: &str) -> String {
    let needs = s.contains(['"', ',', '\r', '\n']) || s.starts_with(char::is_whitespace) || s.ends_with(char::is_whitespace);
    if needs {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_owned()
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct ExportSummary {
    pub sessions: usize,
    pub devices: usize,
    pub minutes: i64,
}

fn local(t: i64) -> hbb_common::chrono::DateTime<hbb_common::chrono::Local> {
    use hbb_common::chrono::TimeZone;
    hbb_common::chrono::Local
        .timestamp_opt(t, 0)
        .single()
        .unwrap_or_else(hbb_common::chrono::Local::now)
}

/// The CSV text (UTF-8 BOM, CRLF, opens cleanly in Excel) and its summary.
pub fn export_csv(store: &Store, customer_id: &str, from: i64, to: i64) -> (String, ExportSummary) {
    let list = store.sessions_between(customer_id, from, to);
    let mut lines = vec![CSV_COLUMNS.map(csv_field).join(",")];
    let mut devices = std::collections::HashSet::new();
    let mut minutes = 0;
    for s in &list {
        let dev = store.device(&s.device_id);
        let cust = dev.and_then(|d| store.customer(&d.customer_id));
        let end = s.end.unwrap_or(s.start);
        let mins = duration_minutes(s.start, end);
        minutes += mins;
        devices.insert(s.device_id.clone());
        let row = [
            local(s.start).format("%Y-%m-%d").to_string(),
            cust.map(|c| c.name.clone()).unwrap_or_default(),
            dev.and_then(|d| d.hostname.clone()).unwrap_or_default(),
            s.device_id.clone(),
            local(s.start).format("%H:%M").to_string(),
            local(end).format("%H:%M").to_string(),
            mins.to_string(),
            s.note.clone(),
        ];
        lines.push(row.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(","));
    }
    let csv = format!("\u{feff}{}\r\n", lines.join("\r\n"));
    (csv, ExportSummary { sessions: list.len(), devices: devices.len(), minutes })
}

/// "sessions-Smith-Dental-2026-12-01-to-2026-12-31.csv".
pub fn export_file_name(customer_name: &str, from: &str, to: &str) -> String {
    let mut safe = String::new();
    for c in customer_name.chars() {
        if c.is_ascii_alphanumeric() {
            safe.push(c);
        } else if !safe.ends_with('-') {
            safe.push('-');
        }
    }
    let safe = safe.trim_matches('-');
    let safe = if safe.is_empty() { "All-customers" } else { safe };
    format!("sessions-{safe}-{from}-to-{to}.csv")
}

/// 65 -> "1 h 5 min", 40 -> "40 min".
pub fn format_minutes(m: i64) -> String {
    if m >= 60 {
        if m % 60 == 0 {
            format!("{} h", m / 60)
        } else {
            format!("{} h {} min", m / 60, m % 60)
        }
    } else {
        format!("{m} min")
    }
}

// ---------- Wallpaper pictures (one small JPEG per device) ----------

pub fn wallpaper_path(id: &str) -> PathBuf {
    let mut p = Store::default_path();
    p.set_file_name("wallpapers");
    p.join(format!("{}.jpg", clean_id(id)))
}

pub fn save_wallpaper(id: &str, jpg: &[u8]) -> std::io::Result<()> {
    let path = wallpaper_path(id);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, jpg)?;
    std::fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store_with_customer() -> (Store, String) {
        let mut s = Store::in_memory();
        let c = s.add_customer("Smith Dental").unwrap();
        (s, c.id)
    }

    #[test]
    fn ids_are_cleaned_and_checked() {
        assert_eq!(clean_id("184 302-557"), "184302557");
        assert!(is_valid_id("184 302 557"));
        assert!(!is_valid_id("18430255"));
        assert!(!is_valid_id("18430255a7"));
        assert_eq!(format_id("184302557"), "184 302 557");
    }

    #[test]
    fn customers_need_unique_names() {
        let (mut s, _) = store_with_customer();
        assert_eq!(s.add_customer("  ").unwrap_err(), "Type a customer name.");
        assert_eq!(
            s.add_customer("smith dental").unwrap_err(),
            "\"smith dental\" is already in your list."
        );
        s.add_customer("Acme").unwrap();
        let names: Vec<_> = s.customers().into_iter().map(|c| c.name).collect();
        assert_eq!(names, vec!["Acme", "Smith Dental"]);
    }

    #[test]
    fn devices_are_validated() {
        let (mut s, c) = store_with_customer();
        assert_eq!(s.add_device("123", &c).unwrap_err(), "A device ID has 9 digits.");
        assert_eq!(s.add_device("184302557", "nope").unwrap_err(), "Pick a customer.");
        s.add_device("184 302 557", &c).unwrap();
        assert_eq!(
            s.add_device("184302557", &c).unwrap_err(),
            "This device is already in your list."
        );
        assert_eq!(s.devices(Some(&c)).len(), 1);
    }

    #[test]
    fn device_info_updates_and_names_the_tile() {
        let (mut s, c) = store_with_customer();
        s.add_device("184302557", &c).unwrap();
        assert_eq!(s.device("184302557").unwrap().display_name(), "184 302 557");
        let info = DeviceInfo {
            hostname: "RECEPTION-PC".into(),
            os_version: "Windows 11 Pro".into(),
            ..Default::default()
        };
        s.update_device_info("184302557", &info).unwrap();
        let d = s.device("184302557").unwrap();
        assert_eq!(d.display_name(), "RECEPTION-PC");
        assert_eq!(d.os_version.as_deref(), Some("Windows 11 Pro"));
        assert!(d.info_updated_at.is_some());
        assert_eq!(
            s.add_device("184302557", &c).unwrap_err(),
            "This device is already in your list as RECEPTION-PC."
        );
    }

    #[test]
    fn sessions_round_up_to_whole_minutes() {
        assert_eq!(duration_minutes(0, 0), 0);
        assert_eq!(duration_minutes(0, 1), 1);
        assert_eq!(duration_minutes(0, 60), 1);
        assert_eq!(duration_minutes(0, 61), 2);
        let (mut s, c) = store_with_customer();
        s.add_device("184302557", &c).unwrap();
        let rec = s.start_session("184302557", 1000).unwrap();
        s.end_session(&rec.id, 1000 + 25 * 60 + 5).unwrap();
        s.set_note(&rec.id, "  Fixed Outlook ").unwrap();
        let log = s.sessions_of("184302557");
        assert_eq!(log.len(), 1);
        assert_eq!(duration_minutes(log[0].start, log[0].end.unwrap()), 26);
        assert_eq!(log[0].note, "Fixed Outlook");
    }

    #[test]
    fn saves_and_loads_from_disk() {
        let dir = std::env::temp_dir().join(format!("rc-store-test-{}", now()));
        let path = dir.join("devices.json");
        {
            let mut s = Store::load(path.clone());
            let c = s.add_customer("Smith Dental").unwrap();
            s.add_device("184302557", &c.id).unwrap();
        }
        let s = Store::load(path.clone());
        assert_eq!(s.customers().len(), 1);
        assert_eq!(s.devices(None).len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn exports_invoicing_csv() {
        let (mut s, cid) = store_with_customer();
        s.add_device("184302557", &cid).unwrap();
        let a = s.start_session("184302557", 1_000_000).unwrap();
        s.end_session(&a.id, 1_000_000 + 65 * 60).unwrap();
        s.set_note(&a.id, "Fixed Outlook, \"again\"").unwrap();
        s.start_session("184302557", 1_000_500).unwrap(); // still running: left out
        let (csv, sum) = export_csv(&s, &cid, 0, 2_000_000);
        assert_eq!(sum, ExportSummary { sessions: 1, devices: 1, minutes: 65 });
        assert!(csv.starts_with("\u{feff}Date,Customer,Device,ID,Start,End,Duration (minutes),Notes\r\n"));
        assert!(csv.contains(",Smith Dental,,184302557,"));
        assert!(csv.contains(",65,\"Fixed Outlook, \"\"again\"\"\"\r\n"));
        assert_eq!(export_csv(&s, "other", 0, 2_000_000).1.sessions, 0);
        assert_eq!(export_file_name("Smith Dental", "2026-12-01", "2026-12-31"), "sessions-Smith-Dental-2026-12-01-to-2026-12-31.csv");
        assert_eq!(format_minutes(65), "1 h 5 min");
    }
}
