use sigmaos_gtk_plus::*;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

fn sh(cmd: &str) -> String {
    Command::new("sh")
        .arg("-c")
        .arg(cmd)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default()
}

fn main() {
    let libdirs = [
        "/usr/lib/x86_64-linux-gnu",
        "/lib/x86_64-linux-gnu",
        "/usr/lib64",
    ];
    let libs = scan_libs(Path::new("/"), &libdirs);
    println!("gtk libs: {}", libs.len());
    for l in libs.iter().take(8) {
        println!("  gtk-{} {}", l.major, l.version.as_deref().unwrap_or("?"));
    }
    // pkg-config probes
    let mut pkgs = BTreeMap::new();
    for p in [
        "gtk+-2.0",
        "gtk+-3.0",
        "gtk4",
        "libadwaita-1",
        "gtk-layer-shell-0",
    ] {
        let v = sh(&format!("pkg-config --modversion {p} 2>/dev/null"))
            .trim()
            .to_string();
        if !v.is_empty() {
            pkgs.insert(p.to_string(), v);
        }
    }
    println!("pkg-config: {:?}", pkgs);
    // running gtk processes
    let procs = sh("pgrep -af 'gtk|gnome|cinnamon|nemo|xed' 2>/dev/null | head -20");
    let apps: Vec<String> = procs
        .lines()
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();
    println!("gtk-ish processes: {}", apps.len());
    for a in apps.iter().take(8) {
        println!("  {a}");
    }
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "?".into());
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "?".into());
    println!("session: {session} desktop: {desktop}");
    let mut findings: Vec<String> = Vec::new();
    let majors = versions_present(&libs);
    if majors.contains(&4) && !pkgs.contains_key("gtk4") {
        findings.push("gtk4 runtime present but no .pc dev file".into());
    }
    if majors.is_empty() {
        findings.push("no GTK runtime detected".into());
    }
    if session == "x11" && majors.contains(&4) {
        findings.push("GTK4 on X11 (works but Wayland preferred)".into());
    }
    for f in &findings {
        println!("  ! {f}");
    }
}
