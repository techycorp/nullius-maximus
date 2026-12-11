-- expect: negPriv uses _private
namespace Negative.Private

private axiom negPrivAx : False

private theorem negPriv : 1 = 2 := negPrivAx.elim

end Negative.Private
