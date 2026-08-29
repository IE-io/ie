import { invoke } from '@tauri-apps/api/core'

export type Tab = {
  id: string; url: string; title: string; favicon: string | null; loading: boolean
  can_go_back: boolean; can_go_forward: boolean; muted: boolean; pinned: boolean
}
export type BrowserSnapshot = { tabs: Tab[]; active_tab_id: string | null }
export type Favorite = { id: string; title: string; url: string; position: number }
export type HistoryEntry = { id: string; title: string; url: string; visited_at: number; visit_count: number }
export type Download = { id: string; filename: string; url: string; path: string; state: 'Pending' | 'InProgress' | 'Completed' | 'Cancelled' | 'Failed'; bytes_total: number | null; bytes_received: number; created_at: number }
export type Settings = { homepage: string; search_engine: string; download_dir: string; restore_session: boolean; zoom: number }

export const isTauri = () => Boolean((window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__)

export const core = {
  snapshot: () => invoke<BrowserSnapshot>('browser_snapshot'),
  createTab: (url?: string) => invoke<BrowserSnapshot>('create_tab', { url }),
  closeTab: (id: string) => invoke<BrowserSnapshot>('close_tab', { id }),
  activateTab: (id: string) => invoke<BrowserSnapshot>('activate_tab', { id }),
  navigate: (id: string, target: string) => invoke<Tab>('navigate', { id, target }),
  goBack: (id: string) => invoke<Tab>('go_back', { id }),
  goForward: (id: string) => invoke<Tab>('go_forward', { id }),
  reload: (id: string) => invoke<Tab>('reload', { id }),
  stopLoading: (id: string) => invoke<Tab>('stop_loading', { id }),
  finishNavigation: (id: string, title?: string) => invoke<Tab>('finish_navigation', { id, title }),
  listFavorites: () => invoke<Favorite[]>('list_favorites'),
  saveFavorite: (title: string, url: string) => invoke<Favorite>('save_favorite', { title, url }),
  removeFavorite: (id: string) => invoke<void>('remove_favorite', { id }),
  listHistory: () => invoke<HistoryEntry[]>('list_history'),
  clearHistory: () => invoke<void>('clear_history'),
  listDownloads: () => invoke<Download[]>('list_downloads'),
  clearDownloads: () => invoke<void>('clear_downloads'),
  getSettings: () => invoke<Settings>('get_settings'),
  updateSettings: (settings: Settings) => invoke<Settings>('update_settings', { settings }),
  installBrowserNavigationPolicy: () => invoke<void>('install_browser_navigation_policy'),
}
