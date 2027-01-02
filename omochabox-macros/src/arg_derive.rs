//! Expansion of `#[derive(Arg)]`: enums (read and written by name) and prefixed numbers.

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::{Error, Ident, Result};

/// The entry point of `#[derive(Arg)]`. Accepts only an enum or a tuple struct with one integer.
pub(crate) fn expand(input: syn::DeriveInput) -> Result<TokenStream2> {
    match &input.data {
        syn::Data::Enum(data) => expand_enum(&input, data),
        syn::Data::Struct(data) => expand_number(&input, data),
        syn::Data::Union(_) => Err(Error::new(
            input.ident.span(),
            "#[derive(Arg)] only works on an enum or a tuple struct with one integer",
        )),
    }
}

// ---- 列挙 ----

/// The script names of the variants, and the aliases accepted only when reading.
struct Names {
    /// (name, unit variant), in declaration order
    names: Vec<(String, Ident)>,
    /// (variant, alias)
    aliases: Vec<(Ident, String)>,
    /// Variants that wrap one value (`Seat(Seat)`) and the inner type, whose FromStr / Display do the reading and writing
    wrapped: Vec<(Ident, syn::Type)>,
}

fn expand_enum(input: &syn::DeriveInput, data: &syn::DataEnum) -> Result<TokenStream2> {
    let ty = &input.ident;
    if !input.generics.params.is_empty() {
        return Err(Error::new(
            input.generics.span(),
            "an enum with #[derive(Arg)] cannot have generics",
        ));
    }
    if data.variants.is_empty() {
        return Err(Error::new(
            input.ident.span(),
            "an enum with #[derive(Arg)] needs at least one variant",
        ));
    }
    let (krate, what) = enum_attrs(input)?;
    let all = variant_names(data)?;
    check_aliases(&all.names, &all.aliases)?;
    if !all.wrapped.is_empty() {
        return Ok(wrapped_enum(ty, &krate, &what, &all));
    }
    let Names { names, aliases, .. } = all;

    let variants: Vec<&Ident> = names.iter().map(|(_, v)| v).collect();
    let name_strs: Vec<&String> = names.iter().map(|(n, _)| n).collect();
    let alias_strs: Vec<&String> = aliases.iter().map(|(_, a)| a).collect();
    let alias_variants: Vec<&Ident> = aliases.iter().map(|(v, _)| v).collect();

    Ok(quote! {
        impl #krate::rule::Arg for #ty {
            const ALL: &'static [#ty] = &[ #( #ty::#variants ),* ];

            fn arg_name(&self) -> &'static str {
                match self {
                    #( #ty::#variants => #name_strs ),*
                }
            }
        }

        // Debug も台本の名前にする(jsonl の値・`show`・状態ハッシュで台本と同じ語が出るように)
        impl ::std::fmt::Debug for #ty {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(#krate::rule::Arg::arg_name(self))
            }
        }

        impl ::std::fmt::Display for #ty {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(#krate::rule::Arg::arg_name(self))
            }
        }

        impl ::std::str::FromStr for #ty {
            type Err = #krate::rule::ParseKeyError;
            fn from_str(s: &str) -> ::std::result::Result<Self, Self::Err> {
                match s {
                    #( #name_strs => ::std::result::Result::Ok(#ty::#variants), )*
                    #( #alias_strs => ::std::result::Result::Ok(#ty::#alias_variants), )*
                    _ => ::std::result::Result::Err(#krate::rule::ParseKeyError {
                        what: #what,
                        input: ::std::string::ToString::to_string(s),
                    }),
                }
            }
        }
    })
}

