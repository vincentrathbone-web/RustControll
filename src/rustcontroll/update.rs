//! Update check: manual GitHub Releases, checked with our own Ed25519 key (no paid certificate).
//!
//! Each release carries update.json (version, exe names, SHA-256) and update.json.sig, made by
//! tools/release-sign. The apps only offer an update when the signature matches UPDATE_PUB_KEY
//! and the version is newer, and they install only after the user presses Update.

use hbb_common::{
    anyhow::{anyhow, bail},
    base64::{engine::general_purpose::STANDARD, Engine},
    log,
    serde_json,
    sodiumoxide::crypto::sign::{verify_detached, PublicKey, Signature},
    ResultType,
};
use serde_derive::Deserialize;
use sha2::{Digest, Sha256};

const REPO: &str = "vincentrathbone-web/RustControll";
/// Also signs the Tools pane's tool list (see `super::tools`).
pub(crate) const UPDATE_PUB_KEY: &str = "yqvjCof1/qnoGCfq0MkbHtGyO5X57g7c/8EomIlqMrA=";

#[derive(Deserialize, Debug, Clone, PartialEq)]
pub struct Asset {
    pub name: String,
    pub sha256: String,
}

#[derive(Deserialize, Debug, Clone, PartialEq)]
pub struct Manifest {
    pub version: String,
    pub client: Asset,
    pub admin: Asset,
    #[serde(default)]
    pub notes: String,
}

/// A verified newer release, with the download for this app (client or admin).
#[derive(Debug, Clone)]
pub struct Available {
    pub version: String,
    pub notes: String,
    pub name: String,
    pub sha256: String,
    pub url: String,
}

fn parse_version(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches('v')
        .split('.')
        .map(|p| p.parse().unwrap_or(0))
        .collect()
}

/// True when `candidate` is a higher version than `current` ("0.10.0" > "0.9.3").
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let (mut a, mut b) = (parse_version(candidate), parse_version(current));
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    a > b
}

/// True when `sig_b64` (Base64, 64 bytes) is an Ed25519 signature of `data` by `pub_key_b64`.
pub(crate) fn signature_ok(data: &[u8], sig_b64: &str, pub_key_b64: &str) -> ResultType<bool> {
    let pk = STANDARD.decode(pub_key_b64)?;
    let pk = PublicKey::from_slice(&pk).ok_or_else(|| anyhow!("bad public key"))?;
    let sig = STANDARD.decode(sig_b64.trim())?;
    let sig = Signature::from_bytes(&sig).map_err(|_| anyhow!("bad signature length"))?;
    Ok(verify_detached(&sig, data, &pk))
}

/// Parses update.json only if `sig_b64` is a valid signature of it by `pub_key_b64`.
pub fn verify_manifest(json: &[u8], sig_b64: &str, pub_key_b64: &str) -> ResultType<Manifest> {
    if !signature_ok(json, sig_b64, pub_key_b64)? {
        bail!("the release signature does not match");
    }
    Ok(serde_json::from_slice(json)?)
}

fn client() -> ResultType<reqwest::blocking::Client> {
    Ok(reqwest::blocking::Client::builder()
        .user_agent("RustControll-updater")
        .timeout(std::time::Duration::from_secs(120))
        .build()?)
}

fn get(c: &reqwest::blocking::Client, url: &str) -> ResultType<Vec<u8>> {
    let r = c.get(url).send()?;
    if !r.status().is_success() {
        bail!("{} returned {}", url, r.status());
    }
    Ok(r.bytes()?.to_vec())
}

