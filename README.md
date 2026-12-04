# RustControll

A white-label, opt-in remote support tool by **Controll IT Services**: our own replacement for TeamViewer and AnyDesk.

It is a fork of [RustDesk](https://github.com/rustdesk/rustdesk) (AGPL v3) with new screens made in [Slint](https://slint.dev) (Cupertino style). **Windows only.** It talks only to our own ID/relay server. RustDesk's own readme is kept as [README-RUSTDESK.md](README-RUSTDESK.md).

There are two apps, built from this one repo:

| App | Who uses it | Build |
| --- | --- | --- |
| **RustControll** (client) | The customer. Receive only: it can never connect out. | `--features slint` |
| **RustControll Admin** | You, the support person. | `--features admin` |

- Roadmap (targets and % done): https://claude.ai/artifact/3xtGhfDc6Z5qmuYfVP44Uq (source: [docs/roadmap.html](docs/roadmap.html))
- Handover log between sessions and agents: [handover.md](handover.md)
- Website (download and customer help guide): https://rust.controll.co.za (source: [website/](website/))
- Releases: https://github.com/vincentrathbone-web/RustControll/releases
- Screens: [docs/screens/](docs/screens/)

> **Status:** latest release [0.7.0](https://github.com/vincentrathbone-web/RustControll/releases/tag/v0.7.0) (About and 15-minute update check in both apps, Accept window in front, one connection window with a chat drawer, Fix buttons in the Tools). Not yet given to customers. Everything below marked ✅ was tested live, mostly on **one PC** (admin and client side by side). Mouse and keyboard, copy and paste, and a full session were also tested between two real PCs.

## Features

### Client app (the customer's side)

- ✅ Home screen: RustControll logo, Controll IT Services contact details, the 9-digit ID with Copy, and a **check code** the customer can read out (it unlocks nothing).
- ✅ Every connection asks for **Accept**. Passwords never let anyone in (`approve-mode = click`).
- ✅ Accept window with switches for mouse and keyboard, files, and copy and paste.
- ✅ Connected window: timer, what is allowed, chat with a Send button, Disconnect.
- ✅ Receive only: connect, file transfer and other outgoing modes are refused.
- ✅ Sends its Windows version, brand, model and a small copy of the wallpaper to the admin app on each connect.
- ✅ "How does this work?" help panel (5 steps) and a Credits panel (RustDesk AGPL notice, source link, Slint notice).
- ✅ Update card when a newer signed release exists. Nothing installs without a click. An installed copy updates through the installer (one admin prompt), and the Windows Apps list shows our version and "Controll IT Services".
- ✅ Runs straight from the download (portable quick support), or **"Install on this PC"** on Home: one admin prompt, then it runs as a Windows service, starts with Windows, has shortcuts and an uninstall entry, keeps the same ID, and opens the installed window by itself. IT staff can use `RustControll.exe --silent-install`.
- ✅ When it runs as a service, the wallpaper still comes from the signed-in user.
- ✅ **Tools** pane while a support person is connected: signed Windows checks and fixes from our website (the list's signature and each script's fingerprint are checked before anything runs), shown as a status card or a live terminal. Windows asks for admin rights only when a tool needs them. Tested on this PC with licence status, recent errors, Clear the DNS cache (admin) and Stop.
- ✅ Unsigned **MSIX** package for side-loading (`tools/make-msix.ps1`). It needs Windows 11 and an admin PowerShell (`Add-AppxPackage -AllowUnsigned`), runs like the portable exe, and is updated by installing a newer package.

### Admin app (your side)

- ✅ Devices window: tiles grouped by customer, showing the customer's wallpaper and live online dots (refreshed every 30 s).
- ✅ Add device (by ID) and New customer, with clear error messages. Saved on this PC only.
- ✅ Double-click a tile to connect. The session window shows the live remote screen.
- ✅ Mouse and keyboard control, wheel and Ctrl+letter shortcuts (tested between two PCs).
- ✅ Copy and paste of text both ways (RustDesk's engine, on when the customer leaves "Share the clipboard" on; tested between two PCs).
- ✅ Session toolbar: Screen 1, 2, … buttons when the customer has more than one screen, Chat (with unread count), Files, Reconnect, Restart (asks first), Ctrl+Alt+Del, Disconnect.
- ✅ **Sessions always start with the customer's sound off.**
- ✅ Two-pane file transfer: this PC and the customer's PC, send and get files or folders (several at once: Ctrl+click or Shift+click), new folder, **rename and delete** on both sides (asks first; folders with everything inside), progress, cancel, and "Replace this file?" with "Do this for all".
- ✅ Device details page: wallpaper, Windows version, brand, model, computer name, user, client version, session history with notes, month summary.
- ✅ CSV export for invoicing: by customer and period (this month, last month, this year, all time). Opens cleanly in Excel. "Open the folder" shows it in File Explorer.
- ✅ Remove device (asks first).
- ✅ About box with version, update check, credits and source link.
- ✅ **Setup** (`RustControllAdmin-Setup.exe`): installs to Program Files with Start menu and desktop shortcuts and an uninstall entry in the Apps list. Update installs the new setup after one Windows prompt and reopens the app. Uninstall keeps the device list. Tested silent install, update, uninstall and reinstall; the setup's own pages are not tested yet.

### Both apps

- ✅ Built-in server address and key (our own hbbs/hbbr). Users can't change them.
- ✅ Own version number, and an update check from GitHub Releases. Releases are signed with our own Ed25519 key; the update is checked (signature and SHA-256) before it installs.
- ✅ RustControll purple shield icon (exe, tray and window title bars), and Controll IT Services file details in the exe.

### Built, but not tested live yet

- ❌ Restart the customer's PC (would restart this PC).
- ❌ The mouse on the customer's second or third screen.
- ❌ The Tools that change the PC (activation, repairs, resets, Office, editions, Defender turn-on, Store apps, McAfee). Clear the DNS cache is the only one tested.

### New in 0.7.0, tested on this PC

- ✅ About button in the admin app (maker, contact, version, GitHub link, Check for updates) and a fuller About in the client.
- ✅ Update check every 15 minutes in both apps; a window lists what is new before updating (Update now tested in both apps). The Windows notification is not checked yet.
- ✅ Accept window that comes to the front and stays on top until answered, with no permission switches.
- ✅ One connection window: Tools fill it, chat is a slim drawer that opens for new messages and counts them when hidden.
- ❌ Fix buttons on tool results: checked in a browser only, until the new tool list is published.
- ❌ New tools that change the PC (Windows, driver and Store app updates, disk clean-up): not run yet. "Check for Windows updates" ran on this PC.

### Not built yet

- ❌ A pilot with real customers.
- Later (version 2): unattended access (only if the customer turns it on) and a "Request help" button.

## Build

Needs Rust (MSVC toolchain), Visual Studio Build Tools 2022, LLVM 15 and vcpkg with RustDesk's libraries (`x64-windows-static`). See [handover.md](handover.md) for the exact setup.

```powershell
$env:VCPKG_ROOT = 'D:\Tools\vcpkg'
$env:LIBCLANG_PATH = 'C:\Program Files\LLVM\bin'
cargo build --profile release-fast --features slint    # client, for testing
cargo build --profile release-fast --features admin    # admin, for testing
cargo build --release --features slint                 # client, for a customer release
cargo build --release --features admin                 # admin, for a customer release
```

- Each build writes `rustdesk.exe` (in `target\release-fast\` or `target\release\`), so copy the first one away before building the second. Name the copies `RustControll.exe` and `RustControllAdmin.exe`. The client needs that name to install.
- `release-fast` (thin LTO, all CPU cores) takes about 6–8 minutes after the first build. The full `release` build takes about 14–30 minutes and gives the smallest, fastest exe.

## Test

```powershell
cargo test --profile release-fast --features admin --lib -- admin_store rustcontroll slint_ui
```

- Unit tests: the device store, CSV, version compare, release signatures and key mapping.
- Screen pictures: `tools/slint-snapshot` renders every screen to `docs/screens/` (`cargo run --release -- ../../docs/screens`).
- Live test on one PC: see [tools/live-test/README.md](tools/live-test/README.md).

## Where things are

```
src/rustcontroll.rs          branding, built-in server, version, receive-only lock
src/rustcontroll/            device_info.rs (Windows/brand/model/wallpaper), update.rs (update check), install.rs (install, MSIX checks)
src/slint_ui.rs              picks the window for each mode
src/slint_ui/                admin.rs (Devices, details, export), session.rs, files.rs, cm.rs (Accept), updates.rs, install_ui.rs
src/admin_store.rs           customers, devices, session log, CSV (saved under %APPDATA%\RustControll Admin)
ui-slint/                    the Slint screens and theme
res/brand/                   logos; tools/make-icons.ps1 makes the exe and tray icons
tools/release-sign/          signs a release (update.json + .sig)
tools/make-msix.ps1          makes the unsigned MSIX
tools/make-admin-setup.ps1   makes the admin app's setup (NSIS script in tools/admin-setup/)
tools/live-test/             one-PC live test helpers
website/                     public website (Astro): download, help guide, privacy, help.pdf
prototype/                   the earlier TypeScript prototype (fake engine, browser tests)
```

## Making a release

Steps are in [handover.md](handover.md) ("How to make a release"). In short: bump `VERSION` in `src/rustcontroll.rs`, build both apps, sign them with `tools/release-sign`, and upload the two exes plus `update.json` and `update.json.sig` to a GitHub release tagged `v<version>`.

## The prototype

`prototype/` holds the first version: every screen in TypeScript against a fake engine, so it could all be tested in a browser. It is finished and kept for reference.

```powershell
cd prototype
npm install
npm run dev       # admin: http://localhost:5180/  client: http://localhost:5180/client.html
npm run verify    # type check, unit tests, browser tests
```

## Licence

AGPL v3, like RustDesk. The screens use Slint under the GNU GPL v3. Based on RustDesk © Purslane Ltd and contributors.
