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
const H: u32 = 600;

fn save(win: &MinimalSoftwareWindow, path: &std::path::Path) {
    win.request_redraw();
    let mut buf = vec![Px::default(); (W * H) as usize];
    win.draw_if_needed(|r| {
        r.render(&mut buf, W as usize);
    });
    let f = std::fs::File::create(path).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), W, H);
    e.set_color(png::ColorType::Rgb);
    let mut wr = e.write_header().unwrap();
    let bytes: Vec<u8> = buf.iter().flat_map(|p| p.0).collect();
    wr.write_image_data(&bytes).unwrap();
    println!("wrote {}", path.display());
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
    home.show().unwrap();
    save(&win, &out.join("slint-client-home.png"));
    home.set_show_credits(true);
    save(&win, &out.join("slint-client-credits.png"));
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
}
