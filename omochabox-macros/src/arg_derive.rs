//! `#[derive(Arg)]` の展開。列挙(名前で読み書き)と、接頭辞つきの番号。

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::{Error, Ident, Result};

/// `#[derive(Arg)]` の入口。列挙か、整数を1つ持つタプル構造体だけを受け付ける。
pub(crate) fn expand(input: syn::DeriveInput) -> Result<TokenStream2> {
    match &input.data {
        syn::Data::Enum(data) => expand_enum(&input, data),
        syn::Data::Struct(data) => expand_number(&input, data),
        syn::Data::Union(_) => Err(Error::new(
            input.ident.span(),
            "#[derive(Arg)] は列挙(enum)か、整数を1つ持つタプル構造体にだけ使えます",
        )),
    }
}

// ---- 列挙 ----

/// 列挙子の台本の名前と、読むときだけ受け付ける別名。
struct Names {
    /// (名前, 単位の列挙子)。宣言順
    names: Vec<(String, Ident)>,
    /// (列挙子, 別名)
    aliases: Vec<(Ident, String)>,
    /// 値を1つ包む列挙子(`Seat(Seat)`)と中身の型。中身の型の FromStr / Display で読み書きする
    wrapped: Vec<(Ident, syn::Type)>,
}

fn expand_enum(input: &syn::DeriveInput, data: &syn::DataEnum) -> Result<TokenStream2> {
    let ty = &input.ident;
    if !input.generics.params.is_empty() {
        return Err(Error::new(
            input.generics.span(),
            "#[derive(Arg)] の列挙にジェネリクスは使えません",
        ));
    }
    if data.variants.is_empty() {
        return Err(Error::new(
            input.ident.span(),
            "#[derive(Arg)] の列挙には列挙子が1つ以上要ります",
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

/// 列挙に付けた `#[arg(what = "…", crate = …)]`。既定は型名と `::omochabox`。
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
                Err(meta.error("prefix は番号(整数を1つ持つタプル構造体)に使う指定です"))
            } else {
                Err(meta.error("未知の指定です。列挙に使えるのは what = \"…\" / crate = <パス>"))
            }
        })?;
    }
    Ok((krate, what))
}

/// 列挙子ごとの名前(既定は snake_case、`#[arg(name = "…")]` で変える)と別名(`alias`)。名前の重複はエラー。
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
                        "値を包む列挙子には name / alias を付けられません(中身の型の表記で読み書きします)",
                    ));
                }
                wrapped.push((variant.ident.clone(), f.unnamed[0].ty.clone()));
                continue;
            }
            _ => {
                return Err(Error::new(
                    variant.span(),
                    "#[derive(Arg)] の列挙子は、単位の列挙子か、値を1つ包む列挙子(`Seat(Seat)`)だけです",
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
                        .error("未知の指定です。列挙子に使えるのは name = \"…\" / alias = \"…\""))
                }
            })?;
        }
        if let Some((_, first)) = names.iter().find(|(n, _)| *n == name) {
            return Err(Error::new(
                variant.ident.span(),
                format!("名前 `{name}` が `{first}` と重複しています"),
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

/// 値を包む列挙子のある列挙の読み書き。全部の値を並べられないので、`omochabox::Arg`(`ALL`)は実装しない。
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
            /// 列挙子の名前・別名を先に見て、合わなければ値を包む列挙子を宣言の順に試す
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

/// 別名が、ほかの列挙子の名前やほかの別名とぶつからないこと。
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
                format!("別名 `{alias}` が `{other}` の名前と重複しています"),
            ));
        }
    }
    Ok(())
}

// ---- 番号 ----

/// 番号に付けた `#[arg(...)]`。
struct NumberAttrs {
    krate: syn::Path,
    what: String,
    prefix: String,
    /// 表記の番号 = 内部の値 + offset(席 `p1` を内部 0 で持つなど)
    offset: u64,
    /// 表記の番号の範囲(含む)。min の既定は offset
    min: u64,
    max: Option<syn::Expr>,
}

/// 番号(`#[arg(prefix = "u")]` の付いた、整数を1つ持つタプル構造体)の読み書き。
fn expand_number(input: &syn::DeriveInput, data: &syn::DataStruct) -> Result<TokenStream2> {
    let ty = &input.ident;
    if !input.generics.params.is_empty() {
        return Err(Error::new(
            input.generics.span(),
            "#[derive(Arg)] の番号にジェネリクスは使えません",
        ));
    }
    let syn::Fields::Unnamed(fields) = &data.fields else {
        return Err(Error::new(
            ty.span(),
            "#[derive(Arg)] の構造体は、整数を1つ持つタプル構造体(`struct UnitId(u32);`)にしてください",
        ));
    };
    if fields.unnamed.len() != 1 {
        return Err(Error::new(
            fields.span(),
            "#[derive(Arg)] の番号は値を1つだけ持ちます",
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
            /// `u3` か `3` から読む(符号・空白・先頭の 0 は受け付けない。範囲の外も読めない)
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

/// 番号に付けた `#[arg(prefix = "…", offset = N, min = N, max = 式, what = "…", crate = …)]` を読む。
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
                        "prefix は英字だけの空でない文字列にしてください(数字と区別できるように)",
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
                    "未知の指定です。番号に使えるのは prefix = \"…\" / offset = N / min = N / max = 式 / what = \"…\" / crate = <パス>",
                ));
            }
            Ok(())
        })?;
    }
    let Some(prefix) = prefix else {
        return Err(Error::new(
            ty.span(),
            "#[derive(Arg)] の番号には #[arg(prefix = \"…\")] が要ります(例: prefix = \"u\" で u3)",
        ));
    };
    let min = min.unwrap_or(offset);
    if min < offset {
        return Err(Error::new(
            ty.span(),
            "min は offset 以上にしてください(表記の番号は 内部の値 + offset)",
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

/// 表記の番号 `n` が範囲の外かを調べる式(min が 0 なら下限は書かない。比べても常に偽になるため)。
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

/// `#[arg(name = "…")]` の検査。台本の1語として引用符なしで書ける名前だけ許す。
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
            "name は空でなく、空白・\"・\\・# を含まない名前にしてください",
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
