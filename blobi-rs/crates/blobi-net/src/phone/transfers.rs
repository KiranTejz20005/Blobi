//! File/folder transfer helpers: outbound registration, zipping, folder sessions.
use super::util::{self, now_ms, AirDropTransfer};
use super::{FolderSession, PhoneService};
use std::fs;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

/// Hard cap for any single transfer (file, folder contents, or upload): 10 GB.
pub const MAX_TRANSFER_BYTES: u64 = 10 * 1024 * 1024 * 1024;

#[derive(Debug, Default)]
pub struct OutboundResult {
    pub items: Vec<AirDropTransfer>,
    pub errors: Vec<String>,
}

/// Recursively lists every file under a directory (symlinks skipped), sorted.
pub fn walk_directory(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let full = entry.path();
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_dir() {
                stack.push(full);
            } else if ft.is_file() {
                out.push(full);
            }
        }
    }
    out.sort();
    out
}

fn size_of_files(files: &[PathBuf]) -> u64 {
    files
        .iter()
        .filter_map(|f| fs::metadata(f).ok())
        .map(|m| m.len())
        .sum()
}

/// Folders sent to a phone before this start of Blobi: nothing offers their zips any more.
pub(super) fn forget_old_zips() {
    let ours = zip_directory_dir();
    let all = ours.parent().and_then(|d| fs::read_dir(d).ok());
    for old in all.into_iter().flatten().flatten().map(|e| e.path()) {
        if old != ours {
            let _ = fs::remove_dir_all(&old).or_else(|_| fs::remove_file(&old));
        }
    }
}

/// A folder of this run's own.
fn zip_directory_dir() -> PathBuf {
    let dir = std::env::temp_dir()
        .join("Blobi-zips")
        .join(std::process::id().to_string());
    let _ = fs::create_dir_all(&dir);
    dir
}

fn file_options(size: u64) -> zip::write::SimpleFileOptions {
    zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(6))
        .large_file(size >= 0xFFFF_FFFF)
}

fn add_file_to_zip<W: Write + Seek>(
    zw: &mut zip::ZipWriter<W>,
    file: &Path,
    name: &str,
) -> Result<(), String> {
    let size = fs::metadata(file).map(|m| m.len()).unwrap_or(0);
    zw.start_file(name, file_options(size))
        .map_err(|e| e.to_string())?;
    let mut f = fs::File::open(file).map_err(|e| e.to_string())?;
    std::io::copy(&mut f, zw).map_err(|e| e.to_string())?;
    Ok(())
}

/// Compresses a folder into a `.zip` (structure preserved under `<folder name>/`) and returns its path.
pub fn zip_directory(folder: &Path, files: &[PathBuf]) -> Result<PathBuf, String> {
    let folder_name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "folder".to_string());
    let zip_path = util::get_safe_file_path(&zip_directory_dir(), &format!("{folder_name}.zip"));
    let result = (|| -> Result<(), String> {
        let out = fs::File::create(&zip_path).map_err(|e| e.to_string())?;
        let mut zw = zip::ZipWriter::new(out);
        for file in files {
            let rel = file.strip_prefix(folder).unwrap_or(file);
            let rel: Vec<String> = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            add_file_to_zip(&mut zw, file, &format!("{}/{}", folder_name, rel.join("/")))?;
        }
        // Empty folders still produce a valid archive containing the folder entry.
        if files.is_empty() {
            zw.add_directory(
                format!("{folder_name}/"),
                zip::write::SimpleFileOptions::default(),
            )
            .map_err(|e| e.to_string())?;
        }
        zw.finish().map_err(|e| e.to_string())?;
        Ok(())
    })();
    match result {
        Ok(()) => Ok(zip_path),
        Err(e) => {
            let _ = fs::remove_file(&zip_path);
            Err(e)
        }
    }
}

