use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};

const VERSION: &str = "2.0.1";
const MANIFEST_DIR: &str = "/var/lib/orion-apps";
const APPS_DIR: &str = "/usr/share/applications";

fn is_root() -> bool {
    if let Ok(status) = fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("Uid:") {
                let parts: Vec<&str> = rest.split_whitespace().collect();
                if parts.len() >= 2 && parts[1] == "0" {
                    return true;
                }
            }
        }
    }
    false
}

fn ensure_root_or_reexec(args: &[String]) {
    if is_root() {
        return;
    }
    let exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("/usr/bin/orion-remove"));
    let status = Command::new("sudo")
        .arg(exe)
        .args(&args[1..])
        .status();
    match status {
        Ok(s) => process::exit(s.code().unwrap_or(1)),
        Err(e) => {
            eprintln!("ERRO: execute como root ou via sudo ({})", e);
            process::exit(1);
        }
    }
}

fn list_manifests() -> Vec<String> {
    let mut apps = Vec::new();
    if let Ok(entries) = fs::read_dir(MANIFEST_DIR) {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) == Some("manifest") {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    apps.push(stem.to_string());
                }
            }
        }
    }
    apps.sort();
    apps
}

fn parse_manifest_val(content: &str, key: &str) -> Option<String> {
    let prefix = format!("{}=", key);
    for line in content.lines() {
        if let Some(val) = line.trim().strip_prefix(&prefix) {
            let clean = val.trim().trim_matches('"').trim_matches('\'').to_string();
            if !clean.is_empty() {
                return Some(clean);
            }
        }
    }
    None
}

fn run_quiet(cmd: &str, args: &[&str]) {
    let _ = Command::new(cmd)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() >= 2 && (args[1] == "-v" || args[1] == "--version") {
        println!("orion-remove {} (Orion OS Mintaka)", VERSION);
        return;
    }
    if args.len() >= 2 && (args[1] == "-h" || args[1] == "--help") {
        println!("Orion Package Remover v{} — Orion OS (Mintaka)", VERSION);
        println!("Uso:");
        println!("  orion-remove           Lista aplicativos instalados");
        println!("  orion-remove <app>     Remove completamente o aplicativo");
        return;
    }

    if args.len() < 2 {
        let apps = list_manifests();
        if apps.is_empty() {
            println!("Nenhum aplicativo instalado via orion-install.");
        } else {
            println!("Aplicativos instalados via orion-install ({}):", apps.len());
            for a in apps {
                println!("  - {}", a);
            }
        }
        return;
    }

    ensure_root_or_reexec(&args);

    let query = &args[1];
    let apps = list_manifests();
    let matched = if apps.iter().any(|a| a == query) {
        Some(query.clone())
    } else {
        let ql = query.to_lowercase();
        apps.iter().find(|a| a.to_lowercase().contains(&ql)).cloned()
    };

    let Some(app_slug) = matched else {
        eprintln!("ERRO: aplicativo '{}' nao encontrado.", query);
        if !apps.is_empty() {
            eprintln!("Instalados atualmente:");
            for a in apps {
                eprintln!("  - {}", a);
            }
        }
        process::exit(1);
    };

    let manifest_path = PathBuf::from(format!("{}/{}.manifest", MANIFEST_DIR, app_slug));
    let Ok(content) = fs::read_to_string(&manifest_path) else {
        eprintln!("ERRO: falha ao ler manifesto {}", manifest_path.display());
        process::exit(1);
    };

    if let Some(dir) = parse_manifest_val(&content, "INSTALL_DIR") {
        if dir.starts_with("/opt/") && dir.len() > 5 {
            let _ = fs::remove_dir_all(&dir);
        }
    }
    if let Some(bin) = parse_manifest_val(&content, "BIN_LINK") {
        if bin.starts_with("/usr/local/bin/") || bin.starts_with("/usr/bin/") {
            let _ = fs::remove_file(&bin);
        }
    }
    if let Some(dt) = parse_manifest_val(&content, "DESKTOP_FILE") {
        if dt.starts_with("/usr/share/applications/") {
            let _ = fs::remove_file(&dt);
        }
    }
    if let Some(icon) = parse_manifest_val(&content, "ICON_PATH") {
        if icon != "application-x-executable" && Path::new(&icon).starts_with("/usr/share/pixmaps") {
            let _ = fs::remove_file(&icon);
        }
    }
    let _ = fs::remove_file(&manifest_path);

    run_quiet("update-desktop-database", &[APPS_DIR]);
    run_quiet("gtk-update-icon-cache", &["-q", "-t", "-f", "/usr/share/icons/hicolor"]);
    if let Ok(sudo_user) = env::var("SUDO_USER") {
        if !sudo_user.is_empty() && sudo_user != "root" {
            let cmd = "PATH=/opt/kf6/bin:/usr/bin:/bin XDG_RUNTIME_DIR=/run/user/$(id -u) kbuildsycoca6 2>/dev/null || true";
            run_quiet("su", &["-", &sudo_user, "-c", cmd]);
        }
    }

    println!("Aplicativo '{}' removido completamente.", app_slug);
}
