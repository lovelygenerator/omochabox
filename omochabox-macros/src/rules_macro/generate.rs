//! Generates `Command` and the rule set type `Rules` (an implementation of `RuleSet`).

use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::ext::IdentExt;
use syn::{Ident, Type};

use super::{Hook, Hooks, Rule};

/// All the generated code.
pub(super) fn generate(
    krate: &syn::Path,
    state_ty: &Type,
    ret_ty: &Type,
    traced_ty: Option<&Type>,
    commands: &[&Rule],
    on_step: &[(u32, &Rule)],
    hooks: &Hooks,
) -> TokenStream2 {
    let status_items = hooks.status.as_ref().map(|hook| {
        let func = &hook.name;
        quote! {
            const HAS_STATUS: bool = true;
            fn status(state: &#state_ty) -> #krate::rule::Status {
                self::#func(state)
            }
        }
    });
    let clock_items = hooks.clock.as_ref().map(|hook| {
        let func = &hook.name;
        quote! {
            const HAS_CLOCK: bool = true;
            fn clock(state: &#state_ty) -> ::std::option::Option<u64> {
                self::#func(state)
            }
        }
    });
    // `#[rule(guard)]` があれば、全部のコマンドの前に呼ぶ。Some ならそのイベント1つで、状態は変えない
    let guard_check = hooks.guard.as_ref().map(|hook| {
        let func = &hook.name;
        quote! {
            if let ::std::option::Option::Some(__omo_event) = self::#func(&__omo_state, &command) {
                return <#ret_ty>::only_event(__omo_state, __omo_event);
            }
        }
    });
    let variants: Vec<Ident> = commands
        .iter()
        .map(|r| camel(&r.script_name, r.name.span()))
        .collect();
    let command_enum = command_enum(commands, &variants);
    let spec_entries = spec_entries(krate, commands);
    let handle_arms = handle_arms(commands, &variants, false);
    // 診断値: `Traced` を返すコマンドがあれば、その診断値の型と `handle_traced` を生成する
    let (diag_ty, traced_items) = traced_items(
        krate, state_ty, ret_ty, traced_ty, commands, &variants, hooks,
    );
    let parse_arms = parse_arms(krate, commands, &variants);
    let format_body = format_body(krate, commands, &variants);
    let (guarded_fns, on_step_entries) =
        on_step_entries(krate, state_ty, ret_ty, on_step, hooks.step_when.as_ref());

    quote! {
        #( #guarded_fns )*

        #command_enum

        /// The rule set of this module. Both your code and the outside use it through `RuleSet`
        /// (`Rules::handle` / `Rules::COMMANDS` / `Rules::ON_STEP` / `Rules::parse_command` / `Rules::format_command`).
        pub struct Rules;

        impl #krate::rule::RuleSet for Rules {
            type State = #state_ty;
            type Event = <#ret_ty as #krate::rule::OutcomeParts>::Event;
            type Command = Command;
            type Diag = #diag_ty;
            const COMMANDS: &'static [#krate::rule::CommandSpec] = &[ #( #spec_entries ),* ];
            const ON_STEP: &'static [#krate::rule::StepRule<#state_ty, #ret_ty>] =
                &[ #( #on_step_entries ),* ];
            fn handle(__omo_state: #state_ty, command: Command) -> #ret_ty {
                #guard_check
                match command {
                    #( #handle_arms ),*
                }
            }
            fn command_name(command: &Command) -> &'static str {
                command.name()
            }
            fn parse_command(
                name: &str,
                args: &[&str],
            ) -> Result<Command, #krate::rule::ParseCommandError> {
                match name {
                    #( #parse_arms )*
                    other => Err(#krate::rule::ParseCommandError::UnknownCommand(other.to_string())),
                }
            }
            fn format_command(command: &Command) -> ::std::string::String {
                #format_body
            }
            #status_items
            #clock_items
            #traced_items
        }
    }
}

