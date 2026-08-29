use crate::{
    BrowserCore,
    error::{CoreError, CoreResult},
    model::{BrowserSnapshot, Download, DownloadState, Favorite, HistoryEntry, Settings, Tab},
    security,
    storage::Store,
};
use uuid::Uuid;

fn with_tab_mut<T>(
    core: &BrowserCore,
    id: Uuid,
    mutate: impl FnOnce(&mut Tab) -> CoreResult<T>,
) -> CoreResult<T> {
    let mut state = core.state.lock()?;
    let tab = state
        .tabs
        .iter_mut()
        .find(|tab| tab.id == id)
        .ok_or_else(|| CoreError::NotFound(format!("tab {id}")))?;
    mutate(tab)
}

fn persist_and_snapshot(core: &BrowserCore) -> CoreResult<BrowserSnapshot> {
    core.save_session()?;
    core.snapshot()
}

pub fn snapshot(core: &BrowserCore) -> CoreResult<BrowserSnapshot> {
    core.snapshot()
}

pub fn create_tab(core: &BrowserCore, url: Option<&str>) -> CoreResult<BrowserSnapshot> {
    let tab = Tab::new(url.unwrap_or("about:blank"))?;
    let should_record = tab.url != "about:blank";
    let history_url = tab.url.clone();
    let history_title = tab.title.clone();
    {
        let mut state = core.state.lock()?;
        state.active_tab_id = Some(tab.id);
        state.tabs.push(tab);
    }
    if should_record {
        add_history(core, &history_url, &history_title)?;
    }
    persist_and_snapshot(core)
}

pub fn close_tab(core: &BrowserCore, id: Uuid) -> CoreResult<BrowserSnapshot> {
    {
        let mut state = core.state.lock()?;
        let index = state
            .tabs
            .iter()
            .position(|tab| tab.id == id)
            .ok_or_else(|| CoreError::NotFound(format!("tab {id}")))?;
        state.tabs.remove(index);
        if state.tabs.is_empty() {
            let tab = Tab::new("about:blank")?;
            state.active_tab_id = Some(tab.id);
            state.tabs.push(tab);
        } else if state.active_tab_id == Some(id) {
            let next_index = index.saturating_sub(1).min(state.tabs.len() - 1);
            state.active_tab_id = Some(state.tabs[next_index].id);
        }
    }
    persist_and_snapshot(core)
}

pub fn activate_tab(core: &BrowserCore, id: Uuid) -> CoreResult<BrowserSnapshot> {
    {
        let mut state = core.state.lock()?;
        if !state.tabs.iter().any(|tab| tab.id == id) {
            return Err(CoreError::NotFound(format!("tab {id}")));
        }
        state.active_tab_id = Some(id);
    }
    persist_and_snapshot(core)
}

pub fn navigate(core: &BrowserCore, id: Uuid, target: &str) -> CoreResult<Tab> {
    security::validate_external_target(target)?;
    let settings = core.settings()?;
    let target = crate::model::normalize_target_with_search(target, &settings.search_engine)?;
    let tab = with_tab_mut(core, id, |tab| {
        tab.navigate(&target)?;
        Ok(tab.clone())
    })?;
    if tab.url != "about:blank" {
        add_history(core, &tab.url, &tab.title)?;
    }
    core.save_session()?;
    Ok(tab)
}

pub fn go_back(core: &BrowserCore, id: Uuid) -> CoreResult<Tab> {
    let tab = with_tab_mut(core, id, |tab| {
        tab.go_back()?;
        Ok(tab.clone())
    })?;
    core.save_session()?;
    Ok(tab)
}

pub fn go_forward(core: &BrowserCore, id: Uuid) -> CoreResult<Tab> {
    let tab = with_tab_mut(core, id, |tab| {
        tab.go_forward()?;
        Ok(tab.clone())
    })?;
    core.save_session()?;
    Ok(tab)
}

pub fn reload(core: &BrowserCore, id: Uuid) -> CoreResult<Tab> {
    let tab = with_tab_mut(core, id, |tab| {
        tab.loading = true;
        Ok(tab.clone())
    })?;
    core.save_session()?;
    Ok(tab)
}

pub fn stop_loading(core: &BrowserCore, id: Uuid) -> CoreResult<Tab> {
    let tab = with_tab_mut(core, id, |tab| {
        tab.loading = false;
        Ok(tab.clone())
    })?;
    core.save_session()?;
    Ok(tab)
}

