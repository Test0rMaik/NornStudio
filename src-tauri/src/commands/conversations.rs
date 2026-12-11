//! Chat history on disk. The webview's localStorage quota is fixed by the
//! platform and too small for heavy histories (QuotaExceededError), so the
//! conversation list lives in one JSON document in the config dir instead.
//! Every write is atomic (sibling temp + rename), so a crash mid-write cannot
//! destroy the previous history; a document the frontend cannot parse is set
//! aside, never overwritten. The payload is opaque here — the store's
//! conversation shape carries UI metadata the wire types do not — mirroring
//! the checkpoints module.

use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager as _};

/// Backstop for the document size: the frontend evicts by conversation count,
/// but a runaway history must not fill the disk without a visible error.
const MAX_STORE_BYTES: usize = 512 * 1024 * 1024;

fn store_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("cannot resolve config dir: {e}"))?;
    Ok(dir.join("conversations.json"))
}

/// The stored history as raw JSON; None when nothing was ever stored. An
/// unreadable document (as opposed to a missing one) is an error: the frontend
/// must not overwrite bytes it could not read.
#[tauri::command]
pub async fn conversations_load(app: AppHandle) -> Result<Option<String>, String> {
    tokio::task::spawn_blocking(move || {
        let path = store_path(&app)?;
        match std::fs::read_to_string(&path) {
            Ok(s) => Ok(Some(s)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("cannot read chat history: {e}")),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Replaces the stored history atomically with `json`.
#[tauri::command]
pub async fn conversations_save(app: AppHandle, json: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let path = store_path(&app)?;
        write_store_atomic(&path, json.as_bytes())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Moves a document the frontend could not parse aside, so the next save
/// cannot overwrite it; the bytes stay inspectable next to the store.
#[tauri::command]
pub async fn conversations_set_aside(app: AppHandle) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let path = store_path(&app)?;
        set_store_aside(&path)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn write_store_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if bytes.len() > MAX_STORE_BYTES {
        return Err(format!(
            "chat history too large ({} bytes > {MAX_STORE_BYTES} byte limit)",
            bytes.len()
        ));
    }
    let dir = path.parent().ok_or("config dir vanished")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create config dir: {e}"))?;
    let temp = tempfile::NamedTempFile::new_in(dir)
        .map_err(|e| format!("cannot create temp file: {e}"))?;
    std::fs::write(temp.path(), bytes).map_err(|e| format!("cannot write temp file: {e}"))?;
    temp.persist(path)
        .map_err(|e| format!("cannot replace {}: {e}", path.display()))?;
    Ok(())
}

fn set_store_aside(path: &Path) -> Result<(), String> {
    let aside = path.with_extension("json.unreadable");
    match std::fs::rename(path, &aside) {
        Ok(()) => Ok(()),
        // Already gone: nothing to set aside, nothing to protect.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("cannot set chat history aside: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_round_trips_and_replaces_atomically() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("conversations.json");
        write_store_atomic(&path, b"[]").unwrap();
        write_store_atomic(&path, b"[{\"id\":\"a\"}]").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[{\"id\":\"a\"}]");
        // No temp file left behind next to the store.
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains("tmp"))
            .collect();
        assert!(leftovers.is_empty());
    }

    #[test]
    fn store_rejects_oversized_documents() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("conversations.json");
        let big = vec![b'x'; MAX_STORE_BYTES + 1];
        let err = write_store_atomic(&path, &big).unwrap_err();
        assert!(err.contains("too large"));
        assert!(!path.exists());
    }

    #[test]
    fn set_aside_moves_the_document_and_tolerates_missing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("conversations.json");
        std::fs::write(&path, "{ not json").unwrap();
        set_store_aside(&path).unwrap();
        assert!(!path.exists());
        assert_eq!(
            std::fs::read_to_string(dir.path().join("conversations.json.unreadable")).unwrap(),
            "{ not json"
        );
        // A missing store is not an error: there is nothing to protect.
        set_store_aside(&path).unwrap();
    }
}
