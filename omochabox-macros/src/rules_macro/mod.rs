//! Expansion of `#[rules]`, split into reading attributes (`attr`), checking signatures (`analyze`) and generating
//! code (`generate`).

mod analyze;
mod attr;
mod generate;

use proc_macro2::TokenStream as TokenStream2;
use quote::ToTokens;
use syn::spanned::Spanned;
use syn::{Error, Ident, Item, ItemMod, Result, Type};

use analyze::{analyze, analyze_guard, analyze_hook};
use attr::{take_rule_attr, SCRIPT_KEYWORDS};
use generate::generate;

enum Kind {
    Command,
    OnStep(u32),
    /// The progress of the game (`#[rule(status)] fn(&State) -> Status`)
    Status,
    /// The in-game time (`#[rule(clock)] fn(&State) -> Option<u64>`)
    Clock,
    /// The condition for `on_step` to run (`#[rule(step_when)] fn(&State) -> bool`)
    StepWhen,
    /// The guard before every command (`#[rule(guard)] fn(&State, &Command) -> Option<Event>`)
    Guard,
}

/// A `#[rule(status)]` / `#[rule(clock)]` function, which takes the state by reference and returns a value.
struct Hook {
    name: Ident,
    /// The state type behind the reference
    state_ty: Type,
}

/// The declarations of `#[rule(status)]` / `#[rule(clock)]` / `#[rule(step_when)]`, all optional.
#[derive(Default)]
struct Hooks {
    status: Option<Hook>,
    clock: Option<Hook>,
    step_when: Option<Hook>,
    guard: Option<Hook>,
}

impl Hooks {
    fn iter(&self) -> impl Iterator<Item = &Hook> {
        self.status
            .iter()
            .chain(&self.clock)
            .chain(&self.step_when)
            .chain(&self.guard)
    }
}

struct Rule {
    kind: Kind,
    /// The function name, which may be a raw identifier such as `r#move`.
    name: Ident,
    /// The name used in scripts, `COMMANDS` and `parse_command`. It is the function name (without `r#`) unless changed
    /// with `name = "…"`.
    script_name: String,
    params: Vec<(Ident, Type)>,
    /// A staging command (`#[rule(command, staging)]`).
    staging: bool,
    /// An `on_step` that runs regardless of `step_when` (`#[rule(on_step, order = N, always)]`).
    always: bool,
    /// Whether this command returns `Traced`, a result with a diagnostic value.
    traced: bool,
    state_ty: Type,
    ret_ty: Type,
}

impl Rule {
    fn is_command(&self) -> bool {
        matches!(self.kind, Kind::Command)
    }
}

/// Returns the module marked with `#[rules]` with `Command` and `Rules` added.
pub(crate) fn expand(mut module: ItemMod, krate: &syn::Path) -> Result<TokenStream2> {
    let module_span = module.span();
    let Some((brace, items)) = module.content.take() else {
        return Err(Error::new(
            module_span,
            "#[rules] goes on an inline module, mod name { ... }",
        ));
    };

    let (mut out_items, rules, hooks) = collect(items)?;
    if rules.is_empty() {
        return Err(Error::new(
            module_span,
            "no function is marked with #[rule(...)]",
        ));
    }
    check_rule_types(&rules)?;
    check_command_names(&rules)?;
    check_hook_types(&hooks, &rules[0].state_ty)?;
    let on_step = sorted_on_step(&rules)?;
    let commands: Vec<&Rule> = rules.iter().filter(|r| r.is_command()).collect();
    // 結果の型: `Outcome` を返すルールがあればその型、全部が `Traced` なら `Traced` から作る
    let traced_ty = rules.iter().find(|r| r.traced).map(|r| r.ret_ty.clone());
    let outcome_ty: Type = match rules.iter().find(|r| !r.traced) {
        Some(r) => r.ret_ty.clone(),
        None => {
            let t = traced_ty.as_ref().expect("every command is Traced");
            syn::parse_quote!(#krate::rule::Outcome<
                <#t as #krate::rule::TracedParts>::State,
                <#t as #krate::rule::TracedParts>::Event,
            >)
        }
    };

    let generated = generate(
        krate,
        &rules[0].state_ty,
        &outcome_ty,
        traced_ty.as_ref(),
        &commands,
        &on_step,
        &hooks,
    );
    let file: syn::File = syn::parse2(generated)?;
    out_items.extend(file.items);

    module.content = Some((brace, out_items));
    Ok(module.into_token_stream())
}