pub fn finish_navigation(core: &BrowserCore, id: Uuid, title: Option<&str>) -> CoreResult<Tab> {
    let tab = with_tab_mut(core, id, |tab| {
        tab.loading = false;
        if let Some(title) = title.filter(|title| !title.trim().is_empty()) {
            tab.title = title.trim().to_owned();
        }
        Ok(tab.clone())
    })?;
    core.save_session()?;
    Ok(tab)
}

pub fn add_history(core: &BrowserCore, url: &str, title: &str) -> CoreResult<HistoryEntry> {
    let store = core.store.lock()?;
    let mut entries = store.history()?;
    if let Some(entry) = entries.iter_mut().find(|entry| entry.url == url) {
        entry.visit_count = entry.visit_count.saturating_add(1);
        entry.title = title.to_owned();
        entry.visited_at = Store::now();
        let result = entry.clone();
        store.save_history(&entries)?;
        return Ok(result);
    }
    let result = HistoryEntry {
        id: Uuid::new_v4(),
        url: url.to_owned(),
        title: title.to_owned(),
        visited_at: Store::now(),
        visit_count: 1,
    };
    entries.push(result.clone());
    store.save_history(&entries)?;
    Ok(result)
}

pub fn list_history(core: &BrowserCore) -> CoreResult<Vec<HistoryEntry>> {
    Ok(core.store.lock()?.history()?)
}
pub fn clear_history(core: &BrowserCore) -> CoreResult<()> {
    core.store.lock()?.clear_history()
}

pub fn save_favorite(
    core: &BrowserCore,
    title: &str,
    url: &str,
    parent_id: Option<Uuid>,
) -> CoreResult<Favorite> {
    security::validate_external_target(url)?;
    if title.trim().is_empty() {
        return Err(CoreError::InvalidInput("empty favorite title".into()));
    }
    let store = core.store.lock()?;
    let mut favorites = store.favorites()?;
    if let Some(existing) = favorites.iter().find(|favorite| favorite.url == url) {
        return Ok(existing.clone());
    }
    let favorite = Favorite {
        id: Uuid::new_v4(),
        parent_id,
        title: title.trim().to_owned(),
        url: url.to_owned(),
        position: favorites.len() as u32,
    };
    favorites.push(favorite.clone());
    store.save_favorites(&favorites)?;
    Ok(favorite)
}

pub fn remove_favorite(core: &BrowserCore, id: Uuid) -> CoreResult<()> {
    let store = core.store.lock()?;
    let mut favorites = store.favorites()?;
    let before = favorites.len();
    favorites.retain(|favorite| favorite.id != id);
    if favorites.len() == before {
        return Err(CoreError::NotFound(format!("favorite {id}")));
    }
    for (position, favorite) in favorites.iter_mut().enumerate() {
        favorite.position = position as u32;
    }
    store.save_favorites(&favorites)
}

pub fn list_favorites(core: &BrowserCore) -> CoreResult<Vec<Favorite>> {
    Ok(core.store.lock()?.favorites()?)
}

pub fn update_settings(core: &BrowserCore, settings: Settings) -> CoreResult<Settings> {
    crate::model::normalize_target(&settings.homepage)?;
    let search_engine = url::Url::parse(&settings.search_engine)
        .map_err(|error| CoreError::InvalidUrl(error.to_string()))?;
    if !matches!(search_engine.scheme(), "http" | "https") {
        return Err(CoreError::SecurityBlocked(search_engine.scheme().into()));
    }
    if !(0.25..=5.0).contains(&settings.zoom) {
        return Err(CoreError::InvalidInput(
            "zoom must be between 0.25 and 5".into(),
        ));
    }
    core.store.lock()?.save_settings(&settings)?;
    Ok(settings)
}

pub fn register_download(
    core: &BrowserCore,
    url: &str,
    filename: &str,
    root: &std::path::Path,
) -> CoreResult<Download> {
    security::validate_external_target(url)?;
    let path = security::safe_download_path(root, filename)?;
    let download = Download {
        id: Uuid::new_v4(),
        url: url.to_owned(),
        filename: filename.to_owned(),
        path: path.to_string_lossy().into_owned(),
        state: DownloadState::Pending,
        bytes_total: None,
        bytes_received: 0,
        created_at: Store::now(),
    };
    let store = core.store.lock()?;
    let mut downloads = store.downloads()?;
    downloads.push(download.clone());
    store.save_downloads(&downloads)?;
    Ok(download)
}

pub fn update_download(
    core: &BrowserCore,
    id: Uuid,
    state: DownloadState,
    received: u64,
    total: Option<u64>,
) -> CoreResult<Download> {
    let store = core.store.lock()?;
    let mut downloads = store.downloads()?;
    let download = downloads
        .iter_mut()
        .find(|download| download.id == id)
        .ok_or_else(|| CoreError::NotFound(format!("download {id}")))?;
    download.state = state;
    download.bytes_received = received;
    download.bytes_total = total;
    let result = download.clone();
    store.save_downloads(&downloads)?;
    Ok(result)
}