/// The diagnostic type (`RuleSet::Diag`), and `handle_traced` when a command returns `Traced`.
fn traced_items(
    krate: &syn::Path,
    state_ty: &Type,
    ret_ty: &Type,
    traced_ty: Option<&Type>,
    commands: &[&Rule],
    variants: &[Ident],
    hooks: &Hooks,
) -> (TokenStream2, Option<TokenStream2>) {
    let Some(t) = traced_ty else {
        return (quote!(()), None);
    };
    let diag_ty = quote!(<#t as #krate::rule::TracedParts>::Diag);
    let traced_arms = handle_arms_traced(commands, variants);
    let guard_traced = hooks.guard.as_ref().map(|hook| {
        let func = &hook.name;
        quote! {
            if let ::std::option::Option::Some(__omo_event) = self::#func(&__omo_state, &command) {
                return #krate::rule::Traced::from(<#ret_ty>::only_event(__omo_state, __omo_event));
            }
        }
    });
    let items = quote! {
        fn handle_traced(
            __omo_state: #state_ty,
            command: Command,
        ) -> #krate::rule::Traced<#state_ty, <#ret_ty as #krate::rule::OutcomeParts>::Event, #diag_ty> {
            #guard_traced
            match command {
                #( #traced_arms ),*
            }
        }
    };
    (diag_ty, Some(items))
}