/// `#[arg(what = "…", crate = …)]` on an enum. The defaults are the type name and `::omochabox`.
fn enum_attrs(input: &syn::DeriveInput) -> Result<(syn::Path, String)> {
    let mut krate: syn::Path = syn::parse_quote!(::omochabox);
    let mut what = input.ident.unraw().to_string();
    for attr in input.attrs.iter().filter(|a| a.path().is_ident("arg")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("what") {
                let value: syn::LitStr = meta.value()?.parse()?;
                what = value.value();
                Ok(())
            } else if meta.path.is_ident("crate") {
                krate = meta.value()?.parse()?;
                Ok(())
            } else if meta.path.is_ident("prefix") {
                Err(meta.error("prefix is for numbers (a tuple struct with one integer)"))
            } else {
                Err(meta.error("unknown option; an enum accepts what = \"…\" / crate = <path>"))
            }
        })?;
    }
    Ok((krate, what))
}

/// The name of each variant (snake_case by default, changed with `#[arg(name = "…")]`) and its aliases (`alias`).
/// Duplicate names are errors.
fn variant_names(data: &syn::DataEnum) -> Result<Names> {
    let mut names: Vec<(String, Ident)> = Vec::new();
    let mut aliases: Vec<(Ident, String)> = Vec::new();
    let mut wrapped: Vec<(Ident, syn::Type)> = Vec::new();
    for variant in &data.variants {
        match &variant.fields {
            syn::Fields::Unit => {}
            syn::Fields::Unnamed(f) if f.unnamed.len() == 1 => {
                if let Some(attr) = variant.attrs.iter().find(|a| a.path().is_ident("arg")) {
                    return Err(Error::new(
                        attr.span(),
                        "a variant that wraps a value cannot have name / alias (it is read and written as its inner type)",
                    ));
                }
                wrapped.push((variant.ident.clone(), f.unnamed[0].ty.clone()));
                continue;
            }
            _ => {
                return Err(Error::new(
                    variant.span(),
                    "variants for #[derive(Arg)] must be unit variants or wrap exactly one value (`Seat(Seat)`)",
                ))
            }
        }
        let mut name = snake(&variant.ident.unraw().to_string());
        for attr in variant.attrs.iter().filter(|a| a.path().is_ident("arg")) {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("name") {
                    let value: syn::LitStr = meta.value()?.parse()?;
                    name = check_arg_name(&value)?;
                    Ok(())
                } else if meta.path.is_ident("alias") {
                    let value: syn::LitStr = meta.value()?.parse()?;
                    aliases.push((variant.ident.clone(), check_arg_name(&value)?));
                    Ok(())
                } else {
                    Err(meta
                        .error("unknown option; a variant accepts name = \"…\" / alias = \"…\""))
                }
            })?;
        }
        if let Some((_, first)) = names.iter().find(|(n, _)| *n == name) {
            return Err(Error::new(
                variant.ident.span(),
                format!("the name `{name}` is already used by `{first}`"),
            ));
        }
        names.push((name, variant.ident.clone()));
    }
    Ok(Names {
        names,
        aliases,
        wrapped,
    })
}

/// Reading and writing for an enum with wrapping variants. Its values cannot all be listed, so `omochabox::Arg`
/// (`ALL`) is not implemented.
fn wrapped_enum(ty: &Ident, krate: &syn::Path, what: &str, all: &Names) -> TokenStream2 {
    let variants: Vec<&Ident> = all.names.iter().map(|(_, v)| v).collect();
    let name_strs: Vec<&String> = all.names.iter().map(|(n, _)| n).collect();
    let alias_strs: Vec<&String> = all.aliases.iter().map(|(_, a)| a).collect();
    let alias_variants: Vec<&Ident> = all.aliases.iter().map(|(v, _)| v).collect();
    let w_vars: Vec<&Ident> = all.wrapped.iter().map(|(v, _)| v).collect();
    let w_tys: Vec<&syn::Type> = all.wrapped.iter().map(|(_, t)| t).collect();
    quote! {
        impl ::std::fmt::Display for #ty {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                match self {
                    #( #ty::#variants => f.write_str(#name_strs), )*
                    #( #ty::#w_vars(inner) => ::std::fmt::Display::fmt(inner, f), )*
                }
            }
        }

        // Debug も台本の表記にする
        impl ::std::fmt::Debug for #ty {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                ::std::fmt::Display::fmt(self, f)
            }
        }

        impl ::std::str::FromStr for #ty {
            type Err = #krate::rule::ParseKeyError;
            /// Tries the names and aliases of the variants first, then the wrapping variants in declaration order
            fn from_str(s: &str) -> ::std::result::Result<Self, Self::Err> {
                match s {
                    #( #name_strs => return ::std::result::Result::Ok(#ty::#variants), )*
                    #( #alias_strs => return ::std::result::Result::Ok(#ty::#alias_variants), )*
                    _ => {}
                }
                #(
                    if let ::std::result::Result::Ok(inner) = s.parse::<#w_tys>() {
                        return ::std::result::Result::Ok(#ty::#w_vars(inner));
                    }
                )*
                ::std::result::Result::Err(#krate::rule::ParseKeyError {
                    what: #what,
                    input: ::std::string::ToString::to_string(s),
                })
            }
        }
    }
}

