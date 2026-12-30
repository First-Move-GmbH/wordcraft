//! What the sealed Snoopi build does differently (SNOOPI.md): nothing is kept in the browser,
//! nothing opens a window, and the editor runs only inside its host page.

use std::cell::Cell;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use craft::settings::{Location, OpenOptions, Probe, SettingsFiles, SettingsStore, SharedSettings};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;
use wordcraft_ui_egui::prefs::Prefs;

/// Blocks `window.open` for every caller (the app, eframe and the framework all open links with
/// it; `null` is what a blocked popup answers), and without a host shows a notice instead of the
/// editor. Returns whether to start the app.
pub fn seal(hosted: bool, document: &web_sys::Document) -> bool {
    let blocked = Closure::<dyn Fn() -> JsValue>::new(|| JsValue::NULL).into_js_value();
    let sealed = web_sys::window().is_some_and(|w| js_sys::Reflect::set(&w, &"open".into(), blocked.unchecked_ref()).unwrap_or(false));
    if !sealed {
        log::error!("couldn't block window.open");
    }
    if (!hosted || !sealed)
        && let Some(notice) = document.get_element_by_id(super::web::LOADING_ID)
    {
        notice.set_text_content(Some("Dieser Editor kann nur innerhalb von Snoopi verwendet werden."));
    }
    hosted && sealed
}

/// Hears `wordcraft:request-save` from the same-origin parent (the host's own Save button). The
/// flag it returns is set for each request; the next frame saves as File › Save does, which posts
/// `wordcraft:save`.
pub fn listen_for_save_requests(ctx: egui::Context) -> Rc<Cell<bool>> {
    let requested = Rc::new(Cell::new(false));
    let Some(window) = web_sys::window() else { return requested };
    let Some(parent) = window.parent().ok().flatten() else { return requested };
    let Ok(origin) = window.location().origin() else { return requested };
    let flag = requested.clone();
    let listener = Closure::<dyn Fn(web_sys::MessageEvent)>::new(move |event: web_sys::MessageEvent| {
        // The same check as `craft-web-host` makes for `open`: this origin, and the parent itself.
        if event.origin() != origin || !event.source().is_some_and(|sender| js_sys::Object::is(&sender, &parent)) {
            return;
        }
        let kind = js_sys::Reflect::get(&event.data(), &"type".into()).ok().and_then(|kind| kind.as_string());
        if kind.as_deref() == Some("wordcraft:request-save") {
            flag.set(true);
            ctx.request_repaint();
        }
    })
    .into_js_value();
    if let Err(e) = window.add_event_listener_with_callback("message", listener.unchecked_ref()) {
        log::error!("couldn't listen for save requests: {e:?}");
    }
    requested
}

/// Posts `{type: kind, key: value}` to the same-origin parent.
pub fn post_to_parent(kind: &str, key: &str, value: bool) {
    let Some(window) = web_sys::window() else { return };
    let message = js_sys::Object::new();
    let filled =
        js_sys::Reflect::set(&message, &"type".into(), &kind.into()).is_ok() && js_sys::Reflect::set(&message, &key.into(), &value.into()).is_ok();
    let sent = match (filled, window.parent(), window.location().origin()) {
        (true, Ok(Some(parent)), Ok(origin)) => parent.post_message(&message, &origin).is_ok(),
        _ => false,
    };
    if !sent {
        log::warn!("couldn't post {kind} to the host");
    }
}

/// F6 and Shift+F6 leave the editor, which otherwise keeps the keyboard (it takes Tab itself):
/// the host is told which way to go and the focus is let go. WordCraft has no F6 of its own.
pub fn leave_on_f6() {
    let Some(window) = web_sys::window() else { return };
    let listener = Closure::<dyn Fn(web_sys::KeyboardEvent)>::new(|event: web_sys::KeyboardEvent| {
        if event.key() != "F6" || event.ctrl_key() || event.alt_key() || event.meta_key() {
            return;
        }
        event.prevent_default();
        event.stop_propagation();
        if let Some(focused) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.active_element())
            && let Ok(focused) = focused.dyn_into::<web_sys::HtmlElement>()
            && let Err(e) = focused.blur()
        {
            log::warn!("couldn't release the focus: {e:?}");
        }
        post_to_parent("wordcraft:focus-out", "backwards", event.shift_key());
    })
    .into_js_value();
    // Capture: before eframe's own listeners see the key.
    if let Err(e) = window.add_event_listener_with_callback_and_bool("keydown", listener.unchecked_ref(), true) {
        log::error!("couldn't listen for F6: {e:?}");
    }
}

/// Settings that last as long as the page: there is no file to read or write.
struct NoFiles;

impl SettingsFiles for NoFiles {
    fn read_bytes(&self, _: &Path) -> io::Result<Option<Vec<u8>>> {
        Ok(None)
    }
    fn write(&self, _: &Path, _: &str) -> io::Result<()> {
        Ok(())
    }
    fn move_aside(&self, path: &Path) -> io::Result<PathBuf> {
        Ok(path.to_path_buf())
    }
    fn write_backup(&self, _: &Path, _: &str) -> io::Result<()> {
        Ok(())
    }
    fn check_writable(&self, _: &Path) -> io::Result<()> {
        Ok(())
    }
}

/// The settings, in memory, with the interface in German until the user picks another language.
pub fn settings() -> (SharedSettings<Prefs>, craft::settings::LoadReport) {
    // Written out in full: `OpenOptions::new` would build the browser storage backend and link it in.
    let options = OpenOptions {
        location: Location::Dir("wordcraft".into()),
        legacy: Vec::new(),
        debounce: Duration::ZERO,
        probe: Probe::default(),
        files: Arc::new(NoFiles),
    };
    let (mut store, report) = SettingsStore::<Prefs>::open_with(options);
    store.update(|prefs| prefs.language = "de".into());
    (SharedSettings::new(store), report)
}

/// The Normal template, in memory.
#[derive(Default)]
pub struct MemoryNormal(Mutex<Option<Vec<u8>>>);

impl wordcraft_engine::normal_template::NormalStore for MemoryNormal {
    fn load(&self) -> Result<Option<Vec<u8>>, String> {
        Ok(self.0.lock().unwrap_or_else(PoisonError::into_inner).clone())
    }
    fn save(&self, bytes: &[u8]) -> Result<(), String> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(bytes.to_vec());
        Ok(())
    }
    fn reset(&self) -> Result<(), String> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
        Ok(())
    }
}
