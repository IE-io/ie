use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

use crate::error::{CoreError, CoreResult};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tab {
    pub id: Uuid,
    pub url: String,
    pub title: String,
    pub favicon: Option<String>,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub muted: bool,
    pub pinned: bool,
    pub history: Vec<String>,
    pub history_index: usize,
}

impl Tab {
    pub fn new(target: &str) -> CoreResult<Self> {
        let url = normalize_target(target)?;
        Ok(Self {
            id: Uuid::new_v4(),
            title: if url == "about:blank" {
                "新建选项卡".into()
            } else {
                url.clone()
            },
            url: url.clone(),
            favicon: None,
            loading: false,
            can_go_back: false,
            can_go_forward: false,
            muted: false,
            pinned: false,
            history: vec![url],
            history_index: 0,
        })
    }
    pub fn navigate(&mut self, target: &str) -> CoreResult<()> {
        let url = normalize_target(target)?;
        self.history.truncate(self.history_index + 1);
        self.history.push(url.clone());
        self.history_index = self.history.len() - 1;
        self.url = url.clone();
        self.title = if url == "about:blank" {
            "新建选项卡".into()
        } else {
            url
        };
        self.loading = true;
        self.refresh_history_flags();
        Ok(())
    }
    pub fn go_back(&mut self) -> CoreResult<String> {
        if self.history_index == 0 {
            return Err(CoreError::InvalidInput("no previous page".into()));
        }
        self.history_index -= 1;
        self.url = self.history[self.history_index].clone();
        self.loading = true;
        self.refresh_history_flags();
        Ok(self.url.clone())
    }
    pub fn go_forward(&mut self) -> CoreResult<String> {
        if self.history_index + 1 >= self.history.len() {
            return Err(CoreError::InvalidInput("no next page".into()));
        }
        self.history_index += 1;
        self.url = self.history[self.history_index].clone();
        self.loading = true;
        self.refresh_history_flags();
        Ok(self.url.clone())
    }
    fn refresh_history_flags(&mut self) {
        self.can_go_back = self.history_index > 0;
        self.can_go_forward = self.history_index + 1 < self.history.len();
    }
}

pub const DEFAULT_SEARCH_ENGINE: &str = "https://www.bing.com/search?q=";

pub fn normalize_target(input: &str) -> CoreResult<String> {
    normalize_target_with_search(input, DEFAULT_SEARCH_ENGINE)
}

pub fn normalize_target_with_search(input: &str, search_engine: &str) -> CoreResult<String> {
    let input = input.trim();
    if input.is_empty() {
        return Err(CoreError::InvalidInput("empty address".into()));
    }
    if input.eq_ignore_ascii_case("about:blank") {
        return Ok("about:blank".into());
    }
    let candidate = if input.contains("://") {
        input.to_string()
    } else if !looks_like_address(input) {
        format!("{search_engine}{}", urlencoding(input))
    } else {
        format!("https://{input}")
    };
    let parsed = Url::parse(&candidate).map_err(|e| CoreError::InvalidUrl(e.to_string()))?;
    match parsed.scheme() {
        "http" | "https" => Ok(parsed.to_string()),
        _ => Err(CoreError::SecurityBlocked(parsed.scheme().into())),
    }
}

fn looks_like_address(input: &str) -> bool {
    input.eq_ignore_ascii_case("localhost")
        || input.parse::<std::net::IpAddr>().is_ok()
        || input.contains('.')
        || input.contains(':')
}

fn urlencoding(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BrowserState {
    pub tabs: Vec<Tab>,
    pub active_tab_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BrowserSnapshot {
    pub tabs: Vec<Tab>,
    pub active_tab_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Favorite {
    pub id: Uuid,
    pub parent_id: Option<Uuid>,
    pub title: String,
    pub url: String,
    pub position: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: Uuid,
    pub url: String,
    pub title: String,
    pub visited_at: u64,
    pub visit_count: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum DownloadState {
    Pending,
    InProgress,
    Completed,
    Cancelled,
    Failed,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Download {
    pub id: Uuid,
    pub url: String,
    pub filename: String,
    pub path: String,
    pub state: DownloadState,
    pub bytes_total: Option<u64>,
    pub bytes_received: u64,
    pub created_at: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub homepage: String,
    pub search_engine: String,
    pub download_dir: String,
    pub restore_session: bool,
    pub zoom: f32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            homepage: "about:blank".into(),
            search_engine: DEFAULT_SEARCH_ENGINE.into(),
            download_dir: "Downloads".into(),
            restore_session: true,
            zoom: 1.0,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub tabs: Vec<Tab>,
    pub active_tab_id: Option<Uuid>,
}
