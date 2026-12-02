//! Renders RustControll Slint screens to PNG files without opening a window (software renderer).
//! Usage (from this folder): cargo run -- <out-dir>
//! Writes slint-client-home.png, slint-client-accept.png, slint-client-connected.png.

use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType, TargetPixel,
};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;
slint::include_modules!();

#[derive(Clone, Copy, Default)]
struct Px([u8; 3]);
impl TargetPixel for Px {
    fn blend(&mut self, c: PremultipliedRgbaColor) {
        let a = 255 - c.alpha as u16;
        self.0[0] = (self.0[0] as u16 * a / 255) as u8 + c.red;
        self.0[1] = (self.0[1] as u16 * a / 255) as u8 + c.green;
        self.0[2] = (self.0[2] as u16 * a / 255) as u8 + c.blue;
    }
    fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Px([r, g, b])
    }
}

struct P(Rc<MinimalSoftwareWindow>);
impl slint::platform::Platform for P {
    fn create_window_adapter(
        &self,
    ) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

const W: u32 = 420;
const H: u32 = 640;

fn save(win: &MinimalSoftwareWindow, path: &std::path::Path) {
    save_sized(win, path, W, H);
}

fn save_sized(win: &MinimalSoftwareWindow, path: &std::path::Path, w: u32, h: u32) {
    win.set_size(slint::PhysicalSize::new(w, h));
    win.request_redraw();
    let mut buf = vec![Px::default(); (w * h) as usize];
    win.draw_if_needed(|r| {
        r.render(&mut buf, w as usize);
    });
    let f = std::fs::File::create(path).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    e.set_color(png::ColorType::Rgb);
    let mut wr = e.write_header().unwrap();
    let bytes: Vec<u8> = buf.iter().flat_map(|p| p.0).collect();
    wr.write_image_data(&bytes).unwrap();
    println!("wrote {}", path.display());
}

/// A drawn stand-in for a customer's wallpaper (sky gradient + hills), tinted per device.
fn fake_wallpaper(tint: u32) -> slint::Image {
    let (w, h) = (320u32, 180u32);
    let (tr, tg, tb) = ((tint >> 16) as f32, ((tint >> 8) & 255) as f32, (tint & 255) as f32);
    let mut px = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w, h);
    for (i, p) in px.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = ((i as u32 % w) as f32, (i as u32 / w) as f32);
        let hill = 120.0 + 25.0 * ((x / 40.0).sin() + (x / 17.0).cos() * 0.4);
        let t = y / h as f32;
        let (r, g, b) = if y > hill {
            (tr * 0.35, tg * 0.45 + 30.0, tb * 0.35)
        } else {
            (tr * (1.0 - t) + 255.0 * t * 0.6, tg * (1.0 - t) + 220.0 * t * 0.6, tb * (1.0 - t) + 200.0 * t * 0.6)
        };
        *p = slint::Rgba8Pixel { r: r.min(255.0) as u8, g: g.min(255.0) as u8, b: b.min(255.0) as u8, a: 255 };
    }
    slint::Image::from_rgba8(px)
}

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("out dir"));
    let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(P(win.clone()))).unwrap();
    win.set_size(slint::PhysicalSize::new(W, H));

    let home = ClientHome::new().unwrap();
    home.set_device_id("184 302 557".into());
    home.set_one_time_code("k7m2qp".into());
    home.set_status(1);
    home.set_version("1.4.4".into());
    home.set_can_install(true);
    home.show().unwrap();
    save(&win, &out.join("slint-client-home.png"));
    home.set_show_credits(true);
    save(&win, &out.join("slint-client-credits.png"));
    home.set_show_credits(false);
    home.set_phone("021 555 0100".into());
    home.set_show_help(true);
    save(&win, &out.join("slint-client-help.png"));
    home.set_show_help(false);
    home.set_can_install(false);
    home.set_installed(true);
    home.set_update_version("0.6.0".into());
    home.set_update_status("Version 0.6.0 is ready to install.".into());
    save(&win, &out.join("slint-client-update.png"));
    home.hide().unwrap();
    drop(home);

    let conn = ClientConnection::new().unwrap();
    conn.set_peer_name("Vincent".into());
    conn.set_who_initial("V".into());
    conn.set_peer_id("901 234 567".into());
    conn.set_perm_file(false);
    conn.show().unwrap();
    save(&win, &out.join("slint-client-accept.png"));

    conn.set_state(ConnState::Connected);
    conn.set_elapsed("12:04".into());
    conn.set_messages(ModelRc::new(VecModel::from(vec![
        ChatMsg { mine: false, text: "Hi, I'm connecting now to fix Outlook.".into() },
        ChatMsg { mine: true, text: "Thanks! It keeps asking for my password.".into() },
    ])));
    save(&win, &out.join("slint-client-connected.png"));
    conn.hide().unwrap();
    drop(conn);

    // ---------- Admin: Devices (the prototype's example data) ----------
    let tile = |id: &str, name: &str, sub: &str, online: bool, tint: u32| DeviceTile {
        id: id.into(),
        id_text: format!("{} {} {}", &id[0..3], &id[3..6], &id[6..9]).into(),
        name: name.into(),
        subtitle: sub.into(),
        online,
        initial: name[0..1].into(),
        tint: slint::Color::from_rgb_u8((tint >> 16) as u8, (tint >> 8) as u8, tint as u8),
        wallpaper: if online { fake_wallpaper(tint) } else { Default::default() },
        has_wallpaper: online,
    };
    let group = |name: &str, devices: Vec<DeviceTile>| CustomerGroup {
        name: name.into(),
        devices: ModelRc::new(VecModel::from(devices)),
    };
    let groups = vec![
        group("Bayview Accounting", vec![
            tile("846203719", "BOOKKEEPER-PC", "Lenovo ThinkCentre M70q Gen 4", false, 0x3a3f4b),
            tile("958340176", "PARTNER-LT", "Microsoft Surface Laptop 5", false, 0xb59a90),
        ]),
        group("Harbor Logistics", vec![
            tile("520374681", "DISPATCH-01", "HP EliteDesk 800 G6", true, 0x2c3e6b),
            tile("735106228", "MANAGER-LT", "Dell Latitude 5440", true, 0xe0a85a),
            tile("611829045", "WAREHOUSE-TAB", "Microsoft Surface Go 3", false, 0x3a3f4b),
        ]),
        group("Smith Dental", vec![
            tile("184302557", "RECEPTION-PC", "Dell OptiPlex 7010", true, 0xe08a6a),
            tile("209447813", "DR-SMITH-LAPTOP", "Lenovo ThinkPad T14", true, 0x2c3e6b),
            tile("377120964", "XRAY-ROOM", "HP ProDesk 400 G7", true, 0x7fb5d0),
            tile("468593021", "BACK-OFFICE", "Connect once to fill in details", false, 0x8fa898),
        ]),
    ];
    let customers = vec![
        CustomerItem { id: "".into(), name: "All devices".into(), count: 9 },
        CustomerItem { id: "c1".into(), name: "Bayview Accounting".into(), count: 2 },
        CustomerItem { id: "c2".into(), name: "Harbor Logistics".into(), count: 3 },
        CustomerItem { id: "c3".into(), name: "Smith Dental".into(), count: 4 },
    ];
    let admin = AdminDevices::new().unwrap();
    admin.set_server("vmcloud1.controll.co.za".into());
    admin.set_server_status(1);
    admin.set_device_count(9);
    admin.set_online_count(5);
    admin.set_customers(ModelRc::new(VecModel::from(customers)));
    admin.set_groups(ModelRc::new(VecModel::from(groups)));
    admin.set_customer_names(ModelRc::new(VecModel::from(vec![
        slint::SharedString::from("Bayview Accounting"),
        "Harbor Logistics".into(),
        "Smith Dental".into(),
    ])));
    admin.show().unwrap();
    save_sized(&win, &out.join("slint-admin-devices.png"), 1280, 800);

    admin.set_show_add(true);
    admin.set_add_id("209 447 813".into());
    admin.set_add_error("Already in your list as DR-SMITH-LAPTOP.".into());
    save_sized(&win, &out.join("slint-admin-add-device.png"), 1280, 800);

    admin.set_show_add(false);
    admin.set_detail(DeviceDetail {
        id: "184302557".into(),
        id_text: "184 302 557".into(),
        name: "RECEPTION-PC".into(),
        customer: "Smith Dental".into(),
        online: true,
        wallpaper: fake_wallpaper(0xe08a6a),
        has_wallpaper: true,
        has_info: true,
        os: "Windows 11 Pro 23H2".into(),
        brand: "Dell".into(),
        model: "OptiPlex 7010".into(),
        hostname: "RECEPTION-PC".into(),
        username: "reception".into(),
        client_version: "1.5.3".into(),
        updated: "Mon 1 Dec 2026, 09:12".into(),
    });
    let srow = |date: &str, start: &str, end: &str, dur: &str, note: &str| SessionRow {
        id: format!("s{start}").into(),
        date: date.into(),
        start: start.into(),
        end: end.into(),
        duration: dur.into(),
        note: note.into(),
    };
    admin.set_history(ModelRc::new(VecModel::from(vec![
        srow("Mon 1 Dec 2026", "09:12", "09:40", "28 min", "Outlook kept asking for the password; re-added the account."),
        srow("Thu 27 Nov 2026", "14:03", "15:10", "1 h 7 min", "Printer driver update"),
        srow("Tue 18 Nov 2026", "08:30", "08:41", "11 min", ""),
    ])));
    admin.set_month_summary("December 2026: 1 session · 28 min".into());
    admin.set_show_details(true);
    save_sized(&win, &out.join("slint-admin-details.png"), 1280, 800);
    admin.set_export_customers(ModelRc::new(VecModel::from(vec![
        slint::SharedString::from("Smith Dental"),
        "All customers".into(),
    ])));
    admin.set_export_summary("3 sessions on 2 devices · 1 h 46 min".into());
    admin.set_export_ok(true);
    admin.set_export_done("Saved sessions-Smith-Dental-2026-12-01-to-2026-12-31.csv to your Downloads folder.".into());
    admin.set_show_export(true);
    save_sized(&win, &out.join("slint-admin-export.png"), 1280, 800);
    admin.set_show_export(false);
    admin.set_show_details(false);
    admin.set_version("0.5.0".into());
    admin.set_update_version("0.6.0".into());
    admin.set_update_status("Version 0.6.0 is ready. Your sessions will close while it installs.".into());
    admin.set_show_about(true);
    save_sized(&win, &out.join("slint-admin-about.png"), 1280, 800);
    admin.set_show_about(false);

    admin.set_show_add(false);
    admin.set_groups(ModelRc::new(VecModel::<CustomerGroup>::default()));
    admin.set_customers(ModelRc::new(VecModel::from(vec![CustomerItem {
        id: "".into(),
        name: "All devices".into(),
        count: 0,
    }])));
    admin.set_device_count(0);
    admin.set_online_count(0);
    save_sized(&win, &out.join("slint-admin-empty.png"), 1280, 800);
    admin.hide().unwrap();
    drop(admin);

    // ---------- Admin: remote session (a drawn stand-in for the customer's screen) ----------
    let (rw, rh) = (1600u32, 900u32);
    let mut px = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(rw, rh);
    for (i, p) in px.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i as u32 % rw, i as u32 / rw);
        let task = y > rh - 48;
        let window = (200..1100).contains(&x) && (120..640).contains(&y);
        let bar = window && y < 160;
        let (r, g, b) = if task {
            (32, 32, 36)
        } else if bar {
            (240, 240, 244)
        } else if window {
            (255, 255, 255)
        } else {
            (20 + (x * 40 / rw) as u8, 90 + (y * 60 / rh) as u8, 160)
        };
        *p = slint::Rgba8Pixel { r, g, b, a: 255 };
    }
    let sess = AdminSession::new().unwrap();
    sess.set_peer_name("RECEPTION-PC".into());
    sess.set_peer_id_text("184 302 557".into());
    sess.set_quality("Direct · 30 fps".into());
    sess.set_remote_w(rw as i32);
    sess.set_remote_h(rh as i32);
    sess.set_frame(slint::Image::from_rgba8(px));
    sess.set_status_title("".into());
    sess.show().unwrap();
    save_sized(&win, &out.join("slint-admin-session.png"), 1280, 800);

    sess.set_status_title("Waiting for the customer".into());
    sess.set_status_text("Ask them to press Accept on their screen.".into());
    save_sized(&win, &out.join("slint-admin-session-waiting.png"), 1280, 800);

    sess.set_status_title("".into());
    sess.set_show_chat(true);
    sess.set_messages(ModelRc::new(VecModel::from(vec![
        ChatMsg { mine: true, text: "Hi, I'm connecting now to fix Outlook.".into() },
        ChatMsg { mine: false, text: "Thanks! It keeps asking for my password.".into() },
    ])));
    save_sized(&win, &out.join("slint-admin-session-chat.png"), 1280, 800);
    sess.set_show_chat(false);
    sess.set_show_restart(true);
    save_sized(&win, &out.join("slint-admin-session-restart.png"), 1280, 800);
    sess.hide().unwrap();
    drop(sess);

    // ---------- Admin: file transfer ----------
    let row = |name: &str, dir: bool, size: &str, time: &str| FileRow {
        selected: name == "OutlookFix.reg",
        name: name.into(),
        is_dir: dir,
        size_text: size.into(),
        time_text: time.into(),
    };
    let files = AdminFiles::new().unwrap();
    files.set_peer_name("RECEPTION-PC".into());
    files.set_peer_id_text("184 302 557".into());
    files.set_status_title("".into());
    files.set_local_path("C:\\Users\\Vincent\\Downloads".into());
    files.set_local_rows(ModelRc::new(VecModel::from(vec![
        row("Drivers", true, "", "2026-11-28 09:12"),
        row("Tools", true, "", "2026-11-30 16:40"),
        row("OutlookFix.reg", false, "2.1 KB", "2026-12-01 08:03"),
        row("printer-setup.exe", false, "48 MB", "2026-11-29 11:25"),
    ])));
    files.set_local_count(1);
    files.set_remote_path("C:\\Users\\Reception".into());
    files.set_remote_rows(ModelRc::new(VecModel::from(vec![
        row("Desktop", true, "", "2026-12-01 07:55"),
        row("Documents", true, "", "2026-11-30 17:02"),
        row("Downloads", true, "", "2026-11-27 10:44"),
        row("scan-0042.pdf", false, "1.3 MB", "2026-12-01 07:58"),
    ])));
    files.set_jobs(ModelRc::new(VecModel::from(vec![
        JobRow { id: 2, name: "printer-setup.exe".into(), direction: "To customer".into(), progress: 0.42, status: "42%".into(), finished: false },
        JobRow { id: 1, name: "scan-0042.pdf".into(), direction: "To this PC".into(), progress: 1.0, status: "Done".into(), finished: true },
    ])));
    files.show().unwrap();
    save_sized(&win, &out.join("slint-admin-files.png"), 1200, 760);
    files.set_replace_name("C:\\Users\\Reception\\Desktop\\OutlookFix.reg".into());
    files.set_show_replace(true);
    save_sized(&win, &out.join("slint-admin-files-replace.png"), 1200, 760);
}
