# RustControll handover

This is the shared log between sessions and agents, covering updates, plans and issues.

**Rule:** after every update or turn, update this file first (what was done, what is still to do), then commit.
Keep the roadmap current too: `docs/roadmap.html`, published at https://claude.ai/artifact/3xtGhfDc6Z5qmuYfVP44Uq. Republish it whenever a milestone finishes.

## Project in one paragraph

RustControll is a white-label, opt-in remote support tool that replaces TeamViewer and AnyDesk for a solo IT provider.

- **What it is:** RustDesk's Rust engine plus Slint (Cupertino style) screens, Windows only, with the user's own hbbs/hbbr server on their VDS. Two apps from one repo: the client (`--features slint`) and RustControll Admin (`--features admin`).
- **History:** first a TypeScript + Vite prototype with a fake engine (`prototype/`, finished), then the real app (R0–R5).
- **Design canvas:** https://claude.ai/artifact/6M9PUES3suSo5xZ33VEeuf

## Current state (5 Dec 2026)

- **Live tools (7 Dec 2026, not released):** a tool with `"live": true` in `tool.json` (first one: `hardware.core-temps`, live core temperatures) keeps running while its screen is open. `tools.rs` reads `live` and `icon`; `tools_pane.rs` passes them to the pane and calls `stop_live()` when the pane closes or the session ends; the pane replaces a `STATUS` row with the same label, shows "Live, updating every second" and posts stop when you leave the screen. Stopping uses a stop file: `tools_run.rs` sets `RC_STOP_FILE` (also inside the elevated wrapper) and `Handle::stop()` creates it; a run that is not elevated is killed 3 seconds later if still running, an elevated one is trusted to exit. SPEC.md 5.1 in RustControll-Tools.
- **Per-item progress (7 Dec 2026, not released):** the pane understands `ITEM Label=40 text|tone` lines (SPEC.md 3 in RustControll-Tools): a PROGRESS card above the terminal or status card, one entry per label with a thin bar and percentage, updated in place; `-` shows a moving bar; failed entries turn red without a number. CSS classes are `.job*` (`.item` is already the tool-list row). Checked in the browser with fake lines; first user: Install apps.
- **Hosted portable apps (deployed 7 Dec 2026):** the Tools "Portable tools" group (`portable.*`, run from a temp folder, never installed; pane colour and icons added 7 Dec 2026; BatteryInfoView, SIV and Ventoy tested, all cleaned up after closing) downloads NetScan, Double Driver, BatteryInfoView, SIV and SpaceSniffer from `https://rust.controll.co.za/bin/<tool>/`. The files sit in `website/public/bin/` and are **not in git** (`website/.gitignore`), so a website deploy only publishes them from this PC (keep that folder, or copy it back before deploying from elsewhere). All 44 files checked against the pinned SHA-256 after the deploy. NetScan's licence file is hosted there too: the owner chose that, knowing it is public.
- **Tools pane search (7 Dec 2026, not released):** `ui-slint/tools-pane.html` has a search box pinned at the top of the tool list. Every typed word must appear in a tool's name, description, group or id; empty groups hide; Esc clears; typing redraws only the groups, so focus stays. Checked in the in-app browser with a fake list (filter, no-match note, Esc, pinned while scrolling). Not yet in a client build: it ships with the next release.
- **Tools pane icons (7 Dec 2026, not released):** every tool row, group heading and open tool shows a line icon, tinted by group (Licence purple, Security green, System blue, Repair orange, Hardware teal, Network indigo, Office red, Clean-up grey). The icons are inline SVG in `tools-pane.html` (`GLYPHS`). The icon comes from the tool's optional `icon` field if it names a glyph, else from `TOOL_ICONS` by tool id, else from the group (`CAT_ICONS`). **When adding a tool, add its id to `TOOL_ICONS`** (or it gets the group's icon). Checked in the in-app browser with all 42 tools.
- **New tools in RustControll-Tools (7 Dec 2026, not published):** a Hardware group (find failing hardware, disk wear, disk speed, stress test, memory test and result) and Dell/Lenovo/HP maker updates. 42 tools; details in that repo's HANDOVER.md. Publishing needs `rctools build` and a website deploy, with the owner's OK.
- **Release 0.7.1 (7 Dec 2026, GitHub Latest):** https://github.com/vincentrathbone-web/RustControll/releases/tag/v0.7.1, tag `v0.7.1` on commit cc3efa7b1. The user asked for it after typing, Enter and Ctrl+V did nothing in a customer's PowerShell: the installed admin was 0.6.2 (then updated to 0.7.0), and both still sent keys in RustDesk's default Map mode. The session log showed the customer had allowed keyboard and clipboard, so only the keys were at fault.
  - Files in `D:\Tools\rc-release-0.7.1\signed`: the full `--release` builds from 5 Dec (made right after d02a906f6 with the version bump), the admin setup rebuilt today as 0.7.1, MSIX, `update.json` (notes one per line) and `.sig`. Release notes in `D:\Tools\rc-release-0.7.1\notes.md`.
  - **Checked:** the 0.7.1 admin opens ("Controll IT Services Support"); the GitHub API's latest is v0.7.1; all five downloads match the local files and the hashes in `update.json`; the `update.json` signature verifies against `UPDATE_PUB_KEY`.
  - **Still to do:** the user installs the 0.7.1 admin (Update in the app or the setup) and tests typing, Enter and Ctrl+V in the customer's PowerShell, then the two-PC tests below (same-router connect, 5 s and 30 s drops).
  - **Customer case (7 Dec 2026, Lenovo ThinkPad 21F7, i5-1345U, BIOS 1.24):** freezes with 10 fatal WHEA errors (BIOS boot error records holding an Intel Crash Log) and Kernel-Power 41 with bugcheck 0. Advice given: update the BIOS, Intel ME firmware, chipset, Wi-Fi and modem drivers through Lenovo; turn off the mobile-data modem if unused; run Lenovo's F10 diagnostics; otherwise a warranty repair. That PC's event log also showed "RustControll Service failed to start (30 s timeout)" once at 10:51; not looked into yet.
- **Bug fixes (5 Dec 2026, released in 0.7.1 on 7 Dec):**
  - **Terminal keyboard:** the admin's rdev keyboard hook now sends keys in **Legacy** mode (named VK codes with modifier flags) instead of Map mode (raw scancodes). Legacy is what the Slint fallback path already uses and is the most-tested path for CMD / PowerShell / Windows Terminal, so Enter, Ctrl+V and other terminal keys reach the remote shell. One line in `src/slint_ui/session.rs` (`grab::start`).
  - **Same-network connect:** both the session window (`src/slint_ui/session.rs`) and the file-transfer window (`src/slint_ui/files.rs`) now start a watchdog alongside the io_loop. If the engine hasn't reported `on_connected` within 8 seconds, the admin side calls `session.reconnect(true)` to force the relay (hbbr). Status changes to "Connecting through the relay…". Added a `connected: AtomicBool` field on each handler and set it from `on_connected`. The watchdog is skipped when the session was already started with `--relay`.
  - **Session recovery (bug #3, the user asked for it after #1 and #2):** a drop no longer ends the session if it comes back within 20 s.
    - **Customer's PC, server side:** new `src/rustcontroll/resume.rs` remembers each accepted session by (admin ID, the admin window's random `session_id`, which stays the same across `reconnect`). Hooks in `src/server/connection.rs`: `accepted` after Accept (`ipc::Data::Authorize`), `ended` when an authorized connection loop exits, `closed` at the top of `check_remove_session` (called for every on-purpose close: Disconnect on either side, the admin closing the window or pressing Reconnect). In the click-approve branch, `may_resume` lets a login straight in through the new `resume_without_accept` (same steps as Accept). Also covers the old connection not having noticed the drop yet (state `Live`). 4 unit tests.
    - **Customer's window (`src/slint_ui/cm.rs`):** when an accepted connection drops and the customer didn't press Disconnect, the window stays for 22 s with an orange dot, "Connection lost to …" and "Waiting for them to reconnect…" (`reconnecting` property in `client-connection.slint`); tools refuse runs meanwhile. A resumed connection from the same admin keeps the chat and the timer. Disconnect while waiting closes it at once.
    - **Admin (`src/slint_ui/session.rs`):** `recover()` catches a "Connection Error" after the session was running and RustDesk's own `check_if_retry` says it may pass (not "Closed manually" and the like). It shows "Connection lost · reconnecting…" and calls `reconnect(false)` every 2 s on each failed attempt, for up to 20 s, then shows "Connection lost … Press Try again" (that needs a new Accept). Any other message, such as waiting for Accept, ends the recovery.
    - **Limits:** TCP stalls under 30 s already ride through (no change); a dead link is noticed after RustDesk's 30 s timeout or at once on a reset. The resume trusts the admin's ID plus the random 64-bit session number sent inside the encrypted login.
  - **Built (release-fast) 5 Dec 2026:** client in `D:\Tools\rc-client\RustControll.exe`, admin in `D:\Tools\rc-admin2\RustControllAdmin.exe`; 50 unit tests pass (4 new in `resume`). Not live-tested yet.
  - **Still to do:** Live-test all three on the second PC: same-router connect; a terminal (Enter, paste); and pulling the network cable or turning Wi-Fi off for about 5 s mid-session (should come back without Accept), then for 30 s (should end and need Accept). Then bump to 0.7.1, build full `--release`, sign, publish.



