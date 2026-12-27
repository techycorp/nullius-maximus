//! nmax's own claims about Cargo (Decision 32's triage, Q63 a): what a
//! consumer's setup relies on to depend on nmax as a git dependency over SSH
//! (Q55 a). No test can show Cargo's authentication
//! without real credentials, so these are source claims quoting Cargo's
//! documentation and source. The fast test runs in `just check`, the quote
//! check in `just real`.

nmax::source!(
    git_fetch_with_cli,
    about = "cargo:git",
    statement = "Cargo 1.100 fetches with its built-in git by default, which authenticates SSH only through a running ssh-agent; Cargo 1.101 and the latest fetch with the git executable by default when git is installed; in all of them net.git-fetch-with-cli = true makes Cargo fetch with the git executable",
    scope = "Cargo's documentation for 1.100.1 and for the latest stable (1.101.0 on 2026-12-27; the quote check reads whatever is latest), and 1.101.0's source for what auto-detect looks for; not Cargo's own behaviour",
    version = ">=1.100",
    sources = [
        (
            url = "https://doc.rust-lang.org/1.100.1/cargo/appendix/git-authentication.html",
            quote = "SSH authentication requires ssh-agent to be running to acquire the SSH key."
        ),
        (
            url = "https://doc.rust-lang.org/1.100.1/cargo/appendix/git-authentication.html",
            quote = "config value can be set to cause Cargo to execute the git executable to handle fetching remote repositories instead of using the built-in support."
        ),
        (
            url = "https://doc.rust-lang.org/1.100.1/cargo/reference/config.html",
            quote = "Type: boolean Default: false Environment: CARGO_NET_GIT_FETCH_WITH_CLI"
        ),
        (
            url = "https://doc.rust-lang.org/cargo/reference/config.html",
            quote = "Type: boolean Default: auto-detect Environment: CARGO_NET_GIT_FETCH_WITH_CLI"
        ),
        (
            url = "https://doc.rust-lang.org/cargo/reference/config.html",
            quote = "If this is true, then Cargo will use the git executable to fetch registry indexes and git dependencies. If false, then it uses a built-in git library."
        ),
        (
            url = "https://doc.rust-lang.org/cargo/appendix/git-authentication.html",
            quote = "By default, Cargo delegates to git for authentication when using git dependencies and registries."
        ),
        (
            url = "https://github.com/rust-lang/cargo/blob/6b5fa4792519f6f5da5af5cc67d7f00ae8170532/src/sources/git/utils.rs",
            quote = ".unwrap_or_else(|| git_version().is_some())"
        ),
    ]
);
