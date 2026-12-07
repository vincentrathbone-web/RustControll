//! Tools pane: the signed tool list on our website (format 1, see SPEC.md in the
//! RustControll-Tools repo).
//!
//! The app downloads `tools.json` and `tools.json.sig`, checks the signature with a trusted key,
//! refuses a list older than the newest one it has seen, and checks a script's SHA-256 before it
//! is shown or run. The pane (a web page) only ever names a tool by its id; inputs are checked
//! here again before they reach a script (as `RC_INPUT_*` variables, see `super::tools_run`).

use hbb_common::{
    anyhow::{anyhow, bail},
    config::Config,
    log,
    regex::Regex,
    serde_json, ResultType,
};
use serde_derive::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

/// Where the signed bundle lives. Paths in `tools.json` are relative to this folder.
pub const BASE_URL: &str = "https://rust.controll.co.za/tools/";
/// Keys a tool list may be signed with. Today only the update key; another publisher later
/// means adding its key here.
const TRUSTED_KEYS: &[&str] = &[super::update::UPDATE_PUB_KEY];
/// The highest `serial` seen, so an older (replayed) list is refused.
const SERIAL_FILE: &str = "tools_serial";
/// Longest value a typed input may have.
const MAX_INPUT: usize = 2000;

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
pub struct Choice {
    pub value: String,
    #[serde(default)]
    pub label: String,
}

