# RustControll: notes for Claude and other agents

Read these first, in this order:

1. **[handover.md](handover.md)**: current state, plan, decisions (do not re-ask them), how to build, test and release.
2. **[AGENTS.md](AGENTS.md)**: RustDesk's upstream coding rules (Rust, Tokio, imports, comments, minimal diffs, tests). They still apply to our code. Don't edit AGENTS.md: it comes from upstream and edits would clash on merges. Its Flutter, Sciter, web and Android parts don't apply here.

## Rules for this repo

- **Handover first:** after every update or turn, update `handover.md` (what was done, what is still to do), then commit.
- **Roadmap:** keep `docs/roadmap.html` current. Tick tasks in its `GROUPS` data, set `UPDATED`, then republish it to https://claude.ai/artifact/3xtGhfDc6Z5qmuYfVP44Uq.
- **README:** list a feature as working only after a live test. Keep "built, not tested" and "not built" lists honest.
- **Public repo:** keep passwords, private keys, personal emails and private host names out. The update signing secret (`D:\Tools\rc-signing\update-key.secret`) and the server's private key never go in the repo. The Controll IT Services contact details are public branding.
- **Our code stays in our own files** so upstream merges stay easy: `src/rustcontroll.rs`, `src/rustcontroll/`, `src/slint_ui.rs`, `src/slint_ui/`, `src/admin_store.rs`, `ui-slint/`, `tools/`, `website/`, `res/brand/`. Shared RustDesk files get one-line hooks only.
- **Windows only, Slint only.** The client is receive-only. Sessions always start with the customer's sound off.
- GitHub Actions stay off ("Not now"). Build and test on this PC.

## Build and test (PowerShell)

```powershell
$env:VCPKG_ROOT = 'D:\Tools\vcpkg'; $env:LIBCLANG_PATH = 'C:\Program Files\LLVM\bin'
cargo build --release --features slint    # client  -> copy to D:\Tools\rc-client\
cargo build --release --features admin    # admin   -> copy to D:\Tools\rc-admin2\
cargo test --release --features admin --lib -- admin_store rustcontroll slint_ui
```

- Builds take 13–32 minutes: run them in the background.
- If a build says `TARGET = x86_64-pc-windows-gnu`, the local `rustup override set stable-x86_64-pc-windows-msvc` is missing.
- Live test on one PC: [tools/live-test/README.md](tools/live-test/README.md) (admin first, then client).
- New images need `git add -f` (the upstream `.gitignore` ignores `*png` and `*svg`).
