# Live test on one PC

Tests the client's real Accept / Connected window against our server, with no second PC.

1. Build the client: `cargo build --release --features slint`, then copy `target\release\rustdesk.exe` to `D:\Tools\rc-client\`.
2. Build the **test-only** admin copy: `cargo build --release --features slint,admin-test`, then copy `rustdesk.exe` and `sciter.dll` (sciter-sdk commit f33df07, x64; same file RustDesk's CI pins) to `D:\Tools\rc-admin\`. Rebuild the normal client afterwards. **Never ship the admin-test build.**
3. Start the client: `D:\Tools\rc-client\rustdesk.exe`.
4. Connect from the admin copy. Run it **from the repo folder**, because the stock Sciter screens load `src/ui/*` from the working folder (otherwise the window is blank):
   `Start-Process D:\Tools\rc-admin\rustdesk.exe -ArgumentList "--connect","<client id>" -WorkingDirectory "D:\VS Code\RustControll"`
5. A new `rustdesk.exe --cm` process opens the Slint Accept window.
   - `capwin.ps1 -ProcId <pid> -Out x.png` captures **only that window** (PrintWindow), never the rest of the screen.
   - `uia.ps1 -ProcId <pid> -List` lists its controls. `uia.ps1 -ProcId <pid> -Name Accept` clicks one, using Windows UI Automation (Slint exposes its accessibility tree).

Note: on one PC both copies get the same ID, and the "remote screen" is your own desktop. Don't save captures of the admin window.
