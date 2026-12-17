//! Atomic file writes: write to a temp file in the same directory, fsync, then rename.
//! A crash mid-write leaves the previous file intact instead of a torn write.

use std::{
    fs,
    io::{self, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "oxyn-data".to_string());
    let tmp_name = format!(".{file_name}.tmp-{}-{n}", std::process::id());
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let tmp = dir.join(tmp_name);

    let write_result = (|| -> io::Result<()> {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        match fs::rename(&tmp, path) {
            Ok(()) => Ok(()),
            Err(e) => {
                // Windows rename over an existing destination can fail in some
                // configurations. Move the existing file to a backup first and
                // restore it if the replacement fails, so a failure never
                // deletes the last good copy.
                if !path.exists() {
                    return Err(e);
                }
                let backup = dir.join(format!(".{file_name}.bak-{}-{n}", std::process::id()));
                let _ = fs::remove_file(&backup);
                fs::rename(path, &backup).map_err(|_| e)?;
                match fs::rename(&tmp, path) {
                    Ok(()) => {
                        let _ = fs::remove_file(&backup);
                        Ok(())
                    }
                    Err(rename_err) => {
                        let _ = fs::rename(&backup, path);
                        Err(rename_err)
                    }
                }
            }
        }
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    write_result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn test_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "oxyn-atomic-{tag}-{}-{}",
            std::process::id(),
            TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn atomic_write_replaces_and_leaves_no_temp() {
        let dir = test_dir("replace");
        let path = dir.join("data.json");
        atomic_write(&path, b"first").unwrap();
        atomic_write(&path, b"second-longer-content").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "second-longer-content");
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty(), "temp files left behind: {leftovers:?}");
        let _ = fs::remove_dir_all(&dir);
    }
}
