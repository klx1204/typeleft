use std::collections::HashMap;
use std::sync::Mutex;
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager, RunEvent};
use tauri::menu::{Menu, Submenu, MenuItem, PredefinedMenuItem};
use tauri_plugin_dialog::DialogExt;
use notify::Watcher;

#[derive(Clone, Serialize)]
struct PendingFile {
    text: String,
    file_path: String,
    base_path: String,
}

struct PendingFiles(Mutex<Vec<PendingFile>>);

struct FolderWatcher(Mutex<Option<notify::RecommendedWatcher>>);

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ExportConfig {
    id: String,
    name: String,
    export_type: String,
    file_name: String,
    output_dir: String,
    include_css: bool,
    include_frontmatter: bool,
    #[serde(default = "default_true")]
    include_toc: bool,
    #[serde(default)]
    post_action: String,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ImageUploadConfig {
    id: String,
    name: String,
    provider: String,
    host: String,
    port: u16,
    username: String,
    password: String,
    remote_path: String,
    base_url: String,
}

fn default_true() -> bool { true }

fn theme_json(theme: tauri::Theme) -> serde_json::Value {
    let (theme_name, bg_color) = match theme {
        tauri::Theme::Dark => ("Dark", (30, 30, 30, 255)),
        _ => ("Light", (255, 255, 255, 255)),
    };
    serde_json::json!({
        "theme": theme_name,
        "accentColor": { "r": 68, "g": 138, "b": 255, "a": 1 },
        "background": { "R": bg_color.0, "G": bg_color.1, "B": bg_color.2, "A": bg_color.3 }
    })
}

#[tauri::command]
fn get_current_theme(window: tauri::Window) -> serde_json::Value {
    let theme = window.theme().unwrap_or(tauri::Theme::Light);
    theme_json(theme)
}

#[tauri::command]
fn content_loaded(app: tauri::AppHandle) -> Option<PendingFile> {
    app.state::<PendingFiles>().0.lock().unwrap().pop()
}

#[tauri::command]
fn export_callback(app: tauri::AppHandle, html: String, _context: serde_json::Value) -> Result<(), String> {
    app.dialog()
        .file()
        .add_filter("HTML", &["html", "htm"])
        .set_file_name("export.html")
        .save_file(move |file| {
            if let Some(path) = file.and_then(|f| f.as_path().map(|p| p.to_path_buf())) {
                let _ = std::fs::write(&path, &html);
            }
        });
    Ok(())
}

#[tauri::command]
fn print_html(app: tauri::AppHandle, html: String, _context: serde_json::Value) -> Result<(), String> {
    let label = format!(
        "print-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    );
    let script = format!(
        "document.open();document.write({});document.close();setTimeout(function(){{window.print();}},500);",
        serde_json::to_string(&html).map_err(|e| e.to_string())?
    );
    let blank: tauri::Url = "about:blank".parse().unwrap();
    let builder = tauri::WebviewWindowBuilder::new(
        &app,
        label,
        tauri::WebviewUrl::External(blank),
    )
    .title("Print")
    .inner_size(900.0, 700.0)
    .on_page_load(move |window, payload| {
        if let tauri::webview::PageLoadEvent::Finished = payload.event() {
            let _ = window.eval(&script);
        }
    });
    builder.build().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn open_new_window(url: String) {
    let _ = open::that(&url);
}

#[tauri::command]
fn resize_table(rows: i32, columns: i32) -> serde_json::Value {
    serde_json::json!({ "row": rows - 1, "column": columns - 1 })
}

#[tauri::command]
fn set_always_on_top(window: tauri::Window, on_top: bool) -> Result<(), String> {
    window.set_always_on_top(on_top).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_compact_mode(window: tauri::Window, compact: bool) -> Result<(), String> {
    window.set_decorations(!compact).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_window_state(app: tauri::AppHandle, state: serde_json::Value) -> Result<(), String> {
    let mut settings = load_settings_raw(&app);
    settings.insert("windowState".into(), state);
    save_settings_raw(&app, settings)
}

fn settings_path(app: &tauri::AppHandle) -> std::path::PathBuf {
    let dir = app.path()
        .app_config_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("typeleft"));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("settings.json");
    // One-time migration from the pre-rename identifier.
    if !path.exists() {
        if let Some(parent) = dir.parent() {
            let legacy = parent.join("com.typedown.desktop").join("settings.json");
            if legacy.exists() {
                let _ = std::fs::copy(&legacy, &path);
            }
        }
    }
    path
}

fn load_settings_raw(app: &tauri::AppHandle) -> HashMap<String, serde_json::Value> {
    let path = settings_path(app);
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(default_settings)
}

fn default_settings() -> HashMap<String, serde_json::Value> {
    let mut s = HashMap::new();
    s.insert("sourceCode".into(), serde_json::json!(false));
    s.insert("lang".into(), serde_json::json!("en"));
    s.insert("basePath".into(), serde_json::json!(""));
    s.insert("markdown".into(), serde_json::json!("# Hello Typeleft\n\nStart typing..."));
    s.insert("autoSave".into(), serde_json::json!(true));
    s
}

#[tauri::command]
fn get_settings(app: tauri::AppHandle) -> HashMap<String, serde_json::Value> {
    let mut s = load_settings_raw(&app);
    // Migrate the legacy welcome document (from the pre-rename builds).
    if let Some(serde_json::Value::String(md)) = s.get("markdown") {
        if md == "# Hello Typedown\n\nStart typing..." {
            s.insert("markdown".into(), serde_json::json!("# Hello Typeleft\n\nStart typing..."));
        }
    }
    for (k, v) in default_settings() {
        s.entry(k).or_insert(v);
    }
    s
}

fn save_settings_raw(app: &tauri::AppHandle, settings: HashMap<String, serde_json::Value>) -> Result<(), String> {
    let path = settings_path(app);
    let json = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    std::fs::write(&path, &json).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_settings(app: tauri::AppHandle, settings: HashMap<String, serde_json::Value>) -> Result<(), String> {
    // Merge with existing settings so partial updates never drop fields such as
    // `markdown` or `basePath`.
    let mut merged = load_settings_raw(&app);
    for (k, v) in settings {
        merged.insert(k, v);
    }
    save_settings_raw(&app, merged)
}

use std::sync::OnceLock;

#[derive(Deserialize)]
struct I18nEntry {
    #[serde(default)]
    en: String,
    #[serde(default)]
    zh: String,
}

static I18N: OnceLock<HashMap<String, I18nEntry>> = OnceLock::new();

fn i18n() -> &'static HashMap<String, I18nEntry> {
    I18N.get_or_init(|| {
        let raw = include_str!("../resources/i18n.json");
        serde_json::from_str(raw).unwrap_or_default()
    })
}

#[tauri::command]
fn get_string_resources(app: tauri::AppHandle, names: Vec<String>) -> HashMap<String, String> {
    let settings = load_settings_raw(&app);
    let lang = settings.get("lang").and_then(|v| v.as_str()).unwrap_or("en");
    let dict = i18n();
    names.into_iter().map(|n| {
        let val = dict.get(&n).map(|entry| {
            match lang {
                "zh" if !entry.zh.is_empty() => entry.zh.clone(),
                _ => entry.en.clone(),
            }
        });
        (n.clone(), val.unwrap_or(n))
    }).collect()
}

/// Linux/X11 hosts clipboard contents inside the process that last wrote them.
/// Creating a `Clipboard` per call and dropping it right after `set_*` destroys
/// the X11 selection window before XWayland / the clipboard manager can fetch
/// the data, so copies silently disappear. Keep one handle alive for the
/// lifetime of the app on Linux. macOS (NSPasteboard) and Windows (open/close
/// per operation) do not need this and keep their create-per-call path.
#[cfg(target_os = "linux")]
fn with_clipboard<R>(f: impl FnOnce(&mut arboard::Clipboard) -> R) -> Option<R> {
    static CLIPBOARD: OnceLock<Mutex<Option<arboard::Clipboard>>> = OnceLock::new();

    let slot = CLIPBOARD.get_or_init(|| Mutex::new(None));
    let mut guard = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if guard.is_none() {
        *guard = arboard::Clipboard::new().ok();
    }
    guard.as_mut().map(f)
}

#[cfg(not(target_os = "linux"))]
fn with_clipboard<R>(f: impl FnOnce(&mut arboard::Clipboard) -> R) -> Option<R> {
    arboard::Clipboard::new().ok().map(|mut ctx| f(&mut ctx))
}

#[tauri::command]
fn set_clipboard(r#type: String, data: serde_json::Value) -> bool {
    let text = match &data {
        serde_json::Value::String(s) => s.clone(),
        _ => return false,
    };
    with_clipboard(|ctx| {
        if r#type == "text/html" {
            let _ = ctx.set().html(text, None);
        } else {
            let _ = ctx.set_text(text);
        }
        true
    })
    .unwrap_or(false)
}

#[tauri::command]
fn set_clipboard_rich(text: String, html: String) -> bool {
    with_clipboard(|ctx| ctx.set().html(html, Some(text)).is_ok()).unwrap_or(false)
}

#[tauri::command]
fn get_clipboard_html() -> Option<String> {
    with_clipboard(|ctx| ctx.get().html().ok()).flatten()
}

#[tauri::command]
fn get_clipboard_text() -> Option<String> {
    with_clipboard(|ctx| ctx.get_text().ok()).flatten()
}

fn detect_image_type(bytes: &[u8]) -> &'static str {
    if bytes.len() < 4 { return "png"; }
    match &bytes[0..4] {
        [0x89, 0x50, 0x4E, 0x47] => "png",
        [0xFF, 0xD8, 0xFF, _] => "jpg",
        [0x52, 0x49, 0x46, 0x46] => "webp",
        [0x47, 0x49, 0x46, _] => "gif",
        [0x00, 0x00, 0x01, 0x00] => "ico",
        _ if bytes.len() > 6 => {
            match &bytes[0..6] {
                [0x42, 0x4D, _, _, _, _] => "bmp",
                [0x3C, 0x3F, 0x78, 0x6D, 0x6C, _] => "svg",
                [0x3C, 0x73, 0x76, 0x67, _, _] => "svg",
                _ => "png",
            }
        }
        _ => "png",
    }
}

fn ensure_unique_path(path: std::path::PathBuf) -> std::path::PathBuf {
    if !path.exists() { return path; }
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = path.extension().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let parent = path.parent().unwrap_or(std::path::Path::new("."));
    for i in 1..1000 {
        let candidate = parent.join(format!("{}_{}.{}", stem, i, ext));
        if !candidate.exists() { return candidate; }
    }
    path
}

#[tauri::command]
fn save_image(app: tauri::AppHandle, file_name: String, base64_data: String, sub_dir: String, base_path: Option<String>) -> Result<String, String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&base64_data)
        .map_err(|e| format!("base64 decode error: {}", e))?;
    let ext = detect_image_type(&bytes);
    let base_path = match base_path {
        Some(p) if !p.trim().is_empty() => p,
        _ => {
            let base_settings = load_settings_raw(&app);
            base_settings.get("basePath").and_then(|v| v.as_str()).unwrap_or("").to_string()
        }
    };
    let images_dir = if sub_dir.is_empty() {
        std::path::PathBuf::from(&base_path).join("images")
    } else {
        std::path::PathBuf::from(&base_path).join(&sub_dir)
    };
    std::fs::create_dir_all(&images_dir).map_err(|e| format!("create dir error: {}", e))?;
    let file_stem = std::path::Path::new(&file_name).file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "image".to_string());
    let save_name = format!("{}.{}", file_stem, ext);
    let save_path = ensure_unique_path(images_dir.join(&save_name));
    std::fs::write(&save_path, &bytes).map_err(|e| format!("write error: {}", e))?;
    Ok(save_path.to_string_lossy().to_string())
}

fn default_accelerator(id: &str) -> Option<&'static str> {
    Some(match id {
        "new_file" => "CmdOrCtrl+N",
        "open_file" => "CmdOrCtrl+O",
        "save" => "CmdOrCtrl+S",
        "save_as" => "CmdOrCtrl+Shift+S",
        "print" => "CmdOrCtrl+P",
        "quick_open" => "CmdOrCtrl+Shift+O",
        "search_folder" => "CmdOrCtrl+Shift+F",
        "find" => "CmdOrCtrl+F",
        "replace" => "CmdOrCtrl+H",
        "toggle_fullscreen" => "F11",
        "undo" => "CmdOrCtrl+Z",
        "redo" => "CmdOrCtrl+Shift+Z",
        "cut" => "CmdOrCtrl+X",
        "copy" => "CmdOrCtrl+C",
        "paste" => "CmdOrCtrl+V",
        "select_all" => "CmdOrCtrl+A",
        "bold" => "CmdOrCtrl+B",
        "italic" => "CmdOrCtrl+I",
        "hyperlink" => "CmdOrCtrl+K",
        "heading_1" => "CmdOrCtrl+1",
        "heading_2" => "CmdOrCtrl+2",
        "heading_3" => "CmdOrCtrl+3",
        "heading_4" => "CmdOrCtrl+4",
        "heading_5" => "CmdOrCtrl+5",
        "heading_6" => "CmdOrCtrl+6",
        "view_source" => "CmdOrCtrl+/",
        "view_sidebar" => "CmdOrCtrl+Shift+L",
        "zoom_in" => "CmdOrCtrl+=",
        "zoom_out" => "CmdOrCtrl+-",
        "zoom_reset" => "CmdOrCtrl+0",
        _ => return None,
    })
}

fn apply_shortcuts_to_menu<R: tauri::Runtime>(
    items: Vec<tauri::menu::MenuItemKind<R>>,
    map: &std::collections::HashMap<String, String>,
) {
    for item in items {
        match item {
            tauri::menu::MenuItemKind::MenuItem(entry) => {
                let id = entry.id().0.as_str().to_string();
                if !id.is_empty() {
                    let accel = map.get(&id).cloned().or_else(|| default_accelerator(&id).map(|v| v.to_string()));
                    let value = accel.filter(|v| !v.trim().is_empty());
                    let _ = entry.set_accelerator(value.as_deref());
                }
            }
            tauri::menu::MenuItemKind::Submenu(submenu) => {
                if let Ok(children) = submenu.items() {
                    apply_shortcuts_to_menu(children, map);
                }
            }
            _ => {}
        }
    }
}

