//! Reads `#[rule(...)]`.

use proc_macro2::Span;
use syn::spanned::Spanned;
use syn::{Attribute, Error, Result};

use super::Kind;

/// The built-in words of scripts, which cannot be command names.
pub(super) const SCRIPT_KEYWORDS: &[&str] =
    &["step", "turn", "show", "advance", "repeat", "def", "call"];

/// What `#[rule(...)]` specifies.
pub(super) struct RuleAttr {
    pub(super) kind: Kind,
    /// The name in `name = "…"`
    pub(super) script_name: Option<String>,
    /// `staging`
    pub(super) staging: bool,
    /// `always` (on_step only)
    pub(super) always: bool,
}

/// The words written in `#[rule(...)]`, before their combination is checked.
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

/// Removes `#[rule(...)]` and returns what it specifies, or None if there is none.
pub(super) fn take_rule_attr(attrs: &mut Vec<Attribute>) -> Result<Option<RuleAttr>> {
    let Some(pos) = attrs.iter().position(|a| a.path().is_ident("rule")) else {
        return Ok(None);
    };
    let attr = attrs.remove(pos);
    let words = read_words(&attr)?;
    combine(words, attr.span()).map(Some)
}

/// Reads the words in `#[rule(...)]`. Unknown words are errors.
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
                "unknown option; expected command / on_step / order = N / always / name = \"…\" / staging / status / clock / step_when / guard",
            ));
        }
        Ok(())
    })?;
    Ok(w)
}

/// Checks the combination of words and turns it into a specification.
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
                "status / clock / step_when / guard cannot be combined with other options (#[rule(status)] / #[rule(clock)] / #[rule(step_when)] / #[rule(guard)])",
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
            "always only applies to on_step (#[rule(on_step, order = N, always)])",
        ));
    }
    if w.on_step && w.script_name.is_some() {
        return Err(Error::new(span, "name only applies to command"));
    }
    if w.on_step && w.staging {
        return Err(Error::new(span, "staging only applies to command"));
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
            "on_step needs its position: order = N",
        )),
        (true, false, Some(_)) => Err(Error::new(span, "order does not apply to command")),
        _ => Err(Error::new(
            span,
            "expected one of #[rule(command)] / #[rule(on_step, order = N)] / #[rule(status)] / #[rule(clock)] / #[rule(step_when)] / #[rule(guard)]",
        )),
    }
}

/// Checks `name = "…"`: only names that read as one word in a script and can become a variant name.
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
            "name must start with a lowercase letter and contain only lowercase letters, digits and _",
        ))
    }
}
