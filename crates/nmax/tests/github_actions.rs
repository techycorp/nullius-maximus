//! What GitHub's docs say about dispatching a workflow (P2's plan, part 7,
//! "Dry run"), as source claims quoting github/docs at a pinned commit. The
//! two pages disagree: one lets a workflow that has run once be dispatched
//! against any branch, the other wants it in the default branch. So the
//! release workflow merges to master first, inert (dispatch only, publishing
//! nothing), which both readings allow, before its dry runs are dispatched
//! against a branch. The fast test runs in `just check`, the quote check in
//! `just real`.

nmax::source!(
    dispatch_after_a_first_run,
    about = "github:actions",
    statement = "the Run workflow button shows if the workflow file is on the default branch; once a workflow has run at least once, it can be dispatched against any branch or tag",
    scope = "GitHub's documentation at one commit of github/docs, not GitHub's behaviour; the second quote stops at \"via the\", so by what means (the page goes on to the API and the CLI) is not claimed; the other page (dispatch_in_the_default_branch) contradicts its second half",
    version = exact("9fb65586695730468eb620cc391d312f00094793"),
    sources = [
        (
            url = "https://github.com/github/docs/blob/9fb65586695730468eb620cc391d312f00094793/content/actions/reference/workflows-and-actions/events-that-trigger-workflows.md",
            quote = "the \"Run workflow\" button will be present if the workflow file exists on the default branch."
        ),
        (
            url = "https://github.com/github/docs/blob/9fb65586695730468eb620cc391d312f00094793/content/actions/reference/workflows-and-actions/events-that-trigger-workflows.md",
            quote = "Once a workflow has run at least once, you can dispatch it against any branch or tag via the"
        ),
    ]
);

nmax::source!(
    dispatch_in_the_default_branch,
    about = "github:actions",
    statement = "workflow_dispatch triggers only a workflow that is in the default branch",
    scope = "GitHub's documentation at one commit of github/docs, not GitHub's behaviour; the events page (dispatch_after_a_first_run) allows a dispatch against any branch once the workflow has run",
    version = exact("9fb65586695730468eb620cc391d312f00094793"),
    sources = [(
        url = "https://github.com/github/docs/blob/9fb65586695730468eb620cc391d312f00094793/content/actions/how-tos/manage-workflow-runs/manually-run-a-workflow.md",
        quote = "To trigger the `workflow_dispatch` event, your workflow must be in the default branch."
    )]
);

/// Both declarations, as written.
#[test]
fn the_dispatch_quotes_are_declared_at_the_pinned_commit() {
    for d in [
        &dispatch_after_a_first_run::SOURCE,
        &dispatch_in_the_default_branch::SOURCE,
    ] {
        assert_eq!(d.about, "github:actions");
        assert_eq!(
            d.version,
            r#"exact("9fb65586695730468eb620cc391d312f00094793")"#
        );
        assert!(!d.sources.is_empty());
        for s in d.sources {
            assert!(
                s.url.starts_with(
                    "https://github.com/github/docs/blob/9fb65586695730468eb620cc391d312f00094793/"
                ),
                "{}",
                s.url
            );
        }
    }
    assert_eq!(dispatch_after_a_first_run::SOURCE.sources.len(), 2);
    assert_eq!(dispatch_in_the_default_branch::SOURCE.sources.len(), 1);
}
