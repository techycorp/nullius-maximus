//! nmax-macros: `#[nmax::claim]`, `#[nmax::stand_in]`, `#[nmax::perturbation]`,
//! `nmax::source!` and `nmax::assumption!`.
//! Use them through `nmax`, which re-exports them; the generated code
//! names `::nmax`.
//!
//! Each attribute keeps its function and adds, in the same module, a
//! `static` declaration (`__NMAX_CLAIM_<name>`, `__NMAX_STAND_IN_<name>`,
//! `__NMAX_PERTURBATION_<name>`) and a module of the function's name
//! re-exporting it as `CLAIM`, `STAND_IN` or `PERTURBATION`, and a stand-in or a
//! perturbation also as `WRONG_WORLD`, so `control` (`path::CLAIM`),
//! `faithful` (`path::STAND_IN`) and `fails_if` (`path::WRONG_WORLD`) are paths
//! the compiler resolves: a control naming a stand-in has no `CLAIM`, and a
//! perturbation in `faithful` has no `STAND_IN`; either fails to compile.
//! `depends_on` names `path::ASSUMPTION`, which `nmax::assumption!` writes;
//! a hand-written `ASSUMPTION` static also compiles, but isn't registered, so
//! it shows as no ignored test and the ratchet doesn't count it. A `version` is parsed here with `nmax_core::version`, so a refused
//! one is a compile error at its literal. The declaration checks (required
//! keys, empty texts, clause names, `needs`, `fails_if`) are
//! `nmax_core::declare`'s; this crate parses, calls them, and puts each
//! refusal at the span of the element it names.

use nmax_core::assumption::{self, Field};
use nmax_core::declare::{self, Decl, DeclareError, Place};
use nmax_core::quote::{Schemes, SourceError, check_sources};
use nmax_core::version;
use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as Tokens};
use quote::{format_ident, quote, quote_spanned};
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{FnArg, Ident, ItemFn, LitStr, Path, ReturnType, Token, Type, bracketed, parenthesized};

fn error(span: Span, msg: &str) -> TokenStream {
    syn::Error::new(span, msg).to_compile_error().into()
}

/// A declaration check's refusal, at `span`.
fn refusal(span: Span, e: &DeclareError) -> syn::Error {
    syn::Error::new(span, e.to_string())
}

/// A stand-in's attribute: its interface, and the assumptions it depends on.
struct StandInArgs {
    interface: Path,
    depends_on: Vec<Path>,
}

impl Parse for StandInArgs {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let interface: Path = input.parse()?;
        let mut depends_on = None;
        while !input.is_empty() {
            input.parse::<Token![,]>()?;
            if input.is_empty() {
                break;
            }
            let key: Ident = input.parse()?;
            input.parse::<Token![=]>()?;
            if key != "depends_on" {
                return Err(syn::Error::new(
                    key.span(),
                    "nmax::stand_in: unknown key; expected depends_on",
                ));
            }
            if depends_on.replace(path_list(input)?).is_some() {
                return Err(syn::Error::new(
                    key.span(),
                    "nmax::stand_in: `depends_on` given twice",
                ));
            }
        }
        Ok(Self {
            interface,
            depends_on: depends_on.unwrap_or_default(),
        })
    }
}

/// `#[nmax::stand_in(INTERFACE[, depends_on = [assumptions]])] fn name() -> T {
/// … }`
#[proc_macro_attribute]
pub fn stand_in(attr: TokenStream, item: TokenStream) -> TokenStream {
    let StandInArgs {
        interface,
        depends_on,
    } = syn::parse_macro_input!(attr as StandInArgs);
    let depends_on = refs(&depends_on, "ASSUMPTION");
    let f = syn::parse_macro_input!(item as ItemFn);
    let sig = &f.sig;
    if let Err(e) = plain(
        sig,
        false,
        "nmax::stand_in: a stand-in is a plain `fn` with no arguments returning the interface's type",
    ) {
        return e.to_compile_error().into();
    }
    if !sig.inputs.is_empty() {
        return error(
            sig.inputs.span(),
            "nmax::stand_in: a stand-in is a plain `fn` with no arguments returning the interface's type",
        );
    }
    let ReturnType::Type(_, ty) = &sig.output else {
        return error(
            sig.span(),
            "nmax::stand_in: a stand-in is a plain `fn` with no arguments returning the interface's type",
        );
    };
    let name = &sig.ident;
    let name_str = name.to_string();
    let decl = format_ident!("__NMAX_STAND_IN_{}", name);
    quote! {
        #f
        #[doc(hidden)]
        #[allow(dead_code, non_upper_case_globals)]
        pub(crate) static #decl: ::nmax::StandInDecl<#ty> = ::nmax::StandInDecl {
            id: ::core::concat!(::core::module_path!(), "::", #name_str),
            interface: &#interface,
            make: #name,
            depends_on: #depends_on,
        };
        #[doc(hidden)]
        #[allow(dead_code)]
        pub(crate) mod #name {
            #[allow(unused_imports)]
            pub(crate) use super::#decl as STAND_IN;
            #[allow(unused_imports)]
            pub(crate) use super::#decl as WRONG_WORLD;
        }
    }
    .into()
}

