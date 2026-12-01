//! Admin app: the Devices window (customers, device tiles, Add device, online dots).
//! Double-clicking a tile starts a remote session in its own process (`--connect <id>`).

use super::{format_id, initial, AdminDevices, CustomerGroup, CustomerItem, DeviceTile};
use crate::admin_store::{Device, Store};
use hbb_common::{log, tokio};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{
    cell::RefCell,
    collections::HashSet,
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};

const TINTS: [u32; 6] = [0x2c3e6b, 0xe08a6a, 0x7fb5d0, 0x8fa898, 0xe0a85a, 0x3a3f4b];

/// Stable tile colour for a device ID.
pub fn tint_index(id: &str) -> usize {
    id.bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % TINTS.len()
}

fn subtitle(d: &Device) -> String {
    let parts: Vec<&str> = [d.brand.as_deref(), d.model.as_deref()]
        .into_iter()
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .collect();
    if parts.is_empty() {
        "Connect once to fill in details".to_owned()
    } else {
        parts.join(" ")
    }
}

fn tile(d: &Device, online: &HashSet<String>) -> DeviceTile {
    let name = d.display_name();
    let t = TINTS[tint_index(&d.id)];
    DeviceTile {
        id: d.id.clone().into(),
        id_text: format_id(&d.id).into(),
        initial: initial(&name).into(),
        name: name.into(),
        subtitle: subtitle(d).into(),
        online: online.contains(&d.id),
        tint: slint::Color::from_rgb_u8((t >> 16) as u8, (t >> 8) as u8, t as u8),
    }
}

struct State {
    store: Store,
    online: HashSet<String>,
}

fn refresh(w: &AdminDevices, st: &State) {
    let all = st.store.devices(None);
    let customers = st.store.customers();
    let selected = w.get_selected_customer().to_string();

    let mut items = vec![CustomerItem {
        id: "".into(),
        name: "All devices".into(),
        count: all.len() as i32,
    }];
    let mut groups = Vec::new();
    for c in &customers {
        let devs: Vec<&Device> = all.iter().filter(|d| d.customer_id == c.id).collect();
        items.push(CustomerItem {
            id: c.id.clone().into(),
            name: c.name.clone().into(),
            count: devs.len() as i32,
        });
        if devs.is_empty() || (!selected.is_empty() && selected != c.id) {
            continue;
        }
        let tiles: Vec<DeviceTile> = devs.iter().map(|d| tile(d, &st.online)).collect();
        groups.push(CustomerGroup {
            name: c.name.clone().into(),
            devices: ModelRc::new(VecModel::from(tiles)),
        });
    }
    w.set_customers(ModelRc::new(VecModel::from(items)));
    w.set_groups(ModelRc::new(VecModel::from(groups)));
    w.set_customer_names(ModelRc::new(VecModel::from(
        customers
            .iter()
            .map(|c| SharedString::from(c.name.as_str()))
            .collect::<Vec<_>>(),
    )));
    w.set_device_count(all.len() as i32);
    w.set_online_count(all.iter().filter(|d| st.online.contains(&d.id)).count() as i32);
}

/// Asks our server every 30 s which devices are online; results land in `latest`.
fn start_online_poll(ids: Arc<Mutex<Vec<String>>>, latest: Arc<Mutex<Option<HashSet<String>>>>) {
    std::thread::spawn(move || online_loop(ids, latest));
}

#[tokio::main(flavor = "current_thread")]
async fn online_loop(ids: Arc<Mutex<Vec<String>>>, latest: Arc<Mutex<Option<HashSet<String>>>>) {
    loop {
        let list = ids.lock().unwrap().clone();
        if !list.is_empty() {
            let latest = latest.clone();
            crate::client::peer_online::query_online_states(list, move |onlines, _| {
                *latest.lock().unwrap() = Some(onlines.into_iter().collect());
            })
            .await;
        }
        tokio::time::sleep(Duration::from_secs(30)).await;
    }
}

