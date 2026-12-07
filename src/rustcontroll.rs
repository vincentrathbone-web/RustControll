//! RustControll branding and built-in server settings.
//!
//! Everything that makes this fork "RustControll" instead of stock RustDesk lives here, so
//! upstream RustDesk changes merge cleanly. The values are applied once, at the very start of
//! `core_main`, before any config file is read (the config folder is named after `APP_NAME`).
//!
//! The server settings go into `OVERWRITE_SETTINGS`, which RustDesk treats as fixed: the
//! settings screens can't change them and saved config can't replace them.

use hbb_common::config;

pub mod device_info;
#[cfg(windows)]
pub mod install;
pub mod resume;
#[cfg(windows)]
pub mod tools;
#[cfg(windows)]
pub mod tools_run;
pub mod update;

/// RustControll's own version, used for releases and the update check (RustDesk's is `crate::VERSION`).
pub const VERSION: &str = "0.7.1";

/// Shown in window titles and used for the config folder (`%APPDATA%\RustControll`).
#[cfg(not(any(feature = "admin", feature = "admin-test")))]
pub const APP_NAME: &str = "RustControll";
/// The admin app (your side): its own config folder (`%APPDATA%\RustControll Admin`) and ID.
#[cfg(all(feature = "admin", not(feature = "admin-test")))]
pub const APP_NAME: &str = "RustControll Admin";
/// Test-only admin copy: its own config folder, ID and IPC channels (see Cargo.toml).
#[cfg(feature = "admin-test")]
pub const APP_NAME: &str = "RustControll Admin Test";
/// Organisation ID (used for config paths on macOS/Linux; kept for completeness).
pub const ORG: &str = "za.co.controll";

/// Our own ID server (hbbs) on the VDS.
pub const ID_SERVER: &str = "vmcloud1.controll.co.za";
/// Our own relay server (hbbr) on the VDS.
pub const RELAY_SERVER: &str = "vmcloud1.controll.co.za:21117";
/// Public key of our server (`/var/lib/rustdesk-server/id_ed25519.pub`). Public by design.
pub const SERVER_PUB_KEY: &str = "93ZymnOugjnxsrduwU250vO0qzGv3rrIm5o6FuGBYoc=";

/// The fixed settings, as (RustDesk option name, value).
pub fn fixed_settings() -> [(&'static str, &'static str); 4] {
    [
        ("custom-rendezvous-server", ID_SERVER),
        ("relay-server", RELAY_SERVER),
        ("key", SERVER_PUB_KEY),
        // The customer must click Accept on every connection; passwords never let anyone in.
        ("approve-mode", "click"),
    ]
}

/// Built-in switches, as (RustDesk option name, value).
pub fn builtin_settings() -> [(&'static str, &'static str); 1] {
    [
        // We have no RustDesk web console (port 21114): don't send device info to one.
        ("register-device", "N"),
    ]
}

/// Command-line modes that open an OUTGOING connection. The client app is receive-only, so
/// these are refused (see `slint_ui::start`). The admin app (R2) will allow them.
const OUTGOING_MODES: [&str; 7] = [
    "--connect",
    "--play",
    "--file-transfer",
    "--view-camera",
    "--port-forward",
    "--rdp",
    "--terminal",
];

/// True if this command line would make the client app connect OUT to another computer.
pub fn is_outgoing(args: &[String]) -> bool {
    if cfg!(any(feature = "admin", feature = "admin-test")) {
        // The admin app (and the test admin copy) connect out; only the client is receive-only.
        return false;
    }
    let Some(first) = args.first() else {
        return false;
    };
    OUTGOING_MODES.contains(&first.as_str())
        // rustdesk://… style links also start outgoing sessions.
        || first.contains("://")
}

/// Apply the brand and fixed server settings. Safe to call more than once.
pub fn apply() {
    *config::APP_NAME.write().unwrap() = APP_NAME.to_owned();
    // RustDesk only has an ORG setting on macOS.
    #[cfg(target_os = "macos")]
    {
        *config::ORG.write().unwrap() = ORG.to_owned();
    }
    let mut overwrite = config::OVERWRITE_SETTINGS.write().unwrap();
    for (k, v) in fixed_settings() {
        overwrite.insert(k.to_owned(), v.to_owned());
    }
    drop(overwrite);
    let mut builtin = config::BUILTIN_SETTINGS.write().unwrap();
    for (k, v) in builtin_settings() {
        builtin.insert(k.to_owned(), v.to_owned());
    }
    drop(builtin);
    // The admin app is never installed: it only runs from its own folder.
    if cfg!(any(feature = "admin", feature = "admin-test")) {
        config::HARD_SETTINGS
            .write()
            .unwrap()
            .insert("disable-installation".to_owned(), "Y".to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_settings_are_fixed() {
        apply();
        assert_eq!(config::APP_NAME.read().unwrap().as_str(), APP_NAME);
        assert_eq!(config::Config::get_option("custom-rendezvous-server"), ID_SERVER);
        assert_eq!(config::Config::get_option("relay-server"), RELAY_SERVER);
        assert_eq!(config::Config::get_option("key"), SERVER_PUB_KEY);
        assert!(config::Config::no_register_device());
        assert!(hbb_common::password_security::approve_mode()
            == hbb_common::password_security::ApproveMode::Click);
    }

    #[test]
    #[cfg(not(any(feature = "admin", feature = "admin-test")))]
    fn client_is_receive_only() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(is_outgoing(&a(&["--connect", "123456789"])));
        assert!(is_outgoing(&a(&["--file-transfer", "123456789"])));
        assert!(is_outgoing(&a(&["rustdesk://connection/new/123456789"])));
        assert!(!is_outgoing(&a(&[])));
        assert!(!is_outgoing(&a(&["--cm"])));
        assert!(!is_outgoing(&a(&["--server"])));
    }

    #[test]
    fn public_key_is_a_valid_ed25519_key() {
        let bytes = hbb_common::base64::decode(SERVER_PUB_KEY).expect("base64");
        assert_eq!(bytes.len(), 32);
    }
}