/// Checks that no alias clashes with the name of another variant or another alias.
fn check_aliases(names: &[(String, Ident)], aliases: &[(Ident, String)]) -> Result<()> {
    for (variant, alias) in aliases {
        let clash = names
            .iter()
            .map(|(n, v)| (n, v))
            .chain(
                aliases
                    .iter()
                    .filter(|(v, a)| !(v == variant && a == alias))
                    .map(|(v, a)| (a, v)),
            )
            .find(|(n, _)| *n == alias);
        if let Some((_, other)) = clash {
            return Err(Error::new(
                variant.span(),
                format!("the alias `{alias}` is already used by `{other}`"),
            ));
        }
    }
    Ok(())
}

// ---- 番号 ----

/// `#[arg(...)]` on a number.
struct NumberAttrs {
    krate: syn::Path,
    what: String,
    prefix: String,
    /// Written number = internal value + offset (for example, seat `p1` is 0 internally)
    offset: u64,
    /// The range of the written number, inclusive. min defaults to offset
    min: u64,
    max: Option<syn::Expr>,
}

/// Reading and writing for a number (a tuple struct with one integer and `#[arg(prefix = "u")]`).
fn expand_number(input: &syn::DeriveInput, data: &syn::DataStruct) -> Result<TokenStream2> {
    let ty = &input.ident;
    if !input.generics.params.is_empty() {
        return Err(Error::new(
            input.generics.span(),
            "a number with #[derive(Arg)] cannot have generics",
        ));
    }
    let syn::Fields::Unnamed(fields) = &data.fields else {
        return Err(Error::new(
            ty.span(),
            "a struct with #[derive(Arg)] must be a tuple struct with one integer (`struct UnitId(u32);`)",
        ));
    };
    if fields.unnamed.len() != 1 {
        return Err(Error::new(
            fields.span(),
            "a number with #[derive(Arg)] must hold exactly one value",
        ));
    }
    let inner = &fields.unnamed[0].ty;
    let NumberAttrs {
        krate,
        what,
        prefix,
        offset,
        min,
        max,
    } = number_attrs(input)?;
    let out_of_range = out_of_range(min, max.as_ref());
    Ok(quote! {
        impl ::std::fmt::Display for #ty {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                ::std::write!(f, "{}{}", #prefix, self.0 as u64 + #offset)
            }
        }

        // Debug も台本の表記(`u3`)にする
        impl ::std::fmt::Debug for #ty {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                ::std::fmt::Display::fmt(self, f)
            }
        }

        impl ::std::str::FromStr for #ty {
            type Err = #krate::rule::ParseKeyError;
            /// Reads `u3` or `3` (no sign, spaces or leading zeros, and nothing outside the range)
            fn from_str(s: &str) -> ::std::result::Result<Self, Self::Err> {
                let digits = s.strip_prefix(#prefix).unwrap_or(s);
                let error = || #krate::rule::ParseKeyError {
                    what: #what,
                    input: ::std::string::ToString::to_string(s),
                };
                if digits.is_empty()
                    || !digits.bytes().all(|b| b.is_ascii_digit())
                    || (digits.len() > 1 && digits.starts_with('0'))
                {
                    return ::std::result::Result::Err(error());
                }
                let n: u64 = digits.parse().map_err(|_| error())?;
                if #out_of_range {
                    return ::std::result::Result::Err(error());
                }
                <#inner as ::std::convert::TryFrom<u64>>::try_from(n - #offset)
                    .map(#ty)
                    .map_err(|_| error())
            }
        }
    })
}

