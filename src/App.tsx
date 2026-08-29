import { FormEvent, MouseEvent, useEffect, useMemo, useRef, useState } from 'react'
import {
  ArrowClockwise, ArrowDown, ArrowLeft, ArrowRight, CaretDown, CaretRight,
  Check, ClockCounterClockwise, FolderSimple, Gear, Globe,
  House, MagnifyingGlass, Minus, Plus, ShieldCheck, Square, Star, Trash, X,
} from '@phosphor-icons/react'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { LogicalPosition, LogicalSize } from '@tauri-apps/api/dpi'
import { Webview } from '@tauri-apps/api/webview'
import { core, isTauri, type BrowserSnapshot, type Favorite, type HistoryEntry, type Settings, type Tab } from './bridge/tauri'

type Panel = 'favorites' | 'history'
type LocalTimeline = Record<string, { items: string[]; index: number }>

const defaultSettings: Settings = { homepage: 'about:blank', search_engine: 'https://www.bing.com/search?q=', download_dir: 'Downloads', restore_session: true, zoom: 1 }
const blankTab = (): Tab => ({ id: crypto.randomUUID(), url: 'about:blank', title: '新建选项卡', favicon: null, loading: false, can_go_back: false, can_go_forward: false, muted: false, pinned: false })
const defaultSnapshot = (): BrowserSnapshot => { const tab = blankTab(); return { tabs: [tab], active_tab_id: tab.id } }

function normalizeLocalTarget(value: string, searchEngine: string) {
  const input = value.trim()
  if (!input || input === 'about:blank') return 'about:blank'
  const looksLikeAddress = input === 'localhost' || input.includes('.') || input.includes(':')
  if (!looksLikeAddress) return `${searchEngine}${encodeURIComponent(input)}`
  return input.includes('://') ? input : `https://${input}`
}

