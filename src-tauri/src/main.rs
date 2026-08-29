#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use ie_browser_core::{commands::tauri_api, BrowserCore};
use tauri::Manager;

#[cfg(target_os = "windows")]
const SINGLE_VIEW_NAVIGATION_POLICY: &str = r#"
(() => {
  const resolveUrl = (value) => {
    try { return new URL(String(value), window.location.href).href; }
    catch { return null; }
  };

  const openInCurrentView = (value) => {
    const target = resolveUrl(value);
    if (target) window.location.assign(target);
    return null;
  };

  try {
    Object.defineProperty(window, 'open', {
      configurable: false,
      enumerable: true,
      writable: false,
      value: openInCurrentView,
    });
  } catch {
    try { window.open = openInCurrentView; } catch { /* site has locked window.open */ }
  }

  const keepInCurrentView = (event) => {
    const path = typeof event.composedPath === 'function' ? event.composedPath() : [];
    const anchor = path.find((node) => node && node.tagName === 'A');
    if (!anchor) return;
    const target = String(anchor.getAttribute('target') || '').toLowerCase();
    if (target && target !== '_self') anchor.setAttribute('target', '_self');
  };

  const keepFormInCurrentView = (event) => {
    const form = event.target;
    if (!form || form.tagName !== 'FORM') return;
    const target = String(form.getAttribute('target') || '').toLowerCase();
    if (target && target !== '_self') form.setAttribute('target', '_self');
  };

  document.addEventListener('click', keepInCurrentView, true);
  document.addEventListener('auxclick', keepInCurrentView, true);
  document.addEventListener('submit', keepFormInCurrentView, true);
})();
"#;

/// Installs a persistent WebView2 document-creation script on the browser child view.
/// Pages may request a popup for ordinary links; this browser intentionally keeps those
/// requests in the current tab, instead of silently discarding them.
#[tauri::command]
fn install_browser_navigation_policy(app: tauri::AppHandle) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2AddScriptToExecuteOnDocumentCreatedCompletedHandler;
        use windows::core::HSTRING;

        let browser_view = app
            .get_webview("browser-page")
            .ok_or_else(|| "browser page view is not available".to_string())?;
        let script = HSTRING::from(SINGLE_VIEW_NAVIGATION_POLICY);
        browser_view
            .with_webview(move |native| unsafe {
                if let Ok(webview) = native.controller().CoreWebView2() {
                    let _ = webview.AddScriptToExecuteOnDocumentCreated(
                        &script,
                        None::<&ICoreWebView2AddScriptToExecuteOnDocumentCreatedCompletedHandler>,
                    );
                }
            })
            .map_err(|error| error.to_string())?;
        browser_view
            .eval(SINGLE_VIEW_NAVIGATION_POLICY)
            .map_err(|error| error.to_string())?;
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
    }

    Ok(())
}

fn main() {
    let data_dir = dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("IE Browser");
    let core = BrowserCore::open(data_dir).expect("failed to initialize browser core");
    tauri::Builder::default()
        .manage(core)
        .invoke_handler(tauri::generate_handler![
            tauri_api::browser_snapshot, tauri_api::create_tab, tauri_api::close_tab,
            tauri_api::activate_tab, tauri_api::navigate, tauri_api::go_back,
            tauri_api::go_forward, tauri_api::reload, tauri_api::stop_loading,
            tauri_api::finish_navigation, tauri_api::list_history, tauri_api::clear_history,
            tauri_api::list_favorites, tauri_api::save_favorite, tauri_api::remove_favorite,
            tauri_api::list_downloads, tauri_api::clear_downloads, tauri_api::get_settings,
            tauri_api::update_settings, install_browser_navigation_policy
        ])
        .run(tauri::generate_context!())
        .expect("error while running Internet Explorer");
}