pub fn run() -> Result<(), slint::PlatformError> {
    crate::ui_interface::start_option_status_sync();

    let w = AdminDevices::new()?;
    w.set_app_name(crate::common::get_app_name().into());
    w.set_server(crate::rustcontroll::ID_SERVER.into());

    let st = Rc::new(RefCell::new(State {
        store: Store::load(Store::default_path()),
        online: HashSet::new(),
    }));
    let ids = Arc::new(Mutex::new(
        st.borrow().store.devices(None).into_iter().map(|d| d.id).collect::<Vec<_>>(),
    ));
    let latest: Arc<Mutex<Option<HashSet<String>>>> = Arc::new(Mutex::new(None));
    refresh(&w, &st.borrow());

    let (weak, s) = (w.as_weak(), st.clone());
    w.on_select_customer(move |_| {
        if let Some(w) = weak.upgrade() {
            refresh(&w, &s.borrow());
        }
    });

    let weak = w.as_weak();
    w.on_open_add(move || {
        let Some(w) = weak.upgrade() else { return };
        w.set_add_id("".into());
        w.set_add_error("".into());
        w.set_show_add(true);
    });

    let weak = w.as_weak();
    w.on_add_id_edited(move |_| {
        if let Some(w) = weak.upgrade() {
            w.set_add_error("".into());
        }
    });

    let (weak, s, ids2) = (w.as_weak(), st.clone(), ids.clone());
    w.on_add_device(move |raw, idx| {
        let Some(w) = weak.upgrade() else { return };
        let mut st = s.borrow_mut();
        st.store = Store::load(Store::default_path());
        let Some(customer) = st.store.customers().get(idx.max(0) as usize).cloned() else {
            w.set_add_error("Add a customer first.".into());
            return;
        };
        match st.store.add_device(&raw, &customer.id) {
            Ok(d) => {
                ids2.lock().unwrap().push(d.id);
                w.set_show_add(false);
                refresh(&w, &st);
            }
            Err(e) => w.set_add_error(e.into()),
        }
    });

    let (weak, s) = (w.as_weak(), st.clone());
    w.on_add_customer(move |name| {
        let Some(w) = weak.upgrade() else { return };
        let mut st = s.borrow_mut();
        st.store = Store::load(Store::default_path());
        match st.store.add_customer(&name) {
            Ok(c) => {
                w.set_new_customer_error("".into());
                w.set_show_new_customer(false);
                refresh(&w, &st);
                if let Some(i) = st.store.customers().iter().position(|x| x.id == c.id) {
                    w.set_add_customer_index(i as i32);
                }
            }
            Err(e) => w.set_new_customer_error(e.into()),
        }
    });

    w.on_connect(|id| {
        if let Err(e) = crate::run_me(vec!["--connect", id.as_str()]) {
            log::error!("Could not start the session window for {id}: {e}");
        }
    });

    start_online_poll(ids, latest.clone());

    // Once a second: server status, and any new online results from the poll thread.
    let (weak, s) = (w.as_weak(), st.clone());
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, Duration::from_secs(1), move || {
        let Some(w) = weak.upgrade() else { return };
        w.set_server_status(crate::ui_interface::get_connect_status().status_num.clamp(-1, 1));
        if let Some(on) = latest.lock().unwrap().take() {
            let mut st = s.borrow_mut();
        st.store = Store::load(Store::default_path());
            st.online = on;
            refresh(&w, &st);
        }
    });

    w.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_shows_name_and_fallback_subtitle() {
        let d = Device {
            id: "184302557".into(),
            hostname: Some("RECEPTION-PC".into()),
            ..Default::default()
        };
        let on: HashSet<String> = ["184302557".to_owned()].into_iter().collect();
        let t = tile(&d, &on);
        assert_eq!(t.id_text, "184 302 557");
        assert_eq!(t.subtitle, "Connect once to fill in details");
        assert!(t.online);
        assert_eq!(tint_index("184302557"), tint_index("184302557"));
    }
}