export default function App() {
  const [snapshot, setSnapshot] = useState<BrowserSnapshot>(defaultSnapshot)
  const [favorites, setFavorites] = useState<Favorite[]>([])
  const [history, setHistory] = useState<HistoryEntry[]>([])
  const [settings, setSettings] = useState<Settings>(defaultSettings)
  const [address, setAddress] = useState('about:blank')
  const [draftAddress, setDraftAddress] = useState('')
  const [panel, setPanel] = useState<Panel>('favorites')
  const [panelOpen, setPanelOpen] = useState(true)
  const [toolsOpen, setToolsOpen] = useState(false)
  const [settingsOpen, setSettingsOpen] = useState(false)
  const [feedback, setFeedback] = useState<string | null>(null)
  const [frameKey, setFrameKey] = useState(0)
  const timelines = useRef<LocalTimeline>({})
  const active = snapshot.tabs.find((tab) => tab.id === snapshot.active_tab_id) ?? snapshot.tabs[0]

  const refreshData = async () => {
    if (!isTauri()) return
    try {
      const [nextSnapshot, nextFavorites, nextHistory, nextSettings] = await Promise.all([core.snapshot(), core.listFavorites(), core.listHistory(), core.getSettings()])
      setSnapshot(nextSnapshot); setFavorites(nextFavorites); setHistory(nextHistory); setSettings(nextSettings)
      const current = nextSnapshot.tabs.find((tab) => tab.id === nextSnapshot.active_tab_id) ?? nextSnapshot.tabs[0]
      if (current) setAddress(current.url)
    } catch { setFeedback('无法读取桌面应用数据。请重新启动应用。') }
  }

  useEffect(() => { void refreshData() }, [])
  useEffect(() => { if (active) setAddress(active.url) }, [active?.id, active?.url])
  useEffect(() => { if (!feedback) return; const timer = window.setTimeout(() => setFeedback(null), 3600); return () => window.clearTimeout(timer) }, [feedback])

  const updateTab = (tab: Tab) => setSnapshot((current) => ({ ...current, tabs: current.tabs.map((item) => item.id === tab.id ? tab : item) }))
  const updateSnapshot = (next: BrowserSnapshot) => { setSnapshot(next); const nextActive = next.tabs.find((tab) => tab.id === next.active_tab_id) ?? next.tabs[0]; if (nextActive) setAddress(nextActive.url) }

  async function activate(tab: Tab) {
    try { if (isTauri()) updateSnapshot(await core.activateTab(tab.id)); else updateSnapshot({ ...snapshot, active_tab_id: tab.id }) }
    catch { setFeedback('无法切换标签页。') }
  }

  async function createTab(url = 'about:blank') {
    try {
      if (isTauri()) { updateSnapshot(await core.createTab(url)); return }
      const tab = blankTab(); tab.url = normalizeLocalTarget(url, settings.search_engine); tab.title = tab.url === 'about:blank' ? '新建选项卡' : tab.url
      timelines.current[tab.id] = { items: [tab.url], index: 0 }
      updateSnapshot({ tabs: [...snapshot.tabs, tab], active_tab_id: tab.id })
    } catch { setFeedback('无法新建标签页。') }
  }

  async function closeTab(id: string) {
    try {
      if (isTauri()) { updateSnapshot(await core.closeTab(id)); return }
      const tabs = snapshot.tabs.filter((tab) => tab.id !== id)
      const nextTabs = tabs.length ? tabs : [blankTab()]
      const activeId = id === snapshot.active_tab_id ? nextTabs[Math.max(0, nextTabs.length - 1)].id : snapshot.active_tab_id
      updateSnapshot({ tabs: nextTabs, active_tab_id: activeId })
    } catch { setFeedback('无法关闭标签页。') }
  }

  async function navigate(rawTarget = draftAddress || address) {
    if (!active) return
    try {
      if (isTauri()) {
        const tab = await core.navigate(active.id, rawTarget); updateTab(tab); setAddress(tab.url); setDraftAddress(''); await refreshData()
      } else {
        const url = normalizeLocalTarget(rawTarget, settings.search_engine)
        const timeline = timelines.current[active.id] ?? { items: [active.url], index: 0 }
        timeline.items = [...timeline.items.slice(0, timeline.index + 1), url]; timeline.index = timeline.items.length - 1; timelines.current[active.id] = timeline
        updateTab({ ...active, url, title: url === 'about:blank' ? '新建选项卡' : url, loading: url !== 'about:blank', can_go_back: timeline.index > 0, can_go_forward: false }); setDraftAddress('')
      }
    } catch (error) { setFeedback(error instanceof Error ? error.message : '无法打开该地址。') }
  }

  async function traverse(direction: 'back' | 'forward') {
    if (!active) return
    try {
      if (isTauri()) { const tab = direction === 'back' ? await core.goBack(active.id) : await core.goForward(active.id); updateTab(tab); return }
      const timeline = timelines.current[active.id]; if (!timeline) return
      timeline.index += direction === 'back' ? -1 : 1
      if (timeline.index < 0 || timeline.index >= timeline.items.length) return
      const url = timeline.items[timeline.index]; updateTab({ ...active, url, title: url, loading: url !== 'about:blank', can_go_back: timeline.index > 0, can_go_forward: timeline.index + 1 < timeline.items.length })
    } catch { setFeedback(direction === 'back' ? '没有可返回的页面。' : '没有可前进的页面。') }
  }

  async function reload() {
    if (!active) return
    try { if (isTauri()) updateTab(await core.reload(active.id)); else updateTab({ ...active, loading: active.url !== 'about:blank' }); setFrameKey((key) => key + 1) }
    catch { setFeedback('无法刷新当前页面。') }
  }

  async function finishNavigation() {
    if (!active || !active.loading) return
    try { if (isTauri()) updateTab(await core.finishNavigation(active.id)); else updateTab({ ...active, loading: false }) } catch { /* page metadata cannot block the page */ }
  }

  async function addFavorite() {
    if (!active || active.url === 'about:blank') { setFeedback('请先打开一个网页，再添加到收藏夹。'); return }
    try {
      if (isTauri()) { const favorite = await core.saveFavorite(active.title || active.url, active.url); setFavorites((items) => items.some((item) => item.id === favorite.id) ? items : [...items, favorite]) }
      else setFavorites((items) => items.some((item) => item.url === active.url) ? items : [...items, { id: crypto.randomUUID(), title: active.title || active.url, url: active.url, position: items.length }])
      setFeedback('已添加到收藏夹。')
    } catch { setFeedback('无法添加收藏夹。') }
  }

  async function removeFavorite(id: string) {
    try { if (isTauri()) await core.removeFavorite(id); setFavorites((items) => items.filter((item) => item.id !== id)) } catch { setFeedback('无法删除收藏夹。') }
  }

  async function saveSettings(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    try { if (isTauri()) setSettings(await core.updateSettings(settings)); setSettingsOpen(false); setFeedback('设置已保存。') } catch { setFeedback('设置无效，请检查主页地址和缩放比例。') }
  }

  async function clearPanel() {
    try {
      if (panel === 'history') { if (isTauri()) await core.clearHistory(); setHistory([]) }
    } catch { setFeedback('无法清除此记录。') }
  }

  async function adjustZoom(delta: number) {
    const next = { ...settings, zoom: Math.min(2, Math.max(.5, Number((settings.zoom + delta).toFixed(2)))) }
    setSettings(next)
    try { if (isTauri()) setSettings(await core.updateSettings(next)) } catch { setFeedback('无法保存缩放比例。') }
  }

  async function controlWindow(action: 'minimize' | 'maximize' | 'close') {
    if (!isTauri()) return
    try {
      const currentWindow = getCurrentWindow()
      if (action === 'minimize') await currentWindow.minimize()
      if (action === 'maximize') await currentWindow.toggleMaximize()
      if (action === 'close') await currentWindow.close()
    } catch { setFeedback('无法执行窗口操作。') }
  }

  function beginWindowDrag(event: MouseEvent<HTMLDivElement>) {
    if (!isTauri() || event.button !== 0 || (event.target as HTMLElement).closest('button')) return
    void getCurrentWindow().startDragging().catch(() => setFeedback('无法拖动窗口。'))
  }

  const suggestions = useMemo(() => draftAddress.trim() ? [`搜索 “${draftAddress.trim()}”`, `访问 ${draftAddress.trim()}`] : [], [draftAddress])
  const zoomPercent = Math.round(settings.zoom * 100)

  return <main className="browser-window" onClick={() => setToolsOpen(false)}>
    <a className="skip-link" href="#browser-content">跳到页面内容</a>
    <header className="window-chrome">
      <div className="title-strip" onMouseDown={beginWindowDrag} onDoubleClick={(event) => { if (!(event.target as HTMLElement).closest('button')) void controlWindow('maximize') }}><div className="ie-mark"><img src="/ie-logo.webp" alt="Internet Explorer" /></div><span className="window-title">{active?.title || 'Internet Explorer'} - Internet Explorer</span><div className="window-actions" aria-label="窗口控制"><button onClick={() => void controlWindow('minimize')} aria-label="最小化"><Minus size={17} /></button><button onClick={() => void controlWindow('maximize')} aria-label="最大化或还原"><Square size={14} /></button><button className="window-close" onClick={() => void controlWindow('close')} aria-label="关闭窗口"><X size={17} /></button></div></div>
      <nav className="tab-row" aria-label="标签页"><div className="tab-list">{snapshot.tabs.map((tab) => <button key={tab.id} className={`tab ${tab.id === active?.id ? 'active' : ''}`} onClick={(event) => { event.stopPropagation(); void activate(tab) }}><Globe size={15} weight="duotone" /><span>{tab.title || '新建选项卡'}</span><X size={13} className="tab-close" onClick={(event) => { event.stopPropagation(); void closeTab(tab.id) }} aria-label={`关闭 ${tab.title}`} /></button>)}<button className="new-tab" aria-label="新建标签页" onClick={() => void createTab()}><Plus size={17} /></button></div><button className="tab-overflow" aria-label="标签页列表"><CaretDown size={14} /></button></nav>
      <div className="command-row"><div className="nav-controls"><button className={`icon-button ${!active?.can_go_back ? 'disabled' : ''}`} disabled={!active?.can_go_back} onClick={() => void traverse('back')} aria-label="后退"><ArrowLeft size={22} weight="bold" /></button><button className={`icon-button ${!active?.can_go_forward ? 'disabled' : ''}`} disabled={!active?.can_go_forward} onClick={() => void traverse('forward')} aria-label="前进"><ArrowRight size={22} weight="bold" /></button><button className="icon-button" onClick={() => void reload()} aria-label="刷新"><ArrowClockwise size={19} weight="bold" /></button></div>
        <div className="address-wrap"><ShieldCheck className="security-icon" size={17} weight="fill" /><input value={draftAddress || address} onChange={(event) => setDraftAddress(event.target.value)} onKeyDown={(event) => event.key === 'Enter' && void navigate()} aria-label="地址栏" /><button className="address-action" onClick={() => void addFavorite()} aria-label="添加到收藏夹"><Star size={18} /></button>{suggestions.length > 0 && <div className="suggestions">{suggestions.map((suggestion) => <button key={suggestion} onClick={() => void navigate(draftAddress)}><MagnifyingGlass size={15} />{suggestion}</button>)}</div>}</div>
        <button className="icon-button home-button" onClick={() => void navigate(settings.homepage)} aria-label="主页"><House size={19} weight="fill" /></button>
        <div className="tool-controls"><button className="tool-button" onClick={() => { setPanelOpen(true); setPanel('favorites') }}><Star size={16} weight="fill" /><span>收藏夹</span></button><button className={`tool-button ${toolsOpen ? 'selected' : ''}`} onClick={(event) => { event.stopPropagation(); setToolsOpen((open) => !open) }} aria-expanded={toolsOpen} aria-label="工具"><Gear size={17} /><CaretDown size={12} /></button></div>
      </div>
      <div className="favorites-bar"><span className="bar-label"><Star size={14} weight="fill" />收藏夹栏</span>{favorites.slice(0, 4).map((favorite) => <button key={favorite.id} onClick={() => void navigate(favorite.url)}><Globe size={13} />{favorite.title}</button>)}{favorites.length === 0 && <span className="bar-empty">尚无收藏夹</span>}</div>
    </header>
    {toolsOpen && <div className="dropdown tools-menu" onClick={(event) => event.stopPropagation()}><MenuButton icon={<ClockCounterClockwise />} text="历史记录" onClick={() => { setPanel('history'); setPanelOpen(true); setToolsOpen(false) }} /><MenuButton icon={<Gear />} text="Internet 选项" onClick={() => { setSettingsOpen(true); setToolsOpen(false) }} /></div>}
    <div className="workspace">
      {panelOpen && <aside className="favorites-pane" aria-label="浏览器面板"><div className="pane-heading"><span>{panel === 'favorites' ? '收藏夹' : '历史记录'}</span><button onClick={() => setPanelOpen(false)} aria-label="关闭面板"><X size={16} /></button></div><div className="pane-tabs"><PanelTab active={panel === 'favorites'} icon={<Star size={15} weight="fill" />} text="收藏夹" onClick={() => setPanel('favorites')} /><PanelTab active={panel === 'history'} icon={<ClockCounterClockwise size={15} />} text="历史" onClick={() => setPanel('history')} /></div><PanelContent panel={panel} favorites={favorites} history={history} onNavigate={(url) => void navigate(url)} onRemoveFavorite={(id) => void removeFavorite(id)} onClear={() => void clearPanel()} /></aside>}
      <section className="page-surface" id="browser-content">{active?.url === 'about:blank' ? <WelcomePage onSearch={(query) => void navigate(query)} /> : <BrowserFrame tab={active} frameKey={frameKey} zoom={settings.zoom} suspended={settingsOpen} onLoad={() => void finishNavigation()} onNativeError={() => setFeedback('原生页面视图不可用，已切换为兼容显示模式。')} />}</section>
    </div>
    <footer className="status-bar"><div><ShieldCheck size={14} weight="fill" />Internet <span className="status-divider">|</span>{isTauri() ? 'SQLite 会话已连接' : '预览模式：仅本次会话'}</div><div className="status-right"><span>缩放</span><button onClick={() => void adjustZoom(-.1)}>−</button><span className="zoom-value">{zoomPercent}%</span><button onClick={() => void adjustZoom(.1)}>+</button></div></footer>
    {settingsOpen && <SettingsDialog settings={settings} onChange={setSettings} onClose={() => setSettingsOpen(false)} onSubmit={saveSettings} />}
    {feedback && <div className="toast" role="status"><Check size={16} />{feedback}</div>}
  </main>
}

