//! Exact copies and conservative whole-image variants. No AI inference or permanent deletion.
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File, Metadata, OpenOptions},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};
use walkdir::WalkDir;
mod visual;
use visual::VisualSignature;

#[derive(Clone, Debug, Serialize)]
pub struct DuplicateFile {
    pub path: String,
    pub size: u64,
    pub content_hash: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub format: Option<String>,
    pub sharpness: Option<f64>,
    pub jpeg_quantization: Option<f64>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DuplicateKind {
    Exact,
    Visual,
}

#[derive(Clone, Debug, Serialize)]
pub struct DuplicateGroup {
    /// Stable group identifier, not a shared content hash for visual groups.
    pub hash: String,
    pub files: Vec<DuplicateFile>,
    pub kind: DuplicateKind,
    pub minimum_similarity: Option<f64>,
    pub recommended_path: String,
    pub recommendation_reason: String,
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
    pub phase: &'static str,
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
    progress: impl FnMut(DuplicateProgress),
) -> Result<DuplicateSnapshot> {
    ensure!(
        directory.is_absolute() && directory.is_dir(),
        "Hãy chọn một thư mục ảnh hợp lệ."
    );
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
    scan_paths(directory, paths, errors, scan_id, progress)
}

/// Inspect exactly the shared library's discovered files, without walking the
/// folder again. Content is still verified before duplicate matching/deletion.
pub fn scan_duplicate_paths(
    directory: &Path,
    paths: &[PathBuf],
    scan_id: u64,
    progress: impl FnMut(DuplicateProgress),
) -> Result<DuplicateSnapshot> {
    scan_paths(directory, paths.to_vec(), Vec::new(), scan_id, progress)
}

fn scan_paths(
    directory: &Path,
    mut paths: Vec<PathBuf>,
    mut errors: Vec<String>,
    scan_id: u64,
    mut progress: impl FnMut(DuplicateProgress),
) -> Result<DuplicateSnapshot> {
    ensure!(
        directory.is_absolute() && directory.is_dir(),
        "Hãy chọn một thư mục ảnh hợp lệ."
    );
    let root = fs::canonicalize(directory)?;
    let started = Instant::now();
    paths.sort();
    paths.dedup();
    ensure!(
        paths.len() <= 500,
        "Mỗi lần quét hỗ trợ tối đa 500 ảnh. Hãy chọn thư mục nhỏ hơn."
    );
    let total = paths.len();
    progress(DuplicateProgress {
        processed: 0,
        total,
        phase: "reading",
    });
    let mut groups: BTreeMap<String, Vec<DuplicateFile>> = BTreeMap::new();
    let mut visuals: BTreeMap<String, Option<Arc<VisualSignature>>> = BTreeMap::new();
    let mut scanned = 0;
    let mut failed = 0;
    for (index, path) in paths.iter().enumerate() {
        let read = (|| -> Result<DuplicateFile> {
            let mut file = open_checked(path, &root, true)?;
            let hash = file_hash(&mut file)?;
            let size = file.metadata()?.len();
            if !visuals.contains_key(&hash) {
                let signature = (|| -> Result<VisualSignature> {
                    ensure!(
                        size <= 128 * 1024 * 1024,
                        "Tệp trên 128 MB chỉ được kiểm tra trùng file"
                    );
                    file.seek(SeekFrom::Start(0))?;
                    let mut bytes = Vec::new();
                    (&mut file)
                        .take(128 * 1024 * 1024 + 1)
                        .read_to_end(&mut bytes)?;
                    ensure!(
                        format!("{:x}", Sha256::digest(&bytes)) == hash,
                        "Tệp thay đổi trong lúc đọc ảnh"
                    );
                    VisualSignature::from_bytes(&bytes)
                })();
                let signature = match signature {
                    Ok(signature) => Some(Arc::new(signature)),
                    Err(error) => {
                        errors.push(format!(
                            "{}: {error}. Chỉ xét SHA-256 cho tệp này.",
                            path.display()
                        ));
                        None
                    }
                };
                visuals.insert(hash.clone(), signature);
            }
            let signature = visuals[&hash].as_deref();
            Ok(DuplicateFile {
                path: path.to_string_lossy().into_owned(),
                size,
                content_hash: hash.clone(),
                width: signature.map(|s| s.width),
                height: signature.map(|s| s.height),
                format: signature.map(|s| s.format.clone()),
                sharpness: signature.map(|s| s.sharpness),
                jpeg_quantization: signature.and_then(|s| s.jpeg_quantization),
            })
        })();
        match read {
            Ok(file) => {
                scanned += 1;
                groups
                    .entry(file.content_hash.clone())
                    .or_default()
                    .push(file);
            }
            Err(error) => {
                failed += 1;
                errors.push(format!("{}: {error}", path.display()));
            }
        }
        progress(DuplicateProgress {
            processed: index + 1,
            total,
            phase: "reading",
        });
    }
    // Group exact buckets first, then require every distinct version to match
    // every version already in its group. No transitive A~B~C chain merging.
    let mut combined: Vec<(DuplicateGroup, Vec<Arc<VisualSignature>>)> = Vec::new();
    let bucket_count = groups.len();
    for (index, (hash, files)) in groups.into_iter().enumerate() {
        progress(DuplicateProgress {
            processed: index,
            total: bucket_count,
            phase: "matching",
        });
        let signature = visuals[&hash].as_ref();
        let matched = signature.and_then(|signature| {
            combined.iter().enumerate().find_map(|(i, (_, members))| {
                if members.is_empty() {
                    return None;
                }
                let mut minimum = 1.0_f64;
                for member in members {
                    minimum = minimum.min(signature.similarity(member)?);
                }
                Some((i, minimum))
            })
        });
        if let Some((i, minimum)) = matched {
            let (group, members) = &mut combined[i];
            group.files.extend(files);
            group.kind = DuplicateKind::Visual;
            group.minimum_similarity = Some(group.minimum_similarity.unwrap_or(1.).min(minimum));
            members.push(Arc::clone(signature.unwrap()));
        } else {
            combined.push((
                DuplicateGroup {
                    hash,
                    files,
                    kind: DuplicateKind::Exact,
                    minimum_similarity: None,
                    recommended_path: String::new(),
                    recommendation_reason: String::new(),
                },
                signature.map(|s| vec![Arc::clone(s)]).unwrap_or_default(),
            ));
        }
    }
    let mut groups: Vec<_> = combined
        .into_iter()
        .map(|(group, _)| group)
        .filter(|g| g.files.len() > 1)
        .collect();
    for group in &mut groups {
        recommend_keeper(group);
    }
    groups.sort_by(|a, b| {
        b.files
            .len()
            .cmp(&a.files.len())
            .then(a.files[0].path.cmp(&b.files[0].path))
    });
    progress(DuplicateProgress {
        processed: total,
        total,
        phase: "complete",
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

fn recommend_keeper(group: &mut DuplicateGroup) {
    let best_sharpness = group
        .files
        .iter()
        .filter_map(|f| f.sharpness)
        .fold(0.0_f64, f64::max);
    group.files.sort_by(|a, b| {
        // Prefer the clearly sharper version. Among versions within 10% of
        // the best measured sharpness, retain the larger pixel dimensions.
        let sharp = |f: &DuplicateFile| f.sharpness.unwrap_or(0.);
        let comparable = |f: &DuplicateFile| sharp(f) >= best_sharpness * 0.90;
        let pixels =
            |f: &DuplicateFile| u64::from(f.width.unwrap_or(0)) * u64::from(f.height.unwrap_or(0));
        comparable(b)
            .cmp(&comparable(a))
            .then_with(|| {
                if comparable(a) && comparable(b) {
                    pixels(b).cmp(&pixels(a))
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .then_with(|| {
                if comparable(a) && comparable(b) {
                    a.jpeg_quantization
                        .unwrap_or(0.)
                        .total_cmp(&b.jpeg_quantization.unwrap_or(0.))
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .then_with(|| sharp(b).total_cmp(&sharp(a)))
            .then_with(|| pixels(b).cmp(&pixels(a)))
            .then_with(|| a.path.cmp(&b.path))
    });
    group.recommended_path = group.files[0].path.clone();
    group.recommendation_reason = if group.kind == DuplicateKind::Exact {
        "Các bản có nội dung tệp và chất lượng giống hệt nhau; chọn theo đường dẫn.".into()
    } else {
        "Ưu tiên độ nét đo ở cùng kích thước; trong các bản đạt ít nhất 90% độ nét tốt nhất, ưu tiên độ phân giải cao hơn, rồi ít mất dữ liệu do nén JPEG hơn. Đây là ước lượng chất lượng.".into()
    };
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
        let keep_entry = group
            .files
            .iter()
            .find(|file| file.path == keep_path)
            .context("Ảnh giữ lại không thuộc nhóm đã quét.")?;
        let keep = Path::new(keep_path);
        let mut keeper = open_checked(keep, &self.root, true)?;
        ensure!(
            file_hash(&mut keeper)? == keep_entry.content_hash,
            "Ảnh giữ lại đã thay đổi. Không chuyển tệp nào; hãy quét lại."
        );

        // Verify every candidate before performing any mutation.
        for entry in group.files.iter().filter(|entry| entry.path != keep_path) {
            let mut candidate = open_checked(Path::new(&entry.path), &self.root, false)?;
            ensure!(
                file_hash(&mut candidate)? == entry.content_hash,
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
                    file_hash(&mut keeper)? == keep_entry.content_hash,
                    "Ảnh giữ lại đã thay đổi; dừng dọn bản trùng."
                );
                let mut candidate = open_checked(path, &self.root, false)?;
                ensure!(
                    file_hash(&mut candidate)? == entry.content_hash,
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
        for group in &mut self.report.groups {
            if group
                .files
                .iter()
                .all(|f| f.content_hash == group.files[0].content_hash)
            {
                group.kind = DuplicateKind::Exact;
                group.minimum_similarity = None;
            }
            recommend_keeper(group);
        }
        Ok(RecycleOutcome {
            removed,
            failures,
            report: self.report.clone(),
        })
    }
}

#[cfg(test)]
mod tests;
