# expect-at: 15:17
# expect-rule: reportArgumentType
# expect-text: Argument of type "list[StandIn[Geo]]" cannot be assigned to parameter "depends_on"
import nmax
from negative.support import GEO, Geo, known, zero


@nmax.claim(
    GEO,
    statement="s",
    scope="a toy",
    version="any",
    control=known,
    fails_if=[zero],
    depends_on=[zero],
)
def c(_geo: Geo, _t: nmax.Run) -> None:
    pass
