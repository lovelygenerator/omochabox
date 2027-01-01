//! ファイルの読み書き(生成は既にあるファイルを上書きしない)。

use std::path::Path;

use omochabox_cli::project;
use omochabox_cli::scaffold::File;

pub fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{} を読めません: {e}", path.display()))
}

pub fn write(path: &Path, body: &str) -> Result<(), String> {
    std::fs::write(path, body).map_err(|e| format!("{} に書けません: {e}", path.display()))
}

/// 生成するファイルのどれかがもうあれば、何も書かずに断る。
pub fn refuse_existing(dir: &Path, files: &[File]) -> Result<(), String> {
    match files.iter().map(|f| dir.join(&f.path)).find(|p| p.exists()) {
        Some(path) => Err(format!(
            "{} はもうあります(生成は上書きしません)",
            path.display()
        )),
        None => Ok(()),
    }
}

/// ファイルを書き出し(親のディレクトリも作る)、書いた場所の一覧を返す。
pub fn write_all(dir: &Path, files: &[File]) -> Result<String, String> {
    let mut out = String::new();
    for f in files {
        let path = dir.join(&f.path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("{} を作れません: {e}", parent.display()))?;
        }
        write(&path, &f.body)?;
        out += &format!("生成: {}\n", path.display());
    }
    Ok(out)
}

/// `dir/Cargo.toml` の `[package]` の `name`。
pub fn package_name(dir: &Path) -> Result<String, String> {
    let path = dir.join("Cargo.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| {
        format!(
            "{} を読めません({e})。--crate <名前> で渡してください",
            path.display()
        )
    })?;
    project::package_name(&text).ok_or_else(|| {
        format!(
            "{} に [package] の name がありません。--crate <名前> で渡してください",
            path.display()
        )
    })
}