- **Version:** `VERSION = "0.7.1"` in `src/rustcontroll.rs` (was 0.7.0 below). Latest commit on `master` is pushed to GitHub.
- **Release:** v0.7.0 "RustControll 0.7.0" (4 Dec 2026) is GitHub's Latest: About + 15-minute update check with change list, Accept in front and on top with no switches, one connection window with a chat drawer, Fix buttons. Its update.json notes hold the change list one line per item (the update window shows them). Files in `D:\Tools\rc-release-0.7.0\signed`. Built with full `--release` (client 10 min, admin 11 min). The 27-tool bundle (serial 1796399075, FIX lines and 5 new tools) is signed into `website/public/tools` and deployed with this release. **Checked live:** the release downloads match update.json, the live tool list verifies (27 tools, every hash), the website shows 0.7.0, and this PC's installed 0.6.2 admin offers "Version 0.7.0 is ready". Roadmap republished (v41).
- **Earlier release:** v0.6.2 "RustControll 0.6.2" (4 Dec 2026). It fixes the admin app's self-update: the app itself now asks Windows for admin rights (ShellExecute "runas"), so the prompt comes to the front; a hidden non-admin PowerShell helper waits for the setup to replace the exe, then reopens the app. (0.6.1's helper asked from the background, so the prompt only flashed in the taskbar and timed out.) Files: `RustControll.exe`, `RustControllAdmin-Setup.exe`, `RustControll-0.6.2.msix`, `update.json`, `update.json.sig`, in `D:\Tools\rc-release-0.6.2\signed`. Built with full `--release` (client 13 min, admin 12 min).
- **Admin setup (since 0.6.1):** NSIS setup (`tools/make-admin-setup.ps1`, script `tools/admin-setup/admin-setup.nsi`) installs to `C:\Program Files\RustControll Admin`, with Start menu and desktop shortcuts (all users) and an Apps-list entry (our version, "Controll IT Services"). The device list stays in `%APPDATA%\RustControll Admin`. **Tested live 4 Dec 2026:** silent install; update from an installed test copy marked 0.6.0 to the published 0.6.1 (the prompt came to the front, the user clicked Yes, the setup replaced the exe, the app reopened, the temp setup was deleted); silent uninstall (folder, shortcuts and registry key gone, device list kept) and reinstall. Not tested: the setup's own pages (non-silent).
- **Copies on 0.6.1:** their Update button asks Windows from the background, so the user must click the flashing shield in the taskbar within about 2 minutes, or install the 0.6.2 setup by hand. Said so in the release notes.
- **Earlier:** v0.6.1 (admin setup, files in `D:\Tools\rc-release-0.6.1\signed`), v0.6.0 (Tools pane, `D:\Tools\rc-release-0.6.0\signed`) and v0.5.2 stay on GitHub. This PC has the published 0.6.1 admin installed in Program Files.
- **Next release (0.7.0): built (release-fast) and tested on this PC, 4 Dec 2026.** Compiles cleanly; 46 unit tests pass. Live-tested with test copies marked 0.6.1 in `D:\Tools\rc-test-070` (the client swapped into the installed service copy; the earlier tools-test exe is backed up in `D:\Tools\rc-installed-backup-tools-test`; swap script `swap-070.ps1` retries the copy because the service restarts its processes):
  - Admin: update window opened by itself with the change list; **Update now** (pressed by the user) installed the published 0.6.2 setup and reopened the app. About shows maker, contact, version, GitHub link and "See what's new". The chip and About button show in the header.
  - Client: update panel opened by itself; Update now (pressed by the user) updated the installed copy to 0.6.2. About panel shows the same details.
  - Accept: from the service, the window came to the front (it had the focus when the user was idle), shows the four "they can" lines and no switches. First build was not topmost (the toolkit resets it after showing), fixed by re-applying it once a second while asking (`front::keep_on_top`); checked: WS_EX_TOPMOST set while asking, cleared after Accept. When the user is typing in another app Windows keeps the focus there, but the window stays on top and flashes.
  - One window: after Accept it grows and shows the Tools (no ×); a message from the admin opened the chat drawer; after Hide messages, a second message showed "Messages (1)"; Disconnect works.
  - Fix buttons: tested in a browser with the real page and fake messages (buttons show only for tools in the list; a click opens that tool's page). Not yet with the live bundle (not published). The new read-only "Check for Windows updates" script ran on this PC (1 Windows and 21 driver updates waiting, both FIX lines printed).
  - Not checked: the Windows notification (toast) on screen, that keyboard/file/clipboard really are on after Accept (needs a second PC), and the tools that change the PC.
  - Small look issue: the change list shows a scroll bar even when the text fits.
- **0.7.0 details (written 4 Dec 2026):**
  - **About + updates (both apps):** the admin header has an About button and an orange "Version x is ready · See what's new" chip; About shows Controll IT Services' contact details, the version, a clickable GitHub link and Check for updates. The client's footer link opens About (was Credits) with the same details. Both apps check every 15 minutes (`updates::CHECK_EVERY`), show a Windows notification once per new version (`tauri_winrt_notification`, PowerShell app id), and open an "update ready" window with the release notes as a list (`updates::changes_text`, from the signed `notes` in update.json) and Update now / Later. **So from 0.7.0 on, put the Changelog bullets in release-sign's notes argument, one per line.**
  - **Accept window:** comes to the front and stays on top until answered (`src/slint_ui/front.rs`: topmost, AttachThreadInput + SetForegroundWindow, taskbar flash if Windows still refuses). No permission switches: Accept turns on keyboard, file and clipboard (`cm.rs` `PERMISSIONS`); the "Allowed" chips are gone too.
  - **One window:** after Accept the window grows to 940×660 and the Tools page fills it under a top bar (who, timer, Messages, Disconnect). Chat is a 320 px drawer on the right; the first message opens it, and once the customer hides it new messages count up on the Messages button. The web view is placed with the `tools-top` / `tools-right` insets. The page's × is hidden there (`mode` message, `closable: false`); the tools-test window keeps it.
  - **Fix buttons:** the page understands `FIX Label=<tool id>` lines (opens that tool's page; shown only if the tool is in the signed list). The tools repo (commit 80202a8, not signed or published yet) adds FIX lines to 8 checks and 5 new tools: Check for Windows updates, Install Windows updates, Install driver updates, Update Store apps, Clean up disk space. Publish the new bundle only together with or after the 0.7.0 client (older panes show FIX lines as plain output, which is harmless).
  - **To do next:** build both apps (release-fast), fix any compile errors, test on this PC (About, 15-minute check with a lowered interval, Accept in front from the installed service copy, one-window layout and chat drawer, Fix buttons, the new tools), then release 0.7.0 as Latest (the user's choice) and republish the tools bundle.
- **Note:** the exes' Windows file details still say version 1.5.3 (RustDesk's number), as 0.5.2 did; the Apps list shows our version.
- **Unit tests:** 45 pass (4 Dec 2026; `cargo test --profile release-fast --features admin --lib -- admin_store rustcontroll slint_ui`).
- **Tested live (one PC, admin and client side by side):** online dots, connect + Accept, live screen, chat both ways, Reconnect, sound off, file upload/download/replace/new folder, device details + wallpaper, notes, CSV export, About + update check, client Help panel, full update round trip for both apps, icons and file details, branding. **Packaging (2 Dec 2026):** Install on this PC (service), a session through the service, wallpaper under SYSTEM, uninstall, the unsigned MSIX.
- **Also tested live (2 Dec 2026):** file delete, rename and multi-select; switching the customer's screens; export "Open the folder"; Remove device; updating an **installed** copy (0.5.1 to 0.5.2).
- **Tested by the user on a second PC (confirmed 2 Dec 2026):** copy and paste both ways, mouse and keyboard (with wheel and Ctrl+letter shortcuts), and a full session between two real PCs.
- **Built but not live-tested:** Restart, and the mouse on the customer's second or third screen.
- **Not done yet:** pilot. v2: unattended access, "Request help".
- **Website:** live at https://rust.controll.co.za (the GitHub repo's website link points there since 2 Dec 2026).

## Plan (next steps, in order)

1. **Second-PC test: mostly done** (the user confirmed copy and paste, mouse and keyboard, and a full two-PC session on 2 Dec 2026). Left: Restart, and the mouse on the customer's second or third screen.
2. **Packaging: done and live-tested (see "Packaging" below).** Left: test updating an installed copy with the next release. User's choices (2 Dec 2026, don't re-ask): built-in installer exe **and** an unsigned side-loadable MSIX (no MSI); installed client runs as a Windows service; names `RustControll.exe` and `RustControllAdmin.exe`.
3. **First branded release: done** (v0.5.2, 2 Dec 2026).
4. **File transfer and session extras: done** (delete, rename, multi-select, screen switching; clipboard tested on a second PC).
5. **Website: live** at https://rust.controll.co.za (2 Dec 2026; see "Website" below).
6. **Pilot** with one or two customers.
7. **Windows tools (user's choices 2 Dec 2026, don't re-ask):**
   - **What it is:** a "Tools" button in the client's connection window (only while connected) opens a slide-out pane on the right with a vertical list of tools and scripts. The customer sees everything; the admin uses it through the remote screen. The connection protocol does not change.
   - **First tool groups:** licence status and keys (firmware key, customer's own key), repair checks (SFC, DISM, disk, Windows Update reset, error events), network fixes, Office install (Microsoft ODT) and edition change with the customer's own key.
   - **Out of scope:** HWID, Ohook, KMS and TSforge activation (MAS). They get round Microsoft licensing. The idea and its reusable runner/detect code come from `D:\VS Code\Massgrave\mas-toolkit`.
   - **Dynamic:** the user keeps the tools in a new private repo. A publish step signs the tool list and scripts with the update key and puts them on the website (`rust.controll.co.za/tools/`). New tools need no new app release.
   - **Pane is a web page:** an embedded WebView2 page (the user's choice, an exception to "Slint only" for this pane).
   - **Safety rule:** the page can only ask the app to run a tool by its id. The app downloads the script and signature, checks the signature, shows the customer what will run, and asks Windows for admin rights (UAC, the customer clicks Yes).
   - **Mock-up (2 Dec 2026):** https://claude.ai/artifact/99vfCHyDvczMPjnJAULcic (Design canvas, clickable; built-in terminal under the tool details added at the user's request, like mas-toolkit's live log; each tool has a "Show command line" switch: off shows a status card built from `STATUS Label=Value|ok|warn|bad` lines, like mas-toolkit's Status view; second artboard "Tools studio" is the editor for the private tools repo with Sign and publish). All built since: the private tools repo with Sign and publish, the WebView2 pane, and the app-side runner with signature check and UAC (see below).
   - **Tools repo and studio (built 2 Dec 2026):**
     - **Repo:** private repo `D:\VS Code\RustControll-Tools` (GitHub `vincentrathbone-web/RustControll-Tools`, may go public later). It has:
       - the format spec `SPEC.md` (the client pane must follow it)
       - the web Tools studio (`studio/`)
       - the Rust engine `rctools` (`engine/`: serve, check, build, verify, run)
       - 22 Windows tools in `packs/windows/<category>/<tool>/` (groups: Licence, Security, System, Repair, Network, Office & editions, Clean-up)
     - **Studio:** start it with `rctools serve`, at `http://127.0.0.1:8770/`.
     - **User's later choices (don't re-ask):**
       - The studio must be web-based and self-hostable for any admin.
       - The layout is OS first, then category; Linux and Android packs come later.
       - The client trusts a list of keys (today only `UPDATE_PUB_KEY`).
       - Phase 1 was the 13 canvas tools; batch 2 (built 2 Dec 2026) added Defender check and turn-on, PC specs, drivers, Wi-Fi speed test, Wi-Fi channels, Store apps (pick list), McAfee removal (MCPR) and Office edition change. Later: OneDrive, SharePoint, Outlook setup.
   - **Client Tools pane (built 2 Dec 2026):**
     - **When:** a **Tools** button in the connection window, next to Disconnect. **It only shows while a support person is connected** (the user's choice, 2 Dec 2026, don't re-ask). A new connection waiting for Accept closes the pane, and the app refuses a run when nobody is connected. The admin app never shows it.
     - **Pane:** the window gets 460 px wider and a WebView2 page fills the right side (`wry` 0.58 child web view; `src/slint_ui/tools_pane.rs`; the page is `ui-slint/tools-pane.html`, built into the exe). The page loads nothing (no URL, CSP `default-src 'none'`, navigation and new windows blocked, no dev tools, context menu or browser keys). It can only send `ready`, `refresh`, `script`, `list`, `run`, `stop`, `open` and `close`, naming a tool by id. WebView2 keeps its data in `%LOCALAPPDATA%\RustControll\WebView2`.
     - **List and scripts:** `src/rustcontroll/tools.rs` downloads `tools.json` and `.sig` from https://rust.controll.co.za/tools/. It checks the signature with the trusted keys (today `UPDATE_PUB_KEY`), `format` 1, safe paths and hash format, and refuses a `serial` older than the newest seen (kept in `tools_serial` in the config folder). Scripts are downloaded when needed and their SHA-256 checked. Inputs are checked again: required, pattern, and fixed choices or the `list.ps1` pick list.
     - **Runner:** `src/rustcontroll/tools_run.rs`.
       - Not elevated: a PowerShell `-EncodedCommand` wrapper, inputs as `RC_INPUT_*` environment variables, output piped (`-OutputFormat Text`, PowerShell's own progress bars off).
       - Admin: Windows asks (UAC). The elevated PowerShell checks the script's SHA-256 again, runs a copy from a new admin-only `C:\Windows\Temp\rc-tools-*` folder, reads the inputs from a temp file it deletes, and logs output to a file the app follows. So nothing can swap the script between the check and the run.
       - Stop works for runs that are not elevated.
     - **TEMPORARY test button (asked for 3 Dec 2026; hide it again once every tool is tested):** builds with `--features slint,tools-test` show a "Tools test (temporary)" button on the Home window. It opens the same page in its own window ("RustControll tools (test)"), and tools run there **without a connection**. Normal builds (`--features slint`, and every customer release) never have it, so hiding it again only means building without `tools-test`. To remove it for good: the `tools-test` feature in `Cargo.toml`, `wire_test`/`attach_test`/`LOCAL_TEST` in `tools_pane.rs`, the hook in `slint_ui.rs`, `ui-slint/tools-test.slint` (and its line in `app.slint`), and the `tools-test` bits in `client-home.slint`. Only one Home window can be open per sign-in, so close the installed copy's Home window before starting a portable test copy. **Test copy:** `D:\Tools\rc-tools-test\RustControll.exe` (portable). Tested 3 Dec 2026 on this PC: the button shows, the window loads the signed list, Check disk health ran with no connection ("Done"), and × hides the window while the button brings it back.
     - **Look:** a list by group (last result as a dot) and a tool page with steps, inputs, "Show the script that will run", status card or live terminal, progress, result, links (https only, opened by the app), the restart notice, and a "This changes this PC" confirm before tools that change things. While a tool runs, only the live part redraws, so buttons such as Stop keep working.
   - **Bundle:** signed with the update key and verified against `UPDATE_PUB_KEY`; it is in `website/public/tools/` (`website/.gitattributes` keeps its bytes exact). **Live since 2 Dec 2026** at https://rust.controll.co.za/tools/ (the user said yes to the deploy). The 22-tool bundle is live too (deployed 2 Dec 2026); the bundle downloaded from the live site verifies (22 tools, every script hash matches). Republish: studio "Sign and publish" (or `rctools build`), then `cd website`, then `npm run deploy`.
   - **Tested:**
     - On this PC: Check licence status, Check disk health, Test the connection, Show recent errors (live, from the studio too), Clear the DNS cache through the UAC path (the user clicked Yes, output streamed, exit 0), Check Windows Defender, Show PC specs, Check drivers, Wi-Fi and internet speed test, Check Wi-Fi channels, and the Store-apps pick list (not elevated).
     - Safety: a wrong key or a changed script is rejected; the studio API refuses calls without its token or with a foreign Host.
     - **Client pane (2 Dec 2026, on this PC, through a real admin connection to the installed copy):**
       - The Tools button shows only after Accept.
       - The pane downloads and verifies the live list (22 tools, 7 groups).
       - Check licence status (status card), Show recent errors (terminal and the script view), and Clear the DNS cache through UAC (the user clicked Yes; hash checked again, admin-only copy, output streamed, exit 0).
       - Stop on Check drivers ("Did not finish"); no temp folders left behind; the list serial is saved.
       - Hide tools (880 back to 420 px wide) and Disconnect.
     - **Final build (3 Dec 2026, commit 7f76363be, pushed with RustControll-Tools 61a2afa):** Stop during streaming output works in the app: Check drivers (status card, 3 rows in), and the Wi-Fi speed test in both the status card and the terminal ("Stopped", "Did not finish (exit code 1)", PowerShell gone). Each new run starts in the tool's normal view; "Show the command line" stays available while it runs (on purpose).
     - **This PC's installed copy runs the tools-test build** (commit 8d66478fd, `--features slint,tools-test`, still version 0.5.2, swapped in 3 Dec 2026 at the user's request): its Home window shows the temporary "Tools test" button (checked: the button shows and opens the list). Once testing is done, swap in a build without `tools-test`. The original 0.5.2 exe is backed up in `D:\Tools\rc-installed-backup-0.5.2\`. A real release (version bump, full `--release` build, signing) is still to do.
   - **Roadmap:** target "R7 · Windows tools pane" (9 of 10 ticked, 2 Dec 2026; republished).
   - **Not tested:** every tool that changes the PC (activation, SFC, DISM, Windows Update reset, network reset, Office install, Windows edition change, Turn on Defender protections, Remove Store apps, Remove McAfee, Change Office edition).
- Open choices for the user: accent colour (still Cupertino blue; the brand is purple), and GitHub Actions (paused, "Not now").

## To-do list (2 Dec 2026; tick here and in the roadmap)

Can be done on this PC:
- [x] Apps list shows our version and "Controll IT Services" (tested 2 Dec 2026 after install and after the 0.5.2 update).
- [x] File transfer: delete and rename on both sides (2 Dec 2026, live-tested on one PC: rename, delete a file, a folder with subfolders and an empty folder, on this PC and the customer's PC). Rename and Delete buttons, a "can't be undone" check; folders are deleted file by file, then the empty folders.
- [x] Fixed: the Files window had no "Continue anyway" for the "Insecure connection" question, so it could never connect when that question came up.
- [x] File rows are now proper list items for screen readers and UI Automation: the plain action selects (like a click), "expand" opens a folder (like a double-click). `tools/live-test/uia.ps1 -Expand` uses it.
- [x] File transfer: multi-select (2 Dec 2026, live-tested on one PC). Click picks one row, Ctrl+click adds or removes, Shift+click picks a range. Send, Get and Delete act on every selected item (one job each; Delete asks "Delete these N items?" with the names). Rename needs exactly one. The selection clears after Send/Get. A row's accessibility action toggles it (Windows sends Select/Add/Remove as one action), so screen readers can pick several too; buttons report when they are disabled.
- [x] Switch between the customer's monitors (2 Dec 2026, live-tested on this 4-screen PC): Screen 1…n buttons in the session toolbar (only with 2+ screens; the current one is blue). The picture switches (checked by its shape: 16:9 to 9:16 and back). Also fixed: mouse moves now add the shown screen's top-left corner (from `set_display`), because the customer's side moves to whole-desktop positions; this matters on any screen not at 0,0. That part needs the second-PC mouse test.
- [x] Copy and paste between the two PCs (the user tested it both ways on a second PC, 2 Dec 2026): **works in the engine already, no code needed** (2 Dec 2026). A normal session starts RustDesk's clipboard sync (`io_loop.rs` calls `Client::try_start_clipboard`; `server_clipboard_enabled` follows the customer's "Share the clipboard" switch). One-PC log check: both sides subscribe a clipboard listener, and copying on the admin side logged "clipboard updated on host" in the client's log. Left: test both directions on a second PC (moved to that list).
- [x] First branded release v0.5.2 (Full builds 14 min each, smoke-tested, signed, published as Latest).
- [x] Test: update an installed copy. The installed 0.5.1 copy showed "Version 0.5.2 is ready to install"; Update, one admin prompt, new exe in place and service running in 34 s (hash matches the release), window reopened by itself.
- [x] Test: "Open the folder" after a CSV export (opens Downloads in File Explorer) and Remove device (asks "Remove <name>?", removes it from the screen and `devices.json`, keeps the others). 2 Dec 2026, with a made-up device; the store was backed up to `D:\Tools\rc-admin-store-backup-*` first.
- [x] Window icons: every app window (client Home and connection; admin Devices, Session and Files) showed the plain Windows icon in its title bar. Each Slint window now sets `icon: @image-url("../res/brand/app-icon.png")` (the exe icon does not reach Slint windows). Checked 2 Dec 2026 on both release-fast builds: the purple shield shows in the title bar.

Needs a second PC or VM:
- [x] Test: mouse and keyboard, wheel direction, Ctrl+letter shortcuts (the user tested them on a second PC, 2 Dec 2026).
- [ ] Test: the mouse on a second or third screen of the customer.
- [ ] Test: Restart the customer's PC.
- [x] Test: a full session between two real PCs, including copy and paste both ways (the user, 2 Dec 2026).

Quirks found by the user (2 Dec 2026, second-PC test; also in the roadmap as R6):
- [x] 1. (Done 2 Dec 2026, tested with the main screen at 125% and scripted drags: before, a drag to the top edge maximised the window and some drags left it an odd size such as 877x559; Windows also jumps the pointer between screens with different scaling. `keep_size_on_scale_change` in `src/slint_ui.rs` watches the Home window: on a scaling change it puts back the size from before and undoes a maximise that happens within 1.5 s. After the fix the same drags kept 543x922 at 125% and 436x739 at 100%, never maximised.) Client: dragging the window from a 125% screen to a 100% screen makes it full screen.
- [x] 2. (Done 2 Dec 2026: `src/slint_ui/single.rs` holds a "Local\RustControll-Home" mutex and marks the Home window; a second start brings that window forward (also when minimised) and closes. It waits up to 3 s first in case the open copy is closing, for example after Install hands over to the installed copy. Tested on this PC.) Client: starting it again sometimes opens a second copy instead of switching to the open window.
- [x] 3. (Done 2 Dec 2026: a banner card at the top says "Installed on this PC", "Portable mode (not installed)", "Portable copy (also installed on this PC)" or "App package", with an Install button when it can be installed.) Client: the Install link is easy to miss. Show at the top whether it is installed or portable, and offer Install when it is not installed.
- [x] 4. (Done 2 Dec 2026: the same banner shows "Version x · up to date" or "Version y is ready to install" with an Update button; it checks at start and every 6 hours.) Client: customers can't tell if they have the latest version. Show an in-app Update button when it is out of date.
- [ ] 5. (Built 2 Dec 2026, needs the second-PC test: the session draws the customer's pointer from `set_cursor_data` / `set_cursor_id` / `set_cursor_position`, hides our own pointer over the picture and moves the drawn one with ours; skipped when the customer's PC paints the pointer into the picture.) Admin session: the customer's mouse pointer is not shown when they move it.
- [x] 6. (Done 2 Dec 2026.) Client: customers think the check code is required. Show "(optional)" next to the check code title.
- [x] 7. (Done 2 Dec 2026: the email opens a new email, the website opens in the browser; only mailto: and https: links are allowed.) Client: the email address under Need help? is not a link.
- [x] 8. (Done 2 Dec 2026: icons in `ui-slint/icons/`, drawn from the Lucide set (ISC); `IconButton` in `theme.slint`; `can-send-id` turns WhatsApp and email on later.) Client: Your ID card gets icon-only buttons: copy (icon instead of the Copy text), WhatsApp and email. WhatsApp and email stay greyed out until the next phase.
- [ ] 9. (Built 2 Dec 2026, needs the second-PC test with a portable customer copy: reads `is_installed` from the peer's platform additions; one-PC check showed it on for an installed copy.) Admin: Ctrl+Alt+Del is greyed out when the customer's app is not installed (no admin rights).
- [ ] 10. (Built 2 Dec 2026, needs the second-PC test: `grab` in `src/slint_ui/session.rs` runs RustDesk's rdev keyboard hook while the remote screen has focus and our window is in front, and sends keys with `keyboard::client::process_event_with_session`; presses are swallowed here, releases pass through; Caps/Num Lock stay local; the old key path is the fallback if the hook fails. One-PC check: session connects, no hook errors in the log.) Admin session: most Windows shortcuts act on this PC instead of going to the customer's PC.

Needs the user:
- [x] Website: choose a host (Cloudflare Pages, rust.controll.co.za) and build the new site (2 Dec 2026).
- [x] Website: live at https://rust.controll.co.za (2 Dec 2026).
- [ ] Pilot with one or two customers.
- [ ] Accent colour choice (Cupertino blue or brand purple).

## Key decisions (do not re-ask)

- **Admin app**
  - Devices are stored on this PC only, grouped by customer company.
  - Add a device by its 9-digit ID.
  - Tiles show the customer's wallpaper. Double-click a tile to connect.
  - Device info (Windows version, brand, model) refreshes on every connect.
  - History per device: start, end, duration, notes, and CSV export for invoicing.
  - Session tools: multi-monitor, Ctrl+Alt+Del, clipboard, tabs, chat, restart and reconnect.
  - Sessions always start with the customer's sound off (decided 1 Dec 2026: no music from the client PC).
  - Dual-pane file transfer.
  - No app lock.
- **Client app**
  - Receive only.
  - Shows the logo, phone, email, website, ID and a check code (it unlocks nothing; see R1).
  - Asks for Accept on every connection, with switches for mouse/keyboard, files and clipboard.
  - Connected view has chat and a Disconnect button.
- **R5 decisions (1 Dec 2026)**
  - Customer help guide in three places: inside the client app, as a PDF, and on a website where the final product will be hosted (Cloudflare Pages at rust.controll.co.za, chosen 2 Dec 2026).
  - Updates: manual releases. The user uploads builds to GitHub Releases by hand; the apps check for a newer release and update only after asking. Releases are checked with our own Ed25519 key (not a paid certificate).
  - No code signing certificate: ship unsigned (SmartScreen warns on first run).
- **Later (v2):** unattended access (customer opt-in) and a "Request help" button.
- **Not wanted:** sync via VDS, session recording, remote terminal, file transfer log, app lock.

## How to run and test

**Real app** (from the repo root, with `$env:VCPKG_ROOT='D:\Tools\vcpkg'` and `$env:LIBCLANG_PATH='C:\Program Files\LLVM\bin'`):

- Client: `cargo build --release --features slint`, then copy `target\release\rustdesk.exe` to `D:\Tools\rc-client\`.
- Admin: `cargo build --release --features admin`, then copy it to `D:\Tools\rc-admin2\`.
- Both write the same `target\release\rustdesk.exe`. A build takes 13–32 min; run it in the background.
- Unit tests: `cargo test --release --features admin --lib -- admin_store rustcontroll slint_ui`.
- Screen pictures: from `tools/slint-snapshot`, `cargo run --release -- ../../docs/screens`.
- Live test on one PC: start the **admin first, then the client** (see `tools/live-test/README.md`).
- **Disk space (3 Dec 2026):** D: was down to 1.2 GB free, so a cleanup (the user's choices) freed 17 GB: `target\release`, Cargo's unpacked crates, the npm download cache, Gradle caches, old logs and downloads, the 0.5.1 release files and the HygixOS desktop build caches (its three finished installers kept). The next `--release` build starts from scratch (allow extra time). `release-fast` and the vcpkg libraries were kept.

**Prototype** (from `prototype/`): `npm run dev` starts the dev server; `npm run verify` runs the type check, unit tests and browser tests.

## Session log

### Session 1, 30 Nov 2026

**Done**
- Planned the features. Made the design canvas (10 screens) and the roadmap artifact.
- Created the repo at `D:\VS Code\RustControll`.
- Added this handover file.
- **P1 setup done:**
  - Vite 6, TypeScript 5 and Preact 10.
  - Vitest with happy-dom (`tests/`). Playwright with Chromium (`e2e/`). It starts the dev server on port 5180 by itself.
  - `npm run verify` runs typecheck, then unit tests, then browser tests. All are green, using smoke tests.
  - Two pages: `index.html` (admin, `src/admin/main.tsx`) and `client.html` (client, `src/client/main.tsx`).
  - `.claude/launch.json` sets up `rustcontroll-dev` for the browser pane.
- RustDesk was shallow-cloned for reference to `D:\VS Code\rustdesk-upstream`. This is outside the repo; do not commit it.
- The roadmap is now a list of targets with ticks and % complete, kept in `docs/roadmap.html`.
  - Tick tasks by editing the `GROUPS` data near the bottom of that file, set `UPDATED`, then republish to the artifact URL.

- **P2 shared look done:**
  - `src/shared/theme.css` holds the `--rc-*` tokens, which map 1:1 to a Slint theme later.
  - `src/shared/ui.tsx` has TitleBar, Button, Switch (a real checkbox with `role="switch"`), OnlinePill, WallpaperThumb, Dialog and formatId.
- **P3 fake engine done** (`src/engine/`):
  - `types.ts`: event names copy RustDesk's `InvokeUiSession` / `InvokeUiCM` (`on_connected`, `set_peer_info`, `set_platform_additions`, `on_rgba`, `new_message`, `update_folder_files`, `job_progress`, `job_done`, `job_error`, `msgbox`, `close_success`, `add_connection`, `remove_connection` and others).
  - `network.ts`: pretend ID server and relay.
    - In-memory for one tab; BroadcastChannel for separate tabs.
    - Presence heartbeat plus a timeout, like `REG_INTERVAL` / `REG_TIMEOUT`.
    - `setCut(id)` simulates a dropped connection.
  - `wire.ts`: the messages sent between admin and client.
  - `peer.ts`: `PeerEngine`, the client side.
    - Accept/Deny with permissions.
    - Remembers the session, so a restart reconnects without asking again.
    - `autoAccept` / `autoReply` for simulated customers.
  - `admin.ts`: `AdminEngine` and `Session`.
    - Connect, the waiting/offline/no-answer/denied states, chat, monitors, Ctrl+Alt+Del, clipboard.
    - Remote and local folders; send/receive files with progress and cancel.
    - Restart plus auto-reconnect; drop plus reconnect.
  - `seed.ts`: the 9 example devices from the design canvas (5 online), with fake files. `world.ts` builds it all. `?fast=1` in the URL gives instant timing for browser tests.
  - `tests/engine.test.ts`: 21 tests, all green.

- **P4 saved data done** (`src/data/`):
  - `store.ts`: `Store` holds customers, devices and the session log in localStorage (key `rustcontroll.data.v1`).
    - Validation messages are in plain English.
    - `updateDeviceInfo` runs on every connect.
    - `durationMinutes` rounds up to whole minutes for invoicing.
  - `csv.ts`: Excel-friendly CSV (BOM, CRLF, quoted fields) with columns Date, Customer, Device, ID, Start, End, Duration (minutes), Notes. Plus `summarize` and `exportFileName`.
  - `seedStore.ts`: the example data. Smith Dental in Nov 2026 has 7 sessions on 3 devices, 3 h 25 min, matching the design.
  - `tests/data.test.ts`: 12 tests.
- Added `.gitattributes` (LF line endings).

- **P5 admin screens done** (`src/admin/`):
  - `App.tsx` handles views (devices / details / sessions) and dialogs.
  - `sessions.ts` (`SessionManager`) handles tabs, chat, transfers and folders, and writes the session log on connect/disconnect.
  - Screens: `DevicesScreen.tsx`, `DeviceDetails.tsx`, `SessionWorkspace.tsx` (remote view, chat, file transfer) and `dialogs.tsx` (Add device, New customer, Session note, Export CSV).
  - `src/shared/brand.ts` holds the white-label placeholders. `src/shared/format.ts` has the formatting helpers.
  - `?reset=1` reloads the example data. `?fast=1` gives instant timing. `window.__rc` exposes world/store/sessions for tests.
  - `e2e/admin.spec.ts`: 15 click-through tests, all green.
  - `e2e/look.spec.ts`: run with `LOOK=1` to save screenshots to `test-results/look/`. The screenshots were checked against the design canvas and match.
  - **Small changes from the design:** the restart button asks for confirmation first, in an inline popover. Offline/denied/no-answer messages appear over the remote screen with Try again / Close.

- **P6 client screens done** (`src/client/`):
  - `main.tsx` keeps the client ID in localStorage; `?id=` overrides it and `?host=` sets the computer name.
  - `App.tsx` has Home (logo, ID + copy, one-time code + refresh, contact details, credits), Accept (three switches, Deny/Accept), Connected (banner, timer, "Allowed" chips the customer can turn off mid-session, chat, Disconnect) and a restarting state.
  - `e2e/two-window.spec.ts`: 6 tests with the admin and client apps open side by side. They cover accept with limited permissions, chat both ways, turning off the keyboard mid-session, deny, admin disconnect, device info filling in, and the client closing (device goes offline).
- **Bug found and fixed by the two-window tests:** "Waiting for the customer" never showed, because the session said it before the screen started listening. `Session.lastMsgbox` fixes that.
- `FAST_TIMING.acceptTimeoutMs` was raised to 15 s, so browser tests have time to click Accept.
- `npm run verify` is all green: 34 unit tests and 23 browser tests (2 screenshot tests are skipped unless `LOOK=1`).

- **P7 final pass done:**
  - `e2e/a11y.spec.ts` runs axe (WCAG 2.1 AA) on every admin and client screen and dialog, plus keyboard-only walk-throughs. It found and fixed:
    - Tile names didn't match their visible text.
    - The session tab list was missing proper tab semantics; it's now a `nav` of buttons with `aria-current`.
    - File rows used `aria-selected` on buttons; they now use `aria-pressed`.
  - `e2e/visual.spec.ts`: 6 screenshot baselines in `e2e/visual.spec.ts-snapshots/` (Windows, Chromium). Changing parts are masked.
  - `README.md` covers how to run, test and how it all fits together.
  - The Ctrl+Alt+Del screen now stays 3 s in every timing mode (before, it vanished too fast in fast mode for tests to see).
- **Prototype complete:** P1–P7 are at 100%. `npm run verify` gives 34 unit tests and 29 browser tests (27 run, 2 screenshot-capture tests skipped unless `LOOK=1`), all green.

**Decided after the prototype**
- The user chose to **start R0 (Rust foundation)** next.
- The prototype moves into **`prototype/` in this same repo**.

**R0 plan (waiting for the user's go-ahead on the outward-facing steps)**
1. Move the prototype into `prototype/`. Fork rustdesk/rustdesk on GitHub as `vincentrathbone-web/RustControll` (public, AGPL), merge upstream into the repo root, and keep upstream's README as `README-RUSTDESK.md`.
2. Install LLVM 15 and vcpkg (`VCPKG_COMMIT_ID` 9e593bb18ea69cc5095e012465dcd675a822ed0d, from upstream CI), then build the libraries listed in upstream `vcpkg.json`. About 10 GB.
3. Build stock RustDesk to prove the toolchain. Upstream CI pins Rust 1.75 only because of Sciter; we try Rust 1.100 first because Slint needs a newer Rust.
4. hbbs/hbbr on the VDS (the user's SSH host alias `vmcloud1`) with Docker Compose and the relay key; ports 21115–21119.
5. Build the server address and key into the app; change APP_NAME / ORG.
6. Add the `slint` cargo feature plus a first Slint window.
7. GitHub Actions Windows build.

**R0 progress**
- ✅ The user approved: public GitHub fork, LLVM 15 + vcpkg install, server on the VDS `vmcloud1` with Docker Compose.
- ✅ LLVM 15.0.6 installed (winget). vcpkg cloned to `D:\Tools\vcpkg` at 9e593bb and bootstrapped.
  - User env vars: `VCPKG_ROOT=D:\Tools\vcpkg`, `LIBCLANG_PATH=C:\Program Files\LLVM\bin`.
  - The library build (`vcpkg install --triplet x64-windows-static`, run from the upstream clone) finished (see below). Log: `D:\Tools\vcpkg-install.log` (deleted 3 Dec 2026). Libraries go to `D:\Tools\vcpkg\installed`.
- ✅ Prototype moved into `prototype/` (`git mv`; `node_modules` moved too). `.claude/launch.json` now runs `npm --prefix prototype run dev`. `npm run verify` from `prototype/` is still all green.
- ✅ **Fork:** https://github.com/vincentrathbone-web/RustControll (public). Branch `master`.
  - Our history was merged with RustDesk master e78e6ab (`--allow-unrelated-histories`). Our README stays; RustDesk's is `README-RUSTDESK.md`. `.gitignore` = RustDesk's plus our `prototype/...` lines.
  - Remotes: `origin` = the fork, `upstream` = rustdesk/rustdesk. Submodule `libs/hbb_common` checked out (`git submodule update --init`).
  - Before the first push, history was rewritten to remove a private server name from an old handover version. Keep private host names, emails and passwords out of this public repo.
  - GitHub Actions on a fork are off until turned on; RustDesk's own workflows are not ours (R0 task 6 adds our own).
- ✅ **Server on vmcloud1** (`vmcloud1.controll.co.za`): hbbs and hbbr run natively (no Docker) from the official RustDesk server packages, with the key required. Server setup details are kept out of this public repo.
  - The public key is saved on this PC at `D:\Tools\rustcontroll-server.pub` (public by design; goes into the app in R0 step 5). **The private key `id_ed25519` must never leave the server; the user should back it up**, because losing it means rebuilding every client.
- ✅ **Server + key built in, app renamed** (`src/rustcontroll.rs`, our own module so upstream merges stay easy):
  - `apply()` sets `APP_NAME = "RustControll"`, `ORG = "za.co.controll"` and puts `custom-rendezvous-server`, `relay-server`, `key` (and an empty `api-server`) into `config::OVERWRITE_SETTINGS`, which users can't change.
  - Called at the very top of `core_main()` and of `main()` (before the Windows service control).
  - We did **not** fork `libs/hbb_common`; its stock `RENDEZVOUS_SERVERS` / `RS_PUB_KEY` constants are simply overridden at runtime.
  - Icons were done later (see Branding). Still to do: exe name (still `rustdesk.exe`) and installer names (packaging).
- ✅ **Slint option + first window:**
  - `cargo build --features slint` uses Slint 1.19 (Cupertino light style, compiled in `build.rs` from `ui-slint/client-home.slint`).
  - `src/slint_ui.rs`: with no arguments it shows the client Home window with the real ID, one-time code and server status (polled once a second from `ui_interface`). At the time, other modes fell back to Sciter; since R1–R3 `--cm`, `--connect` and `--file-transfer` all have Slint windows.
  - Unit tests: `cargo test --features slint --lib -- rustcontroll slint_ui`.
- ✅ **GitHub Actions workflow** `.github/workflows/rustcontroll-windows.yml`: LLVM 15.0.6 + vcpkg 9e593bb (+ cached binaries), unit tests, `cargo build --release --features slint`, uploads `rustdesk.exe`. **Actions are still off on the fork**; turning them on needs the user's OK (and RustDesk's own workflows should then be disabled so they don't run).
- ✅ vcpkg libraries built (1.1 h) into `D:\Tools\vcpkg\installed\x64-windows-static`.
- ⚠️ **Rust on this PC defaults to the GNU toolchain**, and RustDesk needs MSVC. Fixed with a local, uncommitted `rustup override set stable-x86_64-pc-windows-msvc` in the repo folder (Rust 1.100.1). If a build says `TARGET = x86_64-pc-windows-gnu`, the override is missing.
- ✅ **First full build works** (1 Dec 2026): `cargo build --release --features slint` → `target\release\rustdesk.exe` (45 MB, 15 min first time). Only our own code needed fixes (`ipc::get_id`, `ORG` is macOS-only).
- ✅ **Live test against vmcloud1:** the app opened a window titled "RustControll", stored config in `%APPDATA%\RustControll`, generated ID 393440915, and registered with our hbbs (hbbs log shows `update_pk 393440915`). Latency 30–54 ms.
  - Found and fixed: it kept posting device info to a non-existent web console on port 21114. Now `register-device = N` in `BUILTIN_SETTINGS` (see `builtin_settings()` in `src/rustcontroll.rs`).
  - Harmless log noise: IPv6 STUN errors (no IPv6 on this network).
  - Live windows were captured later (R1/R2, `docs/screens/live-*.png`). A real remote session between two PCs is still not done.
- ⏸️ **GitHub Actions: the user said "Not now" (1 Dec 2026).** Leave Actions off; build on this PC. Don't ask again unless the user brings it up. When turned on: disable RustDesk's own workflows first, keep only `rustcontroll-windows.yml`.
  - **2 Dec 2026:** Actions had in fact been on (every push and tag started RustDesk's workflows, which failed and emailed the user). The user chose "Turn Actions off": the repo setting is now off (`gh api repos/vincentrathbone-web/RustControll/actions/permissions` shows `"enabled":false`). The workflow files stay in the repo.
- **R0 left open:** exe name (packaging) and Actions (paused). Icons are done (Branding).
### R1 progress (1 Dec 2026)

- ✅ **Click-to-accept only:** `approve-mode = click` in the fixed settings. Every connection waits for the customer's Accept; passwords never let anyone in.
- ✅ **Slint Accept / Connected window** (`ui-slint/client-connection.slint`, `src/slint_ui/cm.rs`):
  - RustDesk's server starts `rustdesk.exe --cm` per incoming login; `slint_ui::start` routes `--cm` to `cm::run()`.
  - `SlintCmHandler` implements `InvokeUiCM`. Clicks go back via `ui_cm_interface::{authorize, close, send_chat, switch_permission}` with permission names `keyboard`, `file`, `clipboard`.
  - Shows one connection at a time (the latest). Quits when the last connection is gone.
  - Shared look moved to `ui-slint/theme.slint`. `ui-slint/app.slint` re-exports all windows; `build.rs` compiles that file.
- ✅ **Receive-only lock:** `rustcontroll::is_outgoing()` refuses `--connect`, `--file-transfer`, `--play`, `--view-camera`, `--port-forward`, `--rdp`, `--terminal` and `xxx://` links in the client build.
- ✅ **Credits panel:** click the footer on Home. Shows the RustDesk AGPL notice, a link to our source, and Slint's `AboutSlint` badge (GPLv3).
- ✅ **Check code:** the user chose to keep the one-time code on Home as a "check code" the customer can read out. It unlocks nothing.
- ✅ **Live test on one PC passed** (see `tools/live-test/README.md`):
  - A test-only `admin-test` cargo feature builds "RustControll Admin Test" (own config, may connect out, uses stock Sciter + `sciter.dll`).
  - Admin connected via our server (TCP hole punch, secure connection). The Slint Accept window appeared with the real user name and ID. We turned Files off, clicked Accept, saw the Connected screen with "Files: off" and the timer, then Disconnect closed both sides.
  - Clicks were done through Windows UI Automation (`tools/live-test/uia.ps1`), because computer-use can't grant non-installed apps. Captures used `capwin.ps1` (one window only).
  - Live screenshots: `docs/screens/live-client-accept.png`, `live-client-connected.png`.
- ⚠️ Gotchas:
  - The stock Sciter windows are blank unless started with the repo as the working folder (they load `src/ui/*`).
  - Slint's Cupertino switches use the Windows accent colour (purple on this PC). Pin our blue later.
  - Chat both ways was live-tested later, in R3. The `admin-test` Sciter copy is no longer used (the real admin app replaced it in R2).
- **R1 still open:** branded MSI + portable quick-support exe.
- Unit tests: 7 (`cargo test --release --features slint --lib -- rustcontroll slint_ui`).

### R2 progress (1 Dec 2026)

- ✅ **Admin build:** `cargo build --release --features admin` builds "RustControll Admin" (own config folder `%APPDATA%\RustControll Admin`, may connect out, Slint screens only, no Sciter).
- ✅ **Device store** `src/admin_store.rs`: a Rust port of the prototype's store, with the same rules and messages. Saved to `%APPDATA%\RustControll Admin\config\devices.json` (atomic save). Each process reloads it from disk before writing, so the Devices window and the session windows never overwrite each other.
- ✅ **Devices window** (`ui-slint/admin-devices.slint`, `src/slint_ui/admin.rs`): opens with no arguments in admin builds.
  - Shows customers in the sidebar and tiles grouped by customer.
  - Add device and New customer dialogs show the store's error messages.
  - Online dots come from our server every 30 s (`peer_online::query_online_states` on its own thread).
  - Status bar shows the server status. Double-clicking a tile runs `rustdesk.exe --connect <id>`.
- ✅ **Session window** (`ui-slint/admin-session.slint`, `src/slint_ui/session.rs`): `SlintSessionHandler` implements `InvokeUiSession`.
  - Frames: `on_rgba` copies RGBA into a Slint image, dropping frames while one is still pending.
  - Mouse: moves, clicks and wheel are mapped through the fit-to-window scale.
  - Keys: Slint key text maps to RustDesk names through `key_name()`. Legacy mode; modifiers travel as flags.
  - Toolbar: Ctrl+Alt+Del and Disconnect.
  - Message panel: connecting, waiting for Accept, errors with Try again, and the "insecure connection" prompt with Continue anyway.
  - On peer info it saves the hostname, user, OS and client version, and starts a session log entry. The entry ends when the window closes.
- ✅ **Live test on one PC passed:**
  - The Devices window showed the client as Online.
  - Double-clicking the tile opened the session window. The client's Accept window appeared; after Accept we saw "Direct · 30 fps", the computer name, and the live remote screen with correct colours.
  - Device details were saved. Disconnect closed both sides.
  - Live screenshot: `docs/screens/live-admin-devices.png`. Session captures are not kept, because they show this PC's desktop.
- ⚠️ **One-PC quirk:** both copies share one ID here, so the server's stored key can mismatch ("pk mismatch, fall back to non-secure"). The session window then asks "Insecure connection… Continue anyway?". On real customer PCs this should not happen.
- ✅ **Mouse and keyboard** (with wheel and Ctrl+letter shortcuts) were tested by the user on a second PC (2 Dec 2026).
- **R2 left:** the mouse on the customer's second or third screen (second-PC test). Multi-monitor switch and clipboard are done. (Chat and restart were done in R3; history, CSV export, brand/model and tile wallpapers in R4.)
- Unit tests: 17 after R3 (`cargo test --release --features admin --lib -- admin_store rustcontroll slint_ui`).
- Copies: client `D:\Tools\rc-client\`, admin `D:\Tools\rc-admin2\` (the old Sciter admin-test copy in `D:\Tools\rc-admin\` is no longer needed).

### R3 progress (1 Dec 2026)

- ✅ **Session toolbar:** the session window now has Chat, Files, Reconnect, Restart (with a confirm dialog), Ctrl+Alt+Del and Disconnect.
- ✅ **Chat on both sides:**
  - The admin side has a chat panel with an unread count on the Chat button, and messages go out through `send_chat`.
  - The client chat box has a Send button too, not just Enter.
- ✅ **Sound off by default:** at every session start, `session.rs` turns on RustDesk's `disable-audio` toggle (it is saved per device, so it is set each time). User's decision: never hear the client PC's sound.
- ✅ **Reconnect:** calls `session.reconnect(false)`. After a reconnect the engine may not send peer info again, so the "Connecting…" note now clears on the first frame.
- ✅ **Restart:** calls `restart_remote_device()` after the confirm dialog, then shows "press Try again to reconnect". Not live-tested, because on one PC it would restart this computer.
- ✅ **Two-pane file transfer** (`ui-slint/admin-files.slint`, `src/slint_ui/files.rs`): opened by the Files button as `rustdesk.exe --file-transfer <id>` (its own process and its own Accept on the client).
  - Layout: left pane is this PC (read directly with `base::fs::read_dir`), right pane is the customer's PC (`read_remote_dir`; "" opens their home folder).
  - Folders: Up, Go, Refresh, and double-click to open. Drives show at "/" on Windows.
  - Moving files: Send / Get the selected file or folder (`send_files`), New folder on either side (`create_dir`).
  - Transfer list: progress, Done / Failed / Cancelled, and a Cancel button.
  - "Replace this file?" dialog with "Do this for all" (`set_confirm_override_file`).
  - Window state lives in thread-locals on the UI thread; engine events reach it via `upgrade_in_event_loop`.
- ✅ **Live test on one PC passed:**
  - Chat worked both ways. Reconnect gave a clean picture again.
  - The admin log showed no audio output opened, so sound is off.
  - Files opened from the session and needed a separate Accept. Uploading `hello.txt` gave "Done" and the file arrived.
  - Downloading it back asked "Replace this file?"; after Replace the content matched.
  - New folder on the customer side worked. Close and Disconnect closed everything.
  - Test folders: `D:\Tools\ft-test\local` and `...\remote`.
- **Test helper:** `tools/live-test/uia.ps1` now has `-Value` (types into a text box) and `-Nth` (picks the 2nd, 3rd, … control with the same name).
- **Known limits (file transfer v1):** no delete or rename yet, one selected item at a time (no multi-select or drag and drop), hidden files are never shown, and old unfinished jobs are not resumed.

### R4 progress (1 Dec 2026)

- ✅ **Client sends its details** (`src/rustcontroll/device_info.rs`, one-line hook in `src/server/connection.rs`):
  - Added to RustDesk's `platform_additions` JSON: `rc_os` (e.g. "Windows 11 Pro 24H2"), `rc_brand`, `rc_model` (from the BIOS registry keys; Lenovo uses SystemVersion) and `rc_wallpaper` (320×180 JPEG, base64).
  - Cached for 5 minutes so a reconnect does not redo the work.
- ✅ **Admin saves them:** `record_peer` (session and file transfer windows) updates the device and writes the wallpaper to `%APPDATA%\RustControll Admin\config\wallpapers\<id>.jpg`.
- ✅ **Device tiles** show the customer's wallpaper once one has arrived (tint + letter until then). A **Details** button sits on the picture; double-click still connects.
- ✅ **Details page:** wallpaper, name, online pill, device info (Windows, brand, model, computer name, user, client version, last updated), session history with Edit note, and the month summary. Buttons: Connect, Transfer files, Export CSV, Remove (with confirm; also deletes the wallpaper file).
- ✅ **CSV export:** customer (or All customers) and period (This month / Last month / This year / All time). Shows "N sessions on M devices · X" before saving. Saves to Downloads as `sessions-<customer>-<from>-to-<to>.csv` (UTF-8 BOM, CRLF, opens cleanly in Excel). "Open the folder" opens Explorer on the file.
- ✅ **Tests:** 22 unit tests pass (`cargo test --release --features admin --lib -- admin_store rustcontroll slint_ui`).
- ✅ **Live test on one PC passed:**
  - After one connect, the device showed "Windows 11 Pro 25H2", Dell, Latitude 5540 and the real wallpaper (5 KB JPEG).
  - The tile subtitle became "Dell Latitude 5540", and the Details page listed all fields plus the history.
  - Edit note saved to `devices.json` and showed in the list.
  - Export wrote `sessions-Test-Customer-2026-12-01-to-2026-12-31.csv` with the right rows and the note. The test file was deleted afterwards.
- ⚠️ **Live-test gotcha:** start the **admin first, then the client**. Both copies have the same ID on one PC, and whichever starts last answers the call. If the admin starts last, it answers itself and the session times out (os error 10053).
- Not tested live: "Open the folder" (it opens Explorer on the user's screen) and Remove device.
- **Known limits:** the wallpaper cannot be read when the client runs as SYSTEM (service mode, not built yet). Running sessions show "Running" and are left out of the export until they end.

### R5 progress (1 Dec 2026)

- ✅ **Own version number:** `crate::rustcontroll::VERSION` = "0.5.0" at first, now "0.5.1". Both apps show it, and the update check compares against it. RustDesk's own `crate::VERSION` (1.5.3) is untouched.
- ✅ **Admin About box:** opened from "· About" in the status bar. Shows the version, the update status with Check for updates / Update now, the AGPL credits with the source link, and the Slint notice. A "· Version X is ready" link appears in the status bar when a newer release exists.
- ✅ **Client help:** a "How does this work?" link opens a 5-step help panel. When a newer release exists, an update card appears above it with an Update button.
- ✅ **Website** (`website/`, first version, replaced by the Astro site on 2 Dec 2026): `index.html` (download page linking to the latest GitHub release), `help.html` (the customer guide), and `help.pdf` (the same page printed to one A4 page by headless Edge; the command is in `website/README.md`). The placeholders were filled in later (see Branding).
- ✅ **Update check** (`src/rustcontroll/update.rs`, UI glue `src/slint_ui/updates.rs`):
  - Reads `api.github.com/repos/vincentrathbone-web/RustControll/releases/latest`.
  - Needs `update.json` plus `update.json.sig` (Ed25519) in the release, checked against `UPDATE_PUB_KEY`. A newer version shows the offer; nothing installs without a click.
  - Update downloads the exe, checks its SHA-256, writes `%TEMP%\RustControll-update\install.cmd`, and exits. The script retries the copy for up to 2 minutes (until every window of the old exe has closed), then starts the new exe.
  - Upstream RustDesk's updater is left alone. It is tied to RustDesk's server and is off for custom clients.
- ✅ **Signing tool** `tools/release-sign` (standalone crate, ed25519-dalek). The key was made on 1 Dec 2026: **secret at `D:\Tools\rc-signing\update-key.secret` (outside the repo — the user should back it up; losing it means old apps can't verify new releases)**. The public key is in `update.rs`.
- ✅ 24 unit tests pass (including the version compare and signature checks). Both builds are clean.
- ✅ **Live:** the admin About box reached GitHub and said "You have the latest version." (there were no releases at that point). The client Help panel opens and reads correctly.
- ✅ **Full update round trip passed** (user approved a public test release):
  - Published https://github.com/vincentrathbone-web/RustControll/releases/tag/v0.5.1 (marked "test, not for customers").
  - The 0.5.0 copies in `D:\Tools\rc-update-test\{admin,client}` found it within 15 s. The admin showed "· Version 0.5.1 is ready"; the client showed the update card.
  - Update now: the old process exited, the exe was swapped (SHA-256 matched the release), and the new process started by itself. The admin About box then said "RustControll Admin 0.5.1 · You have the latest version."
  - The client swap and restart also passed, and its update card was gone afterwards.
  - Build files for the release were in `D:\Tools\rc-release-0.5.1\` (deleted 3 Dec 2026 to free space; the release is still on GitHub).
  - ⚠️ v0.5.1 was built before the branding and logo below, and GitHub shows it as "Latest". Replace it with a branded release (new version number) before customers download.

### Branding (1 Dec 2026)

- ✅ The user gave the details for the apps and website: **Controll IT Services (Pty) Ltd.**, phone +27 68 685 2742, email vincent@controll.co.za, website https://controll.co.za. Short name "Controll IT Services" in the screens; the full legal name in the website footer.
- ✅ Company logo: `res/brand/logo.png` (copied from the user's branding folder `Asset 3@0.5x.png`, a purple circle), also `website/logo.png`. It was first used on the client Home screen and for the icons; the RustControll shield (below) replaced it in both places.
- ✅ Program and tray icons: `res/icon.ico`, `res/tray-icon.ico` and `res/*.png` are rebuilt by `tools/make-icons.ps1` (now from `res/brand/app-icon.png`). Run it again if the logo changes.
- ✅ The exe icon was missing in Slint builds: upstream only embeds it with the old `inline` feature. `build.rs` now has `build_rustcontroll_resources()` (Slint release builds only), which adds the icon, RustDesk's usual DPI manifest, and our file details: ProductName "RustControll" / "RustControll Admin", Company "Controll IT Services (Pty) Ltd.", and a copyright line that credits RustDesk. Checked: both exes show the icon (now the shield) and these details.
- ✅ The Slint defaults in `ui-slint/*.slint` now hold the real details instead of `[YOUR COMPANY]` etc.
- ✅ Window title bar icons (2 Dec 2026): each `Window` in `ui-slint/*.slint` sets `icon` to `res/brand/app-icon.png`. Without it, Slint windows show the default Windows icon even though the exe has ours.
- ✅ `website/help.html`, `website/index.html` and `help.pdf` are filled in and remade.
- ✅ **RustControll app logo (user's pick, 1 Dec 2026):** "icon 3", a solid purple shield with a white PC screen holding an app window and a yellow mouse pointer below it. It was drawn from scratch after the user shared a reference line icon. Earlier rounds (mouse + lightning tiles, rusted shield) were not chosen; their drafts are in `res/brand/concepts/`.
  - Files: `res/brand/app-icon.svg` / `.png` (512 px, transparent) and `res/brand/app-logo.svg` / `.png` (icon + "RustControll" wordmark).
  - Used as the program and tray icon (`tools/make-icons.ps1` now reads `app-icon.png`), at the top of the client Home screen, at the top of the admin sidebar (with the name), and in the website/PDF header ("RustControll · Remote support by Controll IT Services").
  - ⚠️ The root `.gitignore` ignores all `*png` and `*svg` (an upstream rule). New brand or website images need `git add -f`.
  - The Controll company logo (`res/brand/logo.png`) is no longer shown in the apps. It stays in the repo as the company asset.
- ℹ️ The app accent colour is still the Cupertino blue. The brand is purple, so this could be changed later if wanted.

### Website (2 Dec 2026, live at https://rust.controll.co.za)

- **User's choices (don't re-ask):** Astro, hosted on Cloudflare Pages at **rust.controll.co.za**. Design "bold dark tech" (concept C of three: A brand purple https://claude.ai/artifact/1n2Ke6VqzbcqV96ReYDPTS, B clean Apple https://claude.ai/artifact/Cz9seN4qEk2aZoLwx9z9xU, C dark https://claude.ai/artifact/FpK9XxR6UDccYGstbGSkAy). Show the admin app only as a small link at the bottom. The user asked for the DNS to be set up on Cloudflare; it already was (see "Live" below).
- **Built:** `website/` is now an Astro project (the old `index.html`, `help.html`, `style.css` are gone). Pages: Home (route picture: your PC, Accept, Controll's server, support desk), Download (SmartScreen steps, MSIX and admin app), Help (5 steps, screenshot guide, questions), Privacy (what we can do, what the support desk keeps). Details in `website/README.md`.
- **Always the latest version (user's ask):** download links use `releases/latest/download/<file>`; the version and sizes come from the GitHub API at build time and again in the visitor's browser, so a new release shows without a rebuild.
- **Screenshot guide (user's ask):** the real Home and Accept screenshots with numbered markers 1–6 (ID, check code, contact, name, switches, Accept), plus "There is no password: we only ask for your ID and sometimes the check code".
- `help.pdf` is remade from the new help page (`npm run build; npm run pdf; npm run build`); it is two A4 pages now.
- Checked in the browser pane: desktop, phone width (375 px, no sideways scroll), dark and light.
- **The user approved the preview (2 Dec 2026).**
- **Live (2 Dec 2026, user said go):** deployed with `npm run deploy` in `website/` as Cloudflare static assets (wrangler now sends Pages projects to "Pages, now part of Workers"; Worker `rustcontroll`, no server code). `controll.co.za` turned out to be on Cloudflare already (same account), so no nameserver change was needed: `rust.controll.co.za` was added as the Worker's custom domain (Cloudflare made the DNS record and certificate). Checked live: all pages, PDF, images, 404, version from GitHub. The workers.dev address is off.
- **Left:** The Home screenshot still shows the old footer "RustControll 1.4.4"; retake it from the 0.5.2 app some time.

### Packaging (2 Dec 2026, done and live-tested on one PC)

- **Names:** `RustControll.exe` (client; it must keep this name to install) and `RustControllAdmin.exe`. Local copies: `D:\Tools\rc-client\RustControll.exe`, `D:\Tools\rc-admin2\RustControllAdmin.exe`. `tools/release-sign` uses these names.
- **Install on this PC** (Home link; `src/slint_ui/install_ui.rs`, `src/rustcontroll/install.rs`, hook in `src/main.rs`): one UAC prompt. `stage()` writes the exe alone into `%ProgramFiles%\RustControll-install` (admin-only folder) and runs RustDesk's `--silent-install` from there, because RustDesk's installer copies the whole folder it runs from. The staging folder is set to be deleted at the next restart. RustDesk's installer kills every RustControll.exe, so a hidden PowerShell helper (`reopen_script`) waits for the new exe and the running service, then opens the installed window (about 30 s). The admin app can't install (`disable-installation`).
- **Tested OK:** only the exe is copied (hash matches); service `RustControll` runs as LocalSystem, auto start; same ID after install; the installed Home has no Install link; shortcuts, firewall rules and Apps entry; a full session through the service (Accept, Direct, 23 fps); wallpaper read as SYSTEM (the signed-in user's `TranscodedWallpaper`); uninstall removes it all and keeps user settings; the installed window opens by itself.
- **MSIX** (`tools/make-msix.ps1`): Windows 11 only. Install from an admin PowerShell with `Add-AppxPackage -AllowUnsigned` (a normal user gets 0x80073D2B). `Remove-AppxPackage` works without admin. Tested OK: installs, shows Ready, same ID, no Install link, a session works (Direct, 20 fps). An MSIX copy skips the update check; it is updated by a new package. Microsoft says unsigned packages are for testing.
- **Updates:** a portable copy swaps itself as before. An installed copy runs `--rc-update` elevated: it fetches and checks the signed release itself and reinstalls through the staging folder. **Not tested yet:** it needs a newer release on GitHub.
- **Known limits:** the Apps list shows version 1.5.3 and publisher "RustControll" (RustDesk's installer uses its own version); uninstall leaves `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\SoftwareSASGeneration=1` (RustDesk never removes it); the service's log is under `C:\Windows\ServiceProfiles\LocalService\AppData\Roaming\RustControll\log\` (admin to read).
- **Lessons:** in PowerShell, built-in aliases beat functions with the same name (`R` = Invoke-History), so use Verb-Noun names; a `try {}` block can't be piped; check a script's syntax before running it elevated. On one PC, answer "Insecure connection… Continue anyway?" within 30 s, or the service drops the login.
- **Build profile** `release-fast` in `Cargo.toml` (thin LTO, 16 codegen units): about 6–8 min per build after the first (client 54.7 MB, admin 57.5 MB). Full `--release` (about 14 min, 48.1 MB) stays for customer releases.
- **Next:** test `--rc-update` with the first branded release (plan item 3). Also check the Apps list then shows our version and "Controll IT Services".
- **Clean-up after the tests (user approved):** the installed copy was uninstalled (the empty `C:\Program Files\RustControll` folder is left; it needs admin to delete) and the `SoftwareSASGeneration` policy was removed. Old copies `D:\Tools\msix-test`, `rc-client\RustControll-fast.exe` and `rc-admin2\rustdesk.exe` were deleted. `--uninstall` exits with code 1 because RustDesk's uninstaller ends its own process; that is normal.
- Defender exclusions (user approved): `D:\VS Code\RustControll\target`, `D:\Dev\toolshed\cargo\registry` and `...\git`.
- Disk clean-up (2 Dec 2026, user approved): deleted `target\release`, vcpkg `downloads`/`buildtrees`/`packages` (kept `installed`), and the old test copies `rc-update-test`, `rc-admin`, `msix-test`, `sciter`, `rc-client\rustdesk.exe`. D: went from 6.6 to 24.7 GB free. Still large: `tools\slint-snapshot\target` (7.3 GB, kept by choice) and the shared `D:\Dev\toolshed` (left alone by choice). The next Full release build starts from scratch.

### Docs audit (1 Dec 2026)

- ✅ `README.md` rewritten around the real app: features tested live, built but not tested, not built; build, test, release; where things are. The prototype moved to its own section. Local README = GitHub's README (same file).
- ✅ This handover: new "Current state" and "Plan" sections; stale lines corrected (icons, vcpkg, Sciter fallback, chat, R2 open items, "Open the folder", VERSION, website placeholders, logo, machine facts, old prototype plan removed).
- ✅ New `CLAUDE.md`: points to this file and `AGENTS.md` (upstream, left unchanged) and lists our own rules.
- ✅ `tools/live-test/README.md` now describes the real admin app and the admin-first start order.
- ✅ Roadmap corrected and republished (version 18): icons ticked, exe name split out; Restart split from Reconnect (not live-tested); monitors, copy and paste, and a first branded release added as open tasks.
- ✅ GitHub repo website link changed to https://rust.controll.co.za (2 Dec 2026, after the site went live).
- ✅ GitHub repo description is now "RustControll: remote support by Controll IT Services (fork of RustDesk)" and the website link is https://controll.co.za (2 Dec 2026).
- ✅ Server setup details (IP address, hosting panel, firewall) were removed from this file and from its git history (2 Dec 2026). The old commits were rewritten and force-pushed, and tag v0.5.1 moved to its rewritten commit. The removed notes are saved privately at `D:\Tools\rc-server-notes.md`. GitHub may still serve the old commits by their exact old IDs until it cleans them up.

**How to make a release (manual, Actions are off)**
- Rebuild `tools/release-sign` first (`cargo build --release` in that folder): an old copy named the files `RustControll-<ver>.exe`, which the installer does not recognise.
1. Bump `VERSION` in `src/rustcontroll.rs`. Build the client (`cargo build --release --features slint`) and copy `target\release\rustdesk.exe` to `RustControll.exe`. Then build the admin (`--features admin`) and copy it to `RustControllAdmin.exe`.
2. Since 0.6.1 the admin app ships only as a setup (user's choice, 4 Dec 2026): `pwsh tools/make-admin-setup.ps1 -Exe <dir>\RustControllAdmin.exe -Version <version> -Out <dir>` makes `RustControllAdmin-Setup.exe` (NSIS from `D:\Dev\toolshed\nsis`).
3. `tools\release-sign\target\release\release-sign.exe sign D:\Tools\rc-signing\update-key.secret <version> <client.exe> <dir>\RustControllAdmin-Setup.exe <dir>\signed "<notes>"` (the admin entry in `update.json` takes the given file's name). Then `tools/make-msix.ps1 -Exe <client.exe> -Version <version> -Out <dir>\signed`.
4. Create a GitHub release tagged `v<version>` (`gh release create --repo vincentrathbone-web/RustControll`; plain `gh` picks the upstream repo) and upload the five files from `<dir>\signed`: `RustControll.exe`, `RustControllAdmin-Setup.exe`, the MSIX, `update.json`, `update.json.sig`. Then deploy the website if its download names changed.

**Machine facts (30 Nov 2026)**
- ℹ️ The local vcpkg build was started without `VCPKG_DEFAULT_HOST_TRIPLET=x64-windows-static` (CI sets it), so some libraries are also built for `x64-windows`. Slower, but harmless.
- Installed: Rust 1.100, rustup 1.29, VS Build Tools 2022, LLVM 15.0.6, vcpkg. gh is signed in as `vincentrathbone-web`.
- 38 GB free on D: before the vcpkg build.
- RustDesk reference clone: `D:\VS Code\rustdesk-upstream`.
- No Python, ImageMagick or poppler. Headless Edge renders PDF/PNG. The root `.gitignore` ignores `*png`/`*svg`, so new images need `git add -f`.

**Known prototype limits** (prototype only; the Rust app saves CSV to Downloads):
- Dialogs close on Escape and focus their first field, but don't trap Tab focus inside.
- Fonts load from Google Fonts, so tests need internet. If they run offline, the screenshot baselines may differ.
- Screenshot baselines are Windows-only (`-win32.png`).

**Prototype issues**
- **Fixed: browserslist error.** `D:\VS Code\package.json` (a parent folder) has a WordPress browserslist config, which broke Vite's Babel step. Fixed by adding our own `browserslist` field to `package.json`. Keep that field.
- **esbuild install script.** npm 11 warns that esbuild's install script is not approved. Builds work anyway, because the platform binary comes from an optional package.