/// `#[nmax::perturbation(INTERFACE)] fn name(real: &T) -> Result<T,
/// Box<dyn Error>> { … }`: a wrong world built from the real value, run in
/// the real tier only (Decision 37, writer's call 10).
#[proc_macro_attribute]
pub fn perturbation(attr: TokenStream, item: TokenStream) -> TokenStream {
    let rule = "nmax::perturbation: a perturbation is a plain `fn` taking one argument, `&T`, the real value, and returning `Result<T, Box<dyn std::error::Error>>`";
    let interface = syn::parse_macro_input!(attr with perturbation_args);
    let f = syn::parse_macro_input!(item as ItemFn);
    let sig = &f.sig;
    if let Err(e) = plain(sig, false, rule) {
        return e.to_compile_error().into();
    }
    if matches!(sig.output, ReturnType::Default) {
        return error(sig.span(), rule);
    }
    let mut inputs = sig.inputs.iter();
    let ty = match (inputs.next(), inputs.next()) {
        (Some(FnArg::Typed(arg)), None) => match &*arg.ty {
            Type::Reference(r) if r.mutability.is_none() => &r.elem,
            other => return error(other.span(), rule),
        },
        _ => return error(sig.span(), rule),
    };
    let name = &sig.ident;
    let name_str = name.to_string();
    let decl = format_ident!("__NMAX_PERTURBATION_{}", name);
    quote! {
        #f
        #[doc(hidden)]
        #[allow(dead_code, non_upper_case_globals)]
        pub(crate) static #decl: ::nmax::PerturbationDecl<#ty> = ::nmax::PerturbationDecl {
            id: ::core::concat!(::core::module_path!(), "::", #name_str),
            interface: &#interface,
            make: #name,
        };
        #[doc(hidden)]
        #[allow(dead_code)]
        pub(crate) mod #name {
            #[allow(unused_imports)]
            pub(crate) use super::#decl as PERTURBATION;
            #[allow(unused_imports)]
            pub(crate) use super::#decl as WRONG_WORLD;
        }
    }
    .into()
}

/// A perturbation's attribute: its interface only. `depends_on` is refused
/// by name: a perturbation is the real subject (Decision 37).
fn perturbation_args(input: ParseStream) -> syn::Result<Path> {
    let interface: Path = input.parse()?;
    if input.peek(Token![,]) && input.peek2(Ident) {
        let ahead = input.fork();
        ahead.parse::<Token![,]>()?;
        let key: Ident = ahead.parse()?;
        if key == "depends_on" {
            return Err(syn::Error::new(
                key.span(),
                "nmax::perturbation: a perturbation has no `depends_on`: it is the real subject set up differently; the claims listing it can declare their own",
            ));
        }
    }
    input.parse::<Option<Token![,]>>()?;
    Ok(interface)
}

/// `version = "range" | any | exact("…", …)`, as written.
enum VersionArg {
    Range(LitStr),
    Any,
    Exact(Vec<LitStr>, Span),
}

/// Parses a `version` value; `who` names the macro in errors.
fn version_arg(input: ParseStream, who: &str) -> syn::Result<VersionArg> {
    let form =
        || format!("{who}: `version` is a range (`\">=1.2, <2\"`), `any`, or `exact(\"…\", …)`");
    if input.peek(LitStr) {
        return Ok(VersionArg::Range(input.parse()?));
    }
    if input.peek(Ident) {
        let name: Ident = input.parse()?;
        if name == "any" {
            return Ok(VersionArg::Any);
        }
        if name == "exact" && input.peek(syn::token::Paren) {
            let content;
            let parens = parenthesized!(content in input);
            let values = Punctuated::<LitStr, Token![,]>::parse_terminated(&content)?;
            return Ok(VersionArg::Exact(
                values.into_iter().collect(),
                parens.span.join(),
            ));
        }
        return Err(syn::Error::new(name.span(), form()));
    }
    let token: proc_macro2::TokenTree = input.parse()?;
    Err(syn::Error::new(token.span(), form()))
}

/// Checks a `version` (Decision 39) with `nmax-core`'s parser, each error
/// at its literal; the declared version.
fn version_checked(arg: &VersionArg, who: &str) -> syn::Result<version::DeclaredVersion> {
    let refused = |span: Span, e: version::VersionError| {
        syn::Error::new(span, format!("{who}: `version`: {e}"))
    };
    match arg {
        VersionArg::Any => Ok(version::DeclaredVersion::Any),
        VersionArg::Range(lit) => {
            let text = lit.value();
            version::parse_range(&text).map_err(|e| refused(lit.span(), e))?;
            Ok(version::DeclaredVersion::Range(text))
        }
        VersionArg::Exact(lits, span) => {
            let values: Vec<String> = lits.iter().map(LitStr::value).collect();
            let strs: Vec<&str> = values.iter().map(String::as_str).collect();
            if let Err(e) = version::check_exact(&strs) {
                let at = match &e {
                    version::VersionError::ExactIsVersion(v) => {
                        lits.iter().find(|l| l.value() == *v).map(LitStr::span)
                    }
                    version::VersionError::ExactEmpty => lits
                        .iter()
                        .find(|l| l.value().trim().is_empty())
                        .map(LitStr::span),
                    _ => None,
                };
                return Err(refused(at.unwrap_or(*span), e));
            }
            Ok(version::DeclaredVersion::Exact(values))
        }
    }
}

