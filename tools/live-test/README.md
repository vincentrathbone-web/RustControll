# Live test on one PC

Tests the real client and admin apps against our server, with no second PC.

1. Build the client: `cargo build --profile release-fast --features slint`, then copy `target\release-fast\rustdesk.exe` to `D:\Tools\rc-client\RustControll.exe`.
2. Build the admin: `cargo build --profile release-fast --features admin`, then copy `target\release-fast\rustdesk.exe` to `D:\Tools\rc-admin2\RustControllAdmin.exe`.
3. Start the **admin first**: `D:\Tools\rc-admin2\RustControllAdmin.exe`. Then start the client: `D:\Tools\rc-client\RustControll.exe`.
   - On one PC both copies share one ID, and whichever starts last answers the call. If the admin starts last it answers itself and the session times out (os error 10053).
4. In the admin's Devices window, add the client's ID (once), then double-click its tile.
5. A new `RustControll.exe --cm` process opens the client's Accept window. Click Accept; the admin's session window shows the screen.
   - `capwin.ps1 -ProcId <pid> -Out x.png` captures **only that window** (PrintWindow), never the rest of the screen.
   - `uia.ps1 -ProcId <pid> -List` lists its controls. `uia.ps1 -ProcId <pid> -Name Accept` clicks one, using Windows UI Automation (Slint exposes its accessibility tree). `-Value` types into a text box; `-Nth` picks the 2nd, 3rd, … control with the same name. In the Files window a row's plain action selects or unselects it (like Ctrl+click, so several rows can be picked), and `-Expand` opens a folder row.
   - Files window alone: close every admin window, start the client, wait about 20 s, then run `RustControllAdmin.exe --file-transfer <id>` (otherwise the admin answers its own call). Test in a throw-away folder such as `D:\Tools\ft-test`.
6. The session may ask "Insecure connection… Continue anyway?" on one PC (the shared ID makes the server's stored key mismatch). That should not happen on real customer PCs.

Notes:
- The "remote screen" is your own desktop. Don't save or commit captures of the admin's session window.
- Don't test mouse, keyboard or Restart this way: they act on this PC itself. Use a second PC or VM.
- The old `admin-test` feature (stock Sciter admin + `sciter.dll`, in `D:\Tools\rc-admin\`) is no longer needed.

## Installed copy (service)

- Press "Install on this PC" on the client's Home (one admin prompt). The service starts, and the installed window opens by itself after about 30 s.
- Before connecting, close the admin's Devices window and wait about 20 s. Then connect with `RustControllAdmin.exe --connect <id>`, so the service answers, not the admin.
- If the session asks "Insecure connection… Continue anyway?", answer within 30 s, or the service drops the login.
- The service's log is in `C:\Windows\ServiceProfiles\LocalService\AppData\Roaming\RustControll\log\server\`. Reading it needs admin.
- Uninstall: `"C:\Program Files\RustControll\RustControll.exe" --uninstall` (one admin prompt). It leaves the `SoftwareSASGeneration` policy set to 1 (RustDesk's installer never removes it).
