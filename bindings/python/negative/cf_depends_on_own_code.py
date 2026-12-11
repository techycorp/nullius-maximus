# expect-at: 15:17
# expect-rule: reportArgumentType
# expect-text: Argument of type "list[OwnCodeStandIn[Geo]]" cannot be assigned to parameter "depends_on"
import nmax
from negative.support import GEO, Geo, known, own, zero


@nmax.claim(
    GEO,
    statement="s",
    scope="a toy",
    version="any",
    control=known,
    fails_if=[zero],
    depends_on=[own],
)
def c(_geo: Geo, _t: nmax.Run) -> None:
    pass