/// Asks GitHub for the latest release. Ok(None) = up to date (or no release yet).
pub fn check(current: &str, admin: bool) -> ResultType<Option<Available>> {
    // An MSIX copy is read-only; it is updated by installing a newer package.
    #[cfg(windows)]
    if crate::rustcontroll::install::is_packaged() {
        return Ok(None);
    }
    let c = client()?;
    let r = c
        .get(format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .header("Accept", "application/vnd.github+json")
        .send()?;
    if r.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !r.status().is_success() {
        bail!("GitHub returned {}", r.status());
    }
    let release: serde_json::Value = r.json()?;
    let assets = release["assets"].as_array().cloned().unwrap_or_default();
    let url_of = |name: &str| {
        assets
            .iter()
            .find(|a| a["name"].as_str() == Some(name))
            .and_then(|a| a["browser_download_url"].as_str())
            .map(str::to_owned)
    };
    let (Some(json_url), Some(sig_url)) = (url_of("update.json"), url_of("update.json.sig")) else {
        bail!("the latest release has no update.json");
    };
    let json = get(&c, &json_url)?;
    let sig = String::from_utf8(get(&c, &sig_url)?)?;
    let m = verify_manifest(&json, &sig, UPDATE_PUB_KEY)?;
    if !is_newer(&m.version, current) {
        return Ok(None);
    }
    let asset = if admin { m.admin } else { m.client };
    let url = url_of(&asset.name).ok_or_else(|| anyhow!("{} is missing from the release", asset.name))?;
    Ok(Some(Available {
        version: m.version,
        notes: m.notes,
        name: asset.name,
        sha256: asset.sha256.to_lowercase(),
        url,
    }))
}

/// Downloads the new exe and checks it against the signed manifest.
pub fn download(a: &Available) -> ResultType<Vec<u8>> {
    let data = get(&client()?, &a.url)?;
    let hash: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
    if hash != a.sha256 {
        bail!("the download is damaged (checksum does not match)");
    }
    Ok(data)
}

/// Downloads and checks the new exe, then starts a helper that swaps it in once this
/// process (and any other window of the same exe) has closed, and starts it again.
/// The caller must exit right after this returns Ok.
#[cfg(windows)]
pub fn download_and_install(a: &Available) -> ResultType<()> {
    use std::os::windows::process::CommandExt;
    let exe = std::env::current_exe()?;
    // The admin app comes as a setup (since 0.6.1): run the new one, it replaces any copy.
    if cfg!(feature = "admin") {
        return run_admin_setup(a);
    }
    // Program Files needs admin rights and the service holds the exe: let the installer upgrade.
    use crate::rustcontroll::install;
    if install::is_installed_copy() {
        if !install::elevate_and_reopen(&exe, install::UPDATE)? {
            bail!("Windows did not allow the update to install");
        }
        log::info!("Update {} handed to the installer", a.version);
        return Ok(());
    }
    let data = download(a)?;
    let dir = std::env::temp_dir().join("RustControll-update");
    std::fs::create_dir_all(&dir)?;
    let new = dir.join(&a.name);
    std::fs::write(&new, &data)?;
    let script = dir.join("install.cmd");
    std::fs::write(
        &script,
        format!(
            "@echo off\r\nset n=0\r\n:retry\r\ntimeout /t 1 /nobreak >nul\r\n\
             copy /y \"{new}\" \"{exe}\" >nul 2>&1 && goto done\r\n\
             set /a n+=1\r\nif %n% lss 120 goto retry\r\nexit /b 1\r\n\
             :done\r\ndel \"{new}\"\r\nstart \"\" \"{exe}\"\r\n",
            new = new.display(),
            exe = exe.display()
        ),
    )?;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("cmd")
        .arg("/c")
        .arg(&script)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    log::info!("Update {} downloaded; installing after exit", a.version);
    Ok(())
}

/// Where the admin setup installs the admin app (tools/admin-setup/admin-setup.nsi).
#[cfg(windows)]
fn admin_installed_exe() -> std::path::PathBuf {
    let program_files =
        std::env::var_os("ProgramFiles").unwrap_or_else(|| r"C:\Program Files".into());
    std::path::PathBuf::from(program_files)
        .join("RustControll Admin")
        .join("RustControllAdmin.exe")
}

/// Admin app: downloads and checks the new setup and asks Windows for admin rights itself
/// (this window is in front, so the UAC prompt shows; one started from a background helper
/// only flashes in the taskbar). The setup runs quietly, closes every admin window and
/// installs; a helper outside this process then opens the installed copy. If Windows says
/// No, this copy stays open and shows the error. The caller must exit right after Ok.
#[cfg(windows)]
fn run_admin_setup(a: &Available) -> ResultType<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let data = download(a)?;
    let dir = std::env::temp_dir().join("RustControll-update");
    std::fs::create_dir_all(&dir)?;
    let setup = dir.join(&a.name);
    std::fs::write(&setup, &data)?;
    let mut helper = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(admin_reopen_script(&admin_installed_exe(), &setup))
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    // Check again right before Windows runs it with admin rights.
    let started = match std::fs::read(&setup) {
        Ok(d) if d == data => crate::rustcontroll::install::start_elevated(&setup, "/S"),
        Ok(_) => Err(anyhow!("the downloaded setup changed before it could run")),
        Err(e) => Err(e.into()),
    };
    if !matches!(started, Ok(true)) {
        let _ = helper.kill();
        let _ = std::fs::remove_file(&setup);
        started?;
        bail!("Windows did not allow the update to install");
    }
    log::info!("Update {} handed to its setup", a.version);
    Ok(())
}