/// A claim's declared version as `nmax::DeclaredVersion`'s tokens.
fn version_tokens(v: &version::DeclaredVersion) -> Tokens {
    match v {
        version::DeclaredVersion::Any => quote!(::nmax::DeclaredVersion::Any),
        version::DeclaredVersion::Range(text) => quote!(::nmax::DeclaredVersion::Range(#text)),
        version::DeclaredVersion::Exact(values) => {
            quote!(::nmax::DeclaredVersion::Exact(&[#(#values),*]))
        }
    }
}

/// A non-empty `scope`, checked by the core at its literal.
fn scope_arg(input: ParseStream, decl: Decl) -> syn::Result<LitStr> {
    let s: LitStr = input.parse()?;
    declare::check_scope(decl, &s.value()).map_err(|e| refusal(s.span(), &e))?;
    Ok(s)
}

/// A non-empty `statement`, checked by the core at its literal.
fn statement_arg(input: ParseStream, decl: Decl) -> syn::Result<LitStr> {
    let s: LitStr = input.parse()?;
    declare::check_statement(decl, &s.value()).map_err(|e| refusal(s.span(), &e))?;
    Ok(s)
}

/// A claim's `fails_if`: a flat list for `statement`, or each clause's
/// wrong worlds for `clauses` (`[K: [paths], …]`).
enum FailsIf {
    Flat(Vec<Path>),
    Keyed(Vec<(Ident, Vec<Path>)>),
}

/// `clauses = [K = "…", …]`: each clause's name and text.
type ClauseList = Vec<(Ident, LitStr)>;

/// `needs = [J: [K, …], …]`: each needing clause with the clauses it needs.
type NeedsList = Vec<(Ident, Vec<Ident>)>;

/// The claim attribute's arguments, as written.
struct ClaimArgs {
    interface: Path,
    statement: Option<LitStr>,
    /// The key, the clauses, and the list's span.
    clauses: Option<(Ident, ClauseList, Span)>,
    /// The key, and the needs.
    needs: Option<(Ident, NeedsList)>,
    control: Option<Path>,
    faithful: Vec<Path>,
    fails_if: FailsIf,
    scope: LitStr,
    /// The version as declared, checked.
    version: version::DeclaredVersion,
    depends_on: Vec<Path>,
}

fn path_list(input: ParseStream) -> syn::Result<Vec<Path>> {
    let content;
    bracketed!(content in input);
    Ok(Punctuated::<Path, Token![,]>::parse_terminated(&content)?
        .into_iter()
        .collect())
}

/// `[K = "…", …]`, and the list's span.
fn clause_list(input: ParseStream) -> syn::Result<(ClauseList, Span)> {
    let content;
    let brackets = bracketed!(content in input);
    let list = Punctuated::<(Ident, LitStr), Token![,]>::parse_terminated_with(&content, |c| {
        let name: Ident = c.parse()?;
        c.parse::<Token![=]>()?;
        Ok((name, c.parse()?))
    })?;
    Ok((list.into_iter().collect(), brackets.span.join()))
}

/// `[J: [K, …], …]`.
fn needs_list(input: ParseStream) -> syn::Result<NeedsList> {
    let content;
    bracketed!(content in input);
    let list =
        Punctuated::<(Ident, Vec<Ident>), Token![,]>::parse_terminated_with(&content, |c| {
            let name: Ident = c.parse()?;
            c.parse::<Token![:]>()?;
            let inner;
            bracketed!(inner in c);
            let needed = Punctuated::<Ident, Token![,]>::parse_terminated(&inner)?;
            Ok((name, needed.into_iter().collect()))
        })?;
    Ok(list.into_iter().collect())
}

/// `[paths]` or `[K: [paths], …]`: keyed when it starts with a name and a
/// single `:` (a path's `::` is checked first).
fn fails_if_list(input: ParseStream) -> syn::Result<FailsIf> {
    let ahead = input.fork();
    let content;
    bracketed!(content in ahead);
    let keyed = content.peek(Ident) && !content.peek2(Token![::]) && content.peek2(Token![:]);
    if !keyed {
        return Ok(FailsIf::Flat(path_list(input)?));
    }
    let content;
    bracketed!(content in input);
    let list = Punctuated::<(Ident, Vec<Path>), Token![,]>::parse_terminated_with(&content, |c| {
        let name: Ident = c.parse()?;
        c.parse::<Token![:]>()?;
        Ok((name, path_list(c)?))
    })?;
    Ok(FailsIf::Keyed(list.into_iter().collect()))
}

impl Parse for ClaimArgs {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let interface: Path = input.parse()?;
        let mut statement = None;
        let mut clauses = None;
        let mut needs = None;
        let mut control = None;
        let mut faithful = None;
        let mut fails_if = None;
        let mut scope = None;
        let mut version = None;
        let mut depends_on = None;
        while !input.is_empty() {
            input.parse::<Token![,]>()?;
            if input.is_empty() {
                break;
            }
            let key: Ident = input.parse()?;
            input.parse::<Token![=]>()?;
            let dup = || syn::Error::new(key.span(), format!("nmax::claim: `{key}` given twice"));
            match key.to_string().as_str() {
                "statement" => {
                    if statement
                        .replace(statement_arg(input, Decl::Claim)?)
                        .is_some()
                    {
                        return Err(dup());
                    }
                }
                "clauses" => {
                    let (list, span) = clause_list(input)?;
                    if clauses.replace((key.clone(), list, span)).is_some() {
                        return Err(dup());
                    }
                }
                "needs" => {
                    if needs.replace((key.clone(), needs_list(input)?)).is_some() {
                        return Err(dup());
                    }
                }
                "control" => {
                    let p: Path = input.parse()?;
                    let c = if p.is_ident("none") { None } else { Some(p) };
                    if control.replace(c).is_some() {
                        return Err(dup());
                    }
                }
                "faithful" => {
                    if faithful.replace(path_list(input)?).is_some() {
                        return Err(dup());
                    }
                }
                "fails_if" => {
                    if fails_if.replace(fails_if_list(input)?).is_some() {
                        return Err(dup());
                    }
                }
                "scope" => {
                    if scope.replace(scope_arg(input, Decl::Claim)?).is_some() {
                        return Err(dup());
                    }
                }
                "version" => {
                    let v = version_checked(&version_arg(input, "nmax::claim")?, "nmax::claim")?;
                    if version.replace(v).is_some() {
                        return Err(dup());
                    }
                }
                "depends_on" => {
                    if depends_on.replace(path_list(input)?).is_some() {
                        return Err(dup());
                    }
                }
                _ => {
                    return Err(syn::Error::new(
                        key.span(),
                        "nmax::claim: unknown key; expected statement, clauses, scope, version, depends_on, needs, control, faithful or fails_if",
                    ));
                }
            }
        }
        declare::claim_keys(&declare::ClaimKeys {
            statement: statement.is_some(),
            clauses: clauses.is_some(),
            scope: scope.is_some(),
            version: version.is_some(),
            control: control.is_some(),
            fails_if: fails_if.is_some(),
        })
        .map_err(|e| refusal(Span::call_site(), &e))?;
        let given = "checked above";
        Ok(Self {
            scope: scope.expect(given),
            version: version.expect(given),
            depends_on: depends_on.unwrap_or_default(),
            interface,
            statement,
            clauses,
            needs,
            control: control.expect(given),
            faithful: faithful.unwrap_or_default(),
            fails_if: fails_if.expect(given),
        })
    }
}

/// A path as written, to compare two.
fn path_text(p: &Path) -> String {
    quote!(#p).to_string()
}

/// One clause, checked: its name, text, the clauses it needs, and its
/// wrong worlds.
struct ClauseSpec {
    name: Ident,
    text: LitStr,
    needs: Vec<Ident>,
    fails_if: Vec<Path>,
}

/// A claim's clauses, checked at declaration: the implicit clause with its
/// wrong worlds, or named clauses.
enum Form {
    Statement(LitStr, Vec<Path>),
    Named(Vec<ClauseSpec>),
}

/// Checks the clause keys against each other with the core's declaration
/// checks (writer's calls 3 and 4); the first error, at the span of the
/// element it names.
fn form(args: ClaimArgs) -> syn::Result<(Form, ClaimRest)> {
    let rest = ClaimRest {
        interface: args.interface,
        control: args.control,
        faithful: args.faithful,
        scope: args.scope,
        version: args.version,
        depends_on: args.depends_on,
    };
    let names = |ids: &[Ident]| ids.iter().map(Ident::to_string).collect::<Vec<_>>();
    let texts = |ps: &[Path]| ps.iter().map(path_text).collect::<Vec<_>>();
    let data = declare::Form {
        statement: args.statement.is_some(),
        clauses: args.clauses.as_ref().map(|(_, list, _)| {
            list.iter()
                .map(|(n, t)| (n.to_string(), t.value()))
                .collect()
        }),
        needs: args.needs.as_ref().map(|(_, needs)| {
            needs
                .iter()
                .map(|(j, ks)| (j.to_string(), names(ks)))
                .collect()
        }),
        fails_if: match &args.fails_if {
            FailsIf::Flat(paths) => declare::FailsIf::Flat(texts(paths)),
            FailsIf::Keyed(keyed) => declare::FailsIf::Keyed(
                keyed
                    .iter()
                    .map(|(k, ps)| (k.to_string(), texts(ps)))
                    .collect(),
            ),
        },
    };
    let checked = declare::check_form(&data).map_err(|e| {
        let span = match (e.at(), &args.clauses, &args.needs, &args.fails_if) {
            (Place::ClausesKey, Some((key, _, _)), _, _) => key.span(),
            (Place::ClauseList, Some((_, _, span)), _, _) => *span,
            (Place::NeedsKey, _, Some((key, _)), _) => key.span(),
            (Place::ClauseName(i), Some((_, l, _)), _, _) => l[i].0.span(),
            (Place::ClauseText(i), Some((_, l, _)), _, _) => l[i].1.span(),
            (Place::FlatPath(i), _, _, FailsIf::Flat(paths)) => paths[i].span(),
            (Place::FailsIfClause(i), _, _, FailsIf::Keyed(keyed)) => keyed[i].0.span(),
            (Place::FailsIfPath(i, j), _, _, FailsIf::Keyed(keyed)) => keyed[i].1[j].span(),
            (Place::NeedsClause(i), _, Some((_, n)), _) => n[i].0.span(),
            (Place::Needed(i, j), _, Some((_, n)), _) => n[i].1[j].span(),
            // `Declaration` (keys, refused while parsing), `Statement` and
            // `Scope` (refused at their literals) never come from here.
            (at, ..) => unreachable!(
                "nmax-macros: the core placed {e:?} at {at:?}, which this declaration doesn't have"
            ),
        };
        refusal(span, &e)
    })?;
    let form = match checked {
        declare::Checked::Statement => {
            let statement = args.statement.expect("checked: statement given");
            let paths = match args.fails_if {
                FailsIf::Flat(paths) => paths,
                FailsIf::Keyed(_) => Vec::new(),
            };
            Form::Statement(statement, paths)
        }
        declare::Checked::Named(checked) => {
            let (_, list, _) = args.clauses.expect("checked: clauses given");
            let keyed = match args.fails_if {
                FailsIf::Keyed(keyed) => keyed,
                FailsIf::Flat(_) => Vec::new(),
            };
            let specs: Vec<ClauseSpec> = list
                .iter()
                .zip(&checked)
                .map(|((name, text), c)| ClauseSpec {
                    name: name.clone(),
                    text: text.clone(),
                    needs: c.needs.iter().map(|&k| list[k].0.clone()).collect(),
                    fails_if: c
                        .fails_if
                        .iter()
                        .flat_map(|&e| keyed[e].1.iter().cloned())
                        .collect(),
                })
                .collect();
            Form::Named(specs)
        }
    };
    Ok((form, rest))
}

/// The claim's other keys.
struct ClaimRest {
    interface: Path,
    control: Option<Path>,
    faithful: Vec<Path>,
    scope: LitStr,
    version: version::DeclaredVersion,
    depends_on: Vec<Path>,
}

/// A plain function: not unsafe, extern, const, or generic over types or
/// consts (lifetimes are fine); async only if `async_ok`.
fn plain(sig: &syn::Signature, async_ok: bool, rule: &str) -> Result<(), syn::Error> {
    let generic = sig
        .generics
        .params
        .iter()
        .any(|p| !matches!(p, syn::GenericParam::Lifetime(_)));
    if (sig.asyncness.is_some() && !async_ok)
        || sig.constness.is_some()
        || sig.abi.is_some()
        || !matches!(sig.safety, syn::Safety::Default)
        || generic
    {
        return Err(syn::Error::new(sig.ident.span(), rule));
    }
    Ok(())
}

/// `&T` from the claim function's one argument; the function, sync or
/// async, returns nothing.
fn claim_type(f: &ItemFn) -> Result<&Type, syn::Error> {
    let rule = "nmax::claim: a claim function is a plain `fn` taking one argument, `&T`, of the interface's type, and returning nothing (or an `async fn` of that shape)";
    plain(&f.sig, true, rule)?;
    if !matches!(f.sig.output, ReturnType::Default) {
        return Err(syn::Error::new(f.sig.output.span(), rule));
    }
    let mut inputs = f.sig.inputs.iter();
    match (inputs.next(), inputs.next()) {
        (Some(FnArg::Typed(arg)), None) => match &*arg.ty {
            Type::Reference(r) if r.mutability.is_none() => Ok(&r.elem),
            other => Err(syn::Error::new(other.span(), rule)),
        },
        _ => Err(syn::Error::new(f.sig.span(), rule)),
    }
}

fn refs(paths: &[Path], item: &str) -> Tokens {
    let refs = paths.iter().map(|p| {
        let item = Ident::new(item, p.span());
        quote_spanned!(p.span()=> &#p::#item)
    });
    quote!(&[#(#refs),*])
}

/// `#[nmax::claim(INTERFACE, statement = "…" | clauses = [K = "…", …],
/// scope = "…", version = "range" | any | exact("…", …), [depends_on =
/// [assumptions],] [needs = [J: [K, …], …],] control = none | path,
/// [faithful = [paths],] fails_if = [paths] | [K: [paths], …])] fn name(x:
/// &T) { … }`;
/// `faithful` may be left out, meaning none (Q52 b). With `clauses`, a
/// `const K: ::nmax::Clause` per clause goes at the top of the body and in
/// `mod <name>`. An `async fn` gets a sync adapter, the declaration's
/// body, which runs its future through the interface's `block_on`; a
/// `const` reading the interface refuses one without `block_on` at
/// compile time (writer's call 7).
#[proc_macro_attribute]
pub fn claim(attr: TokenStream, item: TokenStream) -> TokenStream {
    let args = syn::parse_macro_input!(attr as ClaimArgs);
    let mut f = syn::parse_macro_input!(item as ItemFn);
    let ty = match claim_type(&f) {
        Ok(t) => t.clone(),
        Err(e) => return e.to_compile_error().into(),
    };
    let (form, rest) = match form(args) {
        Ok(x) => x,
        Err(e) => return e.to_compile_error().into(),
    };
    let name = f.sig.ident.clone();
    let name_str = name.to_string();
    let decl = format_ident!("__NMAX_CLAIM_{}", name);
    let interface = &rest.interface;
    let control = match &rest.control {
        None => quote!(::core::option::Option::None),
        Some(p) => quote_spanned!(p.span()=> ::core::option::Option::Some(&#p::CLAIM)),
    };
    let faithful = refs(&rest.faithful, "STAND_IN");
    let scope = &rest.scope;
    let version = version_tokens(&rest.version);
    let depends_on = refs(&rest.depends_on, "ASSUMPTION");
    let (clauses, statement, consts) = match &form {
        Form::Statement(statement, paths) => {
            let fails_if = refs(paths, "WRONG_WORLD");
            (
                quote!(::nmax::Clauses::Statement { fails_if: #fails_if }),
                quote!(#statement),
                Vec::new(),
            )
        }
        Form::Named(specs) => {
            let decls = specs.iter().map(|s| {
                let n = s.name.to_string();
                let text = &s.text;
                let needs = s.needs.iter().map(|k| k.to_string());
                let fails_if = refs(&s.fails_if, "WRONG_WORLD");
                quote! {
                    ::nmax::ClauseDecl {
                        name: #n,
                        text: #text,
                        needs: &[#(#needs),*],
                        fails_if: #fails_if,
                    }
                }
            });
            let texts: Vec<(String, String)> = specs
                .iter()
                .map(|s| (s.name.to_string(), s.text.value()))
                .collect();
            let pairs: Vec<(&str, &str)> = texts
                .iter()
                .map(|(k, t)| (k.as_str(), t.as_str()))
                .collect();
            let lines = nmax_core::report::clauses_statement(&pairs);
            let consts: Vec<(Ident, String)> = specs
                .iter()
                .map(|s| (s.name.clone(), s.name.to_string()))
                .collect();
            (
                quote!(::nmax::Clauses::Named(&[#(#decls),*])),
                quote!(#lines),
                consts,
            )
        }
    };
    for (k, n) in consts.iter().rev() {
        f.block.stmts.insert(
            0,
            syn::parse_quote_spanned! {k.span()=>
                #[allow(dead_code)]
                const #k: ::nmax::Clause = ::nmax::Clause {
                    claim: ::core::concat!(::core::module_path!(), "::", #name_str),
                    name: #n,
                };
            },
        );
    }
    let mod_consts = consts.iter().map(|(k, n)| {
        quote! {
            pub(crate) const #k: ::nmax::Clause = ::nmax::Clause {
                claim: ::core::module_path!(),
                name: #n,
            };
        }
    });
    // `"{0}"`, not `"{}"`: `panic!("{}", x)` goes through `panic_display`,
    // one more frame in the verdict's backtrace than a formatted panic.
    let test = |tier: Tokens| {
        quote! {
            if let ::core::result::Result::Err(f) = ::nmax::run_claim(&CLAIM, #tier) {
                ::core::panic!("{0}", CLAIM.red_text(#statement, &f));
            }
        }
    };
    let (body, adapter) = if f.sig.asyncness.is_some() {
        let sync = format_ident!("__nmax_sync_{}", name);
        let block_on = format_ident!("__NMAX_BLOCK_ON_{}", name);
        let check = quote_spanned! {interface.span()=>
            match #interface.block_on {
                ::core::option::Option::Some(b) => b,
                ::core::option::Option::None => ::core::panic!(
                    "nmax::claim: an async claim needs its interface's `block_on` (`nmax::interface! {{ …, block_on = path }}`)"
                ),
            }
        };
        (
            quote!(#sync),
            quote! {
                #[doc(hidden)]
                #[allow(non_upper_case_globals)]
                const #block_on: ::nmax::BlockOn = #check;
                #[doc(hidden)]
                fn #sync(value: &#ty) {
                    ::nmax::run_async(#block_on, ::std::boxed::Box::pin(#name(value)));
                }
            },
        )
    } else {
        (quote!(#name), Tokens::new())
    };
    let fast = test(quote!(::nmax::Tier::Fast));
    let real = test(quote!(::nmax::Tier::Real));
    quote! {
        #f
        #adapter
        #[doc(hidden)]
        #[allow(dead_code, non_upper_case_globals)]
        pub(crate) static #decl: ::nmax::ClaimDecl<#ty> = ::nmax::ClaimDecl {
            id: ::core::concat!(::core::module_path!(), "::", #name_str),
            interface: &#interface,
            scope: #scope,
            version: #version,
            depends_on: #depends_on,
            control: #control,
            faithful: #faithful,
            clauses: #clauses,
            body: #body,
        };
        #[doc(hidden)]
        #[allow(dead_code)]
        pub(crate) mod #name {
            #[allow(unused_imports)]
            pub(crate) use super::#decl as CLAIM;

            #(#mod_consts)*

            #[allow(unexpected_cfgs)]
            const _: () = {
                #[cfg(all(feature = "vendor", not(feature = "real"), not(feature = "nmax-allow-vendor")))]
                ::core::compile_error!(
                    "nmax: the `vendor` feature is now `real` (Decision 35): rename it in [features] and in --features; if this crate's `vendor` feature is its own, declare and enable `nmax-allow-vendor`"
                );
            };

            #[::core::prelude::v1::test]
            fn nmax_fast() {
                #fast
            }

            #[cfg(feature = "real")]
            #[::core::prelude::v1::test]
            fn nmax_real() {
                #real
            }
        }
    }
    .into()
}

/// The `source!` macro's input.
struct SourceArgs {
    name: Ident,
    about: LitStr,
    statement: LitStr,
    scope: LitStr,
    /// The version as the declaration carries it, checked.
    version: String,
    depends_on: Vec<Path>,
    /// Each pair's url and quote literals, and the pair's span.
    sources: Vec<(LitStr, LitStr)>,
    list: Span,
}

/// `(url = "…", quote = "…")`, keys in either order.
fn source_pair(input: ParseStream) -> syn::Result<(LitStr, LitStr)> {
    let content;
    let parens = parenthesized!(content in input);
    let mut url = None;
    let mut quote = None;
    while !content.is_empty() {
        let key: Ident = content.parse()?;
        content.parse::<Token![=]>()?;
        let value: LitStr = content.parse()?;
        let slot = match key.to_string().as_str() {
            "url" => &mut url,
            "quote" => &mut quote,
            _ => {
                return Err(syn::Error::new(
                    key.span(),
                    "nmax::source: unknown key in a source; expected url and quote",
                ));
            }
        };
        if slot.replace(value).is_some() {
            return Err(syn::Error::new(
                key.span(),
                format!("nmax::source: `{key}` given twice"),
            ));
        }
        if !content.is_empty() {
            content.parse::<Token![,]>()?;
        }
    }
    let missing = |k: &str| {
        syn::Error::new(
            parens.span.join(),
            format!("nmax::source: a source needs `{k}`"),
        )
    };
    Ok((
        url.ok_or_else(|| missing("url"))?,
        quote.ok_or_else(|| missing("quote"))?,
    ))
}

impl Parse for SourceArgs {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let name: Ident = input.parse()?;
        let mut about = None;
        let mut statement = None;
        let mut sources = None;
        let mut scope = None;
        let mut version = None;
        let mut depends_on = None;
        while !input.is_empty() {
            input.parse::<Token![,]>()?;
            if input.is_empty() {
                break;
            }
            let key: Ident = input.parse()?;
            input.parse::<Token![=]>()?;
            let dup = || syn::Error::new(key.span(), format!("nmax::source: `{key}` given twice"));
            match key.to_string().as_str() {
                "about" => {
                    if about.replace(input.parse::<LitStr>()?).is_some() {
                        return Err(dup());
                    }
                }
                "statement" => {
                    if statement
                        .replace(statement_arg(input, Decl::Source)?)
                        .is_some()
                    {
                        return Err(dup());
                    }
                }
                "sources" => {
                    let content;
                    let brackets = bracketed!(content in input);
                    let list = Punctuated::<(LitStr, LitStr), Token![,]>::parse_terminated_with(
                        &content,
                        source_pair,
                    )?;
                    if sources
                        .replace((list.into_iter().collect::<Vec<_>>(), brackets.span.join()))
                        .is_some()
                    {
                        return Err(dup());
                    }
                }
                "scope" => {
                    if scope.replace(scope_arg(input, Decl::Source)?).is_some() {
                        return Err(dup());
                    }
                }
                "version" => {
                    let v = version_checked(&version_arg(input, "nmax::source")?, "nmax::source")?
                        .to_string();
                    if version.replace(v).is_some() {
                        return Err(dup());
                    }
                }
                "depends_on" => {
                    if depends_on.replace(path_list(input)?).is_some() {
                        return Err(dup());
                    }
                }
                "clauses" => {
                    return Err(syn::Error::new(
                        key.span(),
                        "nmax::source: a source claim has one clause, its `statement`; `clauses` is for tested claims",
                    ));
                }
                _ => {
                    return Err(syn::Error::new(
                        key.span(),
                        "nmax::source: unknown key; expected about, statement, scope, version, depends_on or sources",
                    ));
                }
            }
        }
        declare::source_keys(&declare::SourceKeys {
            sources: sources.is_some(),
            about: about.is_some(),
            statement: statement.is_some(),
            scope: scope.is_some(),
            version: version.is_some(),
        })
        .map_err(|e| refusal(name.span(), &e))?;
        let given = "checked above";
        let (sources, list) = sources.expect(given);
        Ok(Self {
            about: about.expect(given),
            statement: statement.expect(given),
            scope: scope.expect(given),
            version: version.expect(given),
            depends_on: depends_on.unwrap_or_default(),
            name,
            sources,
            list,
        })
    }
}

/// `nmax::source!(name, about = "…", statement = "…", scope = "…", version =
/// "range" | any | exact("…", …), [depends_on = [assumptions],] sources =
/// [(url = "…", quote = "…"), …])`: a source claim, its `nmax_fast` test (no
/// network: no source into the claim's own repo) and its `nmax_real`
/// test. The URL rules are checked here, each error at its literal.
#[proc_macro]
pub fn source(input: TokenStream) -> TokenStream {
    let args = syn::parse_macro_input!(input as SourceArgs);
    let values: Vec<(String, String)> = args
        .sources
        .iter()
        .map(|(u, q)| (u.value(), q.value()))
        .collect();
    let pairs: Vec<(&str, &str)> = values
        .iter()
        .map(|(u, q)| (u.as_str(), q.as_str()))
        .collect();
    if let Err(errs) = check_sources(&pairs, Schemes::HttpsOnly) {
        let mut all: Option<syn::Error> = None;
        for e in errs {
            let span = match &e {
                SourceError::NoSources => args.list,
                SourceError::Url { index, .. } | SourceError::Duplicate { index, .. } => {
                    args.sources[*index].0.span()
                }
                SourceError::EmptyQuote { index } => args.sources[*index].1.span(),
                SourceError::OwnRepo { index, .. } => args.sources[*index].0.span(),
                SourceError::OwnRepoUnknown { .. } => args.list,
            };
            let err = syn::Error::new(span, format!("nmax::source: {e}"));
            match &mut all {
                Some(a) => a.combine(err),
                None => all = Some(err),
            }
        }
        return all.expect("at least one error").to_compile_error().into();
    }
    let name = &args.name;
    let name_str = name.to_string();
    let decl = format_ident!("__NMAX_SOURCE_{}", name);
    let about = &args.about;
    let statement = &args.statement;
    let scope = &args.scope;
    let version = &args.version;
    let depends_on = refs(&args.depends_on, "ASSUMPTION");
    let sources = args
        .sources
        .iter()
        .map(|(u, q)| quote!(::nmax::Source { url: #u, quote: #q }));
    quote! {
        #[doc(hidden)]
        #[allow(dead_code, non_upper_case_globals)]
        pub(crate) static #decl: ::nmax::SourceDecl = ::nmax::SourceDecl {
            id: ::core::concat!(::core::module_path!(), "::", #name_str),
            about: #about,
            statement: #statement,
            scope: #scope,
            version: #version,
            depends_on: #depends_on,
            sources: &[#(#sources),*],
            dir: ::core::env!("CARGO_MANIFEST_DIR"),
        };
        #[doc(hidden)]
        #[allow(dead_code)]
        pub(crate) mod #name {
            #[allow(unused_imports)]
            pub(crate) use super::#decl as SOURCE;

            #[allow(unexpected_cfgs)]
            const _: () = {
                #[cfg(all(feature = "vendor", not(feature = "real"), not(feature = "nmax-allow-vendor")))]
                ::core::compile_error!(
                    "nmax: the `vendor` feature is now `real` (Decision 35): rename it in [features] and in --features; if this crate's `vendor` feature is its own, declare and enable `nmax-allow-vendor`"
                );
            };

            #[::core::prelude::v1::test]
            fn nmax_fast() {
                if let ::core::result::Result::Err(f) = ::nmax::run_source_fast(&SOURCE) {
                    ::core::panic!("{0}", SOURCE.red_text(&f));
                }
            }

            #[cfg(feature = "real")]
            #[::core::prelude::v1::test]
            fn nmax_real() {
                if let ::core::result::Result::Err(f) = ::nmax::run_source(&SOURCE) {
                    ::core::panic!("{0}", SOURCE.red_text(&f));
                }
            }
        }
    }
    .into()
}

/// The `assumption!` macro's input.
struct AssumptionArgs {
    name: Ident,
    about: LitStr,
    statement: LitStr,
    context: LitStr,
}

impl Parse for AssumptionArgs {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let name: Ident = input.parse()?;
        let mut about = None;
        let mut statement = None;
        let mut context = None;
        while !input.is_empty() {
            input.parse::<Token![,]>()?;
            if input.is_empty() {
                break;
            }
            let key: Ident = input.parse()?;
            input.parse::<Token![=]>()?;
            let (slot, field) = match key.to_string().as_str() {
                "about" => (&mut about, Field::About),
                "statement" => (&mut statement, Field::Statement),
                "context" => (&mut context, Field::Context),
                _ => {
                    return Err(syn::Error::new(
                        key.span(),
                        "nmax::assumption: unknown key; expected about, statement or context",
                    ));
                }
            };
            let value: LitStr = input.parse()?;
            if let Err(e) = assumption::check_field(field, &value.value()) {
                return Err(syn::Error::new(
                    value.span(),
                    format!("nmax::assumption: {e}"),
                ));
            }
            if slot.replace(value).is_some() {
                return Err(syn::Error::new(
                    key.span(),
                    format!("nmax::assumption: `{key}` given twice"),
                ));
            }
        }
        let missing = |k: &str| {
            syn::Error::new(
                name.span(),
                format!("nmax::assumption: `{k}` is required (`{k} = \"…\"`)"),
            )
        };
        Ok(Self {
            about: about.ok_or_else(|| missing("about"))?,
            statement: statement.ok_or_else(|| missing("statement"))?,
            context: context.ok_or_else(|| missing("context"))?,
            name,
        })
    }
}

/// `nmax::assumption!(name, about = "…", statement = "…", context = "…")`:
/// a belief nothing checks (Decision 32), and one ignored test,
/// `<name>::nmax_assumption`, whose reason is the report, so every run
/// shows it and none counts it as passed.
#[proc_macro]
pub fn assumption(input: TokenStream) -> TokenStream {
    let args = syn::parse_macro_input!(input as AssumptionArgs);
    let (about, statement, context) = (&args.about, &args.statement, &args.context);
    let report = assumption::report(&about.value(), &statement.value(), &context.value());
    let name = &args.name;
    let name_str = name.to_string();
    let decl = format_ident!("__NMAX_ASSUMPTION_{}", name);
    quote! {
        #[doc(hidden)]
        #[allow(dead_code, non_upper_case_globals)]
        pub(crate) static #decl: ::nmax::AssumptionDecl = ::nmax::AssumptionDecl {
            id: ::core::concat!(::core::module_path!(), "::", #name_str),
            about: #about,
            statement: #statement,
            context: #context,
        };
        #[doc(hidden)]
        #[allow(dead_code)]
        pub(crate) mod #name {
            #[allow(unused_imports)]
            pub(crate) use super::#decl as ASSUMPTION;

            #[::core::prelude::v1::test]
            #[ignore = #report]
            fn nmax_assumption() {}
        }
    }
    .into()
}
