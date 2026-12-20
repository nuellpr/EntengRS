use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CleanerCategoryScan {
    pub id: String,
    pub name: String,
    pub description: String,
    pub file_count: usize,
    pub total_bytes: u64,
    pub file_paths: Vec<PathBuf>,
}

/// Scans all 6 Windows cleaner categories in strict read-only mode (temp, prefetch, recycle bin,
/// Windows Update cache, thumbnail/icon cache, and error reports/logs).
pub fn scan_cleaner_categories() -> Vec<CleanerCategoryScan> {
    let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let local_app = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let temp_env = std::env::var("TEMP").unwrap_or_default();
    let program_data =
        std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".to_string());

    let mut categories = Vec::new();

    let mut temp_dirs = Vec::new();
    if !temp_env.is_empty() {
        temp_dirs.push(PathBuf::from(&temp_env));
    }
    temp_dirs.push(Path::new(&sys_root).join("Temp"));
    categories.push(scan_dirs(
        "temp",
        "File Sementara (Temp)",
        "File sementara aplikasi dan sistem di %TEMP% serta Windows\\Temp.",
        &temp_dirs,
        None,
    ));

    categories.push(scan_dirs(
        "prefetch",
        "Cache Prefetch",
        "Data prefetch aplikasi lama di C:\\Windows\\Prefetch.",
        &[Path::new(&sys_root).join("Prefetch")],
        None,
    ));

    categories.push(scan_dirs(
        "windows_update",
        "Cache Windows Update",
        "File instalasi unduhan Windows Update yang sudah selesai di SoftwareDistribution\\Download.",
        &[Path::new(&sys_root)
            .join("SoftwareDistribution")
            .join("Download")],
        None,
    ));

    let explorer_cache = if !local_app.is_empty() {
        vec![Path::new(&local_app)
            .join("Microsoft")
            .join("Windows")
            .join("Explorer")]
    } else {
        Vec::new()
    };
    categories.push(scan_dirs(
        "thumbnails",
        "Cache Thumbnail & Ikon",
        "Database cache thumbnail dan ikon Explorer (iconcache_*.db / thumbcache_*.db).",
        &explorer_cache,
        Some(&["iconcache_", "thumbcache_"]),
    ));

    let mut wer_dirs = vec![Path::new(&program_data)
        .join("Microsoft")
        .join("Windows")
        .join("WER")];
    if !local_app.is_empty() {
        wer_dirs.push(
            Path::new(&local_app)
                .join("Microsoft")
                .join("Windows")
                .join("WER"),
        );
    }
    categories.push(scan_dirs(
        "error_reports",
        "Laporan Error & Crash Log",
        "File Windows Error Reporting (WER) dan dump lama.",
        &wer_dirs,
        None,
    ));

    categories.push(scan_dirs(
        "recycle_bin",
        "Recycle Bin ($Recycle.Bin)",
        "File terhapus sementara yang masih tersimpan di Recycle Bin sistem.",
        &[PathBuf::from(r"C:\$Recycle.Bin")],
        None,
    ));

    categories
}

pub fn scan_dirs(
    id: &str,
    name: &str,
    description: &str,
    dirs: &[PathBuf],
    prefix_filter: Option<&[&str]>,
) -> CleanerCategoryScan {
    let mut file_paths = Vec::new();
    let mut total_bytes: u64 = 0;

    for dir in dirs {
        collect_dir_files(dir, prefix_filter, &mut file_paths, &mut total_bytes, 0);
    }

    CleanerCategoryScan {
        id: id.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        file_count: file_paths.len(),
        total_bytes,
        file_paths,
    }
}

fn collect_dir_files(
    dir: &Path,
    prefix_filter: Option<&[&str]>,
    out_paths: &mut Vec<PathBuf>,
    out_bytes: &mut u64,
    depth: usize,
) {
    if depth > 4 || !dir.exists() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out_paths.len() >= 1500 {
            break;
        }
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_file() {
            if let Some(prefixes) = prefix_filter {
                let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if !prefixes.iter().any(|p| fname.starts_with(p)) {
                    continue;
                }
            }
            *out_bytes = out_bytes.saturating_add(meta.len());
            out_paths.push(path);
        } else if meta.is_dir() {
            collect_dir_files(&path, prefix_filter, out_paths, out_bytes, depth + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_dirs_counts_files_and_bytes_read_only() {
        let dir = tempfile::tempdir().unwrap();
        let f1 = dir.path().join("iconcache_32.db");
        let f2 = dir.path().join("other.txt");
        std::fs::write(&f1, b"1234567890").unwrap();
        std::fs::write(&f2, b"ignored").unwrap();

        let filtered = scan_dirs(
            "thumbnails",
            "Thumbnails",
            "desc",
            &[dir.path().to_path_buf()],
            Some(&["iconcache_"]),
        );
        assert_eq!(filtered.file_count, 1);
        assert_eq!(filtered.total_bytes, 10);

        let all = scan_dirs("temp", "Temp", "desc", &[dir.path().to_path_buf()], None);
        assert_eq!(all.file_count, 2);
        assert_eq!(all.total_bytes, 17);
    }
}