pub fn list_downloads(core: &BrowserCore) -> CoreResult<Vec<Download>> {
    Ok(core.store.lock()?.downloads()?)
}
pub fn clear_downloads(core: &BrowserCore) -> CoreResult<()> {
    core.store.lock()?.clear_downloads()
}

#[cfg(feature = "tauri")]
pub mod tauri_api {
    use super::*;
    fn map<T>(result: CoreResult<T>) -> Result<T, String> {
        result.map_err(|error| error.to_string())
    }
    #[tauri::command]
    pub fn browser_snapshot(
        core: tauri::State<'_, BrowserCore>,
    ) -> Result<BrowserSnapshot, String> {
        map(snapshot(&core))
    }
    #[tauri::command]
    pub fn create_tab(
        core: tauri::State<'_, BrowserCore>,
        url: Option<String>,
    ) -> Result<BrowserSnapshot, String> {
        map(super::create_tab(&core, url.as_deref()))
    }
    #[tauri::command]
    pub fn close_tab(
        core: tauri::State<'_, BrowserCore>,
        id: Uuid,
    ) -> Result<BrowserSnapshot, String> {
        map(super::close_tab(&core, id))
    }
    #[tauri::command]
    pub fn activate_tab(
        core: tauri::State<'_, BrowserCore>,
        id: Uuid,
    ) -> Result<BrowserSnapshot, String> {
        map(super::activate_tab(&core, id))
    }
    #[tauri::command]
    pub fn navigate(
        core: tauri::State<'_, BrowserCore>,
        id: Uuid,
        target: String,
    ) -> Result<Tab, String> {
        map(super::navigate(&core, id, &target))
    }
    #[tauri::command]
    pub fn go_back(core: tauri::State<'_, BrowserCore>, id: Uuid) -> Result<Tab, String> {
        map(super::go_back(&core, id))
    }
    #[tauri::command]
    pub fn go_forward(core: tauri::State<'_, BrowserCore>, id: Uuid) -> Result<Tab, String> {
        map(super::go_forward(&core, id))
    }
    #[tauri::command]
    pub fn reload(core: tauri::State<'_, BrowserCore>, id: Uuid) -> Result<Tab, String> {
        map(super::reload(&core, id))
    }
    #[tauri::command]
    pub fn stop_loading(core: tauri::State<'_, BrowserCore>, id: Uuid) -> Result<Tab, String> {
        map(super::stop_loading(&core, id))
    }
    #[tauri::command]
    pub fn finish_navigation(
        core: tauri::State<'_, BrowserCore>,
        id: Uuid,
        title: Option<String>,
    ) -> Result<Tab, String> {
        map(super::finish_navigation(&core, id, title.as_deref()))
    }
    #[tauri::command]
    pub fn list_history(core: tauri::State<'_, BrowserCore>) -> Result<Vec<HistoryEntry>, String> {
        map(super::list_history(&core))
    }
    #[tauri::command]
    pub fn clear_history(core: tauri::State<'_, BrowserCore>) -> Result<(), String> {
        map(super::clear_history(&core))
    }
    #[tauri::command]
    pub fn list_favorites(core: tauri::State<'_, BrowserCore>) -> Result<Vec<Favorite>, String> {
        map(super::list_favorites(&core))
    }
    #[tauri::command]
    pub fn save_favorite(
        core: tauri::State<'_, BrowserCore>,
        title: String,
        url: String,
    ) -> Result<Favorite, String> {
        map(super::save_favorite(&core, &title, &url, None))
    }
    #[tauri::command]
    pub fn remove_favorite(core: tauri::State<'_, BrowserCore>, id: Uuid) -> Result<(), String> {
        map(super::remove_favorite(&core, id))
    }
    #[tauri::command]
    pub fn list_downloads(core: tauri::State<'_, BrowserCore>) -> Result<Vec<Download>, String> {
        map(super::list_downloads(&core))
    }
    #[tauri::command]
    pub fn clear_downloads(core: tauri::State<'_, BrowserCore>) -> Result<(), String> {
        map(super::clear_downloads(&core))
    }
    #[tauri::command]
    pub fn get_settings(core: tauri::State<'_, BrowserCore>) -> Result<Settings, String> {
        map(core.settings())
    }
    #[tauri::command]
    pub fn update_settings(
        core: tauri::State<'_, BrowserCore>,
        settings: Settings,
    ) -> Result<Settings, String> {
        map(super::update_settings(&core, settings))
    }
}
