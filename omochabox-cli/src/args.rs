//! コマンドラインの引数の読み取り。

/// 引数の読み取り: 旗(`--json` など)と、値を取る旗(`--name x`)と、残りの語。
pub struct Args {
    pub words: Vec<String>,
    flags: Vec<String>,
    values: Vec<(String, String)>,
}

const VALUED: &[&str] = &[
    "--name",
    "--param",
    "--dir",
    "--crate",
    "--glossary",
    "--omochabox-path",
];

pub fn parse(args: &[String]) -> Result<Args, String> {
    let mut out = Args {
        words: Vec::new(),
        flags: Vec::new(),
        values: Vec::new(),
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if VALUED.contains(&a.as_str()) {
            let v = it
                .next()
                .ok_or_else(|| format!("{a} の後に値がありません"))?;
            out.values.push((a.clone(), v.clone()));
        } else if a.starts_with("--") {
            out.flags.push(a.clone());
        } else {
            out.words.push(a.clone());
        }
    }
    Ok(out)
}

impl Args {
    pub fn flag(&self, f: &str) -> bool {
        self.flags.iter().any(|x| x == f)
    }
    pub fn value(&self, k: &str) -> Option<&str> {
        self.values
            .iter()
            .rev()
            .find(|(x, _)| x == k)
            .map(|(_, v)| v.as_str())
    }
    pub fn all(&self, k: &str) -> Vec<&str> {
        self.values
            .iter()
            .filter(|(x, _)| x == k)
            .map(|(_, v)| v.as_str())
            .collect()
    }
    /// 旗(値つきも)が `allowed` のものだけかを確かめる。
    pub fn only(&self, allowed: &[&str]) -> Result<(), String> {
        let valued = self.values.iter().map(|(k, _)| k);
        for f in self.flags.iter().chain(valued) {
            if !allowed.contains(&f.as_str()) {
                return Err(format!("知らない旗 {f}\n\n{}", crate::USAGE));
            }
        }
        Ok(())
    }
}
