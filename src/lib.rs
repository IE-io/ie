pub mod commands;
pub mod error;
pub mod model;
pub mod security;
pub mod storage;

use std::path::Path;
use std::sync::{Arc, Mutex};

use error::CoreResult;
use model::{BrowserSnapshot, BrowserState, DEFAULT_SEARCH_ENGINE, Settings, Tab};
use storage::Store;

#[derive(Clone)]
pub struct BrowserCore {
    pub store: Arc<Mutex<Store>>,
    pub state: Arc<Mutex<BrowserState>>,
}

impl BrowserCore {
    pub fn open(data_dir: impl AsRef<Path>) -> CoreResult<Self> {
        let store = Store::open(data_dir)?;
        let mut settings = store.settings()?;
        if settings.search_engine == "https://www.google.com/search?q=" {
            settings.search_engine = DEFAULT_SEARCH_ENGINE.into();
            store.save_settings(&settings)?;
        }
        let session = if settings.restore_session {
            store.load_session()?
        } else {
            None
        };
        let mut state = BrowserState::default();
        if let Some(session) = session {
            state.tabs = session.tabs;
            state.active_tab_id = session
                .active_tab_id
                .filter(|id| state.tabs.iter().any(|tab| tab.id == *id));
        }
        if state.tabs.is_empty() {
            let tab = Tab::new("about:blank")?;
            state.active_tab_id = Some(tab.id);
            state.tabs.push(tab);
        }
        let core = Self {
            store: Arc::new(Mutex::new(store)),
            state: Arc::new(Mutex::new(state)),
        };
        core.save_session()?;
        Ok(core)
    }

    pub fn settings(&self) -> CoreResult<Settings> {
        Ok(self.store.lock()?.settings()?)
    }
    pub fn save_session(&self) -> CoreResult<()> {
        let snapshot = self.snapshot()?;
        self.store
            .lock()?
            .save_session(&snapshot.tabs, snapshot.active_tab_id)
    }
    pub fn snapshot(&self) -> CoreResult<BrowserSnapshot> {
        let state = self.state.lock()?;
        Ok(BrowserSnapshot {
            tabs: state.tabs.clone(),
            active_tab_id: state.active_tab_id,
        })
    }
}
