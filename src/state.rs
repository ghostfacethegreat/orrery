//! Persisted installation state.

use std::path::Path;

use serde_json::Value;

use crate::paths::Paths;

pub fn load_state(paths: &Paths) -> Value {
    read_json(&paths.state_file).unwrap_or_else(|| Value::Object(Default::default()))
}

pub fn save_state(state: &Value, paths: &Paths) -> std::io::Result<()> {
    write_json(&paths.state_file, state)
}

pub fn read_json(path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn write_json(path: &Path, value: &Value) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = format!("{}\n", serde_json::to_string_pretty(value)?);
    write_atomic(path, &text)
}

pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(
        ".orrery-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::write(&temporary, text)?;
    match std::fs::rename(&temporary, path) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = std::fs::remove_file(&temporary);
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let value = serde_json::json!({"version": "1.1.0", "tier": "minimal"});
        write_json(&path, &value).unwrap();
        assert_eq!(read_json(&path), Some(value));
    }
}
