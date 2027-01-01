//! `#[rule(...)]` の読み取り。

use proc_macro2::Span;
use syn::spanned::Spanned;
use syn::{Attribute, Error, Result};

use super::Kind;

/// 台本の組み込みの語(コマンド名にできない)。
pub(super) const SCRIPT_KEYWORDS: &[&str] =
    &["step", "turn", "show", "advance", "repeat", "def", "call"];

/// `#[rule(...)]` の指定内容。
pub(super) struct RuleAttr {
    pub(super) kind: Kind,
    /// `name = "…"` の名前
    pub(super) script_name: Option<String>,
    /// `staging`
    pub(super) staging: bool,
    /// `always`(on_step だけ)
    pub(super) always: bool,
}

/// `#[rule(...)]` に書かれた語(組み合わせの検査の前)。
#[derive(Default)]
struct Words {
    command: bool,
    on_step: bool,
    order: Option<u32>,
    script_name: Option<String>,
    staging: bool,
    always: bool,
    /// status / clock / step_when / guard
    hook: Option<Kind>,
}

/// `#[rule(...)]` を取り除き、指定内容を返す。付いていなければ None。
pub(super) fn take_rule_attr(attrs: &mut Vec<Attribute>) -> Result<Option<RuleAttr>> {
    let Some(pos) = attrs.iter().position(|a| a.path().is_ident("rule")) else {
        return Ok(None);
    };
    let attr = attrs.remove(pos);
    let words = read_words(&attr)?;
    combine(words, attr.span()).map(Some)
}

/// `#[rule(...)]` の中の語を読む。知らない語はエラー。
fn read_words(attr: &Attribute) -> Result<Words> {
    let mut w = Words::default();
    attr.parse_nested_meta(|meta| {
        let path = &meta.path;
        if path.is_ident("status") {
            w.hook = Some(Kind::Status);
        } else if path.is_ident("clock") {
            w.hook = Some(Kind::Clock);
        } else if path.is_ident("step_when") {
            w.hook = Some(Kind::StepWhen);
        } else if path.is_ident("guard") {
            w.hook = Some(Kind::Guard);
        } else if path.is_ident("always") {
            w.always = true;
        } else if path.is_ident("command") {
            w.command = true;
        } else if path.is_ident("on_step") {
            w.on_step = true;
        } else if path.is_ident("order") {
            let value: syn::LitInt = meta.value()?.parse()?;
            w.order = Some(value.base10_parse()?);
        } else if path.is_ident("staging") {
            w.staging = true;
        } else if path.is_ident("name") {
            let value: syn::LitStr = meta.value()?.parse()?;
            w.script_name = Some(check_script_name(&value)?);
        } else {
            return Err(meta.error(
                "未知の指定です。使えるのは command / on_step / order = N / always / name = \"…\" / staging / status / clock / step_when / guard",
            ));
        }
        Ok(())
    })?;
    Ok(w)
}

/// 語の組み合わせを検査して、指定内容にする。
fn combine(w: Words, span: Span) -> Result<RuleAttr> {
    if let Some(kind) = w.hook {
        if w.command
            || w.on_step
            || w.order.is_some()
            || w.script_name.is_some()
            || w.staging
            || w.always
        {
            return Err(Error::new(
                span,
                "status / clock / step_when / guard はほかの指定と一緒に書けません(#[rule(status)] / #[rule(clock)] / #[rule(step_when)] / #[rule(guard)])",
            ));
        }
        return Ok(RuleAttr {
            kind,
            script_name: None,
            staging: false,
            always: false,
        });
    }
    if w.always && !w.on_step {
        return Err(Error::new(
            span,
            "always は on_step にだけ指定できます(#[rule(on_step, order = N, always)])",
        ));
    }
    if w.on_step && w.script_name.is_some() {
        return Err(Error::new(span, "name は command にだけ指定できます"));
    }
    if w.on_step && w.staging {
        return Err(Error::new(span, "staging は command にだけ指定できます"));
    }
    match (w.command, w.on_step, w.order) {
        (true, false, None) => Ok(RuleAttr {
            kind: Kind::Command,
            script_name: w.script_name,
            staging: w.staging,
            always: false,
        }),
        (false, true, Some(order)) => Ok(RuleAttr {
            kind: Kind::OnStep(order),
            script_name: None,
            staging: false,
            always: w.always,
        }),
        (false, true, None) => Err(Error::new(
            span,
            "on_step には実行順 order = N の指定が必要です",
        )),
        (true, false, Some(_)) => Err(Error::new(span, "command に order は指定できません")),
        _ => Err(Error::new(
            span,
            "#[rule(command)] / #[rule(on_step, order = N)] / #[rule(status)] / #[rule(clock)] / #[rule(step_when)] / #[rule(guard)] のどれかを指定してください",
        )),
    }
}

/// `name = "…"` の検査。台本の1語として読めて、列挙子名にできる名前だけ許す。
fn check_script_name(lit: &syn::LitStr) -> Result<String> {
    let text = lit.value();
    let mut chars = text.chars();
    let ok = chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if ok {
        Ok(text)
    } else {
        Err(Error::new(
            lit.span(),
            "name は英小文字で始まり、英小文字・数字・_ だけの名前にしてください",
        ))
    }
}
