# Q7: how widely nmax's own docs describe a subject

Problem: [when-to-use-nmax.md](../../when-to-use-nmax.md) recommends claims only for a
[hosted subject](../../glossary.md#hosted-subject), and ordinary tests for libraries, local programs and the OS. The
[README](../../../README.md) ("an API, a CLI, a library, the OS"), [product.md](../../product.md) §2 and the glossary's
[subject](../../glossary.md#subject) still present all of those as what claims are for, and nmax's own claims
(product.md §7) include some about git and Cargo, which run locally.

Options:

- a) keep them as they are: nmax can claim any subject, and the guide says when that is worth it
- b) narrow the README's and product.md's framing to hosted subjects, keeping the glossary's broad subject
- c) narrow the glossary's subject too, and move nmax's own claims about local programs to ordinary tests

Recommended: b. A first-time reader meets the README before the guide, and its list of examples points at the cases
the guide steers away from; the tool itself still accepts any subject, which its own claims rely on.
