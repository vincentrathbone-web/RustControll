//! Renders RustControll Slint screens to PNG files without opening a window (software renderer).
//! Usage (from this folder): cargo run -- ../../docs/screens/slint-client-home.png
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel, PremultipliedRgbaColor, TargetPixel};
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
    fn from_rgb(r: u8, g: u8, b: u8) -> Self { Px([r, g, b]) }
}
struct P(Rc<MinimalSoftwareWindow>);
impl slint::platform::Platform for P {
    fn create_window_adapter(&self) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> { Ok(self.0.clone()) }
}
fn main() {
    let _ = Rgb565Pixel::default();
    let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(P(win.clone()))).unwrap();
    let (w, h) = (420u32, 600u32);
    win.set_size(slint::PhysicalSize::new(w, h));
    let ui = ClientHome::new().unwrap();
    ui.set_device_id("184 302 557".into());
    ui.set_one_time_code("k7m2qp".into());
    ui.set_status(1);
    ui.set_version("1.4.4".into());
    ui.show().unwrap();
    let mut buf = vec![Px::default(); (w * h) as usize];
    win.draw_if_needed(|r| { r.render(&mut buf, w as usize); });
    let out = std::env::args().nth(1).unwrap();
    let f = std::fs::File::create(out).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    e.set_color(png::ColorType::Rgb);
    let mut wr = e.write_header().unwrap();
    let bytes: Vec<u8> = buf.iter().flat_map(|p| p.0).collect();
    wr.write_image_data(&bytes).unwrap();
}
