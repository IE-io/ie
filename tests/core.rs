use ie_browser_core::{
    BrowserCore, commands,
    model::{
        DEFAULT_SEARCH_ENGINE, DownloadState, Settings, normalize_target,
        normalize_target_with_search,
    },
    security,
};
use tempfile::tempdir;
use uuid::Uuid;

#[test]
fn tab_navigation_tracks_history_and_branching() {
    let dir = tempdir().unwrap();
    let core = BrowserCore::open(dir.path()).unwrap();
    let tab = commands::snapshot(&core).unwrap().tabs[0].clone();
    commands::navigate(&core, tab.id, "example.com").unwrap();
    commands::navigate(&core, tab.id, "https://rust-lang.org").unwrap();
    let back = commands::go_back(&core, tab.id).unwrap();
    assert_eq!(back.url, "https://example.com/");
    commands::navigate(&core, tab.id, "https://tauri.app").unwrap();
    assert!(!commands::snapshot(&core).unwrap().tabs[0].can_go_forward);
}

#[test]
fn data_survives_restart_and_domain_records_are_updated() {
    let dir = tempdir().unwrap();
    let core = BrowserCore::open(dir.path()).unwrap();
    commands::add_history(&core, "https://example.com/", "Example").unwrap();
    commands::add_history(&core, "https://example.com/", "Example 2").unwrap();
    let f = commands::save_favorite(&core, "Example", "https://example.com/", None).unwrap();
    drop(core);
    let core = BrowserCore::open(dir.path()).unwrap();
    assert_eq!(commands::list_history(&core).unwrap()[0].visit_count, 2);
    assert_eq!(commands::list_favorites(&core).unwrap()[0].id, f.id);
}

#[test]
fn security_and_download_state_are_enforced() {
    assert!(security::validate_external_target("javascript:alert(1)").is_err());
    let dir = tempdir().unwrap();
    let core = BrowserCore::open(dir.path()).unwrap();
    assert!(
        commands::register_download(&core, "https://example.com/a", "..\\run.exe", dir.path())
            .is_ok()
    );
    let d = commands::list_downloads(&core).unwrap()[0].clone();
    let done =
        commands::update_download(&core, d.id, DownloadState::Completed, 42, Some(42)).unwrap();
    assert_eq!(done.state, DownloadState::Completed);
    assert_eq!(done.bytes_received, 42);
}

#[test]
fn invalid_settings_and_ids_fail_cleanly() {
    let dir = tempdir().unwrap();
    let core = BrowserCore::open(dir.path()).unwrap();
    let mut settings = Settings::default();
    settings.zoom = 9.0;
    assert!(commands::update_settings(&core, settings).is_err());
    assert!(commands::close_tab(&core, Uuid::new_v4()).is_err());
}

#[test]
fn tab_lifecycle_persists_without_lock_reentry() {
    let dir = tempdir().unwrap();
    let core = BrowserCore::open(dir.path()).unwrap();
    let created = commands::create_tab(&core, Some("https://example.com")).unwrap();
    assert_eq!(created.tabs.len(), 2);
    let active_id = created.active_tab_id.unwrap();
    let closed = commands::close_tab(&core, active_id).unwrap();
    assert_eq!(closed.tabs.len(), 1);
    drop(core);
    let reopened = BrowserCore::open(dir.path()).unwrap();
    assert_eq!(commands::snapshot(&reopened).unwrap().tabs.len(), 1);
}

#[test]
fn clear_commands_remove_persisted_records() {
    let dir = tempdir().unwrap();
    let core = BrowserCore::open(dir.path()).unwrap();
    commands::add_history(&core, "https://example.com/", "Example").unwrap();
    commands::register_download(&core, "https://example.com/a", "a.txt", dir.path()).unwrap();
    commands::clear_history(&core).unwrap();
    commands::clear_downloads(&core).unwrap();
    assert!(commands::list_history(&core).unwrap().is_empty());
    assert!(commands::list_downloads(&core).unwrap().is_empty());
}

#[test]
fn search_navigation_respects_the_configured_engine() {
    assert_eq!(
        normalize_target_with_search("rust browser", "https://search.example/?q=").unwrap(),
        "https://search.example/?q=rust%20browser"
    );
}

#[test]
fn default_search_engine_is_bing_international() {
    assert_eq!(Settings::default().search_engine, DEFAULT_SEARCH_ENGINE);
    assert_eq!(
        normalize_target("rust browser").unwrap(),
        "https://www.bing.com/search?q=rust%20browser"
    );
    assert_eq!(
        normalize_target("rust").unwrap(),
        "https://www.bing.com/search?q=rust"
    );
    assert_eq!(
        normalize_target("example.com").unwrap(),
        "https://example.com/"
    );
}
