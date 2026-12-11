# expect-at: 8:88
# expect-rule: reportArgumentType
# expect-text: Argument of type "list[Assumption]" cannot be assigned to parameter "fails_if"
import nmax
from negative.support import GEO, Geo, known, stateless


@nmax.claim(GEO, statement="s", scope="a toy", version="any", control=known, fails_if=[stateless])
def c(_geo: Geo, _t: nmax.Run) -> None:
    pass