function BrowserFrame({ tab, frameKey, zoom, suspended, onLoad, onNativeError }: { tab: Tab; frameKey: number; zoom: number; suspended: boolean; onLoad: () => void; onNativeError: () => void }) {
  const hostRef = useRef<HTMLDivElement>(null)
  const onErrorRef = useRef(onNativeError)
  onErrorRef.current = onNativeError

  useEffect(() => {
    if (!isTauri() || suspended) return
    let disposed = false
    let pageView: Webview | null = null
    let observer: ResizeObserver | null = null

    async function mountNativePage() {
      try {
        const host = hostRef.current
        if (!host) return
        const existing = await Webview.getByLabel('browser-page')
        if (existing) await existing.close()
        if (disposed) return
        const bounds = host.getBoundingClientRect()
        pageView = new Webview(getCurrentWindow(), 'browser-page', {
          url: tab.url,
          x: Math.max(0, Math.round(bounds.left)),
          y: Math.max(0, Math.round(bounds.top)),
          width: Math.max(1, Math.round(bounds.width)),
          height: Math.max(1, Math.round(bounds.height)),
        })
        pageView.once('tauri://error', () => onErrorRef.current())
        pageView.once('tauri://created', () => {
          void pageView?.setZoom(zoom)
          void core.installBrowserNavigationPolicy().catch(() => onErrorRef.current())
        })
        observer = new ResizeObserver(() => {
          if (!pageView) return
          const next = host.getBoundingClientRect()
          void pageView.setPosition(new LogicalPosition(Math.max(0, Math.round(next.left)), Math.max(0, Math.round(next.top))))
          void pageView.setSize(new LogicalSize(Math.max(1, Math.round(next.width)), Math.max(1, Math.round(next.height))))
        })
        observer.observe(host)
      } catch { onErrorRef.current() }
    }

    void mountNativePage()
    return () => {
      disposed = true
      observer?.disconnect()
      if (pageView) void pageView.close()
    }
  }, [frameKey, suspended, tab.id, tab.url, zoom])

  return <div className="browser-frame" ref={hostRef}><iframe key={`${tab.id}:${tab.url}:${frameKey}`} title={tab.title || tab.url} src={tab.url} onLoad={onLoad} /></div>
}
function MenuButton({ icon, text, onClick }: { icon: React.ReactNode; text: string; onClick: () => void }) { return <button className="menu-item" onClick={onClick}>{icon}<span>{text}</span><CaretRight className="menu-caret" size={12} /></button> }
function PanelTab({ active, icon, text, onClick }: { active: boolean; icon: React.ReactNode; text: string; onClick: () => void }) { return <button className={active ? 'active' : ''} onClick={onClick}>{icon}{text}</button> }
function PanelContent({ panel, favorites, history, onNavigate, onRemoveFavorite, onClear }: { panel: Panel; favorites: Favorite[]; history: HistoryEntry[]; onNavigate: (url: string) => void; onRemoveFavorite: (id: string) => void; onClear: () => void }) {
  const entries = panel === 'favorites' ? favorites : history
  if (!entries.length) return <div className="empty-panel"><FolderSimple size={26} /><strong>{panel === 'favorites' ? '还没有收藏夹' : '还没有浏览记录'}</strong><span>{panel === 'favorites' ? '打开网页后，使用地址栏右侧的星标保存。' : '新记录会显示在这里。'}</span></div>
  return <div className="pane-content"><div className="pane-actions">{panel === 'history' && <button onClick={onClear}><Trash size={14} />清除记录</button>}</div>{panel === 'favorites' && favorites.map((item) => <div className="panel-row" key={item.id}><button onClick={() => onNavigate(item.url)}><Star size={14} weight="fill" /><span>{item.title}</span></button><button className="row-remove" onClick={() => onRemoveFavorite(item.id)} aria-label={`删除 ${item.title}`}><X size={14} /></button></div>)}{panel === 'history' && history.map((item) => <button className="panel-row history-row" key={item.id} onClick={() => onNavigate(item.url)}><ClockCounterClockwise size={14} /><span><strong>{item.title || item.url}</strong><small>{item.url}</small></span><small>{item.visit_count} 次</small></button>)}</div>
}
function WelcomePage({ onSearch }: { onSearch: (query: string) => void }) {
  const [searchOpen, setSearchOpen] = useState(false)
  const [query, setQuery] = useState('')
  const inputRef = useRef<HTMLInputElement>(null)

  useEffect(() => {
    if (!searchOpen) return
    const timer = window.setTimeout(() => inputRef.current?.focus(), 220)
    return () => window.clearTimeout(timer)
  }, [searchOpen])

  function submitSearch(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const target = query.trim()
    if (!target) { inputRef.current?.focus(); return }
    onSearch(target)
  }

  return <div className="welcome-page">
    <div className={`welcome-hero ${searchOpen ? 'is-searching' : ''}`} aria-hidden={searchOpen} inert={searchOpen || undefined}>
      <div className="hero-e"><img src="/ie-logo.webp" alt="Internet Explorer" /></div>
      <div className="hero-copy"><p className="eyebrow">INTERNET EXPLORER</p><h1>从一个空白页<br /><strong>开始浏览</strong></h1><p className="hero-subtitle">输入网址或搜索关键词，默认使用 Bing 国际版搜索。</p><div className="hero-actions"><button className="primary-button" onClick={() => setSearchOpen(true)}>搜索网页 <MagnifyingGlass size={16} weight="bold" /></button></div></div>
    </div>
    {searchOpen && <form className="welcome-search" onSubmit={submitSearch}><MagnifyingGlass size={20} weight="bold" /><input ref={inputRef} value={query} onChange={(event) => setQuery(event.target.value)} placeholder="使用 Bing 搜索或输入网址" aria-label="搜索网页" /><button className="primary-button" type="submit">搜索</button><button className="search-dismiss" type="button" onClick={() => setSearchOpen(false)} aria-label="关闭搜索"><X size={17} /></button></form>}
  </div>
}
function SettingsDialog({ settings, onChange, onClose, onSubmit }: { settings: Settings; onChange: (settings: Settings) => void; onClose: () => void; onSubmit: (event: FormEvent<HTMLFormElement>) => void }) { return <div className="modal-backdrop" role="presentation" onMouseDown={onClose}><form className="settings-dialog" onSubmit={onSubmit} onMouseDown={(event) => event.stopPropagation()}><div className="dialog-heading"><div><p className="eyebrow">INTERNET OPTIONS</p><h2>浏览器设置</h2></div><button type="button" onClick={onClose} aria-label="关闭设置"><X size={18} /></button></div><label>主页<input value={settings.homepage} onChange={(event) => onChange({ ...settings, homepage: event.target.value })} /></label><label>搜索地址<input value={settings.search_engine} onChange={(event) => onChange({ ...settings, search_engine: event.target.value })} /></label><label>下载目录<input value={settings.download_dir} onChange={(event) => onChange({ ...settings, download_dir: event.target.value })} /></label><label className="checkbox-label"><input type="checkbox" checked={settings.restore_session} onChange={(event) => onChange({ ...settings, restore_session: event.target.checked })} />启动时恢复上次会话</label><div className="dialog-actions"><button type="button" className="text-button" onClick={onClose}>取消</button><button className="primary-button" type="submit">保存设置</button></div></form></div> }
