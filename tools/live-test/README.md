# Live test on one PC

Tests the real client and admin apps against our server, with no second PC.

1. Build the client: `cargo build --release --features slint`, then copy `target\release\rustdesk.exe` to `D:\Tools\rc-client\`.
2. Build the admin: `cargo build --release --features admin`, then copy `target\release\rustdesk.exe` to `D:\Tools\rc-admin2\`.
3. Start the **admin first**: `D:\Tools\rc-admin2\rustdesk.exe`. Then start the client: `D:\Tools\rc-client\rustdesk.exe`.
   - On one PC both copies share one ID, and whichever starts last answers the call. If the admin starts last it answers itself and the session times out (os error 10053).
4. In the admin's Devices window, add the client's ID (once), then double-click its tile.
5. A new `rustdesk.exe --cm` process opens the client's Accept window. Click Accept; the admin's session window shows the screen.
   - `capwin.ps1 -ProcId <pid> -Out x.png` captures **only that window** (PrintWindow), never the rest of the screen.
   - `uia.ps1 -ProcId <pid> -List` lists its controls. `uia.ps1 -ProcId <pid> -Name Accept` clicks one, using Windows UI Automation (Slint exposes its accessibility tree). `-Value` types into a text box; `-Nth` picks the 2nd, 3rd, … control with the same name.
6. The session may ask "Insecure connection… Continue anyway?" on one PC (the shared ID makes the server's stored key mismatch). That should not happen on real customer PCs.

Notes:
- The "remote screen" is your own desktop. Don't save or commit captures of the admin's session window.
- Don't test mouse, keyboard or Restart this way: they act on this PC itself. Use a second PC or VM.
- The old `admin-test` feature (stock Sciter admin + `sciter.dll`, in `D:\Tools\rc-admin\`) is no longer needed.
