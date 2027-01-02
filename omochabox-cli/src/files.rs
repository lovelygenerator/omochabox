//! Reading and writing files (generating never overwrites an existing file).

use crate::lang::tr;
use std::path::Path;

use omochabox_cli::project;
use omochabox_cli::scaffold::File;

pub fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| {
        tr!(
            "cannot read {}: {e}",
            "{} を読めません: {e}",
            path.display()
        )
    })
}

pub fn write(path: &Path, body: &str) -> Result<(), String> {
    std::fs::write(path, body).map_err(|e| {
        tr!(
            "cannot write {}: {e}",
            "{} に書けません: {e}",
            path.display()
        )
    })
}

/// Refuses, without writing anything, if any of the files to generate already exists.
pub fn refuse_existing(dir: &Path, files: &[File]) -> Result<(), String> {
    match files.iter().map(|f| dir.join(&f.path)).find(|p| p.exists()) {
        Some(path) => Err(tr!(
            "{} already exists (existing files are never overwritten)",
            "{} はもうあります(生成は上書きしません)",
            path.display()
        )),
        None => Ok(()),
    }
}

/// Writes the files, creating parent directories, and returns the list of the places written.
pub fn write_all(dir: &Path, files: &[File]) -> Result<String, String> {
    let mut out = String::new();
    for f in files {
        let path = dir.join(&f.path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                tr!(
                    "cannot create {}: {e}",
                    "{} を作れません: {e}",
                    parent.display()
                )
            })?;
        }
        write(&path, &f.body)?;
        out += &tr!("created: {}\n", "生成: {}\n", path.display());
    }
    Ok(out)
}

/// The `name` of `[package]` in `dir/Cargo.toml`.
pub fn package_name(dir: &Path) -> Result<String, String> {
    let path = dir.join("Cargo.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| {
        tr!(
            "cannot read {} ({e}); pass the name with --crate <name>",
            "{} を読めません({e})。--crate <名前> で渡してください",
            path.display()
        )
    })?;
    project::package_name(&text).ok_or_else(|| {
        tr!(
            "{} has no name in [package]; pass it with --crate <name>",
            "{} に [package] の name がありません。--crate <名前> で渡してください",
            path.display()
        )
    })
}
