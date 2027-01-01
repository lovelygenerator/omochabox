//! `#[rules]` の展開。属性の読み取り(`attr`)・シグネチャの検証(`analyze`)・コードの生成(`generate`)に分ける。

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
    /// 進行の状態(`#[rule(status)] fn(&State) -> Status`)
    Status,
    /// ゲームの中の時刻(`#[rule(clock)] fn(&State) -> Option<u64>`)
    Clock,
    /// `on_step` を動かす条件(`#[rule(step_when)] fn(&State) -> bool`)
    StepWhen,
    /// 全部のコマンドの前の門番(`#[rule(guard)] fn(&State, &Command) -> Option<Event>`)
    Guard,
}

/// `#[rule(status)]` / `#[rule(clock)]` の関数(状態を参照で受け取り、値を返す)。
struct Hook {
    name: Ident,
    /// 参照の先の状態の型
    state_ty: Type,
}

/// `#[rule(status)]` / `#[rule(clock)]` / `#[rule(step_when)]` の宣言(どれも任意)。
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
    /// 関数名(`r#move` のように raw 識別子のこともある)。
    name: Ident,
    /// 台本・`COMMANDS`・`parse_command` で使う名前。既定は関数名(`r#` なし)、`name = "…"` で変えられる。
    script_name: String,
    params: Vec<(Ident, Type)>,
    /// 仕込みのコマンド(`#[rule(command, staging)]`)。
    staging: bool,
    /// `step_when` によらず動く `on_step`(`#[rule(on_step, order = N, always)]`)。
    always: bool,
    /// 診断値つきの結果 `Traced` を返すコマンドか。
    traced: bool,
    state_ty: Type,
    ret_ty: Type,
}

impl Rule {
    fn is_command(&self) -> bool {
        matches!(self.kind, Kind::Command)
    }
}

/// `#[rules]` を付けたモジュールに、`Command` と `Rules` を足して返す。
pub(crate) fn expand(mut module: ItemMod, krate: &syn::Path) -> Result<TokenStream2> {
    let module_span = module.span();
    let Some((brace, items)) = module.content.take() else {
        return Err(Error::new(
            module_span,
            "#[rules] は mod name { ... } のインラインモジュールに付けてください",
        ));
    };

    let (mut out_items, rules, hooks) = collect(items)?;
    if rules.is_empty() {
        return Err(Error::new(
            module_span,
            "#[rule(...)] を付けた関数がありません",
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
            let t = traced_ty.as_ref().expect("全部が Traced");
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

/// モジュールの項目から `#[rule(...)]` を取り除き、ルールと任意の宣言(status / clock / step_when / guard)を集める。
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
                    format!("#[rule({word})] は1つだけです(`{}` と重複)", first.name),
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

/// 全ルールで状態の型が一致し、戻り値の型が `Outcome` どうし・`Traced` どうしで一致すること。
fn check_rule_types(rules: &[Rule]) -> Result<()> {
    let state_text = rules[0].state_ty.to_token_stream().to_string();
    for rule in rules {
        if rule.state_ty.to_token_stream().to_string() != state_text {
            return Err(Error::new(
                rule.state_ty.span(),
                format!("状態の型が他のルールと異なります(他のルールは `{state_text}`)"),
            ));
        }
        let Some(first) = rules.iter().find(|r| r.traced == rule.traced) else {
            continue;
        };
        let ret_text = first.ret_ty.to_token_stream().to_string();
        if rule.ret_ty.to_token_stream().to_string() != ret_text {
            return Err(Error::new(
                rule.ret_ty.span(),
                format!("戻り値の型が他のルールと異なります(他のルールは `{ret_text}`)"),
            ));
        }
    }
    Ok(())
}

/// status / clock / step_when / guard の状態の型が、ルールの状態の型と同じこと。
fn check_hook_types(hooks: &Hooks, state_ty: &Type) -> Result<()> {
    let state_text = state_ty.to_token_stream().to_string();
    for hook in hooks.iter() {
        if hook.state_ty.to_token_stream().to_string() != state_text {
            return Err(Error::new(
                hook.state_ty.span(),
                format!("状態の型が他のルールと異なります(他のルールは `{state_text}`)"),
            ));
        }
    }
    Ok(())
}

/// コマンド名(台本での名前)が台本の組み込みの語でなく、互いに重複しないこと。
fn check_command_names(rules: &[Rule]) -> Result<()> {
    // 台本の組み込みの語と同じ名前のコマンドは、台本で呼べなくなる。
    for rule in rules.iter().filter(|r| r.is_command()) {
        if SCRIPT_KEYWORDS.contains(&rule.script_name.as_str()) {
            return Err(Error::new(
                rule.name.span(),
                format!(
                    "`{}` は台本の組み込みの語なので、コマンド名にできません\
                     (関数名はそのままで #[rule(command, name = \"…\")] で台本上の名前を変えてください)",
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
                    "コマンド名 `{}` が `{}` と重複しています",
                    rule.script_name, first
                ),
            ));
        }
        seen.push((&rule.script_name, &rule.name));
    }
    Ok(())
}

/// on_step を order 順に並べる。order の重複は実行順が曖昧になるのでエラー。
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
                    "order = {} が `{}` と重複しています(実行順が決まりません)",
                    pair[1].0, pair[0].1.name
                ),
            ));
        }
    }
    Ok(on_step)
}