/// Streams `folder` as a zip into `writer` (non-seekable); used by `/api/files/:id` for received folders.
pub fn zip_directory_to_writer<W: Write>(folder: &Path, writer: W) -> Result<(), String> {
    let base = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut zw = zip::ZipWriter::new_stream(writer);
    let files = walk_directory(folder);
    for file in &files {
        let rel = file.strip_prefix(folder).unwrap_or(file);
        let rel: Vec<String> = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        let name = if base.is_empty() {
            rel.join("/")
        } else {
            format!("{}/{}", base, rel.join("/"))
        };
        let size = fs::metadata(file).map(|m| m.len()).unwrap_or(0);
        zw.start_file(name, file_options(size))
            .map_err(|e| e.to_string())?;
        let mut f = fs::File::open(file).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = f.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            zw.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        }
    }
    zw.finish().map_err(|e| e.to_string())?;
    Ok(())
}

impl PhoneService {
    /// `getFolderSession`: finds or creates the folder an in-flight folder upload lands in.
    pub(crate) fn folder_session_dir(&self, session_id: &str, folder_name: &str) -> (PathBuf, u64) {
        {
            let s = self.state.lock().unwrap();
            if let Some(f) = s.folder_sessions.get(session_id) {
                return (f.dir.clone(), f.bytes);
            }
        }
        let cleaned = util::clean_segment(util::basename(folder_name));
        let name = if cleaned.is_empty() {
            "Folder".to_string()
        } else {
            cleaned
        };
        let dir = util::get_safe_file_path(&self.drop_directory(), &name);
        let _ = fs::create_dir_all(&dir);
        let session = FolderSession {
            name: util::basename(&dir.to_string_lossy()).to_string(),
            dir: dir.clone(),
            bytes: 0,
            files: 0,
        };
        self.state
            .lock()
            .unwrap()
            .folder_sessions
            .insert(session_id.to_string(), session);
        (dir, 0)
    }

    /// `registerOutboundFile`
    pub fn register_outbound_file(
        &self,
        file_path: &str,
        display_name: Option<&str>,
    ) -> Option<AirDropTransfer> {
        let meta = fs::metadata(file_path).ok()?;
        if meta.is_dir() {
            return None;
        }
        let name = display_name
            .map(str::to_string)
            .unwrap_or_else(|| util::basename(file_path).to_string());
        let id = uuid::Uuid::new_v4().to_string();
        let token = self.token();
        let item = AirDropTransfer {
            id: id.clone(),
            mime_type: util::get_mime_type(&name),
            name,
            size: meta.len(),
            sender: "laptop".into(),
            timestamp: now_ms(),
            file_path: Some(file_path.to_string()),
            download_url: format!("/api/files/{id}?token={token}"),
        };
        self.add_transfer(item.clone());
        self.broadcast_transfer(&item);
        Some(item)
    }

    /// `registerOutboundPath`: a file, or a folder compressed into one `.zip`.
    /// Anything over 10 GB is rejected with an error message instead of being sent.
    pub async fn register_outbound_path(&self, target: &str) -> OutboundResult {
        let mut result = OutboundResult::default();
        let target_path = PathBuf::from(target);
        let Ok(meta) = fs::metadata(&target_path) else {
            return result;
        };
        let name = util::basename(target).to_string();
        let limit_msg = format!("{name} exceeds the 10 GB transfer limit");

        if !meta.is_dir() {
            if meta.len() > MAX_TRANSFER_BYTES {
                result.errors.push(limit_msg);
                return result;
            }
            if let Some(item) = self.register_outbound_file(target, None) {
                result.items.push(item);
            }
            return result;
        }

        let files = walk_directory(&target_path);
        if size_of_files(&files) > MAX_TRANSFER_BYTES {
            result.errors.push(limit_msg);
            return result;
        }
        let tp = target_path.clone();
        let zipped = tokio::task::spawn_blocking(move || zip_directory(&tp, &files)).await;
        match zipped {
            Ok(Ok(zip_path)) => {
                if fs::metadata(&zip_path).map(|m| m.len()).unwrap_or(0) > MAX_TRANSFER_BYTES {
                    let _ = fs::remove_file(&zip_path);
                    result.errors.push(limit_msg);
                    return result;
                }
                if let Some(item) = self.register_outbound_file(&zip_path.to_string_lossy(), None) {
                    result.items.push(item);
                }
            }
            Ok(Err(e)) => result.errors.push(format!("Could not zip {name}: {e}")),
            Err(e) => result.errors.push(format!("Could not zip {name}: {e}")),
        }
        result
    }
}
