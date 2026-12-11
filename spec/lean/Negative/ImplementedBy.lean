-- expect: Negative.ImplementedBy.negSlow has @[implemented_by]
namespace Negative.ImplementedBy

def negFast (n : Nat) : Nat := n

@[implemented_by negFast]
def negSlow (n : Nat) : Nat := n + 0

end Negative.ImplementedBy
