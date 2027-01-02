//! Checks the signatures of rule functions.

use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::{Error, FnArg, ItemFn, Pat, Result, ReturnType, Type};

use super::attr::RuleAttr;
use super::{Hook, Kind, Rule};

/// Checks a signature.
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
            "a rule function cannot have generics",
        ));
    }
    if sig.asyncness.is_some() || sig.unsafety.is_some() {
        return Err(Error::new(
            sig.span(),
            "a rule function cannot be async or unsafe",
        ));
    }

    let ret_ty =
        match &sig.output {
            ReturnType::Type(_, ty) if last_segment_is(ty, "Outcome") => (**ty).clone(),
            ReturnType::Type(_, ty) if last_segment_is(ty, "Traced") => (**ty).clone(),
            ReturnType::Type(_, ty) => return Err(Error::new(
                ty.span(),
                "a rule function must return `Outcome` (or `Traced`, for a command with a diagnostic value)",
            )),
            ReturnType::Default => return Err(Error::new(
                sig.span(),
                "a rule function must return `Outcome` (or `Traced`, for a command with a diagnostic value)",
            )),
        };
    let traced = last_segment_is(&ret_ty, "Traced");
    if traced && !matches!(kind, Kind::Command) {
        return Err(Error::new(
            ret_ty.span(),
            "only commands can return `Traced` (a result with a diagnostic value); return `Outcome` from on_step",
        ));
    }

    let mut inputs = sig.inputs.iter();
    let state_ty = match inputs.next() {
        Some(FnArg::Typed(arg)) => {
            if matches!(*arg.ty, Type::Reference(_)) {
                return Err(Error::new(
                    arg.ty.span(),
                    "take the state by value, not by reference (rules are pure functions)",
                ));
            }
            (*arg.ty).clone()
        }
        Some(FnArg::Receiver(receiver)) => {
            return Err(Error::new(
                receiver.span(),
                "self is not allowed; the first argument is the state (state: Type)",
            ))
        }
        None => {
            return Err(Error::new(
                sig.span(),
                "the first argument must be the state (state: Type)",
            ));
        }
    };

    let mut params = Vec::new();
    for input in inputs {
        let FnArg::Typed(arg) = input else {
            return Err(Error::new(input.span(), "self is not allowed"));
        };
        let Pat::Ident(pat) = &*arg.pat else {
            return Err(Error::new(
                arg.pat.span(),
                "write each argument as `name: Type`",
            ));
        };
        if matches!(*arg.ty, Type::Reference(_)) {
            return Err(Error::new(
                arg.ty.span(),
                "command arguments must be value types, not references",
            ));
        }
        params.push((pat.ident.clone(), (*arg.ty).clone()));
    }

    if matches!(kind, Kind::OnStep(_)) && !params.is_empty() {
        return Err(Error::new(
            sig.inputs.span(),
            "an on_step rule takes only the state (make it a command to take more arguments)",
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

/// Checks the signature of `#[rule(status)]` / `#[rule(clock)]`: it takes only the state, by reference.
/// The return type (`Status` / `Option<u64>`) is type-checked in the generated code.
pub(super) fn analyze_hook(func: &ItemFn) -> Result<Hook> {
    let sig = &func.sig;
    if !sig.generics.params.is_empty() || sig.asyncness.is_some() || sig.unsafety.is_some() {
        return Err(Error::new(
            sig.span(),
            "a status / clock / step_when function cannot have generics or be async or unsafe",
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
                        "status / clock / step_when take the state by reference (state: &Type)",
                    )),
                }
            }
            _ => return Err(Error::new(
                sig.inputs.span(),
                "status / clock / step_when take exactly one argument, a reference to the state (state: &Type)",
            )),
        };
    Ok(Hook {
        name: sig.ident.clone(),
        state_ty,
    })
}

/// Whether the last segment of the type's path is `name` (`Outcome` / `Traced`; aliases are fine).
fn last_segment_is(ty: &Type, name: &str) -> bool {
    matches!(ty, Type::Path(path)
        if path.qself.is_none()
            && path.path.segments.last().is_some_and(|s| s.ident == name))
}

/// Checks the signature of `#[rule(guard)]`: it takes references to the state and the command
/// (`fn(&State, &Command) -> Option<Event>`). The command type and the return type are type-checked in the
/// generated code.
pub(super) fn analyze_guard(func: &ItemFn) -> Result<Hook> {
    let sig = &func.sig;
    if !sig.generics.params.is_empty() || sig.asyncness.is_some() || sig.unsafety.is_some() {
        return Err(Error::new(
            sig.span(),
            "a guard function cannot have generics or be async or unsafe",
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
            "guard takes the state and the command by reference (state: &Type, command: &Command)",
        )),
    }
}