fn text_type() -> String {
    "text".to_owned()
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Input {
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(rename = "type", default = "text_type")]
    pub kind: String,
    #[serde(default)]
    pub placeholder: String,
    #[serde(default)]
    pub pattern: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub secret: bool,
    #[serde(default)]
    pub choices: Vec<Choice>,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct FileRef {
    pub path: String,
    pub sha256: String,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Tool {
    pub os: String,
    pub category: String,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub duration: String,
    #[serde(default)]
    pub admin: bool,
    #[serde(default)]
    pub show_command_line: bool,
    #[serde(default)]
    pub changes: bool,
    #[serde(default)]
    pub reboot: bool,
    /// Keeps running while its screen is open and stops when the support person leaves it
    /// (SPEC.md: the script watches `RC_STOP_FILE`).
    #[serde(default)]
    pub live: bool,
    /// Optional icon name for the Tools pane.
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub steps: Vec<String>,
    #[serde(default)]
    pub inputs: Vec<Input>,
    pub script: FileRef,
    #[serde(default)]
    pub list: Option<FileRef>,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Category {
    pub os: String,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub order: i64,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Bundle {
    pub format: u32,
    #[serde(default)]
    pub publisher: String,
    pub serial: u64,
    #[serde(default)]
    pub generated: String,
    #[serde(default)]
    pub categories: Vec<Category>,
    #[serde(default)]
    pub tools: Vec<Tool>,
}

impl Bundle {
    pub fn tool(&self, id: &str) -> Option<&Tool> {
        self.tools.iter().find(|t| t.id == id)
    }
}

/// Only plain relative paths inside the bundle folder: `windows/network/flush-dns/script.ps1`.
fn safe_path(p: &str) -> bool {
    !p.is_empty()
        && p.len() <= 200
        && !p.starts_with('/')
        && p.split('/').all(|s| !s.is_empty() && s != "." && s != "..")
        && p.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.' | '/'))
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

fn valid_input_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && id.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// Checks the signature (any trusted key), then the format and every file reference. Keeps
/// only the Windows tools.
pub fn verify_bundle(json: &[u8], sig_b64: &str, keys: &[&str]) -> ResultType<Bundle> {
    let mut signed = false;
    for k in keys {
        if super::update::signature_ok(json, sig_b64, k).unwrap_or(false) {
            signed = true;
            break;
        }
    }
    if !signed {
        bail!("the tool list signature does not match");
    }
    let mut b: Bundle = serde_json::from_slice(json)?;
    if b.format != 1 {
        bail!("unknown tool list format {}", b.format);
    }
    b.tools.retain(|t| t.os == "windows");
    b.categories.retain(|c| c.os == "windows");
    for t in &b.tools {
        let files = std::iter::once(&t.script).chain(t.list.iter());
        for f in files {
            if !safe_path(&f.path) || !is_sha256_hex(&f.sha256) {
                bail!("tool {} has a bad file entry", t.id);
            }
        }
        if t.inputs.iter().any(|i| !valid_input_id(&i.id)) {
            bail!("tool {} has a bad input id", t.id);
        }
    }
    b.categories.sort_by_key(|c| c.order);
    Ok(b)
}

/// Refuses a list older than the newest one seen (someone replaying an old, fixed script).
pub fn check_serial(serial: u64, last_seen: u64) -> ResultType<()> {
    if serial < last_seen {
        bail!("the tool list on the website is older than one this PC already had");
    }
    Ok(())
}

fn last_serial() -> u64 {
    std::fs::read_to_string(Config::path(SERIAL_FILE))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

fn save_serial(serial: u64) {
    if let Err(e) = std::fs::write(Config::path(SERIAL_FILE), serial.to_string()) {
        log::warn!("tools: could not save the list serial: {e}");
    }
}

fn client() -> ResultType<reqwest::blocking::Client> {
    Ok(reqwest::blocking::Client::builder()
        .user_agent("RustControll-tools")
        .timeout(std::time::Duration::from_secs(60))
        .build()?)
}

fn get(c: &reqwest::blocking::Client, url: &str) -> ResultType<Vec<u8>> {
    let r = c.get(url).send()?;
    if !r.status().is_success() {
        bail!("{} returned {}", url, r.status());
    }
    Ok(r.bytes()?.to_vec())
}

/// Downloads and checks the current tool list (runs on a worker thread).
pub fn fetch() -> ResultType<Bundle> {
    let c = client()?;
    let json = get(&c, &format!("{BASE_URL}tools.json"))?;
    let sig = get(&c, &format!("{BASE_URL}tools.json.sig"))?;
    let sig = String::from_utf8(sig).map_err(|_| anyhow!("bad signature file"))?;
    let b = verify_bundle(&json, &sig, TRUSTED_KEYS)?;
    let last = last_serial();
    check_serial(b.serial, last)?;
    if b.serial > last {
        save_serial(b.serial);
    }
    log::info!("tools: list {} with {} tools verified", b.serial, b.tools.len());
    Ok(b)
}

/// True when `data` has the SHA-256 the signed list gives for it.
pub fn hash_matches(data: &[u8], sha256: &str) -> bool {
    let got: String = Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect();
    got == sha256
}

/// Downloads one script and checks its SHA-256 against the signed list.
pub fn fetch_file(f: &FileRef) -> ResultType<Vec<u8>> {
    if !safe_path(&f.path) {
        bail!("bad script path");
    }
    let data = get(&client()?, &format!("{BASE_URL}{}", f.path))?;
    if !hash_matches(&data, &f.sha256) {
        bail!("the script does not match the signed list, so it was not run");
    }
    Ok(data)
}

/// A value from the pane: one string, or several for a `multi` input.
#[derive(Deserialize, Debug, Clone)]
#[serde(untagged)]
pub enum Value {
    One(String),
    Many(Vec<String>),
}

/// Checks the pane's values against the tool's inputs (required, pattern, choices) and returns
/// them as (ID, value) pairs for `RC_INPUT_<ID>`. `listed` holds the pick lists that `list.ps1`
/// filled, by input id.
pub fn check_inputs(
    tool: &Tool,
    values: &HashMap<String, Value>,
    listed: &HashMap<String, Vec<Choice>>,
) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for inp in &tool.inputs {
        let label = if inp.label.is_empty() { &inp.id } else { &inp.label };
        let picked: Vec<String> = match values.get(&inp.id) {
            None => vec![],
            Some(Value::One(s)) if s.is_empty() => vec![],
            Some(Value::One(s)) => vec![s.clone()],
            Some(Value::Many(v)) => v.clone(),
        };
        if picked.iter().any(|v| v.len() > MAX_INPUT || v.contains('\0')) {
            return Err(format!("{label}: the value is too long"));
        }
        if picked.is_empty() {
            if inp.required {
                return Err(format!("{label} is required"));
            }
            out.push((inp.id.clone(), String::new()));
            continue;
        }
        match inp.kind.as_str() {
            "text" => {
                if picked.len() != 1 {
                    return Err(format!("{label}: one value only"));
                }
                if !inp.pattern.is_empty() {
                    let re = Regex::new(&inp.pattern).map_err(|_| format!("{label}: bad format rule"))?;
                    if !re.is_match(&picked[0]) {
                        return Err(format!("{label}: wrong format"));
                    }
                }
            }
            "choice" | "multi" => {
                let allowed = if inp.choices.is_empty() {
                    listed.get(&inp.id).map(|v| v.as_slice()).unwrap_or(&[])
                } else {
                    inp.choices.as_slice()
                };
                if inp.kind == "choice" && picked.len() != 1 {
                    return Err(format!("{label}: pick one"));
                }
                if let Some(bad) = picked.iter().find(|v| !allowed.iter().any(|c| &c.value == *v)) {
                    return Err(format!("{label}: \"{bad}\" is not in the list"));
                }
            }
            other => return Err(format!("{label}: unknown input type {other}")),
        }
        out.push((inp.id.clone(), picked.join("\n")));
    }
    Ok(out)
}

/// Reads `CHOICE value=Label` lines (from a tool's `list.ps1`).
pub fn parse_choice(line: &str) -> Option<Choice> {
    let rest = line.strip_prefix("CHOICE ")?;
    let (value, label) = rest.split_once('=').unwrap_or((rest, ""));
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let label = if label.trim().is_empty() { value } else { label.trim() };
    Some(Choice {
        value: value.to_owned(),
        label: label.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use hbb_common::{
        base64::{engine::general_purpose::STANDARD, Engine},
        sodiumoxide::crypto::sign,
    };

    const SAMPLE: &str = r#"{"format":1,"publisher":"Test","serial":100,"generated":"",
      "categories":[{"os":"windows","id":"network","name":"Network","order":5},
                    {"os":"linux","id":"net","name":"Net","order":1}],
      "tools":[{"os":"windows","category":"network","id":"network.flush-dns","name":"Clear DNS",
        "admin":true,"inputs":[{"id":"KEY","label":"Key","type":"text","pattern":"^[A-Z]{3}$","required":true},
                               {"id":"APPS","type":"multi","required":true},
                               {"id":"MODE","type":"choice","choices":[{"value":"a","label":"A"}]}],
        "script":{"path":"windows/network/flush-dns/script.ps1","sha256":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"},
        "list":null},
        {"os":"linux","category":"net","id":"net.x","name":"X",
        "script":{"path":"linux/net/x/script.sh","sha256":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"}}]}"#;

    fn signed(json: &str) -> (String, String) {
        let _ = hbb_common::sodiumoxide::init();
        let (pk, sk) = sign::gen_keypair();
        let sig = sign::sign_detached(json.as_bytes(), &sk);
        (STANDARD.encode(sig.to_bytes()), STANDARD.encode(pk.0))
    }

    #[test]
    fn accepts_a_signed_list_and_keeps_windows_tools() {
        let (sig, pk) = signed(SAMPLE);
        let b = verify_bundle(SAMPLE.as_bytes(), &sig, &[UPDATE_KEY_FOR_TEST, &pk]).unwrap();
        assert_eq!(b.tools.len(), 1);
        assert_eq!(b.categories.len(), 1);
        assert!(b.tool("network.flush-dns").unwrap().admin);
    }

    const UPDATE_KEY_FOR_TEST: &str = super::super::update::UPDATE_PUB_KEY;

    #[test]
    fn refuses_a_changed_list_or_another_key() {
        let (sig, pk) = signed(SAMPLE);
        let changed = SAMPLE.replace("Clear DNS", "Clear DNS!");
        assert!(verify_bundle(changed.as_bytes(), &sig, &[&pk]).is_err());
        assert!(verify_bundle(SAMPLE.as_bytes(), &sig, &[UPDATE_KEY_FOR_TEST]).is_err());
    }

    #[test]
    fn refuses_unsafe_paths() {
        let bad = SAMPLE.replace("windows/network/flush-dns/script.ps1", "../../evil.ps1");
        let (sig, pk) = signed(&bad);
        assert!(verify_bundle(bad.as_bytes(), &sig, &[&pk]).is_err());
        assert!(!safe_path("windows\\x.ps1"));
        assert!(!safe_path("/windows/x.ps1"));
        assert!(!safe_path("https://evil/x.ps1"));
        assert!(safe_path("windows/cleanup/store-apps/list.ps1"));
    }

    #[test]
    fn refuses_an_older_serial() {
        assert!(check_serial(100, 100).is_ok());
        assert!(check_serial(101, 100).is_ok());
        assert!(check_serial(99, 100).is_err());
    }

    #[test]
    fn checks_script_hashes() {
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert!(hash_matches(b"", empty));
        assert!(!hash_matches(b"x", empty));
    }

    #[test]
    fn checks_inputs() {
        let (sig, pk) = signed(SAMPLE);
        let b = verify_bundle(SAMPLE.as_bytes(), &sig, &[&pk]).unwrap();
        let t = b.tool("network.flush-dns").unwrap();
        let listed: HashMap<String, Vec<Choice>> = [(
            "APPS".to_owned(),
            vec![Choice { value: "Contoso.App".into(), label: "App".into() }],
        )]
        .into();
        let mut v: HashMap<String, Value> = HashMap::new();
        assert!(check_inputs(t, &v, &listed).is_err()); // KEY is required
        v.insert("KEY".into(), Value::One("abc".into()));
        assert!(check_inputs(t, &v, &listed).is_err()); // wrong format
        v.insert("KEY".into(), Value::One("ABC".into()));
        v.insert("APPS".into(), Value::Many(vec!["Other.App".into()]));
        assert!(check_inputs(t, &v, &listed).is_err()); // not in the list
        v.insert("APPS".into(), Value::Many(vec!["Contoso.App".into()]));
        v.insert("MODE".into(), Value::One("b".into()));
        assert!(check_inputs(t, &v, &listed).is_err()); // not a fixed choice
        v.insert("MODE".into(), Value::One("a".into()));
        let ok = check_inputs(t, &v, &listed).unwrap();
        assert_eq!(ok[0], ("KEY".to_owned(), "ABC".to_owned()));
        assert_eq!(ok[1], ("APPS".to_owned(), "Contoso.App".to_owned()));
    }

    #[test]
    fn parses_choice_lines() {
        assert_eq!(
            parse_choice("CHOICE Microsoft.BingNews=Microsoft News"),
            Some(Choice { value: "Microsoft.BingNews".into(), label: "Microsoft News".into() })
        );
        assert_eq!(parse_choice("CHOICE x").unwrap().label, "x");
        assert_eq!(parse_choice("STATUS a=b"), None);
    }
}
