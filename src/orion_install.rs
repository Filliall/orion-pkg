use std::env;
use std::fs;
use std::io::Read;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};

const VERSION: &str = "2.0.1";
const MANIFEST_DIR: &str = "/var/lib/orion-apps";
const APPS_DIR: &str = "/usr/share/applications";
const PIXMAPS_DIR: &str = "/usr/share/pixmaps";
const BIN_DIR: &str = "/usr/local/bin";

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
    let exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("/usr/bin/orion-install"));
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

fn print_usage() {
    println!("Orion Package Integrator v{} — Orion OS (Mintaka)", VERSION);
    println!();
    println!("Uso:");
    println!("  orion-install <pacote>     Instala .deb, .rpm, .tar.*, .zip, .7z ou .AppImage");
    println!("  orion-install --list       Lista aplicativos instalados");
    println!("  orion-install --version    Exibe a versao");
    println!("  orion-remove <app>         Remove um aplicativo instalado");
}

fn list_installed() {
    let dir = Path::new(MANIFEST_DIR);
    if !dir.is_dir() {
        println!("Nenhum aplicativo instalado via orion-install.");
        return;
    }
    let mut apps: Vec<String> = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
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
    if apps.is_empty() {
        println!("Nenhum aplicativo instalado via orion-install.");
    } else {
        println!("Aplicativos instalados via orion-install ({}):", apps.len());
        for a in apps {
            println!("  - {}", a);
        }
    }
}

fn cmd_exists(cmd: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {} >/dev/null 2>&1", cmd)])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn run_ok(cmd: &str, args: &[&str], cwd: Option<&Path>) -> bool {
    let mut c = Command::new(cmd);
    c.args(args);
    if let Some(dir) = cwd {
        c.current_dir(dir);
    }
    c.status().map(|s| s.success()).unwrap_or(false)
}

fn run_quiet(cmd: &str, args: &[&str], cwd: Option<&Path>) -> bool {
    let mut c = Command::new(cmd);
    c.args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(dir) = cwd {
        c.current_dir(dir);
    }
    c.status().map(|s| s.success()).unwrap_or(false)
}

fn strip_archive_ext(filename: &str) -> String {
    let lower = filename.to_lowercase();
    for ext in [
        ".tar.gz", ".tar.xz", ".tar.bz2", ".tar.zst", ".tar.lz",
        ".tgz", ".txz", ".tbz2", ".tar",
        ".appimage", ".deb", ".rpm", ".zip", ".7z",
    ] {
        if lower.ends_with(ext) {
            return filename[..filename.len() - ext.len()].to_string();
        }
    }
    filename.to_string()
}

fn make_slug(raw: &str) -> String {
    let base = strip_archive_ext(raw);
    let mut cut = base.len();
    let bytes = base.as_bytes();
    for i in 0..bytes.len() {
        if (bytes[i] == b'-' || bytes[i] == b'_') && i + 1 < bytes.len() {
            let next = bytes[i + 1];
            if next.is_ascii_digit()
                || ((next == b'v' || next == b'V') && i + 2 < bytes.len() && bytes[i + 2].is_ascii_digit())
            {
                if i >= 2 {
                    cut = i;
                    break;
                }
            }
        }
    }
    let trimmed = &base[..cut];
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in trimmed.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        "orion-app".to_string()
    } else {
        out
    }
}

