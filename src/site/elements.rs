pub mod editor;
use super::{Fields, Site};
use cap_std::{ambient_authority, fs::Dir};
use std::{io::Read, sync::OnceLock};

static ROOT: OnceLock<Dir> = OnceLock::new();
const MISSING: &str = "Файл элемента недоступен, слишком велик или записан не в UTF-8.";

pub fn init() -> std::path::PathBuf {
    let path = std::env::var("TERRA_ELEMENT_ROOT").unwrap_or_else(|_| "storage/elements".into());
    std::fs::create_dir_all(&path).expect("Cannot create elements directory");
    let path = std::fs::canonicalize(path).expect("Invalid element root");
    ROOT.set(Dir::open_ambient_dir(&path, ambient_authority()).expect("Invalid element directory"))
        .unwrap();
    path
}

impl Site {
    pub(super) fn validate_bindings(&self) -> Result<(), &'static str> {
        if self.element_files.len() > 64 {
            return Err("До 64 файловых элементов");
        }
        for (reference, path) in &self.element_files {
            let (kind, key) = reference.split_once(':').ok_or("Нет типа элемента")?;
            let valid = match kind {
                "templates" => self.templates.contains_key(key) && path.ends_with(".html"),
                "chunks" => self.chunks.contains_key(key) && path.ends_with(".html"),
                "snippets" => self.snippets.contains_key(key) && path.ends_with(".rhai"),
                "plugins" => self.plugins.contains_key(key) && path.ends_with(".rhai"),
                _ => false,
            };
            if !valid || !crate::files::valid(path) {
                return Err("Проверьте элемент, путь и расширение файла");
            }
        }
        Ok(())
    }
    pub async fn bindings(&self, template: Option<&str>) -> Result<Fields, &'static str> {
        if self.element_files.is_empty() {
            return Ok(Fields::new());
        }
        let mut files = self.element_files.clone();
        if let Some(template) = template {
            files.retain(|key, _| {
                key.strip_prefix("templates:")
                    .is_none_or(|name| name == template)
            })
        }
        tokio::task::spawn_blocking(move || {
            let root = ROOT.get().ok_or(MISSING)?;
            let mut remaining = 4_000_000;
            for path in files.values_mut() {
                if !root.symlink_metadata(&*path).is_ok_and(|v| v.is_file()) {
                    return Err(MISSING);
                }
                let script = path.ends_with(".rhai");
                let limit = remaining.min(if script { 16384 } else { 1_000_000 });
                let mut source = String::new();
                root.open(&*path)
                    .map_err(|_| MISSING)?
                    .take(limit + 1)
                    .read_to_string(&mut source)
                    .map_err(|_| MISSING)?;
                if source.len() as u64 > limit {
                    return Err(MISSING);
                }
                remaining -= source.len() as u64;
                if script {
                    crate::render::check(&source)?
                }
                *path = source;
            }
            Ok(files)
        })
        .await
        .map_err(|_| MISSING)?
    }
}
