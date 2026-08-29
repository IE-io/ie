use crate::error::{CoreError, CoreResult};
use std::path::{Path, PathBuf};

pub fn validate_external_target(url: &str) -> CoreResult<()> {
    let lower = url.trim().to_ascii_lowercase();
    if [
        "javascript:",
        "data:",
        "vbscript:",
        "file:",
        "shell:",
        "ms-appx:",
    ]
    .iter()
    .any(|p| lower.starts_with(p))
    {
        return Err(CoreError::SecurityBlocked(
            "unsupported external protocol".into(),
        ));
    }
    Ok(())
}
pub fn safe_download_path(root: &Path, filename: &str) -> CoreResult<PathBuf> {
    let name = Path::new(filename)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .ok_or_else(|| CoreError::InvalidInput("invalid filename".into()))?;
    let clean = name.replace(['/', '\\', ':'], "_");
    let path = root.join(clean);
    if !path.starts_with(root) {
        return Err(CoreError::SecurityBlocked("path traversal".into()));
    }
    Ok(path)
}
