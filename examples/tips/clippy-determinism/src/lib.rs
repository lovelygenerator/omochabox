//! clippy-determinism: 決定論を「検出」と「予防」の2段で守る。
//!
//! - **検出**: `Fuzz` が各シードを2回流して結果の一致を確かめる(`tests/determinism.rs`)
//! - **予防**: このクレートの `clippy.toml` で、結果が実行ごとに変わりうるものを書いた時点で警告にする
//!   - `HashMap` / `HashSet`(反復順が実行ごとに変わる)→ `BTreeMap` / `BTreeSet`
//!   - `Instant::now` / `SystemTime::now`(時刻)→ ステップ数で数える
//!   - 浮動小数の演算 → 下の `#![deny(clippy::float_arithmetic)]`(機種をまたぐと結果が変わりうる。整数か固定小数点にする)
//!
//! 自分のルールのクレートにも、`clippy.toml` をそのまま置き、`cargo clippy --all-targets` を CI で回すとよい。
//! 乱数が要るときは、状態にシードを持つ(→ `seeded-random`)。

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

use std::collections::BTreeMap;

/// 帳簿: 名前ごとの残高。`BTreeMap` は反復順がキーの順で決まるので、決定論を壊さない。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Ledger {
    /// 名前 → 残高
    pub balances: BTreeMap<String, u32>,
}

/// 起きたこと。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    /// 入金した
    Credited { name: String, balance: u32 },
    /// 利息がついた(名前の順に報告する)
    Interest { name: String, amount: u32 },
}

/// ルールの戻り値。
pub type Outcome = omochabox::Outcome<Ledger, Event>;

#[omochabox::rules]
pub mod rules {
    use super::*;

    /// 入金する。
    #[rule(command)]
    pub fn credit(state: Ledger, name: String, amount: u32) -> Outcome {
        let mut balances = state.balances;
        let balance = balances.entry(name.clone()).or_insert(0);
        *balance += amount;
        let balance = *balance;
        Outcome::only_event(Ledger { balances }, Event::Credited { name, balance })
    }

    /// 毎ステップ、残高100ごとに1の利息(整数の割り算。浮動小数は使わない)。
    /// 全員を順に処理するが、`BTreeMap` なので順番はいつも名前の昇順。
    #[rule(on_step, order = 1)]
    pub fn interest(state: Ledger) -> Outcome {
        let mut balances = state.balances;
        let mut events = Vec::new();
        for (name, balance) in balances.iter_mut() {
            let amount = *balance / 100;
            if amount > 0 {
                *balance += amount;
                events.push(Event::Interest {
                    name: name.clone(),
                    amount,
                });
            }
        }
        Outcome {
            state: Ledger { balances },
            events,
        }
    }
}