/// The `Command` enum and `Command::name`, which returns the command name.
fn command_enum(commands: &[&Rule], variants: &[Ident]) -> TokenStream2 {
    let name_strs: Vec<String> = commands.iter().map(|r| r.script_name.clone()).collect();
    let field_defs: Vec<TokenStream2> = commands
        .iter()
        .map(|r| {
            // 引数のないコマンドはユニットの列挙子(`Command::Wave`)
            if r.params.is_empty() {
                return quote!();
            }
            let fields = r.params.iter().map(|(n, t)| quote!(#n: #t));
            quote!({ #(#fields),* })
        })
        .collect();
    quote! {
        /// The actions that can be issued from outside (generated from `#[rule(command)]`).
        #[derive(Clone, PartialEq, Debug)]
        pub enum Command {
            #( #variants #field_defs ),*
        }

        impl Command {
            /// The command name (the rule function name).
            pub fn name(&self) -> &'static str {
                #[allow(unreachable_code)]
                match *self {
                    #( Command::#variants { .. } => #name_strs ),*
                }
            }
        }
    }
}

/// The entries of `Rules::COMMANDS`.
fn spec_entries(krate: &syn::Path, commands: &[&Rule]) -> Vec<TokenStream2> {
    commands
        .iter()
        .map(|r| {
            let name = r.script_name.clone();
            let params = r.params.iter().map(|(n, _)| n.unraw().to_string());
            let types = r.params.iter().map(|(_, ty)| type_text(&quote!(#ty).to_string()));
            let staging = r.staging;
            quote!(#krate::rule::CommandSpec { name: #name, params: &[#(#params),*], types: &[#(#types),*], staging: #staging })
        })
        .collect()
}

/// Formats the tokens of a type readably. It only removes the spaces around symbols (`Option < u32 >` →
/// `Option<u32>`, `[u8 ; 3]` → `[u8;3]`) and keeps the ones between words (as in `dyn Trait`).
fn type_text(tokens: &str) -> String {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let chars: Vec<char> = tokens.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c == ' ' {
            let before = i.checked_sub(1).map(|j| chars[j]);
            let after = chars.get(i + 1).copied();
            if before.is_some_and(word) && after.is_some_and(word) {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The dispatch of `Rules::handle`. For commands returning `Traced` it takes only the result. If `traced` is true it
/// does the opposite, wrapping commands that return `Outcome` with the default diagnostic value, for `handle_traced`.
fn handle_arms(commands: &[&Rule], variants: &[Ident], traced: bool) -> Vec<TokenStream2> {
    commands
        .iter()
        .zip(variants)
        .map(|(r, variant)| {
            let func = &r.name;
            let names: Vec<&Ident> = r.params.iter().map(|(n, _)| n).collect();
            // 引数名が関数名や `state` と同じでも壊れないよう、関数はパスで呼び、状態は内部名で受ける。
            let call = if names.is_empty() {
                quote!(self::#func(__omo_state))
            } else {
                quote!(self::#func(__omo_state, #(#names),*))
            };
            let call = match (traced, r.traced) {
                (false, true) => quote!(#call.outcome),
                (true, false) => quote!(::std::convert::From::from(#call)),
                _ => call,
            };
            if names.is_empty() {
                return quote!(Command::#variant => #call);
            }
            quote!(Command::#variant { #(#names),* } => #call)
        })
        .collect()
}

/// The dispatch of `Rules::handle_traced`.
fn handle_arms_traced(commands: &[&Rule], variants: &[Ident]) -> Vec<TokenStream2> {
    handle_arms(commands, variants, true)
}

/// How `Rules::parse_command` reads each command.
fn parse_arms(krate: &syn::Path, commands: &[&Rule], variants: &[Ident]) -> Vec<TokenStream2> {
    commands
        .iter()
        .zip(variants)
        .map(|(r, variant)| {
            let name = r.script_name.clone();
            let count = r.params.len();
            let fields: Vec<TokenStream2> = r
                .params
                .iter()
                .enumerate()
                .map(|(i, (n, _))| {
                    let param = n.unraw().to_string();
                    let index = syn::Index::from(i);
                    quote!(#n: #krate::rule::parse_arg(#name, #param, args[#index])?)
                })
                .collect();
            let construct = if fields.is_empty() {
                quote!()
            } else {
                quote!({ #(#fields),* })
            };
            quote! {
                #name => {
                    if args.len() != #count {
                        return Err(#krate::rule::ParseCommandError::WrongArgCount {
                            command: #name,
                            expected: #count,
                            got: args.len(),
                        });
                    }
                    Ok(Command::#variant #construct)
                }
            }
        })
        .collect()
}

/// The body of `Rules::format_command`.
fn format_body(krate: &syn::Path, commands: &[&Rule], variants: &[Ident]) -> TokenStream2 {
    // コマンドが1つもないルール集合(on_step だけ)では Command は空の enum になる。
    if commands.is_empty() {
        return quote!(match *command {});
    }
    let format_arms = commands.iter().zip(variants).map(|(r, variant)| {
        let name = r.script_name.clone();
        let names: Vec<&Ident> = r.params.iter().map(|(n, _)| n).collect();
        let pattern = if names.is_empty() {
            quote!()
        } else {
            quote!({ #(#names),* })
        };
        quote! {
            Command::#variant #pattern => {
                let mut __omo_line = ::std::string::String::from(#name);
                #( __omo_line.push(' '); __omo_line.push_str(&#krate::rule::quote_arg(&::std::string::ToString::to_string(#names))); )*
                __omo_line
            }
        }
    });
    quote!(match command { #( #format_arms ),* })
}

/// The entries of `Rules::ON_STEP`, and the functions wrapped with `step_when`.
///
/// With `step_when`, each on_step rule without `always` is wrapped in a function that does nothing while the
/// condition is false. The wrapper is the `apply` of ON_STEP, so it behaves the same from anywhere (Fuzz, scripts,
/// Lookahead).
fn on_step_entries(
    krate: &syn::Path,
    state_ty: &Type,
    ret_ty: &Type,
    on_step: &[(u32, &Rule)],
    step_when: Option<&Hook>,
) -> (Vec<TokenStream2>, Vec<TokenStream2>) {
    let mut guarded_fns: Vec<TokenStream2> = Vec::new();
    let entries = on_step
        .iter()
        .map(|(order, r)| {
            let name = r.name.unraw().to_string();
            let func = &r.name;
            let apply = match step_when {
                Some(hook) if !r.always => {
                    let guard = &hook.name;
                    let wrapper = format_ident!("__omochabox_step_when_{}", r.name.unraw());
                    guarded_fns.push(quote! {
                        #[doc(hidden)]
                        #[allow(non_snake_case)]
                        fn #wrapper(state: #state_ty) -> #ret_ty {
                            if self::#guard(&state) {
                                self::#func(state)
                            } else {
                                <#ret_ty>::unchanged(state)
                            }
                        }
                    });
                    quote!(self::#wrapper)
                }
                _ => quote!(self::#func),
            };
            quote!(#krate::rule::StepRule { name: #name, order: #order, apply: #apply })
        })
        .collect();
    (guarded_fns, entries)
}

/// snake_case → UpperCamelCase
fn camel(name: &str, span: proc_macro2::Span) -> Ident {
    let text: String = name
        .split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect();
    format_ident!("{}", text, span = span)
}