/// Removes `#[rule(...)]` from the items of the module and collects the rules and the optional declarations
/// (status / clock / step_when / guard).
fn collect(items: Vec<Item>) -> Result<(Vec<Item>, Vec<Rule>, Hooks)> {
    let mut out_items = Vec::with_capacity(items.len());
    let mut rules = Vec::new();
    let mut hooks = Hooks::default();
    for item in items {
        let Item::Fn(mut func) = item else {
            out_items.push(item);
            continue;
        };
        if let Some(attr) = take_rule_attr(&mut func.attrs)? {
            let (slot, word) = match attr.kind {
                Kind::Status => (&mut hooks.status, "status"),
                Kind::Clock => (&mut hooks.clock, "clock"),
                Kind::StepWhen => (&mut hooks.step_when, "step_when"),
                Kind::Guard => (&mut hooks.guard, "guard"),
                Kind::Command | Kind::OnStep(_) => {
                    rules.push(analyze(attr, &func)?);
                    out_items.push(Item::Fn(func));
                    continue;
                }
            };
            if let Some(first) = slot {
                return Err(Error::new(
                    func.sig.ident.span(),
                    format!(
                        "only one #[rule({word})] is allowed (already on `{}`)",
                        first.name
                    ),
                ));
            }
            *slot = Some(if word == "guard" {
                analyze_guard(&func)?
            } else {
                analyze_hook(&func)?
            });
        }
        out_items.push(Item::Fn(func));
    }
    Ok((out_items, rules, hooks))
}

/// Checks that all rules use the same state type, and that the `Outcome` return types match each other, as do the
/// `Traced` ones.
fn check_rule_types(rules: &[Rule]) -> Result<()> {
    let state_text = rules[0].state_ty.to_token_stream().to_string();
    for rule in rules {
        if rule.state_ty.to_token_stream().to_string() != state_text {
            return Err(Error::new(
                rule.state_ty.span(),
                format!("the state type differs from the other rules (they use `{state_text}`)"),
            ));
        }
        let Some(first) = rules.iter().find(|r| r.traced == rule.traced) else {
            continue;
        };
        let ret_text = first.ret_ty.to_token_stream().to_string();
        if rule.ret_ty.to_token_stream().to_string() != ret_text {
            return Err(Error::new(
                rule.ret_ty.span(),
                format!("the return type differs from the other rules (they return `{ret_text}`)"),
            ));
        }
    }
    Ok(())
}

/// Checks that status / clock / step_when / guard use the same state type as the rules.
fn check_hook_types(hooks: &Hooks, state_ty: &Type) -> Result<()> {
    let state_text = state_ty.to_token_stream().to_string();
    for hook in hooks.iter() {
        if hook.state_ty.to_token_stream().to_string() != state_text {
            return Err(Error::new(
                hook.state_ty.span(),
                format!("the state type differs from the other rules (they use `{state_text}`)"),
            ));
        }
    }
    Ok(())
}

/// Checks that command names (as used in scripts) are not built-in script words and do not repeat.
fn check_command_names(rules: &[Rule]) -> Result<()> {
    // 台本の組み込みの語と同じ名前のコマンドは、台本で呼べなくなる。
    for rule in rules.iter().filter(|r| r.is_command()) {
        if SCRIPT_KEYWORDS.contains(&rule.script_name.as_str()) {
            return Err(Error::new(
                rule.name.span(),
                format!(
                    "`{}` is a built-in script word and cannot be a command name \
                     (keep the function name and change the name used in scripts with #[rule(command, name = \"…\")])",
                    rule.script_name
                ),
            ));
        }
    }
    // コマンド名(台本での名前)と、生成される enum の列挙子名は重複できない。
    let mut seen: Vec<(&str, &Ident)> = Vec::new();
    for rule in rules.iter().filter(|r| r.is_command()) {
        if let Some((_, first)) = seen.iter().find(|(n, _)| *n == rule.script_name) {
            return Err(Error::new(
                rule.name.span(),
                format!(
                    "the command name `{}` is already used by `{}`",
                    rule.script_name, first
                ),
            ));
        }
        seen.push((&rule.script_name, &rule.name));
    }
    Ok(())
}

/// Sorts the on_step rules by order. A repeated order is an error, because the execution order would be ambiguous.
fn sorted_on_step(rules: &[Rule]) -> Result<Vec<(u32, &Rule)>> {
    let mut on_step: Vec<(u32, &Rule)> = rules
        .iter()
        .filter_map(|r| match r.kind {
            Kind::OnStep(order) => Some((order, r)),
            _ => None,
        })
        .collect();
    on_step.sort_by_key(|(order, _)| *order);
    for pair in on_step.windows(2) {
        if pair[0].0 == pair[1].0 {
            return Err(Error::new(
                pair[1].1.name.span(),
                format!(
                    "order = {} is already used by `{}` (the execution order would be ambiguous)",
                    pair[1].0, pair[0].1.name
                ),
            ));
        }
    }
    Ok(on_step)
}
