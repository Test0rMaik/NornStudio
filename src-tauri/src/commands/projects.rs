//! Project folders under the fixed work base (0.33.0). The work base is a
//! once-set app setting (the frontend stores it); this command turns a name
//! into a folder under it — and never anywhere else: the name is one plain
//! component, and the folder that lands is verified to be inside the base
//! before its path is handed out.

use std::path::Path;

/// Longest folder name accepted (in characters).
const MAX_NAME: usize = 64;

/// Windows device names: a folder with one of these stems refers to the
/// device on Windows, so the name is refused everywhere, not only there.
const RESERVED_WINDOWS: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// A folder name that can never leave the base: one plain component — no
/// separators, no dot components, no control characters. The charset stays
/// permissive (spaces and Unicode are ordinary in folder names); what
/// matters is that the name joins the base without escaping it. Windows
/// trims trailing dots and spaces, which would silently rename the folder
/// onto another one, so those endings are refused too.
fn valid_folder_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("the project name must not be empty".into());
    }
    if name.chars().count() > MAX_NAME {
        return Err(format!(
            "the project name must be at most {MAX_NAME} characters"
        ));
    }
    if name == "." || name == ".." {
        return Err("the project name must not be a path component".into());
    }
    if name.contains('/') || name.contains('\\') {
        return Err("the project name must not contain path separators".into());
    }
    if name.chars().any(|c| c.is_control()) {
        return Err("the project name must not contain control characters".into());
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err("the project name must not end with a dot or a space".into());
    }
    // The reserved check looks at the stem before the first dot, the way
    // Windows resolves device names ("nul.txt" is still NUL).
    let stem = name.split('.').next().unwrap_or(name);
    if RESERVED_WINDOWS.contains(&stem.to_ascii_uppercase().as_str()) {
        return Err(format!("{name} is a reserved name"));
    }
    Ok(())
}

/// Creates `<base>/<name>` and returns its absolute path.
fn create_in_base_blocking(base: &str, name: &str) -> Result<String, String> {
    valid_folder_name(name)?;
    let base_path = Path::new(base);
    if !base_path.is_absolute() {
        return Err("the work base must be an absolute path".into());
    }
    if !base_path.is_dir() {
        return Err("the work base does not exist".into());
    }
    let target = base_path.join(name);
    // create_dir (not create_dir_all) fails atomically when the name is
    // taken — the refusal needs no check that a race could slip between.
    std::fs::create_dir(&target).map_err(|e| format!("could not create the folder: {e}"))?;
    // Defence in depth: the base may be a symlink and the filesystem
    // case-insensitive, so verify where the folder really landed before
    // handing a path out that the app will treat as the project's identity.
    let real_base = base_path
        .canonicalize()
        .map_err(|e| format!("could not resolve the work base: {e}"))?;
    let real_target = target
        .canonicalize()
        .map_err(|e| format!("could not resolve the new folder: {e}"))?;
    if !real_target.starts_with(&real_base) {
        let _ = std::fs::remove_dir(&target);
        return Err("the new folder is not inside the work base".into());
    }
    Ok(target.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn project_create(base: String, name: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || create_in_base_blocking(&base, &name))
        .await
        .map_err(|e| format!("create task failed: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_names_pass() {
        assert!(valid_folder_name("my-project").is_ok());
        assert!(valid_folder_name("My Project 2").is_ok());
        assert!(valid_folder_name("projekt_2026").is_ok());
        assert!(valid_folder_name("café").is_ok());
        assert!(valid_folder_name("my.project").is_ok());
        assert!(valid_folder_name(&"a".repeat(MAX_NAME)).is_ok());
    }

    #[test]
    fn escapes_and_separators_fail() {
        assert!(valid_folder_name("").is_err());
        assert!(valid_folder_name(".").is_err());
        assert!(valid_folder_name("..").is_err());
        assert!(valid_folder_name("a/b").is_err());
        assert!(valid_folder_name("a\\b").is_err());
        assert!(valid_folder_name("../x").is_err());
        assert!(valid_folder_name("/abs").is_err());
        assert!(valid_folder_name("C:\\x").is_err());
    }

    #[test]
    fn control_chars_and_length_fail() {
        assert!(valid_folder_name("a\nb").is_err());
        assert!(valid_folder_name("a\tb").is_err());
        assert!(valid_folder_name("x\0y").is_err());
        assert!(valid_folder_name(&"a".repeat(MAX_NAME + 1)).is_err());
    }

    #[test]
    fn windows_reserved_fail() {
        for r in ["CON", "con", "NUL", "nul.txt", "COM1", "LPT9"] {
            assert!(valid_folder_name(r).is_err(), "{r} must be rejected");
        }
        // The same stem inside a longer name is ordinary.
        assert!(valid_folder_name("console").is_ok());
        assert!(valid_folder_name("my-nul-tool").is_ok());
    }

    #[test]
    fn trailing_dot_or_space_fail() {
        assert!(valid_folder_name("proj.").is_err());
        assert!(valid_folder_name("proj ").is_err());
    }

    #[test]
    fn creates_under_base_and_refuses_existing() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().to_string_lossy().into_owned();
        let made = create_in_base_blocking(&base, "new-proj").unwrap();
        let made_path = Path::new(&made);
        assert!(made_path.is_dir());
        assert!(made_path.is_absolute());
        assert_eq!(made_path.parent(), Some(dir.path()));
        // The name is taken: refuse, never clobber.
        assert!(create_in_base_blocking(&base, "new-proj").is_err());
    }

    #[test]
    fn relative_or_missing_base_fails() {
        assert!(create_in_base_blocking("relative/base", "x").is_err());
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("gone");
        assert!(create_in_base_blocking(&missing.to_string_lossy(), "x").is_err());
    }

    #[test]
    fn a_bad_name_never_touches_the_base() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().to_string_lossy().into_owned();
        assert!(create_in_base_blocking(&base, "../escape").is_err());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    // Making a link needs extra rights on Windows.
    #[cfg(unix)]
    #[test]
    fn a_symlinked_base_still_works() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        std::fs::create_dir_all(&real).unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let made = create_in_base_blocking(&link.to_string_lossy(), "proj").unwrap();
        assert!(Path::new(&made).is_dir());
        assert!(real.join("proj").is_dir());
    }
}
