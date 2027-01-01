//! ルール関数のシグネチャの検証。

use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::{Error, FnArg, ItemFn, Pat, Result, ReturnType, Type};

use super::attr::RuleAttr;
use super::{Hook, Kind, Rule};

/// シグネチャの検証。
pub(super) fn analyze(attr: RuleAttr, func: &ItemFn) -> Result<Rule> {
    let RuleAttr {
        kind,
        script_name,
        staging,
        always,
    } = attr;
    let sig = &func.sig;
    if !sig.generics.params.is_empty() {
        return Err(Error::new(
            sig.generics.span(),
            "ルール関数にジェネリクスは使えません",
        ));
    }
    if sig.asyncness.is_some() || sig.unsafety.is_some() {
        return Err(Error::new(
            sig.span(),
            "ルール関数は async / unsafe にできません",
        ));
    }

    let ret_ty =
        match &sig.output {
            ReturnType::Type(_, ty) if last_segment_is(ty, "Outcome") => (**ty).clone(),
            ReturnType::Type(_, ty) if last_segment_is(ty, "Traced") => (**ty).clone(),
            ReturnType::Type(_, ty) => return Err(Error::new(
                ty.span(),
                "ルール関数の戻り値は `Outcome` にしてください(診断値を返すコマンドは `Traced`)",
            )),
            ReturnType::Default => return Err(Error::new(
                sig.span(),
                "ルール関数の戻り値は `Outcome` にしてください(診断値を返すコマンドは `Traced`)",
            )),
        };
    let traced = last_segment_is(&ret_ty, "Traced");
    if traced && !matches!(kind, Kind::Command) {
        return Err(Error::new(
            ret_ty.span(),
            "`Traced`(診断値つきの結果)を返せるのはコマンドだけです。on_step は `Outcome` を返してください",
        ));
    }

    let mut inputs = sig.inputs.iter();
    let state_ty = match inputs.next() {
        Some(FnArg::Typed(arg)) => {
            if matches!(*arg.ty, Type::Reference(_)) {
                return Err(Error::new(
                    arg.ty.span(),
                    "状態は参照ではなく値で受け取ってください(ルールは純粋関数です)",
                ));
            }
            (*arg.ty).clone()
        }
        Some(FnArg::Receiver(receiver)) => {
            return Err(Error::new(
                receiver.span(),
                "self は使えません。先頭の引数は状態(state: 型)です",
            ))
        }
        None => {
            return Err(Error::new(
                sig.span(),
                "先頭の引数に状態(state: 型)が必要です",
            ));
        }
    };

    let mut params = Vec::new();
    for input in inputs {
        let FnArg::Typed(arg) = input else {
            return Err(Error::new(input.span(), "self は使えません"));
        };
        let Pat::Ident(pat) = &*arg.pat else {
            return Err(Error::new(
                arg.pat.span(),
                "引数は `名前: 型` の形にしてください",
            ));
        };
        if matches!(*arg.ty, Type::Reference(_)) {
            return Err(Error::new(
                arg.ty.span(),
                "コマンドの引数は参照ではなく値の型にしてください",
            ));
        }
        params.push((pat.ident.clone(), (*arg.ty).clone()));
    }

    if matches!(kind, Kind::OnStep(_)) && !params.is_empty() {
        return Err(Error::new(
            sig.inputs.span(),
            "on_step ルールの引数は状態だけにしてください(追加の引数はコマンドにします)",
        ));
    }

    Ok(Rule {
        kind,
        name: sig.ident.clone(),
        script_name: script_name.unwrap_or_else(|| sig.ident.unraw().to_string()),
        params,
        staging,
        always,
        traced,
        state_ty,
        ret_ty,
    })
}

/// `#[rule(status)]` / `#[rule(clock)]` のシグネチャの検証: 状態を参照で1つだけ受け取る。
/// 戻り値の型(`Status` / `Option<u64>`)は生成したコードで型検査される。
pub(super) fn analyze_hook(func: &ItemFn) -> Result<Hook> {
    let sig = &func.sig;
    if !sig.generics.params.is_empty() || sig.asyncness.is_some() || sig.unsafety.is_some() {
        return Err(Error::new(
            sig.span(),
            "status / clock / step_when の関数にジェネリクス・async・unsafe は使えません",
        ));
    }
    let mut inputs = sig.inputs.iter();
    let state_ty =
        match (inputs.next(), inputs.next()) {
            (Some(FnArg::Typed(arg)), None) => {
                match &*arg.ty {
                    Type::Reference(r) if r.mutability.is_none() => (*r.elem).clone(),
                    other => return Err(Error::new(
                        other.span(),
                        "status / clock / step_when は状態を参照で受け取ってください(state: &型)",
                    )),
                }
            }
            _ => return Err(Error::new(
                sig.inputs.span(),
                "status / clock / step_when の引数は状態の参照1つだけにしてください(state: &型)",
            )),
        };
    Ok(Hook {
        name: sig.ident.clone(),
        state_ty,
    })
}

/// 型のパスの最後が `name`(`Outcome` / `Traced`。別名でもよい)か。
fn last_segment_is(ty: &Type, name: &str) -> bool {
    matches!(ty, Type::Path(path)
        if path.qself.is_none()
            && path.path.segments.last().is_some_and(|s| s.ident == name))
}

/// `#[rule(guard)]` のシグネチャの検証: 状態の参照とコマンドの参照の2つを受け取る(`fn(&State, &Command) -> Option<Event>`)。
/// コマンドの型・戻り値の型は生成したコードで型検査される。
pub(super) fn analyze_guard(func: &ItemFn) -> Result<Hook> {
    let sig = &func.sig;
    if !sig.generics.params.is_empty() || sig.asyncness.is_some() || sig.unsafety.is_some() {
        return Err(Error::new(
            sig.span(),
            "guard の関数にジェネリクス・async・unsafe は使えません",
        ));
    }
    let shared_ref = |arg: Option<&FnArg>| match arg {
        Some(FnArg::Typed(arg)) => match &*arg.ty {
            Type::Reference(r) if r.mutability.is_none() => Some((*r.elem).clone()),
            _ => None,
        },
        _ => None,
    };
    let mut inputs = sig.inputs.iter();
    let (state, command, rest) = (inputs.next(), inputs.next(), inputs.next());
    match (shared_ref(state), shared_ref(command), rest) {
        (Some(state_ty), Some(_), None) => Ok(Hook {
            name: sig.ident.clone(),
            state_ty,
        }),
        _ => Err(Error::new(
            sig.inputs.span(),
            "guard は状態とコマンドを参照で受け取ってください(state: &型, command: &Command)",
        )),
    }
}
