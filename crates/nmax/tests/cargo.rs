//! nmax's own claims about Cargo (Decision 32's triage, Q63 a): what a
//! consumer's setup relies on to depend on nmax as a git dependency over SSH
//! (Q55 a). No test can show Cargo's authentication
//! without real credentials, so these are source claims quoting Cargo's
//! documentation. The fast test runs in `just check`, the quote check in
//! `just real`.

nmax::source!(
    git_fetch_with_cli,
    about = "cargo:git",
    statement = "Cargo's built-in git authenticates SSH only through a running ssh-agent; net.git-fetch-with-cli makes Cargo fetch with the git executable instead, as more advanced requirements need",
    scope = "Cargo's documentation as doc.rust-lang.org serves it (the latest stable, 1.100.1 on 2026-12-07; the quote check reads whatever is latest), not Cargo's own behaviour",
    version = ">=1.100",
    sources = [
        (
            url = "https://doc.rust-lang.org/cargo/appendix/git-authentication.html",
            quote = "SSH authentication requires ssh-agent to be running to acquire the SSH key."
        ),
        (
            url = "https://doc.rust-lang.org/cargo/appendix/git-authentication.html",
            quote = "More advanced requirements should use net.git-fetch-with-cli."
        ),
        (
            url = "https://doc.rust-lang.org/cargo/appendix/git-authentication.html",
            quote = "to execute the git executable to handle fetching remote repositories instead of using the built-in support"
        ),
    ]
);
