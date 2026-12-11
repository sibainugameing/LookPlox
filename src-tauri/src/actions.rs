// 検索結果のアクションメニュー用 (macOS)
use std::{path::Path, process::Command, time::UNIX_EPOCH};

#[derive(serde::Serialize)]
pub struct OpenWithApp { name: String, path: String, is_default: bool }

#[derive(serde::Serialize)]
pub struct FileInfo { size: Option<u64>, created: Option<u64>, modified: Option<u64>, is_dir: bool }

const LIST_APPS: &str = r#"
function run(argv) {
  ObjC.import('AppKit');
  const ws = $.NSWorkspace.sharedWorkspace;
  const url = $.NSURL.fileURLWithPath(argv[0]);
  const def = ws.URLForApplicationToOpenURL(url);
  const defPath = def.isNil() ? '' : def.path.js;
  const list = ws.URLsForApplicationsToOpenURL(url);
  const out = [];
  for (let i = 0; i < list.count; i++) {
    const p = list.objectAtIndex(i).path.js;
    out.push((p === defPath ? '1' : '0') + '\t' + p);
  }
  return out.join('\n');
}
"#;

fn run(command: &mut Command) -> Result<String, String> {
  let output = command.output().map_err(|e| e.to_string())?;
  if !output.status.success() {
    return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
  }
  Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[tauri::command(async)]
pub fn list_open_with(path: String) -> Result<Vec<OpenWithApp>, String> {
  let text = run(Command::new("/usr/bin/osascript").args(["-l", "JavaScript", "-e", LIST_APPS, &path]))?;
  let mut apps: Vec<OpenWithApp> = text
    .lines()
    .filter_map(|line| line.split_once('\t'))
    .map(|(flag, app)| OpenWithApp {
      name: Path::new(app).file_stem().unwrap_or_default().to_string_lossy().into_owned(),
      path: app.to_string(),
      is_default: flag == "1",
    })
    .collect();
  apps.sort_by_key(|a| (!a.is_default, a.name.to_lowercase()));
  Ok(apps)
}

#[tauri::command(async)]
pub fn open_with(path: String, app: String) -> Result<(), String> {
  run(Command::new("/usr/bin/open").args(["-a", &app, &path])).map(drop)
}

#[tauri::command(async)]
pub fn reveal_path(path: String) -> Result<(), String> {
  run(Command::new("/usr/bin/open").args(["-R", &path])).map(drop)
}

#[tauri::command(async)]
pub fn get_file_info(path: String) -> Result<FileInfo, String> {
  let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
  let millis = |time: std::io::Result<std::time::SystemTime>| {
    time.ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_millis() as u64)
  };
  Ok(FileInfo {
    size: (!meta.is_dir()).then(|| meta.len()),
    created: millis(meta.created()),
    modified: millis(meta.modified()),
    is_dir: meta.is_dir(),
  })
}
