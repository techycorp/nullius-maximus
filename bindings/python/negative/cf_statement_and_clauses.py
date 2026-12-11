# expect-at: 8:2
# expect-rule: reportCallIssue
# expect-text: Argument types: (Subject[Geo], Literal['s'], Literal['a toy'], Literal['any'], Claim[Geo], list[StandIn[Geo]], dict[str, str])
import nmax
from negative.support import GEO, Geo, known, zero


@nmax.claim(
    GEO,
    statement="s",
    scope="a toy",
    version="any",
    control=known,
    fails_if=[zero],
    clauses={"A": "a"},
)
def c(_geo: Geo, _t: nmax.Run) -> None:
    pass