/// Apply user-defined accelerators (menu actions only) to the native menu.
#[tauri::command]
fn apply_shortcuts(app: tauri::AppHandle, shortcuts: std::collections::HashMap<String, String>) -> Result<(), String> {
    if let Some(menu) = app.menu() {
        if let Ok(items) = menu.items() {
            apply_shortcuts_to_menu(items, &shortcuts);
        }
    }
    Ok(())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateInfo {
    current: String,
    latest: String,
    url: String,
    newer: bool,
}

fn version_parts(value: &str) -> Vec<u64> {
    let mut parts: Vec<u64> = value
        .trim_start_matches('v')
        .split(['.', '-', '+'])
        .take(3)
        .map(|part| part.parse::<u64>().unwrap_or(0))
        .collect();
    while parts.len() < 3 {
        parts.push(0);
    }
    parts
}

#[tauri::command]
fn check_for_updates(app: tauri::AppHandle) -> Result<UpdateInfo, String> {
    let current = app.package_info().version.to_string();
    let mut response = ureq::get("https://api.github.com/repos/klx1204/typeleft/releases/latest")
        .header("User-Agent", "Typeleft")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("request failed: {}", e))?;
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("read failed: {}", e))?;
    let data: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let latest = data.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").trim_start_matches('v').to_string();
    let url = data.get("html_url").and_then(|v| v.as_str()).unwrap_or("https://github.com/klx1204/typeleft/releases").to_string();
    let newer = !latest.is_empty() && version_parts(&latest) > version_parts(&current);
    Ok(UpdateInfo { current, latest, url, newer })
}

/// Save a pre-rendered diagram (PNG/SVG) for Pandoc, returning its path.
#[tauri::command]
fn save_print_asset(data: String, extension: Option<String>) -> Result<String, String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&data)
        .map_err(|e| format!("base64 decode error: {}", e))?;
    let ext = match extension.as_deref().unwrap_or("png") {
        "svg" => "svg",
        "jpg" | "jpeg" => "jpg",
        _ => "png",
    };
    let dir = std::env::temp_dir().join("typeleft-print-assets");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = dir.join(format!("diagram-{}.{}", stamp, ext));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
fn download_image(url: String, dest_dir: String, file_name: Option<String>) -> Result<String, String> {
    let mut response = ureq::get(&url)
        .call()
        .map_err(|e| format!("download failed: {}", e))?;
    let bytes = response
        .body_mut()
        .read_to_vec()
        .map_err(|e| format!("download body failed: {}", e))?;
    let dest = std::path::PathBuf::from(&dest_dir);
    std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let ext = detect_image_type(&bytes);
    let fallback = url
        .split('/')
        .last()
        .unwrap_or("image")
        .split('?')
        .next()
        .unwrap_or("image");
    let stem = std::path::Path::new(file_name.as_deref().unwrap_or(fallback))
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "image".into());
    let target = ensure_unique_path(dest.join(format!("{}.{}", stem, ext)));
    std::fs::write(&target, &bytes).map_err(|e| e.to_string())?;
    Ok(target.to_string_lossy().to_string())
}

#[tauri::command]
fn copy_image(source_path: String, dest_dir: String) -> Result<String, String> {
    let src = std::path::Path::new(&source_path);
    if !src.exists() { return Err("source file not found".into()); }
    let dest = std::path::PathBuf::from(&dest_dir);
    std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let name = src.file_name().ok_or("invalid source filename")?;
    let dest_path = ensure_unique_path(dest.join(name));
    std::fs::copy(src, &dest_path).map_err(|e| e.to_string())?;
    Ok(dest_path.to_string_lossy().to_string())
}

#[tauri::command]
fn get_clipboard_image() -> Option<String> {
    with_clipboard(|ctx| {
        let img = ctx.get_image().ok()?;
        let w = img.width as u32;
        let h = img.height as u32;
        let mut png_data = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png_data, w, h);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().ok()?;
            writer.write_image_data(img.bytes.as_ref()).ok()?;
        }
        use base64::Engine;
        Some(base64::engine::general_purpose::STANDARD.encode(&png_data))
    })
    .flatten()
}

#[tauri::command]
fn load_image(path: String) -> Result<serde_json::Value, String> {
    use base64::Engine as _;
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let ext = std::path::Path::new(&path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        _ => "application/octet-stream",
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(serde_json::json!({
        "url": format!("data:{};base64,{}", mime, encoded),
        "mime": mime,
        "size": bytes.len(),
    }))
}

#[derive(Serialize)]
struct FileEntry {
    name: String,
    path: String,
    is_dir: bool,
    modified: i64,
}

#[tauri::command]
fn list_directory(path: String) -> Result<Vec<FileEntry>, String> {
    let dir = std::path::Path::new(&path);
    if !dir.is_dir() {
        return Err("not a directory".into());
    }
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let ft = entry.file_type().map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') { continue; }
        let modified = entry.metadata().and_then(|m| m.modified()).ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        entries.push(FileEntry {
            name,
            path: entry.path().to_string_lossy().to_string(),
            is_dir: ft.is_dir(),
            modified,
        });
    }
    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.cmp(&b.name)));
    Ok(entries)
}

fn import_document_dialog(app: tauri::AppHandle) {
    let handle = app.clone();
    app.dialog()
        .file()
        .add_filter("Documents", &["docx", "odt", "epub", "rst", "rtf", "html", "htm", "txt"])
        .pick_file(move |file| {
            let Some(path) = file.and_then(|f| f.as_path().map(|p| p.to_path_buf())) else {
                return;
            };
            let settings = load_settings_raw(&handle);
            let custom = settings
                .get("pandocPath")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let file_path = path.to_string_lossy().to_string();
            match pandoc_import(file_path.clone(), custom) {
                Ok(markdown) => {
                    let base = path
                        .parent()
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let _ = handle.emit("ImportMarkdown", serde_json::json!({
                        "markdown": markdown,
                        "basePath": base,
                    }));
                }
                Err(error) => {
                    let _ = handle.emit("ImportFailed", serde_json::json!({ "message": error }));
                }
            }
        });
}

#[tauri::command]
fn import_document(app: tauri::AppHandle) {
    import_document_dialog(app);
}

#[tauri::command]
fn open_folder_dialog(app: tauri::AppHandle) {
    let handle = app.clone();
    app.dialog().file().pick_folder(move |folder| {
        if let Some(path) = folder.and_then(|f| f.as_path().map(|p| p.to_path_buf())) {
            let path_str = path.to_string_lossy().to_string();
            let _ = save_recent_folder(handle.clone(), path_str.clone());
            let _ = handle.emit("FolderOpened", serde_json::json!({
                "path": path_str,
            }));
        }
    });
}

#[tauri::command]
fn pick_folder(app: tauri::AppHandle, default_path: Option<String>) {
    let handle = app.clone();
    let mut builder = app.dialog().file();
    if let Some(dir) = default_path {
        let expanded = expand_tilde(&dir);
        if !expanded.trim().is_empty() && std::path::Path::new(&expanded).is_dir() {
            builder = builder.set_directory(expanded);
        }
    }
    builder.pick_folder(move |folder| {
        let path = folder.and_then(|f| f.as_path().map(|p| p.to_string_lossy().to_string()));
        let _ = handle.emit("FolderPicked", path);
    });
}

#[tauri::command]
fn unhandled_exception(message: String) {
    let msg = &message;
    eprintln!("[Typeleft] Unhandled exception from editor: {}", msg);
    append_log(msg);
}

fn recent_files_limit(settings: &HashMap<String, serde_json::Value>) -> usize {
    settings.get("recentFilesLimit")
        .and_then(|v| v.as_u64())
        .unwrap_or(10)
        .clamp(1, 30) as usize
}

fn add_recent_file(app: &tauri::AppHandle, path: &str) {
    let mut settings = load_settings_raw(app);
    let limit = recent_files_limit(&settings);
    let mut recent: Vec<String> = settings.get("recentFiles")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    recent.retain(|p| p != path);
    recent.insert(0, path.to_string());
    if recent.len() > limit { recent.truncate(limit); }
    settings.insert("recentFiles".into(), serde_json::to_value(&recent).unwrap_or_default());
    let _ = save_settings_raw(app, settings);
    let _ = app.emit("RecentFilesUpdated", serde_json::json!({"files": recent}));
    let _ = setup_menu(app);
}

#[tauri::command]
fn get_recent_files(app: tauri::AppHandle) -> Vec<String> {
    let settings = load_settings_raw(&app);
    settings.get("recentFiles")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default()
}

#[tauri::command]
fn clear_recent_files(app: tauri::AppHandle) -> Result<(), String> {
    let mut settings = load_settings_raw(&app);
    settings.insert("recentFiles".into(), serde_json::json!([]));
    save_settings_raw(&app, settings)
}

#[tauri::command]
fn check_file_exists(path: String) -> bool {
    std::path::Path::new(&path).exists()
}

fn expand_tilde(path: &str) -> String {
    if path == "~" || path.starts_with("~/") {
        if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
            let mut buf = std::path::PathBuf::from(home);
            if path.len() > 2 {
                buf.push(&path[2..]);
            }
            return buf.to_string_lossy().to_string();
        }
    }
    path.to_string()
}

#[tauri::command]
fn write_text_file(path: String, content: String) -> Result<(), String> {
    let path = expand_tilde(&path);
    if let Some(parent) = std::path::Path::new(&path).parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, content).map_err(|e| e.to_string())
}

#[tauri::command]
fn read_text_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_file_dialog(app: tauri::AppHandle) {
    let handle = app.clone();
    app.dialog()
        .file()
        .add_filter("Markdown", &["md", "markdown", "mdown", "mkdn", "mkd", "mdwn", "mdtxt", "mdtext"])
        .add_filter("Text", &["txt", "text"])
        .add_filter("All Files", &["*"])
        .pick_file(move |file| {
            if let Some(path) = file.and_then(|f| f.as_path().map(|p| p.to_path_buf())) {
                match std::fs::read_to_string(&path) {
                    Ok(content) => {
                        let path_str = path.to_string_lossy().to_string();
                        let base_path = path.parent()
                            .map(|p| p.to_string_lossy().to_string())
                            .unwrap_or_default();
                        add_recent_file(&handle, &path_str);
                        let _ = handle.emit("LoadFile", serde_json::json!({
                            "text": content,
                            "basePath": base_path,
                            "filePath": path_str,
                        }));
                    }
                    Err(e) => eprintln!("[Typeleft] failed to read file: {}", e),
                }
            }
        });
}

fn file_mtime_ms(path: &std::path::Path) -> Result<i64, String> {
    let modified = std::fs::metadata(path)
        .map_err(|e| e.to_string())?
        .modified()
        .map_err(|e| e.to_string())?;
    modified
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .map_err(|e| e.to_string())
}

fn atomic_write(path: &std::path::Path, content: &str) -> Result<(), String> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| std::path::Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
    let tmp = parent.join(format!(".{}.tmp.{}", name, std::process::id()));
    std::fs::write(&tmp, content).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    Ok(())
}

#[tauri::command]
fn save_file(
    app: tauri::AppHandle,
    file_path: String,
    content: String,
    expected_mtime: Option<i64>,
    force: Option<bool>,
) -> Result<i64, String> {
    let path = expand_tilde(&file_path);
    let p = std::path::Path::new(&path);

    if let Some(expected) = expected_mtime {
        if !force.unwrap_or(false) && p.exists() {
            let actual = file_mtime_ms(p)?;
            if actual != expected {
                return Err(format!("conflict:{}", actual));
            }
        }
    }

    atomic_write(p, &content)?;
    let mtime = file_mtime_ms(p)?;
    let _ = app.emit("FileSaved", serde_json::json!({ "filePath": file_path }));
    Ok(mtime)
}

#[tauri::command]
fn save_file_as(app: tauri::AppHandle, content: String) -> Result<(), String> {
    app.dialog()
        .file()
        .add_filter("Markdown", &["md", "markdown", "mdown", "mkdn", "mkd", "mdwn", "mdtxt", "mdtext"])
        .add_filter("Text", &["txt", "text"])
        .add_filter("All Files", &["*"])
        .set_file_name("untitled.md")
        .save_file(move |file| {
            if let Some(path) = file.and_then(|f| f.as_path().map(|p| p.to_path_buf())) {
                let path_str = path.to_string_lossy().to_string();
                let _ = std::fs::write(&path, &content);
                add_recent_file(&app, &path_str);
                let _ = app.emit("FileSaved", serde_json::json!({
                    "filePath": path_str,
                }));
            }
        });
    Ok(())
}

#[tauri::command]
fn rename_file(old_path: String, new_name: String) -> Result<String, String> {
    let old = std::path::Path::new(&old_path);
    let parent = old.parent().ok_or("no parent directory")?;
    let new_path = parent.join(&new_name);
    if new_path.exists() {
        return Err("target already exists".into());
    }
    std::fs::rename(&old, &new_path).map_err(|e| e.to_string())?;
    Ok(new_path.to_string_lossy().to_string())
}

#[tauri::command]
fn move_file(source: String, dest: String) -> Result<(), String> {
    let src = std::path::Path::new(&source);
    let dst = std::path::Path::new(&dest);
    if dst.exists() {
        return Err("target already exists".into());
    }
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::rename(src, dst).map_err(|e| e.to_string())
}

/// Copy an image into a directory (flat) without overwriting; returns the new path.
#[tauri::command]
fn copy_image_to_dir(source: String, dest_dir: String) -> Result<String, String> {
    let src = std::path::Path::new(&source);
    if !src.is_file() {
        return Err("source-not-found".into());
    }
    let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "image".into());
    let dir = std::path::Path::new(&dest_dir);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let target = ensure_unique_path(dir.join(name));
    std::fs::copy(src, &target).map_err(|e| e.to_string())?;
    Ok(target.to_string_lossy().to_string())
}

/// Move an image into a directory (flat) without overwriting; returns the new path.
#[tauri::command]
fn move_image_to_dir(source: String, dest_dir: String) -> Result<String, String> {
    let src = std::path::Path::new(&source);
    if !src.is_file() {
        return Err("source-not-found".into());
    }
    let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "image".into());
    let dir = std::path::Path::new(&dest_dir);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let target = ensure_unique_path(dir.join(name));
    if std::fs::rename(src, &target).is_err() {
        std::fs::copy(src, &target).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(src);
    }
    Ok(target.to_string_lossy().to_string())
}

#[tauri::command]
fn copy_file(source: String, dest: String) -> Result<(), String> {
    let src = std::path::Path::new(&source);
    let dst = std::path::Path::new(&dest);
    if src.is_dir() {
        copy_dir_recursive(src, dst).map_err(|e| e.to_string())
    } else {
        std::fs::copy(src, dst).map_err(|e| e.to_string())?;
        Ok(())
    }
}

fn copy_dir_recursive(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    if !dst.exists() {
        std::fs::create_dir_all(dst)?;
    }
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ft = entry.file_type()?;
        let dest_path = dst.join(entry.file_name());
        if ft.is_dir() {
            copy_dir_recursive(&entry.path(), &dest_path)?;
        } else {
            std::fs::copy(&entry.path(), &dest_path)?;
        }
    }
    Ok(())
}

#[tauri::command]
fn delete_file(path: String, use_trash: bool) -> Result<(), String> {
    if use_trash {
        trash::delete(&path).map_err(|e| e.to_string())
    } else {
        let p = std::path::Path::new(&path);
        if p.is_dir() {
            std::fs::remove_dir_all(p).map_err(|e| e.to_string())
        } else {
            std::fs::remove_file(p).map_err(|e| e.to_string())
        }
    }
}

