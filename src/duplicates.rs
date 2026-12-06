//! Exact, content-based duplicates. No model inference and no permanent deletion.
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File, Metadata, OpenOptions},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::Instant,
};
use walkdir::WalkDir;

#[derive(Clone, Debug, Serialize)]
pub struct DuplicateFile {
    pub path: String,
    pub size: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct DuplicateGroup {
    pub hash: String,
    pub files: Vec<DuplicateFile>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DuplicateReport {
    pub scan_id: u64,
    pub scanned: usize,
    pub failed: usize,
    pub elapsed_ms: u64,
    pub groups: Vec<DuplicateGroup>,
    pub errors: Vec<String>,
}

#[derive(Clone, Serialize)]
pub struct DuplicateProgress {
    pub processed: usize,
    pub total: usize,
}

#[derive(Debug, Serialize)]
pub struct RecycleFailure {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct RecycleOutcome {
    pub removed: Vec<String>,
    pub failures: Vec<RecycleFailure>,
    pub report: DuplicateReport,
}

#[derive(Debug)]
pub struct DuplicateSnapshot {
    root: PathBuf,
    pub report: DuplicateReport,
}

fn is_link(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Exclude junctions and other reparse points as well as symbolic links.
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

fn verify_path(path: &Path, root: &Path) -> Result<()> {
    ensure!(
        path.is_absolute(),
        "Đường dẫn ảnh phải là đường dẫn tuyệt đối."
    );
    for ancestor in path.ancestors() {
        ensure!(
            !is_link(&fs::symlink_metadata(ancestor)?),
            "Không xử lý liên kết hoặc junction: {}",
            path.display()
        );
    }
    ensure!(
        fs::symlink_metadata(path)?.is_file(),
        "Không phải tệp ảnh: {}",
        path.display()
    );
    let canonical = fs::canonicalize(path)?;
    ensure!(
        canonical.starts_with(root) && canonical != root,
        "Tệp nằm ngoài thư mục đã quét."
    );
    Ok(())
}

fn open_checked(path: &Path, root: &Path, keeper: bool) -> Result<File> {
    verify_path(path, root)?;
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Keep the retained file locked against writes and deletes. A candidate
        // allows the shell to move it, but cannot be written during verification.
        options.share_mode(if keeper { 1 } else { 1 | 4 });
    }
    #[cfg(not(windows))]
    let _ = keeper;
    options
        .open(path)
        .with_context(|| format!("Không thể mở tệp: {}", path.display()))
}

fn file_hash(file: &mut File) -> Result<String> {
    file.seek(SeekFrom::Start(0))?;
    let before = file.metadata()?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 65536];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let after = file.metadata()?;
    ensure!(
        before.len() == after.len() && before.modified()? == after.modified()?,
        "Tệp thay đổi trong lúc kiểm tra. Hãy quét lại."
    );
    Ok(format!("{:x}", hasher.finalize()))
}

pub fn scan_duplicates(
    directory: &Path,
    scan_id: u64,
    mut progress: impl FnMut(DuplicateProgress),
) -> Result<DuplicateSnapshot> {
    ensure!(
        directory.is_absolute() && directory.is_dir(),
        "Hãy chọn một thư mục ảnh hợp lệ."
    );
    let root = fs::canonicalize(directory)?;
    let started = Instant::now();
    let mut paths = Vec::new();
    let mut errors = Vec::new();
    for entry in WalkDir::new(directory).follow_links(false) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                errors.push(error.to_string());
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let extension = entry
            .path()
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(
            extension.as_str(),
            "jpg" | "jpeg" | "png" | "webp" | "bmp" | "tif" | "tiff"
        ) {
            paths.push(entry.into_path());
        }
        ensure!(
            paths.len() <= 500,
            "Mỗi lần quét hỗ trợ tối đa 500 ảnh. Hãy chọn thư mục nhỏ hơn."
        );
    }
    paths.sort();
    let total = paths.len();
    progress(DuplicateProgress {
        processed: 0,
        total,
    });
    let mut groups: BTreeMap<String, Vec<DuplicateFile>> = BTreeMap::new();
    let mut scanned = 0;
    let mut failed = 0;
    for (index, path) in paths.iter().enumerate() {
        let read = (|| -> Result<(String, u64)> {
            let mut file = open_checked(path, &root, true)?;
            let hash = file_hash(&mut file)?;
            Ok((hash, file.metadata()?.len()))
        })();
        match read {
            Ok((hash, size)) => {
                scanned += 1;
                groups.entry(hash).or_default().push(DuplicateFile {
                    path: path.to_string_lossy().into_owned(),
                    size,
                });
            }
            Err(error) => {
                failed += 1;
                errors.push(format!("{}: {error}", path.display()));
            }
        }
        progress(DuplicateProgress {
            processed: index + 1,
            total,
        });
    }
    let mut groups: Vec<_> = groups
        .into_iter()
        .filter(|(_, files)| files.len() > 1)
        .map(|(hash, files)| DuplicateGroup { hash, files })
        .collect();
    groups.sort_by(|a, b| {
        b.files
            .len()
            .cmp(&a.files.len())
            .then(a.files[0].path.cmp(&b.files[0].path))
    });
    Ok(DuplicateSnapshot {
        root,
        report: DuplicateReport {
            scan_id,
            scanned,
            failed,
            elapsed_ms: started.elapsed().as_millis() as u64,
            groups,
            errors,
        },
    })
}

impl DuplicateSnapshot {
    /// Only paths from the current server-side group can be recycled. The caller
    /// cannot supply arbitrary deletion paths, and one verified copy is retained.
    pub fn recycle_group(
        &mut self,
        hash: &str,
        keep_path: &str,
        mut recycle: impl FnMut(&Path) -> Result<()>,
    ) -> Result<RecycleOutcome> {
        let group = self
            .report
            .groups
            .iter()
            .find(|group| group.hash == hash)
            .context("Nhóm ảnh không còn tồn tại. Hãy quét lại.")?
            .clone();
        ensure!(group.files.len() >= 2, "Nhóm phải còn ít nhất hai bản sao.");
        ensure!(
            group.files.iter().any(|file| file.path == keep_path),
            "Ảnh giữ lại không thuộc nhóm đã quét."
        );
        let keep = Path::new(keep_path);
        let mut keeper = open_checked(keep, &self.root, true)?;
        ensure!(
            file_hash(&mut keeper)? == hash,
            "Ảnh giữ lại đã thay đổi. Không chuyển tệp nào; hãy quét lại."
        );

        // Verify every candidate before performing any mutation.
        for entry in group.files.iter().filter(|entry| entry.path != keep_path) {
            let mut candidate = open_checked(Path::new(&entry.path), &self.root, false)?;
            ensure!(
                file_hash(&mut candidate)? == hash,
                "Ảnh đã thay đổi: {}. Không chuyển tệp nào; hãy quét lại.",
                entry.path
            );
        }

        let mut removed = Vec::new();
        let mut failures = Vec::new();
        for entry in group.files.iter().filter(|entry| entry.path != keep_path) {
            let path = Path::new(&entry.path);
            let moved = (|| -> Result<()> {
                verify_path(keep, &self.root)?;
                ensure!(
                    file_hash(&mut keeper)? == hash,
                    "Ảnh giữ lại đã thay đổi; dừng dọn bản trùng."
                );
                let mut candidate = open_checked(path, &self.root, false)?;
                ensure!(
                    file_hash(&mut candidate)? == hash,
                    "Ảnh đã thay đổi; hãy quét lại."
                );
                recycle(path)?;
                ensure!(
                    !path.try_exists()?,
                    "Tệp vẫn còn tại vị trí cũ; thao tác đã bị hủy hoặc chưa hoàn tất."
                );
                Ok(())
            })();
            match moved {
                Ok(()) => removed.push(entry.path.clone()),
                Err(error) => {
                    // Shell operations can complete a move yet report an error.
                    // Invalidate stale UI paths even in this partial-success case.
                    if matches!(path.try_exists(), Ok(false)) {
                        removed.push(entry.path.clone());
                    }
                    failures.push(RecycleFailure {
                        path: entry.path.clone(),
                        message: error.to_string(),
                    });
                }
            }
        }
        let removed_paths: HashSet<_> = removed.iter().collect();
        for group in &mut self.report.groups {
            group
                .files
                .retain(|file| !removed_paths.contains(&file.path));
        }
        self.report.groups.retain(|group| group.files.len() > 1);
        Ok(RecycleOutcome {
            removed,
            failures,
            report: self.report.clone(),
        })
    }
}

#[cfg(test)]
mod tests;
