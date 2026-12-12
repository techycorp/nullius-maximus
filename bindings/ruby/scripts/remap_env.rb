# frozen_string_literal: true

# The variables that would drop or beat the path remap (P2's plan, 2.6) in
# rb_sys's build. extconf.rb hands the remap to rb_sys as extra_rustflags;
# rb_sys's Makefile assigns them with `?=` and exports
# RUSTFLAGS="$(RB_SYS_GLOBAL_RUSTFLAGS) $(RB_SYS_EXTRA_RUSTFLAGS) $(RUSTFLAGS)"
# (rb_sys 0.9.126, https://github.com/oxidize-rb/rb-sys/blob/daa12b6521a0c442a705d7f9a929029119aab1d6/gem/lib/rb_sys/mkmf.rb
# line 74, `#{conditional_assign("RB_SYS_EXTRA_RUSTFLAGS", builder.extra_rustflags.join(" "))}`, and line 120,
# `#{export_env("RUSTFLAGS", "$(RB_SYS_GLOBAL_RUSTFLAGS) $(RB_SYS_EXTRA_RUSTFLAGS) $(RUSTFLAGS)")}`). So:
#  - RB_SYS_EXTRA_RUSTFLAGS in the environment replaces the remap;
#  - an inherited RUSTFLAGS comes after it, and rustc applies the last matching
#    --remap-path-prefix, so one there would win;
#  - cargo reads CARGO_ENCODED_RUSTFLAGS in place of RUSTFLAGS, and ignores
#    CARGO_BUILD_RUSTFLAGS and CARGO_TARGET_<triple>_RUSTFLAGS once RUSTFLAGS
#    is set (scripts/addon-build.mjs quotes cargo's ranking).
# Refused by extconf.rb and by scripts/compile.rb before rake runs (a
# configured build doesn't rerun extconf); path-check on each bundle at gem
# build is the backstop.
module RemapEnv
  OVERRIDDEN = /\A(CARGO_BUILD_RUSTFLAGS|CARGO_TARGET_.+_RUSTFLAGS)\z/

  module_function

  # Why `vars` (an environment) would drop or beat the remap; empty when it wouldn't.
  def problems(vars)
    found = []
    if vars.key?("CARGO_ENCODED_RUSTFLAGS")
      found << "CARGO_ENCODED_RUSTFLAGS is set, and cargo would read it in place of RUSTFLAGS, dropping the path " \
               "remap; unset it"
    end
    vars.keys.grep(OVERRIDDEN).sort.each do |name|
      found << "#{name} is set, and the RUSTFLAGS rb_sys sets would make cargo ignore it; unset it, or move its " \
               "flags into RUSTFLAGS"
    end
    if vars.key?("RB_SYS_EXTRA_RUSTFLAGS")
      found << "RB_SYS_EXTRA_RUSTFLAGS is set, and it would replace the path remap in rb_sys's Makefile; unset it"
    end
    if vars.fetch("RUSTFLAGS", "").include?("--remap-path-prefix")
      found << "RUSTFLAGS holds --remap-path-prefix, which rb_sys's Makefile puts after the path remap, so it " \
               "would win; unset it"
    end
    found
  end
end