#[tauri::command]
fn create_file(path: String) -> Result<(), String> {
    if std::path::Path::new(&path).exists() {
        return Err("target already exists".into());
    }
    if let Some(parent) = std::path::Path::new(&path).parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, "").map_err(|e| e.to_string())
}

#[tauri::command]
fn create_dir(path: String) -> Result<(), String> {
    if std::path::Path::new(&path).exists() {
        return Err("target already exists".into());
    }
    std::fs::create_dir_all(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn is_filename_valid(name: String) -> bool {
    let invalid_chars = &['/', '\\', ':', '*', '?', '"', '<', '>', '|', '\0'];
    !name.is_empty() && !name.contains(invalid_chars) && name != "." && name != ".."
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupMeta {
    id: String,
    created: i64,
    size: u64,
    is_newer: bool,
}

fn backup_dir(app: &tauri::AppHandle, path: &str) -> std::path::PathBuf {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut hasher);
    let key = format!("{:016x}", hasher.finish());
    let base = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("typeleft"));
    base.join("backups").join(key)
}

fn backup_entries(dir: &std::path::Path) -> Vec<(String, i64, u64)> {
    let mut entries: Vec<(String, i64, u64)> = std::fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("bak") {
                return None;
            }
            let id = path.file_stem()?.to_string_lossy().to_string();
            let created = id.parse::<i64>().ok()?;
            let size = entry.metadata().ok()?.len();
            Some((id, created, size))
        })
        .collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1));
    entries
}

fn prune_backups(dir: &std::path::Path, keep: usize) {
    let entries = backup_entries(dir);
    for (id, _, _) in entries.into_iter().skip(keep) {
        let _ = std::fs::remove_file(dir.join(format!("{}.bak", id)));
    }
}

#[tauri::command]
fn save_backup(app: tauri::AppHandle, path: String, content: String) -> Result<(), String> {
    let dir = backup_dir(&app, &path);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    std::fs::write(dir.join(format!("{}.bak", now)), &content).map_err(|e| e.to_string())?;
    prune_backups(&dir, 20);
    Ok(())
}

#[tauri::command]
fn list_backups(app: tauri::AppHandle, path: String) -> Vec<BackupMeta> {
    let dir = backup_dir(&app, &path);
    let file_mtime = file_mtime_ms(std::path::Path::new(&path)).unwrap_or(0);
    backup_entries(&dir)
        .into_iter()
        .map(|(id, created, size)| BackupMeta {
            id,
            created,
            size,
            is_newer: created > file_mtime,
        })
        .collect()
}

#[tauri::command]
fn latest_backup(app: tauri::AppHandle, path: String) -> Option<BackupMeta> {
    list_backups(app, path).into_iter().next()
}

fn draft_file(app: &tauri::AppHandle) -> std::path::PathBuf {
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("typeleft"))
        .join("drafts");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("latest.json")
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Draft {
    content: String,
    file_path: Option<String>,
    saved_at: i64,
}

#[tauri::command]
fn save_draft(app: tauri::AppHandle, content: String, file_path: Option<String>) -> Result<(), String> {
    let saved_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let draft = Draft { content, file_path, saved_at };
    let json = serde_json::to_string(&draft).map_err(|e| e.to_string())?;
    std::fs::write(draft_file(&app), json).map_err(|e| e.to_string())
}

#[tauri::command]
fn load_draft(app: tauri::AppHandle) -> Option<Draft> {
    let text = std::fs::read_to_string(draft_file(&app)).ok()?;
    serde_json::from_str(&text).ok()
}

#[tauri::command]
fn clear_draft(app: tauri::AppHandle) -> Result<(), String> {
    let path = draft_file(&app);
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn themes_dir(app: &tauri::AppHandle) -> std::path::PathBuf {
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("typeleft"))
        .join("themes");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[tauri::command]
fn get_theme_dir(app: tauri::AppHandle) -> Result<String, String> {
    Ok(themes_dir(&app).to_string_lossy().to_string())
}

#[tauri::command]
fn list_themes(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    let dir = themes_dir(&app);
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if name.to_lowercase().ends_with(".css") && !name.to_lowercase().ends_with(".user.css") {
                Some(name)
            } else {
                None
            }
        })
        .collect();
    names.sort();
    Ok(names)
}

#[tauri::command]
fn read_theme_file(app: tauri::AppHandle, name: String) -> Result<String, String> {
    let base = themes_dir(&app);
    let canon_base = base.canonicalize().map_err(|e| e.to_string())?;
    let target = base.join(&name);
    let canon_target = target
        .canonicalize()
        .map_err(|_| "theme file not found".to_string())?;
    if !canon_target.starts_with(&canon_base) {
        return Err("theme path escapes theme directory".into());
    }
    std::fs::read_to_string(canon_target).map_err(|e| e.to_string())
}

#[tauri::command]
fn read_theme_binary(app: tauri::AppHandle, name: String) -> Result<String, String> {
    use base64::Engine as _;
    let base = themes_dir(&app);
    let canon_base = base.canonicalize().map_err(|e| e.to_string())?;
    let canon_target = base
        .join(&name)
        .canonicalize()
        .map_err(|_| "theme file not found".to_string())?;
    if !canon_target.starts_with(&canon_base) {
        return Err("theme path escapes theme directory".into());
    }
    let bytes = std::fs::read(canon_target).map_err(|e| e.to_string())?;
    Ok(base64::engine::general_purpose::STANDARD.encode(&bytes))
}

#[tauri::command]
fn theme_file_exists(app: tauri::AppHandle, name: String) -> bool {
    let base = themes_dir(&app);
    let Ok(canon_base) = base.canonicalize() else {
        return false;
    };
    let Ok(canon_target) = base.join(&name).canonicalize() else {
        return false;
    };
    canon_target.starts_with(&canon_base) && canon_target.is_file()
}

#[tauri::command]
fn open_theme_dir(app: tauri::AppHandle) -> Result<(), String> {
    open::that(themes_dir(&app)).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_file_mtime(path: String) -> Option<i64> {
    file_mtime_ms(std::path::Path::new(&expand_tilde(&path))).ok()
}

#[tauri::command]
fn read_backup(app: tauri::AppHandle, path: String, id: String) -> Result<String, String> {
    let file = backup_dir(&app, &path).join(format!("{}.bak", id));
    std::fs::read_to_string(&file).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_backup(app: tauri::AppHandle, path: String, id: String) -> Result<(), String> {
    let file = backup_dir(&app, &path).join(format!("{}.bak", id));
    if file.exists() {
        std::fs::remove_file(&file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn clear_backups(app: tauri::AppHandle, path: String) -> Result<(), String> {
    let dir = backup_dir(&app, &path);
    for (id, _, _) in backup_entries(&dir) {
        let _ = std::fs::remove_file(dir.join(format!("{}.bak", id)));
    }
    Ok(())
}

fn load_list<T: for<'de> serde::Deserialize<'de>>(app: &tauri::AppHandle, key: &str) -> Vec<T> {
    let settings = load_settings_raw(app);
    settings.get(key)
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default()
}

fn save_list<T: serde::Serialize>(app: &tauri::AppHandle, key: &str, list: Vec<T>) -> Result<(), String> {
    let mut settings = load_settings_raw(app);
    settings.insert(key.into(), serde_json::to_value(&list).map_err(|e| e.to_string())?);
    save_settings_raw(app, settings)
}

#[tauri::command]
fn get_export_configs(app: tauri::AppHandle) -> Vec<ExportConfig> {
    load_list(&app, "exportConfigs")
}

#[tauri::command]
fn save_export_config(app: tauri::AppHandle, config: ExportConfig) -> Result<(), String> {
    let mut configs: Vec<ExportConfig> = load_list(&app, "exportConfigs");
    if let Some(existing) = configs.iter_mut().find(|c| c.id == config.id) {
        *existing = config;
    } else {
        configs.push(config);
    }
    save_list(&app, "exportConfigs", configs)
}

#[tauri::command]
fn delete_export_config(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let mut configs: Vec<ExportConfig> = load_list(&app, "exportConfigs");
    configs.retain(|c| c.id != id);
    save_list(&app, "exportConfigs", configs)
}

#[tauri::command]
fn reorder_export_configs(app: tauri::AppHandle, ids: Vec<String>) -> Result<(), String> {
    let configs: Vec<ExportConfig> = load_list(&app, "exportConfigs");
    let mut ordered: Vec<ExportConfig> = Vec::with_capacity(configs.len());
    for id in &ids {
        if let Some(config) = configs.iter().find(|c| &c.id == id) {
            ordered.push(config.clone());
        }
    }
    for config in configs {
        if !ordered.iter().any(|c| c.id == config.id) {
            ordered.push(config);
        }
    }
    save_list(&app, "exportConfigs", ordered)
}

#[tauri::command]
fn get_settings_path(app: tauri::AppHandle) -> String {
    settings_path(&app).to_string_lossy().to_string()
}

/// Open a URL in the default browser.
#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut c = std::process::Command::new("open");
        c.arg(&url);
        c
    };
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut c = std::process::Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler").arg(&url);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(&url);
        c
    };
    command.spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Open a file or folder with the platform's default handler.
#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        return std::process::Command::new("cmd")
            .args(["/C", "start", "", &path])
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string());
    }
    #[cfg(not(target_os = "windows"))]
    {
        #[cfg(target_os = "macos")]
        let command = "open";
        #[cfg(all(unix, not(target_os = "macos")))]
        let command = "xdg-open";
        std::process::Command::new(command)
            .arg(&path)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn get_image_upload_configs(app: tauri::AppHandle) -> Vec<ImageUploadConfig> {
    load_list(&app, "imageUploadConfigs")
}

#[tauri::command]
fn save_image_upload_config(app: tauri::AppHandle, config: ImageUploadConfig) -> Result<(), String> {
    let mut configs: Vec<ImageUploadConfig> = load_list(&app, "imageUploadConfigs");
    if let Some(existing) = configs.iter_mut().find(|c| c.id == config.id) {
        *existing = config;
    } else {
        configs.push(config);
    }
    save_list(&app, "imageUploadConfigs", configs)
}

#[tauri::command]
fn delete_image_upload_config(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let mut configs: Vec<ImageUploadConfig> = load_list(&app, "imageUploadConfigs");
    configs.retain(|c| c.id != id);
    save_list(&app, "imageUploadConfigs", configs)
}

#[tauri::command]
fn upload_image(app: tauri::AppHandle, base64_data: String, file_name: String) -> Result<String, String> {
    use base64::Engine as _;
    let configs: Vec<ImageUploadConfig> = load_list(&app, "imageUploadConfigs");
    let cfg = configs.into_iter().next().ok_or("no upload configuration")?;
    if cfg.provider != "http" {
        return Err(format!("unsupported provider: {}", cfg.provider));
    }
    if cfg.host.trim().is_empty() {
        return Err("upload url is empty".into());
    }
    let raw = base64_data
        .split(',')
        .last()
        .unwrap_or(&base64_data)
        .to_string();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(raw.as_bytes())
        .map_err(|e| e.to_string())?;
    let safe_name = file_name
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
        .collect::<String>();
    let tmp = std::env::temp_dir().join(format!("typeleft-upload-{}-{}", std::process::id(), safe_name));
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;

    let mut cmd = std::process::Command::new("curl");
    cmd.arg("-sS").arg("-X").arg("POST");
    if !cfg.password.trim().is_empty() {
        cmd.arg("-H").arg(format!("Authorization: Bearer {}", cfg.password.trim()));
    }
    cmd.arg("-F").arg(format!("file=@{};filename={}", tmp.to_string_lossy(), safe_name));
    cmd.arg(&cfg.host);

    let output = cmd.output().map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&tmp);
    let output = output?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).to_string());
    }
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
    let url = json.get("url")
        .and_then(|v| v.as_str())
        .or_else(|| json.pointer("/data/url").and_then(|v| v.as_str()))
        .or_else(|| json.get("data").and_then(|v| v.as_str()))
        .unwrap_or("")
        .to_string();
    if url.is_empty() {
        return Err(format!("upload response has no url: {}", text));
    }
    if !cfg.base_url.trim().is_empty() && url.starts_with('/') {
        return Ok(format!("{}{}", cfg.base_url.trim_end_matches('/'), url));
    }
    Ok(url)
}

#[tauri::command]
fn list_recent_folders(app: tauri::AppHandle) -> Vec<String> {
    load_list(&app, "recentFolders")
}

#[tauri::command]
fn save_recent_folder(app: tauri::AppHandle, path: String) -> Result<(), String> {
    let mut folders: Vec<String> = load_list(&app, "recentFolders");
    folders.retain(|p| p != &path);
    folders.insert(0, path);
    if folders.len() > 10 { folders.truncate(10); }
    save_list(&app, "recentFolders", folders)
}

#[tauri::command]
fn clear_recent_folders(app: tauri::AppHandle) -> Result<(), String> {
    save_list(&app, "recentFolders", Vec::<String>::new())
}

fn log_path() -> std::path::PathBuf {
    std::env::temp_dir().join("typeleft_errors.log")
}

fn append_log(message: &str) {
    let _ = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(log_path())
        .and_then(|mut f| {
            use std::io::Write;
            writeln!(&mut f, "[Typeleft] {}", message)
        });
}

#[tauri::command]
fn get_log_path() -> String {
    log_path().to_string_lossy().to_string()
}

#[tauri::command]
fn read_log() -> String {
    let text = std::fs::read_to_string(log_path()).unwrap_or_default();
    // Only the tail matters; keep the UI responsive on a huge log.
    const LIMIT: usize = 64 * 1024;
    if text.len() > LIMIT {
        text[text.len() - LIMIT..].to_string()
    } else {
        text
    }
}

#[tauri::command]
fn clear_log() -> Result<(), String> {
    std::fs::write(log_path(), "").map_err(|e| e.to_string())
}

/// Minimal CLI (#169 / #170):
/// `typeleft <file>` · `typeleft --new` · `typeleft --folder <dir>` · `--help` · `--version`
struct CliArgs {
    file: Option<String>,
    folder: Option<String>,
    new_document: bool,
    help: bool,
    version: bool,
}

fn parse_cli() -> CliArgs {
    parse_cli_from(std::env::args().skip(1))
}

fn parse_cli_from<I: IntoIterator<Item = String>>(input: I) -> CliArgs {
    let mut args = CliArgs { file: None, folder: None, new_document: false, help: false, version: false };
    let mut iter = input.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--help" | "-h" => args.help = true,
            "--version" | "-V" => args.version = true,
            "--new" | "-n" => args.new_document = true,
            "--folder" | "-d" => args.folder = iter.next(),
            other if !other.starts_with('-') => {
                if args.file.is_none() {
                    args.file = Some(other.to_string());
                }
            }
            _ => {}
        }
    }
    args
}