/// Waits until the setup has replaced the installed exe and finished, then opens it.
fn admin_reopen_script(installed: &std::path::Path, setup: &std::path::Path) -> String {
    let q = |p: &std::path::Path| p.display().to_string().replace('\'', "''");
    format!(
        "$e='{e}'; $s='{s}'; function Get-RcStamp {{ $i=Get-Item -LiteralPath $e -ErrorAction SilentlyContinue; \
         if ($i) {{ [string]$i.LastWriteTimeUtc.Ticks + '/' + $i.Length }} }}; \
         $old=Get-RcStamp; $end=(Get-Date).AddMinutes(5); \
         while ((Get-Date) -lt $end) {{ Start-Sleep 1; $now=Get-RcStamp; \
         if ($now -and $now -ne $old -and -not (Get-Process RustControllAdmin-Setup -ErrorAction SilentlyContinue)) {{ \
         Start-Sleep 2; Start-Process -FilePath $e; break }} }}; \
         Remove-Item -LiteralPath $s -ErrorAction SilentlyContinue",
        e = q(installed),
        s = q(setup),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admin_reopen_script_quotes_paths() {
        use std::path::Path;
        let s = admin_reopen_script(
            Path::new(r"C:\Program Files\RustControll Admin\RustControllAdmin.exe"),
            Path::new(r"C:\Users\o'neil\AppData\Local\Temp\RustControll-update\Setup.exe"),
        );
        assert!(s.contains(r"$e='C:\Program Files\RustControll Admin\RustControllAdmin.exe'"));
        assert!(s.contains(r"$s='C:\Users\o''neil\AppData"));
        assert!(!s.contains('"'), "no double quotes: they get mangled on the command line");
    }

    #[test]
    fn compares_versions_numerically() {
        assert!(is_newer("0.10.0", "0.9.3"));
        assert!(is_newer("v0.5.1", "0.5.0"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("0.5.0", "0.5.0"));
        assert!(!is_newer("0.4.9", "0.5.0"));
    }

    #[test]
    fn accepts_only_correctly_signed_manifests() {
        use hbb_common::sodiumoxide::crypto::sign;
        let (pk, sk) = sign::gen_keypair();
        let pk = STANDARD.encode(pk.as_ref());
        let json = br#"{"version":"0.6.0","client":{"name":"c.exe","sha256":"aa"},"admin":{"name":"a.exe","sha256":"bb"}}"#;
        let sig = STANDARD.encode(sign::sign_detached(json, &sk).to_bytes());
        let m = verify_manifest(json, &sig, &pk).unwrap();
        assert_eq!(m.version, "0.6.0");
        assert_eq!(m.admin.name, "a.exe");
        let tampered = br#"{"version":"9.9.9","client":{"name":"c.exe","sha256":"aa"},"admin":{"name":"a.exe","sha256":"bb"}}"#;
        assert!(verify_manifest(tampered, &sig, &pk).is_err());
        assert!(verify_manifest(json, &sig, UPDATE_PUB_KEY).is_err());
    }
}
