//! The source-quote check's pure parts (R4): URL rules, normalization and
//! matching, the fetch rules, the checks on a claim's list of sources, and
//! each source's result, the block and the verdict. HTML-to-text is in
//! `nmax-html`; the HTTP calls in `nmax-fetch`; the sequencing (own repo,
//! fetch once, match) in `nmax-source`.

pub mod checked;
pub mod fetch;
pub mod normalize;
pub mod own;
pub mod sources;
pub mod url;

pub use checked::{Check, Checked, block, judge, matched};
pub use fetch::{
    FetchError, FetchFailure, Kind, MAX_BODY, MAX_REDIRECTS, Page, accept, is_redirect, next_hop,
    request_headers,
};
pub use normalize::{Found, Normalized, QuoteError, find, lines, normalize};
pub use own::{Repo, own_repo, parse_remote, read_get_url};
pub use sources::{SourceError, check_own, check_sources};
pub use url::{GitHubFile, Scheme, Schemes, SourceUrl, Url, UrlError, source_url};