fn cli_usage() -> String {
    format!(
        "Typeleft {}\n\nUsage:\n  typeleft [file]           Open a Markdown file\n  typeleft --new           Start with an empty document\n  typeleft --folder <dir>  Open a folder in the sidebar\n  typeleft --help          Show this help\n  typeleft --version       Print the version",
        env!("CARGO_PKG_VERSION")
    )
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PandocInfo {
    found: bool,
    path: String,
    version: String,
}

fn pandoc_candidates(custom: Option<&str>) -> Vec<String> {
    let mut candidates = Vec::new();
    if let Some(path) = custom {
        let trimmed = path.trim();
        if !trimmed.is_empty() {
            candidates.push(expand_tilde(trimmed));
        }
    }
    candidates.push("pandoc".to_string());
    #[cfg(target_os = "macos")]
    {
        candidates.push("/opt/homebrew/bin/pandoc".to_string());
        candidates.push("/usr/local/bin/pandoc".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        candidates.push("pandoc.exe".to_string());
    }
    candidates
}

fn find_pandoc(custom: Option<&str>) -> Option<(String, String)> {
    for candidate in pandoc_candidates(custom) {
        if let Ok(output) = std::process::Command::new(&candidate).arg("--version").output() {
            if output.status.success() {
                let version = String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .next()
                    .unwrap_or("pandoc")
                    .trim()
                    .to_string();
                return Some((candidate, version));
            }
        }
    }
    None
}

fn find_pdf_engine() -> Option<String> {
    for engine in ["tectonic", "xelatex", "weasyprint", "wkhtmltopdf"] {
        if std::process::Command::new(engine)
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            return Some(engine.to_string());
        }
    }
    None
}

#[tauri::command]
fn detect_pandoc(custom_path: Option<String>) -> PandocInfo {
    match find_pandoc(custom_path.as_deref()) {
        Some((path, version)) => PandocInfo { found: true, path, version },
        None => PandocInfo { found: false, path: String::new(), version: String::new() },
    }
}

/// Arguments that turn a GFM input file into `format`.
fn pandoc_format_args(format: &str, target: &str, pdf_engine: Option<&str>) -> Result<Vec<String>, String> {
    let mut args: Vec<String> = Vec::new();
    match format {
        "docx" | "odt" | "epub" | "latex" | "rst" | "rtf" | "opml" | "pptx" => {
            args.extend(["-t".into(), format.into()]);
        }
        "revealjs" => {
            args.extend([
                "-t".into(),
                "revealjs".into(),
                "-s".into(),
                "--variable".into(),
                "revealjs-url=https://unpkg.com/reveal.js@4".into(),
            ]);
        }
        "pdf" => {
            args.extend(["-t".into(), "pdf".into()]);
            match pdf_engine {
                Some(engine) => args.push(format!("--pdf-engine={}", engine)),
                None => return Err("pdf-engine-missing".into()),
            }
        }
        "markdown-gfm" => args.extend(["-t".into(), "gfm".into()]),
        "markdown-commonmark" => args.extend(["-t".into(), "commonmark".into()]),
        "plain" => args.extend(["-t".into(), "plain".into()]),
        other => return Err(format!("unsupported-format:{}", other)),
    }
    args.extend(["-o".into(), target.to_string()]);
    Ok(args)
}

/// Map the settings tokens that Pandoc can understand (LaTeX/HTML outputs).
fn pandoc_style_args(
    body_font: Option<&str>,
    code_font: Option<&str>,
    font_size: Option<&str>,
    direction: Option<&str>,
) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(font) = body_font.filter(|f| !f.trim().is_empty()) {
        args.extend(["--variable".into(), format!("mainfont={}", font.trim())]);
        args.extend(["--variable".into(), format!("sansfont={}", font.trim())]);
    }
    if let Some(font) = code_font.filter(|f| !f.trim().is_empty()) {
        args.extend(["--variable".into(), format!("monofont={}", font.trim())]);
    }
    if let Some(size) = font_size.filter(|s| !s.trim().is_empty()) {
        let value = size.trim();
        let numeric = value.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        if numeric.parse::<f32>().is_ok() && ["pt", "mm", "cm", "in"].iter().any(|u| value.ends_with(u)) {
            args.extend(["--variable".into(), format!("fontsize={}", value)]);
        }
    }
    if direction == Some("rtl") {
        args.extend(["--variable".into(), "dir=rtl".into()]);
    }
    args
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
struct PrintOptions {
    paper: Option<String>,
    orientation: Option<String>,
    width_mm: Option<f64>,
    height_mm: Option<f64>,
    margin_top: Option<f64>,
    margin_bottom: Option<f64>,
    margin_left: Option<f64>,
    margin_right: Option<f64>,
    body_font: Option<String>,
    heading_font: Option<String>,
    code_font: Option<String>,
    cjk_font: Option<String>,
    font_size: Option<f64>,
    line_height: Option<f64>,
    paragraph_spacing: Option<f64>,
    first_line_indent: Option<f64>,
    heading_numbering: Option<bool>,
    page_breaks: Option<bool>,
    toc: Option<bool>,
    toc_depth: Option<u32>,
    cover_title: Option<String>,
    cover_subtitle: Option<String>,
    cover_author: Option<String>,
    cover_date: Option<String>,
    cover: Option<bool>,
    header_left: Option<String>,
    header_center: Option<String>,
    header_right: Option<String>,
    footer_left: Option<String>,
    footer_center: Option<String>,
    footer_right: Option<String>,
    even_header_left: Option<String>,
    even_header_center: Option<String>,
    even_header_right: Option<String>,
    even_footer_left: Option<String>,
    even_footer_center: Option<String>,
    even_footer_right: Option<String>,
    different_odd_even: Option<bool>,
    different_first: Option<bool>,
    page_number_format: Option<String>,
    page_start: Option<u32>,
    subject: Option<String>,
    keywords: Option<String>,
    image_max_width: Option<String>,
    css: Option<String>,
    cover_html: Option<String>,
    code_highlight: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EngineInfo {
    name: String,
    found: bool,
    path: String,
    version: String,
}

struct PrintJob {
    child: Mutex<Option<std::process::Child>>,
    canceled: std::sync::atomic::AtomicBool,
}

impl PrintJob {
    fn new() -> Self {
        Self {
            child: Mutex::new(None),
            canceled: std::sync::atomic::AtomicBool::new(false),
        }
    }
}

fn engine_binary(name: &str, overrides: Option<&HashMap<String, String>>) -> Option<(String, String)> {
    let custom = overrides
        .and_then(|map| map.get(name))
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let mut candidates: Vec<String> = Vec::new();
    if let Some(path) = custom {
        candidates.push(path);
    }
    candidates.push(name.to_string());
    for candidate in candidates {
        if let Ok(output) = std::process::Command::new(&candidate).arg("--version").output() {
            if output.status.success() {
                let version = String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .next()
                    .unwrap_or(name)
                    .trim()
                    .to_string();
                return Some((candidate, version));
            }
        }
    }
    None
}

fn detect_engines(overrides: Option<HashMap<String, String>>) -> Vec<EngineInfo> {
    let mut out = Vec::new();
    for name in ["pandoc", "xelatex", "tectonic", "weasyprint"] {
        match engine_binary(name, overrides.as_ref()) {
            Some((path, version)) => out.push(EngineInfo {
                name: name.to_string(),
                found: true,
                path,
                version,
            }),
            None => out.push(EngineInfo {
                name: name.to_string(),
                found: false,
                path: String::new(),
                version: String::new(),
            }),
        }
    }
    out
}

fn eps_escape(value: &str) -> String {
    value
        .replace('\\', "\\textbackslash{}")
        .replace('&', "\\&")
        .replace('%', "\\%")
        .replace('$', "\\$")
        .replace('#', "\\#")
        .replace('_', "\\_")
        .replace('{', "\\{")
        .replace('}', "\\}")
        .replace('~', "\\textasciitilde{}")
        .replace('^', "\\textasciicircum{}")
}

fn paper_mm(options: &PrintOptions) -> (f64, f64) {
    let name = options.paper.as_deref().unwrap_or("A4");
    let (w, h) = match name {
        "A3" => (297.0, 420.0),
        "A5" => (148.0, 210.0),
        "B5" => (176.0, 250.0),
        "Letter" => (215.9, 279.4),
        "custom" => (
            options.width_mm.unwrap_or(210.0),
            options.height_mm.unwrap_or(297.0),
        ),
        _ => (210.0, 297.0),
    };
    if options.orientation.as_deref() == Some("landscape") {
        (h, w)
    } else {
        (w, h)
    }
}

fn latex_page_args(options: &PrintOptions) -> Vec<String> {
    let (w, h) = paper_mm(options);
    let top = options.margin_top.unwrap_or(25.4);
    let bottom = options.margin_bottom.unwrap_or(25.4);
    let left = options.margin_left.unwrap_or(31.8);
    let right = options.margin_right.unwrap_or(31.8);
    let mut args = Vec::new();
    for value in [
        format!("geometry:paperwidth={:.1}mm", w),
        format!("geometry:paperheight={:.1}mm", h),
        format!("geometry:top={:.1}mm", top),
        format!("geometry:bottom={:.1}mm", bottom),
        format!("geometry:left={:.1}mm", left),
        format!("geometry:right={:.1}mm", right),
        "geometry:includeheadfoot".into(),
    ] {
        args.extend(["-V".into(), value]);
    }
    let size = options.font_size.unwrap_or(11.0);
    let size = if size <= 10.5 { "10pt" } else if size >= 11.5 { "12pt" } else { "11pt" };
    args.extend(["-V".into(), format!("fontsize:{}", size)]);
    if let Some(line) = options.line_height {
        args.extend(["-V".into(), format!("linestretch:{:.2}", line)]);
    }
    if options.first_line_indent.unwrap_or(0.0) > 0.0 {
        args.extend(["-V".into(), "indent:true".into()]);
    }
    args
}

fn latex_header(options: &PrintOptions) -> String {
    let mut header = String::from("\\usepackage{fancyhdr}\n\\usepackage{lastpage}\n\\pagestyle{fancy}\n\\fancyhf{}\n");
    let odd_even = options.different_odd_even.unwrap_or(false);
    let render = |text: &str| {
        text
            .replace("{page}", "\\thepage{}")
            .replace("{total}", "\\pageref{LastPage}")
            .replace("{title}", &eps_escape(options.cover_title.as_deref().unwrap_or("")))
            .replace("{author}", &eps_escape(options.cover_author.as_deref().unwrap_or("")))
            .replace("{date}", &eps_escape(options.cover_date.as_deref().unwrap_or("")))
    };
    let slot_name = |side: &str, odd: bool| -> String {
        if !odd_even { return side.to_string(); }
        let parity = if odd { 'O' } else { 'E' };
        format!("{}{}", side, parity)
    };
    let entries: [(&str, &Option<String>, bool); 6] = [
        ("L", &options.header_left, true),
        ("C", &options.header_center, true),
        ("R", &options.header_right, true),
        ("L", &options.footer_left, false),
        ("C", &options.footer_center, false),
        ("R", &options.footer_right, false),
    ];
    for (side, value, is_header) in entries {
        if let Some(text) = value.as_ref().filter(|v| !v.trim().is_empty()) {
            let command = if is_header { "fancyhead" } else { "fancyfoot" };
            header.push_str(&format!("\\{}[{}]{{{}}}\n", command, slot_name(side, true), render(text)));
        }
    }
    if odd_even {
        let even: Vec<(&str, &Option<String>, bool)> = vec![
            ("L", &options.even_header_left, true),
            ("C", &options.even_header_center, true),
            ("R", &options.even_header_right, true),
            ("L", &options.even_footer_left, false),
            ("C", &options.even_footer_center, false),
            ("R", &options.even_footer_right, false),
        ];
        for (side, value, is_header) in even {
            if let Some(text) = value.as_ref().filter(|v| !v.trim().is_empty()) {
                let command = if is_header { "fancyhead" } else { "fancyfoot" };
                header.push_str(&format!("\\{}[{}]{{{}}}\n", command, slot_name(side, false), render(text)));
            }
        }
    }
    if options.different_first.unwrap_or(false) {
        header.push_str("\\fancypagestyle{plain}{\\fancyhf{}\\renewcommand{\\headrulewidth}{0pt}}\n");
        header.push_str("\\AtBeginDocument{\\thispagestyle{empty}}\n");
    }
    if options.cover.unwrap_or(true) {
        header.push_str("\\renewcommand{\\maketitle}{}\n");
    }
    let format = options.page_number_format.as_deref().unwrap_or("arabic");
    let command = match format {
        "roman" => "roman",
        "Roman" => "Roman",
        "alpha" => "alph",
        "Alpha" => "Alph",
        _ => "arabic",
    };
    header.push_str(&format!("\\pagenumbering{{{}}}\n", command));
    if let Some(start) = options.page_start.filter(|v| *v > 0) {
        header.push_str(&format!("\\setcounter{{page}}{{{}}}\n", start));
    }
    if let Some(font) = options.heading_font.as_ref().filter(|v| !v.trim().is_empty()) {
        header.push_str("\\usepackage{sectsty}\n");
        header.push_str(&format!("\\allsectionsfont{{\\fontspec{{{}}}}}\n", eps_escape(font)));
    }
    if options.page_breaks.unwrap_or(true) {
        header.push_str("\\let\\oldsection\\section\n\\renewcommand{\\section}{\\clearpage\\oldsection}\n");
    }
    header
}

fn latex_cover(options: &PrintOptions) -> String {
    let title = eps_escape(options.cover_title.as_deref().unwrap_or(""));
    let subtitle = eps_escape(options.cover_subtitle.as_deref().unwrap_or(""));
    let author = eps_escape(options.cover_author.as_deref().unwrap_or(""));
    let date = eps_escape(options.cover_date.as_deref().unwrap_or(""));
    format!(
        "\\begin{{titlepage}}\n\\centering\n\\vspace*{{4cm}}\n{{\\Huge\\bfseries {}\\par}}\n\\vspace{{1.2cm}}\n{{\\Large {}\\par}}\n\\vfill\n{{\\large {}\\par}}\n\\vspace{{0.6cm}}\n{{\\large {}\\par}}\n\\end{{titlepage}}\n",
        title, subtitle, author, date
    )
}

#[tauri::command]
fn detect_print_engines(overrides: Option<HashMap<String, String>>) -> Vec<EngineInfo> {
    detect_engines(overrides)
}

fn resolve_engine_path(name: &str, custom: Option<&str>) -> Result<String, String> {
    if let Some(path) = custom.map(|v| v.trim()).filter(|v| !v.is_empty()) {
        if std::path::Path::new(path).exists() {
            return Ok(path.to_string());
        }
        return Err(format!("engine-path-invalid:{}", path));
    }
    match engine_binary(name, None) {
        Some((path, _)) => Ok(path),
        None => Err(format!("engine-not-found:{}", name)),
    }
}

#[tauri::command]
fn cancel_print_export(state: tauri::State<PrintJob>) -> Result<(), String> {
    state.canceled.store(true, std::sync::atomic::Ordering::SeqCst);
    if let Ok(mut guard) = state.child.lock() {
        if let Some(child) = guard.as_mut() {
            let _ = child.kill();
        }
    }
    Ok(())
}

#[tauri::command]
async fn pandoc_export_print(
    app: tauri::AppHandle,
    markdown: String,
    target_path: String,
    base_path: Option<String>,
    pandoc_path: Option<String>,
    engine: String,
    engine_path: Option<String>,
    options: PrintOptions,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        pandoc_export_print_blocking(
            app,
            markdown,
            target_path,
            base_path,
            pandoc_path,
            engine,
            engine_path,
            options,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

fn pandoc_export_print_blocking(
    app: tauri::AppHandle,
    markdown: String,
    target_path: String,
    base_path: Option<String>,
    pandoc_path: Option<String>,
    engine: String,
    engine_path: Option<String>,
    options: PrintOptions,
) -> Result<(), String> {
    let (pandoc, _) = find_pandoc(pandoc_path.as_deref()).ok_or("pandoc-not-found")?;
    let state = app.state::<PrintJob>();
    let engine_name = match engine.as_str() {
        "xelatex" | "tectonic" | "weasyprint" => engine.as_str(),
        other => return Err(format!("unsupported-engine:{}", other)),
    };
    let engine_bin = resolve_engine_path(engine_name, engine_path.as_deref())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let temp = std::env::temp_dir().join(format!("typeleft-print-{}.md", stamp));
    std::fs::write(&temp, markdown).map_err(|e| e.to_string())?;

    let mut command = std::process::Command::new(pandoc);
    command.arg(&temp).args(["-f", "gfm", "-t", "pdf", "-o", &target_path]);
    command.arg(format!("--pdf-engine={}", engine_bin));
    command.args(["--standalone"]);
    if options.toc.unwrap_or(true) {
        command.arg("--toc");
        command.arg(format!("--toc-depth={}", options.toc_depth.unwrap_or(3).clamp(1, 6)));
    }
    if options.heading_numbering.unwrap_or(false) {
        command.arg("--number-sections");
    }
    if let Some(style) = options.code_highlight.as_deref() {
        let allowed = ["pygments", "tango", "espresso", "zenburn", "kate", "monochrome", "breezedark", "haddock"];
        if allowed.contains(&style) {
            command.arg(format!("--highlight-style={}", style));
        }
    }
    let mut metadatas: Vec<(String, String)> = Vec::new();
    if let Some(title) = options.cover_title.clone().filter(|v| !v.trim().is_empty()) {
        metadatas.push(("title".into(), title));
    }
    if let Some(author) = options.cover_author.clone().filter(|v| !v.trim().is_empty()) {
        metadatas.push(("author".into(), author));
    }
    if let Some(date) = options.cover_date.clone().filter(|v| !v.trim().is_empty()) {
        metadatas.push(("date".into(), date));
    }
    if let Some(subject) = options.subject.clone().filter(|v| !v.trim().is_empty()) {
        metadatas.push(("subject".into(), subject));
    }
    if let Some(keywords) = options.keywords.clone().filter(|v| !v.trim().is_empty()) {
        metadatas.push(("keywords".into(), keywords));
    }
    for (key, value) in metadatas {
        command.args(["--metadata", &format!("{}={}", key, value)]);
    }
    if let Some(base) = base_path.as_ref().filter(|b| !b.trim().is_empty()) {
        if std::path::Path::new(base).is_dir() {
            command.current_dir(base);
            command.arg(format!("--resource-path={}", base));
        }
    }

    let mut temps: Vec<std::path::PathBuf> = vec![temp.clone()];
    if engine_name == "weasyprint" {
        if let Some(css) = options.css.as_ref().filter(|v| !v.trim().is_empty()) {
            let css_path = std::env::temp_dir().join(format!("typeleft-print-{}.css", stamp));
            std::fs::write(&css_path, css).map_err(|e| e.to_string())?;
            command.arg(format!("--css={}", css_path.to_string_lossy()));
            temps.push(css_path);
        }
        if let Some(cover) = options.cover_html.as_ref().filter(|v| !v.trim().is_empty()) {
            let cover_path = std::env::temp_dir().join(format!("typeleft-print-{}-cover.html", stamp));
            std::fs::write(&cover_path, cover).map_err(|e| e.to_string())?;
            command.arg(format!("--include-before-body={}", cover_path.to_string_lossy()));
            temps.push(cover_path);
        }
    } else {
        let header = latex_header(&options);
        let header_path = std::env::temp_dir().join(format!("typeleft-print-{}-header.tex", stamp));
        std::fs::write(&header_path, header).map_err(|e| e.to_string())?;
        command.arg(format!("--include-in-header={}", header_path.to_string_lossy()));
        temps.push(header_path);
        if options.cover.unwrap_or(true) {
            let cover_path = std::env::temp_dir().join(format!("typeleft-print-{}-cover.tex", stamp));
            std::fs::write(&cover_path, latex_cover(&options)).map_err(|e| e.to_string())?;
            command.arg(format!("--include-before-body={}", cover_path.to_string_lossy()));
            temps.push(cover_path);
        }
        command.args(latex_page_args(&options));
        if let Some(font) = options.body_font.as_ref().filter(|v| !v.trim().is_empty()) {
            command.args(["-V", &format!("mainfont={}", font)]);
        }
        if let Some(font) = options.code_font.as_ref().filter(|v| !v.trim().is_empty()) {
            command.args(["-V", &format!("monofont={}", font)]);
        }
        if let Some(font) = options.cjk_font.as_ref().filter(|v| !v.trim().is_empty()) {
            command.args(["-V", &format!("CJKmainfont={}", font)]);
        }
    }

    command.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let stderr = child.stderr.take();
    state.canceled.store(false, std::sync::atomic::Ordering::SeqCst);
    {
        let mut guard = state.child.lock().map_err(|e| e.to_string())?;
        *guard = Some(child);
    }
    let _ = app.emit("PrintExportProgress", serde_json::json!({"stage": "compiling", "engine": engine_name}));
    let result = loop {
        {
            let mut guard = state.child.lock().map_err(|e| e.to_string())?;
            let Some(child) = guard.as_mut() else {
                break Err("canceled".to_string());
            };
            match child.try_wait() {
                Ok(Some(status)) => {
                    let _child = guard.take().unwrap();
                    let stderr = stderr.and_then(|mut handle| {
                        let mut text = String::new();
                        use std::io::Read;
                        let _ = handle.read_to_string(&mut text);
                        Some(text)
                    });
                    let canceled = state.canceled.load(std::sync::atomic::Ordering::SeqCst);
                    break if canceled {
                        Err("canceled".to_string())
                    } else if status.success() {
                        Ok(())
                    } else {
                        Err(stderr.unwrap_or_else(|| "print-export-failed".into()).trim().to_string())
                    };
                }
                Ok(None) => {}
                Err(err) => {
                    let _ = guard.take();
                    break Err(err.to_string());
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(120));
    };
    for path in temps {
        let _ = std::fs::remove_file(path);
    }
    match result {
        Ok(()) => {
            let _ = app.emit("PrintExportProgress", serde_json::json!({"stage": "done"}));
            Ok(())
        }
        Err(err) if err == "canceled" => {
            let _ = app.emit("PrintExportProgress", serde_json::json!({"stage": "canceled"}));
            Err("canceled".into())
        }
        Err(err) => Err(err),
    }
}

#[tauri::command]
fn pandoc_export(
    markdown: String,
    format: String,
    target_path: String,
    base_path: Option<String>,
    title: Option<String>,
    pdf_engine: Option<String>,
    custom_path: Option<String>,
    body_font: Option<String>,
    code_font: Option<String>,
    font_size: Option<String>,
    direction: Option<String>,
) -> Result<(), String> {
    let (pandoc, _) = find_pandoc(custom_path.as_deref()).ok_or("pandoc-not-found")?;
    let engine = pdf_engine
        .filter(|value| !value.trim().is_empty())
        .or_else(if format == "pdf" { find_pdf_engine } else { || None });
    let args = pandoc_format_args(&format, &target_path, engine.as_deref())?;

    let temp = std::env::temp_dir().join(format!(
        "typeleft-export-{}.md",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    ));
    std::fs::write(&temp, markdown).map_err(|e| e.to_string())?;

    let mut command = std::process::Command::new(pandoc);
    command.arg(&temp).args(["-f", "gfm"]).args(&args);
    command.args(pandoc_style_args(
        body_font.as_deref(),
        code_font.as_deref(),
        font_size.as_deref(),
        direction.as_deref(),
    ));
    if let Some(title) = title.filter(|t| !t.trim().is_empty()) {
        command.args(["--metadata", &format!("title={}", title)]);
    }
    if let Some(base) = base_path.filter(|b| !b.trim().is_empty()) {
        if std::path::Path::new(&base).is_dir() {
            command.current_dir(&base);
            command.arg(format!("--resource-path={}", base));
        }
    }
    let output = command.output().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&temp);
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(())
}

#[tauri::command]
fn pandoc_import(path: String, custom_path: Option<String>) -> Result<String, String> {
    let (pandoc, _) = find_pandoc(custom_path.as_deref()).ok_or("pandoc-not-found")?;
    let source = std::path::Path::new(&path);
    let parent = source.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let stem = source
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "import".into());
    let mut command = std::process::Command::new(pandoc);
    command.arg(&path).args(["-t", "gfm"]);
    let ext = source
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if ext != "md" && ext != "markdown" && ext != "txt" {
        let media = parent.join(format!("{}_files", stem));
        command.arg(format!("--extract-media={}", media.to_string_lossy()));
    }
    let output = command.output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Split a user command template, honouring single and double quotes.
fn split_command(template: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for ch in template.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => current.push(ch),
            None if ch == '\'' || ch == '"' => quote = Some(ch),
            None if ch.is_whitespace() => {
                if !current.is_empty() {
                    parts.push(std::mem::take(&mut current));
                }
            }
            None => current.push(ch),
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

#[tauri::command]
fn run_export_command(
    template: String,
    markdown: String,
    target_path: String,
    base_path: Option<String>,
    title: Option<String>,
) -> Result<(), String> {
    let parts = split_command(&template);
    if parts.is_empty() {
        return Err("empty-command".into());
    }
    let temp = std::env::temp_dir().join(format!(
        "typeleft-custom-{}.md",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    ));
    std::fs::write(&temp, markdown).map_err(|e| e.to_string())?;
    let input = temp.to_string_lossy().to_string();
    let args: Vec<String> = parts[1..]
        .iter()
        .map(|arg| {
            arg.replace("{input}", &input)
                .replace("{output}", &target_path)
                .replace("{title}", title.as_deref().unwrap_or(""))
        })
        .collect();
    let mut command = std::process::Command::new(&parts[0]);
    command.args(&args);
    if let Some(base) = base_path.filter(|b| !b.trim().is_empty()) {
        if std::path::Path::new(&base).is_dir() {
            command.current_dir(base);
        }
    }
    let output = command.output().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&temp);
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(())
}

#[tauri::command]
fn pick_export_path(app: tauri::AppHandle, file_name: String, extension: String) {
    let handle = app.clone();
    let mut builder = app.dialog().file();
    if !extension.trim().is_empty() {
        builder = builder.add_filter(extension.to_uppercase(), &[extension.as_str()]);
    }
    builder.set_file_name(file_name).save_file(move |file| {
        let path = file.and_then(|f| f.as_path().map(|p| p.to_string_lossy().to_string()));
        let _ = handle.emit("ExportPathPicked", path);
    });
}

fn undo_dir(app: &tauri::AppHandle) -> std::path::PathBuf {
    let dir = app.path().app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("typeleft"))
        .join("undo");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn cleanup_undo_dir(app: &tauri::AppHandle) {
    let dir = undo_dir(app);
    let cutoff = std::time::SystemTime::now()
        .checked_sub(std::time::Duration::from_secs(7 * 24 * 3600))
        .unwrap_or(std::time::UNIX_EPOCH);
    let Ok(entries) = std::fs::read_dir(&dir) else { return };
    for entry in entries.flatten() {
        let old = entry.metadata().and_then(|m| m.modified()).map(|t| t < cutoff).unwrap_or(false);
        if old {
            let path = entry.path();
            if path.is_dir() { let _ = std::fs::remove_dir_all(path); }
            else { let _ = std::fs::remove_file(path); }
        }
    }
}

fn copy_recursive(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    if src.is_dir() {
        std::fs::create_dir_all(dst)?;
        for entry in std::fs::read_dir(src)? {
            let entry = entry?;
            copy_recursive(&entry.path(), &dst.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(src, dst).map(|_| ())
    }
}

/// Copy a file/folder before deleting it so the operation can be undone.
#[tauri::command]
fn backup_for_delete(app: tauri::AppHandle, path: String) -> Result<String, String> {
    let source = std::path::Path::new(&path);
    if !source.exists() {
        return Err("source-not-found".into());
    }
    cleanup_undo_dir(&app);
    let name = source.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "item".into());
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let mut backup = undo_dir(&app).join(format!("{}-{}", stamp, name));
    let mut index = 1;
    while backup.exists() {
        backup = undo_dir(&app).join(format!("{}-{}-{}", stamp, index, name));
        index += 1;
    }
    copy_recursive(source, &backup).map_err(|e| e.to_string())?;
    Ok(backup.to_string_lossy().to_string())
}

#[tauri::command]
fn restore_backup(backup: String, original: String) -> Result<(), String> {
    let src = std::path::Path::new(&backup);
    let dst = std::path::Path::new(&original);
    if !src.exists() {
        return Err("backup-not-found".into());
    }
    if dst.exists() {
        return Err("target-exists".into());
    }
    copy_recursive(src, dst).map_err(|e| e.to_string())?;
    if src.is_dir() {
        let _ = std::fs::remove_dir_all(src);
    } else {
        let _ = std::fs::remove_file(src);
    }
    Ok(())
}

#[tauri::command]
fn watch_folder(
    app: tauri::AppHandle,
    paths: Vec<String>,
    state: tauri::State<FolderWatcher>,
) -> Result<(), String> {
    let mut guard = state.0.lock().map_err(|e| e.to_string())?;
    *guard = None;
    if paths.is_empty() {
        return Ok(());
    }
    let handle = app.clone();
    let mut watcher = notify::recommended_watcher(move |event: Result<notify::Event, notify::Error>| {
        if let Ok(event) = event {
            let changed: Vec<String> = event
                .paths
                .iter()
                .map(|path| path.to_string_lossy().to_string())
                .collect();
            let _ = handle.emit("FolderChanged", serde_json::json!({
                "paths": changed,
                "kind": format!("{:?}", event.kind),
            }));
        }
    }).map_err(|e| e.to_string())?;
    for path in paths {
        let target = std::path::Path::new(&path);
        if target.is_dir() {
            watcher
                .watch(target, notify::RecursiveMode::NonRecursive)
                .map_err(|e| e.to_string())?;
        }
    }
    *guard = Some(watcher);
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FolderFile {
    path: String,
    name: String,
    rel: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchHit {
    path: String,
    rel: String,
    line: usize,
    text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TagHit {
    path: String,
    rel: String,
    tags: Vec<String>,
}

fn folder_walk(root: &str) -> Result<ignore::Walk, String> {
    let root_path = std::path::Path::new(root);
    if !root_path.is_dir() {
        return Err("folder-not-found".into());
    }
    Ok(ignore::WalkBuilder::new(root_path)
        .hidden(true)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .build())
}

fn rel_path(root: &str, path: &std::path::Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn looks_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8192).any(|b| *b == 0)
}

#[tauri::command]
fn list_folder_files(root: String, limit: Option<usize>) -> Result<Vec<FolderFile>, String> {
    let cap = limit.unwrap_or(20000).min(50000);
    let mut out = Vec::new();
    for entry in folder_walk(&root)? {
        let Ok(entry) = entry else { continue };
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        let path = entry.path();
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        out.push(FolderFile {
            path: path.to_string_lossy().to_string(),
            name,
            rel: rel_path(&root, path),
        });
        if out.len() >= cap {
            break;
        }
    }
    out.sort_by(|a, b| a.rel.to_lowercase().cmp(&b.rel.to_lowercase()));
    Ok(out)
}

#[tauri::command]
fn search_folder(
    root: String,
    query: String,
    case_sensitive: Option<bool>,
    regex: Option<bool>,
    whole_word: Option<bool>,
    limit: Option<usize>,
) -> Result<Vec<SearchHit>, String> {
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }
    let cap = limit.unwrap_or(1000).min(5000);
    let case_sensitive = case_sensitive.unwrap_or(false);
    let as_regex = regex.unwrap_or(false);
    let whole_word = whole_word.unwrap_or(false);
    let mut pattern = if as_regex {
        query.clone()
    } else {
        regex::escape(&query)
    };
    if whole_word {
        pattern = format!(r"\b(?:{})\b", pattern);
    }
    let matcher = regex::RegexBuilder::new(&pattern)
        .case_insensitive(!case_sensitive)
        .build()
        .map_err(|e| format!("invalid-regex: {}", e))?;

    let mut out = Vec::new();
    for entry in folder_walk(&root)? {
        let Ok(entry) = entry else { continue };
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if meta.len() > 5 * 1024 * 1024 {
            continue;
        }
        let Ok(bytes) = std::fs::read(path) else { continue };
        if looks_binary(&bytes) {
            continue;
        }
        let text = String::from_utf8_lossy(&bytes);
        for (index, line) in text.lines().enumerate() {
            if !matcher.is_match(line) {
                continue;
            }
            let trimmed = line.trim();
            out.push(SearchHit {
                path: path.to_string_lossy().to_string(),
                rel: rel_path(&root, path),
                line: index + 1,
                text: if trimmed.chars().count() > 300 {
                    format!("{}…", trimmed.chars().take(300).collect::<String>())
                } else {
                    trimmed.to_string()
                },
            });
            if out.len() >= cap {
                return Ok(out);
            }
        }
    }
    Ok(out)
}

fn parse_frontmatter_tags(text: &str) -> Vec<String> {
    let mut lines = text.lines();
    let Some(first) = lines.next() else { return Vec::new() };
    let fence = first.trim();
    let closing = if fence == "---" {
        "---"
    } else if fence == "+++" {
        "+++"
    } else {
        return Vec::new();
    };
    let mut body = Vec::new();
    for line in lines {
        if line.trim() == closing {
            break;
        }
        body.push(line);
    }
    let mut tags = Vec::new();
    let mut collecting = false;
    for line in body {
        let trimmed = line.trim();
        if collecting {
            if let Some(item) = trimmed.strip_prefix('-').or_else(|| trimmed.strip_prefix('*')) {
                tags.push(item.trim().trim_matches('"').trim_matches('\'').to_string());
                continue;
            }
            collecting = false;
        }
        if let Some(rest) = trimmed.strip_prefix("tags") {
            let rest = rest.trim_start();
            let Some(value) = rest.strip_prefix(':').or_else(|| rest.strip_prefix('=')) else {
                continue;
            };
            let value = value.trim();
            if value.is_empty() {
                collecting = true;
                continue;
            }
            let inner = value.trim_start_matches('[').trim_end_matches(']');
            for part in inner.split(',') {
                let tag = part.trim().trim_matches('"').trim_matches('\'').to_string();
                if !tag.is_empty() {
                    tags.push(tag);
                }
            }
        }
    }
    tags
}

#[tauri::command]
fn search_tags(root: String, query: String, limit: Option<usize>) -> Result<Vec<TagHit>, String> {
    let cap = limit.unwrap_or(500).min(2000);
    let needle = query.trim().to_lowercase();
    let mut out = Vec::new();
    for entry in folder_walk(&root)? {
        let Ok(entry) = entry else { continue };
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        let path = entry.path();
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if ext != "md" && ext != "markdown" && ext != "mdx" {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(path) else { continue };
        let tags = parse_frontmatter_tags(&text);
        if tags.is_empty() {
            continue;
        }
        if !needle.is_empty() && !tags.iter().any(|tag| tag.to_lowercase().contains(&needle)) {
            continue;
        }
        out.push(TagHit {
            path: path.to_string_lossy().to_string(),
            rel: rel_path(&root, path),
            tags,
        });
        if out.len() >= cap {
            break;
        }
    }
    Ok(out)
}


fn load_and_queue_file(app: &tauri::AppHandle, path: &std::path::Path) {
    let text = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[Typeleft] Failed to read file: {}", e);
            return;
        }
    };
    let file_path = path.to_string_lossy().to_string();
    let base_path = path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    add_recent_file(app, &file_path);
    let pending = PendingFile {
        text: text.clone(),
        file_path: file_path.clone(),
        base_path: base_path.clone(),
    };
    // Queue for frontend startup (`content_loaded`), and also notify a running
    // frontend so opening a file while the app is already open actually loads it.
    app.state::<PendingFiles>().0.lock().unwrap().push(pending);
    let _ = app.emit("LoadFile", serde_json::json!({
        "text": text,
        "basePath": base_path,
        "filePath": file_path,
    }));
}

fn tr(lang: &str, en: &'static str) -> &'static str {
    if lang != "zh" {
        return en;
    }
    match en {
        "File" => "文件",
        "New" => "新建",
        "Open..." => "打开...",
        "Save" => "保存",
        "Save As..." => "另存为...",
        "Import HTML..." => "导入 HTML...",
        "Import Document..." => "导入文档...",
        "Quick Open..." => "快速打开...",
        "Search in Folder..." => "在文件夹中搜索...",
        "Image Manager..." => "图片管理...",
        "Print / PDF..." => "打印 / PDF...",
        "Help" => "帮助",
        "Check for Updates..." => "检查更新...",
        "Export HTML..." => "导出 HTML...",
        "Print..." => "打印...",
        "Close Window" => "关闭窗口",
        "Edit" => "编辑",
        "Undo" => "撤销",
        "Redo" => "重做",
        "Cut" => "剪切",
        "Copy" => "复制",
        "Paste" => "粘贴",
        "Select All" => "全选",
        "Find..." => "查找...",
        "Replace..." => "替换...",
        "Format" => "格式",
        "Bold" => "加粗",
        "Italic" => "斜体",
        "Code" => "行内代码",
        "Strikethrough" => "删除线",
        "Link" => "链接",
        "Image" => "图片",
        "Clear Format" => "清除格式",
        "Copy as Markdown" => "复制为 Markdown",
        "Paste as Plain Text" => "粘贴为纯文本",
        "Open Link" => "打开链接",
        "Copy Link" => "复制链接",
        "Edit Link" => "编辑链接",
        "Insert" => "插入",
        "Open Image" => "打开图片",
        "Copy Image Path" => "复制图片路径",
        "Add Row Above" => "在上方插入行",
        "Add Row Below" => "在下方插入行",
        "Add Column Left" => "在左侧插入列",
        "Add Column Right" => "在右侧插入列",
        "Paragraph" => "段落",
        "Heading 1" => "一级标题",
        "Heading 2" => "二级标题",
        "Heading 3" => "三级标题",
        "Heading 4" => "四级标题",
        "Heading 5" => "五级标题",
        "Heading 6" => "六级标题",
        "Quote Block" => "引用块",
        "Code Block" => "代码块",
        "Ordered List" => "有序列表",
        "Bullet List" => "无序列表",
        "Task List" => "任务列表",
        "Table" => "表格",
        "Math Block" => "数学块",
        "Horizontal Rule" => "分隔线",
        "Page Break" => "分页",
        "Table of Contents" => "目录",
        "View" => "视图",
        "Source Code" => "源码模式",
        "Toggle Sidebar" => "切换侧边栏",
        "Show Outline" => "显示大纲",
        "Settings..." => "设置...",
        "Themes..." => "主题...",
        "Zoom In" => "放大",
        "Zoom Out" => "缩小",
        "Actual Size" => "实际大小",
        "Full Screen" => "全屏",
        "Toggle Developer Tools" => "开发者工具",
        "Copy Code Block" => "复制代码块",
        "Copy As" => "复制为",
        "Plain Text" => "纯文本",
        "Window" => "窗口",
        "Compact Mode" => "紧凑模式",
        "Always on Top" => "窗口置顶",
        "New Window" => "新建窗口",
        "Quit" => "退出",
        "Recent Files" => "最近文件",
        "Image Hosting..." => "图床配置...",
        "Clear Recent" => "清空最近文件",
        "(empty)" => "（空）",
        _ => en,
    }
}

fn setup_menu(app: &tauri::AppHandle) -> Result<(), tauri::Error> {
    let lang = load_settings_raw(app)
        .get("lang")
        .and_then(|v| v.as_str())
        .unwrap_or("en")
        .to_string();
    let tr = move |en: &'static str| tr(&lang, en);

    let new_file = MenuItem::with_id(app, "new_file", tr("New"), true, Some("CmdOrCtrl+N"))?;
    let open_file = MenuItem::with_id(app, "open_file", tr("Open..."), true, Some("CmdOrCtrl+O"))?;
    let save = MenuItem::with_id(app, "save", tr("Save"), true, Some("CmdOrCtrl+S"))?;
    let save_as = MenuItem::with_id(app, "save_as", tr("Save As..."), true, Some("CmdOrCtrl+Shift+S"))?;
    let import_html = MenuItem::with_id(app, "import_html", tr("Import HTML..."), true, None::<&str>)?;
    let import_document = MenuItem::with_id(app, "import_document", tr("Import Document..."), true, None::<&str>)?;
    let quick_open = MenuItem::with_id(app, "quick_open", tr("Quick Open..."), true, Some("CmdOrCtrl+Shift+O"))?;
    let export_html = MenuItem::with_id(app, "export_html", tr("Export HTML..."), true, None::<&str>)?;
    let print_item = MenuItem::with_id(app, "print", tr("Print / PDF..."), true, Some("CmdOrCtrl+P"))?;
    let image_hosting = MenuItem::with_id(app, "image_hosting", tr("Image Hosting..."), true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let close = MenuItem::with_id(app, "close_window", tr("Close Window"), true, Some("CmdOrCtrl+W"))?;

    let recent_menu = Submenu::with_items(app, tr("Recent Files"), true, &[])?;
    let recent_files: Vec<String> = load_list(app, "recentFiles");
    let recent_limit = recent_files_limit(&load_settings_raw(app));
    if recent_files.is_empty() {
        let empty = MenuItem::with_id(app, "recent_empty", tr("(empty)"), false, None::<&str>)?;
        recent_menu.append(&empty)?;
    } else {
        for (i, path) in recent_files.iter().take(recent_limit).enumerate() {
            let label = std::path::Path::new(path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path.clone());
            let item = MenuItem::with_id(app, format!("recent_file_{}", i), label, true, None::<&str>)?;
            recent_menu.append(&item)?;
        }
        recent_menu.append(&PredefinedMenuItem::separator(app)?)?;
        let clear_recent = MenuItem::with_id(app, "recent_clear", tr("Clear Recent"), true, None::<&str>)?;
        recent_menu.append(&clear_recent)?;
    }

    let file_menu = Submenu::with_items(app, tr("File"), true, &[
        &new_file, &open_file, &recent_menu, &quick_open, &import_html, &import_document, &export_html, &print_item, &image_hosting, &sep1, &save, &save_as, &PredefinedMenuItem::separator(app)?, &close,
    ])?;

    let undo = MenuItem::with_id(app, "undo", tr("Undo"), true, None::<&str>)?;
    let redo = MenuItem::with_id(app, "redo", tr("Redo"), true, None::<&str>)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let cut = MenuItem::with_id(app, "cut", tr("Cut"), true, Some("CmdOrCtrl+X"))?;
    let copy = MenuItem::with_id(app, "copy", tr("Copy"), true, Some("CmdOrCtrl+C"))?;
    let paste = MenuItem::with_id(app, "paste", tr("Paste"), true, Some("CmdOrCtrl+V"))?;
    let select_all = MenuItem::with_id(app, "select_all", tr("Select All"), true, Some("CmdOrCtrl+A"))?;
    let copy_code = MenuItem::with_id(app, "copy_code", tr("Copy Code Block"), true, None::<&str>)?;
    let copy_as_markdown = MenuItem::with_id(app, "copy_as_markdown", "Markdown", true, None::<&str>)?;
    let copy_as_html = MenuItem::with_id(app, "copy_as_html", "HTML", true, None::<&str>)?;
    let copy_as_text = MenuItem::with_id(app, "copy_as_text", tr("Plain Text"), true, None::<&str>)?;
    let copy_as = Submenu::with_items(app, tr("Copy As"), true, &[&copy_as_markdown, &copy_as_html, &copy_as_text])?;
    let sep3 = PredefinedMenuItem::separator(app)?;
    let find = MenuItem::with_id(app, "find", tr("Find..."), true, Some("CmdOrCtrl+F"))?;
    let search_folder = MenuItem::with_id(app, "search_folder", tr("Search in Folder..."), true, Some("CmdOrCtrl+Shift+F"))?;
    let replace = MenuItem::with_id(app, "replace", tr("Replace..."), true, Some("CmdOrCtrl+H"))?;

    let edit_menu = Submenu::with_items(app, tr("Edit"), true, &[
        &undo, &redo, &sep2, &cut, &copy, &copy_as, &paste, &select_all, &copy_code, &sep3, &find, &replace, &search_folder,
    ])?;

    let bold = MenuItem::with_id(app, "bold", tr("Bold"), true, Some("CmdOrCtrl+B"))?;
    let italic = MenuItem::with_id(app, "italic", tr("Italic"), true, Some("CmdOrCtrl+I"))?;
    let code = MenuItem::with_id(app, "code", tr("Code"), true, None::<&str>)?;
    let strike = MenuItem::with_id(app, "strike", tr("Strikethrough"), true, None::<&str>)?;
    let hyperlink = MenuItem::with_id(app, "hyperlink", tr("Link"), true, Some("CmdOrCtrl+K"))?;
    let image = MenuItem::with_id(app, "image", tr("Image"), true, None::<&str>)?;
    let image_manager = MenuItem::with_id(app, "image_manager", tr("Image Manager..."), true, None::<&str>)?;
    let clear = MenuItem::with_id(app, "clear_format", tr("Clear Format"), true, None::<&str>)?;

    let format_menu = Submenu::with_items(app, tr("Format"), true, &[
        &bold, &italic, &code, &strike, &PredefinedMenuItem::separator(app)?,
        &hyperlink, &image, &image_manager, &PredefinedMenuItem::separator(app)?, &clear,
    ])?;

    let h1 = MenuItem::with_id(app, "heading_1", tr("Heading 1"), true, Some("CmdOrCtrl+1"))?;
    let h2 = MenuItem::with_id(app, "heading_2", tr("Heading 2"), true, Some("CmdOrCtrl+2"))?;
    let h3 = MenuItem::with_id(app, "heading_3", tr("Heading 3"), true, Some("CmdOrCtrl+3"))?;
    let h4 = MenuItem::with_id(app, "heading_4", tr("Heading 4"), true, Some("CmdOrCtrl+4"))?;
    let h5 = MenuItem::with_id(app, "heading_5", tr("Heading 5"), true, Some("CmdOrCtrl+5"))?;
    let h6 = MenuItem::with_id(app, "heading_6", tr("Heading 6"), true, Some("CmdOrCtrl+6"))?;
    let sep4 = PredefinedMenuItem::separator(app)?;
    let quote = MenuItem::with_id(app, "quote", tr("Quote Block"), true, None::<&str>)?;
    let code_block = MenuItem::with_id(app, "code_block", tr("Code Block"), true, None::<&str>)?;
    let ordered_list = MenuItem::with_id(app, "ordered_list", tr("Ordered List"), true, None::<&str>)?;
    let bullet_list = MenuItem::with_id(app, "bullet_list", tr("Bullet List"), true, None::<&str>)?;
    let task_list = MenuItem::with_id(app, "task_list", tr("Task List"), true, None::<&str>)?;
    let table = MenuItem::with_id(app, "table", tr("Table"), true, None::<&str>)?;
    let math = MenuItem::with_id(app, "math_block", tr("Math Block"), true, None::<&str>)?;
    let hr = MenuItem::with_id(app, "horizontal_rule", tr("Horizontal Rule"), true, None::<&str>)?;
    let page_break = MenuItem::with_id(app, "insert_pagebreak", tr("Page Break"), true, None::<&str>)?;
    let toc_item = MenuItem::with_id(app, "insert_toc", tr("Table of Contents"), true, None::<&str>)?;

    let paragraph_menu = Submenu::with_items(app, tr("Paragraph"), true, &[
        &h1, &h2, &h3, &h4, &h5, &h6, &sep4,
        &quote, &code_block, &ordered_list, &bullet_list, &task_list,
        &table, &math, &hr, &page_break, &toc_item,
    ])?;

    let view_source = MenuItem::with_id(app, "view_source", tr("Source Code"), true, None::<&str>)?;
    let view_sidebar = MenuItem::with_id(app, "view_sidebar", tr("Toggle Sidebar"), true, None::<&str>)?;
    let view_outline = MenuItem::with_id(app, "view_outline", tr("Show Outline"), true, None::<&str>)?;
    let view_themes = MenuItem::with_id(app, "view_themes", tr("Themes..."), true, None::<&str>)?;
    let sep_view = PredefinedMenuItem::separator(app)?;
    let view_settings = MenuItem::with_id(app, "view_settings", tr("Settings..."), true, Some("CmdOrCtrl+,"))?;
    let zoom_in = MenuItem::with_id(app, "zoom_in", tr("Zoom In"), true, Some("CmdOrCtrl+="))?;
    let zoom_out = MenuItem::with_id(app, "zoom_out", tr("Zoom Out"), true, Some("CmdOrCtrl+-"))?;
    let zoom_reset = MenuItem::with_id(app, "zoom_reset", tr("Actual Size"), true, Some("CmdOrCtrl+0"))?;
    let full_screen = MenuItem::with_id(app, "toggle_fullscreen", tr("Full Screen"), true, Some("Ctrl+CmdOrCtrl+F"))?;

    let sep_view_2 = PredefinedMenuItem::separator(app)?;
    let sep_view_3 = PredefinedMenuItem::separator(app)?;
    #[allow(unused_mut)]
    let mut view_items: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = vec![
        &view_source, &view_sidebar, &view_outline, &view_themes, &sep_view,
        &zoom_in, &zoom_out, &zoom_reset, &sep_view_2,
        &full_screen, &sep_view_3, &view_settings,
    ];
    let devtools = MenuItem::with_id(app, "devtools", tr("Toggle Developer Tools"), true, None::<&str>)?;
    view_items.push(&devtools);

    let view_menu = Submenu::with_items(app, tr("View"), true, &view_items)?;

    let compact_mode = MenuItem::with_id(app, "compact_mode", tr("Compact Mode"), true, None::<&str>)?;
    let always_on_top = MenuItem::with_id(app, "always_on_top", tr("Always on Top"), true, None::<&str>)?;
    let sep_win = PredefinedMenuItem::separator(app)?;
    let new_window = MenuItem::with_id(app, "new_window", tr("New Window"), true, Some("CmdOrCtrl+Shift+N"))?;

    let window_menu = Submenu::with_items(app, tr("Window"), true, &[
        &compact_mode, &always_on_top, &sep_win, &new_window,
    ])?;

    // On macOS the first submenu is used as the application menu, so provide one
    // explicitly; otherwise the File menu would be swallowed by it.
    let app_menu = Submenu::with_items(app, "Typeleft", true, &[
        &PredefinedMenuItem::separator(app)?,
        &PredefinedMenuItem::hide(app, None)?,
        &PredefinedMenuItem::hide_others(app, None)?,
        &PredefinedMenuItem::separator(app)?,
        &PredefinedMenuItem::quit(app, Some(tr("Quit")))?,
    ])?;

    let check_updates = MenuItem::with_id(app, "check_updates", tr("Check for Updates..."), true, None::<&str>)?;
    let help_menu = Submenu::with_items(app, tr("Help"), true, &[&check_updates])?;

    let menu = Menu::with_items(app, &[&app_menu, &file_menu, &edit_menu, &format_menu, &paragraph_menu, &view_menu, &window_menu, &help_menu])?;
    app.set_menu(menu)?;
    Ok(())
}

use tauri_plugin_global_shortcut::GlobalShortcutExt;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let cli = parse_cli();
    if cli.help {
        println!("{}", cli_usage());
        return;
    }
    if cli.version {
        println!("Typeleft {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    eprintln!("[Typeleft] Rust main() started");
    append_log("Rust main() started");

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(PendingFiles(Mutex::new(Vec::new())))
        .manage(FolderWatcher(Mutex::new(None)))
        .manage(PrintJob::new())
        .on_window_event(|window, event| {
            match event {
                tauri::WindowEvent::ThemeChanged(theme) => {
                    let _ = window.emit("ThemeChanged", theme_json(*theme));
                }
                tauri::WindowEvent::CloseRequested { .. } => {
                    if let Ok(pos) = window.outer_position() {
                        if let Ok(size) = window.outer_size() {
                            let _ = window.emit("SaveWindowState", serde_json::json!({
                                "x": pos.x, "y": pos.y,
                                "width": size.width, "height": size.height,
                            }));
                        }
                    }
                }
                _ => {}
            }
        })
        .setup(move |app| {
            setup_menu(app.handle())?;

            // CLI arguments are applied before the webview loads so the first
            // `content_loaded` call already sees the requested document.
            if let Some(folder) = &cli.folder {
                let mut settings = load_settings_raw(app.handle());
                let mut folders: Vec<String> = settings.get("recentFolders")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default();
                folders.retain(|f| f != folder);
                folders.insert(0, folder.clone());
                folders.truncate(20);
                settings.insert("recentFolders".into(), serde_json::to_value(&folders).unwrap_or_default());
                settings.insert("folderStartupAction".into(), serde_json::json!("openLast"));
                let _ = save_settings_raw(app.handle(), settings);
            }
            if let Some(file) = &cli.file {
                load_and_queue_file(app.handle(), std::path::Path::new(file));
            } else if cli.new_document {
                app.state::<PendingFiles>().0.lock().unwrap().push(PendingFile {
                    text: String::new(),
                    file_path: String::new(),
                    base_path: String::new(),
                });
            }

            {
                use tauri::Listener;
                let handle = app.handle().clone();
                let _ = app.listen("LanguageChanged", move |_event| {
                    if let Err(e) = setup_menu(&handle) {
                        eprintln!("[Typeleft] failed to rebuild menu: {}", e);
                    }
                });
            }

            if let Some(window) = app.get_webview_window("main") {
                let settings = load_settings_raw(app.handle());
                if let Some(state) = settings.get("windowState") {
                    let x = state.get("x").and_then(|v| v.as_i64());
                    let y = state.get("y").and_then(|v| v.as_i64());
                    let w = state.get("width").and_then(|v| v.as_u64());
                    let h = state.get("height").and_then(|v| v.as_u64());
                    if let (Some(w), Some(h)) = (w, h) {
                        let _ = window.set_size(tauri::PhysicalSize { width: w as u32, height: h as u32 });
                    }
                    if let (Some(x), Some(y)) = (x, y) {
                        let _ = window.set_position(tauri::PhysicalPosition { x: x as i32, y: y as i32 });
                    }
                }
                let compact = settings.get("compactMode").and_then(|v| v.as_bool()).unwrap_or(false);
                let topmost = settings.get("alwaysOnTop").and_then(|v| v.as_bool()).unwrap_or(false);
                if compact { let _ = window.set_decorations(false); }
                if topmost { let _ = window.set_always_on_top(true); }

                // Startup actions
                let file_action = settings.get("fileStartupAction")
                    .and_then(|v| v.as_str()).unwrap_or("");
                let folder_action = settings.get("folderStartupAction")
                    .and_then(|v| v.as_str()).unwrap_or("openLast");

                if file_action == "openLast" {
                    if let Some(recent) = settings.get("recentFiles")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.first())
                        .and_then(|v| v.as_str())
                    {
                        let p = std::path::Path::new(recent);
                        if p.exists() {
                            load_and_queue_file(app.handle(), p);
                        }
                    }
                } else if file_action == "new" {
                    app.state::<PendingFiles>().0.lock().unwrap().push(PendingFile {
                        text: String::new(),
                        file_path: String::new(),
                        base_path: String::new(),
                    });
                }
                if folder_action == "openLast" {
                    if let Some(recent) = settings.get("recentFolders")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.first())
                        .and_then(|v| v.as_str())
                    {
                        let p = std::path::Path::new(recent);
                        if p.exists() {
                            let _ = window.emit("FolderOpened", serde_json::json!({"path": recent}));
                        }
                    }
                }
            }

            let app_handle = app.handle().clone();
            if let Err(e) = app.global_shortcut().on_shortcut("Shift+F", move |_app, _shortcut, event| {
                let _ = app_handle.emit("GlobalShortcut", serde_json::json!({
                    "id": event.id,
                    "state": format!("{:?}", event.state),
                }));
            }) {
                eprintln!("[Typeleft] Failed to register shortcut Shift+F: {}", e);
            }

            Ok(())
        })
        .on_menu_event(|app, event| {
            let menu_id = event.id().as_ref().to_string();
            if let Some(rest) = menu_id.strip_prefix("recent_file_") {
                if let Ok(idx) = rest.parse::<usize>() {
                    let files: Vec<String> = load_list(app, "recentFiles");
                    if let Some(path) = files.get(idx) {
                        let p = std::path::Path::new(path);
                        if p.exists() {
                            load_and_queue_file(app, p);
                        } else {
                            eprintln!("[Typeleft] recent file missing: {}", path);
                        }
                    }
                }
                return;
            }
            if menu_id == "recent_clear" {
                let _ = save_list(app, "recentFiles", Vec::<String>::new());
                let _ = setup_menu(app);
                return;
            }
            match menu_id.as_str() {
                "new_file" => { let _ = app.emit("NewFile", ()); }
                "open_file" => { open_file_dialog(app.clone()); }
                "save" => { let _ = app.emit("MenuSave", ()); }
                "save_as" => { let _ = app.emit("MenuSaveAs", ()); }
                "close_window" => { if let Some(window) = app.get_webview_window("main") { let _ = window.close(); } }
                "import_html" => { let _ = app.emit("ImportHTMLDialog", ()); }
                "import_document" => { import_document_dialog(app.clone()); }
                "export_html" => { let _ = app.emit("OpenExportDialog", ()); }
                "print" => { let _ = app.emit("OpenPrintDialog", ()); }
                "image_hosting" => { let _ = app.emit("OpenImageConfigDialog", ()); }
                "undo" => { let _ = app.emit("Undo", ()); }
                "redo" => { let _ = app.emit("Redo", ()); }
                "cut" => { let _ = app.emit("Cut", serde_json::json!({"type": "normal"})); }
                "copy" => { let _ = app.emit("Copy", serde_json::json!({"type": "normal"})); }
                "paste" => { let _ = app.emit("Paste", serde_json::json!({"type": "normal"})); }
                "select_all" => { let _ = app.emit("SelectAll", ()); }
                "find" => { let _ = app.emit("SearchOpenChange", serde_json::json!({"open": 1})); }
                "quick_open" => { let _ = app.emit("OpenFolderSearch", serde_json::json!({"mode": "files"})); }
                "search_folder" => { let _ = app.emit("OpenFolderSearch", serde_json::json!({"mode": "content"})); }
                "image_manager" => { let _ = app.emit("OpenImageManager", ()); }
                "check_updates" => { let _ = app.emit("CheckForUpdates", ()); }
                "replace" => { let _ = app.emit("SearchOpenChange", serde_json::json!({"open": 2})); }
                "bold" => { let _ = app.emit("Format", "bold"); }
                "italic" => { let _ = app.emit("Format", "italic"); }
                "code" => { let _ = app.emit("Format", "inline_code"); }
                "strike" => { let _ = app.emit("Format", "strike"); }
                "hyperlink" => { let _ = app.emit("Format", "link"); }
                "image" => { let _ = app.emit("InsertImage", ""); }
                "clear_format" => { let _ = app.emit("Format", "clear"); }
                "heading_1" => { let _ = app.emit("UpdateParagraph", "heading 1"); }
                "heading_2" => { let _ = app.emit("UpdateParagraph", "heading 2"); }
                "heading_3" => { let _ = app.emit("UpdateParagraph", "heading 3"); }
                "heading_4" => { let _ = app.emit("UpdateParagraph", "heading 4"); }
                "heading_5" => { let _ = app.emit("UpdateParagraph", "heading 5"); }
                "heading_6" => { let _ = app.emit("UpdateParagraph", "heading 6"); }
                "quote" => { let _ = app.emit("UpdateParagraph", "blockquote"); }
                "code_block" => { let _ = app.emit("UpdateParagraph", "pre"); }
                "ordered_list" => { let _ = app.emit("UpdateParagraph", "ol-order"); }
                "bullet_list" => { let _ = app.emit("UpdateParagraph", "ul-bullet"); }
                "task_list" => { let _ = app.emit("UpdateParagraph", "ul-task"); }
                "table" => { let _ = app.emit("UpdateParagraph", "table"); }
                "math_block" => { let _ = app.emit("UpdateParagraph", "mathblock"); }
                "horizontal_rule" => { let _ = app.emit("InsertParagraph", "hr"); }
                "insert_pagebreak" => { let _ = app.emit("InsertParagraph", "pagebreak"); }
                "insert_toc" => { let _ = app.emit("InsertParagraph", "toc"); }
                "view_source" => { let _ = app.emit("ToggleSourceCode", ()); }
                "view_sidebar" => { let _ = app.emit("SidebarToggle", ()); }
                "view_outline" => { let _ = app.emit("SidebarSection", serde_json::json!({"section": "toc"})); }
                "view_settings" => { let _ = app.emit("OpenSettings", ()); }
                "zoom_in" => { let _ = app.emit("ZoomIn", ()); }
                "zoom_out" => { let _ = app.emit("ZoomOut", ()); }
                "zoom_reset" => { let _ = app.emit("ZoomReset", ()); }
                "toggle_fullscreen" => {
                    if let Some(window) = app.get_webview_window("main") {
                        let full = window.is_fullscreen().unwrap_or(false);
                        let _ = window.set_fullscreen(!full);
                    }
                }
                "copy_code" => { let _ = app.emit("CopyCodeBlock", ()); }
                "copy_as_markdown" => { let _ = app.emit("CopyAs", "markdown"); }
                "copy_as_html" => { let _ = app.emit("CopyAs", "rich"); }
                "copy_as_text" => { let _ = app.emit("CopyAs", "text"); }
                "devtools" => {
                    if let Some(window) = app.get_webview_window("main") {
                        if window.is_devtools_open() {
                            window.close_devtools();
                        } else {
                            window.open_devtools();
                        }
                    }
                }
                "view_themes" => { let _ = app.emit("OpenThemeDialog", ()); }
                "compact_mode" => { let _ = app.emit("ToggleCompactMode", ()); }
                "always_on_top" => { let _ = app.emit("ToggleAlwaysOnTop", ()); }
                "new_window" => { let _ = app.emit("NewWindow", ()); }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_current_theme,
            content_loaded,
            export_callback,
            print_html,
            open_new_window,
            resize_table,
            get_settings,
            save_settings,
            save_window_state,
            set_always_on_top,
            set_compact_mode,
            get_string_resources,
            set_clipboard,
            set_clipboard_rich,
            get_clipboard_html,
            get_clipboard_text,
            save_image,
            copy_image,
            get_clipboard_image,
            load_image,
            unhandled_exception,
            open_file_dialog,
            read_text_file,
            write_text_file,
            save_file,
            save_file_as,
            get_recent_files,
            clear_recent_files,
            check_file_exists,
            list_directory,
            open_folder_dialog,
            pick_folder,
            rename_file,
            move_file,
            copy_file,
            delete_file,
            create_file,
            create_dir,
            is_filename_valid,
            save_backup,
            list_backups,
            latest_backup,
            read_backup,
            get_theme_dir,
            list_themes,
            read_theme_file,
            read_theme_binary,
            theme_file_exists,
            open_theme_dir,
            get_file_mtime,
            delete_backup,
            clear_backups,
            get_export_configs,
            save_export_config,
            delete_export_config,
            reorder_export_configs,
            get_settings_path,
            open_path,
            get_log_path,
            read_log,
            clear_log,
            open_url,
            detect_pandoc,
            pandoc_export,
            pandoc_import,
            import_document,
            run_export_command,
            pick_export_path,
            watch_folder,
            backup_for_delete,
            restore_backup,
            apply_shortcuts,
            check_for_updates,
            detect_print_engines,
            pandoc_export_print,
            cancel_print_export,
            save_print_asset,
            save_draft,
            load_draft,
            clear_draft,
            download_image,
            copy_image_to_dir,
            move_image_to_dir,
            list_folder_files,
            search_folder,
            search_tags,
            get_image_upload_configs,
            save_image_upload_config,
            delete_image_upload_config,
            upload_image,
            list_recent_folders,
            save_recent_folder,
            clear_recent_folders,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            // `RunEvent::Opened` only exists on macOS (file association / open with).
            #[cfg(target_os = "macos")]
            {
                if let RunEvent::Opened { urls } = event {
                    for url in urls {
                        if let Ok(path) = url.to_file_path() {
                            load_and_queue_file(app_handle, &path);
                        }
                    }
                }
            }
            #[cfg(not(target_os = "macos"))]
            {
                let _ = (app_handle, event);
            }
        });
}


#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> CliArgs {
        parse_cli_from(list.iter().map(|s| s.to_string()))
    }

    #[test]
    fn cli_opens_a_file() {
        let parsed = args(&["notes.md"]);
        assert_eq!(parsed.file.as_deref(), Some("notes.md"));
        assert!(!parsed.new_document);
    }

    #[test]
    fn cli_new_document() {
        let parsed = args(&["--new"]);
        assert!(parsed.new_document);
        assert!(parsed.file.is_none());
    }

    #[test]
    fn cli_folder_takes_the_next_argument() {
        let parsed = args(&["--folder", "/example/vault"]);
        assert_eq!(parsed.folder.as_deref(), Some("/example/vault"));
    }

    #[test]
    fn cli_help_and_version() {
        assert!(args(&["--help"]).help);
        assert!(args(&["-V"]).version);
    }

    #[test]
    fn cli_ignores_unknown_flags() {
        let parsed = args(&["--unknown", "notes.md"]);
        assert_eq!(parsed.file.as_deref(), Some("notes.md"));
    }
}

#[cfg(test)]

#[cfg(test)]

#[cfg(test)]

#[cfg(test)]
mod pandoc_tests {
    use super::*;

    #[test]
    fn splits_quoted_commands() {
        assert_eq!(
            split_command("pandoc {input} -o \"{output}\""),
            vec!["pandoc", "{input}", "-o", "{output}"]
        );
        assert_eq!(split_command("  my-tool 'a b' c  "), vec!["my-tool", "a b", "c"]);
        assert_eq!(split_command(""), Vec::<String>::new());
    }

    #[test]
    fn builds_document_formats() {
        let args = pandoc_format_args("docx", "/example/out.docx", None).unwrap();
        assert!(args.contains(&"-t".to_string()));
        assert!(args.contains(&"docx".to_string()));
        assert!(args.contains(&"/example/out.docx".to_string()));
    }

    #[test]
    fn pdf_needs_an_engine() {
        assert_eq!(
            pandoc_format_args("pdf", "/example/out.pdf", None).unwrap_err(),
            "pdf-engine-missing"
        );
        let args = pandoc_format_args("pdf", "/example/out.pdf", Some("tectonic")).unwrap();
        assert!(args.contains(&"--pdf-engine=tectonic".to_string()));
    }

    #[test]
    fn revealjs_is_a_standalone_html() {
        let args = pandoc_format_args("revealjs", "/example/slides.html", None).unwrap();
        assert!(args.contains(&"revealjs".to_string()));
        assert!(args.contains(&"-s".to_string()));
    }

    #[test]
    fn unknown_formats_are_rejected() {
        assert!(pandoc_format_args("nope", "/example/x", None).is_err());
    }

    #[test]
    fn maps_typography_tokens_for_pandoc() {
        let args = pandoc_style_args(
            Some("Georgia"),
            Some("JetBrains Mono"),
            Some("11pt"),
            Some("rtl"),
        );
        assert!(args.contains(&"mainfont=Georgia".to_string()));
        assert!(args.contains(&"monofont=JetBrains Mono".to_string()));
        assert!(args.contains(&"fontsize=11pt".to_string()));
        assert!(args.contains(&"dir=rtl".to_string()));
        assert!(pandoc_style_args(None, None, Some("16"), None).is_empty());
    }
}

#[cfg(unix)]
#[test]
fn export_runs_pandoc_and_creates_the_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("typeleft-pandoc-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("pandoc");
    std::fs::write(
        &script,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo 'pandoc 3.0'; exit 0; fi\nout=\"\"\nwhile [ $# -gt 0 ]; do if [ \"$1\" = \"-o\" ]; then shift; out=\"$1\"; fi; shift; done\nprintf 'args:%s\\n' \"$*\" > \"$out\"\n",
    ).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let target = dir.join("out.docx");
    pandoc_export(
        "# Hi".into(),
        "docx".into(),
        target.to_string_lossy().into(),
        None,
        None,
        None,
        Some(script.to_string_lossy().into()),
        None,
        None,
        None,
        None,
    ).unwrap();
    let data = std::fs::read_to_string(&target).unwrap();
    assert!(data.contains("args:"));
    std::fs::remove_dir_all(&dir).ok();
}

#[cfg(unix)]
#[test]
fn import_converts_with_pandoc() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("typeleft-pandoc-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("pandoc");
    std::fs::write(
        &script,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo 'pandoc 3.0'; exit 0; fi\necho '# Imported'\n",
    ).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let source = dir.join("doc.docx");
    std::fs::write(&source, b"fake").unwrap();
    let markdown = pandoc_import(source.to_string_lossy().into(), Some(script.to_string_lossy().into())).unwrap();
    assert!(markdown.contains("# Imported"));
    std::fs::remove_dir_all(&dir).ok();
}


#[cfg(test)]
mod folder_search_tests {
    use super::*;

    #[test]
    fn parses_yaml_and_toml_tags() {
        assert_eq!(parse_frontmatter_tags("---\ntags: [a, b]\n---\n"), vec!["a", "b"]);
        assert_eq!(parse_frontmatter_tags("---\ntags:\n  - one\n  - two\n---\n"), vec!["one", "two"]);
        assert_eq!(parse_frontmatter_tags("+++\ntags = [x, y]\n+++\n"), vec!["x", "y"]);
        assert!(parse_frontmatter_tags("# no frontmatter").is_empty());
    }
}


#[cfg(test)]
mod file_ops_tests {
    use super::*;

    #[test]
    fn backups_can_be_restored() {
        let dir = std::env::temp_dir().join(format!("typeleft-undo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("a.txt");
        std::fs::write(&source, "hello").unwrap();
        let backup = dir.join("backup.txt");
        copy_recursive(&source, &backup).unwrap();
        std::fs::remove_file(&source).unwrap();
        restore_backup(
            backup.to_string_lossy().to_string(),
            source.to_string_lossy().to_string(),
        ).unwrap();
        assert_eq!(std::fs::read_to_string(&source).unwrap(), "hello");
        assert!(!backup.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}


#[cfg(test)]
mod update_tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(version_parts("0.12.0") > version_parts("0.11.9"));
        assert_eq!(version_parts("v0.11.0"), vec![0, 11, 0]);
        assert_eq!(version_parts("1.0.0-beta.1"), vec![1, 0, 0]);
        assert_eq!(version_parts("garbage"), vec![0, 0, 0]);
    }
}


#[cfg(test)]
mod print_tests {
    use super::*;

    fn options() -> PrintOptions {
        PrintOptions {
            paper: Some("A4".into()),
            orientation: Some("portrait".into()),
            margin_top: Some(25.4),
            margin_bottom: Some(25.4),
            margin_left: Some(31.8),
            margin_right: Some(31.8),
            font_size: Some(11.0),
            heading_numbering: Some(true),
            toc: Some(true),
            ..Default::default()
        }
    }

    #[test]
    fn paper_sizes_and_orientation() {
        assert_eq!(paper_mm(&options()), (210.0, 297.0));
        let mut landscape = options();
        landscape.orientation = Some("landscape".into());
        assert_eq!(paper_mm(&landscape), (297.0, 210.0));
        let mut custom = options();
        custom.paper = Some("custom".into());
        custom.width_mm = Some(120.0);
        custom.height_mm = Some(200.0);
        assert_eq!(paper_mm(&custom), (120.0, 200.0));
    }

    #[test]
    fn geometry_and_metadata_are_emitted() {
        let args = latex_page_args(&options());
        assert!(args.iter().any(|value| value.contains("paperwidth=210.0mm")));
        assert!(args.iter().any(|value| value.contains("left=31.8mm")));
        assert!(args.iter().any(|value| value == "fontsize:11pt"));
        let header = latex_header(&options());
        assert!(header.contains("fancyhdr"));
        assert!(header.contains("pagenumbering{arabic}"));
        assert!(header.contains("clearpage"));
        let cover = latex_cover(&PrintOptions {
            cover_title: Some("Title & Co".into()),
            cover_author: Some("A".into()),
            ..Default::default()
        });
        assert!(cover.contains("Title \\& Co"));
        assert!(cover.contains("titlepage"));
    }

    #[test]
    fn print_options_deserialize_from_camel_case() {
        let parsed: PrintOptions = serde_json::from_str(r#"{
            "paper": "A5", "orientation": "landscape", "marginLeft": 31.8,
            "margins": 1, "toc": true, "tocDepth": 2, "cover": true,
            "coverTitle": "Report", "pageStart": 3, "headerLeft": "{title}",
            "footerCenter": "{page} / {total}", "differentOddEven": true,
            "evenFooterCenter": "even {page}"
        }"#).unwrap();
        assert_eq!(parsed.paper.as_deref(), Some("A5"));
        assert_eq!(parsed.orientation.as_deref(), Some("landscape"));
        assert_eq!(parsed.margin_left, Some(31.8));
        assert_eq!(parsed.toc_depth, Some(2));
        assert_eq!(parsed.cover_title.as_deref(), Some("Report"));
        assert_eq!(parsed.page_start, Some(3));
        assert!(parsed.different_odd_even.unwrap());
        let header = latex_header(&parsed);
        assert!(header.contains("\\fancyhead[LO]"));
        assert!(header.contains("\\fancyfoot[CO]"));
        assert!(header.contains("\\fancyfoot[CE]"));
        assert!(header.contains("\\renewcommand{\\maketitle}"));
        assert!(header.contains("\\setcounter{page}{3}"));
        assert!(header.contains("\\thepage{}"));
    }

    #[test]
    fn engine_paths_are_validated() {
        assert!(resolve_engine_path("xelatex", Some("/definitely/missing")).is_err());
        assert_eq!(
            resolve_engine_path("xelatex", Some("/bin/sh")).unwrap(),
            "/bin/sh"
        );
    }
}
