//! Reading command-line arguments.

use crate::lang::tr;

/// Parsed arguments: flags (such as `--json`), flags that take a value (`--name x`), and the remaining words.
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
                .ok_or_else(|| tr!("{a} needs a value", "{a} の後に値がありません"))?;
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
    /// Checks that every flag, with or without a value, is in `allowed`.
    pub fn only(&self, allowed: &[&str]) -> Result<(), String> {
        let valued = self.values.iter().map(|(k, _)| k);
        for f in self.flags.iter().chain(valued) {
            if !allowed.contains(&f.as_str()) {
                return Err(tr!(
                    "unknown flag {f}\n\n{}",
                    "知らない旗 {f}\n\n{}",
                    crate::usage()
                ));
            }
        }
        Ok(())
    }
}