/// Reads `#[arg(prefix = "…", offset = N, min = N, max = expr, what = "…", crate = …)]` on a number.
fn number_attrs(input: &syn::DeriveInput) -> Result<NumberAttrs> {
    let ty = &input.ident;
    let mut krate: syn::Path = syn::parse_quote!(::omochabox);
    let mut what = ty.unraw().to_string();
    let mut prefix: Option<String> = None;
    let mut offset: u64 = 0;
    let mut min: Option<u64> = None;
    let mut max: Option<syn::Expr> = None;
    for attr in input.attrs.iter().filter(|a| a.path().is_ident("arg")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("what") {
                let value: syn::LitStr = meta.value()?.parse()?;
                what = value.value();
            } else if meta.path.is_ident("crate") {
                krate = meta.value()?.parse()?;
            } else if meta.path.is_ident("prefix") {
                let value: syn::LitStr = meta.value()?.parse()?;
                let text = value.value();
                if text.is_empty() || !text.chars().all(|c| c.is_ascii_alphabetic()) {
                    return Err(Error::new(
                        value.span(),
                        "prefix must be a non-empty string of ASCII letters (so that it can be told from the digits)",
                    ));
                }
                prefix = Some(text);
            } else if meta.path.is_ident("offset") {
                let value: syn::LitInt = meta.value()?.parse()?;
                offset = value.base10_parse()?;
            } else if meta.path.is_ident("min") {
                let value: syn::LitInt = meta.value()?.parse()?;
                min = Some(value.base10_parse()?);
            } else if meta.path.is_ident("max") {
                max = Some(meta.value()?.parse()?);
            } else {
                return Err(meta.error(
                    "unknown option; a number accepts prefix = \"…\" / offset = N / min = N / max = <expr> / what = \"…\" / crate = <path>",
                ));
            }
            Ok(())
        })?;
    }
    let Some(prefix) = prefix else {
        return Err(Error::new(
            ty.span(),
            "a number with #[derive(Arg)] needs #[arg(prefix = \"…\")] (for example, prefix = \"u\" for u3)",
        ));
    };
    let min = min.unwrap_or(offset);
    if min < offset {
        return Err(Error::new(
            ty.span(),
            "min must be at least offset (the written number is the internal value + offset)",
        ));
    }
    Ok(NumberAttrs {
        krate,
        what,
        prefix,
        offset,
        min,
        max,
    })
}

/// The expression that checks whether the written number `n` is out of range (no lower bound when min is 0, because
/// that comparison would always be false).
fn out_of_range(min: u64, max: Option<&syn::Expr>) -> TokenStream2 {
    let mut range_checks = Vec::new();
    if min > 0 {
        range_checks.push(quote! { n < #min });
    }
    if let Some(max) = max {
        range_checks.push(quote! { n > (#max) as u64 });
    }
    if range_checks.is_empty() {
        quote! { false }
    } else {
        quote! { #( #range_checks )||* }
    }
}

/// Checks `#[arg(name = "…")]`: only names that can be written as one unquoted word in a script.
fn check_arg_name(lit: &syn::LitStr) -> Result<String> {
    let text = lit.value();
    let ok = !text.is_empty()
        && text
            .chars()
            .all(|c| !c.is_whitespace() && !matches!(c, '"' | '\\' | '#'));
    if ok {
        Ok(text)
    } else {
        Err(Error::new(
            lit.span(),
            "name must be non-empty and contain no whitespace, \", \\ or #",
        ))
    }
}

/// UpperCamelCase → snake_case
fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}
