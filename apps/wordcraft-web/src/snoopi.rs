//! What the sealed Snoopi build does differently (SNOOPI.md): nothing is kept in the browser,
//! nothing opens a window, and the editor runs only inside its host page.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use craft::settings::{Location, OpenOptions, SettingsFiles, SettingsStore, SharedSettings};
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
    let options = OpenOptions::new(Location::Dir("wordcraft".into())).files(Arc::new(NoFiles));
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
