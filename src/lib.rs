//! SigmaOS-gtk-plus — GTK widget-toolkit inventory and diagnostics.
//!
//! Detects GTK2/3/4 runtime libraries, pkg-config metadata,
//! running GTK processes, display server, and theme engines.
//! Inspired by GTK's own versioning (GTK_MAJOR.MINOR.MICRO)
//! and Debian libgtk packaging.

use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct GtkLib {
    pub major: u32,
    pub path: String,
    pub version: Option<String>, // from filename .so.MAJOR.MINOR.MICRO
}

#[derive(Debug, Clone)]
pub struct GtkStack {
    pub libs: Vec<GtkLib>,
    pub pkg_config_versions: BTreeMap<String, String>,
    pub running_apps: Vec<String>,
    pub display: String, // "x11" | "wayland" | "unknown"
    pub session_type: String,
    pub findings: Vec<String>,
}

/// Extract GTK major version from a lib path like
/// libgtk-3.so.0.2409.32 → 3.
pub fn gtk_major_of(path: &str) -> Option<u32> {
    let fname = path.rsplit('/').next()?;
    let rest = fname.strip_prefix("libgtk-")?;
    let end = rest.find('.').unwrap_or(rest.len());
    rest[..end].parse().ok()
}

/// Parse a .so version tail "0.2409.32" → (0,2409,32).
pub fn parse_so_version(path: &str) -> Option<(u32, u32, u32)> {
    let fname = path.rsplit('/').next()?;
    let so = fname.rfind(".so.")? + 4;
    let tail = &fname[so..];
    let parts: Vec<&str> = tail.split('.').collect();
    if parts.len() >= 3 {
        Some((
            parts[0].parse().ok()?,
            parts[1].parse().ok()?,
            parts[2].parse().ok()?,
        ))
    } else {
        None
    }
}

/// Scan lib dirs for libgtk-*.so* entries.
pub fn scan_libs(root: &Path, libdirs: &[&str]) -> Vec<GtkLib> {
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for base in libdirs {
        let dir = root.join(base.trim_start_matches('/'));
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if !(n.starts_with("libgtk-") && n.contains(".so")) {
                continue;
            }
            // skip dev symlinks libgtk-3.so → prefer versioned .so.X
            if n.ends_with(".so") {
                continue;
            }
            let major = match gtk_major_of(&n) {
                Some(m) => m,
                None => continue,
            };
            let p = e.path().to_string_lossy().to_string();
            if seen.insert((major, p.clone())) {
                out.push(GtkLib {
                    major,
                    path: p,
                    version: parse_so_version(&n).map(|(a, b, c)| format!("{a}.{b}.{c}")),
                });
            }
        }
    }
    out.sort_by(|a, b| a.major.cmp(&b.major).then(a.path.cmp(&b.path)));
    out
}

/// Detect GTK versions present (highest .so per major).
pub fn versions_present(libs: &[GtkLib]) -> Vec<u32> {
    let mut v: Vec<u32> = libs.iter().map(|l| l.major).collect();
    v.sort_unstable();
    v.dedup();
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn major_detect() {
        assert_eq!(gtk_major_of("libgtk-3.so.0.2409.32"), Some(3));
        assert_eq!(gtk_major_of("libgtk-4.so.1.1400.5"), Some(4));
        assert_eq!(gtk_major_of("libgtk2.so.0"), None);
    }

    #[test]
    fn so_version() {
        assert_eq!(
            parse_so_version("/x/libgtk-3.so.0.2409.32"),
            Some((0, 2409, 32))
        );
    }

    #[test]
    fn scans_and_dedups() {
        let r = std::env::temp_dir().join("gtk-scan");
        let d = r.join("usr/lib/x86_64-linux-gnu");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("libgtk-3.so.0.2409.32"), "").unwrap();
        fs::write(d.join("libgtk-3.so.0"), "").unwrap();
        fs::write(d.join("libgtk-4.so.1.1400.5"), "").unwrap();
        fs::write(d.join("libgtk-3.so"), "").unwrap(); // dev symlink skipped
        let libs = scan_libs(&r, &["/usr/lib/x86_64-linux-gnu"]);
        assert_eq!(libs.len(), 3); // two gtk3 .so.0/.so.0.2409 + one gtk4
        assert_eq!(versions_present(&libs), vec![3, 4]);
        fs::remove_dir_all(&r).ok();
    }
}
