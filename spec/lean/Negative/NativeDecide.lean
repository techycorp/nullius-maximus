-- expect: Negative.NativeDecide.negNativeDecide uses Negative.NativeDecide.negNativeDecide._native
namespace Negative.NativeDecide

theorem negNativeDecide : 2 + 2 = 4 := by native_decide

end Negative.NativeDecide
