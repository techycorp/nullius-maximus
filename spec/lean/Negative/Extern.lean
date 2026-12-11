-- expect: Negative.Extern.negG has @[extern]
namespace Negative.Extern

def negG (n : Nat) : Nat := n

attribute [extern "neg_g"] negG

end Negative.Extern
