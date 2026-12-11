# expect-at: 8:2
# expect-rule: reportCallIssue
# expect-text: Argument types: (Subject[Geo], Literal['s'], Literal['a toy'], Literal['any'], list[StandIn[Geo]])
import nmax
from negative.support import GEO, Geo, zero


@nmax.claim(GEO, statement="s", scope="a toy", version="any", fails_if=[zero])
def c(_geo: Geo, _t: nmax.Run) -> None:
    pass
