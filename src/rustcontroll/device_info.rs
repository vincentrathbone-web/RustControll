//! Device details the client adds to RustDesk's login reply (`PeerInfo.platform_additions`),
//! and the admin side that reads them back: Windows version, brand, model and a small
//! wallpaper picture for the device tile.

use hbb_common::log;

pub const KEY_OS: &str = "rc_os";
pub const KEY_BRAND: &str = "rc_brand";
pub const KEY_MODEL: &str = "rc_model";
/// Base64 JPEG, about 320 x 180.
pub const KEY_WALLPAPER: &str = "rc_wallpaper";

const THUMB_W: u32 = 320;
const THUMB_H: u32 = 180;

/// "Windows 10 Pro" + build 22631 + "23H2" -> "Windows 11 Pro 23H2".
/// (Windows 11 still reports "Windows 10" in ProductName.)
pub fn windows_name(product: &str, build: u32, display_version: &str) -> String {
    let mut name = product.trim().to_owned();
    if build >= 22000 {
        name = name.replacen("Windows 10", "Windows 11", 1);
    }
    let v = display_version.trim();
    if v.is_empty() {
        name
    } else {
        format!("{name} {v}")
    }
}

/// Lenovo keeps the friendly model name ("ThinkPad T14 Gen 1") in SystemVersion and a part
/// number ("20S0000AUS") in SystemProductName.
pub fn model_name(manufacturer: &str, product: &str, version: &str) -> String {
    let useless = ["", "System Product Name", "To be filled by O.E.M.", "Default string"];
    if manufacturer.trim().eq_ignore_ascii_case("LENOVO") && !useless.contains(&version.trim()) {
        return version.trim().to_owned();
    }
    if useless.contains(&product.trim()) {
        return String::new();
    }
    product.trim().to_owned()
}

/// "LENOVO" -> "Lenovo", "HP" stays, "Dell Inc." -> "Dell".
pub fn brand_name(manufacturer: &str) -> String {
    let m = manufacturer.trim().trim_end_matches(" Inc.").trim_end_matches(", Inc.");
    match m.to_ascii_uppercase().as_str() {
        "LENOVO" => "Lenovo".into(),
        "HEWLETT-PACKARD" => "HP".into(),
        "MICROSOFT CORPORATION" => "Microsoft".into(),
        "ASUSTEK COMPUTER INC." => "ASUS".into(),
        "SYSTEM MANUFACTURER" | "TO BE FILLED BY O.E.M." | "DEFAULT STRING" => String::new(),
        _ => m.to_owned(),
    }
}

/// Client side: the fields to add to `platform_additions`. Cached for 5 minutes, because it
/// runs on every login and decoding the wallpaper takes a moment.
#[cfg(windows)]
pub fn details() -> serde_json::Map<String, serde_json::Value> {
    use std::{
        sync::Mutex,
        time::{Duration, Instant},
    };
    lazy_static::lazy_static! {
        static ref CACHE: Mutex<Option<(Instant, serde_json::Map<String, serde_json::Value>)>> =
            Mutex::new(None);
    }
    let mut cache = CACHE.lock().unwrap();
    if let Some((at, m)) = cache.as_ref() {
        if at.elapsed() < Duration::from_secs(300) {
            return m.clone();
        }
    }
    let m = read_details();
    *cache = Some((Instant::now(), m.clone()));
    m
}

#[cfg(windows)]
fn read_details() -> serde_json::Map<String, serde_json::Value> {
    use serde_json::json;
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    let mut m = serde_json::Map::new();
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(k) = hklm.open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion") {
        let product: String = k.get_value("ProductName").unwrap_or_default();
        let build: String = k.get_value("CurrentBuild").unwrap_or_default();
        let display: String = k.get_value("DisplayVersion").unwrap_or_default();
        m.insert(
            KEY_OS.into(),
            json!(windows_name(&product, build.parse().unwrap_or(0), &display)),
        );
    }
    if let Ok(k) = hklm.open_subkey("HARDWARE\\DESCRIPTION\\System\\BIOS") {
        let maker: String = k.get_value("SystemManufacturer").unwrap_or_default();
        let product: String = k.get_value("SystemProductName").unwrap_or_default();
        let version: String = k.get_value("SystemVersion").unwrap_or_default();
        m.insert(KEY_BRAND.into(), json!(brand_name(&maker)));
        m.insert(KEY_MODEL.into(), json!(model_name(&maker, &product, &version)));
    }
    match wallpaper_thumb() {
        Ok(b64) => {
            m.insert(KEY_WALLPAPER.into(), json!(b64));
        }
        Err(e) => log::info!("No wallpaper picture: {e}"),
    }
    m
}