fn title_case(slug: &str) -> String {
    slug.split('-')
        .filter(|s| !s.is_empty())
        .map(|w| {
            let mut cs = w.chars();
            match cs.next() {
                None => String::new(),
                Some(f) => f.to_uppercase().collect::<String>() + cs.as_str(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn walk_files(root: &Path, max_depth: usize, out: &mut Vec<PathBuf>) {
    fn rec(dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<PathBuf>) {
        if depth > max_depth {
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else { continue };
            if meta.file_type().is_symlink() {
                out.push(path);
            } else if meta.is_dir() {
                rec(&path, depth + 1, max_depth, out);
            } else if meta.is_file() {
                out.push(path);
            }
        }
    }
    rec(root, 0, max_depth, out);
}

fn is_elf_file(path: &Path) -> bool {
    let Ok(mut f) = fs::File::open(path) else { return false };
    let mut magic = [0u8; 4];
    f.read_exact(&mut magic).is_ok() && magic == [0x7f, b'E', b'L', b'F']
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else { return false };
    meta.is_file() && (meta.permissions().mode() & 0o111 != 0)
}

#[derive(Default)]
struct DesktopMeta {
    name: Option<String>,
    comment: Option<String>,
    categories: Option<String>,
    icon: Option<String>,
    exec_bin: Option<String>,
    terminal: bool,
}

fn parse_desktop(path: &Path) -> DesktopMeta {
    let mut meta = DesktopMeta::default();
    let Ok(content) = fs::read_to_string(path) else { return meta };
    let mut in_entry = false;
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some(v) = line.strip_prefix("Name=") {
            if meta.name.is_none() && !v.trim().is_empty() {
                meta.name = Some(v.trim().to_string());
            }
        } else if let Some(v) = line.strip_prefix("Comment=") {
            if meta.comment.is_none() && !v.trim().is_empty() {
                meta.comment = Some(v.trim().to_string());
            }
        } else if let Some(v) = line.strip_prefix("Categories=") {
            if meta.categories.is_none() && !v.trim().is_empty() {
                meta.categories = Some(v.trim().to_string());
            }
        } else if let Some(v) = line.strip_prefix("Icon=") {
            if meta.icon.is_none() && !v.trim().is_empty() {
                meta.icon = Some(v.trim().to_string());
            }
        } else if let Some(v) = line.strip_prefix("Exec=") {
            if meta.exec_bin.is_none() {
                let first = v
                    .trim()
                    .trim_start_matches("env ")
                    .split_whitespace()
                    .find(|tok| !tok.contains('='))
                    .unwrap_or("")
                    .trim_matches('"')
                    .trim_matches('\'');
                if !first.is_empty() {
                    meta.exec_bin = Some(first.to_string());
                }
            }
        } else if let Some(v) = line.strip_prefix("Terminal=") {
            meta.terminal = v.trim().eq_ignore_ascii_case("true");
        }
    }
    meta
}

fn find_best_desktop(install_dir: &Path) -> Option<PathBuf> {
    let mut files = Vec::new();
    walk_files(install_dir, 5, &mut files);
    let mut candidates: Vec<PathBuf> = files
        .into_iter()
        .filter(|p| {
            p.extension().and_then(|s| s.to_str()) == Some("desktop")
                && !p.to_string_lossy().contains("url-handler")
        })
        .collect();
    candidates.sort_by_key(|p| {
        let s = p.to_string_lossy();
        let depth = p.components().count();
        let is_app_dir = if s.contains("/applications/") { 0 } else { 1 };
        (depth, is_app_dir, s.len())
    });
    candidates.into_iter().next()
}

fn is_ignored_helper(name_lower: &str) -> bool {
    if name_lower.contains(".so") || name_lower.ends_with(".py") || name_lower.ends_with(".a") {
        return true;
    }
    for bad in [
        "chrome-sandbox", "chrome_crashpad", "crashpad", "xdg-open", "xdg-settings",
        "uninstall", "update", "updater", "zig", "nacl_", "minidump", "mksnapshot",
        "v8_context", "lib", "gdb", "node-gyp",
    ] {
        if name_lower.starts_with(bad) || name_lower.contains("crashpad") || name_lower.contains("sandbox") {
            return true;
        }
    }
    false
}

fn resolve_entrypoint(install_dir: &Path, slug: &str, meta: &DesktopMeta, is_appimage: bool) -> Option<PathBuf> {
    // 1. Tenta resolver Exec= do .desktop dentro de install_dir
    if let Some(ref exec_str) = meta.exec_bin {
        let rel = exec_str.trim_start_matches("./").trim_start_matches('/');
        let direct = install_dir.join(rel);
        if is_executable_file(&direct) {
            return Some(direct);
        }
        if let Some(base) = Path::new(exec_str).file_name().and_then(|s| s.to_str()) {
            for sub in ["", "usr/bin", "bin", "usr/local/bin"] {
                let cand = if sub.is_empty() {
                    install_dir.join(base)
                } else {
                    install_dir.join(sub).join(base)
                };
                if is_executable_file(&cand) {
                    return Some(cand);
                }
            }
        }
    }

    // 2. Para AppImage, AppRun e o entrypoint padrao oficial
    if is_appimage {
        let apprun = install_dir.join("AppRun");
        if is_executable_file(&apprun) {
            return Some(apprun);
        }
    }

    // 3. Procura binario com nome igual ao slug
    for sub in ["", "usr/bin", "bin", "usr/local/bin"] {
        let cand = if sub.is_empty() {
            install_dir.join(slug)
        } else {
            install_dir.join(sub).join(slug)
        };
        if is_executable_file(&cand) {
            return Some(cand);
        }
    }

    // 4. Procura em usr/bin, bin ou raiz de install_dir
    let mut files = Vec::new();
    walk_files(install_dir, 4, &mut files);
    let mut scored: Vec<(i32, u64, PathBuf)> = Vec::new();
    for p in files {
        if !is_executable_file(&p) {
            continue;
        }
        let Some(fname) = p.file_name().and_then(|s| s.to_str()) else { continue };
        let fl = fname.to_lowercase();
        if is_ignored_helper(&fl) {
            continue;
        }
        let ps = p.to_string_lossy();
        if ps.contains("/lib/") || ps.contains("/lib64/") || ps.contains("/resources/") {
            continue;
        }
        let mut score = 0;
        if fl == slug {
            score += 100;
        } else if fl.contains(slug) || slug.contains(&fl) {
            score += 50;
        }
        if ps.contains("/usr/bin/") || ps.contains("/bin/") {
            score += 30;
        }
        if p.parent() == Some(install_dir) {
            score += 20;
        }
        if is_elf_file(&p) {
            score += 15;
        }
        let size = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        scored.push((score, size, p));
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    scored.into_iter().next().map(|(_, _, p)| p)
}

fn find_best_icon(install_dir: &Path, slug: &str, meta: &DesktopMeta) -> Option<PathBuf> {
    let mut files = Vec::new();
    walk_files(install_dir, 7, &mut files);
    let icon_hint = meta
        .icon
        .as_deref()
        .and_then(|s| Path::new(s).file_stem().and_then(|x| x.to_str()))
        .unwrap_or(slug)
        .to_lowercase();

    let mut scored: Vec<(i32, u64, PathBuf)> = Vec::new();
    for p in files {
        if !p.is_file() {
            continue;
        }
        let Some(ext) = p.extension().and_then(|s| s.to_str()).map(|s| s.to_lowercase()) else {
            continue;
        };
        if ext != "svg" && ext != "png" {
            continue;
        }
        let stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        let mut score = 0;
        if stem == icon_hint || stem == slug {
            score += 80;
        } else if stem.contains(&icon_hint) || stem.contains(slug) {
            score += 40;
        }
        if ext == "svg" {
            score += 25;
        }
        let ps = p.to_string_lossy();
        if ps.contains("256x256") || ps.contains("512x512") || ps.contains("scalable") {
            score += 20;
        } else if ps.contains("128x128") {
            score += 10;
        } else if ps.contains("16x16") || ps.contains("22x22") {
            score -= 20;
        }
        let size = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        scored.push((score, size, p));
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    scored.into_iter().next().map(|(_, _, p)| p)
}

fn find_single_subdir(dir: &Path) -> Option<PathBuf> {
    let entries: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();
    if entries.len() == 1 && entries[0].is_dir() {
        let name = entries[0].file_name()?.to_string_lossy();
        if name != "usr" && name != "opt" && name != "etc" && name != "var" && name != "bin" {
            return Some(entries[0].clone());
        }
    }
    None
}

fn fix_chrome_sandboxes(install_dir: &Path) {
    let mut files = Vec::new();
    walk_files(install_dir, 5, &mut files);
    for p in files {
        if p.file_name().and_then(|s| s.to_str()) == Some("chrome-sandbox") && p.is_file() {
            let _ = run_quiet("chown", &["root:root", &p.to_string_lossy()], None);
            let _ = fs::set_permissions(&p, fs::Permissions::from_mode(0o4755));
        }
    }
}

fn refresh_desktop_caches() {
    let _ = run_quiet("update-desktop-database", &[APPS_DIR], None);
    let _ = run_quiet("gtk-update-icon-cache", &["-q", "-t", "-f", "/usr/share/icons/hicolor"], None);
    if let Ok(sudo_user) = env::var("SUDO_USER") {
        if !sudo_user.is_empty() && sudo_user != "root" {
            let cmd = "PATH=/opt/kf6/bin:/usr/bin:/bin XDG_RUNTIME_DIR=/run/user/$(id -u) kbuildsycoca6 2>/dev/null || true";
            let _ = run_quiet("su", &["-", &sudo_user, "-c", cmd], None);
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        print_usage();
        process::exit(1);
    }

    match args[1].as_str() {
        "-h" | "--help" => {
            print_usage();
            return;
        }
        "-v" | "--version" => {
            println!("orion-install {} (Orion OS Mintaka)", VERSION);
            return;
        }
        "-l" | "--list" => {
            list_installed();
            return;
        }
        _ => {}
    }

    ensure_root_or_reexec(&args);

    let pkg_arg = PathBuf::from(&args[1]);
    let pkg_path = match fs::canonicalize(&pkg_arg) {
        Ok(p) if p.is_file() => p,
        _ => {
            eprintln!("ERRO: arquivo nao encontrado: {}", args[1]);
            process::exit(1);
        }
    };

    let filename = pkg_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("app")
        .to_string();
    let lower = filename.to_lowercase();

    let tmp_base = PathBuf::from(format!("/tmp/orion-install.{}", process::id()));
    let extract_root = tmp_base.join("root");
    let _ = fs::remove_dir_all(&tmp_base);
    if let Err(e) = fs::create_dir_all(&extract_root) {
        eprintln!("ERRO: nao foi possivel criar diretorio temporario: {}", e);
        process::exit(1);
    }

    let cleanup = |p: &Path| {
        let _ = fs::remove_dir_all(p);
    };

    let mut slug = make_slug(&filename);
    let mut is_appimage = false;

    println!("==> Orion Package Integrator v{}", VERSION);
    println!("==> Analisando pacote: {}", filename);

    let extracted = if lower.ends_with(".deb") {
        let deb_dir = tmp_base.join("deb");
        let _ = fs::create_dir_all(&deb_dir);
        if !run_ok("ar", &["x", &pkg_path.to_string_lossy()], Some(&deb_dir)) {
            false
        } else {
            // Tenta ler nome oficial do pacote em control.tar.*
            if let Ok(entries) = fs::read_dir(&deb_dir) {
                for e in entries.flatten() {
                    let n = e.file_name().to_string_lossy().to_string();
                    if n.starts_with("control.tar") {
                        let ctrl_dir = tmp_base.join("ctrl");
                        let _ = fs::create_dir_all(&ctrl_dir);
                        let _ = run_quiet("tar", &["-xf", &e.path().to_string_lossy(), "-C", &ctrl_dir.to_string_lossy()], None);
                        if let Ok(ctrl) = fs::read_to_string(ctrl_dir.join("control")) {
                            for l in ctrl.lines() {
                                if let Some(pkg_name) = l.strip_prefix("Package:") {
                                    let clean = make_slug(pkg_name.trim());
                                    if !clean.is_empty() {
                                        slug = clean;
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            let mut ok = false;
            if let Ok(entries) = fs::read_dir(&deb_dir) {
                for e in entries.flatten() {
                    let n = e.file_name().to_string_lossy().to_string();
                    if n.starts_with("data.tar") {
                        ok = run_ok("tar", &["-xf", &e.path().to_string_lossy(), "-C", &extract_root.to_string_lossy()], None)
                            || (cmd_exists("bsdtar")
                                && run_ok("bsdtar", &["-xf", &e.path().to_string_lossy(), "-C", &extract_root.to_string_lossy()], None));
                        break;
                    }
                }
            }
            ok
        }
    } else if lower.ends_with(".rpm") {
        if cmd_exists("bsdtar") {
            run_ok("bsdtar", &["-xf", &pkg_path.to_string_lossy(), "-C", &extract_root.to_string_lossy()], None)
        } else if cmd_exists("7z") {
            let rpm_tmp = tmp_base.join("rpm");
            let _ = fs::create_dir_all(&rpm_tmp);
            if run_ok("7z", &["x", "-y", &format!("-o{}", rpm_tmp.display()), &pkg_path.to_string_lossy()], None) {
                let mut ok = false;
                if let Ok(entries) = fs::read_dir(&rpm_tmp) {
                    for e in entries.flatten() {
                        if e.path().extension().and_then(|s| s.to_str()) == Some("cpio") {
                            ok = run_ok("bsdtar", &["-xf", &e.path().to_string_lossy(), "-C", &extract_root.to_string_lossy()], None);
                        }
                    }
                }
                ok
            } else {
                false
            }
        } else {
            eprintln!("ERRO: bsdtar ou 7z necessario para extrair .rpm");
            false
        }
    } else if lower.ends_with(".appimage") {
        is_appimage = true;
        let app_copy = tmp_base.join("payload.AppImage");
        let _ = fs::copy(&pkg_path, &app_copy);
        let _ = fs::set_permissions(&app_copy, fs::Permissions::from_mode(0o755));
        let ok_self = run_quiet(&app_copy.to_string_lossy(), &["--appimage-extract"], Some(&tmp_base));
        if ok_self && tmp_base.join("squashfs-root").is_dir() {
            let _ = fs::remove_dir_all(&extract_root);
            fs::rename(tmp_base.join("squashfs-root"), &extract_root).is_ok()
        } else if cmd_exists("7z") {
            run_ok("7z", &["x", "-y", &format!("-o{}", extract_root.display()), &app_copy.to_string_lossy()], None)
        } else {
            false
        }
    } else if lower.ends_with(".tar.gz")
        || lower.ends_with(".tgz")
        || lower.ends_with(".tar.xz")
        || lower.ends_with(".txz")
        || lower.ends_with(".tar.bz2")
        || lower.ends_with(".tbz2")
        || lower.ends_with(".tar.zst")
        || lower.ends_with(".tar")
    {
        run_ok("tar", &["-xf", &pkg_path.to_string_lossy(), "-C", &extract_root.to_string_lossy()], None)
            || (cmd_exists("bsdtar")
                && run_ok("bsdtar", &["-xf", &pkg_path.to_string_lossy(), "-C", &extract_root.to_string_lossy()], None))
    } else if lower.ends_with(".zip") {
        (cmd_exists("unzip")
            && run_ok("unzip", &["-q", &pkg_path.to_string_lossy(), "-d", &extract_root.to_string_lossy()], None))
            || (cmd_exists("bsdtar")
                && run_ok("bsdtar", &["-xf", &pkg_path.to_string_lossy(), "-C", &extract_root.to_string_lossy()], None))
    } else if lower.ends_with(".7z") {
        cmd_exists("7z")
            && run_ok("7z", &["x", "-y", &format!("-o{}", extract_root.display()), &pkg_path.to_string_lossy()], None)
    } else {
        eprintln!("ERRO: formato nao suportado: {}", filename);
        eprintln!("Formatos suportados: .deb, .rpm, .tar.gz/.xz/.bz2/.zst, .zip, .7z, .AppImage");
        cleanup(&tmp_base);
        process::exit(1);
    };

    if !extracted {
        eprintln!("ERRO: falha ao extrair pacote '{}'", filename);
        cleanup(&tmp_base);
        process::exit(1);
    }

    let payload_src = find_single_subdir(&extract_root).unwrap_or_else(|| extract_root.clone());
    let install_dir = PathBuf::from(format!("/opt/{}", slug));

    println!("==> Instalando em {}...", install_dir.display());
    let _ = fs::remove_dir_all(&install_dir);
    let _ = fs::create_dir_all("/opt");
    if !run_ok("cp", &["-a", &payload_src.to_string_lossy(), &install_dir.to_string_lossy()], None) {
        eprintln!("ERRO: falha ao copiar arquivos para {}", install_dir.display());
        cleanup(&tmp_base);
        process::exit(1);
    }

    let _ = run_quiet("chmod", &["-R", "a+rX", &install_dir.to_string_lossy()], None);
    if install_dir.join("AppRun").is_file() {
        let _ = fs::set_permissions(install_dir.join("AppRun"), fs::Permissions::from_mode(0o755));
    }
    fix_chrome_sandboxes(&install_dir);

    let desktop_meta = find_best_desktop(&install_dir)
        .map(|p| parse_desktop(&p))
        .unwrap_or_default();

    let display_name = desktop_meta
        .name
        .clone()
        .unwrap_or_else(|| title_case(&slug));
    let comment = desktop_meta
        .comment
        .clone()
        .unwrap_or_else(|| "Instalado via Orion Package Integrator".to_string());
    let categories = desktop_meta
        .categories
        .clone()
        .unwrap_or_else(|| "Utility;Application;".to_string());

    let Some(entrypoint) = resolve_entrypoint(&install_dir, &slug, &desktop_meta, is_appimage) else {
        eprintln!("AVISO: executavel principal nao identificado automaticamente em {}", install_dir.display());
        eprintln!("Os arquivos foram extraidos em {}.", install_dir.display());
        cleanup(&tmp_base);
        process::exit(1);
    };

    let _ = fs::create_dir_all(BIN_DIR);
    let bin_link = PathBuf::from(format!("{}/{}", BIN_DIR, slug));
    let _ = fs::remove_file(&bin_link);

    // Se o pacote trouxe bibliotecas proprias em usr/lib ou lib e nao usa AppRun, cria wrapper com LD_LIBRARY_PATH
    let mut extra_libs: Vec<String> = Vec::new();
    for rel in ["usr/lib", "usr/lib64", "usr/lib/x86_64-linux-gnu", "lib", "lib64"] {
        let d = install_dir.join(rel);
        if d.is_dir() {
            extra_libs.push(d.to_string_lossy().to_string());
        }
    }

    let uses_apprun = entrypoint.file_name().and_then(|s| s.to_str()) == Some("AppRun");
    if !extra_libs.is_empty() && !uses_apprun {
        let wrapper = format!(
            "#!/bin/sh\nexport LD_LIBRARY_PATH=\"{}:${{LD_LIBRARY_PATH:-}}\"\nexec \"{}\" \"$@\"\n",
            extra_libs.join(":"),
            entrypoint.display()
        );
        if let Err(e) = fs::write(&bin_link, wrapper) {
            eprintln!("ERRO: falha ao criar wrapper {}: {}", bin_link.display(), e);
            cleanup(&tmp_base);
            process::exit(1);
        }
        let _ = fs::set_permissions(&bin_link, fs::Permissions::from_mode(0o755));
    } else if let Err(e) = symlink(&entrypoint, &bin_link) {
        eprintln!("ERRO: falha ao criar link {}: {}", bin_link.display(), e);
        cleanup(&tmp_base);
        process::exit(1);
    }

    // Icone
    let _ = fs::create_dir_all(PIXMAPS_DIR);
    let icon_path_str = if let Some(icon_src) = find_best_icon(&install_dir, &slug, &desktop_meta) {
        let ext = icon_src.extension().and_then(|s| s.to_str()).unwrap_or("png");
        let icon_dst = PathBuf::from(format!("{}/{}.{}", PIXMAPS_DIR, slug, ext));
        if fs::copy(&icon_src, &icon_dst).is_ok() {
            let _ = fs::set_permissions(&icon_dst, fs::Permissions::from_mode(0o644));
            icon_dst.to_string_lossy().to_string()
        } else {
            "application-x-executable".to_string()
        }
    } else {
        "application-x-executable".to_string()
    };

    // Atalho .desktop no menu do KDE Plasma 6
    let _ = fs::create_dir_all(APPS_DIR);
    let desktop_file = PathBuf::from(format!("{}/orion-{}.desktop", APPS_DIR, slug));
    let desktop_content = format!(
        "[Desktop Entry]\nVersion=1.0\nType=Application\nName={}\nComment={}\nExec={} %U\nIcon={}\nTerminal={}\nCategories={}\nStartupNotify=true\n",
        display_name,
        comment,
        bin_link.display(),
        icon_path_str,
        if desktop_meta.terminal { "true" } else { "false" },
        categories
    );
    let _ = fs::write(&desktop_file, desktop_content);
    let _ = fs::set_permissions(&desktop_file, fs::Permissions::from_mode(0o644));

    // Manifesto (compativel com orion-remove)
    let _ = fs::create_dir_all(MANIFEST_DIR);
    let manifest_file = PathBuf::from(format!("{}/{}.manifest", MANIFEST_DIR, slug));
    let manifest_content = format!(
        "INSTALL_DIR=\"{}\"\nBIN_LINK=\"{}\"\nDESKTOP_FILE=\"{}\"\nICON_PATH=\"{}\"\n",
        install_dir.display(),
        bin_link.display(),
        desktop_file.display(),
        icon_path_str
    );
    let _ = fs::write(&manifest_file, manifest_content);
    let _ = fs::set_permissions(&manifest_file, fs::Permissions::from_mode(0o644));

    refresh_desktop_caches();
    cleanup(&tmp_base);

    println!();
    println!("==> '{}' instalado com sucesso!", display_name);
    println!("    Diretorio : {}", install_dir.display());
    println!("    Comando   : {}", bin_link.display());
    println!("    Menu      : {}", desktop_file.display());
    println!("    Icone     : {}", icon_path_str);
    println!("    Remover   : sudo orion-remove {}", slug);
}
