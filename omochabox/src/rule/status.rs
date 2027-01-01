//! 進行の状態([`Status`])と決着の属性([`AttrValue`])。

use std::fmt;

/// ゲームの進行の状態(`RuleSet::status` が返す。`#[rule(status)]` で宣言する)。
///
/// 入力待ちと決着は属性を持つ。どちらも `non_exhaustive` なので、
/// 作るときは [`Status::awaiting`] / [`Status::awaiting_from`] / [`Status::finished`] を使い、
/// 照合するときは `Status::Finished { result, .. }` のように `..` を付ける(後から属性を足せるように)。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Status {
    /// 進行中。入力を待たず、`step` を進めてよい
    Running,
    /// 誰かの入力(コマンド)を待っている。`step` を進めても状況は変わらない(手番制の人の手番など)
    #[non_exhaustive]
    AwaitingInput {
        /// 入力を待っている役割の名前(`p2`・`p3` など。台本・ログと同じ表記)。空なら指定なし。
        /// 複数を同時に待つとき(7 の捨て札・交渉の応答)は全員を並べる。順序は意味を持たない
        from: Vec<String>,
    },
    /// 決着がついた
    #[non_exhaustive]
    Finished {
        /// 結果の種類のラベル。例: `p1_win` / `draw` / `clear` / `timeout`。
        /// 集計(勝率など)はこの文字列で数えるので、**安定した識別子**として扱い、名前を変えない。
        /// 数値や順位は文字列に詰めず、`attributes` / `ranking` に置く
        result: String,
        /// 決着の属性(名前と値。足した順)。例: `turns=97`・`vp_p1=10`・`stars=2`・`by=goblin`。
        /// 名前も安定した識別子にする。集計では数値は平均・分布、文字は種類ごとの数に使う
        attributes: Vec<(String, AttrValue)>,
        /// 順位(上位から。同順位は同じ組)。例: `[[p1], [p4], [p2, p3]]`。順位のないゲームは空
        ranking: Vec<Vec<String>>,
    },
}

impl Status {
    /// 入力待ち(誰を待つかは指定しない)。
    pub fn awaiting() -> Self {
        Status::AwaitingInput { from: Vec::new() }
    }

    /// 入力待ち。待っている役割の名前を並べる。
    pub fn awaiting_from<I, S>(from: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Status::AwaitingInput {
            from: from.into_iter().map(Into::into).collect(),
        }
    }

    /// 決着の状態を作る。属性・順位は [`Status::attr`] / [`Status::ranked`] で足す。
    pub fn finished(result: impl Into<String>) -> Self {
        Status::Finished {
            result: result.into(),
            attributes: Vec::new(),
            ranking: Vec::new(),
        }
    }

    /// 決着の属性を1つ足す(値は整数か文字列。決着でなければ何もしない)。
    pub fn attr(mut self, name: impl Into<String>, value: impl Into<AttrValue>) -> Self {
        if let Status::Finished { attributes, .. } = &mut self {
            attributes.push((name.into(), value.into()));
        }
        self
    }

    /// 決着の順位を置く(上位から。同順位は同じ組。決着でなければ何もしない)。
    pub fn ranked<I, G, S>(mut self, ranks: I) -> Self
    where
        I: IntoIterator<Item = G>,
        G: IntoIterator<Item = S>,
        S: Into<String>,
    {
        if let Status::Finished { ranking, .. } = &mut self {
            *ranking = ranks
                .into_iter()
                .map(|g| g.into_iter().map(Into::into).collect())
                .collect();
        }
        self
    }

    /// 決着がついたか。
    pub fn is_finished(&self) -> bool {
        matches!(self, Status::Finished { .. })
    }

    /// 入力待ちか。
    pub fn is_awaiting(&self) -> bool {
        matches!(self, Status::AwaitingInput { .. })
    }

    /// 入力を待っている役割の名前(入力待ちでなければ空)。
    pub fn awaiting_roles(&self) -> &[String] {
        match self {
            Status::AwaitingInput { from } => from,
            _ => &[],
        }
    }

    /// 結果のラベル(決着していなければ `None`)。
    pub fn result(&self) -> Option<&str> {
        match self {
            Status::Finished { result, .. } => Some(result),
            _ => None,
        }
    }

    /// 決着の属性(決着していなければ空)。
    pub fn attributes(&self) -> &[(String, AttrValue)] {
        match self {
            Status::Finished { attributes, .. } => attributes,
            _ => &[],
        }
    }

    /// 決着の属性を名前で引く。
    pub fn attribute(&self, name: &str) -> Option<&AttrValue> {
        self.attributes()
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v)
    }

    /// 決着の順位(決着していなければ空)。
    pub fn ranking(&self) -> &[Vec<String>] {
        match self {
            Status::Finished { ranking, .. } => ranking,
            _ => &[],
        }
    }
}

/// 決着の属性の値(整数か文字列)。`From<i64>` などで作れる。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AttrValue {
    /// 整数(得点・手番数・残機など)
    Int(i64),
    /// 文字列(倒した敵の種類・決着の理由など。安定した識別子にする)
    Text(String),
}

impl AttrValue {
    /// 整数なら値を返す。
    pub fn as_int(&self) -> Option<i64> {
        match self {
            AttrValue::Int(v) => Some(*v),
            AttrValue::Text(_) => None,
        }
    }

    /// 文字列なら値を返す。
    pub fn as_text(&self) -> Option<&str> {
        match self {
            AttrValue::Int(_) => None,
            AttrValue::Text(t) => Some(t),
        }
    }
}

impl fmt::Display for AttrValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AttrValue::Int(v) => write!(f, "{v}"),
            AttrValue::Text(t) => f.write_str(t),
        }
    }
}

macro_rules! attr_from_int {
    ($($t:ty),*) => {$(
        impl From<$t> for AttrValue {
            fn from(v: $t) -> Self {
                AttrValue::Int(i64::from(v))
            }
        }
    )*};
}
attr_from_int!(i8, i16, i32, i64, u8, u16, u32);

impl From<usize> for AttrValue {
    /// `i64` に収まらない値は飽和させる(決着の属性で問題になる大きさではない)
    fn from(v: usize) -> Self {
        AttrValue::Int(i64::try_from(v).unwrap_or(i64::MAX))
    }
}

impl From<u64> for AttrValue {
    fn from(v: u64) -> Self {
        AttrValue::Int(i64::try_from(v).unwrap_or(i64::MAX))
    }
}

impl From<&str> for AttrValue {
    fn from(v: &str) -> Self {
        AttrValue::Text(v.to_string())
    }
}

impl From<String> for AttrValue {
    fn from(v: String) -> Self {
        AttrValue::Text(v)
    }
}
