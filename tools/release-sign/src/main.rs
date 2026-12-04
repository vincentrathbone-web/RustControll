//! Signs RustControll releases for the in-app update check (`src/rustcontroll/update.rs`).
//!
//! release-sign keygen <secret-file>
//!     Makes a new key. Keep the secret file safe and out of the repo; put the printed
//!     public key into UPDATE_PUB_KEY in src/rustcontroll/update.rs.
//! release-sign sign <secret-file> <version> <client.exe> <admin.exe> <out-dir> [notes]
//!     Copies the client into <out-dir> as RustControll.exe and the admin file under its own name
//!     (the admin setup, RustControllAdmin-Setup.exe, since 0.6.1), writes update.json
//!     and update.json.sig there. Upload all four files to the GitHub release.

use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::exit};

fn die(msg: &str) -> ! {
    eprintln!("{msg}");
    exit(1)
}

fn load_key(path: &str) -> SigningKey {
    let text = fs::read_to_string(path).unwrap_or_else(|e| die(&format!("Cannot read {path}: {e}")));
    let bytes = STANDARD
        .decode(text.trim())
        .unwrap_or_else(|e| die(&format!("Bad key file: {e}")));
    let seed: [u8; 32] = bytes.try_into().unwrap_or_else(|_| die("Bad key length"));
    SigningKey::from_bytes(&seed)
}

fn sha256_hex(path: &Path) -> String {
    let data = fs::read(path).unwrap_or_else(|e| die(&format!("Cannot read {}: {e}", path.display())));
    Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("keygen") if args.len() == 2 => {
            if Path::new(&args[1]).exists() {
                die("That key file already exists; not overwriting it.");
            }
            let key = SigningKey::generate(&mut rand_core::OsRng);
            fs::write(&args[1], STANDARD.encode(key.to_bytes()))
                .unwrap_or_else(|e| die(&format!("Cannot write key: {e}")));
            println!("Secret key saved to {}", args[1]);
            println!("Public key: {}", STANDARD.encode(key.verifying_key().to_bytes()));
        }
        Some("sign") if args.len() >= 6 => {
            let key = load_key(&args[1]);
            let version = args[2].trim_start_matches('v');
            let out = Path::new(&args[5]);
            fs::create_dir_all(out).unwrap_or_else(|e| die(&format!("Cannot create {}: {e}", out.display())));
            let entry = |src: &str, name: String| {
                let dest = out.join(&name);
                fs::copy(src, &dest).unwrap_or_else(|e| die(&format!("Cannot copy {src}: {e}")));
                serde_json::json!({ "name": name, "sha256": sha256_hex(&dest) })
            };
            let client = entry(&args[3], "RustControll.exe".to_owned());
            let admin_name = Path::new(&args[4])
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_else(|| die("Bad admin file name"))
                .to_owned();
            let admin = entry(&args[4], admin_name);
            let manifest = serde_json::json!({
                "version": version,
                "client": client,
                "admin": admin,
                "notes": args.get(6).cloned().unwrap_or_default(),
            });
            let json = serde_json::to_vec_pretty(&manifest).unwrap_or_else(|e| die(&e.to_string()));
            let sig = key.sign(&json);
            fs::write(out.join("update.json"), &json).unwrap_or_else(|e| die(&e.to_string()));
            fs::write(out.join("update.json.sig"), STANDARD.encode(sig.to_bytes()))
                .unwrap_or_else(|e| die(&e.to_string()));
            println!("Signed version {version}. Upload everything in {} to a GitHub release tagged v{version}.", out.display());
        }
        _ => die("Usage:\n  release-sign keygen <secret-file>\n  release-sign sign <secret-file> <version> <client.exe> <admin.exe> <out-dir> [notes]"),
    }
}