/// The signed-in user's wallpaper, shrunk to a tile-sized JPEG, as base64.
#[cfg(windows)]
fn wallpaper_thumb() -> hbb_common::ResultType<String> {
    use hbb_common::anyhow::anyhow;
    // As a service we run as SYSTEM, whose own wallpaper setting is not the customer's: use the
    // copy Windows keeps in the signed-in user's profile.
    let mut path = if crate::platform::is_root() {
        crate::platform::get_active_user_home()
            .map(|home| {
                home.join("AppData\\Roaming\\Microsoft\\Windows\\Themes\\TranscodedWallpaper")
                    .to_string_lossy()
                    .into_owned()
            })
            .ok_or_else(|| anyhow!("no signed-in user"))?
    } else {
        wallpaper::get().map_err(|e| anyhow!(e.to_string()))?
    };
    if !crate::platform::is_root() && (path.is_empty() || !std::path::Path::new(&path).exists()) {
        // Slideshows and some themes only leave Windows' own copy.
        path = format!(
            "{}\\Microsoft\\Windows\\Themes\\TranscodedWallpaper",
            std::env::var("APPDATA")?
        );
    }
    let img = image::io::Reader::open(&path)?
        .with_guessed_format()?
        .decode()?;
    let thumb = img.resize_to_fill(THUMB_W, THUMB_H, image::imageops::FilterType::Triangle);
    let mut jpg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 70).encode_image(&thumb)?;
    use hbb_common::base64::Engine;
    Ok(hbb_common::base64::engine::general_purpose::STANDARD.encode(jpg))
}

/// Admin side: what the client sent. Missing keys come back empty.
pub struct PeerDetails {
    pub os: String,
    pub brand: String,
    pub model: String,
    pub wallpaper_jpg: Option<Vec<u8>>,
}

pub fn parse(platform_additions: &str) -> PeerDetails {
    let v: serde_json::Value = serde_json::from_str(platform_additions).unwrap_or_default();
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_owned();
    let wallpaper_jpg = v.get(KEY_WALLPAPER).and_then(|x| x.as_str()).and_then(|b| {
        use hbb_common::base64::Engine;
        hbb_common::base64::engine::general_purpose::STANDARD.decode(b).ok()
    });
    PeerDetails {
        os: s(KEY_OS),
        brand: s(KEY_BRAND),
        model: s(KEY_MODEL),
        wallpaper_jpg,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_windows_11_correctly() {
        assert_eq!(windows_name("Windows 10 Pro", 22631, "23H2"), "Windows 11 Pro 23H2");
        assert_eq!(windows_name("Windows 10 Pro", 19045, "22H2"), "Windows 10 Pro 22H2");
        assert_eq!(windows_name("Windows 10 Home", 19041, ""), "Windows 10 Home");
    }

    #[test]
    fn picks_friendly_brand_and_model() {
        assert_eq!(brand_name("LENOVO"), "Lenovo");
        assert_eq!(brand_name("Dell Inc."), "Dell");
        assert_eq!(model_name("LENOVO", "20S0000AUS", "ThinkPad T14 Gen 1"), "ThinkPad T14 Gen 1");
        assert_eq!(model_name("Dell Inc.", "OptiPlex 7010", "1.0"), "OptiPlex 7010");
        assert_eq!(model_name("ASUS", "System Product Name", "x"), "");
    }

    #[test]
    fn reads_back_what_the_client_sent() {
        let p = parse(r#"{"rc_os":"Windows 11 Pro 23H2","rc_brand":"HP","rc_model":"EliteDesk","rc_wallpaper":"aGk=","is_installed":false}"#);
        assert_eq!(p.os, "Windows 11 Pro 23H2");
        assert_eq!(p.brand, "HP");
        assert_eq!(p.wallpaper_jpg.as_deref(), Some(&b"hi"[..]));
        assert!(parse("").wallpaper_jpg.is_none());
    }
}
