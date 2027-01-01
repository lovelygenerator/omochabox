//! 資源(`Resource`)と資源の組(`Bundle`。K-11)。

use std::fmt;
use std::str::FromStr;

use omochabox::Arg;

/// 資源。宣言の順が全ての「資源の順」(salt, spice, cloth, water, copper)。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, omochabox::Arg)]
#[arg(what = "資源")]
pub enum Resource {
    /// 塩(塩田)
    Salt,
    /// 香料(香木林)
    Spice,
    /// 布(機織り村)
    Cloth,
    /// 水(オアシス)
    Water,
    /// 銅(銅山)
    Copper,
}

impl Resource {
    /// 資源の順の添字(0〜4)。
    pub fn index(self) -> usize {
        self as usize
    }

    /// 添字から作る。
    pub fn from_index(index: usize) -> Resource {
        Resource::ALL[index]
    }
}

/// 資源の組の 1 種類の枚数の上限(書式の上限。銀行の各資源の枚数と同じ)。
pub const MAX_COUNT: u8 = 20;

/// 資源の組: 資源ごとの枚数(資源の順)。書式は `salt=2,copper=1`、空は `-`(K-11)。
#[derive(Clone, Copy, PartialEq, Eq, Default, PartialOrd, Ord)]
pub struct Bundle(pub [u8; 5]);

impl Bundle {
    /// 空の組。
    pub const EMPTY: Bundle = Bundle([0; 5]);

    /// 1 種類だけの組。
    pub fn of(resource: Resource, count: u8) -> Bundle {
        let mut b = Bundle::EMPTY;
        b.0[resource.index()] = count;
        b
    }

    /// 各資源が同じ枚数の組。
    pub fn each(count: u8) -> Bundle {
        Bundle([count; 5])
    }

    /// その資源の枚数。
    pub fn get(&self, resource: Resource) -> u8 {
        self.0[resource.index()]
    }

    /// 合計の枚数。
    pub fn total(&self) -> u32 {
        self.0.iter().map(|&n| n as u32).sum()
    }

    /// 空か。
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|&n| n == 0)
    }

    /// `other` を全部含むか(`other ⊆ self`)。
    pub fn contains(&self, other: &Bundle) -> bool {
        self.0.iter().zip(other.0.iter()).all(|(a, b)| a >= b)
    }

    /// 同じ資源が両方に 1 枚以上あるか。
    pub fn overlaps(&self, other: &Bundle) -> bool {
        self.0
            .iter()
            .zip(other.0.iter())
            .any(|(a, b)| *a > 0 && *b > 0)
    }

    /// 足した組。
    pub fn plus(&self, other: &Bundle) -> Bundle {
        let mut out = *self;
        for (a, b) in out.0.iter_mut().zip(other.0.iter()) {
            *a = a.saturating_add(*b);
        }
        out
    }

    /// 引いた組(`other ⊆ self` であること。足りない分は 0 にする)。
    pub fn minus(&self, other: &Bundle) -> Bundle {
        let mut out = *self;
        for (a, b) in out.0.iter_mut().zip(other.0.iter()) {
            *a = a.saturating_sub(*b);
        }
        out
    }

    /// 1 種類を足す。
    pub fn add(&mut self, resource: Resource, count: u8) {
        let n = &mut self.0[resource.index()];
        *n = n.saturating_add(count);
    }

    /// 1 種類を引く(足りない分は 0 にする)。
    pub fn take(&mut self, resource: Resource, count: u8) {
        let n = &mut self.0[resource.index()];
        *n = n.saturating_sub(count);
    }

    /// 資源の順に 1 枚ずつ並べた列(K-43)。例: `salt=1,water=2` → `[salt, water, water]`。
    pub fn cards(&self) -> Vec<Resource> {
        let mut out = Vec::new();
        for r in Resource::ALL {
            for _ in 0..self.get(*r) {
                out.push(*r);
            }
        }
        out
    }
}

impl fmt::Display for Bundle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_empty() {
            return f.write_str("-");
        }
        let mut first = true;
        for r in Resource::ALL {
            let n = self.get(*r);
            if n == 0 {
                continue;
            }
            if !first {
                f.write_str(",")?;
            }
            first = false;
            write!(f, "{r}={n}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for Bundle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// 資源の組を読めなかった。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParseBundleError {
    /// 読めなかった入力
    pub input: String,
    /// 理由
    pub reason: &'static str,
}

impl fmt::Display for ParseBundleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "資源の組「{}」を読めません({})。書式は salt=2,copper=1、空は -",
            self.input, self.reason
        )
    }
}

impl std::error::Error for ParseBundleError {}

impl FromStr for Bundle {
    type Err = ParseBundleError;

    fn from_str(s: &str) -> Result<Bundle, ParseBundleError> {
        let err = |reason| ParseBundleError {
            input: s.to_string(),
            reason,
        };
        if s == "-" {
            return Ok(Bundle::EMPTY);
        }
        if s.is_empty() {
            return Err(err("空"));
        }
        if s.chars().any(char::is_whitespace) {
            return Err(err("空白を含む"));
        }
        let mut out = Bundle::EMPTY;
        let mut seen = [false; 5];
        for part in s.split(',') {
            let (name, count) = part
                .split_once('=')
                .ok_or_else(|| err("名前=枚数 でない"))?;
            let r: Resource = name.parse().map_err(|_| err("資源の名前の誤り"))?;
            if seen[r.index()] {
                return Err(err("同じ資源が 2 回出る"));
            }
            seen[r.index()] = true;
            let digits_ok = !count.is_empty()
                && count.chars().all(|c| c.is_ascii_digit())
                && !count.starts_with('0');
            let n: u8 = if digits_ok {
                count.parse().map_err(|_| err("枚数が 1〜20 の外"))?
            } else {
                return Err(err("枚数が 1〜20 の整数でない"));
            };
            if !(1..=MAX_COUNT).contains(&n) {
                return Err(err("枚数が 1〜20 の外"));
            }
            out.0[r.index()] = n;
        }
        Ok(out)
    }
}
